//! Wayland `wlr-layer-shell` surface, input-region passthrough, and responsive `calloop` loop.

use std::time::{Duration, Instant};

use smithay_client_toolkit::compositor::{CompositorHandler, CompositorState, Region};
use smithay_client_toolkit::output::{OutputHandler, OutputState};
use smithay_client_toolkit::reexports::calloop::channel::{self, Event as ChannelEvent};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{EventLoop, LoopHandle};
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use smithay_client_toolkit::reexports::client as wayland_client;
use smithay_client_toolkit::registry::{ProvidesRegistryState, RegistryState};
use smithay_client_toolkit::seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers};
use smithay_client_toolkit::seat::pointer::{PointerEvent, PointerEventKind, PointerHandler};
use smithay_client_toolkit::seat::{Capability, SeatHandler, SeatState};
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::shell::wlr_layer::{
    Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
    LayerSurfaceConfigure,
};
use smithay_client_toolkit::shm::slot::SlotPool;
use smithay_client_toolkit::shm::{Shm, ShmHandler};
use smithay_client_toolkit::{
    delegate_compositor, delegate_keyboard, delegate_layer, delegate_output, delegate_pointer,
    delegate_registry, delegate_seat, delegate_shm, registry_handlers,
};
use wayland_client::globals::registry_queue_init;
use wayland_client::protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface};
use wayland_client::{Connection, QueueHandle};

use crate::app::{App, AppEvent};
use crate::config::Config;
use crate::mpris;
use crate::niri;
use crate::panels::{clipboard, controls};

pub fn run(cfg: Config) -> Result<(), Box<dyn std::error::Error>> {
    let conn = Connection::connect_to_env()?;
    let (globals, event_queue) = registry_queue_init(&conn)?;
    let qh = event_queue.handle();

    let compositor = CompositorState::bind(&globals, &qh)?;
    let layer_shell = LayerShell::bind(&globals, &qh)?;
    let shm = Shm::bind(&globals, &qh)?;

    let mut event_loop: EventLoop<WaylandHost> = EventLoop::try_new()?;
    let loop_handle = event_loop.handle();

    let (ev_tx, ev_rx) = channel::channel::<AppEvent>();
    niri::spawn_listener(ev_tx.clone());
    let media_cmd = mpris::spawn_worker(ev_tx.clone());
    let ctrl_cmd = controls::spawn_worker(ev_tx.clone());
    clipboard::spawn_watcher(ev_tx);

    let app = App::new(cfg, media_cmd, ctrl_cmd);
    let (fw, fh) = app.frame_size();

    let surface = compositor.create_surface(&qh);
    let layer =
        layer_shell.create_layer_surface(&qh, surface, Layer::Overlay, Some("pixelperch"), None);
    layer.set_anchor(Anchor::TOP);
    layer.set_exclusive_zone(-1);
    layer.set_keyboard_interactivity(KeyboardInteractivity::None);
    layer.set_size(fw, fh);
    layer.commit();

    // Generous pool for HiDPI double-buffering so buffer allocation never stalls.
    let pool = SlotPool::new((fw * fh * 4 * 8) as usize, &shm)?;

    let mut host = WaylandHost {
        registry_state: RegistryState::new(&globals),
        seat_state: SeatState::new(&globals, &qh),
        output_state: OutputState::new(&globals, &qh),
        compositor,
        shm,
        qh: qh.clone(),
        loop_handle: loop_handle.clone(),
        layer,
        pool,
        app,
        configured: false,
        frame_pending: false,
        frame_since: Instant::now(),
        last_input_rect: (0, 0, 0, 0),
        last_kb_interactive: false,
        keyboard: None,
        pointer: None,
        exit: false,
    };

    WaylandSource::new(conn, event_queue)
        .insert(loop_handle.clone())
        .map_err(|e| format!("WaylandSource insert failed: {e}"))?;

    loop_handle
        .insert_source(ev_rx, |ev, _, host| {
            if let ChannelEvent::Msg(app_ev) = ev {
                host.app.handle_event(app_ev);
                if host.app.dirty {
                    host.step_and_draw(false, true);
                }
            }
        })
        .map_err(|e| format!("channel insert failed: {e}"))?;

    loop_handle
        .insert_source(Timer::from_duration(Duration::from_millis(100)), |_, _, host| {
            host.step_and_draw(false, false);
            let next = if host.app.is_springing()
                || host.app.hover_since.is_some()
                || host.app.leave_since.is_some()
            {
                Duration::from_millis(16)
            } else if host.app.is_animating() {
                Duration::from_millis(33)
            } else {
                Duration::from_millis(120)
            };
            TimeoutAction::ToDuration(next)
        })
        .map_err(|e| format!("timer insert failed: {e}"))?;

    while !host.exit {
        event_loop.dispatch(None, &mut host)?;
    }
    Ok(())
}

struct WaylandHost {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    compositor: CompositorState,
    shm: Shm,
    qh: QueueHandle<Self>,
    #[allow(dead_code)]
    loop_handle: LoopHandle<'static, Self>,
    layer: LayerSurface,
    pool: SlotPool,
    app: App,
    configured: bool,
    frame_pending: bool,
    frame_since: Instant,
    last_input_rect: (i32, i32, i32, i32),
    last_kb_interactive: bool,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    exit: bool,
}

