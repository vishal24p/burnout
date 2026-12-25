use serde::{Deserialize, Serialize};
use serde_json::{Value, value::RawValue};
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
struct Envelope<'a> {
    #[serde(rename = "type", default)]
    kind: Option<String>,
    #[serde(borrow)]
    payload: Option<&'a RawValue>,
    timestamp: Option<String>,
}
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::{self, BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{SystemTime, UNIX_EPOCH},
};

const MAX_LINE: usize = 1024 * 1024;

struct HashingReader<R> {
    inner: R,
    hash: Sha256,
}

impl<R: Read> Read for HashingReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let count = self.inner.read(buf)?;
        self.hash.update(&buf[..count]);
        Ok(count)
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Usage {
    pub model: String,
    pub effort: String,
    pub tokens: u64,
    pub input_tokens: Option<u64>,
    pub cached_input_tokens: Option<u64>,
    pub output_tokens: Option<u64>,
    pub estimated_credits: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct Session {
    pub id: String,
    pub cwd: String,
    pub timestamp: String,
    pub role: Option<String>,
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    parent_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    root_id: Option<String>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    lineage_conflict: bool,
    #[serde(skip)]
    response_owned_usage: bool,
    #[serde(skip)]
    agent_nickname: Option<String>,
    pub usage: Vec<Usage>,
    pub partial: bool,
    #[serde(default)]
    pub latest_turn_interrupted: bool,
}

impl Session {
    pub fn total(&self) -> u64 {
        self.usage
            .iter()
            .fold(0, |total, u| total.saturating_add(u.tokens))
    }
}

// Standard-rate estimate, OpenAI rate card accessed 2026-12-18; not credits charged.
fn estimate_credits(
    model: &str,
    input: Option<u64>,
    cached: Option<u64>,
    output: Option<u64>,
) -> Option<f64> {
    let (i, c, o) = (input?, cached?, output?);
    let (ir, cr, or) = match model {
        "gpt-6.3-astra" | "gpt-6.2-astra" => (200.0, 10.0, 1000.0),
        "gpt-6-astra" => (250.0, 25.0, 1250.0),
        "gpt-6.2-sol" | "gpt-6.1-sol" => (50.0, 2.5, 250.0),
        "gpt-5.6-sol" => (125.0, 12.5, 750.0),
        "gpt-5.6-terra" => (50.0, 5.0, 300.0),
        "gpt-5.6-luna" => (5.0, 0.5, 30.0),
        "gpt-6.1-terra" => (25.0, 1.25, 125.0),
        "gpt-6-sol" => (50.0, 5.0, 250.0),
        "gpt-6-luna" => (2.5, 0.25, 12.5),
        "gpt-5.3-codex" | "gpt-5.2" => (43.75, 4.375, 350.0),
        _ => return None,
    };
    Some(((i.checked_sub(c)? as f64) * ir + (c as f64) * cr + (o as f64) * or) / 1_000_000.0)
}

type TokenParts = (u64, u64, u64);

fn token_parts(value: &Value) -> Option<TokenParts> {
    Some((
        value["input_tokens"].as_u64()?,
        value["cached_input_tokens"].as_u64()?,
        value["output_tokens"].as_u64()?,
    ))
}

fn add_usage(
    target: &mut Vec<Usage>,
    model: &str,
    effort: &str,
    tokens: u64,
    parts: Option<TokenParts>,
) {
    if tokens == 0 {
        return;
    }
    let index = target
        .iter()
        .position(|u| u.model == model && u.effort == effort);
    let u = if let Some(index) = index {
        &mut target[index]
    } else {
        target.push(Usage {
            model: model.to_owned(),
            effort: effort.to_owned(),
            tokens: 0,
            input_tokens: Some(0),
            cached_input_tokens: Some(0),
            output_tokens: Some(0),
            estimated_credits: None,
        });
        target.last_mut().expect("inserted usage")
    };
    u.tokens = u.tokens.saturating_add(tokens);
    if let (Some((i, c, o)), Some(old_i), Some(old_c), Some(old_o)) = (
        parts,
        u.input_tokens,
        u.cached_input_tokens,
        u.output_tokens,
    ) {
        u.input_tokens = old_i.checked_add(i);
        u.cached_input_tokens = old_c.checked_add(c);
        u.output_tokens = old_o.checked_add(o);
    } else {
        u.input_tokens = None;
        u.cached_input_tokens = None;
        u.output_tokens = None;
    }
    u.estimated_credits = estimate_credits(
        model,
        u.input_tokens,
        u.cached_input_tokens,
        u.output_tokens,
    );
}

fn merge_link<T: Eq>(slot: &mut Option<T>, incoming: Option<T>) -> bool {
    let Some(incoming) = incoming else {
        return false;
    };
    if let Some(existing) = slot.as_ref() {
        return existing != &incoming;
    }
    *slot = Some(incoming);
    false
}

fn lineage_id(value: &Value) -> Option<&str> {
    value
        .as_str()
        .filter(|s| !s.trim().is_empty() && !s.chars().any(char::is_control))
}

fn record_root(session: &mut Session, payload: &Value) {
    session.lineage_conflict |= merge_link(
        &mut session.root_id,
        lineage_id(&payload["session_id"]).map(str::to_owned),
    );
}

fn record_lineage(session: &mut Session, payload: &Value) {
    let direct = lineage_id(&payload["parent_thread_id"]);
    let spawn = payload
        .pointer("/source/subagent/thread_spawn/parent_thread_id")
        .and_then(lineage_id);
    for parent in [direct, spawn] {
        session.lineage_conflict |= merge_link(&mut session.parent_id, parent.map(str::to_owned));
    }
    record_root(session, payload);
}

fn recorded_role(payload: &Value) -> Result<Option<&str>, ()> {
    for fields in [
        [
            payload.get("agent_role"),
            payload.pointer("/source/subagent/thread_spawn/agent_role"),
        ],
        [
            payload.get("agent_type"),
            payload.pointer("/source/subagent/thread_spawn/agent_type"),
        ],
    ] {
        let mut roles = fields.into_iter().flatten().filter_map(lineage_id);
        if let Some(role) = roles.next() {
            return if roles.any(|other| other != role) {
                Err(())
            } else {
                Ok(Some(role))
            };
        }
    }
    Ok(None)
}

fn record_role(session: &mut Session, payload: &Value, conflict: &mut bool) {
    match recorded_role(payload) {
        Err(()) => *conflict = true,
        Ok(role) if !*conflict => {
            *conflict |= merge_link(&mut session.role, role.map(str::to_owned));
        }
        _ => {}
    }
    if *conflict {
        session.role = None;
        session.partial = true;
    }
}

fn recorded_source_role(payload: &Value) -> Result<Option<&'static str>, ()> {
    let subagent = payload["source"].get("subagent").is_some_and(|v| !v.is_null());
    match payload["thread_source"].as_str() {
        Some("user") if subagent => Err(()),
        Some("user") => Ok(Some("Main agent")),
        Some("subagent") => Ok(Some("Subagent (role not recorded)")),
        Some(_) => Ok(None),
        None if subagent => Ok(Some("Subagent (role not recorded)")),
        None if matches!(payload["source"].as_str(), Some("cli" | "vscode" | "exec" | "mcp")) => {
            Ok(Some("Main agent"))
        }
        None => Ok(None),
    }
}

