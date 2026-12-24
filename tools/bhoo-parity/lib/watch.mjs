// Background watcher for bhoo-parity:
// Watches libbhoo source / shaders / demos, optionally rebuilds WASM, re-runs
// headless frame-by-frame comparison against REF, and prints live metric deltas.
import { execSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { launchParityBrowser } from "./browser.mjs";
import { compareSources } from "./compare.mjs";

const IGNORED_SEGMENTS = new Set([".git", "node_modules", "target", "dist", ".vite"]);

function shouldIgnore(filePath) {
  const parts = String(filePath || "").split(path.sep);
  return parts.some((p) => IGNORED_SEGMENTS.has(p));
}

function collectWatchDirs(roots) {
  const dirs = new Set();
  const walk = (p) => {
    const abs = path.resolve(p);
    if (!fs.existsSync(abs) || shouldIgnore(abs)) return;
    const st = fs.statSync(abs);
    if (st.isFile()) {
      dirs.add(path.dirname(abs));
      return;
    }
    if (!st.isDirectory()) return;
    dirs.add(abs);
    for (const entry of fs.readdirSync(abs, { withFileTypes: true })) {
      if (entry.isDirectory() && !IGNORED_SEGMENTS.has(entry.name)) {
        walk(path.join(abs, entry.name));
      }
    }
  };
  for (const r of roots) walk(r);
  return [...dirs];
}

function fmtDelta(cur, prev, unit = "", higherIsBetter = false) {
  if (prev == null) return "";
  const d = cur - prev;
  if (Math.abs(d) < 1e-4) return " (0)";
  const sign = d > 0 ? "+" : "";
  const good = higherIsBetter ? d > 0 : d < 0;
  const tag = good ? "IMPROVED" : "REGRESSED";
  return ` (${sign}${d.toFixed(higherIsBetter ? 4 : 2)}${unit} ${tag})`;
}

/**
 * Continuously watch files and re-run background headless frame comparisons.
 * Resolves cleanly after `maxRuns` iterations (useful for tests/automation) or on SIGINT/SIGTERM.
 */
export async function watchParity(refSource, oursSource, options = {}) {
  const watchPaths = options.watchPaths?.length
    ? options.watchPaths
    : ["codes/libs/libbhoo/src", "codes/apps/bhoo-web/site"];
  const outDir = path.resolve(options.outDir || "dist/bhoo/parity-watch");
  const latestDir = path.join(outDir, "latest");
  const historyPath = path.join(outDir, "history.jsonl");
  const debounceMs = Math.max(50, Number(options.debounceMs ?? 400));
  const maxRuns = options.maxRuns ? Number(options.maxRuns) : Infinity;
  const buildCmd = options.buildCmd || null;

  fs.mkdirSync(outDir, { recursive: true });
  const browser = await launchParityBrowser(options);
  let runCount = 0;
  let prevSummary = null;
  let running = false;
  let pendingTrigger = null;
  let debounceTimer = null;
  const watchers = [];
  let finishResolve = null;

  const donePromise = new Promise((resolve) => {
    finishResolve = resolve;
  });

  const cleanup = async () => {
    clearTimeout(debounceTimer);
    for (const w of watchers) {
      try { w.close(); } catch {}
    }
    watchers.length = 0;
    await browser.close().catch(() => {});
    if (finishResolve) {
      const r = finishResolve;
      finishResolve = null;
      r({ runs: runCount, outDir, latestDir, historyPath, lastSummary: prevSummary });
    }
  };

  const executeRun = async (triggerReason) => {
    if (running) {
      pendingTrigger = triggerReason;
      return;
    }
    running = true;
    runCount++;
    const startedAt = Date.now();
    try {
      if (buildCmd && runCount > 1) {
        console.log(`[bhoo-parity watch #${runCount}] Trigger: ${triggerReason} -> running build: ${buildCmd}`);
        execSync(buildCmd, { stdio: "inherit" });
      } else {
        console.log(`[bhoo-parity watch #${runCount}] Trigger: ${triggerReason} -> capturing & comparing...`);
      }

      const { report } = await compareSources(refSource, oursSource, {
        ...options,
        browser,
        outDir: latestDir,
      });

      const s = report.summary;
      const elapsed = ((Date.now() - startedAt) / 1000).toFixed(2);
      const status = report.passed ? "PASS" : "FAIL";
      console.log(
        `[bhoo-parity watch #${runCount}] ${status} in ${elapsed}s | ` +
          `meanDiff=${s.meanChangedPct.toFixed(2)}%${fmtDelta(s.meanChangedPct, prevSummary?.meanChangedPct, "%", false)} | ` +
          `worst=${s.worstChangedPct.toFixed(2)}% (#${s.worstFrameIndex}) | ` +
          `SSIM=${s.meanSsim.toFixed(4)}${fmtDelta(s.meanSsim, prevSummary?.meanSsim, "", true)} | ` +
          `motionCorr=${report.motion.correlation.correlation.toFixed(3)} (lag ${report.motion.correlation.bestLagFrames}f)`,
      );
      console.log(`  viewer: file://${path.join(latestDir, "comparison.html")}`);
      console.log(`  sprite: file://${path.join(latestDir, "combined-sprite.png")}`);

      fs.appendFileSync(
        historyPath,
        JSON.stringify({
          run: runCount,
          trigger: triggerReason,
          timestamp: report.createdAt,
          passed: report.passed,
          summary: s,
          motionCorrelation: report.motion.correlation,
        }) + "\n",
      );
      prevSummary = s;
    } catch (err) {
      console.error(`[bhoo-parity watch #${runCount}] ERROR: ${err.message}`);
    } finally {
      running = false;
      if (runCount >= maxRuns) {
        await cleanup();
      } else if (pendingTrigger) {
        const next = pendingTrigger;
        pendingTrigger = null;
        executeRun(next);
      }
    }
  };

  const watchDirs = collectWatchDirs(watchPaths);
  for (const dir of watchDirs) {
    try {
      const w = fs.watch(dir, { persistent: true }, (_event, filename) => {
        const rel = filename ? path.join(dir, String(filename)) : dir;
        if (shouldIgnore(rel)) return;
        clearTimeout(debounceTimer);
        debounceTimer = setTimeout(() => {
          executeRun(`file changed: ${path.relative(process.cwd(), rel)}`);
        }, debounceMs);
      });
      watchers.push(w);
    } catch (err) {
      console.warn(`[bhoo-parity watch] Could not watch ${dir}: ${err.message}`);
    }
  }

  console.log(`[bhoo-parity watch] Watching ${watchDirs.length} directories (${watchPaths.join(", ")})`);
  const onSig = () => { cleanup(); };
  process.once("SIGINT", onSig);
  process.once("SIGTERM", onSig);

  await executeRun("initial");
  if (runCount < maxRuns) {
    await donePromise;
  }
  process.off("SIGINT", onSig);
  process.off("SIGTERM", onSig);
  return { runs: runCount, outDir, latestDir, historyPath, lastSummary: prevSummary };
}
