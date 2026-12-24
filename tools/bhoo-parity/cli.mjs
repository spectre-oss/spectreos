#!/usr/bin/env node
// bhoo-parity CLI:
//   video-sprite  Extract animation frames from a video into one sprite + motion analysis
//   web-sprite    Capture frames from any website/URL with scripted interactions into one sprite
//   compare       Background headless 1:1 frame + interaction comparison (REF vs OURS)
//   suite         Run a multi-scenario parity suite with a unified HTML dashboard
//   watch         Background file watcher that continuously re-compares frames on edit
import fs from "node:fs";
import path from "node:path";
import { extractVideoSprite } from "./lib/video.mjs";
import { captureWebSprite, launchParityBrowser, parseActionShorthand } from "./lib/browser.mjs";
import { compareSources } from "./lib/compare.mjs";
import { watchParity } from "./lib/watch.mjs";
import { renderInspectorHtml } from "./lib/viewer.mjs";

const USAGE = `bhoo-parity — Frame-by-frame animation sprite & 1:1 interaction parity tool for libbhoo

USAGE:
  node tools/bhoo-parity/cli.mjs <command> [options]

COMMANDS:
  video-sprite <video>        Extract frames from a video into one sprite sheet + inspector.html
  web-sprite <url>            Render a website headlessly (WebGL2), replay interactions, emit one sprite
  compare --ref <A> --ours <B>
                              Compare REF (URL, video, or sprite dir) vs OURS (URL or sprite dir)
                              frame-by-frame & check interaction/motion parity
  suite <suite.json>          Run a suite of component & interaction parity scenarios + dashboard
  watch --ref <A> --ours <B>  Watch source files in background and continuously re-compare frames

COMMON OPTIONS:
  --out <dir>                 Output directory
  --width <px>                Viewport width (default: 520)
  --height <px>               Viewport height (default: 420)
  --dpr <n>                   Device pixel ratio 1..2 (default: 1)
  --fps <n>                   Capture / sampling FPS (default: 15 web, <=30 video)
  --max-frames <n>            Max frames to capture (default: 90 web / 120 video / 60 compare)
  --cols <n>                  Columns in sprite sheet (default: 8 single / 6 compare)
  --scale-width <px>          Optional downscale width for compact sprites
  --clip <x,y,w,h>            Crop rectangle for web capture
  --actions <spec|json|file>  Scripted interactions, e.g. "press:center:260" or
                              "drag:center->center+0,120:300" or "click:label=Pay now"
  --ready-wait-ms <ms>        Initial settle wait after page load (default: 400)
  --pre-wait-ms <ms>          Baseline wait before first action (default: 120)
  --post-wait-ms <ms>         Settle capture wait after last action (default: 700)
  --duration-ms <ms>          Capture duration when no actions are given (default: 1200)
  --keep-frames               Also write individual frame-XXXX.png files

VIDEO OPTIONS:
  --start <sec>               Start timestamp in seconds
  --duration <sec>            Duration in seconds
  --crop <x,y,w,h|w:h:x:y>    FFmpeg crop rectangle
  --auto-trim                 Auto-trim static leading/trailing frames around motion
  --trim-pad <n>              Context frames to keep around auto-trimmed motion (default: 2)

COMPARE / SUITE / WATCH OPTIONS:
  --name <label>              Scenario display name
  --align-motion              Align REF and OURS starting at detected motion onset
  --no-time-align             Disable timestamp matching between two live web captures
  --pixel-threshold <0..255>  Strict dark-aware per-channel threshold (default: 6)
  --max-changed-pct <pct>     Max allowed ROI mean changed pixels % (default: 8.0)
  --max-worst-pct <pct>       Max allowed ROI worst-frame changed pixels % (default: 18.0)
  --max-mae <n>               Max allowed ROI mean absolute channel delta (default: 4.5)
  --min-ssim <0..1>           Min allowed ROI mean SSIM (default: 0.90)
  --max-luma-bias <n>         Max allowed signed luma bias inside ROI (default: 5.0)
  --min-shape-corr <0..1>     Min silhouette area/glow envelope correlation (default: 0.80)
  --min-motion-corr <n>       Min Pearson motion-curve correlation (default: 0.60)
  --max-motion-lag <frames>   Max allowed lag frames between motion curves (default: 2)
  --deterministic-fps <n>     Virtual-clock deterministic FPS (default: 20, 0ms skew!)
  --realtime                  Disable deterministic virtual clock and capture in real time
  --no-crop-roi               Render full viewport in combined-sprite instead of tight ROI crop
  --software                  Force SwiftShader software WebGL instead of hardware EGL GPU
  --no-motion-parity          Skip motion-curve pass/fail gate
  --require-state-parity      Require before->after state transition parity to pass
  --expect-text <a,b>         Comma-separated text substrings expected in OURS after actions
  --strict                    Exit with status 1 if any check fails
  --filter <substr>           (suite) Only run scenarios whose id/name matches substring
  --watch <path>              (watch) Path to watch (repeatable)
  --build-cmd <shell-cmd>     (watch) Build command to run before re-comparing on edit
  --debounce-ms <ms>          (watch) File change debounce (default: 400)
  --max-runs <n>              (watch) Exit cleanly after N runs
  --gpu                       Try hardware WebGL instead of SwiftShader
  --headed                    Show Chromium window instead of headless
`;

