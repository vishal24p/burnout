use burnout::parse;
use std::io::Cursor;

#[test]
fn cumulative_tokens_are_split_by_model_without_double_counting() {
    let input = concat!(
        "{\"type\":\"session_meta\",\"payload\":{\"id\":\"a\",\"cwd\":\"C:/work/paper\",\"timestamp\":\"2026-12-18T08:00:00Z\"}}\n",
        "{\"type\":\"turn_context\",\"payload\":{\"model\":\"m1\",\"effort\":\"high\"}}\n",
        "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":15}}}}\n",
        "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":15}}}}\n",
        "{\"type\":\"turn_context\",\"payload\":{\"model\":\"m2\"}}\n",
        "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":30}}}}\n",
        "{\"type\":\"response_item\",\"payload\":{\"text\":\"PRIVATE_TRANSCRIPT\"}}\n",
        "{\"type\":\"event_msg\","
    );
    let s = parse(Cursor::new(input)).unwrap().unwrap();
    assert_eq!(s.cwd, "C:/work/paper");
    assert_eq!(s.total(), 30);
    assert_eq!(s.usage.len(), 2);
    assert_eq!(s.usage[0].tokens, 15);
    assert_eq!(s.usage[0].model, "m1");
    assert_eq!(s.usage[1].model, "m2");
    assert!(
        !serde_json::to_string(&s)
            .unwrap()
            .contains("PRIVATE_TRANSCRIPT")
    );
}

#[test]
fn incomplete_rollout_is_not_a_project() {
    assert!(parse(Cursor::new(b"{}\n{")).unwrap().is_none());
}

#[test]
fn malformed_event_payload_marks_session_partial_and_keeps_later_usage() {
    let input = concat!(
        "{\"type\":\"session_meta\",\"payload\":{\"id\":\"a\",\"cwd\":\"/project\"}}\n",
        "{\"type\":\"event_msg\",\"payload\":{\"type\":123}}\n",
        "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":17}}}}\n",
    );
    let session = parse(Cursor::new(input)).unwrap().unwrap();
    assert!(session.partial);
    assert_eq!(session.total(), 17);
}

