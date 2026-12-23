<script lang="ts">
  import type { Component } from "svelte";
  import Titlebar from "./components/Titlebar.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import ApprovalDialog from "./components/ApprovalDialog.svelte";

  let {
    View,
    active,
    approval,
  }: {
    View: Component;
    active: string;
    approval: boolean;
  } = $props();
  let touchedTooltip: Element | null = null;

  function clearTouchedTooltip() {
    touchedTooltip?.removeAttribute("data-tooltip-pressed");
    touchedTooltip = null;
  }

  function startTouchedTooltip(event: PointerEvent) {
    if (event.pointerType !== "touch" || !event.isPrimary) return;
    clearTouchedTooltip();
    if (!(event.target instanceof Element)) return;
    touchedTooltip = event.target.closest("[data-tooltip]");
    touchedTooltip?.setAttribute("data-tooltip-pressed", "");
  }
</script>

<svelte:window
  onpointerdown={startTouchedTooltip}
  onpointerup={clearTouchedTooltip}
  onpointercancel={clearTouchedTooltip}
  onblur={clearTouchedTooltip}
/>

<div
  class="window-shell"
  style="display:flex;height:calc(100dvh - 36px);padding:8px;gap:8px"
>
  <Titlebar />
  <Sidebar {active} />
  <View />
</div>
{#if approval}<ApprovalDialog />{/if}