function parseArgs(argv) {
  const positionals = [];
  const flags = {};
  const multi = { watch: [] };
  for (let i = 0; i < argv.length; i++) {
    const tok = argv[i];
    if (!tok.startsWith("--")) {
      positionals.push(tok);
      continue;
    }
    const eq = tok.indexOf("=");
    let key, val;
    if (eq > 0) {
      key = tok.slice(2, eq);
      val = tok.slice(eq + 1);
    } else {
      key = tok.slice(2);
      const next = argv[i + 1];
      if (next != null && !next.startsWith("--")) {
        val = next;
        i++;
      } else {
        val = true;
      }
    }
    if (key === "watch") {
      multi.watch.push(String(val));
    } else {
      flags[key] = val;
    }
  }
  return { positionals, flags, multi };
}

function parseClip(raw) {
  if (!raw || typeof raw !== "string") return null;
  const parts = raw.split(",").map(Number);
  if (parts.length !== 4 || parts.some((n) => !Number.isFinite(n))) {
    throw new Error(`Invalid --clip "${raw}" (expected x,y,w,h)`);
  }
  return { x: parts[0], y: parts[1], width: parts[2], height: parts[3] };
}

function commonOptions(flags) {
  return {
    width: flags.width != null ? Number(flags.width) : undefined,
    height: flags.height != null ? Number(flags.height) : undefined,
    dpr: flags.dpr != null ? Number(flags.dpr) : undefined,
    fps: flags.fps != null ? Number(flags.fps) : undefined,
    maxFrames: flags["max-frames"] != null ? Number(flags["max-frames"]) : undefined,
    cols: flags.cols != null ? Number(flags.cols) : undefined,
    scaleWidth: flags["scale-width"] != null ? Number(flags["scale-width"]) : undefined,
    clip: parseClip(flags.clip),
    actions: flags.actions ? parseActionShorthand(flags.actions) : undefined,
    readyWaitMs: flags["ready-wait-ms"] != null ? Number(flags["ready-wait-ms"]) : undefined,
    preActionWaitMs: flags["pre-wait-ms"] != null ? Number(flags["pre-wait-ms"]) : undefined,
    postActionWaitMs: flags["post-wait-ms"] != null ? Number(flags["post-wait-ms"]) : undefined,
    durationMs: flags["duration-ms"] != null ? Number(flags["duration-ms"]) : undefined,
    keepFrames: Boolean(flags["keep-frames"]),
    deterministic: flags.realtime ? false : true,
    deterministicFps: flags["deterministic-fps"] != null ? Number(flags["deterministic-fps"]) : undefined,
    realtime: Boolean(flags.realtime),
    software: Boolean(flags.software),
    gpu: Boolean(flags.gpu),
    headed: Boolean(flags.headed),
    startSec: flags.start != null ? Number(flags.start) : undefined,
    durationSec: flags.duration != null ? Number(flags.duration) : undefined,
    crop: flags.crop ?? undefined,
    autoTrim: Boolean(flags["auto-trim"]),
    trimPad: flags["trim-pad"] != null ? Number(flags["trim-pad"]) : undefined,
  };
}

