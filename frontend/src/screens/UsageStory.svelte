<script lang="ts">
  import { onMount, tick } from "svelte";
  import ProjectsDateRange from "./ProjectsDateRange.svelte";
  import { formatTokens } from "./project-format";
  import { usageStory, type StoryPart } from "./UsageStory-model";

  type Projects = Parameters<typeof usageStory>[0];
  const burnout = window.burnout;
  const demo = { projects: [] as Projects, view: "Story", projectIndex: -1, calendarOpen: false };

  let projects = $state.raw<Projects>([]);
  let ready = $state(false);
  let start = $state(burnout.boundary("2026-11-24", 6));
  let end = $state(burnout.boundary("2026-11-30", 0));
  let focusPath = $state<string | null>(null);

  const story = $derived(usageStory(projects, start, end, focusPath));

  function applyRange(nextStart: string, nextEnd: string) {
    start = nextStart;
    end = nextEnd;
    const visible = new Set(
      usageStory(projects, nextStart, nextEnd, null).projects.map((slice) => slice.path),
    );
    if (focusPath && !visible.has(focusPath)) focusPath = null;
  }

  function toggleProject(path: string) {
    focusPath = focusPath === path ? null : path;
  }

  onMount(() => {
    if (!burnout.live) return;
    let stopped = false;
    void (async () => {
      const snapshot = await burnout.setup(demo);
      if (stopped) return;
      projects = snapshot.projects;
      ready = true;
      await tick();
      if (!stopped) burnout.ready();
      burnout.watch((next: Projects) => { if (!stopped) projects = next; });
    })();
    return () => { stopped = true; };
  });
</script>

