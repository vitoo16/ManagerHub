use managerhub_fm_save::{
    Archive, DecodeError, EntityKind, MAX_SAVE_BYTES, ReadMode, parse_game_db_index,
    verify_game_db_hmac,
};
use managerhub_save_session::{SelectionSession, SessionError, open_selected_path};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::AtomicBool,
};
use tempfile::TempDir;

struct Fixtures {
    directory: TempDir,
    manifest: Value,
}

fn fixtures() -> Fixtures {
    let directory = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let status = Command::new("node")
        .current_dir(root)
        .arg("tests/native/generate-fixtures.mjs")
        .arg(directory.path())
        .status()
        .expect("Node is required for TypeScript/Rust differential tests");
    assert!(status.success());
    let manifest =
        serde_json::from_slice(&fs::read(directory.path().join("manifest.json")).unwrap()).unwrap();
    Fixtures {
        directory,
        manifest,
    }
}

impl Fixtures {
    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name).canonicalize().unwrap()
    }

    fn first(&self) -> PathBuf {
        self.path(self.manifest["fixtures"][0]["file"].as_str().unwrap())
    }
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[test]
fn all_baseline_afe_profiles_match_oracle_for_container_and_member_bytes() {
    let fixtures = fixtures();
    let records = fixtures.manifest["fixtures"].as_array().unwrap();
    assert_eq!(records.len(), 38);
    let key: Vec<u8> = serde_json::from_value(fixtures.manifest["syntheticKey"].clone()).unwrap();
    for expected in records {
        let path = fixtures.path(expected["file"].as_str().unwrap());
        let bytes = fs::read(&path).unwrap();
        let mut cursor = Cursor::new(&bytes);
        let archive = Archive::read(&mut cursor, bytes.len() as u64).unwrap();
        assert_eq!(json!(archive.compressed()), expected["compressed"]);
        let members = expected["members"].as_array().unwrap();
        assert_eq!(archive.members().len(), members.len());
        for (actual, member) in archive.members().iter().zip(members) {
            assert_eq!(actual.path, member["path"].as_str().unwrap());
            assert_eq!(json!(actual.offset), member["offset"]);
            assert_eq!(json!(actual.stored_bytes), member["storedBytes"]);
            assert_eq!(
                json!(actual.uncompressed_bytes),
                member["uncompressedBytes"]
            );
            let decoded = archive
                .read_member(&mut cursor, &actual.path, 200 * 1024 * 1024)
                .unwrap()
                .unwrap();
            assert_eq!(hash(&decoded), member["sha256"].as_str().unwrap());
            if actual.path == "game_db.dat" {
                assert_eq!(verify_game_db_hmac(&decoded, &key), Ok(()));
                let index = parse_game_db_index(&decoded, Some(&key), &AtomicBool::new(false))
                    .unwrap_or_else(|e| panic!("{}: {e:?}", expected["file"]));
                assert_eq!(
                    serde_json::to_value(index.summary()).unwrap(),
                    expected["database"]
                );
                for kind in [
                    EntityKind::Player,
                    EntityKind::Staff,
                    EntityKind::Club,
                    EntityKind::Team,
                    EntityKind::Stadium,
                    EntityKind::Nation,
                    EntityKind::Competition,
                ] {
                    let key = serde_json::to_value(kind).unwrap();
                    let page = index.page(kind, 0, 100).unwrap();
                    assert_eq!(
                        serde_json::to_value(page.records).unwrap(),
                        expected["identities"][key.as_str().unwrap()]
                    );
                    for row in page.records {
                        assert_eq!(index.find(kind, row.uid), Some(row));
                    }
                }
                for kind in [
                    EntityKind::Club,
                    EntityKind::Team,
                    EntityKind::Stadium,
                    EntityKind::Nation,
                    EntityKind::Competition,
                ] {
                    let key = serde_json::to_value(kind).unwrap();
                    for expected_detail in expected["organizationDetails"][key.as_str().unwrap()]
                        .as_array()
                        .unwrap()
                    {
                        let uid = expected_detail["identity"]["uid"].as_i64().unwrap() as i32;
                        let mut actual = match kind {
                            EntityKind::Club => {
                                serde_json::to_value(index.club_detail(uid).unwrap())
                            }
                            EntityKind::Team => {
                                serde_json::to_value(index.team_detail(uid).unwrap())
                            }
                            EntityKind::Stadium => {
                                serde_json::to_value(index.stadium_detail(uid).unwrap())
                            }
                            EntityKind::Nation => {
                                serde_json::to_value(index.nation_detail(uid).unwrap())
                            }
                            EntityKind::Competition => {
                                serde_json::to_value(index.competition_detail(uid).unwrap())
                            }
                            _ => unreachable!(),
                        }
                        .unwrap();
                        let mut expected_detail = expected_detail.clone();
                        if kind == EntityKind::Stadium {
                            for key in ["latitude", "longitude"] {
                                let actual = actual.as_object_mut().unwrap().remove(key).unwrap();
                                let expected = expected_detail
                                    .as_object_mut()
                                    .unwrap()
                                    .remove(key)
                                    .unwrap();
                                assert_eq!(
                                    actual.as_f64(),
                                    expected.as_f64(),
                                    "stadium {uid}: {key}"
                                );
                            }
                        }
                        assert_eq!(
                            actual, expected_detail,
                            "{kind:?} {uid}, {}",
                            expected["file"]
                        );
                    }
                }
                for expected_detail in expected["personDetails"]["player"].as_array().unwrap() {
                    let uid = expected_detail["identity"]["uid"].as_i64().unwrap() as i32;
                    let editor =
                        serde_json::to_value(index.player_detail(uid, ReadMode::Editor).unwrap())
                            .unwrap();
                    assert_eq!(
                        &editor, expected_detail,
                        "player {uid}, {}",
                        expected["file"]
                    );
                    let realism =
                        serde_json::to_value(index.player_detail(uid, ReadMode::Realism).unwrap())
                            .unwrap();
                    let mut public = editor;
                    public.as_object_mut().unwrap().remove("private");
                    assert_eq!(realism, public);
                }
                for expected_detail in expected["personDetails"]["staff"].as_array().unwrap() {
                    let uid = expected_detail["identity"]["uid"].as_i64().unwrap() as i32;
                    let editor =
                        serde_json::to_value(index.staff_detail(uid, ReadMode::Editor).unwrap())
                            .unwrap();
                    for key in [
                        "identity",
                        "birthDate",
                        "calendarAge",
                        "primaryNationUid",
                        "isHuman",
                        "attributes",
                        "private",
                    ] {
                        assert_eq!(
                            editor[key], expected_detail[key],
                            "staff {uid}: {key}, {}",
                            expected["file"]
                        );
                    }
                    for (actual_key, expected_key) in [
                        ("weeklyWageGbp", "weeklyWageGbp"),
                        ("expiresAt", "contractExpiresAt"),
                        ("jobType", "jobType"),
                    ] {
                        assert_eq!(
                            editor["contract"][actual_key],
                            expected_detail[expected_key]
                        );
                    }
                    let realism =
                        serde_json::to_value(index.staff_detail(uid, ReadMode::Realism).unwrap())
                            .unwrap();
                    let mut public = editor;
                    public.as_object_mut().unwrap().remove("private");
                    assert_eq!(realism, public);
                }
                assert!(index.player_detail(i32::MIN, ReadMode::Editor).is_none());
                assert!(index.staff_detail(i32::MIN, ReadMode::Realism).is_none());
                assert!(index.page(EntityKind::Player, 0, 101).is_none());
                assert!(index.page(EntityKind::Player, usize::MAX, 1).is_none());
                assert_eq!(
                    verify_game_db_hmac(&decoded, b"incorrect key"),
                    Err(DecodeError::TamperedChecksum)
                );
                let mut changed = decoded;
                changed[9] ^= 1;
                assert_eq!(
                    verify_game_db_hmac(&changed, &key),
                    Err(DecodeError::TamperedChecksum)
                );
            }
        }
        let opened = open_selected_path(&path, &AtomicBool::new(false)).unwrap();
        let value = serde_json::to_value(opened.source()).unwrap();
        assert_eq!(value["sha256"], expected["sha256"]);
        assert_eq!(value["size"], expected["size"]);
        assert_eq!(value["compressed"], expected["compressed"]);
        assert_eq!(value["summary"], expected["summary"]);
        assert_eq!(value["memberCount"], members.len());
        assert_eq!(value["writeCapability"], false);
        let mut structural = expected["database"].clone();
        structural["checksumVerified"] = json!(false);
        assert_eq!(value["database"], structural);
        assert_eq!(fs::read(path).unwrap(), bytes);
    }
}

