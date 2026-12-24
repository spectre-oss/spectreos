import { paintPacket } from './canvas-painter.js';

const SCENE = Number(window.LG_SCENE ?? 0);
const canvas = document.querySelector('canvas');
const ctx = canvas.getContext('2d', { alpha: false });
const statusEl = document.querySelector('#status');
const encoder = new TextEncoder();
const decoder = new TextDecoder();

let engine;
try {
  const wasmUrl = new URL('./liquid_glass.wasm', import.meta.url);
  const res = await fetch(wasmUrl);
  if (!res.ok) throw new Error('HTTP ' + res.status);
  const mod = await WebAssembly.compile(await res.arrayBuffer());
  const imports = {};
  for (const imp of WebAssembly.Module.imports(mod)) {
    imports[imp.module] ||= {};
    if (imp.kind === 'function') imports[imp.module][imp.name] = () => 0;
  }
  engine = (await WebAssembly.instantiate(mod, imports)).exports;
} catch (err) {
  statusEl.textContent = 'Failed to load: ' + err.message;
  throw err;
}

engine.lg_reset(SCENE);
ctx.save();
for (let code = 32; code < 127; code++) {
  const ch = String.fromCharCode(code);
  ctx.font = '400 100px Arial, sans-serif'; const w400 = ctx.measureText(ch).width / 100;
  ctx.font = '500 100px Arial, sans-serif'; const w500 = ctx.measureText(ch).width / 100;
  ctx.font = '700 100px Arial, sans-serif'; const w700 = ctx.measureText(ch).width / 100;
  engine.lg_font_advance(code, w400, Math.max(w500, w700));
}
const baselines = [400, 700].map(weight => {
  ctx.font = `${weight} 100px Arial, sans-serif`;
  const m = ctx.measureText('Hg');
  return ((m.fontBoundingBoxAscent ?? 80) - (m.fontBoundingBoxDescent ?? 20)) / 200;
});
ctx.restore();
engine.lg_font_baseline(...baselines);

let raf = 0, queue = [], pointer = [NaN, NaN], nodes = [], editor = null;
window.bhooLiquidGlass = { scene: SCENE, nodes: [], errors: [], ready: false };

function request() { if (!raf && !document.hidden) raf = requestAnimationFrame(render); }
function push(flags = 0, key = 0, scroll = 0) {
  const event = { flags, key, scroll, x: pointer[0], y: pointer[1] };
  const last = queue.at(-1);
  if (last && !(flags & 127) && !key && !(last.flags & 127) && !last.key) {
    event.scroll += last.scroll;
    queue[queue.length - 1] = event;
  } else {
    queue.push(event);
  }
  request();
}

function closeEditor() {
  if (editor) { editor.remove(); editor = null; }
}
function openEditor(n) {
  closeEditor();
  const rect = canvas.getBoundingClientRect();
  const [x, y, bw, bh] = n.bounds;
  editor = document.createElement('input');
  editor.type = 'text';
  editor.setAttribute('aria-label', n.label || 'Text input');
  const len = engine.lg_text_len();
  editor.value = len ? decoder.decode(new Uint8Array(engine.memory.buffer, engine.lg_text_ptr(), len)) : '';
  Object.assign(editor.style, {
    position: 'fixed',
    left: (rect.left + x) + 'px',
    top: (rect.top + y) + 'px',
    width: bw + 'px',
    height: bh + 'px',
    opacity: '0.01',
    border: '0',
    outline: 'none',
    background: 'transparent',
  });
  editor.oninput = () => {
    const bytes = encoder.encode(editor.value).subarray(0, 512);
    new Uint8Array(engine.memory.buffer, engine.lg_edit_buffer(), bytes.length).set(bytes);
    engine.lg_edit_commit(bytes.length);
    request();
  };
  editor.onkeydown = e => { if (e.key === 'Escape' || e.key === 'Enter') editor.blur(); };
  editor.onblur = () => { closeEditor(); request(); };
  document.body.append(editor);
  editor.focus();
}

function render(time) {
  raf = 0;
  try {
    const rect = canvas.getBoundingClientRect();
    const w = Math.max(1, rect.width || innerWidth);
    const h = Math.max(1, rect.height || innerHeight);
    const dpr = Math.min(devicePixelRatio || 1, 2);
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const e = queue.shift() || { x: pointer[0], y: pointer[1], flags: 0, key: 0, scroll: 0 };
    const reduced = matchMedia('(prefers-reduced-motion:reduce)').matches ? 1 : 0;
    const ptr = engine.lg_frame(SCENE, w, h, time / 1000, e.x, e.y, e.flags, e.key, e.scroll, reduced);
    const packet = new Uint8Array(engine.memory.buffer, ptr, engine.lg_packet_len());
    const frame = paintPacket(ctx, engine, packet, [0, 0, w, h], [0, 0, w, h]);
    nodes = frame.semantics;
    window.bhooLiquidGlass.nodes = nodes;
    window.bhooLiquidGlass.ready = true;
    statusEl.hidden = true;
    if (frame.active || queue.length) request();
    else if (frame.wake >= 0) setTimeout(request, Math.max(16, frame.wake * 1000 - time));
  } catch (err) {
    window.bhooLiquidGlass.errors.push(String(err));
    statusEl.hidden = false;
    statusEl.textContent = 'Render error: ' + err.message;
    console.error(err);
  }
}

function localPointer(e) { const r = canvas.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; }
for (const type of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel']) {
  canvas.addEventListener(type, e => {
    pointer = localPointer(e);
    if (type === 'pointerdown') {
      closeEditor();
      canvas.focus();
      try { canvas.setPointerCapture(e.pointerId); } catch {}
    }
    push((e.pointerType === 'touch' ? 128 : e.pointerType === 'pen' ? 256 : 0) | ({ pointerdown: 1, pointerup: 2, pointercancel: 4 }[type] || 0));
    if (type === 'pointerup') {
      const [px, py] = pointer;
      const n = nodes.find(n => n.role === 'text field' && px >= n.bounds[0] && px < n.bounds[0] + n.bounds[2] && py >= n.bounds[1] && py < n.bounds[1] + n.bounds[3]);
      if (n) openEditor(n);
    }
  });
}
canvas.addEventListener('wheel', e => {
  e.preventDefault();
  pointer = localPointer(e);
  push(0, 0, e.deltaY * (e.deltaMode === 1 ? 40 : e.deltaMode === 2 ? innerHeight : 1));
}, { passive: false });
window.addEventListener('keydown', e => {
  if (e.target === editor && e.key !== 'Escape') return;
  const map = { Tab: 1, Enter: 2, ' ': 3, ArrowLeft: 4, ArrowRight: 5, ArrowUp: 6, ArrowDown: 7, Home: 8, End: 9, Escape: 10, Backspace: 11 };
  let key = map[e.key] || 0;
  if (!key && e.key.length === 1) key = e.key.charCodeAt(0) + 1000;
  if (key) {
    e.preventDefault();
    push(16 | (e.shiftKey ? 64 : 0), key);
  }
});
window.addEventListener('resize', () => request());
document.addEventListener('visibilitychange', () => { if (document.hidden) { cancelAnimationFrame(raf); raf = 0; } else request(); });
request();
