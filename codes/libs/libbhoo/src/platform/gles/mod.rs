//! Private GLES 3 renderer. All GL calls stay on the thread with the current context.
mod atlas;
mod cache;
mod commands;
pub(crate) mod fonts;
mod geometry;
mod shaders;
mod timers;

pub use timers::GpuFrameTiming;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BackgroundMode {
    #[default]
    Normal,
    Bypass,
    Frozen,
}

use crate::{Color, DrawCommand, Rect};
use atlas::{Glyph, GlyphKey, ShapeKey};
use cache::{CachedLayer, LayerCacheKey};
use fonts::{FontSet, ShapedLine};
use geometry::PlanarTransform;
use glow::HasContext;
use shaders::{
    BLIT_FRAGMENT, BLIT_VERTEX, FLAT_FRAGMENT, FLAT_VERTEX, FRAGMENT, GLYPH_FRAGMENT, GLYPH_VERTEX,
    IMAGE_FRAGMENT, IMAGE_VERTEX, ROUNDED_FRAGMENT, ROUNDED_IMAGE_FRAGMENT, ROUNDED_IMAGE_VERTEX,
    ROUNDED_VERTEX, VERTEX,
};
use std::{
    collections::{HashMap, HashSet},
    error::Error,
    path::Path,
    sync::Arc,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const GLYPH_ATLAS: usize = 2048;
const IMAGE_ATLAS: usize = 2048;
const VERTEX_FLOATS: usize = 15;
const STRIDE: i32 = (VERTEX_FLOATS * 4) as i32;
const ITALIC_SHEAR: f32 = 0.212_556_56; // tan(12 deg) oblique fallback
const MAX_LAYER_DEPTH: usize = 16;
const MAX_STANDALONE_IMAGES: usize = 8;

pub(super) struct StandaloneImage {
    pub(super) texture: glow::Texture,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) opaque: bool,
    pub(super) filter_mode: u8,
    pub(super) last_frame: u64,
}