#[test]
fn approvals_and_incremental_rescans_do_not_expose_unapproved_usage() {
    use burnout::{Index, Preferences};
    use std::fs;
    let home = std::env::temp_dir().join(format!("burnout-test-{}", std::process::id()));
    let dir = home.join("sessions");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("session.jsonl");
    let meta = "{\"type\":\"session_meta\",\"payload\":{\"id\":\"one\",\"cwd\":\"/my/project\"}}\n";
    fs::write(&file, meta).unwrap();
    let mut index = Index::default();
    let mut prefs = Preferences::default();
    let first = index.scan(&home, &prefs).unwrap();
    assert_eq!(first.pending, ["/my/project"]);
    assert!(first.projects.is_empty());
    assert_eq!(first.reparsed, 1);
    prefs.approved.insert("/my/project".into());
    let cached = index.scan(&home, &prefs).unwrap();
    assert_eq!(cached.reparsed, 0);
    assert_eq!(cached.projects["/my/project"][0].total(), 0);
    fs::write(&file, format!("{meta}{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":{{\"total_token_usage\":{{\"total_tokens\":93}}}}}}}}\n")).unwrap();
    prefs.paused = true;
    assert_eq!(
        index.scan(&home, &prefs).unwrap().projects["/my/project"][0].total(),
        0
    );
    prefs.paused = false;
    assert_eq!(
        index.scan(&home, &prefs).unwrap().projects["/my/project"][0].total(),
        93
    );
    index.record_forgotten(&mut prefs);
    index = Index::default();
    assert!(index.scan(&home, &prefs).unwrap().projects.is_empty());
    assert!(file.exists());
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn automatic_tracking_includes_new_projects_but_respects_ignored() {
    use burnout::{Index, Preferences};
    use std::fs;
    let home = sandbox("automatic-tracking");
    fs::create_dir_all(home.join("sessions")).unwrap();
    fs::write(home.join("sessions/a.jsonl"), rollout("one", "/new", 10)).unwrap();
    fs::write(
        home.join("sessions/b.jsonl"),
        rollout("two", "/ignored", 20),
    )
    .unwrap();
    let mut prefs = Preferences::default();
    prefs.ignored.insert("/ignored".into());
    let mut index = Index::default();
    assert_eq!(index.scan(&home, &prefs).unwrap().pending, ["/new"]);
    prefs.auto_track_projects = true;
    let result = index.scan(&home, &prefs).unwrap();
    assert!(result.pending.is_empty());
    assert!(result.projects.contains_key("/new"));
    assert!(!result.projects.contains_key("/ignored"));
    prefs.auto_track_projects = false;
    assert_eq!(index.scan(&home, &prefs).unwrap().pending, ["/new"]);
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn skips_oversized_lines_but_keeps_later_metadata() {
    let mut input = vec![b'x'; 2 * 1024 * 1024];
    input.extend_from_slice(
        b"\n{\"type\":\"session_meta\",\"payload\":{\"id\":\"z\",\"cwd\":\"/test\"}}\n",
    );
    let s = parse(Cursor::new(input)).unwrap().unwrap();
    assert!(s.partial);
    assert_eq!(s.id, "z");
}

fn sandbox(label: &str) -> std::path::PathBuf {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = std::env::temp_dir().join(format!("burnout-{label}-{}-{now}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    path
}

#[test]
fn same_length_rewrite_with_restored_timestamp_is_rescanned() {
    let home = sandbox("same-metadata");
    let dir = home.join("sessions");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("session.jsonl");
    std::fs::write(&path, rollout("one", "/project", 10)).unwrap();
    let modified = std::fs::metadata(&path).unwrap().modified().unwrap();
    let mut prefs = burnout::Preferences::default();
    prefs.approved.insert("/project".into());
    let mut index = burnout::Index::default();
    assert_eq!(
        index.scan(&home, &prefs).unwrap().projects["/project"][0].total(),
        10
    );
    assert_eq!(index.scan(&home, &prefs).unwrap().reparsed, 0);
    std::fs::write(&path, rollout("one", "/project", 99)).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&path)
        .unwrap()
        .set_times(std::fs::FileTimes::new().set_modified(modified))
        .unwrap();
    let result = index.scan(&home, &prefs).unwrap();
    assert_eq!(result.reparsed, 1);
    assert_eq!(result.projects["/project"][0].total(), 99);
    std::fs::remove_dir_all(home).unwrap();
}

#[test]
fn scan_reports_directories_beyond_depth_limit() {
    let home = sandbox("depth-limit");
    let mut dir = home.join("sessions");
    for _ in 0..9 {
        dir.push("nested");
    }
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("session.jsonl"), rollout("deep", "/deep", 10)).unwrap();
    let snapshot = burnout::Index::default()
        .scan(&home, &burnout::Preferences::default())
        .unwrap();
    assert_eq!(snapshot.errors, 1);
    std::fs::remove_dir_all(home).unwrap();
}

fn rollout(id: &str, cwd: &str, tokens: u64) -> String {
    serde_json::json!({"type":"session_meta","payload":{"id":id,"cwd":cwd}}).to_string()
        + "\n"
        + &serde_json::json!({"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":tokens}}}}).to_string()
        + "\n"
}

#[cfg(windows)]
#[test]
fn changed_unreadable_rollout_does_not_expose_cached_session() {
    use burnout::{Index, Preferences};
    use std::{fs, os::windows::fs::OpenOptionsExt};

    let home = sandbox("unreadable-rollout");
    fs::create_dir_all(home.join("sessions")).unwrap();
    let path = home.join("sessions/session.jsonl");
    fs::write(&path, rollout("one", "/project", 10)).unwrap();
    let mut prefs = Preferences::default();
    prefs.approved.insert("/project".into());
    let mut index = Index::default();
    assert_eq!(
        index.scan(&home, &prefs).unwrap().projects["/project"][0].total(),
        10
    );
    fs::write(&path, rollout("one", "/project", 100)).unwrap();
    let lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&path)
        .unwrap();
    let snapshot = index.scan(&home, &prefs).unwrap();
    assert!(snapshot.errors > 0);
    assert!(
        snapshot.projects.is_empty(),
        "unreadable file retained stale session"
    );
    drop(lock);
    let recovered = index.scan(&home, &prefs).unwrap();
    assert_eq!(recovered.errors, 0);
    assert_eq!(recovered.projects["/project"][0].total(), 100);
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn corrupt_preferences_are_preserved_and_monitoring_does_not_start() {
    use burnout::Preferences;
    use std::fs;
    let dir = sandbox("recover-settings");
    let path = dir.join("preferences.json");
    let broken = b"{\"approved\":[\"/private\"]";
    fs::write(&path, broken).unwrap();
    let prefs = Preferences::load(&path).unwrap();
    assert!(!prefs.setup);
    assert!(prefs.approved.is_empty());
    assert!(!path.exists());
    let entries: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(entries.len(), 1);
    assert_eq!(fs::read(&entries[0]).unwrap(), broken);
    prefs.save(&path).unwrap();
    assert!(!Preferences::load(&path).unwrap().setup);
    assert_eq!(fs::read(&entries[0]).unwrap(), broken);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn preference_save_replaces_settings_without_touching_an_unrelated_temp_file() {
    use burnout::Preferences;
    use std::fs;
    let dir = sandbox("save-settings");
    let path = dir.join("preferences.json");
    let temp = dir.join("preferences.tmp");
    fs::write(&temp, b"keep this").unwrap();
    let mut prefs = Preferences::default();
    prefs.save(&path).unwrap();
    prefs.paused = true;
    prefs.save(&path).unwrap();
    assert!(Preferences::load(&path).unwrap().paused);
    assert_eq!(fs::read(&temp).unwrap(), b"keep this");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn conflicting_session_paths_do_not_override_project_approval() {
    use burnout::{Index, Preferences};
    use std::fs;
    let dir = sandbox("duplicate-project");
    fs::create_dir_all(dir.join("sessions")).unwrap();
    fs::create_dir_all(dir.join("archived_sessions")).unwrap();
    fs::write(
        dir.join("sessions/live.jsonl"),
        rollout("one", "/private", 12),
    )
    .unwrap();
    fs::write(
        dir.join("archived_sessions/archived.jsonl"),
        rollout("one", "/approved", 45),
    )
    .unwrap();
    fs::write(
        dir.join("sessions/other.jsonl"),
        rollout("two", "/approved", 8),
    )
    .unwrap();
    let mut prefs = Preferences::default();
    prefs.approved.insert("/approved".into());
    let mut index = Index::default();
    let data = index.scan(&dir, &prefs).unwrap();
    assert_eq!(data.errors, 0);
    assert_eq!(data.conflicting_sessions, 1);
    assert_eq!(data.projects["/approved"].len(), 1);
    assert_eq!(data.projects["/approved"][0].id, "two");
    assert!(data.pending.is_empty());
    index.record_forgotten(&mut prefs);
    assert!(prefs.forgotten.contains("one"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn matching_duplicates_choose_one_stable_complete_session() {
    use burnout::{Index, Preferences};
    use std::fs;
    let dir = sandbox("duplicate-complete");
    fs::create_dir_all(dir.join("sessions")).unwrap();
    fs::write(dir.join("sessions/a.jsonl"), rollout("one", "/p", 10) + "{").unwrap();
    fs::write(dir.join("sessions/b.jsonl"), rollout("one", "/p", 10)).unwrap();
    fs::write(dir.join("sessions/c.jsonl"), rollout("one", "/p", 8)).unwrap();
    let mut prefs = Preferences::default();
    prefs.approved.insert("/p".into());
    for _ in 0..20 {
        let data = Index::default().scan(&dir, &prefs).unwrap();
        assert_eq!(data.projects["/p"].len(), 1);
        assert_eq!(data.projects["/p"][0].total(), 10);
        assert!(data.projects["/p"][0].partial);
    }
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn only_invalid_non_null_usage_marks_the_session_partial() {
    let initial = rollout("one", "/p", 10)
        + "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":null}}\n";
    let rate_only = parse(Cursor::new(&initial)).unwrap().unwrap();
    assert!(rate_only.partial);
    let broken = initial
        + "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":-1}}}}\n";
    let partial = parse(Cursor::new(&broken)).unwrap().unwrap();
    assert!(partial.partial);
    assert_eq!(partial.total(), 10);
}

#[test]
fn a_turn_without_a_model_does_not_inherit_the_previous_turns_model() {
    let input = rollout("one", "/p", 0)
        + "{\"type\":\"turn_context\",\"payload\":{\"model\":\"known\"}}\n"
        + "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":5}}}}\n"
        + "{\"type\":\"turn_context\",\"payload\":{\"effort\":\"low\"}}\n"
        + "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":12}}}}\n";
    let s = parse(Cursor::new(input)).unwrap().unwrap();
    assert_eq!(s.total(), 12);
    assert_eq!(s.usage[0].model, "known");
    assert_eq!(s.usage[1].model, "Unknown model");
}

