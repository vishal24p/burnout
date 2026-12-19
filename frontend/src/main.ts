import { mount } from "svelte";
import { initializeDesktop } from "./controls/desktop.js";
import "./controls/status.js";
import { showFailure } from "./controls/live-states.js";
import "./controls/theme.js";
import App from "./App.svelte";
import actions from "./routes.json";
import designStates from "./design-states.json";
import { screens } from "./screen-loaders";

type Route = keyof typeof designStates;
const route = (new URLSearchParams(location.search).get("screen") ?? "21") as Route;
if (!Object.hasOwn(designStates, route)) {
  location.replace("?screen=02");
} else {
  void start(route).catch(() => {
    const main = document.createElement("main");
    const title = document.createElement("h1");
    title.textContent = "Burnout couldn't load this screen";
    const retry = document.createElement("button");
    retry.textContent = "Retry";
    retry.onclick = () => location.reload();
    main.append(title, retry);
    document.body.replaceChildren(main);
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
  const { view, state } = designStates[route];
  initializeDesktop(actions, view, Object.keys(designStates));
  const [screen] = await Promise.all([
    screens[view as keyof typeof screens](),
    loadStyle("./screens/" + route + ".css"),
    loadStyle("./fonts/geist.css"),
  ]);
  document.documentElement.dataset.designState = state;
  mount(App, {
    target: document.body,
    props: {
      View: screen.default,
      active: screen.active,
      approval: screen.approval,
      view,
      state,
    },
  });
  if (!("__TAURI_INTERNALS__" in window)) {
    showFailure("21");
    return;
  }
  screen.initialize();
  document.dispatchEvent(new Event("burnout:ready"));
}
