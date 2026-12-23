<script lang="ts">
  import { onMount } from "svelte";

  type Sample = {
    appBytes: number | null;
    webviewBytes: number | null;
    complete: boolean;
  };
  type NativeWindow = Window & {
    __TAURI_INTERNALS__?: { invoke: (command: string) => Promise<Sample> };
  };
  let open = $state(false);
  let sample = $state<Sample | null>(null);
  let loading = $state(false);
  let pending = false;
  let generation = 0;
  let timer: ReturnType<typeof setInterval> | undefined;
  const valid = (n: number | null) =>
    typeof n === "number" && Number.isFinite(n) && n >= 0;
  const mib = (value: number) => (value / 1048576).toFixed(1) + " MiB";
  const total = $derived((sample?.appBytes ?? 0) + (sample?.webviewBytes ?? 0));

  async function refresh() {
    if (!open || document.hidden || pending) return;
    const ticket = generation;
    pending = true;
    try {
      const invoke = (window as NativeWindow).__TAURI_INTERNALS__?.invoke;
      const value = await invoke?.("ram_usage");
      if (generation !== ticket) return;
      sample =
        value && (valid(value.appBytes) || valid(value.webviewBytes))
          ? value
          : null;
    } catch {
      if (generation === ticket) sample = null;
    } finally {
      pending = false;
      if (generation === ticket) loading = false;
      else if (open && !document.hidden) void refresh();
    }
  }

  function sync() {
    generation++;
    clearInterval(timer);
    if (!open || document.hidden) return;
    loading = true;
    sample = null;
    void refresh();
    timer = setInterval(refresh, 5000);
  }

  function toggle(event: ToggleEvent) {
    open = event.newState === "open";
    sync();
  }

  onMount(() => {
    document.addEventListener("visibilitychange", sync);
    return () => {
      open = false;
      generation++;
      clearInterval(timer);
      document.removeEventListener("visibilitychange", sync);
    };
  });
</script>

<button
  type="button"
  class="ram-button"
  aria-label="RAM usage"
  data-tooltip="RAM usage"
  aria-expanded={open}
  popovertarget="burnout-ram"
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
    <rect x="5" y="5" width="14" height="14" rx="2" />
    <path
      d="M9 9h6v6H9zM9 2v3m6-3v3m-6 14v3m6-3v3M2 9h3m-3 6h3m14-6h3m-3 6h3"
    />
  </svg>
</button>

<section
  popover
  id="burnout-ram"
  aria-label="RAM usage"
  onbeforetoggle={toggle}
>
  <h2>RAM usage</h2>
  <div aria-live="polite">
    {#if loading}
      <p>Measuring RAM…</p>
    {:else if sample}
      <strong class="mono">
        {sample.complete ? "" : "At least "}{mib(total)}
      </strong>
      <p>{sample.complete ? "Complete sample" : "Partial sample"}</p>
      {#if sample.complete && total > 0}
        <div class="split" aria-hidden="true">
          <span style:width={(100 * (sample.appBytes ?? 0)) / total + "%"}
          ></span>
        </div>
      {/if}
      <dl>
        <dt>Burnout</dt>
        <dd>
          {sample.appBytes === null ? "Unavailable" : mib(sample.appBytes)}
        </dd>
        <dt>WebView2</dt>
        <dd>
          {sample.webviewBytes === null
            ? "Unavailable"
            : mib(sample.webviewBytes)}
        </dd>
      </dl>
    {:else}
      <p>RAM usage unavailable</p>
    {/if}
  </div>
  <p class="meta">
    Private RAM currently in memory. Refreshes only while this panel is open.
  </p>
</section>

<style>
  .ram-button {
    width: 40px;
    height: 100%;
    flex: none;
    display: grid;
    place-items: center;
    padding: 0;
    border: 0;
    background: transparent;
    color: var(--secondary);
    cursor: pointer;
  }
  .ram-button:hover,
  .ram-button:focus-visible {
    color: var(--ink);
    background: var(--raised);
  }
  #burnout-ram {
    margin: 0;
    inset: 54px 172px auto auto;
    width: min(250px, calc(100vw - 20px));
    padding: 14px;
    background: var(--surface);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: 12px;
    box-shadow: 0 12px 30px #0004;
  }
  h2 {
    margin-bottom: 12px;
  }
  strong {
    font-size: 22px;
    line-height: 1.4;
  }
  p {
    margin: 4px 0;
  }
  .split {
    height: 5px;
    margin: 10px 0;
    background: var(--secondary);
    border-radius: 4px;
    overflow: hidden;
  }
  .split span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  dl {
    display: grid;
    grid-template-columns: 1fr auto;
    gap: 4px 10px;
    margin: 10px 0;
  }
  dd {
    margin: 0;
  }
</style>
