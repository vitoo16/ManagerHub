use super::*;
use serde_json::{Value, json};
use tempfile::tempdir;

fn record(key: &str) -> Value {
    json!({"id":key,"schemaVersion":1,"savedAt":"2026-12-01T12:00:00.000Z","dataset":{
        "fileName":"squad.csv","importedAt":"2026-12-01T11:00:00.000Z","players":[{
            "id":"export-row-1","name":"Nguyễn Văn A","position":"ST","age":21,"club":"Harbor City","nationality":null,
            "attributes":{"passing":12,"finishing":17},"source":"game_export","verification":"provisional"}],
        "attributeColumns":["passing","finishing"],"warnings":[],"source":"game_export","actualCaAvailable":false,"potentialAbilityAvailable":false
    }})
}
fn raw(key: &str) -> String {
    record(key).to_string()
}

#[test]
fn portable_envelope_requires_exact_browser_compact_spellings() {
    let dir = tempdir().unwrap();
    let raw = raw("portable");
    let path = dir.path().join("archive.json");
    fs::write(&path, envelope(&raw, &digest(&raw))).unwrap();
    assert_eq!(read_archive_path(&path).unwrap().summary.id, "portable");
    let escaped = raw.replace("Nguyễn", "Nguy\\u1ec5n");
    let pretty = serde_json::to_string_pretty(&record("portable")).unwrap();
    for invalid in [escaped, pretty] {
        fs::write(&path, envelope(&invalid, &digest(&invalid))).unwrap();
        assert!(matches!(
            read_archive_path(&path),
            Err(SessionError::InvalidQuery)
        ));
    }
}

#[test]
fn opened_roster_pages_remain_bounded_without_redecoding() {
    let dir = tempdir().unwrap();
    let mut payload = record("paged");
    let template = payload["dataset"]["players"][0].clone();
    payload["dataset"]["players"] = json!(
        (0..123)
            .map(|i| {
                let mut player = template.clone();
                player["id"] = json!(format!("row-{i}"));
                player["name"] = json!(format!("Nguyễn {i}"));
                player
            })
            .collect::<Vec<_>>()
    );
    let saved = save(dir.path(), None, &payload.to_string(), false).unwrap();
    let mut roster = open_roster(dir.path(), "paged", &saved.token).unwrap();
    assert_eq!(roster.page("", 0).unwrap().rows.len(), 50);
    assert_eq!(roster.page("", 50).unwrap().rows.len(), 50);
    let last = roster.page("", 100).unwrap();
    assert_eq!((last.rows.len(), last.total), (23, 123));
    assert_eq!(last.rows[0].id, "row-100");
    assert_eq!(roster.page("NGUYỄN 12", 0).unwrap().total, 4);
    assert!(roster.page("", 150).is_err());
    assert!(roster.page("", 1).is_err());
    fs::write(roster_path(dir.path(), "paged"), "broken").unwrap();
    assert_eq!(roster.detail("row-100").unwrap().attributes["passing"], 12);
    assert!(export_archive(dir.path(), "paged", &saved.token).is_err());
}

