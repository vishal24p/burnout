<script lang="ts">
  import { daysAgo } from "../controls/dom.js";

  let { start, end, onapply }: {
    start: string;
    end: string;
    onapply: (start: string, end: string) => void;
  } = $props();

  const presets = [
    ["Today", 0], ["Last 7 days", 6], ["Last 30 days", 29],
    ["Last 90 days", 89], ["Last 12 months", 364], ["All time", -1],
    ["Custom", -1],
  ] as const;
  const firstOfMonth = (date: string) => new Date(date.slice(0, 7) + "-01T12:00:00");
  const move = (date: Date, offset: number) => new Date(date.getFullYear(), date.getMonth() + offset, 1, 12);

  let open = $state(false);
  let committedMode = $state<string>("Last 7 days");
  let didApply = $state(false);
  let mode = $state<string>("Last 7 days");
  let draftStart = $state("");
  let draftEnd = $state<string | null>(null);
  let month = $state(firstOfMonth(daysAgo(0)));
  let today = $state(daysAgo(0));
  let wrap: HTMLDivElement;
  let trigger: HTMLButtonElement;

  let year = $derived(month.getFullYear());
  let monthIndex = $derived(month.getMonth());
  let offset = $derived((month.getDay() + 6) % 7);
  let days = $derived(new Date(year, monthIndex + 1, 0).getDate());
  let monthLabel = $derived(month.toLocaleDateString("en-US", { month: "long", year: "numeric" }));

  function rangeLabel(a: string, b: string) {
    if (a === "0000-01-01") return "All time";
    const x = new Date(a + "T12:00:00");
    const y = new Date(b + "T12:00:00");
    const short = (value: Date) => value.toLocaleDateString("en-US", { month: "short", day: "numeric" });
    if (a === b) return short(x) + ", " + x.getFullYear();
    if (x.getFullYear() !== y.getFullYear())
      return short(x) + ", " + x.getFullYear() + " – " + short(y) + ", " + y.getFullYear();
    return short(x) + " – " + (x.getMonth() === y.getMonth() ? y.getDate() : short(y)) + ", " + y.getFullYear();
  }

  function toggle() {
    if (open) {
      open = false;
      return;
    }
    today = daysAgo(0);
    draftStart = start;
    draftEnd = end;
    month = firstOfMonth(end);
    mode = committedMode;
    open = true;
  }

  function selectPreset(label: string, ago: number) {
    mode = label;
    draftEnd = label === "Custom" ? null : today;
    draftStart = label === "Custom" ? start : label === "All time" ? "0000-01-01" : daysAgo(ago);
    month = firstOfMonth(draftEnd ?? end);
  }

  function selectDay(date: string) {
    if (draftEnd || draftStart === "0000-01-01") {
      draftStart = date;
      draftEnd = null;
    } else if (date < draftStart) {
      draftEnd = draftStart;
      draftStart = date;
    } else {
      draftEnd = date;
    }
    mode = "Custom";
  }

  function close(restoreFocus = false) {
    open = false;
    if (restoreFocus) trigger?.focus();
  }

  function apply() {
    committedMode = mode;
    didApply = true;
    onapply(draftStart, draftEnd ?? draftStart);
    close(true);
  }
</script>

<svelte:document
  onkeydown={(event) => { if (open && event.key === "Escape") close(true); }}
  onpointerdown={(event) => { if (open && event.target instanceof Node && !wrap.contains(event.target)) close(); }}
/>

<div class="calendar-wrap" bind:this={wrap}>
  <button type="button" class="control calendar-btn" id="date-trigger" aria-expanded={open} aria-controls="date-pop" bind:this={trigger} onclick={toggle}>
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" aria-hidden="true">
      <rect x="3" y="5" width="18" height="16" rx="3" /><path d="M7 3v4m10-4v4M3 10h18" />
    </svg>
    <span id="date-label">{didApply ? rangeLabel(start, end) : start + " – " + end}</span>
    <span style="transform:rotate(90deg)" aria-hidden="true">
      <svg width="12" height="12" viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.4">
        <path d="m4 2 4 4-4 4" />
      </svg>
    </span>
  </button>
  <div class="date-pop" id="date-pop" hidden={!open}>
    {#if open}
      <div class="date-inner">
        <div class="presets">
          <small style="padding:5px 10px">Date range</small>
          {#each presets as [label, ago] (label)}
            <button type="button" class="preset" class:chosen={label === mode} data-preset={label} onclick={() => selectPreset(label, ago)}>{label}</button>
          {/each}
        </div>
        <div class="cal-main">
          <div class="month-head">
            <button type="button" class="month-nav" id="prev-month" aria-label="Previous month" onclick={() => { month = move(month, -1); }}>‹</button>
            <span id="month-title">{monthLabel}</span>
            <button type="button" class="month-nav" id="next-month" aria-label="Next month" disabled={month >= firstOfMonth(today)} onclick={() => { month = move(month, 1); }}>›</button>
          </div>
          <div class="day-grid" id="day-grid">
            {#each ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"] as weekday}
              <span class="dow">{weekday}</span>
            {/each}
            {#each { length: offset } as _}<span></span>{/each}
            {#each { length: days } as _, index}
              {@const day = index + 1}
              {@const date = year + "-" + String(monthIndex + 1).padStart(2, "0") + "-" + String(day).padStart(2, "0")}
              <button
                type="button"
                class="day"
                class:in={draftStart !== "0000-01-01" && date >= draftStart && date <= (draftEnd ?? draftStart)}
                class:start={date === draftStart}
                class:end={date === draftEnd}
                data-day={date}
                aria-label={date}
                disabled={date > today}
                onclick={() => selectDay(date)}
              >{day}</button>
            {/each}
          </div>
        </div>
      </div>
      <div class="date-footer">
        <span class="range-text" id="draft-label">{rangeLabel(draftStart, draftEnd ?? draftStart)}</span>
        <div class="date-actions">
          <button type="button" class="control" id="date-cancel" onclick={() => close(true)}>Cancel</button>
          <button type="button" class="control btn-primary" id="date-apply" onclick={apply}>Apply</button>
        </div>
      </div>
    {/if}
  </div>
</div>
