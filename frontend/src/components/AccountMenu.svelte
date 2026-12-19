<script>
  import { onMount, tick } from "svelte";
  import { displayName, loadProfile, saveProfile } from "../controls/profile.js";

  let account = $state();
  let pencil = $state();
  let input = $state();
  let editing = $state(false);
  let saving = $state(false);
  let draft = $state("");
  let error = $state("");
  const refreshName = () => loadProfile().catch(() => {});
  onMount(() => { void refreshName(); });

  async function edit() {
    draft = $displayName || "";
    error = "";
    editing = true;
    await tick();
    input?.focus();
    input?.select();
  }

  async function stopEditing(restoreFocus) {
    editing = false;
    if (!restoreFocus) return;
    await tick();
    if (account?.matches(":popover-open")) pencil?.focus();
  }

  async function submit(event) {
    event.preventDefault();
    if (saving) return;
    if (!draft.trim()) {
      error = "Enter your name.";
      input?.focus();
      return;
    }
    saving = true;
    error = "";
    try {
      await saveProfile(draft);
      await stopEditing(true);
    } catch {
      error = "Could not save your name. Use 1–60 characters and try again.";
    } finally {
      saving = false;
    }
  }

  function toggle(event) {
    if (event.newState === "closed") {
      if (!saving) void stopEditing(false);
    } else void refreshName();
  }

  function escape(event) {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    if (!saving) void stopEditing(true);
  }
</script>

<button
  type="button"
  class="burnout-account-button"
  popovertarget="burnout-account"
  aria-label="Account"
  aria-describedby="burnout-account-tooltip"
>
  <svg
    width="20"
    height="20"
    viewBox="0 0 24 24"
    fill="none"
    stroke="currentColor"
    stroke-width="1.8"
    stroke-linecap="round"
    stroke-linejoin="round"
    aria-hidden="true"
  >
    <use href="./assets/lucide.svg#circle-user-round" />
  </svg>
</button><span id="burnout-account-tooltip" role="tooltip">{$displayName || "Account"}</span>
<section id="burnout-account" popover aria-label="Account" bind:this={account} onbeforetoggle={toggle}>
  <h2>Account</h2>
  {#if editing}
    <form class="burnout-name-form" onsubmit={submit}>
      <label>
        <input name="name" aria-label="Your name" autocomplete="name" required bind:this={input} bind:value={draft} readonly={saving} onkeydown={escape} />
      </label>
      <button type="submit" disabled={saving} onkeydown={escape}>Save name</button>
      <button type="button" disabled={saving} onkeydown={escape} onclick={() => stopEditing(true)}>Cancel</button>
      <span class="burnout-name-status" role={error ? "alert" : "status"}>{error}</span>
    </form>
  {:else}
    <div class="burnout-account-identity">
      <p class="burnout-account-name">{$displayName || "Add your name"}</p>
      <button
        type="button"
        class="burnout-edit-name"
        aria-label="Edit name"
        title="Edit name"
        bind:this={pencil}
        onclick={edit}
      >
        <svg
          width="16"
          height="16"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <use href="./assets/lucide.svg#pencil" />
        </svg>
      </button>
    </div>
  {/if}
  <a class="burnout-account-settings" href="?screen=06">
    <svg
      width="16"
      height="16"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <use href="./assets/lucide.svg#settings" />
    </svg>Settings
  </a>
</section>
