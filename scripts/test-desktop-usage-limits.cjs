const assert = require("node:assert/strict");
const { chromium } = require("playwright");
const url = (process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396")
  + "/desktop/ui-dist/screens/01.html";

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM,
    args: ["--no-sandbox"],
  });
  try {
    const page = await browser.newPage({ viewport: { width: 1040, height: 720 } });
    const errors = [];
    page.on("pageerror", e => errors.push(e.message));
    await page.addInitScript(() => {
      window.allowanceCalls = 0;
      window.__TAURI_INTERNALS__ = {
        async invoke(cmd) {
          if (cmd === "snapshot") return { setup: true, sourceAvailable: true, usage: { projects: {}, pending: [] } };
          if (cmd === "account_limits") {
            if (++window.allowanceCalls === 1) throw Error("offline");
            if (window.allowanceCalls === 2) return { primary: { used_percent: 125, window_minutes: 300 } };
            return {
              plan: "plus",
              primary: { used_percent: 76, window_minutes: 300, resets_at: 1900000000 },
              secondary: { used_percent: 92, window_minutes: 10080, resets_at: -1 },
              checked_at: 1899990000,
            };
          }
          return null;
        },
      };
    });
    await page.goto(url);
    const panel = page.getByRole("region", { name: "Usage limits", exact: true });
    await panel.getByText(/Usage limits unavailable/).waitFor({ timeout: 5000 });
    await panel.getByRole("button", { name: "Retry" }).click();
    await panel.getByText(/Usage limits unavailable/).waitFor({ timeout: 5000 });
    assert.equal(await panel.getByRole("meter").count(), 0, "invalid usage is not an exhausted meter");
    await panel.getByRole("button", { name: "Retry" }).click();
    await panel.getByText("Plus plan", { exact: true }).waitFor({ timeout: 5000 });
    const first = panel.getByRole("meter", { name: /5-hour/ });
    const second = panel.getByRole("meter", { name: /Weekly/ });
    assert.equal(await first.getAttribute("aria-valuetext"), "24% remaining, low");
    assert.equal(await second.getAttribute("aria-valuetext"), "8% remaining, critical");
    assert.equal(await panel.locator(".reset time").count(), 1, "negative timestamp is not shown");
    await panel.getByText(/Last checked/).waitFor({ timeout: 5000 });
    await page.locator("#date-trigger").click();
    await page.getByRole("button", { name: "Today", exact: true }).click();
    await page.locator("#date-apply").click();
    await first.waitFor({ timeout: 5000 });
    assert.equal(await page.evaluate(() => window.allowanceCalls), 3, "changing chart dates does not recheck account limits");
    assert.deepEqual(errors, []);
    console.log("Usage limits: retries, invalid data, warning stages, timestamps and stable date changes passed.");
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
