const assert = require('node:assert/strict');
const fs = require('node:fs');
const vm = require('node:vm');
const source = fs.readFileSync('ui/app.js', 'utf8');
function boot(invoke, page = '02', search = '') {
  const classes = new Set();
  const output = { children: [] };
  const root = { classList: { add: x => classes.add(x), remove: x => classes.delete(x), toggle() {} } };
  const handlers = {};
  const document = {
    documentElement: root,
    head: { append() {} },
    createElement: () => ({ setAttribute() {}, textContent: '' }),
    querySelector: s => s === 'main' ? { replaceChildren: n => output.children = [n] } : null,
    addEventListener(type, handler) { (handlers[type] ||= []).push(handler); },
  };
  const window = { __TAURI_INTERNALS__: invoke && { invoke }, burnoutRoutes: {demo: '28'}, addEventListener() {} };
  const location = { pathname: `/screens/${page}.html`, href: `https://app/screens/${page}.html${search}`, search, assign(url) { this.destination = url; } };
  const context = {window, document, location, URLSearchParams, URL, localStorage: {getItem() {}}, AbortController, console};
  vm.runInNewContext(source, context);
  return {app: window.burnout, classes, output, handlers, location, document};
}
(async () => {
  let resolve;
  const pending = new Promise(r => resolve = r);
  const live = boot(() => pending);
  assert(live.classes.has('burnout-loading'));
  const setup = live.app.setup({view: 'Projects'});
  assert(live.classes.has('burnout-loading'), 'sample hidden while snapshot pending');
  resolve({usage: {projects: {'C:/real': []}, pending: []}});
  const data = await setup;
  assert.equal(data.projects[0].name, 'real');
  assert(live.classes.has('burnout-loading'), 'sample hidden until rendering finishes');
  live.app.ready();
  assert(!live.classes.has('burnout-loading'));
  const emptyView = boot(async () => ({usage: {projects: {}, pending: []}}));
  await emptyView.app.setup({view: 'Projects'});
  const emptyMessage = {}, placeholder = {}, heading = {};
  const search = {value: ''};
  const list = {querySelector(selector) { return selector === 'a.project-row' ? {cloneNode: () => ({})} : selector === '#project-empty' ? emptyMessage : placeholder; }, replaceChildren(...nodes) { this.nodes = nodes; }};
  emptyView.document.querySelector = selector => ({'#content > .project-list': list, '#search-projects': search, '#content > .project-row.head': heading}[selector] || null);
  emptyView.app.directory([], () => [], () => [], () => [], () => '');
  assert.equal(placeholder.hidden, false);
  assert.equal(emptyMessage.hidden, true);
  assert.equal(heading.hidden, true);
  search.value = 'nothing';
  emptyView.app.directory([], () => [], () => [], () => [], () => '');
  assert.equal(placeholder.hidden, true);
  assert.equal(emptyMessage.hidden, false);
  assert.equal(emptyMessage.textContent, 'No matching projects');
  const failed = boot(() => Promise.reject('snapshot failed'));
  await assert.rejects(failed.app.setup({view: 'Projects'}));
  assert(!failed.classes.has('burnout-loading'));
  assert.match(failed.output.children[0].textContent, /snapshot failed/);
  const preview = boot(null);
  assert(!preview.classes.has('burnout-loading'));
  const demo = {view: 'Projects'};
  assert.equal(await preview.app.setup(demo), demo);
  const desktopDemo = boot(async () => ({usage: {projects: {}, pending: []}}), '02', '?demo');
  assert.equal(desktopDemo.app.live, true);
  assert(desktopDemo.classes.has('burnout-loading'));
  for (const failure of [false, true]) {
    const calls = [];
    const history = boot(async (cmd, args) => { calls.push([cmd, args]); if (failure) throw Error('cannot clear'); }, '24');
    const button = {disabled: false};
    const event = {target: {closest: selector => selector === '#delete-action' ? button : null}, preventDefault() {}, stopImmediatePropagation() {}};
    await history.handlers.click[0](event);
    assert.equal(calls[0][0], 'change');
    assert.equal(calls[0][1].op, 'forget');
    if (failure) {
      assert.equal(history.location.destination, undefined);
      assert.match(history.output.children[0].textContent, /cannot clear/);
    } else assert.match(String(history.location.destination), /40\.html$/);
  }
  const guarded = boot(async () => null);
  const target = {dataset: {doopAction:'navigate:demo'}, textContent:'Demo'};
  await guarded.handlers.click[0]({target: {closest: selector => selector === '[data-doop-action]' ? target : null}, preventDefault() {}});
  assert.equal(guarded.location.destination, undefined);
  for (const id of ['01','02','03','04','05','07','08','09','10']) {
    assert.match(fs.readFileSync(`ui/screens/${id}.html`, 'utf8'), /burnout\.ready\(\)/);
  }
  const successPage = fs.readFileSync('ui/screens/40.html', 'utf8');
  assert.match(successPage, /if\(window\.burnout\.live\)document\.getElementById\("history-preview-note"\)\.remove\(\)/);
  console.log('Loading guard: delayed, live, error and preview checks passed.');
})().catch(error => { console.error(error); process.exitCode = 1; });
