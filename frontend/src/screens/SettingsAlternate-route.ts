import View from "./SettingsAlternate.svelte";
import init0 from "../controls/approval-dialog.js";
import init1 from "../controls/theme-menu.js";
export const active = "Settings";
export const approval = true;
export function initialize() {
  init0();
  init1();
}
export default View;
