// Geometry for drawing a perspective-projected canvas as affine triangles.
// Coordinates and the row-major homography are in the same local space.
export function projectPoint(matrix, x, y) {
  const w = matrix[6] * x + matrix[7] * y + matrix[8];
  if (!Number.isFinite(w) || w <= 0) return null;
  const point = [(matrix[0] * x + matrix[1] * y + matrix[2]) / w,
                 (matrix[3] * x + matrix[4] * y + matrix[5]) / w];
  return point.every(Number.isFinite) ? point : null;
}

// Solve for Canvas2D's [a,b,c,d,e,f] mapping source to destination.
export function triangleAffine(source, destination) {
  const [[x0,y0],[x1,y1],[x2,y2]] = source;
  const [[u0,v0],[u1,v1],[u2,v2]] = destination;
  const det = (x1-x0)*(y2-y0)-(x2-x0)*(y1-y0);
  if (!Number.isFinite(det) || Math.abs(det) < 1e-12) return null;
  const a = ((u1-u0)*(y2-y0)-(u2-u0)*(y1-y0))/det;
  const c = ((u2-u0)*(x1-x0)-(u1-u0)*(x2-x0))/det;
  const b = ((v1-v0)*(y2-y0)-(v2-v0)*(y1-y0))/det;
  const d = ((v2-v0)*(x1-x0)-(v1-v0)*(x2-x0))/det;
  const result = [a,b,c,d,u0-a*x0-c*y0,v0-b*x0-d*y0];
  return result.every(Number.isFinite) ? result : null;
}

// Conjugate a local homography by the current Canvas2D transform, so the
// source and destination both use the offscreen canvas's pixel coordinates.
export function screenHomography(matrix, transform) {
  const {a,b,c,d,e,f}=transform, det=a*d-b*c;
  if (!Number.isFinite(det) || Math.abs(det)<1e-12) return null;
  const outer=[a,c,e,b,d,f,0,0,1];
  const inverse=[d/det,-c/det,(c*f-d*e)/det,-b/det,a/det,(b*e-a*f)/det,0,0,1];
  const mul=(l,r)=>Array.from({length:9},(_,i)=>
    l[Math.floor(i/3)*3]*r[i%3]+l[Math.floor(i/3)*3+1]*r[i%3+3]+l[Math.floor(i/3)*3+2]*r[i%3+6]);
  const result=mul(mul(outer,matrix),inverse);
  return result.every(Number.isFinite) ? result : null;
}

export function inverseHomography(m) {
  if(m.length!==9 || !m.every(Number.isFinite)) return null;
  const [a,b,c,d,e,f,g,h,i]=m;
  const adj=[e*i-f*h,c*h-b*i,b*f-c*e,f*g-d*i,a*i-c*g,c*d-a*f,d*h-e*g,b*g-a*h,a*e-b*d];
  const det=a*adj[0]+b*adj[3]+c*adj[6];
  if(!Number.isFinite(det) || det===0) return null;
  const inverse=adj.map(value=>value/det);
  return inverse.every(Number.isFinite)?inverse:null;
}

// Clip bounded source overscan against the output viewport in homogeneous
// coordinates. This works even if the inverse viewport crosses the horizon.
export function projectiveSourceBounds(matrix, width, height) {
  if(!inverseHomography(matrix) || width<=0 || height<=0) return [0,0,width,height];
  const marginX=Math.max(0,Math.min(width,Math.floor((8192-width)/2)));
  const marginY=Math.max(0,Math.min(height,Math.floor((8192-height)/2)));
  let polygon=[[-marginX,-marginY],[width+marginX,-marginY],
               [width+marginX,height+marginY],[-marginX,height+marginY]];
  const [a,b,c,d,e,f,g,h,i]=matrix;
  const planes=[[g,h,i],[a,b,c],[width*g-a,width*h-b,width*i-c],
                [d,e,f],[height*g-d,height*h-e,height*i-f]];
  for(const [px,py,pz] of planes) {
    const clipped=[];
    for(let n=0;n<polygon.length;n++) {
      const p=polygon[n],q=polygon[(n+1)%polygon.length];
      const fp=px*p[0]+py*p[1]+pz,fq=px*q[0]+py*q[1]+pz;
      if(fp>=0) clipped.push(p);
      if((fp>=0)!==(fq>=0)) {
        const t=fp/(fp-fq);clipped.push([p[0]+(q[0]-p[0])*t,p[1]+(q[1]-p[1])*t]);
      }
    }
    polygon=clipped;
    if(!polygon.length) return [0,0,width,height];
  }
  const x0=Math.max(-marginX,Math.floor(Math.min(0,...polygon.map(p=>p[0]))));
  const y0=Math.max(-marginY,Math.floor(Math.min(0,...polygon.map(p=>p[1]))));
  const x1=Math.min(width+marginX,Math.ceil(Math.max(width,...polygon.map(p=>p[0]))));
  const y1=Math.min(height+marginY,Math.ceil(Math.max(height,...polygon.map(p=>p[1]))));
  if((x1-x0)*(y1-y0)>16777216) return [0,0,width,height];
  return [x0,y0,x1-x0,y1-y0];
}

