import { paintPacket } from './canvas-painter.js';

const canvas = document.querySelector('#app');
const scene = document.querySelector('#scene');
const windowFrame = document.querySelector('#window');
const picker = document.querySelector('#phone-picker');
const footer = document.querySelector('#navigation-footer');
const back = document.querySelector('#footer-back');
const warning = document.querySelector('#install-warning');
const restart = document.querySelector('#footer-restart');
const guide = document.querySelector('.fastboot-guide');
const slideshow = document.querySelector('.install-slideshow');
const slides = [...slideshow.querySelectorAll('.install-slide')];
const slideCount = document.querySelector('#slide-count');
const installLog = document.querySelector('.install-log');
const logLines = document.querySelector('#log-lines');
const logStages = [
  [0, '[preview] Preparing the image'],
  [25, '[preview] Writing the system image'],
  [65, '[preview] Verifying the installation'],
  [100, '[preview] Simulation complete'],
];
let slideIndex = 0;
let manualSlide = false;
let drag = null;

function showSlide(index) {
  slideIndex = index;
  if (!slides[index].hidden) return;
  slides.forEach((slide, i) => { slide.hidden = i !== index; });
  slideCount.textContent = `${index + 1} / ${slides.length}`;
}
const search = document.querySelector('#phone-search');
const cards = [...picker.querySelectorAll('[data-phone]')];
const ctx = canvas.getContext('2d');
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const pages = ['intro', 'phone', 'version', 'fastboot', 'install'];
const wait = ms => new Promise(resolve => setTimeout(resolve, ms));

