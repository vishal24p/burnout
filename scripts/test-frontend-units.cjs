const assert = require("node:assert/strict");
const { pathToFileURL } = require("node:url");
const path = require("node:path");

const root = path.join(__dirname, "..", "frontend", "src");
const load = (rel) => import(pathToFileURL(path.join(root, rel)).href);

(async () => {
  const { sumCredits, addRowCredits, formatCredits, totals } = await load("screens/project-format.ts");
  assert.equal(formatCredits(1.2), "1.20");
  assert.equal(formatCredits(NaN), "—");
  assert.equal(addRowCredits(1, NaN), 1);
  assert.equal(addRowCredits(1, 0.5), 1.5);
  assert.ok(Number.isNaN(sumCredits([["r", "m", "e", 1, NaN]])));
  assert.equal(sumCredits([["r", "m", "e", 1, 1], ["r", "m", "e", 1, NaN]]), 1);
  assert.deepEqual(totals([["r", "m", "e", 2, 1], ["r", "m", "e", 3, NaN]]), [5, 1]);

  const { recordedRole, usageRowRole } = await load("controls/usage-role.ts");
  assert.equal(recordedRole(" worker "), "worker");
  assert.equal(recordedRole("  "), null);
  assert.equal(usageRowRole("worker"), "worker");
  assert.equal(usageRowRole(null), "Unknown role");

  const { projectRows } = await load("controls/usage-data.js");
  const rows = projectRows({
    usage: {
      projects: {
        "C:/p": [
          {
            id: "s1",
            role: "  reviewer ",
            timestamp: "2026-12-19T12:00:00Z",
            usage: [{ model: "gpt-6-luna", effort: "high", tokens: 1000, estimated_credits: 1 }],
          },
          { id: "s2", timestamp: "2026-12-19T12:00:00Z", usage: [{ model: "m", effort: "h", tokens: 1 }] },
        ],
      },
    },
  });
  assert.equal(rows[0].sessions[0].role, "reviewer");
  assert.equal(rows[0].sessions[0].rows[0][0], "reviewer");
  assert.equal(rows[0].sessions[1].rows[0][0], "Unknown role");

  const nm = await load("components/notification-model.ts");
  assert.equal(nm.shortPath("x".repeat(60)).length, 49);
  assert.ok(nm.monitoringBlocked({ usage: { errors: 1 } }));
  assert.deepEqual(nm.blockedMessage({ paused: true })[0], "Monitoring is paused");
  assert.deepEqual(nm.interpretSnapshot({ usage: { pending: ["/a"], errors: 0 } }).pending, ["/a"]);
  assert.equal(nm.bellAriaLabel(2), "Notifications, 2 pending");
  assert.equal(nm.pendingCount(false, ["/a"], ["/a", "/b"]), 2);

  console.log("Frontend unit tests: project-format, usage-role, usage-data rows, notification-model passed.");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});