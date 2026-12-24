// Headless Chromium WebGL2 runner for website & libbhoo frame-by-frame capture
// and deterministic interaction replay.
// - Auto-uses real hardware GPU WebGL2 via ANGLE EGL when available (falling back to SwiftShader).
// - Supports deterministic virtual-clock frame stepping (`deterministicFps`) so EVERY frame
//   of fast 60fps animations (press flash, gooey neck, snap, stagger, rewind) is captured at
//   exact synchronized timestamps (`0.00ms` timing skew between REF and OURS!).
import fs from "node:fs";
import path from "node:path";
import { chromium } from "playwright-core";
import {
  analyzeMotion,
  buildSprite,
  decodePng,
  encodePng,
  resizeRgba,
} from "./image.mjs";

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, Math.max(0, ms)));

/** Virtual-clock init script injected before page load when `deterministicFps > 0`. */
const VIRTUAL_CLOCK_SCRIPT = `(() => {
  if (window.__bhooClock) return;
  const origPerfNow = performance.now.bind(performance);
  const origDateNow = Date.now.bind(Date);
  const origRAF = window.requestAnimationFrame.bind(window);
  const origCancelRAF = window.cancelAnimationFrame.bind(window);
  const origSetTimeout = window.setTimeout.bind(window);
  const origClearTimeout = window.clearTimeout.bind(window);
  const origSetInterval = window.setInterval.bind(window);
  const origClearInterval = window.clearInterval.bind(window);

  let frozen = false;
  let vNow = 0;
  let vEpoch = 0;
  let nextId = 100000;
  let rafQueue = new Map();
  let timers = new Map();

  performance.now = () => (frozen ? vNow : origPerfNow());
  Date.now = () => (frozen ? Math.floor(vEpoch) : origDateNow());

  window.requestAnimationFrame = (cb) => {
    if (!frozen) return origRAF(cb);
    const id = nextId++;
    rafQueue.set(id, cb);
    return id;
  };
  window.cancelAnimationFrame = (id) => {
    if (rafQueue.delete(id)) return;
    origCancelRAF(id);
  };
  window.setTimeout = (fn, delay = 0, ...args) => {
    if (!frozen) return origSetTimeout(fn, delay, ...args);
    const id = nextId++;
    timers.set(id, {
      fn: typeof fn === "function" ? () => fn(...args) : () => (0, eval)(String(fn)),
      at: vNow + Math.max(0, Number(delay) || 0),
      interval: null,
    });
    return id;
  };
  window.clearTimeout = (id) => {
    if (timers.delete(id)) return;
    origClearTimeout(id);
  };
  window.setInterval = (fn, delay = 16, ...args) => {
    if (!frozen) return origSetInterval(fn, delay, ...args);
    const id = nextId++;
    const period = Math.max(1, Number(delay) || 16);
    timers.set(id, {
      fn: typeof fn === "function" ? () => fn(...args) : () => (0, eval)(String(fn)),
      at: vNow + period,
      interval: period,
    });
    return id;
  };
  window.clearInterval = (id) => {
    if (timers.delete(id)) return;
    origClearInterval(id);
  };

  const waitNativePaint = () => new Promise((resolve) => origRAF(() => origRAF(resolve)));

  window.__bhooClock = {
    freeze() {
      if (frozen) return vNow;
      vNow = origPerfNow();
      vEpoch = origDateNow();
      frozen = true;
      return vNow;
    },
    unfreeze() {
      frozen = false;
    },
    now() {
      return frozen ? vNow : origPerfNow();
    },
    async step(dtMs) {
      if (!frozen) this.freeze();
      const target = vNow + Math.max(0, Number(dtMs) || 0);
      // Sub-step in <= 16.67ms ticks so springs & timers behave identically to 60Hz real monitors!
      const subSteps = Math.max(1, Math.round((target - vNow) / 16.6667));
      const subDt = (target - vNow) / subSteps;
      for (let s = 0; s < subSteps; s++) {
        vNow = s === subSteps - 1 ? target : vNow + subDt;
        vEpoch += subDt;
        // Fire due virtual timers in chronological order.
        let guard = 0;
        while (guard++ < 64) {
          let dueId = null;
          let dueAt = Infinity;
          for (const [id, t] of timers) {
            if (t.at <= vNow + 1e-3 && t.at < dueAt) {
              dueAt = t.at;
              dueId = id;
            }
          }
          if (dueId === null) break;
          const t = timers.get(dueId);
          if (t.interval != null) t.at += t.interval;
          else timers.delete(dueId);
          try { t.fn(); } catch (err) { origSetTimeout(() => { throw err; }, 0); }
        }
        // Flush one rAF batch at exact virtual timestamp vNow.
        const batch = Array.from(rafQueue.entries());
        rafQueue.clear();
        for (const [, cb] of batch) {
          try { cb(vNow); } catch (err) { origSetTimeout(() => { throw err; }, 0); }
        }
        // Allow microtasks (React state flushes / glass-popup microtask cache reset) to run.
        await Promise.resolve();
        await Promise.resolve();
      }
      await waitNativePaint();
      return vNow;
    },
  };
})();`;

