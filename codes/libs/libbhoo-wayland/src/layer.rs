//! Native Wayland `zwlr_layer_shell_v1` overlay/panel runner for SpectreOS shell surfaces.
//!
//! Powers status bars, docks, notification popups, volume/brightness OSDs, launcher sheets,
//! and overlays using the exact same `libbhoo` + EGL 1.5 / GLES 3.0 stack.

use crate::{
    FrameAction,
    egl::{EglContext, EglWindowSurface, resolve_ui_font},
    input::{InputQueue, evdev_to_bhoo_key},
};
use bhoo::{DrawCommand, Frame, MotionPreference, PointerKind, Rect, RippleStyle, Ui};
use std::{
    ffi::c_void,
    ops::{BitOr, BitOrAssign},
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
use wayland_protocols::wp::{
    fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::{self, WpFractionalScaleV1},
    },
    viewporter::client::{wp_viewport::WpViewport, wp_viewporter::WpViewporter},
};
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::{self, ZwlrLayerShellV1},
    zwlr_layer_surface_v1::{self, ZwlrLayerSurfaceV1},
};

/// Z-order layer for a `zwlr_layer_shell_v1` surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layer {
    Background,
    Bottom,
    #[default]
    Top,
    Overlay,
}

impl Layer {
    fn to_wl(self) -> zwlr_layer_shell_v1::Layer {
        match self {
            Layer::Background => zwlr_layer_shell_v1::Layer::Background,
            Layer::Bottom => zwlr_layer_shell_v1::Layer::Bottom,
            Layer::Top => zwlr_layer_shell_v1::Layer::Top,
            Layer::Overlay => zwlr_layer_shell_v1::Layer::Overlay,
        }
    }
}

/// Edge anchor bitmask for a layer-shell surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Anchor(u32);

impl Anchor {
    pub const NONE: Self = Self(0);
    pub const TOP: Self = Self(1);
    pub const BOTTOM: Self = Self(2);
    pub const LEFT: Self = Self(4);
    pub const RIGHT: Self = Self(8);

    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    fn to_wl(self) -> zwlr_layer_surface_v1::Anchor {
        let mut a = zwlr_layer_surface_v1::Anchor::empty();
        if self.contains(Self::TOP) {
            a |= zwlr_layer_surface_v1::Anchor::Top;
        }
        if self.contains(Self::BOTTOM) {
            a |= zwlr_layer_surface_v1::Anchor::Bottom;
        }
        if self.contains(Self::LEFT) {
            a |= zwlr_layer_surface_v1::Anchor::Left;
        }
        if self.contains(Self::RIGHT) {
            a |= zwlr_layer_surface_v1::Anchor::Right;
        }
        a
    }
}

impl BitOr for Anchor {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self::Output {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for Anchor {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

/// Keyboard focus policy for a layer-shell surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyboardInteractivity {
    #[default]
    None,
    Exclusive,
    OnDemand,
}

impl KeyboardInteractivity {
    fn to_wl(self) -> zwlr_layer_surface_v1::KeyboardInteractivity {
        match self {
            KeyboardInteractivity::None => zwlr_layer_surface_v1::KeyboardInteractivity::None,
            KeyboardInteractivity::Exclusive => {
                zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive
            }
            KeyboardInteractivity::OnDemand => {
                zwlr_layer_surface_v1::KeyboardInteractivity::OnDemand
            }
        }
    }
}

/// Outer margins around an anchored layer-shell surface (logical pixels).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Margins {
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
    pub left: i32,
}

/// Configuration for a SpectreOS layer-shell overlay or panel.
#[derive(Clone, Debug)]
pub struct LayerConfig {
    /// Layer namespace (e.g. `"org.spectreos.statusbar"`, `"org.spectreos.osd"`).
    pub namespace: String,
    pub layer: Layer,
    pub anchor: Anchor,
    /// Desired logical `[width, height]`. Use `0` on an axis anchored on both edges to stretch.
    pub size: [u32; 2],
    /// Space reserved from normal windows (`> 0` docks the panel, `0` floats, `-1` spans).
    pub exclusive_zone: i32,
    pub margins: Margins,
    pub keyboard_interactivity: KeyboardInteractivity,
    pub padding: f32,
    pub gap: f32,
    pub font: Option<PathBuf>,
    pub motion: MotionPreference,
    pub ripple_style: RippleStyle,
}

impl Default for LayerConfig {
    fn default() -> Self {
        Self {
            namespace: "org.spectreos.layer".into(),
            layer: Layer::Top,
            anchor: Anchor::TOP | Anchor::LEFT | Anchor::RIGHT,
            size: [0, 48],
            exclusive_zone: 48,
            margins: Margins::default(),
            keyboard_interactivity: KeyboardInteractivity::None,
            padding: 0.0,
            gap: 8.0,
            font: None,
            motion: MotionPreference::Full,
            ripple_style: RippleStyle::default(),
        }
    }
}

struct LayerState {
    compositor: Option<WlCompositor>,
    layer_shell: Option<ZwlrLayerShellV1>,
    seat: Option<WlSeat>,
    output: Option<WlOutput>,
    viewporter: Option<WpViewporter>,
    fractional_scale_mgr: Option<WpFractionalScaleManagerV1>,

