const assert = require("node:assert/strict");
const { chromium } = require("playwright");
const root =
  (process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396") +
  "/desktop/ui-dist/index.html?screen=";
(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM,
    args: ["--no-sandbox"],
  });
  try {
    const page = await browser.newPage();
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.clock.install();
    await page.addInitScript(() => {
      window.samples = 0;
      window.scans = 0;
      window.ramMode = "complete";
      window.__TAURI_INTERNALS__ = {
        invoke: async (command) => {
          if (command === "ram_usage") {
            window.samples++;
            if (window.ramMode === "unavailable") throw Error("not supported");
            return {
              appBytes: 24 * 1048576,
              webviewBytes: 118 * 1048576,
              complete: window.ramMode === "complete",
            };
          }
          if (command === "snapshot") {
            window.scans++;
            return {
              setup: true,
              paused: true,
              sourceAvailable: true,
              usage: { projects: {}, pending: [] },
            };
          }
          if (command === "profile_name") return "Test Profile";
        },
      };
    });
    await page.goto(root + "02");
    await page
      .getByRole("heading", { name: "No monitored projects yet" })
      .waitFor();
    assert.equal(
      await page.evaluate(() => window.samples),
      0,
      "no samples while closed",
    );
    const scansBeforeRam = await page.evaluate(() => window.scans);
    const trigger = page.getByRole("button", { name: "RAM usage" });
    await trigger.click({ timeout: 3000 });
    const panel = page.getByRole("region", { name: "RAM usage" });
    await panel.getByText("142.0 MiB", { exact: true }).waitFor();
    assert.equal(
      await page.evaluate(() => window.scans),
      scansBeforeRam,
      "RAM must not trigger a session scan",
    );
    await page.evaluate(() => {
      window.ramMode = "partial";
    });
    await page.clock.runFor(5200);
    await panel.getByText("At least 142.0 MiB", { exact: true }).waitFor();
    await page.evaluate(() => {
      window.ramMode = "unavailable";
    });
    await page.clock.runFor(5200);
    await panel.getByText("RAM usage unavailable", { exact: true }).waitFor();
    const calls = await page.evaluate(() => window.samples);
    await page.evaluate(() => {
      Object.defineProperty(document, "hidden", {
        configurable: true,
        value: true,
      });
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await page.clock.runFor(11000);
    assert.equal(
      await page.evaluate(() => window.samples),
      calls,
      "hidden windows do not sample",
    );
    await page.keyboard.press("Escape");
    await panel.waitFor({ state: "hidden" });
    await page.clock.runFor(15000);
    assert.equal(
      await page.evaluate(() => window.samples),
      calls,
      "closing the popover stops sampling",
    );
    assert.deepEqual(errors, []);
    console.log(
      "RAM panel: real counts, partial and unavailable states, no extra scans, no closed polling.",
    );
  } finally {
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
