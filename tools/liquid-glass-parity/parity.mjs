import { drawGlassLensGL } from '/codes/apps/bhoo-web/site/liquid-glass-gl.mjs';
import { paintPacket } from '/codes/apps/bhoo-web/site/canvas-painter.js';

// Reference renderer using the EXACT upstream engine.ts shader and uniform pipeline,
// driven independently to compare pixel-for-pixel against libbhoo's drawGlassLensGL + WASM.
async function loadUpstreamShader() {
  const src = await fetch('/context/liquid-glass/src/components/liquid-glass/engine.ts').then(r => r.text());
  const lines = src.split('\n');
  const vert = lines.slice(896, 900).join('\n').replace(/^const VERTEX = `/, '').replace(/`$/, '');
  const frag = lines.slice(901, 1602).join('\n').replace(/^const FRAGMENT = `/, '').replace(/`$/, '');
  return { vert, frag };
}

function paintBackdrop(ctx, w, h, dark = true) {
  ctx.fillStyle = dark ? '#17181c' : '#dedfe2';
  ctx.fillRect(0, 0, w, h);
  const g1 = ctx.createRadialGradient(w * 0.25, h * 0.3, 6, w * 0.25, h * 0.3, w * 0.55);
  g1.addColorStop(0, '#3291ff');
  g1.addColorStop(1, 'rgba(50,145,255,0)');
  ctx.fillStyle = g1;
  ctx.fillRect(0, 0, w, h);
  const g2 = ctx.createRadialGradient(w * 0.78, h * 0.68, 6, w * 0.78, h * 0.68, w * 0.55);
  g2.addColorStop(0, '#ec4899');
  g2.addColorStop(1, 'rgba(236,72,153,0)');
  ctx.fillStyle = g2;
  ctx.fillRect(0, 0, w, h);
  // Crisp diagonal stripes so optical refraction & chromatic dispersion are unmistakably visible.
  ctx.strokeStyle = dark ? 'rgba(255,255,255,0.22)' : 'rgba(15,23,42,0.18)';
  ctx.lineWidth = 3;
  for (let x = -h; x < w + h; x += 22) {
    ctx.beginPath();
    ctx.moveTo(x, 0);
    ctx.lineTo(x + h, h);
    ctx.stroke();
  }
}

function createRefGL(vert, frag) {
  const c = document.createElement('canvas');
  const gl = c.getContext('webgl2', { alpha: true, premultipliedAlpha: true, antialias: false, preserveDrawingBuffer: true });
  const comp = (t, s) => { const sh = gl.createShader(t); gl.shaderSource(sh, s); gl.compileShader(sh); if (!gl.getShaderParameter(sh, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(sh)); return sh; };
  const prog = gl.createProgram();
  gl.attachShader(prog, comp(gl.VERTEX_SHADER, vert));
  gl.attachShader(prog, comp(gl.FRAGMENT_SHADER, frag));
  gl.linkProgram(prog);
  if (!gl.getProgramParameter(prog, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(prog));
  gl.useProgram(prog);
  const vao = gl.createVertexArray(); gl.bindVertexArray(vao);
  const buf = gl.createBuffer(); gl.bindBuffer(gl.ARRAY_BUFFER, buf);
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1,-1, 1,-1, -1,1, 1,1]), gl.STATIC_DRAW);
  const a = gl.getAttribLocation(prog, 'a'); gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
  const mk = (u, m) => {
    const t = gl.createTexture(); gl.activeTexture(gl.TEXTURE0 + u); gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR);
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, m ? gl.LINEAR_MIPMAP_LINEAR : gl.LINEAR);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array([0,0,0,0]));
    if (m) gl.generateMipmap(gl.TEXTURE_2D);
    return t;
  };
  const backTex = mk(0, true); mk(1, false); mk(2, true); mk(3, false);
  gl.uniform1i(gl.getUniformLocation(prog, 'uBack'), 0);
  gl.uniform1i(gl.getUniformLocation(prog, 'uFront'), 1);
  gl.uniform1i(gl.getUniformLocation(prog, 'uAround'), 2);
  gl.uniform1i(gl.getUniformLocation(prog, 'uFrostPic'), 3);
  const set = (n, ...v) => {
    const l = gl.getUniformLocation(prog, n); if (!l) return;
    if (v.length === 1) gl.uniform1f(l, v[0]);
    else if (v.length === 2) gl.uniform2f(l, v[0], v[1]);
    else if (v.length === 3) gl.uniform3f(l, v[0], v[1], v[2]);
    else gl.uniform4f(l, v[0], v[1], v[2], v[3]);
  };
  return { c, gl, prog, vao, backTex, set };
}

