<script lang="ts">
  import { onMount } from "svelte";
  import { settingsState } from "../controls/settings-state.js";

  let { state: mode }: { state: "confirm" | "done" | "failed" } = $props();
  let dialog = $state<HTMLDialogElement>();
  let confirmation = $state("");
  let deleting = $state(false);
  const headings = {
    confirm: "Delete local history?",
    done: "Local history deleted",
    failed: "Couldn't delete local history",
  };

  onMount(() => { dialog?.showModal(); });

  function navigate(screen: string) {
    if (!deleting) location.assign("?screen=" + screen);
  }

  async function erase() {
    const settings = $settingsState;
    if (!settings || deleting || confirmation !== "DELETE") return;
    deleting = true;
    let result = "41";
    try {
      if (await settings.mutate("forget")) result = "40";
    } catch {
      // Keep the distinct retry state. The source files have not been changed.
    }
    sessionStorage.setItem("burnout.historyResult", result);
    settings.route(result);
  }
</script>

<dialog bind:this={dialog} class="op-modal" id={"delete-" + mode}
  aria-labelledby={"delete-" + mode + "-title"} aria-busy={deleting}
  oncancel={(event) => { event.preventDefault(); navigate("06"); }}>
  <h2 id={"delete-" + mode + "-title"}>{headings[mode]}</h2>
  {#if mode === "confirm"}
    <p>This permanently removes Burnout’s saved usage history from this device.
      Your Codex session files are not deleted.</p>
    <label for="confirm-word" style="display:block;margin-bottom:8px;font-size:13px">
      Type DELETE to confirm
    </label>
    <input class="op-input" id="confirm-word" autocomplete="off" placeholder="DELETE"
      bind:value={confirmation} disabled={deleting} />
    <div class="op-btns">
      <button type="button" class="op-btn" onclick={() => navigate("06")} disabled={deleting}>Cancel</button>
      <button type="button" class="op-btn danger" id="delete-action"
        disabled={!$settingsState || deleting || confirmation !== "DELETE"} onclick={erase}>
        Delete history
      </button>
    </div>
  {:else if mode === "done"}
    <p>The saved usage history was removed from Burnout. Codex session files were not changed.</p>
    <div class="op-btns">
      <button type="button" class="op-btn primary" onclick={() => navigate("06")}>Done</button>
    </div>
  {:else}
    <p>Burnout could not complete the operation. Refresh the local history before trying again.</p>
    <div class="op-btns">
      <button type="button" class="op-btn" onclick={() => navigate("06")}>Cancel</button>
      <button type="button" class="op-btn primary" onclick={() => navigate("24")}>Try again</button>
    </div>
  {/if}
</dialog>