/** Launch headless Chromium preferring real hardware GPU WebGL2 (EGL), falling back to SwiftShader. */
export async function launchParityBrowser(options = {}) {
  const forceSoftware = Boolean(options.software);
  const baseArgs = [
    "--enable-webgl",
    "--ignore-gpu-blocklist",
    "--no-sandbox",
    "--disable-dev-shm-usage",
    "--disable-gpu-sandbox",
    "--font-render-hinting=none",
    "--disable-background-timer-throttling",
    "--disable-renderer-backgrounding",
    "--disable-backgrounding-occluded-windows",
  ];

  if (!forceSoftware) {
    try {
      const browser = await chromium.launch({
        headless: options.headed ? false : true,
        args: [...baseArgs, "--use-gl=angle", "--use-angle=gl-egl"],
      });
      const probeCtx = await browser.newContext();
      const probePage = await probeCtx.newPage();
      const hasGl = await probePage.evaluate(() => Boolean(document.createElement("canvas").getContext("webgl2")));
      await probeCtx.close();
      if (hasGl) return browser;
      await browser.close();
    } catch {
      // Fall back cleanly to SwiftShader.
    }
  }

  return chromium.launch({
    headless: options.headed ? false : true,
    args: [
      ...baseArgs,
      "--use-gl=angle",
      "--use-angle=swiftshader",
      "--enable-unsafe-swiftshader",
    ],
  });
}

/**
 * Parse a compact CLI interaction shorthand into a structured actions array.
 */
export function parseActionShorthand(spec) {
  if (!spec) return [];
  if (Array.isArray(spec)) return spec;
  const trimmed = String(spec).trim();
  if (!trimmed) return [];
  if (trimmed.startsWith("[") || trimmed.startsWith("{")) {
    const parsed = JSON.parse(trimmed);
    return Array.isArray(parsed) ? parsed : [parsed];
  }
  if (fs.existsSync(trimmed)) {
    const parsed = JSON.parse(fs.readFileSync(trimmed, "utf8"));
    return Array.isArray(parsed) ? parsed : (parsed.actions ?? []);
  }
  const parsePoint = (token) => {
    const t = token.trim();
    if (t.startsWith("label=")) return { label: t.slice(6) };
    if (t.startsWith("selector=")) return { selector: t.slice(9) };
    if (t === "center") return { cx: 0, cy: 0 };
    if (t.startsWith("center")) {
      const rest = t.slice(6);
      const [dx, dy] = rest.split(",").map(Number);
      return { cx: Number.isFinite(dx) ? dx : 0, cy: Number.isFinite(dy) ? dy : 0 };
    }
    if (t.includes(",")) {
      const [a, b] = t.split(",").map(Number);
      if (Math.abs(a) <= 1 && Math.abs(b) <= 1 && (t.includes(".") || a === 0 || b === 0)) {
        return { rx: a, ry: b };
      }
      return { x: a, y: b };
    }
    return { selector: t };
  };

  return trimmed.split(";").map((part) => part.trim()).filter(Boolean).map((step) => {
    const [kindRaw, ...rest] = step.split(":");
    const kind = kindRaw.toLowerCase();
    const arg = rest.join(":");
    if (kind === "wait") return { type: "wait", ms: Number(arg) || 200 };
    if (kind === "click") {
      const [pt, hold] = rest;
      return { type: "click", ...parsePoint(pt || "center"), holdMs: hold ? Number(hold) : 60 };
    }
    if (kind === "press") {
      const [pt, hold] = rest;
      return { type: "press", ...parsePoint(pt || "center"), holdMs: hold ? Number(hold) : 260 };
    }
    if (kind === "hover" || kind === "move") {
      return { type: "move", ...parsePoint(arg || "center"), steps: 6 };
    }
    if (kind === "down") return { type: "down", ...parsePoint(arg || "center") };
    if (kind === "up") return { type: "up" };
    if (kind === "drag") {
      const [pts, dur] = rest;
      const [fromStr, toStr] = (pts || "center->center+0,100").split("->");
      return {
        type: "drag",
        from: parsePoint(fromStr || "center"),
        to: parsePoint(toStr || "center+0,100"),
        durationMs: dur ? Number(dur) : 320,
        steps: 14,
      };
    }
    if (kind === "wheel") {
      const [pt, delta] = rest;
      return { type: "wheel", ...parsePoint(pt || "center"), deltaY: Number(delta) || 120 };
    }
    if (kind === "key") return { type: "key", key: arg || "Enter" };
    if (kind === "type") return { type: "type", text: arg };
    throw new Error(`Unknown action shorthand "${step}"`);
  });
}

