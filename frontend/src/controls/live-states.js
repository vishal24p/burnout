import { basename, el } from "./dom.js";

const topics = {
  "01": ["Overview", "Couldn't load usage", "Reading local sessions…"],
  "02": ["Projects", "Couldn't load projects", "Loading projects…"],
  "03": ["Project", "Couldn't load project", "Loading sessions and usage…"],
  "06": ["Settings", "Couldn't load settings", "Loading settings…"],
  21: ["Burnout", "Burnout couldn't start", "Checking the local data source…"],
  25: [
    "Projects",
    "Couldn't load permissions",
    "Loading monitoring permissions…",
  ],
  26: [
    "System tray",
    "Couldn't load monitoring settings",
    "Loading monitoring status…",
  ],
};

export function link(text, href) {
  const item = el("a", "control", text);
  item.href = href;
  return item;
}

export function button(text, click) {
  const item = el("button", "control", text);
  item.type = "button";
  item.onclick = click;
  return item;
}

export function notice(title, detail, actions = []) {
  const node = el("section", "panel live-state");
  node.append(el("h2", null, title), el("p", "meta", detail));
  const row = el("div", "live-actions");
  row.append(...actions);
  if (actions.length) node.append(row);
  return node;
}

export function showLoading(page, state) {
  const main = document.querySelector("main");
  if (!main || !topics[page]) return;
  const [heading, , loading] = topics[page];
  const text =
    page === "01" && state !== "initialScan" ? "Loading usage…" : loading;
  const template = main.querySelector("template[data-loading-view]");
  const node =
    template?.content.firstElementChild?.cloneNode(true) ?? notice(heading, text);
  node.classList.add("live-loader");
  if (!template) node.setAttribute("role", "status");
  main.prepend(node);
  main.setAttribute("aria-busy", "true");
  document.documentElement.classList.add("live-loading");
}

export function hideLoading() {
  document.querySelector(".live-loader")?.remove();
  document.querySelector("main")?.removeAttribute("aria-busy");
  document.documentElement.classList.remove("live-loading", "burnout-loading");
}

export function showFailure(page, openDiagnostics) {
  const [heading, title] = topics[page] || topics["06"];
  const main = document.querySelector("main");
  if (!main) return;
  hideLoading();
  const fallback =
    page === "03"
      ? link("Back to Projects", "02.html")
      : page === "06"
        ? link("Back to Overview", "01.html")
        : link("Open Settings", "06.html");
  const actions = [button("Retry", () => location.reload()), fallback];
  if (page === "21" && openDiagnostics)
    actions.push(
      button("Open diagnostics", async () => {
        try {
          await openDiagnostics();
        } catch {
          detail.textContent =
            "Local diagnostics are unavailable. Retry or check Settings.";
        }
      }),
    );
  const panel = notice(
    title,
    "Your Codex files have not changed. Try again or check the data source in Settings.",
    actions,
  );
  const detail = panel.querySelector("p");
  panel.setAttribute("role", "alert");
  const existing = main.querySelector("h1");
  if (!existing) main.prepend(el("h1", null, heading));
  const content = main.querySelector(
    "#content, .settings-layout, .op-panel, .live-permissions",
  );
  if (content) content.replaceChildren(panel);
  else main.replaceChildren(el("h1", null, heading), panel);
}

export function showRefreshFailure(lastSuccess, retry) {
  const main = document.querySelector("main");
  if (!main || main.querySelector(".refresh-failure")) return;
  const node = notice(
    "Couldn't refresh usage",
    "Showing the last successful snapshot from " +
      lastSuccess.toLocaleTimeString([], {
        hour: "2-digit",
        minute: "2-digit",
      }) +
      ".",
    [button("Retry", retry)],
  );
  node.classList.add("refresh-failure", "live-notice");
  node.setAttribute("role", "status");
  (main.querySelector("#content") || main).before(node);
}

export function showPermissions(data, { mutate, review, refresh }) {
  const list = document.querySelector("#monitoring-permissions");
  if (!list) return;
  const paths = new Map();
  for (const item of Object.keys(data.usage.projects))
    paths.set(item, "Monitoring");
  for (const item of data.approved ?? []) paths.set(item, "Monitoring");
  for (const item of data.usage.pending) paths.set(item, "Pending approval");
  for (const item of data.ignored ?? []) paths.set(item, "Ignored");
  for (const item of data.stopped ?? []) paths.set(item, "Stopped");
  list.replaceChildren();
  if (!paths.size) list.append(el("p", "meta", "No projects to manage yet."));
  for (const [path, state] of [...paths].sort(([a], [b]) =>
    a.localeCompare(b),
  )) {
    const row = el("div", "permission-row");
    const project = el("div");
    project.append(el("strong", null, basename(path)), el("p", "meta", path));
    const message = el("p", "meta live-error");
    message.setAttribute("role", "status");
    const actions = el("div");
    const label =
      state === "Monitoring"
        ? "Stop monitoring"
        : state === "Pending approval"
          ? "Review"
          : "Allow monitoring";
    const control = button(label, async () => {
      if (state === "Pending approval") {
        review(path);
        return;
      }
      control.disabled = true;
      message.textContent = "";
      try {
        await mutate(
          state === "Monitoring" ? "stop-project" : "allow-project",
          path,
        );
        await refresh();
      } catch {
        message.textContent = "Could not save this change. Try again.";
      } finally {
        control.disabled = false;
      }
    });
    actions.append(control, message);
    row.append(project, el("span", "meta", state), actions);
    list.append(row);
  }
}
