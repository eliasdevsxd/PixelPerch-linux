//! Core island state machine, animations, hit-testing, and rendering.

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant, SystemTime};

use chrono::Local;
use tiny_skia::Pixmap;

use crate::config::{ClockDate, Config, Idle, OpenOn, Rgba, Shape};
use crate::mpris::{AlbumArt, MediaCommand, MediaState};
use crate::niri::NiriState;
use crate::painter::{Action, Align, Painter, RectF, RenderResources, TextStyle};
use crate::panels::clipboard::ClipboardStore;
use crate::panels::controls::{ControlCmd, ControlsState};
use crate::panels::notes::NotesStore;
use crate::panels::todo::TodoStore;
use crate::panels::{self, DrawCtx, PanelId};
use crate::shoulder::shoulder_points;
use crate::spring::Spring;

const ICON_GEAR: &[u8] = br#"<svg viewBox="0 0 24 24" fill="none"><circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="1.8"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9c.26.6.77 1 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z" stroke="currentColor" stroke-width="1.6" stroke-linejoin="round"/></svg>"#;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum DictationState {
    #[default]
    Idle,
    Listening,
    Transcribing,
    Copied(String),
}

impl DictationState {
    fn status_path() -> PathBuf {
        let base = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/tmp"));
        base.join("pixelperch-dictate").join("status")
    }

    fn read_now() -> Self {
        let Ok(raw) = fs::read_to_string(Self::status_path()) else {
            return Self::Idle;
        };
        let s = raw.trim();
        if s == "listening" {
            Self::Listening
        } else if s == "transcribing" {
            Self::Transcribing
        } else if let Some(txt) = s.strip_prefix("copied:") {
            Self::Copied(txt.to_string())
        } else {
            Self::Idle
        }
    }
}

#[derive(Clone, Debug)]
pub enum AppEvent {
    NiriUpdated(NiriState),
    MediaUpdated(MediaState),
    ArtUpdated(Option<Arc<AlbumArt>>),
    ControlsUpdated(ControlsState),
    ClipboardItem(String),
}

pub struct App {
    pub cfg: Config,
    pub res: RenderResources,
    pub pixmap: Option<Pixmap>,
    pub scale: f32,

    pub niri: NiriState,
    pub media: MediaState,
    pub art: Option<Arc<AlbumArt>>,
    pub media_cmd: mpsc::Sender<MediaCommand>,
    pub controls: ControlsState,
    pub ctrl_cmd: mpsc::Sender<ControlCmd>,
    pub notes: NotesStore,
    pub todo: TodoStore,
    pub clipboard: ClipboardStore,
    pub dictation: DictationState,

    pub expanded: bool,
    pub hovered: bool,
    pub hover_since: Option<Instant>,
    pub leave_since: Option<Instant>,
    pub active_tab: PanelId,

    pub w_spring: Spring,
    pub h_spring: Spring,
    pub r_spring: Spring,
    pub tab_dot_spring: Spring,
    pub wave_phase: f32,
    pub eq_phase: f32,

    pub hits: Vec<crate::painter::HitRegion>,
    pub dirty: bool,
    pub last_tick: Instant,
    pub last_minute: u32,
    pub last_cfg_check: Instant,
    pub last_cfg_mtime: Option<SystemTime>,
}

impl App {
    pub fn new(
        cfg: Config,
        media_cmd: mpsc::Sender<MediaCommand>,
        ctrl_cmd: mpsc::Sender<ControlCmd>,
    ) -> Self {
        let w = cfg.island.collapsed_w;
        let h = cfg.island.collapsed_h;
        let r = cfg.island.radius_collapsed;
        let now = Instant::now();
        let last_cfg_mtime = Config::modified_time();
        let active_tab = cfg
            .island
            .enabled_tabs()
            .into_iter()
            .next()
            .unwrap_or(PanelId::Music);
        Self {
            cfg,
            res: RenderResources::new(),
            pixmap: None,
            scale: 1.0,
            niri: NiriState::default(),
            media: MediaState::default(),
            art: None,
            media_cmd,
            controls: ControlsState::default(),
            ctrl_cmd,
            notes: NotesStore::load(),
            todo: TodoStore::load(),
            clipboard: ClipboardStore::load(),
            dictation: DictationState::Idle,
            expanded: false,
            hovered: false,
            hover_since: None,
            leave_since: None,
            active_tab,
            w_spring: Spring::new(w, 24.0, 0.82),
            h_spring: Spring::new(h, 24.0, 0.82),
            r_spring: Spring::new(r, 24.0, 0.82),
            tab_dot_spring: Spring::new(0.0, 26.0, 0.85),
            wave_phase: 0.0,
            eq_phase: 0.0,
            hits: Vec::new(),
            dirty: true,
            last_tick: now,
            last_minute: 99,
            last_cfg_check: now,
            last_cfg_mtime,
        }
    }