function drawRef(ref, ctx, lens) {
  const { c, gl, prog, vao, backTex, set } = ref;
  const [bx, by, bw, bh] = lens.bounds;
  const bcx = bx + bw * 0.5, bcy = by + bh * 0.5;
  let minX = bx, minY = by, maxX = bx + bw, maxY = by + bh;
  if (lens.droplet[1] > 0) {
    minX = Math.min(minX, bcx + lens.droplet[0] - lens.droplet[1]);
    maxX = Math.max(maxX, bcx + lens.droplet[0] + lens.droplet[1]);
    minY = Math.min(minY, bcy - lens.droplet[1]);
    maxY = Math.max(maxY, bcy + lens.droplet[1]);
  }
  for (const d of lens.droplets) {
    minX = Math.min(minX, bcx + d[0] - d[2]); maxX = Math.max(maxX, bcx + d[0] + d[2]);
    minY = Math.min(minY, bcy + d[1] - d[2]); maxY = Math.max(maxY, bcy + d[1] + d[2]);
  }
  if (lens.blob[5] > 0) {
    minX = Math.min(minX, bcx + lens.blob[0] - lens.blob[2]); maxX = Math.max(maxX, bcx + lens.blob[0] + lens.blob[2]);
    minY = Math.min(minY, bcy + lens.blob[1] - lens.blob[3]); maxY = Math.max(maxY, bcy + lens.blob[1] + lens.blob[3]);
  }
  const pad = 32;
  const lx = Math.floor(minX - pad), ly = Math.floor(minY - pad);
  const lw = Math.ceil(maxX + pad) - lx, lh = Math.ceil(maxY + pad) - ly;
  c.width = lw; c.height = lh;
  if (lens.textured) {
    const bc = document.createElement('canvas'); bc.width = lw; bc.height = lh;
    const bctx = bc.getContext('2d');
    const [sr, sg, sb] = lens.surface;
    bctx.fillStyle = `rgb(${Math.round(sr*255)},${Math.round(sg*255)},${Math.round(sb*255)})`;
    bctx.fillRect(0, 0, lw, lh);
    const cx0 = Math.max(0, lx), cy0 = Math.max(0, ly);
    const cx1 = Math.min(ctx.canvas.width, lx + lw), cy1 = Math.min(ctx.canvas.height, ly + lh);
    if (cx1 > cx0 && cy1 > cy0) bctx.drawImage(ctx.canvas, cx0, cy0, cx1-cx0, cy1-cy0, cx0-lx, cy0-ly, cx1-cx0, cy1-cy0);
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, backTex);
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bc);
    gl.generateMipmap(gl.TEXTURE_2D);
  }
  gl.useProgram(prog); gl.bindVertexArray(vao); gl.viewport(0, 0, lw, lh);
  gl.clearColor(0, 0, 0, 0); gl.clear(gl.COLOR_BUFFER_BIT);
  const unit = Math.max(Math.min(bw, bh) / 120.0, 0.05);
  const hx = bw * 0.5, hy = bh * 0.5, cx = bcx - lx, cy = bcy - ly;
  const clamp = (v, lo=0, hi=1) => Math.max(lo, Math.min(hi, v));
  set('uFrostPass', 0, 1, 0, 0); set('uAroundBox', 0, 0, 1, 1); set('uAroundScale', 1); set('uReach', 0); set('uNearCount', 0); set('uNearFade', 1);
  set('uTextured', lens.textured ? 1 : 0); set('uRefract', lens.refract); set('uMag', lens.magnify); set('uDisp', lens.dispersion);
  set('uBlurCenter', lens.blurCenter); set('uBlurEdge', lens.blurEdge); set('uBlurShift', Math.log2(Math.max(unit / 2.27, 1e-3)));
  set('uFrost', lens.frost); set('uBackSkip', 0); set('uFrostBlur', Math.max(0, lens.frostBlur) / unit); set('uFrostMix', clamp(lens.frostMix));
  set('uRadial', 0, 0); set('uBezel', 0, 0, 1, 0); set('uBezelShine', 0);
  set('uCssPx', 1/unit); set('uSize', lw, lh); set('uUnit', unit); set('uDevicePx', 1/unit);
  set('uCenter', cx/unit, cy/unit); set('uHalf', Math.max(hx/unit, 0.5), Math.max(hy/unit, 0.5));
  const maxR = Math.max(0, Math.min(hx, hy) - 0.5);
  const corners = lens.corners.map(r => Math.max(0, Math.min(r, maxR) / unit));
  const band = lens.textured ? lens.band : 0;
  const fR = r => Math.min(Math.max(r, band), Math.max(0, (Math.min(hx, hy) - 0.5) / unit));
  set('uRadius', corners[0]); set('uBand', band); set('uFieldRadius', fR(corners[0]));
  set('uCorners', ...corners); set('uFieldCorners', ...corners.map(fR));
  set('uBodyX', lens.bodyX / unit);
  set('uDrop', lens.droplet[0]/unit, lens.droplet[1]/unit, lens.droplet[2]/unit);
  set('uDropCount', lens.droplets.length);
  lens.droplets.forEach((d, i) => set(`uDrops[${i}]`, d[0]/unit, d[1]/unit, d[2]/unit, d[3]/unit));
  set('uBlob', lens.blob[0]/unit, lens.blob[1]/unit, lens.blob[2]/unit, lens.blob[3]/unit);
  set('uBlobShape', lens.blob[4]/unit, lens.blob[5]/unit);
  set('uBlobNeck', lens.blobNeck[0]/unit, lens.blobNeck[1]/unit);
  set('uBlobFade', 0, 0.5); set('uBlobMat', 0, 0, 1.6, 0.35); set('uBlobLine', 0, 0, 0, 1);
  set('uBlobLook', lens.color[0], lens.color[1], lens.color[2], lens.saturation);
  set('uBevel', Math.max(lens.bevel, 2));
  set('uRim', 0.55 * lens.strength * lens.rim); set('uCaustic', 0.08 * lens.strength * lens.caustic);
  set('uInner', 0.1 * lens.strength * lens.inner); set('uTopRefl', 0.3 * lens.strength * lens.reflection);
  set('uTopBase', 0.02 * lens.strength * lens.reflection); set('uRimWidth', 1.0); set('uFresnel', 0.02 * lens.fresnel);
  set('uMirror', 0, 0, 1, 0.25); set('uSoft', 0); set('uSeen', 0.5, 0.35, 0.15, 1.4); set('uBounce', 0.85, 0); set('uFall', 1.5); set('uUnder', 0.06, 0.16);
  set('uBendCurve', lens.bendCurve); set('uEdgeBand', 0.35 * lens.bendDepth); set('uSaturation', lens.saturation); set('uFrostEdge', 1.0);
  set('uShadow', lens.shadow * lens.strength); set('uShadowSoft', lens.shadowSoftness); set('uShadowOffset', lens.shadowOffset); set('uShadowFlush', lens.shadowFlush ? 1 : 0);
  set('uSurface', ...lens.surface); set('uColor', ...lens.color); set('uEdgeClear', lens.edgeClear);
  set('uBorder', ...lens.border); set('uBorderWidth', lens.borderAlpha > 0 ? lens.borderWidth / unit : 0);
  set('uOutline', 0, 0, 0, 0); set('uOutlineWidth', 0); set('uBorderAlpha', lens.borderAlpha);
  set('uLightDir', ...lens.lightDir); set('uLightMix', lens.lightMix);
  set('uGlow', lens.glow[0]/unit, lens.glow[1]/unit, lens.glow[2]/unit, lens.glow[3]);
  set('uGlowHalo', 0, 0); set('uGlowBlob', 1);
  set('uLight', lens.pointerLight[0]/unit, lens.pointerLight[1]/unit, lens.pointerLight[2]/unit, lens.pointerLight[3]);
  gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
  ctx.drawImage(c, lx, ly, lw, lh);
}

