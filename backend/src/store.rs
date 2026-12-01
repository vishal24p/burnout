use std::{fs, path::Path};

use rusqlite::{params, Connection, OptionalExtension, Transaction};
use serde::Serialize;
use telemetry::{Consent, Rollout, TokenUsage};

// Version 3 adds local app settings. Version 2 databases migrate in place.
const SCHEMA_VERSION: i64 = 3;

#[derive(Debug)]
pub enum StoreError {
    Sqlite(rusqlite::Error),
    MissingThreadId,
    ProjectNotFound,
    UsageConsentRequired,
    RolloutProjectMismatch,
    ThreadProjectMismatch,
    UnsupportedSchemaVersion(i64),
    ProjectPathUnavailable,
    InvalidInput(&'static str),
    CounterOutOfRange,
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Sqlite(error) => write!(f, "{error}"),
            Self::MissingThreadId => f.write_str("rollout has no thread ID"),
            Self::ProjectNotFound => f.write_str("project consent is not set"),
            Self::UsageConsentRequired => f.write_str("project has no usage consent"),
            Self::RolloutProjectMismatch => {
                f.write_str("rollout working directory does not match project path")
            }
            Self::ThreadProjectMismatch => {
                f.write_str("thread is already associated with another project")
            }
            Self::UnsupportedSchemaVersion(version) => write!(
                f,
                "database schema version {version} requires explicit migration to version {SCHEMA_VERSION}"
            ),
            Self::ProjectPathUnavailable => {
                f.write_str("project path must resolve to an existing directory")
            }
            Self::InvalidInput(field) => write!(f, "{field} must not be empty or negative"),
            Self::CounterOutOfRange => f.write_str("token counter exceeds SQLite integer range"),
        }
    }
}

impl std::error::Error for StoreError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Sqlite(error) => Some(error),
            _ => None,
        }
    }
}

impl From<rusqlite::Error> for StoreError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

/// SQLite store. Timestamps are Unix milliseconds in UTC.
pub struct Store {
    connection: Connection,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectRecord {
    pub path: String,
    pub consent: String,
    pub updated_at: i64,
    pub session_count: i64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotals {
    pub input: i64,
    pub cached_input: i64,
    pub output: i64,
    pub reasoning: i64,
    pub cache_write_input: i64,
    pub incomplete: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub session_count: i64,
    pub usage: Option<UsageTotals>,
    pub incomplete: bool,
    pub source_error_count: usize,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionRecord {
    pub thread_id: String,
    pub project_path: String,
    pub parent_thread_id: Option<String>,
    pub forked_from_id: Option<String>,
    pub cwd: Option<String>,
    pub agent_role: Option<String>,
    pub agent_nickname: Option<String>,
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
    pub incomplete: bool,
    pub first_seen_at: i64,
    pub last_seen_at: i64,
    pub usage: Option<UsageTotals>,
}

impl Store {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let connection = Connection::open(path)?;
        Self::from_connection(connection)
    }

    pub fn open_in_memory() -> Result<Self, StoreError> {
        Self::from_connection(Connection::open_in_memory()?)
    }

    fn from_connection(connection: Connection) -> Result<Self, StoreError> {
        connection.execute_batch("PRAGMA foreign_keys = ON;")?;
        migrate(&connection)?;
        Ok(Self { connection })
    }

    /// Add or update explicit consent for a project path.
    pub fn set_project_consent(
        &self,
        project_path: &str,
        consent: Consent,
        updated_at: i64,
    ) -> Result<(), StoreError> {
        let project_path = project_path_key(project_path)?;
        validate_timestamp(updated_at, "updated_at")?;
        self.connection.execute(
            "INSERT INTO projects (path, consent, updated_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(path) DO UPDATE SET consent = excluded.consent, updated_at = excluded.updated_at",
            params![project_path, consent_name(consent), updated_at],
        )?;
        Ok(())
    }

    pub fn project_consent(&self, project_path: &str) -> Result<Option<Consent>, StoreError> {
        let project_path = project_path_key(project_path)?;
        Ok(self
            .connection
            .query_row(
                "SELECT consent FROM projects WHERE path = ?1",
                [project_path],
                |row| row.get::<_, String>(0),
            )
            .optional()?
            .map(|value| match value.as_str() {
                "metadata_only" => Consent::MetadataOnly,
                "usage_approved" => Consent::UsageApproved,
                _ => unreachable!("consent is constrained by the schema"),
            }))
    }

    pub fn list_projects(&self) -> Result<Vec<ProjectRecord>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT p.path, p.consent, p.updated_at, COUNT(s.thread_id)
             FROM projects p LEFT JOIN sessions s ON s.project_path = p.path
             GROUP BY p.path ORDER BY p.path",
        )?;
        let projects = statement
            .query_map([], |row| {
                Ok(ProjectRecord {
                    path: row.get(0)?,
                    consent: row.get(1)?,
                    updated_at: row.get(2)?,
                    session_count: row.get(3)?,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(projects)
    }

    pub fn overview(&self) -> Result<Overview, StoreError> {
        let session_count =
            self.connection
                .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))?;
        let usage = latest_usage(&self.connection, None)?;
        let approved_missing_snapshot: bool = self.connection.query_row(
            "SELECT EXISTS(
                 SELECT 1 FROM sessions s JOIN projects p ON p.path = s.project_path
                 WHERE p.consent = 'usage_approved' AND NOT EXISTS (
                     SELECT 1 FROM token_snapshots t WHERE t.thread_id = s.thread_id
                 )
             )",
            [],
            |row| row.get(0),
        )?;
        let incomplete =
            approved_missing_snapshot || usage.as_ref().is_some_and(|usage| usage.incomplete);
        Ok(Overview {
            session_count,
            usage,
            incomplete,
            source_error_count: 0,
        })
    }

    pub fn snapshot_sources(&self) -> Result<Vec<(String, String)>, StoreError> {
        let mut statement = self.connection.prepare(
            "SELECT snapshot_key, thread_id FROM (
                    SELECT snapshot_key, thread_id, ROW_NUMBER() OVER (
                        PARTITION BY thread_id ORDER BY id DESC
                    ) AS rank FROM token_snapshots
                 ) WHERE rank = 1",
        )?;
        let sources = statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<Result<_, _>>()?;
        Ok(sources)
    }

