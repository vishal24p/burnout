<script>
  import { onMount, tick } from "svelte";
  const options = ["Light", "Dark", "System"];
  const icons = { Light: "sun", Dark: "moon", System: "monitor" };
  let choice = $state(window.burnoutTheme.get());
  let open = $state(false);
  let wrap = $state();
  let trigger = $state();
  let items = [];

  onMount(() => {
    const update = (event) => { choice = event.detail; };
    document.addEventListener("burnout:theme", update);
    return () => document.removeEventListener("burnout:theme", update);
  });

  async function show(focus = false) {
    open = true;
    if (focus) {
      await tick();
      items[options.indexOf(choice)]?.focus({ preventScroll: true });
    }
  }

  function hide(restore = false) {
    open = false;
    if (restore) trigger?.focus({ preventScroll: true });
  }

  function choose(theme) {
    window.burnoutTheme.set(theme);
    hide(true);
  }

  function triggerKey(event) {
    const toggle = ["Enter", " "].includes(event.key);
    if (["ArrowUp", "ArrowDown"].includes(event.key) || toggle) {
      event.preventDefault();
      if (toggle && open) hide(true);
      else show(true);
    } else if (event.key === "Escape" && open) {
      event.preventDefault();
      hide(true);
    }
  }

  function menuKey(event) {
    const current = items.indexOf(document.activeElement);
    const count = options.length;
    let next = -1;
    if (event.key === "ArrowDown") next = (current + 1) % count;
    else if (event.key === "ArrowUp") next = (current + count - 1) % count;
    else if (event.key === "Home") next = 0;
    else if (event.key === "End") next = count - 1;
    else if (event.key === "Escape") {
      event.preventDefault();
      hide(true);
    } else if (event.key === "Tab") hide();
    if (next >= 0) {
      event.preventDefault();
      items[next]?.focus({ preventScroll: true });
    }
  }
</script>

<svelte:document
  onpointerdown={(event) => { if (open && !wrap?.contains(event.target)) hide(); }}
/>

<div class="burnout-theme">
  <div class="sidebar-theme-wrap" bind:this={wrap} onfocusout={(event) => {
    if (open && event.relatedTarget && !wrap.contains(event.relatedTarget)) hide();
  }}>
    <button type="button" class="sidebar-theme nav" id="sidebar-theme-trigger"
      aria-haspopup="menu" aria-expanded={open} aria-controls="sidebar-theme-menu"
      aria-label={"Theme: " + choice} data-tooltip={"Theme: " + choice} bind:this={trigger} onclick={() => open ? hide() : show()}
      onkeydown={triggerKey}
    >
      <span class="sidebar-theme-icon">
        {#each options as theme}
          <svg class={"theme-" + theme.toLowerCase()} width="20" height="20" viewBox="0 0 24 24"
            fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round"
            stroke-linejoin="round" aria-hidden="true">
            <use href={"./assets/lucide.svg#" + icons[theme]} />
          </svg>
        {/each}
      </span>
      <span class="sidebar-theme-label">Theme</span>
      <span class="sidebar-theme-value">
        <span id="sidebar-theme-current">{choice}</span>
        <svg class="theme-chevron" viewBox="0 0 24 24" fill="none" stroke="currentColor"
          stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
          <path d="m7 10 5 5 5-5" />
        </svg>
      </span>
    </button>
    <div class="sidebar-theme-menu" id="sidebar-theme-menu" role="menu" aria-label="Choose theme" hidden={!open}
      onkeydown={menuKey} tabindex="-1">
      {#each options as theme, index}
        <button type="button" class="theme-option" role="menuitemradio" aria-checked={theme === choice}
          data-theme-option={theme} bind:this={items[index]} onclick={() => choose(theme)}>
          <svg class="theme-option-icon" width="16" height="16" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <use href={"./assets/lucide.svg#" + icons[theme]} />
          </svg>
          <span>{theme}</span>
          <svg class="theme-check" width="16" height="16" viewBox="0 0 24 24" fill="none"
            stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
            <use href="./assets/lucide.svg#check" />
          </svg>
        </button>
      {/each}
    </div>
  </div>
</div>