export function shiftProjectiveSource(m,x,y) {
  return [m[0],m[1],m[0]*x+m[1]*y+m[2],m[3],m[4],m[3]*x+m[4]*y+m[5],
    m[6],m[7],m[6]*x+m[7]*y+m[8]];
}

// CPU fallback samples each output pixel once (four times on the projected
// surface boundary). Interpolation and coverage averaging are premultiplied.
export function drawProjectiveSoftware(ctx, image, matrix, width, height) {
  const inverse=inverseHomography(matrix), input=image.getContext?.('2d');
  if(!inverse || !input || typeof input.getImageData!=='function' || width<=0 || height<=0) return false;
  const surface=typeof OffscreenCanvas!=='undefined'?new OffscreenCanvas(width,height):document.createElement('canvas');
  surface.width=width;surface.height=height;
  const output=surface.getContext('2d');
  const sourceWidth=image.width,sourceHeight=image.height;
  let src,dst;
  try { src=input.getImageData(0,0,sourceWidth,sourceHeight).data;dst=output.createImageData(width,height); }
  catch { return false; }
  const planes=[inverse.slice(0,3),inverse.slice(3,6),
    inverse.slice(0,3).map((v,i)=>sourceWidth*inverse[6+i]-v),
    inverse.slice(3,6).map((v,i)=>sourceHeight*inverse[6+i]-v)];
  const centerSamples=[[.5,.5]], edgeSamples=[[.25,.25],[.75,.25],[.25,.75],[.75,.75]];
  const sample=(mapped)=>{
    if(!mapped || mapped[0]<0 || mapped[1]<0 || mapped[0]>=sourceWidth || mapped[1]>=sourceHeight) return [0,0,0,0];
    const sx=mapped[0]-0.5,sy=mapped[1]-0.5,x0=Math.floor(sx),y0=Math.floor(sy),fx=sx-x0,fy=sy-y0;
    let alpha=0,r=0,g=0,b=0;
    for(let dy=0;dy<2;dy++) for(let dx=0;dx<2;dx++) {
      const px=Math.max(0,Math.min(sourceWidth-1,x0+dx)),py=Math.max(0,Math.min(sourceHeight-1,y0+dy));
      const weight=(dx?fx:1-fx)*(dy?fy:1-fy),index=(py*sourceWidth+px)*4,a=src[index+3]/255*weight;
      alpha+=a;r+=src[index]*a;g+=src[index+1]*a;b+=src[index+2]*a;
    }
    return [r,g,b,alpha];
  };
  for(let y=0;y<height;y++) for(let x=0;x<width;x++) {
    let boundary=false,outside=false;
    for(const [a,b,c] of planes) {
      const value=a*(x+0.5)+b*(y+0.5)+c, radius=(Math.abs(a)+Math.abs(b))*0.5;
      if(value < -radius){outside=true;break;}
      if(value < radius) boundary=true;
    }
    if(outside) continue;
    let r=0,g=0,b=0,alpha=0;
    const offsets=boundary?edgeSamples:centerSamples;
    for(const [dx,dy] of offsets) {
      const value=sample(projectPoint(inverse,x+dx,y+dy));
      r+=value[0];g+=value[1];b+=value[2];alpha+=value[3];
    }
    alpha/=offsets.length;r/=offsets.length;g/=offsets.length;b/=offsets.length;
    const out=(y*width+x)*4;
    if(alpha>0){dst.data[out]=r/alpha;dst.data[out+1]=g/alpha;dst.data[out+2]=b/alpha;dst.data[out+3]=alpha*255;}
  }
  output.putImageData(dst,0,0);ctx.drawImage(surface,0,0);return true;
}

