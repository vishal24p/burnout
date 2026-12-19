import View from "./Project.svelte";
import init3 from "../controls/scroll-edge.js";
export const active = "Projects";
export const approval = true;
export function initialize() {
  init3();
}
export default View;
