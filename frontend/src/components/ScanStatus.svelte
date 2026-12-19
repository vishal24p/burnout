<script>
  let { message } = $props();
</script>

{#if $message}
  <div id="burnout-scan-status" role="status">{$message}</div>
{/if}

<style>
  div { margin: 8px 0; padding: 10px 12px; border: 1px solid #555; border-radius: 8px; color: inherit; font-size: 13px; }
</style>
