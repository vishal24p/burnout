use serde::{Deserialize, Serialize};
use serde_json::{Value, value::RawValue};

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
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
    time::SystemTime,
};

const MAX_LINE: usize = 1024 * 1024;

#[derive(Clone, Debug, Serialize)]
pub struct Usage {
    pub model: String,
    pub effort: String,
    pub tokens: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Session {
    pub id: String,
    pub cwd: String,
    pub timestamp: String,
    pub usage: Vec<Usage>,
    pub partial: bool,
}

impl Session {
    pub fn total(&self) -> u64 {
        self.usage
            .iter()
            .fold(0, |total, u| total.saturating_add(u.tokens))
    }
}

pub fn parse(mut input: impl BufRead) -> io::Result<Option<Session>> {
    let mut s = Session::default();
    let mut line = Vec::with_capacity(4096);
    let (mut model, mut effort) = ("Unknown model".to_owned(), "Unknown effort".to_owned());
    let mut total = 0u64;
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
        if !matches!(kind, Some("session_meta" | "turn_context" | "event_msg")) {
            continue;
        }
        let Some(raw) = v.payload else {
            continue;
        };
        if kind == Some("event_msg") {
            let Ok(event) = serde_json::from_str::<Envelope>(raw.get()) else {
                continue;
            };
            if event.kind.as_deref() != Some("token_count") {
                continue;
            }
        }
        let Ok(p) = serde_json::from_str::<Value>(raw.get()) else {
            continue;
        };
        match kind {
            Some("session_meta") if s.id.is_empty() => {
                s.id = p["id"].as_str().unwrap_or_default().to_owned();
                s.cwd = p["cwd"].as_str().unwrap_or_default().to_owned();
                s.timestamp = p["timestamp"]
                    .as_str()
                    .or(v.timestamp.as_deref())
                    .unwrap_or_default()
                    .to_owned();
            }
            Some("turn_context") => {
                if let Some(value) = p["model"].as_str() {
                    model = value.to_owned();
                }
                effort = p["effort"].as_str().unwrap_or("Unknown effort").to_owned();
            }
            Some("event_msg") if p["type"] == "token_count" => {
                if let Some(next) = p
                    .pointer("/info/total_token_usage/total_tokens")
                    .and_then(Value::as_u64)
                {
                    let delta = next.saturating_sub(total);
                    if next < total {
                        s.partial = true;
                    }
                    total = total.max(next);
                    if delta != 0 {
                        if let Some(u) = s
                            .usage
                            .iter_mut()
                            .find(|u| u.model == model && u.effort == effort)
                        {
                            u.tokens = u.tokens.saturating_add(delta);
                        } else {
                            s.usage.push(Usage {
                                model: model.clone(),
                                effort: effort.clone(),
                                tokens: delta,
                            });
                        }
                    }
                }
            }
            _ => {}
        }
    }
    Ok((!s.id.is_empty() && !s.cwd.is_empty()).then_some(s))
}

#[derive(Default)]
pub struct Index {
    files: HashMap<PathBuf, (u64, Option<SystemTime>, Option<Session>)>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub codex_home: Option<PathBuf>,
    pub approved: HashSet<String>,
    pub ignored: HashSet<String>,
    pub forgotten: HashSet<String>,
    pub paused: bool,
    pub setup: bool,
}

impl Preferences {
    pub fn load(path: &Path) -> io::Result<Self> {
        match fs::read(path) {
            Ok(buf) => serde_json::from_slice(&buf).map_err(io::Error::other),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::default()),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temp = path.with_extension("tmp");
        fs::write(&temp, serde_json::to_vec(self).map_err(io::Error::other)?)?;
        fs::rename(temp, path)
    }
}

#[derive(Serialize)]
pub struct Snapshot {
    pub projects: BTreeMap<String, Vec<Session>>,
    pub pending: Vec<String>,
    pub files: usize,
    pub errors: usize,
    pub reparsed: usize,
}

impl Index {
    pub fn scan(&mut self, codex_home: &Path, prefs: &Preferences) -> io::Result<Snapshot> {
        let mut current = HashSet::new();
        let (mut errors, mut reparsed) = (0, 0);
        if !prefs.paused {
            for name in ["sessions", "archived_sessions"] {
                let root = codex_home.join(name);
                let mut dirs = vec![(root, 0)];
                while let Some((dir, depth)) = dirs.pop() {
                    let entries = match dir.read_dir() {
                        Ok(entries) => entries,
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
                        if kind.is_dir() && depth < 8 {
                            dirs.push((path, depth + 1));
                        } else if kind.is_file()
                            && path.extension().is_some_and(|ext| ext == "jsonl")
                        {
                            let Ok(meta) = entry.metadata() else {
                                errors += 1;
                                continue;
                            };
                            let (len, modified) = (meta.len(), meta.modified().ok());
                            if !self
                                .files
                                .get(&path)
                                .is_some_and(|old| old.0 == len && old.1 == modified)
                            {
                                match fs::File::open(&path).and_then(|f| parse(BufReader::new(f))) {
                                    Ok(s) => {
                                        self.files.insert(path.clone(), (len, modified, s));
                                        reparsed += 1;
                                    }
                                    Err(_) => {
                                        errors += 1;
                                    }
                                }
                            }
                            current.insert(path);
                        }
                    }
                }
            }
            self.files.retain(|p, _| current.contains(p));
        }
        let mut by_id = BTreeMap::<&str, &Session>::new();
        for (_, _, session) in self.files.values() {
            let Some(s) = session else {
                continue;
            };
            if prefs.forgotten.contains(&s.id) {
                continue;
            }
            by_id
                .entry(&s.id)
                .and_modify(|v| {
                    if s.total() > v.total() {
                        *v = s;
                    }
                })
                .or_insert(s);
        }
        let mut projects: BTreeMap<String, Vec<Session>> = BTreeMap::new();
        let mut pending = std::collections::BTreeSet::new();
        for s in by_id.into_values() {
            if prefs.ignored.contains(&s.cwd) {
                continue;
            }
            if prefs.approved.contains(&s.cwd) {
                projects.entry(s.cwd.clone()).or_default().push(s.clone());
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
            reparsed,
        })
    }

    pub fn forget(&mut self, prefs: &mut Preferences) {
        prefs.forgotten.extend(
            self.files
                .values()
                .filter_map(|(_, _, s)| s.as_ref().map(|s| s.id.clone())),
        );
        self.files.clear();
    }
}