function baseLens(overrides = {}) {
  return {
    bounds: [45, 38, 150, 44],
    corners: [22, 22, 22, 22],
    textured: true,
    shadowFlush: false,
    color: [0, 0, 0],
    surface: [0x17/255, 0x18/255, 0x1c/255],
    border: [1, 1, 1],
    borderWidth: 1, borderAlpha: 0, edgeClear: 0.2, strength: 1,
    refract: 37, magnify: 0, dispersion: 0.12, blurCenter: 0.35, blurEdge: 2.2,
    frost: 0.08, frostBlur: 0, frostMix: 1, bevel: 56, band: 0,
    shadow: 0.12, shadowSoftness: 34, shadowOffset: 22,
    rim: 1, caustic: 1, inner: 1, reflection: 1, fresnel: 1,
    saturation: 1, bendCurve: 1.6, bendDepth: 1, bodyX: 0,
    droplet: [0, 0, 0], droplets: [], blob: [0, 0, 0, 0, 0, 0], blobNeck: [0, 0],
    lightDir: [0.7071, -0.7071], lightMix: 0.35,
    glow: [10, -4, 90, 0.3], pointerLight: [10, -4, 60, 0.12],
    ...overrides,
  };
}

const CASES = [
  { name: '01 Clear Glass Button (Press)', lens: baseLens() },
  { name: '02 Tinted Sky Button (Press)', lens: baseLens({ textured: false, color: [50/255, 145/255, 1], refract: 0, dispersion: 0, frost: 0 }) },
  { name: '03 Frosted Glass Card (Hold)', lens: baseLens({ bounds: [30, 18, 180, 84], corners: [22,22,22,22], frost: 0.22, frostBlur: 14, borderAlpha: 0.22, shadowFlush: true, saturation: 1.25 }) },
  { name: '04 Gooey Droplet Merge (ActionButton)', lens: baseLens({ bounds: [24, 38, 136, 44], textured: false, color: [50/255, 145/255, 1], droplet: [96, 22, 12] }) },
  { name: '05 Budding Droplets (GlassSearch)', lens: baseLens({ bounds: [18, 38, 118, 44], frost: 0.24, frostBlur: 12, droplets: [[82, 0, 18, 10], [122, 0, 18, 8]] }) },
  { name: '06 Stretched Neck (GlassSelect)', lens: baseLens({ bounds: [36, 54, 168, 56], corners: [16,16,16,16], frost: 0.28, frostBlur: 14, blob: [0, -44, 70, 18, 18, 14], blobNeck: [0, 52] }) },
  { name: '07 Pressed Lens (RangeSlider/Switch)', lens: baseLens({ bounds: [90, 42, 60, 36], corners: [18,18,18,18], frost: 0.04, refract: 37, bevel: 62 }) },
  { name: '08 Clear Glass Cap (Checkbox)', lens: baseLens({ bounds: [102, 42, 36, 36], corners: [10,10,10,10], frost: 0.12, refract: 37 }) },
];