#[test]
fn settings_io_errors_are_not_misread_as_corruption() {
    use burnout::Preferences;
    use std::fs;
    let dir = sandbox("settings-io");
    let path = dir.join("preferences.json");
    fs::create_dir(&path).unwrap();
    fs::write(path.join("keep"), b"unrelated file").unwrap();
    assert!(Preferences::load(&path).is_err());
    assert!(Preferences::default().save(&path).is_err());
    assert_eq!(fs::read(path.join("keep")).unwrap(), b"unrelated file");
    assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn display_name_round_trips_without_changing_existing_preferences() {
    use burnout::Preferences;
    use std::fs;
    let dir = std::env::temp_dir().join(format!("burnout-profile-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = dir.join("preferences.json");
    fs::write(
        &path,
        r#"{"setup":true,"paused":true,"approved":["example"]}"#,
    )
    .unwrap();
    let mut prefs = Preferences::load(&path).unwrap();
    assert_eq!(prefs.display_name, None);
    for invalid in ["   ", "Vishal\u{0000}", &"a".repeat(61)] {
        assert!(prefs.set_display_name(invalid).is_err());
        assert_eq!(prefs.display_name, None);
    }
    prefs.set_display_name("  விஷால் · Vishal  ").unwrap();
    prefs.save(&path).unwrap();
    let restored = Preferences::load(&path).unwrap();
    assert_eq!(restored.display_name.as_deref(), Some("விஷால் · Vishal"));
    assert!(restored.setup && restored.paused && restored.approved.contains("example"));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn recorded_role_and_standard_credit_estimate_use_token_categories() {
    let input = concat!(
        "{\"type\":\"session_meta\",\"payload\":{\"id\":\"a\",\"cwd\":\"/p\",\"agent_role\":\"worker\"}}\n",
        "{\"type\":\"turn_context\",\"payload\":{\"model\":\"gpt-6-luna\"}}\n",
        "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":150,\"input_tokens\":100,\"cached_input_tokens\":40,\"output_tokens\":50}}}}\n"
    );
    let session = parse(Cursor::new(input)).unwrap().unwrap();
    assert_eq!(session.role.as_deref(), Some("worker"));
    let usage = &session.usage[0];
    assert_eq!(usage.input_tokens, Some(100));
    assert!((usage.estimated_credits.unwrap() - 0.000785).abs() < 1e-10);
}

#[test]
fn local_codex_rollout_fixture_records_worker_role_and_credits() {
    let input = include_str!("fixtures/codex-rollout-sample.jsonl");
    let session = parse(Cursor::new(input)).unwrap().unwrap();
    assert!(session.cwd.contains("burnout"));
    assert_eq!(session.role.as_deref(), Some("worker"));
    assert!(!session.partial);
    assert!(session.usage[0].estimated_credits.is_some());
}

#[test]
fn later_role_matches_session_and_conflicts_are_not_guessed() {
    let meta = "{\"type\":\"session_meta\",\"payload\":{\"id\":\"a\",\"cwd\":\"/p\"}}\n";
    let worker =
        "{\"type\":\"session_meta\",\"payload\":{\"id\":\"a\",\"agent_role\":\"worker\"}}\n";
    let other = "{\"type\":\"session_meta\",\"payload\":{\"id\":\"b\",\"agent_role\":\"wrong\"}}\n";
    let conflicting =
        "{\"type\":\"session_meta\",\"payload\":{\"id\":\"a\",\"agent_role\":\"reviewer\"}}\n";
    assert_eq!(
        parse(Cursor::new(format!("{meta}{other}{worker}")))
            .unwrap()
            .unwrap()
            .role
            .as_deref(),
        Some("worker")
    );
    let session = parse(Cursor::new(format!("{meta}{worker}{conflicting}")))
        .unwrap()
        .unwrap();
    assert!(session.role.is_none());
    assert!(session.partial);
}

#[test]
fn missing_categories_invalidate_estimates_even_after_recovery() {
    let meta = "{\"type\":\"session_meta\",\"payload\":{\"id\":\"a\",\"cwd\":\"/p\"}}\n{\"type\":\"turn_context\",\"payload\":{\"model\":\"gpt-6-luna\"}}\n";
    let good = "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":150,\"input_tokens\":100,\"cached_input_tokens\":40,\"output_tokens\":50}}}}\n";
    let bad = "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":150}}}}\n";
    let session = parse(Cursor::new(format!("{meta}{good}{bad}{good}")))
        .unwrap()
        .unwrap();
    assert!(session.partial);
    assert!(session.usage.iter().all(|u| u.estimated_credits.is_none()));
}

