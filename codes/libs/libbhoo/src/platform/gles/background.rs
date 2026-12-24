//! Optional full-screen GLSL ES 3.00 background shader with scaled offscreen caching.
use super::Result;
use glow::HasContext;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BackgroundMode {
    #[default]
    Normal,
    Bypass,
    Frozen,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BackgroundOptions {
    /// Physical resolution scale for rendering the background shader (`0.1..=1.0`).
    /// Values below `1.0` render into an aspect-preserving offscreen texture and upscale
    /// with bilinear filtering before drawing the full-resolution UI.
    pub scale: f32,
    /// Minimum interval in seconds between animated background shader updates (`0.0` = every frame).
    /// Between updates (and across all redraws in reduced motion), the cached texture is reused.
    pub update_interval: f64,
}

impl Default for BackgroundOptions {
    fn default() -> Self {
        Self {
            scale: 1.0,
            update_interval: 0.0,
        }
    }
}

pub(super) struct BackgroundTarget {
    pub(super) fbo: glow::Framebuffer,
    pub(super) texture: glow::Texture,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) last_time: Option<f64>,
    pub(super) valid: bool,
}

pub(super) struct Background {
    pub(super) program: glow::Program,
    pub(super) time: Option<glow::UniformLocation>,
    pub(super) resolution: Option<glow::UniformLocation>,
    pub(super) composite_program: glow::Program,
    pub(super) options: BackgroundOptions,
    pub(super) target: Option<BackgroundTarget>,
}

impl Background {
    pub(super) fn new(
        gl: &glow::Context,
        fragment: &str,
        options: BackgroundOptions,
    ) -> Result<Self> {
        const VERTEX: &str = "#version 300 es\nvoid main() {
            vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
            gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
        }";
        const COMPOSITE_VERTEX: &str = "#version 300 es\nout vec2 v_uv;
        void main() {
            vec2 p = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2));
            v_uv = p;
            gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
        }";
        const COMPOSITE_FRAGMENT: &str = "#version 300 es\nprecision highp float;
        uniform sampler2D bg_tex;
        in vec2 v_uv;
        out vec4 fragment_color;
        void main() {
            fragment_color = texture(bg_tex, v_uv);
        }";
        // SAFETY: The caller holds the current GLES context.
        unsafe {
            let link = |vert: &str, frag: &str, label: &str| -> Result<glow::Program> {
                let program = gl.create_program()?;
                let linked = (|| -> Result<()> {
                    for (kind, source) in [
                        (glow::VERTEX_SHADER, vert),
                        (glow::FRAGMENT_SHADER, frag),
                    ] {
                        let shader = gl.create_shader(kind)?;
                        gl.shader_source(shader, source);
                        gl.compile_shader(shader);
                        if !gl.get_shader_compile_status(shader) {
                            let log = gl.get_shader_info_log(shader);
                            gl.delete_shader(shader);
                            return Err(format!("{label}: {log}").into());
                        }
                        gl.attach_shader(program, shader);
                        gl.delete_shader(shader);
                    }
                    gl.link_program(program);
                    if !gl.get_program_link_status(program) {
                        return Err(
                            format!("{label}: {}", gl.get_program_info_log(program)).into(),
                        );
                    }
                    Ok(())
                })();
                if let Err(error) = linked {
                    gl.delete_program(program);
                    return Err(error);
                }
                Ok(program)
            };
            let program = link(VERTEX, fragment, "Background shader")?;
            let composite_program =
                match link(COMPOSITE_VERTEX, COMPOSITE_FRAGMENT, "Background composite") {
                    Ok(p) => p,
                    Err(err) => {
                        gl.delete_program(program);
                        return Err(err);
                    }
                };
            gl.use_program(Some(composite_program));
            gl.uniform_1_i32(gl.get_uniform_location(composite_program, "bg_tex").as_ref(), 0);
            gl.use_program(None);
            Ok(Self {
                program,
                time: gl.get_uniform_location(program, "u_time"),
                resolution: gl.get_uniform_location(program, "u_res"),
                composite_program,
                options: BackgroundOptions {
                    scale: if options.scale.is_finite() {
                        options.scale.clamp(0.1, 1.0)
                    } else {
                        1.0
                    },
                    update_interval: if options.update_interval.is_finite() {
                        options.update_interval.max(0.0)
                    } else {
                        0.0
                    },
                },
                target: None,
            })
        }
    }

    pub(super) unsafe fn destroy(&mut self, gl: &glow::Context) {
        unsafe {
            if let Some(target) = self.target.take() {
                gl.delete_framebuffer(target.fbo);
                gl.delete_texture(target.texture);
            }
            gl.delete_program(self.composite_program);
            gl.delete_program(self.program);
        }
    }
}

pub(super) fn ensure_background_target(
    gl: &glow::Context,
    format: (i32, u32),
    restore_tex0: glow::Texture,
    restore_fbo: Option<glow::Framebuffer>,
    slot: &mut Option<BackgroundTarget>,
    dims: [u32; 2],
) -> Result<()> {
    let (int_fmt, fmt) = format;
    let [width, height] = dims;
    if let Some(target) = slot.as_mut() {
        if target.width == width && target.height == height {
            return Ok(());
        }
        // SAFETY: caller holds current GLES context.
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(target.texture));
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                int_fmt,
                width as i32,
                height as i32,
                0,
                fmt,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            gl.bind_texture(glow::TEXTURE_2D, Some(restore_tex0));
        }
        target.width = width;
        target.height = height;
        target.valid = false;
        target.last_time = None;
        return Ok(());
    }
    // SAFETY: caller holds current GLES context.
    unsafe {
        let texture = gl.create_texture()?;
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MIN_FILTER,
            glow::LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_MAG_FILTER,
            glow::LINEAR as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_S,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(
            glow::TEXTURE_2D,
            glow::TEXTURE_WRAP_T,
            glow::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, 0);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            int_fmt,
            width as i32,
            height as i32,
            0,
            fmt,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        let fbo = gl.create_framebuffer()?;
        gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
        gl.framebuffer_texture_2d(
            glow::FRAMEBUFFER,
            glow::COLOR_ATTACHMENT0,
            glow::TEXTURE_2D,
            Some(texture),
            0,
        );
        let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
        gl.bind_framebuffer(glow::FRAMEBUFFER, restore_fbo);
        gl.bind_texture(glow::TEXTURE_2D, Some(restore_tex0));
        if status != glow::FRAMEBUFFER_COMPLETE {
            gl.delete_framebuffer(fbo);
            gl.delete_texture(texture);
            return Err(format!("Bhoo background FBO incomplete: {status:#x}").into());
        }
        *slot = Some(BackgroundTarget {
            fbo,
            texture,
            width,
            height,
            last_time: None,
            valid: false,
        });
    }
    Ok(())
}

pub(super) fn background_target_size(size: [u32; 2], scale: f32) -> (u32, u32) {
    let s = if scale.is_finite() {
        scale.clamp(0.1, 1.0)
    } else {
        1.0
    };
    (
        ((size[0] as f32 * s).round() as u32).clamp(1, size[0].max(1)),
        ((size[1] as f32 * s).round() as u32).clamp(1, size[1].max(1)),
    )
}
