// WebGL2 Distortion Wave renderer for `DrawCommand::WaveSweep` (packet tag 27).
// Shaders and timeline model ported verbatim from:
//   - Distortion Waves 0.1.0 by Jakub Antalik (libraries.dev/waves), MIT License, Copyright (c) 2026 Jakub Antalik
//   - bilalgursen/liquid-glass (`glass-wave-model.ts`, `glass-wave-renderer.ts`, `glass-sweep.ts`), MIT License, Copyright (c) 2026 Bilal Abdullah Gürşen

const COVER_ZONE = 60;
const LUMPS = 7;
const NEAR = 7;
const PHONE = 393 * 852;
const ARC_SQUASH = 1.4;
const RELEASE = 0.22;
const GATHERED_GLOW = 0.5;
const OVERSHOOT = 100;
const MAX_TILT = 0.45;
const SETTLE_START = 0.2;
const SETTLE_END = 0.55;
const FAN = 0.22;
const BOW = 0.3;

const clamp = (v, lo = 0, hi = 1) => Math.min(Math.max(v, lo), hi);
const smooth = (a, b, x) => {
  const t = clamp((x - a) / (b - a), 0, 1);
  return t * t * (3 - 2 * t);
};
const blend = (a, b, t) => [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];

function bezierEase(x1, y1, x2, y2) {
  const b = (s, a, c) => {
    const r = 1 - s;
    return 3 * r * r * s * a + 3 * r * s * s * c + s * s * s;
  };
  return (x) => {
    if (x <= 0) return 0;
    if (x >= 1) return 1;
    let lo = 0, hi = 1;
    for (let i = 0; i < 24; i++) {
      const s = (lo + hi) / 2;
      if (b(s, x1, x2) < x) lo = s;
      else hi = s;
    }
    return b((lo + hi) / 2, y1, y2);
  };
}
const EASING = bezierEase(0.22, 1, 0.36, 1);
const RIM_EASING = bezierEase(0.42, 0, 0.58, 1);

function defaultStyle(type) {
  const base = {
    type,
    anticipation: 0,
    travel: 2.28,
    launchGap: 0,
    linger: -0.35,
    rimFade: 3.03,
    returnSpeed: 1.45,
    pull: 0,
    inhale: 0,
    gatherGlow: 0,
    gatherDots: 0,
    amplitude: 34,
    lensWidth: 150,
    aberration: 0.78,
    swell: 22,
    blur: 18,
    blurAhead: 90,
    blurBehind: 240,
    lead: 130,
    tail: 300,
    strength: 0.92,
    rimWidth: 14,
    rimUnevenness: 1,
    rimStrength: 0.82,
    rimSoftness: 343,
    cornerRadius: 0,
    rimPulse: 0.6,
    hairlineWidth: 1.5,
    hairlineOpacity: 0.9,
    hairlineWhite: 0.95,
    hairlineLinger: 0.47,
    hairlineFade: 3,
    orientation: 0.5,
    particleCount: 64,
    particleSize: 1.8,
    particleReach: 150,
    particleFlight: 30,
    particleGap: 24,
    particleLife: 2.19,
    particleSpread: 1,
  };
  if (type !== "center") return base;
  return {
    ...base,
    anticipation: 0,
    travel: 3.43,
    rimFade: 2.51,
    hairlineLinger: 0.96,
    strength: 0.6,
    rimStrength: 0.6,
    aberration: 0,
    gatherGlow: 0,
    gatherDots: 0,
    particleCount: 89,
    particleLife: 3.93,
    particleSpread: 0.64,
    cornerRadius: 0,
    pull: 0,
    inhale: 0,
    amplitude: 20.4,
    lensWidth: 90,
    swell: 13.2,
    blur: 10.8,
    blurAhead: 54,
    blurBehind: 144,
    lead: 78,
    tail: 180,
    rimSoftness: 205.8,
    particleReach: 90,
    particleFlight: 18,
    particleGap: 11,
  };
}

function duration(s) {
  return s.anticipation + Math.max(s.travel * 0.6, s.linger + s.rimFade, s.linger + s.hairlineLinger + s.hairlineFade, s.particleLife);
}

function paletteFromFour(four) {
  const [deep, vivid, light, pale] = four;
  return {
    colors: [vivid, light, deep, pale, vivid, blend(light, pale, 0.5), blend(vivid, deep, 0.5)],
    ahead: pale,
    behind: deep,
  };
}