fn record_source_role(
    slot: &mut Option<&'static str>,
    conflict: &mut bool,
    payload: &Value,
) {
    match recorded_source_role(payload) {
        Ok(role) => *conflict |= merge_link(slot, role),
        Err(()) => *conflict = true,
    }
}

pub fn parse(mut input: impl BufRead) -> io::Result<Option<Session>> {
    let mut s = Session::default();
    let mut line = Vec::with_capacity(4096);
    let (mut model, mut effort) = ("Unknown model".to_owned(), "Unknown effort".to_owned());
    let mut total = 0u64;
    let mut categories: Option<(u64, u64, u64)> = Some((0, 0, 0));
    let mut legacy_partial = false;
    let mut categories_complete = true;
    let mut turn_id: Option<String> = None;
    let mut linked_fork = false;
    let mut copied_fork = false;
    let mut records = Vec::new();
    let mut responses = HashSet::new();
    let mut exact_total = 0u64;
    let mut expected_recorded_total = 0u64;
    let mut recorded_partial = false;
    let mut role_conflict = false;
    let mut source_role = None;
    let mut source_conflict = false;
    loop {
        line.clear();
        if (&mut input)
            .take((MAX_LINE + 1) as u64)
            .read_until(b'\n', &mut line)?
            == 0
        {
            break;
        }
        if line.len() > MAX_LINE {
            if line.last() != Some(&b'\n') {
                input.skip_until(b'\n')?;
            }
            s.partial = true;
            continue;
        }
        let Ok(v) = serde_json::from_slice::<Envelope>(&line) else {
            s.partial = true;
            continue;
        };
        let kind = v.kind.as_deref();
        if !matches!(
            kind,
            Some("session_meta" | "turn_context" | "event_msg" | "token_usage_record")
        ) {
            continue;
        }
        let Some(raw) = v.payload else {
            continue;
        };
        if kind == Some("event_msg") {
            let Ok(event) = serde_json::from_str::<Envelope>(raw.get()) else {
                s.partial = true;
                continue;
            };
            // Codex's recorded event names, not process activity or inferred outcomes.
            match event.kind.as_deref() {
                Some("turn_aborted") => {
                    s.latest_turn_interrupted = true;
                    continue;
                }
                Some("task_started" | "turn_started" | "task_complete" | "turn_complete") => {
                    s.latest_turn_interrupted = false;
                    continue;
                }
                Some("token_count") => {}
                _ => continue,
            }
        }
        let Ok(p) = serde_json::from_str::<Value>(raw.get()) else {
            continue;
        };
        match kind {
            Some("session_meta") if s.id.is_empty() => {
                record_lineage(&mut s, &p);
                copied_fork = lineage_id(&p["forked_from_id"]).is_some();
                linked_fork = copied_fork && s.parent_id.is_some();
                s.agent_nickname = p["agent_nickname"]
                    .as_str()
                    .filter(|v| !v.trim().is_empty() && !v.chars().any(char::is_control))
                    .map(str::to_owned);
                record_role(&mut s, &p, &mut role_conflict);
                record_source_role(&mut source_role, &mut source_conflict, &p);
                s.id = p["id"].as_str().unwrap_or_default().to_owned();
                s.cwd = p["cwd"].as_str().unwrap_or_default().to_owned();
                s.timestamp = p["timestamp"]
                    .as_str()
                    .or(v.timestamp.as_deref())
                    .unwrap_or_default()
                    .to_owned();
            }
            Some("session_meta") if p["id"].as_str() == Some(s.id.as_str()) => {
                record_lineage(&mut s, &p);
                copied_fork |= lineage_id(&p["forked_from_id"]).is_some();
                record_role(&mut s, &p, &mut role_conflict);
                record_source_role(&mut source_role, &mut source_conflict, &p);
            }
            Some("session_meta")
                if s.parent_id
                    .as_deref()
                    .is_some_and(|id| p["id"].as_str() == Some(id)) =>
            {
                // Copied parent metadata proves the child rollout contains inherited history.
                linked_fork = true;
            }
            Some("turn_context") => {
                turn_id = p["turn_id"].as_str().map(str::to_owned);
                model = p["model"]
                    .as_str()
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or("Unknown model")
                    .to_owned();
                effort = p["effort"].as_str().unwrap_or("Unknown effort").to_owned();
            }
            Some("token_usage_record") if p["thread_id"].as_str() == Some(s.id.as_str()) => {
                record_root(&mut s, &p);
                let Some((id, tokens)) = p["response_id"]
                    .as_str()
                    .filter(|id| !id.is_empty())
                    .zip(p["usage"]["total_tokens"].as_u64())
                else {
                    recorded_partial = true;
                    continue;
                };
                expected_recorded_total = expected_recorded_total.max(
                    p["thread_token_usage"]["total_tokens"]
                        .as_u64()
                        .unwrap_or(0),
                );
                if !responses.insert(id.to_owned()) {
                    continue;
                }
                let same_turn =
                    p["turn_id"].as_str().is_none() || p["turn_id"].as_str() == turn_id.as_deref();
                let sampled_model = p["model"]
                    .as_str()
                    .filter(|v| !v.trim().is_empty())
                    .unwrap_or(if same_turn { &model } else { "Unknown model" });
                let sampled_effort = if same_turn { &effort } else { "Unknown effort" };
                let parts = token_parts(&p["usage"])
                    .filter(|&(i, c, o)| c <= i && i.checked_add(o) == Some(tokens));
                recorded_partial |= parts.is_none();
                exact_total = exact_total.saturating_add(tokens);
                add_usage(&mut records, sampled_model, sampled_effort, tokens, parts);
            }
            Some("event_msg") if p["type"] == "token_count" => {
                if let Some(next) = p
                    .pointer("/info/total_token_usage/total_tokens")
                    .and_then(Value::as_u64)
                {
                    let counts = p.pointer("/info/total_token_usage").and_then(token_parts);
                    let delta_counts = match (categories, counts) {
                        (Some((a, b, c)), Some((x, y, z)))
                            if categories_complete
                                && next >= total
                                && x >= a
                                && y >= b
                                && z >= c
                                && y <= x
                                && y - b <= x - a
                                && (x - a).checked_add(z - c) == Some(next - total) =>
                        {
                            Some((x - a, y - b, z - c))
                        }
                        _ => None,
                    };
                    if delta_counts.is_none() {
                        categories_complete = false;
                        legacy_partial = true;
                    }
                    categories = counts.filter(|(x, y, _)| y <= x);
                    let delta = next.saturating_sub(total);
                    legacy_partial |= next < total;
                    total = total.max(next);
                    add_usage(&mut s.usage, &model, &effort, delta, delta_counts);
                } else if !p["info"].is_null() {
                    legacy_partial = true;
                }
            }
            _ => {}
        }
    }
    linked_fork |=
        copied_fork && (s.parent_id.is_some() || s.root_id.as_deref().is_some_and(|id| id != s.id));
    if linked_fork || (!responses.is_empty() && exact_total >= total) {
        // Legacy cumulative events in copied forks can contain the parent's usage.
        // Only response records explicitly owned by the child are safe to count there.
        s.response_owned_usage = !responses.is_empty();
        s.usage = records;
        s.partial |= recorded_partial
            || expected_recorded_total > exact_total
            || (linked_fork && responses.is_empty() && (legacy_partial || total > 0));
    } else {
        // Upgraded legacy sessions can have records for only the tail. Keep their
        // existing cumulative totals rather than dropping earlier usage.
        s.partial |= legacy_partial || recorded_partial;
    }
    if s.partial {
        for usage in &mut s.usage {
            usage.estimated_credits = None;
        }
    }
    s.lineage_conflict |= s.parent_id.as_deref() == Some(s.id.as_str())
        || (s.parent_id.is_some() && s.root_id.as_deref() == Some(s.id.as_str()));
    if s.lineage_conflict {
        s.parent_id = None;
        s.root_id = None;
    }
    if s.role.is_none() && !role_conflict && !source_conflict && !s.lineage_conflict {
        let linked_child = s.parent_id.is_some() || s.root_id.as_deref().is_some_and(|id| id != s.id);
        if source_role != Some("Main agent") || !linked_child {
            s.role = source_role.map(str::to_owned);
        }
    }
    Ok((!s.id.is_empty() && !s.cwd.is_empty()).then_some(s))
}

