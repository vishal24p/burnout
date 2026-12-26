const assert = require("node:assert/strict");
const { register } = require("node:module");
const { pathToFileURL } = require("node:url");
const path = require("node:path");

register(
  "data:text/javascript," +
    encodeURIComponent(`
      export async function resolve(specifier, context, nextResolve) {
        try {
          return await nextResolve(specifier, context);
        } catch (error) {
          if (
            error?.code === "ERR_MODULE_NOT_FOUND" &&
            specifier.startsWith(".") &&
            !/\\.[A-Za-z0-9]+$/.test(specifier)
          ) {
            return nextResolve(specifier + ".ts", context);
          }
          throw error;
        }
      }
    `),
  pathToFileURL(__filename),
);

const root = path.join(__dirname, "..", "frontend", "src");
const load = (rel) => import(pathToFileURL(path.join(root, rel)).href);

(async () => {
  const { sumCredits, addRowCredits, formatCredits, totals } = await load("screens/project-format.ts");
  assert.equal(formatCredits(1.2), "1.20");
  assert.equal(formatCredits(NaN), "—");
  assert.equal(addRowCredits(1, NaN), 1);
  assert.equal(addRowCredits(1, 0.5), 1.5);
  assert.equal(sumCredits([]), 0);
  assert.ok(Number.isNaN(sumCredits([["r", "m", "e", 1, NaN]])));
  assert.ok(Number.isNaN(sumCredits([["r", "m", "e", 1, 1], ["r", "m", "e", 1, NaN]])));
  assert.deepEqual(totals([["r", "m", "e", 2, 1], ["r", "m", "e", 3, 1]]), [5, 2]);
  assert.ok(Number.isNaN(totals([["r", "m", "e", 2, 1], ["r", "m", "e", 3, NaN]])[1]));
  assert.ok(Number.isNaN(totals([["r", "m", "e", 2, NaN]])[1]));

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
  assert.equal(nm.monitoringBlocked({ usage: { errors: 1 } }), false);
  assert.deepEqual(nm.blockedMessage({ paused: true })[0], "Monitoring is paused");
  assert.deepEqual(nm.interpretSnapshot({ usage: { pending: ["/a"], errors: 1 } }).pending, ["/a"]);
  assert.equal(nm.interpretSnapshot({ usage: { pending: [], errors: 1 } }).incomplete, true);
  assert.equal(nm.interpretSnapshot({ usage: { pending: [], errors: 0 } }).incomplete, false);
  assert.equal(nm.bellAriaLabel(2), "Notifications, 2 pending");
  assert.equal(nm.pendingCount(false, ["/a"], ["/a", "/b"]), 2);

  const { usageStory } = await load("screens/UsageStory-model.ts");
  const storyProjects = projectRows({
    usage: {
      projects: {
        "C:/alpha": [
          {
            id: "a1",
            role: "worker",
            timestamp: "2026-12-10T12:00:00Z",
            usage: [{ model: "gpt-a", effort: "high", tokens: 2000, estimated_credits: 3 }],
          },
        ],
        "C:/beta": [
          {
            id: "b1",
            timestamp: "2026-12-11T12:00:00Z",
            usage: [{ model: "gpt-b", effort: "low", tokens: 1000, estimated_credits: 1 }],
          },
        ],
        "C:/old": [
          {
            id: "o1",
            role: "reviewer",
            timestamp: "2026-11-01T12:00:00Z",
            usage: [{ model: "old-model", effort: "low", tokens: 9000, estimated_credits: 9 }],
          },
        ],
      },
    },
  });
  const textOf = (story) => story.blocks.flatMap((block) => block.parts.map((part) => part.value ?? part.name)).join("");
  const idsOf = (story) => story.blocks.map((block) => block.id);

  // Value: protects=usageStory empty range returns the empty block and no lead; fails_when=zero in-range sessions still emit lead/ranking copy; why_new=frontend units never called usageStory; seam=none; no_claim=Story DOM empty copy (unit only)
  const emptyStory = usageStory(storyProjects, "2026-10-01", "2026-10-02", null);
  assert.deepEqual(idsOf(emptyStory), ["empty"]);
  assert.match(textOf(emptyStory), /No Codex usage was recorded/);
  assert.equal(emptyStory.projects.length, 0);

  // Value: protects=usageStory ranks in-range projects by credits and drops out-of-range sessions; fails_when=old sessions leak into totals or ranking order flips; why_new=no test covered narrative generation; seam=none; no_claim=chip click wiring (model only)
  const rankedStory = usageStory(storyProjects, "2026-12-10", "2026-12-12", null);
  assert.deepEqual(idsOf(rankedStory).slice(0, 2), ["lead", "ranking"]);
  assert.deepEqual(rankedStory.projects.map((slice) => slice.path), ["C:/alpha", "C:/beta"]);
  assert.match(textOf(rankedStory), /Most activity landed in alpha/);
  assert.match(textOf(rankedStory), /followed by beta/);
  assert.doesNotMatch(textOf(rankedStory), /old-model|reviewer/);
  assert.match(textOf(rankedStory), /gpt-a did the heavy lifting/);
  assert.match(textOf(rankedStory), /The worker role showed up most often/);

  // Value: protects=usageStory focusPath adds focus-lead and scopes model/role to that project; fails_when=focus still narrates the other project's model or omits focus-lead; why_new=no test covered project focus; seam=none; no_claim=aria-pressed chip state (model only)
  const focusStory = usageStory(storyProjects, "2026-12-10", "2026-12-12", "C:/beta");
  assert.ok(idsOf(focusStory).includes("focus-lead"));
  assert.match(textOf(focusStory), /Focused on beta/);
  assert.match(textOf(focusStory), /In this project, gpt-b did the heavy lifting/);
  assert.doesNotMatch(textOf(focusStory), /gpt-a did the heavy lifting/);
  assert.equal(focusStory.focusPath, "C:/beta");

  // Value: protects=usageStory single active project uses the single-project block; fails_when=one project still emits ranking copy; why_new=ranking test only covers two projects; seam=none; no_claim=sidebar navigation to Story
  const singleStory = usageStory(
    storyProjects.filter((project) => project.path === "C:/alpha"),
    "2026-12-10",
    "2026-12-12",
    null,
  );
  assert.ok(idsOf(singleStory).includes("single-project"));
  assert.equal(idsOf(singleStory).includes("ranking"), false);
  assert.match(textOf(singleStory), /Everything in this period came from alpha/);

  // Value: protects=usageStory ignores a focusPath that is not in the ranked in-range set; fails_when=stale focus still emits focus-lead for a missing project; why_new=focus test only covers a matching path; seam=none; no_claim=applyRange clearing focus in the Svelte view
  const staleFocus = usageStory(storyProjects, "2026-12-10", "2026-12-12", "C:/missing");
  assert.equal(idsOf(staleFocus).includes("focus-lead"), false);
  assert.equal(staleFocus.focusPath, "C:/missing");
  assert.match(textOf(staleFocus), /gpt-a did the heavy lifting/);

  // Value: protects=usageStory omits estimated credits when no row has finite credits; fails_when=all-null credits print 0.00; why_new=lead previously used totals() which treats missing credits as 0; seam=none; no_claim=priced credit formatting
  const unpriced = projectRows({
    usage: {
      projects: {
        "C:/plain": [
          {
            id: "p1",
            timestamp: "2026-12-10T12:00:00Z",
            usage: [{ model: "gpt-a", effort: "high", tokens: 2000, estimated_credits: null }],
          },
        ],
      },
    },
  });
  const unpricedStory = usageStory(unpriced, "2026-12-10", "2026-12-12", null);
  assert.doesNotMatch(textOf(unpricedStory), /estimated credits|0\.00/);

  // Value: protects=usageStory skips the role block when the top role is Unknown role; fails_when=Story names Unknown role as the most common role; why_new=skip checked Unknown, rows use Unknown role; seam=none; no_claim=named role share copy
  assert.doesNotMatch(textOf(usageStory(unpriced, "2026-12-10", "2026-12-12", null)), /Unknown role/);

  // Value: protects=usageStory ranks projects by tokens even when one project is unpriced; fails_when=unpriced token-thousands outrank a priced project's credits; why_new=ranking previously mixed credits with tokens; seam=none; no_claim=credit totals in the lead sentence
  const mixed = projectRows({
    usage: {
      projects: {
        "C:/priced": [
          {
            id: "pr1",
            role: "worker",
            timestamp: "2026-12-10T12:00:00Z",
            usage: [{ model: "gpt-priced", effort: "high", tokens: 200000, estimated_credits: 10 }],
          },
        ],
        "C:/unpriced": [
          {
            id: "up1",
            role: "worker",
            timestamp: "2026-12-10T12:00:00Z",
            usage: [{ model: "gpt-unpriced", effort: "high", tokens: 50000, estimated_credits: null }],
          },
        ],
      },
    },
  });
  const mixedStory = usageStory(mixed, "2026-12-10", "2026-12-12", null);
  assert.deepEqual(mixedStory.projects.map((slice) => slice.path), ["C:/priced", "C:/unpriced"]);
  assert.match(textOf(mixedStory), /Most activity landed in priced/);
  assert.match(textOf(mixedStory), /gpt-priced did the heavy lifting/);

  console.log("Frontend unit tests: project-format, usage-role, usage-data rows, notification-model, usageStory passed.");
})().catch((error) => {
  console.error(error);
  process.exit(1);
});