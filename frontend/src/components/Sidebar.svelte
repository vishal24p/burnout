<script lang="ts">
  let { active }: { active: string } = $props();
</script>

<aside
  id="burnout-navigation"
  aria-label="Sidebar"
  style="width:216px;flex:none;background:var(--material);backdrop-filter:blur(16px);border:1px solid var(--line);border-radius:16px;padding:24px 12px 20px;display:flex;flex-direction:column"
>
  <div class="meta" style="padding:0 12px 8px">Workspace</div>
  <nav style="display:flex;flex-direction:column;gap:4px">
    <a
      href="?screen=01"
      class:nav={true}
      class:on={active === "Overview"}
      aria-label="Overview"
      data-tooltip="Overview"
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
        <use href="./assets/lucide.svg#layout-grid" />
      </svg><span>Overview</span>
    </a><a
      href="?screen=02"
      class:nav={true}
      class:on={active === "Projects"}
      aria-label="Projects"
      data-tooltip="Projects"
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
        <use href="./assets/lucide.svg#folder" />
      </svg><span>Projects</span>
    </a><a
      href="?screen=42"
      class:nav={true}
      class:on={active === "Story"}
      aria-label="Story"
      data-tooltip="Usage story"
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
        <use href="./assets/lucide.svg#book-open-text" />
      </svg><span>Story</span>
    </a>
  </nav>
  <div style="flex:1"></div>
  <div class="sidebar-utilities">
    <a
      href="?screen=06"
      class:nav={true}
      class:on={active === "Settings"}
      aria-current={active === "Settings" ? "page" : undefined}
      aria-label="Settings"
      data-tooltip="Settings"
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
        <use href="./assets/lucide.svg#settings" />
      </svg><span>Settings</span>
    </a>
  </div>
</aside>
