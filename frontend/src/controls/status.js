import { mount } from "svelte";
import { writable } from "svelte/store";
import ScanStatus from "../components/ScanStatus.svelte";
import { scanMessage } from "./scan-messages.js";

const message = writable("");
let host;

window.burnoutStatus = (data) => {
  const text = scanMessage(data);
  const main = document.querySelector("main");
  if (text && main && host !== main) {
    host = main;
    mount(ScanStatus, { target: main, anchor: main.firstChild, props: { message } });
  }
  message.set(text);
};
