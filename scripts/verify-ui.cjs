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
        if(cmd==='change'&&(args.op==='approve'||args.op==='ignore')){await new Promise(resolve=>setTimeout(resolve,300));localStorage.setItem('chosenPath',args.path);localStorage.setItem('chosenOp',args.op);localStorage.setItem('approved','1');return null}
        return {setup:true,sourceAvailable:!location.search.includes('missing'),usage:{pending:allowed?[]:['C:/fixture/Other Project',path],projects:allowed?{[path]:[
          {id:'test-1234',timestamp:new Date().toISOString(),usage:[{model:'fixture-model',effort:'high',tokens:19240}],partial:false},
          {id:'undated-1',timestamp:'',usage:[{model:'undated-model',effort:'medium',tokens:5000}],partial:true},
          {id:'invalid-1',timestamp:'2026-02-30T12:00:00Z',usage:[{model:'fixture-model',effort:'high',tokens:3000}],partial:false},
          {id:'garbage-1',timestamp:'2026-01-01T12:00garbage',usage:[{model:'fixture-model',effort:'high',tokens:2000}],partial:false},
          {id:'seconds-1',timestamp:'2026-01-01T12:00:99Z',usage:[{model:'fixture-model',effort:'high',tokens:1000}],partial:false},
        ]}:{}}};
      }};
    });
    await live.goto(origin+'/ui/screens/02.html',{waitUntil:'domcontentloaded'});
    await live.getByRole('button',{name:'Review monitoring'}).first().click();
    await live.locator('#approval-close').click();
    await live.getByRole('button',{name:'Review monitoring'}).last().click();
    const approvedNavigation = live.waitForEvent('framenavigated', frame => frame === live.mainFrame());
    await live.locator('#approval-approve').click({noWaitAfter:true});
    assert.equal(await live.locator('#approval-ignore').isDisabled(),true);
    await approvedNavigation;
    assert.equal(await live.evaluate(() => localStorage.getItem('chosenPath')), 'C:/fixture/My Project');
    assert.equal(await live.evaluate(() => localStorage.getItem('chosenOp')), 'approve');
    const projectRow = live.getByRole('link',{name:/My Project/});
    await projectRow.waitFor();
    const undated = live.getByRole('heading',{name:'Sessions with unknown date'}).locator('..');
    assert.match(await undated.textContent(), /undated-/);
    assert.match(await undated.textContent(), /invalid-/);
    assert.match(await undated.textContent(), /garbage-/);
    assert.match(await undated.textContent(), /seconds-/);
    assert.match(await undated.textContent(), /Excluded from date-range totals/);
    const unknownSession = undated.locator('details').filter({hasText:'undated-'});
    await unknownSession.locator('summary').click();
    assert.match(await unknownSession.textContent(), /Partial telemetry/);
    assert.equal(await unknownSession.getByText(/undated-model · medium · 5K/).isVisible(), true);
    assert.equal(await projectRow.locator('[data-val="sessions"]').textContent(), '1');
    for (const width of [1534, 820]) {
      await live.setViewportSize({width,height:800});
      const metrics = await projectRow.evaluate(row => {
        const main = row.closest('main');
        const head = main.querySelector('#content > .project-row.head');
        return {
          columns: row.children.length, headers: head?.children.length,
          aligned: head && [...row.children].slice(1).every((cell,i) =>
            Math.abs(cell.getBoundingClientRect().right - head.children[i+1].getBoundingClientRect().right) < 1),
          singleLine: [...row.children].every(cell => Math.abs(cell.getBoundingClientRect().top + cell.clientHeight/2 - (row.getBoundingClientRect().top + row.clientHeight/2)) < 2),
          height: row.clientHeight,
        };
      });
      assert.deepEqual(metrics,{columns:4,headers:4,aligned:true,singleLine:true,height:60},'live Project rows use the four aligned columns of the Doop reference');
    }
    await live.getByRole('searchbox',{name:/search projects/i}).fill('not-matching');
    await live.getByText('No matching projects',{exact:true}).waitFor();
    assert.equal(await projectRow.count(),0);
    await live.getByRole('searchbox',{name:/search projects/i}).fill('');
    await projectRow.click();
    await live.waitForURL(/03\.html\?project=/);
    await live.locator(".fold-model").filter({hasText:"fixture-model"}).waitFor();
    assert.equal(await live.getByText('Improve extraction pipeline',{exact:true}).count(),0);
    await live.getByRole('link',{name:'Overview'}).click();
    await live.getByText('Current account limits unavailable. Check Codex sign-in and try again.').waitFor();
    assert.equal(await live.getByText('5-hour window',{exact:true}).count(),0);
    for (const missing of [false,true]){
      await live.goto(origin+'/ui/screens/06.html'+(missing?'?missing':''));
      const section = live.getByRole('region',{name:'Data sources'});
      const row = section.locator('.panel > .setting');
      const choose = row.getByRole('button',{name:'Choose folder',exact:true});
      await choose.waitFor({timeout:3000});
      assert.equal(await row.getByText('Windows Codex',{exact:true}).isVisible(),true);
      assert.equal(await row.getByText('Unavailable',{exact:true}).isVisible(),missing);
      assert.equal(await row.getByRole('button',{name:'Retry',exact:true}).isVisible(),missing);
      assert.equal(await live.getByText(/SQLite/).count(),0,'do not claim a database that is not used');
    }
    assert.deepEqual(errors,[]);
    console.log('Live UI with test IPC: approval, real project data, and unknown allowance passed.');
    await live.evaluate(() => localStorage.clear());
    await live.goto(origin+'/ui/screens/02.html');
    await live.getByRole('button',{name:'Review monitoring'}).first().click();
    await live.locator('#approval-close').click();
    await live.getByRole('button',{name:'Review monitoring'}).last().click();
    const ignoredNavigation = live.waitForEvent('framenavigated', frame => frame === live.mainFrame());
    await live.locator('#approval-ignore').click();
    await ignoredNavigation;
    assert.equal(await live.evaluate(() => localStorage.getItem('chosenPath')), 'C:/fixture/My Project');
    assert.equal(await live.evaluate(() => localStorage.getItem('chosenOp')), 'ignore');
  } finally {await browser.close();}
})().catch(e=>{console.error(e);process.exitCode=1});
