const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const dir = "desktop/ui-dist";
const states = require("../frontend/src/design-states.json");
function files(folder) {
  return fs.readdirSync(folder, { withFileTypes: true }).flatMap((entry) => {
    const name = path.join(folder, entry.name);
    return entry.isDirectory() ? files(name) : [name];
  });
}
assert.deepEqual(files(dir).filter(file => file.endsWith(".html")), [
  path.join(dir, "index.html"),
]);
assert.equal(Object.keys(states).length, 42);
assert.equal(fs.existsSync(path.join(dir, "screens")), false);
const appCss = files(path.join(dir, "assets")).filter((file) => /app-.*\.css$/.test(file));
assert.equal(appCss.length, 1, "production ships one bundled app stylesheet");
const index = fs.readFileSync(path.join(dir, "index.html"), "utf8");
assert.match(index, /<script type="module"[^>]+src="\/?.*assets\//);
assert.doesNotMatch(index, /<header|<main|Paperroom/);
assert.ok(fs.existsSync(path.join(dir, "fonts/geist.css")));
assert.ok(!fs.existsSync(path.join(dir, "app.js")), "do not bundle the preview controller");
console.log("One HTML entry loads Svelte for all 42 route states.");

require("node:child_process").execSync("node --experimental-strip-types scripts/test-frontend-units.cjs", {
  stdio: "inherit",
});
require("./test-svelte-ownership.cjs");