/** Resolve semantic/DOM/coordinate targets identically across DOM and libbhoo canvas pages. */
async function resolveTarget(page, target, viewport) {
  if (!target) return { x: viewport.width / 2, y: viewport.height / 2, via: "center" };

  if (target.label) {
    const found = await page.evaluate(({ label, role, dx, dy }) => {
      const want = String(label).trim().toLowerCase();
      const bhoo = window.__bhooParity;
      if (bhoo && Array.isArray(bhoo.semantics) && bhoo.semantics.length > 0) {
        const match = bhoo.semantics.find((s) => {
          const textMatch = String(s.label ?? "").trim().toLowerCase().includes(want);
          const roleMatch = !role || String(s.role ?? "").toLowerCase() === String(role).toLowerCase();
          return textMatch && roleMatch && Array.isArray(s.bounds) && s.bounds[2] > 0 && s.bounds[3] > 0;
        });
        if (match) {
          const [bx, by, bw, bh] = match.bounds;
          return { x: bx + bw / 2 + dx, y: by + bh / 2 + dy, via: `bhoo-semantic:${match.label}` };
        }
      }
      const candidates = Array.from(
        document.querySelectorAll('button, [role="button"], [role="combobox"], [role="switch"], [role="checkbox"], [role="tab"], [role="slider"], [role="menuitem"], [role="option"], input, a, summary, [aria-label]'),
      );
      const score = (el) => {
        const r = el.getBoundingClientRect();
        if (r.width <= 0 || r.height <= 0) return -1;
        const txt = (el.getAttribute("aria-label") || el.innerText || el.textContent || "").trim().toLowerCase();
        if (!txt) return -1;
        if (txt === want) return 3;
        if (txt.includes(want)) return 2;
        return -1;
      };
      let best = null, bestScore = -1;
      for (const el of candidates) {
        const sc = score(el);
        if (sc > bestScore) { bestScore = sc; best = el; }
      }
      if (!best) {
        for (const el of document.querySelectorAll("*")) {
          if (el.children.length > 2) continue;
          const sc = score(el);
          if (sc > bestScore) { bestScore = sc; best = el; }
        }
      }
      if (best) {
        const r = best.getBoundingClientRect();
        return { x: r.left + r.width / 2 + dx, y: r.top + r.height / 2 + dy, via: `dom-label:${label}` };
      }
      return null;
    }, { label: target.label, role: target.role ?? null, dx: target.dx ?? 0, dy: target.dy ?? 0 });
    if (found) return found;
  }

  if (target.selector) {
    const loc = page.locator(target.selector).first();
    try {
      const box = await loc.boundingBox({ timeout: 250 });
      if (box && box.width > 0 && box.height > 0) {
        return {
          x: box.x + box.width / 2 + (target.dx ?? 0),
          y: box.y + box.height / 2 + (target.dy ?? 0),
          via: `selector:${target.selector}`,
        };
      }
    } catch {}
  }

  if (Number.isFinite(target.cx) || Number.isFinite(target.cy)) {
    return {
      x: viewport.width / 2 + (Number(target.cx) || 0),
      y: viewport.height / 2 + (Number(target.cy) || 0),
      via: "center-offset",
    };
  }
  if (Number.isFinite(target.rx) || Number.isFinite(target.ry)) {
    return {
      x: viewport.width * (Number(target.rx) || 0.5),
      y: viewport.height * (Number(target.ry) || 0.5),
      via: "normalized",
    };
  }
  if (Number.isFinite(target.x) || Number.isFinite(target.y)) {
    return { x: Number(target.x) || 0, y: Number(target.y) || 0, via: "absolute" };
  }
  return { x: viewport.width / 2, y: viewport.height / 2, via: "center" };
}

