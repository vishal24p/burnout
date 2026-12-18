# Burnout

A local Codex usage monitor for Windows. Its interface comes from the [Burnout Doop canvas](https://doop.design/c/IG44_Mipd1). Rust handles the local session index; Tauri uses the system WebView2 instead of shipping Chromium. There is no web server in the desktop app and no analytics upload.

## Run

Install [Tauri’s Windows prerequisites](https://v2.tauri.app/start/prerequisites/), Rust stable and Python 3. Then, from the repository:

```powershell
python scripts/build-ui.py
cargo test --locked
cargo run --locked --manifest-path desktop/Cargo.toml --release
```

Enter your display name on first launch. It is stored locally and can be edited under Account beside the sidebar toggle. Open Account → Settings to select a Codex home containing `sessions` or `archived_sessions`. It defaults to `CODEX_HOME` or the current user’s `.codex`. For WSL, the folder picker can select a reachable WSL share. Burnout groups by the working directory recorded in rollouts; explicitly approve each discovered project before it appears in usage views. The panel refreshes every 20 seconds while visible, and unchanged files are not parsed again. Pausing stops new scans; clearing history forgets session IDs locally without deleting the Codex files. Preferences are stored in the per-user Burnout app data folder. If the preferences file cannot be decoded, Burnout preserves it as a nearby `preferences.corrupt-*` backup and opens setup without approving any projects. If the selected source cannot be fully checked, clearing history returns an error instead of reporting success.

The app shows recorded token counts; it does **not** infer account quota, prices, session names, active status, or agent roles from missing data. The history, tray, and recovery artboards describe a larger intended product. The desktop build supports setup, Overview, Projects and session details, pause/resume, project decisions, source selection, and local history clearing. Some other settings and operational/recovery views remain design references, including OS autostart and notifications. The tray currently offers Open and Quit.

## Preview the reference UI

```sh
python scripts/build-ui.py
python -m http.server 8394 --bind 127.0.0.1
```

Open `http://127.0.0.1:8394/ui/`. The browser preview uses the Doop example data, not Codex data. The original 41 numbered app frames are included in `design/`; example states can be opened directly as `/ui/screens/01.html` through `/ui/screens/41.html`. All WOFF2 subsets of Geist and Geist Mono required by the design are included under the SIL Open Font License. Switzer is referenced from the designer’s Fontshare stylesheet in the browser preview, not redistributed. Install [Switzer from Fontshare](https://www.fontshare.com/fonts/switzer) on Windows for the exact heading face in the offline desktop app. Otherwise the canvas’s existing Geist fallback is used.

## Verify

- `cargo test --locked` covers cumulative counters, malformed and large records, approvals, pause, cache hits, corrupt preferences recovery, atomic replacement, deterministic duplicate handling, and preserving the source after clearing history.
- `node scripts/verify-ui.cjs` uses Playwright (development only) with the preview server on port 8394. Set `CHROMIUM` to a Chromium executable. The live-UI test uses fake desktop IPC and synthetic values.
- The included Windows workflow builds the desktop release. Overview, Projects and Settings also matched the supplied HTML pixel-for-pixel in a 1280×800 Chromium comparison with the same local fonts and Switzer disabled on both sides. Browser tests do not substitute for a Windows WebView2 smoke test.

## Measure

```sh
python scripts/benchmark-fixture.py /tmp/burnout-fixture
cargo run --locked --release --bin burnout-bench -- /tmp/burnout-fixture
```

A Linux release benchmark over 500 synthetic JSONL files (~40 MiB on disk, 2,250,000 recorded tokens) took about 258–311 ms for the first scan with warm filesystem cache and 1–7 ms for unchanged rescans. It peaked around 6 MiB RSS across three launches. That measures the Rust indexer only, not WebView2, Windows startup, or an improvement over an earlier app. Measure the entire process tree on Windows separately.
