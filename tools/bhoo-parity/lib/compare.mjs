// Frame-by-frame, perceptual-color, silhouette-envelope & interaction parity comparator.
// Compares any REF (video file, sprite directory, or website URL) against
// OURS (libbhoo web URL or sprite directory) headlessly with zero black-void dilution.
import fs from "node:fs";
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
  resizeRgba,
  sliceSprite,
} from "./image.mjs";
import { extractVideoSprite } from "./video.mjs";
import { captureWebSprite, launchParityBrowser } from "./browser.mjs";
import { renderComparisonHtml, renderInspectorHtml } from "./viewer.mjs";

const VIDEO_EXTS = new Set([".mp4", ".webm", ".mov", ".mkv", ".avi", ".gif", ".m4v"]);

export function detectSourceKind(source) {
  if (!source) throw new Error("Missing source path or URL");
  if (/^https?:\/\//i.test(source) || /^file:\/\//i.test(source)) return "web";
  const abs = path.resolve(source);
  if (fs.existsSync(abs) && fs.statSync(abs).isDirectory()) return "sprite";
  const ext = path.extname(abs).toLowerCase();
  if (VIDEO_EXTS.has(ext)) return "video";
  if (ext === ".json" && path.basename(abs) === "frames.json") return "sprite";
  throw new Error(`Unsupported source "${source}" (expected URL, video file, or sprite folder)`);
}

export function loadSpriteDir(dirOrMetaPath) {
  const abs = path.resolve(dirOrMetaPath);
  const dir = fs.statSync(abs).isDirectory() ? abs : path.dirname(abs);
  const metaPath = path.join(dir, "frames.json");
  if (!fs.existsSync(metaPath)) throw new Error(`Sprite directory is missing frames.json: ${dir}`);
  const meta = JSON.parse(fs.readFileSync(metaPath, "utf8"));
  const rawFile = path.join(dir, meta.rawSprite?.file ?? "sprite-raw.png");
  if (!fs.existsSync(rawFile)) throw new Error(`Sprite directory is missing raw sprite PNG: ${rawFile}`);
  const frames = sliceSprite(fs.readFileSync(rawFile), meta);
  const timestampsMs = meta.timestampsMs ?? frames.map((_, i) => i * (1000 / (meta.fps || 20)));
  const motion = meta.motion ?? analyzeMotion(frames, timestampsMs, 6);
  return {
    kind: "sprite",
    label: dir,
    frames,
    timestampsMs,
    events: meta.events ?? [],
    stateSnapshots: meta.stateSnapshots ?? [],
    consoleErrors: meta.consoleErrors ?? [],
    pageErrors: meta.pageErrors ?? [],
    failedRequests: meta.failedRequests ?? [],
    webglInfo: meta.source?.webgl ?? null,
    fps: meta.fps ?? 20,
    motion,
    meta,
  };
}

async function acquireSource(source, roleOptions, sharedBrowser) {
  const kind = detectSourceKind(source);
  if (kind === "sprite") return loadSpriteDir(source);
  if (kind === "video") {
    const cap = extractVideoSprite(source, { ...roleOptions, writeFiles: false });
    return { kind: "video", label: path.resolve(source), fps: cap.meta.fps, ...cap };
  }
  const cap = await captureWebSprite(source, {
    ...roleOptions,
    browser: sharedBrowser,
    writeFiles: false,
  });
  return { kind: "web", label: source, fps: cap.meta.fps, ...cap };
}

function alignFramePairs(refCap, oursCap, options = {}) {
  const refFrames = refCap.frames;
  const oursFrames = oursCap.frames;
  const refT = refCap.timestampsMs;
  const oursT = oursCap.timestampsMs;
  const pairs = [];

  if (options.alignMotion) {
    const rStart = refCap.motion?.firstMotionFrame >= 0 ? Math.max(0, refCap.motion.firstMotionFrame - 1) : 0;
    const oStart = oursCap.motion?.firstMotionFrame >= 0 ? Math.max(0, oursCap.motion.firstMotionFrame - 1) : 0;
    const count = Math.min(refFrames.length - rStart, oursFrames.length - oStart);
    for (let i = 0; i < count; i++) {
      const ri = rStart + i;
      const oi = oStart + i;
      pairs.push({
        index: i,
        refIndex: ri,
        oursIndex: oi,
        timeMs: Number(((refT[ri] ?? 0) - (refT[rStart] ?? 0)).toFixed(1)),
        timeSkewMs: Number((((oursT[oi] ?? 0) - (oursT[oStart] ?? 0)) - ((refT[ri] ?? 0) - (refT[rStart] ?? 0))).toFixed(1)),
      });
    }
    return pairs;
  }

  const useTimeAlign = options.alignByTime !== false && refCap.kind === "web" && oursCap.kind === "web";
  if (!useTimeAlign || (refFrames.length === oursFrames.length && refCap.meta?.source?.deterministic && oursCap.meta?.source?.deterministic)) {
    const count = Math.min(refFrames.length, oursFrames.length);
    for (let i = 0; i < count; i++) {
      pairs.push({
        index: i,
        refIndex: i,
        oursIndex: i,
        timeMs: Number(((refT[i] ?? 0) - (refT[0] ?? 0)).toFixed(1)),
        timeSkewMs: Number((((oursT[i] ?? 0) - (oursT[0] ?? 0)) - ((refT[i] ?? 0) - (refT[0] ?? 0))).toFixed(1)),
      });
    }
    return pairs;
  }

  const r0 = refT[0] ?? 0;
  const o0 = oursT[0] ?? 0;
  const refRel = refFrames.map((_, i) => (refT[i] ?? r0) - r0);
  const oursRel = oursFrames.map((_, i) => (oursT[i] ?? o0) - o0);
  const nearest = (arr, target) => {
    let best = 0, bestDist = Infinity;
    for (let k = 0; k < arr.length; k++) {
      const d = Math.abs(arr[k] - target);
      if (d < bestDist) { bestDist = d; best = k; }
    }
    return best;
  };
  if (refFrames.length <= oursFrames.length) {
    for (let i = 0; i < refFrames.length; i++) {
      const t = refRel[i];
      const j = nearest(oursRel, t);
      pairs.push({ index: i, refIndex: i, oursIndex: j, timeMs: Number(t.toFixed(1)), timeSkewMs: Number((oursRel[j] - t).toFixed(1)) });
    }
  } else {
    for (let j = 0; j < oursFrames.length; j++) {
      const t = oursRel[j];
      const i = nearest(refRel, t);
      pairs.push({ index: j, refIndex: i, oursIndex: j, timeMs: Number(t.toFixed(1)), timeSkewMs: Number((t - refRel[i]).toFixed(1)) });
    }
  }
  return pairs;
}

function normalizeTokenSet(snap) {
  if (!snap) return new Set();
  return new Set((snap.text ?? []).map((s) => String(s).trim().toLowerCase()).filter((s) => s.length > 0));
}

function diffStateSnapshots(before, after) {
  const bText = normalizeTokenSet(before);
  const aText = normalizeTokenSet(after);
  const addedText = [...aText].filter((t) => !bText.has(t));
  const removedText = [...bText].filter((t) => !aText.has(t));
  const ctrlSig = (snap) =>
    (snap?.controls ?? [])
      .map((c) => `${c.role}:${(c.label || "").toLowerCase()}:chk=${c.checked}:sel=${c.selected}:exp=${c.expanded}:val=${c.value}`)
      .sort()
      .join("|");
  const controlStateChanged = Boolean(before && after && ctrlSig(before) !== ctrlSig(after));
  return {
    textChanged: addedText.length > 0 || removedText.length > 0,
    addedText,
    removedText,
    controlStateChanged,
    changed: addedText.length > 0 || removedText.length > 0 || controlStateChanged,
  };
}

/**
 * Run a full headless frame-by-frame, perceptual-color, ROI, silhouette-envelope,
 * and interaction comparison between REF and OURS.
 */
export async function compareSources(refSource, oursSource, options = {}) {
  const outDir = options.outDir ? path.resolve(options.outDir) : null;
  // Strict dark-aware default threshold: 6 (out of 255, with 1.5x dark-glass boost!).
  const pixelThreshold = Number(options.pixelThreshold ?? 6);
  const cropToRoi = options.cropRoi !== false;
  const thresholds = {
    maxRoiChangedPct: Number(options.maxRoiChangedPct ?? options.maxChangedPct ?? 8.0),
    maxRoiWorstPct: Number(options.maxRoiWorstPct ?? options.maxWorstChangedPct ?? 18.0),
    maxRoiMae: Number(options.maxRoiMae ?? options.maxMeanMae ?? 4.5),
    minRoiSsim: Number(options.minRoiSsim ?? options.minMeanSsim ?? 0.90),
    maxLumaBias: Number(options.maxLumaBias ?? 5.0),
    minShapeCorr: Number(options.minShapeCorr ?? 0.80),
    minMotionCorrelation: Number(options.minMotionCorrelation ?? 0.60),
    maxMotionLagFrames: Number(options.maxMotionLagFrames ?? 2),
    requireMotionParity: options.requireMotionParity !== false,
    requireStateParity: Boolean(options.requireStateParity),
  };

  const refKind = detectSourceKind(refSource);
  const oursKind = detectSourceKind(oursSource);
  const needsBrowser = refKind === "web" || oursKind === "web";
  const ownedBrowser = needsBrowser && !options.browser;
  const browser = needsBrowser ? (options.browser ?? (await launchParityBrowser(options))) : null;

  try {
    const captureOpts = {
      width: options.width ?? 520,
      height: options.height ?? 440,
      dpr: options.dpr ?? 1,
      fps: options.fps ?? 20,
      deterministic: options.realtime ? false : (options.deterministic !== false),
      deterministicFps: options.deterministicFps ?? options.fps ?? 20,
      realtime: Boolean(options.realtime),
      software: Boolean(options.software),
      maxFrames: options.maxFrames ?? 60,
      cols: options.cols ?? 6,
      readyWaitMs: options.readyWaitMs ?? 380,
      preActionWaitMs: options.preActionWaitMs ?? 100,
      postActionWaitMs: options.postActionWaitMs ?? 700,
      durationMs: options.durationMs ?? 1000,
      actions: options.actions ?? [],
      clip: options.clip ?? null,
      scaleWidth: options.scaleWidth ?? null,
      autoTrim: options.autoTrim ?? false,
      startSec: options.startSec ?? null,
      durationSec: options.durationSec ?? null,
      crop: options.crop ?? null,
      readySelector: options.readySelector ?? null,
    };

    const refCap = await acquireSource(refSource, { ...captureOpts, ...(options.refOptions ?? {}) }, browser);
    const oursCap = await acquireSource(oursSource, { ...captureOpts, ...(options.oursOptions ?? {}) }, browser);

    const pairs = alignFramePairs(refCap, oursCap, options);
    if (!pairs.length) throw new Error("No comparable frames captured between REF and OURS");

    const fullW = refCap.frames[pairs[0].refIndex].width;
    const fullH = refCap.frames[pairs[0].refIndex].height;

    const fullRef = [];
    const fullOurs = [];
    const alignedTimes = [];
    for (const pair of pairs) {
      const rf = refCap.frames[pair.refIndex];
      const ofRaw = oursCap.frames[pair.oursIndex];
      fullRef.push(rf);
      fullOurs.push(ofRaw.width === fullW && ofRaw.height === fullH ? ofRaw : resizeRgba(ofRaw, fullW, fullH));
      alignedTimes.push(pair.timeMs);
    }

    // Automatically find the tight active component ROI so empty backdrop NEVER dilutes metrics!
    const roi = computeActiveRoi(fullRef, fullOurs, { bgEps: 10, pad: 20 });
    const bgRgb = roi.bgRgb;

    const roiRef = fullRef.map((f) => cropRgba(f, roi));
    const roiOurs = fullOurs.map((f) => cropRgba(f, roi));

    const viewRef = cropToRoi ? roiRef : fullRef;
    const viewOurs = cropToRoi ? roiOurs : fullOurs;
    const diffFrames = [];
    const frameMetrics = [];

    let sumFullChanged = 0, sumRoiChanged = 0, sumRoiMae = 0, sumRoiActiveMae = 0;
    let sumRoiSsim = 0, sumRoiPsnr = 0, sumLumaBias = 0;
    let sumR = 0, sumG = 0, sumB = 0;
    let worstRoiPct = -1, worstFrameIndex = 0;
    let minRoiSsim = 1, minSsimFrameIndex = 0;
    let maxHeightDiffPx = 0, sumHeightDiffPx = 0, maxWidthDiffPx = 0, maxCentroidShiftPx = 0;

    const refAreaCurve = [], oursAreaCurve = [];
    const refHeightCurve = [], oursHeightCurve = [];
    const refLumaCurve = [], oursLumaCurve = [];

    for (let k = 0; k < pairs.length; k++) {
      const pair = pairs[k];
      const fullCmp = compareRgba(fullRef[k], fullOurs[k], pixelThreshold, bgRgb);
      const roiCmp = compareRgba(roiRef[k], roiOurs[k], pixelThreshold, bgRgb);
      const viewCmp = cropToRoi ? roiCmp : fullCmp;
      diffFrames.push(viewCmp.heatmap);

      const refShape = analyzeFrameShape(roiRef[k], bgRgb, 10);
      const oursShape = analyzeFrameShape(roiOurs[k], bgRgb, 10);
      refAreaCurve.push(refShape.areaPx);
      oursAreaCurve.push(oursShape.areaPx);
      refHeightCurve.push(refShape.height);
      oursHeightCurve.push(oursShape.height);
      refLumaCurve.push(refShape.meanLuma);
      oursLumaCurve.push(oursShape.meanLuma);

      const hDiff = Math.abs(oursShape.height - refShape.height);
      const wDiff = Math.abs(oursShape.width - refShape.width);
      const cShift = Math.hypot(oursShape.centroid[0] - refShape.centroid[0], oursShape.centroid[1] - refShape.centroid[1]);
      if (hDiff > maxHeightDiffPx) maxHeightDiffPx = hDiff;
      if (wDiff > maxWidthDiffPx) maxWidthDiffPx = wDiff;
      if (cShift > maxCentroidShiftPx) maxCentroidShiftPx = cShift;
      sumHeightDiffPx += hDiff;

      const overTolerance = roiCmp.changedPct > thresholds.maxRoiWorstPct || roiCmp.ssim < thresholds.minRoiSsim;
      sumFullChanged += fullCmp.changedPct;
      sumRoiChanged += roiCmp.changedPct;
      sumRoiMae += roiCmp.meanAbsChannelDelta;
      sumRoiActiveMae += roiCmp.activeMae;
      sumRoiSsim += roiCmp.ssim;
      sumRoiPsnr += roiCmp.psnr;
      sumLumaBias += roiCmp.lumaBias;
      sumR += roiCmp.rgbBias[0];
      sumG += roiCmp.rgbBias[1];
      sumB += roiCmp.rgbBias[2];

      if (roiCmp.changedPct > worstRoiPct) {
        worstRoiPct = roiCmp.changedPct;
        worstFrameIndex = pair.index;
      }
      if (roiCmp.ssim < minRoiSsim) {
        minRoiSsim = roiCmp.ssim;
        minSsimFrameIndex = pair.index;
      }

      frameMetrics.push({
        index: pair.index,
        refIndex: pair.refIndex,
        oursIndex: pair.oursIndex,
        timeMs: pair.timeMs,
        timeSkewMs: pair.timeSkewMs,
        changedPixels: fullCmp.changedPixels,
        changedPct: Number(fullCmp.changedPct.toFixed(4)),
        roiChangedPct: Number(roiCmp.changedPct.toFixed(4)),
        mae: Number(fullCmp.meanAbsChannelDelta.toFixed(4)),
        roiMae: Number(roiCmp.meanAbsChannelDelta.toFixed(4)),
        roiActiveMae: Number(roiCmp.activeMae.toFixed(4)),
        roiLumaBias: Number(roiCmp.lumaBias.toFixed(2)),
        roiRgbBias: roiCmp.rgbBias.map((v) => Number(v.toFixed(2))),
        roiP95Delta: roiCmp.p95Delta,
        rmse: Number(roiCmp.rmse.toFixed(4)),
        psnr: Number(roiCmp.psnr.toFixed(2)),
        ssim: Number(fullCmp.ssim.toFixed(5)),
        roiSsim: Number(roiCmp.ssim.toFixed(5)),
        maxDelta: roiCmp.maxDelta,
        diffBbox: roiCmp.diffBbox,
        refShape,
        oursShape,
        heightDiffPx: hDiff,
        widthDiffPx: wDiff,
        centroidShiftPx: Number(cShift.toFixed(1)),
        overTolerance,
      });
    }

    const n = frameMetrics.length;
    const summary = {
      meanChangedPct: Number((sumFullChanged / n).toFixed(4)),
      roiMeanChangedPct: Number((sumRoiChanged / n).toFixed(4)),
      worstChangedPct: Number(worstRoiPct.toFixed(4)),
      roiWorstChangedPct: Number(worstRoiPct.toFixed(4)),
      worstFrameIndex,
      meanMae: Number((sumRoiMae / n).toFixed(4)),
      roiMeanMae: Number((sumRoiMae / n).toFixed(4)),
      roiActiveMae: Number((sumRoiActiveMae / n).toFixed(4)),
      roiMeanLumaBias: Number((sumLumaBias / n).toFixed(2)),
      roiMeanRgbBias: [Number((sumR / n).toFixed(2)), Number((sumG / n).toFixed(2)), Number((sumB / n).toFixed(2))],
      meanSsim: Number((sumRoiSsim / n).toFixed(5)),
      roiMeanSsim: Number((sumRoiSsim / n).toFixed(5)),
      minSsim: Number(minRoiSsim.toFixed(5)),
      minSsimFrameIndex,
      meanPsnr: Number((sumRoiPsnr / n).toFixed(2)),
      maxHeightDiffPx,
      meanHeightDiffPx: Number((sumHeightDiffPx / n).toFixed(1)),
      maxWidthDiffPx,
      maxCentroidShiftPx: Number(maxCentroidShiftPx.toFixed(1)),
    };

    const refMotion = analyzeMotion(roiRef, alignedTimes, pixelThreshold);
    const oursMotion = analyzeMotion(roiOurs, alignedTimes, pixelThreshold);
    const motionCorr = correlateMotionCurves(refMotion.curve, oursMotion.curve, 6);
    const areaCorr = correlateMotionCurves(refAreaCurve, oursAreaCurve, 6);
    const heightCorr = correlateMotionCurves(refHeightCurve, oursHeightCurve, 6);
    const lumaCorr = correlateMotionCurves(refLumaCurve, oursLumaCurve, 6);

    // Structured strict parity checks!
    const checks = [];
    const hasOursErrors = oursCap.consoleErrors.length > 0 || oursCap.pageErrors.length > 0;
    checks.push({
      id: "zero_runtime_errors",
      status: hasOursErrors ? "fail" : "pass",
      detail: hasOursErrors
        ? `OURS had ${oursCap.consoleErrors.length} console errors, ${oursCap.pageErrors.length} page errors`
        : `0 console/page errors on OURS (REF: ${refCap.consoleErrors.length + refCap.pageErrors.length})`,
    });

    if (oursCap.kind === "web") {
      const okGl = Boolean(oursCap.webglInfo?.webgl2);
      checks.push({
        id: "webgl2_context",
        status: okGl ? "pass" : "fail",
        detail: okGl ? `WebGL2 active (${oursCap.webglInfo.renderer})` : "WebGL2 context unavailable",
      });
    }

    const roiPixelOk =
      summary.roiMeanChangedPct <= thresholds.maxRoiChangedPct &&
      summary.roiWorstChangedPct <= thresholds.maxRoiWorstPct &&
      summary.roiMeanMae <= thresholds.maxRoiMae &&
      summary.roiMeanSsim >= thresholds.minRoiSsim;
    checks.push({
      id: "roi_pixel_parity",
      status: roiPixelOk ? "pass" : "fail",
      detail: `ROI(${roi.width}x${roi.height}, ${(roi.coverageFraction * 100).toFixed(0)}% of frame, thr=${pixelThreshold}): meanDiff=${summary.roiMeanChangedPct.toFixed(2)}% (<= ${thresholds.maxRoiChangedPct}%), worst=${summary.roiWorstChangedPct.toFixed(2)}% @#${worstFrameIndex} (<= ${thresholds.maxRoiWorstPct}%), MAE=${summary.roiMeanMae.toFixed(2)} (activeMAE=${summary.roiActiveMae.toFixed(2)}), SSIM=${summary.roiMeanSsim.toFixed(4)} (>= ${thresholds.minRoiSsim})`,
    });

    const colorOk = Math.abs(summary.roiMeanLumaBias) <= thresholds.maxLumaBias;
    checks.push({
      id: "color_and_brightness_parity",
      status: colorOk ? "pass" : "fail",
      detail: `lumaBias=${summary.roiMeanLumaBias > 0 ? "+" : ""}${summary.roiMeanLumaBias.toFixed(2)} (|bias| <= ${thresholds.maxLumaBias}), rgbBias=[${summary.roiMeanRgbBias.map((v) => (v > 0 ? "+" : "") + v.toFixed(1)).join(", ")}], glowLumaCorr=${lumaCorr.correlation.toFixed(3)} (lag ${lumaCorr.bestLagFrames}f)`,
    });

    const refAnimated = refMotion.maxStepMae >= 0.12;
    const oursAnimated = oursMotion.maxStepMae >= 0.12;
    if (refAnimated || oursAnimated) {
      const bothAnimated = refAnimated && oursAnimated;
      checks.push({
        id: "interaction_visual_response",
        status: bothAnimated ? "pass" : "fail",
        detail: bothAnimated
          ? `Both sides animated in ROI (REF peakStepMAE=${refMotion.maxStepMae}, OURS peakStepMAE=${oursMotion.maxStepMae})`
          : `Motion mismatch: REF animated=${refAnimated} (peak=${refMotion.maxStepMae}), OURS animated=${oursAnimated} (peak=${oursMotion.maxStepMae})`,
      });

      const corrOk =
        bothAnimated &&
        (motionCorr.correlation >= thresholds.minMotionCorrelation ||
          (motionCorr.bestLagCorrelation >= thresholds.minMotionCorrelation &&
            Math.abs(motionCorr.bestLagFrames) <= thresholds.maxMotionLagFrames));
      checks.push({
        id: "animation_motion_curve",
        status: !thresholds.requireMotionParity ? "skip" : corrOk ? "pass" : "fail",
        detail: `velocityCorr=${motionCorr.correlation.toFixed(3)} (best ${motionCorr.bestLagCorrelation.toFixed(3)} @lag=${motionCorr.bestLagFrames}f) | REF active ${refMotion.activeDurationMs}ms, OURS active ${oursMotion.activeDurationMs}ms`,
      });

      const curveStats = (arr) => {
        if (!arr.length) return { mean: 0, range: 0 };
        let min = arr[0], max = arr[0], sum = 0;
        for (const v of arr) {
          if (v < min) min = v;
          if (v > max) max = v;
          sum += v;
        }
        return { mean: sum / arr.length, range: max - min };
      };
      const refAreaS = curveStats(refAreaCurve);
      const oursAreaS = curveStats(oursAreaCurve);
      const refLumaS = curveStats(refLumaCurve);
      const oursLumaS = curveStats(oursLumaCurve);
      const staticAreaMatch =
        refAreaS.range <= Math.max(25, refAreaS.mean * 0.02) &&
        oursAreaS.range <= Math.max(25, oursAreaS.mean * 0.02) &&
        Math.abs(oursAreaS.mean - refAreaS.mean) <= Math.max(60, refAreaS.mean * 0.12);
      const staticLumaMatch =
        refLumaS.range <= 2.5 &&
        oursLumaS.range <= 2.5 &&
        Math.abs(oursLumaS.mean - refLumaS.mean) <= 6.5;

      const areaOk = staticAreaMatch || areaCorr.correlation >= thresholds.minShapeCorr;
      const lumaOk = staticLumaMatch || lumaCorr.correlation >= thresholds.minShapeCorr * 0.75;
      const shapeOk = areaOk && lumaOk;
      checks.push({
        id: "animation_shape_and_glow_envelope",
        status: !thresholds.requireMotionParity ? "skip" : shapeOk ? "pass" : "fail",
        detail: `areaCorr=${staticAreaMatch ? "const-match" : areaCorr.correlation.toFixed(3)} (lag ${areaCorr.bestLagFrames}f), heightCorr=${heightCorr.correlation.toFixed(3)}, lumaCorr=${staticLumaMatch ? "const-match" : lumaCorr.correlation.toFixed(3)} | maxHeightDiff=${maxHeightDiffPx}px, maxWidthDiff=${maxWidthDiffPx}px, maxCentroidShift=${maxCentroidShiftPx.toFixed(1)}px`,
      });
    } else {
      checks.push({
        id: "interaction_visual_response",
        status: "skip",
        detail: "Static capture (no motion detected on either side)",
      });
    }

    const refBefore = refCap.stateSnapshots.find((x) => x.tag === "before") ?? null;
    const refAfter = refCap.stateSnapshots.find((x) => x.tag === "after") ?? null;
    const oursBefore = oursCap.stateSnapshots.find((x) => x.tag === "before") ?? null;
    const oursAfter = oursCap.stateSnapshots.find((x) => x.tag === "after") ?? null;
    const refDelta = diffStateSnapshots(refBefore, refAfter);
    const oursDelta = diffStateSnapshots(oursBefore, oursAfter);

    if (refBefore && refAfter && oursBefore && oursAfter) {
      const stateMatch = refDelta.changed === oursDelta.changed;
      checks.push({
        id: "interaction_state_transition",
        status: stateMatch ? "pass" : thresholds.requireStateParity ? "fail" : "skip",
        detail: `REF stateChanged=${refDelta.changed} (+[${refDelta.addedText.slice(0, 4).join(", ")}]), OURS stateChanged=${oursDelta.changed} (+[${oursDelta.addedText.slice(0, 4).join(", ")}])`,
      });
    }

    if (Array.isArray(options.expectTextAfter) && options.expectTextAfter.length > 0) {
      const oursAfterAll = (oursAfter?.text ?? []).join(" ").toLowerCase();
      const missing = options.expectTextAfter.filter((needle) => !oursAfterAll.includes(String(needle).toLowerCase()));
      checks.push({
        id: "expected_text_after",
        status: missing.length === 0 ? "pass" : "fail",
        detail: missing.length === 0
          ? `OURS contains expected text: ${options.expectTextAfter.join(", ")}`
          : `OURS missing expected text after interaction: ${missing.join(", ")} (got: ${(oursAfter?.text ?? []).slice(0, 6).join(" | ")})`,
      });
    }

    const passed = checks.every((c) => c.status !== "fail");

    const cols = Math.min(n, Math.max(1, Number(options.cols ?? 6)));
    const labels = alignedTimes.map((t, i) => `#${String(i).padStart(2, "0")} ${(t / 1000).toFixed(2)}S`);
    const diffLabels = frameMetrics.map((m) => `#${String(m.index).padStart(2, "0")} ${m.roiChangedPct.toFixed(1)}% S:${m.roiSsim.toFixed(2)}`);

    const refRaw = buildSprite(viewRef, { cols, raw: true });
    const refLabeled = buildSprite(viewRef, { cols, labels, raw: false });
    const oursRaw = buildSprite(viewOurs, { cols, raw: true });
    const oursLabeled = buildSprite(viewOurs, { cols, labels, raw: false });
    const diffRaw = buildSprite(diffFrames, { cols, raw: true });
    const diffLabeled = buildSprite(diffFrames, { cols, labels: diffLabels, raw: false });
    const combined = buildCombinedSprite(viewRef, viewOurs, diffFrames, frameMetrics, alignedTimes, { cols });

    const files = {
      refSprite: "ref-sprite.png",
      refRawSprite: "ref-sprite-raw.png",
      oursSprite: "ours-sprite.png",
      oursRawSprite: "ours-sprite-raw.png",
      diffSprite: "diff-sprite.png",
      diffRawSprite: "diff-sprite-raw.png",
      combinedSprite: "combined-sprite.png",
      reportJson: "report.json",
      comparisonHtml: "comparison.html",
    };

    const report = {
      name: options.name ?? path.basename(outDir || "parity-run"),
      createdAt: new Date().toISOString(),
      passed,
      refKind: refCap.kind,
      refLabel: refCap.label,
      oursKind: oursCap.kind,
      oursLabel: oursCap.label,
      deterministic: Boolean(refCap.meta?.source?.deterministic && oursCap.meta?.source?.deterministic),
      fps: refCap.fps || oursCap.fps || 20,
      frameCount: n,
      fullWidth: fullW,
      fullHeight: fullH,
      frameWidth: viewRef[0].width,
      frameHeight: viewRef[0].height,
      cropToRoi,
      roi,
      pixelThreshold,
      thresholds,
      spriteGrid: { cols: refRaw.cols, rows: refRaw.rows, width: refRaw.width, height: refRaw.height },
      summary,
      motion: {
        ref: refMotion,
        ours: oursMotion,
        correlation: motionCorr,
        envelopes: {
          refArea: refAreaCurve,
          oursArea: oursAreaCurve,
          refHeight: refHeightCurve,
          oursHeight: oursHeightCurve,
          refLuma: refLumaCurve,
          oursLuma: oursLumaCurve,
          areaCorrelation: areaCorr,
          heightCorrelation: heightCorr,
          lumaCorrelation: lumaCorr,
        },
      },
      interaction: {
        actions: options.actions ?? [],
        refEvents: refCap.events,
        oursEvents: oursCap.events,
        refStates: refCap.stateSnapshots,
        oursStates: oursCap.stateSnapshots,
        refStateDelta: refDelta,
        oursStateDelta: oursDelta,
        refConsoleErrors: refCap.consoleErrors,
        refPageErrors: refCap.pageErrors,
        oursConsoleErrors: oursCap.consoleErrors,
        oursPageErrors: oursCap.pageErrors,
        checks,
      },
      frames: frameMetrics,
      files,
    };

    if (outDir && options.writeFiles !== false) {
      fs.mkdirSync(outDir, { recursive: true });
      fs.writeFileSync(path.join(outDir, files.refSprite), refLabeled.png);
      fs.writeFileSync(path.join(outDir, files.refRawSprite), refRaw.png);
      fs.writeFileSync(path.join(outDir, files.oursSprite), oursLabeled.png);
      fs.writeFileSync(path.join(outDir, files.oursRawSprite), oursRaw.png);
      fs.writeFileSync(path.join(outDir, files.diffSprite), diffLabeled.png);
      fs.writeFileSync(path.join(outDir, files.diffRawSprite), diffRaw.png);
      fs.writeFileSync(path.join(outDir, files.combinedSprite), combined.png);
      fs.writeFileSync(path.join(outDir, files.reportJson), JSON.stringify(report, null, 2));
      fs.writeFileSync(path.join(outDir, files.comparisonHtml), renderComparisonHtml(report));

      const oursMeta = {
        kind: "ours-sprite",
        createdAt: report.createdAt,
        source: { type: oursCap.kind, url: oursCap.label },
        fps: report.fps,
        frameCount: n,
        frameWidth: viewOurs[0].width,
        frameHeight: viewOurs[0].height,
        cols: oursRaw.cols,
        rows: oursRaw.rows,
        pad: 0,
        headerHeight: 0,
        cellWidth: viewOurs[0].width,
        cellHeight: viewOurs[0].height,
        rawSprite: { file: files.oursRawSprite, width: oursRaw.width, height: oursRaw.height, cols: oursRaw.cols, rows: oursRaw.rows },
        labeledSprite: { file: files.oursSprite, width: oursLabeled.width, height: oursLabeled.height, cols: oursLabeled.cols, rows: oursLabeled.rows },
        timestampsMs: alignedTimes,
        events: oursCap.events,
        motion: oursMotion,
      };
      fs.writeFileSync(path.join(outDir, "ours-inspector.html"), renderInspectorHtml(oursMeta));
    }

    return { report, outDir, combinedPng: combined.png };
  } finally {
    if (ownedBrowser && browser) await browser.close().catch(() => {});
  }
}
