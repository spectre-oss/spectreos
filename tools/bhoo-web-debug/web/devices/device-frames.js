import pocoF1 from './poco-f1/profile.js';
import pixel4a from './pixel-4a/profile.js';

const profiles = { 'poco-f1': pocoF1, 'pixel-4a': pixel4a };

function bezelPath({ width, height, screenRadius: r, frameInsets, notch }) {
  const { top, right, bottom, left } = frameInsets;
  const x0 = -left, x1 = width + right, y0 = -top, y1 = height + bottom;
  const rim = frameInsets.radius;
  const frame = `M ${x0 + rim} ${y0} H ${x1 - rim} Q ${x1} ${y0} ${x1} ${y0 + rim}
    V ${y1 - rim} Q ${x1} ${y1} ${x1 - rim} ${y1} H ${x0 + rim}
    Q ${x0} ${y1} ${x0} ${y1 - rim} V ${y0 + rim} Q ${x0} ${y0} ${x0 + rim} ${y0} Z`;
  const opening = `M ${r} 0 ${notch?.edge ?? ''} H ${width - r} A ${r} ${r} 0 0 1 ${width} ${r}
    V ${height - r} A ${r} ${r} 0 0 1 ${width - r} ${height} H ${r}
    A ${r} ${r} 0 0 1 0 ${height - r}
    V ${r} A ${r} ${r} 0 0 1 ${r} 0 Z`;
  return `${frame} ${opening}`;
}

export function deviceNotchBounds(id, width, height) {
  const profile = profiles[id];
  if (!profile?.notch) return null;
  const { x, y, width: w, height: h } = profile.notch.bounds;
  if (width === profile.width && height === profile.height) return [x, y, w, h];
  if (width === profile.height && height === profile.width) return [width - y - h, x, h, w];
  return null;
}

export function updateDeviceFrame(id, width, height, usbConnected = false) {
  const frame = document.getElementById('deviceFrame');
  const hardware = document.getElementById('deviceHardware');
  const bezel = document.getElementById('deviceBezel');
  const indicator = document.getElementById('deviceIndicator');
  const profile = profiles[id];
  const landscape = width === profile?.height && height === profile.width;
  const portrait = width === profile?.width && height === profile.height;
  const show = Boolean(profile?.frameInsets && profile.screenRadius != null && (portrait || landscape));
  frame.classList.toggle('has-hardware', show);
  hardware.hidden = !show;
  if (!show) return;

  const { frameInsets: insets } = profile;
  const padding = landscape
    ? { top: insets.left, right: insets.top, bottom: insets.right, left: insets.bottom }
    : insets;
  for (const [side, px] of Object.entries(padding)) {
    frame.style.setProperty(`--hardware-${side}`, `${px}px`);
  }
  frame.style.setProperty('--hardware-screen-radius', `${profile.screenRadius}px`);
  hardware.style.width = `${profile.width}px`;
  hardware.style.height = `${profile.height}px`;
  hardware.style.transform = landscape ? `translateX(${width}px) rotate(90deg)` : '';
  const bezelWidth = profile.width + insets.left + insets.right;
  const bezelHeight = profile.height + insets.top + insets.bottom;
  bezel.setAttribute('viewBox', `${-insets.left} ${-insets.top} ${bezelWidth} ${bezelHeight}`);
  bezel.style.left = `${-insets.left}px`;
  bezel.style.top = `${-insets.top}px`;
  bezel.style.width = `${bezelWidth}px`;
  bezel.style.height = `${bezelHeight}px`;
  bezel.firstElementChild.setAttribute('d', bezelPath(profile));
  const light = profile.indicator;
  indicator.hidden = !light || !usbConnected;
  if (light) {
    indicator.style.left = `${light.x}px`;
    indicator.style.top = `${light.y}px`;
    indicator.style.width = indicator.style.height = `${light.diameter}px`;
  }
}