    pub fn frame_size(&self) -> (u32, u32) {
        let sh = self.shoulder_w() * 2.0;
        let w = (self.cfg.island.expanded_w + sh).ceil() as u32;
        let h = (self.cfg.island.expanded_h + self.cfg.island.top_offset).ceil() as u32;
        (w.max(584), h.max(272))
    }

    fn shoulder_w(&self) -> f32 {
        match self.cfg.island.shape {
            Shape::Hanging => self.cfg.island.shoulder_w,
            Shape::Floating => 0.0,
        }
    }

    fn is_slim(&self) -> bool {
        !self.expanded
            && !self.hovered
            && self.dictation == DictationState::Idle
            && self.niri.fullscreen_active
            && self.cfg.island.hide_in_fullscreen
    }

    fn target_geometry(&self) -> (f32, f32, f32) {
        let ic = &self.cfg.island;
        let sh = self.shoulder_w() * 2.0;
        if self.expanded {
            return (ic.expanded_w + sh, ic.expanded_h, ic.radius_expanded);
        }
        if self.dictation != DictationState::Idle {
            return ((270.0 + sh).min(ic.expanded_w + sh), ic.collapsed_h, ic.radius_collapsed);
        }
        if self.is_slim() {
            return (ic.slim_w, ic.slim_h, ic.slim_h * 0.5);
        }
        if self.media.has_media() && self.media.playing {
            let w = (ic.collapsed_w + 112.0 + sh).min(ic.expanded_w + sh);
            return (w, ic.collapsed_h, ic.radius_collapsed);
        }
        (ic.collapsed_w + sh, ic.collapsed_h, ic.radius_collapsed)
    }

    pub fn current_island_rect(&self) -> RectF {
        let (fw, _) = self.frame_size();
        let w = self.w_spring.value.max(16.0);
        let h = self.h_spring.value.max(3.0);
        let y = match self.cfg.island.shape {
            Shape::Hanging => 0.0,
            Shape::Floating => {
                if self.is_slim() {
                    0.0
                } else {
                    self.cfg.island.top_offset
                }
            }
        };
        RectF::new((fw as f32 - w) * 0.5, y, w, h)
    }

    /// Enable `OnDemand` keyboard interactivity whenever expanded so clicking
    /// Notes or Todo inputs grants keyboard focus immediately on the first click.
    pub fn wants_keyboard(&self) -> bool {
        self.expanded
    }

    pub fn is_text_editing(&self) -> bool {
        self.expanded
            && ((self.active_tab == PanelId::Notes && self.notes.editing)
                || (self.active_tab == PanelId::Todo && self.todo.input_focused))
    }

    pub fn is_springing(&self) -> bool {
        !self.w_spring.is_settled()
            || !self.h_spring.is_settled()
            || !self.r_spring.is_settled()
            || !self.tab_dot_spring.is_settled()
    }

    pub fn is_animating(&self) -> bool {
        self.is_springing()
            || matches!(
                self.dictation,
                DictationState::Listening | DictationState::Transcribing
            )
            || (self.media.playing
                && ((self.expanded && self.active_tab == PanelId::Music) || !self.expanded))
    }

    pub fn handle_event(&mut self, ev: AppEvent) {
        match ev {
            AppEvent::NiriUpdated(st) => {
                if self.niri != st {
                    self.niri = st;
                    self.dirty = true;
                }
            }
            AppEvent::MediaUpdated(m) => {
                if self.media != m {
                    self.media = m;
                    self.dirty = true;
                }
            }
            AppEvent::ArtUpdated(art) => {
                self.art = art;
                self.dirty = true;
            }
            AppEvent::ControlsUpdated(c) => {
                if self.controls != c {
                    self.controls = c;
                    if self.expanded && self.active_tab == PanelId::Controls {
                        self.dirty = true;
                    }
                }
            }
            AppEvent::ClipboardItem(text) => {
                if self.clipboard.push(text)
                    && self.expanded
                    && self.active_tab == PanelId::Clipboard
                {
                    self.dirty = true;
                }
            }
        }
    }

