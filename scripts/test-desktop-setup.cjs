const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396";
const cases = [
  { route: "21", available: true, name: "Start monitoring", ops: ["start"] },
  { route: "21", available: false, name: "Start monitoring", next: "39", ops: [] },
  { route: "39", available: false, name: "Choose folder", ops: ["choose", "start"] },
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
      await page.addInitScript(({ available }) => {
        window.__TAURI_INTERNALS__ = {
          invoke: async (command, args) => {
            if (command === "profile_name") {
              if (args.name) sessionStorage.setItem("name", args.name);
              return sessionStorage.getItem("name");
            }
            const ops = JSON.parse(sessionStorage.getItem("operations") || "[]");
            if (command === "change") {
              sessionStorage.setItem("operations", JSON.stringify([...ops, args.op]));
              return null;
            }
            if (command === "snapshot") {
              return {
                setup: ops.includes("start") || ops.includes("skip"),
                paused: false, sourceAvailable: available || ops.includes("choose"),
                usage: { projects: {}, pending: ops.includes("start") ? ["C:/Fixture Project"] : [] },
              };
            }
          },
        };
      }, fixture);
      await page.goto(base + "/desktop/ui-dist/screens/" + fixture.route + ".html");
      await page.getByLabel("Your name", { exact: true }).fill("Fixture User");
      await page.getByRole("button", { name: fixture.name, exact: true }).click();
      await page.waitForURL("**/" + (fixture.next || "02") + ".html", { timeout: 3500 });
      assert.equal(await page.evaluate(() => sessionStorage.getItem("name")), "Fixture User");
      assert.deepEqual(await page.evaluate(() => JSON.parse(sessionStorage.getItem("operations") || "[]")), fixture.ops);
      if (fixture.ops.includes("start")) await page.getByRole("button", { name: "Review monitoring" }).waitFor({ timeout: 3500 });
      assert.deepEqual(errors, []);
      console.log(fixture.name + " reached " + (fixture.next || "02") + ".html");
      await page.close();
    }
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