struct LayerTarget {
    fbo: glow::Framebuffer,
    texture: glow::Texture,
    width: u32,
    height: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RenderStats {
    pub quads: u32,
    pub flushes: u32,
    pub layers: u32,
    pub glyph_rows: u32,
    pub image_rows: u32,
}

struct ActiveLayer {
    pool_index: usize,
    alpha: f32,
    composite_rect: Rect,
    drawn_bounds: Option<Rect>,
    rounded_bounds: Option<(Rect, f32)>,
    prev_screen_clip: Rect,
    prev_local_clip: Option<Rect>,
    skipped: bool,
    passthrough: bool,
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

struct BackgroundTarget {
    fbo: glow::Framebuffer,
    texture: glow::Texture,
    width: u32,
    height: u32,
    last_time: Option<f64>,
    valid: bool,
}

struct Background {
    program: glow::Program,
    time: Option<glow::UniformLocation>,
    resolution: Option<glow::UniformLocation>,
    composite_program: glow::Program,
    options: BackgroundOptions,
    target: Option<BackgroundTarget>,
}

impl Background {
    fn new(gl: &glow::Context, fragment: &str, options: BackgroundOptions) -> Result<Self> {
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
                            format!("{label}: {}", gl.get_program_info_log(program)).into()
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

    unsafe fn destroy(&mut self, gl: &glow::Context) {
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ProgramKind {
    Flat,
    Rounded,
    Glyph,
    Image,
    Blit,
    RoundedImage,
    Uber,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BatchKind {
    FlatOpaque,
    FlatBlended,
    Rounded,
    Glyph,
    ImageOpaque,
    Image,
    BlitOpaque,
    Blit,
    RoundedImage,
    Uber,
}

impl BatchKind {
    fn program(self) -> ProgramKind {
        match self {
            Self::FlatOpaque | Self::FlatBlended => ProgramKind::Flat,
            Self::Rounded => ProgramKind::Rounded,
            Self::Glyph => ProgramKind::Glyph,
            Self::ImageOpaque | Self::Image => ProgramKind::Image,
            Self::BlitOpaque | Self::Blit => ProgramKind::Blit,
            Self::RoundedImage => ProgramKind::RoundedImage,
            Self::Uber => ProgramKind::Uber,
        }
    }

    fn blend(self) -> bool {
        !matches!(self, Self::FlatOpaque | Self::ImageOpaque | Self::BlitOpaque)
    }
}

struct ShaderProgram {
    program: glow::Program,
    viewport: glow::UniformLocation,
}

unsafe fn compile_program(
    gl: &glow::Context,
    vert: &str,
    frag: &str,
    label: &str,
) -> Result<ShaderProgram> {
    unsafe {
        let program = gl.create_program()?;
        let mut shaders = Vec::new();
        for (kind, source) in [(glow::VERTEX_SHADER, vert), (glow::FRAGMENT_SHADER, frag)] {
            let shader = match gl.create_shader(kind) {
                Ok(shader) => shader,
                Err(e) => {
                    for shader in shaders {
                        gl.delete_shader(shader);
                    }
                    gl.delete_program(program);
                    return Err(e.into());
                }
            };
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                let log = gl.get_shader_info_log(shader);
                gl.delete_shader(shader);
                for shader in shaders {
                    gl.delete_shader(shader);
                }
                gl.delete_program(program);
                return Err(format!("GLES {label} shader compilation: {log}").into());
            }
            gl.attach_shader(program, shader);
            shaders.push(shader);
        }
        gl.link_program(program);
        for shader in shaders {
            gl.detach_shader(program, shader);
            gl.delete_shader(shader);
        }
        if !gl.get_program_link_status(program) {
            let log = gl.get_program_info_log(program);
            gl.delete_program(program);
            return Err(format!("GLES {label} program link: {log}").into());
        }
        let viewport = gl
            .get_uniform_location(program, "viewport")
            .ok_or_else(|| format!("Missing viewport uniform in {label} shader"))?;
        Ok(ShaderProgram { program, viewport })
    }
}

pub struct Renderer {
    gl: glow::Context,
    program: glow::Program,
    flat_prog: ShaderProgram,
    rounded_prog: ShaderProgram,
    glyph_prog: ShaderProgram,
    image_prog: ShaderProgram,
    blit_prog: ShaderProgram,
    rounded_image_prog: ShaderProgram,
    fbo_bgra: bool,
    batch_kind: BatchKind,
    bound_program: Option<ProgramKind>,
    blend_enabled: bool,
    current_viewport: [f32; 2],
    background: Option<Background>,
    background_mode: BackgroundMode,
    gpu_timers: timers::GpuTimers,
    gl_version: String,
    gl_renderer: String,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    ebo: glow::Buffer,
    gpu_vertex_bytes: usize,
    gpu_index_quads: usize,
    vbo_quad_offset: usize,
    frame_vbo_orphaned: bool,
    stats: RenderStats,
    indices: Vec<u32>,
    screen_clip: Rect,
    local_clip: Option<Rect>,
    clips: Vec<(Rect, Option<Rect>)>,
    transform: PlanarTransform,
    transforms: Vec<(PlanarTransform, Option<Rect>, bool, usize)>,
    inherited_clip_planes: Vec<[f32; 4]>,
    uploaded_clip_planes: Vec<[f32; 4]>,
    layer_pool: Vec<LayerTarget>,
    active_layers: Vec<ActiveLayer>,
    cached_layers: Vec<CachedLayer>,
    seen_layers_prev: HashSet<LayerCacheKey>,
    seen_layers_curr: HashSet<LayerCacheKey>,
    rendering_to_cache: bool,
    cache_render_fbo: Option<glow::Framebuffer>,
    target_fbo: Option<glow::Framebuffer>,
    texture: glow::Texture,
    image_texture: glow::Texture,
    inherited_clip_texture: glow::Texture,
    image_atlas: Vec<u8>,
    image_shelf: [usize; 3],
    images: HashMap<u32, ([f32; 4], bool)>,
    standalone_images: HashMap<u32, StandaloneImage>,
    frame_counter: u64,
    viewport: glow::UniformLocation,
    inherited_clip_count: glow::UniformLocation,
    inherited_clip_scale: glow::UniformLocation,
    fonts: FontSet,
    glyphs: HashMap<GlyphKey, Glyph>,
    shape_cache: HashMap<ShapeKey, Arc<ShapedLine>>,
    shaper_buf: harfrust::Buffer,
    zeno_scratch: zeno::Scratch,
    atlas: Vec<u8>,
    shelf: [usize; 3],
    scale: f32,
    vertices: Vec<f32>,
    path_points: Vec<[f32; 2]>,
}

impl Renderer {
    pub fn new(gl: glow::Context, font_path: &Path) -> Result<Self> {
        let fonts = FontSet::load(font_path)?;
        // SAFETY: the caller keeps the GLES context current for creation, rendering, and Drop.
        unsafe {
            let program = gl.create_program()?;
            let mut shaders = Vec::new();
            for (kind, source) in [
                (glow::VERTEX_SHADER, VERTEX),
                (glow::FRAGMENT_SHADER, FRAGMENT),
            ] {
                let shader = match gl.create_shader(kind) {
                    Ok(shader) => shader,
                    Err(e) => {
                        for shader in shaders {
                            gl.delete_shader(shader);
                        }
                        gl.delete_program(program);
                        return Err(e.into());
                    }
                };
                gl.shader_source(shader, source);
                gl.compile_shader(shader);
                if !gl.get_shader_compile_status(shader) {
                    let log = gl.get_shader_info_log(shader);
                    gl.delete_shader(shader);
                    for shader in shaders {
                        gl.delete_shader(shader);
                    }
                    gl.delete_program(program);
                    return Err(format!("GLES shader compilation: {log}").into());
                }
                gl.attach_shader(program, shader);
                shaders.push(shader);
            }
            gl.link_program(program);
            for shader in shaders {
                gl.detach_shader(program, shader);
                gl.delete_shader(shader);
            }
            if !gl.get_program_link_status(program) {
                let log = gl.get_program_info_log(program);
                gl.delete_program(program);
                return Err(format!("GLES program link: {log}").into());
            }
            let viewport = gl
                .get_uniform_location(program, "viewport")
                .ok_or("Missing viewport uniform")?;
            let inherited_clip_count = gl.get_uniform_location(program, "inherited_clip_count").ok_or("Missing clip count uniform")?;
            let inherited_clip_scale = gl.get_uniform_location(program, "inherited_clip_scale").ok_or("Missing clip scale uniform")?;
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            let ebo = gl.create_buffer()?;
            let texture = gl.create_texture()?;
            let image_texture = gl.create_texture()?;
            let inherited_clip_texture = gl.create_texture()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            let mut offset = 0;
            for (index, size) in [2, 2, 2, 4, 2, 1, 1, 1].into_iter().enumerate() {
                gl.enable_vertex_attrib_array(index as u32);
                gl.vertex_attrib_pointer_f32(
                    index as u32,
                    size,
                    glow::FLOAT,
                    false,
                    STRIDE,
                    offset,
                );
                offset += size * 4;
            }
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
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            let atlas = vec![0; GLYPH_ATLAS * GLYPH_ATLAS];
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::R8 as i32,
                GLYPH_ATLAS as i32,
                GLYPH_ATLAS as i32,
                0,
                glow::RED,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&atlas)),
            );
            let image_atlas = vec![0; IMAGE_ATLAS * IMAGE_ATLAS * 4];
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(image_texture));
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR_MIPMAP_NEAREST as i32,
            );
            gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAX_LEVEL, 4);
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
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                IMAGE_ATLAS as i32,
                IMAGE_ATLAS as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&image_atlas)),
            );
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(inherited_clip_texture));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
            // Four planes per level of the existing 64-level transform stack.
            gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA32F as i32, 256, 1, 0,
                glow::RGBA, glow::FLOAT, glow::PixelUnpackData::Slice(None));
            let flat_prog = compile_program(&gl, FLAT_VERTEX, FLAT_FRAGMENT, "flat")?;
            let rounded_prog = compile_program(&gl, ROUNDED_VERTEX, ROUNDED_FRAGMENT, "rounded")?;
            let glyph_prog = compile_program(&gl, GLYPH_VERTEX, GLYPH_FRAGMENT, "glyph")?;
            let image_prog = compile_program(&gl, IMAGE_VERTEX, IMAGE_FRAGMENT, "image")?;
            let blit_prog = compile_program(&gl, BLIT_VERTEX, BLIT_FRAGMENT, "blit")?;
            let rounded_image_prog = compile_program(
                &gl,
                ROUNDED_IMAGE_VERTEX,
                ROUNDED_IMAGE_FRAGMENT,
                "rounded_image",
            )?;
            gl.use_program(Some(glyph_prog.program));
            gl.uniform_1_i32(gl.get_uniform_location(glyph_prog.program, "atlas").as_ref(), 0);
            gl.use_program(Some(image_prog.program));
            gl.uniform_1_i32(
                gl.get_uniform_location(image_prog.program, "image_atlas").as_ref(),
                1,
            );
            gl.use_program(Some(blit_prog.program));
            gl.uniform_1_i32(
                gl.get_uniform_location(blit_prog.program, "image_atlas").as_ref(),
                1,
            );
            gl.use_program(Some(rounded_image_prog.program));
            gl.uniform_1_i32(
                gl.get_uniform_location(rounded_image_prog.program, "image_atlas")
                    .as_ref(),
                1,
            );
            // Probe whether BGRA offscreen FBO textures match the default framebuffer and are
            // complete (enables zero-conversion memcpy glBlitFramebuffer on BGRA Wayland surfaces).
            let fbo_bgra = if gl
                .supported_extensions()
                .contains("GL_EXT_texture_format_BGRA8888")
            {
                let mut ok = false;
                if let (Ok(t), Ok(f)) = (gl.create_texture(), gl.create_framebuffer()) {
                    gl.active_texture(glow::TEXTURE1);
                    gl.bind_texture(glow::TEXTURE_2D, Some(t));
                    gl.tex_image_2d(
                        glow::TEXTURE_2D,
                        0,
                        glow::BGRA as i32,
                        4,
                        4,
                        0,
                        glow::BGRA,
                        glow::UNSIGNED_BYTE,
                        glow::PixelUnpackData::Slice(None),
                    );
                    gl.generate_mipmap(glow::TEXTURE_2D);
                    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(f));
                    gl.framebuffer_texture_2d(
                        glow::FRAMEBUFFER,
                        glow::COLOR_ATTACHMENT0,
                        glow::TEXTURE_2D,
                        Some(t),
                        0,
                    );
                    let status = gl.check_framebuffer_status(glow::FRAMEBUFFER);
                    let err = gl.get_error();
                    gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                    gl.delete_framebuffer(f);
                    gl.bind_texture(glow::TEXTURE_2D, Some(image_texture));
                    gl.delete_texture(t);
                    ok = status == glow::FRAMEBUFFER_COMPLETE && err == glow::NO_ERROR;
                }
                while gl.get_error() != glow::NO_ERROR {}
                ok
            } else {
                false
            };
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "atlas").as_ref(), 0);
            gl.uniform_1_i32(gl.get_uniform_location(program, "image_atlas").as_ref(), 1);
            gl.uniform_1_i32(gl.get_uniform_location(program, "inherited_clip_planes").as_ref(), 2);
            gl.active_texture(glow::TEXTURE0);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
            gl.use_program(None);
            let gl_version = gl.get_parameter_string(glow::VERSION);
            let gl_renderer = gl.get_parameter_string(glow::RENDERER);
            let gpu_timers = timers::GpuTimers::new(&gl);
            eprintln!("Bhoo: Wayland / {gl_version} / {gl_renderer}");
            Ok(Self {
                gl,
                program,
                flat_prog,
                rounded_prog,
                glyph_prog,
                image_prog,
                blit_prog,
                rounded_image_prog,
                fbo_bgra,
                batch_kind: BatchKind::Uber,
                bound_program: None,
                blend_enabled: true,
                current_viewport: [0.0, 0.0],
                background: None,
                background_mode: BackgroundMode::Normal,
                gpu_timers,
                gl_version,
                gl_renderer,
                vao,
                vbo,
                ebo,
                gpu_vertex_bytes: 0,
                gpu_index_quads: 0,
                vbo_quad_offset: 0,
                frame_vbo_orphaned: false,
                stats: RenderStats::default(),
                indices: Vec::new(),
                screen_clip: Rect::default(),
                local_clip: None,
                clips: Vec::new(),
                transform: PlanarTransform::IDENTITY,
                transforms: Vec::new(),
                inherited_clip_planes: Vec::new(),
                uploaded_clip_planes: Vec::new(),
                layer_pool: Vec::new(),
                active_layers: Vec::new(),
                cached_layers: Vec::new(),
                seen_layers_prev: HashSet::new(),
                seen_layers_curr: HashSet::new(),
                rendering_to_cache: false,
                cache_render_fbo: None,
                target_fbo: None,
                texture,
                image_texture,
                inherited_clip_texture,
                image_atlas,
                image_shelf: [16, 16, 0],
                images: HashMap::new(),
                standalone_images: HashMap::new(),
                frame_counter: 0,
                viewport,
                inherited_clip_count,
                inherited_clip_scale,
                fonts,
                glyphs: HashMap::new(),
                shape_cache: HashMap::new(),
                shaper_buf: harfrust::Buffer::new(),
                zeno_scratch: zeno::Scratch::new(),
                atlas,
                shelf: [1, 1, 0],
                scale: 0.0,
                vertices: Vec::new(),
                path_points: Vec::new(),
            })
        }
    }

    fn active_local_clip(&self) -> Option<Rect> {
        if self.transform.is_identity() {
            Some(self.screen_clip)
        } else {
            self.local_clip
        }
    }

    pub(super) fn current_gpu_scissor(&self) -> Option<Rect> {
        if self.transform.is_identity() {
            None
        } else {
            Some(self.screen_clip)
        }
    }

    pub(super) fn active_fbo(&self) -> Option<glow::Framebuffer> {
        self.active_layers
            .iter()
            .rev()
            .find(|layer| !layer.skipped)
            .map(|layer| self.layer_pool[layer.pool_index].fbo)
            .or(self.cache_render_fbo)
            .or(self.target_fbo)
    }

    pub(super) fn is_y_flipped(&self) -> bool {
        self.target_fbo.is_some()
            && !self.rendering_to_cache
            && !self.active_layers.iter().any(|l| !l.skipped)
    }

    pub(super) fn sync_viewport(&mut self, logical_w: f32, logical_h: f32) {
        let signed_h = if self.is_y_flipped() {
            -logical_h
        } else {
            logical_h
        };
        self.current_viewport = [logical_w, signed_h];
        if let Some(kind) = self.bound_program {
            let loc = self.viewport_uniform(kind);
            unsafe {
                self.gl.uniform_2_f32(Some(loc), logical_w, signed_h);
            }
        }
    }

    fn viewport_uniform(&self, kind: ProgramKind) -> &glow::UniformLocation {
        match kind {
            ProgramKind::Flat => &self.flat_prog.viewport,
            ProgramKind::Rounded => &self.rounded_prog.viewport,
            ProgramKind::Glyph => &self.glyph_prog.viewport,
            ProgramKind::Image => &self.image_prog.viewport,
            ProgramKind::Blit => &self.blit_prog.viewport,
            ProgramKind::RoundedImage => &self.rounded_image_prog.viewport,
            ProgramKind::Uber => &self.viewport,
        }
    }

    fn program_handle(&self, kind: ProgramKind) -> glow::Program {
        match kind {
            ProgramKind::Flat => self.flat_prog.program,
            ProgramKind::Rounded => self.rounded_prog.program,
            ProgramKind::Glyph => self.glyph_prog.program,
            ProgramKind::Image => self.image_prog.program,
            ProgramKind::Blit => self.blit_prog.program,
            ProgramKind::RoundedImage => self.rounded_image_prog.program,
            ProgramKind::Uber => self.program,
        }
    }

    pub(super) fn fbo_tex_format(&self) -> (i32, u32) {
        if self.fbo_bgra {
            (glow::BGRA as i32, glow::BGRA)
        } else {
            (glow::RGBA8 as i32, glow::RGBA)
        }
    }

    pub(super) fn select_batch(
        &mut self,
        requested: BatchKind,
        size: [u32; 2],
        scale: f32,
    ) -> Result<()> {
        let kind = if self.inherited_clip_planes.is_empty() {
            requested
        } else {
            BatchKind::Uber
        };
        if self.batch_kind != kind {
            if !self.vertices.is_empty() {
                let scissor = self.current_gpu_scissor();
                self.flush_vertices(scissor, size, scale)?;
            }
            self.batch_kind = kind;
        }
        Ok(())
    }

    fn ensure_layer_target(&mut self, index: usize, size: [u32; 2]) -> Result<()> {
        let width = size[0].max(1);
        let height = size[1].max(1);
        let (int_fmt, fmt) = self.fbo_tex_format();
        // SAFETY: GLES context is current during render.
        unsafe {
            while self.layer_pool.len() <= index {
                let texture = self.gl.create_texture()?;
                self.gl.active_texture(glow::TEXTURE1);
                self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                self.gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MIN_FILTER,
                    glow::NEAREST as i32,
                );
                self.gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_MAG_FILTER,
                    glow::NEAREST as i32,
                );
                self.gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_WRAP_S,
                    glow::CLAMP_TO_EDGE as i32,
                );
                self.gl.tex_parameter_i32(
                    glow::TEXTURE_2D,
                    glow::TEXTURE_WRAP_T,
                    glow::CLAMP_TO_EDGE as i32,
                );
                self.gl.tex_image_2d(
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
                let fbo = self.gl.create_framebuffer()?;
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                self.gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(texture),
                    0,
                );
                let status = self.gl.check_framebuffer_status(glow::FRAMEBUFFER);
                self.gl
                    .bind_framebuffer(glow::FRAMEBUFFER, self.active_fbo());
                self.gl
                    .bind_texture(glow::TEXTURE_2D, Some(self.image_texture));
                self.gl.active_texture(glow::TEXTURE0);
                if status != glow::FRAMEBUFFER_COMPLETE {
                    self.gl.delete_framebuffer(fbo);
                    self.gl.delete_texture(texture);
                    return Err(format!("Bhoo offscreen FBO incomplete: {status:#x}").into());
                }
                self.layer_pool.push(LayerTarget {
                    fbo,
                    texture,
                    width,
                    height,
                });
            }
            let target = &mut self.layer_pool[index];
            if target.width != width || target.height != height {
                self.gl.active_texture(glow::TEXTURE1);
                self.gl.bind_texture(glow::TEXTURE_2D, Some(target.texture));
                self.gl.tex_image_2d(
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
                self.gl
                    .bind_texture(glow::TEXTURE_2D, Some(self.image_texture));
                self.gl.active_texture(glow::TEXTURE0);
                target.width = width;
                target.height = height;
            }
        }
        Ok(())
    }

    pub(super) fn note_drawn_rect(&mut self, rect: Rect) {
        if rect.width <= 0.0 || rect.height <= 0.0 {
            return;
        }
        if let Some(layer) = self.active_layers.last_mut()
            && !layer.skipped
        {
            layer.drawn_bounds = Some(match layer.drawn_bounds {
                Some(prev) => {
                    let x0 = prev.x.min(rect.x);
                    let y0 = prev.y.min(rect.y);
                    let x1 = (prev.x + prev.width).max(rect.x + rect.width);
                    let y1 = (prev.y + prev.height).max(rect.y + rect.height);
                    Rect {
                        x: x0,
                        y: y0,
                        width: (x1 - x0).max(0.0),
                        height: (y1 - y0).max(0.0),
                    }
                }
                None => rect,
            });
        }
    }

    pub(super) fn is_image_opaque(&self, image: &crate::Image) -> bool {
        if let Some(&(_, opaque)) = self.images.get(&image.id) {
            return opaque;
        }
        if let Some(entry) = self.standalone_images.get(&image.id) {
            return entry.opaque;
        }
        image.pixels.chunks_exact(4).all(|p| p[3] == 255)
    }

    pub(super) fn ensure_standalone_image(
        &mut self,
        image: &crate::Image,
    ) -> Result<(glow::Texture, bool, u8)> {
        if let Some(entry) = self.standalone_images.get_mut(&image.id)
            && entry.width == image.width
            && entry.height == image.height
        {
            entry.last_frame = self.frame_counter;
            return Ok((entry.texture, entry.opaque, entry.filter_mode));
        }
        while self.standalone_images.len() >= MAX_STANDALONE_IMAGES {
            let Some((&evict_id, _)) = self
                .standalone_images
                .iter()
                .min_by_key(|(_, entry)| entry.last_frame)
            else {
                break;
            };
            if let Some(old) = self.standalone_images.remove(&evict_id) {
                // SAFETY: GLES context is current during render/prewarm.
                unsafe {
                    self.gl.delete_texture(old.texture);
                }
            }
        }
        let w = image.width as usize;
        let h = image.height as usize;
        let mut opaque = true;
        let use_bgra = self.fbo_bgra;
        let (int_fmt, fmt) = self.fbo_tex_format();
        let mut premul = vec![0u8; w * h * 4];
        for (sp, dp) in image.pixels.chunks_exact(4).zip(premul.chunks_exact_mut(4)) {
            let a = sp[3] as u16;
            if a < 255 {
                opaque = false;
            }
            let r = ((sp[0] as u16 * a + 127) / 255) as u8;
            let g = ((sp[1] as u16 * a + 127) / 255) as u8;
            let b = ((sp[2] as u16 * a + 127) / 255) as u8;
            if use_bgra {
                dp[0] = b;
                dp[1] = g;
                dp[2] = r;
            } else {
                dp[0] = r;
                dp[1] = g;
                dp[2] = b;
            }
            dp[3] = sp[3];
        }
        // SAFETY: GLES context is current during render/prewarm; restore shared atlas on TEXTURE1.
        let texture = unsafe {
            let texture = self.gl.create_texture()?;
            self.gl.active_texture(glow::TEXTURE1);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            self.gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR_MIPMAP_NEAREST as i32,
            );
            self.gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MAG_FILTER,
                glow::LINEAR as i32,
            );
            self.gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_S,
                glow::CLAMP_TO_EDGE as i32,
            );
            self.gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_WRAP_T,
                glow::CLAMP_TO_EDGE as i32,
            );
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            self.gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                int_fmt,
                image.width as i32,
                image.height as i32,
                0,
                fmt,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&premul)),
            );
            self.gl.generate_mipmap(glow::TEXTURE_2D);
            self.gl
                .bind_texture(glow::TEXTURE_2D, Some(self.image_texture));
            self.gl.active_texture(glow::TEXTURE0);
            texture
        };
        self.standalone_images.insert(
            image.id,
            StandaloneImage {
                texture,
                width: image.width,
                height: image.height,
                opaque,
                filter_mode: 2,
                last_frame: self.frame_counter,
            },
        );
        Ok((texture, opaque, 2))
    }

    pub fn last_stats(&self) -> RenderStats {
        self.stats
    }

    pub fn frame_counter(&self) -> u64 {
        self.frame_counter
    }

    pub fn gl_version(&self) -> &str {
        &self.gl_version
    }

    pub fn gl_renderer(&self) -> &str {
        &self.gl_renderer
    }

    pub fn supports_gpu_timers(&self) -> bool {
        self.gpu_timers.supported()
    }

    pub fn set_gpu_timers(&mut self, enabled: bool) {
        self.gpu_timers.set_enabled(&self.gl, enabled);
    }

    pub fn drain_gpu_timings(&mut self) -> Vec<GpuFrameTiming> {
        self.gpu_timers.drain(&self.gl)
    }

    pub fn has_pending_gpu_timings(&self) -> bool {
        self.gpu_timers.has_pending()
    }

    pub(crate) fn set_background_mode(&mut self, mode: BackgroundMode) {
        self.background_mode = mode;
    }

    /// Pre-upload static images (e.g. launcher app icons or large wallpapers) into the GPU image
    /// atlas (or standalone texture cache for `> 1022px` images) and generate trilinear mipmaps once.
    pub fn prewarm_images(&mut self, images: &[crate::Image]) -> Result<()> {
        let mut cmds = Vec::with_capacity(images.len());
        for img in images {
            if !img.is_atlas_eligible() {
                self.ensure_standalone_image(img)?;
                continue;
            }
            cmds.push(DrawCommand::Image {
                bounds: Rect::default(),
                uv: [0.0, 0.0, 1.0, 1.0],
                radius: 0.0,
                color: Color(255, 255, 255, 255),
                image: img.clone(),
            });
        }
        if let Some((y0, y1)) = self.prepare_images(&cmds)? {
            let rows = y1 - y0;
            // SAFETY: caller keeps the GLES context current during prewarm.
            unsafe {
                self.gl.active_texture(glow::TEXTURE1);
                self.gl
                    .bind_texture(glow::TEXTURE_2D, Some(self.image_texture));
                self.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    y0 as i32,
                    IMAGE_ATLAS as i32,
                    rows as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(
                        &self.image_atlas[y0 * IMAGE_ATLAS * 4..y1 * IMAGE_ATLAS * 4],
                    )),
                );
                self.gl.generate_mipmap(glow::TEXTURE_2D);
                self.gl.active_texture(glow::TEXTURE0);
            }
        }
        Ok(())
    }

    /// Pre-allocate `count` offscreen layer FBOs at `size` during startup so the first
    /// translucent App Drawer / Shade / App Open transition never stalls allocating GPU memory.
    pub fn prewarm_layers(&mut self, size: [u32; 2], count: usize) -> Result<()> {
        for i in 0..count.min(MAX_LAYER_DEPTH) {
            self.ensure_layer_target(i, size)?;
        }
        Ok(())
    }

    pub(super) fn flush_vertices(&mut self, scissor: Option<Rect>, size: [u32; 2], scale: f32) -> Result<()> {
        if self.vertices.is_empty() {
            return Ok(());
        }
        let batch_quads = self.vertices.len() / (VERTEX_FLOATS * 4);
        if batch_quads == 0 {
            self.vertices.clear();
            return Ok(());
        }
        let quad_bytes = VERTEX_FLOATS * 4 * 4;
        let prog_kind = if self.inherited_clip_planes.is_empty() {
            self.batch_kind.program()
        } else {
            ProgramKind::Uber
        };
        let want_blend = if self.inherited_clip_planes.is_empty() {
            self.batch_kind.blend()
        } else {
            true
        };
        // SAFETY: all objects belong to the context kept current by the window runner.
        unsafe {
            if self.bound_program != Some(prog_kind) {
                let handle = self.program_handle(prog_kind);
                self.gl.use_program(Some(handle));
                self.bound_program = Some(prog_kind);
                let loc = self.viewport_uniform(prog_kind);
                self.gl.uniform_2_f32(
                    Some(loc),
                    self.current_viewport[0],
                    self.current_viewport[1],
                );
            }
            if self.blend_enabled != want_blend {
                if want_blend {
                    self.gl.enable(glow::BLEND);
                } else {
                    self.gl.disable(glow::BLEND);
                }
                self.blend_enabled = want_blend;
            }
            if prog_kind == ProgramKind::Uber {
                self.gl.uniform_1_i32(
                    Some(&self.inherited_clip_count),
                    self.inherited_clip_planes.len() as i32,
                );
                self.gl.uniform_1_f32(Some(&self.inherited_clip_scale), scale);
                if !self.inherited_clip_planes.is_empty() {
                    self.gl.active_texture(glow::TEXTURE2);
                    self.gl
                        .bind_texture(glow::TEXTURE_2D, Some(self.inherited_clip_texture));
                    if self.uploaded_clip_planes != self.inherited_clip_planes {
                        self.gl.tex_sub_image_2d(
                            glow::TEXTURE_2D,
                            0,
                            0,
                            0,
                            self.inherited_clip_planes.len() as i32,
                            1,
                            glow::RGBA,
                            glow::FLOAT,
                            glow::PixelUnpackData::Slice(Some(bytemuck::cast_slice(
                                &self.inherited_clip_planes,
                            ))),
                        );
                        self.uploaded_clip_planes
                            .clone_from(&self.inherited_clip_planes);
                    }
                    self.gl.active_texture(glow::TEXTURE0);
                }
            }
            if let Some(clip) = scissor {
                let pw = size[0] as f32;
                let ph = size[1] as f32;
                let x0 = (clip.x * scale).floor().clamp(0.0, pw) as i32;
                let x1 = ((clip.x + clip.width) * scale).ceil().clamp(0.0, pw) as i32;
                let y_top = (clip.y * scale).floor().clamp(0.0, ph) as i32;
                let y_bot = ((clip.y + clip.height) * scale).ceil().clamp(0.0, ph) as i32;
                let scissor_y = if self.is_y_flipped() {
                    y_top
                } else {
                    size[1] as i32 - y_bot
                };
                self.gl.enable(glow::SCISSOR_TEST);
                self.gl
                    .scissor(x0, scissor_y, (x1 - x0).max(0), (y_bot - y_top).max(0));
            } else {
                self.gl.disable(glow::SCISSOR_TEST);
            }

            let bytes = bytemuck::cast_slice::<f32, u8>(&self.vertices);
            let needed = (self.vbo_quad_offset + batch_quads) * quad_bytes;
            if needed > self.gpu_vertex_bytes {
                self.gpu_vertex_bytes = needed.next_power_of_two().max(256 * 1024);
                self.vbo_quad_offset = 0;
                self.gl.buffer_data_size(
                    glow::ARRAY_BUFFER,
                    i32::try_from(self.gpu_vertex_bytes)
                        .map_err(|_| "Bhoo vertex buffer too large")?,
                    glow::STREAM_DRAW,
                );
                self.frame_vbo_orphaned = true;
            } else if !self.frame_vbo_orphaned {
                // Orphan the previous frame's VBO once per frame so Freedreno/Adreno never stalls
                // waiting for in-flight draws, then stream every batch into non-overlapping slices.
                self.gl.buffer_data_size(
                    glow::ARRAY_BUFFER,
                    i32::try_from(self.gpu_vertex_bytes)
                        .map_err(|_| "Bhoo vertex buffer too large")?,
                    glow::STREAM_DRAW,
                );
                self.frame_vbo_orphaned = true;
            }
            let byte_offset = i32::try_from(self.vbo_quad_offset * quad_bytes)
                .map_err(|_| "Bhoo vertex offset too large")?;
            self.gl
                .buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, byte_offset, bytes);

            let total_quads = self.vbo_quad_offset + batch_quads;
            if total_quads > self.gpu_index_quads {
                self.gpu_index_quads = total_quads.next_power_of_two();
                self.indices.clear();
                for quad in 0..self.gpu_index_quads {
                    let base =
                        u32::try_from(quad * 4).map_err(|_| "Bhoo index buffer too large")?;
                    self.indices.extend_from_slice(&[
                        base,
                        base + 1,
                        base + 2,
                        base,
                        base + 2,
                        base + 3,
                    ]);
                }
                self.gl
                    .bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.ebo));
                self.gl.buffer_data_u8_slice(
                    glow::ELEMENT_ARRAY_BUFFER,
                    bytemuck::cast_slice(&self.indices),
                    glow::STATIC_DRAW,
                );
            }
            let ebo_byte_offset = i32::try_from(self.vbo_quad_offset * 6 * 4)
                .map_err(|_| "Bhoo index offset too large")?;
            self.gl.draw_elements(
                glow::TRIANGLES,
                i32::try_from(batch_quads * 6).map_err(|_| "Bhoo draw count too large")?,
                glow::UNSIGNED_INT,
                ebo_byte_offset,
            );
            self.vbo_quad_offset += batch_quads;
            self.stats.quads += batch_quads as u32;
            self.stats.flushes += 1;
            if scissor.is_some() {
                self.gl.disable(glow::SCISSOR_TEST);
            }
        }
        self.vertices.clear();
        Ok(())
    }

    pub(super) fn set_background(
        &mut self,
        fragment: &str,
        options: BackgroundOptions,
    ) -> Result<()> {
        let background = Background::new(&self.gl, fragment, options)?;
        if let Some(mut old) = self.background.replace(background) {
            // SAFETY: The renderer's context is current.
            unsafe {
                old.destroy(&self.gl);
            }
        }
        Ok(())
    }

    fn ensure_background_target(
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

    pub fn render(&mut self, commands: &[DrawCommand], size: [u32; 2], scale: f32) -> Result<()> {
        self.render_at(commands, size, scale, 0.0, false)
    }

    pub(super) fn render_at(
        &mut self,
        commands: &[DrawCommand],
        size: [u32; 2],
        scale: f32,
        time: f64,
        static_background: bool,
    ) -> Result<()> {
        self.frame_counter = self.frame_counter.wrapping_add(1);
        std::mem::swap(&mut self.seen_layers_prev, &mut self.seen_layers_curr);
        self.seen_layers_curr.clear();
        let image_dirty = self.prepare_images(commands)?;
        let glyph_dirty = self.prepare_glyphs(commands, scale)?;
        let logical_w = size[0] as f32 / scale;
        let logical_h = size[1] as f32 / scale;
        let clear = commands
            .iter()
            .rev()
            .find_map(|cmd| match cmd {
                DrawCommand::Clear(color) => Some(*color),
                _ => None,
            })
            .unwrap_or(Color(0, 0, 0, 255));

        self.vertices.clear();
        self.clips.clear();
        self.transforms.clear();
        self.inherited_clip_planes.clear();
        self.active_layers.clear();
        self.vbo_quad_offset = 0;
        self.frame_vbo_orphaned = false;
        self.stats = RenderStats {
            glyph_rows: glyph_dirty.map_or(0, |(y0, y1)| (y1 - y0) as u32),
            image_rows: image_dirty.map_or(0, |(y0, y1)| (y1 - y0) as u32),
            ..RenderStats::default()
        };
        self.transform = PlanarTransform::IDENTITY;
        self.local_clip = None;
        self.screen_clip = Rect {
            x: 0.0,
            y: 0.0,
            width: logical_w,
            height: logical_h,
        };

        // SAFETY: all objects belong to the context kept current by the window runner.
        let target_fbo = unsafe {
            let id = self.gl.get_parameter_i32(glow::DRAW_FRAMEBUFFER_BINDING);
            std::num::NonZeroU32::new(id as u32).map(glow::NativeFramebuffer)
        };
        self.target_fbo = target_fbo;
        self.gpu_timers.begin_frame(self.frame_counter);
        unsafe {
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, target_fbo);
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.enable(glow::BLEND);
            self.gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            self.gl.viewport(0, 0, size[0] as i32, size[1] as i32);
            if clear.3 > 0 || target_fbo.is_none() {
                self.gl.clear_color(
                    clear.0 as f32 / 255.0,
                    clear.1 as f32 / 255.0,
                    clear.2 as f32 / 255.0,
                    clear.3 as f32 / 255.0,
                );
                self.gl.clear(glow::COLOR_BUFFER_BIT);
            }
            let format = self.fbo_tex_format();
            let bg_mode = self.background_mode;
            if bg_mode != BackgroundMode::Bypass
                && let Some(bg) = self.background.as_mut()
            {
                let bg_time = if bg_mode == BackgroundMode::Frozen || static_background {
                    0.0
                } else {
                    time as f32
                };
                let use_offscreen = bg.options.scale < 0.999
                    || bg.options.update_interval > 0.0
                    || static_background;
                if use_offscreen {
                    let (tex_w, tex_h) = background_target_size(size, bg.options.scale);
                    Self::ensure_background_target(
                        &self.gl,
                        format,
                        self.texture,
                        target_fbo,
                        &mut bg.target,
                        [tex_w, tex_h],
                    )?;
                    let target = bg.target.as_mut().unwrap();
                    let should_render = !target.valid
                        || bg_mode == BackgroundMode::Frozen
                        || (!static_background
                            && (bg.options.update_interval <= 0.0
                                || target.last_time.is_none_or(|lt| {
                                    (time - lt).abs() >= bg.options.update_interval * 0.85
                                })));
                    self.gpu_timers.begin_bg(&self.gl);
                    self.gl.disable(glow::BLEND);
                    self.gl.bind_vertex_array(Some(self.vao));
                    if should_render {
                        self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(target.fbo));
                        self.gl
                            .viewport(0, 0, target.width as i32, target.height as i32);
                        self.gl.use_program(Some(bg.program));
                        self.gl.uniform_1_f32(bg.time.as_ref(), bg_time);
                        self.gl.uniform_2_f32(
                            bg.resolution.as_ref(),
                            target.width as f32,
                            target.height as f32,
                        );
                        self.gl.draw_arrays(glow::TRIANGLES, 0, 3);
                        target.last_time = Some(time);
                        target.valid = true;
                        self.gl.bind_framebuffer(glow::FRAMEBUFFER, target_fbo);
                        self.gl.viewport(0, 0, size[0] as i32, size[1] as i32);
                    }
                    self.gl.active_texture(glow::TEXTURE0);
                    self.gl.bind_texture(glow::TEXTURE_2D, Some(target.texture));
                    self.gl.use_program(Some(bg.composite_program));
                    self.gl.draw_arrays(glow::TRIANGLES, 0, 3);
                    self.gl.enable(glow::BLEND);
                    self.gpu_timers.end_bg(&self.gl);
                } else {
                    self.gpu_timers.begin_bg(&self.gl);
                    self.gl.disable(glow::BLEND);
                    self.gl.use_program(Some(bg.program));
                    self.gl.uniform_1_f32(bg.time.as_ref(), bg_time);
                    self.gl.uniform_2_f32(
                        bg.resolution.as_ref(),
                        size[0] as f32,
                        size[1] as f32,
                    );
                    self.gl.bind_vertex_array(Some(self.vao));
                    self.gl.draw_arrays(glow::TRIANGLES, 0, 3);
                    self.gl.enable(glow::BLEND);
                    self.gpu_timers.end_bg(&self.gl);
                }
            }
            self.gpu_timers.begin_fg(&self.gl);
            self.bound_program = None;
            self.batch_kind = BatchKind::Uber;
            self.blend_enabled = true;
            self.sync_viewport(logical_w, logical_h);
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            if let Some((y0, y1)) = glyph_dirty {
                let rows = y1 - y0;
                self.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    y0 as i32,
                    GLYPH_ATLAS as i32,
                    rows as i32,
                    glow::RED,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(
                        &self.atlas[y0 * GLYPH_ATLAS..y1 * GLYPH_ATLAS],
                    )),
                );
            }
            self.gl.active_texture(glow::TEXTURE1);
            self.gl
                .bind_texture(glow::TEXTURE_2D, Some(self.image_texture));
            if let Some((y0, y1)) = image_dirty {
                let rows = y1 - y0;
                self.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    y0 as i32,
                    IMAGE_ATLAS as i32,
                    rows as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(
                        &self.image_atlas[y0 * IMAGE_ATLAS * 4..y1 * IMAGE_ATLAS * 4],
                    )),
                );
                self.gl.generate_mipmap(glow::TEXTURE_2D);
            }
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_vertex_array(Some(self.vao));
            self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
        }

        let result = self.execute_commands(commands, size, scale, logical_w, logical_h);

        // SAFETY: always restore the caller's framebuffer and leave GL state clean.
        unsafe {
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.enable(glow::BLEND);
            self.blend_enabled = true;
            self.bound_program = None;
            self.gl.bind_framebuffer(glow::FRAMEBUFFER, target_fbo);
            self.gl.bind_vertex_array(None);
            self.gl.bind_buffer(glow::ARRAY_BUFFER, None);
            self.gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
            self.gl.use_program(None);
            self.gl.active_texture(glow::TEXTURE1);
            self.gl
                .bind_texture(glow::TEXTURE_2D, Some(self.image_texture));
            self.gl.active_texture(glow::TEXTURE0);
        }
        self.gpu_timers.end_fg(&self.gl);
        self.gpu_timers.finish_frame();

        result?;

        #[cfg(debug_assertions)]
        {
            // SAFETY: GL error check on current context (debug builds only to avoid GPU pipeline stalls).
            let error = unsafe { self.gl.get_error() };
            if error != glow::NO_ERROR {
                return Err(format!("GLES rendering error: {error:#x}").into());
            }
        }
        Ok(())
    }

    #[allow(dead_code)]
    pub(crate) fn capture(&self, path: &Path, size: [u32; 2]) -> Result<()> {
        use std::io::Write;
        let mut rgba = vec![0; size[0] as usize * size[1] as usize * 4];
        // SAFETY: reads the current default framebuffer before swapping; buffer is sized above.
        unsafe {
            self.gl.read_pixels(
                0,
                0,
                size[0] as i32,
                size[1] as i32,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelPackData::Slice(Some(&mut rgba)),
            );
        }
        let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
        write!(file, "P6\n{} {}\n255\n", size[0], size[1])?;
        for row in rgba.chunks_exact(size[0] as usize * 4).rev() {
            for pixel in row.as_chunks::<4>().0 {
                file.write_all(&pixel[..3])?;
            }
        }
        file.flush()?;
        Ok(())
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        // SAFETY: the runner drops the renderer before releasing its current EGL context.
        unsafe {
            self.gpu_timers.destroy(&self.gl);
            for target in &self.layer_pool {
                self.gl.delete_framebuffer(target.fbo);
                self.gl.delete_texture(target.texture);
            }
            for cached in &self.cached_layers {
                self.gl.delete_framebuffer(cached.fbo);
                self.gl.delete_texture(cached.texture);
            }
            for entry in self.standalone_images.values() {
                self.gl.delete_texture(entry.texture);
            }
            self.gl.delete_texture(self.texture);
            self.gl.delete_texture(self.image_texture);
            self.gl.delete_texture(self.inherited_clip_texture);
            self.gl.delete_buffer(self.vbo);
            self.gl.delete_buffer(self.ebo);
            self.gl.delete_vertex_array(self.vao);
            if let Some(mut background) = self.background.take() {
                background.destroy(&self.gl);
            }
            self.gl.delete_program(self.flat_prog.program);
            self.gl.delete_program(self.rounded_prog.program);
            self.gl.delete_program(self.glyph_prog.program);
            self.gl.delete_program(self.image_prog.program);
            self.gl.delete_program(self.blit_prog.program);
            self.gl.delete_program(self.rounded_image_prog.program);
            self.gl.delete_program(self.program);
        }
    }
}