function oklab(c) {
  const lin = (v) => {
    const x = v / 255;
    return x <= 0.04045 ? x / 12.92 : Math.pow((x + 0.055) / 1.055, 2.4);
  };
  const [r, g, b] = [lin(c[0]), lin(c[1]), lin(c[2])];
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

function waveFront(progress, source, width, height, style) {
  const dur = duration(style);
  const t = clamp(progress, 0, 1) * dur;
  const sinceLaunch = t - style.anticipation;
  const gathered = smooth(0, Math.max(style.anticipation, 0.001), t);
  const x = clamp(sinceLaunch / style.travel, 0, 1);
  const moved = EASING(x);

  const ring = style.type === "center";
  const sideways = style.type === "horizontal";
  const fullSquash = ring ? 1 : ARC_SQUASH;
  const midX = source.x + source.w / 2;
  const midY = source.y + source.h / 2;
  const startRadius = Math.min(source.w, source.h) / 2;
  const length = sideways ? source.h : source.w;
  const startSpine = ring ? 0 : Math.max(0, length / 2 - startRadius);
  const turned = sideways ? Math.PI / 2 : 0;
  const cs = Math.cos(turned), sn = Math.sin(turned);
  const opening = smooth(0, 0.45, moved);

  let reach = 0;
  for (let i = 0; i < 4; i++) {
    const dx = (i & 1 ? width : 0) - midX;
    const dy = (i & 2 ? height : 0) - midY;
    reach = Math.max(reach, Math.hypot((cs * dx + sn * dy) * fullSquash, -sn * dx + cs * dy));
  }
  const crossed = reach + (style.swell + COVER_ZONE) * fullSquash;
  const settling = 1 - smooth(SETTLE_START, SETTLE_END, x);
  const launchRadius = startRadius + Math.max(style.launchGap, 0);
  const radius = sinceLaunch < 0 ? launchRadius + style.inhale * (1 - gathered) : launchRadius + (crossed + OVERSHOOT - launchRadius) * moved;
  const gatheredGlow = Math.min(GATHERED_GLOW * Math.max(style.gatherGlow, 0), 1);
  const clearStart = startRadius - style.rimSoftness;
  const clearEnd = reach + (style.rimSoftness + style.swell) * fullSquash;
  return {
    ox: midX,
    oy: midY,
    tilt: turned,
    spine: startSpine * (1 - opening),
    radius,
    moved,
    squash: 1 + (fullSquash - 1) * smooth(0, 0.5, moved),
    time: t,
    energy: smooth(0, 0.05, x) * settling,
    swell: style.swell * smooth(0, 0.3, moved),
    width,
    height,
    gravity: style.pull * gathered * (1 - smooth(0, RELEASE, sinceLaunch)),
    glow: sinceLaunch < 0 ? gatheredGlow * gathered : (gatheredGlow + (1 - gatheredGlow) * smooth(0, 0.07, x)) * settling,
    clearRadius: clearStart + (clearEnd - clearStart) * RIM_EASING((sinceLaunch - style.linger) / Math.max(style.rimFade, 0.01)),
    hairClearRadius: clearStart + (clearEnd - clearStart) * RIM_EASING((sinceLaunch - style.linger - style.hairlineLinger) / Math.max(style.hairlineFade, 0.01)),
    rim: style.rimStrength * smooth(0, 0.1, x) * (1 - smooth(0.9, 1, t / dur)),
    sparkle: smooth(0, Math.max(style.anticipation, 0.001) * 0.35, t),
    flying: Math.max(sinceLaunch, 0),
    launched: sinceLaunch > 0,
    hasCleared: radius > crossed,
    ring,
    sideways,
    hold: ring ? startRadius : 0,
  };
}

const LUMP_BUFFER = new Float32Array(LUMPS * 3);
const lumpHash = (i, a, b) => {
  const v = Math.sin(i * a + b) * 43758.5453;
  return v - Math.floor(v);
};
function rimLumps(time, width, height, cornerRadius, pulse) {
  const ex = Math.max(width / 2 - cornerRadius, 0);
  const ey = Math.max(height / 2 - cornerRadius, 0);
  const perimeter = 4 * (ex + ey + 0.5 * Math.PI * cornerRadius);
  for (let i = 0; i < LUMPS; i++) {
    const a = lumpHash(i, 12.9898, 1.3);
    const b = lumpHash(i, 78.233, 4.1);
    const c = lumpHash(i, 39.425, 2.7);
    const centre = (perimeter * (i + 0.35 * a)) / LUMPS + time * (-22 + 44 * b) * (1 + 2 * pulse);
    const length = (perimeter / LUMPS) * (0.2 + 0.25 * c);
    const breath = (0.25 + 0.3 * pulse) * Math.sin(time * (1.1 + 1.2 * a) * (1 + pulse) + i * 2.4);
    LUMP_BUFFER[i * 3] = centre;
    LUMP_BUFFER[i * 3 + 1] = length;
    LUMP_BUFFER[i * 3 + 2] = (0.2 + 2.6 * b) * (1 + breath);
  }
  return LUMP_BUFFER;
}

function makeParticles(style) {
  const out = [];
  for (let k = 0; k < Math.round(style.particleCount); k++) {
    const i = k + 1;
    const scatter = (step) => (i * step) % 1;
    const small = scatter(0.5497004779);
    out.push({
      index: i,
      column: (scatter(0.7548776662) * 2 - 1) * 0.92,
      heading: scatter(0.7548776662) * 2 * Math.PI,
      pace: 0.35 + 0.72 * Math.sqrt(scatter(0.8191725134)),
      drift: 15 + 50 * scatter(0.6710436067),
      sway: 3 + 11 * scatter(0.4142135624),
      swayRate: 2.5 + 3.5 * scatter(0.7320508076),
      twinkleRate: 8 + 12 * scatter(0.2360679775),
      phase: scatter(0.6180339887) * 2 * Math.PI,
      life: style.particleLife * (0.4 + 0.6 * scatter(0.6457513111)),
      size: style.particleSize * (0.55 + 0.45 * small * small),
      brightness: 0.3 + 0.7 * scatter(0.6055512755),
    });
  }
  return out;
}

function fillDots(particles, front, source, style, buf) {
  let count = 0;
  if (!front.launched) { buf.count = 0; return; }
  const spread = clamp(style.particleSpread, 0, 1);
  const edge = Math.min(source.w, source.h) / 2;
  const cs = Math.cos(front.tilt), sn = Math.sin(front.tilt);
  for (let i = 0; i < particles.length; i++) {
    const p = particles[i];
    const burning = 1 - smooth(p.life * 0.55, p.life, front.flying);
    if (burning <= 0.002) continue;
    const twinkle = 0.5 + 0.5 * Math.sin(front.time * p.twinkleRate + p.phase);
    const a = burning * p.brightness * (0.7 + 0.3 * twinkle);
    if (a <= 0.002) continue;
    const swaying = p.sway * Math.sin(p.swayRate * front.flying + p.phase) * Math.min(front.flying / 0.25, 1);
    let x, y;
    if (front.ring) {
      const d = edge + ((front.radius - edge) * p.pace + p.drift * front.flying) * spread;
      const dx = Math.cos(p.heading), dy = Math.sin(p.heading);
      x = front.ox + dx * d - dy * swaying;
      y = front.oy + dy * d + dx * swaying;
    } else {
      const widening = 1 + FAN * front.moved * p.pace * spread;
      const xx = ((p.column * (front.sideways ? source.h : source.w)) / 2) * widening + swaying;
      const h = (edge + (front.radius - edge) * p.pace * spread) * (1 - BOW * p.column * p.column) + p.drift * front.flying * spread;
      x = front.ox + cs * xx + sn * h;
      y = front.oy + sn * xx - cs * h;
    }
    const o = count * 3;
    buf.data[o] = x;
    buf.data[o + 1] = y;
    buf.data[o + 2] = Math.round(p.size * 10) + Math.min(a, 0.999);
    count++;
  }
  buf.count = count;
}

const VERT = `#version 300 es
in vec2 aPos;
out vec2 vUv;
void main() {
  vUv = aPos * 0.5 + 0.5;
  gl_Position = vec4(aPos, 0.0, 1.0);
}`;

const BLUR_FRAG = `#version 300 es
precision highp float;
in vec2 vUv;
uniform sampler2D uTex;
uniform vec2 uStep;
uniform float uSigma;
out vec4 outColor;
void main() {
  float r = ceil(uSigma * 3.0);
  vec4 acc = vec4(0.0);
  float wsum = 0.0;
  for (float i = -48.0; i <= 48.0; i += 1.0) {
    if (abs(i) > r) continue;
    float w = exp(-0.5 * i * i / (uSigma * uSigma));
    acc += texture(uTex, vUv + uStep * i) * w;
    wsum += w;
  }
  outColor = acc / wsum;
}`;

const COPY_FRAG = `#version 300 es
precision highp float;
in vec2 vUv;
uniform sampler2D uTex;
uniform float uLod;
out vec4 outColor;
void main() { outColor = textureLod(uTex, vUv, uLod); }`;

const MAIN_FRAG = `#version 300 es
precision highp float;
uniform vec2 uSize;
uniform vec2 uPx;
uniform float uF[19];
uniform sampler2D uC0;
uniform sampler2D uC1;
uniform sampler2D uC2;
uniform sampler2D uR0;
uniform sampler2D uR1;
uniform sampler2D uR2;
uniform int uContent;
uniform int uRevealed;
uniform int uLens;
uniform int uLive;
uniform int uSame;
uniform int uRound;
uniform float uFloor;
uniform float uRelease;
uniform float uAmplitude;
uniform float uLensWidth;
uniform float uAberration;
uniform float uBlur;
uniform float uBlurAhead;
uniform float uBlurBehind;
uniform float uNear;
uniform vec3 uPal[9];
uniform int uPalCount;
uniform vec3 uAhead;
uniform vec3 uBehind;
uniform float uLead;
uniform float uTail;
uniform float uStrength;
uniform float uRimWidth;
uniform float uRimSoftness;
uniform float uCorner;
uniform float uUneven;
uniform float uPulse;
uniform float uHairW;
uniform float uHairO;
uniform float uHairWhite;
uniform vec3 uLumps[${LUMPS}];
out vec4 outColor;

const float coverZone = ${COVER_ZONE.toFixed(1)};
const float PI = 3.14159265;

struct Field { float d; vec2 n; vec2 q; vec2 raw; float g; };

float heldAt(vec2 p) {
  if (uF[16] <= 0.0) return 1.0;
  return smoothstep(uF[16] * 0.9, uF[16] * 1.8, length(p - vec2(uF[0], uF[1])));
}

Field fieldAt(vec2 p) {
  vec2 raw = p - vec2(uF[0], uF[1]);
  float cs = cos(uF[14]), sn = sin(uF[14]);
  vec2 q = vec2(cs * raw.x + sn * raw.y, -sn * raw.x + cs * raw.y);
  float spine = uF[2], radius = uF[3], squash = uF[4], time = uF[5], swell = uF[7];
  float mx = q.x * squash;
  vec2 v = vec2(max(abs(mx) - spine, 0.0), q.y);
  float l = max(length(v), 1e-3);
  vec2 grad = vec2(v.x * sign(q.x) * squash, v.y) / l;
  float g = max(length(grad), 1e-3);
  float bend;
  if (uF[15] > 0.5) {
    float a = atan(q.y, q.x);
    bend = 0.62 * sin(2.0 * a + time * 1.1) + 0.38 * sin(3.0 * a - time * 1.5 + 1.7);
  } else {
    float s = mx * 0.0058;
    bend = 0.62 * sin(s + time * 1.1) + 0.38 * sin(s * 2.1 - time * 1.5 + 1.7);
  }
  vec2 n = grad / g;
  Field o;
  o.d = (l - radius) / g + swell * bend;
  o.n = vec2(cs * n.x - sn * n.y, sn * n.x + cs * n.y);
  o.q = q;
  o.raw = raw;
  o.g = g;
  return o;
}

vec3 side(sampler2D a, sampler2D b, sampler2D c, vec2 s, float tn, float tf) {
  vec2 uv = clamp(s, vec2(0.5), uSize - 0.5) / uSize;
  vec3 col = textureLod(a, uv, 0.0).rgb;
  if (tn > 0.0) col = mix(col, textureLod(b, uv, 0.0).rgb, tn);
  if (tf > 0.0) col = mix(col, textureLod(c, uv, 0.0).rgb, tf);
  return col;
}

const vec3 spectrum[5] = vec3[5](
  vec3(0.571, 0.0, 0.0), vec3(0.343, 0.206, 0.0), vec3(0.086, 0.588, 0.086), vec3(0.0, 0.206, 0.343), vec3(0.0, 0.0, 0.571)
);

vec3 lensed(int which, vec2 s, vec2 split, float tn, float tf) {
  if (dot(split, split) < 0.0625) {
    return which == 0 ? side(uC0, uC1, uC2, s, tn, tf) : side(uR0, uR1, uR2, s, tn, tf);
  }
  vec3 o = vec3(0.0);
  for (int i = 0; i < 5; i++) {
    float along = float(i) / 4.0 * 2.0 - 1.0;
    vec3 c = which == 0 ? side(uC0, uC1, uC2, s + split * along, tn, tf) : side(uR0, uR1, uR2, s + split * along, tn, tf);
    o += c * spectrum[i];
  }
  return o;
}

float continuousRectSDF(vec2 p, vec2 halfSize, float radius) {
  float a = min(radius * 1.528665, min(halfSize.x, halfSize.y));
  vec2 q = abs(p) - (halfSize - a);
  if (q.x <= 0.0 || q.y <= 0.0) return max(abs(p.x) - halfSize.x, abs(p.y) - halfSize.y);
  const float n = 3.26;
  vec2 u = q / a;
  float norm = pow(pow(u.x, n) + pow(u.y, n), 1.0 / n);
  vec2 gg = pow(u / max(norm, 1e-4), vec2(n - 1.0));
  return (norm - 1.0) * a / max(length(gg), 1e-3);
}

float edgeSDF(vec2 p, vec2 halfSize, float radius) {
  if (uRound == 0) return continuousRectSDF(p, halfSize, radius);
  float r = min(radius, min(halfSize.x, halfSize.y));
  vec2 q = abs(p) - (halfSize - r);
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}

vec2 perimeterAt(vec2 p, vec2 halfSize, float r) {
  float ex = max(halfSize.x - r, 0.0);
  float ey = max(halfSize.y - r, 0.0);
  float arc = 0.5 * PI * r;
  float P = 4.0 * (ex + ey + arc);
  float ax = abs(p.x), ay = abs(p.y);
  if (ax > ex && ay > ey) {
    vec2 v = p - vec2(sign(p.x) * ex, sign(p.y) * ey);
    float a, base;
    if (p.x >= 0.0 && p.y < 0.0) { a = atan(v.x, -v.y); base = ex; }
    else if (p.x >= 0.0) { a = atan(v.y, v.x); base = ex + arc + 2.0 * ey; }
    else if (p.y >= 0.0) { a = atan(-v.x, v.y); base = 3.0 * ex + 2.0 * arc + 2.0 * ey; }
    else { a = atan(-v.y, -v.x); base = 3.0 * ex + 3.0 * arc + 4.0 * ey; }
    return vec2(base + r * clamp(a, 0.0, 0.5 * PI), P);
  }
  bool sideHit = ax > ex ? true : (ay > ey ? false : (halfSize.x - ax) < (halfSize.y - ay));
  if (sideHit) return vec2(p.x >= 0.0 ? ex + arc + (p.y + ey) : 3.0 * ex + 3.0 * arc + 2.0 * ey + (ey - p.y), P);
  return vec2(p.y < 0.0 ? (p.x >= 0.0 ? p.x : P + p.x) : ex + 2.0 * arc + 2.0 * ey + (ex - p.x), P);
}

float rimThickness(float s, float P) {
  float t = 0.08;
  for (int i = 0; i < ${LUMPS}; i++) {
    float ds = s - uLumps[i].x;
    ds -= P * floor(ds / P + 0.5);
    float k = ds / uLumps[i].y;
    t += uLumps[i].z * exp(-k * k);
  }
  return t / 1.0498;
}

float dither(vec2 p) { return fract(52.9829189 * fract(dot(p, vec2(0.06711056, 0.00583715)))) - 0.5; }

vec3 paletteAt(float u) {
  float x = fract(u) * float(uPalCount);
  int i = min(int(x), uPalCount - 1);
  int j = i + 1 == uPalCount ? 0 : i + 1;
  float m = fract(x);
  m = m * m * (3.0 - 2.0 * m);
  return mix(uPal[i], uPal[j], m);
}

vec3 oklabToSRGB(vec3 c) {
  float l = c.x + 0.3963377774 * c.y + 0.2158037573 * c.z;
  float m = c.x - 0.1055613458 * c.y - 0.0638541728 * c.z;
  float s = c.x - 0.0894841775 * c.y - 1.2914855480 * c.z;
  l = l * l * l; m = m * m * m; s = s * s * s;
  vec3 lin = clamp(vec3(
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.7076147010 * s
  ), 0.0, 1.0);
  return mix(12.92 * lin, 1.055 * pow(lin, vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), lin));
}

void main() {
  vec2 p = vec2(gl_FragCoord.x, uPx.y - gl_FragCoord.y) * (uSize.x / uPx.x);
  if (uLive == 0) {
    outColor = vec4(uRevealed == 1 ? textureLod(uR0, p / uSize, 0.0).rgb : textureLod(uC0, p / uSize, 0.0).rgb, 1.0);
    return;
  }
  Field w = fieldAt(p);
  float energy = uF[6], gravity = uF[10];
  float held = heldAt(p);
  vec2 s = p;
  vec2 split = vec2(0.0);
  if (uLens == 1) {
    float u = w.d / (uLensWidth * (w.d > 0.0 ? 0.85 : 1.5));
    float lift = exp(-u * u);
    float r = max(length(w.raw), 1.0);
    vec2 swollen = w.n * energy * uAmplitude * lift * held;
    vec2 inward = w.raw / r;
    s = p - swollen + inward * gravity * exp(-r / 900.0) * held;
    split = (swollen - inward * gravity * exp(-r / 240.0) * held) * uAberration;
  }
  float bu = w.d / (w.d > 0.0 ? uBlurAhead : uBlurBehind);
  float radius = energy * uBlur * exp(-bu * bu) * held;
  float tn = clamp(radius / max(uNear, 1e-3), 0.0, 1.0);
  tn = tn * tn * (3.0 - 2.0 * tn);
  float tf = clamp((radius - uNear) / max(uBlur - uNear, 1e-3), 0.0, 1.0);
  tf = tf * tf * (3.0 - 2.0 * tf);

  float cover = 1.0;
  if (uContent == 1 && uF[17] > 0.5) cover = smoothstep(-coverZone, coverZone, w.d);
  if (uContent == 0) cover = 0.0;

  float own = uFloor;
  if (own < 1.0) {
    float moved = max(smoothstep(0.03, 0.4, length(s - p)), smoothstep(0.03, 0.4, length(split)));
    own = max(own, max(moved, smoothstep(0.0, 0.6, radius)));
    float kept = uRelease > 0.0 ? smoothstep(-uRelease - 40.0, -uRelease, w.d) : 1.0;
    if (uSame == 0 && uContent == 1) own = max(own, (1.0 - smoothstep(0.9, 1.0, cover)) * kept);
  }
  vec3 col = vec3(0.0);
  if (own > 0.0) {
    if (uSame == 1) {
      col = lensed(0, s, split, tn, tf);
    } else {
      bool showRevealed = uRevealed == 1 && w.d <= coverZone + 6.0 && cover < 1.0;
      if (showRevealed) col = lensed(1, s, split, tn, tf);
      if (cover > 0.0) col = mix(col, lensed(0, s, split, tn, tf), cover);
    }
  }

  float d = w.d, time = uF[5], glow = uF[11], rim = uF[13];
  vec2 c = p - uSize * 0.5;
  float inset = max(-edgeSDF(c, uSize * 0.5, uCorner), 0.0);
  bool nearEdge = rim > 0.0 && inset < max(uRimWidth * 2.2 * (1.0 + 1.9 * uUneven), uHairW * 0.5 + 0.75);
  if (glow <= 0.0 && !nearEdge) {
    outColor = vec4((col + dither(gl_FragCoord.xy) / 255.0) * own, own);
    return;
  }
  bool ring = uF[15] > 0.5;
  float turn = atan(w.q.y, w.q.x);
  float along = w.q.x * 0.0068;
  float lobes = ring
    ? 0.5 + 0.5 * sin(2.0 * turn + time * 1.4) * cos(turn - time * 0.7 + 1.2)
    : 0.5 + 0.5 * sin(along * 1.3 + time * 1.4) * cos(along * 0.6 - time * 0.7 + 1.2);
  float bandA = 0.0;
  if (glow > 0.0 && d < uLead) {
    if (d >= 0.0) {
      float k = 1.0 - d / uLead;
      bandA = k * k * k * (k * (k * 6.0 - 15.0) + 10.0);
    } else {
      bandA = pow(1.0 - clamp(-d / (uTail * mix(0.6, 1.3, lobes)), 0.0, 1.0), 2.3);
    }
    bandA *= glow * uStrength * mix(0.6, 1.0, exp(-inset / 140.0)) * held;
  }
  float aroundA = atan(c.y / uSize.y, c.x / uSize.x);
  float rimA = 0.0;
  float hairA = 0.0;
  float shimmer = 0.5;
  if (nearEdge) {
    vec2 edge = perimeterAt(c, uSize * 0.5, uCorner);
    float thickness = 1.0;
    if (uUneven > 0.0) thickness = max(1.0 + (rimThickness(edge.x, edge.y) - 1.0) * uUneven, 0.04);
    float hk = inset / (uRimWidth * thickness);
    float hug = exp(-hk * hk);
    float reached = 1.0 - smoothstep(-uLead * 0.7, uLead * 0.5, d);
    float kept = smoothstep(-uRimSoftness, uRimSoftness, d + (uF[3] - uF[12]) / w.g);
    shimmer = 0.5 + 0.5 * sin(time * 3.4 - edge.x / edge.y * 4.0 * PI);
    rimA = hug * reached * kept * rim * mix(1.0, 0.7 + 0.3 * shimmer, uPulse);
    if (uHairW > 0.0) {
      float line = 1.0 - smoothstep(uHairW * 0.5, uHairW * 0.5 + 0.75, inset);
      float hairKept = smoothstep(-uRimSoftness, uRimSoftness, d + (uF[3] - uF[18]) / w.g);
      hairA = line * reached * hairKept * rim * uHairO
        * mix(0.5, 1.0, smoothstep(0.1, 1.5, thickness))
        * mix(1.0, 0.55 + 0.45 * shimmer, uPulse);
    }
  }
  float a = 1.0 - (1.0 - bandA) * (1.0 - rimA);
  float total = 1.0 - (1.0 - a) * (1.0 - hairA);
  if (total <= 0.0005) {
    outColor = vec4((col + dither(gl_FragCoord.xy) / 255.0) * own, own);
    return;
  }
  float flow = 0.62 + (ring ? turn / (2.0 * PI) : along * 0.2) + time * 0.13 + d * 0.0015 + (ring ? 0.0 : 0.05 * sin(w.q.y * 0.009 + time));
  vec3 lab = paletteAt(flow);
  lab = mix(lab, uAhead, 0.5 * exp(-pow((d - 30.0) / 50.0, 2.0)));
  lab = mix(lab, uBehind, 0.5 * exp(-pow((d + 84.0) / 72.0, 2.0)));
  lab.yz *= 1.22;
  lab = mix(lab, vec3(0.99, 0.0, 0.0), 0.7 * exp(-pow((d + 8.0) / 26.0, 2.0)));
  vec3 rimLab = paletteAt(aroundA / (2.0 * PI) + time * (0.12 + 0.25 * uPulse) + inset * 0.0012);
  rimLab.yz *= 1.1;
  lab = mix(lab, rimLab, rimA / (rimA + bandA + 1e-4));
  vec3 rgb = oklabToSRGB(lab);
  if (hairA > 0.0) {
    vec3 hair = mix(oklabToSRGB(rimLab), vec3(1.0), uHairWhite * (0.5 + 0.5 * shimmer));
    rgb = (rgb * a * (1.0 - hairA) + hair * hairA) / total;
  }
  float noise = dither(gl_FragCoord.xy) * 2.0 / 255.0;
  float over = clamp(total + noise, 0.0, 1.0);
  outColor = vec4(col * own * (1.0 - over) + clamp(rgb + noise, 0.0, 1.0) * over, 1.0 - (1.0 - own) * (1.0 - over));
}`;

const DOT_VERT = `#version 300 es
in vec3 aDot;
uniform vec2 uSize;
uniform float uPoint;
out float vA;
void main() {
  vec2 clip = vec2(aDot.x / uSize.x * 2.0 - 1.0, 1.0 - aDot.y / uSize.y * 2.0);
  gl_Position = vec4(clip, 0.0, 1.0);
  gl_PointSize = uPoint;
  vA = aDot.z;
}`;

const DOT_FRAG = `#version 300 es
precision highp float;
in float vA;
uniform float uScale;
uniform float uPoint;
out vec4 outColor;
void main() {
  float a = fract(vA);
  float size = floor(vA) / 10.0;
  float r = length(gl_PointCoord - 0.5) * uPoint;
  float edge = size * uScale * 0.5;
  float cov = clamp(edge - r + 0.5, 0.0, 1.0);
  outColor = vec4(vec3(1.0) * a * cov, a * cov);
}`;

// Verbatim gather shader from bilalgursen/liquid-glass (`glass-gather.ts`, MIT):
// radial inward gravity pull + 16-tap golden-angle blur haze ring around the pressed button.
const GATHER_VERT = `#version 300 es
in vec2 aPos;
out vec2 vUV;
void main() {
  vUV = aPos * 0.5 + 0.5;
  vUV.y = 1.0 - vUV.y;
  gl_Position = vec4(aPos, 0.0, 1.0);
}`;

const GATHER_FRAG = `#version 300 es
precision highp float;
in vec2 vUV;
out vec4 outColor;
uniform sampler2D uPage;
uniform vec2 uRes;
uniform float uDpr;
uniform vec2 uO;
uniform float uSpan;
uniform float uReach;
uniform float uScale;
uniform float uGather;
uniform float uHaze;
uniform float uFront;
uniform float uWidth;
uniform float uRing;
uniform vec2 uLean;
uniform vec4 uWave;
uniform float uSplit;
uniform vec4 uKeep;
uniform float uKeepR;

vec4 page(vec2 p, float lod) {
  return textureLod(uPage, clamp(p / uRes, vec2(0.0), vec2(1.0)), lod);
}
const vec2 GATHER_SPIRAL[15] = vec2[15](
  vec2(-0.184349,  0.168866),
  vec2( 0.031094, -0.352182),
  vec2( 0.252931,  0.351463),
  vec2(-0.491085, -0.094000),
  vec2( 0.491547, -0.266235),
  vec2(-0.228661,  0.568079),
  vec2(-0.205579, -0.628681),
  vec2( 0.614311,  0.349257),
  vec2(-0.733078,  0.158367),
  vec2( 0.483677, -0.625352),
  vec2( 0.044233,  0.827975),
  vec2(-0.622354, -0.602226),
  vec2( 0.900119,  0.047218),
  vec2(-0.742958,  0.568344),
  vec2( 0.223354, -0.942131)
);
vec4 soft(vec2 p, float r) {
  if (r < 0.4) return page(p, 0.0);
  float lod = max(0.0, log2(r * uDpr / 5.0));
  vec4 acc = page(p, lod);
  for (int i = 0; i < 15; i++) {
    acc += page(p + GATHER_SPIRAL[i] * r, lod);
  }
  return acc * 0.0625;
}
void main() {
  vec2 px = vUV * uRes;
  vec2 d = px - uO;
  float dist = length(d);
  vec2 dir = dist > 0.001 ? d / dist : vec2(0.0);
  float within = 1.0 - smoothstep(0.6 * uReach, uReach, dist);

  float near = exp(-dist / (uLean.y * uSpan));
  vec2 move = d * uGather * uLean.x * near;
  float blur = uHaze * uWave.x * uScale * near * near * smoothstep(48.0, 48.0 + 0.22 * uSpan, dist);

  float u = (dist - uFront) / max(uWidth, 0.001);
  float crest = exp(-u * u);
  float trough = exp(-pow((u + 2.6) / 1.4, 2.0));
  move -= dir * (crest * uWave.y - trough * uWave.z) * uRing * uScale;
  blur += uWave.w * uScale * uRing * exp(-pow((u * 0.5 + 0.2) / 0.9, 2.0));

  move *= within;
  blur *= within;

  float shown = smoothstep(0.2, 1.2, length(move) + blur);
  if (uKeep.z > 0.0) {
    vec2 q = abs(px - uKeep.xy) - uKeep.zw + uKeepR;
    shown *= smoothstep(-0.5, 0.5, length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - uKeepR);
  }
  if (shown <= 0.0) {
    outColor = vec4(0.0);
    return;
  }
  vec2 sp = px + move;
  vec4 col = soft(sp, blur);
  float split = crest * uRing * uSplit * uScale * within;
  if (split > 0.3) {
    float lod = max(0.0, log2(blur * uDpr / 5.0));
    col.r = page(sp + dir * split, lod).r;
    col.b = page(sp - dir * split, lod).b;
  }
  outColor = vec4(col.rgb * shown, shown);
}`;

const SCREEN_UNIFORMS = ["uC0", "uC1", "uC2", "uR0", "uR1", "uR2"];

function compile(gl, type, src) {
  const sh = gl.createShader(type);
  gl.shaderSource(sh, src);
  gl.compileShader(sh);
  if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) {
    throw new Error(gl.getShaderInfoLog(sh) || "wave shader compile failed");
  }
  return sh;
}