    pub fn sessions(&self, project_path: Option<&str>) -> Result<Vec<SessionRecord>, StoreError> {
        let project_path = project_path.map(project_path_key).transpose()?;
        let mut statement = self.connection.prepare(
            "WITH latest AS (
                 SELECT *, ROW_NUMBER() OVER (
                    PARTITION BY thread_id ORDER BY id DESC
                 ) AS rank FROM token_snapshots
             )
             SELECT s.thread_id, s.project_path, s.parent_thread_id, s.forked_from_id,
                    s.cwd, s.agent_role, s.agent_nickname, s.model, s.reasoning_effort,
                    s.incomplete, s.first_seen_at, s.last_seen_at,
                    t.input, t.cached_input, t.output, t.reasoning, t.cache_write_input,
                    t.incomplete, p.consent
             FROM sessions s LEFT JOIN latest t ON t.thread_id = s.thread_id AND t.rank = 1
             JOIN projects p ON p.path = s.project_path
             WHERE (?1 IS NULL OR s.project_path = ?1)
             ORDER BY s.last_seen_at DESC, s.thread_id",
        )?;
        let sessions = statement
            .query_map([project_path], |row| {
                let input: Option<i64> = row.get(12)?;
                let usage = input
                    .map(|input| -> rusqlite::Result<UsageTotals> {
                        Ok(UsageTotals {
                            input,
                            cached_input: row.get(13)?,
                            output: row.get(14)?,
                            reasoning: row.get(15)?,
                            cache_write_input: row.get(16)?,
                            incomplete: row.get::<_, Option<i64>>(17)?.unwrap_or(0) != 0,
                        })
                    })
                    .transpose()?;
                Ok(SessionRecord {
                    thread_id: row.get(0)?,
                    project_path: row.get(1)?,
                    parent_thread_id: row.get(2)?,
                    forked_from_id: row.get(3)?,
                    cwd: row.get(4)?,
                    agent_role: row.get(5)?,
                    agent_nickname: row.get(6)?,
                    model: row.get(7)?,
                    reasoning_effort: row.get(8)?,
                    incomplete: row.get::<_, i64>(9)? != 0
                        || usage.as_ref().is_some_and(|u| u.incomplete)
                        || (row.get::<_, String>(18)? == "usage_approved" && usage.is_none()),
                    first_seen_at: row.get(10)?,
                    last_seen_at: row.get(11)?,
                    usage,
                })
            })?
            .collect::<Result<_, _>>()?;
        Ok(sessions)
    }

    /// Store only parser-approved session metadata. No rollout content is accepted.
    pub fn upsert_session(
        &self,
        project_path: &str,
        rollout: &Rollout,
        observed_at: i64,
    ) -> Result<(), StoreError> {
        validate_timestamp(observed_at, "observed_at")?;
        let thread_id = rollout
            .thread_id
            .as_deref()
            .ok_or(StoreError::MissingThreadId)?;
        let project_path = project_path_key(project_path)?;
        let tx = self.connection.unchecked_transaction()?;
        require_project(&tx, &project_path)?;
        upsert_session_row(&tx, &project_path, thread_id, rollout, observed_at)?;
        tx.commit()?;
        Ok(())
    }

    /// Store one approved cumulative snapshot. Snapshots represent cumulative rollout totals,
    /// not additive events; readers must select the latest ingested version per thread.
    /// Re-observing an old source version advances its ingestion time.
    pub fn ingest_snapshot(
        &self,
        project_path: &str,
        snapshot_key: &str,
        rollout: &Rollout,
        captured_at: i64,
    ) -> Result<bool, StoreError> {
        validate_text(snapshot_key, "snapshot_key")?;
        validate_timestamp(captured_at, "captured_at")?;
        let thread_id = rollout
            .thread_id
            .as_deref()
            .ok_or(StoreError::MissingThreadId)?;
        let project_path = project_path_key(project_path)?;
        let tx = self.connection.unchecked_transaction()?;
        if require_project(&tx, &project_path)? != Consent::UsageApproved {
            return Err(StoreError::UsageConsentRequired);
        }
        upsert_session_row(&tx, &project_path, thread_id, rollout, captured_at)?;
        let usage = sqlite_usage(&rollout.usage)?;
        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM token_snapshots WHERE thread_id = ?1 AND snapshot_key = ?2",
                params![thread_id, snapshot_key],
                |row| row.get(0),
            )
            .optional()?;
        let inserted = if let Some(id) = existing {
            tx.execute(
                "UPDATE token_snapshots SET id = (SELECT COALESCE(MAX(id), 0) + 1 FROM token_snapshots),
                 captured_at = ?2, input = ?3, cached_input = ?4,
                 output = ?5, reasoning = ?6, cache_write_input = ?7, incomplete = ?8
                 WHERE id = ?1",
                params![
                    id,
                    captured_at,
                    usage[0],
                    usage[1],
                    usage[2],
                    usage[3],
                    usage[4],
                    i64::from(rollout.incomplete),
                ],
            )?;
            false
        } else {
            tx.execute(
                "INSERT INTO token_snapshots
                 (thread_id, snapshot_key, captured_at, input, cached_input, output, reasoning, cache_write_input, incomplete)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
                params![
                    thread_id,
                    snapshot_key,
                    captured_at,
                    usage[0], usage[1], usage[2], usage[3], usage[4],
                    i64::from(rollout.incomplete),
                ],
            )?;
            true
        };
        tx.commit()?;
        Ok(inserted)
    }

    pub fn setting(&self, key: &str) -> Result<Option<String>, StoreError> {
        validate_text(key, "setting_key")?;
        Ok(self
            .connection
            .query_row(
                "SELECT value FROM app_settings WHERE key = ?1",
                [key],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<(), StoreError> {
        validate_text(key, "setting_key")?;
        self.connection.execute(
            "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }
}

fn latest_usage(
    connection: &Connection,
    project_path: Option<&str>,
) -> Result<Option<UsageTotals>, StoreError> {
    connection
        .query_row(
            "WITH latest AS (
             SELECT t.*, s.project_path, ROW_NUMBER() OVER (
             PARTITION BY t.thread_id ORDER BY t.id DESC
             ) AS rank FROM token_snapshots t JOIN sessions s ON s.thread_id = t.thread_id
         )
         SELECT COUNT(*), COALESCE(SUM(input), 0), COALESCE(SUM(cached_input), 0),
                COALESCE(SUM(output), 0), COALESCE(SUM(reasoning), 0),
                COALESCE(SUM(cache_write_input), 0), COALESCE(MAX(incomplete), 0)
         FROM latest WHERE rank = 1 AND (?1 IS NULL OR project_path = ?1)",
            [project_path],
            |row| {
                let count: i64 = row.get(0)?;
                let input = row.get(1)?;
                let cached_input = row.get(2)?;
                let output = row.get(3)?;
                let reasoning = row.get(4)?;
                let cache_write_input = row.get(5)?;
                let incomplete = row.get::<_, i64>(6)? != 0;
                Ok((count > 0).then_some(UsageTotals {
                    input,
                    cached_input,
                    output,
                    reasoning,
                    cache_write_input,
                    incomplete,
                }))
            },
        )
        .map_err(StoreError::from)
}

fn migrate(connection: &Connection) -> Result<(), StoreError> {
    let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
    if version != 0 && version != 2 && version != SCHEMA_VERSION {
        return Err(StoreError::UnsupportedSchemaVersion(version));
    }
    if version == 0 {
        let tx = connection.unchecked_transaction()?;
        tx.execute_batch(
            "CREATE TABLE projects (
                 path TEXT PRIMARY KEY NOT NULL,
                 consent TEXT NOT NULL CHECK (consent IN ('metadata_only', 'usage_approved')),
                 updated_at INTEGER NOT NULL CHECK (updated_at >= 0)
             );
             CREATE TABLE sessions (
                 thread_id TEXT PRIMARY KEY NOT NULL,
                 project_path TEXT NOT NULL REFERENCES projects(path),
                 parent_thread_id TEXT,
                 forked_from_id TEXT,
                 cwd TEXT,
                 agent_role TEXT,
                 agent_nickname TEXT,
                 model TEXT,
                 reasoning_effort TEXT,
                 incomplete INTEGER NOT NULL CHECK (incomplete IN (0, 1)),
                 first_seen_at INTEGER NOT NULL CHECK (first_seen_at >= 0),
                 last_seen_at INTEGER NOT NULL CHECK (last_seen_at >= 0),
                 updated_at INTEGER NOT NULL CHECK (updated_at >= 0)
             );
             CREATE TABLE token_snapshots (
                 id INTEGER PRIMARY KEY,
                 thread_id TEXT NOT NULL REFERENCES sessions(thread_id),
                 snapshot_key TEXT NOT NULL,
                 captured_at INTEGER NOT NULL CHECK (captured_at >= 0),
                 input INTEGER NOT NULL CHECK (input >= 0),
                 cached_input INTEGER NOT NULL CHECK (cached_input >= 0),
                 output INTEGER NOT NULL CHECK (output >= 0),
                 reasoning INTEGER NOT NULL CHECK (reasoning >= 0),
                 cache_write_input INTEGER NOT NULL CHECK (cache_write_input >= 0),
                 incomplete INTEGER NOT NULL CHECK (incomplete IN (0, 1)),
                 UNIQUE (thread_id, snapshot_key)
             );
             CREATE INDEX token_snapshots_captured_at ON token_snapshots(captured_at);
             CREATE TABLE app_settings (
                 key TEXT PRIMARY KEY NOT NULL,
                 value TEXT NOT NULL
             );
             PRAGMA user_version = 3;",
        )?;
        tx.commit()?;
        return Ok(());
    }
    if version == 2 {
        let tx = connection.unchecked_transaction()?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS app_settings (
                 key TEXT PRIMARY KEY NOT NULL,
                 value TEXT NOT NULL
             );
             PRAGMA user_version = 3;",
        )?;
        tx.commit()?;
    }
    Ok(())
}

fn require_project(tx: &Transaction<'_>, project_path: &str) -> Result<Consent, StoreError> {
    let project_path = project_path_key(project_path)?;
    let consent = tx
        .query_row(
            "SELECT consent FROM projects WHERE path = ?1",
            [project_path],
            |row| row.get::<_, String>(0),
        )
        .optional()?
        .ok_or(StoreError::ProjectNotFound)?;
    Ok(if consent == "usage_approved" {
        Consent::UsageApproved
    } else {
        Consent::MetadataOnly
    })
}

fn upsert_session_row(
    tx: &Transaction<'_>,
    project_path: &str,
    thread_id: &str,
    rollout: &Rollout,
    observed_at: i64,
) -> Result<(), StoreError> {
    validate_text(thread_id, "thread_id")?;
    if !same_project_path(rollout.cwd.as_deref().unwrap_or_default(), project_path) {
        return Err(StoreError::RolloutProjectMismatch);
    }
    let existing_project: Option<String> = tx
        .query_row(
            "SELECT project_path FROM sessions WHERE thread_id = ?1",
            [thread_id],
            |row| row.get(0),
        )
        .optional()?;
    if existing_project
        .as_deref()
        .is_some_and(|path| path != project_path)
    {
        return Err(StoreError::ThreadProjectMismatch);
    }
    tx.execute(
        "INSERT INTO sessions
         (thread_id, project_path, parent_thread_id, forked_from_id, cwd, agent_role, agent_nickname, model, reasoning_effort, incomplete, first_seen_at, last_seen_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?11, ?11)
         ON CONFLICT(thread_id) DO UPDATE SET
             project_path = excluded.project_path,
             parent_thread_id = COALESCE(excluded.parent_thread_id, sessions.parent_thread_id),
             forked_from_id = COALESCE(excluded.forked_from_id, sessions.forked_from_id),
             cwd = COALESCE(excluded.cwd, sessions.cwd),
             agent_role = COALESCE(excluded.agent_role, sessions.agent_role),
             agent_nickname = COALESCE(excluded.agent_nickname, sessions.agent_nickname),
             model = COALESCE(excluded.model, sessions.model),
             reasoning_effort = COALESCE(excluded.reasoning_effort, sessions.reasoning_effort),
             incomplete = excluded.incomplete,
             first_seen_at = MIN(sessions.first_seen_at, excluded.first_seen_at),
             last_seen_at = MAX(sessions.last_seen_at, excluded.last_seen_at),
             updated_at = MAX(sessions.updated_at, excluded.updated_at)",
        params![
            thread_id,
            project_path,
            rollout.parent_thread_id,
            rollout.forked_from_id,
            rollout.cwd,
            rollout.agent_role,
            rollout.agent_nickname,
            rollout.model,
            rollout.reasoning_effort,
            i64::from(rollout.incomplete),
            observed_at,
        ],
    )?;
    Ok(())
}

/// Canonicalize existing directories. Unresolved paths fail closed because their identity is unknown.
fn project_path_key(path: &str) -> Result<String, StoreError> {
    validate_text(path, "project_path")?;
    let canonical = fs::canonicalize(path).map_err(|_| StoreError::ProjectPathUnavailable)?;
    if !canonical.is_dir() {
        return Err(StoreError::ProjectPathUnavailable);
    }
    let normalized = canonical.to_string_lossy().replace('/', "\\");
    let mut normalized = normalized;
    while normalized.ends_with('\\') && !(normalized.len() == 3 && normalized.as_bytes()[1] == b':')
    {
        normalized.pop();
    }
    Ok(normalized)
}

fn same_project_path(left: &str, right: &str) -> bool {
    match (project_path_key(left), project_path_key(right)) {
        (Ok(left), Ok(right)) => left == right,
        _ => false,
    }
}

fn sqlite_usage(usage: &TokenUsage) -> Result<[i64; 5], StoreError> {
    let convert = |counter| i64::try_from(counter).map_err(|_| StoreError::CounterOutOfRange);
    Ok([
        convert(usage.input)?,
        convert(usage.cached_input)?,
        convert(usage.output)?,
        convert(usage.reasoning)?,
        convert(usage.cache_write_input)?,
    ])
}

fn consent_name(consent: Consent) -> &'static str {
    match consent {
        Consent::MetadataOnly => "metadata_only",
        Consent::UsageApproved => "usage_approved",
    }
}