#[test]
fn decreasing_counter_invalidates_earlier_credit_estimate() {
    let input = concat!(
        "{\"type\":\"session_meta\",\"payload\":{\"id\":\"a\",\"cwd\":\"/p\"}}\n",
        "{\"type\":\"turn_context\",\"payload\":{\"model\":\"gpt-6-luna\"}}\n",
        "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":150,\"input_tokens\":100,\"cached_input_tokens\":40,\"output_tokens\":50}}}}\n",
        "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":50,\"input_tokens\":30,\"cached_input_tokens\":10,\"output_tokens\":20}}}}\n"
    );
    let session = parse(Cursor::new(input)).unwrap().unwrap();
    assert!(session.partial);
    assert!(session.usage.iter().all(|u| u.estimated_credits.is_none()));
}

#[test]
fn current_standard_model_rates_are_supported_without_guessing_aliases() {
    for (model, rate) in [
        ("gpt-6.3-astra", 200.0),
        ("gpt-6.2-astra", 200.0),
        ("gpt-6-astra", 250.0),
        ("gpt-5.6-sol", 125.0),
        ("gpt-5.6-terra", 50.0),
        ("gpt-5.6-luna", 5.0),
    ] {
        let input = format!(
            "{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"a\",\"cwd\":\"/p\"}}}}\n{{\"type\":\"turn_context\",\"payload\":{{\"model\":\"{model}\"}}}}\n{{\"type\":\"event_msg\",\"payload\":{{\"type\":\"token_count\",\"info\":{{\"total_token_usage\":{{\"total_tokens\":1000000,\"input_tokens\":1000000,\"cached_input_tokens\":0,\"output_tokens\":0}}}}}}}}\n"
        );
        let session = parse(Cursor::new(input)).unwrap().unwrap();
        assert_eq!(session.usage[0].estimated_credits, Some(rate));
    }
}

