const assert = require('node:assert/strict');
const vm = require('node:vm');
const fs = require('node:fs');
let notice;
const main = {
  querySelector: () => notice,
  prepend: node => { notice = node; },
};
const document = {
  querySelector: () => main,
  createElement: () => ({ style: {}, setAttribute() {}, remove() { notice = null; } }),
};
const window = {};
vm.runInNewContext(fs.readFileSync('frontend/src/controls/status.js', 'utf8'), { window, document });
window.burnoutStatus({paused:true, sourceAvailable:false, usage:{errors:2, conflicting_sessions:1}});
assert.match(notice.textContent, /paused/);
assert.match(notice.textContent, /unavailable/);
assert.match(notice.textContent, /2 source read/);
assert.match(notice.textContent, /1 conflicting/);
window.burnoutStatus({paused:false, sourceAvailable:true, usage:{errors:0, conflicting_sessions:0}});
assert.equal(notice, null);
console.log('Scan status checks passed.');
