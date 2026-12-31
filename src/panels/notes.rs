//! Scratchpad notes panel persisted to `~/.local/share/pixelperch/notes.json`.

use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::config::Config;
use crate::painter::{Action, Align, Painter, RectF, TextStyle};
use crate::panels::DrawCtx;

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct NotesStore {
    pub text: String,
    #[serde(skip)]
    pub editing: bool,
}

impl NotesStore {
    fn path() -> PathBuf {
        Config::data_dir().join("notes.json")
    }

    pub fn load() -> Self {
        let Ok(raw) = fs::read_to_string(Self::path()) else {
            return Self {
                text: "Click here and start typing quick notes...\nSaved automatically.".into(),
                editing: false,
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

    pub fn push_str(&mut self, s: &str) {
        if self.text == "Click here and start typing quick notes...\nSaved automatically." {
            self.text.clear();
        }
        self.text.push_str(s);
        self.save();
    }

    pub fn backspace(&mut self) {
        self.text.pop();
        self.save();
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.save();
    }
}

pub fn draw(p: &mut Painter, area: RectF, ctx: &DrawCtx, notes: &NotesStore) {
    let t = ctx.theme;
    let box_rect = RectF::new(area.x + 14.0, area.y + 8.0, area.w - 28.0, area.h - 46.0);
    p.fill_round_rect(box_rect, 14.0, t.surface);
    p.stroke_round_rect(
        box_rect,
        14.0,
        if notes.editing { 1.5 } else { 1.0 },
        if notes.editing { t.accent } else { t.border },
    );
    p.push_hit(box_rect, Action::FocusNotes);

    let inner = box_rect.inset(12.0);
    let display = if notes.editing {
        format!("{}|", notes.text)
    } else if notes.text.is_empty() {
        "Click to type a note...".to_string()
    } else {
        notes.text.clone()
    };

    p.text(
        inner,
        &display,
        TextStyle {
            size: 13.0,
            color: if notes.text.is_empty() && !notes.editing {
                t.subtext
            } else {
                t.text
            },
            wrap: true,
            ..Default::default()
        },
    );

    let clear_r = RectF::new(area.x + area.w - 88.0, area.y + area.h - 30.0, 74.0, 22.0);
    p.fill_round_rect(clear_r, 8.0, t.surface);
    p.text(
        clear_r,
        "Clear",
        TextStyle {
            size: 11.5,
            color: t.subtext,
            align: Align::Center,
            ..Default::default()
        },
    );
    p.push_hit(clear_r, Action::ClearNotes);

    let hint = if notes.editing {
        "Typing active • Esc to finish"
    } else {
        "Click box to edit • Auto-saved"
    };
    p.text(
        RectF::new(area.x + 16.0, area.y + area.h - 30.0, 260.0, 22.0),
        hint,
        TextStyle {
            size: 11.5,
            color: t.subtext,
            ..Default::default()
        },
    );
}
