import { basename } from "./dom.js";

const hasDate = (timestamp) => {
  const match =
    /^(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})(?::(\d{2})(?:\.\d+)?)?(?:Z|[+-]\d{2}:\d{2})?$/.exec(
      timestamp,
    );
  if (
    !match ||
    Number(match[4]) > 23 ||
    Number(match[5]) > 59 ||
    Number(match[6] || 0) > 59 ||
    !Number.isFinite(Date.parse(timestamp))
  )
    return false;
  const date = new Date(
    Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3])),
  );
  return (
    date.getUTCFullYear() === Number(match[1]) &&
    date.getUTCMonth() === Number(match[2]) - 1 &&
    date.getUTCDate() === Number(match[3])
  );
};
export const projectRows = (data) =>
  Object.entries(data.usage.projects).map(([path, sessions]) => ({
    name: basename(path),
    path,
    id: path,
    sessions: sessions.map((s) => ({
      id: s.id,
      parentId: s.parent_id,
      n:
        typeof s.title === "string" && s.title.trim()
          ? s.title
          : "Session " + s.id.slice(0, 8),
      date: hasDate(s.timestamp) ? s.timestamp.slice(0, 10) : "Unknown date",
      t: hasDate(s.timestamp) ? s.timestamp.slice(11, 16) : "",
      state: s.partial ? "Partial telemetry" : "Recorded",
      interrupted: s.latest_turn_interrupted === true,
      rows: s.usage.map((u) => [
        s.role || "Unknown role",
        u.model,
        u.effort,
        u.tokens / 1000,
        Number.isFinite(u.estimated_credits) ? u.estimated_credits : NaN,
      ]),
    })),
  }));


// Follow only recorded parent IDs within this project. Apply the date
// filter after traversal so an older intermediate thread does not hide a child.
export function usageScope(selected, projectSessions, visibleSessions) {
  if (!selected) return visibleSessions;
  const children = new Map();
  for (const session of projectSessions) {
    if (!session.parentId) continue;
    if (!children.has(session.parentId)) children.set(session.parentId, []);
    children.get(session.parentId).push(session);
  }
  const seen = new Set([selected.id]);
  const descendants = [selected];
  for (const session of descendants) {
    for (const child of children.get(session.id) ?? []) {
      if (child.id === selected.id) return [selected];
      if (!seen.has(child.id)) {
        descendants.push(child);
        seen.add(child.id);
      }
    }
  }
  const visible = new Set(visibleSessions);
  return descendants.filter(session => visible.has(session));
}
