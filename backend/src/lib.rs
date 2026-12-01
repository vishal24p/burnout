mod dashboard;
mod monitor;
mod pricing;
mod quota;
mod store;

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .setup(|app| monitor::install(app.handle()))
        .invoke_handler(tauri::generate_handler![
            monitor::list_detected_projects,
            monitor::set_project_monitoring,
            monitor::get_overview,
            monitor::get_sessions,
            monitor::get_dashboard,
            monitor::get_dashboard_range,
            monitor::refresh_quota,
            monitor::get_setting,
            monitor::set_setting,
            monitor::get_autostart_enabled,
            monitor::set_autostart_enabled,
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Burnout");
    app.run(|app, event| {
        if matches!(event, tauri::RunEvent::Exit) {
            monitor::stop_background_monitor(app);
        }
    });
}
