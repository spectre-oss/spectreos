use super::{
    Result,
    shaders::{
        BLIT_FRAGMENT, BLIT_VERTEX, FLAT_FRAGMENT, FLAT_VERTEX, FRAGMENT, GLYPH_FRAGMENT,
        GLYPH_VERTEX, IMAGE_FRAGMENT, IMAGE_VERTEX, INST_FAST2D_FRAGMENT, INST_FAST2D_VERTEX,
        INST_GLYPH_FRAGMENT, INST_GLYPH_VERTEX, INST_UBER_FRAGMENT, MESH_FRAGMENT, MESH_VERTEX,
        ROUNDED_FRAGMENT, ROUNDED_IMAGE_FRAGMENT, ROUNDED_IMAGE_VERTEX, ROUNDED_VERTEX, VERTEX,
    },
};
use glow::HasContext;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Vertex {
    pub(super) position: [f32; 2],
    pub(super) local: [f32; 2],
    pub(super) uv: [f32; 2],
    pub(super) color: [u8; 4],
    pub(super) half_size: [f32; 2],
    pub(super) radius: f32,
    pub(super) mode: f32,
    pub(super) homogeneous_w: f32,
}

impl Vertex {
    pub(super) const ZERO: Self = Self {
        position: [0.0; 2],
        local: [0.0; 2],
        uv: [0.0; 2],
        color: [0; 4],
        half_size: [0.0; 2],
        radius: 0.0,
        mode: 0.0,
        homogeneous_w: 1.0,
    };
}

/// 64-byte (single cache-line) per-quad instance for identity-transform 2D primitives.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct QuadInstance {
    pub(super) pos_rect: [f32; 4],
    pub(super) shape_rect: [f32; 4],
    pub(super) uv: [f32; 4],
    pub(super) color: [u8; 4],
    pub(super) radius: f32,
    pub(super) mode: f32,
    pub(super) _pad: f32,
}

/// 16-byte compact vertex for tessellated `Shape`, `Loading`, and `Polyline` triangle meshes.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct MeshVertex {
    pub(super) position: [f32; 2],
    pub(super) color: [u8; 4],
    pub(super) homogeneous_w: f32,
}

