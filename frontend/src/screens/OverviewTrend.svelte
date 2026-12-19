<script lang="ts">
  import { tick } from "svelte";
  import { chartFrame as frame, creditsText, tokensText, rangeLabel, usageTrend } from "./Overview-model";

  let { sessions, start, end, live }: {
    sessions: Parameters<typeof usageTrend>[0]; start: string; end: string; live: boolean;
  } = $props();
  const chart = $derived(usageTrend(sessions, start, end, live));
  const empty = $derived(!sessions.length || !chart.bars.length);
  let plot = $state<HTMLDivElement>();
  let tip = $state<HTMLDivElement>();
  let hovered = $state<string | null>(null);
  let focused = $state<string | null>(null);
  let pos = $state({ x: 0, y: 0 });
  const inspected = $derived(chart.bars.find((bar) => bar.a === (hovered ?? focused)));

  async function position(group: SVGGElement) {
    await tick();
    if (!inspected || !tip || !plot || group.dataset.firstDay !== inspected.a) return;
    const bounds = plot.getBoundingClientRect();
    const bar = group.querySelector(".chartbar")?.getBoundingClientRect();
    if (!bar) return;
    const right = bar.right - bounds.left + 10;
    const left = bar.left - bounds.left - tip.offsetWidth - 10;
    pos = {
      x: right + tip.offsetWidth <= bounds.width ? right : Math.max(0, left),
      y: Math.max(0, Math.min(bounds.height - tip.offsetHeight - 4, bar.top - bounds.top - 6)),
    };
  }

  function leavePlot() {
    hovered = null;
    const node = document.activeElement;
    if (node instanceof SVGGElement && plot?.contains(node)) void position(node);
  }

  function keyboard(event: KeyboardEvent) {
    const node = event.currentTarget as SVGGElement;
    if (event.key === "Escape") {
      hovered = null;
      focused = null;
      node.blur();
    }
    if (event.key !== "ArrowRight" && event.key !== "ArrowLeft") return;
    event.preventDefault();
    const next = event.key === "ArrowRight" ? node.nextElementSibling : node.previousElementSibling;
    if (next instanceof SVGGElement) next.focus();
  }
</script>

