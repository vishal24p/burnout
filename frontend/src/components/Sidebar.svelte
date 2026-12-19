<script lang="ts">
  let { active }: { active: string } = $props();
</script>

<aside
  id="burnout-navigation"
  aria-label="Sidebar"
  style="width:216px;flex:none;background:var(--material);backdrop-filter:blur(16px);border:1px solid var(--line);border-radius:16px;padding:24px 12px 20px;display:flex;flex-direction:column"
>
  <div
    style="display:flex;align-items:center;padding:0 12px;margin-bottom:32px"
  >
    <img
      src="../assets/burnout-logo.svg"
      alt="Burnout logo"
      width="36"
      height="36"
      style="display:block;flex:none"
    />
  </div>
  <div class="meta" style="padding:0 12px 8px">Workspace</div>
  <nav style="display:flex;flex-direction:column;gap:4px">
    <a
      href="#"
      class:nav={true}
      class:on={active === "Overview"}
      data-doop-on="click"
      data-doop-action="navigate:Qy6Xj10FcF"
      aria-label="Overview"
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
        <use href="../assets/lucide.svg#layout-grid" />
      </svg><span>Overview</span>
    </a><a
      href="#"
      class:nav={true}
      class:on={active === "Projects"}
      data-doop-on="click"
      data-doop-action="navigate:9odAMehErl"
      aria-label="Projects"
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
        <use href="../assets/lucide.svg#folder" />
      </svg><span>Projects</span>
    </a>
  </nav>
  <div style="flex:1"></div>
  <div class="sidebar-utilities">
    <a
      href="#"
      class:nav={true}
      class:on={active === "Settings"}
      data-doop-on="click"
      data-doop-action="navigate:In-frBcgdR"
      aria-current={active === "Settings" ? "page" : undefined}
      aria-label="Settings"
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
        <use href="../assets/lucide.svg#settings" />
      </svg><span>Settings</span>
    </a>
  </div>
</aside>
