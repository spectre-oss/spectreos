use super::{
    GLYPH_ATLAS, IMAGE_ATLAS, PendingAtlasRect, Renderer, Result,
    fonts::{ShapedLine, text_glyph_params},
};
use crate::{
    Rect,
    fast_hash::{FastHashMap, FastHasher, hash_u64},
};
use std::{hash::Hasher, sync::Arc};

pub(super) const GLYPH_L1_SIZE: usize = 4096;
pub(super) const GLYPH_L1_EMPTY: u64 = u64::MAX;

#[inline]
pub(super) const fn pack_glyph_key(
    font_id: u16,
    glyph_id: u32,
    px_size: u16,
    sub_bin: u8,
    synthetic_bold: bool,
) -> u64 {
    (glyph_id as u64)
        | ((font_id as u64) << 32)
        | (((px_size & 0x1fff) as u64) << 48)
        | (((sub_bin & 3) as u64) << 61)
        | ((synthetic_bold as u64) << 63)
}

#[inline]
const fn unpack_glyph_key(key: u64) -> (u16, u32, u16, u8, bool) {
    let glyph_id = key as u32;
    let font_id = (key >> 32) as u16;
    let px_size = ((key >> 48) & 0x1fff) as u16;
    let sub_bin = ((key >> 61) & 3) as u8;
    let synthetic_bold = (key >> 63) != 0;
    (font_id, glyph_id, px_size, sub_bin, synthetic_bold)
}

