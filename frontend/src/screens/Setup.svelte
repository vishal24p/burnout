<script>
  import { onMount } from "svelte";
  import { loadProfile, saveProfile } from "../controls/profile.js";
  import { setupActionError, setupTray } from "../controls/setup-tray-bridge.js";

  let { missing = false } = $props();
  let sourceAvailable = $state(null);
  let name = $state("");
  let nameInput = $state();
  let saving = $state(false);
  let working = $state(false);
  let nameFeedback = $state("");
  let nameFailed = $state(false);
  let actionFeedback = $state("");

  onMount(() => {
    if (!setupTray) return;
    let mounted = true;
    loadProfile().then((saved) => {
      if (mounted && saved && !name && !saving) name = saved;
    }).catch(() => {});
    if (!missing) {
      void setupTray.load().then((data) => {
        if (!mounted || !data) return;
        if (data.setup) setupTray.route("02");
        else sourceAvailable = data.sourceAvailable;
      });
    }
    return () => { mounted = false; };
  });

  async function commitName() {
    if (saving) return false;
    if (!name.trim()) {
      nameFeedback = "Enter your name.";
      nameFailed = true;
      nameInput?.focus();
      return false;
    }
    saving = true;
    try {
      name = await saveProfile(name);
      nameFailed = false;
      nameFeedback = "Name saved.";
      return true;
    } catch {
      nameFailed = true;
      nameFeedback = "Could not save your name. Use 1–60 characters and try again.";
      return false;
    } finally {
      saving = false;
    }
  }

  async function ensureName() {
    try {
      if (await loadProfile()) return true;
    } catch {}
    return commitName();
  }

  async function continueSetup(operation) {
    if (!setupTray || working || saving) return;
    working = true;
    actionFeedback = "";
    try {
      if (!(await ensureName())) return;
      if (operation === "skip") {
        if (await setupTray.mutate("skip")) setupTray.route("02");
        return;
      }
      if (operation === "choose" && !(await setupTray.mutate("choose"))) return;
      const source = await setupTray.read(operation === "retry");
      if (source.sourceAvailable) {
        if (await setupTray.mutate("start")) setupTray.route("02");
      } else if (!missing) setupTray.route("39");
      else if (operation === "retry") {
        actionFeedback = "No Codex session folder found. Choose the Codex home folder to continue.";
      }
    } catch (error) {
      actionFeedback = setupActionError(error);
    } finally {
      working = false;
    }
  }
</script>

<main class="op-main">
  <header class="op-head"><h1>Set up Burnout</h1></header>
  <section class="op-center">
    <h2>Monitor Codex on this device</h2>
    <p>
      Burnout reads local session files to track token usage and estimated
      credits. Only metadata and usage counts are stored.
    </p>
    <form class="burnout-name-form" onsubmit={(event) => {
      event.preventDefault();
      void commitName();
    }}>
      <label>Your name<input required autocomplete="name" name="name" bind:this={nameInput} bind:value={name} readonly={saving} /></label>
      <button type="submit" disabled={saving || working}>Save name</button>
      <span class="burnout-name-status" role={nameFailed ? "alert" : "status"}>{nameFeedback}</span>
    </form>
    <div
      class="op-panel"
      style="text-align:left;width:min(460px,100%);margin:8px 0"
    >
      <div class="op-row">
        <div>
          <strong>Codex session files</strong>
          <p id="setup-source-description">{missing
            ? "No readable session directory found"
            : sourceAvailable === null ? "Checking local session files…"
            : sourceAvailable ? "Local directory detected" : "No readable session directory found."}</p>
        </div>
        <span class="op-muted" id="setup-source-status" role="status">
          {missing ? "Not found" : sourceAvailable === null ? "Checking" : sourceAvailable ? "Found" : "Not found"}
        </span>
      </div>
      <div class="op-row">
        <div>
          <strong>Project monitoring</strong>
          <p>Ask before tracking each new project</p>
        </div>
      </div>
    </div>
    <div class="op-btns">
      {#if missing}
        <button type="button" class="op-btn primary" disabled={working || saving} onclick={() => continueSetup("retry")}>Retry detection</button>
        <button type="button" class="op-btn" disabled={working || saving} onclick={() => continueSetup("choose")}>Choose folder</button>
        <button type="button" class="op-btn" disabled={working || saving} onclick={() => continueSetup("skip")}>Continue without monitoring</button>
      {:else}
        <button type="button" class="op-btn primary" disabled={working || saving} onclick={() => continueSetup("start")}>Start monitoring</button>
      {/if}
    </div>
    {#if actionFeedback}<p class="meta live-error action-error" role="alert">{actionFeedback}</p>{/if}
  </section>
</main>
