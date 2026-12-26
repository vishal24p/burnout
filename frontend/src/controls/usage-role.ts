/** Recorded Codex agent_role after trim, or null when missing/blank. */
export function recordedRole(role: unknown): string | null {
  return typeof role === "string" && role.trim() ? role.trim() : null;
}

export function usageRowRole(role: string | null) {
  return role ?? "Unknown role";
}