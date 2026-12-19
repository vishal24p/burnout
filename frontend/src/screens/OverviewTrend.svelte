<script lang="ts">
  import { tick } from "svelte";
  import { chartFrame as frame, creditsText, tokensText, rangeLabel, usageTrend } from "./Overview-model";

  let { sessions, start, end, live }: {
    sessions: Parameters<typeof usageTrend>[0]; start: string; end: string; live: boolean;
  } = $props();
  const chart = $derived(usageTrend(sessions, start, end, live));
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
  <div class="row"><h2 id="trend-title">Usage over time</h2>
    <span class="chart-unit" id="chart-period">{sessions.length ? chart.unit + (live ? " · Recorded tokens" : " · Est. credits") : ""}</span>
  </div>
  <div id="plot" role="group" aria-label="Usage chart" class:hover-plot={sessions.length > 0} class:inspecting={Boolean(inspected)}
    bind:this={plot} onpointerleave={leavePlot}>
    {#if !sessions.length}
      <section class="panel live-state">
        <h2>No usage in this date range</h2>
        <p class="meta">Choose a wider range or start a monitored Codex session.</p>
        <div class="live-actions"><a class="control" href="?screen=02">Open Projects</a></div>
      </section>
    {:else if chart.bars.length}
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
    {:else}
      <div class="empty-state">No activity in this date range</div>
    {/if}
  </div>
  <p class="section-note">{live ? "Recorded locally. Account charges are not inferred." : "Estimates use local rates, not actual quota deductions."}</p>
</section>