/** Capture semantic/DOM interactive state snapshot for interaction parity checks. */
export async function captureStateSnapshot(page, tag = "snapshot") {
  return page.evaluate((snapshotTag) => {
    const bhoo = window.__bhooParity;
    if (bhoo && bhoo.ready) {
      return {
        tag: snapshotTag,
        source: "bhoo",
        active: Boolean(bhoo.active),
        frameCount: bhoo.frameCount ?? 0,
        commands: bhoo.commands ?? 0,
        text: (bhoo.text ?? []).map((t) => String(t).trim()).filter(Boolean),
        controls: (bhoo.semantics ?? []).map((s) => ({
          role: s.role,
          label: s.label,
          checked: s.checked,
          selected: Boolean(s.selected),
          focused: Boolean(s.focused),
          enabled: Boolean(s.enabled),
          value: s.value,
          bounds: s.bounds ? s.bounds.map((v) => Math.round(v)) : null,
        })),
      };
    }
    const textLines = (document.body?.innerText ?? "")
      .split(/\r?\n/)
      .map((s) => s.trim())
      .filter(Boolean);
    const controls = [];
    const seen = new Set();
    const els = document.querySelectorAll(
      'button, input, select, textarea, [role="button"], [role="combobox"], [role="switch"], [role="checkbox"], [role="slider"], [role="tab"], [role="menuitem"], [role="option"], [role="dialog"], [aria-expanded], [aria-checked], [aria-pressed], [data-state]',
    );
    for (const el of els) {
      if (seen.has(el)) continue;
      seen.add(el);
      const r = el.getBoundingClientRect();
      if (r.width <= 0 || r.height <= 0) continue;
      const ariaChecked = el.getAttribute("aria-checked");
      const checked = el instanceof HTMLInputElement && (el.type === "checkbox" || el.type === "radio")
        ? (el.checked ? "checked" : "unchecked")
        : ariaChecked === "true" ? "checked" : ariaChecked === "false" ? "unchecked" : ariaChecked === "mixed" ? "mixed" : null;
      const ariaVal = el.getAttribute("aria-valuenow");
      const val = el instanceof HTMLInputElement && el.type === "range" ? Number(el.value) : ariaVal != null ? Number(ariaVal) : null;
      controls.push({
        role: el.getAttribute("role") || el.tagName.toLowerCase(),
        label: (el.getAttribute("aria-label") || el.innerText || el.getAttribute("placeholder") || "").trim().slice(0, 80),
        checked,
        selected: el.getAttribute("aria-selected") === "true" || el.getAttribute("data-state") === "active",
        expanded: el.getAttribute("aria-expanded") === "true" || el.getAttribute("data-state") === "open",
        pressed: el.getAttribute("aria-pressed") === "true",
        focused: document.activeElement === el,
        enabled: !el.hasAttribute("disabled") && el.getAttribute("aria-disabled") !== "true",
        value: Number.isFinite(val) ? val : null,
        dataState: el.getAttribute("data-state") || null,
        bounds: [Math.round(r.left), Math.round(r.top), Math.round(r.width), Math.round(r.height)],
      });
    }
    return { tag: snapshotTag, source: "dom", active: null, text: textLines, controls };
  }, tag);
}

/**
 * Open a URL in headless Chromium (hardware EGL WebGL2 preferred), execute deterministic interactions,
 * capture frames into ONE sprite sheet (`sprite.png` + `sprite-raw.png` + `frames.json`),
 * and collect state/error telemetry.
 */