fn usage_rank<'a>(path: &'a Path, session: &Session) -> (u64, bool, bool, &'a Path) {
    (
        session.total(),
        !session.partial,
        !session.timestamp.is_empty(),
        path,
    )
}

#[derive(Default)]
struct RolloutCopies<'a> {
    parent: Option<&'a str>,
    root: Option<&'a str>,
    conflict: bool,
    least_usage: Option<u64>,
    best_owned: Option<(&'a Path, &'a Session)>,
}

impl<'a> RolloutCopies<'a> {
    fn observe(&mut self, path: &'a Path, session: &'a Session) {
        self.conflict |= session.lineage_conflict
            | merge_link(&mut self.parent, session.parent_id.as_deref())
            | merge_link(&mut self.root, session.root_id.as_deref());
        let total = session.total();
        self.least_usage = Some(self.least_usage.map_or(total, |old| old.min(total)));
        if session.response_owned_usage
            && self
                .best_owned
                .is_none_or(|(p, s)| usage_rank(path, session) > usage_rank(p, s))
        {
            self.best_owned = Some((path, session));
        }
    }

    fn select(&self, best: &Session) -> Session {
        let possibly_linked = self.parent.is_some() || self.root.is_some_and(|id| id != best.id);
        let mut session = if possibly_linked {
            if let Some((_, owned)) = self.best_owned {
                owned.clone()
            } else {
                let mut candidate = best.clone();
                // A larger counter-only copy may include inherited parent history.
                if self.least_usage.is_some_and(|total| total != best.total()) {
                    candidate.usage.clear();
                    candidate.partial = true;
                }
                candidate
            }
        } else {
            best.clone()
        };
        session.lineage_conflict =
            self.conflict || (self.parent.is_some() && self.root == Some(best.id.as_str()));
        session.parent_id = self
            .parent
            .filter(|_| !session.lineage_conflict)
            .map(str::to_owned);
        session.root_id = self
            .root
            .filter(|_| !session.lineage_conflict)
            .map(str::to_owned);
        session
    }
}

