//! Pure-Rust 2D drawing toolkit over `tiny-skia`, `cosmic-text`, and `resvg`.
//! Includes a glyph/pixmap cache for text and SVGs so redraws take < 1 ms.

use std::collections::HashMap;

use cosmic_text::{
    Align as CosmicAlign, Attrs, Buffer, Family, FontSystem, Metrics, Shaping, SwashCache, Weight,
    Wrap,
};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Mask, Paint, Path, PathBuilder, Pixmap, PixmapPaint, Rect,
    Stroke, Transform,
};

use crate::config::Rgba;
use crate::curves::Point;
use crate::panels::PanelId;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct RectF {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl RectF {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn inset(&self, d: f32) -> Self {
        Self {
            x: self.x + d,
            y: self.y + d,
            w: (self.w - 2.0 * d).max(0.0),
            h: (self.h - 2.0 * d).max(0.0),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub enum Align {
    #[default]
    Left,
    Center,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextStyle {
    pub size: f32,
    pub weight: u16,
    pub color: Rgba,
    pub align: Align,
    pub wrap: bool,
    pub mono: bool,
}

impl Default for TextStyle {
    fn default() -> Self {
        Self {
            size: 13.0,
            weight: 400,
            color: Rgba(0xFF, 0xFF, 0xFF, 0xFF),
            align: Align::Left,
            wrap: false,
            mono: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    OpenIsland,
    SelectTab(PanelId),
    OpenSettings,
    // Music
    MusicPrev,
    MusicToggle,
    MusicNext,
    // AI
    OpenUrl(String),
    // Notes
    FocusNotes,
    ClearNotes,
    // Todo
    FocusTodoInput,
    ToggleTodo(usize),
    DeleteTodo(usize),
    ClearDoneTodos,
    // Clipboard
    CopyClip(usize),
    DeleteClip(usize),
    ClearClips,
    // Quick Controls
    VolDown,
    VolUp,
    VolMute,
    BrightDown,
    BrightUp,
    ToggleWifi,
    ToggleBluetooth,
}

#[derive(Clone, Debug)]
pub struct HitRegion {
    pub rect: RectF,
    pub action: Action,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct TextCacheKey {
    text: String,
    w_px: u32,
    h_px: u32,
    size_tenths: u32,
    weight: u16,
    color: Rgba,
    align: Align,
    wrap: bool,
    mono: bool,
}

pub struct RenderResources {
    pub font_system: FontSystem,
    pub swash_cache: SwashCache,
    pub svg_cache: HashMap<String, Option<Pixmap>>,
    text_cache: HashMap<TextCacheKey, Option<Pixmap>>,
}

impl RenderResources {
    pub fn new() -> Self {
        Self {
            font_system: FontSystem::new(),
            swash_cache: SwashCache::new(),
            svg_cache: HashMap::new(),
            text_cache: HashMap::new(),
        }
    }
}

pub struct Painter<'a> {
    pub pixmap: &'a mut Pixmap,
    pub res: &'a mut RenderResources,
    pub scale: f32,
    pub hits: Vec<HitRegion>,
}

impl<'a> Painter<'a> {
    pub fn new(pixmap: &'a mut Pixmap, res: &'a mut RenderResources, scale: f32) -> Self {
        Self {
            pixmap,
            res,
            scale: scale.max(1.0),
            hits: Vec::new(),
        }
    }

    pub fn push_hit(&mut self, rect: RectF, action: Action) {
        self.hits.push(HitRegion { rect, action });
    }

    fn make_paint(color: Rgba) -> Paint<'static> {
        let mut paint = Paint::default();
        paint.set_color(color.to_skia());
        paint.anti_alias = true;
        paint
    }

    fn rounded_rect_path(&self, r: RectF, radius: f32) -> Option<Path> {
        let s = self.scale;
        let x = r.x * s;
        let y = r.y * s;
        let w = (r.w * s).max(0.0);
        let h = (r.h * s).max(0.0);
        if w <= 0.0 || h <= 0.0 {
            return None;
        }
        let rad = (radius * s).min(w / 2.0).min(h / 2.0).max(0.0);
        if rad <= 0.01 {
            let rect = Rect::from_xywh(x, y, w, h)?;
            let mut pb = PathBuilder::new();
            pb.push_rect(rect);
            return pb.finish();
        }
        let k = 0.5522848 * rad;
        let mut pb = PathBuilder::new();
        pb.move_to(x + rad, y);
        pb.line_to(x + w - rad, y);
        pb.cubic_to(x + w - rad + k, y, x + w, y + rad - k, x + w, y + rad);
        pb.line_to(x + w, y + h - rad);
        pb.cubic_to(
            x + w,
            y + h - rad + k,
            x + w - rad + k,
            y + h,
            x + w - rad,
            y + h,
        );
        pb.line_to(x + rad, y + h);
        pb.cubic_to(x + rad - k, y + h, x, y + h - rad + k, x, y + h - rad);
        pb.line_to(x, y + rad);
        pb.cubic_to(x, y + rad - k, x + rad - k, y, x + rad, y);
        pb.close();
        pb.finish()
    }

    pub fn fill_round_rect(&mut self, rect: RectF, radius: f32, color: Rgba) {
        if color.3 == 0 {
            return;
        }
        if let Some(path) = self.rounded_rect_path(rect, radius) {
            let paint = Self::make_paint(color);
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    pub fn stroke_round_rect(&mut self, rect: RectF, radius: f32, width: f32, color: Rgba) {
        if color.3 == 0 || width <= 0.0 {
            return;
        }
        if let Some(path) = self.rounded_rect_path(rect, radius) {
            let paint = Self::make_paint(color);
            let stroke = Stroke {
                width: width * self.scale,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            self.pixmap
                .stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    pub fn fill_circle(&mut self, cx: f32, cy: f32, r: f32, color: Rgba) {
        if color.3 == 0 || r <= 0.0 {
            return;
        }
        let s = self.scale;
        if let Some(path) = PathBuilder::from_circle(cx * s, cy * s, r * s) {
            let paint = Self::make_paint(color);
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    pub fn fill_polygon(&mut self, pts: &[Point], ox: f32, oy: f32, color: Rgba) {
        if color.3 == 0 || pts.len() < 3 {
            return;
        }
        let s = self.scale;
        let mut pb = PathBuilder::new();
        pb.move_to((ox + pts[0].x) * s, (oy + pts[0].y) * s);
        for p in &pts[1..] {
            pb.line_to((ox + p.x) * s, (oy + p.y) * s);
        }
        pb.close();
        if let Some(path) = pb.finish() {
            let paint = Self::make_paint(color);
            self.pixmap.fill_path(
                &path,
                &paint,
                FillRule::Winding,
                Transform::identity(),
                None,
            );
        }
    }

    pub fn stroke_polyline(&mut self, pts: &[Point], width: f32, color: Rgba) {
        if color.3 == 0 || pts.len() < 2 {
            return;
        }
        let s = self.scale;
        let mut pb = PathBuilder::new();
        pb.move_to(pts[0].x * s, pts[0].y * s);
        for p in &pts[1..] {
            pb.line_to(p.x * s, p.y * s);
        }
        if let Some(path) = pb.finish() {
            let paint = Self::make_paint(color);
            let stroke = Stroke {
                width: width * s,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Stroke::default()
            };
            self.pixmap
                .stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Rgba) {
        self.stroke_polyline(&[Point { x: x0, y: y0 }, Point { x: x1, y: y1 }], width, color);
    }

    pub fn text(&mut self, rect: RectF, text: &str, style: TextStyle) {
        if style.color.3 == 0 || rect.w <= 1.0 || rect.h <= 1.0 || text.is_empty() {
            return;
        }
        let s = self.scale;
        let w_px = (rect.w * s).round().max(1.0) as u32;
        let h_px = (rect.h * s).round().max(1.0) as u32;

        let key = TextCacheKey {
            text: text.to_string(),
            w_px,
            h_px,
            size_tenths: (style.size * s * 10.0).round() as u32,
            weight: style.weight,
            color: style.color,
            align: style.align,
            wrap: style.wrap,
            mono: style.mono,
        };

        if !self.res.text_cache.contains_key(&key) {
            if self.res.text_cache.len() > 256 {
                self.res.text_cache.clear();
            }
            let rendered = rasterize_text(
                &mut self.res.font_system,
                &mut self.res.swash_cache,
                text,
                w_px,
                h_px,
                s,
                style,
            );
            self.res.text_cache.insert(key.clone(), rendered);
        }

        if let Some(Some(text_pm)) = self.res.text_cache.get(&key) {
            let paint = PixmapPaint::default();
            self.pixmap.draw_pixmap(
                (rect.x * s).round() as i32,
                (rect.y * s).round() as i32,
                text_pm.as_ref(),
                &paint,
                Transform::identity(),
                None,
            );
        }
    }

    pub fn svg(&mut self, rect: RectF, key: &str, bytes: &[u8], tint: Option<Rgba>) {
        let s = self.scale;
        let w = (rect.w * s).round().max(1.0) as u32;
        let h = (rect.h * s).round().max(1.0) as u32;
        let cache_key = if let Some(t) = tint {
            format!("{key}:{w}x{h}:{:02x}{:02x}{:02x}{:02x}", t.0, t.1, t.2, t.3)
        } else {
            format!("{key}:{w}x{h}")
        };

        if !self.res.svg_cache.contains_key(&cache_key) {
            if self.res.svg_cache.len() > 256 {
                self.res.svg_cache.clear();
            }
            let rendered = rasterize_svg(bytes, w, h, tint);
            self.res.svg_cache.insert(cache_key.clone(), rendered);
        }

        if let Some(Some(icon_pm)) = self.res.svg_cache.get(&cache_key) {
            let paint = PixmapPaint::default();
            self.pixmap.draw_pixmap(
                (rect.x * s).round() as i32,
                (rect.y * s).round() as i32,
                icon_pm.as_ref(),
                &paint,
                Transform::identity(),
                None,
            );
        }
    }

    pub fn image_rounded(
        &mut self,
        rect: RectF,
        radius: f32,
        key: &str,
        src_w: u32,
        src_h: u32,
        premul_rgba: &[u8],
    ) {
        let s = self.scale;
        let w = (rect.w * s).round().max(1.0) as u32;
        let h = (rect.h * s).round().max(1.0) as u32;
        let r_px = (radius * s).round() as u32;
        let cache_key = format!("img:{key}:{w}x{h}:r{r_px}");

        if !self.res.svg_cache.contains_key(&cache_key) {
            if self.res.svg_cache.len() > 256 {
                self.res.svg_cache.clear();
            }
            let rendered = make_rounded_image(w, h, radius * s, src_w, src_h, premul_rgba);
            self.res.svg_cache.insert(cache_key.clone(), rendered);
        }

        if let Some(Some(img_pm)) = self.res.svg_cache.get(&cache_key) {
            let paint = PixmapPaint::default();
            self.pixmap.draw_pixmap(
                (rect.x * s).round() as i32,
                (rect.y * s).round() as i32,
                img_pm.as_ref(),
                &paint,
                Transform::identity(),
                None,
            );
        }
    }
}

fn make_rounded_image(
    w: u32,
    h: u32,
    radius_px: f32,
    src_w: u32,
    src_h: u32,
    premul_rgba: &[u8],
) -> Option<Pixmap> {
    let src = tiny_skia::PixmapRef::from_bytes(premul_rgba, src_w, src_h)?;
    let mut dst = Pixmap::new(w, h)?;

    let tf = Transform::from_scale(w as f32 / src_w as f32, h as f32 / src_h as f32);
    let paint = PixmapPaint {
        quality: tiny_skia::FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    dst.draw_pixmap(0, 0, src, &paint, tf, None);

    // Clip to rounded rectangle via an anti-aliased Mask.
    let rad = radius_px.min(w as f32 * 0.5).min(h as f32 * 0.5);
    if rad > 0.5 {
        let k = 0.5522848 * rad;
        let wf = w as f32;
        let hf = h as f32;
        let mut pb = PathBuilder::new();
        pb.move_to(rad, 0.0);
        pb.line_to(wf - rad, 0.0);
        pb.cubic_to(wf - rad + k, 0.0, wf, rad - k, wf, rad);
        pb.line_to(wf, hf - rad);
        pb.cubic_to(wf, hf - rad + k, wf - rad + k, hf, wf - rad, hf);
        pb.line_to(rad, hf);
        pb.cubic_to(rad - k, hf, 0.0, hf - rad + k, 0.0, hf - rad);
        pb.line_to(0.0, rad);
        pb.cubic_to(0.0, rad - k, rad - k, 0.0, rad, 0.0);
        pb.close();
        if let Some(path) = pb.finish() {
            if let Some(mut mask) = Mask::new(w, h) {
                mask.fill_path(&path, FillRule::Winding, true, Transform::identity());
                dst.apply_mask(&mask);
            }
        }
    }

    Some(dst)
}

fn rasterize_text(
    font_system: &mut FontSystem,
    swash_cache: &mut SwashCache,
    text: &str,
    w_px: u32,
    h_px: u32,
    scale: f32,
    style: TextStyle,
) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w_px, h_px)?;
    let font_px = style.size * scale;
    let line_h = (style.size * 1.32) * scale;
    let mut buffer = Buffer::new(font_system, Metrics::new(font_px, line_h));
    buffer.set_size(font_system, Some(w_px as f32), Some(h_px as f32));
    buffer.set_wrap(
        font_system,
        if style.wrap { Wrap::WordOrGlyph } else { Wrap::None },
    );

    let family = if style.mono {
        Family::Monospace
    } else {
        Family::SansSerif
    };
    let attrs = Attrs::new().family(family).weight(Weight(style.weight));
    let align = match style.align {
        Align::Left => Some(CosmicAlign::Left),
        Align::Center => Some(CosmicAlign::Center),
        Align::Right => Some(CosmicAlign::Right),
    };
    buffer.set_text(font_system, text, attrs, Shaping::Advanced);
    for line in buffer.lines.iter_mut() {
        line.set_align(align);
    }
    buffer.shape_until_scroll(font_system, false);

    let total_lines = buffer.layout_runs().count().max(1) as f32;
    let text_h = total_lines * line_h;
    let y_off = if !style.wrap {
        ((h_px as f32 - text_h) * 0.5).max(0.0)
    } else {
        0.0
    };
    let oy = y_off.round() as i32;
    let pm_w = w_px as i32;
    let pm_h = h_px as i32;
    let pixels = pm.data_mut();

    buffer.draw(
        font_system,
        swash_cache,
        style.color.to_cosmic(),
        |gx, gy, gw, gh, c| {
            let a = c.a();
            if a == 0 || gw == 0 || gh == 0 {
                return;
            }
            let py = oy + gy;
            if gx < 0 || py < 0 || gx >= pm_w || py >= pm_h {
                return;
            }
            let idx = ((py * pm_w + gx) * 4) as usize;
            blend_premul_pixel(&mut pixels[idx..idx + 4], c.r(), c.g(), c.b(), a);
        },
    );
    Some(pm)
}

fn rasterize_svg(bytes: &[u8], w: u32, h: u32, tint: Option<Rgba>) -> Option<Pixmap> {
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(bytes, &opt).ok()?;
    let size = tree.size();
    if size.width() <= 0.0 || size.height() <= 0.0 {
        return None;
    }
    let sx = w as f32 / size.width();
    let sy = h as f32 / size.height();
    let scale = sx.min(sy);
    let tx = (w as f32 - size.width() * scale) * 0.5;
    let ty = (h as f32 - size.height() * scale) * 0.5;
    let mut pm = Pixmap::new(w, h)?;
    let tf = Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, tf, &mut pm.as_mut());

    if let Some(t) = tint {
        for px in pm.data_mut().chunks_exact_mut(4) {
            let a = px[3];
            if a > 0 {
                let alpha = (u16::from(a) * u16::from(t.3) / 255) as u8;
                px[0] = (u16::from(t.0) * u16::from(alpha) / 255) as u8;
                px[1] = (u16::from(t.1) * u16::from(alpha) / 255) as u8;
                px[2] = (u16::from(t.2) * u16::from(alpha) / 255) as u8;
                px[3] = alpha;
            }
        }
    }
    Some(pm)
}

#[inline]
fn blend_premul_pixel(dst: &mut [u8], sr: u8, sg: u8, sb: u8, sa: u8) {
    let a = u16::from(sa);
    let inv = 255 - a;
    let sr_p = u16::from(sr) * a / 255;
    let sg_p = u16::from(sg) * a / 255;
    let sb_p = u16::from(sb) * a / 255;

    dst[0] = (sr_p + u16::from(dst[0]) * inv / 255).min(255) as u8;
    dst[1] = (sg_p + u16::from(dst[1]) * inv / 255).min(255) as u8;
    dst[2] = (sb_p + u16::from(dst[2]) * inv / 255).min(255) as u8;
    dst[3] = (a + u16::from(dst[3]) * inv / 255).min(255) as u8;
}
