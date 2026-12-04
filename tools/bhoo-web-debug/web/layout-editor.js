import { deviceNotchBounds } from './devices/device-frames.js';

const items = [['clock', 'Clock'], ['battery', 'Battery']];
const unchanged = () => ({ dx: 0, dy: 0, sx: 1, sy: 1, hidden: false });
const clamp = (value, min, max) => Math.max(min, Math.min(max, value));
const same = (a, b) => Object.keys(a).every(key => a[key] === b[key]);
const round = value => Math.round(value * 100) / 100;

const svgNamespace = 'http://www.w3.org/2000/svg';
const snapThreshold = 6;

function anchors(rect, axis) {
  const start = rect[axis], size = rect[axis + 2];
  return [start, start + size / 2, start + size];
}

function nearestSnap(rect, references, axis) {
  let closest = null;
  for (const reference of references) {
    for (const from of anchors(rect, axis)) {
      for (const to of anchors(reference.rect, axis)) {
        const delta = to - from;
        if (Math.abs(delta) <= snapThreshold && (!closest || Math.abs(delta) < Math.abs(closest.delta))) {
          closest = { delta, to, rect: reference.rect };
        }
      }
    }
  }
  return closest;
}

function gapBetween(a, b, axis) {
  const [a0, , a1] = anchors(a, axis), [b0, , b1] = anchors(b, axis);
  if (a1 < b0) return [a1, b0];
  if (b1 < a0) return [b1, a0];
  return null;
}

