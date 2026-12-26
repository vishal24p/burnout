<script lang="ts">
  import { untrack } from "svelte";
  import { formatCredits, formatTokens, totals, type UsageRow } from "./project-format";

  let { rows, initialGroup }: { rows: UsageRow[]; initialGroup: "Role" | "Model" } = $props();
  let group = $state(untrack(() => initialGroup));
  const subLabel = $derived(group === "Role" ? "model" : "role");
  const key = $derived(group === "Role" ? 0 : 1);
  const sub = $derived(key === 0 ? 1 : 0);
  const groups = $derived.by(() => {
    const names = [...new Set(rows.map(row => row[key]))];
    if (group !== "Role" || !names.includes("Orchestrator")) return names;
    return ["Orchestrator", ...names.filter(name => name !== "Orchestrator")];
  });
  const [totalTokens, totalCredits] = $derived(totals(rows));
  const openByGroup = new Map<string, boolean>();
  const openNested = new Map<string, boolean>();
  const effort = (r: UsageRow) => r[2] || "Unknown effort";
  const percent = (credits: number) =>
    Number.isFinite(credits) && Number.isFinite(totalCredits) && totalCredits > 0
      ? ((credits / totalCredits) * 100).toFixed(1) + "%"
      : "—";
</script>

{#snippet chevron()}
  <span class="arrow" aria-hidden="true">
    <svg viewBox="0 0 12 12" fill="none" stroke="currentColor" stroke-width="1.5"
      stroke-linecap="round" stroke-linejoin="round"><path d="m4 2 4 4-4 4"/></svg>
  </span>
{/snippet}

{#snippet figures(items: UsageRow[])}
  {@const [tokens, credits] = totals(items)}
  <span>{formatTokens(tokens)}</span><span>{formatCredits(credits)}</span><span class="share">{percent(credits)}</span>
{/snippet}

<div id="usage-body">
  <div class="row" style="margin:18px 0 10px">
    <h2>Usage breakdown</h2>
    <div class="seg" aria-label="Group usage">
      <button type="button" data-group="Role" aria-pressed={group === "Role"}
        class:active={group === "Role"} onclick={() => group = "Role"}>By role</button>
      <button type="button" data-group="Model" aria-pressed={group === "Model"}
        class:active={group === "Model"} onclick={() => group = "Model"}>By model</button>
    </div>
  </div>
  <div class="data-grid data-head">
    <span>{group} / {subLabel}</span><span>Tokens</span><span>Est. cr</span><span>Share</span>
  </div>
  <div class="usage-groups">
    {#each groups as name, i (group + "\u001f" + name)}
      {@const items = rows.filter(r => r[key] === name)}
      {@const names = [...new Set(items.map(r => r[sub]))]}
      {@const fold = group + "\u001f" + name}
      <details class="role-usage" data-fold-index={i} open={openByGroup.get(fold) ?? i === 0}
        ontoggle={(e) => openByGroup.set(fold, e.currentTarget.open)}>
        <summary class="data-grid">
          <span>{@render chevron()}<span style="min-width:0;overflow-wrap:anywhere;font-weight:500">{name}</span>
            <small>{names.length} {subLabel}{names.length === 1 ? "" : "s"}</small></span>
          {@render figures(items)}
        </summary>
        <div class="fold-content">
          {#each names as name, j (name)}
            {@const subitems = items.filter(r => r[sub] === name)}
            {@const efforts = [...new Set(subitems.map(effort))]}
            {@const nested = fold + "\u001f" + name}
            {#if efforts.length === 1}
              <div class="data-grid fold-model">
                <span>{name}<small>· {efforts[0]}</small></span>{@render figures(subitems)}
              </div>
            {:else}
              <details class="model-group" data-model-index={i + ":" + j} open={openNested.get(nested) ?? false}
                ontoggle={(e) => openNested.set(nested, e.currentTarget.open)}>
                <summary class="data-grid fold-model">
                  <span>{@render chevron()}<span>{name}</span><small>{efforts.length} levels</small></span>
                  {@render figures(subitems)}
                </summary>
                {#each efforts as level (level)}
                  <div class="data-grid fold-effort">
                    <span>{level}</span>{@render figures(subitems.filter(r => effort(r) === level))}
                  </div>
                {/each}
              </details>
            {/if}
          {/each}
        </div>
      </details>
    {:else}
      <div class="empty-state">No usage recorded for this selection</div>
    {/each}
  </div>
  <div class="data-grid total-row"><span>Total</span><span>{formatTokens(totalTokens)}</span>
    <span>{formatCredits(totalCredits)}</span><span class="share">{totalCredits > 0 ? "100%" : "—"}</span></div>
  <p class="section-note">Share of estimated credits. Roles use recorded names or verified thread types; missing identity remains Unknown role.</p>
</div>