#[test]
fn session_titles_refresh_without_reparsing_rollouts() {
    use burnout::{Index, Preferences};
    use std::fs;
    let home = sandbox("session-titles");
    fs::create_dir_all(home.join("sessions")).unwrap();
    fs::write(home.join("sessions/a.jsonl"), rollout("one", "/p", 1)).unwrap();
    let mut prefs = Preferences::default();
    prefs.approved.insert("/p".into());
    let mut index = Index::default();
    fs::write(home.join("session_index.jsonl"), concat!(
        "{\"id\":\"one\",\"thread_name\":\"New title\",\"updated_at\":\"2026-12-18T10:00:00.2Z\"}\n",
        "{\"id\":\"one\",\"thread_name\":\"Old title\",\"updated_at\":\"2026-12-18T10:00:00Z\"}\n",
        "{\"id\":\"one\",\"thread_name\":\"Bad date\",\"updated_at\":\"9999-99-99T99:99:99Z\"}\n",
        "{\"id\":\"one\",\"thread_name\":\"Tie winner\",\"updated_at\":\"2026-12-18T10:00:00.200Z\"}\n",
        "invalid\n"
    )).unwrap();
    let first = index.scan(&home, &prefs).unwrap();
    assert_eq!(first.projects["/p"][0].title.as_deref(), Some("Tie winner"));
    fs::write(
        home.join("session_index.jsonl"),
        "{\"id\":\"one\",\"thread_name\":\"Renamed\",\"updated_at\":\"2026-12-18T10:01:00Z\"}\n",
    )
    .unwrap();
    let second = index.scan(&home, &prefs).unwrap();
    assert_eq!(second.reparsed, 0);
    assert_eq!(second.projects["/p"][0].title.as_deref(), Some("Renamed"));
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn subagent_uses_indexed_parent_title_without_guessing() {
    use burnout::{Index, Preferences};
    use std::fs;
    let home = sandbox("parent-title");
    fs::create_dir_all(home.join("sessions")).unwrap();
    fs::write(home.join("sessions/a.jsonl"), "{\"type\":\"session_meta\",\"payload\":{\"id\":\"child\",\"cwd\":\"/p\",\"parent_thread_id\":\"parent\",\"agent_nickname\":\"Scout\"}}\n").unwrap();
    fs::write(home.join("session_index.jsonl"), "{\"id\":\"parent\",\"thread_name\":\"Named task\",\"updated_at\":\"2026-12-18T10:00:00Z\"}\n").unwrap();
    let mut prefs = Preferences::default();
    prefs.approved.insert("/p".into());
    let result = Index::default().scan(&home, &prefs).unwrap();
    assert_eq!(
        result.projects["/p"][0].title.as_deref(),
        Some("Named task · Subagent (Scout)")
    );
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn untitled_subagent_title_does_not_repeat_the_source_fallback_role() {
    // Value: protects=missing child titles stay "{parent} · Subagent" when the only role is the source fallback; fails_when=scan interpolates "Subagent (role not recorded)" into the title; why_new=the nickname title test never covers a child with source.subagent and no nickname; seam=none; no_claim=role breakdown labels, which still show the fallback role
    use burnout::{Index, Preferences};
    use std::fs;
    let home = sandbox("parent-title-fallback");
    fs::create_dir_all(home.join("sessions")).unwrap();
    fs::write(
        home.join("sessions/a.jsonl"),
        "{\"type\":\"session_meta\",\"payload\":{\"id\":\"child\",\"cwd\":\"/p\",\"parent_thread_id\":\"parent\",\"thread_source\":\"subagent\"}}\n",
    )
    .unwrap();
    fs::write(
        home.join("session_index.jsonl"),
        "{\"id\":\"parent\",\"thread_name\":\"Named task\",\"updated_at\":\"2026-12-18T10:00:00Z\"}\n",
    )
    .unwrap();
    let mut prefs = Preferences::default();
    prefs.approved.insert("/p".into());
    let result = Index::default().scan(&home, &prefs).unwrap();
    assert_eq!(
        result.projects["/p"][0].title.as_deref(),
        Some("Named task · Subagent")
    );
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn a_stopped_project_keeps_frozen_usage_and_forgetting_clears_it() {
    use burnout::{Index, Preferences};
    use std::fs;
    let home = std::env::temp_dir().join(format!("burnout-stopped-{}", std::process::id()));
    let dir = home.join("sessions");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("session.jsonl");
    let path = "/stopped/project";
    let write = |tokens: u64| {
        let meta = serde_json::json!({"type":"session_meta","payload":{"id":"stable","cwd":path}});
        let event = serde_json::json!({"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":tokens}}}});
        fs::write(&file, format!("{meta}\n{event}\n")).unwrap();
    };
    write(10);
    let mut prefs = Preferences {
        auto_track_projects: true,
        ..Preferences::default()
    };
    let mut index = Index::default();
    let first = index.scan(&home, &prefs).unwrap();
    prefs
        .stopped
        .insert(path.into(), first.projects[path].clone());
    let roundtrip = serde_json::to_string(&prefs).unwrap();
    let mut prefs: Preferences = serde_json::from_str(&roundtrip).unwrap();
    write(100);
    let stopped = index.scan(&home, &prefs).unwrap();
    assert_eq!(stopped.projects[path][0].total(), 10);
    assert!(!stopped.pending.contains(&path.to_owned()));
    index.record_forgotten(&mut prefs);
    assert!(index.scan(&home, &prefs).unwrap().projects[path].is_empty());
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn pausing_preserves_usage_even_with_a_new_index() {
    use burnout::{Index, Preferences};
    use std::fs;
    let home = std::env::temp_dir().join(format!("burnout-paused-frozen-{}", std::process::id()));
    let dir = home.join("sessions");
    fs::create_dir_all(&dir).unwrap();
    let path = "/paused/project";
    let file = dir.join("session.jsonl");
    let write = |tokens: u64| {
        let meta = serde_json::json!({"type":"session_meta","payload":{"id":"stable","cwd":path}});
        let event = serde_json::json!({"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":tokens}}}});
        fs::write(&file, format!("{meta}\n{event}\n")).unwrap();
    };
    let mut prefs = Preferences {
        auto_track_projects: true,
        ..Preferences::default()
    };
    write(17);
    let first = Index::default().scan(&home, &prefs).unwrap();
    prefs.paused = true;
    prefs.paused_usage = Some(first.projects);
    write(100);
    let mut fresh = Index::default();
    let paused = fresh.scan(&home, &prefs).unwrap();
    assert_eq!(paused.projects[path][0].total(), 17);
    assert_eq!(paused.reparsed, 0);
    prefs.paused = false;
    prefs.paused_usage = None;
    assert_eq!(
        fresh.scan(&home, &prefs).unwrap().projects[path][0].total(),
        100
    );
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn only_a_recorded_abort_marks_the_latest_turn_interrupted() {
    let meta = "{\"type\":\"session_meta\",\"payload\":{\"id\":\"a\",\"cwd\":\"/project\"}}\n";
    let abort = "{\"type\":\"event_msg\",\"payload\":{\"type\":\"turn_aborted\"}}\n";
    let resumed = "{\"type\":\"event_msg\",\"payload\":{\"type\":\"task_started\"}}\n";
    let parse_case = |text: &str| {
        parse(Cursor::new(text))
            .unwrap()
            .unwrap()
            .latest_turn_interrupted
    };
    assert!(!parse_case(meta));
    assert!(parse_case(&format!("{meta}{abort}")));
    assert!(!parse_case(&format!("{meta}{abort}{resumed}")));
}

