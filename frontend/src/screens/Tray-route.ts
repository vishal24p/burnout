import View from "./Tray.svelte";
import initTheme from "../controls/theme-menu.js";
export const active = "Settings";
export const approval = false;
export function initialize() {
  initTheme();
}
export default View;
