import assert from 'node:assert/strict';
const [port,url]=process.argv.slice(2);
const tabs=await fetch(`http://127.0.0.1:${port}/json/list`).then(r=>r.json());
const page=tabs.find(tab=>tab.type==='page');assert(page);
const ws=new WebSocket(page.webSocketDebuggerUrl);
await new Promise((resolve,reject)=>{ws.addEventListener('open',resolve,{once:true});ws.addEventListener('error',reject,{once:true});});
let serial=0;const pending=new Map(),consoleErrors=[];
ws.addEventListener('message',e=>{const m=JSON.parse(e.data);if(m.id){const p=pending.get(m.id);pending.delete(m.id);m.error?p.reject(Error(JSON.stringify(m.error))):p.resolve(m.result);}else if(m.method==='Runtime.consoleAPICalled' && m.params.type==='error')consoleErrors.push(...m.params.args.map(a=>a.description||a.value));});
const call=(method,params={})=>new Promise((resolve,reject)=>{const id=++serial;pending.set(id,{resolve,reject});ws.send(JSON.stringify({id,method,params}));});
try {
  await call('Page.enable');await call('Runtime.enable');await call('Page.navigate',{url});
  let state;
  for(let i=0;i<200;i++){
    const r=await call('Runtime.evaluate',{expression:'JSON.stringify(window.bhooDemo && {ready:window.bhooDemo.ready,frames:window.bhooDemo.frames,errors:window.bhooDemo.errors,component:window.bhooDemo.component})',returnByValue:true});
    state=r.result.value?JSON.parse(r.result.value):null;
    if((state?.ready && state.frames>0) || state?.errors?.length) break;
    await new Promise(resolve=>setTimeout(resolve,100));
  }
  assert(state?.ready && state.frames>0,JSON.stringify({state,consoleErrors}));
  assert.deepEqual(state.errors,[]);
  assert.equal(state.component,'android-constraint-layout');
  console.log('PASS: MotionLayout playground loads current WASM');
} finally { ws.close(); }
