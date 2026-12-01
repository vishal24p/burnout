use std::{
    collections::{HashMap, HashSet, VecDeque},
    fs::{self, File},
    io::{self, BufRead, BufReader, Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
    sync::{mpsc, Arc, Mutex},
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use notify::event::{AccessKind, AccessMode};
use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, State};
use telemetry::{parse_jsonl, Consent, Rollout, TokenUsage};

use crate::dashboard::{self, Dashboard};
use crate::quota::{self, QuotaSnapshot};
use crate::store::{Overview, ProjectRecord, SessionRecord, Store};

const REFRESH_INTERVAL: Duration = Duration::from_secs(10);
const WATCH_EVENT_COALESCE: Duration = Duration::from_millis(250);
// shortcut: 64 MiB for discovery metadata, raise if a validated session_meta line exceeds this.
const MAX_METADATA_INPUT_BYTES: u64 = 64 * 1024 * 1024;
const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;
const MAX_SOURCE_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Default)]
struct FileState {
    metadata: HashMap<PathBuf, CachedMetadata>,
    usage: HashMap<PathBuf, UsageVersion>,
    errors: HashMap<PathBuf, SourceError>,
    ambiguous_threads: HashSet<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct CachedMetadata {
    fingerprint: Fingerprint,
    project: String,
    rollout: Rollout,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct UsageVersion {
    fingerprint: Fingerprint,
    digest: String,
}

#[derive(Clone, Debug)]
struct SourceError {
    thread_id: Option<String>,
    is_directory: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct Fingerprint {
    length: u64,
    created_ns: u128,
    modified_ns: u128,
}

impl Fingerprint {
    fn from_file(file: &File) -> io::Result<Self> {
        let metadata = file.metadata()?;
        let modified_ns = metadata
            .modified()
            .unwrap_or(SystemTime::UNIX_EPOCH)
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let created_ns = metadata
            .created()
            .unwrap_or(SystemTime::UNIX_EPOCH)
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        Ok(Self {
            length: metadata.len(),
            created_ns,
            modified_ns,
        })
    }

    fn modified_ms(&self) -> i64 {
        i64::try_from(self.modified_ns / 1_000_000).unwrap_or(i64::MAX)
    }
}

pub struct AppState {
    store: Mutex<Store>,
    files: Mutex<FileState>,
    new_projects: Mutex<Vec<String>>,
    refresh: Mutex<Option<Instant>>,
    refresh_lock: Mutex<()>,
    codex_home: Option<PathBuf>,
}

impl AppState {
    fn new(store: Store) -> Self {
        Self::with_home(store, codex_home())
    }

    fn with_home(store: Store, codex_home: Option<PathBuf>) -> Self {
        Self {
            store: Mutex::new(store),
            files: Mutex::new(FileState::default()),
            new_projects: Mutex::new(Vec::new()),
            refresh: Mutex::new(None),
            refresh_lock: Mutex::new(()),
            codex_home: codex_home.map(|path| absolute_path(&path)),
        }
    }

    fn refresh(&self, force: bool) -> Result<(), String> {
        let _single_flight = self.refresh_lock.lock().map_err(lock_error)?;
        self.refresh_locked(force, None)
    }

    fn take_new_projects(&self) -> Vec<String> {
        self.new_projects
            .lock()
            .map(|mut projects| std::mem::take(&mut *projects))
            .unwrap_or_default()
    }

    fn restore_new_projects(&self, projects: Vec<String>) {
        if let Ok(mut pending) = self.new_projects.lock() {
            for project in projects {
                if !pending.contains(&project) {
                    pending.push(project);
                }
            }
        }
    }

    fn refresh_background(&self, stop: &Arc<AtomicBool>) -> Result<(), String> {
        loop {
            if cancelled(Some(stop.as_ref())) {
                return Ok(());
            }
            match self.refresh_lock.try_lock() {
                Ok(_single_flight) => return self.refresh_locked(true, Some(stop)),
                Err(std::sync::TryLockError::WouldBlock) => {
                    thread::sleep(Duration::from_millis(25));
                }
                Err(std::sync::TryLockError::Poisoned(error)) => return Err(lock_error(error)),
            }
        }
    }

    fn refresh_locked(&self, force: bool, stop: Option<&Arc<AtomicBool>>) -> Result<(), String> {
        let mut last_refresh = self.refresh.lock().map_err(lock_error)?;
        if !force && last_refresh.is_some_and(|last| last.elapsed() < REFRESH_INTERVAL) {
            return Ok(());
        }
        *last_refresh = Some(Instant::now());
        drop(last_refresh);
        let Some(home) = self.codex_home.clone().or_else(codex_home_path) else {
            return Ok(());
        };
        let ScanOutcome {
            files: paths,
            errors: directory_errors,
        } = rollout_files(&home, stop.map(Arc::as_ref));
        if cancelled(stop.map(Arc::as_ref)) {
            return Ok(());
        }
        let present: HashSet<PathBuf> = paths.iter().cloned().collect();
        let previous_snapshot_sources = self
            .store
            .lock()
            .map_err(lock_error)?
            .snapshot_sources()
            .map_err(|error| error.to_string())?;
        let missing_latest_digests: HashMap<String, String> = previous_snapshot_sources
            .iter()
            .filter_map(|(key, thread_id)| {
                let (path, digest) = source_details_from_key(key)?;
                (!present.contains(&path)
                    && !directory_errors
                        .iter()
                        .any(|directory| path.starts_with(directory)))
                .then(|| (thread_id.clone(), digest))
            })
            .collect();
        let mut successful_threads = HashSet::new();
        for path in paths {
            if cancelled(stop.map(Arc::as_ref)) {
                return Ok(());
            }
            match self.process_rollout(&path, stop, &missing_latest_digests) {
                Ok(()) => {
                    let mut files = self.files.lock().map_err(lock_error)?;
                    files.errors.remove(&path);
                    if let Some(thread_id) = files
                        .metadata
                        .get(&path)
                        .and_then(|metadata| metadata.rollout.thread_id.clone())
                    {
                        successful_threads.insert(thread_id);
                    }
                }
                Err(_) => {
                    if cancelled(stop.map(Arc::as_ref)) {
                        return Ok(());
                    }
                    let mut files = self.files.lock().map_err(lock_error)?;
                    let thread_id = files
                        .metadata
                        .get(&path)
                        .and_then(|metadata| metadata.rollout.thread_id.clone());
                    files.errors.insert(
                        path,
                        SourceError {
                            thread_id,
                            is_directory: false,
                        },
                    );
                }
            }
        }
        if cancelled(stop.map(Arc::as_ref)) {
            return Ok(());
        }
        let snapshot_sources = self
            .store
            .lock()
            .map_err(lock_error)?
            .snapshot_sources()
            .map_err(|error| error.to_string())?;
        let mut files = self.files.lock().map_err(lock_error)?;
        let known_paths: Vec<_> = files
            .metadata
            .iter()
            .map(|(path, meta)| (path.clone(), meta.rollout.thread_id.clone()))
            .collect();
        files
            .errors
            .retain(|path, error| !error.is_directory && present.contains(path));
        for (path, thread_id) in known_paths {
            if !present.contains(&path)
                && !thread_id
                    .as_ref()
                    .is_some_and(|thread_id| successful_threads.contains(thread_id))
                && !directory_errors
                    .iter()
                    .any(|directory| path.starts_with(directory))
            {
                files.errors.insert(
                    path,
                    SourceError {
                        thread_id,
                        is_directory: false,
                    },
                );
            }
        }
        for (key, thread_id) in snapshot_sources {
            let Some((path, digest)) = source_details_from_key(&key) else {
                continue;
            };
            let identical_source_present = files.usage.iter().any(|(candidate, version)| {
                present.contains(candidate)
                    && version.digest == digest
                    && files
                        .metadata
                        .get(candidate)
                        .and_then(|metadata| metadata.rollout.thread_id.as_deref())
                        == Some(thread_id.as_str())
            });
            if !present.contains(&path)
                && !identical_source_present
                && !directory_errors
                    .iter()
                    .any(|directory| path.starts_with(directory))
            {
                files.errors.insert(
                    path,
                    SourceError {
                        thread_id: Some(thread_id),
                        is_directory: false,
                    },
                );
            }
        }
        for directory in directory_errors {
            files.errors.insert(
                directory,
                SourceError {
                    thread_id: None,
                    is_directory: true,
                },
            );
        }
        let mut source_counts = HashMap::new();
        for path in &present {
            if let Some(thread_id) = files
                .metadata
                .get(path)
                .and_then(|metadata| metadata.rollout.thread_id.as_ref())
            {
                *source_counts.entry(thread_id.clone()).or_insert(0usize) += 1;
            }
        }
        files.ambiguous_threads = source_counts
            .into_iter()
            .filter_map(|(thread_id, count)| (count > 1).then_some(thread_id))
            .collect();
        Ok(())
    }

    fn process_rollout(
        &self,
        path: &Path,
        stop: Option<&Arc<AtomicBool>>,
        missing_latest_digests: &HashMap<String, String>,
    ) -> Result<(), String> {
        if cancelled(stop.map(Arc::as_ref)) {
            return Err("monitor stopped".into());
        }
        let mut file = open_stable_file(path).map_err(|error| error.to_string())?;
        let fingerprint = Fingerprint::from_file(&file).map_err(|error| error.to_string())?;
        let rollout = read_metadata_with_stop(&mut file, path, stop)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| "rollout metadata is missing or malformed".to_owned())?;
        if cancelled(stop.map(Arc::as_ref)) {
            return Err("monitor stopped".into());
        }
        if rollout.thread_id.is_none() {
            return Err("rollout thread ID is missing".into());
        }
        let Some(cwd) = rollout.cwd.as_deref() else {
            return Err("rollout working directory is missing".into());
        };
        let canonical_project = fs::canonicalize(cwd).map_err(|error| error.to_string())?;
        if !canonical_project.is_dir() {
            return Err("rollout working directory is not a directory".into());
        }
        let project = canonical_project.to_string_lossy().into_owned();
        let cached_metadata = CachedMetadata {
            fingerprint: fingerprint.clone(),
            project: project.clone(),
            rollout,
        };
        let metadata_changed =
            self.files.lock().map_err(lock_error)?.metadata.get(path) != Some(&cached_metadata);
        if cancelled(stop.map(Arc::as_ref)) {
            return Err("monitor stopped".into());
        }
        if metadata_changed {
            let store = self.store.lock().map_err(lock_error)?;
            if store
                .project_consent(&project)
                .map_err(|error| error.to_string())?
                .is_none()
            {
                let mut new_projects = self.new_projects.lock().map_err(lock_error)?;
                store
                    .set_project_consent(&project, Consent::MetadataOnly, now_ms())
                    .map_err(|error| error.to_string())?;
                if !new_projects.contains(&project) {
                    new_projects.push(project.clone());
                }
            }
            store
                .upsert_session(
                    &project,
                    &cached_metadata.rollout,
                    fingerprint.modified_ms(),
                )
                .map_err(|error| error.to_string())?;
            self.files
                .lock()
                .map_err(lock_error)?
                .metadata
                .insert(path.to_owned(), cached_metadata.clone());
        }
        if cancelled(stop.map(Arc::as_ref)) {
            return Err("monitor stopped".into());
        }
        let approved = self
            .store
            .lock()
            .map_err(lock_error)?
            .project_consent(&project)
            .map_err(|e| e.to_string())?
            == Some(Consent::UsageApproved);
        if cancelled(stop.map(Arc::as_ref)) {
            return Err("monitor stopped".into());
        }
        if !approved {
            return Ok(());
        }
        let digest = hash_source_with_stop(&mut file, stop).map_err(|error| error.to_string())?;
        if cancelled(stop.map(Arc::as_ref)) {
            return Err("monitor stopped".into());
        }
        if cached_metadata
            .rollout
            .thread_id
            .as_ref()
            .and_then(|thread_id| missing_latest_digests.get(thread_id))
            .is_some_and(|latest_digest| latest_digest != &digest)
        {
            return Err(
                "latest rollout source is missing; refusing to replace it with another source"
                    .into(),
            );
        }
        let version = UsageVersion {
            fingerprint: fingerprint.clone(),
            digest: digest.clone(),
        };
        if self.files.lock().map_err(lock_error)?.usage.get(path) == Some(&version) {
            return Ok(());
        }
        let mut usage =
            read_usage_with_stop(&mut file, path, stop).map_err(|error| error.to_string())?;
        if cancelled(stop.map(Arc::as_ref)) {
            return Err("monitor stopped".into());
        }
        let digest_after =
            hash_source_with_stop(&mut file, stop).map_err(|error| error.to_string())?;
        if digest != digest_after
            || usage.thread_id != cached_metadata.rollout.thread_id
            || usage.cwd != cached_metadata.rollout.cwd
        {
            return Err("rollout changed while being read".into());
        }
        if usage.usage == TokenUsage::default() {
            usage.incomplete = true;
        }
        if cancelled(stop.map(Arc::as_ref)) {
            return Err("monitor stopped".into());
        }
        let snapshot_key = format!("{}:{}", path.display(), digest);
        self.store
            .lock()
            .map_err(lock_error)?
            .ingest_snapshot(&project, &snapshot_key, &usage, now_ms())
            .map_err(|e| e.to_string())?;
        self.files
            .lock()
            .map_err(lock_error)?
            .usage
            .insert(path.to_owned(), version);
        Ok(())
    }

    fn set_monitoring(&self, project_path: &str, approved: bool) -> Result<(), String> {
        let _single_flight = self.refresh_lock.lock().map_err(lock_error)?;
        self.store
            .lock()
            .map_err(lock_error)?
            .set_project_consent(
                project_path,
                if approved {
                    Consent::UsageApproved
                } else {
                    Consent::MetadataOnly
                },
                now_ms(),
            )
            .map_err(|error| error.to_string())?;
        if approved {
            self.refresh_locked(true, None)?;
        }
        Ok(())
    }

    fn overview(&self) -> Result<Overview, String> {
        let mut overview = self
            .store
            .lock()
            .map_err(lock_error)?
            .overview()
            .map_err(|error| error.to_string())?;
        let files = self.files.lock().map_err(lock_error)?;
        let source_error_count = files.errors.len();
        let ambiguous_sources = !files.ambiguous_threads.is_empty();
        overview.source_error_count = source_error_count;
        if source_error_count > 0 || ambiguous_sources {
            overview.incomplete = true;
            if let Some(usage) = overview.usage.as_mut() {
                usage.incomplete = true;
            }
        }
        Ok(overview)
    }

    fn sessions(&self, project_path: Option<&str>) -> Result<Vec<SessionRecord>, String> {
        let mut sessions = self
            .store
            .lock()
            .map_err(lock_error)?
            .sessions(project_path)
            .map_err(|error| error.to_string())?;
        let files = self.files.lock().map_err(lock_error)?;
        let errors = files.errors.values().cloned().collect::<Vec<_>>();
        let ambiguous_threads = files.ambiguous_threads.clone();
        let unassociated_error = errors.iter().any(|error| error.thread_id.is_none());
        let failed_threads: HashSet<String> = errors
            .iter()
            .filter_map(|error| error.thread_id.clone())
            .collect();
        for session in &mut sessions {
            if unassociated_error
                || failed_threads.contains(&session.thread_id)
                || ambiguous_threads.contains(&session.thread_id)
            {
                session.incomplete = true;
                if let Some(usage) = session.usage.as_mut() {
                    usage.incomplete = true;
                }
            }
        }
        Ok(sessions)
    }

    fn has_codex_home(&self) -> bool {
        self.codex_home.as_deref().is_some_and(Path::is_dir) || codex_home().is_some()
    }
}

#[tauri::command]
pub fn list_detected_projects(
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<ProjectRecord>, String> {
    state.refresh(false)?;
    state
        .store
        .lock()
        .map_err(lock_error)?
        .list_projects()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn set_project_monitoring(
    project_path: String,
    approved: bool,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    state.set_monitoring(&project_path, approved)
}

#[tauri::command]
pub fn get_overview(state: State<'_, Arc<AppState>>) -> Result<Overview, String> {
    state.refresh(false)?;
    state.overview()
}

#[tauri::command]
pub fn get_sessions(
    project_path: Option<String>,
    state: State<'_, Arc<AppState>>,
) -> Result<Vec<SessionRecord>, String> {
    state.refresh(false)?;
    state.sessions(project_path.as_deref())
}

#[tauri::command]
pub fn get_dashboard(state: State<'_, Arc<AppState>>) -> Result<Dashboard, String> {
    state.refresh(false)?;
    let overview = state.overview()?;
    let projects = state
        .store
        .lock()
        .map_err(lock_error)?
        .list_projects()
        .map_err(|error| error.to_string())?;
    let sessions = state.sessions(None)?;
    Ok(dashboard::build(
        state.has_codex_home(),
        overview,
        projects,
        sessions,
    ))
}

#[tauri::command]
pub fn get_dashboard_range(
    range: String,
    state: State<'_, Arc<AppState>>,
) -> Result<Dashboard, String> {
    state.refresh(false)?;
    let overview = state.overview()?;
    let projects = state
        .store
        .lock()
        .map_err(lock_error)?
        .list_projects()
        .map_err(|error| error.to_string())?;
    let sessions = state.sessions(None)?;
    dashboard::build_range(
        state.has_codex_home(),
        overview,
        projects,
        sessions,
        &range,
        now_ms(),
    )
}

#[tauri::command]
pub async fn refresh_quota() -> QuotaSnapshot {
    run_quota_refresh(quota::refresh).await
}

async fn run_quota_refresh(
    refresh: impl FnOnce() -> QuotaSnapshot + Send + 'static,
) -> QuotaSnapshot {
    tauri::async_runtime::spawn_blocking(refresh)
        .await
        .unwrap_or_else(|_| QuotaSnapshot {
            status: "unavailable".into(),
            detail: "Quota refresh worker failed.".into(),
            plan: None,
            primary_used_percent: None,
            primary_resets_at: None,
            secondary_used_percent: None,
            captured_at_ms: now_ms(),
        })
}

#[tauri::command]
pub fn get_setting(key: String, state: State<'_, Arc<AppState>>) -> Result<Option<String>, String> {
    state
        .store
        .lock()
        .map_err(lock_error)?
        .setting(&key)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn set_setting(
    key: String,
    value: String,
    state: State<'_, Arc<AppState>>,
) -> Result<(), String> {
    state
        .store
        .lock()
        .map_err(lock_error)?
        .set_setting(&key, &value)
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "windows")]
#[tauri::command]
pub fn get_autostart_enabled(app: AppHandle) -> Result<bool, String> {
    current_user_autostart_enabled(&app.package_info().name)
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
pub fn get_autostart_enabled(_: AppHandle) -> Result<bool, String> {
    Err("Windows startup is only available in the Windows app.".into())
}

#[cfg(target_os = "windows")]
#[tauri::command]
pub fn set_autostart_enabled(enabled: bool, app: AppHandle) -> Result<bool, String> {
    let app_name = &app.package_info().name;
    if enabled {
        let executable = std::env::current_exe().map_err(|error| error.to_string())?;
        let command = quote_windows_executable(&executable);
        validate_windows_run_command(&command)?;
        autostart_registry_root()
            .create(RUN_KEY)
            .and_then(|key| key.set_string(app_name, command))
            .map_err(|error| error.to_string())?;
        enable_task_manager_startup(app_name)?;
    } else {
        remove_current_user_run_entry(app_name)?;
    }
    confirm_autostart_state(enabled, current_user_autostart_enabled(app_name)?)
}

#[cfg(not(target_os = "windows"))]
#[tauri::command]
pub fn set_autostart_enabled(_: bool, _: AppHandle) -> Result<bool, String> {
    Err("Windows startup is only available in the Windows app.".into())
}

fn confirm_autostart_state(requested: bool, actual: bool) -> Result<bool, String> {
    if actual == requested {
        Ok(actual)
    } else {
        Err(format!(
            "Windows startup did not {}.",
            if requested { "enable" } else { "disable" }
        ))
    }
}

#[cfg(target_os = "windows")]
const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(target_os = "windows")]
const STARTUP_APPROVED_KEY: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
#[cfg(target_os = "windows")]
const STARTUP_APPROVED_ENABLED: [u8; 12] = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
#[cfg(target_os = "windows")]
const ERROR_FILE_NOT_FOUND_HRESULT: u32 = 0x8007_0002;
#[cfg(target_os = "windows")]
const MAX_WINDOWS_RUN_COMMAND_UTF16_UNITS: usize = 260;

#[cfg(target_os = "windows")]
fn autostart_registry_root() -> &'static windows_registry::Key {
    windows_registry::CURRENT_USER
}

#[cfg(target_os = "windows")]
fn quote_windows_executable(path: &Path) -> String {
    format!("\"{}\"", path.display())
}

#[cfg(target_os = "windows")]
fn validate_windows_run_command(command: &str) -> Result<(), String> {
    if command.encode_utf16().count() > MAX_WINDOWS_RUN_COMMAND_UTF16_UNITS {
        Err("Windows startup command exceeds 260 UTF-16 code units.".into())
    } else {
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn is_file_not_found(error_code: u32) -> bool {
    error_code == ERROR_FILE_NOT_FOUND_HRESULT
}

#[cfg(target_os = "windows")]
fn current_user_autostart_enabled(app_name: &str) -> Result<bool, String> {
    let run_key = match autostart_registry_root().open(RUN_KEY) {
        Ok(key) => key,
        Err(error) if is_file_not_found(error.code().0 as u32) => return Ok(false),
        Err(error) => return Err(error.to_string()),
    };
    let expected =
        quote_windows_executable(&std::env::current_exe().map_err(|error| error.to_string())?);
    match run_key.get_string(app_name) {
        Ok(command) if run_command_matches(&command, &expected) => {
            startup_approved_for_current_user(app_name)
        }
        Ok(_) => Ok(false),
        Err(error) if is_file_not_found(error.code().0 as u32) => Ok(false),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(target_os = "windows")]
fn startup_approved_for_current_user(app_name: &str) -> Result<bool, String> {
    let key = match autostart_registry_root().open(STARTUP_APPROVED_KEY) {
        Ok(key) => key,
        Err(error) if is_file_not_found(error.code().0 as u32) => return Ok(true),
        Err(error) => return Err(error.to_string()),
    };
    match key.get_value(app_name) {
        Ok(value) => startup_approved(value.ty(), &value),
        Err(error) if is_file_not_found(error.code().0 as u32) => Ok(true),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(target_os = "windows")]
fn startup_approved(marker_type: windows_registry::Type, marker: &[u8]) -> Result<bool, String> {
    if marker_type != windows_registry::Type::Bytes || marker.len() != 12 {
        return Err("Windows startup approval marker is invalid.".into());
    }
    // Windows stores approval state in byte 0 and the disabled timestamp in bytes 4..12.
    match marker[0] & !0x08 {
        0x02 | 0x06 => Ok(true),
        0x03 | 0x07 => Ok(false),
        _ => Err("Windows startup approval marker has an unknown state.".into()),
    }
}

#[cfg(target_os = "windows")]
fn run_command_matches(registration: &str, current_command: &str) -> bool {
    registration == current_command
}

#[cfg(target_os = "windows")]
fn enable_task_manager_startup(app_name: &str) -> Result<(), String> {
    match autostart_registry_root()
        .options()
        .read()
        .write()
        .open(STARTUP_APPROVED_KEY)
    {
        Ok(key) => key
            .set_bytes(
                app_name,
                windows_registry::Type::Bytes,
                &STARTUP_APPROVED_ENABLED,
            )
            .map_err(|error| error.to_string()),
        Err(error) if is_file_not_found(error.code().0 as u32) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg(target_os = "windows")]
fn remove_current_user_run_entry(app_name: &str) -> Result<(), String> {
    remove_registry_value(autostart_registry_root(), RUN_KEY, app_name)
}

#[cfg(target_os = "windows")]
fn remove_registry_value(
    registry_root: &windows_registry::Key,
    key_path: &str,
    value_name: &str,
) -> Result<(), String> {
    match registry_root.options().read().write().open(key_path) {
        Ok(key) => match key.remove_value(value_name) {
            Ok(()) => Ok(()),
            Err(error) if is_file_not_found(error.code().0 as u32) => Ok(()),
            Err(error) => Err(error.to_string()),
        },
        Err(error) if is_file_not_found(error.code().0 as u32) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

pub fn install(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let data_dir = app.path().app_data_dir()?;
    fs::create_dir_all(&data_dir)?;
    let state = Arc::new(AppState::new(Store::open(data_dir.join("burnout.sqlite"))?));
    state.refresh(true).map_err(io::Error::other)?;
    app.manage(Arc::clone(&state));
    install_tray(app)?;
    let notification_app = app.clone();
    app.manage(start_background_monitor(state, move |projects| {
        notify_new_projects(&notification_app, projects)
    }));
    Ok(())
}

fn install_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let show = MenuItem::with_id(app, "show", "Show Burnout", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;
    let icon = app
        .default_window_icon()
        .cloned()
        .ok_or("missing window icon")?;
    TrayIconBuilder::new()
        .icon(icon)
        .menu(&menu)
        .tooltip("Burnout")
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

fn codex_home() -> Option<PathBuf> {
    let path = codex_home_path()?;
    path.is_dir().then_some(path)
}

fn codex_home_path() -> Option<PathBuf> {
    let path = std::env::var_os("CODEX_HOME")
        .map(PathBuf::from)
        .or_else(|| {
            std::env::var_os("USERPROFILE")
                .or_else(|| std::env::var_os("HOME"))
                .map(PathBuf::from)
                .map(|home| home.join(".codex"))
        })?;
    Some(absolute_path(&path))
}

fn absolute_path(path: &Path) -> PathBuf {
    use std::path::Component;

    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        std::env::current_dir().unwrap_or_default().join(path)
    };
    let mut normalized = PathBuf::new();
    for component in absolute.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                normalized.pop();
            }
            _ => normalized.push(component.as_os_str()),
        }
    }
    normalized
}

fn cancelled(stop: Option<&AtomicBool>) -> bool {
    stop.is_some_and(|stop| stop.load(Ordering::Relaxed))
}

struct ScanOutcome {
    files: Vec<PathBuf>,
    errors: Vec<PathBuf>,
}

fn rollout_files(home: &Path, stop: Option<&AtomicBool>) -> ScanOutcome {
    let mut files = Vec::new();
    let mut errors = Vec::new();
    let mut pending = VecDeque::from([home.join("sessions"), home.join("archived_sessions")]);
    let mut visited = HashSet::new();
    while let Some(directory) = pending.pop_front() {
        if cancelled(stop) {
            break;
        }
        let canonical = match fs::canonicalize(&directory) {
            Ok(path) if path.is_dir() => path,
            Ok(path) => {
                errors.push(path);
                continue;
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(_) => {
                errors.push(directory);
                continue;
            }
        };
        if !visited.insert(canonical.clone()) {
            continue;
        }
        let entries = match fs::read_dir(&canonical) {
            Ok(entries) => entries,
            Err(_) => {
                errors.push(canonical);
                continue;
            }
        };
        for entry in entries {
            if cancelled(stop) {
                break;
            }
            let entry = match entry {
                Ok(entry) => entry,
                Err(_) => {
                    errors.push(canonical.clone());
                    continue;
                }
            };
            let path = entry.path();
            let file_type = match entry.file_type() {
                Ok(file_type) => file_type,
                Err(_) => {
                    errors.push(canonical.clone());
                    continue;
                }
            };
            if file_type.is_dir() || file_type.is_symlink() {
                match fs::metadata(&path) {
                    Ok(metadata) if metadata.is_dir() => pending.push_back(path),
                    Ok(_) => {}
                    Err(_) => errors.push(canonical.clone()),
                }
            } else if is_rollout(&path) {
                files.push(path);
            }
        }
    }
    files.sort();
    errors.sort();
    errors.dedup();
    ScanOutcome { files, errors }
}

fn open_stable_file(path: &Path) -> io::Result<File> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let mut options = fs::OpenOptions::new();
        options.read(true).share_mode(0x0000_0001); // FILE_SHARE_READ: writers and renames must wait.
        options.open(path)
    }
    #[cfg(not(windows))]
    {
        File::open(path)
    }
}

fn is_rollout(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    name.starts_with("rollout-") && (name.ends_with(".jsonl") || name.ends_with(".jsonl.zst"))
}

fn source_details_from_key(key: &str) -> Option<(PathBuf, String)> {
    let (path, digest) = key.rsplit_once(':')?;
    (digest.len() == 64
        && digest.bytes().all(|byte| byte.is_ascii_hexdigit())
        && is_rollout(Path::new(path)))
    .then(|| (PathBuf::from(path), digest.to_ascii_lowercase()))
}

fn text_reader(file: File, path: &Path) -> io::Result<Box<dyn Read>> {
    if path.extension().is_some_and(|ext| ext == "zst") {
        Ok(Box::new(zstd::stream::read::Decoder::new(file)?))
    } else {
        Ok(Box::new(file))
    }
}

#[derive(Deserialize)]
struct MetaLine {
    #[serde(rename = "type")]
    kind: String,
    payload: MetaPayload,
}

#[derive(Default, Deserialize)]
struct MetaPayload {
    id: Option<String>,
    parent_thread_id: Option<String>,
    forked_from_id: Option<String>,
    cwd: Option<String>,
    agent_role: Option<String>,
    agent_nickname: Option<String>,
    model: Option<String>,
    reasoning_effort: Option<String>,
}

#[cfg(test)]
fn read_metadata(file: &mut File, path: &Path) -> io::Result<Option<Rollout>> {
    read_metadata_with_stop(file, path, None)
}

fn read_metadata_with_stop(
    file: &mut File,
    path: &Path,
    stop: Option<&Arc<AtomicBool>>,
) -> io::Result<Option<Rollout>> {
    file.seek(SeekFrom::Start(0))?;
    let clone = file.try_clone()?;
    let mut reader = BufReader::new(InputLimit {
        reader: CancellationReader::new(text_reader(clone, path)?, stop.cloned()),
        remaining: MAX_METADATA_INPUT_BYTES,
    });
    let mut line = Vec::new();
    while read_line_limited(&mut reader, &mut line)? > 0 {
        if let Ok(meta) = serde_json::from_slice::<MetaLine>(&line) {
            if meta.kind == "session_meta" {
                return Ok(Some(Rollout {
                    thread_id: meta.payload.id,
                    parent_thread_id: meta.payload.parent_thread_id,
                    forked_from_id: meta.payload.forked_from_id,
                    cwd: meta.payload.cwd,
                    agent_role: meta.payload.agent_role,
                    agent_nickname: meta.payload.agent_nickname,
                    model: meta.payload.model,
                    reasoning_effort: meta.payload.reasoning_effort,
                    ..Rollout::default()
                }));
            }
        }
        line.clear();
    }
    Ok(None)
}

struct CancellationReader<R> {
    reader: R,
    stop: Option<Arc<AtomicBool>>,
}

impl<R> CancellationReader<R> {
    fn new(reader: R, stop: Option<Arc<AtomicBool>>) -> Self {
        Self { reader, stop }
    }
}

impl<R: Read> Read for CancellationReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if cancelled(self.stop.as_deref()) {
            return Err(io::Error::new(io::ErrorKind::Other, "monitor stopped"));
        }
        self.reader.read(buffer)
    }
}

struct InputLimit<R> {
    reader: R,
    remaining: u64,
}

impl<R: Read> Read for InputLimit<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.remaining == 0 {
            let mut probe = [0; 1];
            return match self.reader.read(&mut probe)? {
                0 => Ok(0),
                _ => Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "rollout exceeds input limit",
                )),
            };
        }
        let limit =
            usize::try_from(self.remaining.min(buffer.len() as u64)).unwrap_or(buffer.len());
        let count = self.reader.read(&mut buffer[..limit])?;
        self.remaining -= count as u64;
        Ok(count)
    }
}

