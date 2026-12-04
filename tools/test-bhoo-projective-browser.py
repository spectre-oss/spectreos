#!/usr/bin/env python3
"""Exercise the Bhoo projective packet with a real headless Chrome canvas."""
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
import os
import shutil
import subprocess
import tempfile
import threading

root = Path(__file__).resolve().parents[1]
site = root / 'codes/apps/bhoo-web/site'
chrome = os.environ.get('BHOO_CHROME') or shutil.which('chromium') or shutil.which('google-chrome')
if not chrome:
    candidates = sorted(Path.home().glob('.cache/ms-playwright/chromium-*/chrome-linux64/chrome'))
    chrome = str(candidates[-1]) if candidates else None
if not chrome:
    raise SystemExit('Chrome not found; set BHOO_CHROME')

html = '''<!doctype html><canvas width="120" height="160"></canvas><pre id="result">WAIT</pre>
<script type="module">
import {paintPacket} from './canvas-painter.js';
import {drawProjectiveGL,drawProjectiveSoftware,drawProjectiveMesh,screenHomography,projectiveSourceBounds,shiftProjectiveSource} from './projective-mesh.mjs';
try {
 const bytes=new Uint8Array(104), v=new DataView(bytes.buffer);
 v.setUint32(0,0x42484f4f,true);v.setUint32(4,1,true);v.setUint32(8,3,true);
 v.setUint32(32,25,true);[1,0,20,0,1,20,.005,0,1].forEach((n,i)=>v.setFloat32(36+i*4,n,true));
 v.setUint32(72,1,true);[0,0,100,100,0].forEach((n,i)=>v.setFloat32(76+i*4,n,true));
 bytes.set([255,0,0,255],96);v.setUint32(100,21,true);
 const ctx=document.querySelector('canvas').getContext('2d');
 paintPacket(ctx,{},bytes,[0,0,120,160],[0,0,120,160]);
 const pixel=(x,y)=>Array.from(ctx.getImageData(x,y,1,1).data);
 const samples=[pixel(30,30),pixel(55,50),pixel(90,40),pixel(10,30)];
 if(samples[0][0]<240 || samples[0][3]<240 || samples[1][0]<240 || samples[1][3]<240 || samples[2][3]!==0 || samples[3][3]!==0) throw Error(JSON.stringify(samples));
 let gaps=0, inspected=0;
 for(let y=5;y<130;y++) for(let x=5;x<100;x++) {
   const sx=(x+.5-20)/(1-.005*(x+.5)), sy=(y+.5)*(1+.005*sx)-20;
   if(sx>3 && sx<97 && sy>3 && sy<97) { inspected++; if(pixel(x,y)[3]<220) gaps++; }
 }
 if(gaps>inspected*.02) throw Error(`mesh gaps ${gaps}/${inspected}`);
 const glProbe=new OffscreenCanvas(2,2).getContext('webgl');
 if(!glProbe) throw Error('WebGL unavailable in browser test');
 ctx.clearRect(0,0,120,160);bytes[99]=128;
 paintPacket(ctx,{},bytes,[0,0,120,160],[0,0,120,160]);
 let wrongAlpha=0;
 for(let y=5;y<130;y++) for(let x=5;x<100;x++) {
   const sx=(x+.5-20)/(1-.005*(x+.5)), sy=(y+.5)*(1+.005*sx)-20;
   if(sx>3 && sx<97 && sy>3 && sy<97) { const a=pixel(x,y)[3];if(a<118 || a>138) wrongAlpha++; }
 }
 if(wrongAlpha>inspected*.02) throw Error(`alpha mismatches ${wrongAlpha}/${inspected}`);
 const src=new OffscreenCanvas(120,160), sc=src.getContext('2d');
 sc.fillStyle='#ff0000';sc.fillRect(0,0,100,50);sc.fillStyle='#0000ff';sc.fillRect(0,50,100,50);
 ctx.clearRect(0,0,120,160);
 if(!drawProjectiveGL(ctx,src,[1,0,20,0,1,20,.005,0,1],120,160)) throw Error('projective GL failed');
 if(pixel(30,30)[0]<240 || pixel(30,90)[2]<240) throw Error('texture orientation '+JSON.stringify([pixel(30,30),pixel(30,90)]));
 sc.clearRect(0,0,120,160);sc.fillStyle='rgba(255,0,0,0.5)';sc.fillRect(0,0,100,100);
 ctx.clearRect(0,0,120,160);
 if(!drawProjectiveSoftware(ctx,src,[1,0,20,0,1,20,.005,0,1],120,160)) throw Error('software projection failed');
 let softwareBad=0;
 for(let y=5;y<130;y++) for(let x=5;x<100;x++) {
   const sx=(x+.5-20)/(1-.005*(x+.5)),sy=(y+.5)*(1+.005*sx)-20;
   if(sx>3 && sx<97 && sy>3 && sy<97) {const a=pixel(x,y)[3];if(a<118||a>138)softwareBad++;}
 }
 if(softwareBad>inspected*.02) throw Error(`software alpha mismatches ${softwareBad}/${inspected}`);
 sc.clearRect(0,0,120,160);sc.fillStyle='#ff0000';sc.fillRect(0,0,120,160);ctx.clearRect(0,0,120,160);
 if(!drawProjectiveSoftware(ctx,src,[1,0,20.5,0,1,0,0,0,1],120,160)) throw Error('software edge failed');
 const edge=pixel(20,50)[3];
 if(edge<120 || edge>136 || pixel(19,50)[3]!==0 || pixel(21,50)[3]!==255) throw Error('software edge '+JSON.stringify([pixel(19,50),pixel(20,50),pixel(21,50)]));
 // Exercise the actual playground packet painter, which maintains its own
 // state and must understand the same transform and layer commands.
 const code=await fetch('./app.js').then(r=>r.text());
 const body=code.slice(code.indexOf('function paint(packet){'),code.indexOf('function render(time){'));
 const canvas=document.querySelector('canvas');
 Object.defineProperty(canvas,'clientWidth',{value:120});Object.defineProperty(canvas,'clientHeight',{value:160});
 const noop=()=>{}, element={textContent:'',innerHTML:''};
 const make=Function('canvas','drawProjectiveGL','drawProjectiveSoftware','drawProjectiveMesh','screenHomography','projectiveSourceBounds','shiftProjectiveSource','syncAdapter','syncLiveStatus','syncDialogAccessibility','syncCarouselAccessibility','syncTimePickerAccessibility',
  `let embedded=false,frames=0,lastState='';const decoder=new TextDecoder(),roleNames=[],debug={};const $=()=>({textContent:'',innerHTML:''});const escape=x=>x;const takeColor=(v,i)=>'rgba('+[v.getUint8(i),v.getUint8(i+1),v.getUint8(i+2),v.getUint8(i+3)/255].join(',')+')';${body};return paint;`);
 const paint=make(canvas,drawProjectiveGL,drawProjectiveSoftware,drawProjectiveMesh,screenHomography,projectiveSourceBounds,shiftProjectiveSource,noop,noop,noop,noop,noop);
 bytes[99]=255;ctx.clearRect(0,0,120,160);paint(bytes);
 if(pixel(30,30)[0]<240 || pixel(90,40)[3]!==0) throw Error('playground projected pixels '+JSON.stringify([pixel(30,30),pixel(90,40)]));
 // The source is initially off-canvas but the projection moves it into view.
 [1,0,40,0,1,0,.001,0,1].forEach((n,i)=>v.setFloat32(36+i*4,n,true));
 [-30,10,20,20,0].forEach((n,i)=>v.setFloat32(76+i*4,n,true));
 ctx.clearRect(0,0,120,160);paintPacket(ctx,{},bytes,[0,0,120,160],[0,0,120,160]);
 if(pixel(15,20)[0]<240 || pixel(15,20)[3]<240 || pixel(5,20)[3]!==0) throw Error('off-canvas source '+JSON.stringify([pixel(15,20),pixel(5,20)]));
 ctx.clearRect(0,0,120,160);paint(bytes);
 if(pixel(15,20)[0]<240 || pixel(15,20)[3]<240) throw Error('playground off-canvas source '+JSON.stringify(pixel(15,20)));
 const large=new OffscreenCanvas(160,160),largeCtx=large.getContext('2d');
 largeCtx.fillStyle='#ff0000';largeCtx.fillRect(10,10,20,20);ctx.clearRect(0,0,120,160);
 const shifted=shiftProjectiveSource([1,0,40,0,1,0,.001,0,1],-40,0);
 if(!drawProjectiveSoftware(ctx,large,shifted,120,160) || pixel(15,20)[0]<240) throw Error('software overscan '+JSON.stringify(pixel(15,20)));
 // The viewport crosses the inverse horizon; a source beyond the right edge
 // still projects into the visible window.
 [1,0,0,0,1,0,.02,0,1].forEach((n,i)=>v.setFloat32(36+i*4,n,true));
 [180,10,20,20,0].forEach((n,i)=>v.setFloat32(76+i*4,n,true));
 ctx.clearRect(0,0,120,160);paintPacket(ctx,{},bytes,[0,0,120,160],[0,0,120,160]);
 if(pixel(39,5)[0]<220 || pixel(39,5)[3]<220) throw Error('horizon overscan '+JSON.stringify(pixel(39,5)));
 ctx.clearRect(0,0,120,160);paint(bytes);
 if(pixel(39,5)[0]<220 || pixel(39,5)[3]<220) throw Error('playground horizon overscan '+JSON.stringify(pixel(39,5)));
 __MOTION_CHECK__
 document.querySelector('#result').textContent='PASS '+JSON.stringify(samples);
} catch(e) { document.querySelector('#result').textContent='FAIL '+e.stack; }
</script>'''

