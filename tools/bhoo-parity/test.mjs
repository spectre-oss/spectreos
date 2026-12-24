#!/usr/bin/env node
// Real end-to-end verification suite for tools/bhoo-parity.
// Exercises image/SSIM/motion math, real ffmpeg video-sprite, real headless Chromium
// WebGL2 web-sprite, REF-vs-OURS frame & interaction compare, video-vs-sprite compare,
// and background file-watch auto-rerun.
import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import {
  analyzeFrameShape,
  analyzeMotion,
  buildCombinedSprite,
  buildSprite,
  compareRgba,
  computeActiveRoi,
  correlateMotionCurves,
  cropRgba,
  decodePng,
  fillRectRgba,
  sliceSprite,
} from "./lib/image.mjs";
import { watchParity } from "./lib/watch.mjs";

const CLI = path.resolve(import.meta.dirname, "cli.mjs");
const TMP = fs.mkdtempSync(path.join(os.tmpdir(), "bhoo-parity-test-"));

function makeFrame(w, h, bg, rect) {
  const rgba = Buffer.alloc(w * h * 4);
  fillRectRgba(rgba, w, h, 0, 0, w, h, bg);
  if (rect) fillRectRgba(rgba, w, h, rect.x, rect.y, rect.w, rect.h, rect.color);
  return { width: w, height: h, rgba };
}

async function testImageMath() {
  const a = makeFrame(64, 48, [12, 12, 16, 255], { x: 10, y: 10, w: 20, h: 20, color: [240, 240, 250, 255] });
  const b = makeFrame(64, 48, [12, 12, 16, 255], { x: 18, y: 10, w: 20, h: 20, color: [240, 240, 250, 255] });

  const same = compareRgba(a, a, 16);
  assert.equal(same.changedPixels, 0);
  assert.equal(same.ssim, 1);
  assert.equal(same.psnr, 99);

  const diff = compareRgba(a, b, 16);
  assert.ok(diff.changedPixels > 0, "Shifted box must report changed pixels");
  assert.ok(diff.ssim < 0.95, "Shifted box SSIM must be < 0.95");
  assert.deepEqual(diff.diffBbox, [10, 10, 28, 20]);

  // Verify dark-mode subtle color-shift detection (thr=6 with 1.5x low-luma boost) & signed bias.
  const darkRef = makeFrame(64, 48, [10, 10, 10, 255], { x: 16, y: 12, w: 24, h: 20, color: [18, 18, 18, 255] });
  const darkOurs = makeFrame(64, 48, [10, 10, 10, 255], { x: 16, y: 12, w: 24, h: 20, color: [24, 25, 30, 255] });
  const darkDiff = compareRgba(darkRef, darkOurs, 6);
  assert.ok(darkDiff.changedPixels >= 400, `Dark tint mismatch must be caught, got ${darkDiff.changedPixels}`);
  assert.ok(darkDiff.lumaBias > 4, `Expected positive lumaBias for brighter OURS, got ${darkDiff.lumaBias}`);
  assert.ok(darkDiff.rgbBias[2] > darkDiff.rgbBias[0], "Blue channel shift must show in rgbBias");

  // Verify auto-ROI crops away surrounding empty background & shape tracker measures exact box height.
  const roi = computeActiveRoi([darkRef], [darkOurs], { pad: 4 });
  assert.ok(roi.width < 64 && roi.height < 48, `Expected tight ROI < 64x48, got ${roi.width}x${roi.height}`);
  const croppedRef = cropRgba(darkRef, roi);
  const shape = analyzeFrameShape(croppedRef, roi.bgRgb, 4);
  assert.equal(shape.width, 24);
  assert.equal(shape.height, 20);
  assert.equal(shape.areaPx, 480);

  const seq = [0, 0, 4, 12, 20, 26, 26, 26].map((x) =>
    makeFrame(64, 48, [10, 10, 14, 255], { x, y: 12, w: 16, h: 16, color: [90, 230, 150, 255] }),
  );
  const ts = seq.map((_, i) => i * 50);
  const raw = buildSprite(seq, { cols: 4, raw: true });
  const sliced = sliceSprite(raw.png, {
    frameWidth: 64,
    frameHeight: 48,
    cols: 4,
    frameCount: seq.length,
  });
  assert.equal(sliced.length, seq.length);
  for (let i = 0; i < seq.length; i++) {
    assert.equal(compareRgba(seq[i], sliced[i], 0).changedPixels, 0, `Roundtrip frame ${i} mismatch`);
  }

  const mot = analyzeMotion(seq, ts, 8);
  assert.equal(mot.firstMotionFrame, 2);
  assert.ok(mot.peakMotionFrame >= 3 && mot.peakMotionFrame <= 5);
  assert.equal(mot.settleFrame, 6);

  // Shifted curve by 2 frames should be detected with lag = 2.
  const shiftedCurve = [0, 0, ...mot.curve.slice(0, mot.curve.length - 2)];
  const corr = correlateMotionCurves(mot.curve, shiftedCurve, 4);
  assert.equal(corr.bestLagFrames, 2);
  assert.ok(corr.bestLagCorrelation > 0.95);

  const combined = buildCombinedSprite(seq, seq, seq, seq.map(() => ({ changedPct: 0, ssim: 1, overTolerance: false })), ts, { cols: 4 });
  const dec = decodePng(combined.png);
  assert.equal(dec.width, combined.width);
  assert.equal(dec.height, combined.height);
  console.log("PASS 1/5: image, SSIM, sprite stitch/slice & motion-curve math");
}

