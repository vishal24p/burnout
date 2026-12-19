import { mount } from "svelte";
import { initializeDesktop } from "./controls/desktop.js";
import "./controls/status.js";
import "./controls/theme.js";
import App from "./App.svelte";
import actions from "./routes.json";
import { screens } from "./screen-loaders";

const route = location.pathname.match(/\/(\d\d)\.html$/)?.[1] as
  keyof typeof screens | undefined;
if (!route) {
  location.replace("screens/21.html" + location.search);
} else if (!screens[route]) {
  location.replace("02.html");
} else {
  void start(route);
}

async function start(route: keyof typeof screens) {
  initializeDesktop(actions);
  const screen = await screens[route]();
  mount(App, {
    target: document.body,
    props: {
      View: screen.default,
      active: screen.active,
      approval: screen.approval,
    },
  });
  screen.initialize();
  document.dispatchEvent(new Event("burnout:ready"));
}
