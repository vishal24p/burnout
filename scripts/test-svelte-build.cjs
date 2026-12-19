const assert = require('node:assert/strict');
const fs = require('node:fs');
const dir = 'desktop/ui-dist';
const pages = Array.from({ length: 41 }, (_, i) => String(i + 1).padStart(2, '0'));
assert.deepEqual(fs.readdirSync(dir + '/screens').filter(file => file.endsWith('.html')), pages.map(page => page + '.html'));
const index = fs.readFileSync(dir + '/index.html', 'utf8');
for (const page of pages) {
  const entry = fs.readFileSync(dir + '/screens/' + page + '.html', 'utf8');
  assert.equal(entry.replace(/<link rel="icon"[^\n]*\n<\/head>/, '</head>').replaceAll('"../assets/', '"./assets/'), index, 'route must use the same compiled entry: ' + page);
}
assert.match(index, /<script type="module"[^>]+src="\/?.*assets\//);
assert.doesNotMatch(index, /<header|<main|Paperroom/);
assert.ok(fs.existsSync(dir + '/fonts/geist.css'));
assert.ok(!fs.existsSync(dir + '/app.js'), 'do not bundle the preview controller');
console.log('One compiled desktop entry serves all 41 routes.');
