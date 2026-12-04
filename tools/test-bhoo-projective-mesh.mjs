import assert from 'node:assert/strict';
import {drawProjectiveMesh, inverseHomography, projectiveSourceBounds, projectPoint, projectiveMesh, screenHomography, triangleAffine} from '../codes/apps/bhoo-web/site/projective-mesh.mjs';

const matrix=[1,0,20, 0,1,20, 0.005,0,1];
assert.deepEqual(projectPoint(matrix,0,0),[20,20]);
assert.equal(projectPoint(matrix,-200,0),null);
assert.equal(projectPoint(matrix,-300,0),null);
const inverse=inverseHomography(matrix), projected=projectPoint(matrix,50,20), restored=projectPoint(inverse,...projected);
assert.ok(Math.abs(restored[0]-50)<1e-9 && Math.abs(restored[1]-20)<1e-9);
assert.equal(inverseHomography([0,0,0,0,0,0,0,0,0]),null);
assert.deepEqual(projectiveSourceBounds([1,0,40,0,1,0,0,0,1],120,160),[-40,0,160,160]);
const horizonBounds=projectiveSourceBounds([1,0,0,0,1,0,.02,0,1],120,160);
assert.ok(horizonBounds[0]+horizonBounds[2]>=200,JSON.stringify(horizonBounds));
assert.equal(triangleAffine([[0,0],[1,1],[2,2]],[[0,0],[1,1],[2,2]]),null);
const triangles=projectiveMesh(matrix,[0,0,100,100],8,8);
assert.equal(triangles.length,128);
for (const {source,destination,affine:[a,b,c,d,e,f]} of triangles) {
  source.forEach(([x,y],i)=>{
    assert.ok(Math.abs(a*x+c*y+e-destination[i][0])<1e-9);
    assert.ok(Math.abs(b*x+d*y+f-destination[i][1])<1e-9);
  });
}
assert.equal(projectiveMesh(matrix,[-300,0,50,50],1,1).length,0);
assert.equal(projectiveMesh(matrix,[0,0,100,100],257,1).length,0);
let depth=0, draws=0;
const ctx={save(){depth++;},restore(){depth--;},beginPath(){},moveTo(){},lineTo(){},closePath(){},clip(){},transform(){},drawImage(){draws++;}};
assert.equal(drawProjectiveMesh(ctx,{},matrix,[0,0,100,100],8,8),128);
assert.equal(draws,128);
assert.equal(depth,0);
const screen=screenHomography(matrix,{a:2,b:0,c:0,d:2,e:10,f:5});
const local=projectPoint(matrix,50,20), actual=projectPoint(screen,110,45);
assert.ok(Math.abs(actual[0]-(local[0]*2+10))<1e-9);
assert.ok(Math.abs(actual[1]-(local[1]*2+5))<1e-9);
assert.equal(screenHomography(matrix,{a:0,b:0,c:0,d:0,e:0,f:0}),null);
// Exercise the packet painter's projective push/pop with a fake canvas. Pixel
// accuracy is checked separately in a real browser when available.
const {paintPacket}=await import('../codes/apps/bhoo-web/site/canvas-painter.js');
let paintCalls=0;
class Canvas {
  constructor(width,height){this.width=width;this.height=height;this.context=new Context(this);}
  getContext(kind){return kind==='webgl'?null:this.context;}
}
class Context {
  constructor(canvas){this.canvas=canvas;this.font='';this.textBaseline='';this.textAlign='';}
  save(){} restore(){} beginPath(){} rect(){} clip(){} translate(){} setTransform(){}
  getTransform(){return {a:1,b:0,c:0,d:1,e:0,f:0};}
  moveTo(){} lineTo(){} closePath(){} transform(){} drawImage(){paintCalls++;}
  roundRect(){} fill(){}
}
globalThis.OffscreenCanvas=Canvas;
const bytes=new Uint8Array(32+40+28+4), view=new DataView(bytes.buffer);
view.setUint32(0,0x42484f4f,true);view.setUint32(4,1,true);view.setUint32(8,3,true);
view.setUint32(32,25,true);matrix.forEach((value,i)=>view.setFloat32(36+i*4,value,true));
view.setUint32(72,1,true);
for (const [i,value] of [0,0,100,100,0].entries()) view.setFloat32(76+i*4,value,true);
bytes.set([255,0,0,255],96);view.setUint32(100,21,true);
const result=paintPacket(new Canvas(100,100).context,{},bytes,[0,0,100,100],[0,0,100,100]);
assert.equal(result.commands,3);
assert.equal(paintCalls,24*24*2);
console.log('PASS: projective canvas mesh geometry');
