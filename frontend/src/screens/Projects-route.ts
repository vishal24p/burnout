import View from "./Projects.svelte";
import initializeScrollEdge from "../controls/scroll-edge.js";
export const active = "Projects";
export const approval = true;
export function initialize() {
  initializeScrollEdge();
}
export default View;
