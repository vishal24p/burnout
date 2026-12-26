import { mount, unmount } from "svelte";
import LoadingSkeleton from "../components/LoadingSkeleton.svelte";
import LiveNotice from "../components/LiveNotice.svelte";
import { permissions } from "./permission-state.js";

const topics = {
  "01": ["Overview", "Couldn't load usage"],
  "02": ["Projects", "Couldn't load projects"],
  "03": ["Project", "Couldn't load project"],
  42: ["Story", "Couldn't load usage"],
  "06": ["Settings", "Couldn't load settings"],
  21: ["Burnout", "Burnout couldn't start"],
  25: [
    "Projects",
    "Couldn't load permissions",
  ],
  26: [
    "System tray",
    "Couldn't load monitoring settings",
  ],
};

let loadingProps;
let loadingComponent;

export function configureLoading(view, state) {
  loadingProps = { view, state };
}

export function showLoading() {
  const main = document.querySelector("main");
  if (!main || loadingComponent || !loadingProps || loadingProps.view === "02") return;
  loadingComponent = mount(LoadingSkeleton, { target: main, props: loadingProps });
  main.setAttribute("aria-busy", "true");
  document.documentElement.classList.add("live-loading");
}

export function hideLoading() {
  if (loadingComponent) {
    void unmount(loadingComponent);
    loadingComponent = undefined;
  }
  document.querySelector("main")?.removeAttribute("aria-busy");
  document.documentElement.classList.remove("live-loading", "burnout-loading");
}

export function showFailure(page, openDiagnostics) {
  const [heading, title] = topics[page] || topics["06"];
  const main = document.querySelector("main");
  if (!main) return;
  hideLoading();
  const fallback = page === "03"
    ? { href: "?screen=02", label: "Back to Projects" }
    : page === "06"
      ? { href: "?screen=01", label: "Back to Overview" }
      : { href: "?screen=06", label: "Open Settings" };
  const content = main.querySelector("#content, .settings-layout, .op-panel, .live-permissions");
  const target = content ?? main;
  const showHeading = !content || !main.querySelector("h1");
  target.replaceChildren();
  mount(LiveNotice, {
    target,
    props: {
      heading: showHeading ? heading : "",
      title,
      message: "Your Codex files have not changed. Try again or check the data source in Settings.",
      fallback,
      diagnostics: page === "21" ? openDiagnostics : undefined,
      retry: () => location.reload(),
    },
  });
}

let refreshNotice;

export function hideRefreshFailure() {
  if (!refreshNotice) return;
  void unmount(refreshNotice);
  refreshNotice = undefined;
}

export function showRefreshFailure(lastSuccess, retry) {
  const main = document.querySelector("main");
  if (!main || refreshNotice) return;
  const anchor = main.querySelector("#content");
  refreshNotice = mount(LiveNotice, {
    target: anchor?.parentElement ?? main,
    ...(anchor && { anchor }),
    props: {
      title: "Couldn't refresh usage",
      message: "Showing the last successful snapshot from " +
        lastSuccess.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) + ".",
      retry,
      refresh: true,
    },
  });
}

export function showPermissions(data, actions) {
  permissions.set({ data, actions });
}
