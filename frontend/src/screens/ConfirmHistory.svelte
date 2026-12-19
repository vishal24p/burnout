<script lang="ts">
  import Settings from "./Settings.svelte";
  import SettingsHistoryDialog from "../components/SettingsHistoryDialog.svelte";
</script>

<Settings showVersion={false} />
<SettingsHistoryDialog state="confirm" />
