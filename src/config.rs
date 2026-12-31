//! Configuration types, defaults, theme presets, and XDG TOML live-reload.

use std::fs;
use std::path::PathBuf;
use std::time::SystemTime;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::panels::PanelId;

/// An RGBA colour (`#RRGGBB` or `#RRGGBBAA` in TOML).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rgba(pub u8, pub u8, pub u8, pub u8);

impl Rgba {
    pub fn parse(s: &str) -> Option<Self> {
        let hex = s.strip_prefix('#')?;
        if !hex.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&hex[i..i + 2], 16).ok();
        match hex.len() {
            6 => Some(Self(byte(0)?, byte(2)?, byte(4)?, 0xFF)),
            8 => Some(Self(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => None,
        }
    }

    #[allow(dead_code)]
    pub fn with_alpha(self, a: u8) -> Self {
        Self(self.0, self.1, self.2, a)
    }

    pub fn scale_alpha(self, factor: f32) -> Self {
        let a = (f32::from(self.3) * factor.clamp(0.0, 1.0)).round() as u8;
        Self(self.0, self.1, self.2, a)
    }

    pub fn to_skia(self) -> tiny_skia::Color {
        tiny_skia::Color::from_rgba8(self.0, self.1, self.2, self.3)
    }

    pub fn to_cosmic(self) -> cosmic_text::Color {
        cosmic_text::Color::rgba(self.0, self.1, self.2, self.3)
    }
}

impl Serialize for Rgba {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("#{:02X}{:02X}{:02X}{:02X}", self.0, self.1, self.2, self.3))
    }
}

