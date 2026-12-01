//! Small, local-only proof for Codex rollout metadata and token accounting.
//! Schema reference: https://github.com/openai/codex/blob/main/codex-rs/protocol/src/protocol.rs

use flate2::read::GzDecoder;
use serde::de::{IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::collections::HashMap;
use std::fmt;
use std::io::{self, BufRead, BufReader, Read};

// shortcut: 512 MiB per rollout, raise after validating a larger supported history fixture.
const MAX_INPUT_BYTES: u64 = 512 * 1024 * 1024;
// shortcut: 8 MiB per JSONL record, raise if validated Codex records exceed this.
const MAX_LINE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Consent {
    MetadataOnly,
    UsageApproved,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Rollout {
    pub thread_id: Option<String>,
    pub parent_thread_id: Option<String>,
    pub forked_from_id: Option<String>,
    pub cwd: Option<String>,
    pub agent_role: Option<String>,
    pub agent_nickname: Option<String>,
    pub model: Option<String>,
    pub reasoning_effort: Option<String>,
    pub unknown_metadata: Vec<String>,
    pub usage: TokenUsage,
    /// Usage is partial or ambiguous. After a cumulative reset, `usage` is the latest counter epoch.
    pub incomplete: bool,
    pub lines_scanned: u64,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct TokenUsage {
    pub input: u64,
    pub cached_input: u64,
    pub output: u64,
    pub reasoning: u64,
    pub cache_write_input: u64,
}

impl TokenUsage {
    fn checked_delta(&self, previous: &Self) -> Option<Self> {
        Some(Self {
            input: self.input.checked_sub(previous.input)?,
            cached_input: self.cached_input.checked_sub(previous.cached_input)?,
            output: self.output.checked_sub(previous.output)?,
            reasoning: self.reasoning.checked_sub(previous.reasoning)?,
            cache_write_input: self
                .cache_write_input
                .checked_sub(previous.cache_write_input)?,
        })
    }

    fn add(&mut self, delta: Self) -> Option<()> {
        let next = Self {
            input: self.input.checked_add(delta.input)?,
            cached_input: self.cached_input.checked_add(delta.cached_input)?,
            output: self.output.checked_add(delta.output)?,
            reasoning: self.reasoning.checked_add(delta.reasoning)?,
            cache_write_input: self
                .cache_write_input
                .checked_add(delta.cache_write_input)?,
        };
        *self = next;
        Some(())
    }
}

/// Parses plain or gzip-compressed JSONL. Any unterminated final read is ignored and marks the result incomplete.
/// With metadata-only consent, usage events are identified but their counters are not retained.
/// On cumulative reset, reports the latest counter epoch, not a lifetime sum.
pub fn parse_jsonl<R: Read>(reader: R, compressed: bool, consent: Consent) -> io::Result<Rollout> {
    parse_jsonl_with_limits(reader, compressed, consent, MAX_INPUT_BYTES, MAX_LINE_BYTES)
}

fn parse_jsonl_with_limits<R: Read>(
    reader: R,
    compressed: bool,
    consent: Consent,
    max_input_bytes: u64,
    max_line_bytes: usize,
) -> io::Result<Rollout> {
    let reader: Box<dyn Read> = if compressed {
        Box::new(GzDecoder::new(reader))
    } else {
        Box::new(reader)
    };
    let reader = InputLimit {
        reader,
        remaining: max_input_bytes,
    };
    let mut rollout = Rollout::default();
    let mut last_total = TokenUsage::default();
    let mut legacy_usage = TokenUsage::default();
    let mut response_usage = TokenUsage::default();
    let mut response_ids = HashMap::new();
    let mut saw_response_record = false;
    let mut saw_legacy_snapshot = false;
    let mut canonical_meta_seen = false;
    let mut reader = BufReader::new(reader);
    let mut line = Vec::new();
    while read_line_limited(&mut reader, &mut line, max_line_bytes)? > 0 {
        if line.pop() != Some(b'\n') {
            rollout.incomplete = true;
            break;
        }
        if line.is_empty() {
            continue;
        }
        rollout.lines_scanned += 1;
        let Ok(probe) = serde_json::from_slice::<Probe>(&line) else {
            rollout.incomplete = true;
            line.clear();
            continue;
        };
        match probe.kind.as_str() {
            "session_meta" if !canonical_meta_seen => {
                canonical_meta_seen = true;
                if let Ok(row) = serde_json::from_slice::<Value>(&line) {
                    let payload = row.get("payload").unwrap_or(&Value::Null);
                    rollout.thread_id = string(payload, "id");
                    rollout.parent_thread_id = string(payload, "parent_thread_id");
                    rollout.forked_from_id = string(payload, "forked_from_id");
                    rollout.cwd = string(payload, "cwd");
                    collect_metadata(payload, &mut rollout);
                }
            }
            "turn_context" => {
                if let Ok(row) = serde_json::from_slice::<Value>(&line) {
                    let payload = row.get("payload").unwrap_or(&Value::Null);
                    rollout.model = string(payload, "model").or(rollout.model);
                    rollout.reasoning_effort =
                        string(payload, "reasoning_effort").or(rollout.reasoning_effort);
                }
            }
            "event_msg"
                if probe.payload_kind == "token_count" && consent == Consent::UsageApproved =>
            {
                if let Ok(row) = serde_json::from_slice::<Value>(&line) {
                    let payload = row.get("payload").unwrap_or(&Value::Null);
                    if payload.get("info").is_none_or(Value::is_null) {
                        line.clear();
                        continue;
                    }
                    if let Some(total) = payload
                        .get("info")
                        .and_then(|v| v.get("total_token_usage"))
                        .and_then(usage)
                    {
                        saw_legacy_snapshot = true;
                        if let Some(delta) = total.checked_delta(&last_total) {
                            if legacy_usage.add(delta).is_none() {
                                rollout.incomplete = true;
                            }
                        } else {
                            rollout.incomplete = true;
                            legacy_usage = total.clone();
                        }
                        last_total = total;
                    } else {
                        rollout.incomplete = true;
                    }
                } else {
                    rollout.incomplete = true;
                }
            }
            "token_usage_record" if consent == Consent::UsageApproved => {
                saw_response_record = true;
                if let Ok(row) = serde_json::from_slice::<Value>(&line) {
                    let payload = row.get("payload").unwrap_or(&Value::Null);
                    if let (Some(response_id), Some(thread_id), Some(current)) = (
                        string(payload, "response_id"),
                        string(payload, "thread_id"),
                        payload.get("usage").and_then(usage),
                    ) {
                        if rollout.thread_id.as_deref() != Some(thread_id.as_str()) {
                            rollout.incomplete = true;
                        } else if let Some(previous) = response_ids.get(&response_id) {
                            if previous != &current {
                                rollout.incomplete = true;
                            }
                        } else {
                            response_ids.insert(response_id, current.clone());
                            if response_usage.add(current).is_none() {
                                rollout.incomplete = true;
                            }
                        }
                    } else {
                        rollout.incomplete = true;
                    }
                } else {
                    rollout.incomplete = true;
                }
            }
            _ => {}
        }
        line.clear();
    }
    rollout.usage = if saw_legacy_snapshot {
        if saw_response_record && response_usage != legacy_usage {
            rollout.incomplete = true;
        }
        legacy_usage
    } else if saw_response_record {
        rollout.incomplete = true;
        response_usage
    } else {
        legacy_usage
    };
    Ok(rollout)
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

fn read_line_limited<R: BufRead>(
    reader: &mut R,
    line: &mut Vec<u8>,
    max_line_bytes: usize,
) -> io::Result<usize> {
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
        if line.len().saturating_add(count) > max_line_bytes {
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

#[derive(Default)]
struct Probe {
    kind: String,
    payload_kind: String,
}

impl<'de> Deserialize<'de> for Probe {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ProbeVisitor;
        impl<'de> Visitor<'de> for ProbeVisitor {
            type Value = Probe;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a Codex JSONL record")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Probe, A::Error> {
                let mut probe = Probe::default();
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "type" => probe.kind = map.next_value()?,
                        "payload" => probe.payload_kind = map.next_value::<PayloadProbe>()?.kind,
                        _ => {
                            map.next_value::<IgnoredAny>()?;
                        }
                    }
                }
                Ok(probe)
            }
        }
        deserializer.deserialize_map(ProbeVisitor)
    }
}

#[derive(Default)]
struct PayloadProbe {
    kind: String,
}

impl<'de> Deserialize<'de> for PayloadProbe {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PayloadVisitor;
        impl<'de> Visitor<'de> for PayloadVisitor {
            type Value = PayloadProbe;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("a JSON payload")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<PayloadProbe, A::Error> {
                let mut probe = PayloadProbe::default();
                while let Some(key) = map.next_key::<String>()? {
                    if key == "type" {
                        probe.kind = map.next_value()?;
                    } else {
                        map.next_value::<IgnoredAny>()?;
                    }
                }
                Ok(probe)
            }
        }
        deserializer.deserialize_map(PayloadVisitor)
    }
}

fn string(value: &Value, key: &str) -> Option<String> {
    value.get(key).and_then(Value::as_str).map(str::to_owned)
}

fn usage(value: &Value) -> Option<TokenUsage> {
    Some(TokenUsage {
        input: value.get("input_tokens")?.as_u64()?,
        cached_input: value.get("cached_input_tokens")?.as_u64()?,
        output: value.get("output_tokens")?.as_u64()?,
        reasoning: value.get("reasoning_output_tokens")?.as_u64()?,
        cache_write_input: value
            .get("cache_write_input_tokens")
            .and_then(Value::as_u64)
            .unwrap_or(0),
    })
}

fn collect_metadata(value: &Value, rollout: &mut Rollout) {
    for key in ["agent_role", "agent_nickname"] {
        if let Some(value) = string(value, key) {
            match key {
                "agent_role" => rollout.agent_role = Some(value),
                "agent_nickname" => rollout.agent_nickname = Some(value),
                _ => unreachable!(),
            }
        }
    }
    const KNOWN: &[&str] = &[
        "id",
        "session_id",
        "parent_thread_id",
        "source",
        "thread_source",
        "agent_path",
        "base_instructions",
        "dynamic_tools",
        "history_mode",
        "forked_from_id",
        "cwd",
        "agent_role",
        "agent_nickname",
        "model",
        "reasoning_effort",
        "originator",
        "cli_version",
        "timestamp",
    ];
    if let Some(object) = value.as_object() {
        rollout.unknown_metadata.extend(
            object
                .keys()
                .filter(|key| !KNOWN.contains(&key.as_str()))
                .cloned(),
        );
        rollout.unknown_metadata.sort();
        rollout.unknown_metadata.dedup();
    }
}

#[cfg(test)]
mod input_limit_tests {
    use super::*;
    use std::io::Cursor;
    use std::io::Write;

    #[test]
    fn rejects_oversized_lines_and_total_decompressed_input() {
        let line = format!(
            "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"thread\",\"extra\":\"{}\"}}}}\n",
            "x".repeat(256)
        );
        assert!(
            parse_jsonl_with_limits(Cursor::new(line), false, Consent::UsageApproved, 1024, 128)
                .is_err()
        );
        let expanded = vec![b'x'; 4096];
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        encoder.write_all(&expanded).unwrap();
        let compressed = encoder.finish().unwrap();
        assert!(
            parse_jsonl_with_limits(
                Cursor::new(compressed),
                true,
                Consent::UsageApproved,
                64,
                8192
            )
            .is_err()
        );
    }
}
