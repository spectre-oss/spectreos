//! Reproducible Wayland EGL + GLES3 + `wp_presentation` list scrolling benchmark for
//! Settings -> Apps (`WispShell`) and `libbhoo` Android XML `ListView` / `RecyclerView`.
//!
//! Runs against an isolated headless Wayland compositor (e.g. Weston 15 at 60 Hz with
//! Mesa `llvmpipe`), verifies the active GLES renderer, separates startup from scrolling,
//! distinguishes cold-cache from warm-cache scroll runs, and reports presentation pacing
//! (FPS, p50/p95/p99, missed deadlines), process CPU time, UI/render breakdown, list-level
//! counters, retained rows/memory, and Rust heap allocations.

mod bench_timing;

use bhoo::{
    Color, Image, Input, MaterialIcon, PointerKind, Rect, Ui,
    android_xml::{
        AdapterItemBinding, AndroidTheme, Kind, LayoutState, ListItemTemplate, ListPerfStats,
        Node, RelativeRule, Size, Visibility,
    },
    glow::{self, HasContext},
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    ffi::{CString, c_char, c_void},
    fs,
    path::{Path, PathBuf},
    ptr,
    sync::atomic::{AtomicUsize, Ordering},
    time::Instant,
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle,
    protocol::{wl_callback, wl_compositor, wl_output, wl_registry, wl_surface},
};
use wayland_egl::WlEglSurface;
use wayland_protocols::{
    wp::presentation_time::client::{wp_presentation, wp_presentation_feedback},
    xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base},
};
use wisp::{NoopEmbeddedApps, WispShell};

struct CountingAlloc;

static ALLOC_COUNT: AtomicUsize = AtomicUsize::new(0);
static ALLOC_BYTES: AtomicUsize = AtomicUsize::new(0);
static LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);
static PEAK_LIVE_BYTES: AtomicUsize = AtomicUsize::new(0);

// SAFETY: Delegates directly to `System` while tracking approximate Rust heap counters.
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let ptr = unsafe { System.alloc(layout) };
        if !ptr.is_null() {
            let size = layout.size();
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(size, Ordering::Relaxed);
            let live = LIVE_BYTES.fetch_add(size, Ordering::Relaxed) + size;
            PEAK_LIVE_BYTES.fetch_max(live, Ordering::Relaxed);
        }
        ptr
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        LIVE_BYTES.fetch_sub(layout.size(), Ordering::Relaxed);
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let next = unsafe { System.realloc(ptr, layout, new_size) };
        if !next.is_null() {
            ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
            ALLOC_BYTES.fetch_add(new_size, Ordering::Relaxed);
            let old_size = layout.size();
            let live = if new_size >= old_size {
                LIVE_BYTES.fetch_add(new_size - old_size, Ordering::Relaxed) + (new_size - old_size)
            } else {
                LIVE_BYTES
                    .fetch_sub(old_size - new_size, Ordering::Relaxed)
                    .saturating_sub(old_size - new_size)
            };
            PEAK_LIVE_BYTES.fetch_max(live, Ordering::Relaxed);
        }
        next
    }
}

#[global_allocator]
static GLOBAL_ALLOC: CountingAlloc = CountingAlloc;

#[derive(Clone, Copy, Debug, Default)]
struct AllocSnapshot {
    alloc_count: usize,
    alloc_bytes: usize,
    peak_live_bytes: usize,
}

fn begin_alloc_window() -> (usize, usize) {
    let live = LIVE_BYTES.load(Ordering::Relaxed);
    PEAK_LIVE_BYTES.store(live, Ordering::Relaxed);
    (
        ALLOC_COUNT.load(Ordering::Relaxed),
        ALLOC_BYTES.load(Ordering::Relaxed),
    )
}

fn end_alloc_window(start: (usize, usize)) -> AllocSnapshot {
    AllocSnapshot {
        alloc_count: ALLOC_COUNT
            .load(Ordering::Relaxed)
            .saturating_sub(start.0),
        alloc_bytes: ALLOC_BYTES
            .load(Ordering::Relaxed)
            .saturating_sub(start.1),
        peak_live_bytes: PEAK_LIVE_BYTES.load(Ordering::Relaxed),
    }
}

fn read_rss_kb() -> u64 {
    let Ok(status) = fs::read_to_string("/proc/self/status") else {
        return 0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            return rest
                .split_whitespace()
                .next()
                .and_then(|v| v.parse::<u64>().ok())
                .unwrap_or(0);
        }
    }
    0
}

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
        pub fn eglInitialize(dpy: EGLDisplay, major: *mut EGLint, minor: *mut EGLint)
        -> EGLBoolean;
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
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version.min(5),
                        qh,
                        (),
                    ));
                }
                "xdg_wm_base" => {
                    state.wm_base = Some(registry.bind::<xdg_wm_base::XdgWmBase, _, _>(
                        name,
                        version.min(5),
                        qh,
                        (),
                    ));
                }
                "wl_output" if state.output.is_none() => {
                    state.output = Some(registry.bind::<wl_output::WlOutput, _, _>(
                        name,
                        version.min(4),
                        qh,
                        (),
                    ));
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
                let ts_ns = sec
                    .saturating_mul(1_000_000_000)
                    .saturating_add(tv_nsec as u64);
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
                return Err(
                    format!("eglCreateContext failed: 0x{:x}", egl_ffi::eglGetError()).into(),
                );
            }
            let surf = egl_ffi::eglCreateWindowSurface(
                dpy,
                cfg,
                wl_egl.ptr() as *mut c_void,
                ptr::null(),
            );
            if surf.is_null() {
                return Err(format!(
                    "eglCreateWindowSurface failed: 0x{:x}",
                    egl_ffi::eglGetError()
                )
                .into());
            }
            if egl_ffi::eglMakeCurrent(dpy, surf, surf, ctx) == egl_ffi::EGL_FALSE {
                return Err(
                    format!("eglMakeCurrent failed: 0x{:x}", egl_ffi::eglGetError()).into(),
                );
            }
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
}

