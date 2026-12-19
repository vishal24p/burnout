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
      const { usage } = await invoke("snapshot");
      if (run !== request) return;
      const count = usage.pending.length;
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
