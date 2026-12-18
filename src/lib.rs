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
                s.partial = true;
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
                model = p["model"]
                    .as_str()
                    .filter(|value| !value.trim().is_empty())
                    .unwrap_or("Unknown model")
                    .to_owned();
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
                } else if !p["info"].is_null() {
                    s.partial = true;
                }
            }
            _ => {}
        }
    }
    Ok((!s.id.is_empty() && !s.cwd.is_empty()).then_some(s))
}

#[derive(Default)]
pub struct Index {
    files: HashMap<PathBuf, ([u8; 32], Option<Session>)>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Preferences {
    pub display_name: Option<String>,
    pub codex_home: Option<PathBuf>,
    pub approved: HashSet<String>,
    pub ignored: HashSet<String>,
    pub forgotten: HashSet<String>,
    pub paused: bool,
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
            self.files.retain(|p, _| current.contains(p));
        }
        let mut conflicting_sessions = 0;
        let mut by_id = BTreeMap::<&str, Option<(&Path, &Session)>>::new();
        for (path, (_, session)) in &self.files {
            let Some(s) = session else {
                continue;
            };
            if prefs.forgotten.contains(&s.id) {
                continue;
            }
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
                    } else if (
                        s.total(),
                        !s.partial,
                        !s.timestamp.is_empty(),
                        path.as_path(),
                    ) > (
                        previous.total(),
                        !previous.partial,
                        !previous.timestamp.is_empty(),
                        previous_path,
                    ) {
                        *selected = Some((path, s));
                    }
                })
                .or_insert(Some((path, s)));
        }
        let mut projects: BTreeMap<String, Vec<Session>> = BTreeMap::new();
        let mut pending = std::collections::BTreeSet::new();
        for (_, s) in by_id.into_values().flatten() {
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
            conflicting_sessions,
            reparsed,
        })
    }

    pub fn record_forgotten(&self, prefs: &mut Preferences) {
        prefs.forgotten.extend(
            self.files
                .values()
                .filter_map(|(_, s)| s.as_ref().map(|s| s.id.clone())),
        );
    }
}
