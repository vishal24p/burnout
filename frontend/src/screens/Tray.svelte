<script>
  import { onMount } from "svelte";
  import { setupActionError, setupTray } from "../controls/setup-tray-bridge.js";

  let data = $state(null);
  let working = $state(false);
  let quitting = $state(false);
  let quitFailed = $state(false);
  let feedback = $state("");
  let status = $derived(quitFailed
    ? "Could not quit Burnout."
    : !data ? "Loading monitoring state…"
    : !data.setup ? "Monitoring has not been set up."
    : !data.sourceAvailable ? data.paused
      ? "Monitoring is paused. Reconnect your Codex source to resume."
      : "Codex source unavailable. Reconnect it in Settings."
    : data.paused ? "Monitoring paused" : "Monitoring is active.");

  onMount(() => {
    if (!setupTray) return;
    let mounted = true;
    void setupTray.load().then((snapshot) => {
      if (mounted) data = snapshot;
    });
    return () => { mounted = false; };
  });

  async function toggle() {
    if (!setupTray || !data?.setup || !data?.sourceAvailable || working || quitting) return;
    working = true;
    feedback = "";
    quitFailed = false;
    try {
      if (!(await setupTray.mutate(data.paused ? "resume" : "pause"))) return;
      try {
        data = await setupTray.read();
      } catch {
        feedback = "Monitoring changed, but status could not refresh. Reopen this page.";
      }
    } catch (error) {
      feedback = setupActionError(error);
    } finally {
      working = false;
    }
  }

  async function quit() {
    if (!setupTray || quitting || working) return;
    quitting = true;
    quitFailed = false;
    try {
      await setupTray.quit();
    } catch {
      quitFailed = true;
    } finally {
      quitting = false;
    }
  }
</script>

<main style="flex:1;min-width:0;padding:24px">
  <header class="page-head"><h1>System tray</h1></header>
  <section class="panel live-tray" aria-labelledby="tray-heading">
    <h2 id="tray-heading">Burnout</h2>
    <p id="tray-status" role="status">{status}</p>
    <a class="control" href="?screen=01">Open Burnout</a>
    <button type="button" class="control" id="tray-toggle" disabled={!data?.setup || !data?.sourceAvailable || working || quitting} onclick={toggle}>
      {data?.paused ? "Resume monitoring" : "Pause monitoring"}
    </button>
    <a class="control" href="?screen=06">Settings</a>
    <button type="button" class="control" id="tray-quit" disabled={working || quitting} onclick={quit}>Quit Burnout</button>
    {#if feedback}<p class="meta live-error action-error" role="alert">{feedback}</p>{/if}
  </section>
</main>