#[test]
fn spawned_fork_counts_own_response_records_and_exposes_parent_link() {
    let own = r#"{"type":"token_usage_record","payload":{"thread_id":"child","response_id":"own-1","model":"gpt-5.4","usage":{"total_tokens":20,"input_tokens":15,"cached_input_tokens":5,"output_tokens":5},"thread_token_usage":{"total_tokens":20}}}"#;
    let next = r#"{"type":"token_usage_record","payload":{"thread_id":"child","response_id":"own-2","model":"gpt-5.4-mini","usage":{"total_tokens":30,"input_tokens":24,"cached_input_tokens":6,"output_tokens":6},"thread_token_usage":{"total_tokens":50}}}"#;
    let data = [
        r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","forked_from_id":"parent","source":{"subagent":{"thread_spawn":{"parent_thread_id":"parent","agent_role":"worker"}}}}}"#,
        r#"{"type":"turn_context","payload":{"model":"parent-model","effort":"high"}}"#,
        r#"{"type":"token_usage_record","payload":{"thread_id":"parent","response_id":"copied-1","model":"parent-model","usage":{"total_tokens":100}}}"#,
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":150}}}}"#,
        own, own, next,
    ].join("\n");
    let s = parse(Cursor::new(data)).unwrap().unwrap();
    assert_eq!(s.total(), 50);
    assert_eq!(
        s.usage
            .iter()
            .map(|u| (&*u.model, u.tokens))
            .collect::<Vec<_>>(),
        [("gpt-5.4", 20), ("gpt-5.4-mini", 30)]
    );
    assert!(!s.partial);
    assert_eq!(serde_json::to_value(&s).unwrap()["parent_id"], "parent");
}

#[test]
fn unattributed_copied_subagent_total_is_not_counted_twice() {
    let data = [
        r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","forked_from_id":"parent","parent_thread_id":"parent"}}"#,
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":150}}}}"#,
    ].join("\n");
    let s = parse(Cursor::new(data)).unwrap().unwrap();
    assert_eq!(s.total(), 0);
    assert!(s.partial);
}

#[test]
fn modern_session_uses_recorded_model_when_cumulative_count_matches() {
    let data = [
        r#"{"type":"session_meta","payload":{"id":"root","cwd":"/p"}}"#,
        r#"{"type":"turn_context","payload":{"model":"default-model","effort":"high"}}"#,
        r#"{"type":"token_usage_record","payload":{"thread_id":"root","response_id":"r1","model":"actual-model","usage":{"total_tokens":12,"input_tokens":9,"cached_input_tokens":1,"output_tokens":3},"thread_token_usage":{"total_tokens":12}}}"#,
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":12}}}}"#,
    ].join("\n");
    let s = parse(Cursor::new(data)).unwrap().unwrap();
    assert_eq!(s.total(), 12);
    assert_eq!(s.usage[0].model, "actual-model");
    assert_eq!(s.usage[0].effort, "high");
}

#[test]
fn upgraded_nonfork_keeps_legacy_tokens_if_response_records_only_cover_the_tail() {
    let data = [
        r#"{"type":"session_meta","payload":{"id":"root","cwd":"/p"}}"#,
        r#"{"type":"turn_context","payload":{"model":"older"}}"#,
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":100,"input_tokens":100,"cached_input_tokens":0,"output_tokens":0}}}}"#,
        r#"{"type":"turn_context","payload":{"model":"newer"}}"#,
        r#"{"type":"token_usage_record","payload":{"thread_id":"root","response_id":"new","model":"newer","usage":{"total_tokens":20,"input_tokens":15,"cached_input_tokens":5,"output_tokens":5},"thread_token_usage":{"total_tokens":120}}}"#,
        r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":120,"input_tokens":115,"cached_input_tokens":5,"output_tokens":5}}}}"#,
    ].join("\n");
    let s = parse(Cursor::new(data)).unwrap().unwrap();
    assert_eq!(s.total(), 120);
    assert_eq!(
        s.usage
            .iter()
            .map(|u| (&*u.model, u.tokens))
            .collect::<Vec<_>>(),
        [("older", 100), ("newer", 20)]
    );
}

#[test]
fn transient_source_disconnect_keeps_last_read_usage_until_reconnected() {
    use burnout::{Index, Preferences};
    use std::fs;
    let home = sandbox("source-disconnect");
    let source = home.join("sessions");
    let moved = home.join("offline");
    fs::create_dir_all(&source).unwrap();
    let file = source.join("one.jsonl");
    fs::write(&file, concat!(
        "{\"type\":\"session_meta\",\"payload\":{\"id\":\"one\",\"cwd\":\"/p\"}}\n",
        "{\"type\":\"event_msg\",\"payload\":{\"type\":\"token_count\",\"info\":{\"total_token_usage\":{\"total_tokens\":150}}}}\n",
    )).unwrap();
    let mut prefs = Preferences::default();
    prefs.approved.insert("/p".into());
    let mut index = Index::default();
    assert_eq!(
        index.scan(&home, &prefs).unwrap().projects["/p"][0].total(),
        150
    );
    fs::rename(&source, &moved).unwrap();
    let offline = index.scan(&home, &prefs).unwrap();
    assert!(offline.errors > 0);
    assert_eq!(offline.projects["/p"][0].total(), 150);
    fs::rename(&moved, &source).unwrap();
    fs::remove_file(&file).unwrap();
    let online = index.scan(&home, &prefs).unwrap();
    assert_eq!(online.errors, 0);
    assert!(online.projects.is_empty());
    fs::remove_dir_all(home).unwrap();
}