    pub fn on_scroll(&mut self, delta: i32) {
        if self.expanded && self.active_tab == PanelId::Clipboard {
            self.clipboard.scroll_by(delta);
            self.dirty = true;
        }
    }

    pub fn on_pointer_enter(&mut self, x: f32, y: f32) {
        self.hovered = self.current_island_rect().contains(x, y);
        if self.hovered {
            self.leave_since = None;
            if !self.expanded
                && self.cfg.island.open_on == OpenOn::Hover
                && self.hover_since.is_none()
            {
                self.hover_since = Some(Instant::now());
            }
        }
        self.dirty = true;
    }

    pub fn on_pointer_move(&mut self, x: f32, y: f32) {
        let inside = self.current_island_rect().contains(x, y);
        if inside != self.hovered {
            self.hovered = inside;
            if inside {
                self.leave_since = None;
                if !self.expanded && self.cfg.island.open_on == OpenOn::Hover {
                    self.hover_since = Some(Instant::now());
                }
            } else {
                self.hover_since = None;
                if self.expanded && !self.is_text_editing() {
                    self.leave_since = Some(Instant::now());
                }
            }
            self.dirty = true;
        }
    }

    pub fn on_pointer_leave(&mut self) {
        self.hovered = false;
        self.hover_since = None;
        if self.expanded && !self.is_text_editing() {
            self.leave_since = Some(Instant::now());
        }
        self.dirty = true;
    }

    pub fn on_click(&mut self, x: f32, y: f32) {
        if !self.expanded {
            if self.current_island_rect().contains(x, y) {
                self.open();
            }
            return;
        }

        let action = self
            .hits
            .iter()
            .rev()
            .find(|h| h.rect.contains(x, y))
            .map(|h| h.action.clone());

        match action {
            Some(Action::OpenIsland) => self.open(),
            Some(Action::SelectTab(tab)) => {
                if self.active_tab != tab {
                    self.active_tab = tab;
                    self.notes.editing = false;
                    self.todo.input_focused = false;
                    let tabs = self.cfg.island.enabled_tabs();
                    let idx = tabs.iter().position(|t| *t == tab).unwrap_or(0);
                    self.tab_dot_spring.set_target(idx as f32);
                }
            }
            Some(Action::OpenSettings) => {
                launch_settings();
                self.collapse();
            }
            Some(Action::MusicPrev) => {
                let _ = self.media_cmd.send(MediaCommand::Previous);
            }
            Some(Action::MusicToggle) => {
                let _ = self.media_cmd.send(MediaCommand::PlayPause);
            }
            Some(Action::MusicNext) => {
                let _ = self.media_cmd.send(MediaCommand::Next);
            }
            Some(Action::OpenUrl(url)) => {
                let _ = Command::new("xdg-open").arg(&url).spawn();
                self.collapse();
            }
            Some(Action::FocusNotes) => {
                self.notes.editing = true;
                self.todo.input_focused = false;
                self.leave_since = None;
            }
            Some(Action::ClearNotes) => {
                self.notes.clear();
            }
            Some(Action::FocusTodoInput) => {
                self.todo.input_focused = true;
                self.notes.editing = false;
                self.leave_since = None;
            }
            Some(Action::ToggleTodo(idx)) => {
                self.todo.toggle(idx);
            }
            Some(Action::DeleteTodo(idx)) => {
                self.todo.delete(idx);
            }
            Some(Action::ClearDoneTodos) => {
                self.todo.clear_done();
            }
            Some(Action::CopyClip(idx)) => {
                self.clipboard.copy_to_system(idx);
            }
            Some(Action::DeleteClip(idx)) => {
                self.clipboard.delete(idx);
            }
            Some(Action::ClearClips) => {
                self.clipboard.clear();
            }
            Some(Action::VolDown) => {
                let _ = self.ctrl_cmd.send(ControlCmd::VolDelta(-5));
            }
            Some(Action::VolUp) => {
                let _ = self.ctrl_cmd.send(ControlCmd::VolDelta(5));
            }
            Some(Action::VolMute) => {
                let _ = self.ctrl_cmd.send(ControlCmd::VolMute);
            }
            Some(Action::BrightDown) => {
                let _ = self.ctrl_cmd.send(ControlCmd::BrightDelta(-10));
            }
            Some(Action::BrightUp) => {
                let _ = self.ctrl_cmd.send(ControlCmd::BrightDelta(10));
            }
            Some(Action::ToggleWifi) => {
                let _ = self.ctrl_cmd.send(ControlCmd::ToggleWifi);
            }
            Some(Action::ToggleBluetooth) => {
                let _ = self.ctrl_cmd.send(ControlCmd::ToggleBluetooth);
            }
            None => {
                self.notes.editing = false;
                self.todo.input_focused = false;
            }
        }
        self.dirty = true;
    }

