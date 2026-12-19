import View from "./HistoryCleared.svelte";
import init0 from "../controls/approval-dialog.js";
import init1 from "../controls/theme-menu.js";
import init2 from "../screens/HistoryCleared-controller.js";
export const active = "Settings";
export const approval = true;
export function initialize() {
  init0();
  init1();
  init2();
}
export default View;
