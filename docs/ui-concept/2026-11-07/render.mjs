// Render and inspect the design artifact through an isolated headless Chrome.
// No npm dependencies. Start headless Chrome with --remote-debugging-port=0 and pass its --user-data-dir as the argument.
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const dir = path.dirname(fileURLToPath(import.meta.url));
const profile = process.argv[2] || '/private/tmp/ergr-interface-concept-cdp';
const [port] = (await fs.readFile(path.join(profile, 'DevToolsActivePort'), 'utf8')).trim().split('\n');
const targets = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const target = targets.find(t => t.type === 'page');
if (!target) throw new Error('No isolated Chrome page found.');
const ws = new WebSocket(target.webSocketDebuggerUrl);
await new Promise((resolve, reject) => { ws.onopen = resolve; ws.onerror = reject; });
let nextId = 0;
const pending = new Map();
const errors = [];
ws.onmessage = e => {
  const m = JSON.parse(e.data);
  if (m.method === 'Runtime.exceptionThrown') errors.push(m.params.exceptionDetails.text);
  if (m.id && pending.has(m.id)) {
    const { resolve, reject, timer } = pending.get(m.id);
    pending.delete(m.id);
    clearTimeout(timer);
    m.error ? reject(new Error(JSON.stringify(m.error))) : resolve(m.result);
  }
};
function send(method, params = {}) {
  const id = ++nextId;
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => { pending.delete(id); reject(new Error(`CDP timeout: ${method}`)); }, 20000);
    pending.set(id, { resolve, reject, timer });
    ws.send(JSON.stringify({ id, method, params }));
  });
}
async function evaluate(expression) {
  const result = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true });
  if (result.exceptionDetails) throw new Error(JSON.stringify(result.exceptionDetails));
  return result.result.value;
}
async function navigate(query = '', width = 1400, height = 840) {
  await send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: 2, mobile: false });
  await send('Page.navigate', { url: pathToFileURL(path.join(dir, 'index.html')).href + query });
  for (let i = 0; i < 100; i++) {
    if (await evaluate('Boolean(window.concept && document.readyState === "complete")')) break;
    if (i === 99) throw new Error('Concept did not load.');
    await new Promise(r => setTimeout(r, 50));
  }
  await evaluate('document.fonts.ready.then(() => new Promise(r => requestAnimationFrame(() => requestAnimationFrame(r))))');
}
function assert(ok, reason) { if (!ok) throw new Error(reason); }
await send('Page.enable');
await send('Runtime.enable');
await navigate('?snapshot=front');
const checks = [];
checks.push(await evaluate(`(() => {
  const knobs = document.querySelectorAll('[data-param]').length;
  const switches = document.querySelectorAll('[data-action^="toggle:"]').length;
  const matrixCells = document.querySelectorAll('[data-route]').length;
  return {check:'front controls', knobs, switches, matrixCells, pass:knobs===23 && switches===5 && matrixCells===15};
})()`));
checks.push(await evaluate(`(() => {
  const p = window.concept.state.parameters.material;
  const before = p.value;
  document.querySelector('[data-param="material"]').dispatchEvent(new KeyboardEvent('keydown',{key:'ArrowUp',bubbles:true}));
  const changed = window.concept.state.parameters.material.value > before;
  document.querySelector('[data-param="material"]').dispatchEvent(new KeyboardEvent('keydown',{key:'End',bubbles:true}));
  return {check:'parameter keyboard input and bounds', pass:changed && window.concept.state.parameters.material.value===1};
})()`));
checks.push(await evaluate(`(() => {
  document.querySelector('[data-action="freeze"]').dispatchEvent(new MouseEvent('click',{bubbles:true}));
  const freezeIndependent = window.concept.state.freeze && !window.concept.state.hold;
  document.querySelector('[data-action="hold"]').dispatchEvent(new MouseEvent('click',{bubbles:true}));
  return {check:'freeze and monitor hold are independent',pass:freezeIndependent && window.concept.state.freeze && window.concept.state.hold};
})()`));
checks.push(await evaluate(`(() => {
  const key='OSC:OUT';
  document.querySelector('[data-route="'+key+'"]').dispatchEvent(new MouseEvent('click',{bubbles:true}));
  const front = window.concept.state.routes.includes(key);
  document.querySelector('[data-action="view:patch"]').dispatchEvent(new MouseEvent('click',{bubbles:true}));
  const synchronized = [...document.querySelectorAll('[data-route="'+key+'"][aria-pressed]')].every(e=>e.getAttribute('aria-pressed')==='true');
  document.querySelector('[data-route="'+key+'"]').dispatchEvent(new MouseEvent('click',{bubbles:true}));
  const removed = !window.concept.state.routes.includes(key);
  document.querySelector('[data-src="OSC"]').dispatchEvent(new MouseEvent('click',{bubbles:true}));
  document.querySelector('[data-dst="MEM"]').dispatchEvent(new MouseEvent('click',{bubbles:true}));
  return {check:'front matrix, patch matrix, cable and sockets share routing',pass:front && synchronized && removed && window.concept.state.routes.includes('OSC:MEM')};
})()`));
for (const check of checks) assert(check.pass, JSON.stringify(check));

async function inspectLayout(name) {
  const result = await evaluate(`(() => {
    const svg = document.querySelector('svg');
    const nodes = [...svg.querySelectorAll('text')].map(e=>({text:e.textContent,b:e.getBBox()})).filter(e=>e.text.trim());
    const overlaps=[];
    for(let i=0;i<nodes.length;i++)for(let j=i+1;j<nodes.length;j++){
      const a=nodes[i],b=nodes[j];
      const w=Math.min(a.b.x+a.b.width,b.b.x+b.b.width)-Math.max(a.b.x,b.b.x);
      const h=Math.min(a.b.y+a.b.height,b.b.y+b.b.height)-Math.max(a.b.y,b.b.y);
      if(w>1.5&&h>1.5)overlaps.push([a.text,b.text]);
    }
    const outside=nodes.filter(e=>e.b.x<0||e.b.y<0||e.b.x+e.b.width>1400||e.b.y+e.b.height>840).map(e=>e.text);
    return {overlaps,outside};
  })()`);
  assert(!result.overlaps.length, `${name} overlapping text: ${JSON.stringify(result.overlaps)}`);
  assert(!result.outside.length, `${name} clipped text: ${JSON.stringify(result.outside)}`);
  return {check:`${name} text geometry`,pass:true};
}
for (const variant of [
  {name:'instrument',query:'?snapshot=front',w:1400,h:840},
  {name:'patchbay',query:'?snapshot=patch',w:1400,h:840},
  {name:'graphite',query:'?snapshot=front&theme=graphite',w:1400,h:840},
  {name:'compact',query:'?snapshot=front&zoom=90',w:1260,h:756},
]) {
  await navigate(variant.query,variant.w,variant.h);
  checks.push(await inspectLayout(variant.name));
  const svg = await evaluate('document.querySelector("svg").outerHTML');
  await fs.writeFile(path.join(dir,variant.name+'.svg'),svg);
  const {data} = await send('Page.captureScreenshot',{format:'png',captureBeyondViewport:false});
  await fs.writeFile(path.join(dir,variant.name+'.png'),Buffer.from(data,'base64'));
}
assert(!errors.length,`Browser exceptions: ${errors.join(', ')}`);
const report = {date:'2026-11-07',scope:'Design prototype only; no plugin or audio validation',checks,browserExceptions:errors};
await fs.writeFile(path.join(dir,'verification.json'),JSON.stringify(report,null,2)+'\n');
console.log(JSON.stringify(report,null,2));
await send('Browser.close');
ws.close();
