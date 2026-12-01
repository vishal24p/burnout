use std::{
    io::{BufRead, BufReader, Read, Write},
    process::{Command, Stdio},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

use serde::Serialize;
use serde_json::{json, Value};

static LAST_SUCCESSFUL_QUOTA: OnceLock<Mutex<Option<QuotaSnapshot>>> = OnceLock::new();

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotaSnapshot {
    pub status: String,
    pub detail: String,
    pub plan: Option<String>,
    pub primary_used_percent: Option<f64>,
    pub primary_resets_at: Option<String>,
    pub secondary_used_percent: Option<f64>,
    pub captured_at_ms: i64,
}

impl QuotaSnapshot {
    fn unavailable(status: &str, detail: &str) -> Self {
        Self {
            status: status.into(),
            detail: detail.into(),
            plan: None,
            primary_used_percent: None,
            primary_resets_at: None,
            secondary_used_percent: None,
            captured_at_ms: now_ms(),
        }
    }
}

pub fn refresh() -> QuotaSnapshot {
    let mut last_successful = LAST_SUCCESSFUL_QUOTA
        .get_or_init(|| Mutex::new(None))
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let current = if let Some(binary) = find_codex() {
        match query_app_server(&binary) {
            Ok(snapshot) => snapshot,
            Err(error) => QuotaSnapshot::unavailable(&error.status, &error.detail),
        }
    } else {
        QuotaSnapshot::unavailable(
            "missing_cli",
            "A runnable Codex CLI executable was not found on PATH. Windows script shims are skipped because their child process cannot be cleaned up reliably.",
        )
    };
    update_last_success(&mut last_successful, current)
}

fn update_last_success(
    last_successful: &mut Option<QuotaSnapshot>,
    current: QuotaSnapshot,
) -> QuotaSnapshot {
    match current.status.as_str() {
        "ok" => *last_successful = Some(current.clone()),
        "auth" => *last_successful = None,
        _ => {}
    }
    with_last_success(last_successful.clone(), current)
}

fn with_last_success(previous: Option<QuotaSnapshot>, current: QuotaSnapshot) -> QuotaSnapshot {
    if matches!(current.status.as_str(), "ok" | "auth") {
        return current;
    }
    let Some(mut previous) = previous else {
        return current;
    };
    previous.status = "stale".into();
    previous.detail = format!(
        "Last successful quota is stale. Latest refresh failed ({}): {}",
        current.status, current.detail
    );
    previous
}

#[derive(Debug)]
struct QueryError {
    status: String,
    detail: String,
}

fn query_app_server(binary: &str) -> Result<QuotaSnapshot, QueryError> {
    let mut command = Command::new(binary);
    command.arg("app-server");
    query_app_server_with_timeout(command, Duration::from_secs(4))
}

fn query_app_server_with_timeout(
    mut command: Command,
    timeout: Duration,
) -> Result<QuotaSnapshot, QueryError> {
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().map_err(|_| QueryError {
        status: "missing_cli".into(),
        detail: "Codex CLI could not be started.".into(),
    })?;
    let result = (|| {
        let deadline = Instant::now() + timeout;
        let mut stdin = child.stdin.take().ok_or_else(|| QueryError {
            status: "unavailable".into(),
            detail: "Codex app-server stdin is unavailable.".into(),
        })?;
        let stdout = child.stdout.take().ok_or_else(|| QueryError {
            status: "unavailable".into(),
            detail: "Codex app-server stdout is unavailable.".into(),
        })?;
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        std::thread::Builder::new()
            .spawn(move || {
                let mut reader = BufReader::new(stdout);
                loop {
                    let mut line = String::new();
                    let read = (&mut reader).take(1024 * 1024).read_line(&mut line);
                    match read {
                        Ok(0) => break,
                        Ok(length) if length == 1024 * 1024 && !line.ends_with('\n') => {
                            let _ =
                                sender.send(Err("Codex app-server response line is too large."));
                            break;
                        }
                        Ok(_) => {
                            if sender.send(Ok(line)).is_err() {
                                break;
                            }
                        }
                        Err(_) => {
                            let _ = sender.send(Err("Could not read from Codex app-server."));
                            break;
                        }
                    }
                }
            })
            .map_err(|_| QueryError {
                status: "unavailable".into(),
                detail: "Could not start Codex app-server reader.".into(),
            })?;

        let initialize = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "clientInfo": { "name": "burnout", "version": "0.1.0" } }
        });
        if stdin
            .write_all(format!("{initialize}\n").as_bytes())
            .is_err()
        {
            return Err(QueryError {
                status: "offline".into(),
                detail: "Could not write to Codex app-server.".into(),
            });
        }
        let initialized = receive_response(&receiver, 1, deadline)?;
        if let Some(error) = initialized.get("error") {
            return Err(rpc_error(error));
        }
        if initialized.get("result").is_none() {
            return Err(QueryError {
                status: "unavailable".into(),
                detail: "Codex app-server did not acknowledge initialization.".into(),
            });
        }

        let initialized_notification = json!({ "jsonrpc": "2.0", "method": "initialized" });
        let read_limits = json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "account/rateLimits/read"
        });
        if stdin
            .write_all(format!("{initialized_notification}\n{read_limits}\n").as_bytes())
            .is_err()
        {
            return Err(QueryError {
                status: "offline".into(),
                detail: "Could not write to Codex app-server.".into(),
            });
        }
        let response = receive_response(&receiver, 2, deadline)?;
        if let Some(error) = response.get("error") {
            return Err(rpc_error(error));
        }
        Ok(parse_rate_limits(
            response.get("result").cloned().unwrap_or(Value::Null),
        ))
    })();
    let _ = child.kill();
    let _ = child.wait();
    result
}

