const assert = require('node:assert/strict');
const { chromium } = require('playwright');
const origin=process.env.BURNOUT_FIXTURE_URL || 'http://127.0.0.1:8394';
(async() => {
  const browser=await chromium.launch({executablePath:process.env.CHROMIUM || '/usr/bin/chromium',args:['--no-sandbox']});
  try {
    const page=await browser.newPage({viewport:{width:1280,height:800}});
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    await page.goto(origin+'/ui/', {waitUntil:'domcontentloaded'});
    await page.waitForURL('**/02.html');
    const approval=page.locator('#project-approval-dialog');
    if(await approval.isVisible()) await page.locator('#approval-close').click();
    await page.getByRole('searchbox',{name:/search projects/i}).fill('paper');
    await page.locator('a.project-row').filter({hasText:'Paperroom'}).click();
    await page.waitForURL('**/03.html');
    await page.getByRole('button',{name:'First session'}).click();
    assert.notEqual(await page.locator('#full-session-title').textContent(),'All sessions');
    await page.getByRole('link',{name:'Overview'}).click();
    await page.waitForURL('**/01.html');
    await page.locator('#date-trigger').click();
    assert.equal(await page.locator('#date-pop').isVisible(),true);
    await page.locator('#date-cancel').click();
    assert.equal(await page.locator('#date-pop').isVisible(),false);
    await page.getByRole('link',{name:'Settings'}).click();
    await page.getByRole('button',{name:'Manage data'}).click();
    await page.waitForURL('**/24.html');
    await page.getByRole('button',{name:'Cancel'}).click();
    await page.waitForURL('**/06.html');
    assert.deepEqual(errors,[]);
    console.log('Demo: navigation, search, session stepper, date picker, and history confirmation passed.');

    const live=await browser.newPage({viewport:{width:1280,height:800}});
    live.on('pageerror',e=>errors.push(e.message));
    await live.addInitScript(()=>{
      window.__TAURI_INTERNALS__={invoke:async (cmd,args)=>{
        const path='C:/fixture/My Project', allowed=localStorage.getItem('approved')==='1';
        if(cmd==='change'&&args.op==='approve'){localStorage.setItem('approved','1');return null}
        return {setup:true,sourceAvailable:true,usage:{pending:allowed?[]:[path],projects:allowed?{[path]:[
          {id:'test-1234',timestamp:new Date().toISOString(),usage:[{model:'fixture-model',effort:'high',tokens:19240}],partial:false},
        ]}:{}}};
      }};
    });
    await live.goto(origin+'/ui/screens/02.html',{waitUntil:'domcontentloaded'});
    await live.getByRole('button',{name:'Review monitoring'}).click();
    await live.locator('#approval-approve').click();
    await live.getByRole('link',{name:/My Project/}).click();
    await live.waitForURL(/03\.html\?project=/);
    await live.locator(".fold-model").filter({hasText:"fixture-model"}).waitFor();
    assert.equal(await live.getByText('Improve extraction pipeline',{exact:true}).count(),0);
    await live.getByRole('link',{name:'Overview'}).click();
    await live.getByText('Account allowance is not available from this local index.').waitFor();
    assert.equal(await live.getByText('5-hour window',{exact:true}).count(),0);
    assert.deepEqual(errors,[]);
    console.log('Live UI with test IPC: approval, real project data, and unknown allowance passed.');
  } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1});
