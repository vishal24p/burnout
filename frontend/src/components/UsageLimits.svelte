<script lang="ts">
  import { onMount } from "svelte";

  type UsageWindow = {
    used_percent: number;
    window_minutes?: number | null;
    resets_at?: number | null;
  };

  type Limits = {
    plan?: string | null;
    primary?: UsageWindow | null;
    secondary?: UsageWindow | null;
    checked_at?: number | null;
  };

  let { fetchLimits }: { fetchLimits: () => Promise<Limits | null> } = $props();
  let limits = $state<Limits | null>(null);
  let loading = $state(true);
  let busy = false;
  let stopped = false;

  async function refresh() {
    if (busy || stopped || document.hidden) return;
    busy = loading = true;
    try {
      const next = await fetchLimits();
      if (!stopped) limits = next;
    } catch {
      if (!stopped) limits = null;
    } finally {
      busy = loading = false;
    }
  }

  onMount(() => {
    const timer = window.setInterval(refresh, 60_000);
    const stop = () => {
      stopped = true;
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisible);
    };
    const onVisible = () => {
      if (loading && !document.hidden) void refresh();
    };
    document.addEventListener("visibilitychange", onVisible);
    window.addEventListener("pagehide", stop, { once: true });
    void refresh();
    return () => {
      stop();
      window.removeEventListener("pagehide", stop);
    };
  });

  const id = $props.id();
  const percent = new Intl.NumberFormat(undefined, {
    style: "percent", maximumFractionDigits: 1,
  });

  function remainingText(left: number) {
    if (left > 0 && left < 0.05) return "<" + percent.format(0.001);
    if (left > 99.95 && left < 100) return ">" + percent.format(0.999);
    return percent.format(left / 100);
  }

  function windowLabel(minutes: number | null | undefined, index: number) {
    if (minutes === 300) return "5-hour window";
    if (minutes === 10080) return "Weekly window";
    if (minutes === 43200) return "Monthly window";
    return minutes && minutes > 0 ? `${minutes}-minute window` : `Usage window ${index + 1}`;
  }

  function timestamp(seconds?: number | null) {
    if (seconds == null || !Number.isFinite(seconds) || seconds <= 0) return null;
    const date = new Date(seconds * 1000);
    if (Number.isNaN(date.getTime())) return null;
    return date;
  }

  const plan = $derived(limits?.plan?.trim());
  const checked = $derived(timestamp(limits?.checked_at));
  const windows = $derived([limits?.primary, limits?.secondary].flatMap((item, index) => {
    if (!item || !Number.isFinite(item.used_percent) ||
        item.used_percent < 0 || item.used_percent > 100) return [];
    const left = 100 - item.used_percent;
    return [{
      label: windowLabel(item.window_minutes, index),
      calendar: (item.window_minutes ?? 0) >= 1440,
      left,
      value: remainingText(left),
      stage: left <= 10 ? "critical" : left <= 25 ? "low" : "normal",
      reset: timestamp(item.resets_at),
    }];
  }));
</script>

