<script lang="ts">
  import Settings from "./Settings.svelte";
</script>

<Settings showVersion={false} />
<dialog class="op-modal" id="delete-confirm">
  <h2>Delete local history?</h2>
  <p>
    This permanently removes Burnout’s saved usage history from this device.
    Your Codex session files are not deleted.
  </p>
  <label
    for="confirm-word"
    style="display:block;margin-bottom:8px;font-size:13px"
  >
    Type DELETE to confirm
  </label><input
    class="op-input"
    id="confirm-word"
    autocomplete="off"
    placeholder="DELETE"
  />
  <div class="op-btns">
    <button
      class="op-btn"
      data-doop-on="click"
      data-doop-action="navigate:In-frBcgdR"
    >
      Cancel
    </button><button class="op-btn danger" id="delete-action" disabled>
      Delete history
    </button>
  </div>
</dialog>
