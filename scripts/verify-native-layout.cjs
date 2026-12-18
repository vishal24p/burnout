const assert=require('node:assert/strict');
const {chromium}=require('playwright');
const fs=require('node:fs/promises');
(async()=>{
 const browser=await chromium.launch({executablePath:process.env.CHROMIUM||'/usr/bin/chromium',args:['--no-sandbox']});
 try{
  const page=await browser.newPage({viewport:{width:1040,height:736}});
  page.setDefaultTimeout(5000);
  const config=JSON.parse(await fs.readFile('desktop/tauri.conf.json','utf8'));
  await page.route('**/ui/screens/02.html',async route=>{
   const response=await route.fetch();
   const body=(await response.text()).replace(/<style(?=[ >])/g,'<style nonce="layout-proof"');
   const csp=config.app.security.csp.match(/style-src [^;]+/)[0]+" 'nonce-layout-proof'; "+(config.app.security.csp.match(/style-src-attr [^;]+/)?.[0]||'');
   await route.fulfill({response,body,headers:{...response.headers(),'content-type':'text/html; charset=utf-8','content-security-policy':csp}});
  });
  let windowConfig=config.app.windows.find(w=>w.label==='main');
  await page.addInitScript(()=>{
    window.__windowActions=[];
    let maximized=false;
    window.__TAURI_INTERNALS__={invoke:async(op,args)=>{
      if(op==='profile_name'){
        if(args?.name != null) {
          if(args.name==='Reject Save') throw new Error('Test write failure');
          localStorage.setItem('test.profile', args.name.trim());
        }
        return localStorage.getItem('test.profile');
      }
      return {setup:localStorage.getItem('test.setup')==='true',sourceAvailable:true,usage:{projects:{},pending:localStorage.getItem('test.pending')==='1'?['C:/fixture/Pending']:[]}};
    }};
    window.__TAURI__={app:{getVersion:async()=>'9.8.7'},window:{getCurrentWindow:()=>({
      isMaximized:async()=>maximized,
      minimize:async()=>window.__windowActions.push('minimize'),
      toggleMaximize:async()=>{maximized=!maximized;window.__windowActions.push(maximized?'maximize':'restore')},
      close:async()=>window.__windowActions.push('close'),
    })}};
  });
  await page.goto('http://127.0.0.1:8394/ui/screens/21.html');
  const name = page.locator('main').getByRole('textbox',{name:'Your name',exact:true});
  await name.waitFor({timeout:2500});
  await page.getByRole('button',{name:'Start monitoring',exact:true}).click();
  assert.equal(new URL(page.url()).pathname.endsWith('/21.html'), true, 'new profiles cannot skip name entry by accident');
  await name.fill('Reject Save');
  await name.press('Enter');
  await page.locator('main').getByRole('alert').getByText(/could not save/i).waitFor();
  await name.fill('  வி · Vishal  ');
  await name.press('Enter');
  await page.locator('main').getByText('Name saved.',{exact:true}).waitFor();
  await page.evaluate(()=>localStorage.setItem('test.setup','true'));
  await page.goto('http://127.0.0.1:8394/ui/screens/02.html');
  const layout=await page.locator('.window-shell').evaluate(el=>({display:getComputedStyle(el).display,bar:el.previousElementSibling.getBoundingClientRect().height,sidebar:el.querySelector('aside').getBoundingClientRect().right,main:el.querySelector('main').getBoundingClientRect().left}));
  assert.equal(layout.display,'flex','CSP must permit the original window-shell style');
  const outer = await page.locator('.window-shell').evaluate(el => {
    const css = getComputedStyle(el);
    return [css.paddingTop,css.paddingLeft,css.paddingRight,css.paddingBottom,css.gap];
  });
  assert.deepEqual(outer.slice(1,4),['0px','0px','0px'],'desktop stays flush on the outer sides and bottom');
  assert.equal(layout.bar,0,'the reference chrome must replace the old mock title bar');
  assert.ok(layout.main>=layout.sidebar,'main content must sit to the right of the sidebar');
  const controls=page.locator('.window-shell > .burnout-titlebar');
  assert.equal(await controls.count(),1,'the controls belong to the workspace shell, not a separate strip');
  const chrome=await controls.evaluate(el=>{
    const shell=el.parentElement, sidebar=shell.querySelector('aside'), main=shell.querySelector('main');
    const h=el.getBoundingClientRect(), m=main.getBoundingClientRect();
    const control=el.querySelector('[data-window-action="close"]').getBoundingClientRect();
    return {
      shared:getComputedStyle(el).backgroundColor==='rgba(0, 0, 0, 0)' && getComputedStyle(sidebar).backgroundColor==='rgba(0, 0, 0, 0)',
      divider:getComputedStyle(el).borderBottomWidth,
      aligned:m.top===h.bottom && control.right===innerWidth,
      rounded:parseFloat(getComputedStyle(main).borderTopLeftRadius)>0,
      bottom:m.bottom===innerHeight,
    };
  });
  assert.deepEqual(chrome,{shared:true,divider:'0px',aligned:true,rounded:true,bottom:true});
  assert.equal(await controls.count(),1,'one custom titlebar must be present');
  assert.equal(await controls.getByText('v9.8.7',{exact:true}).count(),0,'the toolbar must not show the version');
  assert.equal(windowConfig.decorations,false,'Windows titlebar must be disabled');
  assert.ok(await controls.locator('[data-tauri-drag-region]').isVisible());
  assert.equal(await controls.locator('[data-tauri-drag-region] button').count(),0);
  await controls.getByRole('button',{name:'Minimize',exact:true}).click();
  await controls.getByRole('button',{name:'Maximize',exact:true}).click();
  await controls.getByRole('button',{name:'Restore',exact:true}).click();
  await controls.getByRole('button',{name:'Close',exact:true}).click();
  assert.deepEqual(await page.evaluate(()=>window.__windowActions),['minimize','maximize','restore','close']);
  const sidebar=page.getByRole('complementary',{name:'Sidebar'});
  const toggle=page.getByRole('button',{name:'Collapse sidebar',exact:true});
  const bounds=async locator=>locator.boundingBox();
  assert.equal((await bounds(controls)).height,49);
  assert.equal((await bounds(sidebar)).width,217);
  const toggleBounds=await bounds(toggle);
  assert.equal(toggleBounds.x+toggleBounds.width/2,30.5);
  assert.equal((await bounds(controls.getByRole('button',{name:'Close',exact:true}))).width,46);
  assert.equal(await controls.locator('img').count(),0,'the header has no duplicate logo');
  assert.equal(await controls.getByText('Burnout',{exact:true}).count(),0,'the header has no wordmark');
  assert.equal(await sidebar.getByRole('button',{name:/Theme:/}).count(),0);
  const logo=sidebar.getByRole('img',{name:'Burnout logo'});
  assert.equal((await bounds(logo)).width,40);
  const darkLogo = await logo.screenshot();
  assert.equal(await toggle.locator('use').getAttribute('href'),'../assets/lucide.svg#panel-left');
  const account=controls.getByRole('button',{name:'Account',exact:true});
  const accountBounds=await bounds(account);
  assert.ok(accountBounds.x>toggleBounds.x+toggleBounds.width && accountBounds.x<75);
  assert.equal(await sidebar.getByRole('link',{name:'Settings',exact:true}).isVisible(),false);
  await account.hover();
  await controls.getByRole('tooltip',{name:'வி · Vishal',exact:true}).waitFor();
  await account.press('Enter');
  const profile=page.getByRole('region',{name:'Account'});
  await profile.getByText('வி · Vishal',{exact:true}).waitFor();
  const edit=profile.getByRole('button',{name:'Edit name',exact:true});
  const nameBox=profile.getByRole('textbox',{name:'Your name',exact:true});
  assert.equal(await nameBox.isVisible(),false,'do not show a second name form in read mode');
  const nameRect=await bounds(profile.getByText('வி · Vishal',{exact:true}));
  const editRect=await bounds(edit);
  assert.ok(editRect.x>=nameRect.x+nameRect.width-1 && editRect.x-nameRect.x-nameRect.width<16);
  await edit.press('Enter');
  assert.equal(await nameBox.evaluate(input=>input===document.activeElement),true);
  await nameBox.fill('Unsaved value');
  await nameBox.press('Escape');
  await profile.getByText('வி · Vishal',{exact:true}).waitFor();
  assert.equal(await profile.isVisible(),true,'first Escape cancels the editor rather than closing the account');
  assert.equal(await nameBox.isVisible(),false);
  await edit.click();
  await nameBox.fill('Vishal P.');
  await profile.getByRole('button',{name:'Save name',exact:true}).click();
  await profile.getByText('Vishal P.',{exact:true}).waitFor();
  assert.equal(await nameBox.isVisible(),false);
  await page.keyboard.press('Escape');
  assert.equal(await profile.isVisible(),false);
  const theme=controls.getByRole('button',{name:/Theme:/});
  const bell=controls.getByRole('button',{name:'Notifications',exact:true});
  const notifications=page.getByRole('region',{name:'Notifications',exact:true});
  assert.ok((await bounds(bell)).x>(await bounds(theme)).x);
  assert.ok((await bounds(bell)).x<(await bounds(controls.getByRole('button',{name:'Minimize',exact:true}))).x);
  await bell.press('Enter');
  await notifications.getByText("You're all caught up!",{exact:true}).waitFor();
  assert.equal(await notifications.getByRole('link',{name:'Review projects',exact:true}).isVisible(),false);
  assert.ok((await bounds(notifications)).y>=(await bounds(controls)).height);
  await page.keyboard.press('Escape');
  assert.equal(await notifications.isVisible(),false);
  await page.evaluate(()=>localStorage.setItem('test.pending','1'));
  await bell.click();
  await notifications.getByText('1 project needs approval',{exact:true}).waitFor();
  await notifications.getByRole('link',{name:'Review projects',exact:true}).waitFor();
  await account.click();
  assert.equal(await notifications.isVisible(),false);
  await page.keyboard.press('Escape');
  await page.evaluate(()=>localStorage.removeItem('test.pending'));

  await theme.press('Enter');
  const menu=controls.getByRole('menu',{name:'Choose theme'});
  await menu.waitFor();
  assert.ok((await bounds(menu)).y >= (await bounds(controls)).height);
  await menu.getByRole('menuitemradio',{name:'Light',exact:true}).click();
  assert.equal(await page.locator('html').getAttribute('data-theme'),'light');
  await page.waitForFunction(()=>{const img=document.querySelector('img[alt="Burnout logo"]');return img.complete && img.naturalWidth>0 && img.currentSrc.endsWith('/burnout-logo-light.svg');});
  assert.notDeepEqual(await logo.screenshot(),darkLogo,'theme changes the logo pixels');
  assert.equal((await bounds(logo)).width,40);
  await theme.click();
  await menu.getByRole('menuitemradio',{name:'Dark',exact:true}).click();
  assert.equal(await page.locator('html').getAttribute('data-theme'),'dark');
  await page.waitForFunction(()=>!document.querySelector('img[alt="Burnout logo"]').currentSrc.endsWith('/burnout-logo-light.svg'));
  const primaryIcon=sidebar.getByRole('link',{name:'Overview'}).locator('svg');
  const center=async locator=>{
    const b=await bounds(locator);
    return [b.x+b.width/2,b.y+b.height/2];
  };
  assert.deepEqual(await center(primaryIcon),[30.5,138]);
  await toggle.press('Enter');
  const expand=page.getByRole('button',{name:'Expand sidebar',exact:true});
  assert.equal(await expand.getAttribute('aria-expanded'),'false');
  assert.equal((await bounds(sidebar)).width,61);
  assert.deepEqual(await center(primaryIcon),[30.5,138]);
  await sidebar.getByRole('link',{name:'Projects',exact:true}).waitFor();
  assert.equal(await sidebar.getByText('Projects',{exact:true}).isVisible(),false);
  assert.equal((await bounds(logo)).width,40,'the flame stays the same size in the icon rail');
  await theme.click();
  await menu.waitFor();
  await page.keyboard.press('Escape');
  await page.reload();
  assert.equal((await bounds(sidebar)).width,61);
  await expand.click();
  assert.equal((await bounds(sidebar)).width,217);
  await account.click();
  await profile.getByText('Vishal P.',{exact:true}).waitFor();
  await profile.getByRole('link',{name:'Settings',exact:true}).click();
  await page.locator('main').getByText('v9.8.7',{exact:true}).waitFor({timeout:2500});
  assert.equal(await controls.getByText('v9.8.7',{exact:true}).count(),0);
  // This original template did not ship a theme-menu controller.
  await page.goto('http://127.0.0.1:8394/ui/screens/11.html?demo');
  await controls.getByRole('button',{name:/Theme:/}).click();
  await controls.getByRole('menu',{name:'Choose theme'}).waitFor();
  // Reproduce the recording geometry: a wide Overview with the sidebar collapsed
  // and no content to scroll. The document must not take the gesture at the edge.
  await page.setViewportSize({width:1534,height:818});
  await page.goto('http://127.0.0.1:8394/ui/screens/01.html?demo');
  await page.getByRole('button',{name:'Collapse sidebar',exact:true}).click();
  const main=page.locator('.window-shell > main');
  const boundaries=await page.evaluate(()=>{
    const root=document.documentElement;
    const main=document.querySelector('.window-shell > main');
    return [getComputedStyle(root).overflowY,getComputedStyle(root).overscrollBehaviorY,
            getComputedStyle(main).overscrollBehaviorY,main.scrollHeight-main.clientHeight];
  });
  assert.deepEqual(boundaries,['clip','none','none',0],'the desktop document and non-scrolling Overview must not bounce');
  await page.mouse.move(760,420);
  await page.mouse.wheel(0,1200);
  await page.mouse.wheel(0,-1200);
  assert.equal(await page.evaluate(()=>scrollY),0);
  assert.equal((await bounds(controls)).y,0);
  // Real content is still reachable at the minimum supported window height.
  await page.setViewportSize({width:820,height:480});
  await page.goto('http://127.0.0.1:8394/ui/screens/06.html');
  await main.getByText('v9.8.7',{exact:true}).waitFor();
  await bell.click();
  await notifications.getByText("You're all caught up!",{exact:true}).waitFor();
  const compactPanel=await bounds(notifications);
  assert.ok(compactPanel.x>=0 && compactPanel.y+compactPanel.height<=480);
  await page.keyboard.press('Escape');

  await page.mouse.move(450,310);
  await page.mouse.wheel(0,1600);
  await page.waitForFunction(()=>document.querySelector('.window-shell > main').scrollTop>0);
  await page.mouse.wheel(0,1600);
  assert.equal(await page.evaluate(()=>scrollY),0);
  assert.equal((await bounds(controls)).y,0);
  assert.equal((await bounds(sidebar)).y,49);
  await page.mouse.wheel(0,-1600);
  await page.waitForFunction(()=>document.querySelector('.window-shell > main').scrollTop===0);
  const preview=await browser.newPage({viewport:{width:1040,height:736}});
  await preview.goto('http://127.0.0.1:8394/ui/screens/02.html');
  assert.equal(await preview.locator('.window-shell').evaluate(el=>getComputedStyle(el).paddingLeft),'8px');
  assert.equal(await preview.getByText('v9.8.7',{exact:true}).count(),0);
  assert.equal(await preview.locator('.burnout-titlebar').isVisible(),false,'browser preview retains the original artwork');
  assert.equal(await preview.locator('html').evaluate(el=>getComputedStyle(el).overscrollBehaviorY),'auto');
  console.log('Window layout, pinned chrome, inner scrolling, controls, and browser preview passed');
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