function makeProgram(gl, vs, fs) {
  const p = gl.createProgram();
  gl.attachShader(p, compile(gl, gl.VERTEX_SHADER, vs));
  gl.attachShader(p, compile(gl, gl.FRAGMENT_SHADER, fs));
  gl.bindAttribLocation(p, 0, "aPos");
  gl.bindAttribLocation(p, 0, "aDot");
  gl.linkProgram(p);
  if (!gl.getProgramParameter(p, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(p) || "link");
  const cache = new Map();
  const loc = (name) => {
    if (!cache.has(name)) cache.set(name, gl.getUniformLocation(p, name));
    return cache.get(name);
  };
  return { p, loc };
}

let eng = null;
let failed = false;

function initWaveGL() {
  if (eng) return eng;
  if (failed) return null;
  try {
    const canvas = document.createElement("canvas");
    const gl = canvas.getContext("webgl2", {
      antialias: false,
      premultipliedAlpha: true,
      alpha: true,
      depth: false,
      stencil: false,
      preserveDrawingBuffer: true,
    });
    if (!gl) { failed = true; return null; }
    const main = makeProgram(gl, VERT, MAIN_FRAG);
    const blur = makeProgram(gl, VERT, BLUR_FRAG);
    const copy = makeProgram(gl, VERT, COPY_FRAG);
    const dot = makeProgram(gl, DOT_VERT, DOT_FRAG);
    const gather = makeProgram(gl, GATHER_VERT, GATHER_FRAG);
    const quad = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, quad);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const dotsBuf = gl.createBuffer();

    const makeTex = (w, h, source, mip) => {
      const tex = gl.createTexture();
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
      if (source) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, source);
      else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, mip ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      if (mip) gl.generateMipmap(gl.TEXTURE_2D);
      return tex;
    };
    const makeTarget = (w, h) => {
      const tex = makeTex(w, h, null, false);
      const fb = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, fb);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
      return { tex, fb, w, h };
    };
    const dropTarget = (t) => { if (!t) return; gl.deleteTexture(t.tex); gl.deleteFramebuffer(t.fb); };
    const quadDraw = (prog) => {
      gl.useProgram(prog.p);
      gl.bindBuffer(gl.ARRAY_BUFFER, quad);
      gl.enableVertexAttribArray(0);
      gl.vertexAttribPointer(0, 2, gl.FLOAT, false, 0, 0);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    };

    const scratches = new Map();
    const scratch = (w, h) => {
      const key = `${w}x${h}`;
      let t = scratches.get(key);
      if (!t) { t = makeTarget(w, h); scratches.set(key, t); }
      return t;
    };

    const blurTex = (sharp, w, h, sizeW, sigmaPt, into) => {
      const pxPerPt = w / sizeW;
      const sigmaPx = sigmaPt * pxPerPt;
      const f = Math.max(1, Math.round(sigmaPx / 5));
      const dw = Math.max(1, Math.round(w / f));
      const dh = Math.max(1, Math.round(h / f));
      let small = into;
      if (!small || small.w !== dw || small.h !== dh) {
        dropTarget(small);
        small = makeTarget(dw, dh);
      }
      const tmp = scratch(dw, dh);
      gl.viewport(0, 0, dw, dh);
      gl.bindFramebuffer(gl.FRAMEBUFFER, small.fb);
      gl.activeTexture(gl.TEXTURE0);
      gl.bindTexture(gl.TEXTURE_2D, sharp);
      gl.useProgram(copy.p);
      gl.uniform1i(copy.loc("uTex"), 0);
      gl.uniform1f(copy.loc("uLod"), Math.log2(f));
      quadDraw(copy);
      const sigma = sigmaPx / f;
      gl.useProgram(blur.p);
      gl.uniform1i(blur.loc("uTex"), 0);
      gl.uniform1f(blur.loc("uSigma"), Math.max(sigma, 0.01));
      gl.bindFramebuffer(gl.FRAMEBUFFER, tmp.fb);
      gl.bindTexture(gl.TEXTURE_2D, small.tex);
      gl.uniform2f(blur.loc("uStep"), 1 / dw, 0);
      quadDraw(blur);
      gl.bindFramebuffer(gl.FRAMEBUFFER, small.fb);
      gl.bindTexture(gl.TEXTURE_2D, tmp.tex);
      gl.uniform2f(blur.loc("uStep"), 0, 1 / dh);
      quadDraw(blur);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      return small;
    };

    const srcCanvas = document.createElement("canvas");
    const srcCtx = srcCanvas.getContext("2d", { alpha: false });
    eng = {
      canvas, gl, main, blur, copy, dot, gather, quad, dotsBuf, quadDraw, makeTex, blurTex, dropTarget,
      screen: null,
      field: new Float32Array(19),
      pal: new Float32Array(27),
      ahead: new Float32Array(3),
      behind: new Float32Array(3),
      dotState: { data: new Float32Array(128 * 3), count: 0 },
      dotsAlloc: 0,
      particlesCache: new Map(),
      srcCanvas, srcCtx,
    };
    return eng;
  } catch (err) {
    console.error("Liquid Glass Wave WebGL2 init failed:", err);
    failed = true;
    return null;
  }
}