fn read_line_limited<R: BufRead>(reader: &mut R, line: &mut Vec<u8>) -> io::Result<usize> {
    line.clear();
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return Ok(line.len());
        }
        let count = available
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(available.len(), |index| index + 1);
        if line.len().saturating_add(count) > MAX_LINE_BYTES {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "rollout line exceeds input limit",
            ));
        }
        let finished = available[count - 1] == b'\n';
        line.extend_from_slice(&available[..count]);
        reader.consume(count);
        if finished {
            return Ok(line.len());
        }
    }
}

struct HashingReader<R> {
    reader: R,
    hasher: Sha256,
}

impl<R> HashingReader<R> {
    fn new(reader: R) -> Self {
        Self {
            reader,
            hasher: Sha256::new(),
        }
    }
}

impl<R: Read> Read for HashingReader<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.reader.read(buffer)?;
        self.hasher.update(&buffer[..count]);
        Ok(count)
    }
}

#[cfg(test)]
fn read_usage(file: &mut File, path: &Path) -> io::Result<Rollout> {
    read_usage_with_stop(file, path, None)
}

fn read_usage_with_stop(
    file: &mut File,
    path: &Path,
    stop: Option<&Arc<AtomicBool>>,
) -> io::Result<Rollout> {
    file.seek(SeekFrom::Start(0))?;
    let clone = file.try_clone()?;
    parse_jsonl(
        CancellationReader::new(text_reader(clone, path)?, stop.cloned()),
        false,
        Consent::UsageApproved,
    )
}