impl Drop for EglWindow {
    fn drop(&mut self) {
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

fn cpu_model() -> String {
    if let Ok(info) = fs::read_to_string("/proc/cpuinfo") {
        for line in info.lines() {
            if let Some(rest) = line.strip_prefix("model name")
                && let Some((_, val)) = rest.split_once(':')
            {
                return val.trim().to_string();
            }
        }
    }
    "unknown".into()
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

// ---------------------------------------------------------------------------
// Deterministic Android XML ListView / RecyclerView layouts & mixed row templates
// ---------------------------------------------------------------------------

const fn base_node(kind: Kind, id: &'static str) -> Node {
    Node {
        kind,
        id,
        width: Size::Match,
        height: Size::Wrap,
        min_width: 0.0,
        min_height: 0.0,
        horizontal: false,
        measure_all_children: false,
        layout_direction: 0,
        fill_viewport: false,
        clip_to_padding_disabled: false,
        clip_children_disabled: false,
        weight: 0.0,
        weight_sum: 0.0,
        divider_color: None,
        divider_thickness: 0.0,
        divider_flags: 0,
        divider_padding: 0.0,
        padding_edges: [0.0; 4],
        padding_explicit: [false; 4],
        background_padding: None,
        background_min_size: [0.0; 2],
        padding_relative: [None; 2],
        margin: [0.0; 4],
        margin_relative: [None; 2],
        layout_gravity: [0, 0],
        absolute_position: [0.0; 2],
        relative_rules: &[],
        layout_gravity_explicit: false,
        content_gravity: [0, 0],
        text: "",
        hint: "",
        chrono_format: "",
        count_down: false,
        clock_12: "",
        clock_24: "",
        input_type: 0,
        text_on: "ON",
        text_off: "OFF",
        text_size: 16.0,
        letter_spacing_em: 0.0,
        line_spacing_extra: 0.0,
        line_spacing_multiplier: 1.0,
        text_bold: false,
        text_all_caps: false,
        max_lines: 0,
        min_lines: 1,
        ellipsize_end: false,
        ellipsize_side: 0,
        single_line: false,
        align: 0,
        color: None,
        text_color_states: &[],
        background: None,
        foreground: None,
        foreground_radius: 0.0,
        foreground_size: [0.0; 2],
        foreground_padding: None,
        foreground_gravity: [5, 5],
        foreground_excludes_padding: false,
        background_stroke: None,
        background_stroke_width: 0.0,
        foreground_stroke: None,
        foreground_stroke_width: 0.0,
        radius: 0.0,
        clickable: false,
        icon: MaterialIcon::Menu,
        image_src: "",
        image_scale: 0,
        image_adjust_bounds: false,
        image_max_width: None,
        image_max_height: None,
        image_tint: None,
        image_tint_states: &[],
        image_tint_mode: 0,
        image_alpha: 255,
        view_alpha: 1.0,
        image_builtin: false,
        enabled: true,
        checked: false,
        checked_button: "",
        min: 0.0,
        max: 100.0,
        progress: 0.0,
        secondary_progress: 0.0,
        indeterminate: false,
        num_stars: 5,
        rating: 0.0,
        step_size: 0.5,
        indicator: false,
        mirror_for_rtl: false,
        animation_in: None,
        animation_out: None,
        translate_in: None,
        translate_out: None,
        auto_start: false,
        flip_interval: 3.0,
        visibility: Visibility::Visible,
        children: &[],
    }
}

static LISTVIEW_RULES: &[RelativeRule] = &[RelativeRule {
    kind: 88,
    anchor: "multipleChoice",
}];

static LISTVIEW_LAYOUT: Node = Node {
    height: Size::Match,
    divider_color: Some(Color(210, 214, 222, 255)),
    divider_thickness: 1.0,
    relative_rules: LISTVIEW_RULES,
    ..base_node(Kind::ListView, "bench_list")
};

static RECYCLER_EXT_RULES: &[RelativeRule] = &[
    RelativeRule {
        kind: 88,
        anchor: "multipleChoice",
    },
    RelativeRule {
        kind: 301,
        anchor: "linear|v|1|0|1",
    },
];

static RECYCLER_EXT_LAYOUT: Node = Node {
    height: Size::Match,
    divider_color: Some(Color(210, 214, 222, 255)),
    divider_thickness: 1.0,
    relative_rules: RECYCLER_EXT_RULES,
    ..base_node(Kind::ListView, "bench_list")
};

// Primary interactive mixed-height row template:
// [40dp Icon] [Weighted column: wrapping title + wrapping subtitle] [Switch]
static PRIMARY_TEXT_COL_CHILDREN: &[Node] = &[
    Node {
        text_size: 15.5,
        text_bold: true,
        ..base_node(Kind::Text, "row_title")
    },
    Node {
        text_size: 12.5,
        color: Some(Color(92, 99, 112, 255)),
        margin: [0.0, 2.0, 0.0, 0.0],
        ..base_node(Kind::Text, "row_subtitle")
    },
];

static PRIMARY_ROW_CHILDREN: &[Node] = &[
    Node {
        width: Size::Dp(40.0),
        height: Size::Dp(40.0),
        margin: [0.0, 0.0, 12.0, 0.0],
        image_src: "app_icon_0",
        ..base_node(Kind::Image, "row_icon")
    },
    Node {
        width: Size::Dp(0.0),
        height: Size::Wrap,
        weight: 1.0,
        children: PRIMARY_TEXT_COL_CHILDREN,
        ..base_node(Kind::Linear, "")
    },
    Node {
        width: Size::Wrap,
        height: Size::Wrap,
        margin: [8.0, 0.0, 0.0, 0.0],
        ..base_node(Kind::Switch, "row_switch")
    },
];

static PRIMARY_ROW_TEMPLATE: Node = Node {
    min_height: 64.0,
    horizontal: true,
    padding_edges: [16.0, 10.0, 16.0, 10.0],
    padding_explicit: [true; 4],
    content_gravity: [0, 1],
    children: PRIMARY_ROW_CHILDREN,
    ..base_node(Kind::Linear, "primary_row")
};

// Secondary rich interactive row template (every 4th row):
// [40dp Icon] [Weighted column: wrapping title + wrapping subtitle + extra detail] [CheckBox + Action Button]
static RICH_TEXT_COL_CHILDREN: &[Node] = &[
    Node {
        text_size: 15.5,
        text_bold: true,
        ..base_node(Kind::Text, "rich_title")
    },
    Node {
        text_size: 12.5,
        color: Some(Color(92, 99, 112, 255)),
        margin: [0.0, 2.0, 0.0, 0.0],
        ..base_node(Kind::Text, "row_subtitle")
    },
    Node {
        text_size: 11.5,
        color: Some(Color(112, 120, 134, 255)),
        margin: [0.0, 3.0, 0.0, 0.0],
        ..base_node(Kind::Text, "row_extra")
    },
];

static RICH_ACTION_COL_CHILDREN: &[Node] = &[
    Node {
        width: Size::Wrap,
        height: Size::Wrap,
        ..base_node(Kind::CheckBox, "row_check")
    },
    Node {
        width: Size::Wrap,
        height: Size::Dp(32.0),
        text: "Info",
        text_size: 12.0,
        clickable: true,
        ..base_node(Kind::Button, "row_action")
    },
];

static RICH_ROW_CHILDREN: &[Node] = &[
    Node {
        width: Size::Dp(40.0),
        height: Size::Dp(40.0),
        margin: [0.0, 0.0, 12.0, 0.0],
        image_src: "app_icon_0",
        ..base_node(Kind::Image, "row_icon")
    },
    Node {
        width: Size::Dp(0.0),
        height: Size::Wrap,
        weight: 1.0,
        children: RICH_TEXT_COL_CHILDREN,
        ..base_node(Kind::Linear, "")
    },
    Node {
        width: Size::Wrap,
        height: Size::Wrap,
        margin: [8.0, 0.0, 0.0, 0.0],
        content_gravity: [1, 1],
        children: RICH_ACTION_COL_CHILDREN,
        ..base_node(Kind::Linear, "")
    },
];

static RICH_ROW_TEMPLATE: Node = Node {
    min_height: 84.0,
    horizontal: true,
    padding_edges: [16.0, 12.0, 16.0, 12.0],
    padding_explicit: [true; 4],
    content_gravity: [0, 1],
    children: RICH_ROW_CHILDREN,
    ..base_node(Kind::Linear, "rich_row")
};

fn build_palette_icons() -> Vec<(String, Image)> {
    let colors: &[[u8; 3]] = &[
        [0x3B, 0x82, 0xF6],
        [0x10, 0xB9, 0x81],
        [0xF5, 0x9E, 0x0B],
        [0xEF, 0x44, 0x44],
        [0x8B, 0x5C, 0xF6],
        [0xEC, 0x48, 0x99],
        [0x06, 0xB6, 0xD4],
        [0x84, 0xCC, 0x16],
        [0x63, 0x66, 0xF1],
        [0x14, 0xB8, 0xA6],
        [0xF9, 0x73, 0x16],
        [0xE1, 0x1D, 0x48],
        [0x0E, 0xA5, 0xE9],
        [0xA8, 0x55, 0xF7],
        [0x22, 0xC5, 0x5E],
        [0x64, 0x74, 0x8B],
    ];
    let mut out = Vec::with_capacity(colors.len());
    for (idx, &[r, g, b]) in colors.iter().enumerate() {
        let mut rgba = vec![0u8; 48 * 48 * 4];
        for y in 0..48usize {
            for x in 0..48usize {
                let dx = x as f32 - 23.5;
                let dy = y as f32 - 23.5;
                let dist = (dx * dx + dy * dy).sqrt();
                let off = (y * 48 + x) * 4;
                if dist <= 21.0 {
                    let stripe = ((x + y + idx * 3) % 10 == 0) as u8;
                    rgba[off] = r.saturating_add(stripe * 28);
                    rgba[off + 1] = g.saturating_add(stripe * 28);
                    rgba[off + 2] = b.saturating_add(stripe * 28);
                    rgba[off + 3] = 255;
                }
            }
        }
        out.push((
            format!("app_icon_{idx}"),
            Image::rgba(48, 48, rgba).expect("valid icon"),
        ));
    }
    out
}

fn setup_xml_list_state(
    rows: usize,
    interactive_templates: bool,
    run_tag: &str,
    icons: &[(String, Image)],
) -> LayoutState {
    let mut state = LayoutState::default();
    state.theme_style = AndroidTheme::Material3Light;
    for (name, img) in icons {
        state.images.insert(name.clone(), img.clone());
        state.image_scales.insert(name.clone(), 1.0);
    }

    let mut titles = Vec::with_capacity(rows);
    let mut ids = Vec::with_capacity(rows);
    for i in 0..rows {
        let title = match i % 5 {
            0 => format!("{run_tag} App {i:05} — Short"),
            1 => format!(
                "{run_tag} System Package {i:05} with a wrapped two-line descriptive application title"
            ),
            2 => format!(
                "{run_tag} Offline Navigation & Distributed Telemetry Manager {i:05} supporting multi-line wrapping across narrow portrait screens"
            ),
            3 => format!("{run_tag} Notes & Calendar Sync {i:05}"),
            _ => format!(
                "{run_tag} Android Runtime Compatibility Container Service {i:05} — Background Audio, Storage, and Permission Handler"
            ),
        };
        titles.push(title);
        ids.push(1_000_000 + i as i64);
    }

    state
        .set_list_adapter("bench_list", titles, Some(ids), None)
        .expect("valid adapter");

    if interactive_templates {
        state
            .set_interactive_list_item_template(
                "bench_list",
                Some(ListItemTemplate {
                    row: &PRIMARY_ROW_TEMPLATE,
                    text_id: "row_title",
                }),
            )
            .expect("valid primary template");
        for i in 0..rows {
            let mut binding = AdapterItemBinding::default();
            let icon_name = format!("app_icon_{}", i % icons.len());
            binding.images.insert("row_icon".into(), icon_name);
            let sub = match i % 4 {
                0 => format!("Android (Shiraz) · v{}.{} · {} MB", 1 + i % 9, i % 20, 14 + (i * 7) % 240),
                1 => format!(
                    "Desktop service · {} MB · Background sync enabled for local workspace profile #{i}",
                    24 + (i * 11) % 310
                ),
                2 => format!("v{}.{}.{} · {} MB", 2 + i % 6, i % 12, i % 9, 8 + (i * 5) % 90),
                _ => format!(
                    "Android (Shiraz) · AOT compiled · Permissions: Network, Storage, Notifications, Media ({} MB)",
                    42 + (i * 13) % 400
                ),
            };
            binding.text.insert("row_subtitle".into(), sub);
            if i % 4 == 3 {
                binding.template = Some(ListItemTemplate {
                    row: &RICH_ROW_TEMPLATE,
                    text_id: "rich_title",
                });
                binding.text.insert(
                    "row_extra".into(),
                    format!(
                        "Last updated 2h ago · Package com.spectre.bench.app{i:05} · Cache {} KB",
                        128 + (i * 19) % 4096
                    ),
                );
            }
            state
                .set_interactive_list_item_binding("bench_list", i, Some(binding))
                .expect("valid binding");
        }
    }
    state.reset_list_perf();
    state
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TelemetryMode {
    Full,
    Minimal,
}

#[derive(Clone, Copy, Debug)]
enum ScenarioKind {
    SettingsApps(usize),
    XmlListMixed(usize),
    XmlListText(usize),
    XmlRecyclerExt(usize),
}

#[derive(Clone, Copy, Debug)]
struct ScenarioDef {
    id: &'static str,
    family: &'static str,
    rows: usize,
    kind: ScenarioKind,
}

const ALL_SCENARIOS: &[ScenarioDef] = &[
    ScenarioDef {
        id: "settings_apps_100",
        family: "settings_apps",
        rows: 100,
        kind: ScenarioKind::SettingsApps(100),
    },
    ScenarioDef {
        id: "settings_apps_1000",
        family: "settings_apps",
        rows: 1000,
        kind: ScenarioKind::SettingsApps(1000),
    },
    ScenarioDef {
        id: "settings_apps_10000",
        family: "settings_apps",
        rows: 10000,
        kind: ScenarioKind::SettingsApps(10000),
    },
    ScenarioDef {
        id: "listview_mixed_100",
        family: "xml_listview_mixed",
        rows: 100,
        kind: ScenarioKind::XmlListMixed(100),
    },
    ScenarioDef {
        id: "listview_mixed_1000",
        family: "xml_listview_mixed",
        rows: 1000,
        kind: ScenarioKind::XmlListMixed(1000),
    },
    ScenarioDef {
        id: "listview_mixed_10000",
        family: "xml_listview_mixed",
        rows: 10000,
        kind: ScenarioKind::XmlListMixed(10000),
    },
    ScenarioDef {
        id: "listview_text_1000",
        family: "xml_listview_text",
        rows: 1000,
        kind: ScenarioKind::XmlListText(1000),
    },
    ScenarioDef {
        id: "recyclerview_ext_1000",
        family: "xml_recyclerview_ext",
        rows: 1000,
        kind: ScenarioKind::XmlRecyclerExt(1000),
    },
];

#[derive(Clone, Copy, Debug, Default)]
struct FrameSample {
    ui_ms: f64,
    render_record_ms: f64,
    gl_finish_ms: f64,
    submit_ms: f64,
    cmds: u32,
    quads: u32,
    _flushes: u32,
    _layers: u32,
    glyph_rows: u32,
    image_rows: u32,
}

#[derive(Clone, Copy, Debug, Default)]
struct UnifiedListCounters {
    frames: u64,
    rows_iterated: u64,
    rows_built: u64,
    rows_measured: u64,
    measure_cache_hits: u64,
    row_cache_hits: u64,
    row_state_clones: u64,
    geometry_rebuilds: u64,
    peak_retained_rows: usize,
    peak_retained_control_rows: usize,
    peak_retained_bytes: usize,
}

impl UnifiedListCounters {
    fn from_xml(p: ListPerfStats, retained: (usize, usize, usize)) -> Self {
        Self {
            frames: p.frames,
            rows_iterated: p.rows_built,
            rows_built: p.rows_built,
            rows_measured: p.rows_measured,
            measure_cache_hits: p.measure_cache_hits,
            row_cache_hits: p.row_cache_hits,
            row_state_clones: p.row_state_clones,
            geometry_rebuilds: p.geometry_rebuilds,
            peak_retained_rows: p.peak_retained_rows.max(retained.0),
            peak_retained_control_rows: p.peak_retained_control_rows.max(retained.2),
            peak_retained_bytes: p.peak_retained_bytes.max(retained.1),
        }
    }
}

struct StartupMetrics {
    setup_ms: f64,
    first_frame_ms: f64,
    total_wall_ms: f64,
    cpu_process_ms: f64,
    ui_ms: f64,
    render_total_ms: f64,
    submit_ms: f64,
    cmds: u32,
    quads: u32,
    list: UnifiedListCounters,
    alloc: AllocSnapshot,
    rss_kb: u64,
}

struct GestureMetrics {
    name: &'static str,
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
    ui_max_ms: f64,
    render_total_mean_ms: f64,
    render_total_p95_ms: f64,
    submit_mean_ms: f64,
    cmds_mean: f64,
    quads_mean: f64,
    glyph_rows_total: u64,
    image_rows_total: u64,
    scroll_start_px: f32,
    scroll_peak_px: f32,
    scroll_end_px: f32,
    list: UnifiedListCounters,
    alloc: AllocSnapshot,
    rss_kb: u64,
    present_intervals_ms: Vec<f64>,
}

struct ScrollPassMetrics {
    label: &'static str,
    gestures: Vec<GestureMetrics>,
    combined: GestureMetrics,
}

struct ScenarioRun {
    repeat: usize,
    startup: StartupMetrics,
    cold_scroll: ScrollPassMetrics,
    warm_scroll: ScrollPassMetrics,
}

enum ActiveTarget {
    SettingsApps(Box<WispShell<NoopEmbeddedApps>>, String),
    XmlList {
        layout: &'static Node,
        state: LayoutState,
    },
}

struct BenchApp {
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
    ui: Ui,
    commands: Vec<bhoo::DrawCommand>,
    palette_icons: Vec<(String, Image)>,
    sim_time_s: f64,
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
        xdg_toplevel.set_title("wisp-list-bench".into());
        xdg_toplevel.set_app_id("org.spectreos.wisp-list-bench".into());
        wl_surface.commit();

        while !wl_state.configured {
            event_queue.blocking_dispatch(&mut wl_state)?;
        }

        let phys_size = [logical_size[0] * scale, logical_size[1] * scale];
        let mut egl = EglWindow::new(&conn, &wl_surface, phys_size, font_path, require_software)?;
        let _ = egl.renderer_mut().prewarm_layers(phys_size, 2);

        let mut ui = Ui::default();
        ui.text_metrics = egl.renderer().text_metrics();
        let palette_icons = build_palette_icons();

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
            ui,
            commands: Vec::with_capacity(1024),
            palette_icons,
            sim_time_s: 0.0,
            next_frame_id: 1,
            telemetry,
        })
    }

    fn reset_ui(&mut self) {
        self.ui = Ui::default();
        self.ui.text_metrics = self.egl.renderer().text_metrics();
    }

    fn next_sim_time(&mut self) -> f64 {
        self.sim_time_s += 1.0 / 60.0;
        self.sim_time_s
    }

    fn frame_rect(&self) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            width: self.logical_size[0] as f32,
            height: self.logical_size[1] as f32,
        }
    }

    fn idle_input(&self, time: f64) -> Input {
        Input {
            time,
            pointer_kind: PointerKind::Touch,
            ..Input::default()
        }
    }

    fn present_one(
        &mut self,
        target: &mut ActiveTarget,
        input: Input,
    ) -> Result<(u64, Option<FrameSample>), Box<dyn std::error::Error>> {
        let frame_rect = self.frame_rect();
        self.ui.viewport = Some(frame_rect);
        let frame_id = self.next_frame_id;
        self.next_frame_id += 1;

        match self.telemetry {
            TelemetryMode::Full => {
                let t_ui = Instant::now();
                self.ui
                    .frame_into(input, frame_rect, 0.0, &mut self.commands, |frame| {
                        match target {
                            ActiveTarget::SettingsApps(shell, compose_body) => {
                                let vp = frame.viewport();
                                let inp = frame.input();
                                shell.show(frame, vp.width, vp.height, inp, compose_body);
                            }
                            ActiveTarget::XmlList { layout, state } => {
                                layout.render(frame, frame_rect, state);
                            }
                        }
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
                        _flushes: stats.flushes,
                        _layers: stats.layers,
                        glyph_rows: stats.glyph_rows,
                        image_rows: stats.image_rows,
                    }),
                ))
            }
            TelemetryMode::Minimal => {
                self.ui
                    .frame_into(input, frame_rect, 0.0, &mut self.commands, |frame| {
                        match target {
                            ActiveTarget::SettingsApps(shell, compose_body) => {
                                let vp = frame.viewport();
                                let inp = frame.input();
                                shell.show(frame, vp.width, vp.height, inp, compose_body);
                            }
                            ActiveTarget::XmlList { layout, state } => {
                                layout.render(frame, frame_rect, state);
                            }
                        }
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

    fn current_scroll(&self, target: &mut ActiveTarget) -> f32 {
        match target {
            ActiveTarget::SettingsApps(shell, _) => shell.settings_apps_scroll_bench().0,
            ActiveTarget::XmlList { state, .. } => {
                state.offsets.get("bench_list").copied().unwrap_or(0.0)
            }
        }
    }

    fn target_animating(&self, target: &ActiveTarget) -> bool {
        match target {
            ActiveTarget::SettingsApps(shell, _) => {
                shell.is_animating_bench() || self.ui.needs_redraw()
            }
            ActiveTarget::XmlList { .. } => self.ui.needs_redraw(),
        }
    }

    fn reset_target_counters(&self, target: &mut ActiveTarget) {
        match target {
            ActiveTarget::SettingsApps(shell, _) => shell.reset_settings_apps_perf_bench(),
            ActiveTarget::XmlList { state, .. } => state.reset_list_perf(),
        }
    }

    fn read_target_counters(&self, target: &ActiveTarget) -> UnifiedListCounters {
        match target {
            ActiveTarget::SettingsApps(shell, _) => {
                let p = shell.settings_apps_perf_bench();
                UnifiedListCounters {
                    frames: p.frames,
                    rows_iterated: p.rows_iterated,
                    rows_built: p.rows_built,
                    rows_measured: p.rows_measured,
                    measure_cache_hits: p.measure_cache_hits,
                    row_cache_hits: 0,
                    row_state_clones: 0,
                    geometry_rebuilds: 0,
                    peak_retained_rows: p.peak_retained_rows,
                    peak_retained_control_rows: 0,
                    peak_retained_bytes: p.peak_retained_bytes,
                }
            }
            ActiveTarget::XmlList { state, .. } => {
                let retained = state.list_retained_stats("bench_list");
                UnifiedListCounters::from_xml(state.list_perf, retained)
            }
        }
    }

    fn flush_presentations(
        &mut self,
        frame_ids: &[u64],
    ) -> Result<(Vec<PresentedEvent>, usize), Box<dyn std::error::Error>> {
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
        let discarded = self
            .wl_state
            .discarded
            .iter()
            .filter(|&&id| id >= first_id && id <= last_id)
            .count();
        Ok((presented, discarded))
    }

    fn summarize_gesture(
        &mut self,
        name: &'static str,
        wall_ms: f64,
        cpu_process_ms: f64,
        cpu_user_ms: f64,
        cpu_sys_ms: f64,
        samples: &[FrameSample],
        frame_ids: &[u64],
        scroll_start_px: f32,
        scroll_peak_px: f32,
        scroll_end_px: f32,
        list: UnifiedListCounters,
        alloc: AllocSnapshot,
    ) -> Result<GestureMetrics, Box<dyn std::error::Error>> {
        let (presented, discarded_frames) = self.flush_presentations(frame_ids)?;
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
        let render_vals: Vec<f64> = samples
            .iter()
            .map(|s| s.render_record_ms + s.gl_finish_ms)
            .collect();
        let submit_vals: Vec<f64> = samples.iter().map(|s| s.submit_ms).collect();
        let cmds_vals: Vec<f64> = samples.iter().map(|s| s.cmds as f64).collect();
        let quads_vals: Vec<f64> = samples.iter().map(|s| s.quads as f64).collect();

        Ok(GestureMetrics {
            name,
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
            present_max_ms: present_intervals_ms
                .iter()
                .copied()
                .fold(0.0_f64, f64::max),
            missed_deadlines,
            missed_deadline_pct,
            skipped_vblanks,
            ui_mean_ms: mean(&ui_vals),
            ui_p95_ms: percentile(&ui_vals, 0.95),
            ui_max_ms: ui_vals.iter().copied().fold(0.0_f64, f64::max),
            render_total_mean_ms: mean(&render_vals),
            render_total_p95_ms: percentile(&render_vals, 0.95),
            submit_mean_ms: mean(&submit_vals),
            cmds_mean: mean(&cmds_vals),
            quads_mean: mean(&quads_vals),
            glyph_rows_total: samples.iter().map(|s| s.glyph_rows as u64).sum(),
            image_rows_total: samples.iter().map(|s| s.image_rows as u64).sum(),
            scroll_start_px,
            scroll_peak_px,
            scroll_end_px,
            list,
            alloc,
            rss_kb: read_rss_kb(),
            present_intervals_ms,
        })
    }

    fn run_slow_drag(&mut self, target: &mut ActiveTarget) -> Result<GestureMetrics, Box<dyn std::error::Error>> {
        self.event_queue.roundtrip(&mut self.wl_state)?;
        self.wl_state.presented.clear();
        self.wl_state.discarded.clear();
        self.reset_target_counters(target);

        let scroll_start = self.current_scroll(target);
        let mut scroll_peak = scroll_start;
        let mut samples = Vec::with_capacity(64);
        let mut frame_ids = Vec::with_capacity(64);

        let alloc0 = begin_alloc_window();
        let wall_t0 = Instant::now();
        let cpu0 = process_cpu_ms();
        let (user0, sys0) = rusage_ms();

        let t0 = self.next_sim_time();
        let x = self.logical_size[0] as f32 * 0.45;
        let y_start = self.logical_size[1] as f32 * 0.78;
        let y_end = self.logical_size[1] as f32 * 0.28;
        let (fid, s) = self.present_one(
            target,
            Input {
                time: t0,
                pointer: Some([x, y_start]),
                pointer_kind: PointerKind::Touch,
                pressed: true,
                ..Input::default()
            },
        )?;
        frame_ids.push(fid);
        if let Some(s) = s {
            samples.push(s);
        }
        scroll_peak = scroll_peak.max(self.current_scroll(target));

        let drag_steps = 30usize;
        for step in 1..=drag_steps {
            let t = self.next_sim_time();
            let u = step as f32 / drag_steps as f32;
            let y = y_start + (y_end - y_start) * u;
            let (fid, s) = self.present_one(
                target,
                Input {
                    time: t,
                    pointer: Some([x, y]),
                    pointer_kind: PointerKind::Touch,
                    ..Input::default()
                },
            )?;
            frame_ids.push(fid);
            if let Some(s) = s {
                samples.push(s);
            }
            scroll_peak = scroll_peak.max(self.current_scroll(target));
        }
        // Hold briefly before release so slow drag does not turn into a fling.
        for _ in 0..4 {
            let t = self.next_sim_time();
            let (fid, s) = self.present_one(
                target,
                Input {
                    time: t,
                    pointer: Some([x, y_end]),
                    pointer_kind: PointerKind::Touch,
                    ..Input::default()
                },
            )?;
            frame_ids.push(fid);
            if let Some(s) = s {
                samples.push(s);
            }
        }
        let t_rel = self.next_sim_time();
        let (fid, s) = self.present_one(
            target,
            Input {
                time: t_rel,
                pointer: Some([x, y_end]),
                pointer_kind: PointerKind::Touch,
                released: true,
                ..Input::default()
            },
        )?;
        frame_ids.push(fid);
        if let Some(s) = s {
            samples.push(s);
        }
        for _ in 0..2 {
            let t = self.next_sim_time();
            let (fid, s) = self.present_one(target, self.idle_input(t))?;
            frame_ids.push(fid);
            if let Some(s) = s {
                samples.push(s);
            }
        }

        let wall_ms = wall_t0.elapsed().as_secs_f64() * 1000.0;
        let cpu_process_ms = (process_cpu_ms() - cpu0).max(0.0);
        let (user1, sys1) = rusage_ms();
        let alloc = end_alloc_window(alloc0);
        let scroll_end = self.current_scroll(target);
        scroll_peak = scroll_peak.max(scroll_end);
        let list = self.read_target_counters(target);

        self.summarize_gesture(
            "slow_drag",
            wall_ms,
            cpu_process_ms,
            (user1 - user0).max(0.0),
            (sys1 - sys0).max(0.0),
            &samples,
            &frame_ids,
            scroll_start,
            scroll_peak,
            scroll_end,
            list,
            alloc,
        )
    }

    fn run_fast_fling(&mut self, target: &mut ActiveTarget) -> Result<GestureMetrics, Box<dyn std::error::Error>> {
        self.event_queue.roundtrip(&mut self.wl_state)?;
        self.wl_state.presented.clear();
        self.wl_state.discarded.clear();
        self.reset_target_counters(target);

        let scroll_start = self.current_scroll(target);
        let mut scroll_peak = scroll_start;
        let mut samples = Vec::with_capacity(128);
        let mut frame_ids = Vec::with_capacity(128);

        let alloc0 = begin_alloc_window();
        let wall_t0 = Instant::now();
        let cpu0 = process_cpu_ms();
        let (user0, sys0) = rusage_ms();

        let t0 = self.next_sim_time();
        let x = self.logical_size[0] as f32 * 0.45;
        let y_start = self.logical_size[1] as f32 * 0.82;
        let y_end = self.logical_size[1] as f32 * 0.16;
        let (fid, s) = self.present_one(
            target,
            Input {
                time: t0,
                pointer: Some([x, y_start]),
                pointer_kind: PointerKind::Touch,
                pressed: true,
                ..Input::default()
            },
        )?;
        frame_ids.push(fid);
        if let Some(s) = s {
            samples.push(s);
        }

        let swipe_steps = 7usize;
        for step in 1..=swipe_steps {
            let t = self.next_sim_time();
            let u = step as f32 / swipe_steps as f32;
            let y = y_start + (y_end - y_start) * u;
            let (fid, s) = self.present_one(
                target,
                Input {
                    time: t,
                    pointer: Some([x, y]),
                    pointer_kind: PointerKind::Touch,
                    released: step == swipe_steps,
                    ..Input::default()
                },
            )?;
            frame_ids.push(fid);
            if let Some(s) = s {
                samples.push(s);
            }
            scroll_peak = scroll_peak.max(self.current_scroll(target));
        }

        // Coast spline fling until settled (capped at 72 simulated 60Hz frames = 1.2s).
        for idle_frames in 1..=72usize {
            let t = self.next_sim_time();
            let (fid, s) = self.present_one(target, self.idle_input(t))?;
            frame_ids.push(fid);
            if let Some(s) = s {
                samples.push(s);
            }
            let cur = self.current_scroll(target);
            scroll_peak = scroll_peak.max(cur);
            if idle_frames >= 3 && !self.target_animating(target) {
                break;
            }
        }

        let wall_ms = wall_t0.elapsed().as_secs_f64() * 1000.0;
        let cpu_process_ms = (process_cpu_ms() - cpu0).max(0.0);
        let (user1, sys1) = rusage_ms();
        let alloc = end_alloc_window(alloc0);
        let scroll_end = self.current_scroll(target);
        scroll_peak = scroll_peak.max(scroll_end);
        let list = self.read_target_counters(target);

        self.summarize_gesture(
            "fast_fling",
            wall_ms,
            cpu_process_ms,
            (user1 - user0).max(0.0),
            (sys1 - sys0).max(0.0),
            &samples,
            &frame_ids,
            scroll_start,
            scroll_peak,
            scroll_end,
            list,
            alloc,
        )
    }

    fn run_direction_reversal(
        &mut self,
        target: &mut ActiveTarget,
    ) -> Result<GestureMetrics, Box<dyn std::error::Error>> {
        self.event_queue.roundtrip(&mut self.wl_state)?;
        self.wl_state.presented.clear();
        self.wl_state.discarded.clear();
        self.reset_target_counters(target);

        let scroll_start = self.current_scroll(target);
        let mut scroll_peak = scroll_start;
        let mut samples = Vec::with_capacity(96);
        let mut frame_ids = Vec::with_capacity(96);

        let alloc0 = begin_alloc_window();
        let wall_t0 = Instant::now();
        let cpu0 = process_cpu_ms();
        let (user0, sys0) = rusage_ms();

        let t0 = self.next_sim_time();
        let x = self.logical_size[0] as f32 * 0.45;
        let y_top = self.logical_size[1] as f32 * 0.26;
        let y_bot = self.logical_size[1] as f32 * 0.78;

        // Touch down & drag downward (scrolling list back UP toward earlier items)
        let (fid, s) = self.present_one(
            target,
            Input {
                time: t0,
                pointer: Some([x, y_top]),
                pointer_kind: PointerKind::Touch,
                pressed: true,
                ..Input::default()
            },
        )?;
        frame_ids.push(fid);
        if let Some(s) = s {
            samples.push(s);
        }

        let leg1_steps = 15usize;
        for step in 1..=leg1_steps {
            let t = self.next_sim_time();
            let u = step as f32 / leg1_steps as f32;
            let y = y_top + (y_bot - y_top) * u;
            let (fid, s) = self.present_one(
                target,
                Input {
                    time: t,
                    pointer: Some([x, y]),
                    pointer_kind: PointerKind::Touch,
                    ..Input::default()
                },
            )?;
            frame_ids.push(fid);
            if let Some(s) = s {
                samples.push(s);
            }
            scroll_peak = scroll_peak.max(self.current_scroll(target));
        }

        // Immediate direction reversal without lifting: drag upward (scrolling DOWN again)
        let leg2_steps = 15usize;
        for step in 1..=leg2_steps {
            let t = self.next_sim_time();
            let u = step as f32 / leg2_steps as f32;
            let y = y_bot + (y_top - y_bot) * u;
            let (fid, s) = self.present_one(
                target,
                Input {
                    time: t,
                    pointer: Some([x, y]),
                    pointer_kind: PointerKind::Touch,
                    released: step == leg2_steps,
                    ..Input::default()
                },
            )?;
            frame_ids.push(fid);
            if let Some(s) = s {
                samples.push(s);
            }
            scroll_peak = scroll_peak.max(self.current_scroll(target));
        }

        // Settle fling coast from reversal (capped at 48 simulated 60Hz frames = 0.8s)
        for idle_frames in 1..=48usize {
            let t = self.next_sim_time();
            let (fid, s) = self.present_one(target, self.idle_input(t))?;
            frame_ids.push(fid);
            if let Some(s) = s {
                samples.push(s);
            }
            scroll_peak = scroll_peak.max(self.current_scroll(target));
            if idle_frames >= 3 && !self.target_animating(target) {
                break;
            }
        }

        let wall_ms = wall_t0.elapsed().as_secs_f64() * 1000.0;
        let cpu_process_ms = (process_cpu_ms() - cpu0).max(0.0);
        let (user1, sys1) = rusage_ms();
        let alloc = end_alloc_window(alloc0);
        let scroll_end = self.current_scroll(target);
        scroll_peak = scroll_peak.max(scroll_end);
        let list = self.read_target_counters(target);

        self.summarize_gesture(
            "direction_reversal",
            wall_ms,
            cpu_process_ms,
            (user1 - user0).max(0.0),
            (sys1 - sys0).max(0.0),
            &samples,
            &frame_ids,
            scroll_start,
            scroll_peak,
            scroll_end,
            list,
            alloc,
        )
    }

    fn combine_gestures(label: &'static str, gestures: &[GestureMetrics]) -> GestureMetrics {
        let wall_ms: f64 = gestures.iter().map(|g| g.wall_ms).sum();
        let cpu_process_ms: f64 = gestures.iter().map(|g| g.cpu_process_ms).sum();
        let cpu_user_ms: f64 = gestures.iter().map(|g| g.cpu_user_ms).sum();
        let cpu_sys_ms: f64 = gestures.iter().map(|g| g.cpu_sys_ms).sum();
        let submitted_frames: usize = gestures.iter().map(|g| g.submitted_frames).sum();
        let presented_frames: usize = gestures.iter().map(|g| g.presented_frames).sum();
        let discarded_frames: usize = gestures.iter().map(|g| g.discarded_frames).sum();
        let missed_deadlines: usize = gestures.iter().map(|g| g.missed_deadlines).sum();
        let skipped_vblanks: u64 = gestures.iter().map(|g| g.skipped_vblanks).sum();
        let mut intervals = Vec::new();
        for g in gestures {
            intervals.extend_from_slice(&g.present_intervals_ms);
        }
        let refresh_hz = gestures.first().map_or(60.0, |g| g.refresh_hz);
        let refresh_source = gestures.first().map_or("assumed_60hz", |g| g.refresh_source);
        let frame_budget_ms = gestures.first().map_or(16.667, |g| g.frame_budget_ms);
        let avg_dt = mean(&intervals);
        let avg_fps = if avg_dt > 0.01 {
            1000.0 / avg_dt
        } else {
            0.0
        };
        let denom = intervals.len().max(1) as f64;
        let total_sub = submitted_frames.max(1) as f64;
        let weighted_mean = |f: fn(&GestureMetrics) -> f64| -> f64 {
            gestures
                .iter()
                .map(|g| f(g) * g.submitted_frames as f64)
                .sum::<f64>()
                / total_sub
        };
        let list = UnifiedListCounters {
            frames: gestures.iter().map(|g| g.list.frames).sum(),
            rows_iterated: gestures.iter().map(|g| g.list.rows_iterated).sum(),
            rows_built: gestures.iter().map(|g| g.list.rows_built).sum(),
            rows_measured: gestures.iter().map(|g| g.list.rows_measured).sum(),
            measure_cache_hits: gestures.iter().map(|g| g.list.measure_cache_hits).sum(),
            row_cache_hits: gestures.iter().map(|g| g.list.row_cache_hits).sum(),
            row_state_clones: gestures.iter().map(|g| g.list.row_state_clones).sum(),
            geometry_rebuilds: gestures.iter().map(|g| g.list.geometry_rebuilds).sum(),
            peak_retained_rows: gestures
                .iter()
                .map(|g| g.list.peak_retained_rows)
                .max()
                .unwrap_or(0),
            peak_retained_control_rows: gestures
                .iter()
                .map(|g| g.list.peak_retained_control_rows)
                .max()
                .unwrap_or(0),
            peak_retained_bytes: gestures
                .iter()
                .map(|g| g.list.peak_retained_bytes)
                .max()
                .unwrap_or(0),
        };
        let alloc = AllocSnapshot {
            alloc_count: gestures.iter().map(|g| g.alloc.alloc_count).sum(),
            alloc_bytes: gestures.iter().map(|g| g.alloc.alloc_bytes).sum(),
            peak_live_bytes: gestures
                .iter()
                .map(|g| g.alloc.peak_live_bytes)
                .max()
                .unwrap_or(0),
        };
        GestureMetrics {
            name: label,
            wall_ms,
            cpu_process_ms,
            cpu_user_ms,
            cpu_sys_ms,
            submitted_frames,
            presented_frames,
            discarded_frames,
            refresh_hz,
            refresh_source,
            frame_budget_ms,
            avg_fps,
            present_p50_ms: percentile(&intervals, 0.50),
            present_p95_ms: percentile(&intervals, 0.95),
            present_p99_ms: percentile(&intervals, 0.99),
            present_max_ms: intervals.iter().copied().fold(0.0_f64, f64::max),
            missed_deadlines,
            missed_deadline_pct: missed_deadlines as f64 * 100.0 / denom,
            skipped_vblanks,
            ui_mean_ms: weighted_mean(|g| g.ui_mean_ms),
            ui_p95_ms: gestures
                .iter()
                .map(|g| g.ui_p95_ms)
                .fold(0.0_f64, f64::max),
            ui_max_ms: gestures
                .iter()
                .map(|g| g.ui_max_ms)
                .fold(0.0_f64, f64::max),
            render_total_mean_ms: weighted_mean(|g| g.render_total_mean_ms),
            render_total_p95_ms: gestures
                .iter()
                .map(|g| g.render_total_p95_ms)
                .fold(0.0_f64, f64::max),
            submit_mean_ms: weighted_mean(|g| g.submit_mean_ms),
            cmds_mean: weighted_mean(|g| g.cmds_mean),
            quads_mean: weighted_mean(|g| g.quads_mean),
            glyph_rows_total: gestures.iter().map(|g| g.glyph_rows_total).sum(),
            image_rows_total: gestures.iter().map(|g| g.image_rows_total).sum(),
            scroll_start_px: gestures.first().map_or(0.0, |g| g.scroll_start_px),
            scroll_peak_px: gestures
                .iter()
                .map(|g| g.scroll_peak_px)
                .fold(0.0_f32, f32::max),
            scroll_end_px: gestures.last().map_or(0.0, |g| g.scroll_end_px),
            list,
            alloc,
            rss_kb: gestures.iter().map(|g| g.rss_kb).max().unwrap_or(0),
            present_intervals_ms: intervals,
        }
    }

    fn run_scroll_pass(
        &mut self,
        label: &'static str,
        target: &mut ActiveTarget,
    ) -> Result<ScrollPassMetrics, Box<dyn std::error::Error>> {
        let g1 = self.run_slow_drag(target)?;
        let g2 = self.run_fast_fling(target)?;
        let g3 = self.run_direction_reversal(target)?;
        let gestures = vec![g1, g2, g3];
        let combined = Self::combine_gestures(label, &gestures);
        Ok(ScrollPassMetrics {
            label,
            gestures,
            combined,
        })
    }

    fn run_scenario_once(
        &mut self,
        def: ScenarioDef,
        repeat: usize,
    ) -> Result<ScenarioRun, Box<dyn std::error::Error>> {
        self.reset_ui();
        self.sim_time_s = 0.0;
        let run_tag = format!("R{repeat}_{}", def.rows);

        // --- Phase 1: Startup (adapter/catalog setup + first frame) ---
        let alloc0 = begin_alloc_window();
        let wall0 = Instant::now();
        let cpu0 = process_cpu_ms();

        let mut target = match def.kind {
            ScenarioKind::SettingsApps(n) => {
                let mut shell = Box::new(WispShell::<NoopEmbeddedApps>::default());
                shell.configure_settings_apps_bench(n);
                ActiveTarget::SettingsApps(shell, String::new())
            }
            ScenarioKind::XmlListMixed(n) => ActiveTarget::XmlList {
                layout: &LISTVIEW_LAYOUT,
                state: setup_xml_list_state(n, true, &run_tag, &self.palette_icons),
            },
            ScenarioKind::XmlListText(n) => ActiveTarget::XmlList {
                layout: &LISTVIEW_LAYOUT,
                state: setup_xml_list_state(n, false, &run_tag, &self.palette_icons),
            },
            ScenarioKind::XmlRecyclerExt(n) => ActiveTarget::XmlList {
                layout: &RECYCLER_EXT_LAYOUT,
                state: setup_xml_list_state(n, true, &run_tag, &self.palette_icons),
            },
        };
        let setup_ms = wall0.elapsed().as_secs_f64() * 1000.0;

        let t_first = Instant::now();
        let first_t = self.next_sim_time();
        let (_, first_sample) = self.present_one(&mut target, self.idle_input(first_t))?;
        let first_frame_ms = t_first.elapsed().as_secs_f64() * 1000.0;
        let total_wall_ms = wall0.elapsed().as_secs_f64() * 1000.0;
        let cpu_process_ms = (process_cpu_ms() - cpu0).max(0.0);
        let alloc = end_alloc_window(alloc0);
        let s0 = first_sample.unwrap_or_default();
        let startup = StartupMetrics {
            setup_ms,
            first_frame_ms,
            total_wall_ms,
            cpu_process_ms,
            ui_ms: s0.ui_ms,
            render_total_ms: s0.render_record_ms + s0.gl_finish_ms,
            submit_ms: s0.submit_ms,
            cmds: s0.cmds,
            quads: s0.quads,
            list: self.read_target_counters(&target),
            alloc,
            rss_kb: read_rss_kb(),
        };

        // --- Phase 2: Cold-cache scroll (immediately after first frame) ---
        let cold_scroll = self.run_scroll_pass("cold_scroll", &mut target)?;

        // --- Phase 3: Warm-cache scroll (reset scroll & fling physics, keep geometry/atlas caches warm) ---
        self.reset_ui();
        match &mut target {
            ActiveTarget::SettingsApps(shell, _) => {
                shell.reset_settings_apps_scroll_bench();
            }
            ActiveTarget::XmlList { state, .. } => {
                state.offsets.insert("bench_list".into(), 0.0);
                state.reset_list_perf();
            }
        }
        // Deliver one settle frame at offset 0 so pointer/hover state is clean.
        let t = self.next_sim_time();
        let _ = self.present_one(&mut target, self.idle_input(t))?;
        match &mut target {
            ActiveTarget::SettingsApps(shell, _) => {
                shell.reset_settings_apps_scroll_bench();
            }
            ActiveTarget::XmlList { state, .. } => {
                state.offsets.insert("bench_list".into(), 0.0);
                state.reset_list_perf();
            }
        }
        let warm_scroll = self.run_scroll_pass("warm_scroll", &mut target)?;

        Ok(ScenarioRun {
            repeat,
            startup,
            cold_scroll,
            warm_scroll,
        })
    }
}

fn format_list_counters_json(c: &UnifiedListCounters) -> String {
    format!(
        "{{\"frames\":{},\"rows_iterated\":{},\"rows_built\":{},\"rows_measured\":{},\"measure_cache_hits\":{},\"row_cache_hits\":{},\"row_state_clones\":{},\"geometry_rebuilds\":{},\"peak_retained_rows\":{},\"peak_retained_control_rows\":{},\"peak_retained_bytes\":{}}}",
        c.frames,
        c.rows_iterated,
        c.rows_built,
        c.rows_measured,
        c.measure_cache_hits,
        c.row_cache_hits,
        c.row_state_clones,
        c.geometry_rebuilds,
        c.peak_retained_rows,
        c.peak_retained_control_rows,
        c.peak_retained_bytes,
    )
}

fn format_gesture_json(g: &GestureMetrics) -> String {
    format!(
        "{{\"name\":{},\"wall_ms\":{:.3},\"cpu_process_ms\":{:.3},\"cpu_user_ms\":{:.3},\"cpu_sys_ms\":{:.3},\"cpu_ms_per_frame\":{:.3},\"submitted_frames\":{},\"presented_frames\":{},\"discarded_frames\":{},\"refresh_hz\":{:.3},\"refresh_source\":{},\"frame_budget_ms\":{:.3},\"avg_fps\":{:.2},\"present_p50_ms\":{:.3},\"present_p95_ms\":{:.3},\"present_p99_ms\":{:.3},\"present_max_ms\":{:.3},\"missed_deadlines\":{},\"missed_deadline_pct\":{:.2},\"skipped_vblanks\":{},\"ui_mean_ms\":{:.3},\"ui_p95_ms\":{:.3},\"ui_max_ms\":{:.3},\"render_total_mean_ms\":{:.3},\"render_total_p95_ms\":{:.3},\"submit_mean_ms\":{:.3},\"cmds_mean\":{:.1},\"quads_mean\":{:.1},\"glyph_rows_total\":{},\"image_rows_total\":{},\"scroll_start_px\":{:.1},\"scroll_peak_px\":{:.1},\"scroll_end_px\":{:.1},\"list\":{},\"rust_alloc_count\":{},\"rust_alloc_bytes\":{},\"rust_peak_live_bytes\":{},\"rss_kb\":{}}}",
        json_escape(g.name),
        g.wall_ms,
        g.cpu_process_ms,
        g.cpu_user_ms,
        g.cpu_sys_ms,
        g.cpu_process_ms / g.submitted_frames.max(1) as f64,
        g.submitted_frames,
        g.presented_frames,
        g.discarded_frames,
        g.refresh_hz,
        json_escape(g.refresh_source),
        g.frame_budget_ms,
        g.avg_fps,
        g.present_p50_ms,
        g.present_p95_ms,
        g.present_p99_ms,
        g.present_max_ms,
        g.missed_deadlines,
        g.missed_deadline_pct,
        g.skipped_vblanks,
        g.ui_mean_ms,
        g.ui_p95_ms,
        g.ui_max_ms,
        g.render_total_mean_ms,
        g.render_total_p95_ms,
        g.submit_mean_ms,
        g.cmds_mean,
        g.quads_mean,
        g.glyph_rows_total,
        g.image_rows_total,
        g.scroll_start_px,
        g.scroll_peak_px,
        g.scroll_end_px,
        format_list_counters_json(&g.list),
        g.alloc.alloc_count,
        g.alloc.alloc_bytes,
        g.alloc.peak_live_bytes,
        g.rss_kb,
    )
}

fn format_scroll_pass_json(p: &ScrollPassMetrics) -> String {
    let gs: Vec<String> = p.gestures.iter().map(format_gesture_json).collect();
    format!(
        "{{\"label\":{},\"combined\":{},\"gestures\":[{}]}}",
        json_escape(p.label),
        format_gesture_json(&p.combined),
        gs.join(",")
    )
}

fn format_startup_json(s: &StartupMetrics) -> String {
    format!(
        "{{\"setup_ms\":{:.3},\"first_frame_ms\":{:.3},\"total_wall_ms\":{:.3},\"cpu_process_ms\":{:.3},\"ui_ms\":{:.3},\"render_total_ms\":{:.3},\"submit_ms\":{:.3},\"cmds\":{},\"quads\":{},\"list\":{},\"rust_alloc_count\":{},\"rust_alloc_bytes\":{},\"rust_peak_live_bytes\":{},\"rss_kb\":{}}}",
        s.setup_ms,
        s.first_frame_ms,
        s.total_wall_ms,
        s.cpu_process_ms,
        s.ui_ms,
        s.render_total_ms,
        s.submit_ms,
        s.cmds,
        s.quads,
        format_list_counters_json(&s.list),
        s.alloc.alloc_count,
        s.alloc.alloc_bytes,
        s.alloc.peak_live_bytes,
        s.rss_kb,
    )
}

fn summarize_scroll_runs(passes: &[&ScrollPassMetrics]) -> String {
    let median_f = |f: fn(&GestureMetrics) -> f64| -> f64 {
        let vals: Vec<f64> = passes.iter().map(|p| f(&p.combined)).collect();
        percentile(&vals, 0.50)
    };
    let mut pooled = Vec::new();
    for p in passes {
        pooled.extend_from_slice(&p.combined.present_intervals_ms);
    }
    let total_missed: usize = passes.iter().map(|p| p.combined.missed_deadlines).sum();
    let total_presented: usize = passes.iter().map(|p| p.combined.presented_frames).sum();
    let total_submitted: usize = passes.iter().map(|p| p.combined.submitted_frames).sum();
    let median_u64 = |f: fn(&UnifiedListCounters) -> u64| -> u64 {
        let vals: Vec<f64> = passes.iter().map(|p| f(&p.combined.list) as f64).collect();
        percentile(&vals, 0.50).round() as u64
    };
    let max_usize = |f: fn(&UnifiedListCounters) -> usize| -> usize {
        passes
            .iter()
            .map(|p| f(&p.combined.list))
            .max()
            .unwrap_or(0)
    };
    let med_alloc_count = percentile(
        &passes
            .iter()
            .map(|p| p.combined.alloc.alloc_count as f64)
            .collect::<Vec<_>>(),
        0.50,
    )
    .round() as u64;
    let med_alloc_bytes = percentile(
        &passes
            .iter()
            .map(|p| p.combined.alloc.alloc_bytes as f64)
            .collect::<Vec<_>>(),
        0.50,
    )
    .round() as u64;
    let max_rss_kb = passes.iter().map(|p| p.combined.rss_kb).max().unwrap_or(0);

    format!(
        "{{\"median_avg_fps\":{:.2},\"pooled_p50_ms\":{:.3},\"pooled_p95_ms\":{:.3},\"pooled_p99_ms\":{:.3},\"pooled_max_ms\":{:.3},\"total_missed_deadlines\":{},\"total_presented_frames\":{},\"total_submitted_frames\":{},\"median_missed_deadline_pct\":{:.2},\"median_wall_ms\":{:.3},\"median_cpu_process_ms\":{:.3},\"median_cpu_ms_per_frame\":{:.3},\"median_ui_ms\":{:.3},\"median_ui_p95_ms\":{:.3},\"median_render_total_ms\":{:.3},\"median_submit_ms\":{:.3},\"median_cmds\":{:.1},\"median_quads\":{:.1},\"median_rows_iterated\":{},\"median_rows_built\":{},\"median_rows_measured\":{},\"median_measure_cache_hits\":{},\"median_row_cache_hits\":{},\"median_row_state_clones\":{},\"median_geometry_rebuilds\":{},\"peak_retained_rows\":{},\"peak_retained_control_rows\":{},\"peak_retained_bytes\":{},\"median_rust_alloc_count\":{},\"median_rust_alloc_bytes\":{},\"max_rss_kb\":{}}}",
        median_f(|g| g.avg_fps),
        percentile(&pooled, 0.50),
        percentile(&pooled, 0.95),
        percentile(&pooled, 0.99),
        pooled.iter().copied().fold(0.0_f64, f64::max),
        total_missed,
        total_presented,
        total_submitted,
        median_f(|g| g.missed_deadline_pct),
        median_f(|g| g.wall_ms),
        median_f(|g| g.cpu_process_ms),
        median_f(|g| g.cpu_process_ms / g.submitted_frames.max(1) as f64),
        median_f(|g| g.ui_mean_ms),
        median_f(|g| g.ui_p95_ms),
        median_f(|g| g.render_total_mean_ms),
        median_f(|g| g.submit_mean_ms),
        median_f(|g| g.cmds_mean),
        median_f(|g| g.quads_mean),
        median_u64(|c| c.rows_iterated),
        median_u64(|c| c.rows_built),
        median_u64(|c| c.rows_measured),
        median_u64(|c| c.measure_cache_hits),
        median_u64(|c| c.row_cache_hits),
        median_u64(|c| c.row_state_clones),
        median_u64(|c| c.geometry_rebuilds),
        max_usize(|c| c.peak_retained_rows),
        max_usize(|c| c.peak_retained_control_rows),
        max_usize(|c| c.peak_retained_bytes),
        med_alloc_count,
        med_alloc_bytes,
        max_rss_kb,
    )
}

fn summarize_startup_runs(runs: &[&StartupMetrics]) -> String {
    let med = |f: fn(&StartupMetrics) -> f64| -> f64 {
        percentile(&runs.iter().map(|s| f(s)).collect::<Vec<_>>(), 0.50)
    };
    format!(
        "{{\"median_setup_ms\":{:.3},\"median_first_frame_ms\":{:.3},\"median_total_wall_ms\":{:.3},\"median_cpu_process_ms\":{:.3},\"median_ui_ms\":{:.3},\"median_render_total_ms\":{:.3},\"median_rows_built\":{},\"median_rows_measured\":{},\"peak_retained_rows\":{},\"peak_retained_control_rows\":{},\"peak_retained_bytes\":{},\"median_rust_alloc_count\":{},\"median_rust_alloc_bytes\":{},\"max_rss_kb\":{}}}",
        med(|s| s.setup_ms),
        med(|s| s.first_frame_ms),
        med(|s| s.total_wall_ms),
        med(|s| s.cpu_process_ms),
        med(|s| s.ui_ms),
        med(|s| s.render_total_ms),
        med(|s| s.list.rows_built as f64).round() as u64,
        med(|s| s.list.rows_measured as f64).round() as u64,
        runs.iter()
            .map(|s| s.list.peak_retained_rows)
            .max()
            .unwrap_or(0),
        runs.iter()
            .map(|s| s.list.peak_retained_control_rows)
            .max()
            .unwrap_or(0),
        runs.iter()
            .map(|s| s.list.peak_retained_bytes)
            .max()
            .unwrap_or(0),
        med(|s| s.alloc.alloc_count as f64).round() as u64,
        med(|s| s.alloc.alloc_bytes as f64).round() as u64,
        runs.iter().map(|s| s.rss_kb).max().unwrap_or(0),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut width = 400u32;
    let mut height = 832u32;
    let mut scale = 2u32;
    let mut repeats = 3usize;
    let mut profile_label = String::from("host");
    let mut require_software = false;
    let mut telemetry = TelemetryMode::Full;
    let mut filter: Vec<String> = Vec::new();
    let mut font_path = PathBuf::from(
        std::env::var("BHOO_FONT")
            .unwrap_or_else(|_| "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf".into()),
    );

    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--width" => {
                i += 1;
                width = args[i].parse()?;
            }
            "--height" => {
                i += 1;
                height = args[i].parse()?;
            }
            "--scale" => {
                i += 1;
                scale = args[i].parse()?;
            }
            "--repeats" => {
                i += 1;
                repeats = args[i].parse()?;
            }
            "--profile-label" => {
                i += 1;
                profile_label = args[i].clone();
            }
            "--require-software" => {
                require_software = true;
            }
            "--telemetry" => {
                i += 1;
                telemetry = match args[i].as_str() {
                    "minimal" => TelemetryMode::Minimal,
                    _ => TelemetryMode::Full,
                };
            }
            "--scenarios" => {
                i += 1;
                filter = args[i]
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .collect();
            }
            "--font" => {
                i += 1;
                font_path = PathBuf::from(&args[i]);
            }
            other => {
                return Err(format!("Unknown argument: {other}").into());
            }
        }
        i += 1;
    }

    let mut app = BenchApp::new([width, height], scale, &font_path, require_software, telemetry)?;

    let selected: Vec<ScenarioDef> = if filter.is_empty() {
        ALL_SCENARIOS.to_vec()
    } else {
        ALL_SCENARIOS
            .iter()
            .copied()
            .filter(|s| filter.iter().any(|f| f == s.id))
            .collect()
    };
    if selected.is_empty() {
        return Err("No matching scenarios selected".into());
    }

    // One untimed JIT / shader compilation frame before measuring any scenario.
    {
        let mut warm = ActiveTarget::XmlList {
            layout: &LISTVIEW_LAYOUT,
            state: setup_xml_list_state(16, true, "JIT", &app.palette_icons),
        };
        let t = app.next_sim_time();
        let _ = app.present_one(&mut warm, app.idle_input(t))?;
    }

    let mut scenario_jsons = Vec::with_capacity(selected.len());
    for def in selected {
        let mut runs = Vec::with_capacity(repeats);
        for rep in 0..repeats {
            let run = app.run_scenario_once(def, rep)?;
            runs.push(run);
        }
        let startup_refs: Vec<&StartupMetrics> = runs.iter().map(|r| &r.startup).collect();
        let cold_refs: Vec<&ScrollPassMetrics> = runs.iter().map(|r| &r.cold_scroll).collect();
        let warm_refs: Vec<&ScrollPassMetrics> = runs.iter().map(|r| &r.warm_scroll).collect();

        let runs_json: Vec<String> = runs
            .iter()
            .map(|r| {
                format!(
                    "{{\"repeat\":{},\"startup\":{},\"cold_scroll\":{},\"warm_scroll\":{}}}",
                    r.repeat,
                    format_startup_json(&r.startup),
                    format_scroll_pass_json(&r.cold_scroll),
                    format_scroll_pass_json(&r.warm_scroll),
                )
            })
            .collect();

        // Also aggregate per-gesture medians across repeats for cold and warm passes.
        let mut gesture_summary_parts = Vec::new();
        for (pass_label, pass_refs) in [("cold", &cold_refs), ("warm", &warm_refs)] {
            for (gi, gname) in ["slow_drag", "fast_fling", "direction_reversal"]
                .iter()
                .enumerate()
            {
                let g_slice: Vec<&GestureMetrics> =
                    pass_refs.iter().map(|p| &p.gestures[gi]).collect();
                let med = |f: fn(&GestureMetrics) -> f64| -> f64 {
                    percentile(&g_slice.iter().map(|g| f(g)).collect::<Vec<_>>(), 0.50)
                };
                let mut pooled = Vec::new();
                for g in &g_slice {
                    pooled.extend_from_slice(&g.present_intervals_ms);
                }
                gesture_summary_parts.push(format!(
                    "{{\"pass\":{},\"gesture\":{},\"median_avg_fps\":{:.2},\"pooled_p95_ms\":{:.3},\"pooled_p99_ms\":{:.3},\"total_missed_deadlines\":{},\"total_presented_frames\":{},\"median_cpu_process_ms\":{:.3},\"median_ui_ms\":{:.3},\"median_ui_p95_ms\":{:.3},\"median_render_total_ms\":{:.3},\"median_rows_built\":{},\"median_rows_measured\":{},\"median_measure_cache_hits\":{},\"median_scroll_delta_px\":{:.1}}}",
                    json_escape(pass_label),
                    json_escape(gname),
                    med(|g| g.avg_fps),
                    percentile(&pooled, 0.95),
                    percentile(&pooled, 0.99),
                    g_slice.iter().map(|g| g.missed_deadlines).sum::<usize>(),
                    g_slice.iter().map(|g| g.presented_frames).sum::<usize>(),
                    med(|g| g.cpu_process_ms),
                    med(|g| g.ui_mean_ms),
                    med(|g| g.ui_p95_ms),
                    med(|g| g.render_total_mean_ms),
                    med(|g| g.list.rows_built as f64).round() as u64,
                    med(|g| g.list.rows_measured as f64).round() as u64,
                    med(|g| g.list.measure_cache_hits as f64).round() as u64,
                    med(|g| (g.scroll_peak_px - g.scroll_start_px).abs() as f64),
                ));
            }
        }

        scenario_jsons.push(format!(
            "{{\"id\":{},\"family\":{},\"rows\":{},\"startup_summary\":{},\"cold_summary\":{},\"warm_summary\":{},\"gesture_summary\":[{}],\"runs\":[{}]}}",
            json_escape(def.id),
            json_escape(def.family),
            def.rows,
            summarize_startup_runs(&startup_refs),
            summarize_scroll_runs(&cold_refs),
            summarize_scroll_runs(&warm_refs),
            gesture_summary_parts.join(","),
            runs_json.join(","),
        ));
    }

    let refresh_hz = if app.wl_state.output_refresh_mhz > 0 {
        app.wl_state.output_refresh_mhz as f64 / 1000.0
    } else {
        60.0
    };
    let affinity = cpu_affinity_cpus();
    let affinity_str = affinity
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join(",");
    let lp_threads = std::env::var("LP_NUM_THREADS").unwrap_or_else(|_| "default".into());
    let logical_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);

    let report = format!(
        "{{\"profile\":{},\"telemetry\":{},\"env\":{{\"cpu_model\":{},\"logical_cores\":{},\"affinity_cpus\":[{}],\"lp_num_threads\":{},\"gl_vendor\":{},\"gl_renderer\":{},\"gl_version\":{},\"logical_size\":[{},{}],\"phys_size\":[{},{}],\"scale\":{},\"output_mode_px\":[{},{}],\"output_refresh_hz\":{:.3},\"output_refresh_assumed\":{},\"wp_presentation\":{},\"repeats\":{}}},\"scenarios\":[{}]}}",
        json_escape(&profile_label),
        json_escape(match telemetry {
            TelemetryMode::Full => "full",
            TelemetryMode::Minimal => "minimal",
        }),
        json_escape(&cpu_model()),
        logical_cores,
        affinity_str,
        json_escape(&lp_threads),
        json_escape(&app.egl.gl_vendor),
        json_escape(&app.egl.gl_renderer),
        json_escape(&app.egl.gl_version),
        app.logical_size[0],
        app.logical_size[1],
        app.phys_size[0],
        app.phys_size[1],
        scale,
        app.wl_state.output_mode_px[0],
        app.wl_state.output_mode_px[1],
        refresh_hz,
        app.wl_state.output_refresh_mhz <= 0,
        app.wl_state.presentation.is_some(),
        repeats,
        scenario_jsons.join(","),
    );
    println!("{report}");
    Ok(())
}