export function drawWaveSweepGL(ctx, wave) {
  const [bx, by, bw, bh] = wave.bounds;
  if (bw <= 2 || bh <= 2) return true;
  const e = initWaveGL();
  if (!e) return false;

  const { canvas, gl, main, dot, gather, dotsBuf, quadDraw, makeTex, blurTex, dropTarget, srcCanvas, srcCtx } = e;
  const m = ctx.getTransform ? ctx.getTransform() : { a: 1, d: 1, e: 0, f: 0 };
  const dpr = Math.max(0.5, Math.min(2, Math.hypot(m.a, m.b || 0) || 1));
  const pw = Math.max(2, Math.round(bw * dpr));
  const ph = Math.max(2, Math.round(bh * dpr));
  if (canvas.width !== pw || canvas.height !== ph) {
    canvas.width = pw;
    canvas.height = ph;
  }

  // Negative progress (-lean_amount) OR `from === 5` (full `gatherPage` lean + outward ripple for GlassToast)
  // runs the verbatim `glass-gather.ts` radial gravity-pull + blur haze + release ripple shader.
  if (wave.progress < 0 || wave.from === 5) {
    const isToastGather = wave.from === 5;
    let lean = 0, haze = 0, front = 0, ring = 0;
    const span = isToastGather ? 420 : Math.min(bw, bh, 420);
    const reach = span * 1.15;
    const width = (0.5 * reach) / Math.sqrt(28);
    if (isToastGather) {
      const tMs = Math.max(0, wave.progress * 1000);
      const easeS = (p) => p * p * (3 - 2 * p);
      if (tMs < 360) {
        const pull = clamp(tMs / 360, 0, 1);
        lean = easeS(pull) * pull;
        haze = lean;
      } else {
        const since = tMs - 360;
        const k = clamp(since / 1100, 0, 1);
        if (k >= 1) return true;
        lean = Math.pow(Math.max(0, 1 - since / 220), 2);
        haze = lean;
        front = (0.08 + 0.92 * (1 - Math.pow(1 - k, 2.4))) * reach;
        ring = Math.pow(1 - k, 1.2) * easeS(clamp(since / 140, 0, 1)) * easeS(clamp(since / 120, 0, 1));
      }
      if (lean <= 0.001 && ring <= 0.001) return true;
    } else {
      lean = clamp(-wave.progress, 0, 2);
      haze = Math.min(1, lean);
      if (lean <= 0.002) return true;
    }
    const [sx0, sy0, sw0, sh0] = wave.source;
    const oxFull = sw0 > 4 ? (sx0 - bx + sw0 * 0.5) : bw * 0.5;
    const oyFull = sh0 > 4 ? (sy0 - by + sh0 * 0.5) : bh * 0.5;
    // Scope the gather field to `point ± reach` clamped to the viewport (exact `glass-gather.ts`),
    // avoiding full-viewport upload, mipmap, and fragment shading outside the active field!
    const fLeft = Math.max(0, Math.floor(oxFull - reach));
    const fTop = Math.max(0, Math.floor(oyFull - reach));
    const fRight = Math.min(bw, Math.ceil(oxFull + reach));
    const fBottom = Math.min(bh, Math.ceil(oyFull + reach));
    const fw = Math.max(2, fRight - fLeft);
    const fh = Math.max(2, fBottom - fTop);
    const fpw = Math.max(2, Math.round(fw * dpr));
    const fph = Math.max(2, Math.round(fh * dpr));
    if (canvas.width !== fpw || canvas.height !== fph) {
      canvas.width = fpw;
      canvas.height = fph;
    }

    // Reuse cached snapshot for up to 120ms (`RETAKE` in `glass-gather.ts`) during a continuous
    // toast gather run, cutting 88-frame texture upload + mipmap work by ~7x!
    const nowMs = performance.now();
    const gCache = e.gatherCache || (e.gatherCache = { tex: null, w: 0, h: 0, takenAt: -1e9, lastP: 1e9, ox: -1, oy: -1 });
    const needSnap =
      !gCache.tex ||
      gCache.w !== fpw ||
      gCache.h !== fph ||
      !isToastGather ||
      wave.progress < gCache.lastP - 0.001 ||
      Math.abs(oxFull - gCache.ox) > 1 ||
      Math.abs(oyFull - gCache.oy) > 1 ||
      nowMs - gCache.takenAt >= 120;
    gCache.lastP = wave.progress;

    if (needSnap) {
      if (srcCanvas.width !== fpw || srcCanvas.height !== fph) {
        srcCanvas.width = fpw;
        srcCanvas.height = fph;
      }
      srcCtx.setTransform(1, 0, 0, 1, 0, 0);
      srcCtx.fillStyle = "#0a0a0a";
      srcCtx.fillRect(0, 0, fpw, fph);
      if (ctx.canvas) {
        const sx = Math.max(0, Math.round(m.a * (bx + fLeft) + m.e));
        const sy = Math.max(0, Math.round(m.d * (by + fTop) + m.f));
        const sw = Math.min(fpw, ctx.canvas.width - sx);
        const sh = Math.min(fph, ctx.canvas.height - sy);
        if (sw > 0 && sh > 0) srcCtx.drawImage(ctx.canvas, sx, sy, sw, sh, 0, 0, sw, sh);
      }
      if (!gCache.tex || gCache.w !== fpw || gCache.h !== fph) {
        if (gCache.tex) gl.deleteTexture(gCache.tex);
        gCache.tex = makeTex(fpw, fph, srcCanvas, true);
        gCache.w = fpw;
        gCache.h = fph;
      } else {
        gl.bindTexture(gl.TEXTURE_2D, gCache.tex);
        gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
        gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
        gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, srcCanvas);
        gl.generateMipmap(gl.TEXTURE_2D);
      }
      gCache.takenAt = nowMs;
      gCache.ox = oxFull;
      gCache.oy = oyFull;
    }

    const ox = oxFull - fLeft;
    const oy = oyFull - fTop;
    const sc = clamp(span / 600, isToastGather ? 0.25 : 0.35, 1);

    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, fpw, fph);
    gl.clearColor(0, 0, 0, 0);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.disable(gl.BLEND);
    gl.useProgram(gather.p);
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, gCache.tex);
    gl.uniform1i(gather.loc("uPage"), 0);
    gl.uniform2f(gather.loc("uRes"), fw, fh);
    gl.uniform1f(gather.loc("uDpr"), dpr);
    gl.uniform2f(gather.loc("uO"), ox, oy);
    gl.uniform1f(gather.loc("uSpan"), span);
    gl.uniform1f(gather.loc("uReach"), reach);
    gl.uniform1f(gather.loc("uScale"), sc);
    gl.uniform1f(gather.loc("uGather"), lean);
    gl.uniform1f(gather.loc("uHaze"), haze);
    gl.uniform1f(gather.loc("uFront"), front);
    gl.uniform1f(gather.loc("uWidth"), width);
    gl.uniform1f(gather.loc("uRing"), ring);
    gl.uniform2f(gather.loc("uLean"), 0.16, 0.45);
    gl.uniform4f(gather.loc("uWave"), isToastGather ? 40 : 16, 22, 8, 14);
    gl.uniform1f(gather.loc("uSplit"), 2);
    if (isToastGather) {
      gl.uniform4f(gather.loc("uKeep"), 0, 0, 0, 0);
      gl.uniform1f(gather.loc("uKeepR"), 0);
    } else {
      gl.uniform4f(gather.loc("uKeep"), ox, oy, sw0 * 0.5 + 4, sh0 * 0.5 + 4);
      gl.uniform1f(gather.loc("uKeepR"), sh0 * 0.5 + 4);
    }
    quadDraw(gather);
    ctx.drawImage(canvas, 0, 0, fpw, fph, bx + fLeft, by + fTop, fw, fh);
    return true;
  }

  // Direction mapping: 0=top, 1=bottom, 2=left, 3=right, 4=center
  const ring = wave.from === 4;
  const type = ring ? "center" : (wave.from === 2 || wave.from === 3) ? "horizontal" : "vertical";
  const flipX = wave.from === 3;
  const flipY = wave.from === 0;

  const k = clamp(Math.sqrt((bw * bh) / PHONE), 0.6, 2.2);
  const vw = bw / k;
  const vh = bh / k;
  const style = defaultStyle(type);
  style.hairlineWidth /= Math.sqrt(k);
  style.particleSize /= Math.sqrt(k);
  const pal = paletteFromFour(wave.palette.map((c) => [c[0] * 255, c[1] * 255, c[2] * 255]));

  // Capture live backdrop canvas into WebGL2 screen texture (with near/far Gaussian blurs).
  if (srcCanvas.width !== pw || srcCanvas.height !== ph) {
    srcCanvas.width = pw;
    srcCanvas.height = ph;
  }
  srcCtx.save();
  srcCtx.setTransform(1, 0, 0, 1, 0, 0);
  srcCtx.fillStyle = "#0a0a0a";
  srcCtx.fillRect(0, 0, pw, ph);
  srcCtx.setTransform(flipX ? -1 : 1, 0, 0, flipY ? -1 : 1, flipX ? pw : 0, flipY ? ph : 0);
  if (ctx.canvas) {
    const sx = Math.max(0, Math.round(m.a * bx + m.e));
    const sy = Math.max(0, Math.round(m.d * by + m.f));
    const sw = Math.min(pw, ctx.canvas.width - sx);
    const sh = Math.min(ph, ctx.canvas.height - sy);
    if (sw > 0 && sh > 0) srcCtx.drawImage(ctx.canvas, sx, sy, sw, sh, 0, 0, sw, sh);
  }
  srcCtx.restore();

  let scr = e.screen;
  if (scr && (scr.w !== pw || scr.h !== ph)) {
    gl.deleteTexture(scr.sharp);
    dropTarget(scr.near);
    dropTarget(scr.far);
    scr = null;
  }
  if (!scr) {
    scr = { sharp: makeTex(pw, ph, srcCanvas, true), near: null, far: null, w: pw, h: ph };
  } else {
    gl.bindTexture(gl.TEXTURE_2D, scr.sharp);
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, false);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, false);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, srcCanvas);
    gl.generateMipmap(gl.TEXTURE_2D);
  }
  scr.near = blurTex(scr.sharp, pw, ph, vw, NEAR, scr.near);
  scr.far = blurTex(scr.sharp, pw, ph, vw, Math.max(style.blur, NEAR), scr.far);
  e.screen = scr;

  // Source rect in wave points.
  const [sx0, sy0, sw0, sh0] = wave.source;
  let css;
  if (ring) {
    const rx = flipX ? bw - (sx0 - bx + sw0) : (sx0 - bx);
    const ry = flipY ? bh - (sy0 - by + sh0) : (sy0 - by);
    css = sw0 > 4 && sh0 > 4
      ? { x: rx, y: ry, w: sw0, h: sh0 }
      : { x: bw * 0.5 - 29 * k, y: bh * 0.5 - 29 * k, w: 58 * k, h: 58 * k };
  } else if (type === "horizontal") {
    const long = Math.min(bh * 0.5, 240 * k);
    css = { x: -20 * k, y: bh * 0.5 - long / 2, w: 40 * k, h: long };
  } else {
    const long = Math.min(bw - 48 * k, 345 * k);
    css = { x: bw * 0.5 - long / 2, y: bh - 20 * k, w: long, h: 40 * k };
  }
  const srcPt = { x: css.x / k, y: css.y / k, w: css.w / k, h: css.h / k };

  const front = waveFront(wave.progress, srcPt, vw, vh, style);
  const lumps = rimLumps(front.time, vw, vh, style.cornerRadius, style.rimPulse);

  const pKey = `${type}:${Math.round(style.particleSize * 100)}`;
  let particles = e.particlesCache.get(pKey);
  if (!particles) {
    particles = makeParticles(style);
    e.particlesCache.set(pKey, particles);
  }
  if (e.dotState.data.length < particles.length * 3) {
    e.dotState.data = new Float32Array(particles.length * 3);
  }
  fillDots(particles, front, srcPt, style, e.dotState);

  gl.bindFramebuffer(gl.FRAMEBUFFER, null);
  gl.viewport(0, 0, pw, ph);
  gl.clearColor(0, 0, 0, 0);
  gl.clear(gl.COLOR_BUFFER_BIT);
  gl.disable(gl.BLEND);
  gl.useProgram(main.p);
  for (let i = 0; i < 6; i++) {
    const t = i % 3 === 0 ? scr.sharp : i % 3 === 1 ? scr.near.tex : scr.far.tex;
    gl.activeTexture(gl.TEXTURE0 + i);
    gl.bindTexture(gl.TEXTURE_2D, t);
    gl.uniform1i(main.loc(SCREEN_UNIFORMS[i]), i);
  }
  gl.uniform2f(main.loc("uSize"), vw, vh);
  gl.uniform2f(main.loc("uPx"), pw, ph);
  gl.uniform1i(main.loc("uLive"), 1);

  const f = e.field;
  f[0] = front.ox; f[1] = front.oy; f[2] = front.spine; f[3] = front.radius;
  f[4] = front.squash; f[5] = front.time; f[6] = front.energy; f[7] = front.swell;
  f[8] = front.width; f[9] = front.height; f[10] = front.gravity; f[11] = front.glow;
  f[12] = front.clearRadius; f[13] = front.rim; f[14] = front.tilt; f[15] = front.ring ? 1 : 0;
  f[16] = front.hold; f[17] = front.launched ? 1 : 0; f[18] = front.hairClearRadius;
  gl.uniform1fv(main.loc("uF"), f);

  const acting = front.energy > 0;
  gl.uniform1i(main.loc("uContent"), front.hasCleared ? 0 : 1);
  gl.uniform1i(main.loc("uRevealed"), front.launched ? 1 : 0);
  gl.uniform1i(main.loc("uLens"), acting || front.gravity > 0 ? 1 : 0);
  gl.uniform1i(main.loc("uSame"), 1);
  gl.uniform1i(main.loc("uRound"), 0);
  gl.uniform1f(main.loc("uFloor"), 0);
  gl.uniform1f(main.loc("uRelease"), 0);
  gl.uniform1f(main.loc("uAmplitude"), style.amplitude);
  gl.uniform1f(main.loc("uLensWidth"), style.lensWidth);
  gl.uniform1f(main.loc("uAberration"), style.aberration);
  gl.uniform1f(main.loc("uBlur"), acting ? Math.max(style.blur, NEAR) : 0);
  gl.uniform1f(main.loc("uBlurAhead"), style.blurAhead);
  gl.uniform1f(main.loc("uBlurBehind"), style.blurBehind);
  gl.uniform1f(main.loc("uNear"), NEAR);

  for (let i = 0; i < pal.colors.length; i++) e.pal.set(oklab(pal.colors[i]), i * 3);
  e.ahead.set(oklab(pal.ahead));
  e.behind.set(oklab(pal.behind));
  gl.uniform3fv(main.loc("uPal"), e.pal);
  gl.uniform1i(main.loc("uPalCount"), pal.colors.length);
  gl.uniform3fv(main.loc("uAhead"), e.ahead);
  gl.uniform3fv(main.loc("uBehind"), e.behind);
  gl.uniform1f(main.loc("uLead"), style.lead);
  gl.uniform1f(main.loc("uTail"), style.tail);
  gl.uniform1f(main.loc("uStrength"), style.strength);
  gl.uniform1f(main.loc("uRimWidth"), style.rimWidth);
  gl.uniform1f(main.loc("uRimSoftness"), style.rimSoftness);
  gl.uniform1f(main.loc("uCorner"), style.cornerRadius);
  gl.uniform1f(main.loc("uUneven"), style.rimUnevenness);
  gl.uniform1f(main.loc("uPulse"), style.rimPulse);
  gl.uniform1f(main.loc("uHairW"), style.hairlineWidth);
  gl.uniform1f(main.loc("uHairO"), style.hairlineOpacity);
  gl.uniform1f(main.loc("uHairWhite"), style.hairlineWhite);
  gl.uniform3fv(main.loc("uLumps"), lumps);
  quadDraw(main);

  if (e.dotState.count > 0) {
    gl.enable(gl.BLEND);
    gl.blendFunc(gl.ONE, gl.ONE_MINUS_SRC_ALPHA);
    gl.useProgram(dot.p);
    gl.uniform2f(dot.loc("uSize"), vw, vh);
    const scale = pw / vw;
    gl.uniform1f(dot.loc("uScale"), scale);
    gl.uniform1f(dot.loc("uPoint"), Math.ceil((style.particleSize + 1) * scale) + 2);
    gl.bindBuffer(gl.ARRAY_BUFFER, dotsBuf);
    if (e.dotsAlloc < e.dotState.data.length) {
      gl.bufferData(gl.ARRAY_BUFFER, e.dotState.data.byteLength, gl.DYNAMIC_DRAW);
      e.dotsAlloc = e.dotState.data.length;
    }
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, e.dotState.data, 0, e.dotState.count * 3);
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
    gl.drawArrays(gl.POINTS, 0, e.dotState.count);
    gl.disable(gl.BLEND);
  }

  ctx.save();
  if (flipX || flipY) {
    ctx.translate(bx + (flipX ? bw : 0), by + (flipY ? bh : 0));
    ctx.scale(flipX ? -1 : 1, flipY ? -1 : 1);
    ctx.drawImage(canvas, 0, 0, pw, ph, 0, 0, bw, bh);
  } else {
    ctx.drawImage(canvas, 0, 0, pw, ph, bx, by, bw, bh);
  }
  ctx.restore();
  return true;
}
