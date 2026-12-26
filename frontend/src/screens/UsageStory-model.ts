import { projectRows, sessionGroups } from "../controls/usage-data.js";
import { rangeLabel } from "./Overview-model";
import { formatCredits, formatTokens, sumCredits, totals, type UsageRow } from "./project-format";

type Project = ReturnType<typeof projectRows>[number];
type Session = Project["sessions"][number];

export type StoryPart =
  | { kind: "text"; value: string }
  | { kind: "metric"; value: string }
  | { kind: "project"; path: string; name: string };

export type StoryBlock = { id: string; parts: StoryPart[] };

export type ProjectSlice = {
  path: string;
  name: string;
  sessions: number;
  tokens: number;
  credits: number;
};

const visibleSessions = (project: Project, start: string, end: string) =>
  project.sessions.filter((session) => session.date >= start && session.date <= end);

const rowsOf = (sessions: Session[]) => sessions.flatMap((session) => session.rows);

function share(total: number, value: number) {
  if (!Number.isFinite(total) || total <= 0 || !Number.isFinite(value) || value <= 0) return null;
  return Math.round((value / total) * 100);
}

function topBy(rows: UsageRow[], index: 1 | 0, label: string) {
  const tallies = new Map<string, number>();
  for (const row of rows) {
    const key = row[index] || "Unknown";
    tallies.set(key, (tallies.get(key) ?? 0) + row[3]);
  }
  const sorted = [...tallies.entries()].sort((a, b) => b[1] - a[1]);
  if (!sorted.length || sorted[0][1] <= 0) return null;
  const [name, amount] = sorted[0];
  const total = sorted.reduce((sum, [, value]) => sum + value, 0);
  return { name, amount, share: share(total, amount), label };
}

export function usageStory(
  projects: Project[],
  start: string,
  end: string,
  focusPath: string | null,
) {
  const slices: ProjectSlice[] = projects.map((project) => {
    const sessions = visibleSessions(project, start, end);
    const rows = rowsOf(sessions);
    const [tokens] = totals(rows);
    return {
      path: project.path,
      name: project.name,
      sessions: sessionGroups(project.sessions, sessions).length,
      tokens,
      credits: sumCredits(rows),
    };
  });

  const active = slices.filter((slice) => slice.sessions > 0);
  const allRows = projects.flatMap((project) => rowsOf(visibleSessions(project, start, end)));
  const [allTokens] = totals(allRows);
  const allCredits = sumCredits(allRows);
  const sessionCount = active.reduce((total, slice) => total + slice.sessions, 0);
  const ranked = [...active].sort((a, b) => b.tokens - a.tokens);
  const focus = focusPath ? ranked.find((slice) => slice.path === focusPath) ?? null : null;
  const focusRows = focus
    ? rowsOf(projects.find((project) => project.path === focus.path)?.sessions.filter(
        (session) => session.date >= start && session.date <= end,
      ) ?? [])
    : allRows;

  const blocks: StoryBlock[] = [];

  if (!sessionCount) {
    blocks.push({
      id: "empty",
      parts: [
        { kind: "text", value: "No Codex usage was recorded for " },
        { kind: "metric", value: rangeLabel(start, end) },
        { kind: "text", value: ". Try widening the date range or opening Projects to confirm monitoring." },
      ],
    });
    return { period: rangeLabel(start, end), blocks, projects: ranked, focusPath };
  }

  blocks.push({
    id: "lead",
    parts: [
      { kind: "text", value: "From " },
      { kind: "metric", value: rangeLabel(start, end) },
      { kind: "text", value: ", you logged " },
      { kind: "metric", value: formatTokens(allTokens) },
      { kind: "text", value: " tokens" },
      ...(Number.isFinite(allCredits)
        ? ([
            { kind: "text" as const, value: " (~" },
            { kind: "metric" as const, value: formatCredits(allCredits) },
            { kind: "text" as const, value: " estimated credits)" },
          ] as StoryPart[])
        : []),
      { kind: "text", value: " across " },
      { kind: "metric", value: String(sessionCount) },
      { kind: "text", value: sessionCount === 1 ? " session" : " sessions" },
      { kind: "text", value: " in " },
      { kind: "metric", value: String(ranked.length) },
      { kind: "text", value: ranked.length === 1 ? " project." : " projects." },
    ],
  });

  if (ranked.length === 1) {
    const only = ranked[0];
    blocks.push({
      id: "single-project",
      parts: [
        { kind: "text", value: "Everything in this period came from " },
        { kind: "project", path: only.path, name: only.name },
        { kind: "text", value: " — tap the name to keep the story centered on that project." },
      ],
    });
  } else if (ranked.length > 1) {
    const [first, second] = ranked;
    const parts: StoryPart[] = [
      { kind: "text", value: "Most activity landed in " },
      { kind: "project", path: first.path, name: first.name },
    ];
    if (Number.isFinite(first.credits)) {
      parts.push(
        { kind: "text", value: " (" },
        { kind: "metric", value: formatCredits(first.credits) },
        { kind: "text", value: " credits)" },
      );
    }
    if (second) {
      parts.push({ kind: "text", value: ", followed by " }, { kind: "project", path: second.path, name: second.name });
      if (Number.isFinite(second.credits)) {
        parts.push(
          { kind: "text", value: " (" },
          { kind: "metric", value: formatCredits(second.credits) },
          { kind: "text", value: ")" },
        );
      }
    }
    parts.push({ kind: "text", value: ". Tap a project name to zoom this page to just that folder." });
    blocks.push({ id: "ranking", parts });
  }

  if (focus) {
    blocks.push({
      id: "focus-lead",
      parts: [
        { kind: "text", value: "Focused on " },
        { kind: "project", path: focus.path, name: focus.name },
        { kind: "text", value: ": " },
        { kind: "metric", value: formatTokens(focus.tokens) },
        { kind: "text", value: " tokens across " },
        { kind: "metric", value: String(focus.sessions) },
        { kind: "text", value: focus.sessions === 1 ? " session" : " sessions" },
        ...(Number.isFinite(focus.credits)
          ? ([
              { kind: "text" as const, value: " (~" },
              { kind: "metric" as const, value: formatCredits(focus.credits) },
              { kind: "text" as const, value: " credits)" },
            ] as StoryPart[])
          : []),
        { kind: "text", value: "." },
      ],
    });
  }

  const model = topBy(focusRows, 1, "model");
  if (model) {
    const parts: StoryPart[] = [
      { kind: "text", value: focus ? "In this project, " : "Across projects, " },
      { kind: "metric", value: model.name },
      { kind: "text", value: " did the heavy lifting" },
    ];
    if (model.share) {
      parts.push({ kind: "text", value: " — about " }, { kind: "metric", value: model.share + "%" }, { kind: "text", value: " of weighted usage." });
    } else parts.push({ kind: "text", value: "." });
    blocks.push({ id: "model", parts });
  }

  const role = topBy(focusRows, 0, "role");
  if (role && role.name !== "Unknown" && role.name !== "Unknown role") {
    blocks.push({
      id: "role",
      parts: [
        { kind: "text", value: "The " },
        { kind: "metric", value: role.name },
        { kind: "text", value: " role showed up most often in recorded turns" },
        ...(role.share
          ? ([
              { kind: "text" as const, value: " (" },
              { kind: "metric" as const, value: role.share + "%" },
              { kind: "text" as const, value: ")" },
            ] as StoryPart[])
          : []),
        { kind: "text", value: "." },
      ],
    });
  }

  return { period: rangeLabel(start, end), blocks, projects: ranked, focusPath };
}