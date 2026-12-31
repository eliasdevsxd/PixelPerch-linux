//! Panel tabs inside the expanded Dynamic Island.

pub mod ai;
pub mod clipboard;
pub mod controls;
pub mod music;
pub mod notes;
pub mod todo;

use std::sync::Arc;

use crate::config::Theme;
use crate::mpris::{AlbumArt, MediaState};
use crate::niri::NiriState;
use crate::panels::controls::ControlsState;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum PanelId {
    Music,
    Todo,
    Clipboard,
    Ai,
    Notes,
    Controls,
}

impl PanelId {
    pub const ALL: [PanelId; 6] = [
        PanelId::Music,
        PanelId::Todo,
        PanelId::Clipboard,
        PanelId::Ai,
        PanelId::Notes,
        PanelId::Controls,
    ];

    pub fn config_name(self) -> &'static str {
        match self {
            PanelId::Music => "music",
            PanelId::Todo => "todo",
            PanelId::Clipboard => "clipboard",
            PanelId::Ai => "ai",
            PanelId::Notes => "notes",
            PanelId::Controls => "controls",
        }
    }

    pub fn from_config_name(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "music" => Some(Self::Music),
            "todo" => Some(Self::Todo),
            "clipboard" | "clip" => Some(Self::Clipboard),
            "ai" => Some(Self::Ai),
            "notes" => Some(Self::Notes),
            "controls" => Some(Self::Controls),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            PanelId::Music => "Music",
            PanelId::Todo => "Todo",
            PanelId::Clipboard => "Clipboard",
            PanelId::Ai => "AI",
            PanelId::Notes => "Notes",
            PanelId::Controls => "Controls",
        }
    }
}

pub struct DrawCtx<'a> {
    pub theme: &'a Theme,
    pub media: &'a MediaState,
    pub art: Option<&'a Arc<AlbumArt>>,
    #[allow(dead_code)]
    pub niri: &'a NiriState,
    pub controls: &'a ControlsState,
    pub wave_phase: f32,
}
