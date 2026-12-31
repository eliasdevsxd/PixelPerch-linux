//! Music panel: MPRIS playback status, crisp vector controls, and animated wave progress.

use crate::config::Rgba;
use crate::curves::wave_points;
use crate::painter::{Action, Align, Painter, RectF, TextStyle};
use crate::panels::DrawCtx;

const ICON_PREV: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M6 6v12M18 6l-8.5 6L18 18V6z" fill="currentColor" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"/></svg>"#;
const ICON_NEXT: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M18 6v12M6 6l8.5 6L6 18V6z" fill="currentColor" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round" stroke-linecap="round"/></svg>"#;
const ICON_PLAY: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M8 5.5v13l10.5-6.5L8 5.5z" fill="currentColor" stroke="currentColor" stroke-width="1.5" stroke-linejoin="round"/></svg>"#;
const ICON_PAUSE: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><rect x="6.5" y="5.5" width="4" height="13" rx="1.2" fill="currentColor"/><rect x="13.5" y="5.5" width="4" height="13" rx="1.2" fill="currentColor"/></svg>"#;
const ICON_NOTE: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><path d="M9 17.5a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0Zm0 0V6.5l10-2v11" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/><circle cx="16.5" cy="15.5" r="2.5" stroke="currentColor" stroke-width="2"/></svg>"#;

pub fn draw(p: &mut Painter, area: RectF, ctx: &DrawCtx) {
    let t = ctx.theme;
    let media = ctx.media;

    // Album cover art (or music note badge fallback) on the left
    let art_rect = RectF::new(area.x + 18.0, area.y + 14.0, 92.0, 92.0);
    if let Some(art) = ctx.art.filter(|a| a.url == media.art_url && !media.art_url.is_empty()) {
        p.image_rounded(
            art_rect,
            20.0,
            &art.url,
            art.width,
            art.height,
            &art.premul_rgba,
        );
        p.stroke_round_rect(art_rect, 20.0, 1.0, t.border);
    } else {
        p.fill_round_rect(art_rect, 20.0, t.surface);
        p.stroke_round_rect(art_rect, 20.0, 1.0, t.border);

        let note_color = if media.playing { t.accent } else { t.subtext };
        p.fill_circle(art_rect.x + 46.0, art_rect.y + 46.0, 22.0, t.surface);
        let icon_art = RectF::new(art_rect.x + 31.0, art_rect.y + 31.0, 30.0, 30.0);
        p.svg(icon_art, "music-note", ICON_NOTE, Some(note_color));
    }

    let text_x = art_rect.x + art_rect.w + 18.0;
    let text_w = (area.x + area.w - 18.0 - text_x).max(60.0);

    let title = if media.has_media() {
        media.title.as_str()
    } else {
        "Nothing playing"
    };
    let artist = if media.has_media() {
        if media.artist.is_empty() {
            "MPRIS Player"
        } else {
            media.artist.as_str()
        }
    } else {
        "Play audio in any MPRIS app (Spotify, browser, mpv...)"
    };

    p.text(
        RectF::new(text_x, area.y + 16.0, text_w, 26.0),
        title,
        TextStyle {
            size: 16.0,
            weight: 600,
            color: t.text,
            align: Align::Left,
            ..Default::default()
        },
    );
    p.text(
        RectF::new(text_x, area.y + 44.0, text_w, 20.0),
        artist,
        TextStyle {
            size: 13.0,
            weight: 400,
            color: t.subtext,
            align: Align::Left,
            ..Default::default()
        },
    );

    // Vector transport controls row
    let ctrl_y = area.y + 74.0;
    let side_w = 36.0;
    let play_w = 46.0;
    let btn_h = 32.0;

    let prev_r = RectF::new(text_x, ctrl_y, side_w, btn_h);
    let play_r = RectF::new(text_x + side_w + 10.0, ctrl_y, play_w, btn_h);
    let next_r = RectF::new(text_x + side_w + 10.0 + play_w + 10.0, ctrl_y, side_w, btn_h);

    p.fill_round_rect(prev_r, 12.0, t.surface);
    p.stroke_round_rect(prev_r, 12.0, 1.0, t.border);
    p.svg(
        RectF::new(prev_r.x + 10.0, prev_r.y + 8.0, 16.0, 16.0),
        "music-prev",
        ICON_PREV,
        Some(t.text),
    );
    p.push_hit(prev_r, Action::MusicPrev);

    let play_bg = if media.playing { t.accent } else { t.surface };
    let play_fg = if media.playing {
        Rgba(0x10, 0x12, 0x14, t.text.3)
    } else {
        t.text
    };
    p.fill_round_rect(play_r, 14.0, play_bg);
    if !media.playing {
        p.stroke_round_rect(play_r, 14.0, 1.0, t.border);
    }
    p.svg(
        RectF::new(play_r.x + 14.0, play_r.y + 7.0, 18.0, 18.0),
        if media.playing { "music-pause" } else { "music-play" },
        if media.playing { ICON_PAUSE } else { ICON_PLAY },
        Some(play_fg),
    );
    p.push_hit(play_r, Action::MusicToggle);

    p.fill_round_rect(next_r, 12.0, t.surface);
    p.stroke_round_rect(next_r, 12.0, 1.0, t.border);
    p.svg(
        RectF::new(next_r.x + 10.0, next_r.y + 8.0, 16.0, 16.0),
        "music-next",
        ICON_NEXT,
        Some(t.text),
    );
    p.push_hit(next_r, Action::MusicNext);

    // Animated wave progress bar along the bottom with clean timestamps below
    let bar_x0 = area.x + 20.0;
    let bar_x1 = area.x + area.w - 20.0;
    let bar_y = area.y + area.h - 42.0;
    let progress = if media.has_media() {
        media.progress().max(0.03)
    } else {
        0.0
    };
    let split_x = bar_x0 + (bar_x1 - bar_x0) * progress;

    p.line(split_x.max(bar_x0), bar_y, bar_x1, bar_y, 2.5, t.border);

    if progress > 0.0 {
        let amp = if media.playing { 3.0 } else { 0.0 };
        let pts = wave_points(bar_x0, split_x, bar_y, amp, 22.0, ctx.wave_phase, 10.0);
        p.stroke_polyline(&pts, 2.5, t.accent);
        p.fill_circle(split_x, bar_y, 4.5, t.text);
    }

    if media.length_us > 0 {
        let pos_s = (media.position_us / 1_000_000).max(0);
        let len_s = (media.length_us / 1_000_000).max(0);
        let pos_str = format!("{}:{:02}", pos_s / 60, pos_s % 60);
        let len_str = format!("{}:{:02}", len_s / 60, len_s % 60);
        let time_y = bar_y + 10.0;
        p.text(
            RectF::new(bar_x0, time_y, 70.0, 16.0),
            &pos_str,
            TextStyle {
                size: 11.0,
                color: t.subtext,
                align: Align::Left,
                mono: true,
                ..Default::default()
            },
        );
        p.text(
            RectF::new(bar_x1 - 70.0, time_y, 70.0, 16.0),
            &len_str,
            TextStyle {
                size: 11.0,
                color: t.subtext,
                align: Align::Right,
                mono: true,
                ..Default::default()
            },
        );
    }
}
