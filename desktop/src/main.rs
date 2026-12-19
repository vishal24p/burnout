#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use burnout::{Index, Preferences, Snapshot};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{
    AppHandle, LogicalSize, Manager, PhysicalPosition, PhysicalSize, State, WebviewWindow,
};

mod limits;
mod notifications;
mod ram;
mod ram_sample;
mod startup_bounds;
use tauri_plugin_dialog::DialogExt;

struct AppState {
    path: PathBuf,
    default_source: PathBuf,
    engine: Mutex<(Preferences, Index)>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct View {
    setup: bool,
    paused: bool,
    start_with_windows: bool,
    keep_in_tray: bool,
    notifications_enabled: bool,
    auto_track_projects: bool,
    source_available: bool,
    approved: Vec<String>,
    ignored: Vec<String>,
    stopped: Vec<String>,
    usage: Snapshot,
}

fn root(prefs: &Preferences, state: &AppState) -> PathBuf {
    prefs
        .codex_home
        .clone()
        .unwrap_or_else(|| state.default_source.clone())
}

fn source_available(source: &Path) -> bool {
    ["sessions", "archived_sessions"]
        .iter()
        .any(|name| source.join(name).read_dir().is_ok())
}

#[tauri::command]
async fn account_limits(app: AppHandle) -> Result<limits::Limits, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let source = {
            let guard = state.engine.lock().map_err(|_| "Settings unavailable")?;
            root(&guard.0, &state)
        };
        if !source_available(&source) || source.to_string_lossy().starts_with("\\\\") {
            return Err("Selected local Codex source is unavailable".into());
        }
        let result = limits::read(&source)?;
        let guard = state.engine.lock().map_err(|_| "Settings unavailable")?;
        if root(&guard.0, &state) != source {
            return Err("Codex source changed; retry".into());
        }
        Ok(result)
    })
    .await
    .map_err(|_| "Usage limits unavailable".to_string())?
}

#[tauri::command]
async fn snapshot(app: AppHandle) -> Result<View, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
        let (prefs, index) = &mut *guard;
        let source = root(prefs, &state);
        Ok(View {
            setup: prefs.setup,
            paused: prefs.paused,
            start_with_windows: prefs.start_with_windows,
            keep_in_tray: prefs.keep_in_tray,
            notifications_enabled: prefs.notifications_enabled,
            auto_track_projects: prefs.auto_track_projects,
            source_available: source_available(&source),
            approved: prefs.approved.iter().cloned().collect(),
            ignored: prefs.ignored.iter().cloned().collect(),
            stopped: prefs.stopped.keys().cloned().collect(),
            usage: {
                let mut permitted = prefs.clone();
                permitted.paused |= !permitted.setup;
                index.scan(&source, &permitted).map_err(|e| e.to_string())?
            },
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn profile_name(app: AppHandle, name: Option<String>) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
        let saved = &mut guard.0;
        if let Some(name) = name {
            if saved.display_name.as_deref() != Some(name.trim()) {
                let mut prefs = saved.clone();
                prefs.set_display_name(&name).map_err(|e| e.to_string())?;
                prefs.save(&state.path).map_err(|e| e.to_string())?;
                *saved = prefs;
            }
        }
        Ok(saved.display_name.clone())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn project_folder_available(app: AppHandle, path: String) -> Option<bool> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        {
            let guard = state.engine.lock().ok()?;
            if !guard.0.stopped.contains_key(&path) && !guard.1.has_project(&path) {
                return None;
            }
        }
        let path = PathBuf::from(path);
        if !path.is_absolute() || path.to_string_lossy().starts_with(r"\\") {
            return None;
        }
        match std::fs::metadata(path) {
            Ok(meta) => Some(meta.is_dir()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Some(false),
            Err(_) => None,
        }
    })
    .await
    .ok()
    .flatten()
}

