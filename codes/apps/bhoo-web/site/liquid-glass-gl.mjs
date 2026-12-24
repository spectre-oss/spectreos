// Shared WebGL2 Liquid Glass lens renderer for Bhoo canvas-painter.
// Uses the verbatim GLSL ES 3.00 VERTEX and FRAGMENT shaders from bilalgursen/liquid-glass
// (context/liquid-glass/src/components/liquid-glass/engine.ts, commit bd3f6213581817b8f376e4183882c1b5e5683b1c).
// Copyright (c) 2026 Bilal Abdullah Gürşen — MIT License.

const VERTEX = `#version 300 es
in vec2 a;
void main() { gl_Position = vec4(a, 0.0, 1.0); }
`

const FRAGMENT = `#version 300 es
precision highp float;
uniform vec2 uSize, uCenter, uHalf, uLightDir;
uniform float uUnit, uDevicePx, uRadius, uBevel, uBodyX, uBand, uFieldRadius;
// The body's four corners, where they differ (GlassLens.corners): top left, top right, bottom
// right, bottom left. uCorners is their radius, uFieldCorners the radius the bend follows at each
// (as uRadius and uFieldRadius, which all four equal on every other glass).
uniform vec4 uCorners, uFieldCorners;
uniform vec3 uDrop;
// More droplets (GlassLens.droplets), four at most: centre, radius, bridge softness.
uniform vec4 uDrops[4];
uniform float uDropCount;
uniform vec4 uBlob;
uniform vec2 uBlobShape, uBlobNeck, uBlobFade;
uniform float uRim, uCaustic, uInner, uTopRefl, uTopBase, uRimWidth, uFresnel;
uniform float uShadow, uShadowSoft, uShadowOffset, uShadowFlush;
uniform float uLightMix, uEdgeClear;
uniform vec3 uSurface, uColor, uBorder;
uniform float uBorderWidth, uBorderAlpha;
// An outline (GlassLens.outline): its colour and opacity, and its width.
uniform vec4 uOutline;
uniform float uOutlineWidth;
uniform sampler2D uBack, uFront;
uniform float uTextured, uRefract, uMag, uDisp, uBlurCenter, uBlurEdge, uBlurShift, uFrost, uFrostBlur, uFrostMix;
uniform float uFrostEdge, uSaturation, uBendCurve, uEdgeBand;
uniform vec2 uRadial;
uniform vec4 uBezel;
uniform float uBezelShine;
uniform vec4 uGlow;
uniform vec2 uGlowHalo;
uniform float uGlowBlob;
uniform vec4 uLight;
uniform vec4 uBlobMat;
uniform vec4 uBlobLine;
uniform vec4 uBlobLook;
// The frost of large glass, worked out beforehand at a fraction of the size (FROST_PASS in the
// engine). uFrostPass.x: 0 = no such picture, the frost is worked out here as ever; 1 = this draw
// is that picture; 2 = this draw reads it. Then how many pixels one of its texels covers each
// way, and 1 / (that x the picture's size), to find a pixel in it.
uniform sampler2D uFrostPic;
uniform vec4 uFrostPass;
// How many halvings smaller the picture of the page was painted (BACK_SKIP in the engine): its
// mip levels are read that many lower.
uniform float uBackSkip;
uniform float uCssPx;
uniform sampler2D uAround;
uniform vec4 uAroundBox;
uniform float uAroundScale, uReach;
uniform vec4 uMirror, uSeen;
uniform vec2 uBounce;
uniform float uFall, uSoft;
uniform vec2 uUnder;
// The glass this one melts into (COHESION), up to four, in this glass's design units. uNear: centre
// (from the lens centre) and half size. uNearShape: corner radius, the radius its bend follows (as
// uFieldRadius), the bridge's softness, bevel. What the two share across the bridge: uNearTint
// (tint colour and how much of it covers clear glass, or the colour of tinted glass), uNearLine
// (rim line colour and opacity), uNearLook (bend, 1 = clear, rim line width, cursor light angle),
// uNearShade (shadow, its softness and offset, its design unit in this glass's), uNearMirror (as
// uMirror.z, uReach and uSoft, and how much it mirrors, × this glass's) and the light of a press,
// uNearGlow and uNearLight (as uGlow and uLight).
// uNearPair: 1 = that glass's canvas lies over this one's; how joined the two are (0 = apart, 1 =
// the bridge between them has some body: the light of a press on either fills both).
uniform float uNearCount;
uniform vec4 uNear[4], uNearShape[4], uNearTint[4], uNearLine[4], uNearLook[4], uNearShade[4], uNearMirror[4], uNearGlow[4], uNearLight[4];
uniform vec2 uNearPair[4];
// How far the light of a press runs into the glass it reaches before it has faded (× its half height).
uniform float uNearFade;
out vec4 outColor;

// design units -> texture uv (textures are uploaded flipped: top row at v = 1)
vec2 toUv(vec2 d) {
  vec2 q = d * uUnit;
  return clamp(vec2(q.x / uSize.x, 1.0 - q.y / uSize.y), vec2(0.0005), vec2(0.9995));
}
vec3 backdrop(vec2 st, float lod) {
  vec4 c = textureLod(uBack, st, max(lod - uBackSkip, 0.0));
  return c.rgb + (1.0 - c.a) * uSurface;
}
// What surrounds the glass (GlassLens.reflection), at a point of the canvas in design units and
// blurred over spread. Where the picture is empty, or there is none, it is the surface colour.
vec3 around(vec2 d, float spread) {
  vec2 st = clamp((d - uAroundBox.xy) / uAroundBox.zw, vec2(0.002), vec2(0.998));
  vec4 c = textureLod(uAround, vec2(st.x, 1.0 - st.y), log2(max(spread * uAroundScale, 1.0)));
  return c.rgb + (1.0 - c.a) * uSurface;
}
// Precomputed 16-tap golden-angle Gaussian spiral (dx, dy, normalized weight).
// Eliminates 100% of per-pixel sqrt/cos/sin/exp calls while matching 32-tap smoothness via mip LOD.
const vec3 SPIRAL16[16] = vec3[16](
  vec3( 0.160495,  0.411703, 0.155861),
  vec3(-0.684523, -0.359472, 0.129216),
  vec3( 0.986649, -0.072578, 0.107126),
  vec3(-0.858899,  0.793112, 0.088812),
  vec3( 0.289813, -1.293927, 0.073629),
  vec3( 0.594491,  1.337282, 0.061042),
  vec3(-1.425812, -0.712896, 0.050606),
  vec3( 1.712628, -0.008556, 0.041955),
  vec3(-1.258709,  1.320496, 0.034782),
  vec3( 0.219386, -1.913831, 0.028836),
  vec3( 1.074746,  1.715599, 0.023906),
  vec3(-1.999935, -0.706915, 0.019820),
  vec3( 2.091490, -0.713669, 0.016431),
  vec3(-1.269923,  1.922790, 0.013622),
  vec3(-0.181512, -2.371211, 0.011293),
  vec3( 1.622382,  1.856576, 0.009362)
);
const float SPIRAL16_INV = 1.154336; // 1.0 / sum(weights)

// Frosted glass: the backdrop under a gaussian blur of deviation sigma (design units),
// gathered from 16 precomputed taps on a golden-angle spiral out to 2.5 deviations.
vec3 frosted(vec2 p, float sigma) {
  float lod = max(log2(sigma * 1.15 * uUnit) - 0.5, 0.0);
  vec3 sum = vec3(0.0);
  for (int i = 0; i < 16; i++) {
    vec3 s = SPIRAL16[i];
    sum += backdrop(toUv(p + s.xy * sigma), lod) * s.z;
  }
  return sum * SPIRAL16_INV;
}
// The sharp bend: the backdrop at p pushed by bend, its colours split slightly.
vec3 bent(vec2 p, vec2 bend, float split, float lod) {
  return vec3(
    backdrop(toUv(p + bend * (1.0 + split)), lod).r,
    backdrop(toUv(p + bend), lod).g,
    backdrop(toUv(p + bend * (1.0 - split)), lod).b);
}
float roundRect(vec2 p, vec2 b, float r) {
  vec2 q = abs(p) - b + r;
  return length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - r;
}
// The body: a rounded box with a radius of its own in each corner. (The four distances agree
// where the quadrants meet: away from a corner, a rounded box does not depend on its radius.)
float bodyRect(vec2 p, vec4 r) {
  return roundRect(p, uHalf, p.x < 0.0 ? (p.y < 0.0 ? r.x : r.w) : (p.y < 0.0 ? r.y : r.z));
}
float melt(float a, float b, float k) {
  float h = clamp(0.5 + 0.5 * (a - b) / k, 0.0, 1.0);
  return mix(a, b, h) - k * h * (1.0 - h);
}
// The glass shape: a pill body, smoothly unioned with a separating droplet.
float bodyShape(vec2 p) {
  float body = bodyRect(p - vec2(uBodyX, 0.0), uCorners);
  if (uDrop.y > 0.0) {
    float d = length(p - vec2(uDrop.x, 0.0)) - uDrop.y;
    float k = max(uDrop.z, 1e-3);
    float h = clamp(0.5 + 0.5 * (d - body) / k, 0.0, 1.0);
    body = mix(d, body, h) - k * h * (1.0 - h);
  }
  // A row of droplets: each melts into the body and the droplets before it, so they leave as a chain.
  for (int i = 0; i < 4; i++) {
    if (float(i) >= uDropCount) break;
    body = melt(length(p - uDrops[i].xy) - uDrops[i].z, body, max(uDrops[i].w, 1e-3));
  }
  return body;
}
// ...and with the optional second box (uBlobShape.y = its bridge softness, 0 = none).
float blobSoft(vec2 p) {
  float k = uBlobShape.y;
  if (uBlobNeck.y > 0.0) {
    float n = (p.x - uBlobNeck.x) / uBlobNeck.y;
    // A peaked falloff: as the softness drops, the bridge thins into a thread before it breaks.
    k *= exp(0.2 - sqrt(n * n + 0.04));
  }
  // On a small body the bridge belongs to the side that faces the second box: towards the far
  // edge the softness fades out (uBlobFade: how much, and how far in), or it raises a ridge there.
  if (uBlobFade.x > 0.0) {
    float back = smoothstep(-uHalf.y, -uHalf.y + 2.0 * uHalf.y * max(uBlobFade.y, 0.01), p.y * sign(uBlob.y));
    k *= mix(1.0, back, uBlobFade.x);
  }
  return max(k, 1e-3);
}
// The glass's own shape: the body, its droplet and its blob.
float selfShape(vec2 p) {
  float s = bodyShape(p);
  if (uBlobShape.y <= 0.0) return s;
  return melt(roundRect(p - uBlob.xy, uBlob.zw, uBlobShape.x), s, blobSoft(p));
}
// A glass this one melts into (COHESION): a rounded box.
float nearBox(int i, vec2 p) {
  return roundRect(p - uNear[i].xy, uNear[i].zw, uNearShape[i].x);
}
// The shape: its own, melted into every glass within reach.
float shape(vec2 p) {
  float s = selfShape(p);
  for (int i = 0; i < 4; i++) {
    if (float(i) >= uNearCount) break;
    s = melt(nearBox(i, p), s, max(uNearShape[i].z, 1e-3));
  }
  return s;
}
// What casts the drop shadow: the body alone once a blob has a glass of its own.
float caster(vec2 p) {
  return uBlobShape.y > 0.0 && uBlobLine.z > 0.5 ? bodyShape(p) : shape(p);
}
// The body with corners at least as round as the bend is deep (see uBand in main).
float field(vec2 p) {
  float f = bodyRect(p - vec2(uBodyX, 0.0), uFieldCorners);
  if (uBlobShape.y > 0.0) f = melt(roundRect(p - uBlob.xy, uBlob.zw, uBlobShape.x), f, blobSoft(p));
  for (int i = 0; i < 4; i++) {
    if (float(i) >= uNearCount) break;
    f = melt(roundRect(p - uNear[i].xy, uNear[i].zw, uNearShape[i].y), f, max(uNearShape[i].z, 1e-3));
  }
  return f;
}
// The reference darkens linear colour; on sRGB values the same factor is k^(1/2.2).
float dim(float k) { return pow(clamp(k, 0.0, 1.0), 1.0 / 2.2); }
vec3 dim(vec3 k) { return pow(clamp(k, 0.0, 1.0), vec3(1.0 / 2.2)); }
float height(vec2 p, float bevel) {
  float t = pow(clamp(-shape(p) / bevel, 0.0, 1.0), 1.0 / 1.4);
  return sqrt(1.0 - (1.0 - t) * (1.0 - t));
}
// Radial bend (the SVG card's): towards the centre, strongest at the rim, fading over the
// half size. uRadial is the full bend per axis (design units); uEdgeBand / 0.35 = bendDepth.
float radialRatio(float d) {
  return clamp(1.0 - abs(d) / (min(uHalf.x, uHalf.y) * uEdgeBand / 0.35), 0.0, 1.0);
}
// d = shape(q): the caller has it already.
vec2 radialBend(vec2 q, float d) {
  vec2 c = q - vec2(uBodyX, 0.0);
  float k = pow(radialRatio(d), uBendCurve) * smoothstep(1.5 * uCssPx, -0.5 * uCssPx, d);
  return -c / max(length(c), 1e-4) * k * uRadial;
}
// Frost after the bend: every tap is bent on its own, and taps outside the glass are left
// out (the SVG filter saw nothing beyond the card), so the rim keeps its colour.
vec3 frostedRadial(vec2 q, float dq, float sigma) {
  float lod = max(log2(sigma * 1.15 * uUnit) - 0.5, 0.0);
  vec3 sum = vec3(0.0);
  float total = 0.0;
  for (int i = 0; i < 16; i++) {
    vec3 s = SPIRAL16[i];
    vec2 t = q + s.xy * sigma;
    float dt = shape(t);
    float w = s.z * step(dt, 0.0);
    if (w > 0.0) {
      sum += backdrop(toUv(uCenter + t + radialBend(t, dt)), lod) * w;
      total += w;
    }
  }
  return total > 1e-4 ? sum / total : backdrop(toUv(uCenter + q + radialBend(q, dq)), lod);
}
// How much of the frost this deep in the glass is read from the picture (0 = worked out here).
// Within four of the picture's texels of the rim it is worked out in full: it changes too fast
// there for a smaller picture. The picture fades in over the inner half of that band.
float frostDeep(float d) {
  if (uFrostPass.x < 1.5) return 0.0;
  float band = 4.0 * uFrostPass.y * uDevicePx;
  return 1.0 - smoothstep(-band, -0.5 * band, d);
}
vec3 frostPicture() {
  return texture(uFrostPic, gl_FragCoord.xy * uFrostPass.zw).rgb;
}

void main() {
  // The frost's own pass draws one texel for every uFrostPass.y pixels each way, and a little
  // past the rim, so that a pixel on the rim finds its neighbours in the picture.
  bool pre = uFrostPass.x > 0.5 && uFrostPass.x < 1.5;
  vec2 fc = pre ? gl_FragCoord.xy * uFrostPass.y : gl_FragCoord.xy;
  float frostReach = pre ? 1.0 + 2.0 * uFrostPass.y * uDevicePx : 1.0;
  vec2 px = vec2(fc.x, uSize.y - fc.y);
  vec2 local = px / uUnit - uCenter;
  float dist = shape(local);

  // Fast early-out for exterior pixels in FROST_PASS and shadowless/unhalod lenses.
  if (pre && dist >= frostReach) {
    outColor = vec4(0.0);
    return;
  }
  if (!pre && dist > 2.5 * uDevicePx && uShadow <= 0.0 && uGlowHalo.x < 0.5 && uNearCount <= 0.0) {
    outColor = vec4(0.0);
    return;
  }

  // Melted into other glass (COHESION), both canvases draw one body: each its own side of the line
  // where the two glasses are as near (side: how much nearer the nearest neighbour is here). What
  // the look depends on is shared across the bridge: a neighbour takes r / (1 + Σ r) of it, none
  // deep in this glass, half on that line, all of it deep in its own glass. Both canvases work out
  // the same values on the line, so it does not show. Without neighbours, each is this glass's own.
  float side = -1.0;
  float share = 1.0;
  float mine = dist;
  float nearTotal = 1.0;
  float nearT[4] = float[4](0.0, 0.0, 0.0, 0.0);
  float nearD[4] = float[4](0.0, 0.0, 0.0, 0.0);
  float scale = 1.0;
  float bevel = uBevel;
  float refract = uRefract;
  float blurShift = uBlurShift;
  float shadowAmount = uShadow;
  float shadowSoft = uShadowSoft;
  float shadowOffset = uShadowOffset;
  float ny = local.y / uHalf.y;
  float nx = (local.x - uBodyX) / uHalf.x;
  float ly = local.y;
  vec2 lightDir = uLightDir;
  vec3 lineColor = uBorder;
  float lineAlpha = step(1e-4, uBorderWidth) * uBorderAlpha;
  float lineWidth = uBorderWidth;
  vec3 mirrorShape = vec3(uMirror.z, uReach, uSoft);
  float glowNear = 0.0;
  float lightNear = 0.0;
  float ownLight = 1.0;
  if (uNearCount > 0.0) {
    mine = selfShape(local);
    float nearest = 1e9;
    float sumScale = 1.0;
    float sumBevel = uBevel;
    float sumRefract = uRefract;
    vec3 sumShadow = vec3(uShadow, uShadowSoft, uShadowOffset);
    vec3 sumPlace = vec3(ny, nx, ly);
    vec2 sumDir = uLightDir;
    vec3 sumLine = uBorder * lineAlpha;
    float sumAlpha = lineAlpha;
    float sumWidth = uBorderWidth * lineAlpha;
    vec3 sumMirror = mirrorShape;
    float apartAll = 0.0;
    float glowJoined = 0.0;
    float lightJoined = 0.0;
    for (int i = 0; i < 4; i++) {
      if (float(i) >= uNearCount) break;
      float d = nearBox(i, local);
      nearD[i] = d;
      nearest = min(nearest, d);
      // How far this point has gone over to the neighbour: 0 to 1 across the bridge's softness.
      float t = clamp(0.5 + (mine - d) / max(uNearShape[i].z, 1e-3), 0.0, 1.0);
      nearT[i] = t;
      float r = t / max(1.0 - t, 1e-4);
      nearTotal += r;
      vec4 n = uNear[i];
      sumScale += r * uNearShade[i].w;
      sumBevel += r * uNearShape[i].w;
      sumRefract += r * uNearLook[i].x;
      sumShadow += r * uNearShade[i].xyz;
      sumPlace += r * vec3((local.y - n.y) / n.w, (local.x - n.x) / n.z, local.y - n.y);
      sumDir += r * vec2(cos(uNearLook[i].w), sin(uNearLook[i].w));
      float a = uNearLine[i].w;
      sumLine += r * a * uNearLine[i].rgb;
      sumAlpha += r * a;
      sumWidth += r * a * uNearLook[i].z;
      sumMirror += r * uNearMirror[i].xyz;
      // The light of a press on either glass: shared like the rest while they are apart, and all of
      // it everywhere once they are joined, so it runs on through the whole body.
      // ...fading as it goes deeper into this glass from the line between them, as a reflection would.
      float join = uNearPair[i].y * exp(-max(d - mine, 0.0) / max(uHalf.y * uNearFade, 0.5));
      float apart = r * (1.0 - join);
      apartAll += apart;
      vec2 gd = (local - uNearGlow[i].xy) / max(uNearGlow[i].z, 1.0);
      float glow = uNearGlow[i].w * exp(-dot(gd, gd));
      float light = uNearLight[i].w * max(1.0 - length(local - uNearLight[i].xy) / max(uNearLight[i].z, 1e-3), 0.0);
      glowNear += apart * glow;
      lightNear += apart * light;
      glowJoined += join * glow;
      lightJoined += join * light;
    }
    side = mine - nearest;
    share = clamp(0.5 - side / (4.0 * uDevicePx), 0.0, 1.0);
    // Lengths built into the look (in design units) follow the shared design unit.
    scale = sumScale / nearTotal;
    bevel = sumBevel / nearTotal;
    refract = sumRefract / nearTotal;
    blurShift = uBlurShift + log2(max(scale, 1e-3));
    shadowAmount = sumShadow.x / nearTotal;
    shadowSoft = sumShadow.y / nearTotal;
    shadowOffset = sumShadow.z / nearTotal;
    ny = sumPlace.x / nearTotal;
    nx = sumPlace.y / nearTotal;
    ly = sumPlace.z / nearTotal;
    if (dot(sumDir, sumDir) > 1e-6) lightDir = normalize(sumDir);
    lineAlpha = sumAlpha / nearTotal;
    if (sumAlpha > 1e-4) {
      lineColor = sumLine / sumAlpha;
      lineWidth = sumWidth / sumAlpha;
    }
    mirrorShape = sumMirror / nearTotal;
    glowNear = glowNear / nearTotal + glowJoined;
    lightNear = lightNear / nearTotal + lightJoined;
    ownLight = 1.0 - apartAll / nearTotal;
  }

  // Drop shadow: tight + ambient, kept near the glass, faded before the canvas edge.
  vec4 outsideCol = vec4(0.0);
  float border = min(min(px.x, px.y), min(uSize.x - px.x, uSize.y - px.y));
  if (shadowAmount > 0.0 && !pre) {
    float vFade = smoothstep(-0.1, 0.9, ny) * 0.92 + 0.08;
    float outside = mix(smoothstep(-4.0 * scale, 14.0 * scale, dist), 1.0, uShadowFlush);
    float near = 1.0 - smoothstep(-6.0 * scale, shadowSoft, caster(local - vec2(0.0, shadowOffset)));
    float far = 1.0 - smoothstep(-10.0 * scale, shadowSoft * 1.5, caster(local - vec2(0.0, shadowOffset * 1.6)));
    float sh = clamp((near + far) * shadowAmount * vFade * outside, 0.0, 0.85) * smoothstep(0.0, 14.0, border);
    outsideCol = vec4(0.0, 0.0, 0.0, 1.0 - dim(1.0 - sh));
  }

  // Glow (see below): its strength here. It stays inside the glass unless a halo is asked for
  // (uGlowHalo: 1 = around the body, 2 = around the blob; and how much).
  float glowAt = 0.0;
  if (uGlow.w > 0.0) {
    vec2 gd = (local - uGlow.xy) / max(uGlow.z, 1.0);
    glowAt = uGlow.w * exp(-dot(gd, gd));
    if (uGlowHalo.x > 0.5) {
      // Past that edge it brightens the page the same way: the page's own colour at its
      // brightest, laid over just thick enough to lift the surface colour to L^(1 / (1 + halo)).
      float edgeDist = uGlowHalo.x > 1.5 ? roundRect(local - uBlob.xy, uBlob.zw, uBlobShape.x) : bodyRect(local - vec2(uBodyX, 0.0), uCorners);
      float halo = glowAt * uGlowHalo.y * exp(-max(edgeDist, 0.0) / 28.0) * smoothstep(0.0, 14.0, border);
      float pageL = max(dot(uSurface, vec3(0.2126, 0.7152, 0.0722)), 1e-4);
      float pageMax = max(max(uSurface.r, uSurface.g), uSurface.b);
      float cover = clamp((pow(pageL, 1.0 / (1.0 + halo)) / pageL - 1.0) * pageMax / max(1.0 - pageMax, 1e-3), 0.0, 1.0);
      outsideCol = vec4(uSurface / max(pageMax, 1e-3) * cover, cover + outsideCol.a * (1.0 - cover));
    }
  }

  // Outside the glass the shadow (and the halo) is the whole pixel: about half of every canvas
  // stops here, before the bevel, the bend and the light are worked out.
  float aa = max(fwidth(dist), 1e-4);
  float mask = 1.0 - smoothstep(-aa, aa, dist);
  // Past the line, the neighbour's own canvas draws the body: here only this glass's share of the
  // shadow the two cast together. Along the line the two canvases cross-fade over a few px: the
  // one beneath draws its glass a little past the line, and the one above fades in over it, so
  // what little the two pictures differ by (each blurs its own picture of the page) does not show
  // as a line. cover: how much of the glass this canvas draws here.
  float cover = 1.0;
  if (uNearCount > 0.0) {
    outsideCol *= share;
    float fade = 4.0 * uCssPx;
    for (int i = 0; i < 4; i++) {
      if (float(i) >= uNearCount) break;
      float s = mine - nearD[i];
      if (uNearPair[i].x > 0.5) cover *= step(s, fade + 2.0 * uDevicePx);
      else cover *= smoothstep(fade, -fade, s);
    }
    if (cover <= 0.0 && !pre) {
      outColor = outsideCol * (1.0 - mask);
      return;
    }
  }
  if (mask <= 0.0 && !pre) {
    outColor = outsideCol;
    return;
  }

  // The lighting belongs to the body. A melted blob takes none of it (no reflection, inner
  // shading, rim light or caustic): its face stays flat, and the light fades out where it begins.
  float lit = 1.0;
  if (uBlobShape.y > 0.0) lit = 1.0 - smoothstep(-2.0, 8.0, bodyRect(local - vec2(uBodyX, 0.0), uCorners));
  // A blob with a glass of its own: its tint, frost and bend take over where the light leaves.
  float own = (1.0 - lit) * uBlobLine.z;
  float frostCover = mix(uFrost, uBlobMat.x, own);
  float frostBlur = mix(uFrostBlur, uBlobMat.y, own);
  float bendCurve = mix(uBendCurve, uBlobMat.z, own);
  float edgeBand = mix(uEdgeBand, uBlobMat.w, own);

  // Surface normal & bevel direction — skip 5 SDF evaluations when unused (e.g. radialBend cards/toasts/dialogs).
  float e = 1.25 * scale;
  float h = 1.0;
  vec3 normal = vec3(0.0, 0.0, 1.0);
  float depth = 0.0;
  float edge = 1.0 - smoothstep(0.0, bevel * edgeBand, -dist);
  vec2 dir = vec2(0.0, -1.0);
  bool radialMode = uTextured > 0.5 && (uRadial.x > 0.0 || uRadial.y > 0.0) && uBezel.x <= 0.0;
  bool needNormal = !pre && (uRim > 0.0 || uCaustic > 0.0 || uFresnel > 0.0 || (!radialMode && uTextured > 0.5 && uMag > 0.0));
  bool needDir = !pre && (uRim > 0.0 || uCaustic > 0.0 || uInner > 0.0 || uBezelShine > 0.0 || (uMirror.x + uMirror.y > 0.0) || uBounce.y > 0.0 || (!radialMode && uTextured > 0.5 && uBezel.x <= 0.0));
  if (needNormal) {
    h = height(local, bevel);
    vec2 grad = vec2(height(local + vec2(e, 0.0), bevel) - h, height(local + vec2(0.0, e), bevel) - h) / e;
    normal = normalize(vec3(-grad * 42.0 * scale, 1.0));
    depth = clamp(1.0 - h, 0.0, 1.0);
  }
  if (needDir) {
    dir = normalize(vec2(shape(local + vec2(e, 0.0)) - dist, shape(local + vec2(0.0, e)) - dist) + 1e-6);
  }

  vec3 glass;
  if (uTextured > 0.5 && uBezel.x > 0.0) {
    // Bezel bend (Glisse's optics, MIT). uBezel: the bevel's width, the pull at the very edge
    // (design units), the zoom, and how far apart the colours are read along the pull.
    // The way in from the rim turns smoothly round each corner: that of a shape whose corners
    // are at least as round as the bevel is wide (the field; see uFieldRadius).
    float fd = field(local);
    vec2 way = normalize(vec2(field(local + vec2(e, 0.0)) - fd, field(local + vec2(0.0, e)) - fd) + 1e-6);
    float x = clamp(-dist / uBezel.x, 0.0, 1.0);
    float pull = uBezel.y * (1.0 - sqrt((2.0 - x) * x));
    vec2 middle = uCenter + vec2(uBodyX, 0.0);
    vec2 base = middle + (local - vec2(uBodyX, 0.0)) / uBezel.z - way * pull;
    vec2 spread = way * pull * uBezel.w;
    // (Read apart by under a fifth of a device px, the colours are one reading.)
    bool split = dot(spread, spread) * uUnit * uUnit >= 0.04;
    if (frostBlur > 0.0 && dist < frostReach) {
      // Frosted: each colour gathers its own patch, where the weight of its readings lies.
      // (Deep in large glass it is read from the frost's own picture, as on every other bend.)
      float deep = frostDeep(dist);
      vec3 frost = deep > 0.0 ? frostPicture() : vec3(0.0);
      if (deep < 1.0) {
        vec3 here = split
          ? vec3(frosted(base + spread * 0.7778, frostBlur).r, frosted(base, frostBlur).g, frosted(base - spread * 0.7778, frostBlur).b)
          : frosted(base, frostBlur);
        frost = mix(here, frost, deep);
      }
      if (pre) {
        outColor = vec4(frost, 1.0);
        return;
      }
      glass = frost;
    } else if (split) {
      // Seven readings along the bend: red weighted to the far end, blue to the near, green
      // between, each as soft as the readings are apart, so the colours run into each other.
      float wide = max(log2(max(length(spread) * uUnit / 3.0, 1.0)), 0.0);
      vec3 a = backdrop(toUv(base + spread), wide);
      vec3 b = backdrop(toUv(base + spread * 0.6667), wide);
      vec3 c = backdrop(toUv(base + spread * 0.3333), wide);
      vec3 d = backdrop(toUv(base), wide);
      vec3 f = backdrop(toUv(base - spread * 0.3333), wide);
      vec3 g = backdrop(toUv(base - spread * 0.6667), wide);
      vec3 k = backdrop(toUv(base - spread), wide);
      glass = vec3(
        (a.r + b.r * 0.6667 + c.r * 0.3333) * 0.5,
        (b.g * 0.3333 + c.g * 0.6667 + d.g + f.g * 0.6667 + g.g * 0.3333) / 3.0,
        (f.b * 0.3333 + g.b * 0.6667 + k.b) * 0.5);
    } else {
      glass = backdrop(toUv(base), 0.0);
    }
    if (uSaturation != 1.0) glass = max(mix(vec3(dot(glass, vec3(0.2126, 0.7152, 0.0722))), glass, uSaturation), 0.0);
  } else if (uTextured > 0.5 && (uRadial.x > 0.0 || uRadial.y > 0.0)) {
    // Radial bend, then frost: the old SVG card's rim.
    float ratio = radialRatio(dist);
    float sharpLod = max(uBlurShift, 0.0);
    if (uFrostBlur > 0.0 && dist < frostReach) {
      float deep = frostDeep(dist);
      vec3 frost = deep > 0.0 ? frostPicture() : vec3(0.0);
      if (deep < 1.0) frost = mix(frostedRadial(local, dist, uFrostBlur * mix(1.0, uFrostEdge, pow(ratio, 1.3))), frost, deep);
      if (pre) {
        outColor = vec4(frost, 1.0);
        return;
      }
      glass = uFrostMix < 1.0 ? mix(bent(uCenter + local, radialBend(local, dist), uDisp * 0.35, sharpLod), frost, uFrostMix) : frost;
    } else {
      glass = bent(uCenter + local, radialBend(local, dist), uDisp * 0.35, sharpLod);
    }
    if (uSaturation != 1.0) glass = max(mix(vec3(dot(glass, vec3(0.2126, 0.7152, 0.0722))), glass, uSaturation), 0.0);
  } else if (uTextured > 0.5) {
    // Refraction: magnify the middle, bend inwards at the rim, split colours slightly.
    // A lens with square corners (uBand > 0) bends deeper than its corner radius. The
    // bend then follows a shape whose corners are at least that round: on the real
    // shape its direction would break along the diagonals. Mask and light keep the real shape.
    float bendEdge = edge;
    vec2 bendDir = dir;
    if (uBand > 0.0) {
      float fd = field(local);
      bendDir = normalize(vec2(field(local + vec2(e, 0.0)) - fd, field(local + vec2(0.0, e)) - fd) + 1e-6);
      bendEdge = 1.0 - smoothstep(0.0, uBand, -fd);
    }
    vec2 magnified = local / (uMag * h + 1.0);
    vec2 bend = -bendDir * refract * pow(bendEdge, bendCurve);
    float split = uDisp * 0.35 * (1.0 - own);
    float lod = max(mix(uBlurCenter, uBlurEdge, pow(bendEdge, 1.3)) + blurShift, 0.0);
    vec2 at = uCenter + magnified;
    if (frostBlur > 0.0 && dist < frostReach) {
      // Frosted (inside the glass only: outside, nothing of it shows). The frost hides the
      // colour split, so one bent point is enough; uFrostMix lets the sharp bend show through.
      float deep = frostDeep(dist);
      vec3 frost = deep > 0.0 ? frostPicture() : vec3(0.0);
      if (deep < 1.0) frost = mix(frosted(at + bend, frostBlur * mix(1.0, uFrostEdge, pow(bendEdge, 1.3))), frost, deep);
      if (pre) {
        outColor = vec4(frost, 1.0);
        return;
      }
      glass = uFrostMix < 1.0 ? mix(bent(at, bend, split, lod), frost, uFrostMix) : frost;
    } else {
      glass = bent(at, bend, split, lod);
    }
    // Vibrancy: what shows through, more (or less) saturated; a blob's own glass has its own.
    float vivid = mix(uSaturation, uBlobLook.w, own);
    if (vivid != 1.0) glass = max(mix(vec3(dot(glass, vec3(0.2126, 0.7152, 0.0722))), glass, vivid), 0.0);
  } else {
    // Tinted glass: its own colour in the middle, thinning towards the rim.
    glass = mix(uSurface, uColor, 1.0 - edge * uEdgeClear);
  }

  // (The frost's own pass ends here: where there is no frost, its picture is empty.)
  if (pre) {
    outColor = vec4(0.0);
    return;
  }

  // Top reflection.
  float top = ((1.0 - smoothstep(-0.05, 0.75, ny)) * (1.0 - nx * 0.12) * uTopRefl * 0.6 + uTopBase) * lit;
  vec3 topDim = dim(1.0 - vec3(1.0, 1.0, 0.72) * top);
  glass *= topDim;
  vec3 seenThrough = glass;

  // Frosted resting state: a still lens is the flat highlight colour.
  glass = mix(glass, mix(uColor, uBlobLook.rgb, own), frostCover * step(0.5, uTextured));
  // Melted into a neighbour (COHESION), the glass turns into that one's tint or colour across the
  // bridge. Clear glass beside tinted turns all the way by the line, for the tinted side cannot
  // draw what lies behind: that one keeps its own look, and the clear side meets it there.
  float mirrorShare = 1.0;
  if (uNearCount > 0.0) {
    vec3 sumLook = glass;
    float sumW = 1.0;
    float sumMirrors = 1.0;
    for (int i = 0; i < 4; i++) {
      if (float(i) >= uNearCount) break;
      bool clearNear = uNearLook[i].y > 0.5;
      float t = clearNear == (uTextured > 0.5) ? nearT[i] : (clearNear ? 0.0 : min(1.0, 2.0 * nearT[i]));
      float w = t / max(1.0 - t, 1e-4);
      vec3 look = clearNear ? mix(seenThrough, uNearTint[i].rgb, uNearTint[i].a) : mix(uSurface, uNearTint[i].rgb, 1.0 - edge * uEdgeClear) * topDim;
      sumLook += w * look;
      sumW += w;
      sumMirrors += w * uNearMirror[i].w;
    }
    glass = sumLook / sumW;
    // What it mirrors is shared the same way: towards tinted glass, which mirrors nothing, it fades
    // out. Each canvas mirrors its own picture of the surroundings, so the mirror fades out across
    // the bridge too, to nothing on the line: the middle of one body mirrors nothing anyway.
    mirrorShare = sumMirrors / sumW;
    for (int i = 0; i < 4; i++) {
      if (float(i) >= uNearCount) break;
      mirrorShare *= 1.0 - 4.0 * nearT[i] * (1.0 - nearT[i]);
    }
  }

  // Inner shading: just inside the rim, a wide band on the left, a deep ring.
  float up = clamp(-dir.y, 0.0, 1.0);
  float right = clamp(dir.x, 0.0, 1.0);
  float left = clamp(-dir.x, 0.0, 1.0);
  float down = clamp(dir.y, 0.0, 1.0);
  float inner = uInner * lit;
  float innerBand = smoothstep(bevel * -0.19, bevel * -0.024, dist);
  glass *= dim(1.0 - innerBand * (up + left * 0.6 + right * 0.3 + down * 0.15) * inner * 2.2);
  float deepBand = smoothstep(bevel * -0.73, bevel * -0.13, dist);
  glass *= dim(1.0 - deepBand * left * inner * 2.0);
  float hx = (dist + bevel * 0.45) / (bevel * 0.26);
  float ring = exp(-hx * hx);
  glass *= dim(1.0 - ring * (right * 0.9 + up * 0.5 + left * 0.4 + down * 0.3) * inner * 1.5);

  // Rim light + fresnel; leans a little towards the cursor when there is one.
  float fresnel = pow(clamp(1.0 - normal.z, 0.0, 1.0), 6.0);
  float rimW = max(uDevicePx * 1.1, scale) * uRimWidth;
  float rimLine = 1.0 - smoothstep(0.0, rimW * 1.6, abs(dist + rimW * 1.8));
  float fall = exp(-(ly / (30.0 * scale)) * (ly / (30.0 * scale)));
  float studio = right * right * fall * 0.9 + down * down * 0.2 + left * left * 0.55;
  float lightCos = dot(dir, lightDir);
  float facing = clamp(lightCos, 0.0, 1.0);
  float away = clamp(-lightCos, 0.0, 1.0);
  float aimed = facing * facing * 0.9 + away * away * 0.55;
  float lean = uLightMix * 0.4;
  float rimDir = mix(studio, aimed, lean);
  float front = mix(right, facing, lean);
  float back = mix(left, away, lean);
  // What this point of the glass mirrors. The bevel is a curved mirror: its very edge looks far
  // out, the way the rim faces there, and the look shortens with depth, down to nothing at the
  // band's inner end (uMirror.z). So a neighbour's picture is squeezed into the rim, deepest
  // where it is nearest and thinner as the rim turns away from it: a crescent on a round glass,
  // on a pill a band that tapers round the ends. Each point gathers a soft patch of the
  // surroundings (uSoft wide) at three places along its look, so the picture has no hard edge.
  // What the glass lies on is gathered the same way on the rim's inner side, as far in as the
  // look goes out (no further than the glass's shorter half): the mirror shows what differs from
  // that, so a picture the glass lies on is not taken for a neighbour. It counts once it differs
  // from the page's surface by more than a neighbour's colour can reach in through those soft
  // patches (uUnder: from where, and where in full): on a plain page it is the surface itself.
  float into = clamp(-dist / mirrorShape.x, 0.0, 1.0);
  bool mirrors = uMirror.x + uMirror.y > 0.0 && into < 1.0;
  vec3 seen = vec3(0.0);
  vec3 under = uSurface;
  if (mirrors || uBounce.y > 0.0) {
    float look = mirrorShape.y * (1.0 - into);
    vec2 rimAt = uCenter + local - dir * dist;
    vec2 across = vec2(-dir.y, dir.x) * mirrorShape.z * 0.7;
    float inside = min(uHalf.x, uHalf.y);
    if (mirrors) under = vec3(0.0);
    for (int i = 0; i < 3; i++) {
      float ahead = look * (0.4 + 0.3 * float(i));
      vec2 at = rimAt + dir * ahead;
      seen += (around(at, mirrorShape.z) * 0.4 + around(at + across, mirrorShape.z) * 0.3 + around(at - across, mirrorShape.z) * 0.3) * uSeen[i];
      if (mirrors) {
        vec2 below = rimAt - dir * min(ahead, inside);
        under += (around(below, mirrorShape.z) * 0.4 + around(below + across, mirrorShape.z) * 0.3 + around(below - across, mirrorShape.z) * 0.3) * uSeen[i];
      }
    }
    if (mirrors) {
      vec3 lies = abs(under - uSurface);
      under = mix(uSurface, under, smoothstep(uUnder.x, uUnder.y, max(max(lies.r, lies.g), lies.b)));
    }
  }
  // The light is white where it lands; the far side and the bottom are lit by what bounces back
  // from the surroundings, and take their colour (white from anything dark or grey).
  if (uRim > 0.0 || uFresnel > 0.0) {
    float seenMax = max(max(seen.r, seen.g), seen.b);
    vec3 bounce = mix(vec3(1.0), seen / max(seenMax, 1e-3), smoothstep(0.08, 0.5, seenMax) * uBounce.y);
    vec3 rimCol = mix(vec3(1.0), bounce, down * 0.6);
    rimCol = mix(rimCol, bounce * uBounce.x, back * 0.85);
    glass += rimCol * (rimLine * rimDir * uRim + fresnel * front * uFresnel * step(0.001, uRim)) * lit;
  }

  if (mirrors) {
    vec3 differs = (seen - under) * uSeen.w;
    float much = max(max(abs(differs.r), abs(differs.g)), abs(differs.b));
    vec3 hue = differs / max(much, 1e-4);
    much = min(much, 1.0);
    float band = pow(1.0 - into, uFall) * uMirror.y * smoothstep(0.0, rimW * 1.8, -dist);
    float mirror = min(lit * max(rimLine * uMirror.x, band), 1.0) * much * mirrorShare;
    glass *= 1.0 - max(-hue, 0.0) * mirror * uMirror.w;
    glass += max(clamp(under + hue, 0.0, 1.0) - glass, 0.0) * mirror;
  }

  // Glow: light let in at one point, fading smoothly with distance. It brightens whatever glass
  // is near, evenly from the middle to the rim, a melted blob included (the halo is above),
  // unless the light is kept to the body (uGlowBlob: how much of it the blob takes).
  // Melted, the light of a press on a neighbour runs on into this side of the bridge.
  float glassL = max(dot(glass, vec3(0.2126, 0.7152, 0.0722)), 1e-4);
  float glowHere = glowAt * mix(uGlowBlob, 1.0, lit);
  if (uNearCount > 0.0) glowHere = glowHere * ownLight + glowNear;
  glass *= pow(glassL, 1.0 / (1.0 + glowHere)) / glassL;

  // Pointer light (LIGHT): white laid over the glass, strongest where the press landed and falling
  // off evenly to nothing at its radius. (uLight: its centre, its radius, how white.)
  float white = uLight.w > 0.0 ? uLight.w * max(1.0 - length(local - uLight.xy) / max(uLight.z, 1e-3), 0.0) : 0.0;
  if (uNearCount > 0.0) white = white * ownLight + lightNear;
  if (white > 0.0) glass = mix(glass, vec3(1.0), min(white, 1.0));

  // Caustic: warm light gathering inside the bottom edge.
  glass += vec3(1.0, 0.92, 0.86) * smoothstep(0.72, 0.98, depth) * down * uCaustic * lit;

  // Bordered body (outline buttons): a flat line just inside the edge.
  glass = mix(glass, lineColor, smoothstep(-lineWidth - aa, -lineWidth + aa, dist) * lineAlpha);
  // An outline on the very edge, over that line: what is left of the line shows just inside it.
  if (uOutlineWidth > 0.0) glass = mix(glass, uOutline.rgb, smoothstep(-uOutlineWidth - aa, -uOutlineWidth + aa, dist) * uOutline.a);
  // The light on a bezel's rim (Glisse's, as iOS draws it): a line brightest at the very edge
  // and gone 1.22px in, slightly bowed. A light from the upper left lights the left side and the
  // top, its echo the right side and the bottom; it fades out over the corners between and is a
  // little wider on the two it faces.
  if (uBezelShine > 0.0) {
    float toLight = abs(dir.x + dir.y);
    float along = max(-dist, 0.0) / (1.22 * uCssPx * sqrt(max(1.0, toLight)));
    if (along < 1.0) glass = mix(glass, vec3(1.0), uBezelShine * pow(min(1.0, toLight), 1.5) * (1.0 - pow(along, 1.5)));
  }
  // ...and the line of a blob with its own glass, in its own shade.
  glass = mix(glass, vec3(uBlobLine.w), smoothstep(-uBlobLine.x - aa, -uBlobLine.x + aa, dist) * uBlobLine.y * own);
  outColor = mix(outsideCol, vec4(clamp(glass, 0.0, 1.0), 1.0), mask * cover);
}
`

