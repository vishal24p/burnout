import View from "./Permissions.svelte";
import initApproval from "../controls/approval-dialog.js";
import initTheme from "../controls/theme-menu.js";
export const active = "Projects";
export const approval = true;
export function initialize() {
  initApproval();
  initTheme();
}
export default View;