fn hash_source_with_stop(file: &mut File, stop: Option<&Arc<AtomicBool>>) -> io::Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut reader = HashingReader::new(InputLimit {
        reader: CancellationReader::new(file, stop.cloned()),
        remaining: MAX_SOURCE_BYTES,
    });
    io::copy(&mut reader, &mut io::sink())?;
    Ok(hash_hex(reader.hasher))
}

fn hash_hex(hasher: Sha256) -> String {
    hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn now_ms() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(i64::MAX)
}

fn lock_error<T>(_: std::sync::PoisonError<T>) -> String {
    "monitor state is unavailable".into()
}

fn watch_home(home: &Path, events: mpsc::SyncSender<()>) -> Option<RecommendedWatcher> {
    let home = home.to_path_buf();
    let event_home = home.clone();
    let mut watcher = notify::recommended_watcher(move |result: notify::Result<Event>| {
        queue_watch_event(&event_home, result, &events);
    })
    .ok()?;
    watcher.watch(&home, RecursiveMode::NonRecursive).ok()?;
    for directory in [home.join("sessions"), home.join("archived_sessions")] {
        if directory.is_dir() {
            let _ = watcher.watch(&directory, RecursiveMode::Recursive);
        }
    }
    Some(watcher)
}

fn relevant_event_path(home: &Path, path: &Path) -> bool {
    let path = absolute_path(path);
    [home.join("sessions"), home.join("archived_sessions")]
        .iter()
        .any(|root| {
            path == *root
                || (path.starts_with(root)
                    && (is_rollout(&path) || path.is_dir() || path.extension().is_none()))
        })
}

