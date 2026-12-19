const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const dir = 'desktop/ui-dist/screens';
for (const file of fs.readdirSync(dir)) {
  const html = fs.readFileSync(path.join(dir, file), 'utf8');
  assert.doesNotMatch(html, /�|â€|Â·/, `${file}: corrupted UTF-8`);
  const titlebar = html.match(/<header class="burnout-titlebar"[\s\S]*?<\/header>/);
  assert(titlebar && titlebar[0].includes('class="sidebar-theme-wrap"'), `${file}: theme is in titlebar`);
  assert.doesNotMatch(html, /Paperroom|Faultpath|ClipForge|VectorLab|research-tutor|Improve extraction pipeline/i, file);
  assert.doesNotMatch(html, /Nov 24.{0,8}30, 2026|November 2026/, file);
  const fixture = html.match(/window\.demo=(\{.*?\});/);
  if (fixture) assert.deepEqual(JSON.parse(fixture[1]).projects, []);
  if (['01.html', '02.html', '03.html'].includes(file)) {
    assert.match(html, /await burnout\.setup\(window\.demo\)/, `${file}: live renderer retained`);
    assert.match(html, /burnout\.ready\(\)/, `${file}: loading state cleared after render`);
  }
}
const projects = fs.readFileSync(path.join(dir, '02.html'), 'utf8');
assert.match(fs.readFileSync(path.join(dir, '01.html'), 'utf8'), /OpenAI standard rates · 2026-12-18/);
assert.match(fs.readFileSync(path.join(dir, '03.html'), 'utf8'), /OpenAI standard rates · 2026-12-18/);
assert.match(fs.readFileSync(path.join(dir, '03.html'), 'utf8'), /Projects\s*<\/[^>]+>\s*<[^>]+>›/);
assert.match(projects, /class="project-row"[^>]*data-project="0"/);
assert.doesNotMatch(projects, /class="project-row sample-project"/);
assert.match(projects, /id="no-monitored-projects" hidden/);
assert.match(projects, /No monitored projects yet/);
assert.match(projects, /Open Settings/);
assert.match(fs.readFileSync('ui/screens/02.html', 'utf8'), /Paperroom/);
console.log('Desktop fixture removal and preview separation passed.');
