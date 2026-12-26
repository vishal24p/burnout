<script lang="ts">
  let { view, state }: { view: string; state: string } = $props();

  const compact = {
    "21": ["Set up Burnout", "Monitor Codex on this device", "Checking the local data source…"],
    "25": ["Projects", "Monitoring permissions", "Loading monitoring permissions…"],
    "26": ["System tray", "Burnout", "Loading monitoring status…"],
  } as const;

  const groups = [
    ["Monitoring", 4],
    ["Privacy and storage", 3],
    ["Data sources", 1],
  ] as const;

  let compactView = $derived(compact[view as keyof typeof compact]);
  let story = $derived(state === "usageStory");
  let overview = $derived(view === "01" && !story);
  let project = $derived(view === "03");
  let scan = $derived(state === "initialScan");
  let title = $derived(compactView?.[0] ?? (story ? "Story" : overview ? "Overview" : project ? "Project" : "Settings"));
  let status = $derived(compactView?.[2] ?? (scan ? "Reading local sessions…" : story || overview ? "Loading usage…" : project ? "Loading sessions and usage…" : "Loading settings…"));
  let metrics = $derived(overview
    ? ["Estimated credits", "Recorded tokens", "Sessions", "Projects"]
    : ["Estimated credits", "Project tokens", "Sessions", "Models"]);
</script>