#[test]
fn malformed_bounds_and_consumption_are_rejected() {
    let fixtures = fixtures();
    let bytes = fs::read(fixtures.first()).unwrap();
    let mut wrong = bytes.clone();
    wrong[2] = b'x';
    assert_eq!(
        Archive::read(&mut Cursor::new(&wrong), wrong.len() as u64).unwrap_err(),
        DecodeError::InvalidSignature
    );
    let mut fmf = bytes.clone();
    fmf[2..6].copy_from_slice(b"fmf.");
    assert_eq!(
        Archive::read(&mut Cursor::new(&fmf), fmf.len() as u64).unwrap_err(),
        DecodeError::UnsupportedContainer
    );
    let mut bad_pointer = bytes.clone();
    bad_pointer[9..13].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(
        Archive::read(&mut Cursor::new(&bad_pointer), bad_pointer.len() as u64).unwrap_err(),
        DecodeError::CorruptDirectory
    );
    let mut extra = bytes.clone();
    extra.push(0);
    assert_eq!(
        Archive::read(&mut Cursor::new(&extra), extra.len() as u64).unwrap_err(),
        DecodeError::CorruptDirectory
    );
    assert!(
        Archive::read(
            &mut Cursor::new(&bytes[..bytes.len() - 1]),
            bytes.len() as u64 - 1
        )
        .is_err()
    );
    assert_eq!(
        Archive::read(&mut Cursor::new(&bytes), MAX_SAVE_BYTES + 1).unwrap_err(),
        DecodeError::SizeLimitExceeded
    );
    let mut bad_member = bytes.clone();
    bad_member[18] = 0;
    let archive = Archive::read(&mut Cursor::new(&bad_member), bad_member.len() as u64).unwrap();
    assert_eq!(
        archive.read_member(
            &mut Cursor::new(&bad_member),
            "save_game_summary.dat",
            1024 * 1024
        ),
        Err(DecodeError::CorruptMember)
    );
    assert_eq!(
        archive.read_member(&mut Cursor::new(&bytes), "game_db.dat", 1),
        Err(DecodeError::SizeLimitExceeded)
    );
}