#[test]
fn ranking_retains_unknowns_and_stable_page_order_with_one_cache() {
    let dir = tempdir().unwrap();
    let mut payload = record("ranked");
    let template = payload["dataset"]["players"][0].clone();
    let role = "advanced-forward";
    let attributes = managerhub_domain::roles::score_baseline(role, |_| Some(20)).unwrap();
    let keys: Vec<_> = attributes
        .evidence()
        .iter()
        .map(|e| e.attribute())
        .collect();
    payload["dataset"]["attributeColumns"] = json!(keys);
    payload["dataset"]["players"] = json!(
        (0..123)
            .map(|i| {
                let mut player = template.clone();
                player["id"] = json!(format!("row-{i}"));
                player["name"] = json!(format!("Nguyễn {i}"));
                // Higher score late in the source; identical scores preserve source order;
                // unknown rows remain visible and are never turned into zeroes.
                player["attributes"] = if i < 2 {
                    json!({})
                } else {
                    let value = if i >= 100 { 20 } else { 1 };
                    serde_json::to_value(
                        keys.iter()
                            .map(|key| (*key, value))
                            .collect::<BTreeMap<_, _>>(),
                    )
                    .unwrap()
                };
                player
            })
            .collect::<Vec<_>>()
    );
    let saved = save(dir.path(), None, &payload.to_string(), false).unwrap();
    let mut roster = open_roster(dir.path(), "ranked", &saved.token).unwrap();
    let first = roster.ranked_page("", 0, role).unwrap();
    assert_eq!(first.rows.len(), 50);
    assert_eq!(first.total, 123);
    assert_eq!(first.rows[0].id, "row-100");
    assert_eq!(first.rows[0].role_fit.unwrap().score, Some(100));
    assert_eq!(first.rows[23].id, "row-2");
    assert_eq!(first.rows[23].role_fit.unwrap().score, Some(0));
    let cache = roster.ranked.as_ref().unwrap().ranks.as_ptr();
    let second = roster.ranked_page("", 50, role).unwrap();
    let tail = roster.ranked_page("", 100, role).unwrap();
    assert_eq!(roster.ranked.as_ref().unwrap().ranks.as_ptr(), cache);
    assert_eq!(second.rows.len(), 50);
    assert_eq!(tail.rows.len(), 23);
    assert_eq!(tail.rows[21].id, "row-0");
    assert_eq!(tail.rows[21].role_fit.unwrap().score, None);
    assert_eq!(tail.rows[22].id, "row-1");
    let ids: HashSet<_> = first
        .rows
        .iter()
        .chain(&second.rows)
        .chain(&tail.rows)
        .map(|r| &r.id)
        .collect();
    assert_eq!(ids.len(), 123);
    assert!(roster.ranked_page("", 150, role).is_err());
    assert!(roster.ranked_page("", 1, role).is_err());
    assert!(roster.ranked_page("no match", 0, "bad-role").is_err());
    assert_eq!(roster.ranked_page("NGUYỄN 12", 0, role).unwrap().total, 4);
    assert_eq!(roster.ranked_page("no match", 0, role).unwrap().total, 0);
    let detail = roster.detail("row-0").unwrap();
    assert!(
        detail
            .roles
            .iter()
            .all(|r| r.score.is_none() && r.coverage == 0.)
    );
    assert!(roster.page("", 0).unwrap().rows[0].role_fit.is_none());
    assert!(roster.ranked.is_none()); // source browse unchanged
}

#[test]
fn portable_archive_checks_digest_preserves_exact_bytes_and_never_clobbers() {
    let dir = tempdir().unwrap();
    let root = dir.path().join("library");
    let raw = record("legacy").to_string();
    let sha = digest(&raw);
    assert_eq!(
        import_archive(&root, None, &raw, &"0".repeat(64)).unwrap_err(),
        SessionError::InvalidQuery
    );
    assert!(read(&root).unwrap().is_none());
    let first = import_archive(&root, None, &raw, &sha).unwrap();
    assert_eq!(open(&root, "legacy").unwrap(), raw);
    let second = record("second").to_string();
    assert_eq!(
        import_archive(&root, None, &second, &digest(&second)).unwrap_err(),
        SessionError::StorageConflict
    );
    assert_eq!(
        import_archive(&root, Some(&first.token), &raw, &sha).unwrap_err(),
        SessionError::StorageConflict
    );
    let mut conflicting = record("legacy");
    conflicting["dataset"]["players"][0]["attributes"]["passing"] = json!(13);
    let conflicting = conflicting.to_string();
    assert_eq!(
        import_archive(
            &root,
            Some(&first.token),
            &conflicting,
            &digest(&conflicting)
        )
        .unwrap_err(),
        SessionError::StorageConflict
    );
    let duplicated = raw.replace("\"passing\":12", "\"passing\":11,\"passing\":12");
    assert_ne!(duplicated, raw);
    assert_eq!(
        import_archive(&root, Some(&first.token), &duplicated, &digest(&duplicated)).unwrap_err(),
        SessionError::InvalidQuery
    );
    assert_eq!(read(&root).unwrap().unwrap().token, first.token);
    assert_eq!(open(&root, "legacy").unwrap(), raw);
    let final_snapshot =
        import_archive(&root, Some(&first.token), &second, &digest(&second)).unwrap();
    assert_eq!(final_snapshot.items.len(), 2);
    assert_eq!(open(&root, "second").unwrap(), second);
}

