//! Quick Controls panel: PipeWire volume, brightness, Wi-Fi, Bluetooth, and battery.
//! All shell queries run in a background thread so the UI thread never stalls.

use std::fs;
use std::process::Command;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use smithay_client_toolkit::reexports::calloop::channel::Sender;

use crate::app::AppEvent;
use crate::config::Rgba;
use crate::painter::{Action, Align, Painter, RectF, TextStyle};
use crate::panels::DrawCtx;

const ICON_VOL: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M5 9.5h4l5-4v13l-5-4H5v-5z" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/><path d="M17.5 8.5a5 5 0 0 1 0 7" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>"#;
const ICON_MUTE: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M5 9.5h4l5-4v13l-5-4H5v-5z" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/><path d="M17 9l4 6M21 9l-4 6" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>"#;
const ICON_SUN: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="4" stroke="currentColor" stroke-width="1.8"/><path d="M12 3v2M12 19v2M3 12h2M19 12h2M5.6 5.6l1.4 1.4M17 17l1.4 1.4M18.4 5.6L17 7M7 17l-1.4 1.4" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"/></svg>"#;
const ICON_WIFI: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M3.5 9a13 13 0 0 1 17 0M6.8 12.5a8.5 8.5 0 0 1 10.4 0M10.2 16a4 4 0 0 1 3.6 0" stroke="currentColor" stroke-width="1.9" stroke-linecap="round"/><circle cx="12" cy="19" r="1.3" fill="currentColor"/></svg>"#;
const ICON_BT: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M7 7l10 10-5 4V3l5 4L7 17" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ControlsState {
    pub volume_pct: u8,
    pub muted: bool,
    pub brightness_pct: Option<u8>,
    pub wifi_on: bool,
    pub bt_on: bool,
    pub battery_pct: Option<u8>,
    pub battery_charging: bool,
}

#[derive(Clone, Copy, Debug)]
pub enum ControlCmd {
    VolDelta(i8),
    VolMute,
    BrightDelta(i8),
    ToggleWifi,
    ToggleBluetooth,
}