#[test]
fn selection_is_read_only_revisioned_and_failure_preserves_current() {
    let fixtures = fixtures();
    let path = fixtures.first();
    let original = fs::read(&path).unwrap();
    let mut session = SelectionSession::default();
    let cancel = AtomicBool::new(false);
    let selected = session
        .select(open_selected_path(&path, &cancel).unwrap())
        .unwrap()
        .clone();
    let first = selected.id.clone();
    let page = session.page(&first, EntityKind::Player, 0, 3).unwrap();
    assert_eq!(page.records.len(), 3);
    assert_eq!(page.total, 14);
    assert!(matches!(
        session.page(&first, EntityKind::Player, 0, 101),
        Err(SessionError::InvalidQuery)
    ));
    let player = session
        .entity_detail(&first, EntityKind::Player, page.records[0].uid)
        .unwrap();
    let staff_uid = session
        .page(&first, EntityKind::Staff, 0, 1)
        .unwrap()
        .records[0]
        .uid;
    let staff = session
        .entity_detail(&first, EntityKind::Staff, staff_uid)
        .unwrap();
    assert!(matches!(
        session.entity_detail(&first, EntityKind::Club, i32::MIN),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        session.entity_detail("999", EntityKind::Player, page.records[0].uid),
        Err(SessionError::StaleSelection)
    ));
    let wire_path = fixtures.directory.path().join("selection.json");
    let mut details = vec![player, staff];
    for kind in [
        EntityKind::Club,
        EntityKind::Team,
        EntityKind::Stadium,
        EntityKind::Nation,
        EntityKind::Competition,
    ] {
        let uid = session.page(&first, kind, 0, 1).unwrap().records[0].uid;
        details.push(session.entity_detail(&first, kind, uid).unwrap());
    }
    fs::write(
        &wire_path,
        serde_json::to_vec(&json!({ "selection": selected, "page": page, "details": details }))
            .unwrap(),
    )
    .unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        Command::new("node")
            .current_dir(root)
            .arg("tests/native/validate-ipc.mjs")
            .arg(wire_path)
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(
        open_selected_path(&path, &AtomicBool::new(true)).unwrap_err(),
        SessionError::Cancelled
    );
    assert_eq!(session.selected().unwrap().id, first);
    let invalid = path.with_extension("txt");
    assert_eq!(
        open_selected_path(&invalid, &cancel).unwrap_err(),
        SessionError::InvalidPath
    );
    assert_eq!(session.selected().unwrap().id, first);
    let second = session
        .select(open_selected_path(&path, &cancel).unwrap())
        .unwrap()
        .id
        .clone();
    assert_ne!(first, second);
    assert!(matches!(
        session.page(&first, EntityKind::Player, 0, 3),
        Err(SessionError::StaleSelection)
    ));
    assert_eq!(session.close(&first), Err(SessionError::StaleSelection));
    session.close(&second).unwrap();
    assert!(session.selected().is_none());
    assert!(matches!(
        session.page(&second, EntityKind::Player, 0, 3),
        Err(SessionError::StaleSelection)
    ));
    assert_eq!(fs::read(path).unwrap(), original);
}

