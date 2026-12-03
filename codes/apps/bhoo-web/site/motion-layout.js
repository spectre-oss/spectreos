import { paintPacket } from './canvas-painter.js';

const canvas = document.querySelector('canvas');
const ctx = canvas.getContext('2d');
const status = document.querySelector('#status');
const slider = document.querySelector('input[type=range]');
const output = document.querySelector('output');

async function start() {
  const response = await fetch('bhoo.wasm');
  if (!response.ok) throw new Error('Could not load Bhoo');
  const engine = (await WebAssembly.instantiate(await response.arrayBuffer(), {})).instance.exports;
  engine.bhoo_reset();
  const reducedMotion = matchMedia('(prefers-reduced-motion: reduce)');
  let pendingFrame = 0;
  const input = [];
  let pointer = { x: NaN, y: NaN, flags: 0 };

  function request() {
    if (!pendingFrame) pendingFrame = requestAnimationFrame(render);
  }

  function render(ms) {
    pendingFrame = 0;
    const { width, height } = canvas.getBoundingClientRect();
    if (!width || !height) return;
    const scale = devicePixelRatio || 1;
    const pixelWidth = Math.round(width * scale);
    const pixelHeight = Math.round(height * scale);
    if (canvas.width !== pixelWidth || canvas.height !== pixelHeight) {
      canvas.width = pixelWidth;
      canvas.height = pixelHeight;
    }
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
    const { x, y, flags, scrollX = 0, scrollY = 0 } = input.shift() ?? pointer;
    const time = ms / 1000;
    const ptr = engine.bhoo_frame(width, height, time, x, y, flags, reducedMotion.matches, scrollX, scrollY);
    const packet = new Uint8Array(engine.memory.buffer, ptr, engine.bhoo_packet_len());
    const bounds = [0, 0, width, height];
    const frame = paintPacket(ctx, engine, packet, bounds, bounds);
    const progress = Math.round(engine.bhoo_motion_progress() * 100);
    slider.value = progress;
    document.querySelector('#trigger-counts').textContent =
      `Collision — entered ${engine.bhoo_motion_trigger_count(0)} · exited ${engine.bhoo_motion_trigger_count(1)}`;
    output.value = progress + '%';
    if (frame.active || frame.wake >= 0 || input.length) request();
  }

  for (const [event, flags] of [['pointerdown', 1], ['pointermove', 0], ['pointerup', 2], ['pointercancel', 4]]) {
    canvas.addEventListener(event, e => {
      if (event === 'pointerdown') canvas.setPointerCapture(e.pointerId);
      const { left, top } = canvas.getBoundingClientRect();
      const touch = e.pointerType === 'touch' ? 128 : 0;
      pointer = { x: e.clientX - left, y: e.clientY - top, flags: touch };
      const next = { ...pointer, flags: touch | flags, move: event === 'pointermove' };
      if (next.move && input.at(-1)?.move) input[input.length - 1] = next;
      else input.push(next);
      request();
    });
  }

  canvas.addEventListener('wheel', event => {
    event.preventDefault();
    const { left, top, height } = canvas.getBoundingClientRect();
    const scale = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? height : 1;
    pointer = { x: event.clientX - left, y: event.clientY - top, flags: 0 };
    input.push({ ...pointer, scrollX: event.deltaX * scale, scrollY: event.deltaY * scale });
    request();
  }, { passive: false });

  for (const [id, returnEdge] of [['#expand', false], ['#collapse', true]]) {
    document.querySelector(id).onclick = () => {
      engine.bhoo_motion_play_edge(returnEdge);
      request();
    };
  }
  for (const [id, gesture] of [['#spring', 0], ['#rotate', 1], ['#nested-scroll', 2]]) {
    document.querySelector(id).onclick = () => {
      engine.bhoo_motion_select_gesture(gesture);
      request();
    };
  }
  document.querySelector('#settle').onclick = () => {
    engine.bhoo_motion_settle();
    request();
  };
  document.querySelector('#auto').onchange = event => {
    engine.bhoo_motion_set_auto(event.target.checked);
    request();
  };
  slider.oninput = () => {
    engine.bhoo_motion_seek(Number(slider.value) / 100);
    request();
  };
  new ResizeObserver(request).observe(canvas);
  reducedMotion.addEventListener('change', request);
  status.hidden = true;
  request();
}

start().catch(error => { status.textContent = error.message; });
