//! Private GLES 3 renderer. All GL calls stay on the thread with the current context.
mod atlas;
mod background;
mod cache;
mod commands;
pub(crate) mod fonts;
mod geometry;
mod pipeline;
mod shaders;
mod timers;

pub(crate) use background::BackgroundMode;
pub use background::BackgroundOptions;
pub use timers::GpuFrameTiming;

use crate::{
    Color, DrawCommand, Rect,
    fast_hash::{FastHashMap, FastHashSet},
};
use atlas::{GLYPH_L1_EMPTY, GLYPH_L1_SIZE, Glyph, ShapeCache, premultiply_rgba};
use background::{Background, background_target_size, ensure_background_target};
use cache::{CachedLayer, LayerCacheKey};
use fonts::FontSet;
use geometry::PlanarTransform;
use glow::HasContext;
use pipeline::{
    ActiveBuffer, BatchKind, MASK_UBER, MeshVertex, ProgramKind, QuadInstance, STRIDE,
    ShaderProgram, StreamBuffer, UberProgram, Vertex, compile_initial_programs,
    compile_mesh_program, compile_uber_program, configure_inst_attribs, configure_mesh_attribs,
    resolve_inst_program, resolve_vertex_program,
};
use std::{error::Error, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const GLYPH_ATLAS: usize = 2048;
const IMAGE_ATLAS: usize = 2048;
const ITALIC_SHEAR: f32 = 0.212_556_56; // tan(12 deg) oblique fallback
const MAX_LAYER_DEPTH: usize = 16;
const MAX_STANDALONE_IMAGES: usize = 8;

pub(super) struct PendingAtlasRect {
    pub(super) x: usize,
    pub(super) y: usize,
    pub(super) w: usize,
    pub(super) h: usize,
    pub(super) data: Vec<u8>,
}

pub(super) struct StandaloneImage {
    pub(super) texture: glow::Texture,
    pub(super) width: u32,
    pub(super) height: u32,
    pub(super) opaque: bool,
    pub(super) filter_mode: u8,
    pub(super) has_mipmaps: bool,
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

pub struct Renderer {
    gl: glow::Context,
    uber_prog: Option<UberProgram>,
    flat_prog: Option<ShaderProgram>,
    rounded_prog: Option<ShaderProgram>,
    glyph_prog: Option<ShaderProgram>,
    image_prog: Option<ShaderProgram>,
    blit_prog: Option<ShaderProgram>,
    rounded_image_prog: Option<ShaderProgram>,
    inst_glyph_prog: Option<ShaderProgram>,
    inst_fast2d_prog: Option<ShaderProgram>,
    inst_uber_prog: Option<ShaderProgram>,
    mesh_prog: Option<ShaderProgram>,
    fbo_bgra: bool,
    is_software: bool,
    batch_mask: u16,
    batch_has_large_opaque: bool,
    active_buffer: ActiveBuffer,
    bound_vao: ActiveBuffer,
    tex1_external: bool,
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
    inst_buf: StreamBuffer,
    mesh_buf: StreamBuffer,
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
    seen_layers_prev: FastHashSet<LayerCacheKey>,
    seen_layers_curr: FastHashSet<LayerCacheKey>,
    rendering_to_cache: bool,
    cache_render_fbo: Option<glow::Framebuffer>,
    atlas_clear_fbo: Option<glow::Framebuffer>,
    target_fbo: Option<glow::Framebuffer>,
    texture: glow::Texture,
    image_texture: glow::Texture,
    inherited_clip_texture: glow::Texture,
    image_atlas_ready: bool,
    image_reset: bool,
    image_reset_this_frame: bool,
    image_dirty_rows: Option<(usize, usize)>,
    pending_images: Vec<PendingAtlasRect>,
    image_shelf: [usize; 3],
    images: FastHashMap<u32, ([f32; 4], bool)>,
    standalone_images: FastHashMap<u32, StandaloneImage>,
    frame_counter: u64,
    fonts: FontSet,
    glyphs: FastHashMap<u64, Glyph>,
    glyph_l1: Box<[(u64, Glyph); GLYPH_L1_SIZE]>,
    shape_cache: ShapeCache,
    shaper_buf: harfrust::Buffer,
    zeno_scratch: zeno::Scratch,
    zeno_pen_cmds: Vec<zeno::Command>,
    glyph_reset: bool,
    glyph_reset_this_frame: bool,
    glyph_dirty_rows: Option<(usize, usize)>,
    pending_glyphs: Vec<PendingAtlasRect>,
    shelf: [usize; 3],
    scale: f32,
    vertices: Vec<Vertex>,
    instances: Vec<QuadInstance>,
    mesh_verts: Vec<MeshVertex>,
    path_points: Vec<[f32; 2]>,
}

impl Renderer {
    pub fn new(gl: glow::Context, font_path: &Path) -> Result<Self> {
        let fonts = FontSet::load(font_path)?;
        // SAFETY: the caller keeps the GLES context current for creation, rendering, and Drop.
        unsafe {
            let gl_version = gl.get_parameter_string(glow::VERSION);
            let gl_renderer = gl.get_parameter_string(glow::RENDERER);
            let lower_renderer = gl_renderer.to_ascii_lowercase();
            let is_software = ["llvmpipe", "softpipe", "swrast", "software"]
                .iter()
                .any(|s| lower_renderer.contains(s));
            let initial = compile_initial_programs(&gl, is_software)?;
            let [
                flat_prog,
                rounded_prog,
                glyph_prog,
                image_prog,
                blit_prog,
                rounded_image_prog,
            ] = initial.sw_progs;
            let exts = gl.supported_extensions();

            // General 48-byte Vertex VAO (transformed / clip-plane geometry & background draw)
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            let ebo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ebo));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, STRIDE, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, STRIDE, 8);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 2, glow::FLOAT, false, STRIDE, 16);
            gl.enable_vertex_attrib_array(3);
            gl.vertex_attrib_pointer_f32(3, 4, glow::UNSIGNED_BYTE, true, STRIDE, 24);
            gl.enable_vertex_attrib_array(4);
            gl.vertex_attrib_pointer_f32(4, 2, glow::FLOAT, false, STRIDE, 28);
            gl.enable_vertex_attrib_array(5);
            gl.vertex_attrib_pointer_f32(5, 1, glow::FLOAT, false, STRIDE, 36);
            gl.enable_vertex_attrib_array(6);
            gl.vertex_attrib_pointer_f32(6, 1, glow::FLOAT, false, STRIDE, 40);
            gl.enable_vertex_attrib_array(7);
            gl.vertex_attrib_pointer_f32(7, 1, glow::FLOAT, false, STRIDE, 44);

            let texture = gl.create_texture()?;
            let image_texture = gl.create_texture()?;
            let inherited_clip_texture = gl.create_texture()?;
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
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::R8 as i32,
                GLYPH_ATLAS as i32,
                GLYPH_ATLAS as i32,
                0,
                glow::RED,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            let transparent_px = [0u8; 4];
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
                1,
                1,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&transparent_px)),
            );
            gl.generate_mipmap(glow::TEXTURE_2D);
            gl.active_texture(glow::TEXTURE2);
            gl.bind_texture(glow::TEXTURE_2D, Some(inherited_clip_texture));
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
            gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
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
                glow::RGBA32F as i32,
                256,
                1,
                0,
                glow::RGBA,
                glow::FLOAT,
                glow::PixelUnpackData::Slice(None),
            );

            let fbo_bgra = if exts.contains("GL_EXT_texture_format_BGRA8888") {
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

            gl.active_texture(glow::TEXTURE0);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.bind_vertex_array(None);
            gl.bind_buffer(glow::ARRAY_BUFFER, None);
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, None);
            gl.use_program(None);
            let gpu_timers = timers::GpuTimers::new(&gl);
            eprintln!("Bhoo: Wayland / {gl_version} / {gl_renderer}");
            Ok(Self {
                gl,
                uber_prog: initial.uber,
                flat_prog,
                rounded_prog,
                glyph_prog,
                image_prog,
                blit_prog,
                rounded_image_prog,
                inst_glyph_prog: initial.inst_glyph,
                inst_fast2d_prog: initial.inst_fast2d,
                inst_uber_prog: initial.inst_uber,
                mesh_prog: initial.mesh,
                fbo_bgra,
                is_software,
                batch_mask: 0,
                batch_has_large_opaque: false,
                active_buffer: ActiveBuffer::None,
                bound_vao: ActiveBuffer::None,
                tex1_external: false,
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
                inst_buf: StreamBuffer::new(128 * 1024),
                mesh_buf: StreamBuffer::new(128 * 1024),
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
                seen_layers_prev: FastHashSet::default(),
                seen_layers_curr: FastHashSet::default(),
                rendering_to_cache: false,
                cache_render_fbo: None,
                atlas_clear_fbo: None,
                target_fbo: None,
                texture,
                image_texture,
                inherited_clip_texture,
                image_atlas_ready: false,
                image_reset: false,
                image_reset_this_frame: false,
                image_dirty_rows: None,
                pending_images: Vec::new(),
                image_shelf: [16, 16, 0],
                images: FastHashMap::default(),
                standalone_images: FastHashMap::default(),
                frame_counter: 0,
                fonts,
                glyphs: FastHashMap::default(),
                glyph_l1: Box::new([(GLYPH_L1_EMPTY, Glyph::EMPTY); GLYPH_L1_SIZE]),
                shape_cache: ShapeCache::default(),
                shaper_buf: harfrust::Buffer::new(),
                zeno_scratch: zeno::Scratch::new(),
                zeno_pen_cmds: Vec::with_capacity(64),
                glyph_reset: true,
                glyph_reset_this_frame: false,
                glyph_dirty_rows: None,
                pending_glyphs: Vec::new(),
                shelf: [1, 1, 0],
                scale: 0.0,
                vertices: Vec::new(),
                instances: Vec::new(),
                mesh_verts: Vec::new(),
                path_points: Vec::new(),
            })
        }
    }

    #[inline]
    pub(super) fn has_pending_geometry(&self) -> bool {
        !self.instances.is_empty() || !self.mesh_verts.is_empty() || !self.vertices.is_empty()
    }

    #[inline]
    pub(super) fn can_use_instanced(&self) -> bool {
        !self.is_software && self.transform.is_identity() && self.inherited_clip_planes.is_empty()
    }

    #[inline]
    pub(super) fn can_use_mesh(&self) -> bool {
        self.inherited_clip_planes.is_empty()
    }

    #[inline]
    pub(super) fn active_local_clip(&self) -> Option<Rect> {
        if self.transform.is_identity() {
            Some(self.screen_clip)
        } else {
            self.local_clip
        }
    }

    #[inline]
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

    fn ensure_uber_program(&mut self) -> Result<()> {
        if self.uber_prog.is_none() {
            let prog = unsafe { compile_uber_program(&self.gl)? };
            self.uber_prog = Some(prog);
            self.bound_program = None;
        }
        Ok(())
    }

    fn ensure_mesh_program(&mut self) -> Result<()> {
        if self.mesh_prog.is_none() {
            let prog = unsafe { compile_mesh_program(&self.gl)? };
            self.mesh_prog = Some(prog);
        }
        Ok(())
    }

    fn viewport_uniform(&self, kind: ProgramKind) -> &glow::UniformLocation {
        match kind {
            ProgramKind::Flat => self
                .flat_prog
                .as_ref()
                .map_or_else(|| &self.uber_prog.as_ref().unwrap().viewport, |p| &p.viewport),
            ProgramKind::Rounded => self
                .rounded_prog
                .as_ref()
                .map_or_else(|| &self.uber_prog.as_ref().unwrap().viewport, |p| &p.viewport),
            ProgramKind::Glyph => self
                .glyph_prog
                .as_ref()
                .map_or_else(|| &self.uber_prog.as_ref().unwrap().viewport, |p| &p.viewport),
            ProgramKind::Image => self
                .image_prog
                .as_ref()
                .map_or_else(|| &self.uber_prog.as_ref().unwrap().viewport, |p| &p.viewport),
            ProgramKind::Blit => self
                .blit_prog
                .as_ref()
                .map_or_else(|| &self.uber_prog.as_ref().unwrap().viewport, |p| &p.viewport),
            ProgramKind::RoundedImage => self
                .rounded_image_prog
                .as_ref()
                .map_or_else(|| &self.uber_prog.as_ref().unwrap().viewport, |p| &p.viewport),
            ProgramKind::Uber => &self.uber_prog.as_ref().unwrap().viewport,
            ProgramKind::InstGlyph => &self.inst_glyph_prog.as_ref().unwrap().viewport,
            ProgramKind::InstFast2d => &self.inst_fast2d_prog.as_ref().unwrap().viewport,
            ProgramKind::InstUber => &self.inst_uber_prog.as_ref().unwrap().viewport,
            ProgramKind::Mesh => &self.mesh_prog.as_ref().unwrap().viewport,
        }
    }

    fn program_handle(&self, kind: ProgramKind) -> glow::Program {
        match kind {
            ProgramKind::Flat => self
                .flat_prog
                .as_ref()
                .map_or_else(|| self.uber_prog.as_ref().unwrap().program, |p| p.program),
            ProgramKind::Rounded => self
                .rounded_prog
                .as_ref()
                .map_or_else(|| self.uber_prog.as_ref().unwrap().program, |p| p.program),
            ProgramKind::Glyph => self
                .glyph_prog
                .as_ref()
                .map_or_else(|| self.uber_prog.as_ref().unwrap().program, |p| p.program),
            ProgramKind::Image => self
                .image_prog
                .as_ref()
                .map_or_else(|| self.uber_prog.as_ref().unwrap().program, |p| p.program),
            ProgramKind::Blit => self
                .blit_prog
                .as_ref()
                .map_or_else(|| self.uber_prog.as_ref().unwrap().program, |p| p.program),
            ProgramKind::RoundedImage => self
                .rounded_image_prog
                .as_ref()
                .map_or_else(|| self.uber_prog.as_ref().unwrap().program, |p| p.program),
            ProgramKind::Uber => self.uber_prog.as_ref().unwrap().program,
            ProgramKind::InstGlyph => self.inst_glyph_prog.as_ref().unwrap().program,
            ProgramKind::InstFast2d => self.inst_fast2d_prog.as_ref().unwrap().program,
            ProgramKind::InstUber => self.inst_uber_prog.as_ref().unwrap().program,
            ProgramKind::Mesh => self.mesh_prog.as_ref().unwrap().program,
        }
    }

    pub(super) fn fbo_tex_format(&self) -> (i32, u32) {
        if self.fbo_bgra {
            (glow::BGRA as i32, glow::BGRA)
        } else {
            (glow::RGBA8 as i32, glow::RGBA)
        }
    }

    #[inline]
    pub(super) fn split_rounded_min_area(&self, is_opaque: bool) -> f32 {
        if self.is_software {
            4_096.0
        } else if is_opaque {
            262_144.0
        } else {
            f32::INFINITY
        }
    }

    #[inline]
    fn set_direct_batch(&mut self, kind: BatchKind) {
        self.batch_mask = kind.bit();
        self.batch_has_large_opaque = false;
        self.active_buffer = if self.can_use_instanced() {
            ActiveBuffer::Instanced
        } else {
            ActiveBuffer::Vertex
        };
    }

    #[inline]
    fn select_mesh_batch(&mut self, size: [u32; 2], scale: f32) -> Result<()> {
        if !self.can_use_mesh() {
            return self.select_batch(BatchKind::Uber, size, scale);
        }
        if self.active_buffer != ActiveBuffer::None
            && self.active_buffer != ActiveBuffer::Mesh
            && self.has_pending_geometry()
        {
            let scissor = self.current_gpu_scissor();
            self.flush_vertices(scissor, size, scale)?;
        }
        self.active_buffer = ActiveBuffer::Mesh;
        Ok(())
    }

    #[inline]
    fn select_batch(
        &mut self,
        requested: BatchKind,
        size: [u32; 2],
        scale: f32,
    ) -> Result<()> {
        self.select_batch_hint(requested, false, size, scale)
    }

    #[inline]
    fn select_batch_hint(
        &mut self,
        requested: BatchKind,
        large_opaque: bool,
        size: [u32; 2],
        scale: f32,
    ) -> Result<()> {
        let want_buf = if self.can_use_instanced() {
            ActiveBuffer::Instanced
        } else {
            ActiveBuffer::Vertex
        };
        if self.active_buffer != ActiveBuffer::None
            && self.active_buffer != want_buf
            && self.has_pending_geometry()
        {
            let scissor = self.current_gpu_scissor();
            self.flush_vertices(scissor, size, scale)?;
        }
        let bit = if self.inherited_clip_planes.is_empty() {
            requested.bit()
        } else {
            MASK_UBER
        };
        if self.is_software {
            if self.batch_mask != bit {
                if self.has_pending_geometry() {
                    let scissor = self.current_gpu_scissor();
                    self.flush_vertices(scissor, size, scale)?;
                }
                self.batch_mask = bit;
            }
            self.active_buffer = want_buf;
            return Ok(());
        }
        if large_opaque {
            if self.has_pending_geometry() && self.batch_mask != bit {
                let scissor = self.current_gpu_scissor();
                self.flush_vertices(scissor, size, scale)?;
            }
            self.batch_mask |= bit;
            self.batch_has_large_opaque = true;
        } else {
            if self.batch_has_large_opaque
                && self.batch_mask != bit
                && self.has_pending_geometry()
            {
                let scissor = self.current_gpu_scissor();
                self.flush_vertices(scissor, size, scale)?;
            }
            self.batch_mask |= bit;
        }
        self.active_buffer = want_buf;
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
    ) -> Result<(glow::Texture, bool, u8, bool)> {
        if let Some(entry) = self.standalone_images.get_mut(&image.id)
            && entry.width == image.width
            && entry.height == image.height
        {
            entry.last_frame = self.frame_counter;
            return Ok((
                entry.texture,
                entry.opaque,
                entry.filter_mode,
                entry.has_mipmaps,
            ));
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
                unsafe {
                    self.gl.delete_texture(old.texture);
                }
            }
        }
        let byte_len = (image.width as usize) * (image.height as usize) * 4;
        let pixels = &image.pixels[..byte_len];
        let opaque = pixels.chunks_exact(4).all(|p| p[3] == 255);
        let owned_premul;
        let upload_slice: &[u8] = if opaque {
            pixels
        } else {
            owned_premul = premultiply_rgba(pixels).0;
            &owned_premul
        };
        let texture = unsafe {
            let texture = self.gl.create_texture()?;
            self.gl.active_texture(glow::TEXTURE1);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            self.gl.tex_parameter_i32(
                glow::TEXTURE_2D,
                glow::TEXTURE_MIN_FILTER,
                glow::LINEAR as i32,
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
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            self.gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA8 as i32,
                image.width as i32,
                image.height as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(upload_slice)),
            );
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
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
                filter_mode: 1,
                has_mipmaps: false,
                last_frame: self.frame_counter,
            },
        );
        Ok((texture, opaque, 1, false))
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

    pub fn prewarm_images(&mut self, images: &[crate::Image]) -> Result<()> {
        let mut packed_any = false;
        for img in images {
            if !img.is_atlas_eligible() {
                self.ensure_standalone_image(img)?;
                continue;
            }
            if self.pack_image(img).is_some() {
                packed_any = true;
            }
        }
        if packed_any || !self.pending_images.is_empty() {
            unsafe {
                self.flush_pending_images(None);
                self.gl.active_texture(glow::TEXTURE0);
            }
        }
        Ok(())
    }

    pub fn prewarm_layers(&mut self, size: [u32; 2], count: usize) -> Result<()> {
        for i in 0..count.min(MAX_LAYER_DEPTH) {
            self.ensure_layer_target(i, size)?;
        }
        Ok(())
    }

    unsafe fn zero_texture_strips(
        gl: &glow::Context,
        width: usize,
        height: usize,
        internal_format: i32,
        format: u32,
        bpp: usize,
    ) {
        const STRIP_ROWS: usize = 64;
        unsafe {
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                internal_format,
                width as i32,
                height as i32,
                0,
                format,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            let zeros = vec![0u8; width * STRIP_ROWS * bpp];
            let mut y = 0;
            while y < height {
                let rows = STRIP_ROWS.min(height - y);
                gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    y as i32,
                    width as i32,
                    rows as i32,
                    format,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&zeros[..width * rows * bpp])),
                );
                y += rows;
            }
        }
    }

    unsafe fn clear_atlas_fast(
        &mut self,
        texture: glow::Texture,
        width: usize,
        height: usize,
        internal_format: i32,
        format: u32,
        bpp: usize,
        restore_viewport: Option<[u32; 2]>,
    ) {
        unsafe {
            self.gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                internal_format,
                width as i32,
                height as i32,
                0,
                format,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(None),
            );
            let fbo = match self.atlas_clear_fbo {
                Some(f) => Some(f),
                None => {
                    if let Ok(f) = self.gl.create_framebuffer() {
                        self.atlas_clear_fbo = Some(f);
                        Some(f)
                    } else {
                        None
                    }
                }
            };
            if let Some(fbo) = fbo {
                let prev_fbo = self.active_fbo();
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                self.gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    Some(texture),
                    0,
                );
                let complete = self.gl.check_framebuffer_status(glow::FRAMEBUFFER)
                    == glow::FRAMEBUFFER_COMPLETE;
                if complete {
                    self.gl.disable(glow::SCISSOR_TEST);
                    self.gl.viewport(0, 0, width as i32, height as i32);
                    self.gl.clear_color(0.0, 0.0, 0.0, 0.0);
                    self.gl.clear(glow::COLOR_BUFFER_BIT);
                }
                self.gl.framebuffer_texture_2d(
                    glow::FRAMEBUFFER,
                    glow::COLOR_ATTACHMENT0,
                    glow::TEXTURE_2D,
                    None,
                    0,
                );
                self.gl.bind_framebuffer(glow::FRAMEBUFFER, prev_fbo);
                if let Some(vp) = restore_viewport {
                    self.gl.viewport(0, 0, vp[0] as i32, vp[1] as i32);
                }
                if complete {
                    return;
                }
            }
            Self::zero_texture_strips(&self.gl, width, height, internal_format, format, bpp);
        }
    }

    unsafe fn flush_pending_glyphs(&mut self, restore_viewport: Option<[u32; 2]>) {
        unsafe {
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            if self.glyph_reset {
                let tex = self.texture;
                self.clear_atlas_fast(
                    tex,
                    GLYPH_ATLAS,
                    GLYPH_ATLAS,
                    glow::R8 as i32,
                    glow::RED,
                    1,
                    restore_viewport,
                );
                self.glyph_reset = false;
            }
            for rect in self.pending_glyphs.drain(..) {
                self.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    rect.x as i32,
                    rect.y as i32,
                    rect.w as i32,
                    rect.h as i32,
                    glow::RED,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&rect.data)),
                );
            }
            self.pending_glyphs.shrink_to(32);
        }
    }

    unsafe fn flush_pending_images(&mut self, restore_viewport: Option<[u32; 2]>) {
        unsafe {
            self.gl.active_texture(glow::TEXTURE1);
            self.gl
                .bind_texture(glow::TEXTURE_2D, Some(self.image_texture));
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            if !self.image_atlas_ready || self.image_reset {
                let tex = self.image_texture;
                self.clear_atlas_fast(
                    tex,
                    IMAGE_ATLAS,
                    IMAGE_ATLAS,
                    glow::RGBA8 as i32,
                    glow::RGBA,
                    4,
                    restore_viewport,
                );
                self.image_atlas_ready = true;
                self.image_reset = false;
            }
            for rect in self.pending_images.drain(..) {
                self.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    rect.x as i32,
                    rect.y as i32,
                    rect.w as i32,
                    rect.h as i32,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&rect.data)),
                );
            }
            self.pending_images.shrink_to(16);
            self.gl.generate_mipmap(glow::TEXTURE_2D);
            self.gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            self.gl.active_texture(glow::TEXTURE0);
        }
    }

    unsafe fn apply_program_and_blend(&mut self, prog_kind: ProgramKind, want_blend: bool) {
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
        }
    }

    unsafe fn apply_scissor(&self, scissor: Option<Rect>, size: [u32; 2], scale: f32) {
        unsafe {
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
        }
    }

    pub(super) fn flush_vertices(
        &mut self,
        scissor: Option<Rect>,
        size: [u32; 2],
        scale: f32,
    ) -> Result<()> {
        if !self.instances.is_empty() {
            return self.flush_instances(scissor, size, scale);
        }
        if !self.mesh_verts.is_empty() {
            return self.flush_mesh(scissor, size, scale);
        }
        if !self.vertices.is_empty() {
            return self.flush_general_vertices(scissor, size, scale);
        }
        self.batch_mask = 0;
        self.batch_has_large_opaque = false;
        self.active_buffer = ActiveBuffer::None;
        Ok(())
    }

    fn flush_instances(
        &mut self,
        scissor: Option<Rect>,
        size: [u32; 2],
        scale: f32,
    ) -> Result<()> {
        let count = self.instances.len();
        let (prog_kind, want_blend) = resolve_inst_program(self.batch_mask);
        unsafe {
            if !self.pending_glyphs.is_empty() {
                self.flush_pending_glyphs(Some(size));
            }
            if !self.tex1_external
                && !self.pending_images.is_empty()
                && prog_kind != ProgramKind::InstGlyph
            {
                self.flush_pending_images(Some(size));
            }
            self.apply_program_and_blend(prog_kind, want_blend);
            self.apply_scissor(scissor, size, scale);

            let bytes = bytemuck::cast_slice::<QuadInstance, u8>(&self.instances);
            let vao_bound = self.bound_vao == ActiveBuffer::Instanced;
            let _byte_offset = self.inst_buf.upload_and_bind(
                &self.gl,
                bytes,
                vao_bound,
                configure_inst_attribs,
                true,
            )?;
            self.bound_vao = ActiveBuffer::Instanced;

            self.gl.draw_arrays_instanced(
                glow::TRIANGLE_STRIP,
                0,
                4,
                i32::try_from(count).map_err(|_| "Bhoo instance draw count too large")?,
            );
            self.stats.quads += count as u32;
            self.stats.flushes += 1;
            if scissor.is_some() {
                self.gl.disable(glow::SCISSOR_TEST);
            }
        }
        self.instances.clear();
        self.batch_mask = 0;
        self.batch_has_large_opaque = false;
        self.active_buffer = ActiveBuffer::None;
        Ok(())
    }

    fn flush_mesh(
        &mut self,
        scissor: Option<Rect>,
        size: [u32; 2],
        scale: f32,
    ) -> Result<()> {
        self.ensure_mesh_program()?;
        let count = self.mesh_verts.len();
        let vert_bytes = std::mem::size_of::<MeshVertex>() as i32;
        unsafe {
            self.apply_program_and_blend(ProgramKind::Mesh, true);
            self.apply_scissor(scissor, size, scale);

            let bytes = bytemuck::cast_slice::<MeshVertex, u8>(&self.mesh_verts);
            let vao_bound = self.bound_vao == ActiveBuffer::Mesh;
            let byte_offset = self.mesh_buf.upload_and_bind(
                &self.gl,
                bytes,
                vao_bound,
                configure_mesh_attribs,
                false,
            )?;
            self.bound_vao = ActiveBuffer::Mesh;

            self.gl.draw_arrays(
                glow::TRIANGLES,
                byte_offset / vert_bytes,
                i32::try_from(count).map_err(|_| "Bhoo mesh count too large")?,
            );
            self.stats.quads += (count / 3) as u32;
            self.stats.flushes += 1;
            if scissor.is_some() {
                self.gl.disable(glow::SCISSOR_TEST);
            }
        }
        self.mesh_verts.clear();
        self.batch_mask = 0;
        self.batch_has_large_opaque = false;
        self.active_buffer = ActiveBuffer::None;
        Ok(())
    }

    fn flush_general_vertices(
        &mut self,
        scissor: Option<Rect>,
        size: [u32; 2],
        scale: f32,
    ) -> Result<()> {
        let batch_quads = self.vertices.len() / 4;
        if batch_quads == 0 {
            self.vertices.clear();
            self.batch_mask = 0;
            self.batch_has_large_opaque = false;
            self.active_buffer = ActiveBuffer::None;
            return Ok(());
        }
        let quad_bytes = std::mem::size_of::<Vertex>() * 4;
        let (prog_kind, want_blend) = if self.is_software {
            resolve_vertex_program(self.batch_mask, !self.inherited_clip_planes.is_empty())
        } else {
            (ProgramKind::Uber, true)
        };
        if prog_kind == ProgramKind::Uber {
            self.ensure_uber_program()?;
        }
        unsafe {
            if !self.pending_glyphs.is_empty()
                && matches!(prog_kind, ProgramKind::Glyph | ProgramKind::Uber)
            {
                self.flush_pending_glyphs(Some(size));
            }
            if !self.tex1_external
                && !self.pending_images.is_empty()
                && matches!(
                    prog_kind,
                    ProgramKind::Image
                        | ProgramKind::Blit
                        | ProgramKind::RoundedImage
                        | ProgramKind::Uber
                )
            {
                self.flush_pending_images(Some(size));
            }
            self.apply_program_and_blend(prog_kind, want_blend);
            if prog_kind == ProgramKind::Uber {
                let uber = self.uber_prog.as_ref().unwrap();
                self.gl.uniform_1_i32(
                    Some(&uber.inherited_clip_count),
                    self.inherited_clip_planes.len() as i32,
                );
                self.gl.uniform_1_f32(Some(&uber.inherited_clip_scale), scale);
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
            self.apply_scissor(scissor, size, scale);

            if self.bound_vao != ActiveBuffer::Vertex {
                self.gl.bind_vertex_array(Some(self.vao));
                self.gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
                self.bound_vao = ActiveBuffer::Vertex;
            }

            let bytes = bytemuck::cast_slice::<Vertex, u8>(&self.vertices);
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
                self.indices.reserve(self.gpu_index_quads * 6);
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
        self.batch_mask = 0;
        self.batch_has_large_opaque = false;
        self.active_buffer = ActiveBuffer::None;
        Ok(())
    }

    pub(super) fn set_background(
        &mut self,
        fragment: &str,
        options: BackgroundOptions,
    ) -> Result<()> {
        let background = Background::new(&self.gl, fragment, options)?;
        if let Some(mut old) = self.background.replace(background) {
            unsafe {
                old.destroy(&self.gl);
            }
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
        self.glyph_reset_this_frame = false;
        self.image_reset_this_frame = false;
        self.glyph_dirty_rows = None;
        self.image_dirty_rows = None;
        if self.scale != scale {
            self.scale = scale;
            self.shape_cache.clear();
            self.reset_glyph_atlas();
        }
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
        self.instances.clear();
        self.mesh_verts.clear();
        self.clips.clear();
        self.transforms.clear();
        self.inherited_clip_planes.clear();
        self.active_layers.clear();
        self.vbo_quad_offset = 0;
        self.frame_vbo_orphaned = false;
        self.inst_buf.begin_frame();
        self.mesh_buf.begin_frame();
        self.batch_mask = 0;
        self.batch_has_large_opaque = false;
        self.active_buffer = ActiveBuffer::None;
        self.bound_vao = ActiveBuffer::None;
        self.tex1_external = false;
        self.stats = RenderStats::default();
        self.transform = PlanarTransform::IDENTITY;
        self.local_clip = None;
        self.screen_clip = Rect {
            x: 0.0,
            y: 0.0,
            width: logical_w,
            height: logical_h,
        };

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
                    ensure_background_target(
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
            self.bound_vao = ActiveBuffer::None;
            self.batch_mask = 0;
            self.batch_has_large_opaque = false;
            self.blend_enabled = true;
            self.sync_viewport(logical_w, logical_h);
            self.gl.active_texture(glow::TEXTURE0);
            self.gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            self.gl.active_texture(glow::TEXTURE1);
            self.gl
                .bind_texture(glow::TEXTURE_2D, Some(self.image_texture));
            self.gl.active_texture(glow::TEXTURE0);
        }

        let result = self.execute_commands(commands, size, scale, logical_w, logical_h);
        self.stats.glyph_rows = self
            .glyph_dirty_rows
            .map_or(0, |(y0, y1)| (y1 - y0) as u32);
        self.stats.image_rows = self
            .image_dirty_rows
            .map_or(0, |(y0, y1)| (y1 - y0) as u32);

        unsafe {
            self.gl.disable(glow::SCISSOR_TEST);
            self.gl.enable(glow::BLEND);
            self.blend_enabled = true;
            self.bound_program = None;
            self.bound_vao = ActiveBuffer::None;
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
        unsafe {
            self.gpu_timers.destroy(&self.gl);
            for target in &self.layer_pool {
                self.gl.delete_framebuffer(target.fbo);
                self.gl.delete_texture(target.texture);
            }
            if let Some(fbo) = self.atlas_clear_fbo.take() {
                self.gl.delete_framebuffer(fbo);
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
            self.inst_buf.destroy(&self.gl);
            self.mesh_buf.destroy(&self.gl);
            if let Some(mut background) = self.background.take() {
                background.destroy(&self.gl);
            }
            for prog in [
                self.flat_prog.as_ref(),
                self.rounded_prog.as_ref(),
                self.glyph_prog.as_ref(),
                self.image_prog.as_ref(),
                self.blit_prog.as_ref(),
                self.rounded_image_prog.as_ref(),
                self.inst_glyph_prog.as_ref(),
                self.inst_fast2d_prog.as_ref(),
                self.inst_uber_prog.as_ref(),
                self.mesh_prog.as_ref(),
            ]
            .into_iter()
            .flatten()
            {
                self.gl.delete_program(prog.program);
            }
            if let Some(uber) = &self.uber_prog {
                self.gl.delete_program(uber.program);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::atlas::{clip_glyph, mul_div_255};
    use super::fonts::text_glyph_params;
    use super::*;
    use crate::{FontFamily, TextStyle};

    #[test]
    fn fast_premultiply_matches_exact_division_for_all_inputs() {
        for c in 0..=255u8 {
            for a in 0..=255u8 {
                let exact = ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
                assert_eq!(mul_div_255(c, a), exact, "mismatch for c={c}, a={a}");
            }
        }
    }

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
        let o = m.apply([10.0, 20.0]);
        assert!((o[0] - 15.0).abs() < 1e-4 && (o[1] - 17.0).abs() < 1e-4);
        let p = m.apply([11.0, 20.0]);
        assert!((p[0] - 15.0).abs() < 1e-4 && (p[1] - 19.0).abs() < 1e-4);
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
