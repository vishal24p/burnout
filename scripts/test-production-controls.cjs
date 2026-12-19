const assert = require("node:assert/strict");
const { chromium } = require("playwright");
const root = (process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396") + "/desktop/ui-dist/index.html?screen=";

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM, args: ["--no-sandbox"] });
  try {
    const page = await browser.newPage();
    const errors = [];
    page.on("pageerror", error => errors.push(error.message));
    await page.addInitScript(() => {
      const project = "C:/Fixture/Approved";
      window.calls = [];
      window.__TAURI_INTERNALS__ = {
        async invoke(cmd, args) {
          if (cmd === "profile_name") return "Fixture User";
          if (cmd === "project_folder_available") return false;
          if (cmd === "change") {
            window.calls.push(args.op);
            if (args.op === "choose") {
              const next = sessionStorage.getItem("picker") ?? "cancel";
              if (next === "cancel") return false;
              if (next === "invalid") throw Error("Select the Codex home folder that contains sessions or archived_sessions.");
              sessionStorage.setItem("source", "yes");
              return true;
            }
          }
          if (cmd === "snapshot") {
            const sourceAvailable = sessionStorage.getItem("source") === "yes";
            const setup = sessionStorage.getItem("setup") !== "no";
            const paused = sessionStorage.getItem("paused") === "yes";
            const calls = window.calls.filter(x => x === "snapshot").length;
            window.calls.push("snapshot");
            return {
              setup, sourceAvailable, paused,
              usage: { projects: { [project]: [{
                id: "one", title: "Recorded session", timestamp: new Date().toISOString(),
                usage: [{ model: "gpt-test", effort: "high", tokens: 100 + calls, estimated_credits: 1 }],
              }] }, pending: [] },
            };
          }
          return null;
        },
      };
    });
    const navigate = (route) => page.goto(root + route);
    await navigate("06");
    const choose = page.getByRole("button", { name: "Choose folder", exact: true });
    await choose.waitFor({ timeout: 5000 });
    await page.evaluate(() => window.sameDocument = true);
    await choose.click();
    await choose.waitFor({ timeout: 5000 });
    assert.equal(await page.evaluate(() => window.sameDocument), true, "cancel must not navigate");
    await page.evaluate(() => sessionStorage.setItem("picker", "invalid"));
    await choose.click();
    await page.getByText("Select the Codex home folder that contains sessions or archived_sessions.", { exact: true }).waitFor({ timeout: 5000 });
    assert.equal(await choose.isEnabled(), true, "invalid choice leaves retry available");
    await page.getByRole("button", { name: "Notifications", exact: true }).click();
    await page.getByText("Codex source unavailable", { exact: true }).waitFor({ timeout: 5000 });
    await page.keyboard.press("Escape");
    await page.evaluate(() => sessionStorage.setItem("picker", "valid"));
    await choose.click();
    await page.getByText("Connected to local session files", { exact: true }).waitFor({ timeout: 5000 });
    await navigate("24");
    await page.getByRole("dialog").waitFor({ timeout: 5000 });
    await page.keyboard.press("Escape");
    await page.waitForURL("**/index.html?screen=06", { timeout: 5000 });
    assert.ok(!(await page.evaluate(() => window.calls)).includes("forget"));

    await page.evaluate(() => {
      sessionStorage.setItem("source", "no");
      sessionStorage.setItem("paused", "yes");
    });
    await navigate("26");
    await page.getByText("Monitoring is paused. Reconnect your Codex source to resume.", { exact: true }).waitFor({ timeout: 5000 });
    assert.equal(await page.getByRole("button", { name: "Resume monitoring" }).isDisabled(), true);

    await page.evaluate(() => {
      sessionStorage.setItem("source", "yes");
      sessionStorage.setItem("paused", "no");
    });
    await page.clock.install();
    await page.goto(root + "03&project=C%3A%2FFixture%2FApproved");
    const missing = page.getByRole("heading", { name: "Project folder unavailable" });
    await missing.waitFor({ timeout: 5000 });
    const card = page.locator("section").filter({ has: missing });
    await card.getByRole("link", { name: "Back to Projects" }).waitFor({ timeout: 5000 });
    const query = page.getByRole("searchbox", { name: "Search sessions" });
    await query.fill("Recorded");
    await query.evaluate(el => el.setSelectionRange(3, 3));
    await page.clock.runFor(21000);
    assert.deepEqual(await query.evaluate(el => [document.activeElement === el, el.selectionStart, el.value]), [true, 3, "Recorded"]);
    const current = page.url();
    const refresh = page.getByRole("button", { name: "Refresh page", exact: true });
    await refresh.waitFor({ timeout: 5000 });
    const [accountBox, refreshBox] = await Promise.all([
      page.getByRole("button", { name: "Account", exact: true }).boundingBox(),
      refresh.boundingBox(),
    ]);
    assert.ok(refreshBox.x >= accountBox.x + accountBox.width && refreshBox.x - (accountBox.x + accountBox.width) < 16);
    // Mirror the native smoke test's 900px restored window.
    await page.setViewportSize({ width: 900, height: 600 });
    assert.equal(await page.evaluate(() =>
      document.elementFromPoint(innerWidth / 2, 24)?.hasAttribute("data-tauri-drag-region")
    ), true, "native smoke coordinates must hit the drag region, not a control");
    await page.evaluate(() => window.beforeRefresh = true);
    await Promise.all([page.waitForEvent("framenavigated"), refresh.click()]);
    await query.waitFor({ timeout: 5000 });
    assert.equal(page.url(), current);
    assert.equal(await page.evaluate(() => window.beforeRefresh), undefined, "reload created a fresh page");
    assert.deepEqual(errors, []);
    console.log("Production controls: folder cancel/retry, notifications, history Escape, disconnected tray and live search passed.");
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
