<script lang="ts">
  let { paused = false, unavailable = false, showVersion = true } = $props();
</script>

<main style="flex:1;min-width:0;padding:24px">
  <header class="page-head">
    <div>
      <h1>Settings</h1>
      {#if showVersion}<p class="meta burnout-version" hidden></p>{/if}
    </div>
    <div class="filters">
      {#if paused}<span class="meta" role="status">
          Monitoring paused
        </span><button
          class="control"
          data-doop-on="click"
          data-doop-action="navigate:In-frBcgdR"
        >
          Resume monitoring
        </button>{:else}<button
          class="control"
          data-doop-on="click"
          data-doop-action="navigate:07uYjg07nR"
        >
          Pause monitoring
        </button>{/if}
    </div>
  </header>
  <div class="settings-layout">
    <section class="settings-group" aria-labelledby="settings-monitoring">
      <h2 class="settings-heading" id="settings-monitoring">Monitoring</h2>
      {#if paused}<p class="meta" style="margin:0">
          New usage is not recorded while paused. Previously recorded usage is
          retained.
        </p>{/if}
      <div class="panel">
        <div class="setting">
          <div>
            <span style="font-weight:500">Start with Windows</span>
            <p>Start monitoring when you sign in</p>
          </div>
          <button
            class="toggle"
            role="switch"
            aria-label="Start with Windows"
            aria-checked="false"
          >
            <i></i>
          </button>
        </div>
        <div class="setting">
          <div>
            <span style="font-weight:500">Keep running in the tray</span>
            <p>Keep monitoring after closing the window</p>
          </div>
          <button
            class="toggle"
            role="switch"
            aria-label="Keep running in the tray"
            aria-checked="true"
          >
            <i></i>
          </button>
          <a class="control" href="26.html">Tray controls</a>
        </div>
        <div class="setting">
          <div>
            <span style="font-weight:500">Project detection</span>
            <p>Ask before tracking a new project</p>
          </div>
          <div style="display:flex;align-items:center;gap:12px">
            <button
              class="control"
              data-doop-on="click"
              data-doop-action="navigate:uG6x0NFL7K"
            >
              Manage projects
            </button><button
              class="toggle"
              role="switch"
              aria-label="Project detection"
              aria-checked="true"
            >
              <i></i>
            </button>
          </div>
        </div>
        <div class="setting">
          <div>
            <span style="font-weight:500">Notifications</span>
            <p>Notify you when a project needs approval</p>
          </div>
          <button
            class="toggle"
            role="switch"
            aria-label="Notifications"
            aria-checked="true"
          >
            <i></i>
          </button>
        </div>
      </div>
    </section>
    <section class="settings-group" aria-labelledby="settings-privacy-storage">
      <h2 class="settings-heading" id="settings-privacy-storage">
        Privacy and storage
      </h2>
      <div class="panel">
        <div class="setting">
          <div>
            <span style="font-weight:500">Data stored</span>
            <p>Only metadata and usage counts</p>
          </div>
          <span class="meta">Local only</span>
        </div>
        <div class="setting">
          <div>
            <span style="font-weight:500">Local database</span>
            <p>SQLite · Stored on this device</p>
          </div>
          <button class="control" id="open-local-folder">Open folder</button>
        </div>
        <div class="setting">
          <div>
            <span style="font-weight:500">Delete local history</span>
            <p>Confirmation required</p>
          </div>
          <button
            class="control"
            data-doop-on="click"
            data-doop-action="navigate:V8zd2zLIun"
          >
            Manage data
          </button>
        </div>
      </div>
    </section>
    <section class="settings-group" aria-labelledby="settings-data-sources">
      <h2 class="settings-heading" id="settings-data-sources">Data sources</h2>
      <div class="panel">
        <div class="setting source-setting">
          <div>
            <span style="font-weight:500">
              Windows Codex
            </span>{#if unavailable}<p>
                Session folder cannot be read. Saved history remains available.
              </p>{:else}<p>Connected to local session files</p>{/if}
          </div>
          {#if unavailable}<div style="display:flex;align-items:center;gap:8px">
              <span class="meta" style="color:var(--theme-error)">
                Unavailable
              </span><button class="control" title="Native folder picker">
                Choose folder
              </button><button
                class="control"
                data-doop-on="click"
                data-doop-action="navigate:In-frBcgdR"
              >
                Retry
              </button>
            </div>{/if}
        </div>
      </div>
    </section>
  </div>
</main>
