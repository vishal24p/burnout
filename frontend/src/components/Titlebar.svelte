<script lang="ts">
  import { onMount } from "svelte";
  import AccountMenu from "./AccountMenu.svelte";
  import NotificationMenu from "./NotificationMenu.svelte";
  import ThemeMenu from "./ThemeMenu.svelte";
  import RamPanel from "./RamPanel.svelte";

  let collapsed = $state(document.documentElement.classList.contains("burnout-collapsed"));
  let sidebarAction = $derived(collapsed ? "Expand sidebar" : "Collapse sidebar");
  let maximized = $state(false);
  let maximizeAction = $derived(maximized ? "Restore" : "Maximize");
  const currentWindow = () => window.__TAURI__?.window?.getCurrentWindow();

  function toggleSidebar() {
    collapsed = !collapsed;
    document.documentElement.classList.toggle("burnout-collapsed", collapsed);
    try { localStorage.setItem("burnout.sidebarCollapsed", String(collapsed)); } catch {}
  }

  async function syncMaximized() {
    const handle = currentWindow();
    if (handle) maximized = await handle.isMaximized();
  }

  async function windowAction(action: "minimize" | "maximize" | "close") {
    const handle = currentWindow();
    if (!handle) return;
    try {
      if (action === "maximize") {
        await handle.toggleMaximize();
        await syncMaximized();
      } else await handle[action]();
    } catch (error) {
      console.error("Window control:", error);
    }
  }

  onMount(() => {
    if (!currentWindow()) return;
    const sync = () => syncMaximized().catch(console.error);
    void sync();
    let resize: ReturnType<typeof setTimeout>;
    const schedule = () => {
      clearTimeout(resize);
      resize = setTimeout(sync, 120);
    };
    window.addEventListener("resize", schedule);
    return () => {
      window.removeEventListener("resize", schedule);
      clearTimeout(resize);
    };
  });

</script>

<header class="burnout-titlebar" aria-label="Window controls">
  <button
    type="button"
    class="burnout-sidebar-toggle"
    aria-label={sidebarAction}
    aria-controls="burnout-navigation"
    aria-expanded={!collapsed}
    title={sidebarAction}
    onclick={toggleSidebar}
  >
    <svg
      width="20"
      height="20"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <use href="./assets/lucide.svg#panel-left" />
    </svg>
  </button><AccountMenu />
  <button
    type="button"
    class="burnout-refresh-button"
    aria-label="Refresh page"
    onclick={() => location.reload()}
  >
    <svg
      width="18"
      height="18"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <use href="./assets/lucide.svg#rotate-cw" />
    </svg>
    <span class="burnout-refresh-tip" aria-hidden="true">Refresh page</span>
  </button>
  <div class="burnout-caption" data-tauri-drag-region></div>
  <RamPanel />
  <ThemeMenu />
  <NotificationMenu />
  <button
    type="button"
    class="burnout-window-action"
    data-window-action="minimize"
    aria-label="Minimize"
    title="Minimize"
    onclick={() => windowAction("minimize")}
  >
    <svg
      width="16"
      height="16"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <use href="./assets/lucide.svg#minus" />
    </svg>
  </button><button
    type="button"
    class="burnout-window-action"
    data-window-action="maximize"
    aria-label={maximizeAction}
    title={maximizeAction}
    data-maximized={maximized}
    onclick={() => windowAction("maximize")}
  >
    <svg
      data-maximize
      width="14"
      height="14"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <use href="./assets/lucide.svg#square" />
    </svg><svg
      data-restore
      width="14"
      height="14"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <use href="./assets/lucide.svg#copy" />
    </svg>
  </button><button
    type="button"
    class="burnout-window-action"
    data-window-action="close"
    aria-label="Close"
    title="Close"
    onclick={() => windowAction("close")}
  >
    <svg
      width="16"
      height="16"
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      stroke-width="1.8"
      stroke-linecap="round"
      stroke-linejoin="round"
      aria-hidden="true"
    >
      <use href="./assets/lucide.svg#x" />
    </svg>
  </button>
</header>
