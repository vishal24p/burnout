<script lang="ts">
  import { onMount, tick } from "svelte";
  import UsageLimits from "../components/UsageLimits.svelte";
  import OverviewCalendar from "./OverviewCalendar.svelte";
  import OverviewTrend from "./OverviewTrend.svelte";
  import { overviewData, rangeLabel } from "./Overview-model";

  type Projects = Parameters<typeof overviewData>[0];
  const burnout = window.burnout;
  const demo = { projects: [], view: "Overview", projectIndex: -1, calendarOpen: false };
  const today = burnout.boundary("2026-11-30", 0);
  let start = $state(burnout.boundary("2026-11-24", 6));
  let end = $state(today);
  let formatted = $state(false);
  const selectedLabel = $derived(burnout.live && !formatted ? start + " – " + end : rangeLabel(start, end));
  let projects = $state.raw<Projects>([]);
  let ready = $state(false);
  const usage = $derived(overviewData(projects, start, end, burnout.live));

  const apply = (from: string, to: string) => {
    start = from;
    end = to;
    formatted = true;
  };

  onMount(() => {
    if (!burnout.live) return;
    let stopped = false;
    void (async () => {
      const snapshot = await burnout.setup(demo);
      if (stopped) return;
      projects = snapshot.projects;
      ready = true;
      await tick();
      if (stopped) return;
      const params = new URLSearchParams(location.search);
      if (["approval", "approvalFailed"].includes(document.documentElement.dataset.designState ?? "") ||
        params.has("review")) burnout.reviewFirstPending();
      burnout.ready();
      burnout.watch((next: Projects) => { if (!stopped) projects = next; });
    })();
    return () => { stopped = true; };
  });

  const limits = () => window.__TAURI_INTERNALS__.invoke("account_limits");
</script>

<main style="flex:1;min-width:0">
  <header class="page-head">
    <div><h1>Overview</h1></div>
    <div class="filters">
      <OverviewCalendar {start} {end} {today} {selectedLabel} onapply={apply} />
    </div>
  </header>
  <div id="content">
    {#if ready}
      <div class="metrics">
        {#each usage.metrics as [name, value, detail]}
          <div><span class="secondary">{name}</span><div class="metric">{value}</div><span class="meta">{detail}</span></div>
        {/each}
      </div>
      <div class="columns">
        <OverviewTrend sessions={usage.sessions} {start} {end} live={burnout.live} />
        <div id="usage-limits" style="display:grid;min-width:0"><UsageLimits fetchLimits={limits} /></div>
      </div>
    {/if}
  </div>
</main>
