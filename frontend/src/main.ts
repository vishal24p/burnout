import { mount } from "svelte";
import { initializeDesktop } from "./controls/desktop.js";
import "./controls/status.js";
import { showFailure } from "./controls/live-states.js";
import "./controls/theme.js";
import App from "./App.svelte";
import actions from "./routes.json";
import designStates from "./design-states.json";
import { screens } from "./screen-loaders";

const route = location.pathname.match(/\/(\d\d)\.html$/)?.[1] as
  keyof typeof designStates | undefined;
if (!route) {
  location.replace("screens/21.html" + location.search);
} else if (!designStates[route]) {
  location.replace("02.html");
} else {
  void start(route);
}

async function start(route: keyof typeof designStates) {
  if (route === "40" || route === "41") {
    // A direct URL must not report a history operation that never happened.
    if (sessionStorage.getItem("burnout.historyResult") !== route) {
      location.replace("06.html");
      return;
    }
    sessionStorage.removeItem("burnout.historyResult");
  }
  const { view, state } = designStates[route];
  initializeDesktop(actions, view, Object.keys(designStates));
  const screen = await screens[view as keyof typeof screens]();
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
