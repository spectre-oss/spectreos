import assert from 'node:assert/strict';
import { writeFile } from 'node:fs/promises';

const app = process.env.INSTALLER_URL ?? 'http://127.0.0.1:8789/';
const debug = process.env.CHROME_DEBUG_URL ?? 'http://127.0.0.1:9792';
const page = (await (await fetch(`${debug}/json/list`)).json()).find(tab => tab.type === 'page');
assert.ok(page, 'Start Chromium with remote debugging and an open tab');
const socket = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve, reject) => {
  socket.addEventListener('open', resolve, { once: true });
  socket.addEventListener('error', reject, { once: true });
});
const width = Number(process.env.VIEWPORT_WIDTH ?? 1024);
const height = Number(process.env.VIEWPORT_HEIGHT ?? 640);
let id = 0;
function call(method, params = {}) {
  const request = ++id;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => reject(Error(`${method} timed out`)), 5000);
    function receive({ data }) {
      const reply = JSON.parse(data);
      if (reply.id !== request) return;
      clearTimeout(timer);
      socket.removeEventListener('message', receive);
      if (reply.error) reject(Error(reply.error.message));
      else resolve(reply.result);
    }
    socket.addEventListener('message', receive);
    socket.send(JSON.stringify({ id: request, method, params }));
  });
}
async function evaluate(expression) {
  const result = await call('Runtime.evaluate', { expression, awaitPromise: true, returnByValue: true });
  if (result.exceptionDetails) throw Error(result.exceptionDetails.exception?.description ?? result.exceptionDetails.text);
  return result.result.value;
}
async function until(expression) {
  for (let tries = 0; tries < 240; tries++) {
    const value = await evaluate(expression);
    if (value) return value;
    await new Promise(resolve => setTimeout(resolve, 50));
  }
  throw Error(`Timed out waiting for ${expression}`);
}