const MIRROR = { line: 1, band: 0.7, depth: 0.58, fall: 1, soft: 1, gain: 1.8, dim: 0.65, under: 0.08, underFull: 0.24, reach: 0.55, reachMin: 24, reachMax: 96, near: 0.25, mid: 0.35, far: 0.4, bounce: 0.6, tint: 1 };
const DROP_NAMES = ["uDrops[0]", "uDrops[1]", "uDrops[2]", "uDrops[3]"];
const clamp = (v, lo = 0, hi = 1) => Math.max(lo, Math.min(hi, v));

let state = null;
let failed = false;

function initGL() {
  if (state || failed) return state;
  if (typeof document === "undefined") { failed = true; return null; }
  try {
    const glCanvas = document.createElement("canvas");
    const gl = glCanvas.getContext("webgl2", { alpha: true, premultipliedAlpha: true, antialias: false, preserveDrawingBuffer: true });
    if (!gl) { failed = true; return null; }
    const compile = (type, source) => {
      const s = gl.createShader(type);
      gl.shaderSource(s, source);
      gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) {
        console.error("Liquid Glass shader error:", gl.getShaderInfoLog(s));
        return null;
      }
      return s;
    };
    const vs = compile(gl.VERTEX_SHADER, VERTEX);
    const fs = compile(gl.FRAGMENT_SHADER, FRAGMENT);
    if (!vs || !fs) { failed = true; return null; }
    const prog = gl.createProgram();
    gl.attachShader(prog, vs);
    gl.attachShader(prog, fs);
    gl.linkProgram(prog);
    if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) {
      console.error("Liquid Glass link error:", gl.getProgramInfoLog(prog));
      failed = true;
      return null;
    }
    gl.useProgram(prog);

    const vao = gl.createVertexArray();
    gl.bindVertexArray(vao);
    const buf = gl.createBuffer();
    gl.bindBuffer(gl.ARRAY_BUFFER, buf);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 1, -1, -1, 1, 1, 1]), gl.STATIC_DRAW);
    const aLoc = gl.getAttribLocation(prog, "a");
    gl.enableVertexAttribArray(aLoc);
    gl.vertexAttribPointer(aLoc, 2, gl.FLOAT, false, 0, 0);

    const makeTex = (unit, mipmap) => {
      const tex = gl.createTexture();
      gl.activeTexture(gl.TEXTURE0 + unit);
      gl.bindTexture(gl.TEXTURE_2D, tex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, mipmap ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([0, 0, 0, 0]));
      if (mipmap) gl.generateMipmap(gl.TEXTURE_2D);
      return tex;
    };
    const backTex = makeTex(0, true);
    const frontTex = makeTex(1, false);
    const aroundTex = makeTex(2, true);
    const frostTex = makeTex(3, false);
    const frostPic = { tex: null, fbo: null, w: 0, h: 0, broken: false };
    const ensureFrostPic = (w, h) => {
      if (frostPic.broken) return false;
      if (frostPic.tex && frostPic.w >= w && frostPic.h >= h) return true;
      const tw = Math.max(frostPic.w, w), th = Math.max(frostPic.h, h);
      if (frostPic.tex) gl.deleteTexture(frostPic.tex);
      frostPic.tex = gl.createTexture();
      gl.activeTexture(gl.TEXTURE3);
      gl.bindTexture(gl.TEXTURE_2D, frostPic.tex);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texStorage2D(gl.TEXTURE_2D, 1, gl.RGBA8, tw, th);
      if (!frostPic.fbo) frostPic.fbo = gl.createFramebuffer();
      gl.bindFramebuffer(gl.FRAMEBUFFER, frostPic.fbo);
      gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, frostPic.tex, 0);
      const ok = gl.checkFramebufferStatus(gl.FRAMEBUFFER) === gl.FRAMEBUFFER_COMPLETE;
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      if (!ok) { frostPic.broken = true; return false; }
      frostPic.w = tw; frostPic.h = th;
      return true;
    };
    gl.uniform1i(gl.getUniformLocation(prog, "uBack"), 0);
    gl.uniform1i(gl.getUniformLocation(prog, "uFront"), 1);
    gl.uniform1i(gl.getUniformLocation(prog, "uAround"), 2);
    gl.uniform1i(gl.getUniformLocation(prog, "uFrostPic"), 3);

    const locs = new Map();
    const uCache = new Map();
    const loc = (name) => {
      let l = locs.get(name);
      if (l === undefined) { l = gl.getUniformLocation(prog, name); locs.set(name, l); }
      return l;
    };
    const set = (name, a, b, c, d) => {
      const l = loc(name);
      if (l === null) return;
      let prev = uCache.get(name);
      if (b === undefined) {
        if (prev === a) return;
        uCache.set(name, a);
        gl.uniform1f(l, a);
      } else if (c === undefined) {
        if (prev && prev[0] === a && prev[1] === b) return;
        if (!prev || typeof prev === "number") uCache.set(name, [a, b, 0, 0]);
        else { prev[0] = a; prev[1] = b; }
        gl.uniform2f(l, a, b);
      } else if (d === undefined) {
        if (prev && prev[0] === a && prev[1] === b && prev[2] === c) return;
        if (!prev || typeof prev === "number") uCache.set(name, [a, b, c, 0]);
        else { prev[0] = a; prev[1] = b; prev[2] = c; }
        gl.uniform3f(l, a, b, c);
      } else {
        if (prev && prev[0] === a && prev[1] === b && prev[2] === c && prev[3] === d) return;
        if (!prev || typeof prev === "number") uCache.set(name, [a, b, c, d]);
        else { prev[0] = a; prev[1] = b; prev[2] = c; prev[3] = d; }
        gl.uniform4f(l, a, b, c, d);
      }
    };

    const aroundCanvas = document.createElement("canvas");
    const aroundCtx = aroundCanvas.getContext("2d", { alpha: false });
    // 4-slot LRU backdrop pool: avoids GPU texture reallocation (`texImage2D`) and
    // 2D canvas resizing when multiple lenses of different sizes draw every frame.
    const backPool = [];
    function acquireBackdrop(w, h) {
      let i = backPool.findIndex((s) => s.w === w && s.h === h);
      let slot = i >= 0 ? backPool.splice(i, 1)[0] : backPool.length >= 4 ? backPool.shift() : null;
      if (!slot) {
        const canvas = document.createElement("canvas");
        slot = { canvas, ctx: canvas.getContext("2d", { alpha: false }), tex: makeTex(0, true), w: 0, h: 0 };
      }
      if (slot.w !== w || slot.h !== h) {
        slot.w = w;
        slot.h = h;
        slot.canvas.width = w;
        slot.canvas.height = h;
        gl.activeTexture(gl.TEXTURE0);
        gl.bindTexture(gl.TEXTURE_2D, slot.tex);
        gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      }
      backPool.push(slot);
      return slot;
    }
    state = { acquireBackdrop, glCanvas, gl, prog, vao, backTex, frontTex, aroundTex, frostTex, frostPic, ensureFrostPic, set, aroundCanvas, aroundCtx };
    return state;
  } catch (err) {
    console.error("Liquid Glass WebGL2 init failed:", err);
    failed = true;
    return null;
  }
}

