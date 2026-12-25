const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396";
const cases = [
  { route: "21", available: true, name: "Start monitoring", ops: ["start"] },
  { route: "21", available: false, name: "Start monitoring", next: "39", ops: [] },
  { route: "39", available: false, name: "Choose folder", ops: ["choose", "start"] },
  { route: "39", available: false, name: "Choose folder", cancels: true, ops: ["choose"] },
  { route: "39", available: false, name: "Retry detection", unresolved: true, ops: [] },
  { route: "39", available: true, name: "Retry detection", ops: ["start"] },
  { route: "39", available: false, name: "Continue without monitoring", ops: ["skip"] },
];

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM,
    args: ["--no-sandbox"],
  });
  try {
    for (const fixture of cases) {
      const page = await browser.newPage();
      const errors = [];
      page.on("pageerror", error => errors.push(error.message));
      await page.addInitScript(({ available, cancels }) => {
        // Svelte renders the complete setup tree; the native bridge must not build a form.
        const create = document.createElement.bind(document);
        window.imperativeForms = 0;
        document.createElement = (tag, options) => {
          if (tag.toLowerCase() === "form") window.imperativeForms++;
          return create(tag, options);
        };
        window.__TAURI_INTERNALS__ = {
          invoke: async (command, args) => {
            if (command === "profile_name") {
              if (args.name) sessionStorage.setItem("name", args.name);
              return sessionStorage.getItem("name");
            }
            const ops = JSON.parse(sessionStorage.getItem("operations") || "[]");
            if (command === "change") {
              sessionStorage.setItem("operations", JSON.stringify([...ops, args.op]));
              return args.op === "choose" && cancels ? false : null;
            }
            if (command === "snapshot") {
              return {
                setup: ops.includes("start") || ops.includes("skip"),
                paused: false, sourceAvailable: available || (!cancels && ops.includes("choose")),
                usage: { projects: {}, pending: ops.includes("start") ? ["C:/Fixture Project"] : [] },
              };
            }
          },
        };
      }, fixture);
      await page.goto(base + "/desktop/ui-dist/index.html?screen=" + fixture.route);
      await page.getByLabel("Your name", { exact: true }).fill("Fixture User");
      assert.equal(await page.evaluate(() => window.imperativeForms), 0, "Setup name form must be rendered by Svelte");
      const control = page.getByRole("button", { name: fixture.name, exact: true });
      await control.click();
      const expectedRoute = fixture.cancels || fixture.unresolved ? fixture.route : fixture.next || "02";
      if (fixture.cancels) {
        await page.waitForFunction(() => JSON.parse(sessionStorage.getItem("operations") || "[]").includes("choose"));
        await control.waitFor({ state: "visible" });
        await page.waitForFunction(() => ![...document.querySelectorAll("button")].find(b => b.textContent.trim() === "Choose folder")?.disabled);
      }
      if (fixture.unresolved) {
        await page.getByRole("alert").filter({ hasText: "No Codex session folder found." }).waitFor();
      }
      await page.waitForURL("**/index.html?screen=" + expectedRoute, { timeout: 3500 });
      assert.equal(await page.evaluate(() => sessionStorage.getItem("name")), "Fixture User");
      assert.deepEqual(await page.evaluate(() => JSON.parse(sessionStorage.getItem("operations") || "[]")), fixture.ops);
      if (fixture.ops.includes("start")) {
        await page.getByRole("button", { name: /^Notifications/ }).click();
        await page.getByRole("button", { name: /Allow monitoring/ }).waitFor({ timeout: 3500 });
      }
      assert.deepEqual(errors, []);
      console.log(fixture.name + " → screen " + expectedRoute);
      await page.close();
    }
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