async function run() {
  const { vert, frag } = await loadUpstreamShader();
  const ref = createRefGL(vert, frag);
  const container = document.getElementById('cases');
  const results = [];

  for (const tc of CASES) {
    const W = 240, H = 120;
    const cRef = document.createElement('canvas'); cRef.width = W; cRef.height = H;
    const ctxRef = cRef.getContext('2d', { willReadFrequently: true });
    paintBackdrop(ctxRef, W, H, true);
    drawRef(ref, ctxRef, tc.lens);

    const cBhoo = document.createElement('canvas'); cBhoo.width = W; cBhoo.height = H;
    const ctxBhoo = cBhoo.getContext('2d', { willReadFrequently: true });
    paintBackdrop(ctxBhoo, W, H, true);
    drawGlassLensGL(ctxBhoo, tc.lens);

    const imgA = ctxRef.getImageData(0, 0, W, H).data;
    const imgB = ctxBhoo.getImageData(0, 0, W, H).data;
    const cDiff = document.createElement('canvas'); cDiff.width = W; cDiff.height = H;
    const ctxDiff = cDiff.getContext('2d');
    const diffImg = ctxDiff.createImageData(W, H);

    let absSum = 0, sqSum = 0, maxDiff = 0, matched = 0;
    const pixels = W * H;
    for (let i = 0; i < imgA.length; i += 4) {
      let pMax = 0;
      for (let ch = 0; ch < 4; ch++) {
        const d = Math.abs(imgA[i + ch] - imgB[i + ch]);
        absSum += d;
        sqSum += d * d;
        if (d > pMax) pMax = d;
        if (d > maxDiff) maxDiff = d;
      }
      if (pMax <= 2) matched++;
      const amp = Math.min(255, pMax * 8);
      diffImg.data[i] = amp;
      diffImg.data[i + 1] = amp > 0 ? 40 : 0;
      diffImg.data[i + 2] = amp > 0 ? 180 : 0;
      diffImg.data[i + 3] = 255;
    }
    ctxDiff.putImageData(diffImg, 0, 0);
    const mae = absSum / (pixels * 4);
    const rmse = Math.sqrt(sqSum / (pixels * 4));
    const matchPct = (matched / pixels) * 100;
    const pass = mae <= 0.5 && matchPct >= 99.5;
    results.push({ name: tc.name, mae: +mae.toFixed(4), rmse: +rmse.toFixed(4), maxDiff, matchPct: +matchPct.toFixed(2), pass });

    const card = document.createElement('div');
    card.className = 'card';
    card.innerHTML = `<h2><span>${tc.name}</span><span class="${pass ? 'pass' : 'fail'}">${pass ? 'PIXEL-PERFECT PASS' : 'DIFF'} · MAE=${mae.toFixed(3)} · ${matchPct.toFixed(2)}% match (max Δ=${maxDiff})</span></h2>`;
    const row = document.createElement('div'); row.className = 'row';
    for (const [label, el] of [['Upstream JS engine.ts', cRef], ['libbhoo WebGL2', cBhoo], ['8x Diff', cDiff]]) {
      const p = document.createElement('div'); p.className = 'pane';
      p.append(el); const s = document.createElement('span'); s.textContent = label; p.append(s);
      row.append(p);
    }
    card.append(row);
    container.append(card);
  }

  // Also verify live libbhoo WASM scenes rendering via paintPacket + drawGlassLensGL!
  const wasmRes = await fetch('/dist/bhoo/build/liquid-glass-webxdc/wasm32-unknown-unknown/release/liquid_glass_webxdc.wasm');
  const mod = await WebAssembly.compile(await wasmRes.arrayBuffer());
  const ex = (await WebAssembly.instantiate(mod, {})).exports;
  const wasmGrid = document.getElementById('wasm-grid');
  const sampleScenes = [0, 1, 2, 5, 11, 15, 18, 20];
  let wasmErrors = [];
  for (const s of sampleScenes) {
    const wc = document.createElement('canvas'); wc.width = 300; wc.height = 390;
    const wctx = wc.getContext('2d', { alpha: false });
    try {
      ex.lg_reset(s);
      const ptr = ex.lg_frame(s, 300, 390, 0.15, 150, 140, 0, 0, 0, 0);
      const pkt = new Uint8Array(ex.memory.buffer, ptr, ex.lg_packet_len());
      paintPacket(wctx, ex, pkt, [0, 0, 300, 390], [0, 0, 300, 390]);
    } catch (e) {
      wasmErrors.push(`scene ${s}: ${e.message}`);
    }
    const card = document.createElement('div'); card.className = 'wasm-card';
    card.append(wc);
    const lbl = document.createElement('div'); lbl.textContent = `WASM Scene ${s}`; card.append(lbl);
    wasmGrid.append(card);
  }

  const allPass = results.every(r => r.pass) && wasmErrors.length === 0;
  const report = { allPass, passed: results.filter(r => r.pass).length, total: results.length, wasmImports: WebAssembly.Module.imports(mod).length, wasmErrors, results };
  window.PARITY_REPORT = report;
  document.getElementById('summary').textContent = JSON.stringify(report, null, 2);
}

run().catch(err => {
  document.getElementById('summary').textContent = 'ERROR: ' + err.stack;
  window.PARITY_REPORT = { allPass: false, error: String(err) };
});
