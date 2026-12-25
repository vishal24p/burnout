const assert = require("node:assert/strict");
const { chromium } = require("playwright");
const base = (process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396") + "/desktop/ui-dist/index.html?screen=06";

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM, args: ["--no-sandbox"] });
  try {
    const page = await browser.newPage({ viewport: { width: 1024, height: 760 } });
    await page.addInitScript(() => {
      let name = "Initial Name", maximized = false;
      window.requests = [];
      const snapshot = { setup: true, sourceAvailable: true, paused: false, usage: { projects: {}, pending: [], errors: 0 } };
      window.__TAURI_INTERNALS__ = {
        invoke: async (cmd, args) => {
          if (cmd === "profile_name") {
            if (args?.name !== null) {
              if (args.name === "Reject") throw new Error("Bad name");
              name = args.name.trim();
            }
            return name;
          }
          if (cmd === "snapshot") return window.deferNotifications
            ? new Promise(resolve => window.requests.push(pending => resolve({ ...snapshot, usage: { ...snapshot.usage, pending } })))
            : snapshot;
          return null;
        },
      };
      window.__TAURI__ = {
        window: { getCurrentWindow: () => ({
          isMaximized: async () => maximized,
          toggleMaximize: async () => { maximized = !maximized; },
        }) },
      };
    });
    await page.goto(base);
    await page.getByRole("heading", { name: "Monitoring", exact: true }).waitFor();
    const readTip = node => {
      const style = getComputedStyle(node, "::after");
      return style.display === "none" || style.content === "none" ? "" : style.content.split('"')[1];
    };
    const button = name => page.getByRole("button", { name, exact: true });
    for (const [name, tip] of [
      ["Collapse sidebar", "Collapse sidebar"], ["Account", "Initial Name"],
      ["Refresh page", "Refresh page"], ["RAM usage", "RAM usage"],
      ["Theme: Dark", "Theme: Dark"], ["Notifications", "Notifications"],
      ["Minimize", "Minimize"], ["Maximize", "Maximize"], ["Close", "Close"],
    ]) {
      const item = button(name);
      await item.hover();
      assert.equal(await item.evaluate(readTip), tip, name + " must show an in-app tooltip");
      assert.equal(await item.getAttribute("title"), null, "no duplicate native tooltip");
    }
    await page.mouse.move(500, 400);
    assert.equal(await button("Close").evaluate(readTip), "");
    await page.keyboard.press("Tab");
    await button("Refresh page").focus();
    assert.equal(await button("Refresh page").evaluate(readTip), "Refresh page");
    await page.getByRole("button", { name: "Collapse sidebar", exact: true }).click();
    const rail = page.locator("#burnout-navigation");
    const overview = rail.getByRole("link", { name: "Overview", exact: true });
    const projects = rail.getByRole("link", { name: "Projects", exact: true });
    await overview.locator("svg").waitFor();
    assert.equal(await overview.locator("span").isVisible(), false, "Collapsed Overview is icon-only");
    await overview.hover();
    assert.equal(await overview.evaluate(readTip), "Overview");
    const style = await overview.evaluate(node => {
      const tip = getComputedStyle(node, "::after");
      return [tip.backgroundColor, tip.borderRadius, tip.animationName];
    });
    assert.deepEqual(style, ["rgb(235, 233, 227)", "10px", "sidebar-tip-in"]);
    const refresh = page.getByRole("button", { name: "Refresh page", exact: true });
    await refresh.hover();
    const refreshTip = await refresh.evaluate(node => {
      const tip = getComputedStyle(node, "::after");
      return [tip.backgroundColor, tip.borderRadius, tip.animationName];
    });
    assert.deepEqual(refreshTip, ["rgb(235, 233, 227)", "10px", "titlebar-tip-in"]);
    await page.emulateMedia({ reducedMotion: "reduce" });
    assert.equal(await overview.evaluate(node => getComputedStyle(node, "::after").animationName), "none");
    await page.emulateMedia({ reducedMotion: "no-preference" });
    await projects.hover();
    await projects.locator("svg").waitFor();
    assert.equal(await projects.locator("span").isVisible(), false,
      "Collapsed Projects must display the icon without its label");
    assert.equal(await projects.evaluate(readTip), "Projects");
    assert.equal(await projects.getAttribute("href"), "?screen=02");
    await page.getByRole("button", { name: "Expand sidebar", exact: true }).click();
    await projects.getByText("Projects", { exact: true }).waitFor();
    await overview.getByText("Overview", { exact: true }).waitFor();
    const account = page.getByRole("button", { name: "Account", exact: true });
    await account.click();
    assert.equal(await account.evaluate(readTip), "", "hide the tip while the account menu is open");
    await page.locator("#burnout-account .burnout-account-name").getByText("Initial Name", { exact: true }).waitFor();
    const pencil = page.getByRole("button", { name: "Edit name" });
    await pencil.click();
    const field = page.getByRole("textbox", { name: "Your name" });
    await field.fill("Uncommitted");
    await page.keyboard.press("Escape");
    assert.equal(await page.locator("#burnout-account .burnout-name-form").count(), 0, "Canceled Account edit must not leave a hidden field in DOM");
    assert.equal(await pencil.evaluate(node => document.activeElement === node), true);
    await pencil.click();
    assert.equal(await field.inputValue(), "Initial Name");
    await field.fill("Reject");
    await page.getByRole("button", { name: "Save name" }).click();
    await page.getByRole("alert").getByText(/Could not save your name/).waitFor();
    await field.fill("Updated Name");
    await page.getByRole("button", { name: "Save name" }).click();
    await page.locator("#burnout-account .burnout-account-name").getByText("Updated Name", { exact: true }).waitFor();
    await page.keyboard.press("Escape");
    const collapse = page.getByRole("button", { name: "Collapse sidebar" });
    await collapse.click();
    assert.equal(await page.getByRole("button", { name: "Expand sidebar" }).getAttribute("aria-expanded"), "false");
    await page.getByRole("button", { name: "Expand sidebar" }).click();
    await page.getByRole("button", { name: "Maximize" }).click();
    await button("Restore").hover();
    assert.equal(await button("Restore").evaluate(readTip), "Restore");
    await page.getByRole("button", { name: "Restore" }).click();
    await page.getByRole("button", { name: "Maximize" }).waitFor();
    const theme = page.getByRole("button", { name: "Theme: Dark" });
    await theme.focus();
    await page.keyboard.press("ArrowDown");
    assert.equal(await page.getByRole("menuitemradio", { name: "Dark" }).evaluate(node => document.activeElement === node), true);
    await page.keyboard.press("Home");
    await page.keyboard.press("Enter");
    await page.getByRole("button", { name: "Theme: Light" }).waitFor();
    assert.equal(await page.evaluate(() => document.documentElement.dataset.theme), "light");
    await page.evaluate(() => window.dispatchEvent(new StorageEvent("storage", {key: "burnout.theme.v1", newValue: "Dark"})));
    await page.getByRole("button", { name: "Theme: Dark" }).waitFor();
    const notification = page.getByRole("button", { name: "Notifications", exact: true });
    await notification.click();
    await page.getByRole("button", { name: "Dismiss" }).click();
    await page.waitForFunction(() => !document.getElementById("burnout-notifications")?.matches(":popover-open"));
    await page.evaluate(() => { window.deferNotifications = true; });
    await notification.click();
    await page.waitForFunction(() => window.requests.length === 1);
    await notification.click();
    await notification.click();
    await page.waitForFunction(() => window.requests.length === 2);
    await page.evaluate(() => { window.requests[1]([]); window.requests[0](["stale"]); });
    await page.getByText("You're all caught up!", { exact: true }).waitFor();
    assert.equal(await page.getByRole("link", { name: "Review projects" }).count(), 0);
    const touch = await browser.newPage({ viewport: { width: 640, height: 640 }, hasTouch: true });
    await touch.addInitScript(() => { window.__TAURI_INTERNALS__ = { invoke: async () => null }; });
    await touch.goto(base);
    const toggle = touch.getByRole("button", { name: "Collapse sidebar", exact: true });
    const box = await toggle.boundingBox();
    const client = await touch.context().newCDPSession(touch);
    await client.send("Input.dispatchTouchEvent", {
      type: "touchStart",
      touchPoints: [{ x: box.x + box.width / 2, y: box.y + box.height / 2 }],
    });
    await touch.waitForFunction(() =>
      document.querySelector(".burnout-sidebar-toggle")?.hasAttribute("data-tooltip-pressed"), null, { timeout: 2000 });
    assert.equal(await toggle.evaluate(readTip), "Collapse sidebar");
    await client.send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
    const expand = touch.getByRole("button", { name: "Expand sidebar", exact: true });
    await expand.waitFor();
    assert.equal(await expand.evaluate(readTip), "", "touch tooltip must not stick after tapping");
    await touch.close();
    console.log("Toolbar tooltips: mouse, keyboard and touch; account, sidebar, window actions and notifications passed.");
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
