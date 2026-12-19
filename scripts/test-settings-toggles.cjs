const { chromium } = require('playwright');
const assert = require('node:assert/strict');
(async () => {
 const browser = await chromium.launch({executablePath:process.env.CHROMIUM,args:['--no-sandbox']});
 try {
  const page = await browser.newPage();
  await page.addInitScript(() => { window.ops=[]; window.__TAURI_INTERNALS__={invoke:async (cmd,args)=>{if(cmd==='change'){window.ops.push(args.op);return null} if(cmd==='snapshot')return {setup:true,paused:false,sourceAvailable:true,startWithWindows:false,keepInTray:false,notificationsEnabled:false,autoTrackProjects:false,usage:{projects:{},pending:[]}};return null}} });
  await page.goto('http://127.0.0.1:8396/desktop/ui-dist/index.html?screen=06');
  const detection=page.getByRole('switch',{name:'Project detection'});
  await detection.waitFor(); await page.waitForFunction(()=>!document.querySelector('[aria-label="Project detection"]').disabled);
  assert.equal(await detection.getAttribute('aria-checked'),'true');
  await detection.click(); await page.waitForFunction(()=>window.ops.includes('auto-track-on'));
  assert.equal(await detection.getAttribute('aria-checked'),'false');
  await detection.click(); await page.waitForFunction(()=>window.ops.includes('auto-track-off'));
  assert.equal(await detection.getAttribute('aria-checked'),'true');
  console.log('Project detection toggle browser test passed.');
 } finally {await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1});
