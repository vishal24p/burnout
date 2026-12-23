# Burnout

A local Codex usage monitor for Windows. Its interface comes from the [Burnout Doop canvas](https://doop.design/c/IG44_Mipd1). Rust handles the local session index; Tauri uses the system WebView2 instead of shipping Chromium. There is no web server in the desktop app and no analytics upload.

## Run

Install [Tauri’s Windows prerequisites](https://v2.tauri.app/start/prerequisites/), Rust stable, and Node.js 22.12 or later. Then, from the repository:

```powershell
npm --prefix frontend ci
npm --prefix frontend run build
cargo test --locked
cargo run --locked --manifest-path desktop/Cargo.toml --release
```

Enter your display name on first launch. It is stored locally and can be edited under Account beside the sidebar toggle. Open Account → Settings to select a Codex home containing `sessions` or `archived_sessions`. It defaults to `CODEX_HOME` or the current user’s `.codex`. For WSL, the folder picker can select a reachable WSL share. Burnout groups by the working directory recorded in rollouts; explicitly approve each discovered project before it appears in usage views. The panel refreshes every 20 seconds while visible, and unchanged files are not parsed again. Pausing stops new scans; clearing history forgets session IDs locally without deleting the Codex files. Preferences are stored in the per-user Burnout app data folder. If the preferences file cannot be decoded, Burnout preserves it as a nearby `preferences.corrupt-*` backup and opens setup without approving any projects. If the selected source cannot be fully checked, clearing history returns an error instead of reporting success. If the source temporarily disconnects, Burnout keeps the last usage read in the running app and marks it incomplete. It does not claim to retain that in-memory view across a restart. When Keep running in the tray is off, Close exits Burnout.

Sessions group linked subagents under their recorded parent in the selected project and date range. The role breakdown uses the role name recorded by Codex, including custom TOML-defined roles; it does not scan agent definitions or infer roles from nicknames, paths or configured models. If the name is absent but Codex recorded the thread source, Burnout shows Main agent or Subagent (role not recorded); missing or contradictory identity evidence remains Unknown role. Individual subagent names remain hidden. The main-thread model list comes from recorded usage, not the currently configured Codex model; missing lineage or usage is not inferred. Project totals still count each thread once.

Recorded token history, estimated credits, and current account limits are distinct. Estimates require supported model rates and complete telemetry. If a signed-in Codex CLI reports account limits, Burnout displays those separately. The Windows startup, tray, and notification switches control the installed app.

## RAM usage

Open RAM usage in the title bar to see Burnout and its own WebView2 processes. The values are private resident memory, not system-wide RAM or committed memory. A partial reading is shown as a lower bound. Sampling runs only while the panel is open and visible and never scans Codex session files.

## Frontend layout

`frontend/src/components` contains the Svelte shell, reusable panels, and loading states. `screens` owns routed layouts and reactive state. `controls` connects those views to Tauri commands; it does not generate per-screen HTML. Vite emits a single HTML entry; Svelte selects among 41 artboard states using the screen route. See `frontend/src/design-states.json` for the mapping to shared Svelte views. Variants render from local records and native command results, not example data. Stopping a project freezes its saved usage on this device; it does not delete Codex logs.

## Design references

The original artboards are available on the linked Doop canvas. `design/` exports and `.codegraph/` are optional local files; neither is tracked or needed to build the app. The production frontend is compiled from `frontend/src`; its single HTML entry only boots the Svelte bundle. All Geist and Geist Mono WOFF2 subsets are included under the SIL Open Font License. Install [Switzer from Fontshare](https://www.fontshare.com/fonts/switzer) if you want the original offline heading face; the app falls back to bundled Geist.

## Verify

- `cargo test --locked` covers cumulative counters, malformed and large records, approvals, pause, cache hits, corrupt preferences recovery, atomic replacement, deterministic duplicate handling, and preserving the source after clearing history.
- `cargo test --locked --manifest-path desktop/Cargo.toml` runs the desktop crate tests, including startup window bounds.
- The release workflow runs browser interaction tests in parallel with the Windows build, then checks the exact EXE in a native Windows smoke test. Run `node scripts/test-svelte-build.cjs` after the frontend build to check its route and asset structure. Browser tests do not substitute for a Windows WebView2 smoke test.

- For side-by-side UI checks, set `BURNOUT_BASELINE_URL` to a served baseline desktop UI and run `node scripts/test-desktop-parity.cjs` with the candidate fixture server on port 8396. It compares visible buttons on the 11 previous desktop routes in both themes and saves screenshots in `artifacts/desktop-parity`.

Run `node scripts/test-desktop-design-states.cjs` with the built app served from port 8396 to exercise the 41 desktop states with controlled local IPC (including errors, retries, and native actions). The Windows smoke uses genuine fixture JSONL and native app IPC separately.

## Measure

```sh
python scripts/benchmark-fixture.py /tmp/burnout-fixture
cargo run --locked --release --bin burnout-bench -- /tmp/burnout-fixture
```

Each scan reads and fingerprints session files to detect changes even when their size and modification time are unchanged. Unchanged files are not parsed again. Measure scan time on the target machine, since it depends on file sizes and storage speed.
