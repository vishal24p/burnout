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

Enter your display name on first launch. It is stored locally and can be edited under Account beside the sidebar toggle. Open Account → Settings to select a Codex home containing `sessions` or `archived_sessions`. It defaults to `CODEX_HOME` or the current user’s `.codex`. For WSL, the folder picker can select a reachable WSL share. Burnout groups by the working directory recorded in rollouts; explicitly approve each discovered project before it appears in usage views. The panel refreshes every 20 seconds while visible, and unchanged files are not parsed again. Pausing stops new scans; clearing history forgets session IDs locally without deleting the Codex files. Preferences are stored in the per-user Burnout app data folder. If the preferences file cannot be decoded, Burnout preserves it as a nearby `preferences.corrupt-*` backup and opens setup without approving any projects. If the selected source cannot be fully checked, clearing history returns an error instead of reporting success.

Recorded token history, estimated credits, and current account limits are distinct. Estimates require supported model rates and complete telemetry. If a signed-in Codex CLI reports account limits, Burnout displays those separately. The Windows startup, tray, and notification switches control the installed app.

## Frontend layout

`frontend/src/components` holds the shared Svelte shell controls; `screens` holds routed views and screen behavior; `controls` adapts data and events to the existing Rust commands. Vite emits one app entry and 11 route aliases, preserving local navigation and Tauri IPC. The Rust backend and settings format are unchanged by the frontend migration.

## Preview the reference UI

```sh
python scripts/build-ui.py
python -m http.server 8394 --bind 127.0.0.1
```

Open `http://127.0.0.1:8394/ui/`. The browser preview uses the Doop example data, not Codex data. The original 41 numbered app frames are included in `design/`; example states can be opened directly as `/ui/screens/01.html` through `/ui/screens/41.html`. All WOFF2 subsets of Geist and Geist Mono required by the design are included under the SIL Open Font License. Switzer is referenced from the designer’s Fontshare stylesheet in the browser preview, not redistributed. Install [Switzer from Fontshare](https://www.fontshare.com/fonts/switzer) on Windows for the exact heading face in the offline desktop app. Otherwise the canvas’s existing Geist fallback is used.

## Verify

- `cargo test --locked` covers cumulative counters, malformed and large records, approvals, pause, cache hits, corrupt preferences recovery, atomic replacement, deterministic duplicate handling, and preserving the source after clearing history.
- `cargo test --locked --manifest-path desktop/Cargo.toml` runs the desktop crate tests, including startup window bounds.
- `node scripts/verify-ui.cjs` uses Playwright (development only) with the preview server on port 8394. Set `CHROMIUM` to a Chromium executable. The live-UI test uses fake desktop IPC and synthetic values.
- The included Windows workflow builds the compiled UI and Windows executable, then runs a native capture smoke test. Run `node scripts/test-svelte-build.cjs` after the frontend build to check its route and asset structure. Browser tests do not substitute for a Windows WebView2 smoke test.

- For side-by-side UI checks, set `BURNOUT_BASELINE_URL` to a served baseline desktop UI and run `node scripts/test-desktop-parity.cjs` with the candidate fixture server on port 8396. It compares visible buttons on all routes in both themes and saves screenshots in `artifacts/desktop-parity`.

## Measure

```sh
python scripts/benchmark-fixture.py /tmp/burnout-fixture
cargo run --locked --release --bin burnout-bench -- /tmp/burnout-fixture
```

Each scan reads and fingerprints session files to detect changes even when their size and modification time are unchanged. Unchanged files are not parsed again. Measure scan time on the target machine, since it depends on file sizes and storage speed.
