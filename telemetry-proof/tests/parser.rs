use flate2::write::GzEncoder;
use flate2::Compression;
use std::io::{Cursor, Read};
use std::path::PathBuf;
use std::sync::{Arc, Barrier};
use telemetry_proof::{parse_jsonl, Consent, TokenUsage};

const FIXTURE: &[u8] = include_bytes!("fixtures/codex-cli.jsonl");

#[test]
fn approved_usage_counts_cumulative_deltas_and_metadata() {
    let parsed = parse_jsonl(Cursor::new(FIXTURE), false, Consent::UsageApproved).unwrap();
    assert_eq!(parsed.thread_id.as_deref(), Some("thread-fixture-01"));
    assert_eq!(
        parsed.parent_thread_id.as_deref(),
        Some("parent-fixture-00")
    );
    assert_eq!(parsed.forked_from_id.as_deref(), Some("fork-fixture-00"));
    assert_eq!(parsed.agent_role.as_deref(), Some("explorer"));
    assert_eq!(parsed.agent_nickname.as_deref(), Some("Scout"));
    assert_eq!(parsed.model.as_deref(), Some("gpt-fixture"));
    assert_eq!(parsed.reasoning_effort.as_deref(), Some("medium"));
    assert!(parsed.unknown_metadata.contains(&"future_field".to_owned()));
    assert_eq!(
        parsed.usage,
        TokenUsage {
            input: 12,
            cached_input: 2,
            output: 8,
            reasoning: 3,
            cache_write_input: 0,
        }
    );
    assert!(!parsed.incomplete);
}

#[test]
fn response_records_dedupe_and_reconcile_against_cumulative_totals() {
    let rows = concat!(
        r#"{"type":"session_meta","payload":{"id":"thread-fixture-01"}}"#,
        "\n",
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":3,"reasoning_output_tokens":1,"cache_write_input_tokens":2,"total_tokens":15}}}}"#,
        "\n",
        r#"{"type":"token_usage_record","payload":{"thread_id":"thread-fixture-01","turn_id":"turn-1","session_id":"session-1","root_turn_id":"turn-1","response_id":"response-1","usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":3,"reasoning_output_tokens":1,"cache_write_input_tokens":2,"total_tokens":15},"turn_token_usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":3,"reasoning_output_tokens":1,"cache_write_input_tokens":2,"total_tokens":15},"thread_token_usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":3,"reasoning_output_tokens":1,"cache_write_input_tokens":2,"total_tokens":15}}}"#,
        "\n",
        r#"{"type":"token_usage_record","payload":{"thread_id":"thread-fixture-01","turn_id":"turn-1","session_id":"session-1","root_turn_id":"turn-1","response_id":"response-1","usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":3,"reasoning_output_tokens":1,"cache_write_input_tokens":2,"total_tokens":15},"turn_token_usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":3,"reasoning_output_tokens":1,"cache_write_input_tokens":2,"total_tokens":15},"thread_token_usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":3,"reasoning_output_tokens":1,"cache_write_input_tokens":2,"total_tokens":15}}}"#,
        "\n",
    );
    let parsed = parse_jsonl(Cursor::new(rows), false, Consent::UsageApproved).unwrap();
    assert_eq!(parsed.usage.input, 12);
    assert_eq!(parsed.usage.cached_input, 4);
    assert_eq!(parsed.usage.output, 3);
    assert_eq!(parsed.usage.reasoning, 1);
    assert_eq!(parsed.usage.cache_write_input, 2);
    assert!(!parsed.incomplete);
}

#[test]
fn nickname_does_not_supply_a_missing_role() {
    let row = [
        br#"{"type":"session_meta","payload":{"id":"thread","agent_nickname":"Scout"}}"#.as_slice(),
        b"\n",
    ]
    .concat();
    let parsed = parse_jsonl(Cursor::new(row), false, Consent::MetadataOnly).unwrap();
    assert_eq!(parsed.agent_nickname.as_deref(), Some("Scout"));
    assert_eq!(parsed.agent_role, None);
}