export async function captureWebSprite(url, options = {}) {
  const viewport = {
    width: Math.max(64, Math.round(Number(options.width ?? 520))),
    height: Math.max(64, Math.round(Number(options.height ?? 420))),
  };
  const dpr = Math.max(1, Math.min(2, Number(options.dpr ?? 1)));
  const deterministic = options.realtime ? false : (options.deterministic !== false);
  const fps = Math.max(1, Math.min(60, Number(options.deterministicFps ?? options.fps ?? (deterministic ? 20 : 15))));
  const intervalMs = 1000 / fps;
  const maxFrames = Math.max(1, Number(options.maxFrames ?? 90));
  const cols = Math.max(1, Number(options.cols ?? 8));
  const readyWaitMs = Math.max(0, Number(options.readyWaitMs ?? 380));
  const preActionWaitMs = Math.max(0, Number(options.preActionWaitMs ?? 100));
  const postActionWaitMs = Math.max(0, Number(options.postActionWaitMs ?? 700));
  const actions = parseActionShorthand(options.actions);
  const clip = options.clip ?? null;
  const scaleWidth = options.scaleWidth ? Math.max(16, Math.round(Number(options.scaleWidth))) : null;
  const motionThreshold = Number(options.motionThreshold ?? 6);
  const keepFrames = Boolean(options.keepFrames);
  const outDir = options.outDir ? path.resolve(options.outDir) : null;

  const ownedBrowser = !options.browser;
  const browser = options.browser ?? (await launchParityBrowser(options));
  const context = await browser.newContext({
    viewport,
    deviceScaleFactor: dpr,
    colorScheme: options.colorScheme ?? "dark",
  });
  if (deterministic) {
    await context.addInitScript(VIRTUAL_CLOCK_SCRIPT);
  }
  const page = await context.newPage();

  const consoleErrors = [];
  const pageErrors = [];
  const failedRequests = [];
  page.on("console", (msg) => {
    if (msg.type() === "error") consoleErrors.push(msg.text());
  });
  page.on("pageerror", (err) => {
    pageErrors.push(String(err));
  });
  page.on("requestfailed", (req) => {
    failedRequests.push(`${req.method()} ${req.url()}: ${req.failure()?.errorText ?? "failed"}`);
  });

  try {
    await page.goto(url, { waitUntil: "domcontentloaded", timeout: options.timeoutMs ?? 20000 });
    await page.waitForLoadState("networkidle", { timeout: 5000 }).catch(() => {});
    if (options.readySelector) {
      await page.waitForSelector(options.readySelector, { timeout: 8000 });
    }
    await page.evaluate(async () => {
      if (document.fonts && document.fonts.ready) {
        await document.fonts.ready.catch(() => {});
      }
    });
    const hasCanvas = await page.evaluate(() => Boolean(document.querySelector("canvas")));
    if (hasCanvas) {
      await page
        .waitForFunction(
          () => !window.__bhooParity || (window.__bhooParity.ready && window.__bhooParity.frameCount >= 1),
          { timeout: 6000 },
        )
        .catch(() => {});
    }
    if (readyWaitMs > 0) await sleep(readyWaitMs);

    const webglInfo = await page.evaluate(() => {
      const c = document.createElement("canvas");
      const gl = c.getContext("webgl2");
      if (!gl) return { webgl2: false, renderer: null };
      const dbg = gl.getExtension("WEBGL_debug_renderer_info");
      return {
        webgl2: true,
        renderer: dbg ? gl.getParameter(dbg.UNMASKED_RENDERER_WEBGL) : gl.getParameter(gl.RENDERER),
      };
    });

    const cdp = await context.newCDPSession(page);
    const snapFrame = async () => {
      const params = { format: "png", fromSurface: true };
      if (clip) {
        params.clip = {
          x: clip.x ?? 0,
          y: clip.y ?? 0,
          width: clip.width ?? clip.w ?? viewport.width,
          height: clip.height ?? clip.h ?? viewport.height,
          scale: 1,
        };
      }
      const { data } = await cdp.send("Page.captureScreenshot", params);
      let img = decodePng(Buffer.from(data, "base64"));
      if (scaleWidth && img.width !== scaleWidth) {
        const scaleH = Math.max(2, Math.round((img.height * scaleWidth) / img.width));
        img = resizeRgba(img, scaleWidth, scaleH);
      }
      return img;
    };

    const frames = [];
    const timestampsMs = [];
    const events = [];
    const stateSnapshots = [];

    const stateBefore = await captureStateSnapshot(page, "before");
    stateSnapshots.push({ timeMs: 0, frameIndex: 0, ...stateBefore });

    if (deterministic) {
      // === DETERMINISTIC VIRTUAL-CLOCK STEPPER ===
      // Every single animation frame is captured at exact `k * (1000 / fps)` ms with 0.00ms skew!
      await page.evaluate(() => window.__bhooClock.freeze());
      let vTime = 0;
      const snapAt = async () => {
        if (frames.length >= maxFrames) return false;
        const img = await snapFrame();
        frames.push(img);
        timestampsMs.push(Number(vTime.toFixed(1)));
        return true;
      };
      const stepBy = async (dtMs, capture = true) => {
        await page.evaluate((ms) => window.__bhooClock.step(ms), dtMs);
        vTime += dtMs;
        if (capture) await snapAt();
      };
      const runFor = async (durationMs) => {
        const ticks = Math.max(1, Math.round(durationMs / intervalMs));
        for (let k = 0; k < ticks && frames.length < maxFrames; k++) {
          await stepBy(intervalMs, true);
        }
      };

      // Baseline frame t = 0ms.
      await snapAt();
      if (preActionWaitMs > 0) {
        await runFor(preActionWaitMs);
      }

      for (let i = 0; i < actions.length && frames.length < maxFrames; i++) {
        const act = actions[i];
        const actStart = Number(vTime.toFixed(1));
        const frameIdx = Math.max(0, frames.length - 1);
        const type = String(act.type || "wait").toLowerCase();
        let resolved = null;

        if (type === "wait") {
          await runFor(Number(act.ms ?? 200));
        } else if (type === "move" || type === "hover") {
          resolved = await resolveTarget(page, act, viewport);
          const steps = Math.max(1, Number(act.steps ?? 4));
          const cur = await page.evaluate(() => window.__bhooLastPtr || null) || { x: viewport.width / 2, y: 8 };
          for (let s = 1; s <= steps && frames.length < maxFrames; s++) {
            const f = s / steps;
            const px = cur.x + (resolved.x - cur.x) * f;
            const py = cur.y + (resolved.y - cur.y) * f;
            await page.mouse.move(px, py);
            await page.evaluate((p) => { window.__bhooLastPtr = p; }, { x: px, y: py });
            await stepBy(intervalMs, true);
          }
          if (act.holdMs) await runFor(Number(act.holdMs));
        } else if (type === "down") {
          resolved = await resolveTarget(page, act, viewport);
          await page.mouse.move(resolved.x, resolved.y);
          await page.evaluate((p) => { window.__bhooLastPtr = p; }, resolved);
          await page.mouse.down({ button: act.button ?? "left" });
          await stepBy(intervalMs, true);
        } else if (type === "up") {
          await page.mouse.up({ button: act.button ?? "left" });
          await stepBy(intervalMs, true);
        } else if (type === "click" || type === "press") {
          resolved = await resolveTarget(page, act, viewport);
          await page.mouse.move(resolved.x, resolved.y);
          await page.evaluate((p) => { window.__bhooLastPtr = p; }, resolved);
          await page.mouse.down({ button: act.button ?? "left" });
          const holdMs = Number(act.holdMs ?? (type === "press" ? 260 : 60));
          await runFor(holdMs);
          await page.mouse.up({ button: act.button ?? "left" });
          await stepBy(intervalMs, true);
        } else if (type === "drag") {
          const from = await resolveTarget(page, act.from ?? act, viewport);
          const to = await resolveTarget(page, act.to ?? { cx: 0, cy: 100 }, viewport);
          resolved = { from, to };
          const dur = Math.max(intervalMs, Number(act.durationMs ?? 300));
          const ticks = Math.max(2, Math.round(dur / intervalMs));
          await page.mouse.move(from.x, from.y);
          await page.mouse.down({ button: act.button ?? "left" });
          await stepBy(intervalMs, true);
          for (let s = 1; s <= ticks && frames.length < maxFrames; s++) {
            const f = s / ticks;
            const px = from.x + (to.x - from.x) * f;
            const py = from.y + (to.y - from.y) * f;
            await page.mouse.move(px, py);
            await page.evaluate((p) => { window.__bhooLastPtr = p; }, { x: px, y: py });
            await stepBy(intervalMs, true);
          }
          if (act.holdEndMs) await runFor(Number(act.holdEndMs));
          if (act.release !== false) {
            await page.mouse.up({ button: act.button ?? "left" });
            await stepBy(intervalMs, true);
          }
        } else if (type === "wheel") {
          resolved = await resolveTarget(page, act, viewport);
          await page.mouse.move(resolved.x, resolved.y);
          const steps = Math.max(1, Number(act.steps ?? 1));
          const dx = Number(act.deltaX ?? 0) / steps;
          const dy = Number(act.deltaY ?? 120) / steps;
          for (let s = 0; s < steps && frames.length < maxFrames; s++) {
            await page.mouse.wheel(dx, dy);
            await stepBy(intervalMs, true);
          }
        } else if (type === "type") {
          if (act.selector || act.label || Number.isFinite(act.cx) || Number.isFinite(act.x)) {
            resolved = await resolveTarget(page, act, viewport);
            await page.mouse.click(resolved.x, resolved.y);
          }
          for (const ch of String(act.text ?? "")) {
            await page.keyboard.type(ch);
            await stepBy(intervalMs, true);
          }
        } else if (type === "key") {
          await page.keyboard.press(String(act.key ?? "Enter"));
          await stepBy(intervalMs, true);
        } else if (type === "snapshotstate" || type === "snapshot") {
          const snap = await captureStateSnapshot(page, act.name ?? `step-${i}`);
          stateSnapshots.push({ timeMs: actStart, frameIndex: frameIdx, ...snap });
        } else if (type === "eval" && act.fn) {
          await page.evaluate(act.fn);
          await stepBy(intervalMs, true);
        }

        const actEnd = Number(vTime.toFixed(1));
        events.push({
          actionIndex: i,
          type,
          name: act.name ?? type,
          startTimeMs: actStart,
          endTimeMs: actEnd,
          frameIndex: frameIdx,
          target: resolved,
        });
        if (act.snapshotAfter) {
          const snap = await captureStateSnapshot(page, act.name ?? `after-${type}-${i}`);
          stateSnapshots.push({ timeMs: actEnd, frameIndex: Math.max(0, frames.length - 1), ...snap });
        }
      }

      if (actions.length > 0 && postActionWaitMs > 0) {
        await runFor(postActionWaitMs);
      } else if (actions.length === 0) {
        const totalMs = Number(options.durationMs ?? 1000);
        const remaining = totalMs - vTime;
        if (remaining > 0) await runFor(remaining);
      }
    } else {
      // === REAL-TIME WALL-CLOCK CAPTURE MODE ===
      const startWall = performance.now();
      const recordFrame = async () => {
        if (frames.length >= maxFrames) return false;
        const t = Number((performance.now() - startWall).toFixed(1));
        const img = await snapFrame();
        frames.push(img);
        timestampsMs.push(t);
        return true;
      };
      await recordFrame();

      let done = false;
      let captureError = null;
      const ticker = (async () => {
        let nextTick = startWall + intervalMs;
        while (!done && frames.length < maxFrames) {
          const now = performance.now();
          if (now < nextTick) {
            await sleep(Math.min(nextTick - now, 20));
            continue;
          }
          try { await recordFrame(); } catch (err) { captureError = err; break; }
          nextTick = Math.max(nextTick + intervalMs, performance.now() + 4);
        }
      })();

      try {
        if (preActionWaitMs > 0) await sleep(preActionWaitMs);
        for (let i = 0; i < actions.length; i++) {
          const act = actions[i];
          const actStart = Number((performance.now() - startWall).toFixed(1));
          const frameIdx = Math.max(0, frames.length - 1);
          const type = String(act.type || "wait").toLowerCase();
          let resolved = null;
          if (type === "wait") await sleep(Number(act.ms ?? 200));
          else if (type === "move" || type === "hover") {
            resolved = await resolveTarget(page, act, viewport);
            await page.mouse.move(resolved.x, resolved.y, { steps: Number(act.steps ?? 6) });
            if (act.holdMs) await sleep(Number(act.holdMs));
          } else if (type === "down") {
            resolved = await resolveTarget(page, act, viewport);
            await page.mouse.move(resolved.x, resolved.y, { steps: 2 });
            await page.mouse.down({ button: act.button ?? "left" });
          } else if (type === "up") {
            await page.mouse.up({ button: act.button ?? "left" });
          } else if (type === "click" || type === "press") {
            resolved = await resolveTarget(page, act, viewport);
            await page.mouse.move(resolved.x, resolved.y, { steps: Number(act.steps ?? 3) });
            await page.mouse.down({ button: act.button ?? "left" });
            await sleep(Number(act.holdMs ?? (type === "press" ? 260 : 60)));
            await page.mouse.up({ button: act.button ?? "left" });
          } else if (type === "drag") {
            const from = await resolveTarget(page, act.from ?? act, viewport);
            const to = await resolveTarget(page, act.to ?? { cx: 0, cy: 100 }, viewport);
            resolved = { from, to };
            const steps = Math.max(2, Number(act.steps ?? 16));
            const stepDelay = Math.max(20, Number(act.durationMs ?? 300)) / steps;
            await page.mouse.move(from.x, from.y, { steps: 2 });
            await page.mouse.down({ button: act.button ?? "left" });
            for (let s = 1; s <= steps; s++) {
              const f = s / steps;
              await page.mouse.move(from.x + (to.x - from.x) * f, from.y + (to.y - from.y) * f);
              await sleep(stepDelay);
            }
            if (act.holdEndMs) await sleep(Number(act.holdEndMs));
            if (act.release !== false) await page.mouse.up({ button: act.button ?? "left" });
          } else if (type === "wheel") {
            resolved = await resolveTarget(page, act, viewport);
            await page.mouse.move(resolved.x, resolved.y);
            await page.mouse.wheel(Number(act.deltaX ?? 0), Number(act.deltaY ?? 120));
          } else if (type === "type") {
            await page.keyboard.type(String(act.text ?? ""), { delay: Number(act.delayMs ?? 30) });
          } else if (type === "key") {
            await page.keyboard.press(String(act.key ?? "Enter"));
          } else if (type === "eval" && act.fn) {
            await page.evaluate(act.fn);
          }
          events.push({
            actionIndex: i,
            type,
            name: act.name ?? type,
            startTimeMs: actStart,
            endTimeMs: Number((performance.now() - startWall).toFixed(1)),
            frameIndex: frameIdx,
            target: resolved,
          });
        }
        if (actions.length > 0 && postActionWaitMs > 0) await sleep(postActionWaitMs);
        else if (actions.length === 0) {
          const rem = Number(options.durationMs ?? 1200) - (performance.now() - startWall);
          if (rem > 0) await sleep(rem);
        }
      } finally {
        done = true;
        await ticker;
      }
      if (captureError) throw captureError;
      if (frames.length < maxFrames) await recordFrame();
    }

    const stateAfter = await captureStateSnapshot(page, "after");
    stateSnapshots.push({
      timeMs: timestampsMs[timestampsMs.length - 1] ?? 0,
      frameIndex: Math.max(0, frames.length - 1),
      ...stateAfter,
    });

    const motion = analyzeMotion(frames, timestampsMs, motionThreshold);
    const eventByFrame = new Map();
    for (const ev of events) {
      if (ev.type === "wait") continue;
      if (!eventByFrame.has(ev.frameIndex)) eventByFrame.set(ev.frameIndex, ev.type.toUpperCase());
    }
    const labels = frames.map((_, i) => {
      const tSec = ((timestampsMs[i] ?? 0) / 1000).toFixed(2);
      const evTag = eventByFrame.has(i) ? ` ${eventByFrame.get(i)}` : "";
      const peakTag = !evTag && i === motion.peakMotionFrame ? " PEAK" : "";
      return `#${String(i).padStart(2, "0")} ${tSec}S${evTag}${peakTag}`;
    });

    const labeled = buildSprite(frames, { cols, labels, raw: false });
    const raw = buildSprite(frames, { cols, raw: true });

    const meta = {
      kind: "web-sprite",
      createdAt: new Date().toISOString(),
      source: {
        type: "web",
        url,
        viewport,
        dpr,
        clip,
        deterministic,
        webgl: webglInfo,
      },
      fps,
      frameCount: frames.length,
      frameWidth: frames[0].width,
      frameHeight: frames[0].height,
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
      actions,
      events,
      stateSnapshots,
      consoleErrors,
      pageErrors,
      failedRequests,
      motion,
    };

    let spritePath = null, rawSpritePath = null, metaPath = null, inspectorPath = null;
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
      events,
      stateSnapshots,
      consoleErrors,
      pageErrors,
      failedRequests,
      webglInfo,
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
    await context.close().catch(() => {});
    if (ownedBrowser) await browser.close().catch(() => {});
  }
}
