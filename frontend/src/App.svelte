<script lang="ts">
  import type { Component } from "svelte";
  import Titlebar from "./components/Titlebar.svelte";
  import Sidebar from "./components/Sidebar.svelte";
  import LoadingSkeleton from "./components/LoadingSkeleton.svelte";
  import ApprovalDialog from "./components/ApprovalDialog.svelte";

  let {
    View,
    active,
    approval,
    view,
    state,
  }: {
    View: Component;
    active: string;
    approval: boolean;
    view: string;
    state: string;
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
<LoadingSkeleton {view} {state} />
{#if approval}<ApprovalDialog />{/if}
