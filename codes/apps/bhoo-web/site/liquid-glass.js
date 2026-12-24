import { paintPacket } from './canvas-painter.js';
const canvas = document.querySelector('canvas'), ctx = canvas.getContext('2d', { alpha: false });
const statusEl = document.querySelector('#status');
let engine;
try {
  const bytes = await fetch('./bhoo.wasm').then(r => { if (!r.ok) throw new Error('HTTP ' + r.status); return r.arrayBuffer(); });
  const mod = await WebAssembly.compile(bytes);
  const imports = {};
  for (const imp of WebAssembly.Module.imports(mod)) {
    imports[imp.module] ||= {};
    if (imp.kind === 'function') imports[imp.module][imp.name] = () => 0;
  }
  engine = (await WebAssembly.instantiate(mod, imports)).exports;
} catch (err) {
  statusEl.textContent = 'Failed to load Liquid Glass WASM: ' + err.message;
  throw err;
}
engine.bhoo_reset(10014);
ctx.save();
for (let code = 32; code < 127; code++) {
  const ch = String.fromCharCode(code);
  ctx.font = '400 100px Arial, sans-serif'; const w400 = ctx.measureText(ch).width / 100;
  ctx.font = '500 100px Arial, sans-serif'; const w500 = ctx.measureText(ch).width / 100;
  ctx.font = '700 100px Arial, sans-serif'; const w700 = ctx.measureText(ch).width / 100;
  engine.bhoo_font_advance(code, w400, Math.max(w500, w700));
}
const fontBaselines = [400, 700].map(weight => {
  ctx.font = `${weight} 100px Arial, sans-serif`;
  const m = ctx.measureText('Hg');
  return ((m.fontBoundingBoxAscent ?? 80) - (m.fontBoundingBoxDescent ?? 20)) / 200;
});
ctx.restore();
engine.bhoo_font_baseline(...fontBaselines);

let raf = 0, queue = [], pointer = [NaN, NaN];
window.bhooLiquidGlass = { nodes: [], errors: [] };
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
function render(time) {
  raf = 0;
  try {
    const rect = canvas.getBoundingClientRect(), w = Math.max(1, rect.width || innerWidth), h = Math.max(1, rect.height || innerHeight), dpr = Math.min(devicePixelRatio || 1, 2);
    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    const e = queue.shift() || { x: pointer[0], y: pointer[1], flags: 0, key: 0, scroll: 0 };
    const ptr = engine.bhoo_frame(10014, w, h, time / 1000, e.x, e.y, e.flags, e.key, e.scroll, 16 | 32 | (1 << 8) | (matchMedia('(prefers-reduced-motion:reduce)').matches ? 2 : 0));
    const packet = new Uint8Array(engine.memory.buffer, ptr, engine.bhoo_packet_len());
    const frame = paintPacket(ctx, engine, packet, [0, 0, w, h], [0, 0, w, h]);
    bhooLiquidGlass.nodes = frame.semantics;
    bhooLiquidGlass.ready = true;
    document.querySelector('#status').hidden = true;
    if (frame.active || queue.length) request();
    else if (frame.wake >= 0) setTimeout(request, Math.max(1, frame.wake * 1000 - time));
  } catch (err) {
    bhooLiquidGlass.errors.push(String(err));
    console.error(err);
  }
}
function localPointer(e) { const r = canvas.getBoundingClientRect(); return [e.clientX - r.left, e.clientY - r.top]; }
for (const type of ['pointerdown', 'pointermove', 'pointerup', 'pointercancel']) {
  canvas.addEventListener(type, e => {
    pointer = localPointer(e);
    if (type === 'pointerdown') { canvas.focus(); canvas.setPointerCapture(e.pointerId); }
    push((e.pointerType === 'touch' ? 128 : 0) | ({ pointerdown: 1, pointerup: 2, pointercancel: 4 }[type] || 0));
  });
}
canvas.addEventListener('wheel', e => {
  e.preventDefault();
  pointer = localPointer(e);
  push(0, 0, e.deltaY * (e.deltaMode === 1 ? 40 : e.deltaMode === 2 ? innerHeight : 1));
}, { passive: false });
window.addEventListener('keydown', e => {
  const map = { Tab: 1, Enter: 2, ' ': 3, ArrowLeft: 4, ArrowRight: 5, ArrowUp: 6, ArrowDown: 7, Home: 8, End: 9, Escape: 10, Backspace: 0x08 };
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