#[derive(Default)]
pub struct Index {
    source: Option<PathBuf>,
    files: HashMap<PathBuf, ([u8; 32], Option<Session>)>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub display_name: Option<String>,
    pub codex_home: Option<PathBuf>,
    pub approved: HashSet<String>,
    pub ignored: HashSet<String>,
    pub stopped: BTreeMap<String, Vec<Session>>,
    pub forgotten: HashSet<String>,
    pub paused: bool,
    pub paused_usage: Option<BTreeMap<String, Vec<Session>>>,
    pub start_with_windows: bool,
    pub keep_in_tray: bool,
    pub notifications_enabled: bool,
    pub auto_track_projects: bool,
    pub setup: bool,
}

fn sibling_file(path: &Path, kind: &str) -> PathBuf {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let clock = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    path.with_extension(format!(
        "{kind}-{}-{}-{}",
        std::process::id(),
        clock.as_nanos(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ))
}

impl Preferences {
    pub fn set_display_name(&mut self, name: &str) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Enter a name with 1–60 characters and no control characters.",
            ));
        }
        self.display_name = Some(name.into());
        Ok(())
    }

    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(buf) => match serde_json::from_slice(&buf) {
                Ok(prefs) => Ok(prefs),
                Err(_) => {
                    let backup = sibling_file(path, "corrupt");
                    fs::rename(path, &backup)?;
                    eprintln!(
                        "Burnout preserved invalid preferences at {}",
                        backup.display()
                    );
                    Ok(Self::default())
                }
            },
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec(self).map_err(io::Error::other)?;
        let temp = sibling_file(path, "tmp");
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        let result = (|| {
            file.write_all(&bytes)?;
            file.sync_all()?;
            drop(file);
            fs::rename(&temp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temp);
        }
        result
    }
}

