import View from "./Projects.svelte";
import init0 from "../screens/Projects-controller.js";
import init1 from "../controls/approval-dialog.js";
import init2 from "../controls/theme-menu.js";
import init3 from "../controls/scroll-edge.js";
export const active = "Projects";
export const approval = true;
export function initialize() {
  init0();
  init1();
  init2();
  init3();
}
export default View;
