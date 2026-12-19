<script lang="ts">
  let { start, end, boundary, apply }: {
    start: string; end: string;
    boundary: (preview: string, age: number) => string;
    apply: (start: string, end: string) => void;
  } = $props();

  const presets = {
    Today: ["2026-11-30", 0],
    "Last 7 days": ["2026-11-24", 6],
    "Last 30 days": ["2026-11-01", 29],
    "Last 90 days": ["2026-09-02", 89],
    "Last 12 months": ["2025-12-01", 364],
    "All time": null,
    Custom: null,
  } as const;
  type Preset = keyof typeof presets;

  let container: HTMLDivElement;
  let trigger: HTMLButtonElement;
  let open = $state(false);
  let draftStart = $state("");
  let draftEnd = $state<string | null>(null);
  let month = $state(new Date(2026, 10, 1));
  let selected = $state<Preset>("Last 7 days");
  let draftMode = $state<Preset>("Last 7 days");
  const weekdays = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
  const today = $derived(boundary("2026-11-30", 0));
  const year = $derived(month.getFullYear());
  const monthIndex = $derived(month.getMonth());
  const dayCount = $derived(new Date(year, monthIndex + 1, 0).getDate());
  const offset = $derived((month.getDay() + 6) % 7);
  const asDate = (value: string) => new Date(value + "T12:00:00");

  export function show() {
    draftStart = start;
    draftEnd = end;
    draftMode = selected;
    toMonth(end);
    open = true;
  }
  function toMonth(value: string) {
    const date = asDate(value);
    month = new Date(date.getFullYear(), date.getMonth(), 1);
  }
  function close(focus = false) {
    if (!open) return;
    open = false;
    if (focus) trigger?.focus();
  }
  function navigate(delta: number) {
    const next = new Date(year, monthIndex + delta, 1);
    if (delta < 0 || next <= asDate(today)) month = next;
  }
  function selectPreset(preset: Preset) {
    draftMode = preset;
    draftEnd = today;
    const spec = presets[preset];
    if (spec) draftStart = boundary(...spec);
    else if (preset === "All time") draftStart = "0000-01-01";
    else {
      draftStart = start;
      draftEnd = null;
    }
    toMonth(draftEnd ?? today);
  }
  function selectDay(day: string) {
    if (draftEnd) {
      draftStart = day;
      draftEnd = null;
    } else if (day < draftStart) {
      draftEnd = draftStart;
      draftStart = day;
    } else draftEnd = day;
    draftMode = "Custom";
  }
  function keyFor(day: number) {
    return year + "-" + String(monthIndex + 1).padStart(2, "0") + "-" + String(day).padStart(2, "0");
  }
  function label(a: string, b: string) {
    if (a === "0000-01-01") return "All time";
    const x = asDate(a), y = asDate(b);
    const f = (d: Date) => d.toLocaleDateString("en-US", { month: "short", day: "numeric" });
    if (a === b) return f(x) + ", " + x.getFullYear();
    if (x.getFullYear() !== y.getFullYear())
      return f(x) + ", " + x.getFullYear() + " – " + f(y) + ", " + y.getFullYear();
    return f(x) + " – " + (x.getMonth() === y.getMonth() ? y.getDate() : f(y)) + ", " + y.getFullYear();
  }
</script>

<svelte:window onkeydown={(e) => { if (e.key === "Escape") close(true); }}
  onpointerdown={(e) => { if (!container?.contains(e.target as Node)) close(); }} />
<div class="calendar-wrap" bind:this={container}>
  <button class="control calendar-btn" id="date-trigger" type="button"
    aria-expanded={open} bind:this={trigger} onclick={() => open ? close() : show()}>
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor"
      stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
      <rect x="3" y="5" width="18" height="16" rx="3"/><path d="M7 3v4m10-4v4M3 10h18"/>
    </svg>
    <span id="date-label">{label(start, end)}</span>
    <span style="transform:rotate(90deg)"><svg width="12" height="12" viewBox="0 0 12 12"
      fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
      <path d="m4 2 4 4-4 4"/>
    </svg></span>
  </button>
  <div class="date-pop" id="date-pop" hidden={!open}>
    <div class="date-inner">
      <div class="presets">
        <small style="padding:5px 10px">Date range</small>
        {#each Object.keys(presets) as preset (preset)}
          <button type="button" class="preset" class:chosen={draftMode === preset} data-preset={preset}
            onclick={() => selectPreset(preset as Preset)}>{preset}</button>
        {/each}
      </div>
      <div class="cal-main">
        <div class="month-head">
          <button class="month-nav" id="prev-month" type="button" aria-label="Previous month"
            onclick={() => navigate(-1)}>‹</button>
          <span id="month-title">{month.toLocaleDateString("en-US", { month: "long", year: "numeric" })}</span>
          <button class="month-nav" id="next-month" type="button" aria-label="Next month"
            onclick={() => navigate(1)}>›</button>
        </div>
        <div class="day-grid" id="day-grid">
          {#each weekdays as day (day)}<span class="dow">{day}</span>{/each}
          {#each { length: offset } as _}<span></span>{/each}
          {#each { length: dayCount } as _, i (i)}
            {@const key = keyFor(i + 1)}
            <button type="button" class="day" class:in={draftStart !== "0000-01-01" &&
              key >= draftStart && key <= (draftEnd || draftStart)}
              class:start={key === draftStart} class:end={key === draftEnd}
              data-day={key} aria-label={key} disabled={key > today}
              onclick={() => selectDay(key)}>{i + 1}</button>
          {/each}
        </div>
      </div>
    </div>
    <div class="date-footer">
      <span class="range-text" id="draft-label">{draftStart ? label(draftStart, draftEnd ?? draftStart) : ""}</span>
      <div class="date-actions">
        <button class="control" id="date-cancel" type="button" onclick={() => close(true)}>Cancel</button>
        <button class="control btn-primary" id="date-apply" type="button" onclick={() => {
          selected = draftMode;
          apply(draftStart, draftEnd ?? draftStart);
          close(true);
        }}>Apply</button>
      </div>
    </div>
  </div>
</div>
