const assert = require('node:assert/strict');
const {chromium} = require('playwright');
(async () => {
  const browser = await chromium.launch({executablePath: process.env.CHROMIUM, args: ['--no-sandbox']});
  try {
    for (const mode of ['real', 'partial', 'unknown', 'pending', 'empty']) {
      const page = await browser.newPage();
      const errors = [];
      page.on('pageerror', error => errors.push(error.message));
      await page.addInitScript(mode => {
        window.__TAURI_INTERNALS__ = {invoke: async cmd => {
          if (cmd === 'account_limits') return {plan:'plus', primary:{used_percent:30,window_minutes:300,resets_at:1900000000}, secondary:{used_percent:50,window_minutes:10080,resets_at:1900000000}, checked_at:1900000000};
          if (cmd !== 'snapshot') return null;
          const path = 'C:/fixture/Real Project';
          return {setup: true, paused: false, sourceAvailable: true, usage: {
            projects: ['real','partial','unknown'].includes(mode) ? {[path]: [{id:'real-123456', title:'Fix <project> & test', timestamp:new Date().toISOString(), role:'developer', partial:false, usage: mode === 'partial' ? [{model:'fixture', effort:'high', tokens:1000, estimated_credits:1},{model:'missing', effort:'high', tokens:1000, estimated_credits:null}] : [{model:'fixture', effort:'high', tokens:1000, estimated_credits: mode === 'unknown' ? null : 1.25}]}]} : {},
            pending: mode === 'pending' ? [path] : []
          }};
        }};
      }, mode);
      await page.goto('http://127.0.0.1:8396/desktop/ui-dist/index.html?screen=02');
      await page.waitForFunction(() => document.documentElement.dataset.designState && !document.documentElement.classList.contains('burnout-loading'));
      if (['real','partial','unknown'].includes(mode)) {
        const row = page.getByRole('link', {name:/Real Project/});
        assert.equal(await row.count(), 1);
        assert.equal(
          await row.locator('[data-val="credits"]').textContent(),
          mode === 'real' ? '1.25' : mode === 'partial' ? '1.00' : '—',
        );
      }
      if (mode === 'pending') {
        assert.equal(await page.getByRole('button', {name:'Review monitoring'}).count(), 0);
        const panel = page.locator('#burnout-notifications');
        assert.equal(await panel.evaluate((el) => el.matches(':popover-open')), false);
        await page.getByRole('button', { name: /^Notifications/ }).click();
        await panel.waitFor({ state: 'visible', timeout: 5000 });
        const allow = page.getByRole('button', { name: /^Allow monitoring/ });
        await allow.waitFor({ timeout: 5000 });
        assert.equal(await allow.count(), 1);
        await page.getByRole('button', { name: 'Dismiss' }).click();
        await page.waitForFunction(() => {
          const el = document.getElementById('burnout-notifications');
          return el && !el.matches(':popover-open') && getComputedStyle(el).display === 'none';
        });
      }
      if (mode === 'empty') assert.equal(await page.getByText('No monitored projects yet').isVisible(), true);
      if (mode === 'real') {
        await page.goto('http://127.0.0.1:8396/desktop/ui-dist/index.html?screen=03&project='+encodeURIComponent('C:/fixture/Real Project'));
        await page.waitForFunction(() => document.documentElement.dataset.designState && !document.documentElement.classList.contains('burnout-loading'));
        await page.getByText('Fix <project> & test', {exact:true}).first().click();
        assert.equal(await page.locator('#full-session-title').textContent(), 'Fix <project> & test');
        assert.equal(await page.locator('project').count(), 0);
        await page.goto('http://127.0.0.1:8396/desktop/ui-dist/index.html?screen=01');
        await page.waitForFunction(() => document.documentElement.dataset.designState && !document.documentElement.classList.contains('burnout-loading'));
        await page.getByRole('meter', {name:'5-hour window allowance remaining'}).waitFor();
        assert.equal(await page.getByRole('meter', {name:'Weekly window allowance remaining'}).getAttribute('aria-valuenow'), '50');
        const bar = page.locator('.chartbar').last();
        await bar.hover();
        assert.equal(await page.locator('#chart-tip .tip-row').first().isVisible(), false, 'token chart must not label tokens as credits');
      }
      assert.deepEqual(errors, [], mode);
      await page.close();
    }
    console.log('Desktop Projects browser: real, pending and empty passed.');
  } finally { await browser.close(); }
})().catch(error => {console.error(error); process.exitCode = 1;});
