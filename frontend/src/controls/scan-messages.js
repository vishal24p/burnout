export function scanMessage(data) {
  const messages = [];
  if (data.paused) messages.push("Monitoring is paused. Displayed usage may be out of date.");
  if (data.sourceAvailable === false) messages.push("The selected Codex source is unavailable.");
  if (data.usage?.errors > 0)
    messages.push(`${data.usage.errors} source read error(s). Usage may be incomplete.`);
  if (data.usage?.conflicting_sessions > 0)
    messages.push(`${data.usage.conflicting_sessions} conflicting session ID(s) excluded from usage.`);
  return messages.join(" ");
}
