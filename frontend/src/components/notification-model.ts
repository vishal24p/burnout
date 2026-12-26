export type SnapshotLike = {
  setup?: boolean;
  paused?: boolean;
  sourceAvailable?: boolean;
  usage?: { errors?: number; pending?: string[] };
};

export function shortPath(path: string) {
  if (path.length <= 52) return path;
  return path.slice(0, 22) + "…" + path.slice(-26);
}

export function monitoringBlocked(data: SnapshotLike | null | undefined) {
  return (
    !data?.usage ||
    data.setup === false ||
    data.sourceAvailable === false ||
    data.paused === true
  );
}

export function blockedMessage(data: SnapshotLike): [summary: string, details: string] {
  if (data.setup === false) return ["Finish setup to see notifications", "Open Settings to finish setup."];
  if (data.sourceAvailable === false)
    return ["Codex source unavailable", "Open Settings to check your monitoring source."];
  if (data.paused)
    return ["Monitoring is paused", "Resume monitoring in Settings to check for new approvals."];
  return ["Couldn't check all projects", "Open Settings to check your monitoring source."];
}

export function snapshotPending(data: SnapshotLike) {
  return data.usage?.pending ?? [];
}

export function snapshotIncomplete(data: SnapshotLike) {
  return (data.usage?.errors ?? 0) > 0;
}

export function interpretSnapshot(data: SnapshotLike) {
  if (monitoringBlocked(data)) {
    return { blocked: true as const, data, pending: [] as string[], incomplete: false };
  }
  return {
    blocked: false as const,
    data,
    pending: snapshotPending(data),
    incomplete: snapshotIncomplete(data),
  };
}

export function summaryCopy(count: number) {
  const summary =
    count === 0
      ? "You're all caught up!"
      : count === 1
        ? "1 project needs approval"
        : count + " projects need approval";
  const details = count
    ? "Choose which folders Burnout may monitor."
    : "Project approvals will appear here when they need your attention.";
  return { summary, details };
}

export function bellAriaLabel(count: number) {
  return count ? `Notifications, ${count} pending` : "Notifications";
}

export function pendingCount(panelOpen: boolean, panelPending: string[], badgePending: string[]) {
  return panelOpen ? panelPending.length : badgePending.length;
}