with tempfile.TemporaryDirectory(prefix='bhoo-projective-browser-') as tmp:
    path = Path(tmp)
    for name in ('canvas-painter.js', 'projective-mesh.mjs', 'app.js'):
        shutil.copy(site / name, path / name)
    motion_wasm = os.environ.get('BHOO_MOTION_WASM')
    motion_check = ''
    if motion_wasm:
        shutil.copy(motion_wasm, path / 'motion.wasm')
        motion_check = '''const wasm=await WebAssembly.instantiateStreaming(fetch('./motion.wasm'),{});
 const engine=wasm.instance.exports;
 const motionCanvas=new OffscreenCanvas(348,220),mc=motionCanvas.getContext('2d');
 const renderMotion=(rotation,progress=.5)=>{const ptr=engine.motion_frame(progress,rotation);
  const packet=new Uint8Array(engine.memory.buffer,ptr,engine.packet_len());mc.clearRect(0,0,348,220);
  const frame=paintPacket(mc,engine,packet,[0,0,348,220],[0,0,348,220]);
  if(!frame.commands) throw Error('MotionScene produced no commands');return mc.getImageData(0,0,348,220).data;};
 const flat=renderMotion(0), tilted=renderMotion(60);let changed=0;
 for(let i=0;i<flat.length;i+=4) if(flat[i]!==tilted[i] || flat[i+1]!==tilted[i+1] || flat[i+2]!==tilted[i+2] || flat[i+3]!==tilted[i+3]) changed++;
 if(changed<100) throw Error('MotionScene perspective changed only '+changed+' pixels');
 const renderAuthored=rotated=>{const ptr=engine.motion_xml_frame(.9,rotated);if(!ptr) throw Error('Unexpected XML projective command');
  const packet=new Uint8Array(engine.memory.buffer,ptr,engine.packet_len());mc.clearRect(0,0,348,220);
  paintPacket(mc,engine,packet,[0,0,348,220],[0,0,348,220]);return mc.getImageData(0,0,348,220).data;};
 const flatAuthored=renderAuthored(0),authored=renderAuthored(1);let authoredChanged=0;
 for(let i=0;i<flatAuthored.length;i+=4) if(flatAuthored[i]!==authored[i] || flatAuthored[i+1]!==authored[i+1] || flatAuthored[i+2]!==authored[i+2] || flatAuthored[i+3]!==authored[i+3]) authoredChanged++;
 if(authoredChanged<100) throw Error('XML MotionScene perspective changed only '+authoredChanged+' pixels');'''
    html = html.replace('__MOTION_CHECK__', motion_check)
    (path / 'index.html').write_text(html)
    handler = partial(SimpleHTTPRequestHandler, directory=tmp)
    server = ThreadingHTTPServer(('127.0.0.1', 0), handler)
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    try:
        result = subprocess.run([chrome, '--headless', '--no-sandbox', '--disable-gpu',
            '--disable-dev-shm-usage', '--virtual-time-budget=3000', f'--user-data-dir={path / "profile"}', '--dump-dom',
            f'http://127.0.0.1:{server.server_port}/'], capture_output=True, text=True, timeout=30, check=True)
        if '<pre id="result">PASS ' not in result.stdout:
            raise RuntimeError(result.stdout + '\n' + result.stderr[-3000:])
        print('PASS: Chrome projective packet pixels')
    finally:
        server.shutdown()
        server.server_close()
        thread.join()
