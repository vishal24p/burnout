import { writable } from "svelte/store";

/**
 * @typedef {{
 *   sourceAvailable: boolean,
 *   paused: boolean,
 *   startWithWindows: boolean,
 *   keepInTray: boolean,
 *   autoTrackProjects: boolean,
 *   notificationsEnabled: boolean,
 * }} SettingsData
 * @typedef {{
 *   data: SettingsData,
 *   mutate: (operation: string) => Promise<boolean>,
 *   route: (screen: string) => void,
 * }} SettingsBridge
 */

/** @type {import("svelte/store").Writable<SettingsBridge | null>} */
export const settingsState = writable(null);

const nativeActionErrors = new Set([
  "Select the Codex home folder that contains sessions or archived_sessions.",
  "Reconnect the selected Codex source before resuming monitoring.",
  "Could not save a complete snapshot before pausing.",
]);

export function settingsActionError(error) {
  const message = String(error).replace(/^Error: /, "");
  return nativeActionErrors.has(message)
    ? message
    : "Couldn't complete this action. Try again.";
}
