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
    index.forget(&mut prefs);
    assert!(index.scan(&home, &prefs).unwrap().projects.is_empty());
    assert!(file.exists());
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