let projectiveRenderer;
// Render one homogeneous quad so translucent pixels are sampled once. The
// browser's perspective-correct interpolation handles the projective mapping.
export function drawProjectiveGL(ctx, image, matrix, width, height) {
  if (typeof OffscreenCanvas === 'undefined' || width <= 0 || height <= 0) return false;
  if (projectiveRenderer?.gl.isContextLost()) projectiveRenderer=null;
  if (!projectiveRenderer) {
  const surface=new OffscreenCanvas(width,height);
  const gl=surface.getContext('webgl', {alpha:true, premultipliedAlpha:true});
  if (!gl) return false;
  const shader=(type,source)=>{
    const result=gl.createShader(type);gl.shaderSource(result,source);gl.compileShader(result);
    if (!gl.getShaderParameter(result,gl.COMPILE_STATUS)) { gl.deleteShader(result);return null; }
    return result;
  };
  const vertex=shader(gl.VERTEX_SHADER, `attribute vec2 p; uniform mat3 m; uniform vec2 size; uniform vec2 source_size; varying vec2 uv;
    void main(){vec3 q=m*vec3(p,1.0);gl_Position=vec4(2.0*q.x/size.x-q.z,q.z-2.0*q.y/size.y,0.0,q.z);uv=p/source_size;}`);
  const fragment=shader(gl.FRAGMENT_SHADER, `precision mediump float; uniform sampler2D image; varying vec2 uv;
    void main(){gl_FragColor=texture2D(image,uv);}`);
  if (!vertex || !fragment) return false;
  const program=gl.createProgram();gl.attachShader(program,vertex);gl.attachShader(program,fragment);gl.linkProgram(program);
  if (!gl.getProgramParameter(program,gl.LINK_STATUS)) return false;
  const buffer=gl.createBuffer(), texture=gl.createTexture();
  projectiveRenderer={surface,gl,program,buffer,texture};
  }
  const {surface,gl,program,buffer,texture}=projectiveRenderer;
  if (surface.width!==width) surface.width=width;
  if (surface.height!==height) surface.height=height;
  gl.useProgram(program);gl.bindBuffer(gl.ARRAY_BUFFER,buffer);
  const sw=image.width,sh=image.height;
  gl.bufferData(gl.ARRAY_BUFFER,new Float32Array([0,0,sw,0,0,sh,0,sh,sw,0,sw,sh]),gl.STATIC_DRAW);
  const position=gl.getAttribLocation(program,'p');gl.enableVertexAttribArray(position);gl.vertexAttribPointer(position,2,gl.FLOAT,false,0,0);
  gl.uniformMatrix3fv(gl.getUniformLocation(program,'m'),false,new Float32Array([
    matrix[0],matrix[3],matrix[6],matrix[1],matrix[4],matrix[7],matrix[2],matrix[5],matrix[8]]));
  gl.uniform2f(gl.getUniformLocation(program,'size'),width,height);
  gl.uniform2f(gl.getUniformLocation(program,'source_size'),sw,sh);
  gl.bindTexture(gl.TEXTURE_2D,texture);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MIN_FILTER,gl.LINEAR);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_MAG_FILTER,gl.LINEAR);
  gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_S,gl.CLAMP_TO_EDGE);gl.texParameteri(gl.TEXTURE_2D,gl.TEXTURE_WRAP_T,gl.CLAMP_TO_EDGE);
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL,true);
  gl.texImage2D(gl.TEXTURE_2D,0,gl.RGBA,gl.RGBA,gl.UNSIGNED_BYTE,image);
  gl.viewport(0,0,width,height);gl.clearColor(0,0,0,0);gl.clear(gl.COLOR_BUFFER_BIT);gl.drawArrays(gl.TRIANGLES,0,6);
  ctx.drawImage(surface,0,0);
  return true;
}

// Tessellation is a finite approximation. Triangles crossing the camera
// horizon are omitted until homogeneous clipping is implemented.
export function projectiveMesh(matrix, bounds, columns, rows) {
  const [x,y,width,height] = bounds;
  if (matrix.length !== 9 || !matrix.every(Number.isFinite) ||
      !bounds.every(Number.isFinite) || width <= 0 || height <= 0 ||
      !Number.isInteger(columns) || !Number.isInteger(rows) ||
      columns <= 0 || rows <= 0 || columns > 256 || rows > 256) return [];
  const triangles = [];
  for (let j=0;j<rows;j++) for (let i=0;i<columns;i++) {
    const x0=x+width*i/columns, x1=x+width*(i+1)/columns;
    const y0=y+height*j/rows, y1=y+height*(j+1)/rows;
    const points=[[x0,y0],[x1,y0],[x1,y1],[x0,y1]];
    const mapped=points.map(([px,py])=>projectPoint(matrix,px,py));
    for (const indices of [[0,1,2],[0,2,3]]) {
      if (indices.some(index=>mapped[index] === null)) continue;
      const source=indices.map(index=>points[index]);
      const destination=indices.map(index=>mapped[index]);
      const affine=triangleAffine(source,destination);
      if (affine) triangles.push({source,destination,affine});
    }
  }
  return triangles;
}

// The image is in the source coordinate system; the caller owns the current
// canvas transform and outer clip. Nested save/restore preserves both.
export function drawProjectiveMesh(ctx, image, matrix, bounds, columns, rows) {
  const triangles = projectiveMesh(matrix, bounds, columns, rows);
  for (const {destination,affine} of triangles) {
    // Canvas antialiases each triangle clip independently. Expand the clip in
    // device pixels so adjacent triangles overlap instead of leaving seams.
    const center=[0,1].map(axis=>destination.reduce((sum,p)=>sum+p[axis],0)/3);
    const clip=destination.map(([x,y])=>{
      const dx=x-center[0],dy=y-center[1],length=Math.hypot(dx,dy);
      return length ? [x+dx/length*1.5,y+dy/length*1.5] : [x,y];
    });
    ctx.save();
    ctx.beginPath();
    ctx.moveTo(...clip[0]);
    ctx.lineTo(...clip[1]);
    ctx.lineTo(...clip[2]);
    ctx.closePath();
    ctx.clip();
    ctx.transform(...affine);
    ctx.drawImage(image, 0, 0);
    ctx.restore();
  }
  return triangles.length;
}
