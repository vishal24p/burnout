<script lang="ts">
  import RamPanel from "./RamPanel.svelte";
</script>

<header class="burnout-titlebar" aria-label="Window controls">
  <button
    type="button"
    class="burnout-sidebar-toggle"
    aria-label="Collapse sidebar"
    aria-controls="burnout-navigation"
    aria-expanded="true"
    title="Collapse sidebar"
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
      <use href="../assets/lucide.svg#panel-left" />
    </svg>
  </button><button
    type="button"
    class="burnout-account-button"
    popovertarget="burnout-account"
    aria-label="Account"
    aria-describedby="burnout-account-tooltip"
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
      <use href="../assets/lucide.svg#circle-user-round" />
    </svg>
  </button><span id="burnout-account-tooltip" role="tooltip">Account</span>
  <section id="burnout-account" popover aria-label="Account">
    <h2>Account</h2>
    <div class="burnout-account-identity">
      <p class="burnout-account-name">Add your name</p>
      <button
        type="button"
        class="burnout-edit-name"
        aria-label="Edit name"
        title="Edit name"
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
          <use href="../assets/lucide.svg#pencil" />
        </svg>
      </button>
    </div>
    <a class="burnout-account-settings" href="06.html">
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
        <use href="../assets/lucide.svg#settings" />
      </svg>Settings
    </a>
  </section>
  <button
    type="button"
    class="burnout-refresh-button"
    aria-label="Refresh page"
    title="Refresh page"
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
      <use href="../assets/lucide.svg#rotate-cw" />
    </svg>
  </button>
  <div class="burnout-caption" data-tauri-drag-region></div>
  <RamPanel />
  <div class="burnout-theme">
    <div class="sidebar-theme-wrap">
      <button
        type="button"
        class="sidebar-theme nav"
        id="sidebar-theme-trigger"
        aria-haspopup="menu"
        aria-expanded="false"
        aria-controls="sidebar-theme-menu"
        aria-label="Theme: Dark"
      >
        <span class="sidebar-theme-icon">
          <svg
            class="theme-dark"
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
            <use href="../assets/lucide.svg#moon" />
          </svg><svg
            class="theme-light"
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
            <use href="../assets/lucide.svg#sun" />
          </svg><svg
            class="theme-system"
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
            <use href="../assets/lucide.svg#monitor" />
          </svg>
        </span><span class="sidebar-theme-label">Theme</span><span
          class="sidebar-theme-value"
        >
          <span id="sidebar-theme-current">Dark</span><svg
            class="theme-chevron"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            stroke-width="1.5"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="m7 10 5 5 5-5" />
          </svg>
        </span>
      </button>
      <div
        class="sidebar-theme-menu"
        id="sidebar-theme-menu"
        role="menu"
        aria-label="Choose theme"
        hidden
      >
        <button
          type="button"
          class="theme-option"
          role="menuitemradio"
          aria-checked="false"
          data-theme-option="Light"
        >
          <svg
            class="theme-option-icon"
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
            <use href="../assets/lucide.svg#sun" />
          </svg><span>Light</span><svg
            class="theme-check"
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
            <use href="../assets/lucide.svg#check" />
          </svg>
        </button><button
          type="button"
          class="theme-option"
          role="menuitemradio"
          aria-checked="true"
          data-theme-option="Dark"
        >
          <svg
            class="theme-option-icon"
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
            <use href="../assets/lucide.svg#moon" />
          </svg><span>Dark</span><svg
            class="theme-check"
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
            <use href="../assets/lucide.svg#check" />
          </svg>
        </button><button
          type="button"
          class="theme-option"
          role="menuitemradio"
          aria-checked="false"
          data-theme-option="System"
        >
          <svg
            class="theme-option-icon"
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
            <use href="../assets/lucide.svg#monitor" />
          </svg><span>System</span><svg
            class="theme-check"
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
            <use href="../assets/lucide.svg#check" />
          </svg>
        </button>
      </div>
    </div>
  </div>
  <button
    type="button"
    class="burnout-notifications-button"
    popovertarget="burnout-notifications"
    aria-label="Notifications"
    title="Notifications"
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
      <use href="../assets/lucide.svg#bell" />
    </svg>
  </button>
  <section id="burnout-notifications" popover aria-label="Notifications">
    <h2>Notifications</h2>
    <div class="burnout-notifications-center">
      <div class="burnout-notifications-symbol">
        <svg
          width="34"
          height="34"
          viewBox="0 0 24 24"
          fill="none"
          stroke="currentColor"
          stroke-width="1.8"
          stroke-linecap="round"
          stroke-linejoin="round"
          aria-hidden="true"
        >
          <use href="../assets/lucide.svg#bell" />
        </svg>
      </div>
      <div aria-live="polite">
        <strong class="burnout-notice-summary">
          You&#39;re all caught up!
        </strong>
        <p class="burnout-notice-detail">
          Project approvals will appear here when they need your attention.
        </p>
      </div>
      <a class="burnout-notice-projects" href="02.html" hidden>
        Review projects
      </a>
    </div>
  </section>
  <button
    type="button"
    class="burnout-window-action"
    data-window-action="minimize"
    aria-label="Minimize"
    title="Minimize"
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
      <use href="../assets/lucide.svg#minus" />
    </svg>
  </button><button
    type="button"
    class="burnout-window-action"
    data-window-action="maximize"
    aria-label="Maximize"
    title="Maximize"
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
      <use href="../assets/lucide.svg#square" />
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
      <use href="../assets/lucide.svg#copy" />
    </svg>
  </button><button
    type="button"
    class="burnout-window-action"
    data-window-action="close"
    aria-label="Close"
    title="Close"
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
      <use href="../assets/lucide.svg#x" />
    </svg>
  </button>
</header>
