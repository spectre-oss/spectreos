//! Native Wayland `xdg_toplevel` application window runner for `libbhoo`.
//!
//! Speaks `wl_compositor`, `xdg_wm_base` (`xdg_surface` + `xdg_toplevel`),
//! `wl_seat` (touch, pointer, keyboard), `wl_output`, `wp_viewporter`,
//! `wp_fractional_scale_v1`, and `zwp_text_input_v3`.

use crate::{
    FrameAction,
    egl::{EglContext, EglWindowSurface, resolve_ui_font},
    input::{InputQueue, evdev_to_bhoo_key},
};
use bhoo::{DrawCommand, Frame, MotionPreference, PointerKind, Rect, RippleStyle, Ui};
use std::{
    ffi::c_void,
    os::fd::AsRawFd,
    path::PathBuf,
    time::Instant,
};
use wayland_client::{
    Connection, Dispatch, QueueHandle, WEnum,
    protocol::{
        wl_callback::{self, WlCallback},
        wl_compositor::WlCompositor,
        wl_keyboard::{self, WlKeyboard},
        wl_output::{self, WlOutput},
        wl_pointer::{self, WlPointer},
        wl_registry::{self, WlRegistry},
        wl_seat::{self, WlSeat},
        wl_surface::WlSurface,
        wl_touch::{self, WlTouch},
    },
};
use wayland_protocols::{
    wp::{
        fractional_scale::v1::client::{
            wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
            wp_fractional_scale_v1::{self, WpFractionalScaleV1},
        },
        text_input::zv3::client::{
            zwp_text_input_manager_v3::ZwpTextInputManagerV3,
            zwp_text_input_v3::{self, ZwpTextInputV3},
        },
        viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
    },
    xdg::shell::client::{
        xdg_surface::{self, XdgSurface},
        xdg_toplevel::{self, XdgToplevel},
        xdg_wm_base::{self, XdgWmBase},
    },
};

/// Configuration for a standalone SpectreOS Wayland application window.
#[derive(Clone, Debug)]
pub struct WindowConfig {
    pub title: String,
    /// Freedesktop / Wayland `app_id` (must match `StartupWMClass` in `assets/*.desktop`).
    pub app_id: String,
    /// Initial logical size `[width, height]`.
    pub size: [u32; 2],
    /// Optional content padding in logical pixels (defaults to `0.0` for edge-to-edge apps).
    pub padding: f32,
    /// Gap between vertical flow children in `bhoo::Ui`.
    pub gap: f32,
    /// Explicit TTF/OTF font path. Falls back to `BHOO_FONT` and standard system font dirs.
    pub font: Option<PathBuf>,
    pub motion: MotionPreference,
    pub ripple_style: RippleStyle,
}

impl Default for WindowConfig {
    fn default() -> Self {
        Self {
            title: "SpectreOS App".into(),
            app_id: "org.spectreos.App".into(),
            size: [480, 760],
            padding: 0.0,
            gap: 12.0,
            font: None,
            motion: MotionPreference::Full,
            ripple_style: RippleStyle::default(),
        }
    }
}

struct WindowState {
    compositor: Option<WlCompositor>,
    xdg_wm_base: Option<XdgWmBase>,
    seat: Option<WlSeat>,
    output: Option<WlOutput>,
    viewporter: Option<WpViewporter>,
    fractional_scale_mgr: Option<WpFractionalScaleManagerV1>,
    text_input_mgr: Option<ZwpTextInputManagerV3>,

    pointer: Option<WlPointer>,
    touch: Option<WlTouch>,
    keyboard: Option<WlKeyboard>,
    text_input: Option<ZwpTextInputV3>,
    text_input_entered: bool,
    active_text_field: Option<u64>,

    logical_width: u32,
    logical_height: u32,
    scale: f32,
    output_scale: i32,
    configured: bool,
    needs_redraw: bool,
    frame_pending: bool,
    should_exit: bool,

    pending_commit_text: Option<String>,
    input: InputQueue,
}

impl WindowState {
    fn new(size: [u32; 2]) -> Self {
        Self {
            compositor: None,
            xdg_wm_base: None,
            seat: None,
            output: None,
            viewporter: None,
            fractional_scale_mgr: None,
            text_input_mgr: None,
            pointer: None,
            touch: None,
            keyboard: None,
            text_input: None,
            text_input_entered: false,
            active_text_field: None,
            logical_width: size[0].max(1),
            logical_height: size[1].max(1),
            scale: 1.0,
            output_scale: 1,
            configured: false,
            needs_redraw: true,
            frame_pending: false,
            should_exit: false,
            pending_commit_text: None,
            input: InputQueue::default(),
        }
    }

