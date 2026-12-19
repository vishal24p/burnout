use serde::Serialize;
use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

#[derive(Serialize)]
pub struct Window {
    used_percent: f64,
    window_minutes: Option<u64>,
    resets_at: Option<i64>,
}
#[derive(Serialize)]
pub struct Limits {
    plan: Option<String>,
    primary: Option<Window>,
    secondary: Option<Window>,
    checked_at: u64,
}

fn window(value: &Value) -> Option<Window> {
    let used_percent = value["usedPercent"].as_f64()?;
    if !(0.0..=100.0).contains(&used_percent) {
        return None;
    }
    Some(Window {
        used_percent,
        window_minutes: value["windowDurationMins"].as_u64(),
        resets_at: value["resetsAt"].as_i64(),
    })
}

fn executable() -> Option<PathBuf> {
    let paths = std::env::var_os("PATH")?;
    let names = std::env::split_paths(&paths).map(|p| p.join("codex.exe"));
    names.into_iter().find(|p| p.is_file()).or_else(|| {
        let root = PathBuf::from(std::env::var_os("APPDATA")?);
        let path = root.join("npm/node_modules/@openai/codex/node_modules/@openai/codex-win32-x64/vendor/x86_64-pc-windows-msvc/bin/codex.exe");
        path.is_file().then_some(path)
    })
}

pub fn read(home: &Path) -> Result<Limits, String> {
    let exe = executable().ok_or("Codex executable unavailable")?;
    let mut command = Command::new(exe);
    command
        .arg("app-server")
        .env("CODEX_HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command.spawn().map_err(|_| "Could not start Codex")?;
    let stdout = child.stdout.take().ok_or("Codex output unavailable")?;
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Ok(value) = serde_json::from_str::<Value>(&line) {
                if tx.send(value).is_err() {
                    break;
                }
            }
        }
    });
    let result = (|| {
        let mut input = child.stdin.take().ok_or("Codex input unavailable")?;
        let send = |input: &mut std::process::ChildStdin, value: Value| -> Result<(), String> {
            writeln!(input, "{value}").map_err(|_| "Codex request failed".to_string())
        };
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let response = |id: i64| -> Result<Value, String> {
            loop {
                let value = rx
                    .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))
                    .map_err(|_| "Codex usage request timed out".to_string())?;
                if value["id"].as_i64() == Some(id) {
                    return value
                        .get("result")
                        .cloned()
                        .ok_or("Codex usage unavailable".into());
                }
            }
        };
        send(
            &mut input,
            json!({"id":1,"method":"initialize","params":{"clientInfo":{"name":"burnout","version":"0.1"}}}),
        )?;
        response(1)?;
        send(&mut input, json!({"method":"initialized"}))?;
        send(
            &mut input,
            json!({"id":2,"method":"account/read","params":{"refreshToken":false}}),
        )?;
        let before = response(2)?;
        if before["account"].is_null() {
            return Err("Sign in to Codex to view usage limits".into());
        }
        if before["account"]["type"].as_str() != Some("chatgpt") {
            return Err("ChatGPT account usage limits are unavailable for this account".into());
        }
        send(
            &mut input,
            json!({"id":3,"method":"account/rateLimits/read"}),
        )?;
        let limits = response(3)?;
        send(
            &mut input,
            json!({"id":4,"method":"account/read","params":{"refreshToken":false}}),
        )?;
        let after = response(4)?;
        if before["account"] != after["account"] || before["userId"] != after["userId"] {
            return Err("Codex account changed; retry".into());
        }
        let data = &limits["rateLimits"];
        if data.is_null() {
            return Err("Usage limits unavailable".into());
        }
        if data["limitId"].as_str() != Some("codex") {
            return Err("ChatGPT Codex usage limits are unavailable for this provider".into());
        }
        Ok(Limits {
            plan: data["planType"]
                .as_str()
                .or_else(|| before["account"]["planType"].as_str())
                .map(str::to_owned),
            primary: window(&data["primary"]),
            secondary: window(&data["secondary"]),
            checked_at: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        })
    })();
    let _ = child.kill();
    let _ = child.wait();
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_reported_windows_without_guessing() {
        let value = json!({"usedPercent":25,"windowDurationMins":300,"resetsAt":123});
        let result = window(&value).unwrap();
        assert_eq!(result.used_percent, 25.0);
        assert_eq!(result.window_minutes, Some(300));
        assert_eq!(result.resets_at, Some(123));
        assert!(window(&json!({"usedPercent":101,"windowDurationMins":300})).is_none());
        assert!(window(&json!({"usedPercent":20})).unwrap().window_minutes.is_none());
    }
}