try {
  await document.fonts.load('400 16px Manrope').catch(() => {});
  const response = await fetch('./installer.wasm');
  const { instance } = await WebAssembly.instantiate(await response.arrayBuffer());
  const engine = instance.exports;
  const preview = ['true', 'debug'].includes(document.documentElement.dataset.simulate);
  if (preview) engine.preview_mode();
  let frame = 0;
  let pointer = [NaN, NaN];
  let transitioning = false;
  let scanEpoch = 0;

  function draw(event = 0) {
    cancelAnimationFrame(frame);
    const width = canvas.clientWidth;
    const height = canvas.clientHeight;
    const scale = devicePixelRatio || 1;
    canvas.width = Math.round(width * scale);
    canvas.height = Math.round(height * scale);
    ctx.setTransform(scale, 0, 0, scale, 0, 0);
    const offset = engine.draw(width, innerHeight, pointer[0], pointer[1],
      event, performance.now() / 1000);
    const bytes = new Uint8Array(engine.memory.buffer, offset, engine.packet_len());
    const contentBottom = Math.ceil(engine.content_bottom());
    let requiredHeight = contentBottom + 16;
    if (engine.page() === 1) requiredHeight = picker.offsetTop + picker.offsetHeight + 16;
    if (engine.page() === 0 && width <= 760) {
      const ghost = scene.querySelector('.ghost');
      requiredHeight = Math.max(requiredHeight, ghost.offsetTop + ghost.offsetHeight / 2 + 12);
    }
    if (engine.page() === 4) {
      installLog.style.setProperty('--log-top', `${contentBottom + 8}px`);
      const logBottom = installLog.offsetTop + installLog.offsetHeight;
      requiredHeight = logBottom + 16;
      if (width <= 760) {
        const top = logBottom + 18;
        slideshow.style.setProperty('--slide-top', `${top}px`);
        requiredHeight = top + slideshow.offsetHeight + 20;
      }
    }
    if (engine.page() === 3 && width <= 760) {
      const top = contentBottom + 10;
      guide.style.setProperty('--guide-top', `${top}px`);
      requiredHeight = top + guide.offsetHeight + 16;
    }
    windowFrame.style.setProperty('--content-height', `${requiredHeight}px`);
    const resized = canvas.clientHeight !== height || canvas.clientWidth !== width;
    const result = paintPacket(ctx, engine, bytes, [0, 0, width, height], [0, 0, width, height], "Manrope");
    if (!transitioning && engine.next_page() >= 0) {
      void transition();
    } else if (resized || result.active) {
      frame = requestAnimationFrame(() => draw());
    }
  }

  async function animate(from, to, duration) {
    if (reduced.matches || !scene.animate) return;
    await scene.animate([from, to], {
      duration, easing: 'cubic-bezier(.2,.65,.3,1)', fill: 'both'
    }).finished.catch(() => {});
  }

  async function transition() {
    transitioning = true;
    back.disabled = true;
    ++scanEpoch;
    const direction = engine.next_page() > engine.page() ? 1 : -1;
    await animate({ opacity: 1, transform: 'none' }, {
      opacity: 0, transform: `translateX(${-direction * 26}px)`
    }, 160);
    engine.advance();
    canvas.dataset.page = pages[engine.page()];
    picker.hidden = engine.page() !== 1;
    footer.hidden = engine.page() === 0;
    back.hidden = engine.page() === 4;
    warning.hidden = engine.page() !== 4;
    restart.hidden = true;
    slideshow.hidden = engine.page() !== 4;
    guide.hidden = engine.page() !== 3;
    guide.querySelector('.fastboot-diagram').classList.toggle('poco', engine.selected_phone() === 2);
    delete canvas.dataset.detection;
    installLog.hidden = slideshow.hidden;
    if (!slideshow.hidden) {
      installLog.open = true;
      logLines.textContent = logStages[0][1];
      manualSlide = false;
      showSlide(0);
    }
    draw();
    await animate({ opacity: 0, transform: `translateX(${direction * 26}px)` },
      { opacity: 1, transform: 'none' }, 300);
    scene.getAnimations?.().forEach(animation => animation.cancel());
    transitioning = false;
    back.disabled = engine.page() === 4;
    if (engine.page() === 3) void scan(++scanEpoch);
    if (engine.page() === 4) void install();
  }

  async function install() {
    const start = performance.now();
    for (;;) {
      const progress = Math.min(100, Math.floor((performance.now() - start) / 90));
      engine.install_progress(progress);
      canvas.dataset.progress = progress;
      if (!manualSlide && !drag) showSlide(Math.floor(progress / 34));
      const lines = logStages.filter(([at]) => progress >= at).map(([, line]) => line).join('\n');
      if (logLines.textContent !== lines) logLines.textContent = lines;
      draw();
      if (progress === 100) {
        warning.hidden = true;
        restart.hidden = false;
        return;
      }
      await wait(125);
    }
  }

  async function scan(epoch) {
    const simulated = document.documentElement.dataset.simulate === 'true';
    while (epoch === scanEpoch && engine.page() === 3) {
      let state = 7;
      try {
        if (simulated) {
          await wait(2600);
          state = 9;
        } else {
          const result = await fetch(engine.selected_phone() === 2 ? '/scan/poco' : '/scan', { method: 'POST' });
          if (result.ok) state = Number(await result.text());
        }
      } catch {}
      if (epoch !== scanEpoch) return;
      engine.detection(state);
      canvas.dataset.detection = state;
      draw();
      if (state === 6 || state === 9) return;
      await wait(1500);
    }
  }

  installLog.addEventListener('toggle', () => draw());
  slideshow.addEventListener('dragstart', event => event.preventDefault());
  slideshow.addEventListener('pointerdown', event => {
    if (transitioning || !event.isPrimary || event.button !== 0) return;
    drag = { id: event.pointerId, x: event.clientX, y: event.clientY };
    slideshow.setPointerCapture(event.pointerId);
    slideshow.classList.add('dragging');
  });
  slideshow.addEventListener('pointermove', event => {
    if (drag?.id !== event.pointerId) return;
    const delta = event.clientX - drag.x;
    const atEdge = (delta > 0 && slideIndex === 0) ||
      (delta < 0 && slideIndex === slides.length - 1);
    slideshow.style.setProperty('--slide-drag', `${delta * (atEdge ? .22 : .95)}px`);
  });
  function finishDrag(event) {
    if (drag?.id !== event.pointerId) return;
    const delta = event.clientX - drag.x;
    const vertical = Math.abs(event.clientY - drag.y);
    drag = null;
    slideshow.classList.remove('dragging');
    slideshow.style.removeProperty('--slide-drag');
    if (event.type === 'pointerup' && Math.abs(delta) >= Math.max(14, Math.min(24, slideshow.clientWidth * .055)) && Math.abs(delta) > vertical) {
      manualSlide = true;
      showSlide(Math.max(0, Math.min(slides.length - 1, slideIndex - Math.sign(delta))));
    }
  }
  for (const event of ['pointerup', 'pointercancel', 'lostpointercapture']) {
    slideshow.addEventListener(event, finishDrag);
  }

  function choosePhone(choice) {
    if (transitioning) return;
    engine.choose_phone(choice);
    draw();
  }
  search.addEventListener('input', () => {
    const terms = search.value.trim().toLowerCase().split(/\s+/);
    for (const card of cards) {
      const matches = terms.every(term => card.dataset.search.toLowerCase().includes(term));
      card.classList.toggle('filtered', !matches);
      card.disabled = !matches;
    }
  });
  search.addEventListener('keydown', event => {
    const visible = cards.filter(card => !card.disabled);
    if (event.key === 'Enter' && visible.length === 1) visible[0].click();
  });
  for (const card of cards) card.addEventListener('click', () => choosePhone(Number(card.dataset.phone)));
  restart.addEventListener('click', () => {
    if (transitioning) return;
    engine.restart_preview();
    draw();
  });
  back.addEventListener('click', () => {
    if (transitioning) return;
    engine.go_back();
    draw();
  });

  for (const [name, event] of Object.entries({pointerdown: 1, pointerup: 2, pointercancel: 3, pointermove: 0})) {
    canvas.addEventListener(name, input => {
      if (!input.isPrimary || transitioning) return;
      if (event === 1) canvas.setPointerCapture(input.pointerId);
      pointer = [input.offsetX, input.offsetY];
      draw(event);
    });
  }
  window.addEventListener('resize', () => draw());
  if (typeof ResizeObserver !== 'undefined') new ResizeObserver(() => draw()).observe(picker);
  canvas.dataset.page = pages[engine.page()];
  draw();
  void animate({ opacity: 0, transform: 'translateY(22px) scale(.985)' },
    { opacity: 1, transform: 'none' }, 1000);
} catch (error) {
  canvas.hidden = true;
  const message = document.querySelector('#error');
  message.textContent = `Could not start the installer. ${error.message}`;
  message.hidden = false;
}