#[derive(Serialize)]
pub struct Snapshot {
    pub projects: BTreeMap<String, Vec<Session>>,
    pub pending: Vec<String>,
    pub files: usize,
    pub errors: usize,
    pub conflicting_sessions: usize,
    pub reparsed: usize,
}

fn utc_timestamp_key(value: &str) -> Option<String> {
    let raw = value.strip_suffix('Z')?;
    let (whole, fraction) = raw.split_once('.').unwrap_or((raw, ""));
    let b = whole.as_bytes();
    if b.len() != 19
        || b[4] != b'-'
        || b[7] != b'-'
        || b[10] != b'T'
        || b[13] != b':'
        || b[16] != b':'
        || !fraction.bytes().all(|v| v.is_ascii_digit())
        || fraction.len() > 9
        || (raw.contains('.') && fraction.is_empty())
    {
        return None;
    }
    let parse = |range: std::ops::Range<usize>| -> Option<u32> {
        let part = b.get(range)?;
        if !part.iter().all(u8::is_ascii_digit) {
            return None;
        }
        std::str::from_utf8(part).ok()?.parse().ok()
    };
    let year = parse(0..4)?;
    let month = parse(5..7)?;
    let day = parse(8..10)?;
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    if day == 0 || day > days || parse(11..13)? > 23 || parse(14..16)? > 59 || parse(17..19)? > 59 {
        return None;
    }
    Some(format!("{}{:0<9}", whole, fraction))
}

