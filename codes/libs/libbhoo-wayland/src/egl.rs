//! Direct EGL 1.5 + OpenGL ES 3.0 runtime over Wayland (`wayland-egl` + `libEGL`).
//!
//! Zero build-script overhead; works identically on `x86_64-linux` and `aarch64-linux`
//! (e.g. Poco F1 / Pixel 4a running Wisp).

use bhoo::{DrawCommand, GlesRenderer};
use std::{
    ffi::{CString, c_char, c_void},
    path::{Path, PathBuf},
    ptr,
};
use wayland_client::{Proxy, protocol::wl_surface::WlSurface};
use wayland_egl::WlEglSurface;

mod ffi {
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

/// Shared EGL display + OpenGL ES 3.0 context + `bhoo::GlesRenderer`.
pub struct EglContext {
    display: ffi::EGLDisplay,
    config: ffi::EGLConfig,
    context: ffi::EGLContext,
    renderer: GlesRenderer,
}

impl EglContext {
    /// Initialize EGL on a Wayland `wl_display` pointer and create a `bhoo::GlesRenderer`.
    ///
    /// # Safety
    /// `wl_display_ptr` must be a valid `wl_display*` that outlives the returned `EglContext`.
    pub unsafe fn new(wl_display_ptr: *mut c_void, font_path: &Path) -> Result<Self, String> {
        unsafe {
            let mut display = ffi::eglGetPlatformDisplay(
                ffi::EGL_PLATFORM_WAYLAND_KHR,
                wl_display_ptr,
                ptr::null(),
            );
            if display.is_null() {
                display = ffi::eglGetDisplay(wl_display_ptr);
            }
            if display.is_null() {
                return Err("eglGetPlatformDisplay/eglGetDisplay returned null".into());
            }
            let mut major = 0;
            let mut minor = 0;
            if ffi::eglInitialize(display, &mut major, &mut minor) == ffi::EGL_FALSE {
                return Err(format!("eglInitialize failed: 0x{:x}", ffi::eglGetError()));
            }
            if ffi::eglBindAPI(ffi::EGL_OPENGL_ES_API) == ffi::EGL_FALSE {
                let err = ffi::eglGetError();
                ffi::eglTerminate(display);
                return Err(format!("eglBindAPI(GLES) failed: 0x{err:x}"));
            }
            let cfg_attribs = [
                ffi::EGL_SURFACE_TYPE,
                ffi::EGL_WINDOW_BIT,
                ffi::EGL_RED_SIZE,
                8,
                ffi::EGL_GREEN_SIZE,
                8,
                ffi::EGL_BLUE_SIZE,
                8,
                ffi::EGL_ALPHA_SIZE,
                8,
                ffi::EGL_RENDERABLE_TYPE,
                ffi::EGL_OPENGL_ES3_BIT,
                ffi::EGL_NONE,
            ];
            let mut config: ffi::EGLConfig = ptr::null_mut();
            let mut num_configs = 0;
            if ffi::eglChooseConfig(
                display,
                cfg_attribs.as_ptr(),
                &mut config,
                1,
                &mut num_configs,
            ) == ffi::EGL_FALSE
                || num_configs == 0
            {
                let err = ffi::eglGetError();
                ffi::eglTerminate(display);
                return Err(format!("eglChooseConfig failed: 0x{err:x}"));
            }
            let ctx_attribs = [ffi::EGL_CONTEXT_CLIENT_VERSION, 3, ffi::EGL_NONE];
            let context =
                ffi::eglCreateContext(display, config, ptr::null_mut(), ctx_attribs.as_ptr());
            if context.is_null() {
                let err = ffi::eglGetError();
                ffi::eglTerminate(display);
                return Err(format!("eglCreateContext(GLES3) failed: 0x{err:x}"));
            }
            if ffi::eglMakeCurrent(display, ptr::null_mut(), ptr::null_mut(), context)
                == ffi::EGL_FALSE
            {
                let err = ffi::eglGetError();
                ffi::eglDestroyContext(display, context);
                ffi::eglTerminate(display);
                return Err(format!("eglMakeCurrent(surfaceless) failed: 0x{err:x}"));
            }
            let glow_ctx = bhoo::glow::Context::from_loader_function(|name| {
                let c_name = CString::new(name).expect("GL symbol contains NUL");
                ffi::eglGetProcAddress(c_name.as_ptr())
            });
            let renderer = match GlesRenderer::new(glow_ctx, font_path) {
                Ok(r) => r,
                Err(e) => {
                    ffi::eglMakeCurrent(display, ptr::null_mut(), ptr::null_mut(), ptr::null_mut());
                    ffi::eglDestroyContext(display, context);
                    ffi::eglTerminate(display);
                    return Err(format!("bhoo::GlesRenderer::new failed: {e}"));
                }
            };
            Ok(Self {
                display,
                config,
                context,
                renderer,
            })
        }
    }

    /// Create an EGL window surface bound to a `WlSurface`.
    pub fn create_surface(
        &self,
        wl_surface: &WlSurface,
        phys_width: u32,
        phys_height: u32,
    ) -> Result<EglWindowSurface, String> {
        let w = phys_width.max(1);
        let h = phys_height.max(1);
        let egl_window = WlEglSurface::new(wl_surface.id(), w as i32, h as i32)
            .map_err(|e| format!("WlEglSurface::new failed: {e}"))?;
        let egl_surface = unsafe {
            ffi::eglCreateWindowSurface(
                self.display,
                self.config,
                egl_window.ptr() as *mut c_void,
                ptr::null(),
            )
        };
        if egl_surface.is_null() {
            return Err(format!(
                "eglCreateWindowSurface failed: 0x{:x}",
                unsafe { ffi::eglGetError() }
            ));
        }
        Ok(EglWindowSurface {
            display: self.display,
            egl_window,
            egl_surface,
            phys_width: w,
            phys_height: h,
        })
    }