    pub fn on_key_text(&mut self, s: &str) {
        if self.expanded && self.active_tab == PanelId::Notes && self.notes.editing {
            let clean: String = s
                .chars()
                .filter(|c| *c == '\n' || !c.is_control())
                .collect();
            if !clean.is_empty() {
                self.notes.push_str(&clean);
                self.dirty = true;
            }
        } else if self.expanded && self.active_tab == PanelId::Todo && self.todo.input_focused {
            self.todo.push_char(s);
            self.dirty = true;
        }
    }

    pub fn on_backspace(&mut self) {
        if self.expanded && self.active_tab == PanelId::Notes && self.notes.editing {
            self.notes.backspace();
            self.dirty = true;
        } else if self.expanded && self.active_tab == PanelId::Todo && self.todo.input_focused {
            self.todo.backspace();
            self.dirty = true;
        }
    }

    pub fn on_escape(&mut self) {
        if self.notes.editing || self.todo.input_focused {
            self.notes.editing = false;
            self.todo.input_focused = false;
            self.dirty = true;
        } else if self.expanded {
            self.collapse();
        }
    }

    pub fn open(&mut self) {
        self.expanded = true;
        self.hover_since = None;
        self.leave_since = None;
        self.dirty = true;
    }

    pub fn collapse(&mut self) {
        self.expanded = false;
        self.notes.editing = false;
        self.todo.input_focused = false;
        self.hover_since = None;
        self.leave_since = None;
        self.dirty = true;
    }

    /// Advances timers, springs, and animations. Returns `true` if a redraw is needed.
    pub fn tick(&mut self) -> bool {
        let now = Instant::now();
        let dt = now
            .duration_since(self.last_tick)
            .as_secs_f32()
            .clamp(0.001, 0.05);
        self.last_tick = now;

        if let Some(since) = self.hover_since {
            if now.duration_since(since) >= Duration::from_millis(self.cfg.island.hover_delay_ms) {
                self.open();
            }
        }
        if let Some(since) = self.leave_since {
            if !self.is_text_editing()
                && now.duration_since(since)
                    >= Duration::from_millis(self.cfg.island.collapse_delay_ms)
            {
                self.collapse();
            }
        }

        let (tw, th, tr) = self.target_geometry();
        self.w_spring.set_target(tw);
        self.h_spring.set_target(th);
        self.r_spring.set_target(tr);

        let pace = self.cfg.island.pace;
        let mut changed = self.dirty;
        changed |= self.w_spring.step(dt, pace);
        changed |= self.h_spring.step(dt, pace);
        changed |= self.r_spring.step(dt, pace);
        changed |= self.tab_dot_spring.step(dt, pace);

        let dict = DictationState::read_now();
        if dict != self.dictation {
            self.dictation = dict;
            changed = true;
        }

        if self.media.playing
            && ((self.expanded && self.active_tab == PanelId::Music) || !self.expanded)
        {
            self.wave_phase = (self.wave_phase + dt * 4.5) % std::f32::consts::TAU;
            self.eq_phase = (self.eq_phase + dt * 7.5) % std::f32::consts::TAU;
            changed = true;
        } else if matches!(
            self.dictation,
            DictationState::Listening | DictationState::Transcribing
        ) {
            self.eq_phase = (self.eq_phase + dt * 9.0) % std::f32::consts::TAU;
            changed = true;
        }

        let min = Local::now()
            .format("%M")
            .to_string()
            .parse::<u32>()
            .unwrap_or(0);
        if min != self.last_minute {
            self.last_minute = min;
            changed = true;
        }

        if now.duration_since(self.last_cfg_check) >= Duration::from_millis(600) {
            self.last_cfg_check = now;
            if self.cfg.reload_if_changed(&mut self.last_cfg_mtime) {
                let tabs = self.cfg.island.enabled_tabs();
                if !tabs.contains(&self.active_tab) {
                    self.active_tab = tabs[0];
                    self.tab_dot_spring.set_target(0.0);
                }
                changed = true;
            }
        }

        self.dirty = false;
        changed
    }