fn receive_response(
    receiver: &std::sync::mpsc::Receiver<Result<String, &'static str>>,
    id: i64,
    deadline: Instant,
) -> Result<Value, QueryError> {
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            return Err(QueryError {
                status: "timeout".into(),
                detail: "Codex app-server did not return account/rateLimits/read in time.".into(),
            });
        }
        match receiver.recv_timeout(remaining) {
            Ok(Ok(line)) => {
                let Ok(value) = serde_json::from_str::<Value>(line.trim()) else {
                    continue;
                };
                if value.get("id").and_then(Value::as_i64) == Some(id) {
                    return Ok(value);
                }
            }
            Ok(Err(detail)) => {
                return Err(QueryError {
                    status: "offline".into(),
                    detail: detail.into(),
                });
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                return Err(QueryError {
                    status: "timeout".into(),
                    detail: "Codex app-server did not return account/rateLimits/read in time."
                        .into(),
                });
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                return Err(QueryError {
                    status: "offline".into(),
                    detail: "Codex app-server closed before returning account rate limits.".into(),
                });
            }
        }
    }
}

fn rpc_error(error: &Value) -> QueryError {
    let auth = error
        .get("message")
        .and_then(Value::as_str)
        .is_some_and(|message| message.to_ascii_lowercase().contains("auth"));
    QueryError {
        status: if auth { "auth" } else { "unavailable" }.into(),
        detail: if auth {
            "Codex account authentication is required.".into()
        } else {
            "Codex app-server returned an account rate-limit error.".into()
        },
    }
}

fn find_codex() -> Option<String> {
    let names = if cfg!(windows) {
        ["codex.exe", "codex"]
    } else {
        ["codex", "codex"]
    };
    for name in names {
        if let Ok(output) = Command::new(if cfg!(windows) { "where" } else { "which" })
            .arg(name)
            .output()
        {
            if output.status.success() {
                for path in String::from_utf8_lossy(&output.stdout).lines() {
                    let path = path.trim();
                    if path.is_empty() {
                        continue;
                    }
                    if cfg!(windows) {
                        if is_windows_executable(std::path::Path::new(path)) {
                            return Some(path.to_owned());
                        }
                        if let Some(native) = native_codex_paths_from_shim(std::path::Path::new(
                            path,
                        ))
                        .and_then(|candidates| {
                            candidates.into_iter().find(|candidate| candidate.is_file())
                        }) {
                            return Some(native.to_string_lossy().into_owned());
                        }
                    } else {
                        return Some(path.to_owned());
                    }
                }
            }
        }
    }
    None
}

