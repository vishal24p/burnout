# Burnout backend

Local-first Rust and Tauri backend for monitoring approved Codex project usage. This snapshot contains backend source and synthetic telemetry tests; the frontend and desktop assets are intentionally excluded while under development.

The telemetry parser can be tested with `cargo test --manifest-path telemetry-proof/Cargo.toml`. The Tauri application requires the separate frontend build and desktop assets before it can be packaged or run.

Token usage is read only after project consent. Credit estimates are not actual charges; unavailable data remains unknown or incomplete. Account quota is read separately from Codex app-server. Historical pricing and editable rates are deferred.

Windows installer, startup, notification, and live Desktop integration require further verification. See `docs/telemetry-validation.md` and `CHANGELOG.md` for tested behavior and limits.
