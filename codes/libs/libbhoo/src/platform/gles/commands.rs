use super::{
    ActiveBuffer, ActiveLayer, BatchKind, ITALIC_SHEAR, MAX_LAYER_DEPTH, QuadInstance, Renderer,
    Result, Vertex,
    atlas::{clip_glyph, pack_glyph_key},
    cache::{find_matching_pop_clip, find_matching_pop_layer},
    fonts::{quantize_subpixel_x, text_glyph_params},
    geometry::PlanarTransform,
};
use crate::{Color, DrawCommand, Rect};
use glow::HasContext;

/// Emit a screen-space layer composite sub-quad (`r_sub` clipped against `shape`).
#[allow(clippy::too_many_arguments)]
fn push_layer_sub_quad(
    active_buffer: ActiveBuffer,
    instances: &mut Vec<QuadInstance>,
    vertices: &mut Vec<Vertex>,
    r_sub: Rect,
    shape: Rect,
    radius: f32,
    alpha: f32,
    logical_w: f32,
    logical_h: f32,
) {
    if r_sub.width <= 0.0 || r_sub.height <= 0.0 {
        return;
    }
    let inv_w = 1.0 / logical_w;
    let inv_h = 1.0 / logical_h;
    let u0 = r_sub.x * inv_w;
    let u1 = (r_sub.x + r_sub.width) * inv_w;
    let v0 = 1.0 - r_sub.y * inv_h;
    let v1 = 1.0 - (r_sub.y + r_sub.height) * inv_h;
    let x0 = r_sub.x;
    let y0 = r_sub.y;
    let x1 = x0 + r_sub.width;
    let y1 = y0 + r_sub.height;
    let color = [255, 255, 255, (alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u8];
    if active_buffer == ActiveBuffer::Instanced {
        instances.push(QuadInstance {
            pos_rect: [x0, y0, x1, y1],
            shape_rect: [shape.x, shape.y, shape.x + shape.width, shape.y + shape.height],
            uv: [u0, v0, u1, v1],
            color,
            radius,
            mode: 0.1,
            _pad: 0.0,
        });
        return;
    }
    let hx = shape.width * 0.5;
    let hy = shape.height * 0.5;
    let cx = shape.x + hx;
    let cy = shape.y + hy;
    vertices.extend_from_slice(&[
        Vertex {
            position: [x0, y0],
            local: [x0 - cx, y0 - cy],
            uv: [u0, v0],
            color,
            half_size: [hx, hy],
            radius,
            mode: 0.1,
            homogeneous_w: 1.0,
        },
        Vertex {
            position: [x1, y0],
            local: [x1 - cx, y0 - cy],
            uv: [u1, v0],
            color,
            half_size: [hx, hy],
            radius,
            mode: 0.1,
            homogeneous_w: 1.0,
        },
        Vertex {
            position: [x1, y1],
            local: [x1 - cx, y1 - cy],
            uv: [u1, v1],
            color,
            half_size: [hx, hy],
            radius,
            mode: 0.1,
            homogeneous_w: 1.0,
        },
        Vertex {
            position: [x0, y1],
            local: [x0 - cx, y1 - cy],
            uv: [u0, v1],
            color,
            half_size: [hx, hy],
            radius,
            mode: 0.1,
            homogeneous_w: 1.0,
        },
    ]);
}

/// Partition an axis-aligned rounded-box `Outline` into 8 pairwise-disjoint outer border strips
/// (4 corners + 4 thin edges) whenever skipping the transparent interior saves significant fillrate.
fn split_hollow_outline(bounds: Rect, radius: f32, width: f32, scale: f32) -> Option<[Rect; 8]> {
    let r = radius.min(bounds.width * 0.5).min(bounds.height * 0.5).max(0.0);
    let aa = (2.0 / scale.max(0.5)).max(1.0);
    let w_cut = (width + aa).min(bounds.width * 0.5).min(bounds.height * 0.5);
    let r_cut = (r + aa).max(w_cut).min(bounds.width * 0.5).min(bounds.height * 0.5);
    let inner_w = (bounds.width - 2.0 * w_cut).max(0.0);
    let inner_h = (bounds.height - 2.0 * w_cut).max(0.0);
    if inner_w * inner_h < 2_048.0 {
        return None;
    }
    let x0 = bounds.x;
    let x1 = bounds.x + bounds.width;
    let y0 = bounds.y;
    let y1 = bounds.y + bounds.height;
    let mid_x = x0 + bounds.width * 0.5;
    let mid_y = y0 + bounds.height * 0.5;
    let snap_up = |v: f32| if scale > 0.0 { (v * scale).ceil() / scale } else { v };
    let snap_dn = |v: f32| if scale > 0.0 { (v * scale).floor() / scale } else { v };
    let mut xl = snap_up(x0 + r_cut).min(mid_x);
    let mut xr = snap_dn(x1 - r_cut).max(xl);
    let mut yt = snap_up(y0 + r_cut).min(mid_y);
    let mut yb = snap_dn(y1 - r_cut).max(yt);
    if xr < xl {
        let m = snap_up(mid_x).clamp(x0, x1);
        xl = m;
        xr = m;
    }
    if yb < yt {
        let m = snap_up(mid_y).clamp(y0, y1);
        yt = m;
        yb = m;
    }
    let wl = snap_up(x0 + w_cut).clamp(x0, xl);
    let wr = snap_dn(x1 - w_cut).clamp(xr, x1);
    let wt = snap_up(y0 + w_cut).clamp(y0, yt);
    let wb = snap_dn(y1 - w_cut).clamp(yb, y1);
    Some([
        // 4 corner boxes
        Rect { x: x0, y: y0, width: (xl - x0).max(0.0), height: (yt - y0).max(0.0) },
        Rect { x: xr, y: y0, width: (x1 - xr).max(0.0), height: (yt - y0).max(0.0) },
        Rect { x: x0, y: yb, width: (xl - x0).max(0.0), height: (y1 - yb).max(0.0) },
        Rect { x: xr, y: yb, width: (x1 - xr).max(0.0), height: (y1 - yb).max(0.0) },
        // 4 thin edge strips strictly between corners
        Rect { x: xl, y: y0, width: (xr - xl).max(0.0), height: (wt - y0).max(0.0) },
        Rect { x: xl, y: wb, width: (xr - xl).max(0.0), height: (y1 - wb).max(0.0) },
        Rect { x: x0, y: yt, width: (wl - x0).max(0.0), height: (yb - yt).max(0.0) },
        Rect { x: wr, y: yt, width: (x1 - wr).max(0.0), height: (yb - yt).max(0.0) },
    ])
}

/// Partition `shape` into disjoint flat interior regions (up to 3) and rounded corner regions
/// (up to 4) when `radius > 0` leaves a meaningful flat interior (`>= min_flat_area`). Returns
/// `None` if splitting would not save enough fillrate to justify extra quads/draw calls.
pub(super) fn split_rounded_regions(
    shape: Rect,
    radius: f32,
    scale: f32,
    min_flat_area: f32,
) -> Option<([Rect; 3], [Rect; 4])> {
    if !min_flat_area.is_finite() {
        return None;
    }
    let r = radius.min(shape.width * 0.5).min(shape.height * 0.5);
    if r <= 0.0 {
        return None;
    }
    let aa_pad = (2.0 / scale.max(0.5)).max(1.0);
    let cut = r + aa_pad;
    let mut x_left = (shape.x + cut).min(shape.x + shape.width * 0.5);
    let mut x_right = (shape.x + shape.width - cut).max(x_left);
    let mut y_top = (shape.y + cut).min(shape.y + shape.height * 0.5);
    let mut y_bot = (shape.y + shape.height - cut).max(y_top);
    if scale > 0.0 {
        x_left = (x_left * scale).ceil() / scale;
        x_right = (x_right * scale).floor() / scale;
        y_top = (y_top * scale).ceil() / scale;
        y_bot = (y_bot * scale).floor() / scale;
        if x_right < x_left {
            let mid = ((shape.x + shape.width * 0.5) * scale).round() / scale;
            x_left = mid;
            x_right = mid;
        }
        if y_bot < y_top {
            let mid = ((shape.y + shape.height * 0.5) * scale).round() / scale;
            y_top = mid;
            y_bot = mid;
        }
    }
    let mid_w = (x_right - x_left).max(0.0);
    let mid_h = (y_bot - y_top).max(0.0);
    // Require a meaningful interior area to justify emitting extra quads.
    let flat_area = mid_h * shape.width + mid_w * (shape.height - mid_h);
    if flat_area < min_flat_area {
        return None;
    }
    let x0 = shape.x;
    let x1 = shape.x + shape.width;
    let y0 = shape.y;
    let y1 = shape.y + shape.height;
    let flats = [
        // Middle full-width band
        Rect {
            x: x0,
            y: y_top,
            width: shape.width,
            height: mid_h,
        },
        // Top-center strip between corners
        Rect {
            x: x_left,
            y: y0,
            width: mid_w,
            height: (y_top - y0).max(0.0),
        },
        // Bottom-center strip between corners
        Rect {
            x: x_left,
            y: y_bot,
            width: mid_w,
            height: (y1 - y_bot).max(0.0),
        },
    ];
    let corners = [
        Rect {
            x: x0,
            y: y0,
            width: (x_left - x0).max(0.0),
            height: (y_top - y0).max(0.0),
        },
        Rect {
            x: x_right,
            y: y0,
            width: (x1 - x_right).max(0.0),
            height: (y_top - y0).max(0.0),
        },
        Rect {
            x: x0,
            y: y_bot,
            width: (x_left - x0).max(0.0),
            height: (y1 - y_bot).max(0.0),
        },
        Rect {
            x: x_right,
            y: y_bot,
            width: (x1 - x_right).max(0.0),
            height: (y1 - y_bot).max(0.0),
        },
    ];
    Some((flats, corners))
}

impl Renderer {
    fn child_clip(&mut self, local: PlanarTransform, size: [u32; 2], scale: f32) -> Result<Option<Rect>> {
        let Some(clip) = self.local_clip else { return Ok(None) };
        if let Some(mapped) = local.inverse_axis_aligned_rect(clip) { return Ok(Some(mapped)); }
        if let Some(planes) = self.transform.rect_clip_planes(clip) {
            self.flush_vertices(self.current_gpu_scissor(),size,scale)?;
            self.inherited_clip_planes.extend(planes.map(|[a,b,c]| [a,b,c,0.0]));
        }
        Ok(None)
    }

    pub(super) fn execute_commands(
        &mut self,
        commands: &[DrawCommand],
        size: [u32; 2],
        scale: f32,
        logical_w: f32,
        logical_h: f32,
    ) -> Result<()> {
        self.execute_commands_inner(commands, size, scale, logical_w, logical_h)?;
        if !self.transforms.is_empty() {
            return Err("Unbalanced Bhoo transform/scale stack".into());
        }
        if !self.clips.is_empty() {
            return Err("Unbalanced Bhoo clip stack".into());
        }
        if !self.active_layers.is_empty() {
            return Err("Unbalanced Bhoo layer stack".into());
        }
        let final_scissor = self.current_gpu_scissor();
        self.flush_vertices(final_scissor, size, scale)
    }

    pub(super) fn execute_commands_inner(
        &mut self,
        commands: &[DrawCommand],
        size: [u32; 2],
        scale: f32,
        logical_w: f32,
        logical_h: f32,
    ) -> Result<()> {
        let mut cmd_idx = 0usize;
        while cmd_idx < commands.len() {
            let cur = cmd_idx;
            cmd_idx += 1;
            let command = &commands[cur];
            match command {
                DrawCommand::Clear(_) => {}
                DrawCommand::PushScaleY { origin, scale: sy } => {
                    if self.transforms.len() >= 64 {
                        return Err("Bhoo scale stack is full".into());
                    }
                    let prev_scissor = self.current_gpu_scissor();
                    let local = PlanarTransform::scale_y(*origin, *sy);
                    let next_transform = self.transform.then(local);
                    let next_scissor = if next_transform.is_identity() {
                        None
                    } else {
                        Some(self.screen_clip)
                    };
                    if next_scissor != prev_scissor {
                        self.flush_vertices(prev_scissor, size, scale)?;
                    }
                    let clip_count = self.inherited_clip_planes.len();
                    let child_clip = self.child_clip(local,size,scale)?;
                    self.transforms
                        .push((self.transform, self.local_clip, true, clip_count));
                    self.transform = next_transform;
                    self.local_clip = child_clip;
                }
                DrawCommand::PopScaleY => {
                    let Some((prev_transform, prev_local_clip, is_scale_y, clip_count)) = self.transforms.pop()
                    else {
                        return Err("Unbalanced Bhoo scale stack".into());
                    };
                    if !is_scale_y {
                        return Err("Unbalanced Bhoo scale stack".into());
                    }
                    let prev_scissor = self.current_gpu_scissor();
                    let next_scissor = if prev_transform.is_identity() {
                        None
                    } else {
                        Some(self.screen_clip)
                    };
                    if next_scissor != prev_scissor || clip_count != self.inherited_clip_planes.len() {
                        self.flush_vertices(prev_scissor, size, scale)?;
                    }
                    self.inherited_clip_planes.truncate(clip_count);
                    self.transform = prev_transform;
                    self.local_clip = prev_local_clip;
                }
                DrawCommand::PushTransform {
                    origin,
                    translate,
                    scale: s,
                    rotation_rad,
                } => {
                    if self.transforms.len() >= 64 {
                        return Err("Bhoo transform stack is full".into());
                    }
                    let prev_scissor = self.current_gpu_scissor();
                    let local = PlanarTransform::from_parts(*origin, *translate, *s, *rotation_rad);
                    let next_transform = self.transform.then(local);
                    let next_scissor = if next_transform.is_identity() {
                        None
                    } else {
                        Some(self.screen_clip)
                    };
                    if next_scissor != prev_scissor {
                        self.flush_vertices(prev_scissor, size, scale)?;
                    }
                    let clip_count = self.inherited_clip_planes.len();
                    let child_clip = self.child_clip(local,size,scale)?;
                    self.transforms
                        .push((self.transform, self.local_clip, false, clip_count));
                    self.transform = next_transform;
                    self.local_clip = child_clip;
                }
                DrawCommand::PushProjective { matrix } => {
                    if self.transforms.len() >= 64 { return Err("Bhoo transform stack is full".into()); }
                    let prev_scissor = self.current_gpu_scissor();
                    let local = PlanarTransform::from_matrix(*matrix);
                    let next_transform = self.transform.then(local);
                    let next_scissor = if next_transform.is_identity() { None } else { Some(self.screen_clip) };
                    if next_scissor != prev_scissor { self.flush_vertices(prev_scissor, size, scale)?; }
                    let clip_count = self.inherited_clip_planes.len();
                    let child_clip = self.child_clip(local,size,scale)?;
                    self.transforms.push((self.transform, self.local_clip, false, clip_count));
                    self.transform = next_transform;
                    self.local_clip = child_clip;
                }
                DrawCommand::PopTransform => {
                    let Some((prev_transform, prev_local_clip, is_scale_y, clip_count)) = self.transforms.pop()
                    else {
                        return Err("Unbalanced Bhoo transform stack".into());
                    };
                    if is_scale_y {
                        return Err("Unbalanced Bhoo transform stack".into());
                    }
                    let prev_scissor = self.current_gpu_scissor();
                    let next_scissor = if prev_transform.is_identity() {
                        None
                    } else {
                        Some(self.screen_clip)
                    };
                    if next_scissor != prev_scissor || clip_count != self.inherited_clip_planes.len() {
                        self.flush_vertices(prev_scissor, size, scale)?;
                    }
                    self.inherited_clip_planes.truncate(clip_count);
                    self.transform = prev_transform;
                    self.local_clip = prev_local_clip;
                }
                DrawCommand::PushClip(bounds) => {
                    if !self.rendering_to_cache
                        && self.active_layers.is_empty()
                        && self.transform.is_identity()
                        && bounds.width >= logical_w * 0.5
                        && bounds.height >= logical_h * 0.5
                        && let Some(end_idx) = find_matching_pop_clip(commands, cur)
                    {
                        let inner = &commands[cur + 1..end_idx];
                        if inner.len() >= 2
                            && self.commands_start_opaque(inner, *bounds)
                            && self.try_render_cached_block(
                                inner, *bounds, 0.0, size, scale, logical_w, logical_h, true,
                            )?
                        {
                            cmd_idx = end_idx + 1;
                            continue;
                        }
                    }
                    let prev_scissor = self.current_gpu_scissor();
                    let next_screen_clip = self
                        .screen_clip
                        .intersect(self.transform.transform_rect_aabb(*bounds, self.screen_clip));
                    let next_scissor = if self.transform.is_identity() {
                        None
                    } else {
                        Some(next_screen_clip)
                    };
                    if next_scissor != prev_scissor {
                        self.flush_vertices(prev_scissor, size, scale)?;
                    }
                    self.clips.push((self.screen_clip, self.local_clip));
                    self.screen_clip = next_screen_clip;
                    if !self.transform.is_identity() {
                        self.local_clip =
                            Some(self.local_clip.map_or(*bounds, |c| c.intersect(*bounds)));
                    }
                }
                DrawCommand::PopClip => {
                    let Some((prev_screen_clip, prev_local_clip)) = self.clips.pop() else {
                        return Err("Unbalanced Bhoo clip stack".into());
                    };
                    let prev_scissor = self.current_gpu_scissor();
                    let next_scissor = if self.transform.is_identity() {
                        None
                    } else {
                        Some(prev_screen_clip)
                    };
                    if next_scissor != prev_scissor {
                        self.flush_vertices(prev_scissor, size, scale)?;
                    }
                    self.screen_clip = prev_screen_clip;
                    self.local_clip = prev_local_clip;
                }
                DrawCommand::PushLayer { .. } | DrawCommand::PushRoundedLayer { .. } => {
                    if let DrawCommand::PushLayer { bounds, alpha } = command
                        && *alpha >= 0.996
                        && !self.rendering_to_cache
                        && self.active_layers.is_empty()
                        && self.transform.is_identity()
                        && bounds.width >= logical_w * 0.5
                        && bounds.height >= logical_h * 0.5
                        && let Some(end_idx) = find_matching_pop_layer(commands, cur)
                    {
                        let inner = &commands[cur + 1..end_idx];
                        if inner.len() >= 2
                            && self.commands_start_opaque(inner, *bounds)
                            && self.try_render_cached_block(
                                inner, *bounds, 0.0, size, scale, logical_w, logical_h, true,
                            )?
                        {
                            cmd_idx = end_idx + 1;
                            continue;
                        }
                    }
                    if let DrawCommand::PushRoundedLayer { bounds, radius } = command
                        && *radius > 0.0
                        && !self.rendering_to_cache
                        && self.inherited_clip_planes.is_empty()
                        && self.transform.is_positive_axis_aligned()
                        && let Some(end_idx) = find_matching_pop_layer(commands, cur)
                    {
                        let screen_bounds =
                            self.transform.transform_rect_aabb(*bounds, self.screen_clip);
                        let composite_rect = screen_bounds.intersect(self.screen_clip);
                        if composite_rect.width <= 0.0 || composite_rect.height <= 0.0 {
                            cmd_idx = end_idx + 1;
                            continue;
                        }
                        let inner = &commands[cur + 1..end_idx];
                        if inner.len() >= 2
                            && self.try_render_cached_block(
                                inner, *bounds, *radius, size, scale, logical_w, logical_h, false,
                            )?
                        {
                            cmd_idx = end_idx + 1;
                            continue;
                        }
                    }
                    let (bounds, alpha, radius) = match command {
                        DrawCommand::PushLayer { bounds, alpha } => {
                            (bounds, alpha.clamp(0.0, 1.0), 0.0)
                        }
                        DrawCommand::PushRoundedLayer { bounds, radius } => (bounds, 1.0, *radius),
                        _ => unreachable!(),
                    };
                    let screen_bounds = self.transform.transform_rect_aabb(*bounds, self.screen_clip);
                    let composite_rect = screen_bounds.intersect(self.screen_clip);
                    let rounded_bounds = (radius > 0.0).then(|| {
                        let s = (screen_bounds.width / bounds.width.max(1.0))
                            .min(screen_bounds.height / bounds.height.max(1.0));
                        let r = (radius * s)
                            .min(screen_bounds.width.min(screen_bounds.height) * 0.5);
                        (screen_bounds, r)
                    });
                    // If `composite_rect` does not intersect any of the four rounded corner
                    // regions, the rounded mask is identically 1.0 everywhere inside the clip
                    // and no offscreen FBO is required.
                    let rounded_bounds = rounded_bounds.filter(|&(shape, r)| {
                        let pad = r + (2.0 / scale.max(0.5)).max(1.0);
                        let touches_x = composite_rect.x < shape.x + pad
                            || composite_rect.x + composite_rect.width > shape.x + shape.width - pad;
                        let touches_y = composite_rect.y < shape.y + pad
                            || composite_rect.y + composite_rect.height > shape.y + shape.height - pad;
                        touches_x && touches_y
                    });
                    if alpha <= 0.0 || composite_rect.width <= 0.0 || composite_rect.height <= 0.0 {
                        self.active_layers.push(ActiveLayer {
                            pool_index: 0,
                            alpha: 0.0,
                            composite_rect: Rect::default(),
                            drawn_bounds: None,
                            rounded_bounds: None,
                            prev_screen_clip: self.screen_clip,
                            prev_local_clip: self.local_clip,
                            skipped: true,
                            passthrough: false,
                        });
                        self.screen_clip = Rect::default();
                        self.local_clip = Some(Rect::default());
                        continue;
                    }
                    // Fast path: fully opaque layers need no offscreen FBO or GMEM resolve.
                    if alpha >= 0.996 && rounded_bounds.is_none() {
                        let prev_scissor = self.current_gpu_scissor();
                        let next_scissor = if self.transform.is_identity() {
                            None
                        } else {
                            Some(composite_rect)
                        };
                        if next_scissor != prev_scissor {
                            self.flush_vertices(prev_scissor, size, scale)?;
                        }
                        let prev_screen_clip = self.screen_clip;
                        let prev_local_clip = self.local_clip;
                        self.screen_clip = composite_rect;
                        if !self.transform.is_identity() {
                            self.local_clip =
                                Some(self.local_clip.map_or(*bounds, |c| c.intersect(*bounds)));
                        }
                        self.active_layers.push(ActiveLayer {
                            pool_index: 0,
                            alpha: 1.0,
                            composite_rect,
                            drawn_bounds: None,
                            rounded_bounds: None,
                            prev_screen_clip,
                            prev_local_clip,
                            skipped: true,
                            passthrough: true,
                        });
                        continue;
                    }
                    let depth = self.active_layers.iter().filter(|l| !l.skipped).count();
                    if depth >= MAX_LAYER_DEPTH {
                        return Err("Bhoo layer stack is full".into());
                    }
                    let prev_scissor = self.current_gpu_scissor();
                    self.flush_vertices(prev_scissor, size, scale)?;
                    self.ensure_layer_target(depth, size)?;
                    let fbo = self.layer_pool[depth].fbo;
                    self.stats.layers += 1;
                    // SAFETY: GLES context is current and `fbo` is complete.
                    // Invalidate dead tiles first so TBDR GPUs (Adreno/Mali) never load stale DRAM,
                    // and scissor-clear only `composite_rect` (padded by 2px for AA edges).
                    unsafe {
                        self.gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
                        self.gl
                            .invalidate_framebuffer(glow::FRAMEBUFFER, &[glow::COLOR_ATTACHMENT0]);
                        let pw = size[0] as f32;
                        let ph = size[1] as f32;
                        let x0 = ((composite_rect.x * scale).floor() - 2.0).clamp(0.0, pw) as i32;
                        let x1 = (((composite_rect.x + composite_rect.width) * scale).ceil() + 2.0)
                            .clamp(0.0, pw) as i32;
                        let y_top =
                            ((composite_rect.y * scale).floor() - 2.0).clamp(0.0, ph) as i32;
                        let y_bot = (((composite_rect.y + composite_rect.height) * scale).ceil()
                            + 2.0)
                            .clamp(0.0, ph) as i32;
                        self.gl.enable(glow::SCISSOR_TEST);
                        self.gl.scissor(
                            x0,
                            size[1] as i32 - y_bot,
                            (x1 - x0).max(0),
                            (y_bot - y_top).max(0),
                        );
                        self.gl.clear_color(0.0, 0.0, 0.0, 0.0);
                        self.gl.clear(glow::COLOR_BUFFER_BIT);
                        self.gl.disable(glow::SCISSOR_TEST);
                    }
                    let prev_screen_clip = self.screen_clip;
                    let prev_local_clip = self.local_clip;
                    self.screen_clip = composite_rect;
                    if !self.transform.is_identity() {
                        self.local_clip =
                            Some(self.local_clip.map_or(*bounds, |c| c.intersect(*bounds)));
                    }
                    self.active_layers.push(ActiveLayer {
                        pool_index: depth,
                        alpha,
                        composite_rect,
                        drawn_bounds: None,
                        rounded_bounds,
                        prev_screen_clip,
                        prev_local_clip,
                        skipped: false,
                        passthrough: false,
                    });
                    self.sync_viewport(logical_w, logical_h);
                }
                DrawCommand::GlassLens(lens) => {
                    let r = lens.corners[0]
                        .min(lens.bounds.width * 0.5)
                        .min(lens.bounds.height * 0.5)
                        .max(0.0);
                    let fill = if lens.textured {
                        lens.color.opacity((0.20 + 0.52 * lens.frost).clamp(0.15, 0.90))
                    } else {
                        lens.color.opacity(0.84)
                    };
                    // Expand into primitives so the active GLES clip and transform apply.
                    self.execute_commands_inner(
                        &[
                            DrawCommand::RoundedRect {
                                bounds: lens.bounds,
                                radius: r,
                                color: fill,
                            },
                            DrawCommand::Outline {
                                bounds: lens.bounds,
                                radius: r,
                                width: lens.border_width.max(1.0),
                                color: lens.border.opacity(0.45 * lens.strength.clamp(0.0, 1.0)),
                            },
                        ],
                        size,
                        scale,
                        logical_w,
                        logical_h,
                    )?;
                }
                DrawCommand::WaveSweep(wave) => {
                    if wave.from != 5 && wave.progress >= 0.0 {
                        let fade = (1.0 - wave.progress.clamp(0.0, 1.0)).powf(1.2);
                        if fade > 0.01 {
                            self.execute_commands_inner(
                                &[DrawCommand::Outline {
                                    bounds: wave.bounds,
                                    radius: 0.0,
                                    width: 12.0,
                                    color: wave.palette[1].opacity(0.45 * fade),
                                }],
                                size,
                                scale,
                                logical_w,
                                logical_h,
                            )?;
                        }
                    }
                }
                DrawCommand::PopLayer => {
                    let Some(layer) = self.active_layers.pop() else {
                        return Err("Unbalanced Bhoo layer stack".into());
                    };
                    if layer.skipped {
                        if layer.passthrough {
                            let prev_scissor = self.current_gpu_scissor();
                            let next_scissor = if self.transform.is_identity() {
                                None
                            } else {
                                Some(layer.prev_screen_clip)
                            };
                            if next_scissor != prev_scissor {
                                self.flush_vertices(prev_scissor, size, scale)?;
                            }
                        }
                        self.screen_clip = layer.prev_screen_clip;
                        self.local_clip = layer.prev_local_clip;
                        continue;
                    }
                    let prev_scissor = self.current_gpu_scissor();
                    self.flush_vertices(prev_scissor, size, scale)?;
                    let parent_fbo = self.active_fbo();
                    self.screen_clip = layer.prev_screen_clip;
                    self.local_clip = layer.prev_local_clip;
                    let mut r = layer.composite_rect;
                    if layer.rounded_bounds.is_none() {
                        let Some(drawn) = layer.drawn_bounds else {
                            // Nothing was rendered inside this unrounded offscreen layer.
                            unsafe {
                                self.gl.bind_framebuffer(glow::FRAMEBUFFER, parent_fbo);
                            }
                            self.sync_viewport(logical_w, logical_h);
                            continue;
                        };
                        let pad = (2.0 / scale.max(0.5)).max(1.0);
                        r = r.intersect(Rect {
                            x: drawn.x - pad,
                            y: drawn.y - pad,
                            width: drawn.width + 2.0 * pad,
                            height: drawn.height + 2.0 * pad,
                        });
                        if r.width <= 0.0 || r.height <= 0.0 {
                            unsafe {
                                self.gl.bind_framebuffer(glow::FRAMEBUFFER, parent_fbo);
                            }
                            self.sync_viewport(logical_w, logical_h);
                            continue;
                        }
                    }
                    if !self.active_layers.is_empty() {
                        self.note_drawn_rect(r);
                    }
                    let layer_texture = self.layer_pool[layer.pool_index].texture;
                    // SAFETY: bind parent FBO and composite layer texture with premultiplied alpha.
                    self.tex1_external = true;
                    unsafe {
                        self.gl.bind_framebuffer(glow::FRAMEBUFFER, parent_fbo);
                        self.gl.active_texture(glow::TEXTURE1);
                        self.gl.bind_texture(glow::TEXTURE_2D, Some(layer_texture));
                        self.gl.active_texture(glow::TEXTURE0);
                    }
                    self.sync_viewport(logical_w, logical_h);
                    let (shape, radius) = layer.rounded_bounds.unwrap_or((r, 0.0));
                    let layer_flat = if layer.alpha >= 0.996 {
                        BatchKind::Blit
                    } else {
                        BatchKind::Image
                    };
                    let min_split = self.split_rounded_min_area(false);
                    if radius > 0.0
                        && self.inherited_clip_planes.is_empty()
                        && let Some((flats, corners)) =
                            split_rounded_regions(shape, radius, scale, min_split)
                    {
                        self.set_direct_batch(layer_flat);
                        for f_rect in flats {
                            let sub = r.intersect(f_rect);
                            push_layer_sub_quad(
                                self.active_buffer,
                                &mut self.instances,
                                &mut self.vertices,
                                sub,
                                shape,
                                0.0,
                                layer.alpha,
                                logical_w,
                                logical_h,
                            );
                        }
                        self.flush_vertices(None, size, scale)?;
                        self.set_direct_batch(BatchKind::RoundedImage);
                        for c_rect in corners {
                            let sub = r.intersect(c_rect);
                            push_layer_sub_quad(
                                self.active_buffer,
                                &mut self.instances,
                                &mut self.vertices,
                                sub,
                                shape,
                                radius,
                                layer.alpha,
                                logical_w,
                                logical_h,
                            );
                        }
                        self.flush_vertices(None, size, scale)?;
                    } else {
                        self.set_direct_batch(if radius > 0.0 {
                            BatchKind::RoundedImage
                        } else {
                            layer_flat
                        });
                        push_layer_sub_quad(
                            self.active_buffer,
                            &mut self.instances,
                            &mut self.vertices,
                            r,
                            shape,
                            radius,
                            layer.alpha,
                            logical_w,
                            logical_h,
                        );
                        self.flush_vertices(None, size, scale)?;
                    }
                    // SAFETY: restore image atlas binding on TEXTURE1.
                    self.tex1_external = false;
                    unsafe {
                        self.gl.active_texture(glow::TEXTURE1);
                        self.gl
                            .bind_texture(glow::TEXTURE_2D, Some(self.image_texture));
                        self.gl.active_texture(glow::TEXTURE0);
                    }
                }
                DrawCommand::Ellipse { bounds, color } => {
                    if color.3 == 0 || !self.is_rect_visible(*bounds) {
                        continue;
                    }
                    self.select_batch(BatchKind::Uber, size, scale)?;
                    self.quad(*bounds, [0.0; 4], *color, 0.0, 0.25);
                }
                DrawCommand::Outline {
                    bounds,
                    radius,
                    width,
                    color,
                } => {
                    if color.3 == 0 || !self.is_rect_visible(*bounds) {
                        continue;
                    }
                    self.select_batch(BatchKind::Uber, size, scale)?;
                    if *radius >= 0.0
                        && self.transform.is_axis_aligned()
                        && let Some(pieces) = split_hollow_outline(*bounds, *radius, *width, scale)
                    {
                        for piece in pieces {
                            if self.is_rect_visible(piece) {
                                self.quad_sub(
                                    *bounds,
                                    piece,
                                    [*width, 0.0, *width, 0.0],
                                    *color,
                                    *radius,
                                    0.4,
                                );
                            }
                        }
                    } else {
                        self.quad(
                            *bounds,
                            [*width, 0.0, *width, 0.0],
                            *color,
                            radius.max(0.0),
                            if *radius < 0.0 { 0.48 } else { 0.4 },
                        );
                    }
                }
                DrawCommand::RoundedRect {
                    bounds,
                    radius,
                    color,
                } => {
                    if color.3 == 0 || !self.is_rect_visible(*bounds) {
                        continue;
                    }
                    let eff_radius = radius
                        .min(bounds.width * 0.5)
                        .min(bounds.height * 0.5)
                        .max(0.0);
                    let is_opaque = color.3 == 255 && self.transform.is_axis_aligned();
                    let flat_kind = if is_opaque {
                        BatchKind::FlatOpaque
                    } else {
                        BatchKind::FlatBlended
                    };
                    let min_split = self.split_rounded_min_area(is_opaque);
                    if eff_radius <= 0.0 {
                        let large_opaque = is_opaque && bounds.width * bounds.height >= 120_000.0;
                        self.select_batch_hint(flat_kind, large_opaque, size, scale)?;
                        self.quad(*bounds, [0.0; 4], *color, 0.0, 0.0);
                    } else if self.inherited_clip_planes.is_empty()
                        && self.transform.is_axis_aligned()
                        && let Some((flats, corners)) =
                            split_rounded_regions(*bounds, eff_radius, scale, min_split)
                    {
                        if flats.iter().any(|&f_rect| self.is_rect_visible(f_rect)) {
                            self.select_batch_hint(flat_kind, is_opaque, size, scale)?;
                            for f_rect in flats {
                                if self.is_rect_visible(f_rect) {
                                    self.quad(f_rect, [0.0; 4], *color, 0.0, 0.0);
                                }
                            }
                        }
                        if corners.iter().any(|&c_rect| self.is_rect_visible(c_rect)) {
                            self.select_batch(BatchKind::Rounded, size, scale)?;
                            for c_rect in corners {
                                if self.is_rect_visible(c_rect) {
                                    self.quad_sub(
                                        *bounds,
                                        c_rect,
                                        [0.0; 4],
                                        *color,
                                        eff_radius,
                                        0.0,
                                    );
                                }
                            }
                        }
                    } else {
                        self.select_batch(BatchKind::Rounded, size, scale)?;
                        self.quad(*bounds, [0.0; 4], *color, eff_radius, 0.0);
                    }
                }
                DrawCommand::Ripple {
                    bounds,
                    corner_radius,
                    center,
                    radius,
                    color,
                    soft,
                } => {
                    if color.3 == 0 || !self.is_rect_visible(*bounds) {
                        continue;
                    }
                    self.select_batch(BatchKind::Uber, size, scale)?;
                    let cx = center[0] - bounds.x - bounds.width * 0.5;
                    let cy = center[1] - bounds.y - bounds.height * 0.5;
                    self.quad(
                        *bounds,
                        [cx, cy, cx, cy],
                        *color,
                        *corner_radius,
                        if *soft {
                            2.0 + *radius
                        } else {
                            10002.0 + *radius
                        },
                    );
                }
                DrawCommand::Line {
                    from,
                    to,
                    width,
                    color,
                } => {
                    if color.3 == 0 {
                        continue;
                    }
                    let pad = *width * 0.5 + 1.0;
                    let rect = Rect {
                        x: from[0].min(to[0]) - pad,
                        y: from[1].min(to[1]) - pad,
                        width: (to[0] - from[0]).abs() + 2.0 * pad,
                        height: (to[1] - from[1]).abs() + 2.0 * pad,
                    };
                    if !self.is_rect_visible(rect) {
                        continue;
                    }
                    self.select_batch(BatchKind::Uber, size, scale)?;
                    let x = (to[0] - from[0]) * 0.5;
                    let y = (to[1] - from[1]) * 0.5;
                    self.quad(rect, [x, y, x, y], *color, *width * 0.5, -1.25);
                }
                DrawCommand::Polyline {
                    points,
                    count,
                    width,
                    color,
                } => {
                    if color.3 == 0 {
                        continue;
                    }
                    let n = usize::from(*count).clamp(2, 3);
                    let mut min_x = f32::INFINITY;
                    let mut min_y = f32::INFINITY;
                    let mut max_x = f32::NEG_INFINITY;
                    let mut max_y = f32::NEG_INFINITY;
                    for p in &points[..n] {
                        min_x = min_x.min(p[0]);
                        min_y = min_y.min(p[1]);
                        max_x = max_x.max(p[0]);
                        max_y = max_y.max(p[1]);
                    }
                    let pad = *width + 2.0;
                    let aabb = Rect {
                        x: min_x - pad,
                        y: min_y - pad,
                        width: (max_x - min_x) + 2.0 * pad,
                        height: (max_y - min_y) + 2.0 * pad,
                    };
                    if !self.is_rect_visible(aabb) {
                        continue;
                    }
                    self.select_mesh_batch(size, scale)?;
                    self.polyline(*points, *count, *width, *color);
                }
                DrawCommand::Arc {
                    bounds,
                    start,
                    sweep,
                    stroke,
                    color,
                    rounded,
                } => {
                    if *sweep > 0.0001 && color.3 > 0 && self.is_rect_visible(*bounds) {
                        self.select_batch(BatchKind::Uber, size, scale)?;
                        let radius = (bounds.width.min(bounds.height) - *stroke).max(0.0) * 0.5;
                        self.quad(
                            *bounds,
                            [*start, *sweep, *start, *sweep],
                            *color,
                            *stroke,
                            if *rounded {
                                -2.0 - radius
                            } else {
                                -10002.0 - radius
                            },
                        );
                    }
                }
                DrawCommand::Loading {
                    bounds,
                    sample,
                    color,
                } => {
                    if color.3 == 0 || !self.is_rect_visible(*bounds) {
                        continue;
                    }
                    self.select_mesh_batch(size, scale)?;
                    self.loading(*bounds, *sample, *color);
                }
                DrawCommand::Shape {
                    bounds,
                    index,
                    color,
                    rotation,
                } => {
                    if color.3 == 0 {
                        continue;
                    }
                    let rotated_clip = crate::shape_clip_bounds(*bounds, *rotation);
                    if !self.is_rect_visible(rotated_clip) {
                        continue;
                    }
                    self.select_mesh_batch(size, scale)?;
                    self.static_shape(*bounds, *index as usize, *color, *rotation);
                }
                DrawCommand::Image {
                    bounds,
                    uv,
                    radius,
                    color,
                    image,
                } => {
                    if color.3 == 0 || !self.is_rect_visible(*bounds) {
                        continue;
                    }
                    let eff_radius = radius
                        .min(bounds.width * 0.5)
                        .min(bounds.height * 0.5)
                        .max(0.0);
                    if image.is_atlas_eligible() {
                        let (a, opaque) = self.ensure_atlas_image(image, size, scale)?;
                        let crop = [
                            a[0] + (a[2] - a[0]) * uv[0],
                            a[1] + (a[3] - a[1]) * uv[1],
                            a[0] + (a[2] - a[0]) * uv[2],
                            a[1] + (a[3] - a[1]) * uv[3],
                        ];
                        let untinted = *color == Color(255, 255, 255, 255);
                        let is_opaque = opaque && color.3 == 255 && self.transform.is_axis_aligned();
                        let flat_kind = if is_opaque {
                            if untinted {
                                BatchKind::BlitOpaque
                            } else {
                                BatchKind::ImageOpaque
                            }
                        } else if untinted {
                            BatchKind::Blit
                        } else {
                            BatchKind::Image
                        };
                        let min_split = self.split_rounded_min_area(is_opaque);
                        if image.msdf_px_range > 0.0 {
                            self.select_batch(
                                if self.is_software {
                                    BatchKind::Uber
                                } else {
                                    BatchKind::Image
                                },
                                size,
                                scale,
                            )?;
                            self.quad(*bounds, crop, *color, image.msdf_px_range, -0.58);
                        } else if eff_radius <= 0.0 {
                            let large_opaque =
                                is_opaque && bounds.width * bounds.height >= 120_000.0;
                            self.select_batch_hint(flat_kind, large_opaque, size, scale)?;
                            self.quad(*bounds, crop, *color, 0.0, -0.25);
                        } else if self.inherited_clip_planes.is_empty()
                            && self.transform.is_axis_aligned()
                            && let Some((flats, corners)) =
                                split_rounded_regions(*bounds, eff_radius, scale, min_split)
                        {
                            if flats.iter().any(|&f_rect| self.is_rect_visible(f_rect)) {
                                self.select_batch_hint(flat_kind, is_opaque, size, scale)?;
                                for f_rect in flats {
                                    if self.is_rect_visible(f_rect) {
                                        self.quad_sub(*bounds, f_rect, crop, *color, 0.0, -0.25);
                                    }
                                }
                            }
                            if corners.iter().any(|&c_rect| self.is_rect_visible(c_rect)) {
                                self.select_batch(BatchKind::RoundedImage, size, scale)?;
                                for c_rect in corners {
                                    if self.is_rect_visible(c_rect) {
                                        self.quad_sub(
                                            *bounds,
                                            c_rect,
                                            crop,
                                            *color,
                                            eff_radius,
                                            -0.25,
                                        );
                                    }
                                }
                            }
                        } else {
                            self.select_batch(BatchKind::RoundedImage, size, scale)?;
                            self.quad(*bounds, crop, *color, eff_radius, -0.25);
                        }
                    } else {
                        let scissor = self.current_gpu_scissor();
                        self.flush_vertices(scissor, size, scale)?;
                        let (texture, opaque, filter_mode, has_mipmaps) =
                            self.ensure_standalone_image(image)?;
                        let img_w = image.width as f32;
                        let img_h = image.height as f32;
                        let src_x0 = uv[0] * img_w;
                        let src_y0 = uv[1] * img_h;
                        let src_w = (uv[2] - uv[0]) * img_w;
                        let src_h = (uv[3] - uv[1]) * img_h;
                        let screen_b = self
                            .transform
                            .transform_rect_aabb(*bounds, self.screen_clip);
                        let dst_x0 = screen_b.x * scale;
                        let dst_y0 = screen_b.y * scale;
                        let dst_w = screen_b.width * scale;
                        let dst_h = screen_b.height * scale;

                        let is_1to1 = self.transform.is_axis_aligned()
                            && (dst_w - src_w.abs()).abs() < 0.05
                            && (dst_h - src_h.abs()).abs() < 0.05
                            && (src_x0 - src_x0.round()).abs() < 0.05
                            && (src_y0 - src_y0.round()).abs() < 0.05
                            && (dst_x0 - dst_x0.round()).abs() < 0.05
                            && (dst_y0 - dst_y0.round()).abs() < 0.05;
                        let want_mode: u8 = if is_1to1 {
                            0 // NEAREST (exact 1:1 texel match)
                        } else if dst_w < src_w.abs() * 0.99 || dst_h < src_h.abs() * 0.99 {
                            2 // LINEAR_MIPMAP_NEAREST
                        } else {
                            1 // LINEAR (no mipmap LOD overhead on magnification)
                        };
                        let need_mipmaps = want_mode == 2 && !has_mipmaps;
                        if (want_mode != filter_mode || need_mipmaps)
                            && let Some(entry) = self.standalone_images.get_mut(&image.id)
                        {
                            entry.filter_mode = want_mode;
                            if need_mipmaps {
                                entry.has_mipmaps = true;
                            }
                        }
                        let untinted = *color == Color(255, 255, 255, 255);
                        let is_opaque = opaque && color.3 == 255 && self.transform.is_axis_aligned();
                        let flat_kind = if is_opaque {
                            if untinted {
                                BatchKind::BlitOpaque
                            } else {
                                BatchKind::ImageOpaque
                            }
                        } else if untinted {
                            BatchKind::Blit
                        } else {
                            BatchKind::Image
                        };
                        // SAFETY: GLES context is current; bind standalone texture on TEXTURE1,
                        // flush this quad, then restore the shared image atlas on TEXTURE1.
                        self.tex1_external = true;
                        unsafe {
                            self.gl.active_texture(glow::TEXTURE1);
                            self.gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                            if need_mipmaps {
                                self.gl.generate_mipmap(glow::TEXTURE_2D);
                            }
                            if want_mode != filter_mode {
                                let (min_f, mag_f) = match want_mode {
                                    0 => (glow::NEAREST as i32, glow::NEAREST as i32),
                                    1 => (glow::LINEAR as i32, glow::LINEAR as i32),
                                    _ => (glow::LINEAR_MIPMAP_NEAREST as i32, glow::LINEAR as i32),
                                };
                                self.gl
                                    .tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, min_f);
                                self.gl
                                    .tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, mag_f);
                            }
                            self.gl.active_texture(glow::TEXTURE0);
                        }
                        let min_split = self.split_rounded_min_area(is_opaque);
                        let flush_result = if eff_radius > 0.0
                            && self.inherited_clip_planes.is_empty()
                            && self.transform.is_axis_aligned()
                            && let Some((flats, corners)) =
                                split_rounded_regions(*bounds, eff_radius, scale, min_split)
                        {
                            let mut res = Ok(());
                            if flats.iter().any(|&f_rect| self.is_rect_visible(f_rect)) {
                                self.set_direct_batch(flat_kind);
                                for f_rect in flats {
                                    if self.is_rect_visible(f_rect) {
                                        self.quad_sub(*bounds, f_rect, *uv, *color, 0.0, -0.25);
                                    }
                                }
                                res = self.flush_vertices(scissor, size, scale);
                            }
                            if res.is_ok()
                                && corners.iter().any(|&c_rect| self.is_rect_visible(c_rect))
                            {
                                self.set_direct_batch(BatchKind::RoundedImage);
                                for c_rect in corners {
                                    if self.is_rect_visible(c_rect) {
                                        self.quad_sub(
                                            *bounds,
                                            c_rect,
                                            *uv,
                                            *color,
                                            eff_radius,
                                            -0.25,
                                        );
                                    }
                                }
                                res = self.flush_vertices(scissor, size, scale);
                            }
                            res
                        } else {
                            self.set_direct_batch(if eff_radius > 0.0 {
                                BatchKind::RoundedImage
                            } else {
                                flat_kind
                            });
                            self.quad(*bounds, *uv, *color, eff_radius, -0.25);
                            self.flush_vertices(scissor, size, scale)
                        };
                        self.tex1_external = false;
                        unsafe {
                            self.gl.active_texture(glow::TEXTURE1);
                            self.gl
                                .bind_texture(glow::TEXTURE_2D, Some(self.image_texture));
                            self.gl.active_texture(glow::TEXTURE0);
                        }
                        flush_result?;
                    }
                }
                DrawCommand::Text {
                    bounds,
                    text,
                    color,
                    style,
                } => {
                    if color.3 == 0
                        || text.is_empty()
                        || bounds.width <= 0.0
                        || bounds.height <= 0.0
                        || !style.size.is_finite()
                        || style.size <= 0.0
                    {
                        continue;
                    }
                    let screen_bounds = self
                        .transform
                        .transform_rect_aabb(*bounds, self.screen_clip)
                        .intersect(self.screen_clip);
                    if screen_bounds.width <= 0.0 || screen_bounds.height <= 0.0 {
                        continue;
                    }
                    let visible = match self.active_local_clip() {
                        Some(clip) => bounds.intersect(clip),
                        None => *bounds,
                    };
                    if visible.width <= 0.0 || visible.height <= 0.0 {
                        continue;
                    }
                    self.select_batch(BatchKind::Glyph, size, scale)?;
                    let (family, weight, italic, px_size, factor) =
                        text_glyph_params(*style, scale);
                    let shaped = self.get_or_shape_line(text, family, weight, italic, px_size);
                    let inv_scale = 1.0 / scale;
                    let snap_1to1 = self.transform.is_identity() && (factor - 1.0).abs() < 0.04;
                    let draw_factor = if (factor - 1.0).abs() < 0.04 {
                        1.0
                    } else {
                        factor
                    };
                    let step_scale = draw_factor * inv_scale;
                    let n = shaped.glyphs.len();
                    let extra_ls = if n > 1 {
                        style.letter_spacing * (n - 1) as f32
                    } else {
                        0.0
                    };
                    let width = (shaped.total_advance_px * step_scale + extra_ls).max(0.0);
                    let mut x = match style.align {
                        1 => bounds.x + (bounds.width - width) * 0.5,
                        2 => bounds.x + bounds.width - style.padding - width,
                        _ => bounds.x + style.padding,
                    };
                    let offset = shaped.baseline_offset_px * step_scale;
                    let mut baseline = bounds.y + bounds.height * 0.5 + offset;
                    let baseline_iy = if snap_1to1 {
                        let iy = (baseline * scale).round();
                        baseline = iy * inv_scale;
                        iy
                    } else {
                        0.0
                    };
                    let vis_right = visible.x + visible.width;
                    if snap_1to1
                        && self.active_buffer == ActiveBuffer::Instanced
                        && self.active_layers.is_empty()
                    {
                        let c_u8 = [color.0, color.1, color.2, color.3];
                        let vx0 = visible.x;
                        let vy0 = visible.y;
                        let vx1 = vis_right;
                        let vy1 = visible.y + visible.height;
                        let ls = style.letter_spacing;
                        self.instances.reserve(n);
                        for sg in &shaped.glyphs {
                            if x >= vx1 && sg.x_offset >= 0.0 {
                                break;
                            }
                            let pen_x = x + sg.x_offset * inv_scale;
                            let px_x = pen_x * scale;
                            let (ix, sub_bin) = quantize_subpixel_x(px_x, px_size);
                            let key = pack_glyph_key(
                                sg.font_id,
                                sg.glyph_id,
                                px_size,
                                sub_bin,
                                sg.synthetic_bold,
                            );
                            let glyph = self.ensure_glyph(key, size, scale)?;
                            if glyph.width > 0 && glyph.height > 0 {
                                let (pen_y, iy) = if sg.y_offset == 0.0 {
                                    (baseline, baseline_iy)
                                } else {
                                    let py = baseline - sg.y_offset * inv_scale;
                                    (py, (py * scale).round())
                                };
                                let gx = (ix + glyph.left as f32) * inv_scale;
                                let gy = (iy + glyph.top as f32) * inv_scale;
                                let gw = glyph.width as f32 * inv_scale;
                                let gh = glyph.height as f32 * inv_scale;
                                let gx1 = gx + gw;
                                let gy1 = gy + gh;
                                let (rx0, ry0, rx1, ry1, uv) =
                                    if gx >= vx0 && gy >= vy0 && gx1 <= vx1 && gy1 <= vy1 {
                                        (gx, gy, gx1, gy1, glyph.uv)
                                    } else {
                                        let cx0 = gx.max(vx0);
                                        let cy0 = gy.max(vy0);
                                        let cx1 = gx1.min(vx1);
                                        let cy1 = gy1.min(vy1);
                                        if cx1 <= cx0 || cy1 <= cy0 {
                                            x += sg.x_advance * inv_scale + ls;
                                            continue;
                                        }
                                        let inv_w = 1.0 / gw;
                                        let inv_h = 1.0 / gh;
                                        let du = glyph.uv[2] - glyph.uv[0];
                                        let dv = glyph.uv[3] - glyph.uv[1];
                                        (
                                            cx0,
                                            cy0,
                                            cx1,
                                            cy1,
                                            [
                                                glyph.uv[0] + (cx0 - gx) * inv_w * du,
                                                glyph.uv[1] + (cy0 - gy) * inv_h * dv,
                                                glyph.uv[0] + (cx1 - gx) * inv_w * du,
                                                glyph.uv[1] + (cy1 - gy) * inv_h * dv,
                                            ],
                                        )
                                    };
                                let (s_top, s_bot) = if sg.synthetic_italic {
                                    ((pen_y - ry0) * ITALIC_SHEAR, (pen_y - ry1) * ITALIC_SHEAR)
                                } else {
                                    (0.0, 0.0)
                                };
                                self.instances.push(QuadInstance {
                                    pos_rect: [rx0, ry0, rx1, ry1],
                                    shape_rect: [s_top, s_bot, 0.0, 0.0],
                                    uv,
                                    color: c_u8,
                                    radius: 0.0,
                                    mode: 1.0,
                                    _pad: 0.0,
                                });
                            }
                            x += sg.x_advance * inv_scale + ls;
                        }
                        continue;
                    }
                    if self.active_buffer == ActiveBuffer::Instanced {
                        self.instances.reserve(n);
                    } else {
                        self.vertices.reserve(n * 4);
                    }
                    for sg in &shaped.glyphs {
                        if x >= vis_right && sg.x_offset >= 0.0 {
                            break;
                        }
                        let pen_x = x + sg.x_offset * step_scale;
                        let pen_y = if sg.y_offset == 0.0 {
                            baseline
                        } else {
                            baseline - sg.y_offset * step_scale
                        };
                        let px_x = pen_x * scale;
                        let (ix, sub_bin) = quantize_subpixel_x(px_x, px_size);
                        let key = pack_glyph_key(
                            sg.font_id,
                            sg.glyph_id,
                            px_size,
                            sub_bin,
                            sg.synthetic_bold,
                        );
                        let glyph = self.ensure_glyph(key, size, scale)?;
                        if glyph.width > 0 && glyph.height > 0 {
                            let shear = if sg.synthetic_italic {
                                ITALIC_SHEAR
                            } else {
                                0.0
                            };
                            let (gx, gy) = if snap_1to1 {
                                let iy = if sg.y_offset == 0.0 {
                                    baseline_iy
                                } else {
                                    (pen_y * scale).round()
                                };
                                (
                                    (ix + glyph.left as f32) * inv_scale,
                                    (iy + glyph.top as f32) * inv_scale,
                                )
                            } else {
                                let sub_x = sub_bin as f32 * 0.25;
                                (
                                    pen_x + (glyph.left as f32 - sub_x) * step_scale,
                                    pen_y + glyph.top as f32 * step_scale,
                                )
                            };
                            let rect = Rect {
                                x: gx,
                                y: gy,
                                width: glyph.width as f32 * step_scale,
                                height: glyph.height as f32 * step_scale,
                            };
                            if let Some((rect, uv)) = clip_glyph(rect, glyph.uv, visible) {
                                self.glyph_quad(rect, uv, *color, pen_y, shear);
                            }
                        }
                        x += sg.x_advance * step_scale + style.letter_spacing;
                    }
                }
                DrawCommand::Shadow {
                    bounds,
                    radius,
                    offset,
                    blur,
                    spread,
                    color,
                } => {
                    if color.3 == 0 {
                        continue;
                    }
                    // Single-pass analytical soft rounded-box shadow (8x less fillrate than layered quads).
                    let blur_r = blur.max(0.5);
                    let pad = *spread + blur_r;
                    let b = Rect {
                        x: bounds.x + offset[0] - pad,
                        y: bounds.y + offset[1] - pad,
                        width: (bounds.width + 2.0 * pad).max(0.0),
                        height: (bounds.height + 2.0 * pad).max(0.0),
                    };
                    if !self.is_rect_visible(b) {
                        continue;
                    }
                    self.select_batch(BatchKind::Uber, size, scale)?;
                    let inner_r = (*radius + *spread).max(0.0);
                    self.quad(
                        b,
                        [blur_r, inner_r, blur_r, inner_r],
                        *color,
                        inner_r,
                        -0.75,
                    );
                }
            }
        }
        Ok(())
    }
}
