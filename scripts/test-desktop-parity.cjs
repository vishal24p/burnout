const { chromium } = require("playwright");
const { mkdirSync } = require("node:fs");
const { join } = require("node:path");
const assert = require("node:assert/strict");
const routes = [
  "01",
  "02",
  "03",
  "06",
  "21",
  "22",
  "23",
  "24",
  "39",
  "40",
  "41",
];
const base = process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396";
const reference = process.env.BURNOUT_BASELINE_URL;
if (!reference)
  throw new Error(
    "Set BURNOUT_BASELINE_URL to the generated baseline desktop UI URL",
  );
const output = "artifacts/desktop-parity";
mkdirSync(output, { recursive: true });
(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM,
    args: ["--no-sandbox"],
  });
  try {
    for (const theme of ["Dark", "Light"])
      for (const route of routes) {
        const values = [];
        for (const [label, path] of [
          ["before", reference],
          ["after", base + "/desktop/ui-dist"],
        ]) {
          const page = await browser.newPage({
            viewport: { width: 1280, height: 800 },
          });
          await page.clock.setFixedTime(new Date("2026-12-18T12:00:00Z"));
          const errors = [];
          page.on("pageerror", (e) => errors.push(e.message));
          await page.addInitScript(
            ({ route, theme }) => {
              localStorage.setItem("burnout.theme.v1", theme);
              const path = "C:/Example/Project";
              window.__TAURI_INTERNALS__ = {
                invoke: async (cmd) => {
                  if (cmd === "account_limits")
                    return {
                      plan: "Plus",
                      primary: {
                        used_percent: 35,
                        window_minutes: 300,
                        resets_at: 1800000000,
                      },
                    };
                  if (cmd !== "snapshot") return null;
                  return {
                    setup: !["21", "39"].includes(route),
                    displayName: "Vishal",
                    sourceAvailable: !["22", "39"].includes(route),
                    paused: route === "23",
                    usage: {
                      errors: 0,
                      projects: {
                        [path]: [
                          {
                            id: "abc",
                            title: "Example session",
                            timestamp: "2026-12-18T11:00:00Z",
                            usage: [
                              {
                                model: "example",
                                effort: "high",
                                tokens: 1500,
                                estimated_credits: 1.25,
                              },
                            ],
                          },
                        ],
                      },
                      pending: [],
                    },
                  };
                },
              };
              window.__TAURI__ = { app: { getVersion: async () => "0.1.11" } };
            },
            { route, theme },
          );
          await page.goto(
            path +
              (label === "before" ? "/screens/" + route + ".html" : "/index.html?screen=" + route) +
              (route === "03"
                ? (label === "before" ? "?" : "&") + "project=" + encodeURIComponent("C:/Example/Project")
                : ""),
          );
          await page.locator(".burnout-titlebar").waitFor();
          await page.waitForFunction(
            () =>
              !document.documentElement.classList.contains("burnout-loading"),
          );
          await page.evaluate(() => document.fonts.ready);
          await page.waitForTimeout(100);
          assert.deepEqual(errors, [], theme + " " + route + " " + label);
          values.push(
            await page
              .locator("button")
              .filter({ visible: true })
              .evaluateAll((nodes) =>
                nodes.map(
                  (n) => n.getAttribute("aria-label") || n.textContent.trim(),
                ),
              ),
          );
          await page.screenshot({
            path: join(output, theme + "-" + route + "-" + label + ".png"),
            animations: "disabled",
          });
          await page.close();
        }
        assert.deepEqual(
          values[1],
          values[0],
          theme + " " + route + " buttons",
        );
        console.log(theme + " " + route + " matched visible buttons");
      }
  } finally {
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
