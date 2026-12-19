<script>
  import { basename } from "../controls/dom.js";

  let { path, status, actions } = $props();
  let saving = $state(false);
  let message = $state("");
  let label = $derived(status === "Monitoring"
    ? "Stop monitoring"
    : status === "Pending approval" ? "Review" : "Allow monitoring");

  async function change() {
    if (status === "Pending approval") {
      actions.review(path);
      return;
    }
    saving = true;
    message = "";
    try {
      await actions.mutate(status === "Monitoring" ? "stop-project" : "allow-project", path);
      await actions.refresh();
    } catch {
      message = "Could not save this change. Try again.";
    } finally {
      saving = false;
    }
  }
</script>

<div class="permission-row">
  <div>
    <strong>{basename(path)}</strong>
    <p class="meta">{path}</p>
  </div>
  <span class="meta">{status}</span>
  <div>
    <button type="button" class="control" disabled={saving} onclick={change}>{label}</button>
    <p class="meta live-error" role="status">{message}</p>
  </div>
</div>