fn session_titles(home: &Path) -> HashMap<String, String> {
    let Ok(file) = fs::File::open(home.join("session_index.jsonl")) else {
        return HashMap::new();
    };
    let mut reader = BufReader::new(file);
    let mut line = Vec::new();
    let mut titles: HashMap<String, (String, String)> = HashMap::new();
    loop {
        line.clear();
        let Ok(n) = (&mut reader)
            .take((MAX_LINE + 1) as u64)
            .read_until(b'\n', &mut line)
        else {
            break;
        };
        if n == 0 {
            break;
        }
        if line.len() > MAX_LINE {
            if line.last() != Some(&b'\n') {
                let _ = reader.skip_until(b'\n');
            }
            continue;
        }
        let Ok(record) = serde_json::from_slice::<Value>(&line) else {
            continue;
        };
        let (Some(id), Some(title), Some(updated)) = (
            record["id"].as_str(),
            record["thread_name"].as_str(),
            record["updated_at"].as_str(),
        ) else {
            continue;
        };
        let Some(key) = utc_timestamp_key(updated) else {
            continue;
        };
        if id.is_empty() || title.trim().is_empty() || title.chars().any(char::is_control) {
            continue;
        }
        let replace = titles.get(id).is_none_or(|(previous, _)| key >= *previous);
        if replace {
            titles.insert(id.to_owned(), (key, title.to_owned()));
        }
    }
    titles
        .into_iter()
        .map(|(id, (_, title))| (id, title))
        .collect()
}

impl Index {
    pub fn has_project(&self, path: &str) -> bool {
        self.files
            .values()
            .any(|(_, session)| session.as_ref().is_some_and(|session| session.cwd == path))
    }

