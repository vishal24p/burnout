(() => {
  "use strict";
  window.burnoutStatus = (data) => {
    const main = document.querySelector("main");
    if (!main) return;
    let notice = main.querySelector("#burnout-scan-status");
    const messages = [];
    if (data.paused)
      messages.push(
        "Monitoring is paused. Displayed usage may be out of date.",
      );
    if (data.sourceAvailable === false)
      messages.push("The selected Codex source is unavailable.");
    if (data.usage?.errors > 0)
      messages.push(
        `${data.usage.errors} source read error(s). Usage may be incomplete.`,
      );
    if (data.usage?.conflicting_sessions > 0)
      messages.push(
        `${data.usage.conflicting_sessions} conflicting session ID(s) excluded from usage.`,
      );
    if (!messages.length) {
      notice?.remove();
      return;
    }
    if (!notice) {
      notice = document.createElement("div");
      notice.id = "burnout-scan-status";
      notice.setAttribute("role", "status");
      notice.style.cssText =
        "margin:8px 0;padding:10px 12px;border:1px solid #555;border-radius:8px;color:inherit;font-size:13px";
      main.prepend(notice);
    }
    notice.textContent = messages.join(" ");
  };
})();