#[tauri::command]
fn quit_burnout(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
async fn change(app: AppHandle, op: String, path: Option<String>) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state: State<AppState> = app.state();
        let selected = if op == "choose" {
            let Some(folder) = app
                .dialog()
                .file()
                .set_title("Select the Codex home folder")
                .blocking_pick_folder()
            else {
                return Ok(false);
            };
            Some(folder.into_path().map_err(|e| e.to_string())?)
        } else {
            None
        };
        let mut guard = state.engine.lock().map_err(|e| e.to_string())?;
        let (saved, index) = &mut *guard;
        let mut prefs = saved.clone();
        match op.as_str() {
            "start" => {
                if !source_available(&root(&prefs, &state)) {
                    return Err("Select an available Codex home before starting monitoring.".into());
                }
                prefs.setup = true;
                prefs.paused = false;
                prefs.paused_usage = None;
            }
            "skip" => {
                prefs.setup = true;
                prefs.paused = true;
            }
            "auto-track-on" => prefs.auto_track_projects = true,
            "auto-track-off" => prefs.auto_track_projects = false,
            "notifications_on" => prefs.notifications_enabled = true,
            "notifications_off" => prefs.notifications_enabled = false,
            "tray_on" => prefs.keep_in_tray = true,
            "tray_off" => prefs.keep_in_tray = false,
            "startup_on" | "startup_off" => {
                let enabled = op == "startup_on";
                set_startup(enabled)?;
                prefs.start_with_windows = enabled;
            }
            "pause" => {
                if !saved.paused {
                    let usage = index.scan(&root(saved, &state), saved).map_err(|e| e.to_string())?;
                    if usage.errors != 0 {
                        return Err("Could not save a complete snapshot before pausing.".into());
                    }
                    prefs.paused_usage = Some(usage.projects);
                }
                prefs.paused = true;
            }
            "resume" => {
                if !source_available(&root(&prefs, &state)) {
                    return Err("Reconnect the selected Codex source before resuming monitoring.".into());
                }
                prefs.paused = false;
                prefs.paused_usage = None;
            }
            "choose" => {
                let folder = selected.ok_or("No folder selected")?;
                if !source_available(&folder) {
                    return Err(
                        "Select the Codex home folder that contains sessions or archived_sessions."
                            .into(),
                    );
                }
                prefs.codex_home = Some(folder);
                if prefs.codex_home != saved.codex_home {
                    prefs.paused_usage = None;
                }
            }
            "approve" | "ignore" => {
                if !saved.setup {
                    return Err("Finish setting up Burnout first.".into());
                }
                let project = path.ok_or("Project required")?;
                let data = index
                    .scan(&root(saved, &state), saved)
                    .map_err(|e| e.to_string())?;
                if !data.pending.contains(&project) {
                    return Err("Project is not awaiting approval".into());
                }
                if op == "approve" {
                    prefs.approved.insert(project);
                } else {
                    prefs.ignored.insert(project);
                }
            }
            "stop-project" | "allow-project" => {
                if !saved.setup { return Err("Finish setting up Burnout first.".into()); }
                let project = path.ok_or("Project required")?;
                if op == "stop-project" {
                    let data = index.scan(&root(saved, &state), saved).map_err(|e| e.to_string())?;
                    if data.errors != 0 {
                        return Err("Could not verify all session files. Monitoring permission was not changed.".into());
                    }
                    let sessions = data.projects.get(&project).cloned()
                        .or_else(|| saved.approved.contains(&project).then(Vec::new))
                        .ok_or("Project is not being monitored")?;
                    prefs.approved.remove(&project);
                    prefs.stopped.insert(project, sessions);
                } else {
                    let stopped = prefs.stopped.remove(&project).is_some();
                    let ignored = prefs.ignored.remove(&project);
                    if !ignored && !stopped { return Err("Project is not stopped or ignored".into()); }
                    prefs.approved.insert(project);
                }
            }
            "forget" => {
                if !saved.setup {
                    return Err("Finish setting up Burnout first.".into());
                }
                let source = root(saved, &state);
                if !source_available(&source) {
                    return Err("Reconnect the selected Codex home before clearing history.".into());
                }
                let mut readable = prefs.clone();
                readable.paused = false;
                let data = index.scan(&source, &readable).map_err(|e| e.to_string())?;
                if data.errors != 0 {
                    return Err(
                        "Burnout could not check all session files. History was not cleared."
                            .into(),
                    );
                }
                index.record_forgotten(&mut prefs);
            }
            "open" => {
                let folder = state.path.parent().ok_or("Settings folder unavailable")?;
                std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
                let shell = if cfg!(target_os = "windows") {
                    "explorer.exe"
                } else if cfg!(target_os = "macos") {
                    "open"
                } else {
                    "xdg-open"
                };
                std::process::Command::new(shell)
                    .arg(folder)
                    .spawn()
                    .map_err(|e| e.to_string())?;
                return Ok(true);
            }
            _ => return Err("Unsupported action".into()),
        }
        if let Err(error) = prefs.save(&state.path) {
            if op == "startup_on" || op == "startup_off" {
                let _ = set_startup(saved.start_with_windows);
            }
            return Err(error.to_string());
        }
        if op == "forget" || prefs.codex_home != saved.codex_home {
            *index = Index::default();
        }
        *saved = prefs;
        Ok(true)
    })
    .await
    .map_err(|e| e.to_string())?
}

fn fit_startup_window(window: &WebviewWindow) -> tauri::Result<()> {
    let Some(monitor) = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())
    else {
        return Ok(());
    };
    let area = monitor.work_area();
    let scale = monitor.scale_factor();
    let (x, y, w, h) = startup_bounds::startup_bounds(
        area.position.x,
        area.position.y,
        area.size.width,
        area.size.height,
        scale,
        (1280, 800),
    );
    if w != 0 && h != 0 {
        window.set_min_size(Some(LogicalSize::new(
            820.0_f64.min(f64::from(w) / scale),
            480.0_f64.min(f64::from(h) / scale),
        )))?;
        window.set_size(PhysicalSize::new(w, h))?;
        window.set_position(PhysicalPosition::new(x, y))?;
    }
    Ok(())
}

