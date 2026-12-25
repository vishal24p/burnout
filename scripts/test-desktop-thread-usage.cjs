const assert = require("node:assert/strict");
const { chromium } = require("playwright");
const root = (process.env.BURNOUT_FIXTURE_URL || "http://127.0.0.1:8396") + "/desktop/ui-dist/index.html?screen=";

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM,
    args: ["--no-sandbox"],
  });
  try {
    const page = await browser.newPage();
    await page.addInitScript(() => {
      const project = "C:/Fixture/Approved";
      const make = (id, title, parent_id, role, model, tokens, estimated_credits, days = 0, partial = false) => ({
        id, title, parent_id, role, partial,
        timestamp: new Date(Date.now() - days * 86400000).toISOString(),
        usage: [{ model, effort: "high", tokens, estimated_credits }],
      });
      window.__TAURI_INTERNALS__ = {
        async invoke(command) {
          if (command === "project_folder_available") return true;
          if (command !== "snapshot") return null;
          return {
            setup: true, sourceAvailable: true,
            usage: {
              projects: {
                [project]: [
                  {
                    ...make("root", "Main session", null, null, "main-model", 1000, 1),
                    usage: [
                      { model: "main-model", effort: "high", tokens: 400, estimated_credits: 0.4 },
                      { model: "main-model-later", effort: "high", tokens: 600, estimated_credits: 0.6 },
                    ],
                  },
                  make("child", "Builder session", "root", "security-auditor", "builder-model", 2000, 2),
                  make("deep", "Reviewer session", "child", "doc_verifier", "review-model", 3000, 3),
                  make("deep", "Reviewer session", "child", "doc_verifier", "review-model", 3000, 3),
                  { ...make("fallback", "Root-linked session", "missing-middle", "doc_verifier", "via-session-id", 0, 0), root_id: "root" },
                  make("partial", "Partial session", "root", "Subagent (role not recorded)", "unknown-model", 500, null, 0, true),
                  make("old", "Past session", "root", "security-auditor", "old-model", 4000, 4, 30),
                  make("unrelated", "Unrelated session", "missing", "security-auditor", "unrelated-model", 5000, 5),
                  make("a", "Cycle A", "b", null, "cycle-a-model", 700, 0.7),
                  make("b", "Cycle B", "a", "Main agent", "cycle-b-model", 800, 0.8),
                ],
                "C:/Fixture/Separate": [
                  make("other", "Separate project", "root", "security-auditor", "cross-project-model", 9000, 9),
                ],
              },
              pending: ["C:/Fixture/Private"],
            },
          };
        },
      };
    });
    await page.goto(root + "03&project=C%3A%2FFixture%2FApproved&session=root");
    const detail = page.getByRole("region", { name: "Usage details" });
    const metrics = page.locator(".project-metrics .metric");
    const tokens = detail.locator(".detail-facts strong").first();
    await tokens.waitFor({ timeout: 5000 });
    const sessions = page.getByRole("region", { name: "Sessions", exact: true });
    const family = sessions.locator(".session-family").filter({
      has: page.getByRole("button", { name: /Main session/ }),
    });
    await family.waitFor({ timeout: 5000 });
    assert.equal(await metrics.nth(2).textContent(), "4", "headline and navigation count the same session families");
    assert.equal(await sessions.locator(".session-family").count(), 4);
    assert.equal(await sessions.getByRole("button", { name: /Builder session|Reviewer session/ }).count(), 0,
      "linked subagents are not separately selectable");
    assert.equal(await tokens.textContent(), "6.5K", "one family includes each recorded thread once");
    assert.equal(await detail.locator(".detail-cost strong").textContent(), "6.00",
      "finite credit rows still total when another linked thread is partial");
    await detail.getByText(/Incomplete usage/).waitFor({ timeout: 5000 });
    const orchestrator = detail.locator(".role-usage").filter({
      has: page.getByText("Orchestrator", { exact: true }),
    });
    await orchestrator.waitFor({ timeout: 5000 });
    if (!await orchestrator.evaluate(node => node.open)) await orchestrator.locator("summary").click();
    const rootModels = await orchestrator.locator(".fold-content").innerText();
    assert.match(rootModels, /main-model·/);
    assert.match(rootModels, /main-model-later·/);
    assert.doesNotMatch(rootModels, /builder-model/);
    assert.equal(await detail.locator(".session-subagents").count(), 0, "subagent names must not be rendered");
    for (const title of ["Builder session", "Reviewer session", "Partial session", "Root-linked session"])
      assert.equal(await detail.getByText(title, { exact: true }).count(), 0);
    // Value: protects=usage breakdown still labels missing identity Unknown role and shows the verified-thread-type note; fails_when=null roles render blank or the old unidentified-role sentence remains; why_new=this file now asserts Subagent (role not recorded) and no longer waits for Unknown role; seam=none; no_claim=parser assignment of those labels (fixture injects snapshot roles)
    for (const role of ["security-auditor", "doc_verifier", "Subagent (role not recorded)"])
      await detail.locator(".usage-groups").getByText(role, { exact: true }).waitFor({ timeout: 5000 });
    await detail.getByText("Share of estimated credits. Roles use recorded names or verified thread types; missing identity remains Unknown role.", { exact: true }).waitFor({ timeout: 5000 });
    await detail.getByRole("button", { name: "By model" }).click();
    for (const model of ["main-model", "builder-model", "review-model", "unknown-model"])
      await detail.locator(".usage-groups").getByText(model, { exact: true }).waitFor({ timeout: 5000 });
    for (const model of ["old-model", "cross-project-model", "unrelated-model"])
      assert.equal(await detail.getByText(model, { exact: true }).count(), 0);
    assert.equal(await metrics.first().textContent(), "13K", "project totals count each thread once");
    const search = sessions.getByRole("searchbox", { name: "Search sessions" });
    await search.fill("doc_verifier");
    assert.equal(await sessions.getByRole("button", { name: /Main session/ }).isVisible(), true);
    assert.equal(await sessions.getByRole("button", { name: /Reviewer session/ }).count(), 0);
    await search.clear();
    await detail.getByRole("button", { name: "Next session" }).click();
    await detail.getByRole("heading", { name: "Unrelated session" }).waitFor();
    await page.goto(root + "03&project=C%3A%2FFixture%2FApproved&session=child");
    await detail.getByRole("heading", { name: "Main session" }).waitFor();
    await page.getByRole("button", { name: /Cycle A/ }).click();
    assert.equal(await tokens.textContent(), "0.7K", "cyclic linkage does not imply ancestry");
    await detail.getByText("Parent thread not available in this project and period.", { exact: true }).waitFor({ timeout: 5000 });
    await detail.locator(".usage-groups").getByText("Unknown role", { exact: true }).waitFor({ timeout: 5000 });
    await page.getByRole("button", { name: /Cycle B/ }).click();
    await detail.locator(".usage-groups").getByText("Main agent", { exact: true }).waitFor({ timeout: 5000 });
    await page.getByRole("button", { name: /All sessions/ }).first().click();
    assert.equal(await detail.locator(".total-row").innerText().then(t => t.includes("13K")), true);
    console.log("Session and project totals: linked models, nested subagents, date/project isolation, partial rows and cycles passed.");
  } finally {
    await browser.close();
  }
})().catch(error => {
  console.error(error);
  process.exitCode = 1;
});
