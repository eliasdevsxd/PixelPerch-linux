//! Clipboard history panel backed by `wl-paste` / `wl-copy` and persisted to
//! `~/.local/share/pixelperch/clipboard.json`.

use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use smithay_client_toolkit::reexports::calloop::channel::Sender;

use crate::app::AppEvent;
use crate::config::Config;
use crate::painter::{Action, Align, Painter, RectF, TextStyle};
use crate::panels::DrawCtx;

const ICON_CLOSE: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M7 7l10 10M17 7L7 17" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>"#;
const MAX_ITEMS: usize = 40;
const MAX_BYTES: usize = 8192;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct ClipboardStore {
    pub items: Vec<String>,
    #[serde(skip)]
    pub scroll: usize,
    #[serde(skip)]
    pub copied_flash: Option<Instant>,
}

impl ClipboardStore {
    fn path() -> PathBuf {
        Config::data_dir().join("clipboard.json")
    }

    pub fn load() -> Self {
        let Ok(raw) = fs::read_to_string(Self::path()) else {
            return Self::default();
        };
        serde_json::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(path, json);
        }
    }

    pub fn push(&mut self, text: String) -> bool {
        let trimmed = text.trim();
        if trimmed.is_empty() || text.len() > MAX_BYTES {
            return false;
        }
        if self.items.first().is_some_and(|first| first == &text) {
            return false;
        }
        self.items.retain(|i| i != &text);
        self.items.insert(0, text);
        self.items.truncate(MAX_ITEMS);
        self.save();
        true
    }

    pub fn copy_to_system(&mut self, idx: usize) {
        if let Some(text) = self.items.get(idx).cloned() {
            let text_clone = text.clone();
            thread::spawn(move || {
                if let Ok(mut child) = Command::new("wl-copy")
                    .stdin(Stdio::piped())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .spawn()
                {
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(text_clone.as_bytes());
                    }
                    let _ = child.wait();
                }
            });
            self.push(text);
            self.copied_flash = Some(Instant::now());
        }
    }

    pub fn delete(&mut self, idx: usize) {
        if idx < self.items.len() {
            self.items.remove(idx);
            self.scroll = self.scroll.min(self.items.len().saturating_sub(1));
            self.save();
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.scroll = 0;
        self.save();
    }

    pub fn scroll_by(&mut self, delta: i32) {
        if self.items.is_empty() {
            return;
        }
        let max_scroll = self.items.len().saturating_sub(4);
        if delta > 0 {
            self.scroll = (self.scroll + delta as usize).min(max_scroll);
        } else {
            self.scroll = self.scroll.saturating_sub((-delta) as usize);
        }
    }
}

pub fn spawn_watcher(tx: Sender<AppEvent>) {
    thread::spawn(move || {
        let mut last = String::new();
        loop {
            if let Ok(out) = Command::new("wl-paste")
                .args(["--no-newline", "--type", "text/plain"])
                .stderr(Stdio::null())
                .output()
            {
                if out.status.success() && out.stdout.len() <= MAX_BYTES {
                    if let Ok(s) = String::from_utf8(out.stdout) {
                        if !s.trim().is_empty() && s != last {
                            last = s.clone();
                            let _ = tx.send(AppEvent::ClipboardItem(s));
                        }
                    }
                }
            }
            thread::sleep(Duration::from_millis(800));
        }
    });
}

pub fn draw(p: &mut Painter, area: RectF, ctx: &DrawCtx, store: &ClipboardStore) {
    let t = ctx.theme;
    let pad_x = 16.0;
    let row_h = 34.0;
    let gap = 5.0;
    let top_y = area.y + 8.0;
    let max_rows = ((area.h - 40.0) / (row_h + gap)).floor().max(1.0) as usize;

    if store.items.is_empty() {
        p.text(
            RectF::new(area.x + pad_x, area.y + 36.0, area.w - 2.0 * pad_x, 40.0),
            "Clipboard history is empty — copy anything to save it here",
            TextStyle {
                size: 13.0,
                color: t.subtext,
                align: Align::Center,
                ..Default::default()
            },
        );
    } else {
        let start = store.scroll.min(store.items.len().saturating_sub(1));
        for (slot, item) in store.items.iter().skip(start).take(max_rows).enumerate() {
            let idx = start + slot;
            let y = top_y + slot as f32 * (row_h + gap);
            let row_r = RectF::new(area.x + pad_x, y, area.w - 2.0 * pad_x, row_h);
            p.fill_round_rect(row_r, 10.0, t.surface);

            let single_line: String = item
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(72)
                .collect();

            p.text(
                RectF::new(row_r.x + 12.0, row_r.y, row_r.w - 46.0, row_r.h),
                &single_line,
                TextStyle {
                    size: 12.5,
                    color: t.text,
                    align: Align::Left,
                    ..Default::default()
                },
            );

            let del_r = RectF::new(row_r.x + row_r.w - 28.0, row_r.y + 6.0, 22.0, 22.0);
            p.svg(del_r.inset(4.0), "clip-del", ICON_CLOSE, Some(t.subtext));

            p.push_hit(
                RectF::new(row_r.x, row_r.y, row_r.w - 30.0, row_r.h),
                Action::CopyClip(idx),
            );
            p.push_hit(del_r, Action::DeleteClip(idx));
        }
    }

    let flash_active = store
        .copied_flash
        .is_some_and(|t0| t0.elapsed() < Duration::from_millis(1400));
    let footer = if flash_active {
        "Copied to clipboard!".to_string()
    } else if store.items.is_empty() {
        "Click an entry to copy it again".to_string()
    } else {
        format!("{} items • Click to copy, scroll for more", store.items.len())
    };
    p.text(
        RectF::new(area.x + pad_x, area.y + area.h - 26.0, 300.0, 20.0),
        &footer,
        TextStyle {
            size: 11.5,
            color: if flash_active { t.accent } else { t.subtext },
            ..Default::default()
        },
    );

    if !store.items.is_empty() {
        let clr_r = RectF::new(area.x + area.w - 86.0, area.y + area.h - 28.0, 70.0, 22.0);
        p.fill_round_rect(clr_r, 8.0, t.surface);
        p.text(
            clr_r,
            "Clear",
            TextStyle {
                size: 11.0,
                color: t.subtext,
                align: Align::Center,
                ..Default::default()
            },
        );
        p.push_hit(clr_r, Action::ClearClips);
    }
}
