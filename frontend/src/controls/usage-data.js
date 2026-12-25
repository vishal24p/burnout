import { basename } from "./dom.js";
import { recordedRole, usageRowRole } from "./usage-role.ts";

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
    sessions: sessions.map((s) => {
      const role = recordedRole(s.role);
      return {
      id: s.id,
      parentId: s.parent_id,
      rootId: s.root_id,
      lineageConflict: s.lineage_conflict === true,
      role,
      n:
        typeof s.title === "string" && s.title.trim()
          ? s.title
          : "Session " + s.id.slice(0, 8),
      date: hasDate(s.timestamp) ? s.timestamp.slice(0, 10) : "Unknown date",
      t: hasDate(s.timestamp) ? s.timestamp.slice(11, 16) : "",
      state: s.partial ? "Partial telemetry" : "Recorded",
      interrupted: s.latest_turn_interrupted === true,
      rows: s.usage.map((u) => [
        usageRowRole(role),
        u.model,
        u.effort,
        u.tokens / 1000,
        Number.isFinite(u.estimated_credits) ? u.estimated_credits : NaN,
      ]),
    };
    }),
  }));


// Resolve only explicit links within the current project. A recorded session_id
// can locate the root when its intermediate parent rollout isn't available.
export function sessionGroups(projectSessions, visibleSessions) {
  const byId = new Map(projectSessions.map(session => [session.id, session]));
  const visible = new Set(visibleSessions.map(session => session.id));
  const groups = new Map();

  function resolve(session) {
    const seen = new Set();
    const declarations = new Set();
    let node = session;
    for (;;) {
      if (node.lineageConflict || seen.has(node.id)) return { root: session, verified: false };
      seen.add(node.id);
      if (node.rootId) declarations.add(node.rootId);
      if (declarations.size > 1) return { root: session, verified: false };
      const parent = byId.get(node.parentId);
      if (parent) {
        node = parent;
        continue;
      }
      const [declared] = declarations;
      if (declared && declared !== node.id) {
        const candidate = byId.get(declared);
        if (candidate && !candidate.lineageConflict && !candidate.parentId && (!candidate.rootId || candidate.rootId === declared))
          return { root: candidate, verified: true };
        return { root: node, verified: false };
      }
      return { root: node, verified: !node.parentId };
    }
  }

  for (const id of visible) {
    const session = byId.get(id);
    if (!session) continue;
    const { root, verified } = resolve(session);
    if (!groups.has(root.id))
      groups.set(root.id, { root, members: [], children: [], orchestrator: false, parentUnverified: false });
    const group = groups.get(root.id);
    group.members.push(session);
    if (session.id !== root.id) group.children.push(session);
    if (!verified) group.parentUnverified = true;
    if (verified && (session.id !== root.id || /^orchestrator$/i.test(root.role ?? "")))
      group.orchestrator = true;
  }
  return [...groups.values()].map(group => {
    if (group.parentUnverified) group.orchestrator = false;
    return group;
  });
}

export function sessionGroupRows(group) {
  const { root, members, orchestrator } = group;
  // Root first, matching the inspector. Child usage is never used as root usage.
  const primary = members.find(session => session.id === root.id);
  const subagentRows = members.filter(session => session.id !== root.id).flatMap(session => session.rows);
  const rootRows = (primary?.rows ?? []).map(row => orchestrator ? ["Orchestrator", ...row.slice(1)] : row);
  return [...rootRows, ...subagentRows];
}
