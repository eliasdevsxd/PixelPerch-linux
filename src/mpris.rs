//! Pure-Rust MPRIS D-Bus + async album art (`mpris:artUrl`) integration.
//!
//! Works across desktop environments and media players (Spotify, Firefox,
//! Chromium, mpv, VLC, etc.) via standard `org.mpris.MediaPlayer2.Player`.

use std::collections::HashMap;
use std::fs;
use std::sync::{Arc, mpsc};
use std::thread;
use std::time::Duration;

use image::imageops::FilterType;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::OwnedValue;

use crate::app::AppEvent;

#[derive(Clone, Debug)]
pub struct AlbumArt {
    pub url: String,
    pub width: u32,
    pub height: u32,
    pub premul_rgba: Vec<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaState {
    pub service: Option<String>,
    pub title: String,
    pub artist: String,
    pub art_url: String,
    pub playing: bool,
    pub length_us: i64,
    pub position_us: i64,
}

impl MediaState {
    pub fn has_media(&self) -> bool {
        self.service.is_some() && !self.title.is_empty()
    }

    pub fn progress(&self) -> f32 {
        if self.length_us <= 0 {
            return 0.0;
        }
        (self.position_us as f64 / self.length_us as f64).clamp(0.0, 1.0) as f32
    }
}

#[derive(Clone, Copy, Debug)]
pub enum MediaCommand {
    PlayPause,
    Next,
    Previous,
}

pub fn spawn_worker(tx: Sender<AppEvent>) -> mpsc::Sender<MediaCommand> {
    let (cmd_tx, cmd_rx) = mpsc::channel::<MediaCommand>();
    let (art_tx, art_rx) = mpsc::channel::<String>();

    // Dedicated art loader thread so slow HTTP fetches never delay play/pause/polling.
    let art_ev_tx = tx.clone();
    thread::spawn(move || {
        let cfg = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(5)))
            .build();
        let agent: ureq::Agent = cfg.into();
        let mut last_loaded: Option<Arc<AlbumArt>> = None;

        while let Ok(mut url) = art_rx.recv() {
            // Drain any newer URL queued while we were busy.
            while let Ok(newer) = art_rx.try_recv() {
                url = newer;
            }
            if url.is_empty() {
                last_loaded = None;
                let _ = art_ev_tx.send(AppEvent::ArtUpdated(None));
                continue;
            }
            if last_loaded.as_ref().is_some_and(|a| a.url == url) {
                continue;
            }
            let fetched = fetch_and_decode_art(&agent, &url).map(Arc::new);
            last_loaded = fetched.clone();
            let _ = art_ev_tx.send(AppEvent::ArtUpdated(fetched));
        }
    });

    thread::spawn(move || {
        let Ok(conn) = Connection::session() else {
            return;
        };
        let mut last_state = MediaState::default();

        loop {
            while let Ok(cmd) = cmd_rx.try_recv() {
                if let Some(svc) = last_state.service.as_deref() {
                    let _ = send_player_cmd(&conn, svc, cmd);
                }
            }

            let current = poll_mpris(&conn).unwrap_or_default();
            if current != last_state {
                if current.art_url != last_state.art_url {
                    let _ = art_tx.send(current.art_url.clone());
                }
                last_state = current.clone();
                let _ = tx.send(AppEvent::MediaUpdated(current));
            }

            match cmd_rx.recv_timeout(Duration::from_millis(650)) {
                Ok(cmd) => {
                    if let Some(svc) = last_state.service.as_deref() {
                        let _ = send_player_cmd(&conn, svc, cmd);
                    }
                    let current = poll_mpris(&conn).unwrap_or_default();
                    if current != last_state {
                        if current.art_url != last_state.art_url {
                            let _ = art_tx.send(current.art_url.clone());
                        }
                        last_state = current.clone();
                        let _ = tx.send(AppEvent::MediaUpdated(current));
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    cmd_tx
}

fn fetch_and_decode_art(agent: &ureq::Agent, url: &str) -> Option<AlbumArt> {
    let bytes = if let Some(path) = url.strip_prefix("file://") {
        let decoded = percent_decode(path);
        fs::read(decoded).ok()?
    } else if url.starts_with("https://") || url.starts_with("http://") {
        let mut resp = agent.get(url).call().ok()?;
        resp.body_mut()
            .with_config()
            .limit(5 * 1024 * 1024)
            .read_to_vec()
            .ok()?
    } else {
        return None;
    };

    let img = image::load_from_memory(&bytes).ok()?;
    let (iw, ih) = (img.width(), img.height());
    if iw == 0 || ih == 0 {
        return None;
    }
    // Center-crop to square so 16:9 thumbnails fill the square badge cleanly.
    let side = iw.min(ih);
    let cropped = img.crop_imm((iw - side) / 2, (ih - side) / 2, side, side);
    let resized = cropped.resize_exact(184, 184, FilterType::Triangle).to_rgba8();

    let (w, h) = (resized.width(), resized.height());
    let mut premul = resized.into_raw();
    for px in premul.chunks_exact_mut(4) {
        let a = u16::from(px[3]);
        if a < 255 {
            px[0] = (u16::from(px[0]) * a / 255) as u8;
            px[1] = (u16::from(px[1]) * a / 255) as u8;
            px[2] = (u16::from(px[2]) * a / 255) as u8;
        }
    }

    Some(AlbumArt {
        url: url.to_string(),
        width: w,
        height: h,
        premul_rgba: premul,
    })
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(val) = u8::from_str_radix(hex, 16) {
                    out.push(val);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn send_player_cmd(conn: &Connection, service: &str, cmd: MediaCommand) -> zbus::Result<()> {
    let proxy = Proxy::new(
        conn,
        service,
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2.Player",
    )?;
    let method = match cmd {
        MediaCommand::PlayPause => "PlayPause",
        MediaCommand::Next => "Next",
        MediaCommand::Previous => "Previous",
    };
    proxy.call_noreply(method, &())
}

fn poll_mpris(conn: &Connection) -> zbus::Result<MediaState> {
    let dbus = zbus::blocking::fdo::DBusProxy::new(conn)?;
    let names = dbus.list_names()?;
    let mut candidates: Vec<MediaState> = Vec::new();

    for name in names {
        let s = name.as_str();
        if !s.starts_with("org.mpris.MediaPlayer2.") {
            continue;
        }
        if let Ok(state) = read_player(conn, s) {
            if state.playing {
                return Ok(state);
            }
            if state.has_media() {
                candidates.push(state);
            }
        }
    }

    Ok(candidates.into_iter().next().unwrap_or_default())
}

fn read_player(conn: &Connection, service: &str) -> zbus::Result<MediaState> {
    let proxy = Proxy::new(
        conn,
        service,
        "/org/mpris/MediaPlayer2",
        "org.mpris.MediaPlayer2.Player",
    )?;

    let status: String = proxy.get_property("PlaybackStatus").unwrap_or_default();
    let playing = status == "Playing";
    let position_us: i64 = proxy.get_property("Position").unwrap_or(0);
    let metadata: HashMap<String, OwnedValue> = proxy.get_property("Metadata").unwrap_or_default();

    let title = metadata
        .get("xesam:title")
        .and_then(|v| String::try_from(v.clone()).ok())
        .unwrap_or_default();

    let artist = metadata
        .get("xesam:artist")
        .and_then(|v| Vec::<String>::try_from(v.clone()).ok())
        .map(|list| list.join(", "))
        .unwrap_or_default();

    let art_url = metadata
        .get("mpris:artUrl")
        .and_then(|v| String::try_from(v.clone()).ok())
        .unwrap_or_default();

    let length_us = metadata
        .get("mpris:length")
        .and_then(|v| {
            i64::try_from(v.clone())
                .ok()
                .or_else(|| u64::try_from(v.clone()).ok().map(|n| n as i64))
        })
        .unwrap_or(0);

    Ok(MediaState {
        service: Some(service.to_string()),
        title,
        artist,
        art_url,
        playing,
        length_us,
        position_us,
    })
}