{#snippet localTime(date: Date)}
  <time datetime={date.toISOString()} title={date.toLocaleString()}>
    {date.toLocaleString(undefined, {
      month: "short", day: "numeric",
      year: date.getFullYear() === new Date().getFullYear() ? undefined : "numeric",
      hour: "numeric", minute: "2-digit",
    })}
  </time>
{/snippet}

<section aria-labelledby={id} aria-busy={loading}>
  <header>
    <h2 id={id}>Usage limits</h2>
    {#if plan}
      <span class="plan">{plan[0].toUpperCase() + plan.slice(1)} plan</span>
    {:else if loading && !windows.length}
      <span class="placeholder placeholder-plan" aria-hidden="true"></span>
    {/if}
  </header>

  {#if windows.length}
    <div class="windows">
      {#each windows as period}
        <div class="period" class:low={period.stage === "low"} class:critical={period.stage === "critical"}>
          <h3>
            <svg aria-hidden="true" width="17" height="17" viewBox="0 0 24 24"
              fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round">
              {#if period.calendar}
                <rect x="3" y="5" width="18" height="16" rx="3" />
                <path d="M7 3v4m10-4v4M3 10h18" />
              {:else}
                <circle cx="12" cy="12" r="9" />
                <path d="M12 7v5l3 2" />
              {/if}
            </svg>
            {period.label}
          </h3>
          <span class="value"><strong>{period.value}</strong> left</span>
          <div class="meter" role="meter" aria-label={period.label + " allowance remaining"}
            aria-valuemin="0" aria-valuemax="100" aria-valuenow={period.left}
            aria-valuetext={period.value + " remaining" + (period.stage === "normal" ? "" : ", " + period.stage)}>
            <span class="fill" style:height={period.left + "%"}></span>
          </div>
          {#if period.reset}
            <p class="reset">
              Resets {period.reset.toLocaleDateString(undefined, {
                month: "short", day: "numeric",
                year: period.reset.getFullYear() === new Date().getFullYear() ? undefined : "numeric",
              })}
              <time datetime={period.reset.toISOString()} title={period.reset.toLocaleString()}>
                {period.reset.toLocaleTimeString(undefined, { hour: "numeric", minute: "2-digit" })}
              </time>
            </p>
          {/if}
        </div>
      {/each}
    </div>
  {:else if loading}
    <p class="loading-caption" role="status">Checking usage limits…</p>
    <div class="windows quota-skeleton" aria-hidden="true">
      {#each { length: 2 } as _}
        <div class="period">
          <div class="placeholder-label">
            <span class="placeholder placeholder-icon"></span>
            <span class="placeholder" style:width="94px"></span>
          </div>
          <div class="value"><span class="placeholder placeholder-value"></span></div>
          <div class="meter"></div>
          <div class="reset placeholder-reset">
            <span class="placeholder" style:width="78px"></span>
            <span class="placeholder" style:width="56px"></span>
          </div>
        </div>
      {/each}
    </div>
    <footer aria-hidden="true"><span class="placeholder" style:width="140px"></span></footer>
  {:else}
    <div class="unavailable">
      <p role="status">Usage limits unavailable. Check your Codex sign-in.</p>
      <button type="button" onclick={refresh}>Retry</button>
    </div>
  {/if}

  {#if windows.some(period => period.left === 0)}
    <p role="status">An observed limit is exhausted. Local monitoring remains available.</p>
  {/if}
  {#if checked && windows.length}
    <footer>Last checked {@render localTime(checked)}</footer>
  {/if}
</section>

<style>
  section {
    --text: var(--ink, #ededed);
    --subtle: var(--secondary, #a1a1a6);
    --rule: var(--line, #ffffff14);
    --track: var(--raised, #232325);
    --normal: #F07354;
    --yellow: #f2c94c;
    --red: #ff6064;
    box-sizing: border-box;
    display: grid;
    min-width: 0;
    width: 100%;
    padding: 24px;
    gap: 24px;
    align-content: space-between;
    background: var(--surface, #19191b);
    border: 1px solid var(--rule);
    border-radius: var(--panel, 14px);
    color: var(--text);
    font: 400 14px/20px var(--sans, Geist, "Segoe UI", sans-serif);
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
    container-type: inline-size;
  }
  :global([data-theme="light"]) section {
    --text: var(--ink, #202024);
    --subtle: var(--secondary, #55555d);
    --rule: var(--line, #2020241f);
    --track: #e5e5e9;
    --yellow: #a67c00;
    --red: #ca2833;
    background: var(--surface, #fff);
  }
  header, .unavailable {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 8px 12px;
  }
  h2, h3, p { margin: 0; }
  h2 { font-size: 18px; line-height: 26px; font-weight: 600; text-wrap: balance; }
  .plan {
    padding: 2px 9px;
    background: var(--theme-soft, #88888812);
    border: 1px solid var(--rule);
    border-radius: 7px;
    color: var(--text);
    font-size: 12px;
    font-weight: 500;
  }
  .windows {
    display: grid;
    grid-auto-flow: column;
    grid-auto-columns: minmax(0, 1fr);
    grid-template-rows: repeat(4, auto);
  }
  .period {
    --fill: var(--normal);
    display: grid;
    grid-row: 1 / -1;
    grid-template-rows: subgrid;
    justify-items: center;
    text-align: center;
    padding-inline: 6px;
  }
  h3 {
    display: flex;
    align-items: center;
    align-self: center;
    gap: 7px;
    font-size: 14px;
    font-weight: 500;
    text-wrap: balance;
  }
  h3 svg { flex: none; color: var(--subtle); }
  .value { margin-top: 6px; font-size: 13px; color: var(--subtle); }
  strong { font-size: 30px; line-height: 36px; font-weight: 600; color: var(--text); }
  .meter {
    display: flex;
    align-items: flex-end;
    width: clamp(48px, 17cqi, 64px);
    height: 156px;
    margin-top: 14px;
    overflow: hidden;
    border-radius: 8px;
    background: var(--track);
  }
  .fill {
    flex: none;
    width: 100%;
    border-radius: 5px 5px 0 0;
    background: var(--fill);
  }
  .reset { margin-top: 14px; }
  .reset time { display: block; color: var(--text); font-weight: 500; line-height: 22px; }
  .low { --fill: var(--yellow); }
  .critical { --fill: var(--red); }
  .low strong, .critical strong { color: var(--fill); }
  :global([data-theme="light"]) .low strong { color: #805f00; }
  p { font-size: 13px; line-height: 18px; color: var(--subtle); text-wrap: pretty; }
  footer {
    margin-top: 8px;
    text-align: center;
    font-size: 12px;
    line-height: 18px;
    color: var(--muted, #96969e);
  }
  footer time { display: inline-block; }
  :global([data-theme="light"]) footer { color: var(--muted, #696970); }
  button {
    background: transparent;
    color: var(--text);
    font: inherit;
    padding: 6px 12px;
    border: 1px solid var(--subtle);
    border-radius: 8px;
    cursor: pointer;
  }
  .placeholder {
    display: inline-block;
    max-width: 100%;
    height: 12px;
    border-radius: 4px;
    background: var(--track);
  }
  .placeholder-plan { width: 78px; height: 26px; border-radius: 7px; }
  .placeholder-label { display: flex; align-items: center; gap: 7px; height: 20px; max-width: 100%; }
  .placeholder-icon { flex: none; width: 17px; height: 17px; border-radius: 50%; }
  .placeholder-value { width: 80px; height: 28px; margin-block: 4px; }
  .placeholder-reset { display: grid; justify-items: center; gap: 9px; min-height: 40px; }
  .loading-caption { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
  @media (hover: hover) and (pointer: fine) {
    button:hover { background: var(--theme-active, #88888820); }
  }
  button:active { background: var(--theme-active, #88888820); }
  button:focus-visible { outline: 2px solid var(--text); outline-offset: 3px; }
  @container (max-width: 310px) {
    h3 svg { display: none; }
    h3, .reset { font-size: 13px; }
    strong { font-size: 24px; line-height: 30px; }
    .value { font-size: 12px; }
  }
  @container (max-width: 221px) {
    .value { display: grid; }
    h3 { max-width: 9ch; }
  }
  @media (forced-colors: active) {
    .meter { forced-color-adjust: none; --track: Canvas; --fill: Highlight; outline: 1px solid CanvasText; }
  }
</style>
