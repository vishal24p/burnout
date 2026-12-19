const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const base = (process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396") + "/desktop/ui-dist/index.html?screen=";

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM, args: ["--no-sandbox"] });
  try {
    const page = await browser.newPage();
    await page.addInitScript(() => {
      const flag = (key) => sessionStorage.getItem(key) === "yes";
      window.__TAURI__ = { app: { getVersion: async () => "0.1.20" } };
      window.__TAURI_INTERNALS__ = { invoke: async (cmd, { op } = {}) => {
        if (cmd === "profile_name") return "Fixture Account";
        if (cmd === "snapshot") return {
          setup: true, paused: flag("paused"), sourceAvailable: flag("source"),
          startWithWindows: flag("startup"), keepInTray: false,
          notificationsEnabled: false, autoTrackProjects: false,
          usage: { projects: {}, pending: [] },
        };
        if (cmd !== "change") return null;
        if (op === "choose") {
          if (!flag("choose")) return false;
          sessionStorage.setItem("source", "yes");
        }
        if (op === "startup_on") {
          if (!flag("save")) throw Error("fixture save refused");
          sessionStorage.setItem("startup", "yes");
        }
        if (op === "pause") sessionStorage.setItem("paused", "yes");
        if (op === "resume") sessionStorage.setItem("paused", "no");
        if (op === "forget") {
          sessionStorage.setItem("historyAttempts", String(Number(sessionStorage.getItem("historyAttempts")) + 1));
          if (!flag("delete")) throw Error("fixture deletion refused");
        }
        return true;
      } };
    });
    const button = (name) => page.getByRole("button", { name, exact: true });
    const text = (value) => page.getByText(value, { exact: true });

    await page.goto(base + "06");
    await text("v0.1.20").waitFor();
    await text("Session folder cannot be read.").waitFor();
    await page.evaluate(() => { window.sameDocument = true; });
    await button("Choose folder").click();
    assert.equal(await page.evaluate(() => window.sameDocument), true, "picker cancellation must not reload");
    await page.evaluate(() => sessionStorage.setItem("choose", "yes"));
    await button("Choose folder").click();
    await text("Connected to local session files").waitFor();

    const startup = page.getByRole("switch", { name: "Start with Windows" });
    await startup.click();
    await text("Could not save this change. Try again.").waitFor();
    assert.equal(await startup.getAttribute("aria-checked"), "false");
    await page.evaluate(() => sessionStorage.setItem("save", "yes"));
    await startup.click();
    await text("Could not save this change. Try again.").waitFor({ state: "detached" });
    assert.equal(await startup.getAttribute("aria-checked"), "true");

    await button("Pause monitoring").click();
    await button("Resume monitoring").waitFor();
    assert.equal(page.url(), base + "06", "pause must not leave the canonical Settings page");

    await page.goto(base + "02");
    await button("Account").click();
    const account = page.locator("#burnout-account");
    await account.getByRole("link", { name: "Settings", exact: true }).click();
    await button("Resume monitoring").waitFor();
    assert.equal(page.url(), base + "06", "Account Settings must open canonical Settings even while paused");
    await text("v0.1.20").waitFor();
    await button("Resume monitoring").click();
    await page.waitForURL(base + "06");

    await button("Manage data").click();
    const confirmation = page.getByPlaceholder("DELETE", { exact: true });
    await confirmation.fill("delete");
    assert.equal(await button("Delete history").isDisabled(), true);
    await confirmation.fill("DELETE");
    await page.keyboard.press("Escape");
    await page.waitForURL(base + "06");
    assert.equal(await page.evaluate(() => sessionStorage.getItem("historyAttempts")), null);

    await button("Manage data").click();
    await confirmation.fill("DELETE");
    await button("Delete history").click();
    await page.waitForURL(base + "41");
    await page.getByRole("heading", { name: "Couldn't delete local history", exact: true }).waitFor();
    await button("Try again").click();
    await confirmation.fill("DELETE");
    await page.evaluate(() => sessionStorage.setItem("delete", "yes"));
    await button("Delete history").click();
    await page.waitForURL(base + "40");
    await page.getByRole("heading", { name: "Local history deleted", exact: true }).waitFor();
    assert.equal(await page.evaluate(() => sessionStorage.getItem("historyAttempts")), "2");
    await button("Done").click();
    await page.waitForURL(base + "06");

    await page.goto(base + "40");
    await page.waitForURL(base + "06");
    assert.equal(await page.getByRole("heading", { name: "Local history deleted", exact: true }).count(), 0);
    console.log("Svelte Settings: live version, picker, failed save recovery, pause/resume, and history confirmation/results passed.");
  } finally { await browser.close(); }
})().catch((error) => { console.error(error); process.exitCode = 1; });
