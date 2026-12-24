// Video -> frame-by-frame animation sprite extractor using ffmpeg & ffprobe.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  analyzeMotion,
  buildSprite,
  decodePng,
  encodePng,
  resizeRgba,
} from "./image.mjs";

function parseRationalFps(raw) {
  if (!raw || typeof raw !== "string") return 30;
  const parts = raw.split("/");
  if (parts.length === 2) {
    const num = Number(parts[0]);
    const den = Number(parts[1]);
    if (Number.isFinite(num) && Number.isFinite(den) && den > 0) return num / den;
  }
  const n = Number(raw);
  return Number.isFinite(n) && n > 0 ? n : 30;
}

/** Probe a video file using ffprobe to inspect dimensions, fps, and duration. */
export function probeVideo(videoPath) {
  const absPath = path.resolve(videoPath);
  if (!fs.existsSync(absPath)) {
    throw new Error(`Video file not found: ${absPath}`);
  }
  const stdout = execFileSync(
    "ffprobe",
    [
      "-v", "error",
      "-select_streams", "v:0",
      "-show_entries", "stream=width,height,r_frame_rate,avg_frame_rate,nb_frames,duration,codec_name:format=duration,size",
      "-of", "json",
      absPath,
    ],
    { encoding: "utf8", maxBuffer: 8 * 1024 * 1024 },
  );
  const parsed = JSON.parse(stdout);
  const stream = parsed.streams?.[0];
  if (!stream) throw new Error(`No video stream found in ${absPath}`);
  const fps = parseRationalFps(stream.avg_frame_rate !== "0/0" ? stream.avg_frame_rate : stream.r_frame_rate);
  const durationSec = Number(stream.duration ?? parsed.format?.duration ?? 0) || 0;
  const nbFrames = Number(stream.nb_frames) || Math.round(durationSec * fps);
  return {
    path: absPath,
    codec: stream.codec_name ?? "unknown",
    width: Number(stream.width),
    height: Number(stream.height),
    fps: Number(fps.toFixed(3)),
    durationSec: Number(durationSec.toFixed(3)),
    estimatedFrames: nbFrames,
  };
}

function formatCropFilter(crop) {
  if (!crop) return null;
  if (typeof crop === "string") {
    // Accept either "w:h:x:y" or "x,y,w,h".
    if (crop.includes(":")) return `crop=${crop}`;
    const [x, y, w, h] = crop.split(",").map(Number);
    if ([x, y, w, h].every(Number.isFinite)) return `crop=${w}:${h}:${x}:${y}`;
    throw new Error(`Invalid crop specification "${crop}" (use "x,y,w,h" or "w:h:x:y")`);
  }
  const { x = 0, y = 0, w, width, h, height } = crop;
  const cw = w ?? width;
  const ch = h ?? height;
  if (!Number.isFinite(cw) || !Number.isFinite(ch)) {
    throw new Error("Crop object must include numeric width/w and height/h");
  }
  return `crop=${Math.round(cw)}:${Math.round(ch)}:${Math.round(x)}:${Math.round(y)}`;
}

/**
 * Extract frames from a video file, detect animation motion span, and stitch
 * everything into ONE sprite sheet (`sprite.png` + `sprite-raw.png` + `frames.json`).
 */
