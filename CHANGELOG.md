# Changelog

## Unreleased

### Added

- Monitor approved projects in the background and notify when new projects are found.
- Calculate project-level usage and credit estimates alongside session, role, and model totals.
- Choose whether Burnout starts when the current Windows user signs in.

### Changed

- Rename the Rust application directory to `backend` and the Codex usage parser crate to `telemetry`.

### Fixed

- Keep quota refresh responsive, retain stale snapshots when appropriate, and handle Codex app-server initialization and timeout errors.
- Keep dashboard project counts consistent with the selected date range.
- Mark usage incomplete when multiple rollout files or a missing latest source make the correct thread totals uncertain.
