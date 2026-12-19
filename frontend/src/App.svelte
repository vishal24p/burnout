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
</script>

<div
  class="window-shell"
  style="display:flex;height:calc(100dvh - 36px);padding:8px;gap:8px"
>
  <Titlebar />
  <Sidebar {active} />
  <View />
</div>
{#if approval}<ApprovalDialog />{/if}