<section class="panel trend-panel" aria-labelledby="trend-title">
  <div class="row">
    <h2 id="trend-title">Usage over time</h2>
    <span class="chart-unit" id="chart-period">
      {empty ? rangeLabel(start, end) : chart.unit + (live ? " · Recorded tokens" : " · Est. credits")}
    </span>
  </div>
  <div id="plot" role="group" aria-label="Usage chart" class:hover-plot={!empty}
    class:inspecting={Boolean(inspected)} bind:this={plot} onpointerleave={leavePlot}>
    {#if empty}
      <div class="no-usage">
        <svg class="illustration" aria-hidden="true" width="124" height="80" viewBox="0 0 124 80" fill="none">
          <g stroke-linejoin="round" stroke-linecap="round">
            <rect x="29" y="14" width="52" height="52" rx="10" transform="rotate(-12 55 40)"
              fill="var(--raised)" stroke="var(--line)" stroke-width="1.5" />
            <rect x="38" y="12" width="53" height="53" rx="10"
              fill="var(--surface)" stroke="var(--muted)" stroke-opacity=".5" stroke-width="1.5" />
            <path d="M50 7v10M79 7v10" stroke="var(--secondary)" stroke-width="3.5" />
            <path d="M39 25h51" stroke="var(--line)" stroke-width="1.5" />
            <g fill="#F07354">
              <rect x="49" y="41" width="6" height="13" rx="2" opacity=".55" />
              <rect x="60" y="32" width="6" height="22" rx="2" />
              <rect x="71" y="37" width="6" height="17" rx="2" opacity=".78" />
            </g>
            <circle cx="88" cy="55" r="14" fill="var(--surface)" />
            <path d="m96 63 9 9" stroke="var(--ink)" stroke-width="4" />
            <circle cx="88" cy="55" r="11" stroke="var(--ink)" stroke-width="2.5" />
          </g>
        </svg>
        <h3>No usage in this date range</h3>
        <p>
          {#if start === "0000-01-01"}
            Start a Codex session in a monitored project to see usage here.
          {:else}
            Try a wider date range or start a Codex session in a monitored project.
          {/if}
        </p>
        <a class="projects-link" href="?screen=02">
          <svg aria-hidden="true" width="16" height="16" viewBox="0 0 24 24"
            fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round">
            <path d="M4.5 4h5l2.7 3h7.3A2.5 2.5 0 0 1 22 9.5v8a2.5 2.5 0 0 1-2.5 2.5h-15A2.5 2.5 0 0 1 2 17.5v-11A2.5 2.5 0 0 1 4.5 4Z" />
          </svg>
          Open Projects
        </a>
      </div>
    {:else}
      <svg width="100%" height="280" viewBox="0 0 680 280" aria-label={chart.unit + (live ? " recorded tokens" : " estimated credits")}>
        {#each chart.axis as line, i}
          <text class="chart-axis-label" x="30" y={line.y + 4} text-anchor="end">{line.label}</text>
          {#if i === 0}
            <path d={"M" + frame.left + " " + line.y + "H" + (frame.width - frame.right)} class="chart-baseline" />
          {/if}
        {/each}
        {#each chart.bars as bar, i (bar.a)}
          <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions (Focusable chart bars expose usage and support arrow keys) -->
          <g class="inspect-day" class:is-inspected={inspected?.a === bar.a} data-day-index={i}
            data-first-day={bar.a} tabindex="0" role="img" aria-label={bar.ariaLabel}
            onpointerenter={(event) => { hovered = bar.a; void position(event.currentTarget); }}
            onfocus={(event) => { focused = bar.a; hovered = null; void position(event.currentTarget); }}
            onblur={() => { focused = null; }} onkeydown={keyboard}>
            <rect x={bar.x} y={frame.top} width={chart.step} height={frame.bottom - frame.top + 28} fill="transparent" />
            <rect class="chartbar" class:last={i === chart.bars.length - 1}
              x={bar.barX} y={bar.y} width={bar.width} height={bar.height} rx={Math.min(4, bar.width / 3)} />
            {#if bar.showLabel}
              <text class="chart-day-label" x={bar.x + chart.step / 2} y="269" text-anchor="middle">{bar.label}</text>
            {/if}
          </g>
        {/each}
      </svg>
      <div class="chart-tip" id="chart-tip" role="tooltip" hidden={!inspected} bind:this={tip}
        style:left={pos.x + "px"} style:top={pos.y + "px"}>
        {#if inspected}
          <div class="tip-period" id="tip-period">{rangeLabel(inspected.a, inspected.b)}</div>
          <div class="tip-row" style:display={live ? "none" : undefined}>
            <span class="tip-label">Est. credits</span>
            <strong class="tip-credit mono" id="tip-credit">{live ? "" : creditsText(inspected.credits)}</strong>
          </div>
          <div class="tip-rule"></div>
          <div class="tip-row"><span class="tip-label">Threads</span><span class="mono" id="tip-sessions">{inspected.count}</span></div>
          <div class="tip-row"><span class="tip-label">Recorded tokens</span><span class="mono" id="tip-tokens">{tokensText(inspected.tokens)}</span></div>
        {/if}
      </div>
    {/if}
  </div>
  <p class="section-note" class:empty-note={empty}>
    {live ? "Usage is recorded locally. Account charges aren’t calculated." : "Estimates use local rates, not actual quota deductions."}
  </p>
</section>

<style>
  .trend-panel .row { min-height: 26px; flex-wrap: wrap; gap: 4px 12px; }
  #trend-title { text-wrap: balance; }
  #chart-period { display: block; font-size: 13px; color: var(--secondary); white-space: normal; }
  .no-usage {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 100%;
    min-width: 0;
    text-align: center;
  }
  .illustration { margin-bottom: 16px; }
  h3 {
    margin: 0;
    font: 600 18px/24px var(--sans);
    text-wrap: balance;
  }
  .no-usage p {
    max-width: 340px;
    margin: 7px 0 0;
    font: 400 14px/21px var(--sans);
    color: var(--secondary);
    text-wrap: balance;
  }
  .projects-link {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    margin-top: 20px;
    padding: 8px 15px;
    min-height: 36px;
    border-radius: var(--control);
    background: var(--ink);
    color: var(--surface);
    font: 500 13px/20px var(--sans);
    text-decoration: none;
  }
  .projects-link:focus-visible { outline: 2px solid var(--accent); outline-offset: 3px; }
  @media (hover: hover) and (pointer: fine) {
    .projects-link:hover { background: color-mix(in srgb, var(--ink) 90%, var(--surface)); }
  }
  .projects-link:active { background: color-mix(in srgb, var(--ink) 84%, var(--surface)); }
  .trend-panel .empty-note { text-align: center; text-wrap: balance; }
  @media (forced-colors: active) {
    .projects-link { border: 1px solid LinkText; }
  }
</style>