{#snippet shape(width: number, height: number)}
  <span class="sk" style:width={width + "px"} style:height={height + "px"} aria-hidden="true"></span>
{/snippet}

<section class="loading-skeleton live-loader">
      {#if project}<p class="meta">Projects / Project</p>{/if}
      <header>
        <h1>{title}</h1>
        {#if (overview && !scan) || project}
          <button class="control" disabled>Date range</button>
        {/if}
      </header>

      {#if scan}
        <div class="scan">
          <h2>Reading local sessions</h2>
          <p>Burnout is building its initial usage history. You can keep using Codex while it works.</p>
          <progress aria-label="Reading local sessions"></progress>
          <p class="meta">Usage totals appear after the first valid snapshot.</p>
        </div>
      {:else if overview || project}
        <div class="skeleton-metrics">
          {#each metrics as label (label)}
            <div>
              <span>{label}</span>
              {@render shape(112, 34)}
              {@render shape(86, 12)}
            </div>
          {/each}
        </div>

        {#if overview}
          <div class="panels">
            <section class="skeleton-panel">
              <h2>Usage over time</h2>
              <div class="chart" aria-hidden="true">
                {#each { length: 7 } as _}<span class="sk"></span>{/each}
              </div>
            </section>
            <section class="skeleton-panel">
              <h2>Usage limits</h2>
              <div class="limits">
                {#each ["5-hour window", "Weekly window"] as label (label)}
                  <div>
                    <span>{label}</span>
                    {@render shape(64, 156)}
                    {@render shape(70, 32)}
                    {@render shape(96, 12)}
                  </div>
                {/each}
              </div>
            </section>
          </div>
        {:else}
          <div class="split">
            <section>
              <h2>Sessions</h2>
              <div class="session">{@render shape(232, 36)}</div>
              {#each { length: 5 } as _}
                <div class="session">
                  {@render shape(156, 14)}
                  {@render shape(98, 12)}
                </div>
              {/each}
            </section>
            <section>
              <h2>All sessions</h2>
              <div class="session">{@render shape(104, 34)}</div>
              <h2>Usage breakdown</h2>
              {#each { length: 5 } as _}
                <div class="breakdown">
                  {@render shape(144, 14)}
                  {@render shape(40, 14)}
                  {@render shape(54, 14)}
                  {@render shape(56, 14)}
                </div>
              {/each}
            </section>
          </div>
        {/if}
      {:else if story}
        <section class="skeleton-panel">
          <h2>Usage in plain words</h2>
          {@render shape(420, 18)}
          {@render shape(360, 18)}
          {@render shape(280, 18)}
        </section>
      {:else if compactView}
        <section class="skeleton-panel compact">
          <h2>{compactView[1]}</h2>
          {@render shape(248, 14)}
          {@render shape(180, 12)}
          {@render shape(108, 36)}
        </section>
      {:else}
        <div class="skeleton-settings">
          {#each groups as [group, count] (group)}
            <section>
              <h2>{group}</h2>
              <div class="skeleton-panel">
                {#each { length: count } as _}
                  <div class="skeleton-setting">
                    <div>
                      {@render shape(132, 14)}
                      {@render shape(212, 12)}
                    </div>
                    {@render shape(group === "Monitoring" ? 40 : 108, group === "Monitoring" ? 22 : 36)}
                  </div>
                {/each}
              </div>
            </section>
          {/each}
        </div>
      {/if}

      <p class="visually-hidden" role="status">{status}</p>
</section>

<style>
  .loading-skeleton {
    display: grid;
    gap: 24px;
    min-width: 0;
    align-content: start;
    overflow: auto;
    color: var(--ink);
  }
  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    min-height: 40px;
  }
  h1 { font: 500 var(--text-title, 28px)/40px var(--sans); letter-spacing: -.6px; }
  h2 { font: 500 var(--text-section, 18px)/24px var(--sans); }
  p, h1, h2 { margin: 0; }
  button:disabled { opacity: .5; cursor: default; }
  .sk { display: block; border-radius: 4px; max-width: 100%; background: var(--raised); }
  .skeleton-metrics, .panels, .split, .skeleton-settings, .limits { display: grid; gap: 20px; }
  .skeleton-metrics { grid-template-columns: repeat(4, minmax(0, 1fr)); padding: 8px 0 12px; }
  .skeleton-metrics > div, .limits > div, .skeleton-setting > div { display: grid; gap: 10px; min-width: 0; }
  .skeleton-metrics span, .limits span { font-size: 14px; color: var(--secondary); }
  .panels { grid-template-columns: minmax(0, 1.8fr) minmax(0, 1fr); }
  .skeleton-panel, .split {
    min-width: 0;
    border: 1px solid var(--line);
    border-radius: var(--radius-panel, 16px);
    background: var(--surface);
  }
  .skeleton-panel { padding: 24px; }
  .chart { height: 280px; display: flex; align-items: end; gap: clamp(8px, 2vw, 24px); padding: 36px 12px 20px; }
  .chart > .sk { height: 184px; flex: 1; border-radius: 4px 4px 0 0; }
  .limits { grid-template-columns: repeat(2, minmax(0, 1fr)); padding: 48px 0 20px; }
  .limits > div { justify-items: center; text-align: center; }
  .split { grid-template-columns: minmax(136px, 268px) minmax(0, 1fr); gap: 0; min-height: 380px; }
  .split > section { min-width: 0; padding: 16px; }
  .split > section:first-child { border-right: 1px solid var(--line); }
  .session, .breakdown { display: grid; gap: 8px; padding: 12px 0; }
  .breakdown { grid-template-columns: minmax(0, 1fr) repeat(3, minmax(24px, 56px)); }
  .skeleton-settings { grid-template-columns: minmax(0, 1fr); }
  .skeleton-settings h2 { margin-bottom: 8px; font-size: 16px; }
  .skeleton-settings .skeleton-panel { padding: 8px 20px; }
  .skeleton-setting { display: flex; justify-content: space-between; align-items: center; gap: 24px; min-height: 56px; }
  .skeleton-setting > .sk { flex: none; max-width: 42%; }
  .compact { display: grid; gap: 16px; max-width: 520px; }
  .scan { display: grid; justify-items: center; text-align: center; align-content: center; gap: 16px; min-height: 300px; }
  progress { width: min(360px, 100%); accent-color: var(--accent); }
  .visually-hidden {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  @media (max-width: 800px) {
    .skeleton-metrics { grid-template-columns: repeat(2, minmax(0, 1fr)); }
    .panels { grid-template-columns: minmax(0, 1fr); }
  }
</style>