    pub fn render(&mut self) -> &[u8] {
        let (fw, fh) = self.frame_size();
        let pw = (fw as f32 * self.scale).round() as u32;
        let ph = (fh as f32 * self.scale).round() as u32;

        let recreate = self
            .pixmap
            .as_ref()
            .is_none_or(|pm| pm.width() != pw || pm.height() != ph);
        if recreate {
            self.pixmap = Pixmap::new(pw, ph);
        }

        let mut pm = self.pixmap.take().expect("pixmap allocated");
        pm.fill(tiny_skia::Color::TRANSPARENT);

        let rect = self.current_island_rect();
        let slim = self.is_slim();
        let sh = if self.cfg.island.shape == Shape::Hanging && !slim {
            self.cfg.island.shoulder_w.min((rect.w - 20.0).max(0.0) * 0.5)
        } else {
            0.0
        };
        let body = RectF::new(rect.x + sh, rect.y, (rect.w - 2.0 * sh).max(8.0), rect.h);
        let radius = self.r_spring.value.min(body.h * 0.5);

        let mut p = Painter::new(&mut pm, &mut self.res, self.scale);
        let theme = &self.cfg.theme;

        if !(self.cfg.island.idle == Idle::Hidden && !self.expanded && !self.hovered && !slim) {
            if sh > 1.0 && self.cfg.island.shape == Shape::Hanging {
                let left_pts = shoulder_points(sh, true);
                let right_pts = shoulder_points(sh, false);
                p.fill_polygon(&left_pts, body.x - sh, body.y, theme.background);
                p.fill_polygon(&right_pts, body.x + body.w, body.y, theme.background);
            }

            if self.cfg.island.shape == Shape::Hanging && !slim {
                let hanging_body = RectF::new(body.x, body.y - radius, body.w, body.h + radius);
                p.fill_round_rect(hanging_body, radius, theme.background);
                p.stroke_round_rect(hanging_body, radius, 1.0, theme.border);
            } else {
                p.fill_round_rect(body, radius, theme.background);
                if !slim {
                    p.stroke_round_rect(body, radius, 1.0, theme.border);
                }
            }
        }

        if slim {
            self.hits = Vec::new();
            self.pixmap = Some(pm);
            return self.pixmap.as_ref().unwrap().data();
        }

        let open_ratio = ((body.h - self.cfg.island.collapsed_h)
            / (self.cfg.island.expanded_h - self.cfg.island.collapsed_h).max(1.0))
        .clamp(0.0, 1.0);

        if open_ratio < 0.25 {
            draw_closed(
                &mut p,
                body,
                1.0 - open_ratio * 4.0,
                &self.cfg,
                &self.media,
                self.art.as_ref(),
                &self.dictation,
                self.hovered,
                self.eq_phase,
            );
        } else {
            draw_expanded(
                &mut p,
                body,
                ((open_ratio - 0.25) / 0.75).clamp(0.0, 1.0),
                &self.cfg,
                &self.media,
                self.art.as_ref(),
                &self.niri,
                &self.controls,
                &self.notes,
                &self.todo,
                &self.clipboard,
                self.active_tab,
                self.tab_dot_spring.value,
                self.wave_phase,
            );
        }

        self.hits = p.hits;
        self.pixmap = Some(pm);
        self.pixmap.as_ref().unwrap().data()
    }
}

fn launch_settings() {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let sibling = dir.join("pixelperch-settings");
            if sibling.exists() && Command::new(&sibling).spawn().is_ok() {
                return;
            }
        }
    }
    let _ = Command::new("pixelperch-settings").spawn();
}