#[test]
fn resumable_copy_exact_bytes_and_explicit_partial_finish() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let a = raw("old-1");
    let b = raw("old-2");
    let c = raw("old-3");
    let plan = vec![
        validate(&a).unwrap(),
        validate(&b).unwrap(),
        validate(&c).unwrap(),
    ];
    fs::write(root.join("unrelated.json"), "keep").unwrap();
    assert!(read(root).unwrap().is_none());
    let begun = control(
        root,
        None,
        Control::Begin {
            summaries: plan.clone(),
        },
    )
    .unwrap();
    assert_eq!(begun.pending, plan);
    assert_eq!(
        save(root, Some(&begun.token), &a, false).unwrap_err(),
        SessionError::StorageLimit
    );
    let copied = save(root, Some(&begun.token), &a, true).unwrap();
    assert_eq!(copied.items.len(), 1);
    assert_eq!(copied.pending.len(), 2);
    assert_eq!(
        open(root, "old-1").unwrap_err(),
        SessionError::StorageConflict
    );
    // A newly opened catalogue can resume the remaining IDs without reading all payloads.
    let reopened = read(root).unwrap().unwrap();
    assert_eq!(reopened.token, copied.token);
    assert_eq!(
        save(root, Some(&begun.token), &b, true).unwrap_err(),
        SessionError::StorageConflict
    );
    let second = save(root, Some(&reopened.token), &b, true).unwrap();
    let done = control(root, Some(&second.token), Control::FinishPartial).unwrap();
    assert_eq!(done.items.len(), 2);
    assert!(done.pending.is_empty());
    assert_eq!(open(root, "old-1").unwrap(), a);
    assert_eq!(open(root, "old-2").unwrap(), b);
    assert!(open(root, "old-3").is_err());
    assert_eq!(
        fs::read_to_string(root.join("unrelated.json")).unwrap(),
        "keep"
    );
    assert_eq!(
        control(root, None, Control::Begin { summaries: vec![] }).unwrap_err(),
        SessionError::StorageConflict
    );
}

#[test]
fn save_open_delete_and_manifest_only_listing() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let a = raw("one");
    let b = raw("two");
    let empty = control(root, None, Control::Begin { summaries: vec![] }).unwrap();
    let one = save(root, Some(&empty.token), &a, false).unwrap();
    let two = save(root, Some(&one.token), &b, false).unwrap();
    assert_eq!(open(root, "two").unwrap(), b);
    fs::write(roster_path(root, "one"), "corrupt").unwrap();
    // Summary list doesn't read or cache either roster. Corrupt record fails only when selected.
    assert_eq!(read(root).unwrap().unwrap().items.len(), 2);
    assert!(open(root, "one").is_err());
    assert_eq!(open(root, "two").unwrap(), b);
    assert_eq!(
        control(root, Some(&one.token), Control::Remove { id: "two".into() }).unwrap_err(),
        SessionError::StorageConflict
    );
    let removed = control(root, Some(&two.token), Control::Remove { id: "one".into() }).unwrap();
    assert!(!roster_path(root, "one").exists());
    assert_eq!(removed.items.len(), 1);
}

#[test]
fn rejects_hidden_facts_and_invalid_legacy_without_publishing() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let mut invalid = Vec::new();
    for (key, value) in [
        ("actualCa", json!(150)),
        ("nativeId", json!(42)),
        ("hiddenPlaying", json!({"dirtiness":1})),
        ("verification", json!("verified")),
        ("age", json!(99)),
        ("source", json!("decoded_save")),
        ("attributes", json!({"finishing":21})),
        ("attributes", json!({"secret":12})),
    ] {
        let mut row = record("one");
        row["dataset"]["players"][0][key] = value;
        invalid.push(row);
    }
    let mut duplicate = record("one");
    let p = duplicate["dataset"]["players"][0].clone();
    duplicate["dataset"]["players"]
        .as_array_mut()
        .unwrap()
        .push(p);
    invalid.push(duplicate);
    let mut bad = record("one");
    bad["dataset"]["potentialAbilityAvailable"] = json!(true);
    invalid.push(bad);
    for row in invalid {
        assert!(save(root, None, &row.to_string(), false).is_err());
    }
    assert!(read(root).unwrap().is_none());
    let a = raw("a");
    let mut summary = validate(&a).unwrap();
    summary.player_count += 1;
    let plan = control(
        root,
        None,
        Control::Begin {
            summaries: vec![summary],
        },
    )
    .unwrap();
    assert!(save(root, Some(&plan.token), &a, true).is_err());
    assert_eq!(read(root).unwrap().unwrap().token, plan.token);
    assert!(!roster_path(root, "a").exists());
}

