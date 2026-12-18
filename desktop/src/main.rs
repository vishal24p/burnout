#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use burnout::{Index, Preferences, Snapshot};
use serde::Serialize;
use std::{path::PathBuf, sync::Mutex};
use tauri::{AppHandle, Manager, State};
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
    source_available: bool,
    usage: Snapshot,
}

fn root(prefs: &Preferences, state: &AppState) -> PathBuf {
    prefs
        .codex_home
        .clone()
        .unwrap_or_else(|| state.default_source.clone())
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
            source_available: source.join("sessions").is_dir()
                || source.join("archived_sessions").is_dir(),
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
async fn change(app: AppHandle, op: String, path: Option<String>) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state: State<AppState> = app.state();
        let selected = if op == "choose" {
            let Some(folder) = app
                .dialog()
                .file()
                .set_title("Select the Codex home folder")
                .blocking_pick_folder()
            else {
                return Ok(());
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
                prefs.setup = true;
                prefs.paused = false;
            }
            "skip" => {
                prefs.setup = true;
                prefs.paused = true;
            }
            "pause" => prefs.paused = true,
            "resume" => prefs.paused = false,
            "choose" => {
                let folder = selected.ok_or("No folder selected")?;
                if !folder.join("sessions").is_dir() && !folder.join("archived_sessions").is_dir() {
                    return Err(
                        "Select the Codex home folder that contains sessions or archived_sessions."
                            .into(),
                    );
                }
                prefs.codex_home = Some(folder);
            }
            "approve" | "ignore" => {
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
            "forget" => {
                let mut readable = prefs.clone();
                readable.paused = false;
                index
                    .scan(&root(saved, &state), &readable)
                    .map_err(|e| e.to_string())?;
                index.forget(&mut prefs);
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
                return Ok(());
            }
            _ => return Err("Unsupported action".into()),
        }
        prefs.save(&state.path).map_err(|e| e.to_string())?;
        if prefs.codex_home != saved.codex_home {
            *index = Index::default();
        }
        *saved = prefs;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let path = app.path().app_local_data_dir()?.join("preferences.json");
            let default_source = std::env::var_os("CODEX_HOME")
                .map(PathBuf::from)
                .unwrap_or(app.path().home_dir()?.join(".codex"));
            let prefs = Preferences::load(&path)?;
            app.manage(AppState {
                path,
                default_source,
                engine: Mutex::new((prefs, Index::default())),
            });
            let show =
                tauri::menu::MenuItem::with_id(app, "show", "Open Burnout", true, None::<&str>)?;
            let quit =
                tauri::menu::MenuItem::with_id(app, "quit", "Quit Burnout", true, None::<&str>)?;
            let menu = tauri::menu::Menu::with_items(app, &[&show, &quit])?;
            let mut tray = tauri::tray::TrayIconBuilder::new()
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
                "quit" => app.exit(0),
                _ => {}
            })
            .build(app)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![snapshot, change])
        .run(tauri::generate_context!())
        .expect("Burnout could not start");
}