#[cfg(unix)]
#[test]
fn symlinks_are_not_followed() {
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("link.fm");
    let fixtures = fixtures();
    std::os::unix::fs::symlink(fixtures.first(), &link).unwrap();
    assert_eq!(
        open_selected_path(&link, &AtomicBool::new(false)).unwrap_err(),
        SessionError::InvalidPath
    );
}

#[test]
fn full_table_traversal_rejects_invalid_database_before_publish() {
    let fixtures = fixtures();
    let bytes = fs::read(fixtures.first()).unwrap();
    let mut source = Cursor::new(&bytes);
    let archive = Archive::read(&mut source, bytes.len() as u64).unwrap();
    let db = archive
        .read_member(&mut source, "game_db.dat", 200 * 1024 * 1024)
        .unwrap()
        .unwrap();
    let cancel = AtomicBool::new(false);
    let structural = parse_game_db_index(&db, None, &cancel).unwrap();
    assert!(!structural.summary().checksum_verified);
    assert_eq!(
        parse_game_db_index(&db, None, &AtomicBool::new(true)).unwrap_err(),
        DecodeError::Cancelled
    );
    for length in [0, 6, 53, db.len() / 2, db.len() - 1] {
        assert!(parse_game_db_index(&db[..length], None, &cancel).is_err());
    }
    let mut unsupported = db.clone();
    unsupported[6..8].copy_from_slice(&0x775u16.to_le_bytes());
    assert_eq!(
        parse_game_db_index(&unsupported, None, &cancel).unwrap_err(),
        DecodeError::UnsupportedDbVersion
    );
    let mut extra = db.clone();
    extra.push(0);
    assert_eq!(
        parse_game_db_index(&extra, None, &cancel).unwrap_err(),
        DecodeError::CorruptDatabase
    );
    let mut wrong_footer = db.clone();
    let hash_length = wrong_footer.len() - 68;
    wrong_footer[hash_length..hash_length + 4].copy_from_slice(&63i32.to_le_bytes());
    assert_eq!(
        parse_game_db_index(&wrong_footer, None, &cancel).unwrap_err(),
        DecodeError::CorruptDatabase
    );
    // Synthetic header has zero optional lists; its first table starts immediately after 54 bytes.
    let mut oversized = db.clone();
    oversized[54..58].copy_from_slice(&2_000_001u32.to_le_bytes());
    assert_eq!(
        parse_game_db_index(&oversized, None, &cancel).unwrap_err(),
        DecodeError::SizeLimitExceeded
    );
    // Exercise the nonempty fixed-width award table; retain the structural-only checksum label.
    let mut populated = db.clone();
    populated[54..58].copy_from_slice(&1u32.to_le_bytes());
    let award_record = vec![0; 1 + 14 + 2 + 2 + 4 + 4 + 4 + 5 + 4 + 10 + 4 + 1 + 4 + 12];
    populated.splice(59..59, award_record);
    let parsed = parse_game_db_index(&populated, None, &cancel).unwrap();
    assert_eq!(parsed.summary().counts.awards, 1);
    assert_eq!(
        parsed.summary().counts.players,
        structural.summary().counts.players
    );
    let key: Vec<u8> = serde_json::from_value(fixtures.manifest["syntheticKey"].clone()).unwrap();
    assert_eq!(
        parse_game_db_index(&populated, Some(&key), &cancel).unwrap_err(),
        DecodeError::TamperedChecksum
    );
}

