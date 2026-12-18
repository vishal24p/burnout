import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { mkdtemp, mkdir, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { setTimeout as delay } from 'node:timers/promises';

const fixtures = await mkdtemp(join(tmpdir(), 'burnout-screenshot-'));
const out = resolve('desktop-screenshots');
await mkdir(out, { recursive: true });
const sessions = join(fixtures, 'sessions');
await mkdir(sessions, { recursive: true });
const samples = [
  ['Paperroom', '58e31901', 0, 'gpt-5.2', 1483100],
  ['Paperroom', '58e31902', 1, 'gpt-5.2-codex', 882938],
  ['Paperroom', '58e31903', 4, 'gpt-5.2', 423578],
  ['Faultpath', '93ec5011', 2, 'gpt-5.2-codex', 927437],
  ['Faultpath', '93ec5012', 5, 'gpt-5.2', 1172435],
];
for (const [project,id,days,model,tokens] of samples) {
  const today = new Date();
  today.setDate(today.getDate() - days);
  today.setHours(12,0,0,0);
  const timestamp = today.toISOString();
  const jsonl = [
    { type:'session_meta', timestamp, payload:{id,cwd:'C:\\Projects\\'+project,timestamp} },
    { type:'turn_context', payload:{ model, effort:'medium' } },
    { type:'event_msg', payload:{ type:'token_count', info:{ total_token_usage:{total_tokens:tokens} } } },
  ].map(v=>JSON.stringify(v)).join('\n')+'\n';
  await writeFile(join(sessions,id+'.jsonl'),jsonl);
}

const port = 9223;
const exe = resolve(process.argv[2] || 'compiled-windows/burnout-desktop.exe');
const app = spawn(exe, [], {
  env: {...process.env, CODEX_HOME:fixtures, WEBVIEW2_USER_DATA_FOLDER:join(fixtures,'webview'),
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS:'--remote-debugging-address=127.0.0.1 --remote-debugging-port='+port},
  stdio:'ignore',
});
let appError, ws;
app.on('error', error => { appError=error; });
async function until(fn, label, seconds=30) {
  const end=Date.now()+seconds*1000;
  let reason;
  while(Date.now()<end) {
    if(appError || app.exitCode!==null) throw appError || Error('Burnout exited before '+label+' ('+app.exitCode+')');
    try {const value=await fn();if(value)return value;} catch(error){reason=error;}
    await delay(200);
  }
  throw Error('Timed out waiting for '+label+(reason?': '+reason.message:''));
}
let seq=0;
const requests=new Map();
const cdp=(method,params={})=>new Promise((resolve,reject)=>{
  const id=++seq;
  const timeout=setTimeout(()=>{requests.delete(id);reject(Error('Timed out: '+method));},6000);
  requests.set(id,[resolve,reject,timeout]);
  ws.send(JSON.stringify({id,method,params}));
});
async function evalDom(expression){
  const {result,exceptionDetails}=await cdp('Runtime.evaluate',{expression,returnByValue:true,awaitPromise:true});
  if(exceptionDetails) throw Error(exceptionDetails.exception?.description || exceptionDetails.text);
  return result.value;
}
const checkText=(text)=>until(()=>evalDom('document.body.innerText.includes('+JSON.stringify(text)+')'),text);
async function click(selector, contains) {
  const expression=`(()=>{const e=[...document.querySelectorAll(${JSON.stringify(selector)})].find(x=>x.getBoundingClientRect().width>0&&(!${JSON.stringify(contains || '')}||x.textContent.includes(${JSON.stringify(contains || '')})));if(!e)return false;e.click();return true})()`;
  await until(()=>evalDom(expression),selector+(contains?' "'+contains+'"':''));
}
async function screenshot(file) {
  const window=await evalDom("({url:location.href,w:innerWidth,h:innerHeight,title:document.title})");
  assert.ok(/^https?:\/\/tauri\.localhost\//.test(window.url)||/^tauri:\/\/localhost\//.test(window.url),window.url);
  assert.ok(window.w>=820&&window.h>=480,JSON.stringify(window));
  await evalDom('document.fonts.ready.then(()=>true)');
  await delay(150);
  const capture=await cdp('Page.captureScreenshot',{format:'png',fromSurface:true,captureBeyondViewport:false});
  const png=Buffer.from(capture.data,'base64');
  assert.equal(png.readUInt32BE(0),0x89504e47);
  assert.ok(png.length>10000,'Screenshot has too little image data');
  await writeFile(join(out,file),png);
  console.log(`${file}: ${window.w}×${window.h}, ${window.url}, ${png.length} bytes`);
}
try {
  const target=await until(async()=>{
    const response=await fetch('http://127.0.0.1:'+port+'/json/list',{signal:AbortSignal.timeout(2500)});
    return (await response.json()).find(t=>t.type==='page'&&t.webSocketDebuggerUrl&&t.url.includes('tauri.localhost'));
  },'the real Burnout WebView2 window',50);
  ws=new WebSocket(target.webSocketDebuggerUrl);
  ws.addEventListener('message',({data})=>{
    const msg=JSON.parse(data);
    const pending=requests.get(msg.id);
    if(!pending)return;
    const [resolve,reject,timeout]=pending;
    clearTimeout(timeout);
    requests.delete(msg.id);
    if(msg.error)reject(Error(msg.error.message));else resolve(msg.result);
  });
  await new Promise((resolve,reject)=>{const timeout=setTimeout(()=>reject(Error('CDP handshake timed out')),5000);ws.addEventListener('open',()=>{clearTimeout(timeout);resolve()},{once:true});ws.addEventListener('error',()=>{clearTimeout(timeout);reject(Error('CDP handshake failed'))},{once:true})});
  await cdp('Page.enable');
  await checkText('Set up Burnout');
  await screenshot('01-first-launch.png');
  await click('button','Start monitoring');
  for(let i=0;i<2;i++) {
    await click('button','Review monitoring');
    const prior = await evalDom('performance.timeOrigin');
    await click('#approval-approve');
    await until(()=>evalDom('location.pathname.endsWith("02.html") && performance.timeOrigin !== '+prior+' && document.readyState !== "loading"'), 'project approval completed');
  }
  await checkText('Paperroom');
  await screenshot('02-projects.png');
  await click('a.project-row','Paperroom');
  await checkText('Usage breakdown');
  await screenshot('03-project-details.png');
  await click('a[aria-label="Overview"]');
  await checkText('Account allowance is not available from this local index.');
  await screenshot('04-overview.png');
  await click('a[aria-label="Settings"]');
  await checkText('Reading the selected Codex session folder locally.');
  await screenshot('05-settings.png');
  await writeFile(join(out,'capture-notes.txt'),
    'Captured from the running Burnout Windows EXE in its native WebView2, on a hosted Windows desktop. Fictional projects and telemetry only. This clean runner used the built-in Geist fallback where Switzer was not locally installed. The PNGs show the actual application client area, not a browser preview.\n');
} catch (error) {
  if(ws?.readyState===WebSocket.OPEN){
    try {console.error(await evalDom('location.href+"\\n"+document.body.innerText.slice(0,900)'));} catch {}
  }
  throw error;
} finally {
  if(ws?.readyState===WebSocket.OPEN)ws.close();
  app.kill();
}