async function testVideoSprite() {
  const videoPath = path.join(TMP, "anim.mp4");
  // Generate a real 1.2s MP4: static 0..0.3s, animated box 0.3..0.85s, static 0.85..1.2s.
  execFileSync(
    "ffmpeg",
    [
      "-v", "error", "-y",
      "-f", "lavfi",
      "-i", "color=c=0x101218:s=160x120:d=1.2:r=20",
      "-f", "lavfi",
      "-i", "color=c=0x38bdf8:s=40x40:d=1.2:r=20",
      "-filter_complex",
      "[0:v][1:v]overlay=x='if(lt(t,0.3),16,if(gt(t,0.85),104,16+(t-0.3)/0.55*88))':y=36:shortest=1",
      "-c:v", "libx264", "-pix_fmt", "yuv420p",
      videoPath,
    ],
    { stdio: "pipe" },
  );
  assert.ok(fs.existsSync(videoPath));

  const outDir = path.join(TMP, "video-out");
  execFileSync(
    "node",
    [CLI, "video-sprite", videoPath, "--fps", "15", "--auto-trim", "--trim-pad", "1", "--cols", "6", "--out", outDir],
    { stdio: "pipe" },
  );

  for (const file of ["sprite.png", "sprite-raw.png", "frames.json", "inspector.html"]) {
    assert.ok(fs.existsSync(path.join(outDir, file)), `Missing ${file}`);
  }
  const meta = JSON.parse(fs.readFileSync(path.join(outDir, "frames.json"), "utf8"));
  assert.ok(meta.frameCount >= 6 && meta.frameCount <= 16, `Unexpected trimmed frameCount=${meta.frameCount}`);
  assert.ok(meta.trimmedRange, "auto-trim should trim static leading/trailing frames");
  assert.ok(meta.motion.firstMotionFrame >= 1);
  assert.ok(meta.motion.activeDurationMs > 200);

  // Also test video-vs-sprite compare (comparing the same video against its extracted sprite!).
  const cmpDir = path.join(TMP, "video-vs-sprite");
  execFileSync(
    "node",
    [
      CLI, "compare",
      "--ref", videoPath,
      "--ours", outDir,
      "--fps", "15",
      "--align-motion",
      "--max-changed-pct", "5",
      "--min-ssim", "0.95",
      "--strict",
      "--out", cmpDir,
    ],
    { stdio: "pipe" },
  );
  const cmpReport = JSON.parse(fs.readFileSync(path.join(cmpDir, "report.json"), "utf8"));
  assert.equal(cmpReport.passed, true, `video-vs-sprite compare failed: ${JSON.stringify(cmpReport.interaction.checks)}`);
  assert.ok(cmpReport.summary.meanSsim >= 0.97, `Expected high SSIM on self-aligned video, got ${cmpReport.summary.meanSsim}`);
  console.log(`PASS 2/5: ffmpeg video-sprite (${meta.frameCount} trimmed frames) & video-vs-sprite motion-aligned compare (SSIM=${cmpReport.summary.meanSsim})`);
  return { videoPath, outDir };
}