fn is_windows_executable(path: &std::path::Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("exe"))
}

fn native_codex_paths_from_shim(shim: &std::path::Path) -> Option<Vec<std::path::PathBuf>> {
    if !shim
        .file_stem()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.eq_ignore_ascii_case("codex"))
    {
        return None;
    }
    let extension = shim.extension().and_then(|extension| extension.to_str());
    if extension.is_some_and(|extension| {
        !["bat", "cmd", "ps1"]
            .iter()
            .any(|script| extension.eq_ignore_ascii_case(script))
    }) {
        return None;
    }
    let modules = shim.parent()?.join("node_modules");
    Some(vec![
        modules.join("@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
        modules.join("@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/codex/codex.exe"),
        modules.join("@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
        modules.join("@openai/codex/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
        modules.join("@openai/codex/vendor/x86_64-pc-windows-msvc/codex/codex.exe"),
        modules.join("@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/codex/codex.exe"),
    ])
}

pub fn parse_rate_limits(value: Value) -> QuotaSnapshot {
    let root = value
        .get("rateLimitsByLimitId")
        .and_then(Value::as_object)
        .and_then(|buckets| buckets.get("codex"))
        .or_else(|| value.get("rateLimits"))
        .cloned()
        .unwrap_or(value);
    let primary = window(
        &root,
        &["primary", "rateLimit", "fiveHour", "primaryWindow"],
    );
    let secondary = window(
        &root,
        &["secondary", "weekly", "weekWindow", "secondaryWindow"],
    );
    let plan = root
        .get("planType")
        .or_else(|| root.get("plan"))
        .or_else(|| root.get("accountPlan"))
        .and_then(Value::as_str)
        .map(ToOwned::to_owned);
    if primary.0.is_none() && primary.1.is_none() && secondary.0.is_none() && plan.is_none() {
        return QuotaSnapshot::unavailable(
            "unsupported",
            "Codex returned an unrecognized quota payload. No fallback from token estimates is shown.",
        );
    }
    QuotaSnapshot {
        status: "ok".into(),
        detail: "Account quota from Codex app-server. This can include usage outside monitored projects.".into(),
        plan,
        primary_used_percent: primary.0,
        primary_resets_at: primary.1,
        secondary_used_percent: secondary.0,
        captured_at_ms: now_ms(),
    }
}

fn window(root: &Value, keys: &[&str]) -> (Option<f64>, Option<String>) {
    for key in keys {
        if let Some(node) = root.get(*key) {
            let percent = node
                .get("usedPercent")
                .or_else(|| node.get("used_percent"))
                .and_then(Value::as_f64)
                .or_else(|| {
                    node.get("usedPercent")
                        .and_then(Value::as_i64)
                        .map(|value| value as f64)
                });
            let resets = node
                .get("resetsAt")
                .or_else(|| node.get("resets_at"))
                .and_then(|value| {
                    value
                        .as_str()
                        .map(ToOwned::to_owned)
                        .or_else(|| value.as_i64().and_then(format_reset_time))
                });
            if percent.is_some() || resets.is_some() {
                return (percent, resets);
            }
        }
    }
    (None, None)
}

fn format_reset_time(timestamp: i64) -> Option<String> {
    const MIN_SUPPORTED: i64 = -62_167_219_200;
    const MAX_SUPPORTED: i64 = 253_402_300_799;
    if !(MIN_SUPPORTED..=MAX_SUPPORTED).contains(&timestamp) {
        return None;
    }
    let day_seconds = timestamp.rem_euclid(86_400);
    let z = timestamp.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_part = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_part + 2) / 5 + 1;
    let month = month_part + if month_part < 10 { 3 } else { -9 };
    year += i64::from(month <= 2);
    Some(format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        day_seconds / 3_600,
        day_seconds % 3_600 / 60,
        day_seconds % 60
    ))
}

