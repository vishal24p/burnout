<script lang="ts">
  import { rangeLabel } from "./Overview-model";

  let { start, end, today, selectedLabel, onapply }: {
    start: string; end: string; today: string; selectedLabel: string;
    onapply: (start: string, end: string) => void;
  } = $props();
  const titles = ["Today", "Last 7 days", "Last 30 days", "Last 90 days", "Last 12 months", "All time", "Custom"];
  const daysAgo = [0, 6, 29, 89, 364];
  const dayNames = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
  const monthOf = (date: string) => new Date(Number(date.slice(0, 4)), Number(date.slice(5, 7)) - 1, 1);
  let wrap: HTMLDivElement;
  let open = $state(false);
  let committedMode = $state("Last 7 days");
  let mode = $state("Last 7 days");
  let draftStart = $state("");
  let draftEnd = $state<string | null>(null);
  let month = $state(monthOf("2026-11-30"));
  const monthCaption = $derived(month.toLocaleDateString("en-US", { month: "long", year: "numeric" }));
  const offset = $derived((month.getDay() + 6) % 7);
  const days = $derived(Array.from({ length: new Date(month.getFullYear(), month.getMonth() + 1, 0).getDate() }, (_, i) => ({
    n: i + 1,
    key: [month.getFullYear(), String(month.getMonth() + 1).padStart(2, "0"), String(i + 1).padStart(2, "0")].join("-"),
  })));

  function toggle() {
    if (open) { open = false; return; }
    draftStart = start;
    draftEnd = end;
    mode = committedMode;
    month = monthOf(end);
    open = true;
  }

  function selectPreset(index: number) {
    mode = titles[index];
    month = monthOf(today);
    draftEnd = today;
    if (index < daysAgo.length) {
      const date = new Date(today + "T12:00:00Z");
      date.setUTCDate(date.getUTCDate() - daysAgo[index]);
      draftStart = date.toISOString().slice(0, 10);
    } else if (mode === "All time") {
      draftStart = "0000-01-01";
    } else {
      draftStart = start;
      draftEnd = null;
      month = monthOf(end);
    }
  }

  function selectDay(key: string) {
    if (draftEnd) {
      draftStart = key;
      draftEnd = null;
    } else if (key < draftStart) {
      draftEnd = draftStart;
      draftStart = key;
    } else {
      draftEnd = key;
    }
    mode = "Custom";
  }

  function moveMonth(delta: number) {
    const next = new Date(month.getFullYear(), month.getMonth() + delta, 1);
    if (next <= monthOf(today)) month = next;
  }

  function apply() {
    committedMode = mode;
    open = false;
    onapply(draftStart, draftEnd || draftStart);
  }
</script>

<svelte:window onkeydown={(event) => { if (event.key === "Escape") open = false; }}
  onpointerdown={(event) => { if (open && event.target instanceof Node && !wrap?.contains(event.target)) open = false; }} />

<div class="calendar-wrap" bind:this={wrap}>
  <button type="button" class="control calendar-btn" id="date-trigger" aria-expanded={open} onclick={toggle}>
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
      <rect x="3" y="5" width="18" height="16" rx="3" /><path d="M7 3v4m10-4v4M3 10h18" />
    </svg>
    <span id="date-label">{selectedLabel}</span>
    <span style="transform:rotate(90deg)"><svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.4" aria-hidden="true">
      <path d="m4 2 4 4-4 4" />
    </svg></span>
  </button>
  <div class="date-pop" id="date-pop" hidden={!open}>
    <div class="date-inner">
      <div class="presets">
        <small style="padding:5px 10px">Date range</small>
        {#each titles as title, index}
          <button type="button" class="preset" class:chosen={mode === title} data-preset={title}
            onclick={() => selectPreset(index)}>{title}</button>
        {/each}
      </div>
      <div class="cal-main">
        <div class="month-head">
          <button type="button" class="month-nav" id="prev-month" aria-label="Previous month" onclick={() => moveMonth(-1)}>‹</button>
          <span id="month-title">{monthCaption}</span>
          <button type="button" class="month-nav" id="next-month" aria-label="Next month" onclick={() => moveMonth(1)}>›</button>
        </div>
        <div class="day-grid" id="day-grid">
          {#each dayNames as name}<span class="dow">{name}</span>{/each}
          {#each { length: offset } as _}<span></span>{/each}
          {#each days as { n, key } (key)}
            <button type="button" class={["day", draftStart !== "0000-01-01" && key >= draftStart && key <= (draftEnd || draftStart) && "in", key === draftStart && "start", key === draftEnd && "end"]}
              data-day={key} aria-label={key} disabled={key > today} onclick={() => selectDay(key)}>{n}</button>
          {/each}
        </div>
      </div>
    </div>
    <div class="date-footer">
      <span class="range-text" id="draft-label">{draftStart ? rangeLabel(draftStart, draftEnd || draftStart) : ""}</span>
      <div class="date-actions">
        <button type="button" class="control" id="date-cancel" onclick={() => open = false}>Cancel</button>
        <button type="button" class="control btn-primary" id="date-apply" onclick={apply}>Apply</button>
      </div>
    </div>
  </div>
</div>