function compareOptions(flags) {
  return {
    ...commonOptions(flags),
    name: flags.name ?? undefined,
    alignMotion: Boolean(flags["align-motion"]),
    alignByTime: flags["no-time-align"] ? false : true,
    pixelThreshold: flags["pixel-threshold"] != null ? Number(flags["pixel-threshold"]) : undefined,
    cropRoi: flags["no-crop-roi"] ? false : true,
    maxRoiChangedPct: flags["max-changed-pct"] != null ? Number(flags["max-changed-pct"]) : undefined,
    maxRoiWorstPct: flags["max-worst-pct"] != null ? Number(flags["max-worst-pct"]) : undefined,
    maxRoiMae: flags["max-mae"] != null ? Number(flags["max-mae"]) : undefined,
    minRoiSsim: flags["min-ssim"] != null ? Number(flags["min-ssim"]) : undefined,
    maxLumaBias: flags["max-luma-bias"] != null ? Number(flags["max-luma-bias"]) : undefined,
    minShapeCorr: flags["min-shape-corr"] != null ? Number(flags["min-shape-corr"]) : undefined,
    minMotionCorrelation: flags["min-motion-corr"] != null ? Number(flags["min-motion-corr"]) : undefined,
    maxMotionLagFrames: flags["max-motion-lag"] != null ? Number(flags["max-motion-lag"]) : undefined,
    requireMotionParity: flags["no-motion-parity"] ? false : true,
    requireStateParity: Boolean(flags["require-state-parity"]),
    expectTextAfter: flags["expect-text"]
      ? String(flags["expect-text"]).split(",").map((s) => s.trim()).filter(Boolean)
      : undefined,
  };
}