#[test]
fn capacity_conflict_and_orphan_recovery() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let mut token = None;
    for n in 0..MAX_COUNT {
        let s = save(root, token.as_deref(), &raw(&format!("key-{n}")), false).unwrap();
        token = Some(s.token);
    }
    assert_eq!(
        save(root, token.as_deref(), &raw("overflow"), false).unwrap_err(),
        SessionError::StorageLimit
    );
    assert_eq!(
        save(root, token.as_deref(), &raw("key-1"), false).unwrap_err(),
        SessionError::StorageConflict
    );
    let held = lock_catalogue(root, LOCK).unwrap();
    assert_eq!(
        control(
            root,
            token.as_deref(),
            Control::Remove { id: "key-0".into() }
        )
        .unwrap_err(),
        SessionError::StorageConflict
    );
    drop(held);
    let path = roster_path(root, "abandoned");
    fs::write(&path, raw("abandoned")).unwrap();
    let result = control(
        root,
        token.as_deref(),
        Control::Remove { id: "key-0".into() },
    )
    .unwrap();
    assert!(!path.exists());
    assert_eq!(result.items.len(), MAX_COUNT - 1);
    fs::write(root.join(MANIFEST), "malformed").unwrap();
    assert!(save(root, Some(&result.token), &raw("new"), false).is_err());
    assert_eq!(
        fs::read_to_string(root.join(MANIFEST)).unwrap(),
        "malformed"
    );
    assert!(roster_path(root, "key-1").exists());
}

#[test]
fn missing_manifest_with_roster_files_is_not_a_fresh_library() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let record = raw("one");
    save(root, None, &record, false).unwrap();
    fs::remove_file(root.join(MANIFEST)).unwrap();
    assert!(read(root).is_err());
    assert!(control(root, None, Control::Begin { summaries: vec![] }).is_err());
    assert!(save(root, None, &raw("other"), false).is_err());
    assert_eq!(
        fs::read_to_string(roster_path(root, "one")).unwrap(),
        record
    );
}

#[cfg(unix)]
#[test]
fn linked_rosters_and_catalogue_rejected() {
    use std::os::unix::fs::symlink;
    let dir = tempdir().unwrap();
    let root = dir.path().join("library");
    let outside = dir.path().join("unrelated");
    fs::write(&outside, "preserve").unwrap();
    let a = save(&root, None, &raw("one"), false).unwrap();
    let path = roster_path(&root, "one");
    fs::remove_file(&path).unwrap();
    symlink(&outside, &path).unwrap();
    assert!(open(&root, "one").is_err());
    assert!(control(&root, Some(&a.token), Control::Remove { id: "one".into() }).is_err());
    assert_eq!(fs::read_to_string(&outside).unwrap(), "preserve");
    fs::remove_file(root.join(MANIFEST)).unwrap();
    symlink(&outside, root.join(MANIFEST)).unwrap();
    assert!(read(&root).is_err());
    assert!(save(&root, None, &raw("other"), false).is_err());
}

#[test]
fn maximum_player_count_single_roster() {
    let dir = tempdir().unwrap();
    let mut r = record("large");
    let attrs: BTreeMap<_, _> = ATTRIBUTES.iter().map(|&k| (k, 12)).collect();
    r["dataset"]["attributeColumns"] = json!(ATTRIBUTES);
    let mut p = r["dataset"]["players"][0].clone();
    p["attributes"] = json!(attrs);
    r["dataset"]["players"] = Value::Array(
        (0..MAX_PLAYERS)
            .map(|i| {
                let mut player = p.clone();
                player["id"] = json!(format!("export-row-{i}"));
                player
            })
            .collect(),
    );
    let raw = r.to_string();
    drop(r);
    let s = save(dir.path(), None, &raw, false).unwrap();
    assert_eq!(s.items[0].player_count, MAX_PLAYERS);
    assert_eq!(open(dir.path(), "large").unwrap(), raw);
    drop(raw);
    let mut roster = open_roster(dir.path(), "large", &s.token).unwrap();
    let first = roster.ranked_page("", 0, "advanced-forward").unwrap();
    let last = roster
        .ranked_page("", MAX_PLAYERS - 50, "advanced-forward")
        .unwrap();
    assert_eq!((first.total, last.total), (MAX_PLAYERS, MAX_PLAYERS));
    assert_eq!(
        last.rows.last().unwrap().id,
        format!("export-row-{}", MAX_PLAYERS - 1)
    );
    assert!(
        first
            .rows
            .iter()
            .chain(&last.rows)
            .all(|r| r.role_fit.unwrap().score == Some(58))
    );
    assert_eq!(roster.ranked.as_ref().unwrap().ranks.len(), MAX_PLAYERS);
    // Exact output remains one roster and list remains a tiny summary.
    assert!(serde_json::to_string(&s).unwrap().len() < 1024);
}