#[test]
fn resume_and_fork_keep_identity_and_drop_message_content() {
    let rows = concat!(
        r#"{"type":"session_meta","payload":{"id":"child","parent_thread_id":"parent","forked_from_id":"origin","cwd":"C:\\proj","agent_role":"worker"}}"#,
        "\n",
        r#"{"type":"event_msg","payload":{"type":"user_message","message":"synthetic private prompt"}}"#,
        "\n",
    );
    let parsed = parse_jsonl(Cursor::new(rows), false, Consent::MetadataOnly).unwrap();
    assert_eq!(parsed.thread_id.as_deref(), Some("child"));
    assert_eq!(parsed.parent_thread_id.as_deref(), Some("parent"));
    assert_eq!(parsed.forked_from_id.as_deref(), Some("origin"));
    assert!(!format!("{parsed:?}").contains("synthetic private prompt"));
}

#[test]
fn resumed_and_forked_rollouts_keep_independent_cumulative_totals() {
    let parent = concat!(
        r#"{"type":"session_meta","payload":{"id":"parent"}}"#,
        "\n",
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":10,"cached_input_tokens":0,"output_tokens":2,"reasoning_output_tokens":0}}}}"#,
        "\n",
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":15,"cached_input_tokens":0,"output_tokens":3,"reasoning_output_tokens":0}}}}"#,
        "\n",
    );
    let fork = concat!(
        r#"{"type":"session_meta","payload":{"id":"fork","parent_thread_id":"parent","forked_from_id":"parent"}}"#,
        "\n",
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":4,"cached_input_tokens":0,"output_tokens":1,"reasoning_output_tokens":0}}}}"#,
        "\n",
    );

    let parent = parse_jsonl(Cursor::new(parent), false, Consent::UsageApproved).unwrap();
    let fork = parse_jsonl(Cursor::new(fork), false, Consent::UsageApproved).unwrap();
    assert_eq!(parent.thread_id.as_deref(), Some("parent"));
    assert_eq!(parent.usage.input, 15);
    assert_eq!(fork.thread_id.as_deref(), Some("fork"));
    assert_eq!(fork.parent_thread_id.as_deref(), Some("parent"));
    assert_eq!(fork.forked_from_id.as_deref(), Some("parent"));
    assert_eq!(fork.usage.input, 4);
    assert!(!parent.incomplete);
    assert!(!fork.incomplete);
}

#[test]
#[ignore = "manual synthetic parser benchmark; run with --ignored --nocapture"]
fn synthetic_history_scan_reports_median_runtime() {
    const RECORDS: u64 = 10_000;
    const RUNS: usize = 7;
    let mut rows = String::new();
    rows.push_str(
        "{\"type\":\"session_meta\",\"payload\":{\"id\":\"thread\",\"cwd\":\"C:\\\\proj\"}}\n",
    );
    for input in 1..=RECORDS {
        rows.push_str(&format!(
            "{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":{{\"total_token_usage\":{{\"input_tokens\":{input},\"cached_input_tokens\":0,\"output_tokens\":1,\"reasoning_output_tokens\":0}}}}}}}}\n"
        ));
    }
    let bytes = rows.into_bytes();
    let mut timings = Vec::with_capacity(RUNS);
    for _ in 0..RUNS {
        let started = std::time::Instant::now();
        let parsed =
            parse_jsonl(Cursor::new(bytes.as_slice()), false, Consent::UsageApproved).unwrap();
        timings.push(started.elapsed());
        assert_eq!(parsed.lines_scanned, RECORDS + 1);
        assert_eq!(parsed.usage.input, RECORDS);
        assert_eq!(parsed.usage.output, 1);
        assert!(!parsed.incomplete);
    }
    timings.sort_unstable();
    eprintln!(
        "synthetic parser scan: records={RECORDS}, bytes={}, runs={RUNS}, median_us={}, min_us={}, max_us={}",
        bytes.len(),
        timings[RUNS / 2].as_micros(),
        timings[0].as_micros(),
        timings[RUNS - 1].as_micros(),
    );
}

#[test]
fn only_first_session_metadata_defines_identity_and_agent_fields() {
    let rows = concat!(
        r#"{"type":"session_meta","payload":{"id":"canonical","agent_role":"worker","agent_nickname":"Scout"}}"#,
        "\n",
        r#"{"type":"session_meta","payload":{"id":"inherited","agent_role":"reviewer","agent_nickname":"Other","cwd":"C:\\inherited"}}"#,
        "\n",
    );
    let parsed = parse_jsonl(Cursor::new(rows), false, Consent::MetadataOnly).unwrap();
    assert_eq!(parsed.thread_id.as_deref(), Some("canonical"));
    assert_eq!(parsed.agent_role.as_deref(), Some("worker"));
    assert_eq!(parsed.agent_nickname.as_deref(), Some("Scout"));
    assert_eq!(parsed.cwd, None);
}

#[test]
fn metadata_only_never_returns_usage_or_message_content() {
    let parsed = parse_jsonl(Cursor::new(FIXTURE), false, Consent::MetadataOnly).unwrap();
    assert_eq!(parsed.usage, TokenUsage::default());
    assert!(!format!("{parsed:?}").contains("synthetic private prompt"));
    assert_eq!(parsed.agent_role.as_deref(), Some("explorer"));
}

#[test]
fn unterminated_tail_is_ignored() {
    let bytes = [FIXTURE, b"{\"type\":"].concat();
    let parsed = parse_jsonl(Cursor::new(bytes), false, Consent::UsageApproved).unwrap();
    assert!(parsed.incomplete);
    assert_eq!(parsed.lines_scanned, 6);
}

#[test]
fn single_byte_unterminated_tail_is_incomplete() {
    let parsed = parse_jsonl(Cursor::new([b'{']), false, Consent::MetadataOnly).unwrap();
    assert!(parsed.incomplete);
    assert_eq!(parsed.lines_scanned, 0);
}

#[test]
fn decreasing_cumulative_counter_reports_latest_epoch_not_smaller_intermediate_snapshot() {
    let rows = concat!(
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":20,"cached_input_tokens":0,"output_tokens":5,"reasoning_output_tokens":0}}}}"#,
        "\n",
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":10,"cached_input_tokens":0,"output_tokens":3,"reasoning_output_tokens":0}}}}"#,
        "\n",
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"input_tokens":20,"cached_input_tokens":0,"output_tokens":7,"reasoning_output_tokens":0}}}}"#,
        "\n",
    );
    let parsed = parse_jsonl(Cursor::new(rows), false, Consent::UsageApproved).unwrap();
    assert!(parsed.incomplete);
    assert_eq!(parsed.usage.input, 20);
    assert_eq!(parsed.usage.output, 7);
}