fn validate_text(value: &str, field: &'static str) -> Result<(), StoreError> {
    if value.trim().is_empty() {
        Err(StoreError::InvalidInput(field))
    } else {
        Ok(())
    }
}

fn validate_timestamp(value: i64, field: &'static str) -> Result<(), StoreError> {
    if value < 0 {
        Err(StoreError::InvalidInput(field))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestProject(std::path::PathBuf);

    impl TestProject {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("burnout-store-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&path).unwrap();
            Self(std::fs::canonicalize(path).unwrap())
        }

        fn path(&self) -> String {
            self.0.to_string_lossy().into_owned()
        }
    }

    impl Drop for TestProject {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn rollout(project_path: &str) -> Rollout {
        Rollout {
            thread_id: Some("thread-1".into()),
            parent_thread_id: Some("parent-1".into()),
            cwd: Some(project_path.into()),
            agent_role: Some("worker".into()),
            agent_nickname: Some("Scout".into()),
            model: Some("model-x".into()),
            reasoning_effort: Some("medium".into()),
            usage: TokenUsage {
                input: 120,
                cached_input: 20,
                output: 30,
                reasoning: 10,
                cache_write_input: 4,
            },
            ..Rollout::default()
        }
    }

    #[test]
    fn migrates_and_persists_consent_sessions_and_snapshots() {
        let project = TestProject::new("migrates");
        let project_path = project.path();
        let store = Store::open_in_memory().unwrap();
        store
            .set_project_consent(&project_path, Consent::UsageApproved, 100)
            .unwrap();
        assert_eq!(
            store.project_consent(&project_path).unwrap(),
            Some(Consent::UsageApproved)
        );

        let parsed = rollout(&project_path);
        assert!(store
            .ingest_snapshot(&project_path, "file:offset:1", &parsed, 200)
            .unwrap());
        assert!(!store
            .ingest_snapshot(&project_path, "file:offset:1", &parsed, 200)
            .unwrap());

        let session = store.connection.query_row(
            "SELECT parent_thread_id, agent_role, agent_nickname, first_seen_at, last_seen_at FROM sessions WHERE thread_id = 'thread-1'",
            [],
            |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?, row.get::<_, String>(2)?, row.get::<_, i64>(3)?, row.get::<_, i64>(4)?)),
        ).unwrap();
        assert_eq!(
            session,
            ("parent-1".into(), "worker".into(), "Scout".into(), 200, 200)
        );
        let count: i64 = store
            .connection
            .query_row("SELECT COUNT(*) FROM token_snapshots", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
        assert_eq!(
            store
                .connection
                .pragma_query_value(None, "user_version", |row| row.get::<_, i64>(0))
                .unwrap(),
            SCHEMA_VERSION
        );
    }

    #[test]
    fn overview_and_sessions_use_latest_cumulative_snapshot_per_thread() {
        let project = TestProject::new("latest-snapshot");
        let project_path = project.path();
        let store = Store::open_in_memory().unwrap();
        store
            .set_project_consent(&project_path, Consent::UsageApproved, 100)
            .unwrap();
        let first = rollout(&project_path);
        store
            .ingest_snapshot(&project_path, "source:100", &first, 300)
            .unwrap();
        let mut latest = first;
        latest.usage.input = 150;
        latest.usage.output = 50;
        store
            .ingest_snapshot(&project_path, "source:200", &latest, 200)
            .unwrap();

        let overview = store.overview().unwrap();
        assert_eq!(overview.session_count, 1);
        let usage = overview.usage.unwrap();
        assert_eq!(usage.input, 150);
        assert_eq!(usage.output, 50);
        let sessions = store.sessions(Some(&project_path)).unwrap();
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].usage.as_ref().unwrap().input, 150);
    }

    #[test]
    fn reobserved_old_source_version_becomes_latest_without_duplicate_rows() {
        let project = TestProject::new("source-reversion");
        let project_path = project.path();
        let store = Store::open_in_memory().unwrap();
        store
            .set_project_consent(&project_path, Consent::UsageApproved, 100)
            .unwrap();
        let mut first = rollout(&project_path);
        first.usage.input = 10;
        let mut second = rollout(&project_path);
        second.usage.input = 20;
        store
            .ingest_snapshot(&project_path, "source:version-a", &first, 100)
            .unwrap();
        store
            .ingest_snapshot(&project_path, "source:version-b", &second, 200)
            .unwrap();
        assert!(!store
            .ingest_snapshot(&project_path, "source:version-a", &first, 300)
            .unwrap());

        let overview = store.overview().unwrap();
        assert_eq!(overview.usage.unwrap().input, 10);
        let snapshots: i64 = store
            .connection
            .query_row("SELECT COUNT(*) FROM token_snapshots", [], |row| row.get(0))
            .unwrap();
        assert_eq!(snapshots, 2);
    }

    #[test]
    fn overview_marks_approved_sessions_without_snapshots_incomplete() {
        let project = TestProject::new("missing-snapshot");
        let project_path = project.path();
        let store = Store::open_in_memory().unwrap();
        store
            .set_project_consent(&project_path, Consent::UsageApproved, 100)
            .unwrap();
        store
            .upsert_session(&project_path, &rollout(&project_path), 200)
            .unwrap();

        let overview = store.overview().unwrap();
        assert!(overview.usage.is_none());
        assert!(overview.incomplete);
        assert!(store.sessions(None).unwrap()[0].incomplete);
    }

    #[test]
    fn metadata_only_consent_blocks_token_snapshots() {
        let project = TestProject::new("metadata-only");
        let project_path = project.path();
        let store = Store::open_in_memory().unwrap();
        store
            .set_project_consent(&project_path, Consent::MetadataOnly, 100)
            .unwrap();
        assert!(matches!(
            store.ingest_snapshot(&project_path, "snapshot-1", &rollout(&project_path), 200),
            Err(StoreError::UsageConsentRequired)
        ));
    }

    #[test]
    fn rejects_usage_without_a_project_record() {
        let project = TestProject::new("unapproved");
        let project_path = project.path();
        let store = Store::open_in_memory().unwrap();
        assert!(matches!(
            store.ingest_snapshot(&project_path, "snapshot-1", &rollout(&project_path), 200),
            Err(StoreError::ProjectNotFound)
        ));
    }

    #[test]
    fn rejects_rollout_from_another_project_before_writing() {
        let project = TestProject::new("mismatch");
        let project_path = project.path();
        let other = TestProject::new("mismatch-other");
        let store = Store::open_in_memory().unwrap();
        store
            .set_project_consent(&project_path, Consent::UsageApproved, 100)
            .unwrap();
        assert!(matches!(
            store.ingest_snapshot(&project_path, "snapshot-1", &rollout(&other.path()), 200),
            Err(StoreError::RolloutProjectMismatch)
        ));
        let sessions: i64 = store
            .connection
            .query_row("SELECT COUNT(*) FROM sessions", [], |row| row.get(0))
            .unwrap();
        assert_eq!(sessions, 0);
    }

    #[test]
    fn thread_cannot_move_between_projects() {
        let project = TestProject::new("thread-owner");
        let project_path = project.path();
        let other = TestProject::new("thread-other");
        let other_path = other.path();
        let store = Store::open_in_memory().unwrap();
        store
            .set_project_consent(&project_path, Consent::UsageApproved, 100)
            .unwrap();
        store
            .set_project_consent(&other_path, Consent::UsageApproved, 100)
            .unwrap();
        let first = rollout(&project_path);
        store
            .ingest_snapshot(&project_path, "snapshot-1", &first, 200)
            .unwrap();
        assert!(matches!(
            store.ingest_snapshot(&other_path, "snapshot-2", &rollout(&other_path), 300),
            Err(StoreError::ThreadProjectMismatch)
        ));
        let path: String = store
            .connection
            .query_row(
                "SELECT project_path FROM sessions WHERE thread_id = 'thread-1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(path, project_path);
    }

    #[test]
    fn newer_schema_version_is_rejected() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
            .unwrap();
        assert!(matches!(
            Store::from_connection(connection),
            Err(StoreError::UnsupportedSchemaVersion(4))
        ));
    }

    #[test]
    fn pre_release_schema_one_is_rejected_without_touching_its_data() {
        let connection = Connection::open_in_memory().unwrap();
        connection
            .execute_batch(
                "CREATE TABLE preserved (value TEXT); INSERT INTO preserved VALUES ('keep');",
            )
            .unwrap();
        connection.pragma_update(None, "user_version", 1).unwrap();
        assert!(matches!(
            migrate(&connection),
            Err(StoreError::UnsupportedSchemaVersion(1))
        ));
        let value: String = connection
            .query_row("SELECT value FROM preserved", [], |row| row.get(0))
            .unwrap();
        assert_eq!(value, "keep");
    }

    #[test]
    fn consent_downgrade_preserves_history_and_blocks_new_snapshots() {
        let project = TestProject::new("downgrade");
        let project_path = project.path();
        let store = Store::open_in_memory().unwrap();
        store
            .set_project_consent(&project_path, Consent::UsageApproved, 100)
            .unwrap();
        store
            .ingest_snapshot(&project_path, "snapshot-1", &rollout(&project_path), 200)
            .unwrap();
        store
            .set_project_consent(&project_path, Consent::MetadataOnly, 300)
            .unwrap();
        assert!(matches!(
            store.ingest_snapshot(&project_path, "snapshot-2", &rollout(&project_path), 400),
            Err(StoreError::UsageConsentRequired)
        ));
        let snapshots: i64 = store
            .connection
            .query_row("SELECT COUNT(*) FROM token_snapshots", [], |row| row.get(0))
            .unwrap();
        assert_eq!(snapshots, 1);
    }

    #[test]
    fn consent_uses_canonical_path_identity_and_fails_closed_for_case_aliases() {
        let project = TestProject::new("consent-identity");
        let path = project.path();
        let alternate = path.to_uppercase();
        let alternate_identity = std::fs::canonicalize(&alternate)
            .ok()
            .map(|resolved| resolved.to_string_lossy().into_owned());

        let store = Store::open_in_memory().unwrap();
        store
            .set_project_consent(&path, Consent::UsageApproved, 100)
            .unwrap();
        if alternate_identity.as_deref() == Some(path.as_str()) {
            assert_eq!(
                store.project_consent(&alternate).unwrap(),
                Some(Consent::UsageApproved)
            );
            store
                .set_project_consent(&alternate, Consent::MetadataOnly, 200)
                .unwrap();
            assert_eq!(
                store.project_consent(&path).unwrap(),
                Some(Consent::MetadataOnly)
            );
        } else if alternate_identity.is_some() {
            assert_eq!(store.project_consent(&alternate).unwrap(), None);
            store
                .set_project_consent(&alternate, Consent::MetadataOnly, 200)
                .unwrap();
            assert_eq!(
                store.project_consent(&path).unwrap(),
                Some(Consent::UsageApproved)
            );
        } else {
            assert!(matches!(
                store.project_consent(&alternate),
                Err(StoreError::ProjectPathUnavailable)
            ));
            assert!(matches!(
                store.set_project_consent(&alternate, Consent::MetadataOnly, 200),
                Err(StoreError::ProjectPathUnavailable)
            ));
            assert_eq!(
                store.project_consent(&path).unwrap(),
                Some(Consent::UsageApproved)
            );
        }
        let offline_alias = format!("{path}-offline-alias");
        assert!(matches!(
            store.set_project_consent(&offline_alias, Consent::MetadataOnly, 300),
            Err(StoreError::ProjectPathUnavailable)
        ));
        assert!(matches!(
            store.project_consent(&offline_alias),
            Err(StoreError::ProjectPathUnavailable)
        ));
        assert!(matches!(
            store.ingest_snapshot(&offline_alias, "snapshot-1", &rollout(&path), 400),
            Err(StoreError::ProjectPathUnavailable)
        ));
    }

    #[test]
    fn persists_records_across_reopen() {
        let project = TestProject::new("durable");
        let project_path = project.path();
        let path = std::env::temp_dir().join(format!(
            "burnout-store-{}-{}.sqlite",
            std::process::id(),
            std::thread::current()
                .name()
                .unwrap_or("test")
                .replace(':', "-")
        ));
        {
            let store = Store::open(&path).unwrap();
            store
                .set_project_consent(&project_path, Consent::UsageApproved, 100)
                .unwrap();
            store
                .ingest_snapshot(&project_path, "file:offset:1", &rollout(&project_path), 200)
                .unwrap();
        }
        let store = Store::open(&path).unwrap();
        assert_eq!(
            store.project_consent(&project_path).unwrap(),
            Some(Consent::UsageApproved)
        );
        let snapshots: i64 = store
            .connection
            .query_row("SELECT COUNT(*) FROM token_snapshots", [], |row| row.get(0))
            .unwrap();
        assert_eq!(snapshots, 1);
        drop(store);
        std::fs::remove_file(path).unwrap();
    }
}
