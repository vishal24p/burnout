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
  const name = $derived($displayName?.trim() || "");
  const initial = $derived(Array.from(name)[0]?.toLocaleUpperCase() || "");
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
    const value = draft.trim();
    if (!value || Array.from(value).length > 60) {
      error = value ? "Use 60 characters or fewer." : "Enter your name.";
      input?.focus();
      return;
    }
    saving = true;
    error = "";
    try {
      await saveProfile(value);
      await stopEditing(true);
    } catch {
      error = "Could not save your name. Try again.";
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
    if (event.key !== "Escape" || event.isComposing) return;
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
  {#if editing}
    <form class="burnout-name-form" onsubmit={submit} aria-busy={saving} novalidate>
      <label for="profile-name">Your name</label>
      <input
        id="profile-name" name="name" autocomplete="name" required
        bind:this={input} bind:value={draft} readonly={saving}
        aria-invalid={!!error} aria-describedby={error ? "profile-error" : undefined}
        oninput={() => error = ""} onkeydown={escape}
      />
      {#if error}<p id="profile-error" role="alert">{error}</p>{/if}
      <div class="actions">
        <button type="button" disabled={saving} onkeydown={escape} onclick={() => stopEditing(true)}>Cancel</button>
        <button type="submit" disabled={saving} onkeydown={escape}>{saving ? "Saving…" : "Save name"}</button>
      </div>
    </form>
  {:else}
    <div class="burnout-account-identity">
      <span class="avatar" aria-hidden="true">
        {#if initial}{initial}{:else}
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7">
            <use href="./assets/lucide.svg#circle-user-round" />
          </svg>
        {/if}
      </span>
      <div class="identity">
        <h2 class="burnout-account-name" title={name || undefined} dir="auto">{name || "Add your name"}</h2>
        <p>Local profile</p>
      </div>
      <button
        type="button" class="burnout-edit-name" aria-label="Edit name" title="Edit name"
        bind:this={pencil} onclick={edit}
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
          stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <use href="./assets/lucide.svg#pencil" />
        </svg>
      </button>
    </div>
    <a class="burnout-account-settings" href="?screen=06">
      <svg width="17" height="17" viewBox="0 0 24 24" fill="none" stroke="currentColor"
        stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <use href="./assets/lucide.svg#settings" />
      </svg>
      Settings
      <svg class="chevron" width="15" height="15" viewBox="0 0 24 24" fill="none"
        stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="m9 6 6 6-6 6" />
      </svg>
    </a>
  {/if}
</section>

<style>
  .burnout-account-button { anchor-name: --account-trigger; }
  #burnout-account {
    --coral: #F07354;
    --menu-width: min(288px, 100dvw - 24px);
    width: var(--menu-width);
    max-height: calc(100dvh - 60px);
    overflow: auto;
    inset: 49px auto auto clamp(12px, 65px, 100dvw - var(--menu-width) - 12px);
    padding: 10px;
    border: 0;
    border-radius: 16px;
    background: var(--surface);
    color: var(--ink);
    font: 400 14px/20px var(--sans);
    box-shadow: 0 0 0 1px var(--line), 0 12px 28px var(--theme-shadow);
  }
  @supports (position-anchor: --account-trigger) {
    #burnout-account {
      position-anchor: --account-trigger;
      top: calc(anchor(bottom) + 8px);
      left: clamp(12px, anchor(left), 100dvw - var(--menu-width) - 12px);
    }
  }
  .burnout-account-identity { gap: 12px; padding: 8px 4px 8px 8px; }
  .avatar {
    flex: none;
    display: grid;
    place-items: center;
    width: 42px;
    height: 42px;
    border-radius: 50%;
    background: color-mix(in srgb, var(--coral) 16%, var(--surface));
    color: var(--coral);
    font-size: 19px;
    font-weight: 600;
  }
  :global([data-theme="light"]) .avatar { color: #a43e25; }
  .identity { min-width: 0; flex: 1; }
  #burnout-account .burnout-account-name {
    font-size: 16px;
    line-height: 22px;
    font-weight: 600;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .identity p { margin: 2px 0 0; font-size: 13px; line-height: 18px; color: var(--secondary); }
  .burnout-edit-name { width: 32px; height: 32px; border-radius: 8px; }
  .burnout-account-settings {
    margin-top: 8px;
    min-height: 40px;
    border-radius: 9px;
    padding-inline: 12px;
    gap: 10px;
    font-weight: 500;
    background: var(--raised);
  }
  .chevron { margin-left: auto; color: var(--secondary); }
  #burnout-account .burnout-name-form {
    grid-template-columns: minmax(0, 1fr);
    gap: 8px;
    padding: 6px;
    margin: 0;
  }
  label { font-size: 13px; font-weight: 500; }
  #profile-name { margin: 0; padding: 8px 10px; user-select: text; }
  #profile-name::selection { background: #f0735452; color: var(--ink); }
  #profile-error { color: var(--theme-error); font-size: 13px; }
  .actions { display: flex; justify-content: flex-end; gap: 8px; flex-wrap: wrap; margin-top: 4px; }
  .actions button { padding-inline: 12px; font-size: 13px; font-weight: 500; border: 0; }
  .actions button[type="submit"] { background: var(--coral); color: #1b1210; font-weight: 600; }
  #burnout-account :is(input, button, a):focus-visible, .burnout-account-button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }
  @media (hover: hover) and (pointer: fine) {
    .burnout-account-settings:hover, .actions button[type="button"]:enabled:hover { background: var(--theme-hover); }
    .actions button[type="submit"]:enabled:hover { background: #fa876b; }
  }
  #burnout-account :is(a, button:enabled):active { opacity: .8; }
  @media (forced-colors: active) {
    #burnout-account, .actions button { border: 1px solid ButtonText; }
  }
</style>
