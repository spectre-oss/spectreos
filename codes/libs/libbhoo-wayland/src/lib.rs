//! Native SpectreOS Wayland platform runtime for `libbhoo`.
//!
//! Provides:
//! - [`run_window`] (`xdg_toplevel` application windows with fractional scaling & `zwp_text_input_v3`)
//! - [`run_layer`] (`zwlr_layer_shell_v1` overlays, panels, status bars, OSDs — feature `layer-shell`)
//! - [`egl`] (direct EGL 1.5 + GLES 3.0 context & `WlEglSurface` wrapper bound to `bhoo::GlesRenderer`)
//! - [`input`] (unified `bhoo::Input` queue and evdev key translation)

pub mod egl;
pub mod input;
#[cfg(feature = "layer-shell")]
pub mod layer;
pub mod window;

pub use bhoo;
pub use egl::{EglContext, EglWindowSurface, resolve_ui_font};
pub use input::InputQueue;
#[cfg(feature = "layer-shell")]
pub use layer::{Anchor, KeyboardInteractivity, Layer, LayerConfig, Margins, run_layer};
pub use window::{WindowConfig, run_window};

/// Action returned after building a `bhoo::Frame`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameAction {
    /// Sleep until the next Wayland event or `libbhoo` animation timer.
    #[default]
    Wait,
    /// Immediately schedule another frame.
    Redraw,
    /// Present this frame, then close the surface and exit the loop.
    Exit,
}