#[inline]
pub(super) const fn glyph_l1_slot(key: u64) -> usize {
    // 12-bit Fibonacci index into 4096-entry L1 table (128 KiB, fits in L2 cache)
    (hash_u64(key) >> 52) as usize
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Glyph {
    pub(super) left: i32,
    pub(super) top: i32,
    pub(super) width: usize,
    pub(super) height: usize,
    pub(super) uv: [f32; 4],
}

impl Glyph {
    pub(super) const EMPTY: Self = Self {
        left: 0,
        top: 0,
        width: 0,
        height: 0,
        uv: [0.0; 4],
    };
}

struct ShapeEntry {
    style_bits: u32,
    text: Arc<str>,
    shaped: Arc<ShapedLine>,
}

struct ShapeBucket {
    primary: ShapeEntry,
    overflow: Vec<ShapeEntry>,
}

/// Zero-clone shaped line cache keyed by `(style_bits, text)` with pointer-equality fast path.
#[derive(Default)]
pub(super) struct ShapeCache {
    buckets: FastHashMap<u64, ShapeBucket>,
    len: usize,
}

#[inline]
fn shape_style_bits(family: u8, weight: u8, italic: bool, px_size: u16) -> u32 {
    u32::from(px_size)
        | (u32::from(family) << 16)
        | (u32::from(weight) << 24)
        | (u32::from(italic) << 31)
}

#[inline]
fn shape_hash(style_bits: u32, text: &str) -> u64 {
    let mut h = FastHasher::new();
    h.write_u32(style_bits);
    h.write(text.as_bytes());
    h.finish_u64()
}

impl ShapeCache {
    pub(super) fn clear(&mut self) {
        self.buckets.clear();
        self.len = 0;
    }

    #[inline]
    pub(super) fn get(
        &self,
        text: &Arc<str>,
        family: u8,
        weight: u8,
        italic: bool,
        px_size: u16,
    ) -> Option<&Arc<ShapedLine>> {
        let style_bits = shape_style_bits(family, weight, italic, px_size);
        let hash = shape_hash(style_bits, text);
        let bucket = self.buckets.get(&hash)?;
        let matches = |e: &ShapeEntry| {
            e.style_bits == style_bits && (Arc::ptr_eq(&e.text, text) || *e.text == **text)
        };
        if matches(&bucket.primary) {
            return Some(&bucket.primary.shaped);
        }
        bucket
            .overflow
            .iter()
            .find(|e| matches(e))
            .map(|e| &e.shaped)
    }

    pub(super) fn insert(
        &mut self,
        text: &Arc<str>,
        family: u8,
        weight: u8,
        italic: bool,
        px_size: u16,
        shaped: Arc<ShapedLine>,
    ) {
        if self.len >= 1024 {
            self.clear();
        }
        let style_bits = shape_style_bits(family, weight, italic, px_size);
        let hash = shape_hash(style_bits, text);
        let entry = ShapeEntry {
            style_bits,
            text: Arc::clone(text),
            shaped,
        };
        self.len += 1;
        match self.buckets.entry(hash) {
            std::collections::hash_map::Entry::Vacant(v) => {
                v.insert(ShapeBucket {
                    primary: entry,
                    overflow: Vec::new(),
                });
            }
            std::collections::hash_map::Entry::Occupied(mut o) => {
                o.get_mut().overflow.push(entry);
            }
        }
    }
}

#[inline]
pub(super) fn merge_rows(acc: &mut Option<(usize, usize)>, y0: usize, y1: usize) {
    if y1 <= y0 {
        return;
    }
    *acc = Some(match *acc {
        Some((a0, a1)) => (a0.min(y0), a1.max(y1)),
        None => (y0, y1),
    });
}

/// Exact branchless premultiply `(c * a + 127) / 255` verified bit-identical for all 0..=255.
#[inline]
pub(super) fn mul_div_255(c: u8, a: u8) -> u8 {
    let t = u32::from(c) * u32::from(a) + 128;
    ((t + (t >> 8)) >> 8) as u8
}

/// Premultiply RGBA8 pixels into a new Vec and return `(data, opaque)`.
/// Fast-paths fully opaque images with a pure memcpy (zero per-channel math).
pub(super) fn premultiply_rgba(pixels: &[u8]) -> (Vec<u8>, bool) {
    if pixels.chunks_exact(4).all(|p| p[3] == 255) {
        return (pixels.to_vec(), true);
    }
    let mut premul = vec![0u8; pixels.len()];
    for (sp, dp) in pixels.chunks_exact(4).zip(premul.chunks_exact_mut(4)) {
        let a = sp[3];
        if a == 255 {
            dp.copy_from_slice(sp);
        } else if a == 0 {
            dp.fill(0);
        } else {
            dp[0] = mul_div_255(sp[0], a);
            dp[1] = mul_div_255(sp[1], a);
            dp[2] = mul_div_255(sp[2], a);
            dp[3] = a;
        }
    }
    (premul, false)
}

impl Renderer {
    /// Logical advance of a shaped line, using the same fallback faces and cache as drawing.
    pub fn shaped_advance(&mut self, text: &Arc<str>, style: crate::TextStyle, scale: f32) -> f32 {
        let (family, weight, italic, px, factor) = text_glyph_params(style, scale);
        let line = self.get_or_shape_line(text, family, weight, italic, px);
        let factor = if (factor - 1.0).abs() < 0.04 {
            1.0
        } else {
            factor
        };
        line.total_advance_px * factor / scale
            + style.letter_spacing * line.glyphs.len().saturating_sub(1) as f32
    }

    pub(super) fn get_or_shape_line(
        &mut self,
        text: &Arc<str>,
        family: u8,
        weight: u8,
        italic: bool,
        px_size: u16,
    ) -> Arc<ShapedLine> {
        if let Some(cached) = self.shape_cache.get(text, family, weight, italic, px_size) {
            return Arc::clone(cached);
        }
        let shaped = Arc::new(self.fonts.shape_line(
            text,
            family,
            weight,
            italic,
            px_size,
            &mut self.shaper_buf,
        ));
        self.shape_cache
            .insert(text, family, weight, italic, px_size, Arc::clone(&shaped));
        shaped
    }

    #[inline]
    pub(super) fn lookup_glyph(&mut self, key: u64) -> Option<Glyph> {
        let slot_idx = glyph_l1_slot(key);
        let slot = self.glyph_l1[slot_idx];
        if slot.0 == key {
            return Some(slot.1);
        }
        if let Some(&g) = self.glyphs.get(&key) {
            self.glyph_l1[slot_idx] = (key, g);
            return Some(g);
        }
        None
    }

    pub(super) fn reset_glyph_atlas(&mut self) {
        self.glyphs.clear();
        self.glyph_l1.fill((GLYPH_L1_EMPTY, Glyph::EMPTY));
        self.pending_glyphs.clear();
        self.glyph_reset = true;
        self.shelf = [1, 1, 0];
        self.glyph_dirty_rows = Some((0, GLYPH_ATLAS));
    }

    pub(super) fn pack_glyph(&mut self, key: u64) -> Option<Glyph> {
        if let Some(g) = self.lookup_glyph(key) {
            return Some(g);
        }
        let (font_id, glyph_id, px_size, sub_bin, synthetic_bold) = unpack_glyph_key(key);
        let Some(r) = self.fonts.face(font_id).rasterize_glyph(
            glyph_id,
            px_size,
            sub_bin,
            synthetic_bold,
            &mut self.zeno_scratch,
            &mut self.zeno_pen_cmds,
        ) else {
            self.glyphs.insert(key, Glyph::EMPTY);
            self.glyph_l1[glyph_l1_slot(key)] = (key, Glyph::EMPTY);
            return Some(Glyph::EMPTY);
        };
        let (w, h) = (r.width, r.height);
        if w == 0 || h == 0 {
            let g = Glyph {
                left: r.left,
                top: r.top,
                width: 0,
                height: 0,
                uv: [0.0; 4],
            };
            self.glyphs.insert(key, g);
            self.glyph_l1[glyph_l1_slot(key)] = (key, g);
            return Some(g);
        }
        let [mut x, mut y, mut shelf_height] = self.shelf;
        if x + w + 2 >= GLYPH_ATLAS {
            x = 1;
            y += shelf_height + 2;
            shelf_height = 0;
        }
        if y + h + 2 >= GLYPH_ATLAS || w + 3 >= GLYPH_ATLAS {
            return None;
        }
        self.pending_glyphs.push(PendingAtlasRect {
            x,
            y,
            w,
            h,
            data: r.bitmap,
        });
        merge_rows(
            &mut self.glyph_dirty_rows,
            y.saturating_sub(1),
            (y + h + 2).min(GLYPH_ATLAS),
        );
        self.shelf = [x + w + 2, y, shelf_height.max(h)];
        let inv_atlas = 1.0 / GLYPH_ATLAS as f32;
        let g = Glyph {
            left: r.left,
            top: r.top,
            width: w,
            height: h,
            uv: [
                x as f32 * inv_atlas,
                y as f32 * inv_atlas,
                (x + w) as f32 * inv_atlas,
                (y + h) as f32 * inv_atlas,
            ],
        };
        self.glyphs.insert(key, g);
        self.glyph_l1[glyph_l1_slot(key)] = (key, g);
        Some(g)
    }

    /// Look up or lazily rasterize & pack a glyph, safely flushing and resetting the atlas once
    /// if the 2048×2048 atlas fills up mid-frame.
    #[inline]
    pub(super) fn ensure_glyph(
        &mut self,
        key: u64,
        size: [u32; 2],
        scale: f32,
    ) -> Result<Glyph> {
        let slot_idx = glyph_l1_slot(key);
        let slot = self.glyph_l1[slot_idx];
        if slot.0 == key {
            return Ok(slot.1);
        }
        self.ensure_glyph_slow(key, slot_idx, size, scale)
    }

    #[cold]
    fn ensure_glyph_slow(
        &mut self,
        key: u64,
        slot_idx: usize,
        size: [u32; 2],
        scale: f32,
    ) -> Result<Glyph> {
        if let Some(&g) = self.glyphs.get(&key) {
            self.glyph_l1[slot_idx] = (key, g);
            return Ok(g);
        }
        if let Some(g) = self.pack_glyph(key) {
            return Ok(g);
        }
        if self.glyph_reset_this_frame {
            return Err("Glyphs in this frame exceed the bounded Bhoo glyph atlas".into());
        }
        // Flush any already-queued draws referencing the old atlas before clearing it.
        if self.has_pending_geometry() {
            let scissor = self.current_gpu_scissor();
            self.flush_vertices(scissor, size, scale)?;
        }
        self.reset_glyph_atlas();
        self.glyph_reset_this_frame = true;
        self.pack_glyph(key)
            .ok_or_else(|| "Glyphs in this frame exceed the bounded Bhoo glyph atlas".into())
    }

    pub(super) fn pack_image(&mut self, image: &crate::Image) -> Option<([f32; 4], bool)> {
        if let Some(&entry) = self.images.get(&image.id) {
            return Some(entry);
        }
        // 16px zero-padding matches TEXTURE_MAX_LEVEL=4 (16x16 mip block) so mipmaps never bleed
        const PAD: usize = 16;
        let (w, h) = (image.width as usize, image.height as usize);
        let [mut x, mut y, mut shelf_height] = self.image_shelf;
        if x < PAD {
            x = PAD;
        }
        if y < PAD {
            y = PAD;
        }
        if x + w + PAD > IMAGE_ATLAS {
            x = PAD;
            y += shelf_height + PAD;
            shelf_height = 0;
        }
        if y + h + PAD > IMAGE_ATLAS {
            return None;
        }
        let pixels = &image.pixels[..w * h * 4];
        // MSDF images store raw 3-channel signed distances (do NOT premultiply);
        // normal RGBA images are premultiplied so glGenerateMipmap blends cleanly without halos.
        let (data, opaque) = if image.msdf_px_range > 0.0 {
            (pixels.to_vec(), false)
        } else {
            premultiply_rgba(pixels)
        };
        self.pending_images.push(PendingAtlasRect {
            x,
            y,
            w,
            h,
            data,
        });
        merge_rows(
            &mut self.image_dirty_rows,
            y.saturating_sub(1),
            (y + h + 1).min(IMAGE_ATLAS),
        );
        let inv_atlas = 1.0 / IMAGE_ATLAS as f32;
        let entry = (
            [
                (x as f32 + 0.5) * inv_atlas,
                (y as f32 + 0.5) * inv_atlas,
                (x as f32 + w as f32 - 0.5) * inv_atlas,
                (y as f32 + h as f32 - 0.5) * inv_atlas,
            ],
            opaque,
        );
        self.images.insert(image.id, entry);
        self.image_shelf = [x + w + PAD, y, shelf_height.max(h)];
        Some(entry)
    }

    pub(super) fn ensure_atlas_image(
        &mut self,
        image: &crate::Image,
        size: [u32; 2],
        scale: f32,
    ) -> Result<([f32; 4], bool)> {
        if let Some(&entry) = self.images.get(&image.id) {
            return Ok(entry);
        }
        if let Some(entry) = self.pack_image(image) {
            return Ok(entry);
        }
        if self.image_reset_this_frame {
            return Err("Images in this frame exceed the bounded Bhoo image atlas".into());
        }
        if self.has_pending_geometry() {
            let scissor = self.current_gpu_scissor();
            self.flush_vertices(scissor, size, scale)?;
        }
        self.images.clear();
        self.pending_images.clear();
        self.image_reset = true;
        self.image_reset_this_frame = true;
        self.image_shelf = [16, 16, 0];
        self.image_dirty_rows = Some((0, IMAGE_ATLAS));
        self.pack_image(image)
            .ok_or_else(|| "Images in this frame exceed the bounded Bhoo image atlas".into())
    }
}

#[inline]
pub(super) fn clip_glyph(rect: Rect, uv: [f32; 4], clip: Rect) -> Option<(Rect, [f32; 4])> {
    if rect.x >= clip.x
        && rect.y >= clip.y
        && rect.x + rect.width <= clip.x + clip.width
        && rect.y + rect.height <= clip.y + clip.height
    {
        return Some((rect, uv));
    }
    let x = rect.x.max(clip.x);
    let y = rect.y.max(clip.y);
    let right = (rect.x + rect.width).min(clip.x + clip.width);
    let bottom = (rect.y + rect.height).min(clip.y + clip.height);
    if right <= x || bottom <= y {
        return None;
    }
    let inv_w = 1.0 / rect.width;
    let inv_h = 1.0 / rect.height;
    let du = uv[2] - uv[0];
    let dv = uv[3] - uv[1];
    Some((
        Rect {
            x,
            y,
            width: right - x,
            height: bottom - y,
        },
        [
            uv[0] + (x - rect.x) * inv_w * du,
            uv[1] + (y - rect.y) * inv_h * dv,
            uv[0] + (right - rect.x) * inv_w * du,
            uv[1] + (bottom - rect.y) * inv_h * dv,
        ],
    ))
}