    pointer: Option<WlPointer>,
    touch: Option<WlTouch>,
    keyboard: Option<WlKeyboard>,

    logical_width: u32,
    logical_height: u32,
    scale: f32,
    output_scale: i32,
    configured: bool,
    needs_redraw: bool,
    frame_pending: bool,
    should_exit: bool,

    input: InputQueue,
}

impl LayerState {
    fn new(size: [u32; 2]) -> Self {
        Self {
            compositor: None,
            layer_shell: None,
            seat: None,
            output: None,
            viewporter: None,
            fractional_scale_mgr: None,
            pointer: None,
            touch: None,
            keyboard: None,
            logical_width: size[0],
            logical_height: size[1],
            scale: 1.0,
            output_scale: 1,
            configured: false,
            needs_redraw: true,
            frame_pending: false,
            should_exit: false,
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
}

/// Run a SpectreOS Wayland layer-shell surface (`zwlr_layer_shell_v1`) rendered with `libbhoo`.
pub fn run_layer(
    config: LayerConfig,
    mut build: impl FnMut(&mut Frame<'_>) -> FrameAction,
) -> Result<(), String> {
    let font_path = resolve_ui_font(config.font.as_deref())?;
    let conn = Connection::connect_to_env()
        .map_err(|e| format!("Failed to connect to Wayland display: {e}"))?;
    let mut event_queue = conn.new_event_queue::<LayerState>();
    let qh = event_queue.handle();

    let display = conn.display();
    let _registry = display.get_registry(&qh, ());

    let mut state = LayerState::new(config.size);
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
    let layer_shell = state
        .layer_shell
        .clone()
        .ok_or_else(|| "Compositor did not advertise zwlr_layer_shell_v1".to_string())?;

    let wl_surface = compositor.create_surface(&qh, ());
    let layer_surface = layer_shell.get_layer_surface(
        &wl_surface,
        state.output.as_ref(),
        config.layer.to_wl(),
        config.namespace.clone(),
        &qh,
        (),
    );
    layer_surface.set_anchor(config.anchor.to_wl());
    layer_surface.set_size(config.size[0], config.size[1]);
    layer_surface.set_exclusive_zone(config.exclusive_zone);
    layer_surface.set_margin(
        config.margins.top,
        config.margins.right,
        config.margins.bottom,
        config.margins.left,
    );
    layer_surface.set_keyboard_interactivity(config.keyboard_interactivity.to_wl());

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
        .map_err(|e| format!("Wayland layer configure roundtrip failed: {e}"))?;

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
            && state.logical_width > 0
            && state.logical_height > 0
            && (!state.frame_pending || !state.input.is_empty());
        if ready_to_draw {
            state.needs_redraw = false;
            let scale = state.effective_scale();
            let logical_w = state.logical_width;
            let logical_h = state.logical_height;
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
            ui.frame_into(input, content, config.gap, &mut commands, |frame| {
                action = build(frame);
            });

            let want_more = matches!(action, FrameAction::Redraw)
                || (matches!(action, FrameAction::Wait)
                    && (ui.needs_redraw() || !state.input.is_empty()));
            if want_more && !state.frame_pending {
                let _ = wl_surface.frame(&qh, ());
                state.frame_pending = true;
            }

            if let Some(ref mut surf) = egl_surface {
                let effective_scale = phys_w as f32 / logical_w as f32;
                egl.render_and_swap(surf, &commands, phys_w, phys_h, effective_scale, 0)?;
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
            && state.logical_width > 0
            && state.logical_height > 0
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
    layer_surface.destroy();
    wl_surface.destroy();
    Ok(())
}

impl Dispatch<WlRegistry, ()> for LayerState {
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
                "zwlr_layer_shell_v1" => {
                    state.layer_shell =
                        Some(registry.bind::<ZwlrLayerShellV1, _, _>(name, version.min(4), qh, ()));
                }
                "wl_seat" => {
                    state.seat = Some(registry.bind::<WlSeat, _, _>(name, version.min(7), qh, ()));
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
                _ => {}
            }
        }
    }
}

impl Dispatch<ZwlrLayerSurfaceV1, ()> for LayerState {
    fn event(
        state: &mut Self,
        surface: &ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            zwlr_layer_surface_v1::Event::Configure {
                serial,
                width,
                height,
            } => {
                surface.ack_configure(serial);
                if width > 0 {
                    state.logical_width = width;
                }
                if height > 0 {
                    state.logical_height = height;
                }
                state.configured = true;
                state.needs_redraw = true;
            }
            zwlr_layer_surface_v1::Event::Closed => {
                state.should_exit = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<WlOutput, ()> for LayerState {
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

impl Dispatch<WpFractionalScaleV1, ()> for LayerState {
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

impl Dispatch<WlSeat, ()> for LayerState {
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

impl Dispatch<WlPointer, ()> for LayerState {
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
                button: 0x110,
                state: WEnum::Value(btn_state),
                ..
            } => {
                let pressed = btn_state == wl_pointer::ButtonState::Pressed;
                state.input.kind = PointerKind::Mouse;
                state.input.push_pointer(pressed, !pressed, false);
                state.needs_redraw = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<WlTouch, ()> for LayerState {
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

impl Dispatch<WlKeyboard, ()> for LayerState {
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

impl Dispatch<WlCallback, ()> for LayerState {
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

impl Dispatch<WlCompositor, ()> for LayerState {
    fn event(_: &mut Self, _: &WlCompositor, _: wayland_client::protocol::wl_compositor::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WlSurface, ()> for LayerState {
    fn event(_: &mut Self, _: &WlSurface, _: wayland_client::protocol::wl_surface::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<ZwlrLayerShellV1, ()> for LayerState {
    fn event(_: &mut Self, _: &ZwlrLayerShellV1, _: zwlr_layer_shell_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WpViewporter, ()> for LayerState {
    fn event(_: &mut Self, _: &WpViewporter, _: wayland_protocols::wp::viewporter::client::wp_viewporter::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WpViewport, ()> for LayerState {
    fn event(_: &mut Self, _: &WpViewport, _: wayland_protocols::wp::viewporter::client::wp_viewport::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}
impl Dispatch<WpFractionalScaleManagerV1, ()> for LayerState {
    fn event(_: &mut Self, _: &WpFractionalScaleManagerV1, _: wayland_protocols::wp::fractional_scale::v1::client::wp_fractional_scale_manager_v1::Event, _: &(), _: &Connection, _: &QueueHandle<Self>) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchor_bitmask_combines_and_checks_edges() {
        let bar = Anchor::TOP | Anchor::LEFT | Anchor::RIGHT;
        assert!(bar.contains(Anchor::TOP));
        assert!(bar.contains(Anchor::LEFT));
        assert!(bar.contains(Anchor::RIGHT));
        assert!(!bar.contains(Anchor::BOTTOM));
    }
}