#[test]
fn large_identity_pages_are_bounded_and_do_not_reopen_source() {
    let dir = tempfile::tempdir().unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let save = dir.path().join("large.fm");
    assert!(
        Command::new("node")
            .current_dir(root)
            .args(["tests/native/generate-benchmark.mjs", "10000"])
            .arg(&save)
            .status()
            .unwrap()
            .success()
    );
    let save = save.canonicalize().unwrap();
    let before = hash(&fs::read(&save).unwrap());
    let mut session = SelectionSession::default();
    let opened = open_selected_path(&save, &AtomicBool::new(false)).unwrap();
    assert_eq!(opened.source().sha256, before);
    let id = session.select(opened).unwrap().id.clone();
    assert_eq!(hash(&fs::read(&save).unwrap()), before);
    // Move only this disposable synthetic fixture; queries must use the retained index.
    fs::rename(&save, dir.path().join("detached.fm")).unwrap();
    for offset in (0..10_000).step_by(50) {
        let page = session.page(&id, EntityKind::Player, offset, 50).unwrap();
        assert_eq!(page.total, 10_000);
        assert_eq!(page.records.len(), 50);
        assert_eq!(page.records[0].uid, 100_000 + offset as i32);
        assert_eq!(page.records[49].uid, 100_049 + offset as i32);
        assert!(serde_json::to_vec(&page).unwrap().len() < 16 * 1024);
        let detail = session
            .entity_detail(&id, EntityKind::Player, page.records[0].uid)
            .unwrap();
        let detail = serde_json::to_value(detail).unwrap();
        assert!(detail["record"].get("private").is_none());
        assert!(serde_json::to_vec(&detail).unwrap().len() < 8 * 1024);
        assert_eq!(session.page(&id, EntityKind::Club, 0, 50).unwrap().total, 3);
    }
    let club = session
        .entity_detail(
            &id,
            EntityKind::Club,
            session.page(&id, EntityKind::Club, 0, 1).unwrap().records[0].uid,
        )
        .unwrap();
    assert!(serde_json::to_vec(&club).unwrap().len() < 8 * 1024);
    session.close(&id).unwrap();
    assert!(matches!(
        session.entity_detail(&id, EntityKind::Player, 100_000),
        Err(SessionError::StaleSelection)
    ));
    assert!(matches!(
        session.page(&id, EntityKind::Player, 0, 50),
        Err(SessionError::StaleSelection)
    ));
}
