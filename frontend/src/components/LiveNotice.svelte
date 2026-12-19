<script>
  let { heading = "", title, message, fallback, diagnostics, retry, refresh = false } = $props();
  let detail = $state("");
  async function openDiagnostics() {
    try {
      await diagnostics();
    } catch {
      detail = "Local diagnostics are unavailable. Retry or check Settings.";
    }
  }
</script>

{#if heading}<h1>{heading}</h1>{/if}
<section class="panel live-state" class:refresh-failure={refresh} class:live-notice={refresh} role={refresh ? "status" : "alert"}>
  <h2>{title}</h2>
  <p class="meta">{detail || message}</p>
  <div class="live-actions">
    <button type="button" class="control" onclick={retry}>Retry</button>
    {#if fallback}<a class="control" href={fallback.href}>{fallback.label}</a>{/if}
    {#if diagnostics}<button type="button" class="control" onclick={openDiagnostics}>Open diagnostics</button>{/if}
  </div>
</section>
