<script lang="ts">
  import Settings from "./Settings.svelte";
</script>

<Settings showVersion={false} />
<dialog
  class="op-modal"
  id="delete-failed"
  aria-labelledby="delete-failed-title"
>
  <h2 id="delete-failed-title">Couldn't delete local history</h2>
  <p>
    Burnout could not complete the operation. Refresh the local history before
    trying again.
  </p>
  <div class="op-btns">
    <button
      class="op-btn"
      data-doop-on="click"
      data-doop-action="navigate:In-frBcgdR"
    >
      Cancel
    </button><button
      class="op-btn primary"
      data-doop-on="click"
      data-doop-action="navigate:V8zd2zLIun"
    >
      Try again
    </button>
  </div>
</dialog>