#[test]
fn conflicting_duplicate_response_id_marks_incomplete() {
    let rows = concat!(
        r#"{"type":"session_meta","payload":{"id":"thread"}}"#,
        "\n",
        r#"{"type":"token_usage_record","payload":{"thread_id":"thread","turn_id":"turn","session_id":"session","root_turn_id":"turn","response_id":"response","usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":3,"reasoning_output_tokens":1,"total_tokens":15},"turn_token_usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":3,"reasoning_output_tokens":1,"total_tokens":15},"thread_token_usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":3,"reasoning_output_tokens":1,"total_tokens":15}}}"#,
        "\n",
        r#"{"type":"token_usage_record","payload":{"thread_id":"thread","turn_id":"turn","session_id":"session","root_turn_id":"turn","response_id":"response","usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":8,"reasoning_output_tokens":1,"total_tokens":20},"turn_token_usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":8,"reasoning_output_tokens":1,"total_tokens":20},"thread_token_usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":8,"reasoning_output_tokens":1,"total_tokens":20}}}"#,
        "\n",
    );
    let parsed = parse_jsonl(Cursor::new(rows), false, Consent::UsageApproved).unwrap();
    assert!(parsed.incomplete);
    assert_eq!(parsed.usage.output, 3);
}

#[test]
fn null_token_info_is_a_valid_rate_limit_only_record() {
    let row =
        br#"{"type":"event_msg","payload":{"type":"token_count","info":null,"rate_limits":{}}}"#;
    let parsed = parse_jsonl(
        Cursor::new([row.as_slice(), b"\n"].concat()),
        false,
        Consent::UsageApproved,
    )
    .unwrap();
    assert!(!parsed.incomplete);
}

#[test]
fn response_thread_mismatch_marks_incomplete_without_counting_record() {
    let rows = concat!(
        r#"{"type":"session_meta","payload":{"id":"canonical"}}"#,
        "\n",
        r#"{"type":"token_usage_record","payload":{"thread_id":"other","turn_id":"turn","session_id":"session","root_turn_id":"turn","response_id":"response","usage":{"input_tokens":12,"cached_input_tokens":4,"output_tokens":3,"reasoning_output_tokens":1,"total_tokens":15},"turn_token_usage":{},"thread_token_usage":{}}}"#,
        "\n",
    );
    let parsed = parse_jsonl(Cursor::new(rows), false, Consent::UsageApproved).unwrap();
    assert!(parsed.incomplete);
    assert_eq!(parsed.usage, TokenUsage::default());
}