    /// Text metrics handle for `bhoo::Ui`.
    pub fn text_metrics(&self) -> bhoo::TextMetrics {
        self.renderer.text_metrics()
    }

    /// Direct access to the underlying `bhoo::GlesRenderer`.
    pub fn renderer_mut(&mut self) -> &mut GlesRenderer {
        &mut self.renderer
    }

    /// Render a list of `DrawCommand`s onto `surface` and present via `eglSwapBuffers`.
    pub fn render_and_swap(
        &mut self,
        surface: &mut EglWindowSurface,
        commands: &[DrawCommand],
        phys_width: u32,
        phys_height: u32,
        scale: f32,
        swap_interval: i32,
    ) -> Result<(), String> {
        let w = phys_width.max(1);
        let h = phys_height.max(1);
        surface.resize(w, h);
        unsafe {
            if ffi::eglMakeCurrent(
                self.display,
                surface.egl_surface,
                surface.egl_surface,
                self.context,
            ) == ffi::EGL_FALSE
            {
                return Err(format!(
                    "eglMakeCurrent failed: 0x{:x}",
                    ffi::eglGetError()
                ));
            }
            ffi::eglSwapInterval(self.display, swap_interval);
        }
        self.renderer
            .render(commands, [w, h], scale)
            .map_err(|e| format!("libbhoo render error: {e}"))?;
        unsafe {
            if ffi::eglSwapBuffers(self.display, surface.egl_surface) == ffi::EGL_FALSE {
                return Err(format!(
                    "eglSwapBuffers failed: 0x{:x}",
                    ffi::eglGetError()
                ));
            }
        }
        Ok(())
    }
}

impl Drop for EglContext {
    fn drop(&mut self) {
        unsafe {
            ffi::eglMakeCurrent(
                self.display,
                ptr::null_mut(),
                ptr::null_mut(),
                ptr::null_mut(),
            );
            ffi::eglDestroyContext(self.display, self.context);
            ffi::eglTerminate(self.display);
        }
    }
}

/// An EGL surface paired with its `WlEglSurface`.
pub struct EglWindowSurface {
    display: ffi::EGLDisplay,
    egl_window: WlEglSurface,
    egl_surface: ffi::EGLSurface,
    phys_width: u32,
    phys_height: u32,
}

impl EglWindowSurface {
    /// Resize the native Wayland EGL buffer if physical dimensions changed.
    pub fn resize(&mut self, phys_width: u32, phys_height: u32) {
        let w = phys_width.max(1);
        let h = phys_height.max(1);
        if self.phys_width != w || self.phys_height != h {
            self.egl_window.resize(w as i32, h as i32, 0, 0);
            self.phys_width = w;
            self.phys_height = h;
        }
    }

    pub fn physical_size(&self) -> [u32; 2] {
        [self.phys_width, self.phys_height]
    }
}

impl Drop for EglWindowSurface {
    fn drop(&mut self) {
        unsafe {
            if !self.egl_surface.is_null() {
                ffi::eglMakeCurrent(
                    self.display,
                    ptr::null_mut(),
                    ptr::null_mut(),
                    ptr::null_mut(),
                );
                ffi::eglDestroySurface(self.display, self.egl_surface);
                self.egl_surface = ptr::null_mut();
            }
        }
    }
}

/// Locate a primary TrueType/OpenType UI font for `bhoo::GlesRenderer`.
///
/// Resolution order:
/// 1. Explicit `override_path` (if provided and exists).
/// 2. `BHOO_FONT` environment variable.
/// 3. Directories in `BHOO_FONT_DIRS` (colon-separated) plus standard Linux/NixOS font paths.
pub fn resolve_ui_font(override_path: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(path) = override_path {
        if path.is_file() {
            return Ok(path.to_path_buf());
        }
        return Err(format!("Configured font path does not exist: {}", path.display()));
    }
    if let Ok(path) = std::env::var("BHOO_FONT") {
        let p = PathBuf::from(&path);
        if p.is_file() {
            return Ok(p);
        }
    }
    let mut dirs = Vec::new();
    if let Ok(extra) = std::env::var("BHOO_FONT_DIRS") {
        for part in extra.split(':').filter(|s| !s.is_empty()) {
            dirs.push(PathBuf::from(part));
        }
    }
    dirs.extend([
        PathBuf::from("/run/current-system/sw/share/fonts/truetype"),
        PathBuf::from("/run/current-system/sw/share/fonts"),
        PathBuf::from("/usr/share/fonts/truetype/roboto/unhinted/RobotoTTF"),
        PathBuf::from("/usr/share/fonts/truetype/dejavu"),
        PathBuf::from("/usr/share/fonts/truetype/liberation"),
        PathBuf::from("/usr/share/fonts/truetype/noto"),
        PathBuf::from("/usr/share/fonts/TTF"),
        PathBuf::from("/usr/share/fonts"),
    ]);
    for name in [
        "Roboto-Regular.ttf",
        "DejaVuSans.ttf",
        "LiberationSans-Regular.ttf",
        "NotoSans-Regular.ttf",
    ] {
        for dir in &dirs {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err("No UI TrueType font found (set BHOO_FONT or install Roboto/DejaVu)".into())
}
