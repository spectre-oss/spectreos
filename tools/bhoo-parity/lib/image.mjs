// Core PNG manipulation, ROI auto-cropping, dark-aware perceptual color comparison,
// color-signed amplified diff heatmaps, silhouette/brightness tracking, sprite stitching,
// and motion-curve correlation for bhoo-parity.
// Reuses the repository's zero-dependency PNG codec (tools/bhoo-png-diff.mjs).
import { decodePng, encodePng, cropPng } from "../../bhoo-png-diff.mjs";

export { decodePng, encodePng, cropPng };

// Compact 5x7 uppercase/digit/symbol bitmap font for crisp sprite headers.
const FONT_5X7 = {
  "0": [0x0e, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0e],
  "1": [0x04, 0x0c, 0x04, 0x04, 0x04, 0x04, 0x0e],
  "2": [0x0e, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1f],
  "3": [0x1f, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0e],
  "4": [0x02, 0x06, 0x0a, 0x12, 0x1f, 0x02, 0x02],
  "5": [0x1f, 0x10, 0x1e, 0x01, 0x01, 0x11, 0x0e],
  "6": [0x06, 0x08, 0x10, 0x1e, 0x11, 0x11, 0x0e],
  "7": [0x1f, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
  "8": [0x0e, 0x11, 0x11, 0x0e, 0x11, 0x11, 0x0e],
  "9": [0x0e, 0x11, 0x11, 0x0f, 0x01, 0x02, 0x0c],
  "A": [0x0e, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
  "B": [0x1e, 0x11, 0x11, 0x1e, 0x11, 0x11, 0x1e],
  "C": [0x0e, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0e],
  "D": [0x1c, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1c],
  "E": [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x1f],
  "F": [0x1f, 0x10, 0x10, 0x1e, 0x10, 0x10, 0x10],
  "G": [0x0e, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0f],
  "H": [0x11, 0x11, 0x11, 0x1f, 0x11, 0x11, 0x11],
  "I": [0x0e, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0e],
  "J": [0x07, 0x02, 0x02, 0x02, 0x02, 0x12, 0x0c],
  "K": [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
  "L": [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1f],
  "M": [0x11, 0x1b, 0x15, 0x15, 0x11, 0x11, 0x11],
  "N": [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
  "O": [0x0e, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
  "P": [0x1e, 0x11, 0x11, 0x1e, 0x10, 0x10, 0x10],
  "Q": [0x0e, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0d],
  "R": [0x1e, 0x11, 0x11, 0x1e, 0x14, 0x12, 0x11],
  "S": [0x0f, 0x10, 0x10, 0x0e, 0x01, 0x01, 0x1e],
  "T": [0x1f, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
  "U": [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0e],
  "V": [0x11, 0x11, 0x11, 0x11, 0x11, 0x0a, 0x04],
  "W": [0x11, 0x11, 0x11, 0x15, 0x15, 0x1b, 0x11],
  "X": [0x11, 0x11, 0x0a, 0x04, 0x0a, 0x11, 0x11],
  "Y": [0x11, 0x11, 0x0a, 0x04, 0x04, 0x04, 0x04],
  "Z": [0x1f, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1f],
  ".": [0x00, 0x00, 0x00, 0x00, 0x00, 0x0c, 0x0c],
  ":": [0x00, 0x0c, 0x0c, 0x00, 0x0c, 0x0c, 0x00],
  "-": [0x00, 0x00, 0x00, 0x1f, 0x00, 0x00, 0x00],
  "+": [0x00, 0x04, 0x04, 0x1f, 0x04, 0x04, 0x00],
  "%": [0x18, 0x19, 0x02, 0x04, 0x08, 0x13, 0x03],
  "#": [0x0a, 0x0a, 0x1f, 0x0a, 0x1f, 0x0a, 0x0a],
  "/": [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
  "(": [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
  ")": [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
  "=": [0x00, 0x00, 0x1f, 0x00, 0x1f, 0x00, 0x00],
  "|": [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
  ",": [0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x08],
  " ": [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
};

export function fillRectRgba(buf, imgW, imgH, x, y, w, h, rgba) {
  const x0 = Math.max(0, Math.floor(x));
  const y0 = Math.max(0, Math.floor(y));
  const x1 = Math.min(imgW, Math.ceil(x + w));
  const y1 = Math.min(imgH, Math.ceil(y + h));
  const [r, g, b, a] = rgba;
  for (let py = y0; py < y1; py++) {
    let at = (py * imgW + x0) * 4;
    for (let px = x0; px < x1; px++) {
      buf[at] = r;
      buf[at + 1] = g;
      buf[at + 2] = b;
      buf[at + 3] = a;
      at += 4;
    }
  }
}

export function drawTextRgba(buf, imgW, imgH, x, y, text, color = [235, 238, 244, 255], scale = 1) {
  const upper = String(text).toUpperCase();
  let cx = Math.floor(x);
  const cy = Math.floor(y);
  for (let i = 0; i < upper.length; i++) {
    const glyph = FONT_5X7[upper[i]] ?? FONT_5X7[" "];
    for (let row = 0; row < 7; row++) {
      const bits = glyph[row];
      for (let col = 0; col < 5; col++) {
        if ((bits & (1 << (4 - col))) === 0) continue;
        fillRectRgba(buf, imgW, imgH, cx + col * scale, cy + row * scale, scale, scale, color);
      }
    }
    cx += 6 * scale;
  }
}

export function blitRgba(dst, dstW, dstH, src, srcW, srcH, dx, dy) {
  const ox = Math.floor(dx);
  const oy = Math.floor(dy);
  for (let y = 0; y < srcH; y++) {
    const ty = oy + y;
    if (ty < 0 || ty >= dstH) continue;
    const xStart = Math.max(0, -ox);
    const xEnd = Math.min(srcW, dstW - ox);
    if (xEnd <= xStart) continue;
    const srcOff = (y * srcW + xStart) * 4;
    const dstOff = (ty * dstW + ox + xStart) * 4;
    src.copy(dst, dstOff, srcOff, srcOff + (xEnd - xStart) * 4);
  }
}

/** Crop an RGBA image `{ width, height, rgba }` to `[x, y, w, h]`. */
export function cropRgba(img, rect) {
  const x = Math.max(0, Math.min(img.width - 1, Math.floor(rect.x ?? rect[0] ?? 0)));
  const y = Math.max(0, Math.min(img.height - 1, Math.floor(rect.y ?? rect[1] ?? 0)));
  const w = Math.max(1, Math.min(img.width - x, Math.ceil(rect.width ?? rect.w ?? rect[2] ?? img.width)));
  const h = Math.max(1, Math.min(img.height - y, Math.ceil(rect.height ?? rect.h ?? rect[3] ?? img.height)));
  if (x === 0 && y === 0 && w === img.width && h === img.height) return img;
  const rgba = Buffer.alloc(w * h * 4);
  for (let row = 0; row < h; row++) {
    const srcOff = ((y + row) * img.width + x) * 4;
    img.rgba.copy(rgba, row * w * 4, srcOff, srcOff + w * 4);
  }
  return { width: w, height: h, rgba };
}

/** Bilinear resize of an RGBA image `{ width, height, rgba }`. */
export function resizeRgba(img, targetW, targetH) {
  const tw = Math.max(1, Math.round(targetW));
  const th = Math.max(1, Math.round(targetH));
  if (img.width === tw && img.height === th) return img;
  const out = Buffer.alloc(tw * th * 4);
  const sx = img.width / tw;
  const sy = img.height / th;
  const sw = img.width;
  const sh = img.height;
  const src = img.rgba;
  for (let y = 0; y < th; y++) {
    const fy = (y + 0.5) * sy - 0.5;
    const y0 = Math.max(0, Math.min(sh - 1, Math.floor(fy)));
    const y1 = Math.max(0, Math.min(sh - 1, y0 + 1));
    const wy = Math.max(0, Math.min(1, fy - y0));
    for (let x = 0; x < tw; x++) {
      const fx = (x + 0.5) * sx - 0.5;
      const x0 = Math.max(0, Math.min(sw - 1, Math.floor(fx)));
      const x1 = Math.max(0, Math.min(sw - 1, x0 + 1));
      const wx = Math.max(0, Math.min(1, fx - x0));
      const i00 = (y0 * sw + x0) * 4;
      const i10 = (y0 * sw + x1) * 4;
      const i01 = (y1 * sw + x0) * 4;
      const i11 = (y1 * sw + x1) * 4;
      const o = (y * tw + x) * 4;
      for (let c = 0; c < 4; c++) {
        const top = src[i00 + c] * (1 - wx) + src[i10 + c] * wx;
        const bot = src[i01 + c] * (1 - wx) + src[i11 + c] * wx;
        out[o + c] = Math.round(top * (1 - wy) + bot * wy);
      }
    }
  }
  return { width: tw, height: th, rgba: out };
}

/** Estimate the background RGB from the 4 corners of the first frame. */
export function sampleBackgroundRgb(img) {
  const { width: w, height: h, rgba } = img;
  const pts = [
    0,
    (w - 1) * 4,
    ((h - 1) * w) * 4,
    ((h - 1) * w + (w - 1)) * 4,
  ];
  let r = 0, g = 0, b = 0;
  for (const at of pts) {
    r += rgba[at];
    g += rgba[at + 1];
    b += rgba[at + 2];
  }
  return [Math.round(r / 4), Math.round(g / 4), Math.round(b / 4)];
}

/**
 * Automatically find the tight active component Region-of-Interest (ROI) across all frames
 * of REF and OURS so empty black/white backdrop never dilutes pixel, color, or SSIM metrics!
 */
export function computeActiveRoi(refFrames, oursFrames, options = {}) {
  if (!refFrames.length) return null;
  const w = refFrames[0].width;
  const h = refFrames[0].height;
  const bg = options.bgRgb ?? sampleBackgroundRgb(refFrames[0]);
  const eps = Number(options.bgEps ?? 12);
  const pad = Number(options.pad ?? 20);
  let minX = w, minY = h, maxX = -1, maxY = -1;

  const scan = (img) => {
    const src = img.width === w && img.height === h ? img.rgba : resizeRgba(img, w, h).rgba;
    for (let y = 0; y < h; y++) {
      let at = y * w * 4;
      for (let x = 0; x < w; x++) {
        const d = Math.max(Math.abs(src[at] - bg[0]), Math.abs(src[at + 1] - bg[1]), Math.abs(src[at + 2] - bg[2]));
        if (d > eps) {
          if (x < minX) minX = x;
          if (y < minY) minY = y;
          if (x > maxX) maxX = x;
          if (y > maxY) maxY = y;
        }
        at += 4;
      }
    }
  };
  for (const f of refFrames) scan(f);
  for (const f of oursFrames) scan(f);

  if (maxX < minX || maxY < minY) {
    return { x: 0, y: 0, width: w, height: h, bgRgb: bg, coverageFraction: 1 };
  }
  const x0 = Math.max(0, minX - pad);
  const y0 = Math.max(0, minY - pad);
  const x1 = Math.min(w, maxX + pad + 1);
  const y1 = Math.min(h, maxY + pad + 1);
  const rw = Math.max(16, x1 - x0);
  const rh = Math.max(16, y1 - y0);
  return {
    x: x0,
    y: y0,
    width: rw,
    height: rh,
    bgRgb: bg,
    coverageFraction: Number(((rw * rh) / (w * h)).toFixed(4)),
  };
}

/**
 * Extract the foreground silhouette & brightness/color envelope of ONE frame.
 * Used to track animated height/width/area growth, centroid drift, and glow flash intensity!
 */
export function analyzeFrameShape(img, bgRgb = null, eps = 12) {
  const bg = bgRgb ?? sampleBackgroundRgb(img);
  const { width: w, height: h, rgba } = img;
  let minX = w, minY = h, maxX = -1, maxY = -1;
  let areaPx = 0;
  let sumX = 0, sumY = 0;
  let sumR = 0, sumG = 0, sumB = 0;
  let sumLuma = 0, peakLuma = 0;

  for (let y = 0; y < h; y++) {
    let at = y * w * 4;
    for (let x = 0; x < w; x++) {
      const r = rgba[at], g = rgba[at + 1], b = rgba[at + 2];
      const d = Math.max(Math.abs(r - bg[0]), Math.abs(g - bg[1]), Math.abs(b - bg[2]));
      if (d > eps) {
        areaPx++;
        sumX += x;
        sumY += y;
        sumR += r;
        sumG += g;
        sumB += b;
        const luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        sumLuma += luma;
        if (luma > peakLuma) peakLuma = luma;
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
      }
      at += 4;
    }
  }
  const bbox = maxX >= minX ? [minX, minY, maxX - minX + 1, maxY - minY + 1] : [0, 0, 0, 0];
  return {
    areaPx,
    bbox,
    width: bbox[2],
    height: bbox[3],
    centroid: areaPx > 0 ? [Number((sumX / areaPx).toFixed(1)), Number((sumY / areaPx).toFixed(1))] : [0, 0],
    meanLuma: areaPx > 0 ? Number((sumLuma / areaPx).toFixed(2)) : 0,
    peakLuma: Number(peakLuma.toFixed(1)),
    meanRgb: areaPx > 0
      ? [Number((sumR / areaPx).toFixed(1)), Number((sumG / areaPx).toFixed(1)), Number((sumB / areaPx).toFixed(1))]
      : [bg[0], bg[1], bg[2]],
  };
}

/** Compute structural similarity (8x8 luma SSIM) between two equal-sized RGBA buffers. */
export function computeSsim(rgbaA, rgbaB, width, height) {
  const block = 8;
  const C1 = (0.01 * 255) ** 2;
  const C2 = (0.03 * 255) ** 2;
  let sum = 0;
  let count = 0;
  for (let by = 0; by + block <= height; by += block) {
    for (let bx = 0; bx + block <= width; bx += block) {
      let muA = 0, muB = 0;
      const n = block * block;
      for (let y = 0; y < block; y++) {
        let at = ((by + y) * width + bx) * 4;
        for (let x = 0; x < block; x++) {
          muA += 0.2126 * rgbaA[at] + 0.7152 * rgbaA[at + 1] + 0.0722 * rgbaA[at + 2];
          muB += 0.2126 * rgbaB[at] + 0.7152 * rgbaB[at + 1] + 0.0722 * rgbaB[at + 2];
          at += 4;
        }
      }
      muA /= n;
      muB /= n;
      let varA = 0, varB = 0, cov = 0;
      for (let y = 0; y < block; y++) {
        let at = ((by + y) * width + bx) * 4;
        for (let x = 0; x < block; x++) {
          const la = (0.2126 * rgbaA[at] + 0.7152 * rgbaA[at + 1] + 0.0722 * rgbaA[at + 2]) - muA;
          const lb = (0.2126 * rgbaB[at] + 0.7152 * rgbaB[at + 1] + 0.0722 * rgbaB[at + 2]) - muB;
          varA += la * la;
          varB += lb * lb;
          cov += la * lb;
          at += 4;
        }
      }
      varA /= n - 1;
      varB /= n - 1;
      cov /= n - 1;
      const num = (2 * muA * muB + C1) * (2 * cov + C2);
      const den = (muA * muA + muB * muB + C1) * (varA + varB + C2);
      sum += den > 0 ? num / den : 1;
      count++;
    }
  }
  return count > 0 ? sum / count : 1;
}

/**
 * Strict dark-aware perceptual comparison between two RGBA images (auto-resizing `b` to `a` if needed).
 * - Low-luma dark-glass pixels (< 48) receive 1.5x perceptual sensitivity so dark-mode gray vs jet-black
 *   differences NEVER hide behind a coarse threshold.
 * - Produces a **Color-Signed Amplified Diff Heatmap**:
 *     ORANGE / YELLOW = OURS is brighter than REF
 *     CYAN   / BLUE   = OURS is darker than REF
 *     MAGENTA         = Hue / RGB balance shift
 * - Reports signed `lumaBias`, signed `rgbBias`, and `p95Delta` on active non-background pixels!
 */
export function compareRgba(imgA, imgB, threshold = 6, bgRgb = null) {
  const b = imgA.width === imgB.width && imgA.height === imgB.height
    ? imgB
    : resizeRgba(imgB, imgA.width, imgA.height);
  const w = imgA.width;
  const h = imgA.height;
  const aBuf = imgA.rgba;
  const bBuf = b.rgba;
  const bg = bgRgb ?? sampleBackgroundRgb(imgA);
  const heat = Buffer.alloc(w * h * 4);

  let changedPixels = 0;
  let totalAbs = 0;
  let totalSq = 0;
  let maxDelta = 0;
  let minX = w, minY = h, maxX = -1, maxY = -1;

  // Track signed brightness & color bias across active pixels (not equal to empty background on both).
  let activeCount = 0;
  let sumSignedLuma = 0;
  let sumSignedR = 0, sumSignedG = 0, sumSignedB = 0;
  let sumActiveAbs = 0;
  const hist = new Uint32Array(256);

  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const at = (y * w + x) * 4;
      const ar = aBuf[at], ag = aBuf[at + 1], ab = aBuf[at + 2];
      const br = bBuf[at], bgc = bBuf[at + 1], bb = bBuf[at + 2];
      const sr = br - ar;
      const sg = bgc - ag;
      const sb = bb - ab;
      const dr = Math.abs(sr);
      const dg = Math.abs(sg);
      const db = Math.abs(sb);
      const m = Math.max(dr, dg, db);
      const lumaA = 0.2126 * ar + 0.7152 * ag + 0.0722 * ab;
      const lumaB = 0.2126 * br + 0.7152 * bgc + 0.0722 * bb;
      const dLuma = lumaB - lumaA;

      totalAbs += dr + dg + db;
      totalSq += dr * dr + dg * dg + db * db;
      if (m > maxDelta) maxDelta = m;
      hist[m]++;

      const isActive =
        Math.max(Math.abs(ar - bg[0]), Math.abs(ag - bg[1]), Math.abs(ab - bg[2])) > 6 ||
        Math.max(Math.abs(br - bg[0]), Math.abs(bgc - bg[1]), Math.abs(bb - bg[2])) > 6;
      if (isActive) {
        activeCount++;
        sumSignedLuma += dLuma;
        sumSignedR += sr;
        sumSignedG += sg;
        sumSignedB += sb;
        sumActiveAbs += (dr + dg + db) / 3;
      }

      // Dark-aware perceptual boost: in dark UI (< 48 luma), human vision notices smaller gray steps!
      const darkBoost = Math.min(lumaA, lumaB) < 48 ? 1.5 : 1.0;
      const effectiveDelta = m * darkBoost;

      if (effectiveDelta > threshold) {
        changedPixels++;
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;

        // 5x amplified intensity for immediate visual diagnosis on dark glass.
        const amp = Math.min(1, (effectiveDelta - threshold) / Math.max(1, 56 - threshold));
        // Detect chroma/hue shift vs pure brightness shift.
        const avgSigned = (sr + sg + sb) / 3;
        const chromaSpread = Math.max(Math.abs(sr - avgSigned), Math.abs(sg - avgSigned), Math.abs(sb - avgSigned));
        if (chromaSpread > Math.max(8, Math.abs(dLuma) * 0.75)) {
          // MAGENTA: hue / tint color shift.
          heat[at] = Math.round(180 + 75 * amp);
          heat[at + 1] = Math.round(45 + 35 * (1 - amp));
          heat[at + 2] = Math.round(215 + 40 * amp);
        } else if (dLuma >= 0) {
          // ORANGE -> HOT YELLOW: OURS is BRIGHTER than REF.
          heat[at] = 255;
          heat[at + 1] = Math.round(115 + 135 * amp);
          heat[at + 2] = Math.round(20 + 70 * amp * amp);
        } else {
          // DEEP BLUE -> BRIGHT CYAN: OURS is DARKER than REF.
          heat[at] = Math.round(20 + 60 * amp);
          heat[at + 1] = Math.round(145 + 110 * amp);
          heat[at + 2] = 255;
        }
        heat[at + 3] = 255;
      } else {
        // Dimmed grayscale context of reference so spatial alignment of diffs is crystal clear.
        const luma = Math.round(lumaA * 0.28);
        heat[at] = luma;
        heat[at + 1] = luma;
        heat[at + 2] = luma + 4;
        heat[at + 3] = 255;
      }
    }
  }

  const totalPixels = w * h;
  const meanAbsChannelDelta = totalAbs / (totalPixels * 3);
  const mse = totalSq / (totalPixels * 3);
  const rmse = Math.sqrt(mse);
  const psnr = mse <= 1e-6 ? 99.0 : 20 * Math.log10(255 / rmse);
  const ssim = computeSsim(aBuf, bBuf, w, h);
  const diffBbox = maxX >= minX ? [minX, minY, maxX - minX + 1, maxY - minY + 1] : null;

  // 95th percentile max-channel delta across the image.
  const target95 = Math.floor(totalPixels * 0.95);
  let acc = 0;
  let p95Delta = 0;
  for (let v = 0; v < 256; v++) {
    acc += hist[v];
    if (acc >= target95) {
      p95Delta = v;
      break;
    }
  }

  return {
    width: w,
    height: h,
    resized: imgA.width !== imgB.width || imgA.height !== imgB.height,
    threshold,
    changedPixels,
    totalPixels,
    changedFraction: changedPixels / totalPixels,
    changedPct: (changedPixels / totalPixels) * 100,
    meanAbsChannelDelta,
    activeMae: activeCount > 0 ? sumActiveAbs / activeCount : 0,
    lumaBias: activeCount > 0 ? sumSignedLuma / activeCount : 0,
    rgbBias: activeCount > 0
      ? [sumSignedR / activeCount, sumSignedG / activeCount, sumSignedB / activeCount]
      : [0, 0, 0],
    rmse,
    psnr,
    ssim,
    p95Delta,
    maxDelta,
    diffBbox,
    heatmap: { width: w, height: h, rgba: heat },
  };
}

/**
 * Analyze frame-to-frame motion across a sequence of RGBA frames.
 * Extracts active motion window, peak velocity frame, settle frame, and motion curve.
 */
export function analyzeMotion(frames, timestampsMs = null, threshold = 6) {
  if (!frames.length) {
    return { frameCount: 0, perFrame: [], firstMotionFrame: -1, peakMotionFrame: -1, settleFrame: -1, activeDurationMs: 0, curve: [] };
  }
  const perFrame = [];
  let maxMae = 0;
  for (let i = 0; i < frames.length; i++) {
    const tMs = timestampsMs ? timestampsMs[i] : i * 33.33;
    if (i === 0) {
      perFrame.push({ index: 0, timeMs: tMs, deltaFromPrevMae: 0, changedFromPrevPct: 0, deltaFromFirstMae: 0, changedFromFirstPct: 0, motionBbox: null });
      continue;
    }
    const prev = compareRgba(frames[i - 1], frames[i], threshold);
    const first = compareRgba(frames[0], frames[i], threshold);
    if (prev.meanAbsChannelDelta > maxMae) maxMae = prev.meanAbsChannelDelta;
    perFrame.push({
      index: i,
      timeMs: tMs,
      deltaFromPrevMae: Number(prev.meanAbsChannelDelta.toFixed(4)),
      changedFromPrevPct: Number(prev.changedPct.toFixed(4)),
      deltaFromFirstMae: Number(first.meanAbsChannelDelta.toFixed(4)),
      changedFromFirstPct: Number(first.changedPct.toFixed(4)),
      motionBbox: prev.diffBbox,
    });
  }
  const activeEps = Math.max(0.05, maxMae * 0.04);
  const firstMotionFrame = perFrame.findIndex((f, i) => i > 0 && f.deltaFromPrevMae >= activeEps);
  let peakMotionFrame = -1;
  let peakVal = -1;
  let lastActiveFrame = -1;
  for (let i = 1; i < perFrame.length; i++) {
    if (perFrame[i].deltaFromPrevMae > peakVal) {
      peakVal = perFrame[i].deltaFromPrevMae;
      peakMotionFrame = i;
    }
    if (perFrame[i].deltaFromPrevMae >= activeEps) lastActiveFrame = i;
  }
  const settleFrame = lastActiveFrame >= 0 ? Math.min(frames.length - 1, lastActiveFrame + 1) : -1;
  const activeDurationMs = firstMotionFrame >= 0 && settleFrame >= firstMotionFrame
    ? perFrame[settleFrame].timeMs - perFrame[firstMotionFrame].timeMs
    : 0;
  const curve = perFrame.map((f) => (maxMae > 1e-6 ? Number((f.deltaFromPrevMae / maxMae).toFixed(4)) : 0));
  return {
    frameCount: frames.length,
    maxStepMae: Number(maxMae.toFixed(4)),
    firstMotionFrame,
    peakMotionFrame,
    settleFrame,
    activeDurationMs: Number(activeDurationMs.toFixed(1)),
    curve,
    perFrame,
  };
}

/** Compare two numeric curves (Pearson correlation + best frame lag). */
export function correlateMotionCurves(curveA, curveB, maxLag = 6) {
  const n = Math.min(curveA.length, curveB.length);
  if (n < 3) return { correlation: 1, bestLagFrames: 0, bestLagCorrelation: 1 };
  const pearson = (lag) => {
    let sa = 0, sb = 0, cnt = 0;
    for (let i = 0; i < n; i++) {
      const j = i + lag;
      if (j < 0 || j >= n) continue;
      sa += curveA[i];
      sb += curveB[j];
      cnt++;
    }
    if (cnt < 2) return 0;
    const ma = sa / cnt, mb = sb / cnt;
    let num = 0, da = 0, db = 0;
    for (let i = 0; i < n; i++) {
      const j = i + lag;
      if (j < 0 || j >= n) continue;
      const xa = curveA[i] - ma;
      const xb = curveB[j] - mb;
      num += xa * xb;
      da += xa * xa;
      db += xb * xb;
    }
    if (da <= 1e-9 && db <= 1e-9) return 1;
    if (da <= 1e-9 || db <= 1e-9) return 0;
    return num / Math.sqrt(da * db);
  };
  const zeroLag = pearson(0);
  let bestLag = 0;
  let bestCorr = zeroLag;
  for (let lag = -maxLag; lag <= maxLag; lag++) {
    const c = pearson(lag);
    if (c > bestCorr + 1e-4) {
      bestCorr = c;
      bestLag = lag;
    }
  }
  return {
    correlation: Number(zeroLag.toFixed(4)),
    bestLagFrames: bestLag,
    bestLagCorrelation: Number(bestCorr.toFixed(4)),
  };
}

/** Stitch RGBA frames into one single sprite sheet PNG. */
export function buildSprite(frames, options = {}) {
  if (!frames.length) throw new Error("buildSprite requires at least one frame");
  const fw = frames[0].width;
  const fh = frames[0].height;
  const cols = Math.min(frames.length, Math.max(1, options.cols ?? 8));
  const rows = Math.ceil(frames.length / cols);
  const raw = Boolean(options.raw);
  const pad = raw ? 0 : (options.pad ?? 4);
  const fontScale = !raw && fw >= 340 ? 2 : 1;
  const headerH = raw ? 0 : (options.headerHeight ?? (fontScale === 2 ? 26 : 18));
  const cellW = fw + pad * 2;
  const cellH = fh + headerH + pad * 2;
  const width = cols * cellW;
  const height = rows * cellH;
  const rgba = Buffer.alloc(width * height * 4);
  fillRectRgba(rgba, width, height, 0, 0, width, height, raw ? [0, 0, 0, 255] : [13, 14, 18, 255]);

  for (let i = 0; i < frames.length; i++) {
    const col = i % cols;
    const row = Math.floor(i / cols);
    const ox = col * cellW;
    const oy = row * cellH;
    const f = frames[i].width === fw && frames[i].height === fh ? frames[i] : resizeRgba(frames[i], fw, fh);
    if (!raw) {
      fillRectRgba(rgba, width, height, ox + pad, oy + pad, fw, headerH, [24, 26, 32, 255]);
      const label = options.labels?.[i] ?? `#${String(i).padStart(2, "0")}`;
      drawTextRgba(rgba, width, height, ox + pad + 6, oy + pad + Math.floor((headerH - 7 * fontScale) / 2), label, [225, 232, 242, 255], fontScale);
      fillRectRgba(rgba, width, height, ox, oy, cellW, 1, [38, 41, 50, 255]);
      fillRectRgba(rgba, width, height, ox, oy, 1, cellH, [38, 41, 50, 255]);
    }
    blitRgba(rgba, width, height, f.rgba, fw, fh, ox + pad, oy + pad + headerH);
  }
  return {
    png: encodePng(width, height, rgba),
    width,
    height,
    cols,
    rows,
    frameWidth: fw,
    frameHeight: fh,
    cellWidth: cellW,
    cellHeight: cellH,
    headerHeight: headerH,
    pad,
  };
}

/**
 * Stitch REF, OURS, and Color-Signed DIFF into ONE unified comparison sprite sheet
 * with legend bar + crisp ROI diff % / luma bias / SSIM headers.
 */
export function buildCombinedSprite(refFrames, oursFrames, diffFrames, frameMetrics, timestampsMs, options = {}) {
  const count = Math.min(refFrames.length, oursFrames.length, diffFrames.length);
  if (count === 0) throw new Error("buildCombinedSprite requires at least one frame");
  const fw = refFrames[0].width;
  const fh = refFrames[0].height;
  const cols = Math.min(count, Math.max(1, options.cols ?? 6));
  const strips = Math.ceil(count / cols);
  const pad = 4;
  const fontScale = fw >= 260 ? 2 : 1;
  const headerH = fontScale === 2 ? 28 : 20;
  const legendH = fontScale === 2 ? 26 : 18;
  const gutterW = fontScale === 2 ? 72 : 46;
  const cellW = fw + pad * 2;
  const rowH = fh + pad * 2;
  const stripH = headerH + rowH * 3 + 8;
  const width = gutterW + cols * cellW;
  const height = legendH + strips * stripH;
  const rgba = Buffer.alloc(width * height * 4);
  fillRectRgba(rgba, width, height, 0, 0, width, height, [10, 11, 14, 255]);

  // Top color-signed diff legend bar.
  fillRectRgba(rgba, width, height, 0, 0, width, legendH, [18, 20, 26, 255]);
  const ly = Math.floor((legendH - 7 * fontScale) / 2);
  drawTextRgba(rgba, width, height, 10, ly, "DIFF KEY:", [180, 190, 205, 255], fontScale);
  const stepX = 6 * fontScale;
  drawTextRgba(rgba, width, height, 10 + 10 * stepX, ly, "ORANGE=OURS BRIGHTER", [255, 190, 60, 255], fontScale);
  drawTextRgba(rgba, width, height, 10 + 32 * stepX, ly, "CYAN=OURS DARKER", [70, 210, 255, 255], fontScale);
  drawTextRgba(rgba, width, height, 10 + 50 * stepX, ly, "MAGENTA=HUE SHIFT", [235, 90, 255, 255], fontScale);

  const bandLabels = [
    ["REF", [130, 195, 255, 255]],
    ["OURS", [120, 240, 170, 255]],
    ["DIFF", [255, 130, 150, 255]],
  ];

  for (let s = 0; s < strips; s++) {
    const sy = legendH + s * stripH;
    fillRectRgba(rgba, width, height, 0, sy, width, headerH, [20, 22, 28, 255]);
    for (let r = 0; r < 3; r++) {
      const ry = sy + headerH + r * rowH;
      fillRectRgba(rgba, width, height, 0, ry, gutterW - 1, rowH, [16, 18, 23, 255]);
      drawTextRgba(rgba, width, height, 10, ry + Math.floor((rowH - 7 * fontScale) / 2), bandLabels[r][0], bandLabels[r][1], fontScale);
    }
    for (let c = 0; c < cols; c++) {
      const idx = s * cols + c;
      if (idx >= count) break;
      const cx = gutterW + c * cellW;
      const m = frameMetrics[idx];
      const tSec = ((timestampsMs?.[idx] ?? 0) / 1000).toFixed(2);
      const pctVal = m ? (m.roiChangedPct ?? m.changedPct) : 0;
      const ssimVal = m ? (m.roiSsim ?? m.ssim) : 1;
      const lBias = m ? (m.roiLumaBias ?? m.lumaBias ?? 0) : 0;
      const lStr = Math.abs(lBias) >= 0.8 ? ` L${lBias > 0 ? "+" : ""}${lBias.toFixed(0)}` : "";
      const hdrColor = m && m.overTolerance ? [255, 120, 130, 255] : [180, 235, 195, 255];
      drawTextRgba(
        rgba,
        width,
        height,
        cx + pad + 4,
        sy + Math.floor((headerH - 7 * fontScale) / 2),
        `#${String(idx).padStart(2, "0")} ${tSec}S ${pctVal.toFixed(1)}%${lStr} S:${ssimVal.toFixed(2)}`,
        hdrColor,
        fontScale,
      );

      const triplet = [refFrames[idx], oursFrames[idx], diffFrames[idx]];
      for (let r = 0; r < 3; r++) {
        const img = triplet[r].width === fw && triplet[r].height === fh ? triplet[r] : resizeRgba(triplet[r], fw, fh);
        blitRgba(rgba, width, height, img.rgba, fw, fh, cx + pad, sy + headerH + r * rowH + pad);
      }
      fillRectRgba(rgba, width, height, cx, sy, 1, stripH - 8, [34, 37, 46, 255]);
    }
    fillRectRgba(rgba, width, height, 0, sy + stripH - 4, width, 2, [42, 46, 58, 255]);
  }
  return { png: encodePng(width, height, rgba), width, height, cols, strips, frameWidth: fw, frameHeight: fh };
}

/** Slice a raw sprite PNG (`sprite-raw.png`) back into individual RGBA frames using `frames.json` metadata. */
export function sliceSprite(spritePngBuffer, meta) {
  const sheet = decodePng(spritePngBuffer);
  const { frameWidth: fw, frameHeight: fh, cols, frameCount } = meta;
  const pad = meta.pad ?? 0;
  const headerH = meta.headerHeight ?? 0;
  const cellW = meta.cellWidth ?? (fw + pad * 2);
  const cellH = meta.cellHeight ?? (fh + headerH + pad * 2);
  const frames = [];
  for (let i = 0; i < frameCount; i++) {
    const col = i % cols;
    const row = Math.floor(i / cols);
    const ox = col * cellW + pad;
    const oy = row * cellH + pad + headerH;
    const rgba = Buffer.alloc(fw * fh * 4);
    for (let y = 0; y < fh; y++) {
      const srcOff = ((oy + y) * sheet.width + ox) * 4;
      sheet.rgba.copy(rgba, y * fw * 4, srcOff, srcOff + fw * 4);
    }
    frames.push({ width: fw, height: fh, rgba });
  }
  return frames;
}
