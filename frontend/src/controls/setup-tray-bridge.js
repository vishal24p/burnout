// This bridge exposes native operations; the screens own their pending/error state.
export let setupTray;

export function configureSetupTray(bridge) {
  setupTray = bridge;
}

const readableErrors = new Set([
  "Select the Codex home folder that contains sessions or archived_sessions.",
  "Reconnect the selected Codex source before resuming monitoring.",
  "Could not save a complete snapshot before pausing.",
]);

export function setupActionError(error) {
  const message = String(error).replace(/^Error: /, "");
  return readableErrors.has(message) ? message : "Couldn't complete this action. Try again.";
}