export function extractVideoSprite(videoPath, options = {}) {
  const probe = probeVideo(videoPath);
  const fps = Number(options.fps ?? Math.min(30, Math.max(1, Math.round(probe.fps))));
  const startSec = options.startSec != null ? Math.max(0, Number(options.startSec)) : null;
  const durationSec = options.durationSec != null ? Math.max(0.01, Number(options.durationSec)) : null;
  const maxFrames = Math.max(1, Number(options.maxFrames ?? 120));
  const cols = Math.max(1, Number(options.cols ?? 8));
  const autoTrim = Boolean(options.autoTrim);
  const trimPad = Math.max(0, Number(options.trimPad ?? 2));
  const motionThreshold = Number(options.motionThreshold ?? 8);
  const scaleWidth = options.scaleWidth ? Math.max(16, Math.round(Number(options.scaleWidth))) : null;
  const keepFrames = Boolean(options.keepFrames);
  const outDir = options.outDir ? path.resolve(options.outDir) : null;

  const tempDir = fs.mkdtempSync(path.join(os.tmpdir(), "bhoo-parity-vid-"));
  const framePattern = path.join(tempDir, "frame-%05d.png");

  try {
    const args = ["-v", "error", "-y"];
    if (startSec != null && startSec > 0) {
      args.push("-ss", String(startSec));
    }
    args.push("-i", probe.path);
    if (durationSec != null) {
      args.push("-t", String(durationSec));
    }
    const filters = [`fps=${fps}`];
    const cropFilter = formatCropFilter(options.crop);
    if (cropFilter) filters.push(cropFilter);
    if (scaleWidth) filters.push(`scale=${scaleWidth}:-2:flags=lanczos`);
    args.push("-vf", filters.join(","));
    args.push("-frames:v", String(maxFrames));
    args.push(framePattern);

    execFileSync("ffmpeg", args, { stdio: ["ignore", "pipe", "pipe"] });

    const files = fs
      .readdirSync(tempDir)
      .filter((f) => f.endsWith(".png"))
      .sort();
    if (!files.length) {
      throw new Error(`ffmpeg extracted 0 frames from ${probe.path}`);
    }

    const baseOffsetMs = (startSec ?? 0) * 1000;
    let frames = files.map((file) => decodePng(fs.readFileSync(path.join(tempDir, file))));
    let timestampsMs = files.map((_, idx) => Number((baseOffsetMs + (idx * 1000) / fps).toFixed(1)));

    // Normalize consistent frame dimensions just in case.
    const targetW = frames[0].width;
    const targetH = frames[0].height;
    frames = frames.map((f) =>
      f.width === targetW && f.height === targetH ? f : resizeRgba(f, targetW, targetH),
    );

    let motion = analyzeMotion(frames, timestampsMs, motionThreshold);
    let trimmedRange = null;
    if (autoTrim && motion.firstMotionFrame >= 0 && motion.settleFrame >= motion.firstMotionFrame) {
      const lo = Math.max(0, motion.firstMotionFrame - trimPad);
      const hi = Math.min(frames.length - 1, motion.settleFrame + trimPad);
      if (hi - lo + 1 < frames.length) {
        trimmedRange = { startFrame: lo, endFrame: hi, originalFrameCount: frames.length };
        frames = frames.slice(lo, hi + 1);
        timestampsMs = timestampsMs.slice(lo, hi + 1);
        motion = analyzeMotion(frames, timestampsMs, motionThreshold);
      }
    }

    const labels = frames.map((_, i) => {
      const tSec = ((timestampsMs[i] - timestampsMs[0]) / 1000).toFixed(2);
      const tag = i === motion.peakMotionFrame
        ? " PEAK"
        : i === motion.firstMotionFrame
          ? " START"
          : i === motion.settleFrame
            ? " SETTLE"
            : "";
      return `#${String(i).padStart(2, "0")} ${tSec}S${tag}`;
    });

    const labeled = buildSprite(frames, { cols, labels, raw: false });
    const raw = buildSprite(frames, { cols, raw: true });

    const meta = {
      kind: "video-sprite",
      createdAt: new Date().toISOString(),
      source: {
        type: "video",
        path: probe.path,
        probe,
        crop: options.crop ?? null,
        startSec: startSec ?? 0,
        durationSec,
      },
      fps,
      frameCount: frames.length,
      frameWidth: targetW,
      frameHeight: targetH,
      cols: raw.cols,
      rows: raw.rows,
      pad: raw.pad,
      headerHeight: raw.headerHeight,
      cellWidth: raw.cellWidth,
      cellHeight: raw.cellHeight,
      labeledSprite: {
        file: "sprite.png",
        width: labeled.width,
        height: labeled.height,
        cols: labeled.cols,
        rows: labeled.rows,
        pad: labeled.pad,
        headerHeight: labeled.headerHeight,
        cellWidth: labeled.cellWidth,
        cellHeight: labeled.cellHeight,
      },
      rawSprite: {
        file: "sprite-raw.png",
        width: raw.width,
        height: raw.height,
        cols: raw.cols,
        rows: raw.rows,
      },
      timestampsMs,
      events: [],
      trimmedRange,
      motion,
    };

    let spritePath = null;
    let rawSpritePath = null;
    let metaPath = null;
    let inspectorPath = null;

    if (outDir && options.writeFiles !== false) {
      fs.mkdirSync(outDir, { recursive: true });
      spritePath = path.join(outDir, "sprite.png");
      rawSpritePath = path.join(outDir, "sprite-raw.png");
      metaPath = path.join(outDir, "frames.json");
      fs.writeFileSync(spritePath, labeled.png);
      fs.writeFileSync(rawSpritePath, raw.png);
      fs.writeFileSync(metaPath, JSON.stringify(meta, null, 2));

      if (keepFrames) {
        const framesSubdir = path.join(outDir, "frames");
        fs.mkdirSync(framesSubdir, { recursive: true });
        for (let i = 0; i < frames.length; i++) {
          const f = frames[i];
          fs.writeFileSync(
            path.join(framesSubdir, `frame-${String(i).padStart(4, "0")}.png`),
            encodePng(f.width, f.height, f.rgba),
          );
        }
      }

      if (typeof options.renderInspector === "function") {
        inspectorPath = path.join(outDir, "inspector.html");
        fs.writeFileSync(inspectorPath, options.renderInspector(meta, raw.png));
      }
    }

    return {
      frames,
      timestampsMs,
      events: [],
      stateSnapshots: [],
      consoleErrors: [],
      pageErrors: [],
      meta,
      motion,
      labeledSprite: labeled,
      rawSprite: raw,
      spritePath,
      rawSpritePath,
      metaPath,
      inspectorPath,
    };
  } finally {
    fs.rmSync(tempDir, { recursive: true, force: true });
  }
}
