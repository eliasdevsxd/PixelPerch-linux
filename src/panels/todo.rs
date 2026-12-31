//! Interactive Todo list persisted to `~/.local/share/pixelperch/todo.json`.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::painter::{Action, Align, Painter, RectF, TextStyle};
use crate::panels::DrawCtx;

const ICON_CHECK: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M5 12.5l4.5 4.5L19 7.5" stroke="currentColor" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/></svg>"#;
const ICON_CLOSE: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M7 7l10 10M17 7L7 17" stroke="currentColor" stroke-width="2" stroke-linecap="round"/></svg>"#;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct TodoItem {
    pub text: String,
    pub done: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct TodoStore {
    pub items: Vec<TodoItem>,
    #[serde(skip)]
    pub draft: String,
    #[serde(skip)]
    pub input_focused: bool,
}

impl TodoStore {
    fn path() -> PathBuf {
        Config::data_dir().join("todo.json")
    }

    pub fn load() -> Self {
        let Ok(raw) = fs::read_to_string(Self::path()) else {
            return Self {
                items: vec![
                    TodoItem {
                        text: "Customize PixelPerch in Settings".into(),
                        done: false,
                    },
                    TodoItem {
                        text: "Try local Whisper dictation (Mod+V)".into(),
                        done: true,
                    },
                ],
                draft: String::new(),
                input_focused: false,
            };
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

    pub fn push_char(&mut self, s: &str) {
        for ch in s.chars() {
            if ch == '\n' || ch == '\r' {
                self.commit_draft();
            } else if !ch.is_control() {
                self.draft.push(ch);
            }
        }
    }

    pub fn backspace(&mut self) {
        self.draft.pop();
    }

    pub fn commit_draft(&mut self) {
        let trimmed = self.draft.trim().to_string();
        if !trimmed.is_empty() {
            self.items.insert(
                0,
                TodoItem {
                    text: trimmed,
                    done: false,
                },
            );
            self.draft.clear();
            self.save();
        }
    }

    pub fn toggle(&mut self, idx: usize) {
        if let Some(item) = self.items.get_mut(idx) {
            item.done = !item.done;
            self.save();
        }
    }

    pub fn delete(&mut self, idx: usize) {
        if idx < self.items.len() {
            self.items.remove(idx);
            self.save();
        }
    }

    pub fn clear_done(&mut self) {
        self.items.retain(|i| !i.done);
        self.save();
    }
}

pub fn draw(p: &mut Painter, area: RectF, ctx: &DrawCtx, store: &TodoStore) {
    let t = ctx.theme;

    // Input bar at top
    let input_r = RectF::new(area.x + 16.0, area.y + 8.0, area.w - 32.0, 34.0);
    p.fill_round_rect(input_r, 11.0, t.surface);
    p.stroke_round_rect(
        input_r,
        11.0,
        if store.input_focused { 1.5 } else { 1.0 },
        if store.input_focused { t.accent } else { t.border },
    );
    p.push_hit(input_r, Action::FocusTodoInput);

    let input_text = if store.input_focused {
        if store.draft.is_empty() {
            "Type a task and press Enter...|".to_string()
        } else {
            format!("{}|", store.draft)
        }
    } else if store.draft.is_empty() {
        "Add a task...".to_string()
    } else {
        store.draft.clone()
    };

    p.text(
        RectF::new(input_r.x + 12.0, input_r.y, input_r.w - 24.0, input_r.h),
        &input_text,
        TextStyle {
            size: 13.0,
            color: if store.draft.is_empty() {
                t.subtext
            } else {
                t.text
            },
            align: Align::Left,
            ..Default::default()
        },
    );

    // Task rows
    let list_y = input_r.y + input_r.h + 10.0;
    let row_h = 30.0;
    let gap = 5.0;
    let max_rows = ((area.y + area.h - 30.0 - list_y) / (row_h + gap)).floor().max(1.0) as usize;

    if store.items.is_empty() {
        p.text(
            RectF::new(area.x + 16.0, list_y + 18.0, area.w - 32.0, 30.0),
            "No tasks yet — click above to add one",
            TextStyle {
                size: 13.0,
                color: t.subtext,
                align: Align::Center,
                ..Default::default()
            },
        );
    } else {
        for (idx, item) in store.items.iter().take(max_rows).enumerate() {
            let y = list_y + idx as f32 * (row_h + gap);
            let row_r = RectF::new(area.x + 16.0, y, area.w - 32.0, row_h);
            p.fill_round_rect(row_r, 9.0, t.surface);

            let chk_r = RectF::new(row_r.x + 8.0, row_r.y + 6.0, 18.0, 18.0);
            if item.done {
                p.fill_round_rect(chk_r, 5.0, t.accent);
                p.svg(
                    chk_r.inset(2.0),
                    "todo-check",
                    ICON_CHECK,
                    Some(crate::config::Rgba(0x10, 0x12, 0x14, t.text.3)),
                );
            } else {
                p.stroke_round_rect(chk_r, 5.0, 1.4, t.subtext);
            }

            let del_r = RectF::new(row_r.x + row_r.w - 28.0, row_r.y + 4.0, 22.0, 22.0);
            p.svg(del_r.inset(4.0), "todo-del", ICON_CLOSE, Some(t.subtext));

            let label_r = RectF::new(row_r.x + 34.0, row_r.y, row_r.w - 66.0, row_h);
            p.text(
                label_r,
                &item.text,
                TextStyle {
                    size: 13.0,
                    color: if item.done { t.subtext } else { t.text },
                    align: Align::Left,
                    ..Default::default()
                },
            );

            // Toggle area (excludes delete button)
            let toggle_r = RectF::new(row_r.x, row_r.y, row_r.w - 30.0, row_h);
            p.push_hit(toggle_r, Action::ToggleTodo(idx));
            p.push_hit(del_r, Action::DeleteTodo(idx));
        }
    }

    // Bottom status + clear done
    let done_count = store.items.iter().filter(|i| i.done).count();
    let total = store.items.len();
    let summary = format!("{done_count}/{total} completed");
    p.text(
        RectF::new(area.x + 18.0, area.y + area.h - 26.0, 220.0, 20.0),
        &summary,
        TextStyle {
            size: 11.5,
            color: t.subtext,
            ..Default::default()
        },
    );

    if done_count > 0 {
        let clr_r = RectF::new(area.x + area.w - 96.0, area.y + area.h - 28.0, 80.0, 22.0);
        p.fill_round_rect(clr_r, 8.0, t.surface);
        p.text(
            clr_r,
            "Clear done",
            TextStyle {
                size: 11.0,
                color: t.subtext,
                align: Align::Center,
                ..Default::default()
            },
        );
        p.push_hit(clr_r, Action::ClearDoneTodos);
    }
}
