<script lang="ts">
  import { onMount, tick } from "svelte";
  import { SvelteMap } from "svelte/reactivity";
  import { sessionGroups, usageScope } from "../controls/usage-data.js";
  import LoadingSkeleton from "../components/LoadingSkeleton.svelte";
  import LiveNotice from "../components/LiveNotice.svelte";
  import ProjectCalendar from "./ProjectCalendar.svelte";
  import ProjectSessionTitle from "./ProjectSessionTitle.svelte";
  import ProjectUsageBreakdown from "./ProjectUsageBreakdown.svelte";
  import { formatCredits as credits, formatTokens as tokens, sessionDate, totals, usageRows,
    type Project, type Session, type UsageRow } from "./project-format";

  type RefreshIssue = { lastSuccess: Date; retry: () => Promise<void> };
  type Bridge = {
    live: boolean;
    boundary: (preview: string, age: number) => string;
    loadProjects: () => Promise<Project[]>;
    watch: (apply: (next: Project[]) => void, callbacks: {
      onRefresh: () => void;
      onError: (lastSuccess: Date, retry: () => Promise<void>) => void;
    }) => (() => void) | undefined;
  };
  const burnout = (window as Window & { burnout: Bridge }).burnout;
  const invoke = (window as Window & {
    __TAURI_INTERNALS__?: { invoke: (command: string, args: object) => Promise<unknown> };
  }).__TAURI_INTERNALS__?.invoke;
  const params = new URLSearchParams(location.search);
  const design = document.documentElement.dataset.designState;
  let project = $state.raw<Project>();
  let start = $state(burnout.boundary("2026-11-24", 6));
  let end = $state(burnout.boundary("2026-11-30", 0));
  let selected = $state<string | null>(null);
  let unavailable = $state(false);
  let loading = $state(true);
  let error = $state(false);
  let refreshFailure = $state.raw<RefreshIssue | null>(null);
  let query = $state("");
  const expanded = new SvelteMap<string, boolean>();
  let calendar = $state<{ show: () => void }>();

  const visible = $derived(project?.sessions.filter(s => sessionDate(s) >= start && sessionDate(s) <= end) ?? []);
  const families = $derived(sessionGroups(project?.sessions ?? [], visible) as { root: Session; children: Session[] }[]);
  const pick = $derived(visible.find(s => s.id === selected) ?? null);
  const positions = $derived(new Map(visible.map((session, index) => [session.id, index])));
  const idx = $derived(pick ? positions.get(pick.id) ?? -1 : -1);
  const selectedFamily = $derived(families.find(({ root, children }) => root === pick || children.includes(pick as Session)));
  const mainThread = $derived(selectedFamily?.root);
  const modelLabel = $derived(selectedFamily?.children.length ? "Recorded main-thread models" : "Recorded thread models");
  const recordedModels = $derived.by(() => {
    const result = new Map<string, number>();
    if (mainThread && !mainThread.parentId)
      for (const row of mainThread.rows) result.set(row[1], (result.get(row[1]) ?? 0) + row[3]);
    return result;
  });
  const scoped = $derived(usageScope(pick, project?.sessions ?? [], visible) as Session[]);
  const linked = $derived(pick ? scoped.length - 1 : 0);
  const rows = $derived(usageRows(scoped));
  const projectRows = $derived(usageRows(visible));
  const [scopeTokens, scopeCredits] = $derived(totals(rows));
  const [projectTokens, projectCredits] = $derived(totals(projectRows));
  const byModel = params.get("group") === "model" || design === "sessionByModel";
  const annotation = $derived(pick?.interrupted
    ? "Codex recorded that the latest turn was interrupted. Saved usage is still available."
    : pick?.state === "Partial telemetry"
      ? "This session has incomplete telemetry. Its final outcome is unknown."
      : visible.some(s => s.state === "Partial telemetry")
        ? "Some usage records are incomplete. Credits may be unavailable."
        : projectRows.some(r => !Number.isFinite(r[4]))
          ? "Estimated credits are unavailable for some models or records."
          : null);
  const search = $derived(query.toLowerCase());
  const filtered = $derived.by(() => families.map(({ root, children }) => {
    const familyRows = usageRows([root, ...children]);
    const matchRoot = matches(root, familyRows, search);
    const childMatches = children.map(child => matches(child, child.rows, search));
    return { root, children, familyRows, matchRoot, childMatches,
      visible: matchRoot || childMatches.some(Boolean) };
  }));

  function compactDate(session: Session) {
    const date = sessionDate(session);
    return new Date(date + "T12:00:00Z").toLocaleDateString("en-GB", {
      month: "short", day: "numeric", ...(date.slice(0, 4) !== "2026" ? { year: "2-digit" } : {}), timeZone: "UTC",
    });
  }
  function fullDate(session: Session) {
    return new Date(sessionDate(session) + "T12:00:00Z").toLocaleDateString("en-GB", {
      day: "numeric", month: "short", year: "numeric", timeZone: "UTC",
    });
  }
  function matches(s: Session, items: UsageRow[], term: string) {
    return [s.n, credits(totals(items)[1]), compactDate(s) + ", " + s.t, s.state]
      .some(value => value.toLowerCase().includes(term));
  }
  function applyDate(from: string, to: string) {
    start = from;
    end = to;
    selected = null;
  }

  onMount(() => {
    if (!burnout.live) return;
    let active = true;
    let stop: (() => void) | undefined;
    void (async () => {
      const projects = await burnout.loadProjects();
      if (!active) return;
      project = projects.find(p => p.path === params.get("project"));
      if (!project) {
        error = true;
        return;
      }
      const first = project;
      selected = params.get("session");
      if (!selected && ["sessionByRole", "sessionByModel"].includes(design ?? ""))
        selected = first.sessions.find(s => sessionDate(s) >= start && sessionDate(s) <= end)?.id ?? null;
      document.title = first.name + " · Burnout";

      void invoke?.("project_folder_available", { path: first.path })
        .then((value: unknown) => { if (active) unavailable = value === false; })
        .catch(() => {});

      stop = burnout.watch(next => {
        if (!active) return;
        const fresh = next.find(p => p.id === first.id);
        if (!fresh) {
          location.replace("?screen=02");
          return;
        }
        project = fresh;
        if (!fresh.sessions.some(s => s.id === selected)) selected = null;
      }, {
        onRefresh: () => { if (active) refreshFailure = null; },
        onError: (lastSuccess, retry) => { if (active) refreshFailure = { lastSuccess, retry }; },
      });
    })().catch(() => {
      if (active) error = true;
    }).finally(async () => {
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

{#snippet stateLabel(state: string)}
  <span class="session-state" class:running={state === "Running"} class:complete={state === "Complete"}>
    <span class="state-icon" aria-hidden="true">
      {#if state === "Running"}
        <span class="state-dot"></span>
      {:else if state === "Complete"}
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6"
          stroke-linecap="round" stroke-linejoin="round"><path d="m3.5 8 3 3 6-6"/></svg>
      {:else}
        <svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4">
          <circle cx="8" cy="8" r="4"/>
        </svg>
      {/if}
    </span>{state}
  </span>
{/snippet}

{#snippet sessionButton(session: Session, items: UsageRow[], hidden = false)}
  <button type="button" hidden={hidden} class="session-item" class:selected={pick === session}
    data-session={positions.get(session.id)} aria-pressed={pick === session} onclick={() => selected = session.id}>
    <div class="row"><span class="session-title" title={session.n}>{session.n}</span>
      <span class="mono">{credits(totals(items)[1])}</span></div>
    <div class="row" style="margin-top:6px">
      <time class="meta" style="margin:0" datetime={sessionDate(session) + "T" + session.t}>{compactDate(session)}, {session.t}</time>
      {@render stateLabel(session.state)}
    </div>
  </button>
{/snippet}

{#snippet chevron(direction: "previous" | "next")}
  <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
    <path d={direction === "previous" ? "m15 6-6 6 6 6" : "m9 6 6 6-6 6"}/>
  </svg>
{/snippet}

<main style="flex:1;min-width:0" aria-busy={loading ? "true" : undefined}>
  {#if loading}
    <LoadingSkeleton view="03" state={design ?? "project"}/>
  {:else}
  <div class="crumb">
    <a class="back-arrow" href="?screen=02" aria-label="Back to projects" title="Back to projects">
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor"
        stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="m12 5-7 7 7 7M5 12h15"/>
      </svg>
    </a><a href="?screen=02">Projects</a><span>›</span><span>{project?.name ?? ""}</span>
  </div>
  <header class="page-head">
    <div><h1>{project?.name ?? (error ? "Project" : "")}</h1></div>
    <div class="filters"><ProjectCalendar bind:this={calendar} {start} {end}
      boundary={burnout.boundary} apply={applyDate}/></div>
  </header>

  {#if unavailable}
    <section class="panel live-state live-notice">
      <h2>Project folder unavailable</h2>
      <p class="meta">The original folder is missing. Saved usage remains available.</p>
      <div class="live-actions"><a class="control" href="?screen=02">Back to Projects</a></div>
    </section>
  {/if}

  {#if refreshFailure}
    <LiveNotice refresh title="Couldn't refresh usage"
      message={"Showing the last successful snapshot from " + refreshFailure.lastSuccess.toLocaleTimeString([], {
        hour: "2-digit", minute: "2-digit",
      }) + "."}
      retry={refreshFailure.retry}/>
  {/if}
  <div id="content">
    {#if error}
      <LiveNotice title="Couldn't load project"
        message="Your Codex files have not changed. Try again or check the data source in Settings."
        fallback={{ href: "?screen=02", label: "Back to Projects" }}
        retry={() => location.reload()}/>
    {:else if project && !visible.length}
      <section class="panel live-state">
        <h2>No sessions in this date range</h2>
        <p class="meta">No usage was recorded for these dates.</p>
        <div class="live-actions">
          <button type="button" class="control" onclick={() => calendar?.show()}>Change date range</button>
          <a class="control" href="?screen=02">Back to Projects</a>
        </div>
      </section>
    {:else if project}
      {#if annotation}<p class="meta live-status">{annotation}</p>{/if}
      <div class="project-metrics">
        <div class="metrics">
          {#each [
            ["Project tokens", tokens(projectTokens), "Selected period"],
            ["Estimated credits", credits(projectCredits), "OpenAI standard rates · 2026-12-18"],
            ["Sessions", String(visible.length), "Activity status unavailable"],
            ["Models", String(new Set(projectRows.map(r => r[1])).size), "Unique models"],
          ] as [label, value, note] (label)}
            <div><span class="secondary">{label}</span><div class="metric">{value}</div><span class="meta">{note}</span></div>
          {/each}
        </div>
      </div>
      <div class="inspector">
        <section class="inspector-list" aria-label="Sessions">
          <div class="inspector-top"><h2>Sessions</h2></div>
          <div class="session-search">
            <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor"
              stroke-width="1.5" aria-hidden="true"><circle cx="10.5" cy="10.5" r="6.5"/><path d="m16 16 4 4"/></svg>
            <input id="session-query" type="search" placeholder="Search sessions" aria-label="Search sessions" bind:value={query}/>
          </div>
          <button type="button" class="session-item" class:selected={!pick} data-session="-1"
            aria-pressed={!pick} onclick={() => selected = null}>
            <div class="row"><span class="session-title">All sessions</span><span class="mono">{credits(projectCredits)}</span></div>
            <span class="meta">Project total · estimated credits</span>
          </button>
          <div class="list-divider"></div>
          <div class="session-list-body">
            {#each filtered as { root, children, familyRows, matchRoot, childMatches, visible: shown } (root.id)}
              <div class="session-family" hidden={!shown}>
                {@render sessionButton(root, familyRows)}
                {#if children.length}
                  <details class="subagent-list" data-family-root={root.id}
                    open={(search && childMatches.some(Boolean)) || children.includes(pick as Session) || Boolean(expanded.get(root.id))}>
                    <summary onclick={(event) => { if (!search) {
                      const details = event.currentTarget.parentElement as HTMLDetailsElement;
                      expanded.set(root.id, !details.open);
                    } }}>
                      {children.length} linked {children.length === 1 ? "subagent" : "subagents"}
                    </summary>
                    <div>{#each children as child, i (child.id)}
                      {@render sessionButton(child, child.rows, !matchRoot && !childMatches[i])}
                    {/each}</div>
                  </details>
                {/if}
              </div>
            {/each}
            <div class="empty-state" id="session-empty" hidden={filtered.some(s => s.visible)}>No matching sessions</div>
          </div>
        </section>

        <section class="inspector-detail" aria-label="Usage details">
          <div class="detail-head">
            <ProjectSessionTitle title={pick?.n ?? "All sessions"}/>
            <div class="detail-nav">
              <div class="stepper">
                <button type="button" class="icon-control" id="session-prev" title={idx === 0 ? "All sessions" : "Previous session"}
                  aria-label={idx === 0 ? "All sessions" : "Previous session"} disabled={!pick}
                  onclick={() => selected = visible[idx - 1]?.id ?? null}>
                  {@render chevron("previous")}
                </button>
                <span class="session-position" aria-label={pick ? "Thread " + (idx + 1) + " of " + visible.length : "All sessions"}>
                  {#if pick}<span class="current">{idx + 1}</span><span>of</span><span>{visible.length}</span>
                  {:else}<span>All</span>{/if}
                </span>
                <button type="button" class="icon-control" id="session-next" title={idx === -1 ? "First session" : "Next session"}
                  aria-label={idx === -1 ? "First session" : "Next session"} disabled={idx >= visible.length - 1}
                  onclick={() => selected = visible[idx + 1]?.id ?? null}>
                  {@render chevron("next")}
                </button>
              </div>
            </div>
            <div class="scope-meta">
              {#if pick}
                <time datetime={sessionDate(pick) + "T" + pick.t}>{fullDate(pick)} at {pick.t}</time>
                {@render stateLabel(pick.state)}
              {:else}
                <span>{families.length} {families.length === 1 ? "session" : "sessions"} in this period</span>
                {#if visible.some(s => s.state === "Running")}<span class="scope-live">Live</span>{/if}
              {/if}
            </div>
            <div class="detail-cost"><strong class="mono">{credits(scopeCredits)}</strong><span class="meta">Est. credits</span></div>
          </div>
          {#if pick}
            <div class="detail-facts">
              <div><span>Recorded tokens</span><strong>{tokens(scopeTokens)}</strong></div>
              <div><span>Roles</span><strong>{new Set(rows.map(r => r[0])).size}</strong></div>
              <div><span>Models</span><strong>{new Set(rows.map(r => r[1])).size}</strong></div>
            </div>
            {#if mainThread?.parentId}
              <p class="meta">Parent thread not available in this project and period.</p>
            {:else}
              <section class="main-thread-models" aria-label={modelLabel}>
                <h3>{modelLabel}</h3>
                {#if mainThread}<p class="meta">{mainThread.n}{mainThread.role ? " · " + mainThread.role : ""}</p>{/if}
                {#if recordedModels.size}
                  <ul>{#each recordedModels as [model, count] (model)}
                    <li><span>{model || "Unknown model"}</span><span class="meta">{tokens(count)} tokens</span></li>
                  {/each}</ul>
                {:else}<p class="meta">No model usage recorded for this thread.</p>{/if}
              </section>
            {/if}
            {#if linked}
              <p class="meta">Includes {linked} linked {linked === 1 ? "thread" : "threads"} in the selected period · same project.</p>
            {/if}
            {#if scoped.some(s => s.state === "Partial telemetry")}
              <p class="meta">Incomplete usage. Totals include only recorded usage that can be attributed.</p>
            {/if}
          {/if}
          <ProjectUsageBreakdown {rows} initialGroup={byModel ? "Model" : "Role"}/>
        </section>
      </div>
    {/if}
  </div>
  {/if}
</main>
