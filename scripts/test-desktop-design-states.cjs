const assert = require("node:assert/strict");
const { chromium } = require("playwright");
const states = require("../frontend/src/design-states.json");

const root =
  (process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396") +
  "/desktop/ui-dist/index.html?screen=";
const project = "C:/Actual Project";
const pending = "C:/Pending Project";
const id = "session-real";
const property = (key) => sessionStorage.getItem(key);

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM,
    args: ["--no-sandbox"],
  });
  try {
    for (const [route, { view, state }] of Object.entries(states)) {
      const page = await browser.newPage({
        viewport: { width: 1280, height: 800 },
      });
      const errors = [];
      page.on("pageerror", (error) => errors.push(error.message));
      await page.addInitScript(
        ({ route, project, pending, id }) => {
          if (route === "02")
            localStorage.setItem("burnout.sidebarCollapsed", "true");
          if (route === "13") localStorage.setItem("burnout.theme.v1", "Light");
          const fail = new Set(["15", "17", "18", "19", "27"]);
          let holdFirstSnapshot = ["01", "02", "03", "06", "11", "12", "13", "14", "21", "25", "26", "32"].includes(route);
          let limits = 0;
          window.__TAURI_INTERNALS__ = {
            invoke: async (name, args) => {
              if (name === "profile_name") return "Fixture Account";
              if (name === "project_folder_available") return route !== "37";
              if (name === "quit_burnout") {
                sessionStorage.setItem("quit", "yes");
                return null;
              }
              if (name === "account_limits") {
                if (["28", "29", "31"].includes(route) && limits++ === 0)
                  throw Error("fixture limits unavailable");
                return {
                  plan: "Fixture",
                  primary: {
                    used_percent: route === "30" ? 100 : 34,
                    window_minutes: 300,
                  },
                };
              }
              if (name === "change") {
                const op = args.op;
                if (route === "35") throw Error("fixture write failure");
                if (
                  route === "36" &&
                  op === "approve" &&
                  !sessionStorage.getItem("retry")
                ) {
                  sessionStorage.setItem("retry", "yes");
                  throw Error("fixture approval write failure");
                }
                if (["24", "41"].includes(route) && op === "forget")
                  throw Error("fixture history write failure");
                sessionStorage.setItem("last-op", op);
                return null;
              }
              assertName(name);
              if (fail.has(route)) throw Error("fixture read failure");
              if (
                route === "31" &&
                sessionStorage.getItem("refresh-armed") &&
                !sessionStorage.getItem("allow-refresh")
              )
                throw Error("fixture refresh failure");
              if (holdFirstSnapshot) {
                await new Promise((resolve) =>
                  window.addEventListener("fixture-snapshot-ready", resolve, { once: true }),
                );
                holdFirstSnapshot = false;
              }
              const stopped =
                sessionStorage.getItem("last-op") === "stop-project";
              const timestamp = new Date(
                Date.now() - (route === "20" ? 90 : 0) * 86400000,
              ).toISOString();
              const session = {
                id,
                title: "Actual recorded session",
                timestamp,
                role: "developer",
                partial: ["34", "38"].includes(route),
                latest_turn_interrupted: route === "38",
                usage: [
                  {
                    model: "fixture-model",
                    effort: "high",
                    tokens: 1847,
                    estimated_credits: ["33", "34", "38"].includes(route)
                      ? null
                      : 1.7,
                  },
                ],
              };
              return {
                setup: !["21", "39"].includes(route),
                paused:
                  ["23"].includes(route) ||
                  sessionStorage.getItem("last-op") === "pause",
                sourceAvailable: !["22", "39"].includes(route),
                approved: stopped ? [] : [project],
                stopped: stopped ? [project] : [],
                usage: {
                  projects: ["16", "28"].includes(route)
                    ? {}
                    : { [project]: [session] },
                  pending: ["08", "26", "36"].includes(route) ? [pending] : [],
                },
              };
            },
          };
          function assertName(name) {
            if (name !== "snapshot") throw Error("Unexpected IPC: " + name);
          }
        },
        { route, project, pending, id },
      );
      if (route === "31") await page.clock.install();
      const query =
        view === "03"
          ? "&project=" + encodeURIComponent(project) + "&session=" + id
          : "";
      if (route === "40" || route === "41") {
        await page.goto(root + "24");
        await page.getByLabel("Type DELETE to confirm").fill("DELETE");
        await page
          .getByRole("button", { name: "Delete history", exact: true })
          .click();
        await page.waitForURL("**/index.html?screen=" + route);
      } else {
        await page.goto(root + route + query);
      }
      await page.locator(".burnout-titlebar").waitFor();
      assert.equal(
        await page.locator("html").getAttribute("data-design-state"),
        state,
      );
      if (["02", "12"].includes(route)) {
        const loading = page.locator(".projects-skeleton");
        await loading.waitFor({ state: "visible", timeout: 5000 });
        assert.equal(await page.locator("main > #content").isVisible(), false,
          "Projects must not render its real rows beneath the skeleton");

        assert.equal(await loading.locator(".state-row[aria-hidden=true]").count(), 9);
        assert.equal(await page.locator("main").getAttribute("aria-busy"), "true");
        assert.equal(await page.locator('#burnout-navigation img[alt="Burnout logo"]').count(), 0);
        assert.equal(await page.getByRole("link", { name: "Overview" }).isVisible(), true);
        const [loaderBox, sidebarBox] = await Promise.all([
          loading.boundingBox(),
          page.locator("#burnout-navigation").boundingBox(),
        ]);
        assert.ok(loaderBox.x >= sidebarBox.x + sidebarBox.width, "loading stays inside Projects");
        await page.evaluate(() =>
          window.dispatchEvent(new Event("fixture-snapshot-ready")),
        );
        await loading.waitFor({ state: "detached" });
        assert.equal(await page.locator("main").getAttribute("aria-busy"), null);
      } else if (["01", "03", "06", "11", "13", "14", "21", "25", "26", "32"].includes(route)) {
        const skeleton = page.locator("main .live-loader.loading-skeleton");
        await skeleton.waitFor({ state: "visible", timeout: 5000 });
        if (["06", "14"].includes(route)) {
          assert.equal(await page.locator("main > .settings-layout").isVisible(), false,
            "Settings must not render its real cards beneath the skeleton");
          assert.deepEqual(await skeleton.getByRole("heading", { level: 2 }).allTextContents(),
            ["Monitoring", "Privacy and storage", "Data sources"]);
          assert.deepEqual(await skeleton.locator(".skeleton-settings > section").evaluateAll(groups =>
            groups.map(group => group.querySelectorAll(".skeleton-setting").length)), [4, 3, 1]);
        }

        assert.equal(await page.locator("main").getAttribute("aria-busy"), "true");
        const box = await skeleton.boundingBox();
        const main = await page.locator("main").boundingBox();
        assert.ok(box.x >= main.x && box.x + box.width <= main.x + main.width + 1);
        if (["01", "03", "11", "13"].includes(route)) {
          const metrics = skeleton.locator(".metrics, .skeleton-metrics");
          const borders = await metrics.evaluate(row =>
            [row, ...row.children].flatMap(node => {
              const css = getComputedStyle(node);
              return [css.borderTopWidth, css.borderBottomWidth, css.borderLeftWidth, css.borderRightWidth];
            }),
          );
          assert.ok(borders.every(width => width === "0px"), "loading metric placeholders have no divider lines");
        }
        if (route === "32") {
          assert.equal(await skeleton.locator("progress:not([value])").count(), 1);
          assert.equal(await skeleton.getByText(/files read/).count(), 0);
        } else {
          assert.ok(await skeleton.locator(".sk").count() > 0);
        }
        await page.evaluate(() =>
          window.dispatchEvent(new Event("fixture-snapshot-ready")),
        );
        await skeleton.waitFor({ state: "detached" });
        assert.equal(await page.locator("main").getAttribute("aria-busy"), null);
      }
      const lines = {
        15: "Couldn't load usage",
        16: "No monitored projects yet",
        17: "Couldn't load project",
        18: "Couldn't load settings",
        19: "Couldn't load projects",
        20: "No sessions in this date range",
        22: "Session folder cannot be read.",
        23: "Monitoring paused",
        24: "Delete local history?",
        25: "Monitoring permissions",
        26: "System tray",
        27: "Burnout couldn't start",
        28: "No usage in this date range",
        30: "An observed limit is exhausted. Local monitoring remains available.",
        33: "Estimated credits are unavailable for some models or records.",
        34: "This session has incomplete telemetry. Its final outcome is unknown.",
        37: "Project folder unavailable",
        38: "Codex recorded that the latest turn was interrupted. Saved usage is still available.",
        39: "No readable session directory found",
        40: "Local history deleted",
        41: "Couldn't delete local history",
      };
      if (lines[route])
        await page.getByText(lines[route], { exact: true }).first().waitFor();
      if (["08", "36"].includes(route)) {
        await page
          .getByRole("dialog")
          .getByText("Pending Project", { exact: true })
          .waitFor();
        if (route === "36") {
          await page
            .getByRole("button", { name: "Allow monitoring", exact: true })
            .click();
          await page
            .getByText(
              "Couldn't save your choice. Try again or decide later.",
              { exact: true },
            )
            .waitFor();
          await page
            .getByRole("button", { name: "Allow monitoring", exact: true })
            .click();
          await page.waitForURL("**/index.html?screen=02");
          assert.equal(await page.evaluate(property, "last-op"), "approve");
        }
      }
      if (route === "20") {
        await page.getByRole("button", { name: "Change date range" }).click();
        await page.locator("#date-pop").waitFor({ state: "visible" });
      }
      if (route === "24") {
        await page.getByLabel("Type DELETE to confirm").fill("DELETE");
        await page
          .getByRole("button", { name: "Delete history", exact: true })
          .click();
        await page.waitForURL("**/index.html?screen=41");
      }
      if (route === "25") {
        await page.getByRole("button", { name: "Stop monitoring" }).click();
        await page.getByText("Stopped", { exact: true }).waitFor();
        assert.equal(await page.evaluate(property, "last-op"), "stop-project");
        await page
          .getByRole("button", { name: "Allow monitoring", exact: true })
          .click();
        await page.getByRole("button", { name: "Stop monitoring" }).waitFor();
        assert.equal(await page.evaluate(property, "last-op"), "allow-project");
      }
      if (route === "26") {
        // Value: protects=Tray notification Allow opens the Monitor this project dialog; fails_when=Allow closes the panel and no dialog appears; why_new=Tray previously mounted no ApprovalDialog; seam=none; no_claim=approve IPC after dialog confirm
        await page.getByRole("button", { name: /^Notifications/ }).click();
        await page.getByRole("button", { name: /Allow monitoring for Pending Project/ }).click();
        await page.getByRole("dialog").getByText("Monitor this project?", { exact: true }).waitFor();
        await page.getByRole("button", { name: "Close — decide later" }).click();
        await page.getByRole("dialog").waitFor({ state: "hidden" });
        await page.getByRole("button", { name: "Pause monitoring" }).click();
        await page.getByRole("button", { name: "Resume monitoring" }).waitFor();
        await page.getByRole("button", { name: "Quit Burnout" }).click();
        await page.waitForFunction(
          () => sessionStorage.getItem("quit") === "yes",
        );
      }
      if (route === "29") {
        await page.getByRole("button", { name: "Retry", exact: true }).click();
        await page.getByRole("meter").first().waitFor();
      }
      if (route === "31") {
        await page.evaluate(() =>
          sessionStorage.setItem("refresh-armed", "yes"),
        );
        await page.clock.runFor(21000);
        await page
          .getByText("Couldn't refresh usage", { exact: true })
          .waitFor();
        await page.evaluate(() =>
          sessionStorage.setItem("allow-refresh", "yes"),
        );
        await page
          .locator(".refresh-failure")
          .getByRole("button", { name: "Retry", exact: true })
          .click();
        await page
          .getByText("Couldn't refresh usage", { exact: true })
          .waitFor({ state: "detached" });
      }
      if (route === "35") {
        await page.getByRole("switch", { name: "Start with Windows" }).click();
        await page
          .getByText("Could not save this change. Try again.", { exact: true })
          .waitFor();
        assert.equal(
          await page
            .getByRole("switch", { name: "Start with Windows" })
            .getAttribute("aria-checked"),
          "false",
        );
      }
      if (view === "03" && !["17", "20"].includes(route)) {
        await page
          .getByRole("heading", { name: "Actual Project", exact: true })
          .waitFor();
        await page
          .getByText("Actual recorded session", { exact: true })
          .first()
          .waitFor();
      }
      // Value: protects=screen 42 renders Story narrative from the live snapshot; fails_when=route 42 loads chrome only or keeps the skeleton; why_new=design-states only smoke-checked titlebar and data-design-state; seam=none; no_claim=chip focus or empty-range copy
      if (route === "42") {
        await page.getByRole("heading", { name: "Story", exact: true }).waitFor();
        await page.getByText("Everything in this period came from", { exact: false }).waitFor();
        await page.locator(".story-chip", { hasText: "Actual Project" }).waitFor();
        await page.getByText("you logged", { exact: false }).waitFor();
      }
      assert.equal(
        await page.getByText("Paperroom", { exact: true }).count(),
        0,
        state,
      );
      assert.deepEqual(errors, [], state);
      console.log(route, state, "passed");
      await page.close();
    }
  } finally {
    await browser.close();
  }
})().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
