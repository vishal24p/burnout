const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const fs=require('node:fs/promises');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROMIUM||'/usr/bin/chromium',args:['--no-sandbox']});
 try{
  const page=await browser.newPage({viewport:{width:1040,height:736}});
  const config=JSON.parse(await fs.readFile('desktop/tauri.conf.json','utf8'));
  await page.route('**/ui/screens/02.html',async route=>{
   const response=await route.fetch();
   const body=(await response.text()).replace(/<style(?=[ >])/g,'<style nonce="layout-proof"');
   const csp=config.app.security.csp.match(/style-src [^;]+/)[0]+" 'nonce-layout-proof'; "+(config.app.security.csp.match(/style-src-attr [^;]+/)?.[0]||'');
   await route.fulfill({response,body,headers:{...response.headers(),'content-type':'text/html; charset=utf-8','content-security-policy':csp}});
  });
  await page.addInitScript(()=>{window.__TAURI_INTERNALS__={invoke:async()=>({setup:true,sourceAvailable:true,usage:{projects:{},pending:[]}})}});
  await page.goto('http://127.0.0.1:8394/ui/screens/02.html');
  const layout=await page.locator('.window-shell').evaluate(el=>({display:getComputedStyle(el).display,bar:el.previousElementSibling.getBoundingClientRect().height,sidebar:el.querySelector('aside').getBoundingClientRect().right,main:el.querySelector('main').getBoundingClientRect().left}));
  assert.equal(layout.display,'flex','CSP must permit the original window-shell style');
  assert.equal(layout.bar,0,'the real desktop window already has a title bar');
  assert.ok(layout.main>=layout.sidebar,'main content must sit to the right of the sidebar');
  console.log('1040×736: native CSP allows sidebar layout and hides duplicate title bar');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