async function testWebSprite() {
  const outDir = path.join(TMP, "web-out");
  execFileSync(
    "node",
    [
      CLI, "web-sprite", "http://127.0.0.1:8787/?theirs=14",
      "--width", "440", "--height", "360", "--fps", "10", "--max-frames", "26",
      "--post-wait-ms", "2100",
      "--actions", "click:label=Pay now",
      "--strict",
      "--out", outDir,
    ],
    { stdio: "pipe" },
  );
  const meta = JSON.parse(fs.readFileSync(path.join(outDir, "frames.json"), "utf8"));
  assert.equal(meta.source.webgl.webgl2, true, "WebGL2 must be enabled in headless Chromium");
  assert.equal(meta.consoleErrors.length, 0);
  assert.equal(meta.pageErrors.length, 0);
  assert.ok(meta.frameCount >= 8, `Expected >=8 frames, got ${meta.frameCount}`);
  assert.ok(meta.motion.maxStepMae > 0.2, `Expected visible animation motion on Sweep, got ${meta.motion.maxStepMae}`);
  const afterText = (meta.stateSnapshots.find((s) => s.tag === "after")?.text ?? []).join(" ");
  assert.ok(afterText.includes("Paid"), `Expected 'Paid' state after clicking Pay now, got: ${afterText}`);
  console.log(`PASS 3/5: headless Chromium WebGL2 web-sprite (${meta.frameCount} frames, renderer=${meta.source.webgl.renderer})`);
  return outDir;
}

async function testWebCompare() {
  const outDir = path.join(TMP, "web-compare");
  execFileSync(
    "node",
    [
      CLI, "compare",
      "--name", "Sweep Pay Now Parity",
      "--ref", "http://127.0.0.1:8787/?theirs=14",
      "--ours", "http://127.0.0.1:8787/?ours=14",
      "--width", "440", "--height", "360", "--fps", "10", "--max-frames", "26",
      "--post-wait-ms", "2100",
      "--actions", "click:label=Pay now",
      "--expect-text", "Paid",
      "--out", outDir,
    ],
    { stdio: "pipe" },
  );
  for (const f of ["combined-sprite.png", "ref-sprite.png", "ours-sprite.png", "diff-sprite.png", "report.json", "comparison.html"]) {
    assert.ok(fs.existsSync(path.join(outDir, f)), `Missing compare artifact ${f}`);
  }
  const rep = JSON.parse(fs.readFileSync(path.join(outDir, "report.json"), "utf8"));
  const byId = Object.fromEntries(rep.interaction.checks.map((c) => [c.id, c]));
  assert.equal(byId.zero_runtime_errors.status, "pass", byId.zero_runtime_errors.detail);
  assert.equal(byId.webgl2_context.status, "pass", byId.webgl2_context.detail);
  assert.equal(byId.interaction_visual_response.status, "pass", byId.interaction_visual_response.detail);
  assert.equal(byId.expected_text_after.status, "pass", byId.expected_text_after.detail);
  console.log(
    `PASS 4/5: REF vs OURS web compare + interaction parity ` +
      `(meanDiff=${rep.summary.meanChangedPct.toFixed(2)}%, SSIM=${rep.summary.meanSsim.toFixed(4)}, ` +
      `motionCorr=${rep.motion.correlation.correlation.toFixed(3)}, Paid transition verified)`,
  );
}

async function testWatchMode(spriteDir) {
  const watchTarget = path.join(TMP, "watched-src");
  fs.mkdirSync(watchTarget, { recursive: true });
  const watchOut = path.join(TMP, "watch-out");

  // Schedule a file touch after initial run starts so watch triggers run #2 automatically!
  const touchTimer = setTimeout(() => {
    fs.writeFileSync(path.join(watchTarget, "shader.glsl"), `// touched at ${Date.now()}\n`);
  }, 900);

  const res = await watchParity(spriteDir, spriteDir, {
    watchPaths: [watchTarget],
    outDir: watchOut,
    debounceMs: 120,
    maxRuns: 2,
    cols: 6,
  });
  clearTimeout(touchTimer);

  assert.equal(res.runs, 2, `Expected 2 watch runs (initial + file change), got ${res.runs}`);
  assert.ok(fs.existsSync(path.join(res.latestDir, "comparison.html")));
  assert.ok(fs.existsSync(path.join(res.latestDir, "combined-sprite.png")));
  const histLines = fs.readFileSync(res.historyPath, "utf8").trim().split("\n");
  assert.equal(histLines.length, 2);
  console.log("PASS 5/5: background watch mode auto-rerun on file change (2 runs logged)");
}

try {
  await testImageMath();
  const { outDir: vidSpriteDir } = await testVideoSprite();
  await testWebSprite();
  await testWebCompare();
  await testWatchMode(vidSpriteDir);
  console.log("\nALL 5/5 bhoo-parity end-to-end tests PASSED!");
} finally {
  fs.rmSync(TMP, { recursive: true, force: true });
}
