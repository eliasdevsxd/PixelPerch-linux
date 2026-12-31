//! Optional Niri compositor IPC integration via `$NIRI_SOCKET`.
//!
//! Tracks whether the active window is fullscreen (so the island can dodge)
//! and records the currently focused app/title. Gracefully does nothing on
//! other Wayland compositors.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Duration;

use serde_json::Value;
use smithay_client_toolkit::reexports::calloop::channel::Sender;

use crate::app::AppEvent;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NiriState {
    pub available: bool,
    pub fullscreen_active: bool,
    pub focused_app: Option<String>,
    pub focused_title: Option<String>,
}

#[derive(Clone, Debug, Default)]
struct WinInfo {
    app_id: Option<String>,
    title: Option<String>,
    is_focused: bool,
    is_fullscreen: bool,
    workspace_id: Option<u64>,
}

pub fn spawn_listener(tx: Sender<AppEvent>) {
    let Ok(sock_path) = std::env::var("NIRI_SOCKET") else {
        return;
    };
    if sock_path.is_empty() {
        return;
    }

    thread::spawn(move || loop {
        if let Err(_e) = run_stream(&sock_path, &tx) {
            thread::sleep(Duration::from_secs(2));
        } else {
            break;
        }
    });
}

fn run_stream(sock_path: &str, tx: &Sender<AppEvent>) -> std::io::Result<()> {
    let mut stream = UnixStream::connect(sock_path)?;
    stream.write_all(b"\"EventStream\"\n")?;
    stream.flush()?;

    let reader = BufReader::new(stream);
    let mut windows: HashMap<u64, WinInfo> = HashMap::new();
    let mut active_workspaces: HashMap<u64, bool> = HashMap::new();

    for line in reader.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(val) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(obj) = val.as_object() {
            if let Some(w_changed) = obj.get("WindowsChanged") {
                if let Some(arr) = w_changed.get("windows").and_then(|v| v.as_array()) {
                    windows.clear();
                    for w in arr {
                        insert_window(&mut windows, w);
                    }
                }
            } else if let Some(opened) = obj.get("WindowOpenedOrChanged") {
                if let Some(w) = opened.get("window") {
                    insert_window(&mut windows, w);
                }
            } else if let Some(closed) = obj.get("WindowClosed") {
                if let Some(id) = closed.get("id").and_then(|v| v.as_u64()) {
                    windows.remove(&id);
                }
            } else if let Some(focus) = obj.get("WindowFocusChanged") {
                let target_id = focus.get("id").and_then(|v| v.as_u64());
                for (id, info) in windows.iter_mut() {
                    info.is_focused = Some(*id) == target_id;
                }
            } else if let Some(ws) = obj.get("WorkspacesChanged") {
                if let Some(arr) = ws.get("workspaces").and_then(|v| v.as_array()) {
                    active_workspaces.clear();
                    for item in arr {
                        if let Some(id) = item.get("id").and_then(|v| v.as_u64()) {
                            let is_active = item
                                .get("is_active")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            active_workspaces.insert(id, is_active);
                        }
                    }
                }
            } else if let Some(ws_act) = obj.get("WorkspaceActivated") {
                if let Some(id) = ws_act.get("id").and_then(|v| v.as_u64()) {
                    let focused = ws_act
                        .get("focused")
                        .and_then(|v| v.as_bool())
                        .unwrap_or(false);
                    if focused {
                        for v in active_workspaces.values_mut() {
                            *v = false;
                        }
                    }
                    active_workspaces.insert(id, true);
                }
            }

            let focused = windows.values().find(|w| w.is_focused);
            let fullscreen_active = focused.is_some_and(|w| w.is_fullscreen)
                || windows.values().any(|w| {
                    w.is_fullscreen
                        && w.workspace_id
                            .is_some_and(|ws| active_workspaces.get(&ws).copied().unwrap_or(false))
                });

            let state = NiriState {
                available: true,
                fullscreen_active,
                focused_app: focused.and_then(|w| w.app_id.clone()),
                focused_title: focused.and_then(|w| w.title.clone()),
            };
            let _ = tx.send(AppEvent::NiriUpdated(state));
        }
    }

    Ok(())
}

fn insert_window(map: &mut HashMap<u64, WinInfo>, w: &Value) {
    let Some(id) = w.get("id").and_then(|v| v.as_u64()) else {
        return;
    };
    let info = WinInfo {
        app_id: w.get("app_id").and_then(|v| v.as_str()).map(str::to_string),
        title: w.get("title").and_then(|v| v.as_str()).map(str::to_string),
        is_focused: w.get("is_focused").and_then(|v| v.as_bool()).unwrap_or(false),
        is_fullscreen: w
            .get("is_fullscreen")
            .and_then(|v| v.as_bool())
            .unwrap_or(false),
        workspace_id: w.get("workspace_id").and_then(|v| v.as_u64()),
    };
    map.insert(id, info);
}