#[test]
fn concurrent_rollouts_keep_thread_identity_and_usage_isolated() {
    struct GatedReader {
        bytes: Cursor<Vec<u8>>,
        gate: Arc<Barrier>,
        first_read: bool,
    }

    impl Read for GatedReader {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            if !self.first_read {
                self.first_read = true;
                self.gate.wait();
            }
            self.bytes.read(buffer)
        }
    }

    fn rollout(thread_id: &str, first_input: u64, second_input: u64) -> Vec<u8> {
        let record = |response_id: &str, input: u64| {
            serde_json::json!({
                "type": "token_usage_record",
                "payload": {
                    "thread_id": thread_id,
                    "response_id": response_id,
                    "usage": {
                        "input_tokens": input,
                        "cached_input_tokens": 0,
                        "output_tokens": 1,
                        "reasoning_output_tokens": 0,
                    },
                },
            })
            .to_string()
        };
        let meta = serde_json::json!({
            "type": "session_meta",
            "payload": { "id": thread_id },
        });
        let total = serde_json::json!({
            "type": "event_msg",
            "payload": {
                "type": "token_count",
                "info": {
                    "total_token_usage": {
                        "input_tokens": first_input + second_input,
                        "cached_input_tokens": 0,
                        "output_tokens": 2,
                        "reasoning_output_tokens": 0,
                    },
                },
            },
        });
        format!(
            "{}\n",
            [
                meta.to_string(),
                record("same-response-1", first_input),
                record("same-response-2", second_input),
                total.to_string(),
            ]
            .join("\n")
        )
        .into_bytes()
    }

    let left = rollout("thread-left", 12, 3);
    let right = rollout("thread-right", 99, 1);
    let gate = Arc::new(Barrier::new(2));
    let (left, right) = std::thread::scope(|scope| {
        let left_reader = GatedReader {
            bytes: Cursor::new(left),
            gate: Arc::clone(&gate),
            first_read: false,
        };
        let right_reader = GatedReader {
            bytes: Cursor::new(right),
            gate,
            first_read: false,
        };
        let left = scope.spawn(|| parse_jsonl(left_reader, false, Consent::UsageApproved).unwrap());
        let right =
            scope.spawn(|| parse_jsonl(right_reader, false, Consent::UsageApproved).unwrap());
        (left.join().unwrap(), right.join().unwrap())
    });

    assert_eq!(left.thread_id.as_deref(), Some("thread-left"));
    assert_eq!(left.usage.input, 15);
    assert_eq!(left.usage.output, 2);
    assert!(!left.incomplete, "{left:?}");
    assert_eq!(right.thread_id.as_deref(), Some("thread-right"));
    assert_eq!(right.usage.input, 100);
    assert_eq!(right.usage.output, 2);
    assert!(!right.incomplete, "{right:?}");
}

#[test]
fn compressed_fixture_matches_plain_parse() {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    std::io::Write::write_all(&mut encoder, FIXTURE).unwrap();
    let compressed = encoder.finish().unwrap();
    assert_eq!(
        parse_jsonl(Cursor::new(compressed), true, Consent::UsageApproved).unwrap(),
        parse_jsonl(Cursor::new(FIXTURE), false, Consent::UsageApproved).unwrap()
    );
}

#[test]
fn token_totals_match_agentmeter_codex_031_on_supported_fixture() {
    let home = std::env::temp_dir().join(format!("telemetry-proof-{}", std::process::id()));
    let rollout =
        home.join("sessions/2026/11/30/rollout-2026-11-30T00-00-00-thread-fixture-01.jsonl");
    std::fs::create_dir_all(rollout.parent().unwrap()).unwrap();
    std::fs::write(&rollout, FIXTURE).unwrap();
    let comparison = agentmeter_codex::read(&[PathBuf::from(&home)]);
    std::fs::remove_dir_all(&home).unwrap();

    let parsed = parse_jsonl(Cursor::new(FIXTURE), false, Consent::UsageApproved).unwrap();
    assert_eq!(
        comparison.requests.iter().map(|r| r.context()).sum::<u64>(),
        parsed.usage.input
    );
    assert_eq!(
        comparison.requests.iter().map(|r| r.output).sum::<u64>(),
        parsed.usage.output
    );
    assert_eq!(comparison.stats.usage_delta_mismatches, 0);
}