#[test]
fn rollout_lineage_uses_own_session_ids_and_rejects_conflicts() {
    let read = |lines: &[&str]| {
        serde_json::to_value(parse(Cursor::new(lines.join("\n"))).unwrap().unwrap()).unwrap()
    };
    let child = r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p"}}"#;
    let owned = r#"{"type":"token_usage_record","payload":{"thread_id":"child","session_id":"root","response_id":"r1","model":"m","usage":{"total_tokens":20,"input_tokens":15,"cached_input_tokens":5,"output_tokens":5}}}"#;
    let foreign = r#"{"type":"token_usage_record","payload":{"thread_id":"copied","session_id":"wrong","response_id":"r2","usage":{"total_tokens":90}}}"#;
    let says_other =
        r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","session_id":"other"}}"#;
    let contradictory_parent = r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","session_id":"root","parent_thread_id":"one","source":{"subagent":{"thread_spawn":{"parent_thread_id":"two"}}}}}"#;
    let legacy_role = r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","session_id":"root","source":{"subagent":{"thread_spawn":{"parent_thread_id":"root","agent_type":"explorer"}}}}}"#;
    assert_eq!(read(&[child, foreign, owned, owned])["root_id"], "root");
    assert_eq!(read(&[child, foreign])["root_id"], serde_json::Value::Null);
    let conflict = read(&[child, owned, says_other]);
    assert_eq!(conflict["lineage_conflict"], true);
    assert_eq!(conflict["root_id"], serde_json::Value::Null);
    assert_eq!(conflict["usage"][0]["tokens"], 20);
    assert_eq!(read(&[contradictory_parent])["lineage_conflict"], true);
    assert_eq!(read(&[legacy_role])["role"], "explorer");
}

