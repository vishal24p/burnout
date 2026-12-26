const assert = require("node:assert/strict");
const { chromium } = require("playwright");

const root =
  (process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396") +
  "/desktop/ui-dist/index.html?screen=42";

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM,
    args: ["--no-sandbox"],
  });
  try {
    const page = await browser.newPage({ viewport: { width: 1280, height: 800 } });
    const errors = [];
    page.on("pageerror", (error) => errors.push(error.message));
    await page.addInitScript(() => {
      window.__TAURI_INTERNALS__ = {
        invoke: async (name) => {
          if (name === "profile_name") return "Fixture Account";
          if (name !== "snapshot") return null;
          const stale = sessionStorage.getItem("story-stale") === "yes";
          const days = stale ? 10 : 0;
          const stamp = new Date(Date.now() - days * 86400000).toISOString();
          return {
            setup: true,
            paused: false,
            sourceAvailable: true,
            usage: {
              projects: {
                "C:/alpha": [{
                  id: "a1",
                  title: "Alpha session",
                  timestamp: stamp,
                  role: "worker",
                  usage: [{ model: "gpt-a", effort: "high", tokens: 2000, estimated_credits: 3 }],
                }],
                "C:/beta": [{
                  id: "b1",
                  title: "Beta session",
                  timestamp: stamp,
                  role: "reviewer",
                  usage: [{ model: "gpt-b", effort: "low", tokens: 1000, estimated_credits: 1 }],
                }],
              },
              pending: [],
            },
          };
        },
      };
    });

    // Value: protects=Story narrative is visible after snapshot on screen 42; fails_when=page stays empty or skeleton after load; why_new=design-states only smoke-tested route 42; seam=none; no_claim=usageStory ranking math (unit covered)
    await page.goto(root);
    await page.getByRole("heading", { name: "Story", exact: true }).waitFor({ timeout: 5000 });
    await page.getByText("Most activity landed in", { exact: false }).waitFor({ timeout: 5000 });
    await page.locator(".story-chip", { hasText: "alpha" }).first().waitFor();
    await page.locator(".story-chip", { hasText: "beta" }).first().waitFor();

    // Value: protects=chip click focuses a project and Show all projects restores the ranking; fails_when=aria-pressed stays false or Show all projects never appears; why_new=unit tests cover focusPath in the model only; seam=none; no_claim=Open detail navigation
    await page.locator(".story-chip", { hasText: "beta" }).first().click();
    assert.equal(await page.locator(".story-chip", { hasText: "beta" }).first().getAttribute("aria-pressed"), "true");
    await page.getByText("Focused on", { exact: false }).waitFor({ timeout: 5000 });
    await page.getByRole("button", { name: "Show all projects" }).waitFor();
    await page.getByRole("button", { name: "Show all projects" }).click();
    await page.getByRole("button", { name: "Show all projects" }).waitFor({ state: "detached" });
    await page.getByText("Most activity landed in", { exact: false }).waitFor();
    assert.equal(await page.locator(".story-chip", { hasText: "beta" }).first().getAttribute("aria-pressed"), "false");

    // Value: protects=empty date range shows Story empty copy in the DOM; fails_when=out-of-range sessions still render ranking or the empty paragraph is missing; why_new=unit test no_claim was Story DOM empty copy; seam=none; no_claim=calendar preset wiring beyond Apply
    await page.evaluate(() => sessionStorage.setItem("story-stale", "yes"));
    await page.reload();
    await page.getByRole("heading", { name: "Story", exact: true }).waitFor({ timeout: 5000 });
    await page.getByText("No Codex usage was recorded for", { exact: false }).waitFor({ timeout: 5000 });
    await page.getByText("No project activity in this range.", { exact: true }).waitFor();
    assert.equal(await page.getByText("Most activity landed in", { exact: false }).count(), 0);

    assert.deepEqual(errors, []);
    console.log("Usage Story: narrative, chip focus, and empty-range copy passed.");
  } finally {
    await browser.close();
  }
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
