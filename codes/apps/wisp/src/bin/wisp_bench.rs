//! Reproducible Wayland EGL + GLES3 + `wp_presentation` animation benchmark and
//! matched-progress visual capture runner for Wisp.
//!
//! Runs the exact `WispShell` + `bhoo::Ui` + `bhoo::GlesRenderer` pipeline against a
//! Wayland compositor (e.g. headless Weston at 60 Hz with Mesa `llvmpipe`) and emits
//! structured JSON with presentation intervals (p50/p95/p99), missed refresh deadlines,
//! process CPU time, and UI / render / submission timings.

mod bench_timing;

use bhoo::glow::{self, HasContext};
use std::{
    ffi::{CString, c_char, c_void},
    fs,
    io::Write,
    path::{Path, PathBuf},
    ptr,
    time::Instant,
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    protocol::{
        wl_callback, wl_compositor, wl_output, wl_registry, wl_surface,
    },
};
use wayland_egl::WlEglSurface;
use wayland_protocols::{
    wp::presentation_time::client::{wp_presentation, wp_presentation_feedback},
    xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base},
};
use wisp::{
    BenchmarkSwipe, NoopEmbeddedApps, WispShell,
    settings::RecentsAnimation,
};

mod egl_ffi {
    use super::*;

    pub type EGLDisplay = *mut c_void;
    pub type EGLContext = *mut c_void;
    pub type EGLSurface = *mut c_void;
    pub type EGLConfig = *mut c_void;
    pub type EGLint = i32;
    pub type EGLenum = u32;
    pub type EGLBoolean = u32;

    pub const EGL_FALSE: EGLBoolean = 0;
    pub const EGL_NONE: EGLint = 0x3038;
    pub const EGL_SURFACE_TYPE: EGLint = 0x3033;
    pub const EGL_WINDOW_BIT: EGLint = 0x0004;
    pub const EGL_RED_SIZE: EGLint = 0x3024;
    pub const EGL_GREEN_SIZE: EGLint = 0x3023;
    pub const EGL_BLUE_SIZE: EGLint = 0x3022;
    pub const EGL_ALPHA_SIZE: EGLint = 0x3021;
    pub const EGL_RENDERABLE_TYPE: EGLint = 0x3040;
    pub const EGL_OPENGL_ES3_BIT: EGLint = 0x0040;
    pub const EGL_OPENGL_ES_API: EGLenum = 0x30A0;
    pub const EGL_CONTEXT_CLIENT_VERSION: EGLint = 0x3098;
    pub const EGL_PLATFORM_WAYLAND_KHR: EGLenum = 0x31D8;

    #[link(name = "EGL")]
    unsafe extern "C" {
        pub fn eglGetDisplay(display_id: *mut c_void) -> EGLDisplay;
        pub fn eglGetPlatformDisplay(
            platform: EGLenum,
            native_display: *mut c_void,
            attrib_list: *const isize,
        ) -> EGLDisplay;
        pub fn eglInitialize(dpy: EGLDisplay, major: *mut EGLint, minor: *mut EGLint) -> EGLBoolean;
        pub fn eglBindAPI(api: EGLenum) -> EGLBoolean;
        pub fn eglChooseConfig(
            dpy: EGLDisplay,
            attrib_list: *const EGLint,
            configs: *mut EGLConfig,
            config_size: EGLint,
            num_config: *mut EGLint,
        ) -> EGLBoolean;
        pub fn eglCreateContext(
            dpy: EGLDisplay,
            config: EGLConfig,
            share_context: EGLContext,
            attrib_list: *const EGLint,
        ) -> EGLContext;
        pub fn eglCreateWindowSurface(
            dpy: EGLDisplay,
            config: EGLConfig,
            win: *mut c_void,
            attrib_list: *const EGLint,
        ) -> EGLSurface;
        pub fn eglDestroySurface(dpy: EGLDisplay, surface: EGLSurface) -> EGLBoolean;
        pub fn eglDestroyContext(dpy: EGLDisplay, ctx: EGLContext) -> EGLBoolean;
        pub fn eglTerminate(dpy: EGLDisplay) -> EGLBoolean;
        pub fn eglMakeCurrent(
            dpy: EGLDisplay,
            draw: EGLSurface,
            read: EGLSurface,
            ctx: EGLContext,
        ) -> EGLBoolean;
        pub fn eglSwapBuffers(dpy: EGLDisplay, surface: EGLSurface) -> EGLBoolean;
        pub fn eglSwapInterval(dpy: EGLDisplay, interval: EGLint) -> EGLBoolean;
        pub fn eglGetProcAddress(procname: *const c_char) -> *const c_void;
        pub fn eglGetError() -> EGLint;
    }
}

#[derive(Clone, Copy, Debug)]
struct PresentedEvent {
    frame_id: u64,
    ts_ns: u64,
    refresh_ns: u64,
    seq: u64,
}

#[derive(Default)]
struct WaylandState {
    compositor: Option<wl_compositor::WlCompositor>,
    wm_base: Option<xdg_wm_base::XdgWmBase>,
    output: Option<wl_output::WlOutput>,
    presentation: Option<wp_presentation::WpPresentation>,
    output_refresh_mhz: i32,
    output_scale: i32,
    output_mode_px: [i32; 2],
    configured: bool,
    closed: bool,
    last_frame_done: u64,
    presented: Vec<PresentedEvent>,
    discarded: Vec<u64>,
}

