<script>
  import PermissionRow from "../components/PermissionRow.svelte";
  import { permissionRows, permissions } from "../controls/permission-state.js";

  let rows = $derived(permissionRows($permissions.data));
</script>
<main style="flex:1;min-width:0">
  <header class="page-head">
    <div><h1>Projects</h1></div>
    <a class="control" href="?screen=02">Back to Projects</a>
  </header>
  <section class="panel live-permissions" aria-labelledby="permissions-heading">
    <h2 id="permissions-heading">Monitoring permissions</h2>
    <p class="meta">Choose which projects Burnout is allowed to track.</p>
    <div id="monitoring-permissions" aria-live="polite">
      {#if $permissions.data}
        {#each rows as [path, status] (path)}
          <PermissionRow {path} {status} actions={$permissions.actions} />
        {:else}
          <p class="meta">No projects to manage yet.</p>
        {/each}
      {/if}
    </div>
    <p class="section-note">
      Stopping monitoring keeps existing history unless you delete it
      separately.
    </p>
  </section>
</main>
