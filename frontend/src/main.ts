import { mount } from "svelte";
import { initializeDesktop } from "./controls/desktop.js";
import "./controls/status.js";
import { configureLoading, showFailure } from "./controls/live-states.js";
import "./controls/theme.js";
import App from "./App.svelte";
import BootError from "./components/BootError.svelte";
import designStates from "./design-states.json";
import { screens } from "./screen-loaders";
import appCssUrl from "./styles/app.css?url";

type Route = keyof typeof designStates;
const route = (new URLSearchParams(location.search).get("screen") ?? "21") as Route;
if (!Object.hasOwn(designStates, route)) {
  location.replace("?screen=02");
} else {
  void start(route).catch(() => {
    document.body.replaceChildren();
    mount(BootError, { target: document.body });
  });
}

function loadStyle(href: string) {
  return new Promise<void>((resolve, reject) => {
    const sheet = document.createElement("link");
    sheet.rel = "stylesheet";
    sheet.href = href;
    sheet.onload = () => resolve();
    sheet.onerror = () => reject(new Error("Missing Burnout stylesheet: " + href));
    document.head.append(sheet);
  });
}

async function start(route: Route) {
  if (route === "40" || route === "41") {
    // A direct URL must not report a history operation that never happened.
    if (sessionStorage.getItem("burnout.historyResult") !== route) {
      location.replace("?screen=06");
      return;
    }
    sessionStorage.removeItem("burnout.historyResult");
  }
  const { view, state, loader = view } = designStates[route] as {
    view: string;
    state: string;
    loader?: string;
  };
  document.documentElement.dataset.view = view;
  configureLoading(view, state);
  initializeDesktop(view, Object.keys(designStates), route);
  const [screen] = await Promise.all([
    screens[loader as keyof typeof screens](),
    loadStyle(appCssUrl),
    loadStyle("./fonts/geist.css"),
  ]);
  document.documentElement.dataset.designState = state;
  mount(App, {
    target: document.body,
    props: {
      View: screen.default,
      active: screen.active,
      approval: screen.approval,
    },
  });
  if (!("__TAURI_INTERNALS__" in window)) {
    showFailure("21");
    return;
  }
  if ("initialize" in screen) screen.initialize();
  document.dispatchEvent(new Event("burnout:ready"));
}