const _: () = assert!(std::mem::size_of::<Vertex>() == 48);
const _: () = assert!(std::mem::size_of::<QuadInstance>() == 64);
const _: () = assert!(std::mem::size_of::<MeshVertex>() == 16);
pub(super) const STRIDE: i32 = std::mem::size_of::<Vertex>() as i32;
pub(super) const INST_STRIDE: i32 = std::mem::size_of::<QuadInstance>() as i32;
pub(super) const MESH_STRIDE: i32 = std::mem::size_of::<MeshVertex>() as i32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ActiveBuffer {
    None,
    Instanced,
    Mesh,
    Vertex,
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
    InstGlyph,
    InstFast2d,
    InstUber,
    Mesh,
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

pub(super) const MASK_FLAT_OPAQUE: u16 = 1 << 0;
pub(super) const MASK_FLAT_BLENDED: u16 = 1 << 1;
pub(super) const MASK_ROUNDED: u16 = 1 << 2;
pub(super) const MASK_GLYPH: u16 = 1 << 3;
pub(super) const MASK_IMAGE_OPAQUE: u16 = 1 << 4;
pub(super) const MASK_IMAGE: u16 = 1 << 5;
pub(super) const MASK_BLIT_OPAQUE: u16 = 1 << 6;
pub(super) const MASK_BLIT: u16 = 1 << 7;
pub(super) const MASK_ROUNDED_IMAGE: u16 = 1 << 8;
pub(super) const MASK_UBER: u16 = 1 << 9;

impl BatchKind {
    #[inline]
    pub(super) const fn bit(self) -> u16 {
        match self {
            Self::FlatOpaque => MASK_FLAT_OPAQUE,
            Self::FlatBlended => MASK_FLAT_BLENDED,
            Self::Rounded => MASK_ROUNDED,
            Self::Glyph => MASK_GLYPH,
            Self::ImageOpaque => MASK_IMAGE_OPAQUE,
            Self::Image => MASK_IMAGE,
            Self::BlitOpaque => MASK_BLIT_OPAQUE,
            Self::Blit => MASK_BLIT,
            Self::RoundedImage => MASK_ROUNDED_IMAGE,
            Self::Uber => MASK_UBER,
        }
    }
}

#[inline]
pub(super) fn resolve_vertex_program(mask: u16, has_clip_planes: bool) -> (ProgramKind, bool) {
    if has_clip_planes {
        return (ProgramKind::Uber, true);
    }
    match mask {
        MASK_FLAT_OPAQUE => (ProgramKind::Flat, false),
        MASK_FLAT_BLENDED | 0b11 => (ProgramKind::Flat, true),
        MASK_ROUNDED => (ProgramKind::Rounded, true),
        MASK_GLYPH => (ProgramKind::Glyph, true),
        MASK_IMAGE_OPAQUE => (ProgramKind::Image, false),
        MASK_IMAGE | 0b11_0000 => (ProgramKind::Image, true),
        MASK_BLIT_OPAQUE => (ProgramKind::Blit, false),
        MASK_BLIT | 0b1100_0000 => (ProgramKind::Blit, true),
        MASK_ROUNDED_IMAGE => (ProgramKind::RoundedImage, true),
        _ => (ProgramKind::Uber, true),
    }
}

#[inline]
pub(super) fn resolve_inst_program(mask: u16) -> (ProgramKind, bool) {
    match mask {
        MASK_GLYPH => (ProgramKind::InstGlyph, true),
        MASK_FLAT_OPAQUE | MASK_BLIT_OPAQUE | MASK_IMAGE_OPAQUE => (ProgramKind::InstFast2d, false),
        m if (m & MASK_UBER) == 0 => (ProgramKind::InstFast2d, true),
        _ => (ProgramKind::InstUber, true),
    }
}

pub(super) struct ShaderProgram {
    pub(super) program: glow::Program,
    pub(super) viewport: glow::UniformLocation,
}

pub(super) struct UberProgram {
    pub(super) program: glow::Program,
    pub(super) viewport: glow::UniformLocation,
    pub(super) inherited_clip_count: glow::UniformLocation,
    pub(super) inherited_clip_scale: glow::UniformLocation,
}

pub(super) struct InitialPrograms {
    pub(super) uber: Option<UberProgram>,
    pub(super) sw_progs: [Option<ShaderProgram>; 6],
    pub(super) inst_glyph: Option<ShaderProgram>,
    pub(super) inst_fast2d: Option<ShaderProgram>,
    pub(super) inst_uber: Option<ShaderProgram>,
    pub(super) mesh: Option<ShaderProgram>,
}

unsafe fn bind_static_samplers(
    gl: &glow::Context,
    prog: glow::Program,
    atlas_u: bool,
    img_u: bool,
    clip_u: bool,
) {
    unsafe {
        if !atlas_u && !img_u && !clip_u {
            return;
        }
        gl.use_program(Some(prog));
        if atlas_u {
            gl.uniform_1_i32(gl.get_uniform_location(prog, "atlas").as_ref(), 0);
        }
        if img_u {
            gl.uniform_1_i32(gl.get_uniform_location(prog, "image_atlas").as_ref(), 1);
        }
        if clip_u {
            gl.uniform_1_i32(
                gl.get_uniform_location(prog, "inherited_clip_planes").as_ref(),
                2,
            );
        }
    }
}

unsafe fn link_programs(
    gl: &glow::Context,
    specs: &[(&str, &str, &str)],
) -> Result<Vec<glow::Program>> {
    let mut pending: Vec<(glow::Program, glow::Shader, glow::Shader, &str)> =
        Vec::with_capacity(specs.len());

    let cleanup = |gl: &glow::Context,
                   pending: &[(glow::Program, glow::Shader, glow::Shader, &str)]| {
        unsafe {
            for &(prog, vs, fs, _) in pending {
                gl.delete_shader(vs);
                gl.delete_shader(fs);
                gl.delete_program(prog);
            }
        }
    };

    unsafe {
        for &(vert, frag, label) in specs {
            let program = match gl.create_program() {
                Ok(p) => p,
                Err(e) => {
                    cleanup(gl, &pending);
                    return Err(e.into());
                }
            };
            let vs = match gl.create_shader(glow::VERTEX_SHADER) {
                Ok(s) => s,
                Err(e) => {
                    gl.delete_program(program);
                    cleanup(gl, &pending);
                    return Err(e.into());
                }
            };
            let fs = match gl.create_shader(glow::FRAGMENT_SHADER) {
                Ok(s) => s,
                Err(e) => {
                    gl.delete_shader(vs);
                    gl.delete_program(program);
                    cleanup(gl, &pending);
                    return Err(e.into());
                }
            };
            gl.shader_source(vs, vert);
            gl.compile_shader(vs);
            gl.shader_source(fs, frag);
            gl.compile_shader(fs);
            gl.attach_shader(program, vs);
            gl.attach_shader(program, fs);
            gl.link_program(program);
            pending.push((program, vs, fs, label));
        }

        let mut linked = Vec::with_capacity(specs.len());
        for i in 0..pending.len() {
            let (prog, vs, fs, label) = pending[i];
            if !gl.get_program_link_status(prog) {
                let err = if !gl.get_shader_compile_status(vs) {
                    format!(
                        "GLES {label} vertex shader compilation: {}",
                        gl.get_shader_info_log(vs)
                    )
                } else if !gl.get_shader_compile_status(fs) {
                    format!(
                        "GLES {label} fragment shader compilation: {}",
                        gl.get_shader_info_log(fs)
                    )
                } else {
                    format!("GLES {label} program link: {}", gl.get_program_info_log(prog))
                };
                for &p in &linked {
                    gl.delete_program(p);
                }
                cleanup(gl, &pending[i..]);
                return Err(err.into());
            }
            gl.detach_shader(prog, vs);
            gl.detach_shader(prog, fs);
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            linked.push(prog);
        }
        Ok(linked)
    }
}

unsafe fn make_shader_program(
    gl: &glow::Context,
    prog: glow::Program,
    label: &str,
) -> Result<ShaderProgram> {
    unsafe {
        let viewport = gl
            .get_uniform_location(prog, "viewport")
            .ok_or_else(|| format!("Missing viewport uniform in {label} shader"))?;
        Ok(ShaderProgram {
            program: prog,
            viewport,
        })
    }
}

unsafe fn make_uber_program(gl: &glow::Context, prog: glow::Program) -> Result<UberProgram> {
    unsafe {
        let viewport = gl
            .get_uniform_location(prog, "viewport")
            .ok_or("Missing viewport uniform")?;
        let inherited_clip_count = gl
            .get_uniform_location(prog, "inherited_clip_count")
            .ok_or("Missing clip count uniform")?;
        let inherited_clip_scale = gl
            .get_uniform_location(prog, "inherited_clip_scale")
            .ok_or("Missing clip scale uniform")?;
        bind_static_samplers(gl, prog, true, true, true);
        Ok(UberProgram {
            program: prog,
            viewport,
            inherited_clip_count,
            inherited_clip_scale,
        })
    }
}

/// Compile the startup shader set in parallel. On hardware GPUs (`!is_software`), only the
/// 3 hot instanced programs (`inst_glyph`, `inst_fast2d`, `inst_uber`) are compiled upfront;
/// `mesh` and general-vertex `uber` are compiled lazily on first use. On software rasterizers
/// (`llvmpipe`), instanced shaders are unused and skipped; only the 8 software shaders compile.
pub(super) unsafe fn compile_initial_programs(
    gl: &glow::Context,
    is_software: bool,
) -> Result<InitialPrograms> {
    unsafe {
        if is_software {
            let specs = [
                (VERTEX, FRAGMENT, "uber"),
                (MESH_VERTEX, MESH_FRAGMENT, "mesh"),
                (FLAT_VERTEX, FLAT_FRAGMENT, "flat"),
                (ROUNDED_VERTEX, ROUNDED_FRAGMENT, "rounded"),
                (GLYPH_VERTEX, GLYPH_FRAGMENT, "glyph"),
                (IMAGE_VERTEX, IMAGE_FRAGMENT, "image"),
                (BLIT_VERTEX, BLIT_FRAGMENT, "blit"),
                (ROUNDED_IMAGE_VERTEX, ROUNDED_IMAGE_FRAGMENT, "rounded_image"),
            ];
            let linked = link_programs(gl, &specs)?;
            let uber = make_uber_program(gl, linked[0])?;
            let mesh = make_shader_program(gl, linked[1], "mesh")?;
            let flat = make_shader_program(gl, linked[2], "flat")?;
            let rounded = make_shader_program(gl, linked[3], "rounded")?;
            let glyph = make_shader_program(gl, linked[4], "glyph")?;
            let image = make_shader_program(gl, linked[5], "image")?;
            let blit = make_shader_program(gl, linked[6], "blit")?;
            let rounded_image = make_shader_program(gl, linked[7], "rounded_image")?;
            bind_static_samplers(gl, glyph.program, true, false, false);
            bind_static_samplers(gl, image.program, false, true, false);
            bind_static_samplers(gl, blit.program, false, true, false);
            bind_static_samplers(gl, rounded_image.program, false, true, false);
            Ok(InitialPrograms {
                uber: Some(uber),
                sw_progs: [
                    Some(flat),
                    Some(rounded),
                    Some(glyph),
                    Some(image),
                    Some(blit),
                    Some(rounded_image),
                ],
                inst_glyph: None,
                inst_fast2d: None,
                inst_uber: None,
                mesh: Some(mesh),
            })
        } else {
            let specs = [
                (INST_GLYPH_VERTEX, INST_GLYPH_FRAGMENT, "inst_glyph"),
                (INST_FAST2D_VERTEX, INST_FAST2D_FRAGMENT, "inst_fast2d"),
                (INST_FAST2D_VERTEX, INST_UBER_FRAGMENT, "inst_uber"),
            ];
            let linked = link_programs(gl, &specs)?;
            let inst_glyph = make_shader_program(gl, linked[0], "inst_glyph")?;
            let inst_fast2d = make_shader_program(gl, linked[1], "inst_fast2d")?;
            let inst_uber = make_shader_program(gl, linked[2], "inst_uber")?;
            bind_static_samplers(gl, inst_glyph.program, true, false, false);
            bind_static_samplers(gl, inst_fast2d.program, true, true, false);
            bind_static_samplers(gl, inst_uber.program, true, true, false);
            Ok(InitialPrograms {
                uber: None,
                sw_progs: [None, None, None, None, None, None],
                inst_glyph: Some(inst_glyph),
                inst_fast2d: Some(inst_fast2d),
                inst_uber: Some(inst_uber),
                mesh: None,
            })
        }
    }
}

pub(super) unsafe fn compile_uber_program(gl: &glow::Context) -> Result<UberProgram> {
    unsafe {
        let linked = link_programs(gl, &[(VERTEX, FRAGMENT, "uber")])?;
        make_uber_program(gl, linked[0])
    }
}

pub(super) unsafe fn compile_mesh_program(gl: &glow::Context) -> Result<ShaderProgram> {
    unsafe {
        let linked = link_programs(gl, &[(MESH_VERTEX, MESH_FRAGMENT, "mesh")])?;
        make_shader_program(gl, linked[0], "mesh")
    }
}

pub(super) unsafe fn configure_inst_attribs(gl: &glow::Context, byte_offset: i32) {
    unsafe {
        for (loc, comps, ty, norm, off) in [
            (0u32, 4i32, glow::FLOAT, false, 0i32),
            (1, 4, glow::FLOAT, false, 16),
            (2, 4, glow::FLOAT, false, 32),
            (3, 4, glow::UNSIGNED_BYTE, true, 48),
            (4, 1, glow::FLOAT, false, 52),
            (5, 1, glow::FLOAT, false, 56),
        ] {
            gl.enable_vertex_attrib_array(loc);
            gl.vertex_attrib_pointer_f32(loc, comps, ty, norm, INST_STRIDE, byte_offset + off);
            gl.vertex_attrib_divisor(loc, 1);
        }
    }
}

unsafe fn update_inst_attrib_offsets(gl: &glow::Context, byte_offset: i32) {
    unsafe {
        for (loc, comps, ty, norm, off) in [
            (0u32, 4i32, glow::FLOAT, false, 0i32),
            (1, 4, glow::FLOAT, false, 16),
            (2, 4, glow::FLOAT, false, 32),
            (3, 4, glow::UNSIGNED_BYTE, true, 48),
            (4, 1, glow::FLOAT, false, 52),
            (5, 1, glow::FLOAT, false, 56),
        ] {
            gl.vertex_attrib_pointer_f32(loc, comps, ty, norm, INST_STRIDE, byte_offset + off);
        }
    }
}

pub(super) unsafe fn configure_mesh_attribs(gl: &glow::Context, _byte_offset: i32) {
    unsafe {
        gl.enable_vertex_attrib_array(0);
        gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, MESH_STRIDE, 0);
        gl.enable_vertex_attrib_array(1);
        gl.vertex_attrib_pointer_f32(1, 4, glow::UNSIGNED_BYTE, true, MESH_STRIDE, 8);
        gl.enable_vertex_attrib_array(2);
        gl.vertex_attrib_pointer_f32(2, 1, glow::FLOAT, false, MESH_STRIDE, 12);
    }
}