    fn effective_scale(&self) -> f32 {
        if self.fractional_scale_mgr.is_some() {
            self.scale.max(0.5)
        } else {
            self.output_scale.max(1) as f32
        }
    }

    fn ensure_text_input(&mut self, qh: &QueueHandle<Self>) {
        if self.text_input.is_none()
            && let (Some(mgr), Some(seat)) = (&self.text_input_mgr, &self.seat)
        {
            self.text_input = Some(mgr.get_text_input(seat, qh, ()));
        }
    }
}

/// Run a standalone Wayland `xdg_toplevel` application using `libbhoo` and direct EGL/GLES 3.0.
pub fn run_window(
    config: WindowConfig,
    mut build: impl FnMut(&mut Frame<'_>) -> FrameAction,
) -> Result<(), String> {
    if config.size[0] == 0 || config.size[1] == 0 {
        return Err("Window dimensions must be non-zero".into());
    }
    let font_path = resolve_ui_font(config.font.as_deref())?;
    let conn = Connection::connect_to_env()
        .map_err(|e| format!("Failed to connect to Wayland display: {e}"))?;
    let mut event_queue = conn.new_event_queue::<WindowState>();
    let qh = event_queue.handle();

    let display = conn.display();
    let _registry = display.get_registry(&qh, ());

    let mut state = WindowState::new(config.size);
    event_queue
        .roundtrip(&mut state)
        .map_err(|e| format!("Wayland initial roundtrip failed: {e}"))?;
    event_queue
        .roundtrip(&mut state)
        .map_err(|e| format!("Wayland secondary roundtrip failed: {e}"))?;

    let compositor = state
        .compositor
        .clone()
        .ok_or_else(|| "Compositor did not advertise wl_compositor".to_string())?;
    let xdg_wm_base = state
        .xdg_wm_base
        .clone()
        .ok_or_else(|| "Compositor did not advertise xdg_wm_base".to_string())?;

    let wl_surface = compositor.create_surface(&qh, ());
    let xdg_surface = xdg_wm_base.get_xdg_surface(&wl_surface, &qh, ());
    let xdg_toplevel = xdg_surface.get_toplevel(&qh, ());
    xdg_toplevel.set_title(config.title.clone());
    xdg_toplevel.set_app_id(config.app_id.clone());

    let viewport = state
        .viewporter
        .as_ref()
        .map(|vp| vp.get_viewport(&wl_surface, &qh, ()));
    let fractional_scale = state
        .fractional_scale_mgr
        .as_ref()
        .map(|fs| fs.get_fractional_scale(&wl_surface, &qh, ()));

    wl_surface.commit();
    event_queue
        .roundtrip(&mut state)
        .map_err(|e| format!("Wayland configure roundtrip failed: {e}"))?;

    let wl_display_ptr = conn.backend().display_ptr() as *mut c_void;
    let mut egl = unsafe { EglContext::new(wl_display_ptr, &font_path)? };
    let mut egl_surface: Option<EglWindowSurface> = None;

    let mut ui = Ui::default();
    ui.motion_preference = config.motion;
    ui.ripple_style = config.ripple_style;
    ui.text_metrics = egl.text_metrics();
    ui.text_metrics.system_font = bhoo::SystemFont::load_session();
    let mut commands: Vec<DrawCommand> = Vec::with_capacity(256);
    let started = Instant::now();

    let mut next_font_check = 1.0;
    while !state.should_exit {
        let elapsed = started.elapsed().as_secs_f64();
        if elapsed >= next_font_check {
            next_font_check = elapsed + 1.0;
            let font = bhoo::SystemFont::load_session();
            if font != ui.text_metrics.system_font {
                ui.text_metrics.system_font = font;
                state.needs_redraw = true;
            }
        }
        let ready_to_draw = state.configured
            && state.needs_redraw
            && (!state.frame_pending || !state.input.is_empty());
        if ready_to_draw {
            state.needs_redraw = false;
            let scale = state.effective_scale();
            let logical_w = state.logical_width.max(1);
            let logical_h = state.logical_height.max(1);
            let phys_w = ((logical_w as f32) * scale).round().max(1.0) as u32;
            let phys_h = ((logical_h as f32) * scale).round().max(1.0) as u32;

            if egl_surface.is_none() {
                egl_surface = Some(egl.create_surface(&wl_surface, phys_w, phys_h)?);
            }
            if let Some(ref vp) = viewport {
                vp.set_destination(logical_w as i32, logical_h as i32);
            } else {
                wl_surface.set_buffer_scale(state.output_scale.max(1));
            }

            let now = started.elapsed().as_secs_f64();
            let input = state.input.next(now);
            ui.viewport = Some(Rect {
                x: 0.0,
                y: 0.0,
                width: logical_w as f32,
                height: logical_h as f32,
            });
            let pad = config.padding.max(0.0);
            let content = Rect {
                x: pad,
                y: pad,
                width: (logical_w as f32 - pad * 2.0).max(0.0),
                height: (logical_h as f32 - pad * 2.0).max(0.0),
            };
            let mut action = FrameAction::Wait;
            let mut text_req: Option<(u64, Rect)> = None;
            let mut active_still_present = false;
            ui.frame_into(input, content, config.gap, &mut commands, |frame| {
                action = build(frame);
                text_req = frame.take_text_input_request();
                if let Some(id) = state.active_text_field {
                    active_still_present = frame.text_input_bounds(id).is_some();
                }
            });
            if let Some((id, rect)) = text_req {
                state.active_text_field = Some(id);
                if state.text_input_entered
                    && let Some(ref ti) = state.text_input
                {
                    ti.enable();
                    ti.set_cursor_rectangle(
                        rect.x.round() as i32,
                        rect.y.round() as i32,
                        rect.width.round().max(1.0) as i32,
                        rect.height.round().max(1.0) as i32,
                    );
                    ti.commit();
                }
            } else if state.active_text_field.is_some() && !active_still_present {
                state.active_text_field = None;
                if let Some(ref ti) = state.text_input {
                    ti.disable();
                    ti.commit();
                }
            }

            let want_more = matches!(action, FrameAction::Redraw)
                || (matches!(action, FrameAction::Wait)
                    && (ui.needs_redraw() || !state.input.is_empty()));
            if want_more && !state.frame_pending {
                let _ = wl_surface.frame(&qh, ());
                state.frame_pending = true;
            }

            if let Some(ref mut surf) = egl_surface {
                let effective_scale = phys_w as f32 / logical_w as f32;
                egl.render_and_swap(surf, &commands, phys_w, phys_h, effective_scale, 1)?;
            }

            match action {
                FrameAction::Exit => state.should_exit = true,
                FrameAction::Redraw => state.needs_redraw = true,
                FrameAction::Wait => {
                    if ui.needs_redraw() || !state.input.is_empty() {
                        state.needs_redraw = true;
                    }
                }
            }
        }

        if state.should_exit {
            break;
        }

        let _ = conn.flush();
        event_queue
            .dispatch_pending(&mut state)
            .map_err(|e| format!("Wayland dispatch error: {e}"))?;
        if state.configured
            && state.needs_redraw
            && (!state.frame_pending || !state.input.is_empty())
        {
            continue;
        }

        let read_guard = event_queue.prepare_read();
        let wl_fd = read_guard.as_ref().map(|g| g.connection_fd().as_raw_fd());
        let deadline = ui.next_wakeup().unwrap_or(next_font_check).min(next_font_check);
        let remaining = ((deadline - started.elapsed().as_secs_f64()) * 1000.0).ceil();
        let timeout_ms = (remaining as libc::c_int).clamp(1, 500);
        let mut pfd = libc::pollfd {
            fd: wl_fd.unwrap_or(-1),
            events: libc::POLLIN,
            revents: 0,
        };
        let rc = unsafe { libc::poll(&mut pfd, 1, timeout_ms) };
        if rc < 0 {
            let err = std::io::Error::last_os_error();
            drop(read_guard);
            if err.kind() == std::io::ErrorKind::Interrupted {
                continue;
            }
            return Err(format!("poll failed: {err}"));
        }
        if let Some(guard) = read_guard {
            if (pfd.revents & libc::POLLIN) != 0 {
                if let Err(e) = guard.read() {
                    return Err(format!("Wayland connection closed: {e}"));
                }
            } else {
                drop(guard);
            }
        }
        if (pfd.revents & (libc::POLLHUP | libc::POLLERR)) != 0 {
            break;
        }
        if ui.next_wakeup().is_some_and(|deadline| started.elapsed().as_secs_f64() >= deadline) {
            state.needs_redraw = true;
        }
        event_queue
            .dispatch_pending(&mut state)
            .map_err(|e| format!("Wayland dispatch error: {e}"))?;
    }

    drop(egl_surface);
    if let Some(fs) = fractional_scale {
        fs.destroy();
    }
    if let Some(vp) = viewport {
        vp.destroy();
    }
    xdg_toplevel.destroy();
    xdg_surface.destroy();
    wl_surface.destroy();
    Ok(())
}

impl Dispatch<WlRegistry, ()> for WindowState {
    fn event(
        state: &mut Self,
        registry: &WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor =
                        Some(registry.bind::<WlCompositor, _, _>(name, version.min(5), qh, ()));
                }
                "xdg_wm_base" => {
                    state.xdg_wm_base =
                        Some(registry.bind::<XdgWmBase, _, _>(name, version.min(5), qh, ()));
                }
                "wl_seat" => {
                    state.seat = Some(registry.bind::<WlSeat, _, _>(name, version.min(7), qh, ()));
                    state.ensure_text_input(qh);
                }
                "wl_output" if state.output.is_none() => {
                    state.output =
                        Some(registry.bind::<WlOutput, _, _>(name, version.min(4), qh, ()));
                }
                "wp_viewporter" => {
                    state.viewporter =
                        Some(registry.bind::<WpViewporter, _, _>(name, version.min(1), qh, ()));
                }
                "wp_fractional_scale_manager_v1" => {
                    state.fractional_scale_mgr = Some(
                        registry.bind::<WpFractionalScaleManagerV1, _, _>(
                            name,
                            version.min(1),
                            qh,
                            (),
                        ),
                    );
                }
                "zwp_text_input_manager_v3" => {
                    state.text_input_mgr = Some(
                        registry.bind::<ZwpTextInputManagerV3, _, _>(
                            name,
                            version.min(1),
                            qh,
                            (),
                        ),
                    );
                    state.ensure_text_input(qh);
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<XdgWmBase, ()> for WindowState {
    fn event(
        _: &mut Self,
        wm_base: &XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm_base.pong(serial);
        }
    }
}

impl Dispatch<XdgSurface, ()> for WindowState {
    fn event(
        state: &mut Self,
        surface: &XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            state.configured = true;
            state.needs_redraw = true;
        }
    }
}

impl Dispatch<XdgToplevel, ()> for WindowState {
    fn event(
        state: &mut Self,
        _: &XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            xdg_toplevel::Event::Configure { width, height, .. } => {
                if width > 0 {
                    state.logical_width = width as u32;
                }
                if height > 0 {
                    state.logical_height = height as u32;
                }
                state.needs_redraw = true;
            }
            xdg_toplevel::Event::Close => {
                state.should_exit = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<WlOutput, ()> for WindowState {
    fn event(
        state: &mut Self,
        _: &WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Scale { factor } = event {
            state.output_scale = factor.max(1);
            if state.fractional_scale_mgr.is_none() {
                state.scale = state.output_scale as f32;
                state.needs_redraw = true;
            }
        }
    }
}

impl Dispatch<WpFractionalScaleV1, ()> for WindowState {
    fn event(
        state: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && scale > 0
        {
            state.scale = scale as f32 / 120.0;
            state.needs_redraw = true;
        }
    }
}

impl Dispatch<WlSeat, ()> for WindowState {
    fn event(
        state: &mut Self,
        seat: &WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            if caps.contains(wl_seat::Capability::Pointer) && state.pointer.is_none() {
                state.pointer = Some(seat.get_pointer(qh, ()));
            }
            if caps.contains(wl_seat::Capability::Touch) && state.touch.is_none() {
                state.touch = Some(seat.get_touch(qh, ()));
            }
            if caps.contains(wl_seat::Capability::Keyboard) && state.keyboard.is_none() {
                state.keyboard = Some(seat.get_keyboard(qh, ()));
            }
        }
    }
}

impl Dispatch<WlPointer, ()> for WindowState {
    fn event(
        state: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if state.input.active_touch.is_some() {
            return;
        }
        match event {
            wl_pointer::Event::Enter {
                surface_x,
                surface_y,
                ..
            }
            | wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                state.input.kind = PointerKind::Mouse;
                state.input.pointer = Some([surface_x as f32, surface_y as f32]);
                state.input.push_pointer(false, false, false);
                state.needs_redraw = true;
            }
            wl_pointer::Event::Leave { .. } => {
                state.input.cancel(false);
                state.needs_redraw = true;
            }
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(btn_state),
                ..
            } => {
                const BTN_LEFT: u32 = 0x110;
                const BTN_RIGHT: u32 = 0x111;
                state.input.kind = PointerKind::Mouse;
                if button == BTN_LEFT {
                    let pressed = btn_state == wl_pointer::ButtonState::Pressed;
                    state.input.push_pointer(pressed, !pressed, false);
                    state.needs_redraw = true;
                } else if button == BTN_RIGHT && btn_state == wl_pointer::ButtonState::Pressed {
                    state.input.push_key(bhoo::Key::Menu, true, false);
                    state.needs_redraw = true;
                }
            }
            wl_pointer::Event::Axis {
                axis: WEnum::Value(axis),
                value,
                ..
            } => {
                if state.input.ctrl && matches!(axis, wl_pointer::Axis::VerticalScroll) {
                    let factor = (1.0 - (value as f32) * 0.015).clamp(0.5, 2.0);
                    let center = state.input.pointer.unwrap_or([
                        state.logical_width as f32 * 0.5,
                        state.logical_height as f32 * 0.5,
                    ]);
                    state.input.push_pinch(factor, center, 2);
                    state.needs_redraw = true;
                } else {
                    let (dx, dy) = match axis {
                        wl_pointer::Axis::VerticalScroll => (0.0, -(value as f32) * 3.0),
                        wl_pointer::Axis::HorizontalScroll => (-(value as f32) * 3.0, 0.0),
                        _ => (0.0, 0.0),
                    };
                    if dx != 0.0 || dy != 0.0 {
                        state.input.push_scroll(dx, dy);
                        state.needs_redraw = true;
                    }
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlTouch, ()> for WindowState {
    fn event(
        state: &mut Self,
        _: &WlTouch,
        event: wl_touch::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_touch::Event::Down { id, x, y, .. } => {
                state.input.touch_down(id, [x as f32, y as f32]);
                state.needs_redraw = true;
            }
            wl_touch::Event::Motion { id, x, y, .. } => {
                state.input.touch_motion(id, [x as f32, y as f32]);
                state.needs_redraw = true;
            }
            wl_touch::Event::Up { id, .. } => {
                state.input.touch_up(id);
                state.needs_redraw = true;
            }
            wl_touch::Event::Cancel => {
                state.input.cancel(false);
                state.needs_redraw = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<WlKeyboard, ()> for WindowState {
    fn event(
        state: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Leave { .. } => {
                state.input.shift = false;
                state.input.ctrl = false;
                state.input.alt = false;
                state.input.cancel(true);
                state.needs_redraw = true;
            }
            wl_keyboard::Event::Modifiers { mods_depressed, .. } => {
                state.input.shift = (mods_depressed & 1) != 0;
                state.input.ctrl = (mods_depressed & 4) != 0;
                state.input.alt = (mods_depressed & 8) != 0;
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(key_state),
                ..
            } => {
                let pressed = key_state == wl_keyboard::KeyState::Pressed;
                let shortcut = state.input.ctrl || state.input.alt;
                if let Some(bhoo_key) = evdev_to_bhoo_key(key, state.input.shift, shortcut) {
                    state.input.push_key(bhoo_key, pressed, false);
                    state.needs_redraw = true;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<ZwpTextInputV3, ()> for WindowState {
    fn event(
        state: &mut Self,
        ti: &ZwpTextInputV3,
        event: zwp_text_input_v3::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwp_text_input_v3::Event::Enter { .. } => {
                state.text_input_entered = true;
                // Do not auto-enable on window focus; wait for a libbhoo Role::TextField tap.
            }
            zwp_text_input_v3::Event::Leave { .. } => {
                state.text_input_entered = false;
                state.active_text_field = None;
                ti.disable();
                ti.commit();
            }
            zwp_text_input_v3::Event::CommitString { text } => {
                state.pending_commit_text = text;
            }
            zwp_text_input_v3::Event::Done { .. } => {
                if let Some(text) = state.pending_commit_text.take() {
                    state.input.push_committed_text(&text);
                    state.needs_redraw = true;
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlCallback, ()> for WindowState {
    fn event(
        state: &mut Self,
        _: &WlCallback,
        event: wl_callback::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if matches!(event, wl_callback::Event::Done { .. }) {
            state.frame_pending = false;
        }
    }
}

impl Dispatch<WlCompositor, ()> for WindowState {
    fn event(_: &mut Self, _: &WlCompositor, _: wayland_client::protocol::wl_compositor::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlSurface, ()> for WindowState {
    fn event(_: &mut Self, _: &WlSurface, _: wayland_client::protocol::wl_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WpViewporter, ()> for WindowState {
    fn event(_: &mut Self, _: &WpViewporter, _: wayland_protocols::wp::viewporter::client::wp_viewporter::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WpViewport, ()> for WindowState {
    fn event(_: &mut Self, _: &WpViewport, _: wayland_protocols::wp::viewporter::client::wp_viewport::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WpFractionalScaleManagerV1, ()> for WindowState {
    fn event(_: &mut Self, _: &WpFractionalScaleManagerV1, _: wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ZwpTextInputManagerV3, ()> for WindowState {
    fn event(_: &mut Self, _: &ZwpTextInputManagerV3, _: wayland_protocols::wp::text_input::zv3::client::zwp_text_input_manager_v3::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