impl<'de> Deserialize<'de> for Rgba {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        Rgba::parse(&s).ok_or_else(|| {
            serde::de::Error::custom(format!("invalid colour {s:?}, expected \"#RRGGBB\" or \"#RRGGBBAA\""))
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Floating,
    #[default]
    Hanging,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum OpenOn {
    Hover,
    #[default]
    Click,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Idle {
    #[default]
    Clock,
    Line,
    Pill,
    Hidden,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ClockDate {
    None,
    Weekday,
    #[default]
    Day,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct IslandCfg {
    pub shape: Shape,
    pub collapsed_w: f32,
    pub collapsed_h: f32,
    pub expanded_w: f32,
    pub expanded_h: f32,
    pub radius_collapsed: f32,
    pub radius_expanded: f32,
    pub shoulder_w: f32,
    pub top_offset: f32,
    pub hover_delay_ms: u64,
    pub collapse_delay_ms: u64,
    pub open_on: OpenOn,
    pub idle: Idle,
    pub clock_date: ClockDate,
    pub hide_in_fullscreen: bool,
    pub slim_w: f32,
    pub slim_h: f32,
    pub pace: f32,
    pub tabs: Vec<String>,
}

impl Default for IslandCfg {
    fn default() -> Self {
        Self {
            shape: Shape::Hanging,
            collapsed_w: 200.0,
            collapsed_h: 34.0,
            expanded_w: 560.0,
            expanded_h: 264.0,
            radius_collapsed: 17.0,
            radius_expanded: 28.0,
            shoulder_w: 12.0,
            top_offset: 8.0,
            hover_delay_ms: 180,
            collapse_delay_ms: 350,
            open_on: OpenOn::Click,
            idle: Idle::Clock,
            clock_date: ClockDate::Day,
            hide_in_fullscreen: true,
            slim_w: 120.0,
            slim_h: 5.0,
            pace: 1.0,
            tabs: PanelId::ALL
                .iter()
                .map(|p| p.config_name().to_string())
                .collect(),
        }
    }
}

impl IslandCfg {
    pub fn enabled_tabs(&self) -> Vec<PanelId> {
        let mut out: Vec<PanelId> = self
            .tabs
            .iter()
            .filter_map(|name| PanelId::from_config_name(name))
            .collect();
        if out.is_empty() {
            out = PanelId::ALL.to_vec();
        }
        out
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Theme {
    pub background: Rgba,
    pub surface: Rgba,
    pub border: Rgba,
    pub text: Rgba,
    pub subtext: Rgba,
    pub accent: Rgba,
}

impl Default for Theme {
    fn default() -> Self {
        Self::preset("Obsidian")
    }
}

impl Theme {
    #[allow(dead_code)]
    pub const PRESET_NAMES: [&'static str; 6] = [
        "Obsidian",
        "Midnight",
        "Mocha",
        "Nord",
        "Rose",
        "Frost",
    ];

    pub fn preset(name: &str) -> Self {
        match name {
            "Midnight" => Self {
                background: Rgba(0x0E, 0x13, 0x20, 0xEE),
                surface: Rgba(0xFF, 0xFF, 0xFF, 0x14),
                border: Rgba(0x7A, 0xA2, 0xF7, 0x33),
                text: Rgba(0xE8, 0xEE, 0xFF, 0xFF),
                subtext: Rgba(0x9C, 0xAE, 0xD6, 0xB8),
                accent: Rgba(0x7A, 0xA2, 0xF7, 0xFF),
            },
            "Mocha" => Self {
                background: Rgba(0x1E, 0x1E, 0x2E, 0xF0),
                surface: Rgba(0xCD, 0xD6, 0xF4, 0x14),
                border: Rgba(0xCB, 0xA6, 0xF7, 0x33),
                text: Rgba(0xCD, 0xD6, 0xF4, 0xFF),
                subtext: Rgba(0xA6, 0xAD, 0xC8, 0xCC),
                accent: Rgba(0xCB, 0xA6, 0xF7, 0xFF),
            },
            "Nord" => Self {
                background: Rgba(0x2E, 0x34, 0x40, 0xF0),
                surface: Rgba(0xEC, 0xEF, 0xF4, 0x14),
                border: Rgba(0x88, 0xC0, 0xD0, 0x33),
                text: Rgba(0xEC, 0xEF, 0xF4, 0xFF),
                subtext: Rgba(0xD8, 0xDE, 0xE9, 0xAA),
                accent: Rgba(0x88, 0xC0, 0xD0, 0xFF),
            },
            "Rose" => Self {
                background: Rgba(0x19, 0x17, 0x24, 0xF0),
                surface: Rgba(0xE0, 0xDE, 0xF4, 0x14),
                border: Rgba(0xEB, 0xBC, 0xBA, 0x38),
                text: Rgba(0xE0, 0xDE, 0xF4, 0xFF),
                subtext: Rgba(0x90, 0x8C, 0xAA, 0xCC),
                accent: Rgba(0xEB, 0xBC, 0xBA, 0xFF),
            },
            "Frost" => Self {
                background: Rgba(0xF2, 0xF4, 0xF8, 0xEC),
                surface: Rgba(0x14, 0x16, 0x1C, 0x12),
                border: Rgba(0x14, 0x16, 0x1C, 0x24),
                text: Rgba(0x16, 0x18, 0x1E, 0xFF),
                subtext: Rgba(0x16, 0x18, 0x1E, 0x99),
                accent: Rgba(0x0A, 0x84, 0xFF, 0xFF),
            },
            _ => Self {
                background: Rgba(0x14, 0x14, 0x17, 0xEA),
                surface: Rgba(0xFF, 0xFF, 0xFF, 0x14),
                border: Rgba(0xFF, 0xFF, 0xFF, 0x22),
                text: Rgba(0xFF, 0xFF, 0xFF, 0xFF),
                subtext: Rgba(0xFF, 0xFF, 0xFF, 0x99),
                accent: Rgba(0x2B, 0xE4, 0xEA, 0xFF),
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomAi {
    pub name: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AiCfg {
    pub hidden: Vec<String>,
    pub custom: Vec<CustomAi>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Config {
    pub island: IslandCfg,
    pub theme: Theme,
    pub ai: AiCfg,
}

impl Config {
    pub fn config_path() -> PathBuf {
        dirs::config_dir()
            .unwrap_or_else(|| PathBuf::from(".config"))
            .join("pixelperch")
            .join("config.toml")
    }

    pub fn data_dir() -> PathBuf {
        dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from(".local/share"))
            .join("pixelperch")
    }

    pub fn modified_time() -> Option<SystemTime> {
        fs::metadata(Self::config_path()).ok()?.modified().ok()
    }

    pub fn reload_if_changed(&mut self, last_mtime: &mut Option<SystemTime>) -> bool {
        let mtime = Self::modified_time();
        if mtime.is_some() && mtime != *last_mtime {
            if let Ok(raw) = fs::read_to_string(Self::config_path()) {
                if let Ok(parsed) = toml::from_str::<Config>(&raw) {
                    *self = parsed;
                    *last_mtime = mtime;
                    return true;
                }
            }
            *last_mtime = mtime;
        }
        false
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let Ok(raw) = fs::read_to_string(&path) else {
            let cfg = Self::default();
            let _ = cfg.save();
            return cfg;
        };
        toml::from_str(&raw).unwrap_or_default()
    }

    pub fn save(&self) -> Result<(), String> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let body = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        let header = "# PixelPerch configuration (edits reload live)\n\
                      # shape = \"hanging\" | \"floating\"\n\
                      # open_on = \"hover\" | \"click\"\n\
                      # idle = \"clock\" | \"line\" | \"pill\" | \"hidden\"\n\
                      # clock_date = \"none\" | \"weekday\" | \"day\"\n\
                      # tabs = [\"music\", \"todo\", \"ai\", \"notes\", \"controls\"]\n\
                      # Colours use \"#RRGGBB\" or \"#RRGGBBAA\"\n\n";
        fs::write(&path, format!("{header}{body}")).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hex_colours() {
        assert_eq!(Rgba::parse("#2BE4EA"), Some(Rgba(0x2B, 0xE4, 0xEA, 0xFF)));
        assert_eq!(Rgba::parse("#1C1C1E80"), Some(Rgba(0x1C, 0x1C, 0x1E, 0x80)));
        assert_eq!(Rgba::parse("2BE4EA"), None);
    }

    #[test]
    fn roundtrips_default_toml() {
        let cfg = Config::default();
        let text = toml::to_string_pretty(&cfg).unwrap();
        let parsed: Config = toml::from_str(&text).unwrap();
        assert_eq!(parsed.island.collapsed_w, cfg.island.collapsed_w);
        assert_eq!(parsed.theme.accent, cfg.theme.accent);
        assert_eq!(parsed.island.enabled_tabs(), PanelId::ALL.to_vec());
    }
}
