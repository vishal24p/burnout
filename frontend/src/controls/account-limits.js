import { el } from "./dom.js";

export function showAccountLimits(panel, account, invoke) {
  const title = panel.querySelector("h2");
  const body = el("div", "account-limits-body");
  body.append(el("p", "section-note", "Loading current account usage…"));
  panel.replaceChildren(title, body);
  let active = true;
  const refresh = async () => {
    try {
      const data = await invoke("account_limits");
      if (!active) return;
      const parts = [];
      if (data.plan) parts.push(el("p", "section-note", `Plan: ${data.plan}`));
      const windows = el("div", "quota-windows");
      for (const [index, window] of [data.primary, data.secondary].entries()) {
        if (!window || !Number.isFinite(window.used_percent)) continue;
        const minutes = window.window_minutes;
        const label =
          minutes === 300
            ? "5-hour window"
            : minutes === 10080
              ? "Weekly window"
              : minutes === 43200
                ? "Monthly window"
                : Number.isFinite(minutes)
                  ? `${minutes}-minute window`
                  : `Usage window ${index + 1}`;
        const remaining = Math.max(0, Math.min(100, 100 - window.used_percent));
        const text = `${remaining.toFixed(1)}%`;
        const item = el("div", "quota-window");
        item.dataset.quotaState =
          remaining <= 10 ? "critical" : remaining <= 25 ? "low" : "normal";
        item.append(el("div", "quota-heading", label));
        const value = el("div", "quota-value");
        value.append(el("strong", "mono", text), el("span", null, "left"));
        item.append(value);
        const meter = el("div", "quota-meter");
        meter.setAttribute("role", "meter");
        meter.setAttribute("aria-label", `${label} allowance remaining`);
        meter.setAttribute("aria-valuemin", "0");
        meter.setAttribute("aria-valuemax", "100");
        meter.setAttribute("aria-valuenow", String(remaining));
        meter.setAttribute("aria-valuetext", `${text} remaining`);
        const fill = el("span");
        fill.style.height = `${remaining}%`;
        meter.append(fill);
        item.append(meter);
        const meta = el("div", "quota-meta");
        if (window.resets_at)
          meta.append(
            el(
              "span",
              null,
              `Resets ${new Date(window.resets_at * 1000).toLocaleString()}`,
            ),
          );
        item.append(meta);
        windows.append(item);
      }
      if (windows.children.length) parts.push(windows);
      else parts.push(el("p", "section-note", "Usage limits unavailable."));
      if (data.checked_at)
        parts.push(
          el(
            "p",
            "section-note",
            `Checked ${new Date(data.checked_at * 1000).toLocaleString()}`,
          ),
        );
      body.replaceChildren(...parts);
    } catch (_) {
      if (active)
        body.replaceChildren(
          el(
            "p",
            "section-note",
            "Current account limits unavailable. Check Codex sign-in and try again.",
          ),
        );
    }
  };
  refresh();
  const timer = setInterval(() => {
    if (!document.hidden) refresh();
  }, 60000);
  window.addEventListener(
    "pagehide",
    () => {
      active = false;
      clearInterval(timer);
    },
    { once: true },
  );
}