impl WaylandHost {
    fn step_and_draw(&mut self, from_frame_cb: bool, immediate: bool) {
        if from_frame_cb {
            self.frame_pending = false;
        } else if self.frame_pending
            && self.frame_since.elapsed() > Duration::from_millis(120)
        {
            self.frame_pending = false;
        }
        if !self.configured {
            return;
        }

        // Only throttle background continuous animations with frame_pending;
        // direct user input (`immediate == true`) always renders at once.
        if !immediate && !from_frame_cb && self.frame_pending {
            return;
        }

        let kb = self.app.wants_keyboard();
        if kb != self.last_kb_interactive {
            self.last_kb_interactive = kb;
            self.layer.set_keyboard_interactivity(if kb {
                KeyboardInteractivity::OnDemand
            } else {
                KeyboardInteractivity::None
            });
        }

        if !self.app.tick() && !from_frame_cb && !immediate {
            return;
        }

        let (fw, fh) = self.app.frame_size();
        let scale = self.app.scale.round().max(1.0) as u32;
        let pw = fw * scale;
        let ph = fh * scale;
        let stride = (pw * 4) as i32;

        let Ok((buffer, canvas)) =
            self.pool
                .create_buffer(pw as i32, ph as i32, stride, wl_shm::Format::Argb8888)
        else {
            return;
        };

        let rgba = self.app.render();
        for (dst, src) in canvas.chunks_exact_mut(4).zip(rgba.chunks_exact(4)) {
            dst[0] = src[2];
            dst[1] = src[1];
            dst[2] = src[0];
            dst[3] = src[3];
        }

        let r = self.app.current_island_rect();
        let ir = (
            r.x.floor() as i32,
            r.y.floor() as i32,
            r.w.ceil().max(4.0) as i32,
            r.h.ceil().max(4.0) as i32,
        );
        if ir != self.last_input_rect {
            if let Ok(region) = Region::new(&self.compositor) {
                region.add(ir.0, ir.1, ir.2, ir.3);
                self.layer
                    .wl_surface()
                    .set_input_region(Some(region.wl_region()));
                self.last_input_rect = ir;
            }
        }

        let surf = self.layer.wl_surface();
        surf.set_buffer_scale(scale as i32);
        surf.damage_buffer(0, 0, pw as i32, ph as i32);
        if self.app.is_springing() && !self.frame_pending {
            surf.frame(&self.qh, surf.clone());
            self.frame_pending = true;
            self.frame_since = Instant::now();
        }
        let _ = buffer.attach_to(surf);
        self.layer.commit();
    }
}

impl CompositorHandler for WaylandHost {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        new_factor: i32,
    ) {
        self.app.scale = new_factor.max(1) as f32;
        self.app.dirty = true;
        self.step_and_draw(false, true);
    }

    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        self.step_and_draw(true, false);
    }

    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for WaylandHost {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl LayerShellHandler for WaylandHost {
    fn closed(&mut self, _conn: &Connection, _qh: &QueueHandle<Self>, _layer: &LayerSurface) {
        self.exit = true;
    }

    fn configure(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _layer: &LayerSurface,
        _configure: LayerSurfaceConfigure,
        _serial: u32,
    ) {
        self.configured = true;
        self.app.dirty = true;
        self.step_and_draw(false, true);
    }
}

impl SeatHandler for WaylandHost {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }

    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            if let Ok(kb) = self.seat_state.get_keyboard(qh, &seat, None) {
                self.keyboard = Some(kb);
            }
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            if let Ok(ptr) = self.seat_state.get_pointer(qh, &seat) {
                self.pointer = Some(ptr);
            }
        }
    }

    fn remove_capability(
        &mut self,
        _conn: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard {
            if let Some(kb) = self.keyboard.take() {
                kb.release();
            }
        }
        if capability == Capability::Pointer {
            if let Some(ptr) = self.pointer.take() {
                ptr.release();
            }
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for WaylandHost {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
    }

    fn press_key(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _keyboard: &wl_keyboard::WlKeyboard,
        _serial: u32,
        event: KeyEvent,
    ) {
        match event.keysym {
            Keysym::Escape => self.app.on_escape(),
            Keysym::BackSpace => self.app.on_backspace(),
            Keysym::Return | Keysym::KP_Enter => self.app.on_key_text("\n"),
            _ => {
                if let Some(txt) = event.utf8 {
                    self.app.on_key_text(&txt);
                }
            }
        }
        self.step_and_draw(false, true);
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: Modifiers,
        _: u32,
    ) {
    }
}

impl PointerHandler for WaylandHost {
    fn pointer_frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _pointer: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        let mut clicked = false;
        for ev in events {
            let (x, y) = (ev.position.0 as f32, ev.position.1 as f32);
            match ev.kind {
                PointerEventKind::Enter { .. } => self.app.on_pointer_enter(x, y),
                PointerEventKind::Motion { .. } => self.app.on_pointer_move(x, y),
                PointerEventKind::Leave { .. } => self.app.on_pointer_leave(),
                PointerEventKind::Press { button: 0x110, .. } => {
                    self.app.on_click(x, y);
                    clicked = true;
                }
                PointerEventKind::Axis { vertical, .. } => {
                    if vertical.discrete != 0 {
                        self.app.on_scroll(vertical.discrete);
                    } else if vertical.absolute.abs() > 0.1 {
                        self.app.on_scroll(if vertical.absolute > 0.0 { 1 } else { -1 });
                    }
                }
                _ => {}
            }
        }
        if self.app.dirty || clicked {
            self.step_and_draw(false, true);
        }
    }
}

impl ShmHandler for WaylandHost {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_compositor!(WaylandHost);
delegate_output!(WaylandHost);
delegate_shm!(WaylandHost);
delegate_seat!(WaylandHost);
delegate_keyboard!(WaylandHost);
delegate_pointer!(WaylandHost);
delegate_layer!(WaylandHost);
delegate_registry!(WaylandHost);

impl ProvidesRegistryState for WaylandHost {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}
