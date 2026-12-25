<script>
  import { onMount, tick } from "svelte";
  import { basename } from "../controls/dom.js";

  let summary = $state("Checking notifications…");
  let details = $state("");
  /** Bell badge only — never cleared while the panel is loading */
  let badgePending = $state([]);
  /** Rows shown inside the open panel */
  let panelPending = $state([]);
  let panelOpen = $state(false);
  let busyPath = $state(null);
  let removing = $state(new Set());
  let panel = $state(null);
  let request = 0;

  const visibleRows = 5;

  function shortPath(path) {
    if (path.length <= 52) return path;
    return path.slice(0, 22) + "…" + path.slice(-26);
  }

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

  function applyPending(paths) {
    badgePending = paths;
    if (panelOpen) panelPending = paths;
    setSummary();
  }

  async function syncBadge() {
    const result = await fetchSnapshot();
    if (result.error || result.blocked) {
      applyPending([]);
      return;
    }
    applyPending(result.pending);
  }

  function setSummary() {
    const count = panelOpen ? panelPending.length : badgePending.length;
    summary = count === 0
      ? "You're all caught up!"
      : count === 1
        ? "1 project needs approval"
        : count + " projects need approval";
    details = count
      ? "Choose which folders Burnout may monitor."
      : "Project approvals will appear here when they need your attention.";
  }

  async function onPanelToggle({ newState }) {
    panelOpen = newState === "open";
    if (!panelOpen) return;
    const run = ++request;
    summary = "Checking notifications…";
    details = "";
    panelPending = [];
    const result = await fetchSnapshot();
    if (run !== request || !panelOpen) return;
    if (result.error) {
      panelPending = [];
      summary = "Notifications are unavailable";
      details = "Reopen this panel to try again.";
      return;
    }
    if (result.blocked) {
      panelPending = [];
      [summary, details] = blockedMessage(result.data);
      return;
    }
    badgePending = result.pending;
    panelPending = result.pending;
    setSummary();
  }

  function closePanel(event) {
    event?.preventDefault?.();
    event?.stopPropagation?.();
    const node = panel ?? document.getElementById("burnout-notifications");
    if (node && typeof node.hidePopover === "function") node.hidePopover();
  }

  async function decide(approved, path) {
    if (busyPath) return;
    busyPath = path;
    try {
      const ok = await window.burnout?.decideProject?.(approved, path);
      if (!ok) return;
      removing = new Set(removing).add(path);
      await tick();
      window.setTimeout(() => {
        const nextPaths = panelPending.filter((item) => item !== path);
        panelPending = nextPaths;
        badgePending = badgePending.filter((item) => item !== path);
        const next = new Set(removing);
        next.delete(path);
        removing = next;
        setSummary();
      }, 150);
    } finally {
      busyPath = null;
    }
  }

  onMount(() => {
    let stop = false;
    void tick().then(() => {
      if (panel?.parentElement && panel.parentElement !== document.body) {
        document.body.appendChild(panel);
      }
    });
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
    aria-label={badgePending.length ? `Notifications, ${badgePending.length} pending` : "Notifications"}
    data-tooltip="Notifications"
    data-pending={badgePending.length || undefined}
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
    {#if badgePending.length}
      <span class="burnout-notifications-badge" aria-hidden="true">{badgePending.length > 9 ? "9+" : badgePending.length}</span>
    {/if}
  </button>
  <section id="burnout-notifications" class="burnout-notif-panel" bind:this={panel} popover="manual" aria-labelledby="burnout-notif-title" onbeforetoggle={onPanelToggle}>
    <header class="burnout-notif-head">
      <div class="burnout-notif-head-copy">
        <div class="burnout-notif-title-row">
          <h2 id="burnout-notif-title">Notifications</h2>
          {#if panelPending.length}
            <span class="burnout-notif-pill" aria-hidden="true">{panelPending.length}</span>
          {/if}
        </div>
        {#if panelPending.length}
          <p class="burnout-notif-lede">{details}</p>
        {/if}
      </div>
      <button
        type="button"
        class="burnout-notif-close"
        aria-label="Dismiss"
        popovertarget="burnout-notifications"
        popovertargetaction="hide"
        onclick={closePanel}
      >
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true">
          <path d="M18 6 6 18M6 6l12 12" stroke-linecap="round" />
        </svg>
      </button>
    </header>

    {#if panelPending.length}
      <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
      <div
        class="burnout-notif-scroll"
        class:burnout-notif-scroll-fade={panelPending.length > visibleRows}
        tabindex="0"
        role="region"
        aria-label="Pending projects"
      >
        <ul class="burnout-notif-list" aria-live="polite">
          {#each panelPending as path (path)}
            {@const name = basename(path)}
            <li class:burnout-notif-out={removing.has(path)}>
              <div class="burnout-notif-row" title={name + "\n" + path}>
                <div class="burnout-notif-icon" aria-hidden="true">
                  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5">
                    <path d="M3 6h7l2 2h9v12H3z" />
                  </svg>
                </div>
                <div class="burnout-notif-copy">
                  <span class="burnout-notif-name">{name}</span>
                  <span class="burnout-notif-path">{shortPath(path)}</span>
                </div>
                <div class="burnout-notif-actions">
                  <button
                    type="button"
                    class="burnout-notif-btn"
                    disabled={busyPath !== null}
                    aria-label={"Ignore monitoring for " + name}
                    onclick={() => decide(false, path)}
                  >Ignore</button>
                  <button
                    type="button"
                    class="burnout-notif-btn burnout-notif-btn-primary"
                    disabled={busyPath !== null}
                    aria-label={"Allow monitoring for " + name}
                    onclick={() => decide(true, path)}
                  >Allow</button>
                </div>
              </div>
            </li>
          {/each}
        </ul>
      </div>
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
  </section>

<style>
  .burnout-notifications-button {
    position: relative;
  }
  .burnout-notifications-badge {
    position: absolute;
    top: 1px;
    right: 1px;
    min-width: 15px;
    padding: 0 4px;
    border-radius: 999px;
    background: var(--accent, #f07354);
    color: #fff;
    font-size: 9px;
    font-weight: 700;
    line-height: 15px;
    text-align: center;
    pointer-events: none;
    box-shadow: 0 0 0 2px var(--surface, #19191b);
  }

  :global(#burnout-notifications.burnout-notif-panel:not(:popover-open)) {
    display: none !important;
    pointer-events: none !important;
  }

  :global(#burnout-notifications.burnout-notif-panel) {
    --ease-out: cubic-bezier(0.23, 1, 0.32, 1);
    z-index: 50;
    -webkit-app-region: no-drag;
    display: none;
    flex-direction: column;
    gap: 0;
    height: auto !important;
    max-height: min(400px, calc(100dvh - 64px)) !important;
    padding: 0 !important;
    overflow: hidden !important;
    transform-origin: calc(100% - 28px) 0;
    opacity: 0;
    transform: scale(0.97) translateY(-6px);
    transition:
      opacity 160ms var(--ease-out),
      transform 160ms var(--ease-out),
      overlay 160ms allow-discrete,
      display 160ms allow-discrete;
  }

  :global(#burnout-notifications.burnout-notif-panel:popover-open) {
    display: flex;
    opacity: 1;
    transform: scale(1) translateY(0);
  }

  @starting-style {
    :global(#burnout-notifications.burnout-notif-panel:popover-open) {
      opacity: 0;
      transform: scale(0.97) translateY(-6px);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    :global(#burnout-notifications.burnout-notif-panel) {
      transition: none;
    }
    .burnout-notif-out {
      transition: none !important;
    }
  }

  .burnout-notif-head {
    display: flex;
    align-items: flex-start;
    justify-content: space-between;
    gap: 10px;
    padding: 14px 14px 0 16px;
    flex: none;
  }

  .burnout-notif-head-copy {
    min-width: 0;
    flex: 1;
  }

  .burnout-notif-title-row {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .burnout-notif-head h2 {
    margin: 0;
    font-size: 15px;
    font-weight: 600;
    letter-spacing: -0.2px;
  }

  .burnout-notif-close {
    -webkit-app-region: no-drag;
    flex: none;
    display: grid;
    place-items: center;
    width: 32px;
    height: 32px;
    margin: -4px -2px 0 0;
    padding: 0;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--secondary);
    cursor: pointer;
    transition: background 120ms ease, color 120ms ease, transform 100ms cubic-bezier(0.23, 1, 0.32, 1);
  }

  .burnout-notif-close:hover {
    background: var(--raised);
    color: var(--ink);
  }

  .burnout-notif-close:active {
    transform: scale(0.97);
  }

  .burnout-notif-close:focus-visible {
    outline: 2px solid var(--accent, #f07354);
    outline-offset: 2px;
  }

  .burnout-notif-lede {
    margin: 4px 0 0;
    font-size: 12px;
    line-height: 1.4;
    color: var(--secondary);
    max-width: 36ch;
  }

  .burnout-notif-pill {
    flex: none;
    padding: 2px 8px;
    border-radius: 999px;
    font-size: 11px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
    background: color-mix(in srgb, var(--accent, #f07354) 16%, transparent);
    color: var(--accent, #f07354);
  }

  .burnout-notif-scroll {
    --notif-row: 50px;
    margin: 12px 8px 14px;
    max-height: calc(var(--notif-row) * 5 + 8px);
    overflow-y: auto;
    overflow-x: hidden;
    overscroll-behavior: contain;
    scroll-behavior: smooth;
    scrollbar-gutter: stable;
    border-radius: 12px;
    background: color-mix(in srgb, var(--raised, #232325) 55%, transparent);
  }

  .burnout-notif-scroll-fade {
    mask-image: linear-gradient(to bottom, #000 0%, #000 calc(100% - 28px), transparent 100%);
  }

  .burnout-notif-scroll:focus-visible {
    outline: 2px solid var(--accent, #f07354);
    outline-offset: 2px;
  }

  .burnout-notif-scroll::-webkit-scrollbar {
    width: 7px;
  }

  .burnout-notif-scroll::-webkit-scrollbar-thumb {
    border-radius: 999px;
    background: color-mix(in srgb, var(--secondary) 45%, transparent);
  }

  .burnout-notif-list {
    list-style: none;
    margin: 0;
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .burnout-notif-list li {
    min-height: var(--notif-row);
    border-radius: 10px;
    transition:
      opacity 140ms cubic-bezier(0.23, 1, 0.32, 1),
      transform 140ms cubic-bezier(0.23, 1, 0.32, 1),
      max-height 180ms cubic-bezier(0.23, 1, 0.32, 1);
  }

  .burnout-notif-out {
    opacity: 0;
    transform: translateX(8px);
    max-height: 0 !important;
    margin: 0 !important;
    padding: 0 !important;
    pointer-events: none;
  }

  .burnout-notif-row {
    display: grid;
    grid-template-columns: 30px minmax(0, 1fr) auto;
    gap: 8px 10px;
    align-items: center;
    min-height: var(--notif-row);
    padding: 6px 8px;
    border-radius: 10px;
    transition: background 120ms ease;
    box-sizing: border-box;
  }

  .burnout-notif-row:hover {
    background: color-mix(in srgb, var(--raised, #232325) 85%, var(--surface));
  }

  .burnout-notif-icon {
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    background: var(--raised, #232325);
    color: var(--secondary);
  }

  .burnout-notif-copy {
    min-width: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    gap: 2px;
    overflow: hidden;
  }

  .burnout-notif-name {
    font-size: 13px;
    font-weight: 600;
    line-height: 1.35;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .burnout-notif-path {
    font-size: 10px;
    line-height: 1.35;
    color: var(--secondary);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .burnout-notif-actions {
    display: flex;
    gap: 6px;
    flex: none;
  }

  .burnout-notif-btn {
    height: 28px;
    padding: 0 10px;
    border-radius: 7px;
    border: 0;
    background: color-mix(in srgb, var(--raised, #232325) 70%, transparent);
    color: var(--ink);
    font: 500 12px/1 var(--sans);
    cursor: pointer;
    transition: transform 100ms cubic-bezier(0.23, 1, 0.32, 1), background 120ms ease, border-color 120ms ease;
  }

  .burnout-notif-btn:active:not(:disabled) {
    transform: scale(0.97);
  }

  .burnout-notif-btn:disabled {
    opacity: 0.45;
    cursor: default;
  }

  .burnout-notif-btn-primary {
    background: var(--accent, #f07354);
    border-color: transparent;
    color: #fff;
  }

  .burnout-notif-btn-primary:hover:not(:disabled) {
    filter: brightness(1.05);
  }

  .burnout-notif-btn:not(.burnout-notif-btn-primary):hover:not(:disabled) {
    background: var(--raised);
  }
</style>