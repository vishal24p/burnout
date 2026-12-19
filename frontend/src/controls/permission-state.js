import { writable } from "svelte/store";

export const permissions = writable({ data: null, actions: null });

export function permissionRows(data) {
  if (!data) return [];
  const paths = new Map();
  for (const [group, label] of [
    [Object.keys(data.usage.projects), "Monitoring"],
    [data.approved, "Monitoring"],
    [data.usage.pending, "Pending approval"],
    [data.ignored, "Ignored"],
    [data.stopped, "Stopped"],
  ]) {
    for (const path of group ?? []) paths.set(path, label);
  }
  return [...paths].sort(([a], [b]) => a.localeCompare(b));
}