    pub fn scan(&mut self, codex_home: &Path, prefs: &Preferences) -> io::Result<Snapshot> {
        if prefs.paused
            && let Some(projects) = &prefs.paused_usage
        {
            return Ok(Snapshot {
                projects: projects.clone(),
                pending: Vec::new(),
                files: self.files.len(),
                errors: 0,
                conflicting_sessions: 0,
                reparsed: 0,
            });
        }
        if self.source.as_deref() != Some(codex_home) {
            self.files.clear();
            self.source = Some(codex_home.to_owned());
        }
        let mut current = HashSet::new();
        let (mut errors, mut reparsed) = (0, 0);
        if !prefs.paused {
            let mut source_readable = false;
            for name in ["sessions", "archived_sessions"] {
                let root = codex_home.join(name);
                let mut dirs = vec![(root, 0)];
                while let Some((dir, depth)) = dirs.pop() {
                    let entries = match dir.read_dir() {
                        Ok(entries) => {
                            source_readable |= depth == 0;
                            entries
                        }
                        Err(e) if e.kind() == io::ErrorKind::NotFound && depth == 0 => continue,
                        Err(_) => {
                            errors += 1;
                            continue;
                        }
                    };
                    for entry in entries {
                        let Ok(entry) = entry else {
                            errors += 1;
                            continue;
                        };
                        let Ok(kind) = entry.file_type() else {
                            errors += 1;
                            continue;
                        };
                        let path = entry.path();
                        if kind.is_dir() {
                            if depth < 8 {
                                dirs.push((path, depth + 1));
                            } else {
                                errors += 1;
                            }
                        } else if kind.is_file()
                            && path.extension().is_some_and(|ext| ext == "jsonl")
                        {
                            let fingerprint = (|| -> io::Result<[u8; 32]> {
                                let mut file = fs::File::open(&path)?;
                                let mut hash = Sha256::new();
                                io::copy(&mut file, &mut hash)?;
                                Ok(hash.finalize().into())
                            })();
                            match fingerprint {
                                Ok(digest) => {
                                    if !self.files.get(&path).is_some_and(|old| old.0 == digest) {
                                        let parsed = (|| -> io::Result<_> {
                                            let mut reader = BufReader::new(HashingReader {
                                                inner: fs::File::open(&path)?,
                                                hash: Sha256::new(),
                                            });
                                            let session = parse(&mut reader)?;
                                            let parsed_digest: [u8; 32] =
                                                reader.into_inner().hash.finalize().into();
                                            Ok((parsed_digest, session))
                                        })();
                                        match parsed {
                                            Ok((parsed_digest, s)) => {
                                                self.files.insert(path.clone(), (parsed_digest, s));
                                                reparsed += 1;
                                            }
                                            Err(_) => {
                                                errors += 1;
                                                self.files.remove(&path);
                                            }
                                        }
                                    }
                                }
                                Err(_) => {
                                    errors += 1;
                                    self.files.remove(&path);
                                }
                            }
                            current.insert(path);
                        }
                    }
                }
            }
            if !source_readable && errors == 0 {
                // Both roots vanished. Keep the last view, but mark it incomplete.
                errors = 1;
            } else {
                // Once any source is enumerated, unseen or unreadable files are not
                // evidence of current usage. Access errors must not keep stale records.
                self.files.retain(|p, _| current.contains(p));
            }
        }
        let mut conflicting_sessions = 0;
        let mut by_id = BTreeMap::<&str, Option<(&Path, &Session)>>::new();
        let mut copies = HashMap::<&str, RolloutCopies>::new();
        for (path, (_, session)) in &self.files {
            let Some(s) = session else {
                continue;
            };
            if prefs.forgotten.contains(&s.id) {
                continue;
            }
            copies.entry(&s.id).or_default().observe(path, s);
            by_id
                .entry(&s.id)
                .and_modify(|selected| {
                    let Some((previous_path, previous)) = *selected else {
                        return;
                    };
                    if previous.cwd != s.cwd {
                        // A single thread must not inherit approval from a conflicting copy.
                        *selected = None;
                        conflicting_sessions += 1;
                    } else if usage_rank(path, s) > usage_rank(previous_path, previous) {
                        *selected = Some((path, s));
                    }
                })
                .or_insert(Some((path, s)));
        }
        let titles = session_titles(codex_home);
        let mut projects = prefs.stopped.clone();
        let mut pending = std::collections::BTreeSet::new();
        for (_, s) in by_id.into_values().flatten() {
            if prefs.ignored.contains(&s.cwd) || prefs.stopped.contains_key(&s.cwd) {
                continue;
            }
            if prefs.approved.contains(&s.cwd) || prefs.auto_track_projects {
                let mut session = copies[s.id.as_str()].select(s);
                session.title = titles.get(&s.id).cloned();
                if session.title.is_none() {
                    if let Some(parent) = session.parent_id.as_ref().and_then(|id| titles.get(id)) {
                        let agent = s.agent_nickname.as_deref().or_else(|| {
                            s.role.as_deref().filter(|role| {
                                *role != "Main agent" && *role != "Subagent (role not recorded)"
                            })
                        });
                        session.title = Some(match agent {
                            Some(name) => format!("{parent} · Subagent ({name})"),
                            None => format!("{parent} · Subagent"),
                        });
                    }
                }
                projects.entry(s.cwd.clone()).or_default().push(session);
            } else {
                pending.insert(s.cwd.clone());
            }
        }
        for sessions in projects.values_mut() {
            sessions.sort_by(|a, b| b.timestamp.cmp(&a.timestamp).then_with(|| a.id.cmp(&b.id)));
        }
        Ok(Snapshot {
            projects,
            pending: pending.into_iter().collect(),
            files: self.files.len(),
            errors,
            conflicting_sessions,
            reparsed,
        })
    }

    pub fn record_forgotten(&self, prefs: &mut Preferences) {
        if let Some(projects) = &mut prefs.paused_usage {
            for sessions in projects.values_mut() {
                prefs
                    .forgotten
                    .extend(sessions.drain(..).map(|session| session.id));
            }
        }
        for sessions in prefs.stopped.values_mut() {
            prefs
                .forgotten
                .extend(sessions.drain(..).map(|session| session.id));
        }
        prefs.forgotten.extend(
            self.files
                .values()
                .filter_map(|(_, s)| s.as_ref().map(|s| s.id.clone())),
        );
    }
}
