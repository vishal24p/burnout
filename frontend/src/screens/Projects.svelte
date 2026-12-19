<script lang="ts">
  import { onMount, tick } from "svelte";
  import { basename, daysAgo } from "../controls/dom.js";
  import { type projectRows, sessionGroups } from "../controls/usage-data.js";
  import ProjectsSkeleton from "../components/ProjectsSkeleton.svelte";
  import ProjectsDateRange from "./ProjectsDateRange.svelte";

  type Projects = ReturnType<typeof projectRows>;
  type Burnout = {
    live: boolean;
    loadProjects: () => Promise<Projects>;
    pendingProjects: () => string[];
    reviewProject: (path: string) => void;
    watch: (apply: (next: Projects) => void, options: {
      onRefresh: () => void;
      onError: (lastSuccess: Date, retry: () => Promise<void>) => void;
    }) => (() => void) | undefined;
  };

  const bridge = (window as Window & { burnout?: Burnout }).burnout;
  const tokens = (value: number) => value >= 1000
    ? (value / 1000).toFixed(2).replace(/0$/, "") + "M"
    : value.toLocaleString() + "K";
  const sum = (values: number[]) => values.reduce((total, value) => total + value, 0);

  let projects = $state.raw<Projects>([]);
  let pending = $state.raw<string[]>([]);
  let loading = $state(true);
  let failed = $state(false);
  let refreshFailure = $state.raw<{ lastSuccess: Date; retry: () => Promise<void> } | null>(null);
  let search = $state("");
  let start = $state(daysAgo(6));
  let end = $state(daysAgo(0));
  let query = $derived(search.toLowerCase());
  let matching = $derived(projects.filter(project => (project.name + " " + project.path).toLowerCase().includes(query)));
  let summaries = $derived(matching.map(project => {
    const visible = project.sessions.filter(session => session.date >= start && session.date <= end);
    const usage = visible.flatMap(session => session.rows);
    const credits = sum(usage.map(row => row[4]));
    return {
      project,
      sessions: sessionGroups(project.sessions, visible).length,
      tokens: tokens(sum(usage.map(row => row[3]))),
      credits: Number.isFinite(credits) ? credits.toFixed(2) : "—",
    };
  }));
  let approvals = $derived(pending.filter(path => path.toLowerCase().includes(query)));
  let undated = $derived(matching.flatMap(project => project.sessions
    .filter(session => session.date === "Unknown date")
    .map(session => ({ project, session }))));
  let empty = $derived(!summaries.length && !approvals.length && !undated.length);

  function applyRange(nextStart: string, nextEnd: string) {
    start = nextStart;
    end = nextEnd;
  }

  onMount(() => {
    if (!bridge?.live) return;
    let active = true;
    let stop: (() => void) | undefined;
    function update(next: Projects) {
      if (!active) return;
      projects = next;
      pending = bridge!.pendingProjects();
    }
    void bridge.loadProjects().then(
      next => {
        if (!active) return;
        update(next);
        stop = bridge.watch(update, {
          onRefresh: () => { if (active) refreshFailure = null; },
          onError: (lastSuccess, retry) => { if (active) refreshFailure = { lastSuccess, retry }; },
        });
      },
      () => { if (active) failed = true; },
    ).finally(async () => {
      if (!active) return;
      loading = false;
      await tick();
      if (active) document.documentElement.classList.remove("burnout-loading");
    });
    return () => {
      active = false;
      stop?.();
    };
  });
</script>

<main style="flex:1;min-width:0" aria-busy={loading ? "true" : undefined}>
  {#if loading}
    <ProjectsSkeleton />
  {:else}
    <header class="page-head">
      <div><h1>Projects</h1></div>
      {#if !failed}
        <div class="filters">
          <input type="search" id="search-projects" placeholder="Search projects" aria-label="Search projects" bind:value={search} />
          <ProjectsDateRange {start} {end} onapply={applyRange} />
        </div>
      {/if}
    </header>
    {#if refreshFailure}
      <section class="panel live-state refresh-failure live-notice" role="status">
        <h2>Couldn't refresh usage</h2>
        <p class="meta">Showing the last successful snapshot from {refreshFailure.lastSuccess.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" })}.</p>
        <div class="live-actions"><button type="button" class="control" onclick={refreshFailure.retry}>Retry</button></div>
      </section>
    {/if}
    <div id="content">
      {#if failed}
        <section class="panel live-state" role="alert">
          <h2>Couldn't load projects</h2>
          <p class="meta">Your Codex files have not changed. Try again or check the data source in Settings.</p>
          <div class="live-actions">
            <button type="button" class="control" onclick={() => location.reload()}>Retry</button>
            <a class="control" href="?screen=06">Open Settings</a>
          </div>
        </section>
      {:else}
        {#if !empty || query}
          <div class="project-row head">
            <span>Project</span><span>Sessions</span><span>Tokens</span><span>Est. credits</span>
          </div>
        {/if}
        <!-- svelte-ignore a11y_no_noninteractive_tabindex (keyboard users need to focus the scroll region) -->
        <div class="project-list" role="region" aria-label="Projects list" tabindex="0">
          {#each summaries as summary (summary.project.path)}
            <a class="project-row" href={"?screen=03&project=" + encodeURIComponent(summary.project.path)} title={summary.project.path}>
              <div style="display:flex;align-items:center;gap:12px;min-width:0">
                <div class="folder">
                  <svg width="19" height="19" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.5" aria-hidden="true">
                    <path d="M3 6h7l2 2h9v12H3z" />
                  </svg>
                </div>
                <div style="min-width:0">
                  <span class="primary">{summary.project.name}</span><span class="meta">{summary.project.path}</span>
                </div>
              </div>
              <span class="mono" data-val="sessions">{summary.sessions}</span>
              <span class="mono" data-val="tokens">{summary.tokens}</span>
              <span class="mono" data-val="credits">{summary.credits}</span>
            </a>
          {/each}
          {#each approvals as path (path)}
            <div class="panel row">
              <div class="primary">{basename(path)}</div>
              <button type="button" class="control" onclick={() => bridge?.reviewProject(path)}>Review monitoring</button>
            </div>
          {/each}
          {#if undated.length}
            <section class="panel">
              <h2 class="subheading">Sessions with unknown date</h2>
              <p class="meta">Excluded from date-range totals.</p>
              {#each undated as { project, session } (project.path + "\u001f" + session.id)}
                <details class="role-usage">
                  <summary>{project.name} · {session.n} · {tokens(sum(session.rows.map(row => row[3])))} · Unknown date · {session.state}</summary>
                  {#each session.rows as [role, model, effort, count]}
                    <p class="model-row">{role} · {model} · {effort} · {tokens(count)}</p>
                  {/each}
                </details>
              {/each}
            </section>
          {/if}
          {#if empty}
            {#if query}
              <p id="project-empty" class="project-empty">No matching projects</p>
            {:else}
              <section class="state-placeholder" id="no-monitored-projects" role="status">
                <svg class="state-icon" viewBox="0 0 40 40" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                  <path d="M6 12h11l4 4h13v16H6z" /><path d="M6 12V8h11l4 4h13v4" />
                </svg>
                <h2>No monitored projects yet</h2>
                <p>Open a project in Codex, then allow monitoring when Burnout asks.</p>
                <div class="state-actions"><a class="state-btn primary" href="?screen=06">Open Settings</a></div>
              </section>
            {/if}
          {/if}
        </div>
      {/if}
    </div>
  {/if}
</main>