fn draw_closed(
    p: &mut Painter,
    body: RectF,
    alpha: f32,
    cfg: &Config,
    media: &MediaState,
    art: Option<&Arc<AlbumArt>>,
    dictation: &DictationState,
    hovered: bool,
    eq_phase: f32,
) {
    if dictation != &DictationState::Idle {
        match dictation {
            DictationState::Listening => {
                let pulse = (eq_phase.sin() * 0.5 + 0.5) * 2.0 + 4.0;
                p.fill_circle(
                    body.x + 20.0,
                    body.y + body.h * 0.5,
                    pulse,
                    Rgba(0xFF, 0x45, 0x5A, 0xFF).scale_alpha(alpha),
                );
                p.text(
                    RectF::new(body.x + 34.0, body.y, body.w - 86.0, body.h),
                    "Listening...",
                    TextStyle {
                        size: 13.0,
                        weight: 600,
                        color: cfg.theme.text.scale_alpha(alpha),
                        align: Align::Left,
                        ..Default::default()
                    },
                );
                let eq_x = body.x + body.w - 42.0;
                let eq_cy = body.y + body.h * 0.5;
                for i in 0..5 {
                    let s = ((eq_phase + i as f32 * 0.9).sin() * 0.5 + 0.5) * 12.0 + 4.0;
                    let bar_r = RectF::new(eq_x + i as f32 * 5.0, eq_cy - s * 0.5, 2.8, s);
                    p.fill_round_rect(
                        bar_r,
                        1.4,
                        Rgba(0xFF, 0x45, 0x5A, 0xFF).scale_alpha(alpha),
                    );
                }
            }
            DictationState::Transcribing => {
                p.fill_circle(
                    body.x + 20.0,
                    body.y + body.h * 0.5,
                    4.5,
                    cfg.theme.accent.scale_alpha(alpha),
                );
                p.text(
                    RectF::new(body.x + 34.0, body.y, body.w - 48.0, body.h),
                    "Transcribing...",
                    TextStyle {
                        size: 13.0,
                        weight: 600,
                        color: cfg.theme.accent.scale_alpha(alpha),
                        align: Align::Left,
                        ..Default::default()
                    },
                );
            }
            DictationState::Copied(text) => {
                let preview: String = text.chars().take(24).collect();
                p.text(
                    RectF::new(body.x + 14.0, body.y, body.w - 28.0, body.h),
                    &format!("Copied: {preview}"),
                    TextStyle {
                        size: 12.0,
                        weight: 600,
                        color: cfg.theme.accent.scale_alpha(alpha),
                        align: Align::Center,
                        ..Default::default()
                    },
                );
            }
            DictationState::Idle => {}
        }
        p.push_hit(body, Action::OpenIsland);
        return;
    }

    if cfg.island.idle == Idle::Hidden && !hovered {
        return;
    }
    if cfg.island.idle == Idle::Line && !hovered && !media.playing {
        let line_r = RectF::new(
            body.x + (body.w - 64.0) * 0.5,
            body.y + body.h * 0.5 - 1.5,
            64.0,
            3.0,
        );
        p.fill_round_rect(line_r, 1.5, cfg.theme.subtext.scale_alpha(alpha));
        return;
    }
    if cfg.island.idle == Idle::Pill && !hovered && !media.playing {
        return;
    }

    let now = Local::now();
    let time_str = match cfg.island.clock_date {
        ClockDate::None => now.format("%H:%M").to_string(),
        ClockDate::Weekday => now.format("%H:%M  %a").to_string(),
        ClockDate::Day => now.format("%H:%M  %a %d %b").to_string(),
    };

    if media.has_media() && media.playing {
        let has_art = art
            .filter(|a| a.url == media.art_url && !media.art_url.is_empty())
            .map(|a| {
                let thumb = RectF::new(body.x + 8.0, body.y + (body.h - 22.0) * 0.5, 22.0, 22.0);
                p.image_rounded(thumb, 6.0, &a.url, a.width, a.height, &a.premul_rgba);
            })
            .is_some();

        let time_x = if has_art { body.x + 36.0 } else { body.x + 14.0 };
        p.text(
            RectF::new(time_x, body.y, 46.0, body.h),
            &now.format("%H:%M").to_string(),
            TextStyle {
                size: 13.0,
                weight: 600,
                color: cfg.theme.text.scale_alpha(alpha),
                align: Align::Left,
                mono: true,
                ..Default::default()
            },
        );
        let title_x = time_x + 48.0;
        let title_w = (body.x + body.w - 38.0 - title_x).max(40.0);
        p.text(
            RectF::new(title_x, body.y, title_w, body.h),
            &media.title,
            TextStyle {
                size: 12.0,
                weight: 500,
                color: cfg.theme.subtext.scale_alpha(alpha),
                align: Align::Center,
                ..Default::default()
            },
        );

        let eq_x = body.x + body.w - 30.0;
        let eq_cy = body.y + body.h * 0.5;
        for i in 0..4 {
            let s = ((eq_phase + i as f32 * 1.1).sin() * 0.5 + 0.5) * 9.0 + 4.0;
            let bar_r = RectF::new(eq_x + i as f32 * 4.5, eq_cy - s * 0.5, 2.5, s);
            p.fill_round_rect(bar_r, 1.25, cfg.theme.accent.scale_alpha(alpha));
        }
    } else {
        p.text(
            body.inset(4.0),
            &time_str,
            TextStyle {
                size: 13.0,
                weight: 600,
                color: cfg.theme.text.scale_alpha(alpha),
                align: Align::Center,
                mono: true,
                ..Default::default()
            },
        );
    }
    p.push_hit(body, Action::OpenIsland);
}