fn background_target_size(size: [u32; 2], scale: f32) -> (u32, u32) {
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

#[cfg(test)]
mod tests {
    use super::atlas::clip_glyph;
    use super::fonts::text_glyph_params;
    use super::*;
    use crate::{FontFamily, TextStyle};

    #[test]
    fn clipping_adjusts_texture_coordinates() {
        let (rect, uv) = clip_glyph(
            Rect {
                x: 0.0,
                y: 0.0,
                width: 20.0,
                height: 10.0,
            },
            [0.0, 0.0, 1.0, 1.0],
            Rect {
                x: 10.0,
                y: 0.0,
                width: 10.0,
                height: 5.0,
            },
        )
        .unwrap();
        assert_eq!(rect.width, 10.0);
        assert_eq!(uv, [0.5, 0.0, 1.0, 0.5]);
    }

    #[test]
    fn affine2d_matches_canvas_order_and_composition() {
        let m = PlanarTransform::from_parts(
            [10.0, 20.0],
            [5.0, -3.0],
            [2.0, 3.0],
            std::f32::consts::FRAC_PI_2,
        );
        // Origin maps to origin + translate.
        let o = m.apply([10.0, 20.0]);
        assert!((o[0] - 15.0).abs() < 1e-4 && (o[1] - 17.0).abs() < 1e-4);
        // (11, 20) -> local (1,0) -> scale (2,0) -> rot +90deg (0,2) -> (15, 19).
        let p = m.apply([11.0, 20.0]);
        assert!((p[0] - 15.0).abs() < 1e-4 && (p[1] - 19.0).abs() < 1e-4);
        // Nesting: parent translate(10,0) * local scale(2,2) on (5,0) -> (20,0).
        let parent = PlanarTransform::from_parts([0.0, 0.0], [10.0, 0.0], [1.0, 1.0], 0.0);
        let local = PlanarTransform::from_parts([0.0, 0.0], [0.0, 0.0], [2.0, 2.0], 0.0);
        let composed = parent.then(local);
        let q = composed.apply([5.0, 0.0]);
        assert!((q[0] - 20.0).abs() < 1e-4 && q[1].abs() < 1e-4);
    }

    #[test]
    fn text_glyph_params_quantizes_and_clamps() {
        let (fam, wt, ital, px, factor) = text_glyph_params(
            TextStyle {
                size: 42.0,
                weight: 700,
                italic: true,
                family: FontFamily::Serif,
                ..TextStyle::default()
            },
            1.0,
        );
        assert_eq!((fam, wt, ital, px), (1, 3, true, 42));
        assert!((factor - 1.0).abs() < 1e-5);
        assert_eq!(
            text_glyph_params(
                TextStyle {
                    weight: 300,
                    ..TextStyle::default()
                },
                1.0
            )
            .1,
            0
        );
        assert_eq!(
            text_glyph_params(
                TextStyle {
                    weight: 400,
                    ..TextStyle::default()
                },
                1.0
            )
            .1,
            1
        );
        assert_eq!(
            text_glyph_params(
                TextStyle {
                    weight: 500,
                    ..TextStyle::default()
                },
                1.0
            )
            .1,
            2
        );

        let (_, _, _, clamped_hi, factor_hi) = text_glyph_params(
            TextStyle {
                size: 160.0,
                ..TextStyle::default()
            },
            2.0,
        );
        assert_eq!(clamped_hi, 256);
        assert!((factor_hi - 1.25).abs() < 1e-5);

        let (_, _, _, clamped_lo, _) = text_glyph_params(
            TextStyle {
                size: 4.0,
                ..TextStyle::default()
            },
            1.0,
        );
        assert_eq!(clamped_lo, 8);
    }

    #[test]
    fn background_target_size_preserves_aspect_and_clamps() {
        assert_eq!(background_target_size([1120, 690], 0.5), (560, 345));
        assert_eq!(background_target_size([2240, 1380], 0.5), (1120, 690));
        assert_eq!(background_target_size([2240, 1380], 0.7), (1568, 966));
        assert_eq!(background_target_size([1120, 690], 1.0), (1120, 690));
        assert_eq!(background_target_size([1120, 690], f32::NAN), (1120, 690));
        assert_eq!(background_target_size([4, 4], 0.1), (1, 1));
    }
}
