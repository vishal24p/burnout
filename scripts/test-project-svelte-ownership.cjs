const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const origin = process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396";
const url = origin + "/desktop/ui-dist/index.html?screen=03&project=" + encodeURIComponent("C:/Fixture/Live");

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM, args: ["--no-sandbox"] });
  try {
    const page = await browser.newPage();
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.clock.install({ time: new Date("2026-12-19T12:00:00Z") });
    await page.addInitScript(() => {
      let snapshots = 0;
      window.__TAURI_INTERNALS__ = {
        async invoke(command) {
          if (command === "project_folder_available") return false;
          if (command !== "snapshot") return null;
          const refresh = snapshots++ > 0;
          const makeSession = (id, title, timestamp, count) => ({
            id, title, timestamp, role: "developer",
            usage: [{ model: "fixture", effort: "high", tokens: count, estimated_credits: 1 }],
          });
          return { setup: true, sourceAvailable: true, usage: {
            projects: { "C:/Fixture/Live": [
              makeSession("today", "Real <thread>", "2026-12-19T12:00:00Z", refresh ? 2000 : 1000),
              makeSession("prior", "Prior thread", "2026-11-30T12:00:00Z", 3000),
            ] },
            pending: [],
          } };
        },
      };
    });
    await page.goto(url);
    const heading = page.getByRole("heading", { name: "Live", exact: true });
    await heading.waitFor();
    await page.getByRole("heading", { name: "Project folder unavailable", exact: true }).waitFor();
    const search = page.getByRole("searchbox", { name: "Search sessions" });
    await search.fill("Real");
    await search.evaluate(el => {
      el.setSelectionRange(2, 2);
      window.firstProjectSearchInput = el;
    });
    await page.clock.runFor(21000);
    assert.equal(await page.locator(".project-metrics .metric").first().textContent(), "2K");
    assert.deepEqual(await search.evaluate(el => [
      el === window.firstProjectSearchInput, el === document.activeElement, el.selectionStart, el.value,
    ]), [true, true, 2, "Real"], "snapshot updates must retain the actual focused Svelte node");
    await page.getByRole("button", { name: /Real <thread>/ }).click();
    assert.equal(await page.locator("#full-session-title").textContent(), "Real <thread>");
    assert.equal(await page.locator("thread").count(), 0);
    await search.clear();
    await page.locator("#date-trigger").click();
    await page.locator('[data-preset="All time"]').click();
    await page.locator("#date-apply").click();
    assert.equal(await page.locator("#date-trigger").getAttribute("aria-expanded"), "false");
    await page.getByRole("button", { name: /Prior thread/ }).waitFor();
    assert.equal(await page.locator(".project-metrics .metric").first().textContent(), "5K");
    assert.deepEqual(errors, []);
    console.log("Project Svelte: retained input identity and caret on real-data refresh, safe title text, and date range.");
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
