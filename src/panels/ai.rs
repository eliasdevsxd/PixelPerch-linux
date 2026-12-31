//! Customizable AI quick-launch panel using bundled brand SVGs + user custom URLs.

use crate::config::AiCfg;
use crate::painter::{Action, Align, Painter, RectF, TextStyle};
use crate::panels::DrawCtx;

pub struct BuiltInAi {
    pub id: &'static str,
    pub name: &'static str,
    pub url: &'static str,
    pub svg: &'static [u8],
}

pub const BUILTIN_AIS: [BuiltInAi; 14] = [
    BuiltInAi {
        id: "chatgpt",
        name: "ChatGPT",
        url: "https://chatgpt.com/",
        svg: include_bytes!("../../assets/brands/chatgpt.svg"),
    },
    BuiltInAi {
        id: "claude",
        name: "Claude",
        url: "https://claude.ai/",
        svg: include_bytes!("../../assets/brands/claude.svg"),
    },
    BuiltInAi {
        id: "gemini",
        name: "Gemini",
        url: "https://gemini.google.com/",
        svg: include_bytes!("../../assets/brands/gemini.svg"),
    },
    BuiltInAi {
        id: "perplexity",
        name: "Perplexity",
        url: "https://www.perplexity.ai/",
        svg: include_bytes!("../../assets/brands/perplexity.svg"),
    },
    BuiltInAi {
        id: "copilot",
        name: "Copilot",
        url: "https://copilot.microsoft.com/",
        svg: include_bytes!("../../assets/brands/copilot.svg"),
    },
    BuiltInAi {
        id: "grok",
        name: "Grok",
        url: "https://grok.com/",
        svg: include_bytes!("../../assets/brands/grok.svg"),
    },
    BuiltInAi {
        id: "deepseek",
        name: "DeepSeek",
        url: "https://chat.deepseek.com/",
        svg: include_bytes!("../../assets/brands/deepseek.svg"),
    },
    BuiltInAi {
        id: "metaai",
        name: "Meta AI",
        url: "https://www.meta.ai/",
        svg: include_bytes!("../../assets/brands/metaai.svg"),
    },
    BuiltInAi {
        id: "mistral",
        name: "Mistral",
        url: "https://chat.mistral.ai/",
        svg: include_bytes!("../../assets/brands/mistral.svg"),
    },
    BuiltInAi {
        id: "qwen",
        name: "Qwen",
        url: "https://chat.qwen.ai/",
        svg: include_bytes!("../../assets/brands/qwen.svg"),
    },
    BuiltInAi {
        id: "kimi",
        name: "Kimi",
        url: "https://www.kimi.com/",
        svg: include_bytes!("../../assets/brands/kimi.svg"),
    },
    BuiltInAi {
        id: "notebooklm",
        name: "NotebookLM",
        url: "https://notebooklm.google.com/",
        svg: include_bytes!("../../assets/brands/notebooklm.svg"),
    },
    BuiltInAi {
        id: "poe",
        name: "Poe",
        url: "https://poe.com/",
        svg: include_bytes!("../../assets/brands/poe.svg"),
    },
    BuiltInAi {
        id: "huggingface",
        name: "HuggingChat",
        url: "https://huggingface.co/chat/",
        svg: include_bytes!("../../assets/brands/huggingface.svg"),
    },
];

const CUSTOM_ICON_SVG: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M12 3l2.2 5.3L19.5 10l-5.3 2.2L12 17.5l-2.2-5.3L4.5 10l5.3-1.7L12 3z" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round"/></svg>"#;

struct Tile<'a> {
    id: &'a str,
    name: &'a str,
    url: &'a str,
    svg: &'a [u8],
}

pub fn draw(p: &mut Painter, area: RectF, ctx: &DrawCtx, cfg: &AiCfg) {
    let t = ctx.theme;
    let mut tiles: Vec<Tile<'_>> = Vec::new();

    for entry in &BUILTIN_AIS {
        if !cfg
            .hidden
            .iter()
            .any(|h| h.eq_ignore_ascii_case(entry.id))
        {
            tiles.push(Tile {
                id: entry.id,
                name: entry.name,
                url: entry.url,
                svg: entry.svg,
            });
        }
    }
    for custom in &cfg.custom {
        if !custom.name.trim().is_empty() && !custom.url.trim().is_empty() {
            tiles.push(Tile {
                id: &custom.name,
                name: &custom.name,
                url: &custom.url,
                svg: CUSTOM_ICON_SVG,
            });
        }
    }

    if tiles.is_empty() {
        p.text(
            area,
            "All AI assistants hidden — enable them in Settings (⚙)",
            TextStyle {
                size: 13.0,
                color: t.subtext,
                align: Align::Center,
                ..Default::default()
            },
        );
        return;
    }

    let cols = 7usize;
    let pad_x = 14.0;
    let pad_y = 10.0;
    let gap = 8.0;
    let tile_w = (area.w - 2.0 * pad_x - gap * (cols - 1) as f32) / cols as f32;
    let tile_h = 72.0;

    for (i, entry) in tiles.iter().take(14).enumerate() {
        let row = i / cols;
        let col = i % cols;
        let x = area.x + pad_x + col as f32 * (tile_w + gap);
        let y = area.y + pad_y + row as f32 * (tile_h + gap);
        let rect = RectF::new(x, y, tile_w, tile_h);

        p.fill_round_rect(rect, 14.0, t.surface);
        p.stroke_round_rect(rect, 14.0, 1.0, t.border);

        let icon_size = 24.0;
        let icon_r = RectF::new(
            rect.x + (rect.w - icon_size) * 0.5,
            rect.y + 12.0,
            icon_size,
            icon_size,
        );
        p.svg(icon_r, entry.id, entry.svg, Some(t.text));

        p.text(
            RectF::new(rect.x + 2.0, rect.y + 42.0, rect.w - 4.0, 20.0),
            entry.name,
            TextStyle {
                size: 10.5,
                weight: 500,
                color: t.subtext,
                align: Align::Center,
                ..Default::default()
            },
        );
        p.push_hit(rect, Action::OpenUrl(entry.url.to_string()));
    }

    // Hint bar at the bottom to customize
    p.text(
        RectF::new(area.x + 16.0, area.y + area.h - 24.0, area.w - 32.0, 18.0),
        "Click any tile to open in browser • Customize in Settings (⚙)",
        TextStyle {
            size: 11.0,
            color: t.subtext,
            align: Align::Center,
            ..Default::default()
        },
    );
}