function renderSuiteDashboard(suiteName, results) {
  const passedCount = results.filter((r) => r.passed).length;
  const rows = results
    .map((r) => {
      const s = r.summary;
      const color = r.passed ? "#4ade80" : "#f87171";
      return `<tr>
        <td><strong>${r.name}</strong><div style="color:#8b93a7;font-size:11px;">${r.id}</div></td>
        <td style="color:${color};font-weight:700;">${r.passed ? "PASS" : "FAIL"}</td>
        <td class="mono">${s.meanChangedPct.toFixed(2)}%</td>
        <td class="mono">${s.worstChangedPct.toFixed(2)}% (#${s.worstFrameIndex})</td>
        <td class="mono">${s.meanSsim.toFixed(4)}</td>
        <td class="mono">${r.motion.correlation.correlation.toFixed(3)} (lag ${r.motion.correlation.bestLagFrames}f)</td>
        <td><a href="./${r.id}/comparison.html">Viewer</a> · <a href="./${r.id}/combined-sprite.png">Sprite</a> · <a href="./${r.id}/report.json">JSON</a></td>
      </tr>`;
    })
    .join("\n");

  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8"/>
<title>bhoo-parity suite · ${suiteName}</title>
<style>
  body { margin:0; background:#0b0c10; color:#e8ecf4; font:13px/1.5 -apple-system,BlinkMacSystemFont,"Inter",sans-serif; }
  header { padding:16px 22px; background:#12141b; border-bottom:1px solid #252936; display:flex; justify-content:space-between; align-items:center; }
  main { padding:20px 22px; max-width:1400px; margin:0 auto; }
  table { width:100%; border-collapse:collapse; background:#12141b; border:1px solid #252936; border-radius:10px; overflow:hidden; }
  th, td { text-align:left; padding:10px 12px; border-bottom:1px solid #252936; }
  th { background:#181b24; color:#8b93a7; font-size:11px; text-transform:uppercase; letter-spacing:.05em; }
  a { color:#60a5fa; text-decoration:none; }
  a:hover { text-decoration:underline; }
  .mono { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
</style>
</head>
<body>
<header>
  <div>
    <h1 style="margin:0;font-size:16px;">bhoo-parity Suite · ${suiteName}</h1>
    <div style="color:#8b93a7;font-size:12px;">${results.length} scenarios · ${passedCount} passed · ${results.length - passedCount} over threshold</div>
  </div>
  <div class="mono" style="font-size:12px;color:#8b93a7;">${new Date().toISOString()}</div>
</header>
<main>
  <table>
    <thead>
      <tr><th>Scenario</th><th>Status</th><th>Mean Diff %</th><th>Worst Frame</th><th>Mean SSIM</th><th>Motion Corr</th><th>Artifacts</th></tr>
    </thead>
    <tbody>${rows}</tbody>
  </table>
</main>
</body>
</html>`;
}

async function main() {
  const { positionals, flags, multi } = parseArgs(process.argv.slice(2));
  const cmd = positionals[0];

  if (!cmd || cmd === "help" || flags.help) {
    console.log(USAGE);
    return;
  }

  if (cmd === "video-sprite") {
    const videoPath = positionals[1];
    if (!videoPath) throw new Error("video-sprite requires <video-path>");
    const base = path.basename(videoPath, path.extname(videoPath));
    const outDir = flags.out || path.join("dist/bhoo/parity", `video-${base}`);
    const res = extractVideoSprite(videoPath, {
      ...commonOptions(flags),
      outDir,
      renderInspector: renderInspectorHtml,
    });
    console.log(
      `[video-sprite] ${res.meta.frameCount} frames (${res.meta.frameWidth}x${res.meta.frameHeight} @ ${res.meta.fps}fps) ` +
        `| motion: frames ${res.motion.firstMotionFrame}..${res.motion.settleFrame} (${res.motion.activeDurationMs}ms, peak #${res.motion.peakMotionFrame})`,
    );
    console.log(`  sprite:    ${res.spritePath}`);
    console.log(`  raw:       ${res.rawSpritePath}`);
    console.log(`  metadata:  ${res.metaPath}`);
    console.log(`  inspector: ${res.inspectorPath}`);
    return;
  }

  if (cmd === "web-sprite") {
    const url = positionals[1];
    if (!url) throw new Error("web-sprite requires <url>");
    const outDir = flags.out || "dist/bhoo/parity/web-capture";
    const res = await captureWebSprite(url, {
      ...commonOptions(flags),
      outDir,
      renderInspector: renderInspectorHtml,
    });
    console.log(
      `[web-sprite] ${res.meta.frameCount} frames (${res.meta.frameWidth}x${res.meta.frameHeight} @ ${res.meta.fps}fps) ` +
        `| WebGL2=${res.webglInfo.webgl2} | errors=${res.consoleErrors.length + res.pageErrors.length} ` +
        `| motion: frames ${res.motion.firstMotionFrame}..${res.motion.settleFrame} (${res.motion.activeDurationMs}ms)`,
    );
    console.log(`  sprite:    ${res.spritePath}`);
    console.log(`  raw:       ${res.rawSpritePath}`);
    console.log(`  metadata:  ${res.metaPath}`);
    console.log(`  inspector: ${res.inspectorPath}`);
    if (flags.strict && (res.consoleErrors.length > 0 || res.pageErrors.length > 0)) {
      process.exitCode = 1;
    }
    return;
  }

  if (cmd === "compare") {
    const ref = flags.ref || positionals[1];
    const ours = flags.ours || positionals[2];
    if (!ref || !ours) throw new Error("compare requires --ref <source> and --ours <source>");
    const outDir = flags.out || "dist/bhoo/parity/compare";
    const { report } = await compareSources(ref, ours, {
      ...compareOptions(flags),
      outDir,
    });
    const s = report.summary;
    console.log(
      `[compare] ${report.name}: ${report.passed ? "PASS" : "FAIL"} | ` +
        `${report.frameCount} frames (ROI ${report.roi.width}x${report.roi.height}, thr=${report.pixelThreshold}, det=${report.deterministic}) | ` +
        `roiDiff=${s.roiMeanChangedPct.toFixed(2)}% worst=${s.roiWorstChangedPct.toFixed(2)}% (#${s.worstFrameIndex}) | ` +
        `lumaBias=${s.roiMeanLumaBias >= 0 ? "+" : ""}${s.roiMeanLumaBias.toFixed(1)} rgb=[${s.roiMeanRgbBias.join(",")}] | ` +
        `roiSSIM=${s.roiMeanSsim.toFixed(4)} | shapeCorr=${report.motion.envelopes.areaCorrelation.correlation.toFixed(3)} glowCorr=${report.motion.envelopes.lumaCorrelation.correlation.toFixed(3)}`,
    );
    for (const c of report.interaction.checks) {
      console.log(`  [${c.status.toUpperCase().padEnd(4)}] ${c.id}: ${c.detail}`);
    }
    console.log(`  combined sprite: ${path.resolve(outDir, report.files.combinedSprite)}`);
    console.log(`  viewer:          ${path.resolve(outDir, report.files.comparisonHtml)}`);
    console.log(`  report:          ${path.resolve(outDir, report.files.reportJson)}`);
    if (flags.strict && !report.passed) {
      process.exitCode = 1;
    }
    return;
  }

  if (cmd === "suite") {
    const suitePath = positionals[1];
    if (!suitePath) throw new Error("suite requires <suite.json>");
    const suite = JSON.parse(fs.readFileSync(path.resolve(suitePath), "utf8"));
    const outDir = path.resolve(flags.out || suite.outDir || "dist/bhoo/parity/suite");
    fs.mkdirSync(outDir, { recursive: true });
    const filter = flags.filter ? String(flags.filter).toLowerCase() : null;
    const scenarios = (suite.scenarios || []).filter((sc) =>
      !filter || sc.id.toLowerCase().includes(filter) || (sc.name || "").toLowerCase().includes(filter),
    );
    if (!scenarios.length) throw new Error(`No scenarios matched in ${suitePath}`);

    const defaults = suite.defaults || {};
    const browser = await launchParityBrowser(commonOptions(flags));
    const results = [];
    try {
      for (const sc of scenarios) {
        const scDir = path.join(outDir, sc.id);
        const merged = {
          ...defaults,
          ...sc,
          ...Object.fromEntries(Object.entries(compareOptions(flags)).filter(([, v]) => v !== undefined)),
          name: sc.name || sc.id,
          browser,
          outDir: scDir,
        };
        const { report } = await compareSources(sc.ref, sc.ours, merged);
        results.push({ id: sc.id, ...report });
        const s = report.summary;
        console.log(
          `[suite:${sc.id}] ${report.passed ? "PASS" : "FAIL"} | ` +
            `diff=${s.meanChangedPct.toFixed(2)}% (worst ${s.worstChangedPct.toFixed(2)}%) | ` +
            `SSIM=${s.meanSsim.toFixed(4)} | motionCorr=${report.motion.correlation.correlation.toFixed(3)}`,
        );
      }
    } finally {
      await browser.close().catch(() => {});
    }

    const summaryReport = {
      suite: suite.name || path.basename(suitePath),
      createdAt: new Date().toISOString(),
      total: results.length,
      passed: results.filter((r) => r.passed).length,
      failed: results.filter((r) => !r.passed).length,
      scenarios: results.map((r) => ({
        id: r.id,
        name: r.name,
        passed: r.passed,
        summary: r.summary,
        motionCorrelation: r.motion.correlation,
        checks: r.interaction.checks,
      })),
    };
    fs.writeFileSync(path.join(outDir, "suite-report.json"), JSON.stringify(summaryReport, null, 2));
    fs.writeFileSync(path.join(outDir, "index.html"), renderSuiteDashboard(summaryReport.suite, results));
    console.log(`[suite] Done: ${summaryReport.passed}/${summaryReport.total} passed`);
    console.log(`  dashboard: ${path.join(outDir, "index.html")}`);
    if (flags.strict && summaryReport.failed > 0) {
      process.exitCode = 1;
    }
    return;
  }

  if (cmd === "watch") {
    const ref = flags.ref || positionals[1];
    const ours = flags.ours || positionals[2];
    if (!ref || !ours) throw new Error("watch requires --ref <source> and --ours <source>");
    await watchParity(ref, ours, {
      ...compareOptions(flags),
      outDir: flags.out || "dist/bhoo/parity/watch",
      watchPaths: multi.watch,
      buildCmd: flags["build-cmd"] || null,
      debounceMs: flags["debounce-ms"] != null ? Number(flags["debounce-ms"]) : 400,
      maxRuns: flags["max-runs"] != null ? Number(flags["max-runs"]) : Infinity,
    });
    return;
  }

  throw new Error(`Unknown command "${cmd}". Run with --help for usage.`);
}

main().catch((err) => {
  console.error(`[bhoo-parity] ${err.stack || err.message}`);
  process.exit(1);
});
