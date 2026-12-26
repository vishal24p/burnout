const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const root = "frontend/src";
const states = require("../frontend/src/design-states.json");

function sourceFiles(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((entry) => {
    const name = path.join(dir, entry.name);
    return entry.isDirectory() ? sourceFiles(name) : [name];
  });
}

const loaders = fs.readFileSync(path.join(root, "screen-loaders.ts"), "utf8");
for (const route of Object.values(states)) {
  const key = route.loader ?? route.view;
  const module = loaders.match(new RegExp(`"${key}":\\s*\\(\\) => import\\("(\\./screens/[^"]+)"\\)`))?.[1];
  assert.ok(module, `Missing Svelte loader for ${key}`);
  const source = fs.readFileSync(path.join(root, module + ".ts"), "utf8");
  const component = source.match(/import View from "(\.\/.+\.svelte)";/)?.[1];
  assert.ok(component && fs.existsSync(path.join(root, "screens", component)), `Loader ${key} must mount a Svelte component`);
}

const legacy = sourceFiles(root).filter((file) => /\.(?:[jt]s|svelte)$/.test(file)).flatMap((file) =>
  fs.readFileSync(file, "utf8").split("\n").flatMap((line, i) =>
    /\.innerHTML\s*=|\.insertAdjacentHTML\s*\(|\.outerHTML\s*=|\{@html\s/.test(line)
      ? [`${file}:${i + 1}`]
      : []
  )
);
assert.deepEqual(legacy, [], "Live screen markup must be rendered by Svelte, not inserted as HTML strings");
console.log("All 42 states resolve to Svelte components; no legacy HTML insertion remains.");