/// Asynchronous `STREAM_DRAW` buffer with once-per-frame orphaning, lazy VAO/VBO creation,
/// and cached instanced-attribute offset tracking (avoids CPU-GPU sync stalls on `glthread`).
pub(super) struct StreamBuffer {
    min_bytes: usize,
    vao: Option<glow::VertexArray>,
    vbo: Option<glow::Buffer>,
    capacity: usize,
    cursor_bytes: usize,
    orphaned_this_frame: bool,
    last_attrib_offset: i32,
}

impl StreamBuffer {
    pub(super) fn new(min_bytes: usize) -> Self {
        Self {
            min_bytes,
            vao: None,
            vbo: None,
            capacity: 0,
            cursor_bytes: 0,
            orphaned_this_frame: false,
            last_attrib_offset: 0,
        }
    }

    pub(super) fn begin_frame(&mut self) {
        self.cursor_bytes = 0;
        self.orphaned_this_frame = false;
    }

    pub(super) unsafe fn upload_and_bind(
        &mut self,
        gl: &glow::Context,
        bytes: &[u8],
        vao_already_bound: bool,
        configure_vao: unsafe fn(&glow::Context, i32),
        update_inst_offset: bool,
    ) -> Result<i32> {
        unsafe {
            let mut freshly_created = false;
            let vao = match self.vao {
                Some(v) => v,
                None => {
                    let v = gl.create_vertex_array()?;
                    let b = gl.create_buffer()?;
                    gl.bind_vertex_array(Some(v));
                    gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
                    configure_vao(gl, 0);
                    self.vao = Some(v);
                    self.vbo = Some(b);
                    self.last_attrib_offset = 0;
                    freshly_created = true;
                    v
                }
            };
            if !freshly_created && !vao_already_bound {
                gl.bind_vertex_array(Some(vao));
            }
            gl.bind_buffer(glow::ARRAY_BUFFER, self.vbo);

            let needed = self.cursor_bytes + bytes.len();
            if needed > self.capacity {
                self.capacity = needed.next_power_of_two().max(self.min_bytes);
                self.cursor_bytes = 0;
                let cap_i32 =
                    i32::try_from(self.capacity).map_err(|_| "Bhoo stream buffer too large")?;
                gl.buffer_data_size(glow::ARRAY_BUFFER, cap_i32, glow::STREAM_DRAW);
                self.orphaned_this_frame = true;
            } else if !self.orphaned_this_frame {
                let cap_i32 =
                    i32::try_from(self.capacity).map_err(|_| "Bhoo stream buffer too large")?;
                gl.buffer_data_size(glow::ARRAY_BUFFER, cap_i32, glow::STREAM_DRAW);
                self.orphaned_this_frame = true;
            }

            let byte_offset = self.cursor_bytes;
            let offset_i32 =
                i32::try_from(byte_offset).map_err(|_| "Bhoo stream offset too large")?;
            gl.buffer_sub_data_u8_slice(glow::ARRAY_BUFFER, offset_i32, bytes);
            self.cursor_bytes += bytes.len();

            if update_inst_offset && self.last_attrib_offset != offset_i32 {
                update_inst_attrib_offsets(gl, offset_i32);
                self.last_attrib_offset = offset_i32;
            }
            Ok(offset_i32)
        }
    }

    pub(super) unsafe fn destroy(&mut self, gl: &glow::Context) {
        unsafe {
            if let Some(buf) = self.vbo.take() {
                gl.delete_buffer(buf);
            }
            if let Some(vao) = self.vao.take() {
                gl.delete_vertex_array(vao);
            }
            self.capacity = 0;
        }
    }
}