fn queue_watch_event(home: &Path, event: notify::Result<Event>, events: &mpsc::SyncSender<()>) {
    let relevant = event.map_or(true, |event| {
        !matches!(
            event.kind,
            notify::EventKind::Access(
                AccessKind::Read | AccessKind::Open(_) | AccessKind::Close(AccessMode::Read)
            )
        ) && event
            .paths
            .iter()
            .any(|path| relevant_event_path(home, path))
    });
    if relevant {
        let _ = events.try_send(());
    }
}

fn coalesce_events(events: &mpsc::Receiver<()>, stop: &AtomicBool) -> bool {
    let deadline = Instant::now() + WATCH_EVENT_COALESCE;
    while !stop.load(Ordering::Relaxed) {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() || events.recv_timeout(remaining).is_err() {
            break;
        }
    }
    !stop.load(Ordering::Relaxed)
}

struct BackgroundMonitor {
    stop: Arc<AtomicBool>,
    wake: mpsc::SyncSender<()>,
    thread: Mutex<Option<thread::JoinHandle<()>>>,
}

impl BackgroundMonitor {
    fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.wake.try_send(());
        if let Ok(mut worker) = self.thread.lock() {
            if let Some(worker) = worker.take() {
                let _ = worker.join();
            }
        }
    }

    #[cfg(test)]
    fn is_stopped(&self) -> bool {
        self.thread.lock().is_ok_and(|worker| worker.is_none())
    }
}