fn set_startup(enabled: bool) -> Result<(), String> {
    let executable =
        std::env::current_exe().map_err(|_| "Cannot find the application executable")?;
    let mut cmd = std::process::Command::new("reg.exe");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let key = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run";
    if enabled {
        cmd.args(["add", key, "/v", "Burnout", "/t", "REG_SZ", "/d"])
            .arg(format!("\"{}\"", executable.display()))
            .arg("/f");
    } else {
        cmd.args(["delete", key, "/v", "Burnout", "/f"]);
    }
    let output = cmd
        .output()
        .map_err(|_| "Could not update Windows startup")?;
    if output.status.success()
        || (!enabled && String::from_utf8_lossy(&output.stderr).contains("unable to find"))
    {
        Ok(())
    } else {
        Err("Could not update Windows startup".into())
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .setup(|app| {
            let path = app.path().app_local_data_dir()?.join("preferences.json");
            let default_source = match std::env::var_os("CODEX_HOME").filter(|v| !v.is_empty()) {
                Some(source) => PathBuf::from(source),
                None => app.path().home_dir()?.join(".codex"),
            };
            let prefs = Preferences::load(&path)?;
            app.manage(AppState {
                path,
                default_source,
                engine: Mutex::new((prefs, Index::default())),
            });
            let notification_app = app.handle().clone();
            std::thread::spawn(move || {
                let mut tracker = notifications::PendingNotifications::default();
                loop {
                    let state = notification_app.state::<AppState>();
                    let batch = if let Ok(mut guard) = state.engine.lock() {
                        let (prefs, index) = &mut *guard;
                        if prefs.setup && !prefs.paused && prefs.notifications_enabled {
                            let source = root(prefs, &state);
                            match index.scan(&source, prefs) {
                                Ok(snapshot) if snapshot.errors == 0 => {
                                    tracker.pending(true, &snapshot.pending)
                                }
                                _ => Vec::new(),
                            }
                        } else {
                            tracker.pending(false, &[])
                        }
                    } else {
                        Vec::new()
                    };
                    if !batch.is_empty()
                        && notifications::notify(&notification_app, batch.len()).is_ok()
                    {
                        tracker.delivered(batch);
                    }
                    std::thread::sleep(std::time::Duration::from_secs(20));
                }
            });
            if let Err(err) = (|| -> tauri::Result<()> {
                let show = tauri::menu::MenuItem::with_id(
                    app,
                    "show",
                    "Open Burnout",
                    true,
                    None::<&str>,
                )?;
                let quit = tauri::menu::MenuItem::with_id(
                    app,
                    "quit",
                    "Quit Burnout",
                    true,
                    None::<&str>,
                )?;
                let settings = tauri::menu::MenuItem::with_id(
                    app,
                    "settings",
                    "Settings",
                    true,
                    None::<&str>,
                )?;
                let monitoring = tauri::menu::MenuItem::with_id(
                    app,
                    "monitoring",
                    "Pause or resume monitoring",
                    true,
                    None::<&str>,
                )?;
                let menu =
                    tauri::menu::Menu::with_items(app, &[&show, &monitoring, &settings, &quit])?;
                let mut tray = tauri::tray::TrayIconBuilder::with_id("main")
                    .menu(&menu)
                    .tooltip("Burnout");
                if let Some(icon) = app.default_window_icon() {
                    tray = tray.icon(icon.clone());
                }
                tray.on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "settings" | "monitoring" => {
                        if let Some(w) = app.get_webview_window("main") {
                            let page = if event.id.as_ref() == "settings" {
                                "06"
                            } else {
                                "26"
                            };
                            let _ = w.eval(format!("location.assign('/index.html?screen={page}')"));
                            let _ = w.show();
                            let _ = w.set_focus();
                        }
                    }
                    "quit" => app.exit(0),
                    _ => {}
                })
                .build(app)?;
                Ok(())
            })() {
                eprintln!("Burnout started without a tray icon: {err}");
            }
            if let Some(window) = app.get_webview_window("main") {
                if let Err(err) = fit_startup_window(&window) {
                    eprintln!("Burnout could not fit the startup window: {err}");
                }
                window.show()?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<AppState>();
                let keep = state
                    .engine
                    .lock()
                    .map(|guard| guard.0.keep_in_tray)
                    .unwrap_or(false);
                if keep && window.app_handle().tray_by_id("main").is_some() {
                    api.prevent_close();
                    let _ = window.hide();
                } else {
                    window.app_handle().exit(0);
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            change,
            profile_name,
            account_limits,
            project_folder_available,
            quit_burnout,
            ram::ram_usage
        ])
        .run(tauri::generate_context!())
        .expect("Burnout could not start");
}
