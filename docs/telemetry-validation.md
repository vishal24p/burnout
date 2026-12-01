# Telemetry validation

## Synthetic parser scan

The ignored parser benchmark creates one synthetic session metadata record and 10,000 cumulative token-count records (1,748,961 input bytes). It parses the same in-memory JSONL seven times and reports median, minimum, and maximum elapsed time. Workload generation is outside the timed section. The benchmark has no timing threshold.

Run it with:

```powershell
cargo test --manifest-path telemetry-proof/Cargo.toml synthetic_history_scan_reports_median_runtime -- --ignored --nocapture
```

Observed on Windows 11 Home with `rustc 1.97.1 (8bab26f4f 2026-07-14)` on 2026-12-01:

| Records | Bytes | Runs | Median | Range |
| ---: | ---: | ---: | ---: | ---: |
| 10,000 | 1,748,961 | 7 | 96.666 ms | 92.539–105.585 ms |

This measures in-memory JSONL parsing only. It excludes file I/O, compression, SQLite writes, monitor scans, and watcher overhead. Synthetic counters do not represent a measured Codex history, Desktop rollout, or user workload. Results depend on the machine and system load; use them as a repeatable local baseline, not a performance guarantee.

## Synthetic monitor filesystem scan

The ignored monitor benchmark creates a temporary Codex home with 8 projects and 160 `.jsonl` rollouts. Each rollout has one session metadata line and 250 cumulative token-count lines, for 40,000 usage records and 7,046,960 input bytes. It pre-approves only these synthetic projects in a temporary SQLite database. Each timed `refresh(true)` performs monitor discovery, metadata reads, content hashing, approved JSONL parsing, verification hashing, and snapshot persistence. File rewrites that force a new hash/parse are outside the timed section; a second phase scans unchanged files. No real user files or registry entries are read or changed. The benchmark has no timing threshold.

Run the debug-profile benchmark with:

```powershell
cargo test --manifest-path src-tauri/Cargo.toml synthetic_monitor_scan_benchmark -- --ignored --nocapture --test-threads=1
```

Run the optimized release-profile benchmark with:

```powershell
cargo test --release --manifest-path src-tauri/Cargo.toml synthetic_monitor_scan_benchmark -- --ignored --nocapture --test-threads=1
```

Observed on 2026-12-01 on Windows 11 Home 10.0.26200, x86_64, `rustc 1.97.1 (8bab26f4f 2026-07-14)`, with 12 logical CPUs reported by `available_parallelism`. CPU model was not available in the environment inventory.

| Profile | First scan | Changed-file repeats (upper median, range) | Unchanged scans (upper median, range) |
| --- | ---: | ---: | ---: |
| Debug | 5,379 ms | 8,037 ms (6,662–8,370 ms) | 197 ms (195–217 ms) |
| Release | 4,491 ms | 6,672 ms (3,561–9,096 ms) | 75 ms (60–80 ms) |

Changed-file scans rewrite the model metadata each pass, forcing usage to be re-read and parsed. Unchanged scans still walk and hash each rollout, but cached content skips parsing and snapshot writes. These measurements include temporary SQLite work and a warm local temporary filesystem; they are not a user-history benchmark. They do not measure compressed archives, network/slow disks, antivirus interference, concurrent writer contention, or large histories. Release changed-file timing varied substantially under system load; do not treat the maximum as a guaranteed scan time or change the 10-second recovery cadence from this synthetic result alone.

Each repeat phase has four samples, so “upper median” is the third sorted sample. The benchmark output names this statistic explicitly.

## Coverage and evidence

- Parser tests cover synthetic resume and fork identity, cumulative totals, duplicate response records, mismatched thread IDs, malformed and partial records, consent filtering, and gzip parity.
- Concurrent parser test gates both readers at their first read, then parses independent synthetic rollouts containing the same response IDs; each result must reconcile to its own cumulative totals.
- Monitor tests cover `.zst` approved-usage parity, a rollout moved to `archived_sessions`, and a file replaced during a scan while preserving the already-open source handle.
- The fixture named `codex-cli.jsonl` is synthetic and sanitized. No personal prompts, credentials, or actual rollout data are used by these tests.

## Speed attribution

Speed remains unknown for priced usage. The local parser reads `model` and `reasoning_effort` from `turn_context`; it does not expose a speed field. Its per-response usage path reads response/thread IDs and token counters from `token_usage_record`.

Current Codex source constructs each `TokenUsageRecord` from thread, turn, session, root-turn, response IDs, per-response usage, and cumulative usage; it does not include a service tier. Separately, Codex persists `ThreadSettingsApplied` snapshots containing the thread's `service_tier` preference. That setting event has no response ID link and does not attest which tier the backend served or billed. Therefore associating a token record with the latest thread setting would be an inference and can misattribute speed when settings change or are not honored. [Usage record construction](https://github.com/openai/codex/blob/main/codex-rs/core/src/state/session.rs) · [Thread settings persistence](https://github.com/openai/codex/blob/main/codex-rs/core/src/session/thread_settings.rs) · [Service tier setting contract](https://github.com/openai/codex/blob/main/codex-rs/protocol/src/protocol.rs)

Keep speed `Unknown` when no authoritative request-level evidence is present. Do not infer it from the thread's last setting, model, or observed generation speed.

Focused validation commands:

```powershell
cargo test --manifest-path telemetry-proof/Cargo.toml
cargo test --manifest-path src-tauri/Cargo.toml monitor::tests::
```

These tests do not verify live Codex Desktop or CLI records, establish protocol field provenance against a live application, or characterize production histories. No Desktop fixture or live verification is claimed.