fn start_background_monitor(
    state: Arc<AppState>,
    notify: impl Fn(Vec<String>) -> Result<(), Vec<String>> + Send + 'static,
) -> BackgroundMonitor {
    let (events_tx, events_rx) = mpsc::sync_channel(1);
    let stop = Arc::new(AtomicBool::new(false));
    let worker_stop = Arc::clone(&stop);
    let worker_events = events_tx.clone();
    let worker_notify = notify;
    let home = state.codex_home.clone().or_else(codex_home_path);
    let watcher = home
        .as_deref()
        .filter(|path| path.is_dir())
        .and_then(|path| watch_home(path, worker_events.clone()));
    let worker = thread::spawn(move || {
        let mut watcher = watcher;
        let mut next_fallback = Instant::now() + REFRESH_INTERVAL;
        deliver_new_projects(&state, &worker_notify);
        loop {
            if worker_stop.load(Ordering::Relaxed) {
                break;
            }
            if Instant::now() >= next_fallback {
                drop(watcher.take());
                let home = state.codex_home.clone().or_else(codex_home_path);
                watcher = home
                    .as_deref()
                    .filter(|path| path.is_dir())
                    .and_then(|path| watch_home(path, worker_events.clone()));
                let _ = state.refresh_background(&worker_stop);
                deliver_new_projects(&state, &worker_notify);
                next_fallback = Instant::now() + REFRESH_INTERVAL;
                continue;
            }
            let timeout = next_fallback.saturating_duration_since(Instant::now());
            match events_rx.recv_timeout(timeout) {
                Ok(()) if coalesce_events(&events_rx, &worker_stop) => {
                    let _ = state.refresh_background(&worker_stop);
                    deliver_new_projects(&state, &worker_notify);
                }
                Ok(()) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
        drop(watcher);
    });
    BackgroundMonitor {
        stop,
        wake: events_tx,
        thread: Mutex::new(Some(worker)),
    }
}

pub fn stop_background_monitor(app: &AppHandle) {
    if let Some(monitor) = app.try_state::<BackgroundMonitor>() {
        monitor.stop();
    }
}

fn deliver_new_projects(
    state: &AppState,
    notify: &impl Fn(Vec<String>) -> Result<(), Vec<String>>,
) {
    let projects = state.take_new_projects();
    if let Err(projects) = notify(projects) {
        state.restore_new_projects(projects);
    }
}

fn discovery_notification_body(projects: &[String]) -> String {
    let count = projects.len();
    let noun = if count == 1 { "project" } else { "projects" };
    format!("{count} new {noun} discovered. Review consent in Projects.")
}

fn notify_new_projects(app: &AppHandle, projects: Vec<String>) -> Result<(), Vec<String>> {
    use tauri_plugin_notification::NotificationExt;

    if projects.is_empty() {
        return Ok(());
    }
    app.notification()
        .builder()
        .title("New project discovered")
        .body(discovery_notification_body(&projects))
        .show()
        .map(|_| ())
        .map_err(|_| projects)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    static CODEX_HOME_ENV_LOCK: Mutex<()> = Mutex::new(());

    struct RestoreCodexHome(Option<std::ffi::OsString>);

    impl Drop for RestoreCodexHome {
        fn drop(&mut self) {
            if let Some(path) = self.0.take() {
                std::env::set_var("CODEX_HOME", path);
            } else {
                std::env::remove_var("CODEX_HOME");
            }
        }
    }

    fn test_path(name: &str) -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("burnout-monitor-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn metadata_at(path: &Path) -> io::Result<Option<Rollout>> {
        read_metadata(&mut File::open(path)?, path)
    }

    fn rollout_log(project: &Path, thread_id: &str, input: u64) -> String {
        let meta = serde_json::json!({
            "type": "session_meta",
            "payload": { "id": thread_id, "cwd": project.to_string_lossy() },
        });
        let usage = serde_json::json!({
            "type": "event_msg",
            "payload": { "type": "token_count", "info": { "total_token_usage": {
                "input_tokens": input, "cached_input_tokens": 0, "output_tokens": 2,
                "reasoning_output_tokens": 0
            } } },
        });
        format!("{meta}\n{usage}\n")
    }

    fn benchmark_rollout(project: &Path, thread_id: &str, revision: usize) -> String {
        let meta = serde_json::json!({
            "type": "session_meta",
            "payload": {
                "id": thread_id,
                "cwd": project.to_string_lossy(),
                "agent_role": "benchmark",
                "model": format!("synthetic-{revision}"),
            },
        });
        let mut lines = format!("{meta}\n");
        for input in 1..=250 {
            let usage = serde_json::json!({
                "type": "event_msg",
                "payload": { "type": "token_count", "info": { "total_token_usage": {
                    "input_tokens": input, "cached_input_tokens": input / 10,
                    "output_tokens": input / 2, "reasoning_output_tokens": 0
                } } },
            });
            lines.push_str(&usage.to_string());
            lines.push('\n');
        }
        lines
    }

    #[test]
    fn coalesced_watcher_events_form_one_batch() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let stop = AtomicBool::new(false);
        sender.try_send(()).unwrap();
        let _ = sender.try_send(());

        assert!(coalesce_events(&receiver, &stop));
        assert!(receiver.try_recv().is_err());
    }

    #[test]
    fn watcher_ignores_unrelated_paths_and_bounds_relevant_events() {
        let home = test_path("event-filter");
        let (events, receiver) = mpsc::sync_channel(1);
        let unrelated = notify::Event::new(notify::EventKind::Any).add_path(home.join("auth.json"));
        queue_watch_event(&home, Ok(unrelated), &events);
        assert!(receiver.try_recv().is_err());

        let read_event =
            notify::Event::new(notify::EventKind::Access(notify::event::AccessKind::Read))
                .add_path(home.join("sessions/2026/11/30/rollout-a.jsonl"));
        queue_watch_event(&home, Ok(read_event), &events);
        assert!(receiver.try_recv().is_err());

        let open_any =
            notify::Event::new(notify::EventKind::Access(AccessKind::Open(AccessMode::Any)))
                .add_path(home.join("sessions/2026/11/30/rollout-a.jsonl"));
        queue_watch_event(&home, Ok(open_any), &events);
        assert!(receiver.try_recv().is_err());

        let write_close = notify::Event::new(notify::EventKind::Access(AccessKind::Close(
            AccessMode::Write,
        )))
        .add_path(home.join("sessions/2026/11/30/rollout-a.jsonl"));
        queue_watch_event(&home, Ok(write_close), &events);
        assert!(receiver.try_recv().is_ok());

        let rollout = notify::Event::new(notify::EventKind::Any)
            .add_path(home.join("sessions/2026/11/30/rollout-a.jsonl"));
        queue_watch_event(&home, Ok(rollout.clone()), &events);
        queue_watch_event(&home, Ok(rollout), &events);
        assert!(receiver.try_recv().is_ok());
        assert!(receiver.try_recv().is_err());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn relative_codex_home_is_absolutized_for_event_matching() {
        let _lock = CODEX_HOME_ENV_LOCK.lock().unwrap();
        let _restore = RestoreCodexHome(std::env::var_os("CODEX_HOME"));
        let relative = PathBuf::from("burnout-relative-codex-home");
        std::env::set_var("CODEX_HOME", &relative);
        let home = codex_home_path().unwrap();
        assert!(home.is_absolute());
        assert!(relevant_event_path(
            &home,
            &home.join("sessions/2026/11/30/rollout-a.jsonl")
        ));
    }

    #[test]
    fn cancellation_reader_stops_between_chunks() {
        let stop = Arc::new(AtomicBool::new(false));
        let mut reader =
            CancellationReader::new(std::io::Cursor::new(b"data"), Some(Arc::clone(&stop)));
        stop.store(true, Ordering::Relaxed);

        assert_eq!(
            reader.read(&mut [0; 4]).unwrap_err().kind(),
            io::ErrorKind::Other
        );
    }

    #[test]
    fn cancellation_stops_hashing_without_retrying_interrupted_reads() {
        let path = test_path("cancel-hash").join("rollout-cancel.jsonl");
        fs::write(&path, b"some rollout content").unwrap();
        let stop = Arc::new(AtomicBool::new(true));

        let error =
            hash_source_with_stop(&mut File::open(&path).unwrap(), Some(&stop)).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::Other);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn cancellation_stops_jsonl_parsing() {
        let dir = test_path("cancel-parse");
        let project = dir.join("project");
        fs::create_dir_all(&project).unwrap();
        let path = dir.join("rollout-cancel.jsonl");
        fs::write(&path, rollout_log(&project, "thread-cancel", 10)).unwrap();
        let stop = Arc::new(AtomicBool::new(true));

        let error =
            read_usage_with_stop(&mut File::open(&path).unwrap(), &path, Some(&stop)).unwrap_err();

        assert_eq!(error.kind(), io::ErrorKind::Other);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn directory_scan_stops_when_shutdown_is_requested() {
        let home = test_path("cancel-scan");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::write(sessions.join("rollout-a.jsonl"), b"data").unwrap();
        let stop = AtomicBool::new(true);

        let scan = rollout_files(&home, Some(&stop));

        assert!(scan.files.is_empty());
        fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn new_project_discovery_is_reported_once() {
        let root = test_path("new-project-once");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let project_path = fs::canonicalize(&project)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        fs::write(
            sessions.join("rollout-new.jsonl"),
            rollout_log(&project, "thread-new", 10),
        )
        .unwrap();
        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home));

        state.refresh(true).unwrap();
        let discovered = state.take_new_projects();
        assert_eq!(discovered, vec![project_path]);
        assert_eq!(
            state
                .store
                .lock()
                .unwrap()
                .project_consent(&project.to_string_lossy())
                .unwrap(),
            Some(Consent::MetadataOnly)
        );

        state.refresh(true).unwrap();
        assert!(state.take_new_projects().is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn failed_notification_restores_pending_discoveries() {
        let root = test_path("notification-retry");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        fs::write(
            sessions.join("rollout-retry.jsonl"),
            rollout_log(&project, "thread-retry", 10),
        )
        .unwrap();
        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home));
        state.refresh(true).unwrap();
        let expected = vec![fs::canonicalize(&project)
            .unwrap()
            .to_string_lossy()
            .into_owned()];

        deliver_new_projects(&state, &|projects| Err(projects));

        assert_eq!(state.take_new_projects(), expected);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn notification_body_contains_no_project_path_or_name() {
        let private_project_path = String::from("C:\\work\\private-customer-project");
        let body = discovery_notification_body(&[private_project_path.clone()]);

        assert_eq!(
            body,
            "1 new project discovered. Review consent in Projects."
        );
        assert!(!body.contains(&private_project_path));
    }

    #[test]
    fn restart_reports_new_project_but_not_persisted_project() {
        let root = test_path("project-restart");
        let home = root.join("codex");
        let known_project = root.join("known-project");
        let new_project = root.join("new-project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&known_project).unwrap();
        fs::create_dir_all(&new_project).unwrap();
        fs::write(
            sessions.join("rollout-known.jsonl"),
            rollout_log(&known_project, "thread-known", 10),
        )
        .unwrap();
        let database = root.join("burnout.sqlite");
        let first = AppState::with_home(Store::open(&database).unwrap(), Some(home.clone()));
        first.refresh(true).unwrap();
        assert_eq!(first.take_new_projects().len(), 1);
        drop(first);
        fs::write(
            sessions.join("rollout-new.jsonl"),
            rollout_log(&new_project, "thread-new", 10),
        )
        .unwrap();
        let restarted = AppState::with_home(Store::open(&database).unwrap(), Some(home));

        restarted.refresh(true).unwrap();

        assert_eq!(
            restarted.take_new_projects(),
            vec![fs::canonicalize(&new_project)
                .unwrap()
                .to_string_lossy()
                .into_owned()]
        );
        drop(restarted);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_codex_home_is_discovered_after_it_appears() {
        let _lock = CODEX_HOME_ENV_LOCK.lock().unwrap();
        let previous = std::env::var_os("CODEX_HOME");
        let _restore = RestoreCodexHome(previous);
        let root = test_path("late-codex-home");
        let home = root.join("codex");
        std::env::set_var("CODEX_HOME", &home);
        let state = AppState::new(Store::open_in_memory().unwrap());
        assert!(state.codex_home.is_none());
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        fs::write(
            sessions.join("rollout-late.jsonl"),
            rollout_log(&project, "thread-late", 10),
        )
        .unwrap();

        state.refresh(true).unwrap();

        assert!(state.has_codex_home());
        assert_eq!(state.store.lock().unwrap().sessions(None).unwrap().len(), 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn background_monitor_processes_events_and_stops_on_shutdown() {
        let root = test_path("worker-shutdown");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let rollout = sessions.join("rollout-live.jsonl");
        fs::write(&rollout, rollout_log(&project, "thread-live", 10)).unwrap();
        let state = Arc::new(AppState::with_home(
            Store::open_in_memory().unwrap(),
            Some(home),
        ));
        state
            .set_monitoring(&project.to_string_lossy(), true)
            .unwrap();
        let monitor = start_background_monitor(Arc::clone(&state), |_| Ok(()));
        fs::write(&rollout, rollout_log(&project, "thread-live", 99)).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline {
            let sessions = state.store.lock().unwrap().sessions(None).unwrap();
            if sessions[0].usage.as_ref().unwrap().input == 99 {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }

        monitor.stop();

        assert!(monitor.is_stopped());
        assert_eq!(
            state.store.lock().unwrap().sessions(None).unwrap()[0]
                .usage
                .as_ref()
                .unwrap()
                .input,
            99
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn background_monitor_reports_a_new_project() {
        let root = test_path("worker-project-discovery");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let project_path = fs::canonicalize(&project)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let state = Arc::new(AppState::with_home(
            Store::open_in_memory().unwrap(),
            Some(home),
        ));
        state.refresh(true).unwrap();
        let (notifications, received) = mpsc::sync_channel(1);
        let monitor = start_background_monitor(state.clone(), move |projects| {
            if projects.is_empty() {
                Ok(())
            } else {
                notifications.send(projects).map_err(|error| error.0)
            }
        });
        fs::write(
            sessions.join("rollout-new-project.jsonl"),
            rollout_log(&project, "thread-new-project", 10),
        )
        .unwrap();

        assert_eq!(
            received.recv_timeout(Duration::from_secs(5)).unwrap(),
            vec![project_path]
        );
        assert_eq!(
            state
                .store
                .lock()
                .unwrap()
                .project_consent(&project.to_string_lossy())
                .unwrap(),
            Some(Consent::MetadataOnly)
        );
        monitor.stop();
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    #[ignore = "manual synthetic monitor benchmark; run with --ignored --nocapture"]
    fn synthetic_monitor_scan_benchmark() {
        const PROJECTS: usize = 8;
        const ROLLOUTS_PER_PROJECT: usize = 20;
        const SCANS: usize = 5;
        const UNCHANGED_SCANS: usize = 4;

        let root = test_path("synthetic-monitor-benchmark");
        let home = root.join("codex");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        let database = root.join("benchmark.sqlite");
        let store = Store::open(&database).unwrap();
        let mut rollouts = Vec::new();
        for project_index in 0..PROJECTS {
            let project = root.join(format!("project-{project_index:02}"));
            fs::create_dir_all(&project).unwrap();
            let project_path = fs::canonicalize(&project).unwrap();
            store
                .set_project_consent(&project_path.to_string_lossy(), Consent::UsageApproved, 0)
                .unwrap();
            for rollout_index in 0..ROLLOUTS_PER_PROJECT {
                let path = sessions.join(format!(
                    "rollout-{project_index:02}-{rollout_index:03}.jsonl"
                ));
                rollouts.push((
                    path,
                    project_path.clone(),
                    format!("thread-{project_index}-{rollout_index}"),
                ));
            }
        }
        let state = AppState::with_home(store, Some(home));
        let mut elapsed_ms = Vec::with_capacity(SCANS);
        let mut input_bytes = 0u64;
        for revision in 0..SCANS {
            for (path, project, thread_id) in &rollouts {
                fs::write(path, benchmark_rollout(project, thread_id, revision)).unwrap();
            }
            if revision == 0 {
                input_bytes = rollouts
                    .iter()
                    .map(|(path, _, _)| fs::metadata(path).unwrap().len())
                    .sum();
            }
            let started = Instant::now();
            state.refresh(true).unwrap();
            elapsed_ms.push(started.elapsed().as_secs_f64() * 1_000.0);
        }
        let first_scan_ms = elapsed_ms.remove(0);
        elapsed_ms.sort_by(f64::total_cmp);
        let mut unchanged_ms = Vec::with_capacity(UNCHANGED_SCANS);
        for _ in 0..UNCHANGED_SCANS {
            let started = Instant::now();
            state.refresh(true).unwrap();
            unchanged_ms.push(started.elapsed().as_secs_f64() * 1_000.0);
        }
        unchanged_ms.sort_by(f64::total_cmp);
        assert!(state.files.lock().unwrap().errors.is_empty());
        assert_eq!(
            state.store.lock().unwrap().sessions(None).unwrap().len(),
            (PROJECTS * ROLLOUTS_PER_PROJECT) as usize
        );
        eprintln!(
            "synthetic monitor benchmark: os={} arch={} logical_cpus={} projects={} rollouts={} usage_lines_per_rollout=250 input_bytes={} first_scan_ms={:.2} changed_repeat_samples={} changed_repeat_ms_min={:.2} upper_median={:.2} max={:.2} unchanged_samples={} unchanged_ms_min={:.2} upper_median={:.2} max={:.2}",
            std::env::consts::OS,
            std::env::consts::ARCH,
            thread::available_parallelism().map_or(1, |count| count.get()),
            PROJECTS,
            rollouts.len(),
            input_bytes,
            first_scan_ms,
            elapsed_ms.len(),
            elapsed_ms[0],
            elapsed_ms[elapsed_ms.len() / 2],
            elapsed_ms[elapsed_ms.len() - 1],
            UNCHANGED_SCANS,
            unchanged_ms[0],
            unchanged_ms[unchanged_ms.len() / 2],
            unchanged_ms[unchanged_ms.len() - 1],
        );
        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn fallback_refresh_recovers_a_change_without_a_watcher_event() {
        let root = test_path("fallback-refresh");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let rollout = sessions.join("rollout-fallback.jsonl");
        fs::write(&rollout, rollout_log(&project, "thread-fallback", 10)).unwrap();
        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home));
        state
            .set_monitoring(&project.to_string_lossy(), true)
            .unwrap();
        fs::write(&rollout, rollout_log(&project, "thread-fallback", 50)).unwrap();

        state.refresh(true).unwrap();

        assert_eq!(
            state.store.lock().unwrap().sessions(None).unwrap()[0]
                .usage
                .as_ref()
                .unwrap()
                .input,
            50
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn watcher_can_attach_again_after_home_directory_replacement() {
        let root = test_path("watch-replacement");
        let home = root.join("codex");
        fs::create_dir_all(&home).unwrap();
        let (events, receiver) = mpsc::sync_channel(1);
        let watcher = watch_home(&home, events.clone()).unwrap();
        drop(watcher);
        fs::rename(&home, root.join("old-codex")).unwrap();
        fs::create_dir_all(&home).unwrap();

        let sessions = home.join("sessions");
        fs::create_dir_all(&sessions).unwrap();
        let watcher = watch_home(&home, events.clone()).unwrap();
        fs::write(sessions.join("rollout-new-session.jsonl"), b"new file").unwrap();
        assert!(receiver.recv_timeout(Duration::from_secs(5)).is_ok());
        drop(watcher);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn startup_scan_recovers_changes_after_monitor_restart() {
        let root = test_path("restart-refresh");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let rollout = sessions.join("rollout-restart.jsonl");
        fs::write(&rollout, rollout_log(&project, "thread-restart", 10)).unwrap();
        let database = root.join("burnout.sqlite");
        let first = AppState::with_home(Store::open(&database).unwrap(), Some(home.clone()));
        first
            .set_monitoring(&project.to_string_lossy(), true)
            .unwrap();
        fs::write(&rollout, rollout_log(&project, "thread-restart", 75)).unwrap();
        drop(first);

        let restarted = AppState::with_home(Store::open(&database).unwrap(), Some(home));
        restarted.refresh(true).unwrap();

        assert_eq!(
            restarted.store.lock().unwrap().sessions(None).unwrap()[0]
                .usage
                .as_ref()
                .unwrap()
                .input,
            75
        );
        drop(restarted);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn revoked_consent_keeps_later_usage_content_unread() {
        let root = test_path("revoked-consent");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let rollout = sessions.join("rollout-revoked.jsonl");
        fs::write(&rollout, rollout_log(&project, "thread-revoked", 10)).unwrap();
        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home));
        state
            .set_monitoring(&project.to_string_lossy(), true)
            .unwrap();
        state
            .set_monitoring(&project.to_string_lossy(), false)
            .unwrap();
        fs::write(&rollout, rollout_log(&project, "thread-revoked", 999_999)).unwrap();
        let rollout_key = fs::canonicalize(&rollout).unwrap();
        assert!(state.refresh(true).is_ok());

        assert_eq!(
            state
                .store
                .lock()
                .unwrap()
                .project_consent(&project.to_string_lossy())
                .unwrap(),
            Some(Consent::MetadataOnly)
        );
        assert!(!state
            .files
            .lock()
            .unwrap()
            .errors
            .contains_key(&rollout_key));
        assert_eq!(
            state
                .store
                .lock()
                .unwrap()
                .snapshot_sources()
                .unwrap()
                .len(),
            1
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn metadata_scan_stops_at_first_session_meta_and_keeps_only_metadata() {
        let input = concat!(
            "{\"type\":\"session_meta\",\"payload\":{\"id\":\"thread-1\",\"cwd\":\"C:\\\\project\",\"agent_role\":\"worker\",\"base_instructions\":\"private\"}}\n",
            "{\"type\":\"response_item\",\"payload\":{\"text\":\"private prompt\"}}\n",
        );
        let dir = std::env::temp_dir().join(format!("burnout-monitor-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rollout-test.jsonl");
        fs::write(&path, input).unwrap();
        let found = metadata_at(&path).unwrap().unwrap();
        assert_eq!(found.thread_id.as_deref(), Some("thread-1"));
        assert_eq!(found.agent_role.as_deref(), Some("worker"));
        assert!(found.unknown_metadata.is_empty());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn snapshot_key_tracks_fingerprint_and_path() {
        let first = Fingerprint {
            length: 10,
            created_ns: 20,
            modified_ns: 42,
        };
        let second = Fingerprint {
            length: 11,
            created_ns: 21,
            modified_ns: 43,
        };
        assert_ne!(first, second);
    }

    #[test]
    fn autostart_state_is_verified_against_the_os_result() {
        assert_eq!(confirm_autostart_state(true, true), Ok(true));
        assert_eq!(confirm_autostart_state(false, false), Ok(false));
        assert!(confirm_autostart_state(true, false).is_err());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_autostart_command_quotes_executable_paths() {
        let path = Path::new(r"C:\Program Files\Burnout\burnout.exe");
        assert_eq!(
            quote_windows_executable(path),
            r#""C:\Program Files\Burnout\burnout.exe""#
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_run_command_limit_counts_utf16_units() {
        let within_limit = "😀".repeat(130);
        let over_limit = format!("{within_limit}a");

        assert_eq!(within_limit.encode_utf16().count(), 260);
        assert!(validate_windows_run_command(&within_limit).is_ok());
        assert_eq!(over_limit.encode_utf16().count(), 261);
        assert!(validate_windows_run_command(&over_limit).is_err());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_autostart_uses_only_current_user_run_key() {
        assert!(std::ptr::eq(
            autostart_registry_root().as_raw(),
            windows_registry::CURRENT_USER.as_raw()
        ));
        assert_eq!(RUN_KEY, r"Software\Microsoft\Windows\CurrentVersion\Run");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn autostart_state_requires_current_executable_registration() {
        let current = quote_windows_executable(Path::new(r"C:\Program Files\Burnout\burnout.exe"));
        assert!(run_command_matches(&current, &current));
        assert!(!run_command_matches(
            r#""C:\Old Install\burnout.exe""#,
            &current
        ));
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_startup_approval_marker_is_validated() {
        let enabled = [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let disabled = [3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let enabled_variant = [6, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let disabled_variant = [7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let not_editable_enabled = [0x0a, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let not_editable_disabled = [0x0b, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(
            startup_approved(windows_registry::Type::Bytes, &enabled),
            Ok(true)
        );
        assert_eq!(
            startup_approved(windows_registry::Type::Bytes, &disabled),
            Ok(false)
        );
        assert_eq!(
            startup_approved(windows_registry::Type::Bytes, &enabled_variant),
            Ok(true)
        );
        assert_eq!(
            startup_approved(windows_registry::Type::Bytes, &disabled_variant),
            Ok(false)
        );
        assert_eq!(
            startup_approved(windows_registry::Type::Bytes, &not_editable_enabled),
            Ok(true)
        );
        assert_eq!(
            startup_approved(windows_registry::Type::Bytes, &not_editable_disabled),
            Ok(false)
        );
        assert!(startup_approved(
            windows_registry::Type::Bytes,
            &[0x04, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]
        )
        .is_err());
        assert!(startup_approved(windows_registry::Type::Bytes, &[1, 2, 3]).is_err());
        assert!(startup_approved(windows_registry::Type::String, &enabled).is_err());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn removes_registry_value_from_a_writable_isolated_key() {
        let key_path = format!(
            r"Software\Burnout\AutostartTests\{}-{}",
            std::process::id(),
            thread::current().name().unwrap_or("test").replace(':', "-")
        );
        struct Cleanup(String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = windows_registry::CURRENT_USER.remove_tree(&self.0);
            }
        }
        let _cleanup = Cleanup(key_path.clone());
        autostart_registry_root()
            .create(&key_path)
            .unwrap()
            .set_string("test entry", "ignored")
            .unwrap();

        remove_registry_value(autostart_registry_root(), &key_path, "test entry").unwrap();

        assert!(autostart_registry_root()
            .open(&key_path)
            .unwrap()
            .get_string("test entry")
            .is_err());
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn removes_run_value_using_writable_open_on_isolated_key() {
        let key_path = format!(
            r"Software\Burnout\AutostartTests\{}-{}",
            std::process::id(),
            thread::current().name().unwrap_or("test").replace(':', "-")
        );
        struct Cleanup(String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let _ = windows_registry::CURRENT_USER.remove_tree(&self.0);
            }
        }
        let _cleanup = Cleanup(key_path.clone());
        autostart_registry_root()
            .create(&key_path)
            .unwrap()
            .set_string("test entry", "ignored")
            .unwrap();

        remove_registry_value(autostart_registry_root(), &key_path, "test entry").unwrap();

        assert!(autostart_registry_root()
            .open(&key_path)
            .unwrap()
            .get_string("test entry")
            .is_err());
    }

    #[test]
    fn content_hash_distinguishes_replacement_with_unchanged_file_metadata() {
        fn digest(bytes: &[u8]) -> String {
            let mut reader = HashingReader::new(bytes);
            let mut discarded = Vec::new();
            reader.read_to_end(&mut discarded).unwrap();
            hash_hex(reader.hasher)
        }
        let fingerprint = Fingerprint {
            length: 1,
            created_ns: 24,
            modified_ns: 42,
        };
        assert_ne!(digest(b"A"), digest(b"B"));
        let replaced = Fingerprint {
            created_ns: 25,
            ..fingerprint.clone()
        };
        assert_ne!(fingerprint, replaced);
    }

    #[test]
    fn metadata_reader_accepts_zstd_rollouts() {
        let dir = std::env::temp_dir().join(format!("burnout-zstd-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rollout-test.jsonl.zst");
        let bytes = zstd::stream::encode_all(
            br#"{"type":"session_meta","payload":{"id":"thread-zstd","cwd":"C:\\project"}}"#
                .as_slice(),
            1,
        )
        .unwrap();
        fs::write(&path, bytes).unwrap();
        assert_eq!(
            metadata_at(&path).unwrap().unwrap().thread_id.as_deref(),
            Some("thread-zstd")
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn approved_usage_from_zstd_rollout_matches_plain_jsonl() {
        let dir = test_path("zstd-usage");
        let project = dir.join("project");
        fs::create_dir_all(&project).unwrap();
        let plain = rollout_log(&project, "thread-zstd-usage", 42);
        let path = dir.join("rollout-test.jsonl.zst");
        fs::write(
            &path,
            zstd::stream::encode_all(plain.as_bytes(), 1).unwrap(),
        )
        .unwrap();

        let compressed = read_usage(&mut File::open(&path).unwrap(), &path).unwrap();
        let uncompressed = parse_jsonl(
            std::io::Cursor::new(plain.as_bytes()),
            false,
            Consent::UsageApproved,
        )
        .unwrap();
        assert_eq!(compressed, uncompressed);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn session_id_alias_is_not_used_as_thread_identity() {
        let dir = test_path("identity");
        let path = dir.join("rollout-session_id.jsonl");
        fs::write(
            &path,
            br#"{"type":"session_meta","payload":{"session_id":"not-verified","cwd":"C:\\project"}}"#,
        )
        .unwrap();
        assert!(metadata_at(&path).unwrap().unwrap().thread_id.is_none());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn malformed_and_mismatched_files_do_not_stop_project_discovery() {
        let root = test_path("isolation");
        let home = root.join("codex");
        let sessions = home.join("sessions/2026/11/30");
        let project_a = root.join("project-a");
        let project_b = root.join("project-b");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project_a).unwrap();
        fs::create_dir_all(&project_b).unwrap();
        fs::write(sessions.join("rollout-0-malformed.jsonl"), b"not json\n").unwrap();
        for (name, id, project) in [
            ("1-first", "shared-thread", &project_a),
            ("2-mismatch", "shared-thread", &project_b),
            ("3-valid", "after-error", &project_a),
        ] {
            let row = serde_json::json!({
                "type": "session_meta",
                "payload": { "id": id, "cwd": project.to_string_lossy() },
            });
            fs::write(
                sessions.join(format!("rollout-{name}.jsonl")),
                format!("{}\n", row),
            )
            .unwrap();
        }
        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home));
        state.refresh(true).unwrap();
        let sessions = state.store.lock().unwrap().sessions(None).unwrap();
        assert_eq!(sessions.len(), 2);
        assert!(sessions
            .iter()
            .any(|session| session.thread_id == "after-error"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn consent_change_waits_for_refresh_and_only_then_reads_usage() {
        let root = test_path("consent-lock");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let row = serde_json::json!({
            "type": "session_meta",
            "payload": { "id": "thread", "cwd": project.to_string_lossy() },
        });
        let usage = serde_json::json!({
            "type": "event_msg",
            "payload": { "type": "token_count", "info": { "total_token_usage": {
                "input_tokens": 10, "cached_input_tokens": 0, "output_tokens": 2,
                "reasoning_output_tokens": 0
            } } },
        });
        fs::write(
            sessions.join("rollout-consent.jsonl"),
            format!("{row}\n{usage}\n"),
        )
        .unwrap();
        let state = Arc::new(AppState::with_home(
            Store::open_in_memory().unwrap(),
            Some(home),
        ));
        state.refresh(true).unwrap();
        assert!(state.store.lock().unwrap().sessions(None).unwrap()[0]
            .usage
            .is_none());

        let gate = state.refresh_lock.lock().unwrap();
        let state_for_thread = Arc::clone(&state);
        let project_path = project.to_string_lossy().into_owned();
        let change = thread::spawn(move || state_for_thread.set_monitoring(&project_path, true));
        assert_eq!(
            state
                .store
                .lock()
                .unwrap()
                .project_consent(&project.to_string_lossy())
                .unwrap(),
            Some(Consent::MetadataOnly)
        );
        drop(gate);
        change.join().unwrap().unwrap();
        let sessions = state.store.lock().unwrap().sessions(None).unwrap();
        assert_eq!(sessions[0].usage.as_ref().unwrap().input, 10);
        drop(state);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn metadata_scanner_rejects_oversized_lines() {
        let dir = test_path("line-limit");
        let path = dir.join("rollout-large.jsonl");
        fs::write(&path, vec![b'x'; MAX_LINE_BYTES + 1]).unwrap();
        assert!(metadata_at(&path).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn usage_reads_from_the_handle_whose_metadata_was_scanned() {
        let dir = test_path("same-handle");
        let project = dir.join("project");
        fs::create_dir_all(&project).unwrap();
        let path = dir.join("rollout-live.jsonl");
        fs::write(&path, rollout_log(&project, "approved-thread", 10)).unwrap();
        let mut file = File::open(&path).unwrap();
        let metadata = read_metadata(&mut file, &path).unwrap().unwrap();

        let replaced = dir.join("replacement.jsonl");
        fs::write(&replaced, rollout_log(&project, "unapproved-thread", 99)).unwrap();
        fs::rename(&path, dir.join("old.jsonl")).unwrap();
        fs::rename(&replaced, &path).unwrap();
        let usage = read_usage(&mut file, &path).unwrap();
        assert_eq!(metadata.thread_id.as_deref(), Some("approved-thread"));
        assert_eq!(usage.thread_id.as_deref(), Some("approved-thread"));
        assert_eq!(usage.usage.input, 10);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn refresh_keeps_resumed_parent_and_fork_usage_separate_without_double_counting() {
        let root = test_path("resume-fork-accounting");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let project_path = fs::canonicalize(&project)
            .unwrap()
            .to_string_lossy()
            .into_owned();

        let rollout = |thread_id: &str,
                       parent_thread_id: Option<&str>,
                       forked_from_id: Option<&str>,
                       inputs: &[u64]| {
            let meta = serde_json::json!({
                "type": "session_meta",
                "payload": {
                    "id": thread_id,
                    "parent_thread_id": parent_thread_id,
                    "forked_from_id": forked_from_id,
                    "cwd": project_path,
                },
            });
            let mut rows = vec![meta.to_string()];
            rows.extend(inputs.iter().enumerate().map(|(index, input)| {
                serde_json::json!({
                    "type": "event_msg",
                    "payload": {
                        "type": "token_count",
                        "info": {
                            "total_token_usage": {
                                "input_tokens": input,
                                "cached_input_tokens": 0,
                                "output_tokens": index + 1,
                                "reasoning_output_tokens": 0,
                            },
                        },
                    },
                })
                .to_string()
            }));
            format!("{}\n", rows.join("\n"))
        };

        let parent_path = sessions.join("rollout-a-parent.jsonl");
        let fork_path = sessions.join("rollout-b-fork.jsonl");
        fs::write(
            &parent_path,
            rollout("parent-thread", None, None, &[10, 15]),
        )
        .unwrap();
        fs::write(
            &fork_path,
            rollout(
                "fork-thread",
                Some("parent-thread"),
                Some("parent-thread"),
                &[4],
            ),
        )
        .unwrap();

        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home));
        state.refresh(true).unwrap();
        state.set_monitoring(&project_path, true).unwrap();

        fs::write(
            &parent_path,
            rollout("parent-thread", None, None, &[10, 15, 20]),
        )
        .unwrap();
        state.refresh(true).unwrap();
        state.refresh(true).unwrap();

        let sessions = state.sessions(Some(&project_path)).unwrap();
        let parent = sessions
            .iter()
            .find(|session| session.thread_id == "parent-thread")
            .unwrap();
        let fork = sessions
            .iter()
            .find(|session| session.thread_id == "fork-thread")
            .unwrap();
        assert_eq!(sessions.len(), 2);
        assert_eq!(parent.usage.as_ref().unwrap().input, 20);
        assert_eq!(parent.usage.as_ref().unwrap().output, 3);
        assert_eq!(fork.parent_thread_id.as_deref(), Some("parent-thread"));
        assert_eq!(fork.forked_from_id.as_deref(), Some("parent-thread"));
        assert_eq!(fork.usage.as_ref().unwrap().input, 4);

        let overview = state.overview().unwrap();
        let usage = overview.usage.unwrap();
        assert_eq!(overview.session_count, 2);
        assert!(!overview.incomplete);
        assert_eq!(usage.input, 24);
        assert_eq!(usage.output, 4);
        assert_eq!(
            state
                .store
                .lock()
                .unwrap()
                .snapshot_sources()
                .unwrap()
                .len(),
            2
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_latest_thread_source_stays_incomplete_across_restart() {
        for (case, low_name, high_name, expected_input, expected_incomplete) in [
            (
                "remove-newest",
                "rollout-a-low.jsonl",
                "rollout-b-high.jsonl",
                20,
                true,
            ),
            (
                "remove-older",
                "rollout-b-low.jsonl",
                "rollout-a-high.jsonl",
                10,
                false,
            ),
        ] {
            let root = test_path(case);
            let home = root.join("codex");
            let project = root.join("project");
            let sessions = home.join("sessions/2026/11/30");
            fs::create_dir_all(&sessions).unwrap();
            fs::create_dir_all(&project).unwrap();
            let project_path = fs::canonicalize(&project)
                .unwrap()
                .to_string_lossy()
                .into_owned();
            let low_path = sessions.join(low_name);
            let high_path = sessions.join(high_name);
            fs::write(&low_path, rollout_log(&project, "same-thread", 10)).unwrap();
            fs::write(&high_path, rollout_log(&project, "same-thread", 20)).unwrap();

            let database = root.join("burnout.sqlite");
            let state = AppState::with_home(Store::open(&database).unwrap(), Some(home.clone()));
            state.refresh(true).unwrap();
            state.set_monitoring(&project_path, true).unwrap();

            let session = state.sessions(Some(&project_path)).unwrap().remove(0);
            assert!(session.incomplete);
            assert!(session.usage.as_ref().unwrap().incomplete);
            let overview = state.overview().unwrap();
            assert!(overview.incomplete);
            assert!(overview.usage.unwrap().incomplete);

            drop(state);
            fs::remove_file(high_path).unwrap();
            let state = AppState::with_home(Store::open(&database).unwrap(), Some(home));
            state.refresh(true).unwrap();
            let session = state.sessions(Some(&project_path)).unwrap().remove(0);
            assert_eq!(session.usage.as_ref().unwrap().input, expected_input);
            assert_eq!(session.incomplete, expected_incomplete);
            let overview = state.overview().unwrap();
            assert_eq!(overview.incomplete, expected_incomplete);
            assert_eq!(overview.usage.unwrap().incomplete, expected_incomplete);
            drop(state);
            fs::remove_dir_all(root).unwrap();
        }
    }

    #[test]
    fn refresh_hash_detects_content_replacement_when_cached_fingerprint_matches() {
        let root = test_path("same-fingerprint");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let path = sessions.join("rollout-version.jsonl");
        fs::write(&path, rollout_log(&project, "thread", 10)).unwrap();
        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home));
        state.refresh(true).unwrap();
        state
            .set_monitoring(&project.to_string_lossy(), true)
            .unwrap();

        fs::write(&path, rollout_log(&project, "thread", 20)).unwrap();
        let fingerprint = Fingerprint::from_file(&File::open(&path).unwrap()).unwrap();
        let metadata = metadata_at(&path).unwrap().unwrap();
        state.files.lock().unwrap().metadata.insert(
            path.clone(),
            CachedMetadata {
                fingerprint,
                project: fs::canonicalize(&project)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                rollout: metadata,
            },
        );
        state.refresh(true).unwrap();
        assert_eq!(
            state.sessions(None).unwrap()[0]
                .usage
                .as_ref()
                .unwrap()
                .input,
            20
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn read_limit_error_marks_previous_usage_stale() {
        let root = test_path("stale-error");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let path = sessions.join("rollout-stale.jsonl");
        fs::write(&path, rollout_log(&project, "thread", 10)).unwrap();
        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home));
        state.refresh(true).unwrap();
        state
            .set_monitoring(&project.to_string_lossy(), true)
            .unwrap();

        state.files.lock().unwrap().metadata.clear();
        fs::write(&path, vec![b'x'; MAX_LINE_BYTES + 1]).unwrap();
        state.refresh(true).unwrap();
        let overview = state.overview().unwrap();
        assert!(overview.incomplete);
        assert_eq!(overview.source_error_count, 1);
        assert!(overview.usage.unwrap().incomplete);
        let session = state.sessions(None).unwrap().remove(0);
        assert!(session.incomplete);
        assert!(session.usage.unwrap().incomplete);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_rollouts_and_unreadable_directories_mark_usage_incomplete() {
        let root = test_path("missing-source");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let path = sessions.join("rollout-missing.jsonl");
        fs::write(&path, rollout_log(&project, "thread", 10)).unwrap();
        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home));
        state.refresh(true).unwrap();
        state
            .set_monitoring(&project.to_string_lossy(), true)
            .unwrap();

        state.files.lock().unwrap().metadata.clear();
        fs::remove_file(&path).unwrap();
        state.refresh(true).unwrap();
        assert_eq!(state.overview().unwrap().source_error_count, 1);
        assert!(state.sessions(None).unwrap()[0].incomplete);

        fs::remove_dir_all(root.join("codex/sessions")).unwrap();
        fs::write(root.join("codex/sessions"), b"not a directory").unwrap();
        state.refresh(true).unwrap();
        let overview = state.overview().unwrap();
        assert_eq!(overview.source_error_count, 1);
        assert!(overview.incomplete);
        assert!(state.sessions(None).unwrap()[0].incomplete);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn removed_codex_home_marks_existing_usage_incomplete() {
        let root = test_path("removed-codex-home");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        fs::write(
            sessions.join("rollout-removed-home.jsonl"),
            rollout_log(&project, "thread-removed-home", 10),
        )
        .unwrap();
        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home.clone()));
        state
            .set_monitoring(&project.to_string_lossy(), true)
            .unwrap();
        fs::remove_dir_all(home).unwrap();

        state.refresh(true).unwrap();

        let overview = state.overview().unwrap();
        assert!(overview.incomplete);
        assert_eq!(overview.source_error_count, 1);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn moving_rollout_to_archived_sessions_does_not_leave_a_missing_source_error() {
        let root = test_path("archive-move");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        let archive = home.join("archived_sessions");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let path = sessions.join("rollout-moved.jsonl");
        fs::write(&path, rollout_log(&project, "thread", 10)).unwrap();
        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home));
        state.refresh(true).unwrap();
        state
            .set_monitoring(&project.to_string_lossy(), true)
            .unwrap();

        fs::create_dir_all(&archive).unwrap();
        fs::rename(&path, archive.join("rollout-moved.jsonl")).unwrap();
        state.refresh(true).unwrap();
        let overview = state.overview().unwrap();
        assert_eq!(overview.source_error_count, 0);
        assert!(!overview.incomplete);
        assert_eq!(
            state.sessions(None).unwrap()[0]
                .usage
                .as_ref()
                .unwrap()
                .input,
            10
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn stable_read_fails_closed_while_a_writer_has_the_rollout_open() {
        let dir = test_path("stable-open");
        let path = dir.join("rollout-live.jsonl");
        fs::write(&path, b"{}").unwrap();
        let writer = fs::OpenOptions::new().write(true).open(&path).unwrap();
        assert!(open_stable_file(&path).is_err());
        drop(writer);

        let reader = open_stable_file(&path).unwrap();
        assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
        assert!(fs::rename(&path, dir.join("renamed.jsonl")).is_err());
        drop(reader);
        fs::remove_dir_all(dir).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn blocked_live_writer_marks_previous_snapshot_stale_until_read_succeeds() {
        let root = test_path("writer-block");
        let home = root.join("codex");
        let project = root.join("project");
        let sessions = home.join("sessions/2026/11/30");
        fs::create_dir_all(&sessions).unwrap();
        fs::create_dir_all(&project).unwrap();
        let path = sessions.join("rollout-live-writer.jsonl");
        fs::write(&path, rollout_log(&project, "thread", 10)).unwrap();
        let state = AppState::with_home(Store::open_in_memory().unwrap(), Some(home));
        state.refresh(true).unwrap();
        state
            .set_monitoring(&project.to_string_lossy(), true)
            .unwrap();

        let writer = fs::OpenOptions::new().write(true).open(&path).unwrap();
        state.refresh(true).unwrap();
        assert!(state.overview().unwrap().incomplete);
        assert!(state.sessions(None).unwrap()[0].incomplete);
        drop(writer);
        state.refresh(true).unwrap();
        assert!(!state.overview().unwrap().incomplete);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn quota_refresh_runs_on_blocking_pool() {
        let caller = thread::current().id();
        let (worker_tx, worker_rx) = mpsc::channel();
        let snapshot = tauri::async_runtime::block_on(run_quota_refresh(move || {
            worker_tx.send(thread::current().id()).unwrap();
            QuotaSnapshot {
                status: "ok".into(),
                detail: "test".into(),
                plan: None,
                primary_used_percent: None,
                primary_resets_at: None,
                secondary_used_percent: None,
                captured_at_ms: 0,
            }
        }));
        assert_ne!(worker_rx.recv().unwrap(), caller);
        assert_eq!(snapshot.status, "ok");
    }
}
