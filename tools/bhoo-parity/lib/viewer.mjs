// Self-contained interactive HTML viewers for bhoo-parity:
//   1. renderInspectorHtml(meta)   — single video/web animation sprite inspector
//   2. renderComparisonHtml(report) — REF vs OURS vs DIFF frame & interaction parity viewer
// Uses CSS sprite-window transforms (zero canvas tainting on file:// URLs).

function escapeHtml(str) {
  return String(str ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;");
}

function safeJsonScript(obj) {
  return JSON.stringify(obj).replaceAll("<", "\\u003c");
}

const SHARED_CSS = `
:root {
  --bg: #0b0c10;
  --panel: #12141b;
  --panel2: #181b24;
  --border: #252936;
  --text: #e8ecf4;
  --muted: #8b93a7;
  --accent: #60a5fa;
  --good: #4ade80;
  --warn: #fbbf24;
  --bad: #f87171;
}
* { box-sizing: border-box; }
body {
  margin: 0;
  background: var(--bg);
  color: var(--text);
  font: 13px/1.45 -apple-system, BlinkMacSystemFont, "Inter", "Segoe UI", sans-serif;
}
header {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 12px 18px;
  background: var(--panel);
  border-bottom: 1px solid var(--border);
}
h1 { margin: 0; font-size: 15px; font-weight: 600; }
.meta { color: var(--muted); font-size: 12px; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
.badge {
  display: inline-flex; align-items: center; gap: 6px;
  padding: 3px 10px; border-radius: 999px; font-size: 12px; font-weight: 600;
}
.badge.pass { background: rgba(74,222,128,.14); color: var(--good); border: 1px solid rgba(74,222,128,.35); }
.badge.fail { background: rgba(248,113,113,.14); color: var(--bad); border: 1px solid rgba(248,113,113,.35); }
.badge.info { background: rgba(96,165,250,.14); color: var(--accent); border: 1px solid rgba(96,165,250,.35); }
main { padding: 16px 18px 40px; max-width: 1600px; margin: 0 auto; display: flex; flex-direction: column; gap: 16px; }
.toolbar {
  display: flex; flex-wrap: wrap; align-items: center; gap: 8px;
  padding: 10px 12px; background: var(--panel); border: 1px solid var(--border); border-radius: 10px;
}
button, select {
  background: var(--panel2); color: var(--text); border: 1px solid var(--border);
  border-radius: 7px; padding: 6px 11px; font-size: 12px; cursor: pointer;
}
button:hover { border-color: #3b4257; background: #1e2230; }
button.active { background: #1f3352; border-color: var(--accent); color: #fff; }
.spacer { flex: 1; }
.scrubber {
  display: flex; align-items: center; gap: 12px;
  padding: 10px 14px; background: var(--panel); border: 1px solid var(--border); border-radius: 10px;
}
input[type=range] { flex: 1; accent-color: var(--accent); cursor: pointer; }
.mono { font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
.stage-card {
  background: var(--panel); border: 1px solid var(--border); border-radius: 12px; padding: 14px;
}
.sprite-win {
  position: relative; overflow: hidden; background: #050507;
  border: 1px solid var(--border); border-radius: 8px; flex-shrink: 0;
}
.sprite-win img {
  position: absolute; top: 0; left: 0; image-rendering: auto; max-width: none; pointer-events: none; user-select: none;
}
.grid-3 { display: flex; flex-wrap: wrap; gap: 14px; justify-content: center; align-items: flex-start; }
.pane { display: flex; flex-direction: column; gap: 6px; align-items: center; }
.pane-title { font-size: 11px; font-weight: 600; letter-spacing: .06em; text-transform: uppercase; color: var(--muted); }
.pane-title.ref { color: #7cc4ff; }
.pane-title.ours { color: #6ee7a8; }
.pane-title.diff { color: #fda4af; }
.cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(175px, 1fr)); gap: 10px; }
.stat {
  background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 10px 12px;
}
.stat .k { font-size: 11px; color: var(--muted); text-transform: uppercase; letter-spacing: .04em; }
.stat .v { font-size: 17px; font-weight: 600; margin-top: 3px; font-family: ui-monospace, SFMono-Regular, Menlo, monospace; }
.chart-wrap {
  background: var(--panel); border: 1px solid var(--border); border-radius: 10px; padding: 12px;
}
.chart-wrap svg { width: 100%; height: 120px; display: block; cursor: crosshair; }
.strip-img { max-width: 100%; height: auto; border: 1px solid var(--border); border-radius: 8px; display: block; }
table { width: 100%; border-collapse: collapse; font-size: 12px; }
th, td { text-align: left; padding: 7px 10px; border-bottom: 1px solid var(--border); }
th { color: var(--muted); font-weight: 600; background: var(--panel2); }
.pill-ok { color: var(--good); font-weight: 600; }
.pill-fail { color: var(--bad); font-weight: 600; }
.pill-skip { color: var(--muted); }
.swipe-wrap { position: relative; margin: 0 auto; user-select: none; }
.swipe-divider {
  position: absolute; top: 0; bottom: 0; width: 2px; background: var(--accent);
  pointer-events: none; box-shadow: 0 0 8px rgba(96,165,250,.8);
}
.swipe-tag {
  position: absolute; top: 8px; padding: 2px 7px; border-radius: 5px; font-size: 10px;
  font-weight: 700; letter-spacing: .05em; background: rgba(0,0,0,.72); pointer-events: none;
}
.swipe-tag.left { left: 8px; color: #7cc4ff; }
.swipe-tag.right { right: 8px; color: #6ee7a8; }
.hint { color: var(--muted); font-size: 11px; }
.thumbs { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 8px; }
.thumb-btn {
  padding: 2px 7px; font-size: 11px; font-family: ui-monospace, SFMono-Regular, Menlo, monospace;
}
`;

/** Render a self-contained interactive animation inspector for one video or website sprite. */
export function renderInspectorHtml(meta, _rawSpritePng = null) {
  const title = meta.source?.type === "video"
    ? `Video Sprite Inspector — ${escapeHtml(meta.source.path.split("/").pop())}`
    : `Web Sprite Inspector — ${escapeHtml(meta.source?.url ?? "capture")}`;

  const data = {
    frameCount: meta.frameCount,
    frameWidth: meta.frameWidth,
    frameHeight: meta.frameHeight,
    cols: meta.cols,
    fps: meta.fps,
    timestampsMs: meta.timestampsMs ?? [],
    events: meta.events ?? [],
    motion: meta.motion ?? { curve: [], perFrame: [] },
    rawFile: meta.rawSprite?.file ?? "sprite-raw.png",
    labeledFile: meta.labeledSprite?.file ?? "sprite.png",
  };

  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<title>${title}</title>
<style>${SHARED_CSS}</style>
</head>
<body>
<header>
  <div>
    <h1>${title}</h1>
    <div class="meta">${meta.frameCount} frames · ${meta.frameWidth}×${meta.frameHeight} · ${meta.fps} fps · motion: frames ${meta.motion?.firstMotionFrame ?? -1}..${meta.motion?.settleFrame ?? -1} (${meta.motion?.activeDurationMs ?? 0}ms, peak #${meta.motion?.peakMotionFrame ?? -1})</div>
  </div>
  <span class="badge info">${escapeHtml(meta.kind)}</span>
</header>
<main>
  <div class="toolbar">
    <button id="btnPlay">Play (Space)</button>
    <button id="btnPrev">← Prev</button>
    <button id="btnNext">Next →</button>
    <label class="meta">Speed
      <select id="selSpeed">
        <option value="0.1">0.1×</option>
        <option value="0.25">0.25×</option>
        <option value="0.5">0.5×</option>
        <option value="1" selected>1×</option>
      </select>
    </label>
    <label class="meta">Zoom
      <select id="selZoom">
        <option value="0.75">0.75×</option>
        <option value="1" selected>1×</option>
        <option value="1.5">1.5×</option>
        <option value="2">2×</option>
      </select>
    </label>
    <button id="btnOnion">Onion Skin: Off</button>
    <span class="spacer"></span>
    <span id="frameInfo" class="mono"></span>
  </div>

  <div class="scrubber">
    <span class="mono" id="lblIdx">#00</span>
    <input id="slider" type="range" min="0" max="${Math.max(0, meta.frameCount - 1)}" value="0" />
    <span class="mono" id="lblTime">0.000s</span>
  </div>

  <div class="stage-card" style="display:flex;justify-content:center;align-items:center;min-height:220px;">
    <div id="win" class="sprite-win">
      <img id="imgPrev" src="${escapeHtml(data.rawFile)}" alt="previous frame" style="opacity:0;" />
      <img id="imgCur" src="${escapeHtml(data.rawFile)}" alt="current frame" />
    </div>
  </div>

  <div class="chart-wrap">
    <div style="display:flex;justify-content:space-between;margin-bottom:6px;">
      <strong style="font-size:12px;">Frame-to-Frame Motion Velocity Curve</strong>
      <span class="hint">Click chart to jump to frame · Cyan markers = interaction events</span>
    </div>
    <svg id="chart" viewBox="0 0 1000 120" preserveAspectRatio="none"></svg>
  </div>

  <div class="stage-card">
    <div style="display:flex;justify-content:space-between;align-items:center;margin-bottom:8px;">
      <strong>Complete Single Sprite Sheet (${escapeHtml(data.labeledFile)})</strong>
      <span class="hint">Right-click → Save Image or inspect frame-by-frame above</span>
    </div>
    <img class="strip-img" src="${escapeHtml(data.labeledFile)}" alt="Labeled sprite sheet" />
  </div>
</main>
<script>
const D = ${safeJsonScript(data)};
let idx = 0, playing = false, timer = null, onion = false, zoom = 1, speed = 1;
const win = document.getElementById('win');
const imgCur = document.getElementById('imgCur');
const imgPrev = document.getElementById('imgPrev');
const slider = document.getElementById('slider');
const lblIdx = document.getElementById('lblIdx');
const lblTime = document.getElementById('lblTime');
const frameInfo = document.getElementById('frameInfo');
const btnPlay = document.getElementById('btnPlay');
const btnOnion = document.getElementById('btnOnion');
const chart = document.getElementById('chart');

function posImg(img, i) {
  const c = i % D.cols, r = Math.floor(i / D.cols);
  img.style.transform = 'translate(' + (-c * D.frameWidth * zoom) + 'px,' + (-r * D.frameHeight * zoom) + 'px)';
  img.style.width = (D.cols * D.frameWidth * zoom) + 'px';
  img.style.height = (Math.ceil(D.frameCount / D.cols) * D.frameHeight * zoom) + 'px';
}

function drawChart() {
  const n = Math.max(1, D.frameCount);
  const curve = D.motion.curve || [];
  let pts = '';
  for (let i = 0; i < n; i++) {
    const x = n > 1 ? (i / (n - 1)) * 1000 : 500;
    const y = 110 - (curve[i] || 0) * 96;
    pts += x.toFixed(1) + ',' + y.toFixed(1) + ' ';
  }
  const evLines = (D.events || []).filter(e => e.type !== 'wait').map(e => {
    const x = n > 1 ? (e.frameIndex / (n - 1)) * 1000 : 0;
    return '<line x1="'+x+'" y1="0" x2="'+x+'" y2="120" stroke="#38bdf8" stroke-dasharray="3 3" stroke-width="1.5"/>' +
      '<text x="'+(x+4)+'" y="12" fill="#38bdf8" font-size="10" font-family="monospace">'+e.type.toUpperCase()+'</text>';
  }).join('');
  const curX = n > 1 ? (idx / (n - 1)) * 1000 : 0;
  chart.innerHTML =
    '<rect x="0" y="0" width="1000" height="120" fill="#0d0f15"/>' +
    evLines +
    '<polyline fill="none" stroke="#4ade80" stroke-width="2" points="' + pts + '"/>' +
    '<line x1="'+curX+'" y1="0" x2="'+curX+'" y2="120" stroke="#ffffff" stroke-width="1.5"/>';
}

function render() {
  win.style.width = (D.frameWidth * zoom) + 'px';
  win.style.height = (D.frameHeight * zoom) + 'px';
  posImg(imgCur, idx);
  posImg(imgPrev, Math.max(0, idx - 1));
  imgPrev.style.opacity = onion && idx > 0 ? '0.45' : '0';
  imgCur.style.opacity = onion && idx > 0 ? '0.72' : '1';
  slider.value = String(idx);
  const t0 = D.timestampsMs[0] || 0;
  const t = ((D.timestampsMs[idx] || 0) - t0) / 1000;
  const m = (D.motion.perFrame || [])[idx];
  lblIdx.textContent = '#' + String(idx).padStart(2, '0') + '/' + String(D.frameCount - 1).padStart(2, '0');
  lblTime.textContent = t.toFixed(3) + 's';
  frameInfo.textContent = m ? ('stepMAE=' + m.deltaFromPrevMae.toFixed(3) + '  changedFromPrev=' + m.changedFromPrevPct.toFixed(2) + '%') : '';
  drawChart();
}

function stop() { playing = false; clearInterval(timer); timer = null; btnPlay.textContent = 'Play (Space)'; }
function play() {
  stop(); playing = true; btnPlay.textContent = 'Pause (Space)';
  const dt = Math.max(16, Math.round(1000 / (D.fps * speed)));
  timer = setInterval(() => { idx = (idx + 1) % D.frameCount; render(); }, dt);
}

btnPlay.onclick = () => playing ? stop() : play();
document.getElementById('btnPrev').onclick = () => { stop(); idx = (idx - 1 + D.frameCount) % D.frameCount; render(); };
document.getElementById('btnNext').onclick = () => { stop(); idx = (idx + 1) % D.frameCount; render(); };
slider.oninput = () => { stop(); idx = Number(slider.value); render(); };
document.getElementById('selSpeed').onchange = (e) => { speed = Number(e.target.value); if (playing) play(); };
document.getElementById('selZoom').onchange = (e) => { zoom = Number(e.target.value); render(); };
btnOnion.onclick = () => { onion = !onion; btnOnion.textContent = 'Onion Skin: ' + (onion ? 'On' : 'Off'); btnOnion.classList.toggle('active', onion); render(); };
chart.onclick = (e) => {
  const r = chart.getBoundingClientRect();
  const frac = Math.max(0, Math.min(1, (e.clientX - r.left) / Math.max(1, r.width)));
  stop(); idx = Math.round(frac * (D.frameCount - 1)); render();
};
window.addEventListener('keydown', (e) => {
  if (e.code === 'Space') { e.preventDefault(); playing ? stop() : play(); }
  else if (e.key === 'ArrowLeft') { stop(); idx = (idx - 1 + D.frameCount) % D.frameCount; render(); }
  else if (e.key === 'ArrowRight') { stop(); idx = (idx + 1) % D.frameCount; render(); }
});
render();
</script>
</body>
</html>`;
}

/** Render a rich interactive REF vs OURS vs DIFF parity & interaction comparison viewer. */
export function renderComparisonHtml(report) {
  const name = escapeHtml(report.name || "Parity Comparison");
  const statusClass = report.passed ? "pass" : "fail";
  const statusLabel = report.passed ? "PASS" : "FAIL";
  const s = report.summary;

  const clientData = {
    frameCount: report.frameCount,
    frameWidth: report.frameWidth,
    frameHeight: report.frameHeight,
    cols: report.spriteGrid.cols,
    fps: report.fps || 20,
    frames: report.frames,
    refCurve: report.motion?.ref?.curve ?? [],
    oursCurve: report.motion?.ours?.curve ?? [],
    refArea: report.motion?.envelopes?.refArea ?? [],
    oursArea: report.motion?.envelopes?.oursArea ?? [],
    refLuma: report.motion?.envelopes?.refLuma ?? [],
    oursLuma: report.motion?.envelopes?.oursLuma ?? [],
    events: report.interaction?.refEvents ?? [],
    refFile: report.files.refRawSprite,
    oursFile: report.files.oursRawSprite,
    diffFile: report.files.diffRawSprite,
    combinedFile: report.files.combinedSprite,
  };

  const checksRows = (report.interaction?.checks ?? [])
    .map((c) => {
      const cls = c.status === "pass" ? "pill-ok" : c.status === "skip" ? "pill-skip" : "pill-fail";
      return `<tr><td class="mono">${escapeHtml(c.id)}</td><td class="${cls}">${escapeHtml(c.status.toUpperCase())}</td><td>${escapeHtml(c.detail)}</td></tr>`;
    })
    .join("");

  const stateRows = ["before", "after"].map((stage) => {
    const rSnap = (report.interaction?.refStates ?? []).find((x) => x.tag === stage);
    const oSnap = (report.interaction?.oursStates ?? []).find((x) => x.tag === stage);
    return `<tr>
      <td class="mono">${stage}</td>
      <td class="mono">${escapeHtml((rSnap?.text ?? []).slice(0, 12).join(" | ") || "(none)")}</td>
      <td class="mono">${escapeHtml((oSnap?.text ?? []).slice(0, 12).join(" | ") || "(none)")}</td>
    </tr>`;
  }).join("");

  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8" />
<title>bhoo-parity · ${name}</title>
<style>${SHARED_CSS}</style>
</head>
<body>
<header>
  <div>
    <h1>bhoo-parity · ${name}</h1>
    <div class="meta">REF: ${escapeHtml(report.refLabel)} &nbsp;|&nbsp; OURS: ${escapeHtml(report.oursLabel)}</div>
  </div>
  <span class="badge ${statusClass}">${statusLabel} · mean diff ${s.meanChangedPct.toFixed(2)}% · SSIM ${s.meanSsim.toFixed(4)}</span>
</header>
<main>
  <div class="cards">
    <div class="stat"><div class="k">Frames / ROI</div><div class="v">${report.frameCount} (${report.frameWidth}×${report.frameHeight})</div></div>
    <div class="stat"><div class="k">ROI Mean Diff %</div><div class="v" style="color:${(s.roiMeanChangedPct ?? s.meanChangedPct) <= (report.thresholds.maxRoiChangedPct ?? 8) ? "var(--good)" : "var(--bad)"}">${(s.roiMeanChangedPct ?? s.meanChangedPct).toFixed(2)}%</div></div>
    <div class="stat"><div class="k">ROI Worst Frame %</div><div class="v">${(s.roiWorstChangedPct ?? s.worstChangedPct).toFixed(2)}% (#${s.worstFrameIndex})</div></div>
    <div class="stat"><div class="k">ROI SSIM / Active MAE</div><div class="v">${(s.roiMeanSsim ?? s.meanSsim).toFixed(4)} / ${(s.roiActiveMae ?? s.meanMae).toFixed(2)}</div></div>
    <div class="stat"><div class="k">Color &amp; Luma Bias</div><div class="v">L${(s.roiMeanLumaBias ?? 0) >= 0 ? "+" : ""}${(s.roiMeanLumaBias ?? 0).toFixed(1)} [${(s.roiMeanRgbBias ?? [0,0,0]).map((v) => (v >= 0 ? "+" : "") + v.toFixed(0)).join(",")}]</div></div>
    <div class="stat"><div class="k">Shape / Glow Corr</div><div class="v">${(report.motion.envelopes?.areaCorrelation?.correlation ?? 1).toFixed(3)} / ${(report.motion.envelopes?.lumaCorrelation?.correlation ?? 1).toFixed(3)}</div></div>
  </div>
  <div class="hint" style="padding:0 4px;">Signed Diff Legend: <span style="color:#ffbe3c;font-weight:600;">ORANGE = OURS brighter</span> · <span style="color:#46d2ff;font-weight:600;">CYAN = OURS darker</span> · <span style="color:#eb5aff;font-weight:600;">MAGENTA = hue/color shift</span></div>

  <div class="toolbar">
    <button id="modeSide" class="active">1 · Side-by-Side (REF / OURS / DIFF)</button>
    <button id="modeSwipe">2 · Swipe Curtain</button>
    <button id="modeOnion">3 · Onion Skin</button>
    <button id="modeSheet">4 · Full Combined Sprite</button>
    <span class="spacer"></span>
    <button id="btnPlay">Play (Space)</button>
    <button id="btnPrev">←</button>
    <button id="btnNext">→</button>
    <button id="btnWorst">Jump to Worst (#${s.worstFrameIndex})</button>
    <select id="selSpeed">
      <option value="0.1">0.1×</option>
      <option value="0.25">0.25×</option>
      <option value="0.5" selected>0.5×</option>
      <option value="1">1×</option>
    </select>
    <select id="selZoom">
      <option value="0.75">0.75×</option>
      <option value="1" selected>1×</option>
      <option value="1.5">1.5×</option>
    </select>
  </div>

  <div class="scrubber">
    <span class="mono" id="lblIdx">#00</span>
    <input id="slider" type="range" min="0" max="${Math.max(0, report.frameCount - 1)}" value="0" />
    <span class="mono" id="lblMetrics"></span>
  </div>

  <div class="stage-card" id="stageSide">
    <div class="grid-3">
      <div class="pane">
        <div class="pane-title ref">REF (${escapeHtml(report.refKind)})</div>
        <div id="winRef" class="sprite-win"><img id="imgRef" src="${escapeHtml(clientData.refFile)}" alt="REF" /></div>
      </div>
      <div class="pane">
        <div class="pane-title ours">OURS (libbhoo)</div>
        <div id="winOurs" class="sprite-win"><img id="imgOurs" src="${escapeHtml(clientData.oursFile)}" alt="OURS" /></div>
      </div>
      <div class="pane">
        <div class="pane-title diff">PIXEL DIFF HEATMAP</div>
        <div id="winDiff" class="sprite-win"><img id="imgDiff" src="${escapeHtml(clientData.diffFile)}" alt="DIFF" /></div>
      </div>
    </div>
  </div>

  <div class="stage-card" id="stageSwipe" style="display:none;text-align:center;">
    <div style="margin-bottom:10px;display:flex;align-items:center;justify-content:center;gap:10px;">
      <span class="hint">Split Position</span>
      <input id="swipeRange" type="range" min="0" max="100" value="50" style="max-width:340px;" />
      <span id="swipePct" class="mono">50%</span>
    </div>
    <div id="swipeBox" class="sprite-win swipe-wrap">
      <img id="swipeOurs" src="${escapeHtml(clientData.oursFile)}" alt="OURS" />
      <img id="swipeRef" src="${escapeHtml(clientData.refFile)}" alt="REF" />
      <div id="swipeDiv" class="swipe-divider" style="left:50%;"></div>
      <div class="swipe-tag left">REF</div>
      <div class="swipe-tag right">OURS</div>
    </div>
  </div>

  <div class="stage-card" id="stageOnion" style="display:none;text-align:center;">
    <div style="margin-bottom:10px;display:flex;align-items:center;justify-content:center;gap:10px;">
      <span class="hint">OURS Opacity over REF</span>
      <input id="onionRange" type="range" min="0" max="100" value="50" style="max-width:340px;" />
      <span id="onionPct" class="mono">50%</span>
    </div>
    <div id="onionBox" class="sprite-win swipe-wrap">
      <img id="onionRef" src="${escapeHtml(clientData.refFile)}" alt="REF" />
      <img id="onionOurs" src="${escapeHtml(clientData.oursFile)}" alt="OURS" style="opacity:0.5;" />
    </div>
  </div>

  <div class="stage-card" id="stageSheet" style="display:none;">
    <div style="margin-bottom:8px;"><strong>Unified Frame-by-Frame Comparison Sprite (${escapeHtml(clientData.combinedFile)})</strong></div>
    <img class="strip-img" src="${escapeHtml(clientData.combinedFile)}" alt="Combined REF / OURS / DIFF sprite" />
  </div>

  <div class="chart-wrap">
    <div style="display:flex;justify-content:space-between;margin-bottom:6px;">
      <strong style="font-size:12px;">Timeline: Diff % (Red) · REF Motion (Blue) · OURS Motion (Green)</strong>
      <span class="hint">Click anywhere to inspect frame · Dashed cyan = interaction events</span>
    </div>
    <svg id="chart" viewBox="0 0 1000 120" preserveAspectRatio="none"></svg>
  </div>

  <div class="stage-card">
    <strong style="display:block;margin-bottom:8px;">Interaction & Animation Parity Checks</strong>
    <table>
      <thead><tr><th>Check</th><th>Status</th><th>Details</th></tr></thead>
      <tbody>${checksRows}</tbody>
    </table>
  </div>

  <div class="stage-card">
    <strong style="display:block;margin-bottom:8px;">Rendered Text & Semantic State Snapshots (Before → After)</strong>
    <table>
      <thead><tr><th>Stage</th><th>REF State</th><th>OURS (libbhoo) State</th></tr></thead>
      <tbody>${stateRows}</tbody>
    </table>
  </div>
</main>
<script>
const D = ${safeJsonScript(clientData)};
let idx = 0, mode = 'side', playing = false, timer = null, speed = 0.5, zoom = 1, split = 50, onionAlpha = 50;

const stages = {
  side: document.getElementById('stageSide'),
  swipe: document.getElementById('stageSwipe'),
  onion: document.getElementById('stageOnion'),
  sheet: document.getElementById('stageSheet'),
};
const modeBtns = {
  side: document.getElementById('modeSide'),
  swipe: document.getElementById('modeSwipe'),
  onion: document.getElementById('modeOnion'),
  sheet: document.getElementById('modeSheet'),
};
const slider = document.getElementById('slider');
const lblIdx = document.getElementById('lblIdx');
const lblMetrics = document.getElementById('lblMetrics');
const btnPlay = document.getElementById('btnPlay');
const chart = document.getElementById('chart');

function positionSprite(win, img, frameIdx) {
  const c = frameIdx % D.cols, r = Math.floor(frameIdx / D.cols);
  const w = D.frameWidth * zoom, h = D.frameHeight * zoom;
  win.style.width = w + 'px';
  win.style.height = h + 'px';
  img.style.width = (D.cols * w) + 'px';
  img.style.height = (Math.ceil(D.frameCount / D.cols) * h) + 'px';
  img.style.transform = 'translate(' + (-c * w) + 'px,' + (-r * h) + 'px)';
}

function drawChart() {
  const n = Math.max(1, D.frameCount);
  const maxDiff = Math.max(5, ...D.frames.map(f => f.roiChangedPct ?? f.changedPct));
  const maxArea = Math.max(1, ...D.refArea, ...D.oursArea);
  const poly = (arr, maxVal, color, dash = '') => {
    const pts = arr.map((v, i) => {
      const x = n > 1 ? (i / (n - 1)) * 1000 : 500;
      const y = 110 - Math.min(1, v / maxVal) * 94;
      return x.toFixed(1) + ',' + y.toFixed(1);
    }).join(' ');
    return '<polyline fill="none" stroke="' + color + '" stroke-width="2" ' + (dash ? 'stroke-dasharray="' + dash + '" ' : '') + 'points="' + pts + '"/>';
  };
  const evLines = (D.events || []).filter(e => e.type !== 'wait').map(e => {
    const x = n > 1 ? (Math.min(n - 1, e.frameIndex) / Math.max(1, n - 1)) * 1000 : 0;
    return '<line x1="'+x+'" y1="0" x2="'+x+'" y2="120" stroke="#38bdf8" stroke-dasharray="3 3" stroke-width="1.4"/>' +
      '<text x="'+(x+4)+'" y="12" fill="#38bdf8" font-size="10" font-family="monospace">'+e.type.toUpperCase()+'</text>';
  }).join('');
  const curX = n > 1 ? (idx / (n - 1)) * 1000 : 0;
  chart.innerHTML =
    '<rect x="0" y="0" width="1000" height="120" fill="#0d0f15"/>' +
    evLines +
    poly(D.refArea.slice(0, n), maxArea, '#60a5fa') +
    poly(D.oursArea.slice(0, n), maxArea, '#4ade80') +
    poly(D.frames.map(f => f.roiChangedPct ?? f.changedPct), maxDiff, '#f87171', '4 2') +
    '<line x1="'+curX+'" y1="0" x2="'+curX+'" y2="120" stroke="#ffffff" stroke-width="1.5"/>';
}

function render() {
  positionSprite(document.getElementById('winRef'), document.getElementById('imgRef'), idx);
  positionSprite(document.getElementById('winOurs'), document.getElementById('imgOurs'), idx);
  positionSprite(document.getElementById('winDiff'), document.getElementById('imgDiff'), idx);

  const swipeBox = document.getElementById('swipeBox');
  const swipeRef = document.getElementById('swipeRef');
  const swipeOurs = document.getElementById('swipeOurs');
  positionSprite(swipeBox, swipeOurs, idx);
  positionSprite(swipeBox, swipeRef, idx);
  const c = idx % D.cols, r = Math.floor(idx / D.cols);
  const w = D.frameWidth * zoom, h = D.frameHeight * zoom;
  const clipLeft = c * w;
  const clipRight = (D.cols - c - 1) * w + w * (1 - split / 100);
  const clipTop = r * h;
  const clipBot = (Math.ceil(D.frameCount / D.cols) - r - 1) * h;
  swipeRef.style.clipPath = 'inset(' + clipTop + 'px ' + clipRight + 'px ' + clipBot + 'px ' + clipLeft + 'px)';
  document.getElementById('swipeDiv').style.left = split + '%';

  const onionBox = document.getElementById('onionBox');
  const onionRef = document.getElementById('onionRef');
  const onionOurs = document.getElementById('onionOurs');
  positionSprite(onionBox, onionRef, idx);
  positionSprite(onionBox, onionOurs, idx);
  onionOurs.style.opacity = String(onionAlpha / 100);

  const f = D.frames[idx];
  slider.value = String(idx);
  lblIdx.textContent = '#' + String(idx).padStart(2, '0') + '/' + String(D.frameCount - 1).padStart(2, '0');
  lblMetrics.textContent = f
    ? ('t=' + (f.timeMs / 1000).toFixed(3) + 's  ROI=' + (f.roiChangedPct ?? f.changedPct).toFixed(2) + '%  ΔL=' + ((f.roiLumaBias ?? 0) >= 0 ? '+' : '') + (f.roiLumaBias ?? 0).toFixed(1) + '  SSIM=' + (f.roiSsim ?? f.ssim).toFixed(4) + '  H:' + (f.refShape?.height ?? 0) + 'vs' + (f.oursShape?.height ?? 0) + 'px')
    : '';
  drawChart();
}

function setMode(m) {
  mode = m;
  for (const k of Object.keys(stages)) {
    stages[k].style.display = k === m ? '' : 'none';
    modeBtns[k].classList.toggle('active', k === m);
  }
}
function stop() { playing = false; clearInterval(timer); timer = null; btnPlay.textContent = 'Play (Space)'; }
function play() {
  stop(); playing = true; btnPlay.textContent = 'Pause (Space)';
  const dt = Math.max(16, Math.round(1000 / (D.fps * speed)));
  timer = setInterval(() => { idx = (idx + 1) % D.frameCount; render(); }, dt);
}

for (const k of Object.keys(modeBtns)) modeBtns[k].onclick = () => setMode(k);
btnPlay.onclick = () => playing ? stop() : play();
document.getElementById('btnPrev').onclick = () => { stop(); idx = (idx - 1 + D.frameCount) % D.frameCount; render(); };
document.getElementById('btnNext').onclick = () => { stop(); idx = (idx + 1) % D.frameCount; render(); };
document.getElementById('btnWorst').onclick = () => { stop(); idx = ${s.worstFrameIndex}; render(); };
slider.oninput = () => { stop(); idx = Number(slider.value); render(); };
document.getElementById('selSpeed').onchange = (e) => { speed = Number(e.target.value); if (playing) play(); };
document.getElementById('selZoom').onchange = (e) => { zoom = Number(e.target.value); render(); };
document.getElementById('swipeRange').oninput = (e) => { split = Number(e.target.value); document.getElementById('swipePct').textContent = split + '%'; render(); };
document.getElementById('onionRange').oninput = (e) => { onionAlpha = Number(e.target.value); document.getElementById('onionPct').textContent = onionAlpha + '%'; render(); };
chart.onclick = (e) => {
  const r = chart.getBoundingClientRect();
  const frac = Math.max(0, Math.min(1, (e.clientX - r.left) / Math.max(1, r.width)));
  stop(); idx = Math.round(frac * (D.frameCount - 1)); render();
};
window.addEventListener('keydown', (e) => {
  if (e.code === 'Space') { e.preventDefault(); playing ? stop() : play(); }
  else if (e.key === 'ArrowLeft') { stop(); idx = (idx - 1 + D.frameCount) % D.frameCount; render(); }
  else if (e.key === 'ArrowRight') { stop(); idx = (idx + 1) % D.frameCount; render(); }
  else if (e.key === '1') setMode('side');
  else if (e.key === '2') setMode('swipe');
  else if (e.key === '3') setMode('onion');
  else if (e.key === '4') setMode('sheet');
});
render();
</script>
</body>
</html>`;
}
