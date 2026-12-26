const assert = require("node:assert/strict");
const { chromium } = require("playwright");

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM, args: ["--no-sandbox"] });
  try {
    const page = await browser.newPage();
    await page.addInitScript(() => {
      let snapshots = 0;
      const path = "C:/fixture/Real Project";
      const pending = "C:/fixture/Pending Project";
      window.__TAURI_INTERNALS__ = {
        invoke: async (name, args) => {
          if (name === "profile_name") return "Fixture User";
          if (name === "change") {
            sessionStorage.setItem("project-change", JSON.stringify(args));
            return null;
          }
          if (name !== "snapshot") return null;
          if (window.failSnapshot) throw Error("fixture snapshot failed");
          if (new URLSearchParams(location.search).has("fail") && !sessionStorage.getItem("allow-projects"))
            throw Error("fixture disk read failed");
          const reads = ++snapshots;
          const tokens = reads === 1 ? 1000 : 2000;
          return {
            setup: true, paused: false, sourceAvailable: true,
            usage: {
              projects: { [path]: [{
                id: "thread-one", title: "Run compilation",
                timestamp: new Date().toISOString(), usage: [{ model: "fixture", effort: "high", tokens, estimated_credits: null }],
              }] },
              pending: sessionStorage.getItem("project-change") ? [] : [pending],
            },
          };
        },
      };
    });
    await page.clock.install();
    const root = process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396";
    await page.goto(root + "/desktop/ui-dist/index.html?screen=02");
    const row = page.getByRole("link", { name: /Real Project/ });
    await row.waitFor();
    await row.evaluate(element => { window.savedRow = element; });
    await page.getByRole("searchbox", { name: "Search projects" }).fill("real");
    assert.equal(await row.evaluate(element => window.savedRow === element), true, "matching project rows survive filtering without DOM replacement");
    await page.waitForFunction(() => typeof window.burnout?.refreshUsage === "function");
    await page.evaluate(async () => window.burnout.refreshUsage());
    await page.waitForFunction(() => document.querySelector('[data-val="tokens"]')?.textContent === "2K");
    assert.equal(await row.evaluate(element => window.savedRow === element), true, "project rows update in place on native refresh");
    await page.locator("#date-trigger").click();
    const range = page.locator("#date-pop");
    await range.waitFor({ state: "visible" });
    await range.getByRole("button", { name: "All time" }).click();
    await range.getByRole("button", { name: "Cancel" }).click();
    await range.waitFor({ state: "hidden" });
    await page.locator("#date-trigger").click();
    assert.equal(await range.getByRole("button", { name: "Last 7 days" }).evaluate(button => button.classList.contains("chosen")), true, "cancel resets the uncommitted calendar preset");
    await range.getByRole("button", { name: "All time" }).click();
    await range.getByRole("button", { name: "Apply" }).click();
    assert.equal(await page.locator("#date-label").textContent(), "All time");
    await page.goto(root + "/desktop/ui-dist/index.html?screen=02&fail=1");
    const failure = page.getByRole("alert").filter({ hasText: "Couldn't load projects" });
    await failure.waitFor({ state: "visible" });
    assert.equal(await page.locator("main").getAttribute("aria-busy"), null);
    assert.equal(await row.count(), 0, "failed snapshots must not render fixture rows");
    await page.evaluate(() => sessionStorage.setItem("allow-projects", "yes"));
    await failure.getByRole("button", { name: "Retry" }).click();
    await row.waitFor({ state: "visible" });
    // Value: protects=pending projects show a notification badge before the panel opens; fails_when=bell stays unlabeled or badge count is missing; why_new=bellAriaLabel was unit-only; seam=none; no_claim=badge after approve
    const bell = page.getByRole("button", { name: "Notifications, 1 pending" });
    await bell.waitFor({ timeout: 5000 });
    assert.equal(await page.locator(".burnout-notifications-badge").textContent(), "1");
    // Value: protects=a later snapshot poll error keeps the last pending badge; fails_when=badge clears and the panel says caught up after a thrown snapshot; why_new=syncBadge previously treated read errors as an empty queue; seam=none; no_claim=panel error copy on first open
    await page.evaluate(() => {
      window.failSnapshot = true;
      window.dispatchEvent(new Event("burnout:project-approval-decision"));
    });
    await page.getByRole("button", { name: "Notifications, 1 pending" }).waitFor({ timeout: 5000 });
    assert.equal(await page.locator(".burnout-notifications-badge").textContent(), "1");
    await page.evaluate(() => { window.failSnapshot = false; });
    await bell.click();
    const allow = page.getByRole("button", { name: /Allow monitoring for Pending Project/ });
    await allow.waitFor({ state: "visible" });
    await allow.click();
    await page.getByRole("dialog").getByRole("button", { name: "Allow monitoring", exact: true }).click();
    await page.getByRole("dialog").waitFor({ state: "hidden" });
    assert.deepEqual(await page.evaluate(() => JSON.parse(sessionStorage.getItem("project-change"))), {
      op: "approve", path: "C:/fixture/Pending Project",
    });

    // Value: protects=Ignore on a pending notification sends ignore IPC and clears the row; fails_when=Ignore is missing or records approve; why_new=existing tests only click Allow or Dismiss; seam=none; no_claim=approval dialog Ignore
    const ignorePage = await browser.newPage();
    await ignorePage.addInitScript(() => {
      const pending = "C:/fixture/Pending Project";
      window.__TAURI_INTERNALS__ = {
        invoke: async (name, args) => {
          if (name === "profile_name") return "Fixture User";
          if (name === "change") {
            sessionStorage.setItem("project-change", JSON.stringify(args));
            return null;
          }
          if (name !== "snapshot") return null;
          return {
            setup: true, paused: false, sourceAvailable: true,
            usage: {
              projects: {},
              pending: sessionStorage.getItem("project-change") ? [] : [pending],
            },
          };
        },
      };
    });
    await ignorePage.goto(root + "/desktop/ui-dist/index.html?screen=02");
    await ignorePage.getByRole("button", { name: "Notifications, 1 pending" }).click();
    const ignore = ignorePage.getByRole("button", { name: "Ignore monitoring for Pending Project" });
    await ignore.waitFor({ state: "visible", timeout: 5000 });
    await ignore.click();
    await ignorePage.getByRole("dialog").getByRole("button", { name: "Ignore", exact: true }).click();
    await ignorePage.getByRole("dialog").waitFor({ state: "hidden" });
    assert.deepEqual(await ignorePage.evaluate(() => JSON.parse(sessionStorage.getItem("project-change"))), {
      op: "ignore", path: "C:/fixture/Pending Project",
    });
    await ignorePage.close();
    console.log("Projects Svelte covers stable rows, calendar drafts, native snapshot retry and approval IPC.");
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
