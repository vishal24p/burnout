<script>
  let summary = $state("Checking notifications…");
  let details = $state("");
  let pending = $state(0);
  let request = 0;

  async function load({ newState }) {
    const run = ++request;
    if (newState !== "open") return;
    summary = "Checking notifications…";
    details = "";
    pending = 0;
    try {
      const data = await window.__TAURI_INTERNALS__.invoke("snapshot");
      if (run !== request) return;
      if (data.setup === false || data.sourceAvailable === false || data.paused || data.usage.errors > 0) {
        summary = data.setup === false
          ? "Finish setup to see notifications"
          : data.sourceAvailable === false
            ? "Codex source unavailable"
            : data.paused
              ? "Monitoring is paused"
              : "Couldn't check all projects";
        details = data.paused
          ? "Resume monitoring in Settings to check for new approvals."
          : "Open Settings to check your monitoring source.";
        return;
      }
      pending = data.usage.pending.length;
      summary = pending === 0
        ? "You're all caught up!"
        : pending === 1
          ? "1 project needs approval"
          : pending + " projects need approval";
      details = pending
        ? "Review which projects Burnout can monitor."
        : "Project approvals will appear here when they need your attention.";
    } catch {
      if (run !== request) return;
      summary = "Notifications are unavailable";
      details = "Reopen this panel to try again.";
    }
  }
</script>

  <button
    type="button"
    class="burnout-notifications-button"
    popovertarget="burnout-notifications"
    aria-label="Notifications"
    data-tooltip="Notifications"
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
  </button>
  <section id="burnout-notifications" popover aria-label="Notifications" onbeforetoggle={load}>
    <h2>Notifications</h2>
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
      {#if pending}
        <a class="burnout-notice-projects" href="?screen=02">Review projects</a>
      {/if}
    </div>
  </section>
