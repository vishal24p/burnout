import View from "./Overview.svelte";
import init0 from "../screens/Overview-controller.js";
import init1 from "../controls/approval-dialog.js";
import init2 from "../controls/theme-menu.js";
export const active = "Overview";
export const approval = true;
export function initialize() {
  init0();
  init1();
  init2();
}
export default View;
