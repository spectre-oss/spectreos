//! Hardware & CPU performance benchmark suite for `libbhoo` (`bhoo`).
//!
//! Measures:
//! 1. Startup (`GlesRenderer::new` + `text_metrics()`)
//! 2. Core UI CPU (`Ui::frame_into` dense Material screen settled & animating, Metro Phone shell,
//!    `TextMetrics::width`/`lines`, `Motion` springs & `Easing::sample`, `Monet` wallpaper
//!    extraction, and warmed zero-allocation verification)
//! 3. Real Intel Iris Xe / Mesa GLES 3.0 GPU + CPU rendering via headless GBM/EGL (`/dev/dri/renderD128`
//!    or surfaceless fallback) with hardware `GL_EXT_disjoint_timer_query` timestamps and optional
//!    framebuffer pixel-diff verification (`--save-refs` / `--verify-refs`).

use bhoo::{
    ButtonVariant, CheckState, Color, DrawCommand, FontFamily, GlesRenderer, Image, Input,
    ListState, MonetScheme, MonetStyle, MotionPreference, Options, Rect, SystemIcon, TextMetrics,
    TextStyle, Ui, WallpaperColors,
    glow::{self, HasContext},
    loading::LoadingSample,
    motion::Spring,
    timing::Easing,
};
use std::{
    alloc::{GlobalAlloc, Layout, System},
    cell::Cell,
    ffi::{CStr, CString, c_char, c_int, c_uint, c_void},
    fs,
    io::Write,
    os::unix::io::AsRawFd,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

const OUT_W: u32 = 1920;
const OUT_H: u32 = 1080;

// ---------------------------------------------------------------------------
// Counting allocator (zero-overhead fast path when disabled)
// ---------------------------------------------------------------------------
struct CountingAlloc;

thread_local! {
    static COUNT_ENABLED: Cell<bool> = const { Cell::new(false) };
    static ALLOC_COUNT: Cell<usize> = const { Cell::new(0) };
    static ALLOC_BYTES: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if COUNT_ENABLED.with(Cell::get) {
            ALLOC_COUNT.with(|c| c.set(c.get() + 1));
            ALLOC_BYTES.with(|b| b.set(b.get() + layout.size()));
        }
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        if COUNT_ENABLED.with(Cell::get) {
            ALLOC_COUNT.with(|c| c.set(c.get() + 1));
            ALLOC_BYTES.with(|b| b.set(b.get() + new_size));
        }
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: CountingAlloc = CountingAlloc;

fn measure_allocs<F: FnOnce()>(f: F) -> (usize, usize) {
    ALLOC_COUNT.with(|c| c.set(0));
    ALLOC_BYTES.with(|b| b.set(0));
    COUNT_ENABLED.with(|e| e.set(true));
    f();
    COUNT_ENABLED.with(|e| e.set(false));
    (ALLOC_COUNT.with(Cell::get), ALLOC_BYTES.with(Cell::get))
}

// ---------------------------------------------------------------------------
// Headless EGL + GBM GLES 3.0 context (zero extra crate dependencies)
// ---------------------------------------------------------------------------
unsafe extern "C" {
    fn dlopen(filename: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlclose(handle: *mut c_void) -> c_int;
}

const RTLD_LAZY: c_int = 1;
const RTLD_LOCAL: c_int = 0;

const EGL_NONE: c_int = 0x3038;
const EGL_CONTEXT_MAJOR_VERSION: c_int = 0x3098;
const EGL_OPENGL_ES_API: c_uint = 0x30A0;
const EGL_PLATFORM_GBM_KHR: c_uint = 0x31D7;
const EGL_PLATFORM_SURFACELESS_MESA: c_uint = 0x31DD;

type EglDisplay = *mut c_void;
type EglContext = *mut c_void;
type GbmDevice = *mut c_void;

type FnEglGetProcAddress = unsafe extern "C" fn(*const c_char) -> *const c_void;
type FnEglGetPlatformDisplayExt =
    unsafe extern "C" fn(c_uint, *mut c_void, *const c_int) -> EglDisplay;
type FnEglInitialize = unsafe extern "C" fn(EglDisplay, *mut c_int, *mut c_int) -> c_uint;
type FnEglBindApi = unsafe extern "C" fn(c_uint) -> c_uint;
type FnEglCreateContext =
    unsafe extern "C" fn(EglDisplay, *mut c_void, EglContext, *const c_int) -> EglContext;
type FnEglMakeCurrent =
    unsafe extern "C" fn(EglDisplay, *mut c_void, *mut c_void, EglContext) -> c_uint;
type FnEglDestroyContext = unsafe extern "C" fn(EglDisplay, EglContext) -> c_uint;
type FnEglTerminate = unsafe extern "C" fn(EglDisplay) -> c_uint;
type FnGbmCreateDevice = unsafe extern "C" fn(c_int) -> GbmDevice;
type FnGbmDeviceDestroy = unsafe extern "C" fn(GbmDevice);

unsafe fn load_sym<T>(lib: *mut c_void, name: &CStr) -> Result<T, String> {
    let ptr = unsafe { dlsym(lib, name.as_ptr()) };
    if ptr.is_null() {
        return Err(format!("missing symbol {}", name.to_string_lossy()));
    }
    Ok(unsafe { std::mem::transmute_copy(&ptr) })
}

struct HeadlessEgl {
    egl_lib: *mut c_void,
    gbm_lib: *mut c_void,
    gbm_dev: GbmDevice,
    _drm_file: Option<fs::File>,
    display: EglDisplay,
    context: EglContext,
    egl_get_proc_address: FnEglGetProcAddress,
    egl_make_current: FnEglMakeCurrent,
    egl_destroy_context: FnEglDestroyContext,
    egl_terminate: FnEglTerminate,
    gbm_device_destroy: Option<FnGbmDeviceDestroy>,
}

impl HeadlessEgl {
    fn new(force_software: bool) -> Result<Self, String> {
        let egl_lib = unsafe { dlopen(c"libEGL.so.1".as_ptr(), RTLD_LAZY | RTLD_LOCAL) };
        if egl_lib.is_null() {
            return Err("dlopen libEGL.so.1 failed".into());
        }
        let egl_get_proc_address: FnEglGetProcAddress =
            unsafe { load_sym(egl_lib, c"eglGetProcAddress")? };
        let egl_initialize: FnEglInitialize = unsafe { load_sym(egl_lib, c"eglInitialize")? };
        let egl_bind_api: FnEglBindApi = unsafe { load_sym(egl_lib, c"eglBindAPI")? };
        let egl_create_context: FnEglCreateContext =
            unsafe { load_sym(egl_lib, c"eglCreateContext")? };
        let egl_make_current: FnEglMakeCurrent = unsafe { load_sym(egl_lib, c"eglMakeCurrent")? };
        let egl_destroy_context: FnEglDestroyContext =
            unsafe { load_sym(egl_lib, c"eglDestroyContext")? };
        let egl_terminate: FnEglTerminate = unsafe { load_sym(egl_lib, c"eglTerminate")? };

        let get_plat_ptr = unsafe { egl_get_proc_address(c"eglGetPlatformDisplayEXT".as_ptr()) };
        if get_plat_ptr.is_null() {
            return Err("missing eglGetPlatformDisplayEXT".into());
        }
        let get_plat: FnEglGetPlatformDisplayExt = unsafe { std::mem::transmute(get_plat_ptr) };

        let mut gbm_lib = std::ptr::null_mut();
        let mut gbm_dev = std::ptr::null_mut();
        let mut gbm_device_destroy = None;
        let mut drm_file = None;
        let mut display = std::ptr::null_mut();

        if !force_software
            && let Ok(file) = fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open("/dev/dri/renderD128")
        {
            let lib = unsafe { dlopen(c"libgbm.so.1".as_ptr(), RTLD_LAZY | RTLD_LOCAL) };
            if !lib.is_null() {
                if let (Ok(create), Ok(destroy)) = (
                    unsafe { load_sym::<FnGbmCreateDevice>(lib, c"gbm_create_device") },
                    unsafe { load_sym::<FnGbmDeviceDestroy>(lib, c"gbm_device_destroy") },
                ) {
                    let dev = unsafe { create(file.as_raw_fd()) };
                    if !dev.is_null() {
                        let dpy =
                            unsafe { get_plat(EGL_PLATFORM_GBM_KHR, dev, std::ptr::null()) };
                        if !dpy.is_null() {
                            drm_file = Some(file);
                            gbm_lib = lib;
                            gbm_dev = dev;
                            gbm_device_destroy = Some(destroy);
                            display = dpy;
                        } else {
                            unsafe { destroy(dev) };
                        }
                    }
                }
                if display.is_null() {
                    unsafe { dlclose(lib) };
                }
            }
        }

        if display.is_null() {
            display = unsafe {
                get_plat(
                    EGL_PLATFORM_SURFACELESS_MESA,
                    std::ptr::null_mut(),
                    std::ptr::null(),
                )
            };
        }
        if display.is_null() {
            return Err("failed to obtain EGL display (GBM or surfaceless)".into());
        }

        let (mut major, mut minor) = (0, 0);
        if unsafe { egl_initialize(display, &mut major, &mut minor) } == 0 {
            return Err("eglInitialize failed".into());
        }
        if unsafe { egl_bind_api(EGL_OPENGL_ES_API) } == 0 {
            return Err("eglBindAPI(GLES) failed".into());
        }
        let ctx_attribs = [EGL_CONTEXT_MAJOR_VERSION, 3, EGL_NONE];
        let context = unsafe {
            egl_create_context(
                display,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                ctx_attribs.as_ptr(),
            )
        };
        if context.is_null() {
            return Err("eglCreateContext(GLES3) failed".into());
        }
        if unsafe {
            egl_make_current(display, std::ptr::null_mut(), std::ptr::null_mut(), context)
        } == 0
        {
            return Err("eglMakeCurrent failed".into());
        }

        Ok(Self {
            egl_lib,
            gbm_lib,
            gbm_dev,
            _drm_file: drm_file,
            display,
            context,
            egl_get_proc_address,
            egl_make_current,
            egl_destroy_context,
            egl_terminate,
            gbm_device_destroy,
        })
    }

    fn load_gl(&self) -> glow::Context {
        let get_proc = self.egl_get_proc_address;
        unsafe {
            glow::Context::from_loader_function(|name| {
                let c = CString::new(name).unwrap();
                get_proc(c.as_ptr())
            })
        }
    }
}

impl Drop for HeadlessEgl {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.egl_make_current)(
                self.display,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            let _ = (self.egl_destroy_context)(self.display, self.context);
            let _ = (self.egl_terminate)(self.display);
            if let Some(destroy) = self.gbm_device_destroy
                && !self.gbm_dev.is_null()
            {
                destroy(self.gbm_dev);
            }
            if !self.gbm_lib.is_null() {
                dlclose(self.gbm_lib);
            }
            if !self.egl_lib.is_null() {
                dlclose(self.egl_lib);
            }
        }
    }
}

struct TargetFbo {
    fbo: glow::Framebuffer,
    tex: glow::Texture,
    w: u32,
    h: u32,
}

impl TargetFbo {
    fn new(gl: &glow::Context, w: u32, h: u32) -> Result<Self, String> {
        unsafe {
            let tex = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(tex));
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::NEAREST as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::NEAREST as i32,
            );
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                w as i32,
                h as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            let fbo = gl.create_framebuffer()?;
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
            gl.framebuffer_texture_2d(
                glow::FRAMEBUFFER,
                glow::COLOR_ATTACHMENT0,
                glow::TEXTURE_2D,
                Some(tex),
                0,
            );
            let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
            gl.bind_texture(glow::TEXTURE_2D, None);
            if status != glow::FRAMEBUFFER_COMPLETE {
                gl.delete_framebuffer(fbo);
                gl.delete_texture(tex);
                return Err(format!("offscreen benchmark FBO incomplete: {status:#x}"));
            }
            Ok(Self { fbo, tex, w, h })
        }
    }

    fn bind(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
        }
    }

    fn read_rgba(&self, gl: &glow::Context) -> Vec<u8> {
        let mut buf = vec![0u8; (self.w as usize) * (self.h as usize) * 4];
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
            gl.finish();
            gl.read_pixels(
                0,
                0,
                self.w as i32,
                self.h as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut buf)),
            );
        }
        buf
    }

    fn destroy(&self, gl: &glow::Context) {
        unsafe {
            gl.bind_framebuffer(glow::FRAMEBUFFER, None);
            gl.delete_framebuffer(self.fbo);
            gl.delete_texture(self.tex);
        }
    }
}