export function createLayoutEditor(requestFrame) {
  const toggle = document.getElementById('btnLayoutEdit');
  const overlay = document.getElementById('layoutOverlay');
  const panel = document.getElementById('layoutPanel');
  const guides = document.createElementNS(svgNamespace, 'svg');
  guides.setAttribute('class', 'layout-guides');
  guides.setAttribute('aria-hidden', 'true');
  overlay.append(guides);
  const picker = document.getElementById('layoutItem');
  const hide = document.getElementById('layoutHide');
  const undoButton = document.getElementById('layoutUndo');
  const reset = document.getElementById('layoutReset');
  const copy = document.getElementById('layoutCopy');
  const output = document.getElementById('layoutReport');
  const status = document.getElementById('layoutStatus');
  const drafts = new Map();
  let editing = false, selected = 1, drag = null, shiftHeld = false, hoverPoint = null;
  let snapGuides = [];
  let edits = items.map(unchanged), bounds = items.map(() => null);
  let scope = '', context = {}, history = [];
  const noSelection = new Option('Select an item', '');
  noSelection.disabled = true;
  picker.add(noSelection);
  const boxes = items.map(([id, label], index) => {
    const box = document.createElement('div');
    box.className = 'layout-box';
    box.dataset.item = id;
    box.title = label;
    const handle = document.createElement('span');
    handle.className = 'layout-resize';
    box.append(handle);
    overlay.append(box);
    const option = new Option(label, index);
    picker.add(option);
    box.addEventListener('pointerdown', event => {
      if (event.button !== 0 || !bounds[index]) return;
      event.stopPropagation();
      selected = index;
      lastPointer = [event.clientX, event.clientY];
      shiftHeld = event.shiftKey;
      drag = {
        index, resize: event.target === handle, x: event.clientX, y: event.clientY,
        initial: { ...edits[index] }, bounds: [...bounds[index]],
      };
      box.setPointerCapture(event.pointerId);
      draw();
    });
    return { box, option };
  });

  function currentBounds(index) {
    const original = bounds[index], edit = edits[index];
    if (!original || edit.hidden) return null;
    const [x, y, w, h] = original;
    return [x + edit.dx, y + edit.dy, w * edit.sx, h * edit.sy];
  }

  function referencesFor(index) {
    const references = items.flatMap((_, i) => {
      const rect = currentBounds(i);
      return i !== index && rect ? [{ rect, label: items[i][1] }] : [];
    });
    const { device, viewport } = context;
    const notch = viewport && deviceNotchBounds(device, viewport.width, viewport.height);
    if (notch) references.push({ rect: notch, label: 'Notch' });
    return references;
  }

  function guideLine(x1, y1, x2, y2, label) {
    const line = document.createElementNS(svgNamespace, 'line');
    for (const [name, value] of Object.entries({ x1, y1, x2, y2 })) line.setAttribute(name, value);
    if (!label) line.classList.add('alignment');
    guides.append(line);
    if (!label) return;
    const text = document.createElementNS(svgNamespace, 'text');
    text.setAttribute('x', (x1 + x2) / 2 + (x1 === x2 ? 8 : 0));
    text.setAttribute('y', (y1 + y2) / 2 + (y1 === y2 ? 13 : 4));
    if (y1 === y2) text.setAttribute('text-anchor', 'middle');
    text.textContent = label;
    guides.append(text);
  }

  function drawGuides() {
    guides.replaceChildren();
    const rect = currentBounds(selected);
    if (!shiftHeld || !rect) return;
    const references = referencesFor(selected);
    const hovered = hoverPoint && references.find(({ rect: [x, y, w, h] }) =>
      hoverPoint[0] >= x && hoverPoint[0] <= x + w && hoverPoint[1] >= y && hoverPoint[1] <= y + h);

    for (const { axis, to, rect: reference } of snapGuides) {
      const cross = 1 - axis;
      const start = Math.min(rect[cross], reference[cross]);
      const end = Math.max(rect[cross] + rect[cross + 2], reference[cross] + reference[cross + 2]);
      if (axis === 0) guideLine(to, start, to, end);
      else guideLine(start, to, end, to);
    }

    for (const axis of [0, 1]) {
      const candidates = hovered ? [hovered]
        : references.filter(({ rect: other }) => gapBetween(rect, other, 1 - axis) === null);
      const distances = candidates.flatMap(reference => {
        const gap = gapBetween(rect, reference.rect, axis);
        return gap ? [{ reference, gap, distance: gap[1] - gap[0] }] : [];
      }).sort((a, b) => a.distance - b.distance);
      const before = distances.find(({ gap }) => gap[1] <= rect[axis]);
      const after = distances.find(({ gap }) => gap[0] >= rect[axis] + rect[axis + 2]);
      const notch = distances.find(({ reference }) => reference.label === 'Notch');
      const shown = [...new Set([before, after, notch].filter(Boolean))];
      for (const [index, { gap: [start, end], distance, reference }] of shown.entries()) {
        const label = `${round(distance)} lp · ${reference.label}`;
        const cross = 1 - axis;
        const position = Math.max(rect[cross] + rect[cross + 2], reference.rect[cross] + reference.rect[cross + 2]) + 4 + 16 * index;
        if (axis === 0) guideLine(start, position, end, position, label);
        else guideLine(position, start, position, end, label);
      }
    }
  }

  function draw() {
    picker.value = selected === null ? '' : String(selected);
    hide.textContent = edits[selected]?.hidden ? 'Show item' : 'Hide item';
    hide.disabled = !bounds[selected] && !edits[selected]?.hidden;
    undoButton.disabled = history.length === 0;
    for (const [index, { box, option }] of boxes.entries()) {
      const original = bounds[index];
      const change = edits[index];
      option.disabled = !original && !change.hidden;
      box.hidden = !original || change.hidden;
      box.classList.toggle('selected', index === selected);
      if (!original) continue;
      const [x, y, w, h] = original;
      Object.assign(box.style, {
        left: `${x + change.dx}px`, top: `${y + change.dy}px`,
        width: `${w * change.sx}px`, height: `${h * change.sy}px`,
      });
    }
    status.textContent = bounds.some(Boolean)
      ? 'Hold Shift for distances. Shift-drag to snap or resize proportionally.'
      : 'Open the regular Wisp status bar to edit its items.';
    drawGuides();
  }

  function setEditing(value) {
    finishDrag(true);
    editing = value;
    if (!editing) { shiftHeld = false; hoverPoint = null; }
    toggle.setAttribute('aria-pressed', String(editing));
    overlay.hidden = panel.hidden = !editing;
    if (editing) draw();
    requestFrame();
  }

  function remember(changes) {
    history.push(changes);
    if (history.length > 100) history.shift();
    output.hidden = true;
  }

  function refresh() {
    draw();
    requestFrame();
  }

  function setHidden(value) {
    if (selected === null || edits[selected].hidden === value || (!bounds[selected] && value)) return;
    remember([[selected, { ...edits[selected] }]]);
    edits[selected].hidden = value;
    refresh();
  }

  function undo() {
    const previous = history.pop();
    if (!previous) return;
    for (const [index, change] of previous) edits[index] = change;
    selected = previous[0][0];
    output.hidden = true;
    refresh();
  }

  function finishDrag(cancelled = false) {
    if (!drag) return;
    const { index, initial } = drag;
    drag = null;
    snapGuides = [];
    drawGuides();
    if (!same(initial, edits[index])) {
      if (cancelled) edits[index] = initial;
      else remember([[index, initial]]);
      refresh();
    }
  }

  toggle.addEventListener('click', () => setEditing(!editing));
  picker.addEventListener('change', () => { selected = Number(picker.value); draw(); });
  overlay.addEventListener('pointerdown', event => {
    if (event.target !== overlay) return;
    selected = null;
    draw();
  });
  hide.addEventListener('click', () => setHidden(!edits[selected]?.hidden));
  undoButton.addEventListener('click', undo);
  reset.addEventListener('click', () => {
    const previous = edits.flatMap((edit, index) => same(edit, unchanged()) ? [] : [[index, edit]]);
    if (previous.length) remember(previous);
    edits.forEach((_, index) => { edits[index] = unchanged(); });
    refresh();
  });
  window.addEventListener('keydown', event => {
    if (!editing || event.defaultPrevented || event.isComposing ||
        event.target.matches?.('input, textarea, [contenteditable="true"]')) return;
    const isUndo = (event.ctrlKey || event.metaKey) && !event.shiftKey && event.key.toLowerCase() === 'z';
    const isDelete = event.key === 'Delete' && !event.ctrlKey && !event.metaKey;
    if (!isUndo && !isDelete) return;
    event.preventDefault();
    event.stopImmediatePropagation();
    if (isUndo) {
      if (drag) finishDrag(true);
      else undo();
    } else if (!drag) {
      setHidden(true);
    }
  }, true);
  function updateDrag(clientX, clientY) {
    if (!drag) return;
    const { index, resize, initial, bounds: [, , w, h] } = drag;
    const dx = clientX - drag.x;
    const dy = clientY - drag.y;
    snapGuides = [];
    if (resize && shiftHeld) {
      const width = w * initial.sx, height = h * initial.sy;
      const factor = clamp(1 + (dx * width + dy * height) / (width ** 2 + height ** 2),
        0.25 / Math.min(initial.sx, initial.sy), 4 / Math.max(initial.sx, initial.sy));
      edits[index].sx = initial.sx * factor;
      edits[index].sy = initial.sy * factor;
    } else if (resize) {
      edits[index].sx = clamp(initial.sx + dx / w, 0.25, 4);
      edits[index].sy = clamp(initial.sy + dy / h, 0.25, 4);
    } else {
      edits[index].dx = initial.dx + dx;
      edits[index].dy = initial.dy + dy;
      if (shiftHeld && (dx !== 0 || dy !== 0)) {
        const rect = currentBounds(index);
        const references = referencesFor(index);
        for (const axis of [0, 1]) {
          const snap = nearestSnap(rect, references, axis);
          if (!snap) continue;
          edits[index][axis === 0 ? 'dx' : 'dy'] += snap.delta;
          snapGuides.push({ axis, ...snap });
        }
      }
    }
    draw();
    requestFrame();
  }
  let lastPointer = null;
  overlay.addEventListener('pointermove', event => {
    const rect = overlay.getBoundingClientRect();
    hoverPoint = [event.clientX - rect.left, event.clientY - rect.top];
    lastPointer = [event.clientX, event.clientY];
    shiftHeld = event.shiftKey;
    if (drag) updateDrag(...lastPointer);
    else drawGuides();
  });
  overlay.addEventListener('pointerleave', () => { hoverPoint = null; drawGuides(); });
  for (const name of ['keydown', 'keyup']) {
    window.addEventListener(name, event => {
      if (!editing || event.key !== 'Shift') return;
      shiftHeld = name === 'keydown';
      if (drag && lastPointer) updateDrag(...lastPointer);
      else drawGuides();
    });
  }
  window.addEventListener('blur', () => {
    shiftHeld = false;
    finishDrag(true);
    drawGuides();
  });
  overlay.addEventListener('pointerup', () => finishDrag());
  overlay.addEventListener('pointercancel', () => finishDrag(true));
  overlay.addEventListener('lostpointercapture', () => finishDrag(true));
  copy.addEventListener('click', async () => {
    const changes = [];
    for (const [index, [id, label]] of items.entries()) {
      const { dx, dy, sx, sy, hidden } = edits[index];
      if (!hidden && dx === 0 && dy === 0 && sx === 1 && sy === 1) continue;
      const original = bounds[index];
      changes.push({
        id, label, hidden,
        move: { x: round(dx), y: round(dy) },
        scale: { x: round(sx), y: round(sy) },
        originalBounds: original?.map(round) ?? null,
        proposedBounds: original && !hidden
          ? [original[0] + dx, original[1] + dy, original[2] * sx, original[3] * sy].map(round)
          : null,
      });
    }
    output.value = JSON.stringify({ area: 'Wisp status bar', units: 'logical pixels', ...context, changes }, null, 2);
    output.hidden = false;
    output.select();
    try {
      await navigator.clipboard.writeText(output.value);
      copy.textContent = 'Copied';
      setTimeout(() => { copy.textContent = 'Copy changes'; }, 1200);
    } catch {
      output.focus();
      output.select();
    }
  });

  return {
    beforeFrame(engine, app, width, height, device) {
      const available = app === 'notifications' && Boolean(engine.debug_status_layout_set);
      toggle.disabled = !available;
      if (!available) {
        if (editing) setEditing(false);
        return;
      }
      const key = `${device}:${width}x${height}`;
      if (key !== scope) {
        scope = key;
        context = { device, viewport: { width, height } };
        finishDrag(true);
        if (!drafts.has(key)) drafts.set(key, { edits: items.map(unchanged), history: [] });
        ({ edits, history } = drafts.get(key));
        bounds = items.map(() => null);
        output.hidden = true;
      }
      edits.forEach(({ dx, dy, sx, sy, hidden }, index) =>
        engine.debug_status_layout_set(index, dx, dy, sx, sy, Number(hidden)));
    },
    afterFrame(engine) {
      if (!editing) return;
      bounds = items.map((_, index) => {
        const values = [0, 1, 2, 3].map(coord => engine.debug_status_layout_bound(index, coord));
        return values.every(Number.isFinite) ? values : null;
      });
      draw();
    },
  };
}
