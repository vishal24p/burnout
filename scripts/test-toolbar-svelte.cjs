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
    const refresh = page.getByRole("button", { name: "Refresh page", exact: true });
    assert.equal(await refresh.getAttribute("title"), null, "no operating-system Refresh tooltip");
    await refresh.hover();
    await page.locator(".burnout-refresh-tip").waitFor({ timeout: 2000 });
    await page.mouse.move(500, 400);
    await page.locator(".burnout-refresh-tip").waitFor({ state: "hidden" });
    await page.getByRole("button", { name: "Collapse sidebar", exact: true }).click();
    const rail = page.locator("#burnout-navigation");
    const overview = rail.getByRole("link", { name: "Overview", exact: true });
    const projects = rail.getByRole("link", { name: "Projects", exact: true });
    await overview.locator("span").waitFor();
    const [label, nav] = await Promise.all([overview.locator("span").boundingBox(), rail.boundingBox()]);
    assert.ok(label.x >= nav.x && label.x + label.width <= nav.x + nav.width,
      "Overview label must stay in the sidebar");
    await projects.hover();
    await projects.locator("svg").waitFor();
    assert.equal(await projects.locator("span").isVisible(), false,
      "Collapsed Projects must display the icon without its label");
    assert.equal(await projects.evaluate(node => getComputedStyle(node, "::after").content), "none");
    assert.equal(await projects.getAttribute("href"), "?screen=02");
    await page.getByRole("button", { name: "Expand sidebar", exact: true }).click();
    await projects.getByText("Projects", { exact: true }).waitFor();
    const account = page.getByRole("button", { name: "Account", exact: true });
    await account.click();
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
    await page.getByRole("button", { name: "Restore" }).waitFor();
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
    await page.evaluate(() => { window.deferNotifications = true; });
    const notification = page.getByRole("button", { name: "Notifications" });
    await notification.click();
    await page.waitForFunction(() => window.requests.length === 1);
    await notification.click();
    await notification.click();
    await page.waitForFunction(() => window.requests.length === 2);
    await page.evaluate(() => { window.requests[1]([]); window.requests[0](["stale"]); });
    await page.getByText("You're all caught up!", { exact: true }).waitFor();
    assert.equal(await page.getByRole("link", { name: "Review projects" }).count(), 0);
    console.log("Toolbar ownership: Account cancel/save/validation, sidebar, native maximization, and stale notification guard passed.");
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