#[allow(clippy::too_many_arguments)]
fn draw_expanded(
    p: &mut Painter,
    body: RectF,
    alpha: f32,
    cfg: &Config,
    media: &MediaState,
    art: Option<&Arc<AlbumArt>>,
    niri: &NiriState,
    controls: &ControlsState,
    notes: &NotesStore,
    todo: &TodoStore,
    clipboard: &ClipboardStore,
    active_tab: PanelId,
    tab_dot_pos: f32,
    wave_phase: f32,
) {
    let mut theme = cfg.theme.clone();
    theme.text = theme.text.scale_alpha(alpha);
    theme.subtext = theme.subtext.scale_alpha(alpha);
    theme.accent = theme.accent.scale_alpha(alpha);
    theme.surface = theme.surface.scale_alpha(alpha);
    theme.border = theme.border.scale_alpha(alpha);

    let tabs = cfg.island.enabled_tabs();
    let tab_bar_h = 38.0;
    let tab_w = (408.0 / tabs.len().max(1) as f32).clamp(52.0, 72.0);
    let total_w = tab_w * tabs.len() as f32;
    let start_x = body.x + (body.w - total_w) * 0.5;

    for (i, tab) in tabs.iter().enumerate() {
        let tr = RectF::new(start_x + i as f32 * tab_w, body.y + 6.0, tab_w, 28.0);
        let active = *tab == active_tab;
        p.text(
            tr,
            tab.title(),
            TextStyle {
                size: 12.5,
                weight: if active { 600 } else { 500 },
                color: if active { theme.text } else { theme.subtext },
                align: Align::Center,
                ..Default::default()
            },
        );
        p.push_hit(tr, Action::SelectTab(*tab));
    }

    let dot_cx = start_x + (tab_dot_pos + 0.5) * tab_w;
    p.fill_circle(dot_cx, body.y + 35.0, 2.5, theme.accent);

    // Clock on the top-left
    let clock = Local::now().format("%H:%M").to_string();
    p.text(
        RectF::new(body.x + 18.0, body.y + 8.0, 60.0, 24.0),
        &clock,
        TextStyle {
            size: 13.0,
            weight: 600,
            color: theme.subtext,
            align: Align::Left,
            mono: true,
            ..Default::default()
        },
    );

    // Settings gear button on top-right
    let gear_r = RectF::new(body.x + body.w - 42.0, body.y + 7.0, 26.0, 26.0);
    p.fill_round_rect(gear_r, 8.0, theme.surface);
    p.svg(gear_r.inset(5.0), "hdr-gear", ICON_GEAR, Some(theme.subtext));
    p.push_hit(gear_r, Action::OpenSettings);

    p.line(
        body.x + 16.0,
        body.y + tab_bar_h + 4.0,
        body.x + body.w - 16.0,
        body.y + tab_bar_h + 4.0,
        1.0,
        theme.border,
    );

    let content = RectF::new(
        body.x,
        body.y + tab_bar_h + 6.0,
        body.w,
        (body.h - tab_bar_h - 8.0).max(40.0),
    );
    let ctx = DrawCtx {
        theme: &theme,
        media,
        art,
        niri,
        controls,
        wave_phase,
    };

    match active_tab {
        PanelId::Music => panels::music::draw(p, content, &ctx),
        PanelId::Todo => panels::todo::draw(p, content, &ctx, todo),
        PanelId::Clipboard => panels::clipboard::draw(p, content, &ctx, clipboard),
        PanelId::Ai => panels::ai::draw(p, content, &ctx, &cfg.ai),
        PanelId::Notes => panels::notes::draw(p, content, &ctx, notes),
        PanelId::Controls => panels::controls::draw(p, content, &ctx),
    }
}
