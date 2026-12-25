<script>
  import { onMount } from "svelte";
  import { basename } from "../controls/dom.js";

  let summary = $state("Checking notifications…");
  let details = $state("");
  let pending = $state([]);
  let busyPath = $state(null);
  let request = 0;

  function blockedMessage(data) {
    if (data.setup === false) return ["Finish setup to see notifications", "Open Settings to finish setup."];
    if (data.sourceAvailable === false) return ["Codex source unavailable", "Open Settings to check your monitoring source."];
    if (data.paused) return ["Monitoring is paused", "Resume monitoring in Settings to check for new approvals."];
    return ["Couldn't check all projects", "Open Settings to check your monitoring source."];
  }

  function monitoringBlocked(data) {
    return !data?.usage || data.setup === false || data.sourceAvailable === false || data.paused || data.usage.errors > 0;
  }

  async function fetchSnapshot() {
    try {
      const data = await window.__TAURI_INTERNALS__.invoke("snapshot");
      if (monitoringBlocked(data)) {
        return { data, blocked: true, pending: [] };
      }
      return { data, blocked: false, pending: data.usage.pending ?? [] };
    } catch {
      return { error: true, pending: [] };
    }
  }

  async function syncBadge() {
    const result = await fetchSnapshot();
    if (result.error || result.blocked) {
      pending = [];
      return;
    }
    pending = result.pending;
  }

  async function load({ newState }) {
    const run = ++request;
    if (newState !== "open") return;
    summary = "Checking notifications…";
    details = "";
    pending = [];
    const result = await fetchSnapshot();
    if (run !== request) return;
    if (result.error) {
      summary = "Notifications are unavailable";
      details = "Reopen this panel to try again.";
      return;
    }
    if (result.blocked) {
      [summary, details] = blockedMessage(result.data);
      return;
    }
    pending = result.pending;
    summary = pending.length === 0
      ? "You're all caught up!"
      : pending.length === 1
        ? "1 project needs approval"
        : pending.length + " projects need approval";
    details = pending.length
      ? "Approve or ignore each project below."
      : "Project approvals will appear here when they need your attention.";
  }

  async function decide(approved, path) {
    if (busyPath) return;
    busyPath = path;
    try {
      const ok = await window.burnout?.decideProject?.(approved, path);
      if (!ok) return;
      pending = pending.filter((item) => item !== path);
      summary = pending.length === 0
        ? "You're all caught up!"
        : pending.length === 1
          ? "1 project needs approval"
          : pending.length + " projects need approval";
      details = pending.length
        ? "Approve or ignore each project below."
        : "Project approvals will appear here when they need your attention.";
    } finally {
      busyPath = null;
    }
  }

  onMount(() => {
    let stop = false;
    void syncBadge();
    const timer = window.setInterval(() => {
      if (!stop && !document.hidden) void syncBadge();
    }, 20000);
    const onDecision = () => void syncBadge();
    window.addEventListener("burnout:project-approval-decision", onDecision);
    return () => {
      stop = true;
      window.clearInterval(timer);
      window.removeEventListener("burnout:project-approval-decision", onDecision);
    };
  });
</script>

  <button
    type="button"
    class="burnout-notifications-button"
    popovertarget="burnout-notifications"
    aria-label={pending.length ? `Notifications, ${pending.length} pending` : "Notifications"}
    data-tooltip="Notifications"
    data-pending={pending.length || undefined}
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
      <use href="./assets/lucide.svg#bell" />
    </svg>
    {#if pending.length}
      <span class="burnout-notifications-badge" aria-hidden="true">{pending.length > 9 ? "9+" : pending.length}</span>
    {/if}
  </button>
  <section id="burnout-notifications" popover aria-label="Notifications" onbeforetoggle={load}>
    <h2>Notifications</h2>
    {#if pending.length}
      <ul class="burnout-notifications-list">
        {#each pending as path (path)}
          {@const name = basename(path)}
          <li>
            <div class="burnout-notifications-project">
              <strong class="burnout-notifications-name">{name}</strong>
              <span class="burnout-notifications-path">{path}</span>
            </div>
            <div class="burnout-notifications-actions">
              <button
                type="button"
                class="control"
                disabled={busyPath !== null}
                aria-label={"Ignore monitoring for " + name}
                onclick={() => decide(false, path)}
              >Ignore</button>
              <button
                type="button"
                class="control primary"
                disabled={busyPath !== null}
                aria-label={"Allow monitoring for " + name}
                onclick={() => decide(true, path)}
              >Allow</button>
            </div>
          </li>
        {/each}
      </ul>
    {:else}
      <div class="burnout-notifications-center">
        <div class="burnout-notifications-symbol">
          <svg
            width="34"
            height="34"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <use href="./assets/lucide.svg#bell" />
          </svg>
        </div>
        <div aria-live="polite">
          <strong class="burnout-notice-summary">{summary}</strong>
          <p class="burnout-notice-detail">{details}</p>
        </div>
      </div>
    {/if}
    {#if pending.length}
      <p class="burnout-notice-detail burnout-notifications-foot" aria-live="polite">{summary}</p>
    {/if}
  </section>

<style>
  .burnout-notifications-button {
    position: relative;
  }
  .burnout-notifications-badge {
    position: absolute;
    top: 2px;
    right: 2px;
    min-width: 16px;
    padding: 0 4px;
    border-radius: 999px;
    background: var(--accent, #f07354);
    color: #fff;
    font-size: 10px;
    font-weight: 600;
    line-height: 16px;
    text-align: center;
    pointer-events: none;
  }
  #burnout-notifications {
    gap: 12px;
    max-height: min(70vh, 480px);
  }
  .burnout-notifications-list {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 8px;
    overflow-y: auto;
    overscroll-behavior: contain;
    scroll-behavior: smooth;
    max-height: min(52vh, 360px);
    padding-right: 4px;
  }
  .burnout-notifications-list li {
    display: grid;
    gap: 10px;
    padding: 12px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--raised, #232325);
  }
  .burnout-notifications-project {
    display: grid;
    gap: 4px;
    min-width: 0;
  }
  .burnout-notifications-name {
    font-size: 14px;
    font-weight: 600;
    overflow-wrap: anywhere;
  }
  .burnout-notifications-path {
    font-size: 12px;
    color: var(--secondary);
    overflow-wrap: anywhere;
  }
  .burnout-notifications-actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    flex-wrap: wrap;
  }
  .burnout-notifications-foot {
    margin: 0;
    text-align: center;
  }
  .control.primary {
    background: var(--accent, #f07354);
    border-color: transparent;
    color: #fff;
  }
</style>