{#snippet renderPart(part: StoryPart, index: number)}
  {#if part.kind === "text"}
    {part.value}
  {:else if part.kind === "metric"}
    <span class="story-metric">{part.value}</span>
  {:else}
    <button
      type="button"
      class="story-chip"
      class:on={focusPath === part.path}
      aria-pressed={focusPath === part.path}
      onclick={() => toggleProject(part.path)}
      title={part.path}
    >{part.name}</button>
  {/if}
{/snippet}

<main class="usage-story" style="flex:1;min-width:0">
  <header class="page-head">
    <div>
      <p class="story-eyebrow">Usage in plain words</p>
      <h1>Story</h1>
    </div>
    <div class="filters">
      <ProjectsDateRange {start} {end} onapply={applyRange} />
      {#if focusPath}
        <button type="button" class="control" onclick={() => (focusPath = null)}>Show all projects</button>
      {/if}
    </div>
  </header>

  <div id="content">
    {#if ready}
      <div class="story-grid">
        <article class="story-card panel">
          <div class="story-beam" aria-hidden="true"></div>
          <p class="sr-only" role="status">{story.period}{focusPath ? " — project focused" : ""}</p>
          {#each story.blocks as block, blockIndex (block.id)}
            <div class="story-block" style:--i={blockIndex}>
              {#each block.parts as part, partIndex (block.id + "-" + partIndex)}
                {@render renderPart(part, partIndex)}
              {/each}
            </div>
          {/each}
        </article>

        <aside class="story-aside panel">
          <h2>Projects in this period</h2>
          <p class="meta">Select a name here or in the story to narrow the summary.</p>
          <ul class="story-project-list">
            {#each story.projects as slice (slice.path)}
              <li>
                <button
                  type="button"
                  class="story-project-row"
                  class:on={focusPath === slice.path}
                  aria-pressed={focusPath === slice.path}
                  onclick={() => toggleProject(slice.path)}
                >
                  <span class="story-project-name">{slice.name}</span>
                  <span class="story-project-meta mono">
                    {slice.sessions} sess · {formatTokens(slice.tokens)} tok
                  </span>
                </button>
                <a class="story-open" href={"?screen=03&project=" + encodeURIComponent(slice.path)}>Open detail</a>
              </li>
            {:else}
              <li class="meta">No project activity in this range.</li>
            {/each}
          </ul>
        </aside>
      </div>
    {/if}
  </div>
</main>

<style>
  .story-eyebrow {
    font-size: 12px;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    color: var(--muted);
    margin-bottom: 4px;
  }

  .story-grid {
    display: grid;
    grid-template-columns: minmax(0, 1.4fr) minmax(260px, 0.75fr);
    gap: var(--gap, 20px);
    align-items: start;
  }

  .story-card {
    position: relative;
    overflow: hidden;
    padding: 28px 28px 32px;
    font-size: 20px;
    line-height: 1.65;
    letter-spacing: -0.02em;
    color: var(--secondary);
  }

  .story-beam {
    position: absolute;
    inset: -1px;
    border-radius: inherit;
    padding: 1px;
    background: linear-gradient(120deg, transparent 0%, rgba(255, 121, 88, 0.85) 45%, rgba(255, 255, 255, 0.35) 55%, transparent 100%);
    background-size: 220% 220%;
    animation: story-beam 9s linear infinite;
    -webkit-mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
    mask: linear-gradient(#000 0 0) content-box, linear-gradient(#000 0 0);
    -webkit-mask-composite: xor;
    mask-composite: exclude;
    pointer-events: none;
    opacity: 0.55;
  }

  .story-block {
    margin-top: 18px;
  }

  .story-block:first-of-type {
    margin-top: 0;
    font-size: 26px;
    line-height: 1.5;
    color: var(--ink);
    font-weight: 500;
    letter-spacing: -0.03em;
  }

  .story-block {
    animation: story-in 520ms cubic-bezier(0.23, 1, 0.32, 1) both;
    animation-delay: calc(var(--i, 0) * 70ms);
  }

  .story-metric {
    color: var(--accent);
    font-family: var(--mono);
    font-variant-numeric: tabular-nums;
    font-weight: 500;
  }

  .story-chip {
    display: inline;
    margin: 0 2px;
    padding: 2px 10px 3px;
    border-radius: 999px;
    border: 1px solid rgba(255, 121, 88, 0.35);
    background: rgba(255, 121, 88, 0.1);
    color: var(--ink);
    font: inherit;
    font-size: 0.92em;
    font-weight: 500;
    cursor: pointer;
    transition:
      background 150ms cubic-bezier(0.22, 1, 0.36, 1),
      border-color 150ms cubic-bezier(0.22, 1, 0.36, 1),
      box-shadow 150ms cubic-bezier(0.22, 1, 0.36, 1),
      transform 150ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .story-chip:hover {
    border-color: rgba(255, 121, 88, 0.7);
    box-shadow: 0 0 0 1px rgba(255, 121, 88, 0.25);
    transform: translateY(-1px);
  }

  .story-chip.on {
    background: rgba(255, 121, 88, 0.22);
    border-color: var(--accent);
    box-shadow: 0 0 24px rgba(255, 121, 88, 0.2);
  }

  .story-chip:focus-visible,
  .story-project-row:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .story-aside h2 {
    margin-bottom: 6px;
  }

  .story-aside .meta {
    margin-bottom: 16px;
  }

  .story-project-list {
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  .story-project-row {
    width: 100%;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 4px;
    padding: 12px 12px;
    border-radius: 10px;
    border: 1px solid var(--line);
    background: var(--raised);
    color: var(--ink);
    text-align: left;
    cursor: pointer;
    transition: border-color 150ms cubic-bezier(0.22, 1, 0.36, 1), background 150ms cubic-bezier(0.22, 1, 0.36, 1);
  }

  .story-project-row:hover {
    border-color: rgba(255, 121, 88, 0.35);
  }

  .story-project-row.on {
    border-color: var(--accent);
    background: rgba(255, 121, 88, 0.08);
  }

  .story-project-name {
    font-weight: 500;
    font-size: 14px;
  }

  .story-project-meta {
    font-size: 12px;
    color: var(--muted);
  }

  .story-open {
    display: inline-block;
    margin-top: 4px;
    font-size: 12px;
    color: var(--accent);
    text-decoration: none;
  }

  .story-open:hover {
    text-decoration: underline;
  }

  @keyframes story-in {
    from {
      opacity: 0;
      transform: translateY(10px);
    }
    to {
      opacity: 1;
      transform: translateY(0);
    }
  }

  @keyframes story-beam {
    0% {
      background-position: 0% 50%;
    }
    100% {
      background-position: 200% 50%;
    }
  }

  @media (max-width: 960px) {
    .story-grid {
      grid-template-columns: 1fr;
    }
  }

  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  @media (prefers-reduced-motion: reduce) {
    .story-beam {
      animation: none;
    }

    .story-block {
      animation: none;
    }

    .story-chip:hover {
      transform: none;
    }
  }
</style>