#[test]
fn duplicate_copies_do_not_choose_between_conflicting_session_roots() {
    use burnout::{Index, Preferences};
    use std::fs;
    let dir = std::env::temp_dir().join(format!("burnout-lineage-conflict-{}", std::process::id()));
    let folder = dir.join("sessions");
    fs::create_dir_all(&folder).unwrap();
    let write = |file: &str, root: Option<&str>, tokens: u64| {
        let mut meta = serde_json::json!({"id":"one-thread","cwd":"/p"});
        if let Some(root) = root {
            meta["session_id"] = root.into();
        }
        let counter = serde_json::json!({"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":tokens}}}});
        fs::write(
            folder.join(file),
            format!(
                "{}\n{counter}\n",
                serde_json::json!({"type":"session_meta","payload":meta})
            ),
        )
        .unwrap();
    };
    write("rollout-min.jsonl", Some("one-root"), 10);
    write("rollout-max.jsonl", None, 100);
    let prefs = Preferences {
        auto_track_projects: true,
        ..Preferences::default()
    };
    let snapshot = Index::default().scan(&dir, &prefs).unwrap();
    assert_eq!(
        serde_json::to_value(&snapshot.projects["/p"][0]).unwrap()["root_id"],
        "one-root"
    );
    write("rollout-mid.jsonl", Some("two-root"), 50);
    let snapshot = Index::default().scan(&dir, &prefs).unwrap();
    assert_eq!(snapshot.projects["/p"].len(), 1);
    assert_eq!(snapshot.projects["/p"][0].total(), 0);
    assert!(snapshot.projects["/p"][0].partial);
    let session = serde_json::to_value(&snapshot.projects["/p"][0]).unwrap();
    assert_eq!(session["lineage_conflict"], true);
    assert!(session["root_id"].is_null());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn linked_duplicate_cannot_replace_own_usage_with_a_larger_inherited_counter() {
    use burnout::{Index, Preferences};
    use std::fs;
    let dir = std::env::temp_dir().join(format!("burnout-linked-copies-{}", std::process::id()));
    let sessions = dir.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let write = |name, events: &[&str]| fs::write(sessions.join(name), events.join("\n")).unwrap();
    let root = r#"{"type":"session_meta","payload":{"id":"root","cwd":"/p","session_id":"root"}}"#;
    let linked = r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","session_id":"root","parent_thread_id":"root","forked_from_id":"root"}}"#;
    let unknown = r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p"}}"#;
    let parent_total = r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":100}}}}"#;
    let inherited = r#"{"type":"event_msg","payload":{"type":"token_count","info":{"total_token_usage":{"total_tokens":120}}}}"#;
    let own = r#"{"type":"token_usage_record","payload":{"thread_id":"child","session_id":"root","response_id":"own","model":"actual","usage":{"total_tokens":20,"input_tokens":15,"cached_input_tokens":5,"output_tokens":5}}}"#;
    write("rollout-root.jsonl", &[root, parent_total]);
    write("rollout-owned.jsonl", &[linked, inherited, own]);
    write("rollout-legacy-copy.jsonl", &[unknown, inherited]);
    let prefs = Preferences {
        auto_track_projects: true,
        ..Preferences::default()
    };
    let snapshot = Index::default().scan(&dir, &prefs).unwrap();
    let children = &snapshot.projects["/p"];
    assert_eq!(children.len(), 2);
    let child = children.iter().find(|s| s.id == "child").unwrap();
    assert_eq!(
        child.total(),
        20,
        "linked totals must not include the copied parent counter"
    );
    assert_eq!(children.iter().map(|s| s.total()).sum::<u64>(), 120);
    assert_eq!(child.usage[0].model, "actual");

    write("rollout-owned.jsonl", &[linked, inherited]);
    let snapshot = Index::default().scan(&dir, &prefs).unwrap();
    let child = snapshot.projects["/p"]
        .iter()
        .find(|s| s.id == "child")
        .unwrap();
    assert_eq!(child.total(), 0, "ambiguous cumulative usage is withheld");
    assert!(child.partial);
    assert_eq!(serde_json::to_value(child).unwrap()["parent_id"], "root");
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn arbitrary_custom_roles_are_recorded_without_guessing_from_nicknames_or_paths() {
    let read = |payload: serde_json::Value| {
        let mut payload = payload;
        payload["id"] = serde_json::json!("child");
        payload["cwd"] = serde_json::json!("/p");
        parse(Cursor::new(serde_json::json!({
            "type": "session_meta",
            "payload": payload
        }).to_string())).unwrap().unwrap()
    };
    for name in ["security-auditor", "doc_verifier", "DataResearcher"] {
        let top = read(serde_json::json!({"agent_role": name, "agent_nickname": "Not the role"}));
        assert_eq!(top.role.as_deref(), Some(name));
        let legacy = read(serde_json::json!({"source": {"subagent": {"thread_spawn": {
            "agent_type": name, "parent_thread_id": "root"
        }}}}));
        assert_eq!(legacy.role.as_deref(), Some(name));
        let mixed = read(serde_json::json!({"agent_type": "worker", "source": {"subagent": {"thread_spawn": {
            "agent_role": name, "parent_thread_id": "root"
        }}}}));
        assert_eq!(mixed.role.as_deref(), Some(name));
    }
    let unknown = read(serde_json::json!({"agent_nickname": "security-auditor", "agent_path": "/root/security-auditor"}));
    assert!(unknown.role.is_none());
    assert!(serde_json::to_value(&unknown).unwrap().get("agent_nickname").is_none());
    let conflicting = read(serde_json::json!({"agent_role": "security-auditor", "source": {"subagent": {"thread_spawn": {
        "agent_role": "doc_verifier", "parent_thread_id": "root"
    }}}}));
    assert!(conflicting.role.is_none());
    assert!(conflicting.partial);
}

#[test]
fn known_source_types_and_recovered_roles_do_not_require_a_toml_scan() {
    // Value: protects=parse assigns Main agent / Subagent (role not recorded) only from recorded source, and withholds a guessed role on conflict, lineage conflict, or a linked child marked Main agent; fails_when=legacy vscode/exec/mcp or source.subagent without thread_source stay Unknown, a linked child is labeled Main agent, or conflicted identity still gets a source fallback; why_new=the original cases skip those recorded_source_role arms and the linked-child / lineage / later-meta source guards; seam=none; no_claim=UI grouping that rewrites a root with children to Orchestrator
    let read = |lines: &[&str]| parse(Cursor::new(lines.join("\n"))).unwrap().unwrap();
    let main = r#"{"type":"session_meta","payload":{"id":"root","cwd":"/p","session_id":"root","thread_source":"user","source":"vscode"}}"#;
    let legacy_main = r#"{"type":"session_meta","payload":{"id":"root","cwd":"/p","source":"cli"}}"#;
    let child = r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","thread_source":"subagent","source":{"subagent":{"thread_spawn":{"parent_thread_id":"root"}}},"agent_nickname":"hidden"}}"#;
    let later = r#"{"type":"session_meta","payload":{"id":"child","agent_role":"doc_verifier"}}"#;
    let conflict = r#"{"type":"session_meta","payload":{"id":"child","agent_role":"one","source":{"subagent":{"thread_spawn":{"agent_role":"two"}}}}}"#;
    let no_evidence = r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","agent_path":"/root/reviewer"}}"#;
    assert_eq!(read(&[main]).role.as_deref(), Some("Main agent"));
    assert_eq!(read(&[legacy_main]).role.as_deref(), Some("Main agent"));
    for source in ["vscode", "exec", "mcp"] {
        let legacy = format!(
            r#"{{"type":"session_meta","payload":{{"id":"root","cwd":"/p","source":"{source}"}}}}"#
        );
        assert_eq!(read(&[&legacy]).role.as_deref(), Some("Main agent"));
    }
    assert_eq!(read(&[child]).role.as_deref(), Some("Subagent (role not recorded)"));
    let spawn_only = r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","source":{"subagent":{"thread_spawn":{"parent_thread_id":"root"}}}}}"#;
    assert_eq!(
        read(&[spawn_only]).role.as_deref(),
        Some("Subagent (role not recorded)")
    );
    let recovered = read(&[child, "invalid json", later]);
    assert!(recovered.partial);
    assert_eq!(recovered.role.as_deref(), Some("doc_verifier"));
    let contradictory = read(&[child, conflict, later]);
    assert!(contradictory.partial);
    assert!(contradictory.role.is_none());
    assert!(read(&[no_evidence]).role.is_none());
    let unknown_source = r#"{"type":"session_meta","payload":{"id":"root","cwd":"/p","thread_source":"hook"}}"#;
    assert!(read(&[unknown_source]).role.is_none());
    let impossible = r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","thread_source":"user","source":{"subagent":{"thread_spawn":{"parent_thread_id":"root"}}}}}"#;
    assert!(read(&[impossible]).role.is_none());
    let linked_main = r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","parent_thread_id":"root","thread_source":"user","source":"vscode"}}"#;
    assert!(read(&[linked_main]).role.is_none());
    let later_subagent = r#"{"type":"session_meta","payload":{"id":"root","thread_source":"subagent"}}"#;
    assert!(read(&[main, later_subagent]).role.is_none());
    let lineage_conflict = r#"{"type":"session_meta","payload":{"id":"child","cwd":"/p","parent_thread_id":"one","source":{"subagent":{"thread_spawn":{"parent_thread_id":"two"}}}}}"#;
    assert!(read(&[lineage_conflict]).role.is_none());
}