try {
  await call('Page.enable');
  await call('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 1, mobile: false });
  await call('Page.addScriptToEvaluateOnNewDocument', { source: `
    const fetchOriginal = window.fetch;
    window.fetch = async (...args) => {
      const response = await fetchOriginal(...args);
      if (args[0].startsWith('/scan')) window.scanResult = await response.clone().text();
      return response;
    };
  ` });
  await call('Page.navigate', { url: app });
  await until(`document.querySelector('#app')?.width === ${width}`);
  assert.equal(await evaluate(`document.querySelector('#error').hidden`), true);
  assert.equal(await evaluate(`document.querySelectorAll('iframe, nav, aside').length`), 0);
  const initial = await evaluate(`document.querySelector('#app').toDataURL()`);
  const phone = Number(process.env.PHONE ?? 2);
  const buttons = await evaluate(`(async () => {
    const { instance: { exports: e } } = await WebAssembly.instantiate(await (await fetch('/installer.wasm')).arrayBuffer());
    function find(labelText) {
    const offset = e.draw(${width}, ${height}, NaN, NaN, 0, 0);
    const bytes = new Uint8Array(e.memory.buffer, offset, e.packet_len());
    const label = new TextEncoder().encode(labelText);
    const i = bytes.findLastIndex((b, pos) => b === label[0] && label.every((v, n) => bytes[pos + n] === v));
    if (i < 40) throw Error('Missing ' + labelText);
    const rect = new DataView(bytes.buffer, bytes.byteOffset + i - 40, 16);
    return { x: rect.getFloat32(0, true) + rect.getFloat32(8, true) / 2,
      y: rect.getFloat32(4, true) + rect.getFloat32(12, true) / 2 };
    }
    const buttons = [];
    for (const title of ['Continue', 'SpectreOS ']) {
      const button = find(title);
      buttons.push(button);
      e.draw(${width}, ${height}, button.x, button.y, 1, 0.01);
      e.draw(${width}, ${height}, button.x, button.y, 2, 0.03);
      e.advance();
      if (e.page() === 1) { e.choose_phone(${phone}); e.advance(); }
    }
    e.preview_mode();
    e.detection(9);
    buttons.push(find('Simulate installation'));
    return buttons;
  })()`);
  async function click({ x, y }) {
    await call('Input.dispatchMouseEvent', { type: 'mousePressed', x, y, button: 'left', clickCount: 1 });
    await call('Input.dispatchMouseEvent', { type: 'mouseReleased', x, y, button: 'left', clickCount: 1 });
  }
  assert.equal(await evaluate("document.querySelector('#app').dataset.page"), 'intro');
  assert.ok(await evaluate('document.documentElement.scrollHeight <= innerHeight'), 'Intro fits without scrolling');
  if (process.env.REQUIRE_SHADER) await until("document.querySelector('#aurora')?.dataset.rendered");
  assert.equal(await evaluate("document.querySelector('#app').getContext('2d').getImageData(0, 0, 1, 1).data[3]"), 0);
  if (process.env.INTRO_SCREENSHOT) {
    const { data } = await call('Page.captureScreenshot', { format: 'png' });
    await writeFile(process.env.INTRO_SCREENSHOT, Buffer.from(data, 'base64'));
  }
  async function pageIs(page) {
    await until(`document.querySelector('#app').dataset.page === '${page}'`);
    await until("!document.querySelector('#scene').getAnimations().some(animation => animation.playState === 'running')");
  }
  await click(buttons[0]);
  await pageIs('phone');
  const frames = await evaluate(`[...document.querySelectorAll('.phone-card .phone')].map(phone => {
    const box = phone.getBoundingClientRect();
    return { width: box.width, height: box.height, bottom: box.bottom };
  })`);
  const [pixel, poco] = frames;
  const near = (actual, expected) => assert.ok(Math.abs(actual - expected) < 0.003);
  near(pixel.width / pixel.height, 69.4 / 144);
  near(poco.width / poco.height, 75.2 / 155.5);
  near(pixel.width / poco.width, 69.4 / 75.2);
  assert.ok(Math.abs(pixel.bottom - poco.bottom) < 0.1);
  await evaluate(`(() => {
    const search = document.querySelector('#phone-search');
    search.value = '${phone === 2 ? 'beryllium' : 'Pixel 4a'}';
    search.dispatchEvent(new Event('input'));
  })()`);
  await until(`getComputedStyle(document.querySelector('[data-phone="${phone === 2 ? 1 : 2}"]')).opacity === '0'`);
  await until(`(() => {
    const card = document.querySelector('[data-phone="${phone}"]');
    const grid = card.parentElement.getBoundingClientRect();
    return Math.abs(card.getBoundingClientRect().left - grid.left) < 1;
  })()`);
  assert.equal(await evaluate(`document.querySelector('[data-phone="${phone}"]').disabled`), false);
  await evaluate(`document.querySelector('[data-phone="${phone}"]').click()`);
  await pageIs('version');
  await click(buttons[1]);
  await pageIs('fastboot');
  assert.ok(await evaluate("!document.querySelector('.fastboot-guide').hidden"));
  assert.ok(await evaluate(`(() => {
    const guide = document.querySelector('.fastboot-guide');
    const up = guide.querySelector('.volume-up');
    const down = guide.querySelector('.volume-down');
    const power = guide.querySelector('.power');
    return guide.querySelectorAll('.fastboot-key').length === 3 &&
      up.getBoundingClientRect().bottom < down.getBoundingClientRect().top &&
      getComputedStyle(up).animationName === 'none' &&
      getComputedStyle(down).animationName === getComputedStyle(power).animationName;
  })()`));
  assert.equal(await until("document.querySelector('#app').dataset.detection"), '9');
  await click(buttons[2]);
  await until("document.querySelector('#app').dataset.page === 'install'");
  assert.ok(await evaluate("document.querySelector('#footer-back').hidden && !document.querySelector('#install-warning').hidden"));
  await until("document.querySelector('#slide-count').textContent === '2 / 3'");
  const panel = await evaluate(`(() => {
    const box = document.querySelector('.install-slideshow').getBoundingClientRect();
    return { left: box.left, top: box.top, width: box.width };
  })()`);
  assert.ok(panel.width > 0);
  assert.ok(width > 760 ? panel.left >= width * 0.39 : panel.top >= 350);
  await until("document.querySelector('#app').dataset.progress === '100'");
  assert.equal(await evaluate("document.querySelector('#slide-count').textContent"), '3 / 3');
  assert.ok(await evaluate(`(() => {
    const footer = document.querySelector('#navigation-footer');
    return !footer.hidden && document.querySelector('#footer-back').hidden &&
      document.querySelector('#install-warning').hidden && !document.querySelector('#footer-restart').hidden &&
      Math.abs(footer.getBoundingClientRect().bottom - innerHeight) < 1;
  })()`), 'Start over appears at the bottom after completion');
  assert.notEqual(await evaluate(`document.querySelector('#app').toDataURL()`), initial);
  if (process.env.SCREENSHOT) {
    const { data } = await call('Page.captureScreenshot', { format: 'png' });
    await writeFile(process.env.SCREENSHOT, Buffer.from(data, 'base64'));
  }
  assert.match(await evaluate("document.querySelector('#log-lines').textContent"), /Simulation complete/);
  await evaluate("document.querySelector('.install-log summary').click()");
  assert.equal(await evaluate("document.querySelector('.install-log').open"), false);
  await evaluate("document.querySelector('.install-slideshow').scrollIntoView({block: 'center'})");
  const swipe = await evaluate(`(() => {
    const r = document.querySelector('.install-slideshow').getBoundingClientRect();
    return { x: r.left + r.width * .33, y: r.top + r.height * .4 };
  })()`);
  await call('Input.dispatchMouseEvent', { type: 'mousePressed', ...swipe, button: 'left', clickCount: 1 });
  await call('Input.dispatchMouseEvent', { type: 'mouseMoved', x: swipe.x + 25, y: swipe.y, buttons: 1 });
  assert.ok(await evaluate("document.querySelector('.install-slideshow').classList.contains('dragging')"));
  await call('Input.dispatchMouseEvent', { type: 'mouseReleased', x: swipe.x + 25, y: swipe.y, button: 'left', clickCount: 1 });
  await until("document.querySelector('#slide-count').textContent === '2 / 3'");
  await evaluate("document.querySelector('#footer-restart').click()");
  await pageIs('intro');
  console.log('App-only WebDebug frame and connection interaction passed.');
} finally {
  socket.close();
}