impl Dispatch<wl_registry::WlRegistry, ()> for WaylandState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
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
                        Some(registry.bind::<wl_compositor::WlCompositor, _, _>(name, version.min(5), qh, ()));
                }
                "xdg_wm_base" => {
                    state.wm_base =
                        Some(registry.bind::<xdg_wm_base::XdgWmBase, _, _>(name, version.min(5), qh, ()));
                }
                "wl_output" if state.output.is_none() => {
                    state.output =
                        Some(registry.bind::<wl_output::WlOutput, _, _>(name, version.min(4), qh, ()));
                }
                "wp_presentation" => {
                    state.presentation = Some(
                        registry.bind::<wp_presentation::WpPresentation, _, _>(
                            name,
                            version.min(2),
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

impl Dispatch<wl_compositor::WlCompositor, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &wl_compositor::WlCompositor,
        _: wl_compositor::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &wl_surface::WlSurface,
        _: wl_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wl_output::WlOutput, ()> for WaylandState {
    fn event(
        state: &mut Self,
        _: &wl_output::WlOutput,
        event: wl_output::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_output::Event::Mode {
                width,
                height,
                refresh,
                ..
            } => {
                state.output_mode_px = [width, height];
                if refresh > 0 {
                    state.output_refresh_mhz = refresh;
                }
            }
            wl_output::Event::Scale { factor } => {
                state.output_scale = factor;
            }
            _ => {}
        }
    }
}

impl Dispatch<xdg_wm_base::XdgWmBase, ()> for WaylandState {
    fn event(
        _: &mut Self,
        wm: &xdg_wm_base::XdgWmBase,
        event: xdg_wm_base::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_wm_base::Event::Ping { serial } = event {
            wm.pong(serial);
        }
    }
}

impl Dispatch<xdg_surface::XdgSurface, ()> for WaylandState {
    fn event(
        state: &mut Self,
        surface: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_surface::Event::Configure { serial } = event {
            surface.ack_configure(serial);
            state.configured = true;
        }
    }
}

impl Dispatch<xdg_toplevel::XdgToplevel, ()> for WaylandState {
    fn event(
        state: &mut Self,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let xdg_toplevel::Event::Close = event {
            state.closed = true;
        }
    }
}

impl Dispatch<wl_callback::WlCallback, u64> for WaylandState {
    fn event(
        state: &mut Self,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        frame_id: &u64,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_callback::Event::Done { .. } = event {
            state.last_frame_done = state.last_frame_done.max(*frame_id);
        }
    }
}

impl Dispatch<wp_presentation::WpPresentation, ()> for WaylandState {
    fn event(
        _: &mut Self,
        _: &wp_presentation::WpPresentation,
        _: wp_presentation::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, u64> for WaylandState {
    fn event(
        state: &mut Self,
        _: &wp_presentation_feedback::WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        frame_id: &u64,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wp_presentation_feedback::Event::Presented {
                tv_sec_hi,
                tv_sec_lo,
                tv_nsec,
                refresh,
                seq_hi,
                seq_lo,
                ..
            } => {
                let sec = ((tv_sec_hi as u64) << 32) | (tv_sec_lo as u64);
                let ts_ns = sec.saturating_mul(1_000_000_000).saturating_add(tv_nsec as u64);
                let seq = ((seq_hi as u64) << 32) | (seq_lo as u64);
                state.presented.push(PresentedEvent {
                    frame_id: *frame_id,
                    ts_ns,
                    refresh_ns: refresh as u64,
                    seq,
                });
            }
            wp_presentation_feedback::Event::Discarded => {
                state.discarded.push(*frame_id);
            }
            _ => {}
        }
    }
}

struct EglWindow {
    bhoo_renderer: Option<bhoo::GlesRenderer>,
    gl_helper: Option<glow::Context>,
    display: egl_ffi::EGLDisplay,
    context: egl_ffi::EGLContext,
    surface: egl_ffi::EGLSurface,
    _wl_egl: WlEglSurface,
    gl_vendor: String,
    gl_renderer: String,
    gl_version: String,
}

impl EglWindow {
    fn new(
        conn: &Connection,
        wl_surface: &wl_surface::WlSurface,
        phys_size: [u32; 2],
        font_path: &Path,
        require_software: bool,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let wl_egl = WlEglSurface::new(wl_surface.id(), phys_size[0] as i32, phys_size[1] as i32)?;
        let wl_display_ptr = conn.backend().display_ptr() as *mut c_void;
        let (display, context, surface) = unsafe {
            let mut dpy = egl_ffi::eglGetPlatformDisplay(
                egl_ffi::EGL_PLATFORM_WAYLAND_KHR,
                wl_display_ptr,
                ptr::null(),
            );
            if dpy.is_null() {
                dpy = egl_ffi::eglGetDisplay(wl_display_ptr);
            }
            if dpy.is_null() {
                return Err("eglGetPlatformDisplay returned null".into());
            }
            let (mut major, mut minor) = (0, 0);
            if egl_ffi::eglInitialize(dpy, &mut major, &mut minor) == egl_ffi::EGL_FALSE {
                return Err(format!("eglInitialize failed: 0x{:x}", egl_ffi::eglGetError()).into());
            }
            if egl_ffi::eglBindAPI(egl_ffi::EGL_OPENGL_ES_API) == egl_ffi::EGL_FALSE {
                return Err(format!("eglBindAPI failed: 0x{:x}", egl_ffi::eglGetError()).into());
            }
            let config_attribs = [
                egl_ffi::EGL_SURFACE_TYPE,
                egl_ffi::EGL_WINDOW_BIT,
                egl_ffi::EGL_RENDERABLE_TYPE,
                egl_ffi::EGL_OPENGL_ES3_BIT,
                egl_ffi::EGL_RED_SIZE,
                8,
                egl_ffi::EGL_GREEN_SIZE,
                8,
                egl_ffi::EGL_BLUE_SIZE,
                8,
                egl_ffi::EGL_ALPHA_SIZE,
                8,
                egl_ffi::EGL_NONE,
            ];
            let mut cfg: egl_ffi::EGLConfig = ptr::null_mut();
            let mut num = 0;
            if egl_ffi::eglChooseConfig(dpy, config_attribs.as_ptr(), &mut cfg, 1, &mut num)
                == egl_ffi::EGL_FALSE
                || num == 0
            {
                return Err("eglChooseConfig returned no GLES3 config".into());
            }
            let ctx_attribs = [egl_ffi::EGL_CONTEXT_CLIENT_VERSION, 3, egl_ffi::EGL_NONE];
            let ctx = egl_ffi::eglCreateContext(dpy, cfg, ptr::null_mut(), ctx_attribs.as_ptr());
            if ctx.is_null() {
                return Err(format!("eglCreateContext failed: 0x{:x}", egl_ffi::eglGetError()).into());
            }
            let surf = egl_ffi::eglCreateWindowSurface(
                dpy,
                cfg,
                wl_egl.ptr() as *mut c_void,
                ptr::null(),
            );
            if surf.is_null() {
                return Err(
                    format!("eglCreateWindowSurface failed: 0x{:x}", egl_ffi::eglGetError()).into(),
                );
            }
            if egl_ffi::eglMakeCurrent(dpy, surf, surf, ctx) == egl_ffi::EGL_FALSE {
                return Err(format!("eglMakeCurrent failed: 0x{:x}", egl_ffi::eglGetError()).into());
            }
            // Explicit wl_surface.frame pacing gives clean presentation feedback without
            // hidden blocking inside Mesa's eglSwapBuffers.
            egl_ffi::eglSwapInterval(dpy, 0);
            (dpy, ctx, surf)
        };

        let load_gl = || unsafe {
            glow::Context::from_loader_function(|name| {
                let c = CString::new(name).unwrap();
                egl_ffi::eglGetProcAddress(c.as_ptr())
            })
        };
        let gl_helper = load_gl();
        let (gl_vendor, gl_renderer, gl_version) = unsafe {
            (
                gl_helper.get_parameter_string(glow::VENDOR),
                gl_helper.get_parameter_string(glow::RENDERER),
                gl_helper.get_parameter_string(glow::VERSION),
            )
        };
        if require_software {
            let low = gl_renderer.to_ascii_lowercase();
            if !(low.contains("llvmpipe") || low.contains("softpipe") || low.contains("swrast")) {
                return Err(format!(
                    "Expected CPU software GLES renderer (llvmpipe/softpipe/swrast), got GL_RENDERER={gl_renderer:?}"
                )
                .into());
            }
        }
        let bhoo_renderer = bhoo::GlesRenderer::new(load_gl(), font_path)?;
        Ok(Self {
            bhoo_renderer: Some(bhoo_renderer),
            gl_helper: Some(gl_helper),
            display,
            context,
            surface,
            _wl_egl: wl_egl,
            gl_vendor,
            gl_renderer,
            gl_version,
        })
    }

    fn renderer_mut(&mut self) -> &mut bhoo::GlesRenderer {
        self.bhoo_renderer.as_mut().expect("renderer alive")
    }

    fn renderer(&self) -> &bhoo::GlesRenderer {
        self.bhoo_renderer.as_ref().expect("renderer alive")
    }

    fn finish(&self) {
        if let Some(gl) = &self.gl_helper {
            unsafe {
                gl.finish();
            }
        }
    }

    fn swap(&self) -> Result<(), Box<dyn std::error::Error>> {
        let ok = unsafe { egl_ffi::eglSwapBuffers(self.display, self.surface) };
        if ok == egl_ffi::EGL_FALSE {
            return Err(format!("eglSwapBuffers failed: 0x{:x}", unsafe {
                egl_ffi::eglGetError()
            })
            .into());
        }
        Ok(())
    }

    fn capture_ppm(&self, path: &Path, size: [u32; 2]) -> Result<(), Box<dyn std::error::Error>> {
        let mut rgba = vec![0u8; size[0] as usize * size[1] as usize * 4];
        let gl = self.gl_helper.as_ref().expect("gl_helper alive");
        unsafe {
            gl.finish();
            gl.read_pixels(
                0,
                0,
                size[0] as i32,
                size[1] as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut rgba)),
            );
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut file = std::io::BufWriter::new(fs::File::create(path)?);
        write!(file, "P6\n{} {}\n255\n", size[0], size[1])?;
        for row in rgba.chunks_exact(size[0] as usize * 4).rev() {
            for px in row.chunks_exact(4) {
                file.write_all(&px[..3])?;
            }
        }
        file.flush()?;
        Ok(())
    }
}

impl Drop for EglWindow {
    fn drop(&mut self) {
        // Drop GLES resources while the EGL context is still current.
        self.bhoo_renderer.take();
        self.gl_helper.take();
        unsafe {
            egl_ffi::eglMakeCurrent(
                self.display,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
            egl_ffi::eglDestroySurface(self.display, self.surface);
            egl_ffi::eglDestroyContext(self.display, self.context);
            egl_ffi::eglTerminate(self.display);
        }
    }
}

fn process_cpu_ms() -> f64 {
    let mut ts = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe {
        if libc::clock_gettime(libc::CLOCK_PROCESS_CPUTIME_ID, &mut ts) == 0 {
            return ts.tv_sec as f64 * 1000.0 + ts.tv_nsec as f64 / 1_000_000.0;
        }
    }
    0.0
}

fn rusage_ms() -> (f64, f64) {
    let mut ru = std::mem::MaybeUninit::<libc::rusage>::zeroed();
    unsafe {
        if libc::getrusage(libc::RUSAGE_SELF, ru.as_mut_ptr()) == 0 {
            let ru = ru.assume_init();
            let user = ru.ru_utime.tv_sec as f64 * 1000.0 + ru.ru_utime.tv_usec as f64 / 1000.0;
            let sys = ru.ru_stime.tv_sec as f64 * 1000.0 + ru.ru_stime.tv_usec as f64 / 1000.0;
            return (user, sys);
        }
    }
    (0.0, 0.0)
}

fn cpu_affinity_cpus() -> Vec<usize> {
    let mut set = std::mem::MaybeUninit::<libc::cpu_set_t>::zeroed();
    let mut cpus = Vec::new();
    unsafe {
        if libc::sched_getaffinity(0, std::mem::size_of::<libc::cpu_set_t>(), set.as_mut_ptr())
            == 0
        {
            let set = set.assume_init();
            for cpu in 0..1024 {
                if libc::CPU_ISSET(cpu, &set) {
                    cpus.push(cpu);
                }
            }
        }
    }
    cpus
}

fn percentile(values: &[f64], q: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut s = values.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let idx = ((s.len() - 1) as f64 * q).round() as usize;
    s[idx.min(s.len() - 1)]
}

fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        0.0
    } else {
        values.iter().sum::<f64>() / values.len() as f64
    }
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TelemetryMode {
    Full,
    Minimal,
}

#[derive(Clone, Copy, Debug)]
struct ScenarioDef {
    id: &'static str,
    category: &'static str,
    style: &'static str,
    scene: &'static str,
    heavy: bool,
    kind: ScenarioKind,
}

#[derive(Clone, Copy, Debug)]
enum ScenarioKind {
    RecentsOpen(RecentsAnimation),
    RecentsSwipe(RecentsAnimation),
    RecentsClose(RecentsAnimation),
    DrawerOpenClose,
    ShadeOpenClose,
    StressRecents(RecentsAnimation),
    StressMixedSuite,
}

const ALL_SCENARIOS: &[ScenarioDef] = &[
    // Single-transition: Slide
    ScenarioDef { id: "recents_open_slide_light", category: "single_transition", style: "Slide", scene: "light", heavy: false, kind: ScenarioKind::RecentsOpen(RecentsAnimation::Slide) },
    ScenarioDef { id: "recents_swipe_slide_light", category: "single_transition", style: "Slide", scene: "light", heavy: false, kind: ScenarioKind::RecentsSwipe(RecentsAnimation::Slide) },
    ScenarioDef { id: "recents_close_slide_light", category: "single_transition", style: "Slide", scene: "light", heavy: false, kind: ScenarioKind::RecentsClose(RecentsAnimation::Slide) },
    ScenarioDef { id: "recents_open_slide_heavy", category: "single_transition", style: "Slide", scene: "heavy", heavy: true, kind: ScenarioKind::RecentsOpen(RecentsAnimation::Slide) },
    ScenarioDef { id: "recents_swipe_slide_heavy", category: "single_transition", style: "Slide", scene: "heavy", heavy: true, kind: ScenarioKind::RecentsSwipe(RecentsAnimation::Slide) },
    ScenarioDef { id: "recents_close_slide_heavy", category: "single_transition", style: "Slide", scene: "heavy", heavy: true, kind: ScenarioKind::RecentsClose(RecentsAnimation::Slide) },
    // Single-transition: Cube
    ScenarioDef { id: "recents_open_cube_light", category: "single_transition", style: "Cube", scene: "light", heavy: false, kind: ScenarioKind::RecentsOpen(RecentsAnimation::Cube) },
    ScenarioDef { id: "recents_swipe_cube_light", category: "single_transition", style: "Cube", scene: "light", heavy: false, kind: ScenarioKind::RecentsSwipe(RecentsAnimation::Cube) },
    ScenarioDef { id: "recents_close_cube_light", category: "single_transition", style: "Cube", scene: "light", heavy: false, kind: ScenarioKind::RecentsClose(RecentsAnimation::Cube) },
    ScenarioDef { id: "recents_open_cube_heavy", category: "single_transition", style: "Cube", scene: "heavy", heavy: true, kind: ScenarioKind::RecentsOpen(RecentsAnimation::Cube) },
    ScenarioDef { id: "recents_swipe_cube_heavy", category: "single_transition", style: "Cube", scene: "heavy", heavy: true, kind: ScenarioKind::RecentsSwipe(RecentsAnimation::Cube) },
    ScenarioDef { id: "recents_close_cube_heavy", category: "single_transition", style: "Cube", scene: "heavy", heavy: true, kind: ScenarioKind::RecentsClose(RecentsAnimation::Cube) },
    // Single-transition: Tilt
    ScenarioDef { id: "recents_open_tilt_light", category: "single_transition", style: "Tilt", scene: "light", heavy: false, kind: ScenarioKind::RecentsOpen(RecentsAnimation::Tilt) },
    ScenarioDef { id: "recents_swipe_tilt_light", category: "single_transition", style: "Tilt", scene: "light", heavy: false, kind: ScenarioKind::RecentsSwipe(RecentsAnimation::Tilt) },
    ScenarioDef { id: "recents_close_tilt_light", category: "single_transition", style: "Tilt", scene: "light", heavy: false, kind: ScenarioKind::RecentsClose(RecentsAnimation::Tilt) },
    ScenarioDef { id: "recents_open_tilt_heavy", category: "single_transition", style: "Tilt", scene: "heavy", heavy: true, kind: ScenarioKind::RecentsOpen(RecentsAnimation::Tilt) },
    ScenarioDef { id: "recents_swipe_tilt_heavy", category: "single_transition", style: "Tilt", scene: "heavy", heavy: true, kind: ScenarioKind::RecentsSwipe(RecentsAnimation::Tilt) },
    ScenarioDef { id: "recents_close_tilt_heavy", category: "single_transition", style: "Tilt", scene: "heavy", heavy: true, kind: ScenarioKind::RecentsClose(RecentsAnimation::Tilt) },
    // Regression checks
    ScenarioDef { id: "drawer_open_close", category: "single_transition", style: "Drawer", scene: "default", heavy: false, kind: ScenarioKind::DrawerOpenClose },
    ScenarioDef { id: "shade_open_close", category: "single_transition", style: "Shade", scene: "default", heavy: false, kind: ScenarioKind::ShadeOpenClose },
    // Continuous stress (reported separately)
    ScenarioDef { id: "stress_recents_slide_heavy", category: "continuous_stress", style: "Slide", scene: "heavy", heavy: true, kind: ScenarioKind::StressRecents(RecentsAnimation::Slide) },
    ScenarioDef { id: "stress_recents_cube_heavy", category: "continuous_stress", style: "Cube", scene: "heavy", heavy: true, kind: ScenarioKind::StressRecents(RecentsAnimation::Cube) },
    ScenarioDef { id: "stress_recents_tilt_heavy", category: "continuous_stress", style: "Tilt", scene: "heavy", heavy: true, kind: ScenarioKind::StressRecents(RecentsAnimation::Tilt) },
    ScenarioDef { id: "stress_mixed_suite", category: "continuous_stress", style: "Mixed", scene: "heavy", heavy: true, kind: ScenarioKind::StressMixedSuite },
];

struct FrameSample {
    ui_ms: f64,
    render_record_ms: f64,
    gl_finish_ms: f64,
    submit_ms: f64,
    cmds: u32,
    quads: u32,
    flushes: u32,
    layers: u32,
    glyph_rows: u32,
    image_rows: u32,
}

struct RunMetrics {
    wall_ms: f64,
    cpu_process_ms: f64,
    cpu_user_ms: f64,
    cpu_sys_ms: f64,
    submitted_frames: usize,
    presented_frames: usize,
    discarded_frames: usize,
    refresh_hz: f64,
    refresh_source: &'static str,
    frame_budget_ms: f64,
    avg_fps: f64,
    present_p50_ms: f64,
    present_p95_ms: f64,
    present_p99_ms: f64,
    present_max_ms: f64,
    missed_deadlines: usize,
    missed_deadline_pct: f64,
    skipped_vblanks: u64,
    ui_mean_ms: f64,
    ui_p95_ms: f64,
    render_record_mean_ms: f64,
    gl_finish_mean_ms: f64,
    render_total_mean_ms: f64,
    render_total_p95_ms: f64,
    submit_mean_ms: f64,
    submit_p95_ms: f64,
    cmds_mean: f64,
    cmds_max: u32,
    quads_mean: f64,
    quads_max: u32,
    flushes_mean: f64,
    layers_mean: f64,
    layers_max: u32,
    glyph_rows_total: u64,
    image_rows_total: u64,
    present_intervals_ms: Vec<f64>,
}

struct BenchApp {
    // Drop EGL before wl_surface and Wayland Connection.
    egl: EglWindow,
    _xdg_toplevel: xdg_toplevel::XdgToplevel,
    _xdg_surface: xdg_surface::XdgSurface,
    wl_surface: wl_surface::WlSurface,
    wl_state: WaylandState,
    qh: QueueHandle<WaylandState>,
    event_queue: wayland_client::EventQueue<WaylandState>,
    conn: Connection,
    logical_size: [u32; 2],
    phys_size: [u32; 2],
    scale: f32,
    shell: Box<WispShell<NoopEmbeddedApps>>,
    ui: bhoo::Ui,
    commands: Vec<bhoo::DrawCommand>,
    compose_body: String,
    started: Instant,
    next_frame_id: u64,
    telemetry: TelemetryMode,
}

impl BenchApp {
    fn new(
        logical_size: [u32; 2],
        scale: u32,
        font_path: &Path,
        require_software: bool,
        telemetry: TelemetryMode,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let conn = Connection::connect_to_env()?;
        let mut event_queue = conn.new_event_queue::<WaylandState>();
        let qh = event_queue.handle();
        let display = conn.display();
        let _registry = display.get_registry(&qh, ());
        let mut wl_state = WaylandState::default();
        event_queue.roundtrip(&mut wl_state)?;
        event_queue.roundtrip(&mut wl_state)?;

        let compositor = wl_state
            .compositor
            .clone()
            .ok_or("Wayland compositor did not expose wl_compositor")?;
        let wm_base = wl_state
            .wm_base
            .clone()
            .ok_or("Wayland compositor did not expose xdg_wm_base")?;

        let wl_surface = compositor.create_surface(&qh, ());
        wl_surface.set_buffer_scale(scale as i32);
        let xdg_surface = wm_base.get_xdg_surface(&wl_surface, &qh, ());
        let xdg_toplevel = xdg_surface.get_toplevel(&qh, ());
        xdg_toplevel.set_title("wisp-bench".into());
        xdg_toplevel.set_app_id("org.spectreos.wisp-bench".into());
        wl_surface.commit();

        while !wl_state.configured {
            event_queue.blocking_dispatch(&mut wl_state)?;
        }

        let phys_size = [logical_size[0] * scale, logical_size[1] * scale];
        let mut egl = EglWindow::new(&conn, &wl_surface, phys_size, font_path, require_software)?;

        let mut shell = Box::new(WispShell::<NoopEmbeddedApps>::default());
        shell.configure_benchmark_scene(true);
        let prewarm = shell.prewarm_benchmark_images();
        let _ = egl.renderer_mut().prewarm_images(&prewarm);
        let _ = egl.renderer_mut().prewarm_layers(phys_size, 2);

        let mut ui = bhoo::Ui::default();
        ui.text_metrics = egl.renderer().text_metrics();

        Ok(Self {
            conn,
            event_queue,
            qh,
            wl_state,
            wl_surface,
            _xdg_surface: xdg_surface,
            _xdg_toplevel: xdg_toplevel,
            egl,
            logical_size,
            phys_size,
            scale: scale as f32,
            shell,
            ui,
            commands: Vec::with_capacity(1024),
            compose_body: String::new(),
            started: Instant::now(),
            next_frame_id: 1,
            telemetry,
        })
    }

    fn now_s(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    fn frame_rect(&self) -> bhoo::Rect {
        bhoo::Rect {
            x: 0.0,
            y: 0.0,
            width: self.logical_size[0] as f32,
            height: self.logical_size[1] as f32,
        }
    }

    fn present_one(&mut self, input: bhoo::Input) -> Result<(u64, Option<FrameSample>), Box<dyn std::error::Error>> {
        let frame_rect = self.frame_rect();
        self.ui.viewport = Some(frame_rect);
        let frame_id = self.next_frame_id;
        self.next_frame_id += 1;

        match self.telemetry {
            TelemetryMode::Full => {
                let t_ui = Instant::now();
                let shell = &mut self.shell;
                let compose_body = &mut self.compose_body;
                self.ui
                    .frame_into(input, frame_rect, 12.0, &mut self.commands, |frame| {
                        let vp = frame.viewport();
                        let inp = frame.input();
                        shell.show(frame, vp.width, vp.height, inp, compose_body);
                    });
                let ui_ms = t_ui.elapsed().as_secs_f64() * 1000.0;
                let cmds = self.commands.len() as u32;

                let t_rec = Instant::now();
                self.egl
                    .renderer_mut()
                    .render(&self.commands, self.phys_size, self.scale)?;
                let render_record_ms = t_rec.elapsed().as_secs_f64() * 1000.0;

                let t_fin = Instant::now();
                self.egl.finish();
                let gl_finish_ms = t_fin.elapsed().as_secs_f64() * 1000.0;
                let stats = self.egl.renderer().last_stats();

                let t_sub = Instant::now();
                let _cb = self.wl_surface.frame(&self.qh, frame_id);
                if let Some(pres) = &self.wl_state.presentation {
                    let _ = pres.feedback(&self.wl_surface, &self.qh, frame_id);
                }
                self.egl.swap()?;
                self.conn.flush()?;
                let submit_ms = t_sub.elapsed().as_secs_f64() * 1000.0;

                while self.wl_state.last_frame_done < frame_id && !self.wl_state.closed {
                    self.event_queue.blocking_dispatch(&mut self.wl_state)?;
                }

                Ok((
                    frame_id,
                    Some(FrameSample {
                        ui_ms,
                        render_record_ms,
                        gl_finish_ms,
                        submit_ms,
                        cmds,
                        quads: stats.quads,
                        flushes: stats.flushes,
                        layers: stats.layers,
                        glyph_rows: stats.glyph_rows,
                        image_rows: stats.image_rows,
                    }),
                ))
            }
            TelemetryMode::Minimal => {
                let shell = &mut self.shell;
                let compose_body = &mut self.compose_body;
                self.ui
                    .frame_into(input, frame_rect, 12.0, &mut self.commands, |frame| {
                        let vp = frame.viewport();
                        let inp = frame.input();
                        shell.show(frame, vp.width, vp.height, inp, compose_body);
                    });
                self.egl
                    .renderer_mut()
                    .render(&self.commands, self.phys_size, self.scale)?;
                let _cb = self.wl_surface.frame(&self.qh, frame_id);
                if let Some(pres) = &self.wl_state.presentation {
                    let _ = pres.feedback(&self.wl_surface, &self.qh, frame_id);
                }
                self.egl.swap()?;
                self.conn.flush()?;
                while self.wl_state.last_frame_done < frame_id && !self.wl_state.closed {
                    self.event_queue.blocking_dispatch(&mut self.wl_state)?;
                }
                Ok((frame_id, None))
            }
        }
    }

    fn idle_input(&self, time: f64) -> bhoo::Input {
        bhoo::Input {
            time,
            pointer_kind: bhoo::PointerKind::Touch,
            ..bhoo::Input::default()
        }
    }

    fn settle_frames(&mut self, count: usize) -> Result<(), Box<dyn std::error::Error>> {
        for _ in 0..count {
            let inp = self.idle_input(self.now_s());
            let _ = self.present_one(inp)?;
        }
        Ok(())
    }

    fn run_swipe_frames(
        &mut self,
        swipe: BenchmarkSwipe,
        samples: &mut Vec<FrameSample>,
        frame_ids: &mut Vec<u64>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let t0 = self.now_s();
        // Touch down
        let (fid, s) = self.present_one(bhoo::Input {
            time: t0,
            pointer: Some(swipe.from),
            pointer_kind: bhoo::PointerKind::Touch,
            pressed: true,
            ..bhoo::Input::default()
        })?;
        frame_ids.push(fid);
        if let Some(s) = s {
            samples.push(s);
        }

        // Continuous finger drag across frames
        loop {
            let t = self.now_s();
            let u = ((t - t0) / swipe.duration_s).clamp(0.0, 1.0) as f32;
            let x = swipe.from[0] + (swipe.to[0] - swipe.from[0]) * u;
            let y = swipe.from[1] + (swipe.to[1] - swipe.from[1]) * u;
            if u >= 1.0 {
                let (fid, s) = self.present_one(bhoo::Input {
                    time: t,
                    pointer: Some(swipe.to),
                    pointer_kind: bhoo::PointerKind::Touch,
                    released: true,
                    ..bhoo::Input::default()
                })?;
                frame_ids.push(fid);
                if let Some(s) = s {
                    samples.push(s);
                }
                break;
            }
            let (fid, s) = self.present_one(bhoo::Input {
                time: t,
                pointer: Some([x, y]),
                pointer_kind: bhoo::PointerKind::Touch,
                ..bhoo::Input::default()
            })?;
            frame_ids.push(fid);
            if let Some(s) = s {
                samples.push(s);
            }
        }

        // Coast / OverviewGlide until settled (capped at 1.2s safety bound)
        let settle_deadline = self.now_s() + 1.2;
        while self.now_s() < settle_deadline {
            let t = self.now_s();
            let (fid, s) = self.present_one(self.idle_input(t))?;
            frame_ids.push(fid);
            if let Some(s) = s {
                samples.push(s);
            }
            if !self.shell.is_animating_bench() && !self.ui.needs_redraw() {
                break;
            }
        }
        Ok(())
    }

    fn run_until_settled(
        &mut self,
        max_secs: f64,
        samples: &mut Vec<FrameSample>,
        frame_ids: &mut Vec<u64>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let deadline = self.now_s() + max_secs;
        let mut count = 0usize;
        while self.now_s() < deadline {
            let t = self.now_s();
            let (fid, s) = self.present_one(self.idle_input(t))?;
            frame_ids.push(fid);
            if let Some(s) = s {
                samples.push(s);
            }
            count += 1;
            if count >= 2 && !self.shell.is_animating_bench() && !self.ui.needs_redraw() {
                break;
            }
        }
        Ok(())
    }

    fn run_scenario_once(&mut self, def: ScenarioDef) -> Result<RunMetrics, Box<dyn std::error::Error>> {
        self.shell.configure_benchmark_scene(def.heavy);
        match def.kind {
            ScenarioKind::RecentsOpen(style) => {
                self.shell.set_recents_animation(style);
                self.shell.snap_home_bench();
            }
            ScenarioKind::RecentsSwipe(style) => {
                self.shell.set_recents_animation(style);
                self.shell.snap_overview_bench(0.0);
            }
            ScenarioKind::RecentsClose(style) => {
                self.shell.set_recents_animation(style);
                self.shell.snap_overview_bench(0.0);
            }
            ScenarioKind::DrawerOpenClose | ScenarioKind::ShadeOpenClose => {
                self.shell.snap_home_bench();
            }
            ScenarioKind::StressRecents(style) => {
                self.shell.set_recents_animation(style);
                self.shell.snap_home_bench();
            }
            ScenarioKind::StressMixedSuite => {
                self.shell.snap_home_bench();
            }
        }
        // Present 2 settled setup frames so layout rects (`last_overview_rect`, `last_overview_cards`)
        // and Weston's output clock are completely aligned before timing starts.
        self.settle_frames(2)?;
        self.event_queue.roundtrip(&mut self.wl_state)?;
        self.wl_state.presented.clear();
        self.wl_state.discarded.clear();

        let mut samples = Vec::with_capacity(256);
        let mut frame_ids = Vec::with_capacity(256);

        let wall_t0 = Instant::now();
        let cpu0 = process_cpu_ms();
        let (user0, sys0) = rusage_ms();

        match def.kind {
            ScenarioKind::RecentsOpen(style) => {
                self.shell.set_recents_animation(style);
                let now = self.now_s();
                self.shell.open_overview_now(now);
                self.run_until_settled(1.2, &mut samples, &mut frame_ids)?;
            }
            ScenarioKind::RecentsSwipe(style) => {
                self.shell.set_recents_animation(style);
                self.run_swipe_frames(BenchmarkSwipe::recents_right(), &mut samples, &mut frame_ids)?;
                self.run_swipe_frames(BenchmarkSwipe::recents_left(), &mut samples, &mut frame_ids)?;
            }
            ScenarioKind::RecentsClose(style) => {
                self.shell.set_recents_animation(style);
                let now = self.now_s();
                self.shell.go_home_now(now);
                self.run_until_settled(1.2, &mut samples, &mut frame_ids)?;
            }
            ScenarioKind::DrawerOpenClose => {
                let now = self.now_s();
                self.shell.start_drawer_bench(true, now);
                self.run_until_settled(1.0, &mut samples, &mut frame_ids)?;
                let now = self.now_s();
                self.shell.start_drawer_bench(false, now);
                self.run_until_settled(1.0, &mut samples, &mut frame_ids)?;
            }
            ScenarioKind::ShadeOpenClose => {
                let now = self.now_s();
                self.shell.start_shade_bench(2, now);
                self.run_until_settled(1.0, &mut samples, &mut frame_ids)?;
                let now = self.now_s();
                self.shell.start_shade_bench(0, now);
                self.run_until_settled(1.0, &mut samples, &mut frame_ids)?;
            }
            ScenarioKind::StressRecents(style) => {
                self.shell.set_recents_animation(style);
                for _cycle in 0..3 {
                    let now = self.now_s();
                    self.shell.open_overview_now(now);
                    self.run_until_settled(0.9, &mut samples, &mut frame_ids)?;
                    self.run_swipe_frames(BenchmarkSwipe::recents_right(), &mut samples, &mut frame_ids)?;
                    self.run_swipe_frames(BenchmarkSwipe::recents_left(), &mut samples, &mut frame_ids)?;
                    let now = self.now_s();
                    self.shell.go_home_now(now);
                    self.run_until_settled(0.9, &mut samples, &mut frame_ids)?;
                }
            }
            ScenarioKind::StressMixedSuite => {
                for phase in 0..18 {
                    let now = self.now_s();
                    if let Some(swipe) = self.shell.drive_benchmark_step(phase, now) {
                        self.run_swipe_frames(swipe, &mut samples, &mut frame_ids)?;
                    } else {
                        self.run_until_settled(0.9, &mut samples, &mut frame_ids)?;
                    }
                }
            }
        }

        let wall_ms = wall_t0.elapsed().as_secs_f64() * 1000.0;
        let cpu_process_ms = (process_cpu_ms() - cpu0).max(0.0);
        let (user1, sys1) = rusage_ms();
        let cpu_user_ms = (user1 - user0).max(0.0);
        let cpu_sys_ms = (sys1 - sys0).max(0.0);

        // Flush final presentation feedback events without counting this wait in wall_ms/cpu_ms.
        let last_id = frame_ids.last().copied().unwrap_or(0);
        let flush_deadline = Instant::now() + std::time::Duration::from_millis(120);
        while last_id > 0
            && !self.wl_state.presented.iter().any(|e| e.frame_id == last_id)
            && !self.wl_state.discarded.contains(&last_id)
            && Instant::now() < flush_deadline
        {
            self.event_queue.roundtrip(&mut self.wl_state)?;
        }

        let first_id = frame_ids.first().copied().unwrap_or(0);
        let mut presented: Vec<PresentedEvent> = self
            .wl_state
            .presented
            .iter()
            .copied()
            .filter(|e| e.frame_id >= first_id && e.frame_id <= last_id)
            .collect();
        presented.sort_by_key(|e| e.frame_id);

        let discarded_frames = self
            .wl_state
            .discarded
            .iter()
            .filter(|&&id| id >= first_id && id <= last_id)
            .count();

        let (refresh_ns, refresh_source) = bench_timing::frame_period(
            presented.iter().map(|event| event.refresh_ns),
            self.wl_state.output_refresh_mhz,
        );
        let frame_budget_ms = refresh_ns as f64 / 1_000_000.0;
        let refresh_hz = 1000.0 / frame_budget_ms;

        let mut present_intervals_ms = Vec::with_capacity(presented.len());
        let mut missed_deadlines = discarded_frames;
        let mut skipped_vblanks = discarded_frames as u64;
        for pair in presented.windows(2) {
            let dt_ms = pair[1].ts_ns.saturating_sub(pair[0].ts_ns) as f64 / 1_000_000.0;
            present_intervals_ms.push(dt_ms);
            let seq_diff = if pair[1].seq > 0 && pair[0].seq > 0 {
                pair[1].seq.saturating_sub(pair[0].seq)
            } else {
                0
            };
            if seq_diff > 1 {
                missed_deadlines += 1;
                skipped_vblanks += seq_diff - 1;
            } else if dt_ms > frame_budget_ms * 1.25 {
                missed_deadlines += 1;
                skipped_vblanks += ((dt_ms / frame_budget_ms).round() as u64).saturating_sub(1);
            }
        }

        let avg_dt = mean(&present_intervals_ms);
        let avg_fps = if avg_dt > 0.01 {
            1000.0 / avg_dt
        } else if wall_ms > 0.01 {
            presented.len() as f64 * 1000.0 / wall_ms
        } else {
            0.0
        };
        let denom = present_intervals_ms.len().max(1) as f64;
        let missed_deadline_pct = missed_deadlines as f64 * 100.0 / denom;

        let ui_vals: Vec<f64> = samples.iter().map(|s| s.ui_ms).collect();
        let rec_vals: Vec<f64> = samples.iter().map(|s| s.render_record_ms).collect();
        let fin_vals: Vec<f64> = samples.iter().map(|s| s.gl_finish_ms).collect();
        let ren_tot_vals: Vec<f64> = samples
            .iter()
            .map(|s| s.render_record_ms + s.gl_finish_ms)
            .collect();
        let sub_vals: Vec<f64> = samples.iter().map(|s| s.submit_ms).collect();
        let cmds_vals: Vec<f64> = samples.iter().map(|s| s.cmds as f64).collect();
        let quads_vals: Vec<f64> = samples.iter().map(|s| s.quads as f64).collect();
        let flushes_vals: Vec<f64> = samples.iter().map(|s| s.flushes as f64).collect();
        let layers_vals: Vec<f64> = samples.iter().map(|s| s.layers as f64).collect();

        Ok(RunMetrics {
            wall_ms,
            cpu_process_ms,
            cpu_user_ms,
            cpu_sys_ms,
            submitted_frames: frame_ids.len(),
            presented_frames: presented.len(),
            discarded_frames,
            refresh_hz,
            refresh_source,
            frame_budget_ms,
            avg_fps,
            present_p50_ms: percentile(&present_intervals_ms, 0.50),
            present_p95_ms: percentile(&present_intervals_ms, 0.95),
            present_p99_ms: percentile(&present_intervals_ms, 0.99),
            present_max_ms: present_intervals_ms.iter().copied().fold(0.0, f64::max),
            missed_deadlines,
            missed_deadline_pct,
            skipped_vblanks,
            ui_mean_ms: mean(&ui_vals),
            ui_p95_ms: percentile(&ui_vals, 0.95),
            render_record_mean_ms: mean(&rec_vals),
            gl_finish_mean_ms: mean(&fin_vals),
            render_total_mean_ms: mean(&ren_tot_vals),
            render_total_p95_ms: percentile(&ren_tot_vals, 0.95),
            submit_mean_ms: mean(&sub_vals),
            submit_p95_ms: percentile(&sub_vals, 0.95),
            cmds_mean: mean(&cmds_vals),
            cmds_max: samples.iter().map(|s| s.cmds).max().unwrap_or(0),
            quads_mean: mean(&quads_vals),
            quads_max: samples.iter().map(|s| s.quads).max().unwrap_or(0),
            flushes_mean: mean(&flushes_vals),
            layers_mean: mean(&layers_vals),
            layers_max: samples.iter().map(|s| s.layers).max().unwrap_or(0),
            glyph_rows_total: samples.iter().map(|s| s.glyph_rows as u64).sum(),
            image_rows_total: samples.iter().map(|s| s.image_rows as u64).sum(),
            present_intervals_ms,
        })
    }

    fn render_and_capture(&mut self, dir: &Path, name: &str, reduced: bool) -> Result<(), Box<dyn std::error::Error>> {
        self.ui.motion_preference = if reduced {
            bhoo::MotionPreference::Reduced
        } else {
            bhoo::MotionPreference::Full
        };
        let frame_rect = self.frame_rect();
        self.ui.viewport = Some(frame_rect);
        let inp = bhoo::Input {
            time: 10.0,
            pointer_kind: bhoo::PointerKind::Touch,
            ..bhoo::Input::default()
        };
        let shell = &mut self.shell;
        let compose_body = &mut self.compose_body;
        self.ui
            .frame_into(inp, frame_rect, 12.0, &mut self.commands, |frame| {
                let vp = frame.viewport();
                let inp = frame.input();
                shell.show(frame, vp.width, vp.height, inp, compose_body);
            });
        self.egl
            .renderer_mut()
            .render(&self.commands, self.phys_size, self.scale)?;
        self.egl.capture_ppm(&dir.join(format!("{name}.ppm")), self.phys_size)?;
        self.egl.swap()?;
        self.ui.motion_preference = bhoo::MotionPreference::Full;
        Ok(())
    }

    fn measure_cmds(&mut self, label: &str, cmds: &[bhoo::DrawCommand]) -> Result<(), Box<dyn std::error::Error>> {
        let phys = self.phys_size;
        let scale = self.scale;
        for _ in 0..3 {
            self.egl.renderer_mut().render(cmds, phys, scale)?;
            self.egl.finish();
        }
        let n = 20;
        let cpu0 = process_cpu_ms();
        let t0 = Instant::now();
        for _ in 0..n {
            self.egl.renderer_mut().render(cmds, phys, scale)?;
            self.egl.finish();
        }
        let wall = t0.elapsed().as_secs_f64() * 1000.0 / n as f64;
        let cpu = (process_cpu_ms() - cpu0) / n as f64;
        let st = self.egl.renderer().last_stats();
        println!(
            "MICRO {:<32} wall={:6.2}ms cpu={:6.2}ms cmds={:4} quads={:4} flushes={:3} layers={:2}",
            label, wall, cpu, cmds.len(), st.quads, st.flushes, st.layers
        );
        Ok(())
    }

    fn run_micro_profile(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let rect = self.frame_rect();
        let card = bhoo::Rect { x: 63.0, y: 120.0, width: 274.0, height: 570.0 };

        // 1. Empty clear only
        self.measure_cmds("1_clear_only", &[bhoo::DrawCommand::Clear(bhoo::Color(15, 18, 22, 255))])?;

        // 2. Single fullscreen flat rect (mode=0, radius=0)
        self.measure_cmds(
            "2_one_flat_fullscreen_rect",
            &[
                bhoo::DrawCommand::Clear(bhoo::Color(15, 18, 22, 255)),
                bhoo::DrawCommand::RoundedRect { bounds: rect, radius: 0.0, color: bhoo::Color(95, 103, 118, 255) },
            ],
        )?;

        // 3. Single fullscreen rounded rect (mode=0, radius=28)
        self.measure_cmds(
            "3_one_rounded_fullscreen_rect",
            &[
                bhoo::DrawCommand::Clear(bhoo::Color(15, 18, 22, 255)),
                bhoo::DrawCommand::RoundedRect { bounds: rect, radius: 28.0, color: bhoo::Color(95, 103, 118, 255) },
            ],
        )?;

        // 4. Single fullscreen Image quad (mode=-0.25, radius=0)
        let img = bhoo::Image::rgba(400, 832, vec![128u8; 400 * 832 * 4]).unwrap();
        let _ = self.egl.renderer_mut().prewarm_images(&[img.clone()]);
        self.measure_cmds(
            "4_one_fullscreen_image_quad",
            &[
                bhoo::DrawCommand::Clear(bhoo::Color(15, 18, 22, 255)),
                bhoo::DrawCommand::Image {
                    bounds: rect,
                    uv: [0.0, 0.0, 1.0, 1.0],
                    radius: 0.0,
                    color: bhoo::Color(255, 255, 255, 255),
                    image: img.clone(),
                },
            ],
        )?;

        // 5. Procedural wallpaper preset 0 only
        let mut wp_cmds = Vec::new();
        self.ui.viewport = Some(rect);
        let idle = self.idle_input(1.0);
        self.ui.frame_into(idle, rect, 12.0, &mut wp_cmds, |f| {
            wisp::paint_wallpaper(f, rect, 0);
        });
        self.measure_cmds("5_procedural_wallpaper_0", &wp_cmds)?;

        // 6. Single rounded layer FBO around a card-sized flat rect
        self.measure_cmds(
            "6_card_rounded_layer_fbo",
            &[
                bhoo::DrawCommand::Clear(bhoo::Color(15, 18, 22, 255)),
                bhoo::DrawCommand::PushRoundedLayer { bounds: card, radius: 26.0 },
                bhoo::DrawCommand::RoundedRect { bounds: card, radius: 0.0, color: bhoo::Color(240, 240, 244, 255) },
                bhoo::DrawCommand::PopLayer,
            ],
        )?;

        // 7. Fullscreen alpha layer FBO around 1 flat rect
        self.measure_cmds(
            "7_fullscreen_alpha_layer_fbo",
            &[
                bhoo::DrawCommand::Clear(bhoo::Color(15, 18, 22, 255)),
                bhoo::DrawCommand::PushLayer { bounds: rect, alpha: 0.5 },
                bhoo::DrawCommand::RoundedRect { bounds: rect, radius: 0.0, color: bhoo::Color(95, 103, 118, 255) },
                bhoo::DrawCommand::PopLayer,
            ],
        )?;

        // 8. Full Recents mid-swipe frames (Slide, Cube, Tilt) on heavy scene
        self.shell.configure_benchmark_scene(true);
        self.shell.snap_overview_bench(0.0);
        let idle = self.idle_input(1.0);
        let _ = self.present_one(idle)?;
        let step = self.shell.last_overview_step_bench().max(260.0);
        for (lbl, style) in [
            ("8a_recents_swipe_slide_mid", RecentsAnimation::Slide),
            ("8b_recents_swipe_cube_mid", RecentsAnimation::Cube),
            ("8c_recents_swipe_tilt_mid", RecentsAnimation::Tilt),
        ] {
            self.shell.set_recents_animation(style);
            self.shell.snap_overview_bench(step * 0.5);
            let mut cmds = Vec::new();
            let idle = self.idle_input(2.0);
            let shell = &mut self.shell;
            let body = &mut self.compose_body;
            self.ui.frame_into(idle, rect, 12.0, &mut cmds, |f| {
                let vp = f.viewport();
                let inp = f.input();
                shell.show(f, vp.width, vp.height, inp, body);
            });
            self.measure_cmds(lbl, &cmds)?;
        }

        // 9. Recents close mid-frame (heavy)
        self.shell.set_recents_animation(RecentsAnimation::Slide);
        self.shell.snap_overview_close_progress_bench(0.5);
        let mut close_cmds = Vec::new();
        {
            let idle = self.idle_input(2.0);
            let shell = &mut self.shell;
            let body = &mut self.compose_body;
            self.ui.frame_into(idle, rect, 12.0, &mut close_cmds, |f| {
                let vp = f.viewport();
                let inp = f.input();
                shell.show(f, vp.width, vp.height, inp, body);
            });
        }
        self.measure_cmds("9_recents_close_mid_heavy", &close_cmds)?;
        Ok(())
    }

    fn capture_matched_progress(&mut self, dir: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
        fs::create_dir_all(dir)?;
        let mut names = Vec::new();
        self.shell.configure_benchmark_scene(true);
        // Prime overview geometry to learn exact `step` width.
        self.shell.snap_overview_bench(0.0);
        let _ = self.present_one(self.idle_input(1.0))?;
        let step = self.shell.last_overview_step_bench().max(260.0);

        for (label, style) in [
            ("slide", RecentsAnimation::Slide),
            ("cube", RecentsAnimation::Cube),
            ("tilt", RecentsAnimation::Tilt),
        ] {
            self.shell.set_recents_animation(style);
            for (tag, p) in [("p25", 0.25f32), ("p50", 0.50), ("p75", 0.75)] {
                let name = format!("recents_open_{label}_{tag}");
                self.shell.snap_overview_open_progress_bench(p);
                self.render_and_capture(dir, &name, false)?;
                names.push(name);
            }
            for (tag, frac) in [("25", 0.25f32), ("50", 0.50), ("75", 0.75)] {
                let name = format!("recents_swipe_{label}_{tag}");
                self.shell.snap_overview_bench(step * frac);
                self.render_and_capture(dir, &name, false)?;
                names.push(name);
            }
            let close_name = format!("recents_close_{label}_p50");
            self.shell.snap_overview_close_progress_bench(0.50);
            self.render_and_capture(dir, &close_name, false)?;
            names.push(close_name);
        }

        // Reduced motion verification on Cube mid-swipe
        self.shell.set_recents_animation(RecentsAnimation::Cube);
        self.shell.snap_overview_bench(step * 0.50);
        self.render_and_capture(dir, "recents_swipe_cube_50_reduced", true)?;
        names.push("recents_swipe_cube_50_reduced".into());

        // Regression checks: Drawer and Shade mid-transition
        self.shell.snap_drawer_progress_bench(0.50);
        self.render_and_capture(dir, "drawer_open_p50", false)?;
        names.push("drawer_open_p50".into());

        self.shell.snap_shade_progress_bench(0.50);
        self.render_and_capture(dir, "shade_open_p50", false)?;
        names.push("shade_open_p50".into());

        self.shell.snap_shade_progress_bench(1.50);
        self.render_and_capture(dir, "shade_qs_p50", false)?;
        names.push("shade_qs_p50".into());

        Ok(names)
    }
}

fn read_cpu_model() -> String {
    if let Ok(txt) = fs::read_to_string("/proc/cpuinfo") {
        for line in txt.lines() {
            if let Some(rest) = line.strip_prefix("model name")
                && let Some((_, val)) = rest.split_once(':')
            {
                return val.trim().to_string();
            }
        }
    }
    "unknown".into()
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut repeats: usize = 5;
    let mut warmup: usize = 1;
    let mut width: u32 = 400;
    let mut height: u32 = 832;
    let mut scale: u32 = 2;
    let mut require_software = true;
    let mut telemetry = TelemetryMode::Full;
    let mut selected: Vec<String> = Vec::new();
    let mut capture_dir: Option<PathBuf> = None;
    let mut profile_label = String::from("host");
    let mut micro_profile = false;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--micro-profile" => micro_profile = true,
            "--repeats" => repeats = args.next().ok_or("--repeats needs value")?.parse()?,
            "--warmup" => warmup = args.next().ok_or("--warmup needs value")?.parse()?,
            "--width" => width = args.next().ok_or("--width needs value")?.parse()?,
            "--height" => height = args.next().ok_or("--height needs value")?.parse()?,
            "--scale" => scale = args.next().ok_or("--scale needs value")?.parse()?,
            "--allow-hardware" => require_software = false,
            "--require-software" => require_software = true,
            "--profile-label" => profile_label = args.next().ok_or("--profile-label needs value")?,
            "--telemetry" => {
                let v = args.next().ok_or("--telemetry needs value")?;
                telemetry = match v.as_str() {
                    "full" => TelemetryMode::Full,
                    "minimal" => TelemetryMode::Minimal,
                    _ => return Err(format!("Unknown --telemetry {v}").into()),
                };
            }
            "--scenarios" => {
                let raw = args.next().ok_or("--scenarios needs comma-separated IDs")?;
                for item in raw.split(',').map(str::trim).filter(|s| !s.is_empty()) {
                    selected.push(item.to_string());
                }
            }
            "--capture-dir" => {
                capture_dir = Some(PathBuf::from(
                    args.next().ok_or("--capture-dir needs path")?,
                ));
            }
            "--list-scenarios" => {
                for s in ALL_SCENARIOS {
                    println!("{} ({}, {}, {})", s.id, s.category, s.style, s.scene);
                }
                return Ok(());
            }
            other => return Err(format!("Unknown argument: {other}").into()),
        }
    }

    let font_path = std::env::var_os("BHOO_FONT")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf"));
    if !font_path.is_file() {
        return Err(format!("Font not found at {} (set BHOO_FONT)", font_path.display()).into());
    }

    let mut app = BenchApp::new([width, height], scale, &font_path, require_software, telemetry)?;

    if micro_profile {
        app.run_micro_profile()?;
        return Ok(());
    }

    if let Some(dir) = capture_dir {
        let names = app.capture_matched_progress(&dir)?;
        println!(
            "{{\"mode\":\"capture\",\"gl_renderer\":{},\"gl_version\":{},\"phys_size\":[{},{}],\"scale\":{},\"captures\":[{}]}}",
            json_escape(&app.egl.gl_renderer),
            json_escape(&app.egl.gl_version),
            app.phys_size[0],
            app.phys_size[1],
            scale,
            names.iter().map(|n| json_escape(n)).collect::<Vec<_>>().join(",")
        );
        return Ok(());
    }

    let scenarios: Vec<ScenarioDef> = if selected.is_empty() {
        ALL_SCENARIOS.to_vec()
    } else {
        let mut out = Vec::new();
        for id in &selected {
            let def = ALL_SCENARIOS
                .iter()
                .copied()
                .find(|s| s.id == id)
                .ok_or_else(|| format!("Unknown scenario ID: {id}"))?;
            out.push(def);
        }
        out
    };

    let affinity = cpu_affinity_cpus();
    let cpu_model = read_cpu_model();
    let total_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let lp_threads = std::env::var("LP_NUM_THREADS").unwrap_or_else(|_| "default".into());
    let output_hz = if app.wl_state.output_refresh_mhz > 0 {
        app.wl_state.output_refresh_mhz as f64 / 1000.0
    } else {
        60.0
    };

    let mut scenario_jsons = Vec::new();
    for def in scenarios {
        for _ in 0..warmup {
            let _ = app.run_scenario_once(def)?;
        }
        let mut runs = Vec::with_capacity(repeats);
        for _ in 0..repeats {
            runs.push(app.run_scenario_once(def)?);
        }

        let run_entries: Vec<String> = runs
            .iter()
            .map(|r| {
                format!(
                    concat!(
                        "{{\"wall_ms\":{:.3},\"cpu_process_ms\":{:.3},\"cpu_user_ms\":{:.3},\"cpu_sys_ms\":{:.3},",
                        "\"cpu_ms_per_frame\":{:.3},\"submitted_frames\":{},\"presented_frames\":{},\"discarded_frames\":{},",
                        "\"refresh_hz\":{:.3},\"refresh_source\":{},\"frame_budget_ms\":{:.3},\"avg_fps\":{:.2},",
                        "\"present_p50_ms\":{:.3},\"present_p95_ms\":{:.3},\"present_p99_ms\":{:.3},\"present_max_ms\":{:.3},",
                        "\"missed_deadlines\":{},\"missed_deadline_pct\":{:.2},\"skipped_vblanks\":{},",
                        "\"ui_mean_ms\":{:.3},\"ui_p95_ms\":{:.3},\"render_record_mean_ms\":{:.3},\"gl_finish_mean_ms\":{:.3},",
                        "\"render_total_mean_ms\":{:.3},\"render_total_p95_ms\":{:.3},\"submit_mean_ms\":{:.3},\"submit_p95_ms\":{:.3},",
                        "\"cmds_mean\":{:.1},\"cmds_max\":{},\"quads_mean\":{:.1},\"quads_max\":{},",
                        "\"flushes_mean\":{:.1},\"layers_mean\":{:.2},\"layers_max\":{},",
                        "\"glyph_rows_total\":{},\"image_rows_total\":{}}}"
                    ),
                    r.wall_ms,
                    r.cpu_process_ms,
                    r.cpu_user_ms,
                    r.cpu_sys_ms,
                    r.cpu_process_ms / r.presented_frames.max(1) as f64,
                    r.submitted_frames,
                    r.presented_frames,
                    r.discarded_frames,
                    r.refresh_hz,
                    json_escape(r.refresh_source),
                    r.frame_budget_ms,
                    r.avg_fps,
                    r.present_p50_ms,
                    r.present_p95_ms,
                    r.present_p99_ms,
                    r.present_max_ms,
                    r.missed_deadlines,
                    r.missed_deadline_pct,
                    r.skipped_vblanks,
                    r.ui_mean_ms,
                    r.ui_p95_ms,
                    r.render_record_mean_ms,
                    r.gl_finish_mean_ms,
                    r.render_total_mean_ms,
                    r.render_total_p95_ms,
                    r.submit_mean_ms,
                    r.submit_p95_ms,
                    r.cmds_mean,
                    r.cmds_max,
                    r.quads_mean,
                    r.quads_max,
                    r.flushes_mean,
                    r.layers_mean,
                    r.layers_max,
                    r.glyph_rows_total,
                    r.image_rows_total,
                )
            })
            .collect();

        // Median summary across repeats + pooled presentation intervals for accurate tail percentiles
        let all_intervals: Vec<f64> = runs
            .iter()
            .flat_map(|r| r.present_intervals_ms.iter().copied())
            .collect();
        let med_fps = percentile(&runs.iter().map(|r| r.avg_fps).collect::<Vec<_>>(), 0.50);
        let med_cpu = percentile(&runs.iter().map(|r| r.cpu_process_ms).collect::<Vec<_>>(), 0.50);
        let med_cpu_pf = percentile(
            &runs
                .iter()
                .map(|r| r.cpu_process_ms / r.presented_frames.max(1) as f64)
                .collect::<Vec<_>>(),
            0.50,
        );
        let med_wall = percentile(&runs.iter().map(|r| r.wall_ms).collect::<Vec<_>>(), 0.50);
        let med_missed = percentile(
            &runs.iter().map(|r| r.missed_deadlines as f64).collect::<Vec<_>>(),
            0.50,
        );
        let med_missed_pct = percentile(
            &runs.iter().map(|r| r.missed_deadline_pct).collect::<Vec<_>>(),
            0.50,
        );
        let med_ui = percentile(&runs.iter().map(|r| r.ui_mean_ms).collect::<Vec<_>>(), 0.50);
        let med_rec = percentile(
            &runs.iter().map(|r| r.render_record_mean_ms).collect::<Vec<_>>(),
            0.50,
        );
        let med_fin = percentile(
            &runs.iter().map(|r| r.gl_finish_mean_ms).collect::<Vec<_>>(),
            0.50,
        );
        let med_ren = percentile(
            &runs.iter().map(|r| r.render_total_mean_ms).collect::<Vec<_>>(),
            0.50,
        );
        let med_sub = percentile(&runs.iter().map(|r| r.submit_mean_ms).collect::<Vec<_>>(), 0.50);
        let med_cmds = percentile(&runs.iter().map(|r| r.cmds_mean).collect::<Vec<_>>(), 0.50);
        let med_quads = percentile(&runs.iter().map(|r| r.quads_mean).collect::<Vec<_>>(), 0.50);
        let med_flushes = percentile(&runs.iter().map(|r| r.flushes_mean).collect::<Vec<_>>(), 0.50);
        let med_layers = percentile(&runs.iter().map(|r| r.layers_mean).collect::<Vec<_>>(), 0.50);
        let tot_presented: usize = runs.iter().map(|r| r.presented_frames).sum();
        let tot_missed: usize = runs.iter().map(|r| r.missed_deadlines).sum();
        let tot_skipped: u64 = runs.iter().map(|r| r.skipped_vblanks).sum();
        let med_budget = runs.first().map_or(1000.0 / output_hz, |r| r.frame_budget_ms);
        let med_hz = runs.first().map_or(output_hz, |r| r.refresh_hz);

        scenario_jsons.push(format!(
            concat!(
                "{{\"id\":{},\"category\":{},\"style\":{},\"scene\":{},",
                "\"summary\":{{\"repeats\":{},\"refresh_hz\":{:.3},\"refresh_source\":{},\"frame_budget_ms\":{:.3},",
                "\"median_avg_fps\":{:.2},\"pooled_p50_ms\":{:.3},\"pooled_p95_ms\":{:.3},\"pooled_p99_ms\":{:.3},\"pooled_max_ms\":{:.3},",
                "\"median_missed_deadlines\":{:.1},\"median_missed_deadline_pct\":{:.2},",
                "\"total_presented_frames\":{},\"total_missed_deadlines\":{},\"total_skipped_vblanks\":{},",
                "\"median_wall_ms\":{:.3},\"median_cpu_process_ms\":{:.3},\"median_cpu_ms_per_frame\":{:.3},",
                "\"median_ui_ms\":{:.3},\"median_render_record_ms\":{:.3},\"median_gl_finish_ms\":{:.3},",
                "\"median_render_total_ms\":{:.3},\"median_submit_ms\":{:.3},",
                "\"median_cmds\":{:.1},\"median_quads\":{:.1},\"median_flushes\":{:.1},\"median_layers\":{:.2}}},",
                "\"runs\":[{}]}}"
            ),
            json_escape(def.id),
            json_escape(def.category),
            json_escape(def.style),
            json_escape(def.scene),
            repeats,
            med_hz,
            json_escape(runs.first().map_or("assumed_60hz", |r| r.refresh_source)),
            med_budget,
            med_fps,
            percentile(&all_intervals, 0.50),
            percentile(&all_intervals, 0.95),
            percentile(&all_intervals, 0.99),
            all_intervals.iter().copied().fold(0.0, f64::max),
            med_missed,
            med_missed_pct,
            tot_presented,
            tot_missed,
            tot_skipped,
            med_wall,
            med_cpu,
            med_cpu_pf,
            med_ui,
            med_rec,
            med_fin,
            med_ren,
            med_sub,
            med_cmds,
            med_quads,
            med_flushes,
            med_layers,
            run_entries.join(","),
        ));
    }

    let affinity_json = affinity
        .iter()
        .map(|c| c.to_string())
        .collect::<Vec<_>>()
        .join(",");
    println!(
        concat!(
            "{{\"profile\":{},\"telemetry\":{},\"env\":{{\"cpu_model\":{},\"logical_cores\":{},",
            "\"affinity_cpus\":[{}],\"lp_num_threads\":{},\"gl_vendor\":{},\"gl_renderer\":{},\"gl_version\":{},",
            "\"logical_size\":[{},{}],\"phys_size\":[{},{}],\"scale\":{},\"output_refresh_hz\":{:.3},\"output_refresh_assumed\":{},",
            "\"wp_presentation\":{},\"anim_scale\":1.0,\"warmup\":{},\"repeats\":{}}},",
            "\"scenarios\":[{}]}}"
        ),
        json_escape(&profile_label),
        json_escape(match telemetry {
            TelemetryMode::Full => "full",
            TelemetryMode::Minimal => "minimal",
        }),
        json_escape(&cpu_model),
        total_cores,
        affinity_json,
        json_escape(&lp_threads),
        json_escape(&app.egl.gl_vendor),
        json_escape(&app.egl.gl_renderer),
        json_escape(&app.egl.gl_version),
        width,
        height,
        app.phys_size[0],
        app.phys_size[1],
        scale,
        output_hz,
        app.wl_state.output_refresh_mhz <= 0,
        app.wl_state.presentation.is_some(),
        warmup,
        repeats,
        scenario_jsons.join(","),
    );
    Ok(())
}
