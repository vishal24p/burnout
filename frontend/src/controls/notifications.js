export function wireNotifications(invoke) {
  const panel = document.querySelector("#burnout-notifications");
  const summary = panel.querySelector(".burnout-notice-summary");
  const details = panel.querySelector(".burnout-notice-detail");
  const projects = panel.querySelector(".burnout-notice-projects");
  let request = 0;
  panel.addEventListener("beforetoggle", async ({ newState }) => {
    const run = ++request;
    if (newState !== "open") return;
    summary.textContent = "Checking notifications…";
    details.textContent = "";
    projects.hidden = true;
    try {
      const data = await invoke("snapshot");
      if (run !== request) return;
      if (data.setup === false || data.sourceAvailable === false || data.paused === true || data.usage.errors > 0) {
        summary.textContent = data.setup === false
          ? "Finish setup to see notifications"
          : data.sourceAvailable === false
            ? "Codex source unavailable"
            : data.paused === true
              ? "Monitoring is paused"
              : "Couldn't check all projects";
        details.textContent = data.paused
          ? "Resume monitoring in Settings to check for new approvals."
          : "Open Settings to check your monitoring source.";
        return;
      }
      const count = data.usage.pending.length;
      summary.textContent =
        count === 0
          ? "You're all caught up!"
          : count === 1
            ? "1 project needs approval"
            : count + " projects need approval";
      details.textContent = count
        ? "Review which projects Burnout can monitor."
        : "Project approvals will appear here when they need your attention.";
      projects.hidden = count === 0;
    } catch {
      if (run !== request) return;
      summary.textContent = "Notifications are unavailable";
      details.textContent = "Reopen this panel to try again.";
    }
  });
}