pub fn spawn_worker(tx: Sender<AppEvent>) -> mpsc::Sender<ControlCmd> {
    let (cmd_tx, cmd_rx) = mpsc::channel::<ControlCmd>();
    thread::spawn(move || {
        let mut last = ControlsState::default();
        loop {
            while let Ok(cmd) = cmd_rx.try_recv() {
                apply_cmd(cmd, &last);
            }
            let cur = sample_state();
            if cur != last {
                last = cur.clone();
                let _ = tx.send(AppEvent::ControlsUpdated(cur));
            }
            match cmd_rx.recv_timeout(Duration::from_secs(2)) {
                Ok(cmd) => {
                    apply_cmd(cmd, &last);
                    let cur = sample_state();
                    if cur != last {
                        last = cur.clone();
                        let _ = tx.send(AppEvent::ControlsUpdated(cur));
                    }
                }
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });
    cmd_tx
}

fn apply_cmd(cmd: ControlCmd, st: &ControlsState) {
    match cmd {
        ControlCmd::VolDelta(d) => {
            let arg = if d >= 0 {
                format!("{d}%+")
            } else {
                format!("{}%-", -d)
            };
            let _ = Command::new("wpctl")
                .args(["set-volume", "-l", "1.0", "@DEFAULT_AUDIO_SINK@", &arg])
                .status();
        }
        ControlCmd::VolMute => {
            let _ = Command::new("wpctl")
                .args(["set-mute", "@DEFAULT_AUDIO_SINK@", "toggle"])
                .status();
        }
        ControlCmd::BrightDelta(d) => {
            let arg = if d >= 0 {
                format!("+{d}%")
            } else {
                format!("{}%-", -d)
            };
            let _ = Command::new("brightnessctl").args(["set", &arg]).status();
        }
        ControlCmd::ToggleWifi => {
            let next = if st.wifi_on { "off" } else { "on" };
            let _ = Command::new("nmcli").args(["radio", "wifi", next]).status();
        }
        ControlCmd::ToggleBluetooth => {
            let next = if st.bt_on { "off" } else { "on" };
            let _ = Command::new("bluetoothctl").args(["power", next]).status();
        }
    }
}

fn sample_state() -> ControlsState {
    let mut st = ControlsState::default();

    if let Ok(out) = Command::new("wpctl")
        .args(["get-volume", "@DEFAULT_AUDIO_SINK@"])
        .output()
    {
        let s = String::from_utf8_lossy(&out.stdout);
        st.muted = s.contains("[MUTED]");
        if let Some(val) = s
            .split_whitespace()
            .nth(1)
            .and_then(|n| n.parse::<f32>().ok())
        {
            st.volume_pct = (val * 100.0).round().clamp(0.0, 150.0) as u8;
        }
    }

    if let Ok(out) = Command::new("brightnessctl").args(["-m"]).output() {
        let s = String::from_utf8_lossy(&out.stdout);
        // device,class,cur,pct%,max
        if let Some(pct) = s.split(',').nth(3).and_then(|p| p.trim_end_matches('%').parse::<u8>().ok()) {
            st.brightness_pct = Some(pct);
        }
    }

    if let Ok(out) = Command::new("nmcli").args(["radio", "wifi"]).output() {
        st.wifi_on = String::from_utf8_lossy(&out.stdout).trim() == "enabled";
    }

    if let Ok(out) = Command::new("bluetoothctl").args(["show"]).output() {
        st.bt_on = String::from_utf8_lossy(&out.stdout).contains("Powered: yes");
    }

    if let Ok(entries) = fs::read_dir("/sys/class/power_supply") {
        for entry in entries.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("BAT") {
                let p = entry.path();
                st.battery_pct = fs::read_to_string(p.join("capacity"))
                    .ok()
                    .and_then(|s| s.trim().parse::<u8>().ok());
                st.battery_charging = fs::read_to_string(p.join("status"))
                    .ok()
                    .is_some_and(|s| s.trim() == "Charging");
                break;
            }
        }
    }

    st
}

pub fn draw(p: &mut Painter, area: RectF, ctx: &DrawCtx) {
    let t = ctx.theme;
    let st = ctx.controls;

    let pad_x = 16.0;
    let gap = 10.0;
    let col_w = (area.w - 2.0 * pad_x - gap) * 0.5;
    let row_h = 66.0;
    let y0 = area.y + 12.0;
    let y1 = y0 + row_h + gap;

    // Volume tile
    let vol_r = RectF::new(area.x + pad_x, y0, col_w, row_h);
    draw_stepper_tile(
        p,
        vol_r,
        if st.muted { "vol-mute" } else { "vol-on" },
        if st.muted { ICON_MUTE } else { ICON_VOL },
        "Volume",
        &if st.muted {
            "Muted".to_string()
        } else {
            format!("{}%", st.volume_pct)
        },
        !st.muted,
        t,
        Action::VolMute,
        Action::VolDown,
        Action::VolUp,
    );

    // Brightness tile
    let bri_r = RectF::new(area.x + pad_x + col_w + gap, y0, col_w, row_h);
    let bri_label = st
        .brightness_pct
        .map(|b| format!("{b}%"))
        .unwrap_or_else(|| "N/A".into());
    draw_stepper_tile(
        p,
        bri_r,
        "ctrl-sun",
        ICON_SUN,
        "Brightness",
        &bri_label,
        st.brightness_pct.is_some(),
        t,
        Action::BrightUp,
        Action::BrightDown,
        Action::BrightUp,
    );

    // Wi-Fi toggle
    let wifi_r = RectF::new(area.x + pad_x, y1, col_w, row_h);
    draw_toggle_tile(
        p,
        wifi_r,
        "ctrl-wifi",
        ICON_WIFI,
        "Wi-Fi",
        if st.wifi_on { "On" } else { "Off" },
        st.wifi_on,
        t,
        Action::ToggleWifi,
    );

    // Bluetooth toggle
    let bt_r = RectF::new(area.x + pad_x + col_w + gap, y1, col_w, row_h);
    draw_toggle_tile(
        p,
        bt_r,
        "ctrl-bt",
        ICON_BT,
        "Bluetooth",
        if st.bt_on { "On" } else { "Off" },
        st.bt_on,
        t,
        Action::ToggleBluetooth,
    );

    // Bottom info line (battery + quick Settings link)
    let bat_text = match st.battery_pct {
        Some(pct) => {
            if st.battery_charging {
                format!("Battery {pct}% (Charging)")
            } else {
                format!("Battery {pct}%")
            }
        }
        None => "AC Power".to_string(),
    };
    p.text(
        RectF::new(area.x + pad_x, area.y + area.h - 26.0, 220.0, 18.0),
        &bat_text,
        TextStyle {
            size: 11.5,
            color: t.subtext,
            ..Default::default()
        },
    );
    let gear_r = RectF::new(area.x + area.w - 118.0, area.y + area.h - 28.0, 102.0, 22.0);
    p.fill_round_rect(gear_r, 8.0, t.surface);
    p.text(
        gear_r,
        "Open Settings",
        TextStyle {
            size: 11.0,
            color: t.accent,
            align: Align::Center,
            ..Default::default()
        },
    );
    p.push_hit(gear_r, Action::OpenSettings);
}

#[allow(clippy::too_many_arguments)]
fn draw_stepper_tile(
    p: &mut Painter,
    r: RectF,
    icon_key: &str,
    icon_svg: &[u8],
    title: &str,
    value: &str,
    active: bool,
    t: &crate::config::Theme,
    main_action: Action,
    minus_action: Action,
    plus_action: Action,
) {
    p.fill_round_rect(r, 14.0, t.surface);
    p.stroke_round_rect(r, 14.0, 1.0, t.border);

    let icon_bg = RectF::new(r.x + 10.0, r.y + 15.0, 36.0, 36.0);
    p.fill_round_rect(icon_bg, 10.0, if active { t.accent } else { t.surface });
    let icon_fg = if active {
        Rgba(0x10, 0x12, 0x14, t.text.3)
    } else {
        t.subtext
    };
    p.svg(icon_bg.inset(8.0), icon_key, icon_svg, Some(icon_fg));
    p.push_hit(icon_bg, main_action);

    p.text(
        RectF::new(r.x + 54.0, r.y + 14.0, 86.0, 18.0),
        title,
        TextStyle {
            size: 13.0,
            weight: 600,
            color: t.text,
            ..Default::default()
        },
    );
    p.text(
        RectF::new(r.x + 54.0, r.y + 34.0, 86.0, 16.0),
        value,
        TextStyle {
            size: 11.5,
            color: t.subtext,
            mono: true,
            ..Default::default()
        },
    );

    let minus_r = RectF::new(r.x + r.w - 64.0, r.y + 19.0, 26.0, 28.0);
    let plus_r = RectF::new(r.x + r.w - 34.0, r.y + 19.0, 26.0, 28.0);
    p.fill_round_rect(minus_r, 8.0, t.surface);
    p.fill_round_rect(plus_r, 8.0, t.surface);
    p.text(
        minus_r,
        "-",
        TextStyle {
            size: 15.0,
            weight: 700,
            color: t.text,
            align: Align::Center,
            ..Default::default()
        },
    );
    p.text(
        plus_r,
        "+",
        TextStyle {
            size: 15.0,
            weight: 700,
            color: t.text,
            align: Align::Center,
            ..Default::default()
        },
    );
    p.push_hit(minus_r, minus_action);
    p.push_hit(plus_r, plus_action);
}

#[allow(clippy::too_many_arguments)]
fn draw_toggle_tile(
    p: &mut Painter,
    r: RectF,
    icon_key: &str,
    icon_svg: &[u8],
    title: &str,
    status: &str,
    on: bool,
    t: &crate::config::Theme,
    action: Action,
) {
    p.fill_round_rect(r, 14.0, t.surface);
    p.stroke_round_rect(r, 14.0, 1.0, if on { t.accent } else { t.border });

    let icon_bg = RectF::new(r.x + 10.0, r.y + 15.0, 36.0, 36.0);
    p.fill_round_rect(icon_bg, 10.0, if on { t.accent } else { t.surface });
    let icon_fg = if on {
        Rgba(0x10, 0x12, 0x14, t.text.3)
    } else {
        t.subtext
    };
    p.svg(icon_bg.inset(8.0), icon_key, icon_svg, Some(icon_fg));

    p.text(
        RectF::new(r.x + 54.0, r.y + 14.0, r.w - 64.0, 18.0),
        title,
        TextStyle {
            size: 13.0,
            weight: 600,
            color: t.text,
            ..Default::default()
        },
    );
    p.text(
        RectF::new(r.x + 54.0, r.y + 34.0, r.w - 64.0, 16.0),
        status,
        TextStyle {
            size: 11.5,
            color: if on { t.accent } else { t.subtext },
            ..Default::default()
        },
    );

    p.push_hit(r, action);
}
