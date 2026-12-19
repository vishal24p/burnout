const { chromium } = require("playwright");
const assert = require("node:assert/strict");

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM, args: ["--no-sandbox"] });
  try {
    const page = await browser.newPage({ viewport: { width: 900, height: 600 } });
    await page.clock.setFixedTime(new Date("2026-12-19T12:00:00Z"));
    await page.addInitScript(() => {
      window.imperativeOverviewWrites = [];
      const descriptor = Object.getOwnPropertyDescriptor(Element.prototype, "innerHTML");
      Object.defineProperty(Element.prototype, "innerHTML", {
        ...descriptor,
        set(value) {
          if (this.closest("main") && ["content", "day-grid", "plot"].includes(this.id)) {
            window.imperativeOverviewWrites.push(this.id);
          }
          descriptor.set.call(this, value);
        },
      });
      window.__TAURI_INTERNALS__ = {
        invoke: async (name) => {
          if (name === "snapshot") return {
            setup: true,
            sourceAvailable: true,
            usage: { projects: { "C:/Observed": [{
              id: "one", title: "Observed session", timestamp: "2026-12-19T10:00:00Z",
              usage: [{ model: "example", effort: "high", tokens: 1234, estimated_credits: 0.15 }],
            }] }, pending: [] },
          };
          if (name === "account_limits") return null;
          return null;
        },
      };
    });
    await page.goto((process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396") + "/desktop/ui-dist/index.html?screen=01");
    await page.getByRole("heading", { name: "Usage over time" }).waitFor({ timeout: 5000 });
    assert.equal(await page.locator(".metric").first().textContent(), "1.234K");
    await page.locator("#date-trigger").click();
    await page.getByRole("button", { name: "Today" }).click();
    await page.getByRole("button", { name: "Apply" }).click();
    assert.equal(await page.locator(".inspect-day").count(), 1);
    await page.locator(".inspect-day").focus();
    const tooltip = page.getByRole("tooltip").filter({ hasText: "Recorded tokens" });
    await tooltip.waitFor({ timeout: 5000 });
    assert.equal(await tooltip.getByText("Est. credits").isVisible(), false);
    await page.keyboard.press("Escape");
    await page.getByRole("tooltip").filter({ hasText: "Recorded tokens" }).waitFor({ state: "hidden" });
    await page.locator("#date-trigger").click();
    await page.getByRole("button", { name: "2026-12-18", exact: true }).click();
    await page.getByRole("button", { name: "Apply" }).click();
    await page.getByRole("heading", { name: "No usage in this date range" }).waitFor({ timeout: 5000 });
    assert.equal(await page.locator("#plot .no-usage svg.illustration").count(), 1, "show the supplied Overview empty-state illustration");
    assert.equal(await page.locator("#chart-period").textContent().then(text => text.trim()), "Dec 18, 2026");
    assert.equal(await page.getByRole("link", { name: "Open Projects" }).getAttribute("href"), "?screen=02");
    await page.locator("#date-trigger").click();
    await page.getByRole("button", { name: "Today", exact: true }).click();
    await page.getByRole("button", { name: "Apply" }).click();
    assert.equal(await page.locator(".inspect-day").count(), 1);
    assert.deepEqual(await page.evaluate(() => window.imperativeOverviewWrites), []);
    console.log("Overview renders real snapshot and date/chart interactions without legacy innerHTML.");
  } finally { await browser.close(); }
})().catch(e => { console.error(e); process.exitCode = 1; });