// ---------------------------------------------------------------------------
// Stats helpers & JSON formatting
// ---------------------------------------------------------------------------
#[derive(Clone, Debug, Default)]
struct Stats {
    mean_us: f64,
    p50_us: f64,
    p95_us: f64,
    p99_us: f64,
    min_us: f64,
}

fn summarize_us(samples: &mut [f64]) -> Stats {
    if samples.is_empty() {
        return Stats::default();
    }
    samples.sort_by(|a, b| a.total_cmp(b));
    let n = samples.len();
    let mean_us = samples.iter().sum::<f64>() / n as f64;
    let pct = |p: f64| samples[((n - 1) as f64 * p).round() as usize];
    Stats {
        mean_us,
        p50_us: pct(0.50),
        p95_us: pct(0.95),
        p99_us: pct(0.99),
        min_us: samples[0],
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

fn find_font() -> PathBuf {
    if let Some(p) = std::env::var_os("BHOO_FONT") {
        return PathBuf::from(p);
    }
    for p in [
        "/usr/share/fonts/Adwaita/AdwaitaSans-Regular.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
    ] {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return pb;
        }
    }
    panic!("No system font found; set BHOO_FONT");
}

// ---------------------------------------------------------------------------
// Scene builders
// ---------------------------------------------------------------------------
fn build_material_dashboard_ui(ui: &mut Ui, commands: &mut Vec<DrawCommand>, time: f64, tick: usize) {
    let bounds = Rect {
        x: 0.0,
        y: 0.0,
        width: OUT_W as f32,
        height: OUT_H as f32,
    };
    ui.viewport = Some(bounds);
    let mut switches = [true, false, true, false, true, false, true, false];
    let mut checks = [
        CheckState::Checked,
        CheckState::Unchecked,
        CheckState::Mixed,
        CheckState::Checked,
    ];
    let mut sliders = [25.0f32, 50.0, 75.0, 90.0];
    let mut tab = tick % 4;
    let mut list = ListState::default();
    let pointer = Some([
        180.0 + ((tick * 37) % 900) as f32,
        120.0 + ((tick * 23) % 700) as f32,
    ]);
    ui.frame_into(
        Input {
            time,
            pointer,
            ..Input::default()
        },
        bounds.inset(16.0),
        8.0,
        commands,
        |f| {
            f.tabs(1, &["Overview", "Devices", "Network", "System"], &mut tab, true);
            let area = f.available();
            let col_w = (area.width - 32.0) / 3.0;
            // Column 1: interactive controls
            f.within(Rect { width: col_w, ..area }, |f| {
                for i in 0..8 {
                    let id = 100 + i as u64;
                    let r = f.button_with(
                        id,
                        match i % 4 {
                            0 => "Apply configuration",
                            1 => "Sync workspace",
                            2 => "Inspect telemetry",
                            _ => "Reset defaults",
                        },
                        Options {
                            variant: match i % 3 {
                                0 => ButtonVariant::Filled,
                                1 => ButtonVariant::Outlined,
                                _ => ButtonVariant::Tonal,
                            },
                            ..Options::default()
                        },
                    );
                    if i == 0 {
                        f.tooltip(1000, r, "Apply current device profile");
                    }
                    f.switch(200 + i as u64, "Enable hardware path", &mut switches[i], true);
                }
                for i in 0..4 {
                    f.checkbox(300 + i as u64, "Verify checksum", &mut checks[i], true);
                    f.slider(400 + i as u64, "Level", &mut sliders[i], 0.0..=100.0, 1.0, true);
                }
            });
            // Column 2: chips, progress, badges, labels, dividers
            f.within(
                Rect {
                    x: area.x + col_w + 16.0,
                    width: col_w,
                    ..area
                },
                |f| {
                    for i in 0..10 {
                        f.chip(500 + i as u64, "Filter tag", i % 2 == (tick % 2), true);
                    }
                    f.divider();
                    for i in 0..6 {
                        f.label("Intel Iris Xe graphics pipeline ready for 120Hz frame pacing");
                        f.progress(600 + i as u64, "Upload", Some(((i + 1) as f32) / 7.0));
                    }
                    f.badge("99+");
                },
            );
            // Column 3: 100,000-row virtual list
            f.within(
                Rect {
                    x: area.x + (col_w + 16.0) * 2.0,
                    width: col_w,
                    ..area
                },
                |f| {
                    f.virtual_list(700, area.height - 24.0, 100_000, &mut list, |f, idx, sel| {
                        f.list_item(
                            10_000 + idx as u64,
                            "System service entry — active running",
                            sel,
                            true,
                        )
                    });
                },
            );
        },
    );
}

fn build_material_dashboard_gpu_scene() -> Vec<DrawCommand> {
    let mut cmds = Vec::with_capacity(1200);
    cmds.push(DrawCommand::Clear(Color(18, 20, 26, 255)));

    let cols = 6;
    let rows = 8;
    let pad = 16.0;
    let card_w = (OUT_W as f32 - pad * (cols + 1) as f32) / cols as f32;
    let card_h = (OUT_H as f32 - pad * (rows + 1) as f32) / rows as f32;

    let titles: [Arc<str>; 6] = [
        Arc::from("Display & Compositor"),
        Arc::from("Network Interfaces"),
        Arc::from("Audio PipeWire Bus"),
        Arc::from("Bluetooth Devices"),
        Arc::from("Power & Thermals"),
        Arc::from("Storage Volumes"),
    ];
    let subtitles: [Arc<str>; 4] = [
        Arc::from("Active · 1920×1080 @ 120Hz · Iris Xe"),
        Arc::from("Connected · 5 GHz WPA3 · 866 Mbps"),
        Arc::from("48 kHz · 64 samples · 1.3 ms latency"),
        Arc::from("NVMe Gen4 · 38°C · 412 GiB free"),
    ];
    let icons = [
        SystemIcon::Display,
        SystemIcon::Wifi,
        SystemIcon::Sound,
        SystemIcon::Bluetooth,
        SystemIcon::Battery,
        SystemIcon::Storage,
    ];

    for r in 0..rows {
        for c in 0..cols {
            let x = pad + c as f32 * (card_w + pad);
            let y = pad + r as f32 * (card_h + pad);
            let card = Rect {
                x,
                y,
                width: card_w,
                height: card_h,
            };
            // Interleaved Shadow -> RoundedRect -> Outline -> Pill -> Icon -> 2 Text labels
            // Mirrors real Material widgets!
            cmds.push(DrawCommand::Shadow {
                bounds: card,
                radius: 14.0,
                offset: [0.0, 3.0],
                blur: 10.0,
                spread: 0.0,
                color: Color(0, 0, 0, 96),
            });
            cmds.push(DrawCommand::RoundedRect {
                bounds: card,
                radius: 14.0,
                color: if (r + c) % 2 == 0 {
                    Color(32, 35, 44, 255)
                } else {
                    Color(38, 41, 52, 255)
                },
            });
            cmds.push(DrawCommand::Outline {
                bounds: card,
                radius: 14.0,
                width: 1.0,
                color: Color(70, 76, 94, 220),
            });
            // Small rounded pill button inside each card
            let pill = Rect {
                x: x + card_w - 78.0,
                y: y + card_h - 34.0,
                width: 66.0,
                height: 24.0,
            };
            cmds.push(DrawCommand::RoundedRect {
                bounds: pill,
                radius: 12.0,
                color: Color(196, 40, 71, 255),
            });
            // Status dot
            cmds.push(DrawCommand::Ellipse {
                bounds: Rect {
                    x: x + 14.0,
                    y: y + 16.0,
                    width: 10.0,
                    height: 10.0,
                },
                color: Color(97, 199, 102, 255),
            });
            // MSDF system icon
            let img = bhoo::icons::system_icon_msdf(icons[(r + c) % icons.len()]);
            cmds.push(DrawCommand::Image {
                bounds: Rect {
                    x: x + card_w - 36.0,
                    y: y + 12.0,
                    width: 22.0,
                    height: 22.0,
                },
                uv: [0.0, 0.0, 1.0, 1.0],
                radius: 0.0,
                color: Color(210, 218, 232, 255),
                image: img,
            });
            // Title & subtitle text
            cmds.push(DrawCommand::Text {
                bounds: Rect {
                    x: x + 32.0,
                    y: y + 10.0,
                    width: card_w - 74.0,
                    height: 22.0,
                },
                text: Arc::clone(&titles[c % titles.len()]),
                color: Color(242, 244, 248, 255),
                style: TextStyle {
                    size: 14.0,
                    weight: 600,
                    ..TextStyle::default()
                },
            });
            cmds.push(DrawCommand::Text {
                bounds: Rect {
                    x: x + 14.0,
                    y: y + 40.0,
                    width: card_w - 28.0,
                    height: 20.0,
                },
                text: Arc::clone(&subtitles[(r + c) % subtitles.len()]),
                color: Color(176, 184, 200, 255),
                style: TextStyle {
                    size: 12.0,
                    weight: 400,
                    ..TextStyle::default()
                },
            });
            cmds.push(DrawCommand::Text {
                bounds: pill,
                text: Arc::from("Open"),
                color: Color(255, 255, 255, 255),
                style: TextStyle {
                    size: 11.0,
                    weight: 500,
                    align: 1,
                    ..TextStyle::default()
                },
            });
        }
    }
    cmds
}

fn build_terminal_grid_scene() -> Vec<DrawCommand> {
    // Mirrors swterm/src/paint.rs: per row, emits bg rects, underlines, then styled monospace text runs.
    let mut cmds = Vec::with_capacity(900);
    cmds.push(DrawCommand::Clear(Color(16, 21, 28, 255)));
    let cw = 9.0f32;
    let ch = 20.0f32;
    let rows = 53usize;
    let snippets: [(&str, Color, u16, bool); 5] = [
        ("pub fn render_at(&mut self, commands: &[DrawCommand], ", Color(224, 233, 244, 255), 400, false),
        ("size: [u32; 2], scale: f32) -> Result<()> ", Color(117, 164, 205, 255), 700, false),
        ("// fast path for Intel Iris Xe GLES 3.2 ", Color(120, 136, 152, 255), 400, true),
        ("let quads = batch.len() / 4; ", Color(97, 199, 102, 255), 400, false),
        ("0x7fff_ff00_u64 ", Color(235, 211, 105, 255), 400, false),
    ];
    let arcs: Vec<Arc<str>> = snippets.iter().map(|s| Arc::from(s.0)).collect();
    for r in 0..rows {
        let y = 4.0 + r as f32 * ch;
        // Highlighted cell background runs on each row (like syntax/selection/status)
        for seg in 0..4 {
            let sx = 4.0 + (seg * 42 + (r % 5) * 3) as f32 * cw;
            cmds.push(DrawCommand::RoundedRect {
                bounds: Rect {
                    x: sx,
                    y,
                    width: 14.0 * cw,
                    height: ch,
                },
                radius: 0.0,
                color: if seg == 0 {
                    Color(26, 36, 48, 255)
                } else {
                    Color(34, 42, 56, 255)
                },
            });
        }
        // Underline on every 4th row
        if r % 4 == 0 {
            cmds.push(DrawCommand::RoundedRect {
                bounds: Rect {
                    x: 4.0,
                    y: y + ch - 3.0,
                    width: 240.0,
                    height: 1.0,
                },
                radius: 0.0,
                color: Color(236, 120, 117, 255),
            });
        }
        let mut x = 4.0;
        for (i, (_, fg, weight, italic)) in snippets.iter().enumerate() {
            let idx = (i + r) % snippets.len();
            let w = snippets[idx].0.len() as f32 * cw;
            cmds.push(DrawCommand::Text {
                bounds: Rect {
                    x,
                    y,
                    width: w,
                    height: ch,
                },
                text: Arc::clone(&arcs[idx]),
                color: *fg,
                style: TextStyle {
                    size: 14.6667,
                    weight: *weight,
                    italic: *italic,
                    family: FontFamily::Monospace,
                    ..TextStyle::default()
                },
            });
            x += w;
        }
    }
    // Cursor block
    cmds.push(DrawCommand::RoundedRect {
        bounds: Rect {
            x: 4.0 + 18.0 * cw,
            y: 4.0 + 12.0 * ch,
            width: cw,
            height: ch,
        },
        radius: 0.0,
        color: Color(113, 225, 209, 255),
    });
    cmds
}

fn build_heavy_text_scene() -> Vec<DrawCommand> {
    let mut cmds = Vec::with_capacity(260);
    cmds.push(DrawCommand::Clear(Color(20, 22, 28, 255)));
    let lines = [
        "The quick brown fox jumps over the lazy dog 0123456789 !@#$%^&*()",
        "AVATAR Typography kerning & subpixel glyph positioning at 14px/16px",
        "12:30 سلام دنیا — Persian & English mixed BiDi shaping test line",
        "fn execute_commands(&mut self, commands: &[DrawCommand]) -> Result<()>",
    ];
    for row in 0..60 {
        for col in 0..4 {
            let idx = (row + col) % lines.len();
            let text = format!("[{row:02}:{col}] {}", lines[idx]);
            cmds.push(DrawCommand::Text {
                bounds: Rect {
                    x: 12.0 + col as f32 * 474.0,
                    y: 8.0 + row as f32 * 17.5,
                    width: 460.0,
                    height: 17.0,
                },
                text: Arc::from(text),
                color: Color(236, 238, 245, 255),
                style: TextStyle {
                    size: 12.0 + ((row + col) % 4) as f32 * 1.5,
                    weight: if row % 5 == 0 { 700 } else { 400 },
                    italic: row % 7 == 0,
                    family: match col {
                        2 => FontFamily::Serif,
                        3 => FontFamily::Monospace,
                        _ => FontFamily::Sans,
                    },
                    ..TextStyle::default()
                },
            });
        }
    }
    cmds
}

fn build_rounded_layers_scene(offset_x: f32, offset_y: f32) -> Vec<DrawCommand> {
    let mut cmds = Vec::with_capacity(240);
    cmds.push(DrawCommand::Clear(Color(14, 16, 22, 255)));
    // Full-screen opaque clipped backdrop (exercises cached-layer promotion on PushClip)
    cmds.push(DrawCommand::PushClip(Rect {
        x: 0.0,
        y: 0.0,
        width: OUT_W as f32,
        height: OUT_H as f32,
    }));
    cmds.push(DrawCommand::RoundedRect {
        bounds: Rect {
            x: 0.0,
            y: 0.0,
            width: OUT_W as f32,
            height: OUT_H as f32,
        },
        radius: 0.0,
        color: Color(18, 21, 28, 255),
    });
    for i in 0..24 {
        cmds.push(DrawCommand::RoundedRect {
            bounds: Rect {
                x: 40.0 + (i % 6) as f32 * 305.0,
                y: 40.0 + (i / 6) as f32 * 240.0,
                width: 280.0,
                height: 210.0,
            },
            radius: 16.0,
            color: Color(30 + (i * 3) as u8, 34 + (i * 2) as u8, 44, 255),
        });
    }
    cmds.push(DrawCommand::PopClip);

    // 6 translucent / rounded floating layers translating smoothly (tests layer cache & FBOs)
    for i in 0..6 {
        let bx = 80.0 + (i % 3) as f32 * 560.0 + offset_x;
        let by = 90.0 + (i / 3) as f32 * 450.0 + offset_y;
        let card = Rect {
            x: bx,
            y: by,
            width: 480.0,
            height: 360.0,
        };
        cmds.push(DrawCommand::PushRoundedLayer {
            bounds: card,
            radius: 28.0,
        });
        cmds.push(DrawCommand::RoundedRect {
            bounds: card,
            radius: 0.0,
            color: Color(40, 44, 58, 255),
        });
        for row in 0..5 {
            cmds.push(DrawCommand::RoundedRect {
                bounds: Rect {
                    x: bx + 20.0,
                    y: by + 24.0 + row as f32 * 64.0,
                    width: 440.0,
                    height: 48.0,
                },
                radius: 12.0,
                color: Color(56, 62, 78, 255),
            });
            cmds.push(DrawCommand::Text {
                bounds: Rect {
                    x: bx + 36.0,
                    y: by + 34.0 + row as f32 * 64.0,
                    width: 400.0,
                    height: 28.0,
                },
                text: Arc::from("Cached rounded layer row item"),
                color: Color(240, 242, 248, 255),
                style: TextStyle {
                    size: 15.0,
                    ..TextStyle::default()
                },
            });
        }
        cmds.push(DrawCommand::PopLayer);
    }
    cmds
}

fn make_test_wallpaper(w: u32, h: u32) -> Vec<u8> {
    let mut px = vec![0u8; (w as usize) * (h as usize) * 4];
    for y in 0..h {
        let yf = y as f32 / h as f32;
        for x in 0..w {
            let xf = x as f32 / w as f32;
            let o = ((y * w + x) * 4) as usize;
            px[o] = (30.0 + 180.0 * xf) as u8;
            px[o + 1] = (40.0 + 160.0 * yf) as u8;
            px[o + 2] = (180.0 - 120.0 * xf * yf) as u8;
            px[o + 3] = 255;
        }
    }
    px
}

fn build_images_and_msdf_scene(wallpaper: &Image, tiles: &[Image]) -> Vec<DrawCommand> {
    let mut cmds = Vec::with_capacity(120);
    cmds.push(DrawCommand::Clear(Color(12, 14, 18, 255)));
    cmds.push(DrawCommand::Image {
        bounds: Rect {
            x: 0.0,
            y: 0.0,
            width: OUT_W as f32,
            height: OUT_H as f32,
        },
        uv: [0.0, 0.0, 1.0, 1.0],
        radius: 0.0,
        color: Color(255, 255, 255, 255),
        image: wallpaper.clone(),
    });
    for (i, tile) in tiles.iter().enumerate() {
        cmds.push(DrawCommand::Image {
            bounds: Rect {
                x: 48.0 + (i % 8) as f32 * 224.0,
                y: 64.0 + (i / 8) as f32 * 224.0,
                width: 196.0,
                height: 196.0,
            },
            uv: [0.0, 0.0, 1.0, 1.0],
            radius: 20.0,
            color: Color(255, 255, 255, 240),
            image: tile.clone(),
        });
    }
    for (i, &icon) in SystemIcon::ALL.iter().take(24).enumerate() {
        let img = bhoo::icons::system_icon_msdf(icon);
        cmds.push(DrawCommand::Image {
            bounds: Rect {
                x: 48.0 + (i % 12) as f32 * 148.0,
                y: 820.0 + (i / 12) as f32 * 96.0,
                width: 48.0,
                height: 48.0,
            },
            uv: [0.0, 0.0, 1.0, 1.0],
            radius: 0.0,
            color: Color(245, 248, 255, 255),
            image: img,
        });
    }
    cmds
}

fn build_shapes_and_effects_scene() -> Vec<DrawCommand> {
    let mut cmds = Vec::with_capacity(200);
    cmds.push(DrawCommand::Clear(Color(16, 18, 24, 255)));
    for i in 0..24 {
        let x = 40.0 + (i % 8) as f32 * 230.0;
        let y = 40.0 + (i / 8) as f32 * 320.0;
        let b = Rect {
            x,
            y,
            width: 190.0,
            height: 110.0,
        };
        cmds.push(DrawCommand::RoundedRect {
            bounds: b,
            radius: 16.0,
            color: Color(34, 38, 48, 255),
        });
        cmds.push(DrawCommand::Ripple {
            bounds: b,
            corner_radius: 16.0,
            center: [x + 64.0, y + 55.0],
            radius: 85.0,
            color: Color(196, 40, 71, 64),
            soft: i % 2 == 0,
        });
        cmds.push(DrawCommand::Arc {
            bounds: Rect {
                x: x + 12.0,
                y: y + 130.0,
                width: 56.0,
                height: 56.0,
            },
            start: 0.4,
            sweep: 4.1,
            stroke: 5.0,
            color: Color(113, 225, 209, 255),
            rounded: true,
        });
        cmds.push(DrawCommand::Loading {
            bounds: Rect {
                x: x + 84.0,
                y: y + 130.0,
                width: 56.0,
                height: 56.0,
            },
            sample: LoadingSample {
                shape: (i % 7) as u8,
                progress: (i as f32 * 0.04) % 1.0,
                rotation: i as f32 * 0.25,
            },
            color: Color(196, 40, 71, 255),
        });
        cmds.push(DrawCommand::Shape {
            bounds: Rect {
                x: x + 148.0,
                y: y + 136.0,
                width: 40.0,
                height: 40.0,
            },
            index: (i % 12) as u8,
            color: Color(235, 211, 105, 255),
            rotation: i as f32 * 0.15,
        });
        cmds.push(DrawCommand::Polyline {
            points: [
                [x + 12.0, y + 230.0],
                [x + 95.0, y + 205.0],
                [x + 178.0, y + 245.0],
            ],
            count: 3,
            width: 3.0,
            color: Color(117, 164, 205, 255),
        });
        cmds.push(DrawCommand::Line {
            from: [x + 12.0, y + 270.0],
            to: [x + 178.0, y + 270.0],
            width: 2.0,
            color: Color(97, 199, 102, 255),
        });
    }
    cmds
}

// ---------------------------------------------------------------------------
// GPU Benchmark Runner
// ---------------------------------------------------------------------------
#[derive(Clone, Debug, Default)]
struct GpuSceneResult {
    cpu: Stats,
    gpu: Stats,
    quads: u32,
    flushes: u32,
    layers: u32,
    checksum: u64,
    pixel_max_diff: Option<u8>,
    pixel_diff_count: Option<usize>,
}

#[allow(clippy::too_many_arguments)]
fn bench_gpu_scene(
    name: &str,
    gl: &glow::Context,
    fbo: &TargetFbo,
    renderer: &mut GlesRenderer,
    warmup: usize,
    frames: usize,
    scale: f32,
    save_refs: Option<&Path>,
    verify_refs: Option<&Path>,
    scenes: &[Vec<DrawCommand>],
) -> Result<GpuSceneResult, String> {
    fbo.bind(gl);
    let size = [fbo.w, fbo.h];

    // Warmup & drain
    for i in 0..warmup {
        let cmds = &scenes[i % scenes.len()];
        renderer.render(cmds, size, scale).map_err(|e| e.to_string())?;
        unsafe { gl.flush() };
        let _ = renderer.drain_gpu_timings();
    }
    unsafe { gl.finish() };
    let _ = renderer.drain_gpu_timings();

    let mut cpu_samples = Vec::with_capacity(frames);
    let mut gpu_samples = Vec::with_capacity(frames);
    let mut last_stats = bhoo::GlesRenderStats::default();

    for i in 0..frames {
        let cmds = &scenes[(warmup + i) % scenes.len()];
        let t0 = Instant::now();
        renderer.render(cmds, size, scale).map_err(|e| e.to_string())?;
        unsafe { gl.flush() };
        let elapsed_us = t0.elapsed().as_secs_f64() * 1e6;
        cpu_samples.push(elapsed_us);
        last_stats = renderer.last_stats();

        // Drain every 4 frames (waiting briefly only if in-flight ring nears capacity)
        if i % 4 == 3 {
            for t in renderer.drain_gpu_timings() {
                if !t.disjoint
                    && let Some(fg) = t.fg_ns
                {
                    gpu_samples.push(fg as f64 / 1e3);
                }
            }
        }
    }

    // Drain remaining GPU timer queries cleanly
    unsafe { gl.finish() };
    let drain_deadline = Instant::now() + Duration::from_millis(200);
    while renderer.has_pending_gpu_timings() && Instant::now() < drain_deadline {
        for t in renderer.drain_gpu_timings() {
            if !t.disjoint
                && let Some(fg) = t.fg_ns
            {
                gpu_samples.push(fg as f64 / 1e3);
            }
        }
        if renderer.has_pending_gpu_timings() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    // Render deterministic final frame for checksum / pixel diff verification
    let final_cmds = &scenes[warmup % scenes.len()];
    renderer
        .render(final_cmds, size, scale)
        .map_err(|e| e.to_string())?;
    let pixels = fbo.read_rgba(gl);
    let checksum = fnv1a64(&pixels);

    if let Some(dir) = save_refs {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        fs::write(dir.join(format!("{name}.rgba")), &pixels).map_err(|e| e.to_string())?;
    }

    let mut pixel_max_diff = None;
    let mut pixel_diff_count = None;
    if let Some(dir) = verify_refs {
        let ref_path = dir.join(format!("{name}.rgba"));
        if ref_path.is_file() {
            let expected = fs::read(&ref_path).map_err(|e| e.to_string())?;
            if expected.len() != pixels.len() {
                return Err(format!("reference size mismatch for {name}"));
            }
            let mut max_d = 0u8;
            let mut diff_px = 0usize;
            for (a, b) in pixels.chunks_exact(4).zip(expected.chunks_exact(4)) {
                let d = a[0]
                    .abs_diff(b[0])
                    .max(a[1].abs_diff(b[1]))
                    .max(a[2].abs_diff(b[2]))
                    .max(a[3].abs_diff(b[3]));
                if d > 0 {
                    diff_px += 1;
                    max_d = max_d.max(d);
                }
            }
            pixel_max_diff = Some(max_d);
            pixel_diff_count = Some(diff_px);
        }
    }

    Ok(GpuSceneResult {
        cpu: summarize_us(&mut cpu_samples),
        gpu: summarize_us(&mut gpu_samples),
        quads: last_stats.quads,
        flushes: last_stats.flushes,
        layers: last_stats.layers,
        checksum,
        pixel_max_diff,
        pixel_diff_count,
    })
}

// ---------------------------------------------------------------------------
// CPU Benchmark Helpers
// ---------------------------------------------------------------------------
fn bench_cpu(warmup: usize, iters: usize, mut f: impl FnMut(usize)) -> Stats {
    for i in 0..warmup {
        f(i);
    }
    let mut samples = Vec::with_capacity(iters);
    for i in 0..iters {
        let t0 = Instant::now();
        f(warmup + i);
        samples.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    summarize_us(&mut samples)
}

fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            _ => out.push(ch),
        }
    }
    out
}

