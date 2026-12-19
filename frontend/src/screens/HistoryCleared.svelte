<script lang="ts">
  import Settings from "./Settings.svelte";
</script>

<Settings showVersion={false} />
<dialog class="op-modal" id="delete-done" aria-labelledby="delete-done-title">
  <h2 id="delete-done-title">Local history deleted</h2>
  <p>
    The saved usage history was removed from Burnout. Codex session files were
    not changed.
  </p>
  <div class="op-btns">
    <button
      class="op-btn primary"
      data-doop-on="click"
      data-doop-action="navigate:In-frBcgdR"
    >
      Done
    </button>
  </div>
</dialog>
