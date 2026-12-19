<script lang="ts">
  import { onMount } from "svelte";
  import SettingsToggle from "../components/SettingsToggle.svelte";
  import { settingsActionError, settingsState } from "../controls/settings-state.js";

  let { paused = false, unavailable = false, showVersion = true } = $props();
  let sourceAvailable = $derived($settingsState?.data.sourceAvailable ?? !unavailable);
  let isPaused = $derived($settingsState?.data.paused ?? paused);
  let monitoringAction = $derived(isPaused ? "resume" : "pause");
  let version = $state("");
  let busy = $state(new Set<string>());
  let errors = $state<Record<string, string>>({});

  onMount(() => {
    if (!showVersion) return;
    const app = (window as Window & { __TAURI__?: { app?: { getVersion: () => Promise<string> } } }).__TAURI__?.app;
    void app?.getVersion().then((value) => { version = value; }).catch((error) => {
      console.error("Could not read the running app version:", error);
    });
  });

  async function runAction(op: string, done?: () => void) {
    const settings = $settingsState;
    if (!settings || busy.has(op)) return;
    busy = new Set([...busy, op]);
    errors = { ...errors, [op]: "" };
    try {
      if (await settings.mutate(op)) done?.();
    } catch (error) {
      errors = { ...errors, [op]: settingsActionError(error) };
    } finally {
      busy = new Set([...busy].filter((action) => action !== op));
    }
  }
</script>

<main style="flex:1;min-width:0;padding:24px">
  <header class="page-head">
    <div>
      <h1>Settings</h1>
      {#if showVersion}<p class="meta burnout-version" hidden={!version}>{version ? "v" + version : ""}</p>{/if}
    </div>
    <div class="filters">
      {#if isPaused}<span class="meta" role="status">Monitoring paused</span>{/if}
      <button type="button" class="control" disabled={!$settingsState || busy.has(monitoringAction)}
        onclick={() => runAction(monitoringAction, () => $settingsState?.route(isPaused ? "06" : "23"))}>
        {isPaused ? "Resume monitoring" : "Pause monitoring"}
      </button>
      {#if errors[monitoringAction]}<p class="meta live-error action-error" role="alert">{errors[monitoringAction]}</p>{/if}
    </div>
  </header>
  <div class="settings-layout">
    <section class="settings-group" aria-labelledby="settings-monitoring">
      <h2 class="settings-heading" id="settings-monitoring">Monitoring</h2>
      {#if isPaused}<p class="meta" style="margin:0">
          New usage is not recorded while paused. Previously recorded usage is
          retained.
        </p>{/if}
      <div class="panel">
        <div class="setting">
          <div>
            <span style="font-weight:500">Start with Windows</span>
            <p>Start monitoring when you sign in</p>
          </div>
          <SettingsToggle label="Start with Windows" field="startWithWindows" command="startup" />
        </div>
        <div class="setting">
          <div>
            <span style="font-weight:500">Keep running in the tray</span>
            <p>Keep monitoring after closing the window</p>
          </div>
          <SettingsToggle label="Keep running in the tray" field="keepInTray" command="tray" defaultChecked />
          <a class="control" href="?screen=26">Tray controls</a>
        </div>
        <div class="setting">
          <div>
            <span style="font-weight:500">Project detection</span>
            <p>Ask before tracking a new project</p>
          </div>
          <div style="display:flex;align-items:center;gap:12px">
            <button type="button" class="control" onclick={() => location.assign("?screen=25")}>Manage projects</button><SettingsToggle label="Project detection" field="autoTrackProjects" command="auto-track" defaultChecked inverted />
          </div>
        </div>
        <div class="setting">
          <div>
            <span style="font-weight:500">Notifications</span>
            <p>Notify you when a project needs approval</p>
          </div>
          <SettingsToggle label="Notifications" field="notificationsEnabled" command="notifications" defaultChecked />
        </div>
      </div>
    </section>
    <section class="settings-group" aria-labelledby="settings-privacy-storage">
      <h2 class="settings-heading" id="settings-privacy-storage">
        Privacy and storage
      </h2>
      <div class="panel">
        <div class="setting">
          <div>
            <span style="font-weight:500">Data stored</span>
            <p>Only metadata and usage counts</p>
          </div>
          <span class="meta">Local only</span>
        </div>
        <div class="setting">
          <div>
            <span style="font-weight:500">Local storage</span>
            <p>Stored on this device</p>
          </div>
          <button type="button" class="control" id="open-local-folder"
            disabled={!$settingsState || busy.has("open")} onclick={() => runAction("open")}>
            Open folder
          </button>
          {#if errors.open}<p class="meta live-error action-error" role="alert">{errors.open}</p>{/if}
        </div>
        <div class="setting">
          <div>
            <span style="font-weight:500">Delete local history</span>
            <p>Confirmation required</p>
          </div>
          <button type="button" class="control" onclick={() => location.assign("?screen=24")}>Manage data</button>
        </div>
      </div>
    </section>
    <section class="settings-group" aria-labelledby="settings-data-sources">
      <h2 class="settings-heading" id="settings-data-sources">Data sources</h2>
      <div class="panel">
        <div class="setting source-setting">
          <div>
            <span style="font-weight:500">
              Windows Codex
            </span>
            <p>{sourceAvailable ? "Connected to local session files" : "Session folder cannot be read."}</p>
          </div>
          <div class="burnout-source-controls">
            {#if !sourceAvailable}<span class="meta burnout-source-unavailable">Unavailable</span>{/if}
            <button type="button" class="control" disabled={!$settingsState || busy.has("choose")}
              onclick={() => runAction("choose", () => location.reload())}>Choose folder</button>
            {#if !sourceAvailable}<button type="button" class="control" onclick={() => location.reload()}>Retry</button>{/if}
          </div>
          {#if errors.choose}<p class="meta live-error action-error" role="alert">{errors.choose}</p>{/if}
        </div>
      </div>
    </section>
  </div>
</main>