fn now_ms() -> i64 {
    i64::try_from(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn silent_app_server_times_out() {
        let started = Instant::now();
        let result = query_fake_app_server("silent", Duration::from_millis(100));
        assert_eq!(result.unwrap_err().status, "timeout");
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn noisy_app_server_cannot_starve_deadline() {
        let started = Instant::now();
        let error = query_fake_app_server("noisy", Duration::from_millis(150)).unwrap_err();
        assert_eq!(error.status, "timeout");
        assert!(started.elapsed() < Duration::from_secs(1));
    }

    #[test]
    fn app_server_initializes_and_returns_multiple_buckets() {
        let snapshot = query_fake_app_server("supported", Duration::from_secs(1)).unwrap();
        assert_eq!(snapshot.status, "ok");
        assert_eq!(snapshot.primary_used_percent, Some(41.5));
        assert_eq!(snapshot.secondary_used_percent, Some(70.0));
    }

    #[test]
    fn app_server_unsupported_response_stays_unknown() {
        let snapshot = query_fake_app_server("unsupported", Duration::from_secs(1)).unwrap();
        assert_eq!(snapshot.status, "unsupported");
        assert!(snapshot.primary_used_percent.is_none());
        assert!(snapshot.secondary_used_percent.is_none());
    }

    #[test]
    fn app_server_auth_error_is_reported() {
        let error = query_fake_app_server("auth", Duration::from_secs(4)).unwrap_err();
        assert_eq!(error.status, "auth");
        assert_eq!(error.detail, "Codex account authentication is required.");
    }

    #[test]
    fn initialization_error_stops_protocol_and_hides_server_text() {
        let error = query_fake_app_server("initialize_error", Duration::from_secs(1)).unwrap_err();
        assert_eq!(error.status, "auth");
        assert!(!error.detail.contains("private server detail"));
    }

    #[test]
    fn non_auth_rpc_error_is_unavailable_and_hides_server_text() {
        let error = query_fake_app_server("rpc_error", Duration::from_secs(1)).unwrap_err();
        assert_eq!(error.status, "unavailable");
        assert!(!error.detail.contains("private server detail"));
    }

    #[test]
    fn malformed_response_and_eof_are_offline() {
        for mode in ["malformed", "eof"] {
            let error = query_fake_app_server(mode, Duration::from_secs(1)).unwrap_err();
            assert_eq!(error.status, "offline");
        }
    }

    #[test]
    fn windows_discovery_accepts_only_native_executables() {
        assert!(is_windows_executable(std::path::Path::new("codex.exe")));
        assert!(!is_windows_executable(std::path::Path::new("codex")));
        assert!(!is_windows_executable(std::path::Path::new("codex.cmd")));
        assert!(!is_windows_executable(std::path::Path::new("codex.bat")));
        assert!(!is_windows_executable(std::path::Path::new("codex.ps1")));
    }

    #[test]
    fn npm_shim_resolves_all_supported_native_layouts() {
        let shim = std::path::Path::new("npm").join("codex.cmd");
        let modules = std::path::Path::new("npm").join("node_modules");
        assert_eq!(
            native_codex_paths_from_shim(&shim),
            Some(vec![
                modules.join("@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
                modules.join("@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/codex/codex.exe"),
                modules.join("@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
                modules.join("@openai/codex/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
                modules.join("@openai/codex/vendor/x86_64-pc-windows-msvc/codex/codex.exe"),
                modules.join("@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/codex/codex.exe"),
            ])
        );
        assert_eq!(
            native_codex_paths_from_shim(std::path::Path::new("npm/other.cmd")),
            None
        );
        assert_eq!(
            native_codex_paths_from_shim(std::path::Path::new("npm/codex")),
            Some(vec![
                modules.join("@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
                modules.join("@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/codex/codex.exe"),
                modules.join("@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
                modules.join("@openai/codex/vendor/x86_64-pc-windows-msvc/bin/codex.exe"),
                modules.join("@openai/codex/vendor/x86_64-pc-windows-msvc/codex/codex.exe"),
                modules.join("@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/codex/codex.exe"),
            ])
        );
    }

    fn query_fake_app_server(mode: &str, timeout: Duration) -> Result<QuotaSnapshot, QueryError> {
        let executable = std::env::current_exe().unwrap();
        let mut command = Command::new(executable);
        command
            .args(["--exact", "quota::tests::fake_app_server", "--nocapture"])
            .env("QUOTA_FAKE_MODE", mode);
        query_app_server_with_timeout(command, timeout)
    }

    #[test]
    fn fake_app_server() {
        let Ok(mode) = std::env::var("QUOTA_FAKE_MODE") else {
            return;
        };
        if mode == "silent" {
            std::thread::sleep(Duration::from_secs(2));
            return;
        }
        if mode == "noisy" {
            let deadline = Instant::now() + Duration::from_millis(250);
            let line = json!({
                "jsonrpc": "2.0",
                "method": "noise",
                "params": { "padding": "x".repeat(32 * 1024) }
            })
            .to_string();
            let stdout = std::io::stdout();
            let mut output = stdout.lock();
            while Instant::now() < deadline {
                output.write_all(line.as_bytes()).unwrap();
                output.write_all(b"\n").unwrap();
            }
            return;
        }

        let mut requests = std::io::stdin().lock().lines();
        let initialize: Value = serde_json::from_str(&requests.next().unwrap().unwrap()).unwrap();
        assert_eq!(initialize["method"], "initialize");
        if mode == "initialize_error" {
            println!(
                "{}",
                json!({ "jsonrpc": "2.0", "id": 1, "error": {
                    "code": -32600,
                    "message": "private server detail: authentication required"
                }})
            );
            return;
        }
        println!("{}", json!({ "jsonrpc": "2.0", "id": 1, "result": {} }));
        let initialized: Value = serde_json::from_str(&requests.next().unwrap().unwrap()).unwrap();
        assert_eq!(initialized["method"], "initialized");
        let read_limits: Value = serde_json::from_str(&requests.next().unwrap().unwrap()).unwrap();
        assert_eq!(read_limits["method"], "account/rateLimits/read");
        assert!(read_limits.get("params").is_none());

        match mode.as_str() {
            "supported" => println!(
                "{}",
                json!({ "jsonrpc": "2.0", "id": 2, "result": {
                    "rateLimits": { "primary": { "usedPercent": 20 } },
                    "rateLimitsByLimitId": {
                        "codex": {
                            "primary": { "usedPercent": 41.5 },
                            "secondary": { "usedPercent": 70 }
                        },
                        "codex_other": { "primary": { "usedPercent": 99 } }
                    }
                }})
            ),
            "unsupported" => println!(
                "{}",
                json!({ "jsonrpc": "2.0", "id": 2, "result": {
                    "rateLimitsByLimitId": { "codex_other": { "usedPercent": 42 } }
                }})
            ),
            "auth" => println!(
                "{}",
                json!({ "jsonrpc": "2.0", "id": 2, "error": {
                    "code": -32600,
                    "message": "account authentication required"
                }})
            ),
            "rpc_error" => println!(
                "{}",
                json!({ "jsonrpc": "2.0", "id": 2, "error": {
                    "code": -32603,
                    "message": "private server detail"
                }})
            ),
            "malformed" => println!("not json"),
            "eof" => {}
            _ => panic!("unknown fake server mode"),
        }
    }

    #[test]
    fn parses_primary_window_and_leaves_missing_fields_unset() {
        let snapshot = parse_rate_limits(json!({
            "rateLimits": {
                "primary": { "usedPercent": 41.5, "resetsAt": "2026-12-01T00:00:00Z" },
                "planType": "plus"
            }
        }));
        assert_eq!(snapshot.status, "ok");
        assert_eq!(snapshot.plan.as_deref(), Some("plus"));
        assert_eq!(snapshot.primary_used_percent, Some(41.5));
        assert_eq!(snapshot.secondary_used_percent, None);
    }

    #[test]
    fn empty_payload_is_unsupported_not_zero() {
        let snapshot = parse_rate_limits(json!({}));
        assert_eq!(snapshot.status, "unsupported");
        assert!(snapshot.primary_used_percent.is_none());
    }

    #[test]
    fn numeric_reset_time_is_shown_as_utc() {
        let seconds = parse_rate_limits(json!({
            "rateLimits": { "primary": { "usedPercent": 10, "resetsAt": 1_700_000_000 } }
        }));
        assert_eq!(
            seconds.primary_resets_at.as_deref(),
            Some("2023-11-14T22:13:20Z")
        );
        let out_of_range = parse_rate_limits(json!({
            "rateLimits": { "primary": { "usedPercent": 10, "resetsAt": 1_700_000_000_000_i64 } }
        }));
        assert_eq!(out_of_range.primary_resets_at, None);
        assert_eq!(format_reset_time(i64::MIN), None);
        assert_eq!(format_reset_time(i64::MAX), None);
        assert_eq!(
            format_reset_time(-62_167_219_200).as_deref(),
            Some("0000-01-01T00:00:00Z")
        );
        assert_eq!(
            format_reset_time(253_402_300_799).as_deref(),
            Some("9999-12-31T23:59:59Z")
        );
    }

    #[test]
    fn reset_only_response_remains_supported() {
        let snapshot = parse_rate_limits(json!({
            "rateLimits": { "primary": { "resetsAt": 1_700_000_000 } }
        }));
        assert_eq!(snapshot.status, "ok");
        assert_eq!(snapshot.primary_used_percent, None);
        assert_eq!(
            snapshot.primary_resets_at.as_deref(),
            Some("2023-11-14T22:13:20Z")
        );
    }

    #[test]
    fn secondary_reset_only_response_is_unsupported() {
        let snapshot = parse_rate_limits(json!({
            "rateLimits": { "secondary": { "resetsAt": 1_700_000_000 } }
        }));
        assert_eq!(snapshot.status, "unsupported");
        assert_eq!(snapshot.secondary_used_percent, None);
        assert_eq!(snapshot.primary_used_percent, None);
    }

    #[test]
    fn failed_refresh_keeps_last_successful_quota_as_stale() {
        let previous = QuotaSnapshot {
            status: "ok".into(),
            detail: "previous".into(),
            plan: Some("plus".into()),
            primary_used_percent: Some(41.5),
            primary_resets_at: Some("2023-11-14T22:13:20Z".into()),
            secondary_used_percent: Some(7.0),
            captured_at_ms: 10,
        };
        let failed = QuotaSnapshot::unavailable("timeout", "timed out");
        let stale = with_last_success(Some(previous), failed);
        assert_eq!(stale.status, "stale");
        assert_eq!(stale.primary_used_percent, Some(41.5));
        assert_eq!(stale.secondary_used_percent, Some(7.0));
        assert_eq!(stale.captured_at_ms, 10);
        assert!(stale.detail.contains("timeout"));

        let first_failure = QuotaSnapshot::unavailable("offline", "offline");
        assert_eq!(
            with_last_success(None, first_failure.clone()).status,
            "offline"
        );
    }

    #[test]
    fn auth_clears_last_success_before_offline_refresh() {
        let previous = QuotaSnapshot {
            status: "ok".into(),
            detail: "previous".into(),
            plan: None,
            primary_used_percent: Some(41.5),
            primary_resets_at: None,
            secondary_used_percent: None,
            captured_at_ms: 10,
        };
        let mut cache = None;
        assert_eq!(update_last_success(&mut cache, previous).status, "ok");
        let auth = QuotaSnapshot::unavailable("auth", "sign-in required");
        assert_eq!(update_last_success(&mut cache, auth).status, "auth");
        assert!(cache.is_none());
        let offline = QuotaSnapshot::unavailable("offline", "offline");
        assert_eq!(update_last_success(&mut cache, offline).status, "offline");
    }

    #[test]
    fn expired_deadline_does_not_start_the_app_server() {
        let started = Instant::now();
        let error = query_fake_app_server("silent", Duration::ZERO).unwrap_err();
        assert_eq!(error.status, "timeout");
        assert!(started.elapsed() < Duration::from_millis(250));
    }
}