const COHESION = { on: true, reach: 1.2, reachMin: 2, reachMax: 6, light: 0.07, lightFade: 1.0 };
const NEAR_NAMES = Array.from({ length: 4 }, (_, i) => [
  `uNear[${i}]`, `uNearShape[${i}]`, `uNearTint[${i}]`, `uNearLine[${i}]`, `uNearLook[${i}]`,
  `uNearShade[${i}]`, `uNearMirror[${i}]`, `uNearGlow[${i}]`, `uNearLight[${i}]`,
]);
const NEAR_PAIR = Array.from({ length: 4 }, (_, i) => `uNearPair[${i}]`);
const smoothstep = (a, b, x) => { const t = clamp((x - a) / (b - a)); return t * t * (3 - 2 * t); };
const isCohesiveLens = (l) => l && l.bounds[2] > 2 && l.bounds[3] > 2 && l.bounds[3] <= 84 && l.bendCurve < 8.0 && l.blob[5] <= 0.01;
const mirrorOfLens = (l) => (l.textured && l.strength > 1e-3 && !l.radialBend ? clamp((1 - l.frost) / 0.4) * l.strength : 0);
const aimAngleOf = (l) => Math.atan2(l.lightDir[1], l.lightDir[0]);

export function drawGlassLensGL(ctx, lens, frameLenses = null, lensIdx = -1) {
  const [bx, by, bw, bh] = lens.bounds;
  if (bw <= 0.5 || bh <= 0.5) return true;
  const eng = initGL();
  if (!eng) return false;

  const { acquireBackdrop, glCanvas, gl, prog, vao, aroundTex, frostTex, frostPic, ensureFrostPic, set, aroundCanvas, aroundCtx } = eng;
  const m = ctx.getTransform ? ctx.getTransform() : { a: 1, d: 1, e: 0, f: 0 };
  const dpr = Math.max(0.5, Math.min(3, Math.hypot(m.a, m.b || 0) || 1));

  // Compute full padded logical bounding box including bodyX shift, droplets, blob, and drop shadow.
  let minX = Math.min(bx, bx + (lens.bodyX || 0));
  let minY = by;
  let maxX = Math.max(bx + bw, bx + bw + (lens.bodyX || 0));
  let maxY = by + bh;
  const bcx = bx + bw * 0.5, bcy = by + bh * 0.5;
  if (lens.droplet[1] > 0) {
    minX = Math.min(minX, bcx + lens.droplet[0] - lens.droplet[1]);
    maxX = Math.max(maxX, bcx + lens.droplet[0] + lens.droplet[1]);
    minY = Math.min(minY, bcy - lens.droplet[1]);
    maxY = Math.max(maxY, bcy + lens.droplet[1]);
  }
  for (const d of lens.droplets) {
    minX = Math.min(minX, bcx + d[0] - d[2]);
    maxX = Math.max(maxX, bcx + d[0] + d[2]);
    minY = Math.min(minY, bcy + d[1] - d[2]);
    maxY = Math.max(maxY, bcy + d[1] + d[2]);
  }
  if (lens.blob[5] > 0) {
    minX = Math.min(minX, bcx + lens.blob[0] - lens.blob[2]);
    maxX = Math.max(maxX, bcx + lens.blob[0] + lens.blob[2]);
    minY = Math.min(minY, bcy + lens.blob[1] - lens.blob[3]);
    maxY = Math.max(maxY, bcy + lens.blob[1] + lens.blob[3]);
  }
  const hasOuterEffect =
    (lens.shadow * lens.strength) > 0.005 ||
    lens.blob[5] > 0 ||
    lens.droplet[1] > 0 ||
    lens.droplets.length > 0 ||
    (lens.glowHalo && lens.glowHalo[0] > 0.5) ||
    (COHESION.on && frameLenses && frameLenses.length > 1 && isCohesiveLens(lens));
  const pad = (lens.blob[5] > 0 || (lens.glowHalo && lens.glowHalo[0] > 0.5)) ? 44 : hasOuterEffect ? 32 : 4;
  const lx = Math.floor(minX - pad);
  const ly = Math.floor(minY - pad);
  const lw = Math.ceil(maxX + pad) - lx;
  const lh = Math.ceil(maxY + pad) - ly;
  const devW = Math.max(2, Math.round(lw * dpr));
  const devH = Math.max(2, Math.round(lh * dpr));

  // All lenses share one drawing buffer. Grow capacity in chunks so stepping
  // between pill sizes (or spring frames) does not recreate the buffer.
  if (glCanvas.width < devW) glCanvas.width = Math.ceil(devW / 64) * 64;
  if (glCanvas.height < devH) glCanvas.height = Math.ceil(devH / 64) * 64;

  // Capture live backdrop pixels from ctx.canvas when textured (clear/frosted).
  // For softly frosted surfaces (frostBlur >= 4px), use BACK_SKIP = 1 (half-res backdrop:
  // 4x fewer pixels copied, uploaded, and mipmapped; shader shifts mip LOD by -uBackSkip).
  const backSkip = (lens.textured && lens.frostBlur >= 4.0 && devW >= 128 && devH >= 128) ? 1 : 0;
  if (lens.textured && ctx.canvas) {
    const capW = Math.max(2, devW >> backSkip);
    const capH = Math.max(2, devH >> backSkip);
    const slot = acquireBackdrop(capW, capH);
    const backCanvas = slot.canvas;
    const backCtx = slot.ctx;
    const [sr, sg, sb] = lens.surface;
    backCtx.fillStyle = `rgb(${Math.round(sr * 255)},${Math.round(sg * 255)},${Math.round(sb * 255)})`;
    backCtx.fillRect(0, 0, capW, capH);
    const sx = Math.round(m.a * lx + m.e);
    const sy = Math.round(m.d * ly + m.f);
    const srcW = ctx.canvas.width, srcH = ctx.canvas.height;
    const cx0 = Math.max(0, sx), cy0 = Math.max(0, sy);
    const cx1 = Math.min(srcW, sx + devW), cy1 = Math.min(srcH, sy + devH);
    if (cx1 > cx0 && cy1 > cy0) {
      const inv = 1 / (1 << backSkip);
      backCtx.drawImage(
        ctx.canvas,
        cx0, cy0, cx1 - cx0, cy1 - cy0,
        (cx0 - sx) * inv, (cy0 - sy) * inv, (cx1 - cx0) * inv, (cy1 - cy0) * inv,
      );
    }
    gl.activeTexture(gl.TEXTURE0);
    gl.bindTexture(gl.TEXTURE_2D, slot.tex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, backCanvas);
    gl.generateMipmap(gl.TEXTURE_2D);
  }

  gl.useProgram(prog);
  gl.bindVertexArray(vao);
  gl.viewport(0, 0, devW, devH);
  gl.enable(gl.SCISSOR_TEST);
  // Clear a 2px gutter beyond (devW, devH) so Canvas2D bilinear filtering in drawImage
  // never bleeds stale pixels left by a previously drawn wider/taller lens!
  gl.scissor(0, 0, Math.min(glCanvas.width, devW + 2), Math.min(glCanvas.height, devH + 2));
  gl.clearColor(0, 0, 0, 0);
  gl.clear(gl.COLOR_BUFFER_BIT);
  gl.scissor(0, 0, devW, devH);

  const unit = Math.max(Math.min(bw, bh) / 120.0, 0.05);
  const hx = bw * 0.5, hy = bh * 0.5;
  const cx = bcx - lx, cy = bcy - ly;

  set("uFrostPass", 0, 1, 0, 0);

  // COHESION (`uNear[0..4]`): exact upstream `cohere` & `nearValues` from engine.ts.
  // Any two nearby buttons melt into a smooth liquid bridge as they swell or pull within reach!
  const nearList = [];
  if (COHESION.on && frameLenses && frameLenses.length > 1 && isCohesiveLens(lens)) {
    const ax = bcx + (lens.bodyX || 0);
    const ay = bcy;
    const ahx = hx, ahy = hy;
    const myMirror = mirrorOfLens(lens);
    for (let j = 0; j < frameLenses.length; j++) {
      if (j === lensIdx) continue;
      const b = frameLenses[j];
      if (!isCohesiveLens(b)) continue;
      const [bbx, bby, bbw, bbh] = b.bounds;
      const bsx = bbx + bbw * 0.5, bsy = bby + bbh * 0.5;
      const bxC = bsx + (b.bodyX || 0), byC = bsy;
      const bhx = bbw * 0.5, bhy = bbh * 0.5;
      // Skip containment (a button inside another glass panel never melts into its parent).
      if ((bxC - bhx >= ax - ahx && bxC + bhx <= ax + ahx && byC - bhy >= ay - ahy && byC + bhy <= ay + ahy) ||
          (ax - ahx >= bxC - bhx && ax + ahx <= bxC + bhx && ay - ahy >= byC - bhy && ay + ahy <= byC + bhy)) continue;
      const soft = Math.min(Math.max(COHESION.reach * Math.min(bh, bbh), COHESION.reachMin), COHESION.reachMax);
      const gap = Math.max(Math.abs(bxC - ax) - ahx - bhx, Math.abs(byC - ay) - ahy - bhy);
      const k = soft * (1 - smoothstep(0.5, 1, gap / soft));
      if (k > 0.05) {
        const join = (1 - smoothstep(soft / 4, soft / 2, gap)) * COHESION.light;
        nearList.push({ b, j, bsx, bsy, bxC, byC, bhx, bhy, bbw, bbh, gap, k, join, myMirror });
      }
    }
    nearList.sort((p, q) => p.gap - q.gap);
  }
  const nearCount = Math.min(4, nearList.length);
  set("uNearCount", nearCount);
  set("uNearFade", COHESION.lightFade);
  for (let i = 0; i < nearCount; i++) {
    const { b, j, bsx, bsy, bxC, byC, bhx, bhy, bbh, k, join, myMirror } = nearList[i];
    const bUnit = Math.max(Math.min(b.bounds[2], bbh) / 120.0, 0.05);
    const to = 1 / unit;
    const bR = Math.max(0, Math.min(b.corners[0], bhx - 0.5, bhy - 0.5));
    const bBand = b.textured ? (b.band || 0) * bUnit : 0;
    const bFR = Math.min(Math.max(bR, bBand), Math.max(0, Math.min(bhx, bhy) - 0.5));
    const bLineW = b.borderAlpha > 0 ? Math.max(0, b.borderWidth) : 0;
    const bReach = clamp(bbh * MIRROR.reach, MIRROR.reachMin, MIRROR.reachMax);
    const bDeep = MIRROR.depth * Math.max(1, Math.min(bhx, bhy, bReach));
    const bSoft = MIRROR.soft * bReach;
    const bMirror = mirrorOfLens(b);
    const names = NEAR_NAMES[i];
    set(names[0], (bxC - bcx) * to, (byC - bcy) * to, bhx * to, bhy * to);
    set(names[1], bR * to, bFR * to, Math.max(k * to, 1e-3), Math.max(b.bevel, 2) * bUnit * to);
    set(names[2], b.color[0], b.color[1], b.color[2], b.textured ? clamp(b.frost) : 0);
    set(names[3], b.border[0], b.border[1], b.border[2], bLineW > 0 ? clamp(b.borderAlpha) : 0);
    set(names[4], (b.textured ? b.refract : 0) * bUnit * to, b.textured ? 1 : 0, bLineW * to, aimAngleOf(b));
    set(names[5], b.shadow * b.strength, b.shadowSoftness * bUnit * to, b.shadowOffset * bUnit * to, bUnit * to);
    set(names[6], bDeep * to, (bMirror > 0 ? bReach : 0) * to, bSoft * to, myMirror > 0 ? bMirror / myMirror : 0);
    set(names[7], (bsx + b.glow[0] - bcx) * to, (bsy + b.glow[1] - bcy) * to, Math.max(b.glow[2], 1) * to, Math.max(0, b.glow[3]));
    set(names[8], (bsx + b.pointerLight[0] - bcx) * to, (bsy + b.pointerLight[1] - bcy) * to, Math.max(b.pointerLight[2], 1) * to, Math.max(0, b.pointerLight[3]));
    set(NEAR_PAIR[i], j > lensIdx ? 1 : 0, join);
  }

  // MIRROR (`uAround` / `uMirror`): clear glass mirrors surrounding page content (text, grid,
  // and colorful neighbor buttons) on its facing rims — matching `drawAround` in `engine.ts`!
  const myMirror = mirrorOfLens(lens);
  const reachedPx = myMirror > 0 ? clamp(bh * MIRROR.reach, MIRROR.reachMin, MIRROR.reachMax) : 0;
  let hasAround = false;
  if (myMirror > 0 && ctx.canvas) {
    const aPad = reachedPx + 8;
    const ax0 = bx - aPad, ay0 = by - aPad;
    const aw = bw + 2 * aPad, ah = bh + 2 * aPad;
    const aScale = 0.5;
    const aW = Math.max(4, Math.round(aw * aScale));
    const aH = Math.max(4, Math.round(ah * aScale));
    if (aroundCanvas.width !== aW || aroundCanvas.height !== aH) {
      aroundCanvas.width = aW;
      aroundCanvas.height = aH;
    }
    const [sr, sg, sb] = lens.surface;
    const surfCss = `rgb(${Math.round(sr * 255)},${Math.round(sg * 255)},${Math.round(sb * 255)})`;
    aroundCtx.fillStyle = surfCss;
    aroundCtx.fillRect(0, 0, aW, aH);
    // Copy actual surrounding page pixels (grid lines, labels like "Delivery", etc.) from ctx.canvas.
    const sx = Math.round(m.a * ax0 + m.e);
    const sy = Math.round(m.d * ay0 + m.f);
    const sW = Math.round(aw * dpr), sH = Math.round(ah * dpr);
    const srcW = ctx.canvas.width, srcH = ctx.canvas.height;
    const cx0 = Math.max(0, sx), cy0 = Math.max(0, sy);
    const cx1 = Math.min(srcW, sx + sW), cy1 = Math.min(srcH, sy + sH);
    if (cx1 > cx0 && cy1 > cy0) {
      aroundCtx.drawImage(
        ctx.canvas,
        cx0, cy0, cx1 - cx0, cy1 - cy0,
        ((cx0 - sx) / dpr) * aScale, ((cy0 - sy) / dpr) * aScale,
        ((cx1 - cx0) / dpr) * aScale, ((cy1 - cy0) / dpr) * aScale,
      );
      hasAround = true;
    }
    // Mask out this lens's own interior so it mirrors only what surrounds it, not itself.
    const selfR = Math.min(lens.corners[0] * aScale, bw * aScale * 0.5, bh * aScale * 0.5);
    aroundCtx.fillStyle = surfCss;
    aroundCtx.beginPath();
    aroundCtx.roundRect((bx + (lens.bodyX || 0) - ax0) * aScale, (by - ay0) * aScale, bw * aScale, bh * aScale, selfR);
    aroundCtx.fill();
    // Also paint colorful/frosted neighboring lenses drawn LATER in this frame (earlier ones are
    // already captured in ctx.canvas above with their exact shaded pixels!).
    if (frameLenses && frameLenses.length > 1) {
      for (let j = lensIdx + 1; j < frameLenses.length; j++) {
        const b = frameLenses[j];
        const [bbx, bby, bbw, bbh] = b.bounds;
        if (bbx + bbw < ax0 || bbx > ax0 + aw || bby + bbh < ay0 || bby > ay0 + ah) continue;
        if (b.textured && b.frost < 0.25) continue;
        hasAround = true;
        const rx = (bbx + (b.bodyX || 0) - ax0) * aScale;
        const ry = (bby - ay0) * aScale;
        const rw = bbw * aScale, rh = bbh * aScale;
        const rr = Math.min(b.corners[0] * aScale, rw * 0.5, rh * 0.5);
        aroundCtx.fillStyle = `rgb(${Math.round(b.color[0] * 255)},${Math.round(b.color[1] * 255)},${Math.round(b.color[2] * 255)})`;
        aroundCtx.beginPath();
        aroundCtx.roundRect(rx, ry, rw, rh, rr);
        aroundCtx.fill();
      }
    }
    if (hasAround) {
      gl.activeTexture(gl.TEXTURE2);
      gl.bindTexture(gl.TEXTURE_2D, aroundTex);
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, aroundCanvas);
      gl.generateMipmap(gl.TEXTURE_2D);
      set("uAroundBox", (ax0 - lx) / unit, (ay0 - ly) / unit, aw / unit, ah / unit);
      set("uAroundScale", aScale * unit);
      set("uReach", reachedPx / unit);
    }
  }
  if (!hasAround) {
    set("uAroundBox", 0, 0, 1, 1);
    set("uAroundScale", 1);
    set("uReach", 0);
  }

  set("uTextured", lens.textured ? 1 : 0);
  set("uRefract", lens.refract);
  set("uMag", lens.magnify);
  set("uDisp", lens.dispersion);
  set("uBlurCenter", lens.blurCenter);
  set("uBlurEdge", lens.blurEdge);
  set("uBlurShift", Math.log2(Math.max((unit * dpr) / 2.27, 1e-3)));
  set("uFrost", lens.frost);
  set("uBackSkip", backSkip);
  set("uFrostBlur", Math.max(0, lens.frostBlur) / unit);
  set("uFrostMix", clamp(lens.frostMix));
  const radial = (lens.radialBend && lens.textured) ? 0.065 : 0;
  set("uRadial", (radial * (window.innerWidth || 1280)) / unit, (radial * (window.innerHeight || 720)) / unit);
  set("uBezel", 0, 0, 1, 0);
  set("uBezelShine", 0);
  set("uCssPx", 1 / unit);
  set("uSize", devW, devH);
  set("uUnit", unit * dpr);
  set("uDevicePx", 1 / (unit * dpr));
  set("uCenter", cx / unit, cy / unit);
  set("uHalf", Math.max(hx / unit, 0.5), Math.max(hy / unit, 0.5));

  const maxR = Math.max(0, Math.min(hx, hy) - 0.5);
  const corners = lens.corners.map(c => Math.max(0, Math.min(c, maxR) / unit));
  const radius = corners[0];
  set("uRadius", radius);
  const band = lens.textured ? lens.band : 0;
  set("uBand", band);
  const fieldR = (c) => Math.min(Math.max(c, band), Math.max(0, (Math.min(hx, hy) - 0.5) / unit));
  set("uFieldRadius", fieldR(radius));
  set("uCorners", corners[0], corners[1], corners[2], corners[3]);
  set("uFieldCorners", fieldR(corners[0]), fieldR(corners[1]), fieldR(corners[2]), fieldR(corners[3]));
  set("uBodyX", lens.bodyX / unit);
  set("uDrop", lens.droplet[0] / unit, lens.droplet[1] / unit, lens.droplet[2] / unit);
  const dropCount = Math.min(4, lens.droplets.length);
  set("uDropCount", dropCount);
  for (let i = 0; i < dropCount; i++) {
    const d = lens.droplets[i];
    set(DROP_NAMES[i], d[0] / unit, d[1] / unit, d[2] / unit, d[3] / unit);
  }
  set("uBlob", lens.blob[0] / unit, lens.blob[1] / unit, lens.blob[2] / unit, lens.blob[3] / unit);
  set("uBlobShape", lens.blob[4] / unit, lens.blob[5] / unit);
  set("uBlobNeck", lens.blobNeck[0] / unit, lens.blobNeck[1] / unit);
  const bm = lens.blobMaterial;
  set("uBlobFade", bm ? bm.fadeAmount : 0, bm ? bm.fadeReach : 0.5);
  set("uBlobMat", bm ? clamp(bm.frost) : 0, bm ? Math.max(0, bm.blur) / unit : 0, bm ? Math.max(0.05, bm.bendCurve) : 1.6, 0.35 * (bm ? Math.max(0.05, bm.bendDepth) : 1));
  set("uBlobLine", bm ? Math.max(0, bm.borderWidth) / unit : 0, bm ? clamp(bm.borderAlpha) : 0, bm ? 1 : 0, bm ? clamp(bm.borderShade) : 1);
  set("uBlobLook", bm ? bm.color[0] : lens.color[0], bm ? bm.color[1] : lens.color[1], bm ? bm.color[2] : lens.color[2], Math.max(0, bm ? bm.saturation : lens.saturation));

  set("uBevel", Math.max(lens.bevel, 2));
  set("uRim", 0.55 * lens.strength * lens.rim);
  set("uCaustic", 0.08 * lens.strength * lens.caustic);
  set("uInner", 0.1 * lens.strength * lens.inner);
  set("uTopRefl", 0.3 * lens.strength * lens.reflection);
  set("uTopBase", 0.02 * lens.strength * lens.reflection);
  set("uRimWidth", 1.0);
  set("uFresnel", 0.02 * lens.fresnel);
  const mirrorDeep = (MIRROR.depth * Math.max(1, Math.min(hx, hy, reachedPx || Infinity))) / unit;
  const mirrorAmt = hasAround ? myMirror : 0;
  set("uMirror", clamp(MIRROR.line) * mirrorAmt, MIRROR.band * mirrorAmt, mirrorDeep, clamp(MIRROR.dim));
  set("uSoft", hasAround ? (MIRROR.soft * reachedPx) / unit : 0);
  set("uSeen", 0.25, 0.35, 0.40, MIRROR.gain);
  set("uBounce", MIRROR.bounce, hasAround ? 1.0 : 0.0);
  set("uFall", MIRROR.fall);
  set("uUnder", MIRROR.under, MIRROR.underFull);
  set("uBendCurve", Math.max(0.05, lens.bendCurve));
  set("uEdgeBand", 0.35 * Math.max(0.05, lens.bendDepth));
  set("uSaturation", Math.max(0, lens.saturation));
  set("uFrostEdge", Math.max(0.05, lens.frostEdge ?? 1.0));
  set("uShadow", lens.shadow * lens.strength);
  set("uShadowSoft", lens.shadowSoftness);
  set("uShadowOffset", lens.shadowOffset);
  set("uShadowFlush", lens.shadowFlush ? 1 : 0);
  set("uSurface", lens.surface[0], lens.surface[1], lens.surface[2]);
  set("uColor", lens.color[0], lens.color[1], lens.color[2]);
  set("uEdgeClear", lens.edgeClear);
  set("uBorder", lens.border[0], lens.border[1], lens.border[2]);
  set("uBorderWidth", lens.borderAlpha > 0 ? Math.max(0, lens.borderWidth) / unit : 0);
  set("uOutline", 0, 0, 0, 0);
  set("uOutlineWidth", 0);
  set("uBorderAlpha", clamp(lens.borderAlpha));
  set("uLightDir", lens.lightDir[0], lens.lightDir[1]);
  set("uLightMix", clamp(lens.lightMix));
  set("uGlow", lens.glow[0] / unit, lens.glow[1] / unit, lens.glow[2] / unit, Math.max(0, lens.glow[3]));
  set("uGlowHalo", lens.glowHalo ? lens.glowHalo[0] : 0, lens.glowHalo ? clamp(lens.glowHalo[1]) : 0);
  set("uGlowBlob", clamp(lens.glowBlob ?? 1.0));
  set("uLight", lens.pointerLight[0] / unit, lens.pointerLight[1] / unit, lens.pointerLight[2] / unit, Math.max(0, lens.pointerLight[3]));

  // FROST_PASS (engine.ts): precompute the Gaussian frost interior at 1/2..1/4 resolution
  // on softly frosted panels (leaves the rim band computed at full resolution for identical sharpness).
  const frostSigma = lens.textured && !bm ? Math.max(0, lens.frostBlur) * Math.min(1, Math.max(0.05, lens.frostEdge ?? 1.0)) * dpr : 0;
  const frostTexel = frostSigma >= 2.2 && bw * bh * dpr * dpr >= 10000 ? Math.min(4, Math.max(2, Math.floor(frostSigma / 2.2))) : 0;
  const fw = frostTexel >= 2 ? Math.ceil(devW / frostTexel) + 1 : 0;
  const fh = frostTexel >= 2 ? Math.ceil(devH / frostTexel) + 1 : 0;
  if (frostTexel >= 2 && ensureFrostPic(fw, fh)) {
    const sx = 1 / (frostTexel * frostPic.w);
    const sy = 1 / (frostTexel * frostPic.h);
    gl.disable(gl.SCISSOR_TEST);
    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, frostTex);
    gl.bindFramebuffer(gl.FRAMEBUFFER, frostPic.fbo);
    gl.viewport(0, 0, fw, fh);
    set("uFrostPass", 1, frostTexel, sx, sy);
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, devW, devH);
    gl.enable(gl.SCISSOR_TEST);
    gl.scissor(0, 0, devW, devH);
    gl.activeTexture(gl.TEXTURE3);
    gl.bindTexture(gl.TEXTURE_2D, frostPic.tex);
    set("uFrostPass", 2, frostTexel, sx, sy);
  } else {
    set("uFrostPass", 0, 1, 0, 0);
  }

  gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  ctx.drawImage(glCanvas, 0, glCanvas.height - devH, devW, devH, lx, ly, lw, lh);
  return true;
}