fn stats_json(s: &Stats) -> String {
    format!(
        "{{\"mean_us\":{:.3},\"p50_us\":{:.3},\"p95_us\":{:.3},\"p99_us\":{:.3},\"min_us\":{:.3}}}",
        s.mean_us, s.p50_us, s.p95_us, s.p99_us, s.min_us
    )
}

fn gpu_scene_json(r: &GpuSceneResult) -> String {
    format!(
        "{{\"cpu_mean_us\":{:.3},\"cpu_p50_us\":{:.3},\"cpu_p95_us\":{:.3},\"gpu_mean_us\":{:.3},\"gpu_p50_us\":{:.3},\"gpu_p95_us\":{:.3},\"quads\":{},\"flushes\":{},\"layers\":{},\"checksum\":\"{:016x}\",\"pixel_max_diff\":{},\"pixel_diff_count\":{}}}",
        r.cpu.mean_us,
        r.cpu.p50_us,
        r.cpu.p95_us,
        r.gpu.mean_us,
        r.gpu.p50_us,
        r.gpu.p95_us,
        r.quads,
        r.flushes,
        r.layers,
        r.checksum,
        r.pixel_max_diff.map_or_else(|| "null".into(), |d| d.to_string()),
        r.pixel_diff_count.map_or_else(|| "null".into(), |d| d.to_string()),
    )
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let mut json_out: Option<PathBuf> = None;
    let mut save_refs: Option<PathBuf> = None;
    let mut verify_refs: Option<PathBuf> = None;
    let mut only: Option<String> = None;
    let mut iterations: usize = 1;
    let mut software = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--json" => {
                i += 1;
                json_out = Some(PathBuf::from(&args[i]));
            }
            "--save-refs" => {
                i += 1;
                save_refs = Some(PathBuf::from(&args[i]));
            }
            "--verify-refs" => {
                i += 1;
                verify_refs = Some(PathBuf::from(&args[i]));
            }
            "--only" => {
                i += 1;
                only = Some(args[i].clone());
            }
            "--iterations" => {
                i += 1;
                iterations = args[i].parse::<usize>().unwrap_or(1).max(1);
            }
            "--software" => software = true,
            _ => {}
        }
        i += 1;
    }

    let want = |name: &str| only.as_ref().is_none_or(|f| name.contains(f.as_str()));
    let font_path = find_font();

    // -----------------------------------------------------------------------
    // 1. Core CPU benchmarks
    // -----------------------------------------------------------------------
    let mut ui_settled = Stats::default();
    let mut ui_animating = Stats::default();
    let mut ui_warmed_allocs: usize = 0;
    let mut text_width_ascii = Stats::default();
    let mut text_lines_wrap = Stats::default();
    let mut motion_settled = Stats::default();
    let mut motion_active = Stats::default();
    let mut easing_batch = Stats::default();
    let mut monet_extract_ms: f64 = 0.0;
    let mut monet_theme_us = Stats::default();

    if want("core_cpu") {
        let mut ui = Ui::default();
        let mut cmds = Vec::new();
        // Warmup & verify zero allocs on settled controls
        for k in 0..5 {
            build_material_dashboard_ui(&mut ui, &mut cmds, k as f64 * 0.016, 0);
        }
        let mut alloc_ui = Ui::default();
        let mut alloc_cmds = Vec::new();
        let ab = Rect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 1000.0,
        };
        let mut sw = false;
        for _ in 0..3 {
            alloc_ui.frame_into(Input::default(), ab, 8.0, &mut alloc_cmds, |f| {
                for id in 1..10 {
                    f.button(id, "Unchanged");
                }
                f.switch(100, "State", &mut sw, true);
                f.chip(200, "Filter", true, true);
            });
        }
        let (cnt, _) = measure_allocs(|| {
            for k in 0..60 {
                alloc_ui.frame_into(
                    Input {
                        time: k as f64 / 60.0,
                        ..Input::default()
                    },
                    ab,
                    8.0,
                    &mut alloc_cmds,
                    |f| {
                        for id in 1..10 {
                            f.button(id, "Unchanged");
                        }
                        f.switch(100, "State", &mut sw, true);
                        f.chip(200, "Filter", k / 15 % 2 == 0, true);
                    },
                );
            }
        });
        ui_warmed_allocs = cnt;

        ui_settled = bench_cpu(10, 120 * iterations, |k| {
            build_material_dashboard_ui(&mut ui, &mut cmds, 10.0 + k as f64 * 0.016, 0);
        });
        ui_animating = bench_cpu(10, 120 * iterations, |k| {
            build_material_dashboard_ui(&mut ui, &mut cmds, 20.0 + k as f64 * 0.008, k);
        });

        let metrics = TextMetrics::default();
        let ascii_samples: Vec<String> = (0..200)
            .map(|k| format!("NetworkManager connection eth{k} active 1000Mbps full-duplex"))
            .collect();
        let style = TextStyle::default();
        text_width_ascii = bench_cpu(10, 200 * iterations, |_| {
            let mut sum = 0.0f32;
            for s in &ascii_samples {
                sum += metrics.width(s, style);
            }
            std::hint::black_box(sum);
        });
        let paragraph = "Intel Iris Xe graphics with Wayland EGL and OpenGL ES 3.0 delivers low-latency rendering for desktop applications, terminals, and responsive settings panels across HiDPI displays.";
        text_lines_wrap = bench_cpu(10, 200 * iterations, |_| {
            let mut lines = 0usize;
            for _ in 0..50 {
                lines += metrics.lines(paragraph, 280.0, style, |l| {
                    std::hint::black_box(l);
                });
            }
            std::hint::black_box(lines);
        });

        let mut motion = bhoo::motion::Motion::default();
        motion.begin(0.0, MotionPreference::Full);
        for id in 0..256u64 {
            motion.effect(id, 0, 1.0, 1.0, Spring::EFFECTS);
        }
        motion_settled = bench_cpu(10, 300 * iterations, |k| {
            motion.begin(1.0 + k as f64 * 0.016, MotionPreference::Full);
            let mut acc = 0.0f32;
            for id in 0..256u64 {
                acc += motion.effect(id, 0, 1.0, 1.0, Spring::EFFECTS);
            }
            motion.finish();
            std::hint::black_box(acc);
        });

        let mut motion2 = bhoo::motion::Motion::default();
        motion_active = bench_cpu(10, 300 * iterations, |k| {
            let target = if k % 30 < 15 { 1.0 } else { 0.0 };
            motion2.begin(k as f64 * 0.008, MotionPreference::Full);
            let mut acc = 0.0f32;
            for id in 0..256u64 {
                acc += motion2.effect(id, 0, target, 0.0, Spring::SPATIAL);
            }
            motion2.finish();
            std::hint::black_box(acc);
        });

        easing_batch = bench_cpu(10, 300 * iterations, |_| {
            let mut acc = 0.0f32;
            for step in 0..500 {
                let x = step as f32 / 500.0;
                acc += Easing::Standard.sample(x)
                    + Easing::Emphasized.sample(x)
                    + Easing::EmphasizedDecelerate.sample(x);
            }
            std::hint::black_box(acc);
        });

        let wp_pixels = make_test_wallpaper(OUT_W, OUT_H);
        let t0 = Instant::now();
        let wc = WallpaperColors::from_rgba(OUT_W, OUT_H, &wp_pixels);
        monet_extract_ms = t0.elapsed().as_secs_f64() * 1e3;
        std::hint::black_box(&wc);

        monet_theme_us = bench_cpu(5, 60 * iterations, |k| {
            let seed = bhoo::monet::BASIC_COLOR_SEEDS[k % 16].1;
            let theme = MonetScheme::new(seed, k % 2 == 0, MonetStyle::TonalSpot).to_theme();
            std::hint::black_box(theme);
        });
    }

    // -----------------------------------------------------------------------
    // 2. Startup + Real GPU benchmarks (Headless GBM/EGL Intel Iris Xe)
    // -----------------------------------------------------------------------
    let egl = HeadlessEgl::new(software)?;
    let gl_for_fbo = egl.load_gl();
    let fbo = TargetFbo::new(&gl_for_fbo, OUT_W, OUT_H)?;
    fbo.bind(&gl_for_fbo);

    let t_start = Instant::now();
    let mut renderer = GlesRenderer::new(egl.load_gl(), &font_path)?;
    let renderer_new_ms = t_start.elapsed().as_secs_f64() * 1e3;

    let t_tm = Instant::now();
    let tm = renderer.text_metrics();
    let text_metrics_ms = t_tm.elapsed().as_secs_f64() * 1e3;
    std::hint::black_box(tm);

    let gl_version = renderer.gl_version().to_string();
    let gl_renderer = renderer.gl_renderer().to_string();
    let gpu_timers = renderer.supports_gpu_timers();
    renderer.set_gpu_timers(true);

    let gpu_frames = 120 * iterations;
    let mut gpu_material = GpuSceneResult::default();
    let mut gpu_terminal = GpuSceneResult::default();
    let mut gpu_text_steady = GpuSceneResult::default();
    let mut gpu_text_cold_ms: f64 = 0.0;
    let mut gpu_layers_anim = GpuSceneResult::default();
    let mut gpu_images_msdf = GpuSceneResult::default();
    let mut gpu_wallpaper_upload_ms: f64 = 0.0;
    let mut gpu_shapes = GpuSceneResult::default();

    if want("material_dashboard") {
        let scene = vec![build_material_dashboard_gpu_scene()];
        gpu_material = bench_gpu_scene(
            "material_dashboard",
            &gl_for_fbo,
            &fbo,
            &mut renderer,
            12,
            gpu_frames,
            1.0,
            save_refs.as_deref(),
            verify_refs.as_deref(),
            &scene,
        )?;
    }

    if want("terminal_grid") {
        let scene = vec![build_terminal_grid_scene()];
        gpu_terminal = bench_gpu_scene(
            "terminal_grid",
            &gl_for_fbo,
            &fbo,
            &mut renderer,
            12,
            gpu_frames,
            1.0,
            save_refs.as_deref(),
            verify_refs.as_deref(),
            &scene,
        )?;
    }

    if want("heavy_text") {
        let scene = build_heavy_text_scene();
        // Measure cold glyph shaping + Skrifa/Zeno rasterization + atlas upload at fresh scale 1.25
        fbo.bind(&gl_for_fbo);
        unsafe { gl_for_fbo.finish() };
        let t0 = Instant::now();
        renderer.render(&scene, [OUT_W, OUT_H], 1.25)?;
        unsafe { gl_for_fbo.finish() };
        gpu_text_cold_ms = t0.elapsed().as_secs_f64() * 1e3;
        let _ = renderer.drain_gpu_timings();

        let scenes = vec![scene];
        gpu_text_steady = bench_gpu_scene(
            "heavy_text_steady",
            &gl_for_fbo,
            &fbo,
            &mut renderer,
            12,
            gpu_frames,
            1.0,
            save_refs.as_deref(),
            verify_refs.as_deref(),
            &scenes,
        )?;
    }

    if want("rounded_layers") {
        let scenes: Vec<Vec<DrawCommand>> = (0..64)
            .map(|k| build_rounded_layers_scene((k as f32 * 0.15).sin() * 24.0, (k as f32 * 0.1).cos() * 16.0))
            .collect();
        gpu_layers_anim = bench_gpu_scene(
            "rounded_layers_anim",
            &gl_for_fbo,
            &fbo,
            &mut renderer,
            12,
            gpu_frames,
            1.0,
            save_refs.as_deref(),
            verify_refs.as_deref(),
            &scenes,
        )?;
    }

    if want("images_msdf") {
        let wp_px = make_test_wallpaper(OUT_W, OUT_H);
        let wallpaper = Image::rgba(OUT_W, OUT_H, wp_px).unwrap();
        let tiles: Vec<Image> = (0..16)
            .map(|k| {
                let mut px = vec![0u8; 128 * 128 * 4];
                for y in 0..128 {
                    for x in 0..128 {
                        let o = (y * 128 + x) * 4;
                        px[o] = ((x * 2 + k * 13) & 255) as u8;
                        px[o + 1] = ((y * 2 + k * 7) & 255) as u8;
                        px[o + 2] = (180usize.wrapping_sub(k * 9) & 255) as u8;
                        px[o + 3] = if k % 2 == 0 { 255 } else { 220 };
                    }
                }
                Image::rgba(128, 128, px).unwrap()
            })
            .collect();
        // Time cold 1080p wallpaper premultiply + standalone upload + mipmaps
        fbo.bind(&gl_for_fbo);
        unsafe { gl_for_fbo.finish() };
        let t0 = Instant::now();
        renderer.prewarm_images(std::slice::from_ref(&wallpaper))?;
        unsafe { gl_for_fbo.finish() };
        gpu_wallpaper_upload_ms = t0.elapsed().as_secs_f64() * 1e3;

        let scene = vec![build_images_and_msdf_scene(&wallpaper, &tiles)];
        gpu_images_msdf = bench_gpu_scene(
            "images_and_msdf",
            &gl_for_fbo,
            &fbo,
            &mut renderer,
            12,
            gpu_frames,
            1.0,
            save_refs.as_deref(),
            verify_refs.as_deref(),
            &scene,
        )?;
    }

    if want("shapes") {
        let scene = vec![build_shapes_and_effects_scene()];
        gpu_shapes = bench_gpu_scene(
            "shapes_and_effects",
            &gl_for_fbo,
            &fbo,
            &mut renderer,
            12,
            gpu_frames,
            1.0,
            save_refs.as_deref(),
            verify_refs.as_deref(),
            &scene,
        )?;
    }

    // Release GL resources while context is still current
    drop(renderer);
    fbo.destroy(&gl_for_fbo);
    drop(gl_for_fbo);
    drop(egl);

    let json = format!(
        concat!(
            "{{\n",
            "  \"meta\": {{\"gl_version\":\"{}\",\"gl_renderer\":\"{}\",\"gpu_timers\":{},\"output_size\":\"{}x{}\",\"iterations\":{}}},\n",
            "  \"startup\": {{\"renderer_new_ms\":{:.3},\"text_metrics_ms\":{:.3}}},\n",
            "  \"core_cpu\": {{\n",
            "    \"ui_material_settled\": {},\n",
            "    \"ui_material_animating\": {},\n",
            "    \"ui_warmed_allocs\": {},\n",
            "    \"text_width_ascii_200\": {},\n",
            "    \"text_lines_wrap_50\": {},\n",
            "    \"motion_settled_256\": {},\n",
            "    \"motion_active_256\": {},\n",
            "    \"easing_1500\": {},\n",
            "    \"monet_extract_1080p_ms\": {:.3},\n",
            "    \"monet_to_theme\": {}\n",
            "  }},\n",
            "  \"gpu_render\": {{\n",
            "    \"material_dashboard\": {},\n",
            "    \"terminal_grid\": {},\n",
            "    \"heavy_text_cold_ms\": {:.3},\n",
            "    \"heavy_text_steady\": {},\n",
            "    \"rounded_layers_anim\": {},\n",
            "    \"wallpaper_upload_1080p_ms\": {:.3},\n",
            "    \"images_and_msdf\": {},\n",
            "    \"shapes_and_effects\": {}\n",
            "  }}\n",
            "}}\n"
        ),
        json_escape(&gl_version),
        json_escape(&gl_renderer),
        gpu_timers,
        OUT_W,
        OUT_H,
        iterations,
        renderer_new_ms,
        text_metrics_ms,
        stats_json(&ui_settled),
        stats_json(&ui_animating),
        ui_warmed_allocs,
        stats_json(&text_width_ascii),
        stats_json(&text_lines_wrap),
        stats_json(&motion_settled),
        stats_json(&motion_active),
        stats_json(&easing_batch),
        monet_extract_ms,
        stats_json(&monet_theme_us),
        gpu_scene_json(&gpu_material),
        gpu_scene_json(&gpu_terminal),
        gpu_text_cold_ms,
        gpu_scene_json(&gpu_text_steady),
        gpu_scene_json(&gpu_layers_anim),
        gpu_wallpaper_upload_ms,
        gpu_scene_json(&gpu_images_msdf),
        gpu_scene_json(&gpu_shapes),
    );

    if let Some(path) = json_out {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let mut f = fs::File::create(&path)?;
        f.write_all(json.as_bytes())?;
    } else {
        print!("{json}");
    }

    // Fail fast if pixel verification found excessive drift
    if verify_refs.is_some() {
        for (name, res) in [
            ("material_dashboard", &gpu_material),
            ("terminal_grid", &gpu_terminal),
            ("heavy_text_steady", &gpu_text_steady),
            ("rounded_layers_anim", &gpu_layers_anim),
            ("images_and_msdf", &gpu_images_msdf),
            ("shapes_and_effects", &gpu_shapes),
        ] {
            if let Some(max_d) = res.pixel_max_diff
                && max_d > 1
            {
                return Err(format!(
                    "Visual regression in {name}: max channel diff = {max_d} (differing pixels = {})",
                    res.pixel_diff_count.unwrap_or(0)
                )
                .into());
            }
        }
    }

    Ok(())
}
