<script lang="ts">
  import { settingsState } from "../controls/settings-state.js";

  type Setting = "startWithWindows" | "keepInTray" | "autoTrackProjects" | "notificationsEnabled";

  let {
    label, field, command, defaultChecked = false, inverted = false,
  }: { label: string; field: Setting; command: string; defaultChecked?: boolean; inverted?: boolean } = $props();

  let saving = $state(false);
  let checked = $derived($settingsState ? inverted !== Boolean($settingsState.data[field]) : defaultChecked);
  let error = $state(false);

  async function toggle() {
    const settings = $settingsState;
    if (!settings || saving) return;
    const next = !checked;
    const enabled = inverted !== next;
    const suffix = enabled ? "on" : "off";
    saving = true;
    try {
      if (await settings.mutate(command + (inverted ? "-" : "_") + suffix)) {
        settingsState.update((state) => state && {
          ...state, data: { ...state.data, [field]: enabled },
        });
        error = false;
      }
    } catch {
      error = true;
    } finally {
      saving = false;
    }
  }
</script>

<button
  type="button"
  class="toggle"
  role="switch"
  aria-label={label}
  aria-checked={checked}
  disabled={!$settingsState || saving}
  onclick={toggle}
><i></i></button>
{#if error}
  <span class="meta live-error settings-save-error" role="status">
    Could not save this change. Try again.
  </span>
{/if}
