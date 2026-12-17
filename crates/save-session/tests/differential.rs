use managerhub_fm_save::{
    Archive, DecodeError, EntityKind, MAX_SAVE_BYTES, ReadMode, parse_game_db_index,
    verify_game_db_hmac,
};
use managerhub_save_session::{
    SelectionSession, SessionError, open_selected_path, open_selected_path_with_identity,
};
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

fn assert_wire_contract(session: &mut SelectionSession, fixtures: &Fixtures) {
    let selection = session.selected().unwrap().clone();
    let id = &selection.id;
    let details: Vec<_> = [
        EntityKind::Player,
        EntityKind::Staff,
        EntityKind::Club,
        EntityKind::Team,
        EntityKind::Stadium,
        EntityKind::Nation,
        EntityKind::Competition,
    ]
    .into_iter()
    .map(|kind| {
        let uid = session.page(id, kind, 0, 1).unwrap().records[0].uid;
        session.entity_detail(id, kind, uid).unwrap()
    })
    .collect();
    let player_uid = session.page(id, EntityKind::Player, 0, 1).unwrap().records[0].uid;
    let target = json!({"roleId":"central-midfielder","position":"MC","duty":"support"});
    let roles = [
        session.role_fits(id, player_uid, None).unwrap(),
        session
            .role_fits(
                id,
                player_uid,
                Some(serde_json::from_value(target).unwrap()),
            )
            .unwrap(),
    ];
    let draft_fields = if selection.context.mode == ReadMode::Editor {
        use managerhub_save_session::DraftEntity;
        [
            (EntityKind::Player, DraftEntity::Player),
            (EntityKind::Staff, DraftEntity::Staff),
            (EntityKind::Club, DraftEntity::Club),
            (EntityKind::Stadium, DraftEntity::Stadium),
        ]
        .into_iter()
        .map(|(entity, kind)| {
            let uid = session.page(id, entity, 0, 1).unwrap().records[0].uid;
            session.draft_fields(id, kind, uid).unwrap()
        })
        .collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let batch_previews = if selection.context.mode == ReadMode::Editor {
        let club_uid = session.page(id, EntityKind::Club, 0, 1).unwrap().records[0].uid;
        [
            json!({"type":"mass","kind":"player","scope":{"all":false,"search":player_uid.to_string(),"clubUid":null,"maximumAge":null},"fields":[{"field":"actualCa","value":199}]}),
            json!({"type":"preset","kind":"player","uid":player_uid,"preset":"inspire_morale"}),
            json!({"type":"preset","kind":"club","uid":club_uid,"preset":"match_squad_ca_pa"}),
            json!({"type":"mass","kind":"player","scope":{"all":false,"search":"__no_matching_entity__","clubUid":null,"maximumAge":null},"fields":[{"field":"actualCa","value":199}]})
        ].into_iter().map(|request| {
            let response = session.preview_batch_draft(id, serde_json::from_value(request.clone()).unwrap()).unwrap();
            json!({"request":request,"response":response})
        }).collect::<Vec<_>>()
    } else {
        Vec::new()
    };
    let ability = if selection.context.mode == ReadMode::Editor {
        Some(session.ability_budget(id, player_uid, None).unwrap())
    } else {
        assert!(matches!(
            session.ability_budget(id, player_uid, None),
            Err(SessionError::EditorRequired)
        ));
        None
    };
    let ability_preview = ability.as_ref().map(|baseline| {
        let value = if baseline.source.ca == Some(199) {
            198
        } else {
            199
        };
        let preview = session
            .preview_draft(
                id,
                vec![managerhub_save_session::DraftInput {
                    kind: managerhub_save_session::DraftEntity::Player,
                    uid: player_uid,
                    field: "actualCa".into(),
                    value: managerhub_domain::drafts::DraftValue::Number(value),
                }],
            )
            .unwrap();
        let response = session
            .ability_budget(id, player_uid, Some(&preview.token))
            .unwrap();
        json!({"token": preview.token, "ca": value, "response": response})
    });
    let development_source = session.development_source(id, player_uid).unwrap();
    let scenario = json!({"target":{"roleId":"central-midfielder","position":"MC","duty":"support"},"benchmark":16,"locked":[],"overrides":{}});
    let request = json!({"scenario":scenario,"points":5});
    let pair = [scenario.clone(), scenario.clone()];
    let development = session
        .development(
            id,
            player_uid,
            serde_json::from_value(json!(pair)).unwrap(),
            Some(serde_json::from_value(request.clone()).unwrap()),
        )
        .unwrap();
    let plans = [
        json!({"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[]}),
        json!({"formation":"4-2-3-1","lockedSlots":{},"excludedPlayerIds":[]}),
    ];
    let squad = session
        .squad(id, serde_json::from_value(json!(plans)).unwrap())
        .unwrap();
    let candidates = session
        .squad_candidates(
            id,
            managerhub_save_session::Formation::FourThreeThree,
            Some("gk".to_owned()),
            String::new(),
        )
        .unwrap();
    let scenario = tactical_scenario();
    let lineup = tactical_lineup(&json!(squad)["solutions"][0]);
    let tactical = session
        .tactical(
            id,
            serde_json::from_value(scenario.clone()).unwrap(),
            lineup,
        )
        .unwrap();
    let set_piece = session
        .set_piece(
            id,
            managerhub_save_session::Formation::FourThreeThree,
            tactical_lineup(&json!(squad)["solutions"][0]),
            "corner-attack".to_owned(),
            Default::default(),
        )
        .unwrap();
    let wire_path = fixtures.directory.path().join("wire.json");
    fs::write(&wire_path, serde_json::to_vec(&json!({
        "selection": selection, "squad":squad, "squadPlans": {"A":plans[0],"B":plans[1]}, "squadCandidates":candidates, "tactical":tactical,"tacticalScenario":scenario,"setPiece":set_piece, "page": session.page(id, EntityKind::Player, 0, 3).unwrap(), "details": details,
        "roleFits": roles, "draftFields": draft_fields, "batchPreviews": batch_previews, "ability": ability, "abilityPreview": ability_preview, "developmentSource": development_source, "development": development, "developmentPair":pair, "developmentRequest":request,
        "people": [
            session.query_people(id, EntityKind::Player, Default::default(), 0, 3).unwrap(),
            session.query_people(id, EntityKind::Staff, Default::default(), 0, 3).unwrap()
        ]
    })).unwrap()).unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/validate-ipc.mjs")
            .arg(&wire_path)
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn all_baseline_afe_profiles_match_oracle_for_container_and_member_bytes() {
    let fixtures = fixtures();
    let records = fixtures.manifest["fixtures"].as_array().unwrap();
    assert_eq!(records.len(), 42);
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
                for kind in [EntityKind::Player, EntityKind::Staff] {
                    let key = serde_json::to_value(kind).unwrap();
                    let list = index
                        .query_people(kind, &Default::default(), 0, 100)
                        .unwrap();
                    assert_eq!(
                        serde_json::to_value(list.records).unwrap(),
                        expected["personLists"][key.as_str().unwrap()],
                        "{kind:?} roster, {}",
                        expected["file"]
                    );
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
                        "personTag",
                        "firstName",
                        "lastName",
                        "commonName",
                        "clubName",
                        "primaryNationName",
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
                    if !editor["contract"].is_null() {
                        assert_eq!(
                            editor["contract"]["clubUid"],
                            expected_detail["identity"]["clubUid"]
                        );
                        assert_eq!(editor["contract"]["clubName"], expected_detail["clubName"]);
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
        assert_eq!(value["managedHumans"], expected["managedHumans"]);
        assert_eq!(value["languageDb"], Value::Null);
        assert_eq!(value["memberCount"], members.len());
        assert_eq!(value["writeCapability"], false);
        let mut structural = expected["database"].clone();
        structural["checksumVerified"] = json!(false);
        assert_eq!(value["database"], structural);
        let mut session = SelectionSession::default();
        let active = session.select(opened).unwrap();
        let expected_club = expected["managedHumans"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|human| human["clubUid"].as_i64())
            .find(|uid| {
                expected["organizationDetails"]["club"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|club| {
                        club["identity"]["uid"].as_i64() == Some(*uid)
                            && club["playerCount"].as_u64().unwrap_or(0) > 0
                    })
            });
        assert_eq!(
            active
                .context
                .managed_club
                .as_ref()
                .map(|club| i64::from(club.uid)),
            expected_club
        );
        assert_eq!(active.context.mode, ReadMode::Realism);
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
    let _player = session
        .entity_detail(&first, EntityKind::Player, page.records[0].uid)
        .unwrap();
    let staff_uid = session
        .page(&first, EntityKind::Staff, 0, 1)
        .unwrap()
        .records[0]
        .uid;
    let _staff = session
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
    assert_wire_contract(&mut session, &fixtures);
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

#[test]
fn cache_rebuild_accepts_only_verified_original_and_preserves_current_on_failure() {
    let fixtures = fixtures();
    let path = fixtures.first();
    let original = fs::read(&path).unwrap();
    let expected = format!("{:x}", Sha256::digest(&original));
    let cancel = AtomicBool::new(false);
    let mut session = SelectionSession::default();
    let first = session
        .select(open_selected_path(&path, &cancel).unwrap())
        .unwrap()
        .id
        .clone();
    let renamed = path.with_file_name("same-bytes.fm");
    fs::write(&renamed, &original).unwrap();
    let invalid = path.with_file_name("wrong.fm");
    fs::write(&invalid, b"not even an AFE archive").unwrap();
    assert_eq!(
        open_selected_path_with_identity(&invalid, &cancel, Some(&expected)).unwrap_err(),
        SessionError::SourceMismatch
    );
    // A matching digest is necessary, not sufficient: exact bytes still have to decode.
    let invalid_digest = format!("{:x}", Sha256::digest(fs::read(&invalid).unwrap()));
    assert!(matches!(
        open_selected_path_with_identity(&invalid, &cancel, Some(&invalid_digest)),
        Err(SessionError::Decode(_))
    ));
    assert_eq!(
        open_selected_path_with_identity(&path, &cancel, Some("invalid")).unwrap_err(),
        SessionError::InvalidQuery
    );
    assert_eq!(
        open_selected_path_with_identity(&path, &AtomicBool::new(true), Some(&expected))
            .unwrap_err(),
        SessionError::Cancelled
    );
    assert_eq!(session.selected().unwrap().id, first);
    let selection = session
        .select(open_selected_path_with_identity(&renamed, &cancel, Some(&expected)).unwrap())
        .unwrap();
    assert_eq!(selection.source.sha256, expected);
    assert_eq!(selection.source.file_name, "same-bytes.fm");
    assert_ne!(selection.id, first);
    assert!(
        !serde_json::to_value(selection).unwrap()["source"]["writeCapability"]
            .as_bool()
            .unwrap()
    );
    assert_eq!(fs::read(path).unwrap(), original);
    assert_eq!(fs::read(renamed).unwrap(), original);
    assert_eq!(fs::read(invalid).unwrap(), b"not even an AFE archive");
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
        let people = session
            .query_people(&id, EntityKind::Player, Default::default(), offset, 50)
            .unwrap();
        assert_eq!(people.total, page.total);
        assert_eq!(
            people
                .records
                .iter()
                .map(|row| &row.identity)
                .collect::<Vec<_>>(),
            page.records.iter().collect::<Vec<_>>()
        );
        assert!(serde_json::to_vec(&people).unwrap().len() < 40 * 1024);

        let detail = session
            .entity_detail(&id, EntityKind::Player, page.records[0].uid)
            .unwrap();
        let detail = serde_json::to_value(detail).unwrap();
        assert!(detail["record"].get("private").is_none());
        assert!(serde_json::to_vec(&detail).unwrap().len() < 8 * 1024);
        assert_eq!(session.page(&id, EntityKind::Club, 0, 50).unwrap().total, 3);
    }
    let query = managerhub_fm_save::IdentityQuery {
        search: "PLAYER42".into(),
        club_uid: Some(1000),
        sort: managerhub_fm_save::IdentitySort::NameAsc,
    };
    let filtered = session
        .query(&id, EntityKind::Player, query, 0, 100)
        .unwrap();
    assert!(filtered.total > 0);
    assert!(filtered.records.iter().all(|row| {
        row.club_uid == Some(1000)
            && row
                .name
                .as_deref()
                .unwrap()
                .to_lowercase()
                .contains("player42")
    }));
    assert!(serde_json::to_vec(&filtered).unwrap().len() < 16 * 1024);
    let club = session
        .entity_detail(
            &id,
            EntityKind::Club,
            session.page(&id, EntityKind::Club, 0, 1).unwrap().records[0].uid,
        )
        .unwrap();
    assert!(serde_json::to_vec(&club).unwrap().len() < 8 * 1024);
    use managerhub_domain::drafts::DraftError;
    use managerhub_save_session::{BatchRequest, BatchScope, DraftEntity, MassField};
    let editor = session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let all = |value| BatchRequest::Mass {
        kind: DraftEntity::Player,
        scope: BatchScope {
            all: true,
            search: String::new(),
            club_uid: None,
            maximum_age: None,
        },
        fields: vec![MassField {
            field: "actualCa".into(),
            value,
        }],
    };
    let noop = session.preview_batch_draft(&editor, all(100)).unwrap();
    assert_eq!(noop.counts.unchanged, 10_000);
    assert!(noop.preview.is_none());
    assert!(matches!(
        session.preview_batch_draft(&editor, all(200)),
        Err(SessionError::Draft(DraftError::Limit))
    ));
    assert!(!session.has_pending_drafts());
    session.close(&editor).unwrap();
    assert!(matches!(
        session.entity_detail(&id, EntityKind::Player, 100_000),
        Err(SessionError::StaleSelection)
    ));
    assert!(matches!(
        session.page(&id, EntityKind::Player, 0, 50),
        Err(SessionError::StaleSelection)
    ));
}

#[test]
fn language_attachments_reconcile_without_reopening_and_invalidate_queries() {
    use managerhub_fm_save::{IdentityQuery, IdentitySort};
    use managerhub_save_session::open_language_path;

    let fixtures = fixtures();
    let path = fixtures.path("organization-boundaries.fm");
    let original = fs::read(&path).unwrap();
    let cancel = AtomicBool::new(false);
    let mut session = SelectionSession::default();
    let selected = session
        .select(open_selected_path(&path, &cancel).unwrap())
        .unwrap()
        .clone();
    let mut id = selected.id.clone();
    let sort = IdentityQuery {
        sort: IdentitySort::NameAsc,
        ..Default::default()
    };
    fs::rename(&path, fixtures.directory.path().join("detached.fm")).unwrap();

    for expected in fixtures.manifest["languageCases"].as_array().unwrap() {
        let _ = session
            .query(&id, EntityKind::Stadium, sort.clone(), 0, 100)
            .unwrap();
        let language = fixtures.path(expected["file"].as_str().unwrap());
        let bytes = fs::read(&language).unwrap();
        assert_eq!(
            open_language_path(&language, &AtomicBool::new(true)).unwrap_err(),
            SessionError::Cancelled
        );
        let opened = open_language_path(&language, &cancel).unwrap();
        let next = session.attach_language(&id, opened).unwrap().clone();
        assert_ne!(id, next.id);
        assert!(matches!(
            session.page(&id, EntityKind::Player, 0, 1),
            Err(SessionError::StaleSelection)
        ));
        assert_eq!(next.source.sha256, selected.source.sha256);
        assert_eq!(next.source.managed_humans, selected.source.managed_humans);
        let metadata = serde_json::to_value(&next.source.language_db).unwrap();
        assert_eq!(metadata["sha256"], expected["sha256"]);
        assert_eq!(metadata["size"], expected["size"]);
        assert_eq!(metadata["languageId"], 8);
        assert_eq!(fs::read(language).unwrap(), bytes);
        let stale = open_language_path(&fixtures.path(expected["file"].as_str().unwrap()), &cancel)
            .unwrap();
        assert!(matches!(
            session.attach_language(&id, stale),
            Err(SessionError::StaleSelection)
        ));
        id = next.id;
        for kind in [
            EntityKind::Player,
            EntityKind::Club,
            EntityKind::Stadium,
            EntityKind::Competition,
        ] {
            let kind_key = serde_json::to_value(kind).unwrap();
            for fields in expected["fields"][kind_key.as_str().unwrap()]
                .as_array()
                .unwrap()
            {
                let uid = fields["uid"].as_i64().unwrap() as i32;
                let actual =
                    serde_json::to_value(session.entity_detail(&id, kind, uid).unwrap()).unwrap();
                for (field, value) in fields.as_object().unwrap() {
                    let actual = match field.as_str() {
                        "uid" | "name" => &actual["record"]["identity"][field],
                        _ => &actual["record"][field],
                    };
                    assert_eq!(actual, value, "{kind:?} {uid}: {field}");
                }
            }
        }
        let page = session
            .query(&id, EntityKind::Stadium, sort.clone(), 0, 100)
            .unwrap();
        let mut expected_rows = page.records.clone();
        expected_rows
            .sort_by_key(|row| (row.name.as_deref().unwrap_or("").to_lowercase(), row.uid));
        assert_eq!(page.records, expected_rows);
        let unicode = managerhub_fm_save::IdentityQuery {
            search: "SÂN".into(),
            ..Default::default()
        };
        let filtered = session
            .query(&id, EntityKind::Stadium, unicode, 0, 100)
            .unwrap();
        assert_eq!(
            filtered.total,
            page.records
                .iter()
                .filter(|row| row
                    .name
                    .as_deref()
                    .is_some_and(|name| name.to_lowercase().contains("sân")))
                .count()
        );
        let bad = fixtures.directory.path().join("invalid.dat");
        fs::write(&bad, &bytes[..20]).unwrap();
        assert!(open_language_path(&bad.canonicalize().unwrap(), &cancel).is_err());
        assert_eq!(session.selected().unwrap().id, id);
        assert_wire_contract(&mut session, &fixtures);
    }
    assert_eq!(
        fs::read(fixtures.directory.path().join("detached.fm")).unwrap(),
        original
    );
}

#[test]
fn public_queries_are_bounded_filtered_and_deterministic() {
    use managerhub_fm_save::{IdentityQuery, IdentitySort};
    let fixtures = fixtures();
    let mut session = SelectionSession::default();
    let id = session
        .select(
            open_selected_path(
                &fixtures.path("organization-aggregation.fm"),
                &AtomicBool::new(false),
            )
            .unwrap(),
        )
        .unwrap()
        .id
        .clone();
    for kind in [
        EntityKind::Player,
        EntityKind::Staff,
        EntityKind::Club,
        EntityKind::Team,
        EntityKind::Stadium,
        EntityKind::Nation,
        EntityKind::Competition,
    ] {
        let rows = session.page(&id, kind, 0, 100).unwrap().records;
        for sort in [
            IdentitySort::UidDesc,
            IdentitySort::NameAsc,
            IdentitySort::NameDesc,
        ] {
            let mut expected = rows.clone();
            if matches!(sort, IdentitySort::NameAsc | IdentitySort::NameDesc) {
                expected
                    .sort_by_key(|row| (row.name.as_deref().unwrap_or("").to_lowercase(), row.uid));
            }
            if sort != IdentitySort::NameAsc {
                expected.reverse();
            }
            let query = IdentityQuery {
                sort,
                ..Default::default()
            };
            let page = session.query(&id, kind, query.clone(), 0, 100).unwrap();
            assert_eq!(page.records, expected);
            assert_eq!(page.query, query);
            let next = session.query(&id, kind, query, 1, 2).unwrap();
            assert_eq!(next.records, expected[1..expected.len().min(3)]);
        }
    }
    for kind in [EntityKind::Player, EntityKind::Staff, EntityKind::Team] {
        let rows = session.page(&id, kind, 0, 100).unwrap().records;
        let mut club_uids: Vec<i32> = rows.iter().filter_map(|row| row.club_uid).collect();
        club_uids.push(i32::MIN);
        club_uids.sort_unstable();
        club_uids.dedup();
        for club_uid in club_uids {
            for sort in [
                IdentitySort::UidAsc,
                IdentitySort::UidDesc,
                IdentitySort::NameAsc,
                IdentitySort::NameDesc,
            ] {
                let mut expected: Vec<_> = rows
                    .iter()
                    .filter(|row| row.club_uid == Some(club_uid))
                    .cloned()
                    .collect();
                if matches!(sort, IdentitySort::NameAsc | IdentitySort::NameDesc) {
                    expected.sort_by_key(|row| {
                        (row.name.as_deref().unwrap_or("").to_lowercase(), row.uid)
                    });
                }
                if matches!(sort, IdentitySort::UidDesc | IdentitySort::NameDesc) {
                    expected.reverse();
                }
                let query = IdentityQuery {
                    club_uid: Some(club_uid),
                    sort,
                    ..Default::default()
                };
                let result = session.query(&id, kind, query.clone(), 0, 2).unwrap();
                assert_eq!(result.total, expected.len());
                assert_eq!(result.records, expected[..expected.len().min(2)]);
                let end = session
                    .query(&id, kind, query.clone(), expected.len(), 2)
                    .unwrap();
                assert!(end.records.is_empty());
                assert!(matches!(
                    session.query(&id, kind, query, expected.len() + 1, 2),
                    Err(SessionError::InvalidQuery)
                ));
            }
        }
    }
    let rows = session
        .page(&id, EntityKind::Player, 0, 100)
        .unwrap()
        .records;
    let first = &rows[0];
    let query = IdentityQuery {
        search: first.uid.to_string(),
        club_uid: first.club_uid,
        sort: IdentitySort::NameDesc,
    };
    let page = session
        .query(&id, EntityKind::Player, query.clone(), 0, 1)
        .unwrap();
    assert_eq!(page.records, std::slice::from_ref(first));
    let query = IdentityQuery {
        search: first.name.as_ref().unwrap().to_uppercase(),
        ..Default::default()
    };
    assert!(
        session
            .query(&id, EntityKind::Player, query, 0, 100)
            .unwrap()
            .records
            .contains(first)
    );
    let missing = IdentityQuery {
        search: "no-such-name".into(),
        ..Default::default()
    };
    assert_eq!(
        session
            .query(&id, EntityKind::Player, missing.clone(), 0, 100)
            .unwrap()
            .total,
        0
    );
    assert!(matches!(
        session.query(&id, EntityKind::Player, missing, 1, 1),
        Err(SessionError::InvalidQuery)
    ));
    for query in [
        IdentityQuery {
            search: "x".repeat(513),
            ..Default::default()
        },
        IdentityQuery {
            club_uid: Some(9001),
            ..Default::default()
        },
    ] {
        assert!(matches!(
            session.query(&id, EntityKind::Nation, query, 0, 1),
            Err(SessionError::InvalidQuery)
        ));
    }
    assert!(
        serde_json::from_value::<IdentityQuery>(
            json!({"search":"","clubUid":null,"sort":"uid_asc","private":true})
        )
        .is_err()
    );
    assert!(
        serde_json::from_value::<IdentityQuery>(
            json!({"search":"","clubUid":null,"sort":"actual_ca"})
        )
        .is_err()
    );
}

#[test]
fn language_reader_checks_directory_compression_and_size_limits() {
    use managerhub_fm_save::{MAX_LANG_DB_BYTES, read_language_db};
    let fixtures = fixtures();
    let bytes = fs::read(fixtures.path("language.dat")).unwrap();
    let cancel = AtomicBool::new(false);
    let read =
        |bytes: &[u8]| read_language_db(&mut Cursor::new(bytes), bytes.len() as u64, &cancel);
    assert_eq!(read(&bytes).unwrap().language_id, 8);
    let mut fallback = bytes.clone();
    fallback[18..22].copy_from_slice(&9u32.to_le_bytes());
    assert_eq!(read(&fallback).unwrap().language_id, 7);

    let mut duplicate = bytes.clone();
    duplicate[18..22].copy_from_slice(&7u32.to_le_bytes());
    assert_eq!(read(&duplicate).unwrap_err(), DecodeError::CorruptDirectory);
    let mut overlapping = bytes.clone();
    overlapping[22..26].copy_from_slice(&17u32.to_le_bytes());
    assert_eq!(
        read(&overlapping).unwrap_err(),
        DecodeError::CorruptDirectory
    );
    let mut wrong_version = bytes.clone();
    wrong_version[6..8].copy_from_slice(&0x775u16.to_le_bytes());
    assert_eq!(
        read(&wrong_version).unwrap_err(),
        DecodeError::UnsupportedDbVersion
    );
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(read(&extra).is_err());
    assert!(read(&bytes[..bytes.len() - 1]).is_err());
    assert_eq!(
        read_language_db(&mut Cursor::new(&bytes), MAX_LANG_DB_BYTES + 1, &cancel).unwrap_err(),
        DecodeError::SizeLimitExceeded
    );
}

#[test]
fn native_context_owns_mode_club_and_revision_without_redecoding() {
    use managerhub_save_session::open_language_path;
    let fixtures = fixtures();
    let cancel = AtomicBool::new(false);
    let mut session = SelectionSession::default();
    let path = fixtures.first();
    let original = fs::read(&path).unwrap();
    let initial = session
        .select(open_selected_path(&path, &cancel).unwrap())
        .unwrap()
        .clone();
    assert_eq!(initial.id, initial.session_id);
    assert_eq!(initial.context.mode, ReadMode::Realism);
    let default_club = initial
        .context
        .managed_club
        .clone()
        .expect("default managed club");
    assert!(
        initial
            .source
            .managed_humans
            .iter()
            .any(|manager| manager.club_uid == Some(default_club.uid))
    );
    let initial_pages = session
        .page(&initial.id, EntityKind::Player, 0, 100)
        .unwrap();
    assert_eq!(
        initial_pages
            .records
            .iter()
            .filter(|row| row.club_uid == Some(default_club.uid))
            .count(),
        default_club.player_count
    );
    let player_uid = initial_pages.records[0].uid;
    let realism = serde_json::to_value(
        session
            .entity_detail(&initial.id, EntityKind::Player, player_uid)
            .unwrap(),
    )
    .unwrap();
    assert_eq!(realism["mode"], "realism");
    assert!(realism["record"].get("private").is_none());

    fs::rename(&path, fixtures.directory.path().join("detached-context.fm")).unwrap();
    let editor = session
        .set_context(&initial.id, ReadMode::Editor, Some(default_club.uid))
        .unwrap()
        .clone();
    assert_ne!(initial.id, editor.id);
    assert_eq!(initial.session_id, editor.session_id);
    assert_eq!(editor.source.sha256, initial.source.sha256);
    assert_eq!(editor.context.mode, ReadMode::Editor);
    assert_eq!(editor.context.managed_club, Some(default_club.clone()));
    let detail = serde_json::to_value(
        session
            .entity_detail(&editor.id, EntityKind::Player, player_uid)
            .unwrap(),
    )
    .unwrap();
    let oracle = fixtures.manifest["fixtures"][0]["personDetails"]["player"]
        .as_array()
        .unwrap()
        .iter()
        .find(|value| value["identity"]["uid"] == player_uid)
        .unwrap();
    assert_eq!(detail["record"]["private"], oracle["private"]);
    assert_eq!(detail["mode"], "editor");
    assert_wire_contract(&mut session, &fixtures);
    assert!(matches!(
        session.entity_detail(&initial.id, EntityKind::Player, player_uid),
        Err(SessionError::StaleSelection)
    ));
    assert!(matches!(
        session.set_context(&initial.id, ReadMode::Realism, None),
        Err(SessionError::StaleSelection)
    ));
    assert!(matches!(
        session.set_context(&editor.id, ReadMode::Realism, Some(i32::MIN)),
        Err(SessionError::InvalidQuery)
    ));
    assert_eq!(session.selected().unwrap().context, editor.context);
    assert_eq!(
        session
            .set_context(&editor.id, ReadMode::Editor, Some(default_club.uid))
            .unwrap()
            .id,
        editor.id
    );

    // The managed-club selection does not silently narrow an independent Explorer query.
    let another = initial_pages
        .records
        .iter()
        .filter_map(|row| row.club_uid)
        .find(|&uid| uid != default_club.uid)
        .unwrap();
    let changed = session
        .set_context(&editor.id, ReadMode::Editor, Some(another))
        .unwrap()
        .clone();
    assert_ne!(changed.id, editor.id);
    assert_eq!(
        session
            .page(&changed.id, EntityKind::Player, 0, 100)
            .unwrap()
            .records,
        initial_pages.records
    );
    let language = open_language_path(&fixtures.path("language.dat"), &cancel).unwrap();
    let enriched = session
        .attach_language(&changed.id, language)
        .unwrap()
        .clone();
    assert_eq!(enriched.session_id, changed.session_id);
    assert_eq!(enriched.context, changed.context);

    let public = session
        .set_context(&enriched.id, ReadMode::Realism, None)
        .unwrap()
        .clone();
    assert_eq!(public.session_id, initial.session_id);
    assert!(public.context.managed_club.is_none());
    assert_eq!(public.context.mode, ReadMode::Realism);
    assert!(matches!(
        session.entity_detail(&enriched.id, EntityKind::Player, player_uid),
        Err(SessionError::StaleSelection)
    ));
    let current = serde_json::to_value(
        session
            .entity_detail(&public.id, EntityKind::Player, player_uid)
            .unwrap(),
    )
    .unwrap();
    assert!(current["record"].get("private").is_none());
    assert_wire_contract(&mut session, &fixtures);
    let next = session
        .select(open_selected_path(&fixtures.path("unresolved-humans.fm"), &cancel).unwrap())
        .unwrap()
        .clone();
    assert_ne!(next.session_id, public.session_id);
    assert_eq!(next.context.mode, ReadMode::Realism);
    assert!(next.context.managed_club.is_none());
    assert_eq!(
        fs::read(fixtures.directory.path().join("detached-context.fm")).unwrap(),
        original
    );
}

#[test]
fn native_person_pages_are_public_mode_invariant_and_bounded() {
    use managerhub_fm_save::{IdentityQuery, IdentitySort};
    let fixtures = fixtures();
    let mut session = SelectionSession::default();
    let cancel = AtomicBool::new(false);
    let id = session
        .select(open_selected_path(&fixtures.first(), &cancel).unwrap())
        .unwrap()
        .id
        .clone();
    let query = IdentityQuery {
        club_uid: session
            .selected()
            .unwrap()
            .context
            .managed_club
            .as_ref()
            .map(|club| club.uid),
        sort: IdentitySort::NameDesc,
        ..Default::default()
    };
    let realism = session
        .query_people(&id, EntityKind::Player, query.clone(), 0, 3)
        .unwrap();
    let identities = session
        .query(&id, EntityKind::Player, query.clone(), 0, 3)
        .unwrap();
    assert_eq!(
        realism
            .records
            .iter()
            .map(|row| &row.identity)
            .collect::<Vec<_>>(),
        identities.records.iter().collect::<Vec<_>>()
    );
    let editor_id = session
        .set_context(&id, ReadMode::Editor, query.club_uid)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.query_people(&id, EntityKind::Player, query.clone(), 0, 3),
        Err(SessionError::StaleSelection)
    ));
    let editor = session
        .query_people(&editor_id, EntityKind::Player, query.clone(), 0, 3)
        .unwrap();
    assert_eq!(
        serde_json::to_value(realism.records).unwrap(),
        serde_json::to_value(editor.records).unwrap()
    );
    for (kind, offset, limit) in [
        (EntityKind::Club, 0, 3),
        (EntityKind::Player, usize::MAX, 3),
        (EntityKind::Staff, 0, 101),
        (EntityKind::Player, 0, 0),
    ] {
        assert!(matches!(
            session.query_people(&editor_id, kind, Default::default(), offset, limit),
            Err(SessionError::InvalidQuery)
        ));
    }
}

#[test]
fn role_fits_are_public_revision_bound_and_reject_invalid_targets() {
    let fixtures = fixtures();
    let mut session = SelectionSession::default();
    let id = session
        .select(open_selected_path(&fixtures.first(), &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let uid = session.page(&id, EntityKind::Player, 0, 1).unwrap().records[0].uid;
    let realism = json!(session.role_fits(&id, uid, None).unwrap());
    assert_eq!(realism["roles"].as_array().unwrap().len(), 10);
    assert!(matches!(
        session.role_fits(&id, i32::MIN, None),
        Err(SessionError::InvalidQuery)
    ));
    let invalid =
        serde_json::from_value(json!({"roleId":"goalkeeper","position":"MC","duty":"support"}))
            .unwrap();
    assert!(matches!(
        session.role_fits(&id, uid, Some(invalid)),
        Err(SessionError::InvalidQuery)
    ));
    let next = session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.role_fits(&id, uid, None),
        Err(SessionError::StaleSelection)
    ));
    assert_eq!(
        json!(session.role_fits(&next, uid, None).unwrap())["roles"],
        realism["roles"]
    );
}

#[test]
fn native_drafts_are_preview_bound_reversible_and_isolated_from_source_and_realism() {
    use managerhub_domain::drafts::{DraftEntity, DraftError, DraftInput, DraftValue};
    use managerhub_save_session::DraftAction;
    let fixtures = fixtures();
    let path = fixtures.first();
    let before = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let id = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let uid = session.page(&id, EntityKind::Player, 0, 1).unwrap().records[0].uid;
    let baseline = json!(session.role_fits(&id, uid, None).unwrap())["roles"].clone();
    assert!(matches!(
        session.draft_fields(&id, DraftEntity::Player, uid),
        Err(SessionError::EditorRequired)
    ));
    let editor = session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let fields = session
        .draft_fields(&editor, DraftEntity::Player, uid)
        .unwrap();
    let ca = fields
        .fields
        .iter()
        .find(|field| field.key.field == "actualCa")
        .unwrap();
    let original = ca.value.clone();
    let proposed = if original == DraftValue::Number(150) {
        149
    } else {
        150
    };
    let attribute = fields
        .fields
        .iter()
        .find(|field| field.key.field == "attributes.finishing")
        .unwrap();
    let finishing = if attribute.value == DraftValue::Number(20) {
        1
    } else {
        20
    };
    let input = |field: &str, value| DraftInput {
        kind: DraftEntity::Player,
        uid,
        field: field.into(),
        value: DraftValue::Number(value),
    };
    let inputs = vec![
        input("actualCa", proposed),
        input("attributes.finishing", finishing),
    ];
    let first = session.preview_draft(&editor, inputs.clone()).unwrap();
    assert_eq!(first.changes.len(), 2);
    assert!(!session.has_pending_drafts());
    assert!(matches!(
        session.preview_draft(&editor, vec![input("actualCa", 201)]),
        Err(SessionError::Draft(DraftError::InvalidValue))
    ));
    assert!(matches!(
        session.apply_draft(&editor, &first.token),
        Err(SessionError::StalePreview)
    ));
    let preview = session.preview_draft(&editor, inputs.clone()).unwrap();
    let second = session.preview_draft(&editor, inputs.clone()).unwrap();
    assert!(matches!(
        session.apply_draft(&editor, &preview.token),
        Err(SessionError::StalePreview)
    ));
    let applied = session.apply_draft(&editor, &second.token).unwrap().clone();
    assert_eq!(applied.draft.unwrap().changed_fields, 2);
    assert!(applied.draft_pending);
    assert!(matches!(
        session.apply_draft(&editor, &second.token),
        Err(SessionError::StaleSelection)
    ));
    assert_ne!(
        json!(session.role_fits(&applied.id, uid, None).unwrap())["roles"],
        baseline
    );
    let page = session.draft_changes(&applied.id, 0, 100).unwrap();
    assert_eq!(page.total, 2);
    assert!(matches!(
        session.close(&applied.id),
        Err(SessionError::PendingDrafts)
    ));
    assert!(matches!(
        session.select(open_selected_path(&path, &AtomicBool::new(false)).unwrap()),
        Err(SessionError::PendingDrafts)
    ));
    let realism = session
        .set_context(&applied.id, ReadMode::Realism, None)
        .unwrap()
        .clone();
    assert!(realism.draft_pending && realism.draft.is_none());
    assert!(matches!(
        session.draft_changes(&realism.id, 0, 100),
        Err(SessionError::EditorRequired)
    ));
    assert!(matches!(
        session.draft_action(&realism.id, DraftAction::Discard),
        Err(SessionError::EditorRequired)
    ));
    assert!(matches!(
        session.preview_draft(&realism.id, inputs.clone()),
        Err(SessionError::EditorRequired)
    ));
    assert_eq!(
        json!(session.role_fits(&realism.id, uid, None).unwrap())["roles"],
        baseline
    );
    let detail = json!(
        session
            .entity_detail(&realism.id, EntityKind::Player, uid)
            .unwrap()
    );
    assert!(detail["record"].get("private").is_none());
    assert_eq!(
        detail["record"]["attributes"]["finishing"],
        json!(attribute.original)
    );
    let e = session
        .set_context(&realism.id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let undone = session.draft_action(&e, DraftAction::Undo).unwrap().clone();
    assert_eq!(undone.draft.unwrap().changed_fields, 0);
    assert_eq!(
        json!(session.role_fits(&undone.id, uid, None).unwrap())["roles"],
        baseline
    );
    let redone = session
        .draft_action(&undone.id, DraftAction::Redo)
        .unwrap()
        .id
        .clone();
    assert_eq!(session.draft_changes(&redone, 0, 100).unwrap().total, 2);
    let noop = session.preview_draft(&redone, inputs).unwrap();
    assert!(noop.changes.is_empty());
    assert_eq!(
        session.apply_draft(&redone, &noop.token).unwrap().id,
        redone
    );
    let discarded = session
        .draft_action(&redone, DraftAction::Discard)
        .unwrap()
        .clone();
    assert!(!discarded.draft_pending);
    assert_eq!(hash(&fs::read(&path).unwrap()), before);
    assert_eq!(json!(discarded)["source"]["writeCapability"], false);
    session.close(&discarded.id).unwrap();
}

#[test]
fn native_cross_entity_transactions_preserve_missing_fields_and_capacity_invariants() {
    use managerhub_domain::drafts::{DraftEntity, DraftError, DraftInput, DraftValue};
    use managerhub_save_session::DraftAction;
    let fixtures = fixtures();
    let path = fixtures.first();
    let mut session = SelectionSession::default();
    let initial = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let id = session
        .set_context(&initial, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let uid = |kind| session.page(&id, kind, 0, 1).unwrap().records[0].uid;
    let player = uid(EntityKind::Player);
    let staff = uid(EntityKind::Staff);
    let club = uid(EntityKind::Club);
    let stadium = uid(EntityKind::Stadium);
    let number = |kind, uid, field: &str, value| DraftInput {
        kind,
        uid,
        field: field.into(),
        value: DraftValue::Number(value),
    };
    let inputs = vec![
        number(DraftEntity::Player, player, "potentialAbility", 190),
        DraftInput {
            kind: DraftEntity::Player,
            uid: player,
            field: "contractExpiresAt".into(),
            value: DraftValue::Date("2020-06-30".into()),
        },
        number(DraftEntity::Staff, staff, "staffCa", 170),
        number(DraftEntity::Club, club, "trainingFacilities", 20),
        number(DraftEntity::Stadium, stadium, "capacity", 45_000),
        number(DraftEntity::Stadium, stadium, "seatingCapacity", 40_000),
    ];
    let mut rejected = inputs.clone();
    rejected.push(number(
        DraftEntity::Staff,
        i32::MIN,
        "weeklyWageGbp",
        10_000,
    ));
    assert!(matches!(
        session.preview_draft(&id, rejected),
        Err(SessionError::Draft(DraftError::Unavailable))
    ));
    assert!(!session.has_pending_drafts());
    assert!(matches!(
        session.preview_draft(
            &id,
            vec![number(DraftEntity::Stadium, stadium, "capacity", 45_000)]
        ),
        Err(SessionError::Draft(DraftError::InvalidCapacity))
    ));
    let preview = session.preview_draft(&id, inputs.clone()).unwrap();
    assert_eq!(preview.changes.len(), inputs.len());
    let applied = session.apply_draft(&id, &preview.token).unwrap().id.clone();
    let page = session.draft_changes(&applied, 0, 100).unwrap();
    assert_eq!(page.total, inputs.len());
    for input in &inputs {
        let fields = session
            .draft_fields(&applied, input.kind, input.uid)
            .unwrap();
        let field = fields
            .fields
            .iter()
            .find(|field| field.key.field == input.field)
            .unwrap();
        assert_eq!(field.value, input.value);
        assert_ne!(field.original, input.value);
    }
    let undone = session
        .draft_action(&applied, DraftAction::Undo)
        .unwrap()
        .id
        .clone();
    assert_eq!(session.draft_changes(&undone, 0, 100).unwrap().total, 0);
    let redone = session
        .draft_action(&undone, DraftAction::Redo)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        session.draft_changes(&redone, 0, 100).unwrap().changes,
        page.changes
    );
    session.draft_action(&redone, DraftAction::Discard).unwrap();
    let boundary = session
        .select(
            open_selected_path(
                &fixtures.path("person-boundaries.fm"),
                &AtomicBool::new(false),
            )
            .unwrap(),
        )
        .unwrap()
        .id
        .clone();
    let boundary = session
        .set_context(&boundary, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let unknown = session
        .draft_fields(&boundary, DraftEntity::Player, 321001)
        .unwrap();
    assert!(
        !unknown
            .fields
            .iter()
            .any(|field| field.key.field == "potentialAbility"
                || field.key.field.starts_with("personality."))
    );
    for field in ["potentialAbility", "personality.professionalism"] {
        assert!(matches!(
            session.preview_draft(
                &boundary,
                vec![number(DraftEntity::Player, 321001, field, 20)]
            ),
            Err(SessionError::Draft(DraftError::Unavailable))
        ));
    }
}

#[test]
fn native_presets_match_browser_oracle_and_preserve_source() {
    use managerhub_save_session::{BatchRequest, DraftAction};
    let fixtures = fixtures();
    let mut cases = 0;
    for fixture in fixtures.manifest["fixtures"].as_array().unwrap() {
        let path = fixtures.path(fixture["file"].as_str().unwrap());
        let mut session = SelectionSession::default();
        let initial = session
            .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
            .unwrap()
            .id
            .clone();
        let mut id = session
            .set_context(&initial, ReadMode::Editor, None)
            .unwrap()
            .id
            .clone();
        for expected in fixture["batchPresets"].as_array().unwrap() {
            let request: BatchRequest = serde_json::from_value(json!({
                "type": "preset", "kind": expected["kind"], "uid": expected["uid"], "preset": expected["preset"]
            })).unwrap();
            let batch = session.preview_batch_draft(&id, request).unwrap();
            assert_eq!(
                batch.counts.matched,
                batch.counts.changed + batch.counts.unavailable + batch.counts.unchanged
            );
            let mut actual: Vec<Value> = batch
                .preview
                .as_ref()
                .map(|preview| {
                    preview.changes.iter().map(|change| json!({
                    "kind":change.key.kind,"uid":change.key.uid,"field":change.key.field,
                    "before":change.before,"after":change.after
                })).collect()
                })
                .unwrap_or_default();
            let mut wanted = expected["changes"].as_array().unwrap().clone();
            let sort = |values: &mut Vec<Value>| {
                values.sort_by_cached_key(|value| {
                    (
                        value["kind"].as_str().unwrap().to_owned(),
                        value["uid"].as_i64().unwrap(),
                        value["field"].as_str().unwrap().to_owned(),
                    )
                })
            };
            sort(&mut actual);
            sort(&mut wanted);
            assert_eq!(actual, wanted, "{}: {}", fixture["file"], expected);
            assert!(!session.has_pending_drafts());
            if let Some(preview) = batch.preview {
                id = session.apply_draft(&id, &preview.token).unwrap().id.clone();
                assert_eq!(
                    session.draft_changes(&id, 0, 100).unwrap().total,
                    actual.len()
                );
                id = session
                    .draft_action(&id, DraftAction::Undo)
                    .unwrap()
                    .id
                    .clone();
                assert_eq!(session.draft_changes(&id, 0, 100).unwrap().total, 0);
                id = session
                    .draft_action(&id, DraftAction::Redo)
                    .unwrap()
                    .id
                    .clone();
                assert_eq!(
                    session.draft_changes(&id, 0, 100).unwrap().total,
                    actual.len()
                );
                id = session
                    .draft_action(&id, DraftAction::Discard)
                    .unwrap()
                    .id
                    .clone();
            }
            cases += 1;
        }
        assert_eq!(
            hash(&fs::read(&path).unwrap()),
            fixture["sha256"].as_str().unwrap()
        );
    }
    assert!(cases > 100);
    eprintln!("Native preset parity cases: {cases}");
}

#[test]
fn native_mass_edit_is_scoped_atomic_and_bounded() {
    use managerhub_domain::drafts::{DraftEntity, DraftError};
    use managerhub_save_session::{BatchRequest, BatchScope, DraftAction, MassField};
    let fixtures = fixtures();
    let path = fixtures.first();
    let source_hash = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let initial = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let uid = session
        .page(&initial, EntityKind::Player, 0, 1)
        .unwrap()
        .records[0]
        .uid;
    assert!(matches!(
        session.preview_batch_draft(
            &initial,
            BatchRequest::Preset {
                kind: DraftEntity::Player,
                uid,
                preset: "match_ca_to_pa".into()
            }
        ),
        Err(SessionError::EditorRequired)
    ));
    let id = session
        .set_context(&initial, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let scope = BatchScope {
        all: false,
        search: uid.to_string(),
        club_uid: None,
        maximum_age: None,
    };
    let mass = |scope: BatchScope, field: &str, value| BatchRequest::Mass {
        kind: DraftEntity::Player,
        scope,
        fields: vec![MassField {
            field: field.into(),
            value,
        }],
    };
    assert!(matches!(
        session.preview_batch_draft(&initial, mass(scope.clone(), "actualCa", 199)),
        Err(SessionError::StaleSelection)
    ));
    let preview = session
        .preview_batch_draft(&id, mass(scope.clone(), "actualCa", 199))
        .unwrap();
    assert_eq!(preview.counts.matched, 1);
    assert_eq!(preview.counts.changed, 1);
    let token = preview.preview.unwrap().token;
    assert!(!session.has_pending_drafts());
    assert!(matches!(
        session.preview_batch_draft(&id, mass(scope.clone(), "squadNumber", 15)),
        Err(SessionError::Draft(DraftError::InvalidField))
    ));
    assert!(matches!(
        session.apply_draft(&id, &token),
        Err(SessionError::StalePreview)
    ));
    assert!(matches!(
        session.preview_batch_draft(&id, mass(scope.clone(), "actualCa", 201)),
        Err(SessionError::Draft(DraftError::InvalidValue))
    ));
    let empty = BatchScope {
        all: false,
        search: String::new(),
        club_uid: None,
        maximum_age: None,
    };
    assert!(matches!(
        session.preview_batch_draft(&id, mass(empty, "actualCa", 190)),
        Err(SessionError::InvalidQuery)
    ));
    let batch = session
        .preview_batch_draft(&id, mass(scope.clone(), "actualCa", 199))
        .unwrap();
    let applied = session
        .apply_draft(&id, &batch.preview.unwrap().token)
        .unwrap()
        .id
        .clone();
    let noop = session
        .preview_batch_draft(&applied, mass(scope, "actualCa", 199))
        .unwrap();
    assert_eq!(noop.counts.unchanged, 1);
    assert!(noop.preview.is_none());
    let undone = session
        .draft_action(&applied, DraftAction::Undo)
        .unwrap()
        .id
        .clone();
    assert_eq!(session.draft_changes(&undone, 0, 100).unwrap().total, 0);
    let club_uid = session
        .page(&undone, EntityKind::Club, 0, 1)
        .unwrap()
        .records[0]
        .uid;
    let club_scope = BatchScope {
        all: false,
        search: String::new(),
        club_uid: Some(club_uid),
        maximum_age: None,
    };
    let batch = session
        .preview_batch_draft(&undone, mass(club_scope.clone(), "actualCa", 199))
        .unwrap();
    let expected = fixtures.manifest["fixtures"][0]["identities"]["player"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["clubUid"] == club_uid)
        .count();
    assert_eq!(batch.counts.matched, expected);
    let age_scope = BatchScope {
        maximum_age: Some(21),
        ..club_scope.clone()
    };
    let expected = session
        .query_people(
            &undone,
            EntityKind::Player,
            managerhub_fm_save::IdentityQuery {
                club_uid: Some(club_uid),
                ..Default::default()
            },
            0,
            100,
        )
        .unwrap();
    let expected = serde_json::to_value(expected.records).unwrap();
    let young = expected
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["calendarAge"].as_u64().is_some_and(|age| age <= 21))
        .count();
    let quick = session
        .preview_batch_draft(
            &undone,
            BatchRequest::Mass {
                kind: DraftEntity::Player,
                scope: age_scope,
                fields: vec![
                    MassField {
                        field: "actualCa".into(),
                        value: 199,
                    },
                    MassField {
                        field: "morale".into(),
                        value: 20,
                    },
                ],
            },
        )
        .unwrap();
    assert_eq!(quick.counts.matched, young);
    if let Some(preview) = quick.preview {
        assert!(
            preview
                .changes
                .iter()
                .all(|change| matches!(change.key.field, "actualCa" | "morale"))
        );
        assert!(preview.changes.iter().all(|change| {
            session
                .draft_fields(&undone, DraftEntity::Player, change.key.uid)
                .unwrap()
                .fields
                .iter()
                .any(|field| field.key == change.key && field.value == change.before)
        }));
    }
    for (kind, entity, field, value) in [
        (DraftEntity::Staff, EntityKind::Staff, "staffCa", 199),
        (
            DraftEntity::Club,
            EntityKind::Club,
            "balanceGbp",
            250_000_000,
        ),
    ] {
        let target = session.page(&undone, entity, 0, 1).unwrap().records[0].uid;
        let response = session
            .preview_batch_draft(
                &undone,
                BatchRequest::Mass {
                    kind,
                    scope: BatchScope {
                        all: false,
                        search: target.to_string(),
                        club_uid: None,
                        maximum_age: None,
                    },
                    fields: vec![MassField {
                        field: field.into(),
                        value,
                    }],
                },
            )
            .unwrap();
        assert_eq!(response.counts.matched, 1);
        assert_eq!(response.counts.changed, 1);
        let changes = response.preview.unwrap().changes;
        assert_eq!(changes.len(), 1);
        assert_eq!(changes[0].key.uid, target);
        assert_eq!(changes[0].key.field, field);
    }
    let conflicting = BatchScope {
        all: true,
        ..club_scope
    };
    assert!(matches!(
        session.preview_batch_draft(&undone, mass(conflicting, "actualCa", 199)),
        Err(SessionError::InvalidQuery)
    ));
    assert_eq!(hash(&fs::read(path).unwrap()), source_hash);
    let boundary = fixtures.path("person-boundaries.fm");
    let boundary_hash = hash(&fs::read(&boundary).unwrap());
    session.draft_action(&undone, DraftAction::Discard).unwrap();
    let id = session
        .select(open_selected_path(&boundary, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let id = session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let unknown = session
        .preview_batch_draft(
            &id,
            mass(
                BatchScope {
                    all: false,
                    search: "321001".into(),
                    club_uid: None,
                    maximum_age: None,
                },
                "potentialAbility",
                200,
            ),
        )
        .unwrap();
    assert_eq!(unknown.counts.matched, 1);
    assert_eq!(unknown.counts.unavailable, 1);
    assert!(unknown.preview.is_none());
    assert_eq!(hash(&fs::read(boundary).unwrap()), boundary_hash);
}

#[test]
fn native_ability_budget_uses_authoritative_drafts_and_exact_preview() {
    use managerhub_domain::drafts::{DraftEntity, DraftInput, DraftValue};
    use managerhub_save_session::DraftAction;
    let fixtures = fixtures();
    let mut comparisons = 0;
    for fixture in fixtures.manifest["fixtures"].as_array().unwrap() {
        let path = fixtures.path(fixture["file"].as_str().unwrap());
        let mut session = SelectionSession::default();
        let initial = session
            .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
            .unwrap()
            .id
            .clone();
        let id = session
            .set_context(&initial, ReadMode::Editor, None)
            .unwrap()
            .id
            .clone();
        for expected in fixture["abilityBudgets"].as_array().unwrap() {
            let uid = expected["uid"].as_i64().unwrap() as i32;
            let actual = session.ability_budget(&id, uid, None).unwrap();
            // JSON integer and float representations are semantically equal in the wire contract.
            let mut value = json!(actual.source);
            let expected = &expected["expected"];
            fn canonical_numbers(value: &mut Value) {
                match value {
                    Value::Number(number) => {
                        if number.is_f64() {
                            let number = number.as_f64().unwrap();
                            if number.fract() == 0.0 {
                                *value = json!(number as i64);
                            }
                        }
                    }
                    Value::Array(items) => items.iter_mut().for_each(canonical_numbers),
                    Value::Object(items) => items.values_mut().for_each(canonical_numbers),
                    _ => {}
                }
            }
            canonical_numbers(&mut value);
            assert_eq!(&value, expected, "{} player {uid}", fixture["file"]);
            assert!(actual.draft.is_none() && actual.proposed.is_none());
            comparisons += 1;
        }
        assert_eq!(
            hash(&fs::read(path).unwrap()),
            fixture["sha256"].as_str().unwrap()
        );
    }
    eprintln!("Native source ability budget comparisons: {comparisons}");

    let path = fixtures.path("13.3.3f359652-plain.fm");
    let original_hash = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let realism = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let uid = session
        .page(&realism, EntityKind::Player, 0, 1)
        .unwrap()
        .records[0]
        .uid;
    assert!(matches!(
        session.ability_budget(&realism, uid, None),
        Err(SessionError::EditorRequired)
    ));
    let id = session
        .set_context(&realism, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let before = session.ability_budget(&id, uid, None).unwrap();
    assert_eq!(before.source.rca_diagnostics.status, "evaluated");
    assert!(!before.source.auto_match_available);
    let ca = if before.source.ca == Some(199) {
        198
    } else {
        199
    };
    let inputs = [
        ("actualCa", ca),
        ("attributes.finishing", 20),
        ("positions.ST", 20),
        ("leftFoot", 20),
        ("rightFoot", 20),
    ]
    .into_iter()
    .map(|(field, value)| DraftInput {
        kind: DraftEntity::Player,
        uid,
        field: field.into(),
        value: DraftValue::Number(value),
    })
    .collect();
    let preview = session.preview_draft(&id, inputs).unwrap();
    let proposal = session
        .ability_budget(&id, uid, Some(&preview.token))
        .unwrap();
    assert_eq!(json!(proposal.source), json!(before.source));
    assert!(proposal.draft.is_none());
    let proposed = proposal.proposed.unwrap();
    assert_eq!(proposed.ca, Some(ca as u16));
    assert_eq!(proposed.pa, before.source.pa);
    assert_eq!(
        proposed
            .rca_diagnostics
            .foot
            .as_ref()
            .unwrap()
            .weaker_foot_rating,
        Some(20)
    );
    assert!(!proposed.auto_match_available);
    assert!(proposed.recommended_ca.is_none() && proposed.remaining_rca_budget.is_none());
    assert!(!session.has_pending_drafts());
    assert!(matches!(
        session.ability_budget(&id, uid, Some("99999")),
        Err(SessionError::StalePreview)
    ));
    let applied = session.apply_draft(&id, &preview.token).unwrap().id.clone();
    assert!(matches!(
        session.ability_budget(&id, uid, None),
        Err(SessionError::StaleSelection)
    ));
    assert!(matches!(
        session.ability_budget(&applied, uid, Some(&preview.token)),
        Err(SessionError::StalePreview)
    ));
    let draft = session.ability_budget(&applied, uid, None).unwrap();
    assert_eq!(json!(draft.draft.unwrap()), json!(proposed));
    assert_eq!(json!(draft.source), json!(before.source));
    let undone = session
        .draft_action(&applied, DraftAction::Undo)
        .unwrap()
        .id
        .clone();
    assert!(
        session
            .ability_budget(&undone, uid, None)
            .unwrap()
            .draft
            .is_none()
    );
    let redone = session
        .draft_action(&undone, DraftAction::Redo)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(
            session
                .ability_budget(&redone, uid, None)
                .unwrap()
                .draft
                .unwrap()
        ),
        json!(proposed)
    );
    let realism = session
        .set_context(&redone, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.ability_budget(&realism, uid, None),
        Err(SessionError::EditorRequired)
    ));
    assert_eq!(hash(&fs::read(path).unwrap()), original_hash);
}

#[test]
fn native_development_uses_staged_public_inputs_and_never_creates_transactions() {
    use managerhub_domain::drafts::DraftValue;
    use managerhub_save_session::{
        AllocationRequest, DevelopmentScenario, DraftAction, DraftEntity, DraftInput,
    };
    let fixtures = fixtures();
    let path = fixtures.path("13.3.3f359652-plain.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let id = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let uid = session.page(&id, EntityKind::Player, 0, 1).unwrap().records[0].uid;
    let scenario:DevelopmentScenario=serde_json::from_value(json!({"target":{"roleId":"central-midfielder","position":"MC","duty":"support"},"benchmark":16,"overrides":{},"locked":[]})).unwrap();
    let realism = session.development_source(&id, uid).unwrap();
    assert!(realism.ability.is_none());
    let payload = session
        .development(
            &id,
            uid,
            [scenario.clone(), scenario.clone()],
            Some(AllocationRequest {
                scenario: scenario.clone(),
                points: 5,
            }),
        )
        .unwrap();
    assert!(payload.allocation.is_some());
    assert!(payload.results.iter().all(|result| result.editor.is_none()));
    assert!(!session.has_pending_drafts());
    let editor = session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let source = session.development_source(&editor, uid).unwrap();
    assert_eq!(source.attributes, realism.attributes);
    assert_eq!(source.positions, realism.positions);
    let next = if source.attributes["passing"] == 20.0 {
        19
    } else {
        20
    };
    let preview = session
        .preview_draft(
            &editor,
            vec![DraftInput {
                kind: DraftEntity::Player,
                uid,
                field: "attributes.passing".into(),
                value: DraftValue::Number(next),
            }],
        )
        .unwrap();
    // A pending editor preview is not an applied draft.
    assert_eq!(
        session.development_source(&editor, uid).unwrap().attributes,
        source.attributes
    );
    let applied = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.development_source(&editor, uid),
        Err(SessionError::StaleSelection)
    ));
    let working = session.development_source(&applied, uid).unwrap();
    assert_eq!(working.attributes["passing"], f64::from(next));
    let result = session
        .development(
            &applied,
            uid,
            [scenario.clone(), scenario.clone()],
            Some(AllocationRequest {
                scenario: scenario.clone(),
                points: 40,
            }),
        )
        .unwrap();
    assert!(result.results[0].editor.is_some());
    assert_eq!(
        result.results[0]
            .rows
            .iter()
            .find(|row| row.key == "passing")
            .unwrap()
            .current,
        Some(next as u8)
    );
    assert_eq!(
        session
            .selected()
            .unwrap()
            .draft
            .as_ref()
            .unwrap()
            .changed_fields,
        1
    );
    let undone = session
        .draft_action(&applied, DraftAction::Undo)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        session.development_source(&undone, uid).unwrap().attributes,
        source.attributes
    );
    let realism = session
        .set_context(&undone, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    assert!(
        session
            .development_source(&realism, uid)
            .unwrap()
            .ability
            .is_none()
    );
    assert_eq!(hash(&fs::read(&path).unwrap()), original);
}

fn default_squad_plans() -> [managerhub_save_session::SquadPlan; 2] {
    serde_json::from_value(json!([
        {"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[]},
        {"formation":"4-2-3-1","lockedSlots":{},"excludedPlayerIds":[]}
    ]))
    .unwrap()
}

#[test]
fn native_squads_match_decoded_browser_career_and_club_projections() {
    let fixtures = fixtures();
    let mut compared = 0;
    for fixture in fixtures.manifest["fixtures"].as_array().unwrap() {
        let path = fixtures.path(fixture["file"].as_str().unwrap());
        let original = hash(&fs::read(&path).unwrap());
        let mut session = SelectionSession::default();
        let mut id = session
            .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
            .unwrap()
            .id
            .clone();
        for scope in fixture["squadScopes"].as_array().unwrap() {
            let club = scope["clubUid"].as_i64().map(|v| i32::try_from(v).unwrap());
            id = session
                .set_context(&id, ReadMode::Realism, club)
                .unwrap()
                .id
                .clone();
            let mut actual = json!(session.squad(&id, default_squad_plans()).unwrap());
            assert_eq!(actual["total"], scope["total"]);
            assert_eq!(actual["unknownPositions"], scope["unknownPositions"]);
            assert_eq!(actual["clubUid"], scope["clubUid"]);
            for (solution, expected) in actual["solutions"]
                .as_array_mut()
                .unwrap()
                .iter_mut()
                .zip(scope["solutions"].as_array().unwrap())
            {
                assert_eq!(
                    solution["averageRoleScore"].as_f64(),
                    expected["averageRoleScore"].as_f64()
                );
                solution["averageRoleScore"] = expected["averageRoleScore"].clone();
                for (a, b) in solution["lineup"]
                    .as_array_mut()
                    .unwrap()
                    .iter_mut()
                    .zip(expected["lineup"].as_array().unwrap())
                {
                    assert_eq!(a["coverage"].as_f64(), b["coverage"].as_f64());
                    a["coverage"] = b["coverage"].clone();
                }
                assert_eq!(solution, expected, "{} club {:?}", fixture["file"], club);
                compared += 1;
            }
        }
        assert!(!session.has_pending_drafts());
        assert_eq!(hash(&fs::read(&path).unwrap()), original);
    }
    assert!(compared >= 80);
    eprintln!("{compared} actual decoded career and managed-club XI comparisons");
}

#[test]
fn native_selected_rotation_reuses_exact_club_plans_and_guards() {
    use managerhub_domain::squad::{Formation, rotation_selected_exclusions, rotation_usage};
    let fixtures = fixtures();
    let path = fixtures.path("matchday-boundaries.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let initial = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let id = session
        .set_context(&initial, ReadMode::Realism, Some(9030))
        .unwrap()
        .id
        .clone();
    let mut plans = default_squad_plans();
    plans[1] = plans[0].clone();
    let baseline = session.squad(&id, plans.clone()).unwrap();
    assert!(baseline.solutions()[0].complete && baseline.solutions()[1].complete);
    assert_eq!(
        rotation_usage(&baseline.solutions()[0], &baseline.solutions()[1])
            .unwrap()
            .two_starts
            .len(),
        11
    );
    let a = &baseline.solutions()[0];
    let chosen: Vec<_> = a.lineup[..3]
        .iter()
        .map(|row| row.player_id.clone())
        .collect();
    let pin = &a.lineup[4];
    plans[1]
        .locked_slots
        .insert(pin.slot.id.clone(), pin.player_id.clone());
    plans[1].excluded_player_ids.push(chosen[0].clone());
    let additional = rotation_selected_exclusions(a, &plans[1], &chosen).unwrap();
    assert_eq!(additional.len(), 2);
    plans[1]
        .excluded_player_ids
        .extend(additional.into_iter().map(|row| row.player_id.clone()));
    let result = session.squad(&id, plans.clone()).unwrap();
    let [after_a, after_b] = result.solutions();
    assert_eq!(json!(after_a), json!(a));
    assert!(
        after_b.complete
            && after_b
                .lineup
                .iter()
                .all(|a| !chosen.contains(&a.player_id))
    );
    assert!(
        after_b
            .lineup
            .iter()
            .any(|a| a.player_id == pin.player_id && a.slot.id == pin.slot.id)
    );
    let usage = rotation_usage(after_a, after_b).unwrap();
    assert!(usage.two_starts.len() <= 8);
    assert_eq!(usage.only_a + usage.only_b + 2 * usage.two_starts.len(), 22);
    plans[1].formation = Formation::FourTwoThreeOne;
    let mixed = session.squad(&id, plans.clone()).unwrap();
    let [a, b] = mixed.solutions();
    assert!(a.complete && b.complete);
    assert!(b.lineup.iter().all(|a| !chosen.contains(&a.player_id)));
    assert!(rotation_usage(a, b).is_some());
    assert!(mixed.comparison().role_fit_delta.is_none());
    let foreign = session
        .set_context(&id, ReadMode::Realism, Some(9029))
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.squad(&id, plans.clone()),
        Err(SessionError::StaleSelection)
    ));
    // Saved/restore instructions reject foreign references; the existing raw
    // optimizer API represents an impossible foreign pin as an incomplete XI.
    assert!(matches!(
        session.validate_squad_plans(&foreign, plans.clone()),
        Err(SessionError::InvalidQuery)
    ));
    let out_of_scope = session.squad(&foreign, plans).unwrap();
    assert!(!out_of_scope.solutions()[1].complete && out_of_scope.solutions()[1].lineup.is_empty());
    assert!(!session.has_pending_drafts());
    assert_eq!(hash(&fs::read(&path).unwrap()), original);
}

#[test]
fn native_squad_uses_revisioned_staged_positions_and_realism_source() {
    use managerhub_domain::drafts::DraftValue;
    use managerhub_save_session::{DraftAction, DraftEntity, DraftInput, Formation};
    let fixtures = fixtures();
    let path = fixtures.path("13.3.3f359652-plain.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let id = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let id = session
        .set_context(&id, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    let baseline = json!(session.squad(&id, default_squad_plans()).unwrap());
    let gk = baseline["solutions"][0]["lineup"][0]["playerId"]
        .as_str()
        .unwrap();
    let mut saved = default_squad_plans();
    saved[0].locked_slots.insert("gk".into(), gk.to_owned());
    assert!(session.validate_squad_plans(&id, saved.clone()).is_ok());
    let uid: i32 = gk.split_once(':').unwrap().1.parse().unwrap();
    let candidates = json!(
        session
            .squad_candidates(
                &id,
                Formation::FourThreeThree,
                Some("gk".into()),
                String::new()
            )
            .unwrap()
    );
    assert!(
        candidates["records"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["playerId"] == gk)
    );
    let editor = session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let preview = session
        .preview_draft(
            &editor,
            vec![
                DraftInput {
                    kind: DraftEntity::Player,
                    uid,
                    field: "positions.GK".into(),
                    value: DraftValue::Number(1),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid,
                    field: "positions.ST".into(),
                    value: DraftValue::Number(20),
                },
            ],
        )
        .unwrap();
    assert_eq!(
        json!(session.squad(&editor, default_squad_plans()).unwrap())["solutions"],
        baseline["solutions"]
    );
    let applied = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.squad(&editor, default_squad_plans()),
        Err(SessionError::StaleSelection)
    ));
    assert!(matches!(
        session.validate_squad_plans(&applied, saved.clone()),
        Err(SessionError::InvalidQuery)
    ));
    let working = json!(
        session
            .squad_candidates(
                &applied,
                Formation::FourThreeThree,
                Some("gk".into()),
                String::new()
            )
            .unwrap()
    );
    assert!(
        !working["records"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["playerId"] == gk)
    );
    let after = json!(session.squad(&applied, default_squad_plans()).unwrap());
    assert_ne!(after["solutions"], baseline["solutions"]);
    let realism = session
        .set_context(&applied, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.squad(&realism, default_squad_plans()).unwrap())["solutions"],
        baseline["solutions"]
    );
    assert!(session.validate_squad_plans(&realism, saved).is_ok());
    let editor = session
        .set_context(&realism, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let undo = session
        .draft_action(&editor, DraftAction::Undo)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.squad(&undo, default_squad_plans()).unwrap())["solutions"],
        baseline["solutions"]
    );
    assert!(matches!(
        session.squad_candidates(
            &undo,
            Formation::FourThreeThree,
            Some("bad".into()),
            String::new()
        ),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        session.squad_candidates(&undo, Formation::FourThreeThree, None, "a".repeat(257)),
        Err(SessionError::InvalidQuery)
    ));
    let mut plans = default_squad_plans();
    plans[0].excluded_player_ids = vec!["x".repeat(33)];
    assert!(matches!(
        session.squad(&undo, plans),
        Err(SessionError::InvalidQuery)
    ));
    assert_eq!(hash(&fs::read(&path).unwrap()), original);
}

fn tactical_scenario() -> Value {
    json!({"formation":"4-3-3","placements":{"possession":{"lb":{"x":2,"y":5},"rb":{"x":18,"y":5},"lcm":{"x":10,"y":7},"cm":{"x":10,"y":7},"rcm":{"x":10,"y":7}},"defending":{"lcb":{"x":1,"y":15},"rcb":{"x":19,"y":15}}},"instructions":{"width":"balanced","tempo":"balanced","pressing":"low","defensiveLine":"high"}})
}

fn tactical_lineup(solution: &Value) -> std::collections::BTreeMap<String, String> {
    solution["lineup"]
        .as_array()
        .unwrap()
        .iter()
        .map(|row| {
            (
                row["slot"]["id"].as_str().unwrap().to_owned(),
                row["playerId"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn native_tactical_rejects_invalid_xi_stale_revision_and_non_visible_player() {
    use managerhub_domain::drafts::DraftValue;
    use managerhub_save_session::{DraftEntity, DraftInput};
    let fixtures = fixtures();
    let path = fixtures.path("13.3.3f359652-plain.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let id = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let id = session
        .set_context(&id, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    let scenario = || serde_json::from_value(tactical_scenario()).unwrap();
    let squad = json!(session.squad(&id, default_squad_plans()).unwrap());
    let lineup = tactical_lineup(&squad["solutions"][0]);
    assert_eq!(lineup.len(), 11);
    let report = json!(session.tactical(&id, scenario(), lineup.clone()).unwrap());
    assert_eq!(report["report"]["complete"], true);
    assert!(report["report"]["alternatives"].as_array().unwrap().len() >= 3);
    assert_eq!(
        json!(
            session
                .tactical(&id, scenario(), Default::default())
                .unwrap()
        )["report"]["complete"],
        false
    );
    let mut invalid = lineup.clone();
    let gk = invalid["gk"].clone();
    invalid.insert("st".into(), gk.clone());
    assert!(matches!(
        session.tactical(&id, scenario(), invalid),
        Err(SessionError::InvalidQuery)
    ));
    let mut invalid = lineup.clone();
    invalid.insert("st".into(), "foreign:1000".into());
    assert!(matches!(
        session.tactical(&id, scenario(), invalid),
        Err(SessionError::InvalidQuery)
    ));
    let mut invalid = lineup.clone();
    invalid.remove("st");
    assert!(matches!(
        session.tactical(&id, scenario(), invalid),
        Err(SessionError::InvalidQuery)
    ));
    let editor = session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.tactical(&id, scenario(), lineup.clone()),
        Err(SessionError::StaleSelection)
    ));
    let uid = gk.split_once(':').unwrap().1.parse().unwrap();
    let preview = session
        .preview_draft(
            &editor,
            vec![
                DraftInput {
                    kind: DraftEntity::Player,
                    uid,
                    field: "positions.GK".into(),
                    value: DraftValue::Number(1),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid,
                    field: "positions.ST".into(),
                    value: DraftValue::Number(20),
                },
            ],
        )
        .unwrap();
    assert!(
        session
            .tactical(&editor, scenario(), lineup.clone())
            .is_ok()
    );
    let applied = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.tactical(&applied, scenario(), lineup.clone()),
        Err(SessionError::InvalidQuery)
    ));
    let realism = session
        .set_context(&applied, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    let after = json!(session.tactical(&realism, scenario(), lineup).unwrap());
    assert_eq!(after["report"], report["report"]);
    assert_wire_contract(&mut session, &fixtures);
    assert_eq!(hash(&fs::read(&path).unwrap()), original);
}

#[test]
fn native_set_piece_projects_applied_public_attributes_and_rejects_invalid_preferences() {
    use managerhub_domain::drafts::DraftValue;
    use managerhub_save_session::{DraftEntity, DraftInput, Formation};
    use std::collections::BTreeMap;
    let fixtures = fixtures();
    let path = fixtures.path("13.3.3f359652-plain.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let id = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let id = session
        .set_context(&id, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    let squad = json!(session.squad(&id, default_squad_plans()).unwrap());
    let lineup = tactical_lineup(&squad["solutions"][0]);
    assert_eq!(lineup.len(), 11);
    let query = |session: &SelectionSession,
                 revision: &str,
                 lineup: BTreeMap<String, String>,
                 preferences: BTreeMap<String, String>| {
        session.set_piece(
            revision,
            Formation::FourThreeThree,
            lineup,
            "corner-attack".into(),
            preferences,
        )
    };
    let baseline = json!(query(&session, &id, lineup.clone(), Default::default()).unwrap());
    let taker = &baseline["plan"]["roles"][0]["candidates"][0];
    let player = taker["playerId"].as_str().unwrap().to_owned();
    let corners = taker["evidence"][0]["value"].as_u64().unwrap();
    let preferences = BTreeMap::from([("corner-taker".to_owned(), player.clone())]);
    let pinned = json!(query(&session, &id, lineup.clone(), preferences.clone()).unwrap());
    assert_eq!(pinned["plan"]["roles"][0]["assignmentId"], player);
    for invalid in [
        BTreeMap::from([("invalid-role".into(), player.clone())]),
        BTreeMap::from([("corner-taker".into(), lineup["gk"].clone())]),
        BTreeMap::from([
            ("corner-taker".into(), player.clone()),
            ("aerial-target".into(), player.clone()),
        ]),
    ] {
        assert!(matches!(
            query(&session, &id, lineup.clone(), invalid),
            Err(SessionError::InvalidQuery)
        ));
    }
    let mut invalid = lineup.clone();
    invalid.insert("st".into(), lineup["gk"].clone());
    assert!(matches!(
        query(&session, &id, invalid, Default::default()),
        Err(SessionError::InvalidQuery)
    ));
    let mut invalid = lineup.clone();
    invalid.insert("st".into(), "foreign:1000".into());
    assert!(matches!(
        query(&session, &id, invalid, Default::default()),
        Err(SessionError::InvalidQuery)
    ));
    assert!(
        json!(query(&session, &id, Default::default(), Default::default()).unwrap())["plan"]
            .is_null()
    );

    assert!(matches!(
        session.set_piece(
            &id,
            Formation::FourThreeThree,
            lineup.clone(),
            "unknown".into(),
            Default::default()
        ),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        query(&session, &id, Default::default(), preferences.clone()),
        Err(SessionError::InvalidQuery)
    ));

    let editor = session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        query(&session, &id, lineup.clone(), preferences.clone()),
        Err(SessionError::StaleSelection)
    ));
    let uid = player.split_once(':').unwrap().1.parse().unwrap();
    let replacement = if corners == 20 { 1 } else { 20 };
    let preview = session
        .preview_draft(
            &editor,
            vec![DraftInput {
                kind: DraftEntity::Player,
                uid,
                field: "attributes.corners".into(),
                value: DraftValue::Number(replacement),
            }],
        )
        .unwrap();
    assert_eq!(
        json!(query(&session, &editor, lineup.clone(), preferences.clone()).unwrap())["plan"],
        pinned["plan"]
    );
    let applied = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    let after = json!(query(&session, &applied, lineup.clone(), preferences.clone()).unwrap());
    let specialist = after["plan"]["roles"][0]["candidates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["playerId"] == player)
        .unwrap();
    assert_eq!(specialist["evidence"][0]["value"], replacement);
    assert_ne!(after["plan"], pinned["plan"]);
    let realism = session
        .set_context(&applied, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(query(&session, &realism, lineup.clone(), preferences.clone()).unwrap())["plan"],
        pinned["plan"]
    );
    // An all-career XI cannot be reused in a different managed club.
    let clubs = session.page(&realism, EntityKind::Club, 0, 50).unwrap();
    let mut revision = realism;
    let mut rejected = false;
    for club in clubs.records {
        revision = session
            .set_context(&revision, ReadMode::Realism, Some(club.uid))
            .unwrap()
            .id
            .clone();
        rejected |= matches!(
            query(&session, &revision, lineup.clone(), preferences.clone()),
            Err(SessionError::InvalidQuery)
        );
    }
    assert!(rejected);
    assert_eq!(hash(&fs::read(&path).unwrap()), original);
}

#[test]
fn native_scout_matches_decoded_browser_oracle_and_rejects_invalid_requests() {
    let fixtures = fixtures();
    let mut wire = Vec::new();
    for fixture in fixtures.manifest["fixtures"].as_array().unwrap() {
        let path = fixtures.path(fixture["file"].as_str().unwrap());
        let original = hash(&fs::read(&path).unwrap());
        let mut session = SelectionSession::default();
        let selection = session
            .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
            .unwrap()
            .clone();
        let mut cases = Vec::new();
        for case in fixture["scoutCases"].as_array().unwrap() {
            let request = case["request"].clone();
            let response = session
                .scout(
                    &selection.id,
                    serde_json::from_value(request.clone()).unwrap(),
                )
                .unwrap();
            cases.push(json!({"request":request,"response":response,"expected":case["expected"]}));
        }
        let valid_id = fixture["scoutCases"][0]["request"]["ids"][0]
            .as_str()
            .unwrap();
        for request in [
            json!({"kind":"shortlist","ids":[valid_id,valid_id]}),
            json!({"kind":"shortlist","ids":["not-a-career:1"]}),
            json!({"kind":"shortlist","ids":vec![valid_id;51]}),
            json!({"kind":"roles","ids":[valid_id],"roleId":"unknown","referenceId":null}),
            json!({"kind":"roles","ids":[valid_id],"roleId":"advanced-forward","referenceId":"foreign:1"}),
            json!({"kind":"club","ids":[valid_id],"clubUid":i32::MAX,"formation":"4-3-3","slotId":"st","candidateId":valid_id}),
        ] {
            assert!(matches!(
                session.scout(&selection.id, serde_json::from_value(request).unwrap()),
                Err(SessionError::InvalidQuery)
            ));
        }
        assert!(matches!(
            session.scout(
                "999999",
                serde_json::from_value(json!({"kind":"shortlist","ids":[]})).unwrap()
            ),
            Err(SessionError::StaleSelection)
        ));
        assert!(!session.has_pending_drafts());
        assert_eq!(hash(&fs::read(&path).unwrap()), original);
        wire.push(json!({"selection":selection,"cases":cases}));
    }
    let wire_path = fixtures.directory.path().join("scout-wire.json");
    fs::write(&wire_path, serde_json::to_vec(&wire).unwrap()).unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/validate-scout-ipc.mjs")
            .arg(&wire_path)
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn native_scout_uses_staged_public_attributes_with_realism_isolation() {
    use managerhub_domain::drafts::DraftValue;
    use managerhub_save_session::{DraftEntity, DraftInput, ScoutRequest};
    let fixtures = fixtures();
    let path = fixtures.path("13.3.3f359652-plain.fm");
    let hash_before = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let source = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .clone();
    let player = session
        .page(&source.id, EntityKind::Player, 0, 1)
        .unwrap()
        .records[0]
        .uid;
    let player_id = format!("{}:{player}", &source.source.sha256[..12]);
    let request = || ScoutRequest::Roles {
        ids: vec![player_id.clone()],
        role_id: "advanced-forward".into(),
        reference_id: Some(player_id.clone()),
    };
    let baseline = json!(session.scout(&source.id, request()).unwrap());
    let editor = session
        .set_context(&source.id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    let preview = session
        .preview_draft(
            &editor,
            vec![
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: player,
                    field: "attributes.finishing".into(),
                    value: DraftValue::Number(20),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: player,
                    field: "actualCa".into(),
                    value: DraftValue::Number(199),
                },
            ],
        )
        .unwrap();
    let applied = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    let staged = json!(session.scout(&applied, request()).unwrap());
    let inputs = staged["data"]["rows"][0]["result"]["evidence"]
        .as_array()
        .unwrap();
    assert!(
        inputs
            .iter()
            .any(|row| row["attribute"] == "finishing" && row["value"] == 20)
    );
    assert_ne!(staged["data"], baseline["data"]);
    assert!(!staged.to_string().contains("actualCa"));
    assert!(!staged.to_string().contains("potentialAbility"));
    assert!(matches!(
        session.scout(&editor, request()),
        Err(SessionError::StaleSelection)
    ));
    let realism = session
        .set_context(&applied, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.scout(&realism, request()).unwrap())["data"],
        baseline["data"]
    );
    assert!(session.has_pending_drafts());
    assert_eq!(hash(&fs::read(&path).unwrap()), hash_before);
}

#[test]
fn saved_native_squad_plans_validate_reference_membership_without_solving() {
    let fixtures = fixtures();
    let path = fixtures.path("13.3.3f359652-plain.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let selection = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .clone();
    let mut id = session
        .set_context(&selection.id, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    let baseline = json!(session.squad(&id, default_squad_plans()).unwrap());
    let gk = baseline["solutions"][0]["lineup"][0]["playerId"]
        .as_str()
        .unwrap()
        .to_owned();
    let outfield = baseline["solutions"][0]["lineup"][1]["playerId"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut valid = default_squad_plans();
    valid[0].locked_slots.insert("gk".into(), gk.clone());
    valid[0].excluded_player_ids.push(outfield.clone());
    valid[1].excluded_player_ids.push(gk.clone()); // independent Plan B, possible infeasibility is valid
    let response = session.validate_squad_plans(&id, valid.clone()).unwrap();
    assert_eq!(json!(response)["plans"], json!(valid));
    let cases = json!({"selection":session.selected().unwrap(),"plans":valid,"response":response});
    let temporary = tempfile::tempdir().unwrap();
    let wire = temporary.path().join("plan-wire.json");
    fs::write(&wire, serde_json::to_vec(&cases).unwrap()).unwrap();
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    assert!(
        std::process::Command::new("node")
            .arg(root.join("tests/native/validate-plan-ipc.mjs"))
            .arg(&wire)
            .status()
            .unwrap()
            .success()
    );
    for invalid in [
        json!({"formation":"4-3-3","lockedSlots":{"gk":outfield},"excludedPlayerIds":[]}),
        json!({"formation":"4-3-3","lockedSlots":{"unknown":gk},"excludedPlayerIds":[]}),
        json!({"formation":"4-3-3","lockedSlots":{"gk":gk},"excludedPlayerIds":[gk]}),
        json!({"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[outfield,outfield]}),
        json!({"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":["foreign:1"]}),
        json!({"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":vec![&gk;1001]}),
        json!({"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[format!("{}:2147483647", &selection.source.sha256[..12])]}),
    ] {
        assert!(matches!(
            session.validate_squad_plans(
                &id,
                [serde_json::from_value(invalid).unwrap(), valid[1].clone()]
            ),
            Err(SessionError::InvalidQuery)
        ));
    }
    let clubs = session.page(&id, EntityKind::Club, 0, 50).unwrap();
    let mut rejected = false;
    for club in clubs.records {
        let next = session
            .set_context(&id, ReadMode::Realism, Some(club.uid))
            .unwrap()
            .id
            .clone();
        assert!(matches!(
            session.validate_squad_plans(&id, valid.clone()),
            Err(SessionError::StaleSelection)
        ));
        rejected |= matches!(
            session.validate_squad_plans(&next, valid.clone()),
            Err(SessionError::InvalidQuery)
        );
        id = next;
    }
    assert!(rejected);
    assert!(!session.has_pending_drafts());
    assert_eq!(hash(&fs::read(&path).unwrap()), original);
}

#[test]
fn native_club_planning_matches_decoded_browser_oracle_and_bounds() {
    use managerhub_save_session::ClubPlanningRequest;
    let fixtures = fixtures();
    let mut wire = Vec::new();
    for fixture in fixtures.manifest["fixtures"].as_array().unwrap() {
        let path = fixtures.path(fixture["file"].as_str().unwrap());
        let original = hash(&fs::read(&path).unwrap());
        let mut session = SelectionSession::default();
        let mut selection = session
            .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
            .unwrap()
            .clone();
        for case in fixture["clubPlanningCases"].as_array().unwrap() {
            let uid = case["clubUid"].as_i64().unwrap() as i32;
            selection = session
                .set_context(&selection.id, ReadMode::Realism, Some(uid))
                .unwrap()
                .clone();
            let request = case["request"].clone();
            let response = session
                .club_planning(
                    &selection.id,
                    serde_json::from_value(request.clone()).unwrap(),
                )
                .unwrap();
            wire.push(json!({"selection":selection,"request":request,"response":response,"expected":case["expected"]}));
        }
        for request in [
            json!({"kind":"youth","formation":"4-3-3","maxAge":24,"offset":0}),
            json!({"kind":"youth","formation":"4-3-3","maxAge":21,"offset":1}),
            json!({"kind":"youth","formation":"4-3-3","maxAge":21,"offset":999990}),
            json!({"kind":"continuity","plan":{"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[]},"criteria":{"years":2,"maxAge":35,"maximumWeeklyWageGbp":null,"minimumAverageFit":60}}),
            json!({"kind":"continuity","plan":{"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":["forged:10001"]},"criteria":{"years":1,"maxAge":35,"maximumWeeklyWageGbp":null,"minimumAverageFit":60}}),
            json!({"kind":"runway","offset":1,"weeks":52}),
            json!({"kind":"runway","offset":0,"weeks":53}),
            json!({"kind":"runway","offset":999990,"weeks":52}),
            json!({"kind":"search","decision":"buy","query":"a"}),
            json!({"kind":"search","decision":"buy","query":"a".repeat(129)}),
            json!({"kind":"transfer","uid":i32::MAX,"formation":"4-3-3","assumptions":{"decision":"buy","feeGbp":0,"weeklyClubWageGbp":0,"weeks":52}}),
        ] {
            assert!(matches!(
                session.club_planning(&selection.id, serde_json::from_value(request).unwrap()),
                Err(SessionError::InvalidQuery)
            ));
        }
        let request = ClubPlanningRequest::Runway {
            offset: 0,
            weeks: 52,
        };
        assert!(matches!(
            session.club_planning("999999", request.clone()),
            Err(SessionError::StaleSelection)
        ));
        let all = session
            .set_context(&selection.id, ReadMode::Realism, None)
            .unwrap()
            .id
            .clone();
        assert!(matches!(
            session.club_planning(&all, request),
            Err(SessionError::InvalidQuery)
        ));
        assert!(!session.has_pending_drafts());
        assert_eq!(hash(&fs::read(&path).unwrap()), original);
    }
    let wire_path = fixtures.directory.path().join("club-planning-wire.json");
    fs::write(&wire_path, serde_json::to_vec(&wire).unwrap()).unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/validate-club-planning-ipc.mjs")
            .arg(&wire_path)
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn native_club_planning_staged_contract_and_finance_are_editor_only() {
    use managerhub_domain::{
        club_planning::{Assumptions, Decision},
        drafts::DraftValue,
    };
    use managerhub_save_session::{
        ClubPlanningRequest, DraftAction, DraftEntity, DraftInput, Formation,
    };
    let fixtures = fixtures();
    let path = fixtures.path("13.3.3f359652-plain.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let initial = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let id = session
        .set_context(&initial, ReadMode::Realism, Some(9001))
        .unwrap()
        .id
        .clone();
    let runway = ClubPlanningRequest::Runway {
        offset: 0,
        weeks: 52,
    };
    let transfer = ClubPlanningRequest::Transfer {
        uid: 10001,
        formation: Formation::FourThreeThree,
        assumptions: Assumptions {
            decision: Decision::Renew,
            fee_gbp: Some(1000),
            weekly_club_wage_gbp: Some(100000),
            weeks: 52,
        },
    };
    let continuity: ClubPlanningRequest = serde_json::from_value(json!({
        "kind":"continuity",
        "plan":{"formation":"4-3-3","lockedSlots":{"gk":format!("{}:10001",&original[..12])},"excludedPlayerIds":[]},
        "criteria":{"years":3,"maxAge":45,"maximumWeeklyWageGbp":100000,"minimumAverageFit":60}
    })).unwrap();
    let baseline_continuity =
        json!(session.club_planning(&id, continuity.clone()).unwrap())["data"].clone();
    assert_eq!(baseline_continuity["releasedPins"], json!([]));
    let baseline = json!(session.club_planning(&id, runway.clone()).unwrap())["data"].clone();
    let baseline_transfer =
        json!(session.club_planning(&id, transfer.clone()).unwrap())["data"].clone();
    let editor = session
        .set_context(&id, ReadMode::Editor, Some(9001))
        .unwrap()
        .id
        .clone();
    let preview = session
        .preview_draft(
            &editor,
            vec![
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 10001,
                    field: "weeklyWageGbp".into(),
                    value: DraftValue::Number(123456),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 10001,
                    field: "contractExpiresAt".into(),
                    value: DraftValue::Date("2013-06-30".into()),
                },
                DraftInput {
                    kind: DraftEntity::Club,
                    uid: 9001,
                    field: "balanceGbp".into(),
                    value: DraftValue::Number(321000),
                },
            ],
        )
        .unwrap();
    assert_eq!(
        json!(session.club_planning(&editor, runway.clone()).unwrap())["data"],
        baseline
    );
    assert_eq!(
        json!(session.club_planning(&editor, continuity.clone()).unwrap())["data"],
        baseline_continuity
    );
    let applied = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    let staged_continuity =
        json!(session.club_planning(&applied, continuity.clone()).unwrap())["data"].clone();
    assert_eq!(staged_continuity["releasedPins"], json!(["gk"]));
    assert_eq!(
        staged_continuity["rows"][0]["assignment"],
        baseline_continuity["rows"][0]["assignment"]
    );
    assert_eq!(
        staged_continuity["rows"][0]["issues"],
        json!(["contract-ending", "wage-limit"])
    );
    assert_eq!(staged_continuity["rows"][0]["expiry"], "2013-06-30");
    let staged = json!(session.club_planning(&applied, runway.clone()).unwrap())["data"].clone();
    let player = staged["rows"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["uid"] == 10001)
        .unwrap();
    assert_eq!(player["wage"], 123456);
    assert_eq!(player["expiry"], "2013-06-30");
    assert_eq!(staged["finance"]["balanceGbp"], 321000);
    let scenario =
        json!(session.club_planning(&applied, transfer.clone()).unwrap())["data"].clone();
    assert_eq!(scenario["financial"]["wageBefore"], 123456);
    assert_eq!(scenario["financial"]["immediateCash"], 320000);
    assert_eq!(scenario["lineup"], baseline_transfer["lineup"]);
    assert!(matches!(
        session.club_planning(&editor, runway.clone()),
        Err(SessionError::StaleSelection)
    ));
    // Loan-in cannot be bought/sold/renewed/loaned again; keep is allowed.
    for decision in [
        Decision::Buy,
        Decision::Sell,
        Decision::Renew,
        Decision::Loan,
    ] {
        assert!(matches!(
            session.club_planning(
                &applied,
                ClubPlanningRequest::Transfer {
                    uid: 10012,
                    formation: Formation::FourThreeThree,
                    assumptions: Assumptions {
                        decision,
                        fee_gbp: Some(0),
                        weekly_club_wage_gbp: Some(0),
                        weeks: 52
                    }
                }
            ),
            Err(SessionError::InvalidQuery)
        ));
    }
    let realism = session
        .set_context(&applied, ReadMode::Realism, Some(9001))
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.club_planning(&realism, runway.clone()).unwrap())["data"],
        baseline
    );
    assert_eq!(
        json!(session.club_planning(&realism, transfer.clone()).unwrap())["data"],
        baseline_transfer
    );
    assert_eq!(
        json!(session.club_planning(&realism, continuity.clone()).unwrap())["data"],
        baseline_continuity
    );
    let editor = session
        .set_context(&realism, ReadMode::Editor, Some(9001))
        .unwrap()
        .id
        .clone();
    let undo = session
        .draft_action(&editor, DraftAction::Undo)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.club_planning(&undo, runway.clone()).unwrap())["data"],
        baseline
    );
    assert_eq!(
        json!(session.club_planning(&undo, continuity).unwrap())["data"],
        baseline_continuity
    );
    assert_eq!(hash(&fs::read(&path).unwrap()), original);
}

#[test]
fn native_matchday_matches_decoded_browser_oracle_and_bounds() {
    use managerhub_save_session::MatchdayRequest;
    let fixtures = fixtures();
    let mut wire = Vec::new();
    for fixture in fixtures.manifest["fixtures"].as_array().unwrap() {
        let path = fixtures.path(fixture["file"].as_str().unwrap());
        let original = hash(&fs::read(&path).unwrap());
        let mut session = SelectionSession::default();
        let mut selection = session
            .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
            .unwrap()
            .clone();
        for case in fixture["matchdayCases"].as_array().unwrap() {
            let uid = case["clubUid"].as_i64().unwrap() as i32;
            selection = session
                .set_context(&selection.id, ReadMode::Realism, Some(uid))
                .unwrap()
                .clone();
            let request = case["request"].clone();
            let response = session
                .matchday(
                    &selection.id,
                    serde_json::from_value(request.clone()).unwrap(),
                )
                .unwrap();
            wire.push(json!({"selection":selection,"request":request,"baseline":case["baseline"],"response":response,"expected":case["expected"]}));
        }
        let search = MatchdayRequest::OpponentSearch {
            query: "matchday".into(),
        };
        assert!(matches!(
            session.matchday("999999", search.clone()),
            Err(SessionError::StaleSelection)
        ));
        let all = session
            .set_context(&selection.id, ReadMode::Realism, None)
            .unwrap()
            .id
            .clone();
        assert!(matches!(
            session.matchday(&all, search),
            Err(SessionError::InvalidQuery)
        ));
        assert!(!session.has_pending_drafts());
        assert_eq!(hash(&fs::read(&path).unwrap()), original);
    }
    let wire_path = fixtures.directory.path().join("matchday-wire.json");
    fs::write(&wire_path, serde_json::to_vec(&wire).unwrap()).unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/validate-matchday-ipc.mjs")
            .arg(&wire_path)
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn native_opposition_matchups_match_browser_oracle_and_preserve_source_projections() {
    use managerhub_domain::drafts::DraftValue;
    use managerhub_save_session::{DraftAction, DraftEntity, DraftInput, MatchdayRequest};
    let fixtures = fixtures();
    let fixture = fixtures.manifest["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .find(|f| f["file"] == "matchday-boundaries.fm")
        .unwrap();
    let path = fixtures.path("matchday-boundaries.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let mut selection = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .clone();
    let mut wire = Vec::new();
    let mut trials = Vec::new();
    for case in fixture["opponentMatchupCases"].as_array().unwrap() {
        let uid = case["clubUid"].as_i64().unwrap() as i32;
        selection = session
            .set_context(&selection.id, ReadMode::Realism, Some(uid))
            .unwrap()
            .clone();
        let request = case["request"].clone();
        let response = session
            .matchday(
                &selection.id,
                serde_json::from_value(request.clone()).unwrap(),
            )
            .unwrap();
        for (lane, attribute) in [
            ("own-left-attack", "pace"),
            ("own-right-attack", "dribbling"),
            ("own-central-attack", "heading"),
            ("midfield", "passing"),
            ("opponent-left-attack", "tackling"),
            ("opponent-right-attack", "acceleration"),
            ("opponent-central-attack", "strength"),
        ] {
            let mut trial_request = request.clone();
            trial_request["kind"] = json!("opponent_trial");
            trial_request["priority"] = json!({"lane":lane, "attribute":attribute});
            let trial = session
                .matchday(
                    &selection.id,
                    serde_json::from_value(trial_request.clone()).unwrap(),
                )
                .unwrap();
            trials.push(json!({"selection":selection,"request":trial_request,"response":trial,"expected":case["expected"]}));
        }
        wire.push(json!({"selection":selection,"request":request,"response":response,"expected":case["expected"]}));
    }
    let wire_path = fixtures
        .directory
        .path()
        .join("opposition-matchups-wire.json");
    fs::write(&wire_path, serde_json::to_vec(&wire).unwrap()).unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/validate-opposition-matchups.mjs")
            .arg(wire_path)
            .status()
            .unwrap()
            .success()
    );
    let trial_path = fixtures
        .directory
        .path()
        .join("opposition-trials-wire.json");
    fs::write(&trial_path, serde_json::to_vec(&trials).unwrap()).unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/validate-opposition-priority.mjs")
            .arg(&trial_path)
            .arg(&path)
            .status()
            .unwrap()
            .success()
    );
    let realism = session
        .set_context(&selection.id, ReadMode::Realism, Some(9030))
        .unwrap()
        .id
        .clone();
    let id = |uid| format!("{}:{uid}", &original[..12]);
    let plan = json!({"formation":"4-3-3","lockedSlots":{"lw":id(50008)},"excludedPlayerIds":[]});
    let request: MatchdayRequest = serde_json::from_value(
        json!({"kind":"opponent_matchups","uid":9029,"formation":"4-3-3","plan":plan,"active":"B"}),
    )
    .unwrap();
    let mut trial_json = json!(request);
    trial_json["kind"] = json!("opponent_trial");
    trial_json["priority"] = json!({"lane":"own-left-attack","attribute":"pace"});
    let trial_request: MatchdayRequest = serde_json::from_value(trial_json.clone()).unwrap();
    let trial_baseline =
        json!(session.matchday(&realism, trial_request.clone()).unwrap())["data"].clone();
    assert!(
        trial_baseline["trial"]["alternative"]["complete"]
            .as_bool()
            .unwrap()
    );
    for key in ["currentAbility", "passing"] {
        let mut invalid = trial_json.clone();
        invalid["priority"]["attribute"] = json!(key);
        assert!(matches!(
            session.matchday(&realism, serde_json::from_value(invalid).unwrap()),
            Err(SessionError::InvalidQuery)
        ));
    }
    let mut invalid = trial_json.clone();
    invalid["priority"]["lane"] = json!("unknown");
    assert!(serde_json::from_value::<MatchdayRequest>(invalid).is_err());
    let baseline = json!(session.matchday(&realism, request.clone()).unwrap())["data"].clone();
    assert_eq!(baseline["active"], "B");
    let lane = |result: &Value| {
        result["lanes"][0]["attributes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["key"] == "pace")
            .unwrap()
            .clone()
    };
    let original_pace = lane(&baseline);
    assert_eq!(baseline["lanes"][0]["ownSlots"], json!(["lw"]));
    assert_eq!(baseline["lanes"][0]["opponentSlots"], json!(["rb"]));
    assert_ne!(original_pace["own"][0], 1);
    assert_ne!(original_pace["opponent"][0], 1);
    let other_rb = baseline["opposition"]["solution"]["lineup"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["slot"]["id"] == "rb")
        .unwrap()["playerId"]
        .as_str()
        .unwrap()
        .split_once(':')
        .unwrap()
        .1
        .parse::<i32>()
        .unwrap();
    assert!(other_rb == 50026 || other_rb == 50037);
    for invalid in [
        json!({"kind":"opponent_matchups","uid":9030,"formation":"4-3-3","plan":plan,"active":"A"}),
        json!({"kind":"opponent_matchups","uid":i32::MAX,"formation":"4-3-3","plan":plan,"active":"A"}),
        json!({"kind":"opponent_matchups","uid":9029,"formation":"4-3-3","plan":{"formation":"4-3-3","lockedSlots":{"rb":id(other_rb)},"excludedPlayerIds":[]},"active":"A"}),
        json!({"kind":"opponent_matchups","uid":9029,"formation":"4-3-3","plan":{"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[id(other_rb)]},"active":"A"}),
    ] {
        assert!(matches!(
            session.matchday(&realism, serde_json::from_value(invalid).unwrap()),
            Err(SessionError::InvalidQuery)
        ));
    }
    for invalid in [
        json!({"kind":"opponent_matchups","uid":9029,"formation":"4-3-3","plan":plan,"active":"C"}),
        json!({"kind":"opponent_matchups","uid":9029,"formation":"4-3-3","plan":plan,"active":"A","hidden":true}),
    ] {
        assert!(serde_json::from_value::<MatchdayRequest>(invalid).is_err());
    }
    let editor = session
        .set_context(&realism, ReadMode::Editor, Some(9030))
        .unwrap()
        .id
        .clone();
    let preview = session
        .preview_draft(
            &editor,
            vec![
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 50008,
                    field: "attributes.pace".into(),
                    value: DraftValue::Number(1),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: other_rb,
                    field: "attributes.pace".into(),
                    value: DraftValue::Number(1),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: other_rb,
                    field: "positions.DR".into(),
                    value: DraftValue::Number(1),
                },
            ],
        )
        .unwrap();
    assert_eq!(
        json!(session.matchday(&editor, request.clone()).unwrap())["data"],
        baseline
    );
    assert_eq!(
        json!(session.matchday(&editor, trial_request.clone()).unwrap())["data"],
        trial_baseline
    );
    let applied = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.matchday(&editor, trial_request.clone()),
        Err(SessionError::StaleSelection)
    ));
    let trial_staged =
        json!(session.matchday(&applied, trial_request.clone()).unwrap())["data"].clone();
    assert_eq!(
        trial_staged["baseline"]["opposition"],
        trial_baseline["baseline"]["opposition"]
    );
    let selected = trial_staged["trial"]["lane"]["attributes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["key"] == "pace")
        .unwrap();
    assert_eq!(selected["own"], json!([1]));
    assert_eq!(
        selected["opponent"],
        trial_baseline["trial"]["lane"]["attributes"]
            .as_array()
            .unwrap()
            .iter()
            .find(|a| a["key"] == "pace")
            .unwrap()["opponent"]
    );
    let staged = json!(session.matchday(&applied, request.clone()).unwrap())["data"].clone();
    assert_eq!(staged["opposition"], baseline["opposition"]);
    let pace = lane(&staged);
    assert_eq!(pace["own"], json!([1]));
    assert_eq!(pace["opponent"], original_pace["opponent"]);
    assert_eq!(
        pace["difference"].as_f64().unwrap(),
        1.0 - original_pace["opponentMean"].as_f64().unwrap()
    );
    assert!(matches!(
        session.matchday(&editor, request.clone()),
        Err(SessionError::StaleSelection)
    ));
    let realism = session
        .set_context(&applied, ReadMode::Realism, Some(9030))
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.matchday(&realism, request.clone()).unwrap())["data"],
        baseline
    );
    assert_eq!(
        json!(session.matchday(&realism, trial_request.clone()).unwrap())["data"],
        trial_baseline
    );
    let editor = session
        .set_context(&realism, ReadMode::Editor, Some(9030))
        .unwrap()
        .id
        .clone();
    let undone = session
        .draft_action(&editor, DraftAction::Undo)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.matchday(&undone, request.clone()).unwrap())["data"],
        baseline
    );
    // Undo deliberately retains redo history; only explicit discard clears it.
    assert!(session.has_pending_drafts());
    let cleared = session
        .draft_action(&undone, DraftAction::Discard)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.matchday(&cleared, request.clone()).unwrap())["data"],
        baseline
    );
    assert_eq!(
        json!(session.matchday(&cleared, trial_request.clone()).unwrap())["data"],
        trial_baseline
    );
    let all = session
        .set_context(&cleared, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.matchday(&all, request),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        session.matchday(&all, trial_request),
        Err(SessionError::InvalidQuery)
    ));
    assert!(!session.has_pending_drafts());
    assert_eq!(hash(&fs::read(&path).unwrap()), original);
}

#[test]
fn native_matchday_hypotheses_and_editor_source_isolation() {
    use managerhub_domain::drafts::DraftValue;
    use managerhub_save_session::{DraftAction, DraftEntity, DraftInput, MatchdayRequest};
    let fixtures = fixtures();
    let path = fixtures.path("matchday-boundaries.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let initial = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let realism = session
        .set_context(&initial, ReadMode::Realism, Some(9030))
        .unwrap()
        .id
        .clone();
    let id = |uid| format!("{}:{uid}", &original[..12]);
    let plan = json!({"formation":"4-3-3","lockedSlots":{"gk":id(50000)},"excludedPlayerIds":[]});
    let leadership: MatchdayRequest =
        serde_json::from_value(json!({"kind":"leadership","plan":plan})).unwrap();
    let contingency:MatchdayRequest=serde_json::from_value(json!({"kind":"contingency","plan":plan,"absentIds":[id(50000)],"strategy":"preserve-slots"})).unwrap();
    let opponent: MatchdayRequest =
        serde_json::from_value(json!({"kind":"opponent","uid":9029,"formation":"4-3-3"})).unwrap();
    let training: MatchdayRequest =
        serde_json::from_value(json!({"kind":"training","plan":plan,"benchmark":20})).unwrap();
    let review: MatchdayRequest =
        serde_json::from_value(json!({"kind":"review","plan":plan,"active":"B"})).unwrap();
    let reserves: MatchdayRequest =
        serde_json::from_value(json!({"kind":"reserves","plan":plan})).unwrap();
    let baseline_reserves =
        json!(session.matchday(&realism, reserves.clone()).unwrap())["data"].clone();
    assert_eq!(baseline_reserves["rows"].as_array().unwrap().len(), 11);
    assert!(
        baseline_reserves["rows"][0]["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["playerId"] == id(50011))
    );
    let trial: MatchdayRequest = serde_json::from_value(
        json!({"kind":"reserve_trial","plan":plan,"slotId":"gk","reserveId":id(50011)}),
    )
    .unwrap();
    let baseline_trial = json!(session.matchday(&realism, trial.clone()).unwrap())["data"].clone();
    assert_eq!(baseline_trial["solution"]["complete"], true);
    assert_eq!(baseline_trial["comparison"]["changedSlots"], 1);
    assert_eq!(baseline_trial["incoming"][0]["playerId"], id(50011));
    assert_eq!(baseline_trial["absent"][0]["playerId"], id(50000));
    assert_eq!(baseline_trial["releasedPins"], json!(["gk"]));
    assert_eq!(
        baseline_trial["solution"]["lineup"]
            .as_array()
            .unwrap()
            .len(),
        11
    );
    let baseline_training =
        json!(session.matchday(&realism, training.clone()).unwrap())["data"].clone();
    let baseline_review =
        json!(session.matchday(&realism, review.clone()).unwrap())["data"].clone();
    assert_eq!(baseline_review["verification"], "provisional");
    assert_eq!(baseline_review["plan"], "B");
    assert_eq!(
        baseline_review["intendedLineup"].as_array().unwrap().len(),
        11
    );
    assert_eq!(baseline_training["rows"].as_array().unwrap().len(), 11);
    for invalid in [
        json!({"kind":"review","plan":plan,"active":"C"}),
        json!({"kind":"review","plan":plan,"active":"A","observation":"private"}),
        json!({"kind":"training","plan":plan,"benchmark":1.5}),
    ] {
        assert!(serde_json::from_value::<MatchdayRequest>(invalid).is_err());
    }
    let baseline_leadership =
        json!(session.matchday(&realism, leadership.clone()).unwrap())["data"].clone();
    let baseline_contingency =
        json!(session.matchday(&realism, contingency.clone()).unwrap())["data"].clone();
    let baseline_opponent =
        json!(session.matchday(&realism, opponent.clone()).unwrap())["data"].clone();
    assert_eq!(baseline_contingency["releasedPins"], json!(["gk"]));
    assert_eq!(baseline_contingency["solution"]["complete"], true);
    assert_eq!(baseline_contingency["comparison"]["changedSlots"], 1);
    assert_eq!(baseline_contingency["incoming"][0]["playerId"], id(50011));
    assert_eq!(baseline_opponent["solution"]["complete"], true);
    for request in [
        json!({"kind":"training","plan":plan,"benchmark":0}),
        json!({"kind":"training","plan":plan,"benchmark":21}),
        json!({"kind":"training","plan":{"formation":"4-3-3","lockedSlots":{"gk":id(50022)},"excludedPlayerIds":[]},"benchmark":15}),
        json!({"kind":"opponent_search","query":"a"}),
        json!({"kind":"opponent_search","query":"x".repeat(129)}),
        json!({"kind":"opponent","uid":9030,"formation":"4-3-3"}),
        json!({"kind":"opponent","uid":i32::MAX,"formation":"4-3-3"}),
        json!({"kind":"leadership","plan":{"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[id(50022)]}}),
        json!({"kind":"leadership","plan":{"formation":"4-3-3","lockedSlots":{"forged":id(50000)},"excludedPlayerIds":[]}}),
        json!({"kind":"reserve_trial","plan":plan,"slotId":"gk","reserveId":id(50000)}),
        json!({"kind":"reserve_trial","plan":plan,"slotId":"gk","reserveId":id(50022)}),
        json!({"kind":"reserve_trial","plan":plan,"slotId":"gk","reserveId":"forged"}),
        json!({"kind":"reserve_trial","plan":plan,"slotId":"forged","reserveId":id(50011)}),
        json!({"kind":"reserve_trial","plan":{"formation":"4-3-3","lockedSlots":{"gk":id(50000)},"excludedPlayerIds":[id(50011)]},"slotId":"gk","reserveId":id(50011)}),
        json!({"kind":"contingency","plan":plan,"absentIds":[],"strategy":"preserve-slots"}),
        json!({"kind":"contingency","plan":plan,"absentIds":[id(50000),id(50000)],"strategy":"reorganize"}),
        json!({"kind":"contingency","plan":plan,"absentIds":[id(50011)],"strategy":"reorganize"}),
        json!({"kind":"contingency","plan":plan,"absentIds":[id(50022)],"strategy":"reorganize"}),
        json!({"kind":"contingency","plan":plan,"absentIds":[id(50000),id(50001),id(50002),id(50003)],"strategy":"reorganize"}),
    ] {
        assert!(matches!(
            session.matchday(&realism, serde_json::from_value(request).unwrap()),
            Err(SessionError::InvalidQuery)
        ));
    }
    assert!(matches!(session.matchday(&realism, serde_json::from_value(json!({"kind":"reserves","plan":{"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[id(50022)]}})).unwrap()), Err(SessionError::InvalidQuery)));
    let editor = session
        .set_context(&realism, ReadMode::Editor, Some(9030))
        .unwrap()
        .id
        .clone();
    let preview = session
        .preview_draft(
            &editor,
            vec![
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 50000,
                    field: "attributes.handling".into(),
                    value: DraftValue::Number(1),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 50000,
                    field: "attributes.leadership".into(),
                    value: DraftValue::Number(20),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 50011,
                    field: "positions.GK".into(),
                    value: DraftValue::Number(1),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 50011,
                    field: "positions.DL".into(),
                    value: DraftValue::Number(20),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 50022,
                    field: "positions.GK".into(),
                    value: DraftValue::Number(1),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 50033,
                    field: "positions.GK".into(),
                    value: DraftValue::Number(1),
                },
            ],
        )
        .unwrap();
    assert_eq!(
        json!(session.matchday(&editor, leadership.clone()).unwrap())["data"],
        baseline_leadership
    );
    assert_eq!(
        json!(session.matchday(&editor, training.clone()).unwrap())["data"],
        baseline_training
    );
    assert_eq!(
        json!(session.matchday(&editor, reserves.clone()).unwrap())["data"],
        baseline_reserves
    );
    assert_eq!(
        json!(session.matchday(&editor, trial.clone()).unwrap())["data"],
        baseline_trial
    );
    let applied = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    let staged_reserves =
        json!(session.matchday(&applied, reserves.clone()).unwrap())["data"].clone();
    assert_ne!(staged_reserves, baseline_reserves);
    assert!(
        !staged_reserves["rows"][0]["candidates"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["playerId"] == id(50011))
    );
    assert!(matches!(
        session.matchday(&editor, reserves.clone()),
        Err(SessionError::StaleSelection)
    ));
    assert!(matches!(
        session.matchday(&applied, trial.clone()),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        session.matchday(&editor, trial.clone()),
        Err(SessionError::StaleSelection)
    ));
    let staged_training =
        json!(session.matchday(&applied, training.clone()).unwrap())["data"].clone();
    assert_ne!(staged_training, baseline_training);
    assert!(
        staged_training["rows"][0]["priorities"]
            .as_array()
            .unwrap()
            .iter()
            .any(|row| row["key"] == "handling" && row["value"] == 1)
    );
    assert_eq!(
        json!(session.matchday(&applied, review.clone()).unwrap())["data"],
        baseline_review
    );
    assert!(matches!(
        session.matchday(&editor, training.clone()),
        Err(SessionError::StaleSelection)
    ));
    let staged = json!(session.matchday(&applied, leadership.clone()).unwrap())["data"].clone();
    assert_eq!(staged["rows"][0]["leadership"], 20);
    assert_eq!(staged["candidates"][0]["id"], id(50000));
    assert_eq!(
        json!(session.matchday(&applied, opponent.clone()).unwrap())["data"],
        baseline_opponent
    );
    assert!(matches!(
        session.matchday(&editor, leadership.clone()),
        Err(SessionError::StaleSelection)
    ));
    let realism = session
        .set_context(&applied, ReadMode::Realism, Some(9030))
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.matchday(&realism, leadership.clone()).unwrap())["data"],
        baseline_leadership
    );
    assert_eq!(
        json!(session.matchday(&realism, contingency.clone()).unwrap())["data"],
        baseline_contingency
    );
    assert_eq!(
        json!(session.matchday(&realism, training.clone()).unwrap())["data"],
        baseline_training
    );
    assert_eq!(
        json!(session.matchday(&realism, reserves.clone()).unwrap())["data"],
        baseline_reserves
    );
    assert_eq!(
        json!(session.matchday(&realism, trial.clone()).unwrap())["data"],
        baseline_trial
    );
    let editor = session
        .set_context(&realism, ReadMode::Editor, Some(9030))
        .unwrap()
        .id
        .clone();
    let undone = session
        .draft_action(&editor, DraftAction::Undo)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.matchday(&undone, leadership).unwrap())["data"],
        baseline_leadership
    );
    assert_eq!(
        json!(session.matchday(&undone, training).unwrap())["data"],
        baseline_training
    );
    assert_eq!(
        json!(session.matchday(&undone, review).unwrap())["data"],
        baseline_review
    );
    assert_eq!(
        json!(session.matchday(&undone, reserves).unwrap())["data"],
        baseline_reserves
    );
    assert_eq!(
        json!(session.matchday(&undone, trial).unwrap())["data"],
        baseline_trial
    );
    assert_eq!(hash(&fs::read(&path).unwrap()), original);
}

#[test]
fn native_staff_briefing_uses_shared_tactics_and_applied_contracts_only() {
    use managerhub_domain::drafts::DraftValue;
    use managerhub_save_session::{
        ClubPlanningRequest, DraftAction, DraftEntity, DraftInput, MatchdayRequest,
    };
    let fixtures = fixtures();
    let path = fixtures.path("club-planning-boundaries.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let initial = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let realism = session
        .set_context(&initial, ReadMode::Realism, Some(9001))
        .unwrap()
        .id
        .clone();
    let plan = json!({"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[]});
    let scenario = json!({"formation":"4-3-3","placements":{"possession":{},"defending":{}},
        "instructions":{"width":"balanced","tempo":"balanced","pressing":"low","defensiveLine":"high"}});
    let request_value = json!({"kind":"briefing","plan":plan,"active":"A","scenario":scenario});
    let request: MatchdayRequest = serde_json::from_value(request_value.clone()).unwrap();
    let baseline = json!(session.matchday(&realism, request.clone()).unwrap())["data"].clone();
    assert!(baseline["cautions"].as_u64().unwrap() >= 1);
    assert!(baseline["prospects"].as_u64().unwrap() > 0);
    assert!(baseline["prospectsWithFit"].as_u64().unwrap() > 0);
    let runway = ClubPlanningRequest::Runway {
        offset: 0,
        weeks: 52,
    };
    let same_contracts = |session: &SelectionSession, id: &str, report: &serde_json::Value| {
        let runway = json!(session.club_planning(id, runway.clone()).unwrap())["data"].clone();
        for key in [
            "knownWage",
            "missingWage",
            "missingExpiry",
            "expiringWithinYear",
            "expired",
        ] {
            assert_eq!(report["contracts"][key], runway[key]);
        }
    };
    same_contracts(&session, &realism, &baseline);
    let invalid = [
        json!({"kind":"briefing","plan":plan,"active":"B","scenario":{ "formation":"4-2-3-1","placements":{"possession":{},"defending":{}},"instructions":scenario["instructions"]}}),
        json!({"kind":"briefing","plan":plan,"active":"A","scenario":{ "formation":"4-3-3","placements":{"possession":{"gk":{"x":0,"y":2}},"defending":{}},"instructions":scenario["instructions"]}}),
        json!({"kind":"briefing","plan":{"formation":"4-3-3","lockedSlots":{"gk":format!("{}:40020",&original[..12])},"excludedPlayerIds":[]},"active":"A","scenario":scenario}),
    ];
    for bad in invalid {
        assert!(matches!(
            session.matchday(&realism, serde_json::from_value(bad).unwrap()),
            Err(SessionError::InvalidQuery)
        ));
    }
    let mut bad = request_value.clone();
    bad["active"] = json!("C");
    assert!(serde_json::from_value::<MatchdayRequest>(bad).is_err());
    let mut bad = request_value;
    bad["private"] = json!(200);
    assert!(serde_json::from_value::<MatchdayRequest>(bad).is_err());

    let editor = session
        .set_context(&realism, ReadMode::Editor, Some(9001))
        .unwrap()
        .id
        .clone();
    let preview = session
        .preview_draft(
            &editor,
            vec![
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 40002,
                    field: "weeklyWageGbp".into(),
                    value: DraftValue::Number(12345),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 40002,
                    field: "contractExpiresAt".into(),
                    value: DraftValue::Date("2013-06-30".into()),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 40000,
                    field: "positions.GK".into(),
                    value: DraftValue::Number(1),
                },
                DraftInput {
                    kind: DraftEntity::Player,
                    uid: 40000,
                    field: "positions.SW".into(),
                    value: DraftValue::Number(20),
                },
            ],
        )
        .unwrap();
    assert_eq!(
        json!(session.matchday(&editor, request.clone()).unwrap())["data"],
        baseline
    );
    let applied = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    let staged = json!(session.matchday(&applied, request.clone()).unwrap())["data"].clone();
    assert_eq!(
        staged["contracts"]["knownWage"].as_i64().unwrap(),
        baseline["contracts"]["knownWage"].as_i64().unwrap() + 2345
    );
    assert_eq!(
        staged["contracts"]["missingWage"].as_u64().unwrap(),
        baseline["contracts"]["missingWage"].as_u64().unwrap()
    );
    assert_eq!(
        staged["prospectsWithFit"].as_u64().unwrap() + 1,
        baseline["prospectsWithFit"].as_u64().unwrap()
    );
    same_contracts(&session, &applied, &staged);
    assert!(matches!(
        session.matchday(&editor, request.clone()),
        Err(SessionError::StaleSelection)
    ));
    let realism = session
        .set_context(&applied, ReadMode::Realism, Some(9001))
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.matchday(&realism, request.clone()).unwrap())["data"],
        baseline
    );
    let other = session
        .set_context(&realism, ReadMode::Realism, Some(9002))
        .unwrap()
        .id
        .clone();
    assert_ne!(
        json!(session.matchday(&other, request.clone()).unwrap())["data"]["clubName"],
        baseline["clubName"]
    );
    let all = session
        .set_context(&other, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.matchday(&all, request.clone()),
        Err(SessionError::InvalidQuery)
    ));
    let editor = session
        .set_context(&all, ReadMode::Editor, Some(9001))
        .unwrap()
        .id
        .clone();
    let undone = session
        .draft_action(&editor, DraftAction::Undo)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        json!(session.matchday(&undone, request).unwrap())["data"],
        baseline
    );
    assert_eq!(hash(&fs::read(path).unwrap()), original);
}

#[test]
fn native_artifacts_preserve_scope_and_survive_session_restart() {
    use managerhub_save_session::ArtifactKind::{ScoutShortlist, SquadPlans, TacticalScenarios};
    let fixtures = fixtures();
    let path = fixtures.path("13.3.3f359652-plain.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let selection = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .clone();
    let id = session
        .set_context(&selection.id, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    let selection = session.selected().unwrap().clone();
    let digest = hash(
        format!(
            r#"{{"source":"native-save","sourceSha256":"{}","clubUid":null}}"#,
            original
        )
        .as_bytes(),
    );
    let baseline = json!(session.squad(&id, default_squad_plans()).unwrap());
    let gk = baseline["solutions"][0]["lineup"][0]["playerId"]
        .as_str()
        .unwrap();
    let outfield = baseline["solutions"][0]["lineup"][1]["playerId"]
        .as_str()
        .unwrap();
    let timestamp = "2026-12-01T12:34:56.789Z";
    let plan = json!({"schema":"managerhub.squad-plans.v1","datasetSha256":digest,"savedAt":timestamp,"active":"B",
        "plans":{"A":{"formation":"4-3-3","lockedSlots":{"gk":gk},"excludedPlayerIds":[outfield]},
            "B":{"formation":"4-2-3-1","lockedSlots":{},"excludedPlayerIds":[]}}});
    let scenario = |formation| {
        json!({"formation":formation,"placements":{"possession":{"gk":{"x":10,"y":2}},"defending":{}},
        "instructions":{"width":"balanced","tempo":"balanced","pressing":"low","defensiveLine":"high"}})
    };
    let tactical = json!({"schema":"managerhub.tactical-scenarios.v1","datasetSha256":digest,"savedAt":timestamp,
        "scenarios":{"A":scenario("4-3-3"),"B":scenario("4-2-3-1")}});
    let scout = json!({"schema":"managerhub.scout-shortlist.v1","rosterSha256":original,"savedAt":timestamp,"playerIds":[gk,outfield]});
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("artifacts-v1");
    let records = [
        (SquadPlans, plan.clone()),
        (TacticalScenarios, tactical.clone()),
        (ScoutShortlist, scout.clone()),
    ];
    // Portable archive preview must not create storage, and restore is add-only.
    use managerhub_save_session::ArtifactArchiveStatus::{
        Available, Conflict, Identical, Restored,
    };
    let backup_root = temp.path().join("backup-target");
    let archive = |kind, record: &Value| {
        let raw = serde_json::to_string(record).unwrap();
        let sha = hash(raw.as_bytes());
        (json!({"schema":"managerhub.user-artifact-archive.v1","kind":kind,"raw":raw,"sha256":sha}).to_string(),sha)
    };
    for (kind, record) in &records {
        let (raw, sha) = archive(kind, record);
        let preview = session
            .review_artifact_archive(&id, *kind, &backup_root, &raw, None)
            .unwrap();
        assert_eq!(preview.sha256, sha);
        assert_eq!(preview.status, Available);
        if *kind == SquadPlans {
            assert!(!backup_root.exists());
        }
        assert!(
            session
                .read_artifact(&id, *kind, &backup_root)
                .unwrap()
                .is_none()
        );
        assert!(
            session
                .review_artifact_archive(&id, *kind, &backup_root, &raw, Some(&"0".repeat(64)))
                .is_err()
        );
        let mut damaged: Value = serde_json::from_str(&raw).unwrap();
        damaged["sha256"] = "f".repeat(64).into();
        assert!(
            session
                .review_artifact_archive(&id, *kind, &backup_root, &damaged.to_string(), None)
                .is_err()
        );
        assert_eq!(
            session
                .review_artifact_archive(&id, *kind, &backup_root, &raw, Some(&sha))
                .unwrap()
                .status,
            Restored
        );
        let stored = session
            .read_artifact(&id, *kind, &backup_root)
            .unwrap()
            .unwrap();
        assert_eq!(serde_json::from_str::<Value>(&stored).unwrap(), *record);
        assert_eq!(
            session
                .review_artifact_archive(&id, *kind, &backup_root, &raw, Some(&sha))
                .unwrap()
                .status,
            Identical
        );
        let mut changed = record.clone();
        changed["savedAt"] = "2026-12-02T12:34:56.789Z".into();
        let (conflicting, digest) = archive(kind, &changed);
        assert_eq!(
            session
                .review_artifact_archive(&id, *kind, &backup_root, &conflicting, None)
                .unwrap()
                .status,
            Conflict
        );
        assert_eq!(
            session
                .review_artifact_archive(&id, *kind, &backup_root, &conflicting, Some(&digest))
                .unwrap()
                .status,
            Conflict
        );
        assert_eq!(
            session
                .read_artifact(&id, *kind, &backup_root)
                .unwrap()
                .unwrap(),
            stored
        );
    }
    let mut foreign = plan.clone();
    foreign["datasetSha256"] = "0".repeat(64).into();
    let (raw, _) = archive(&SquadPlans, &foreign);
    assert!(
        session
            .review_artifact_archive(&id, SquadPlans, &backup_root, &raw, None)
            .is_err()
    );
    let (raw, _) = archive(&SquadPlans, &plan);
    assert!(
        session
            .review_artifact_archive(&id, TacticalScenarios, &backup_root, &raw, None)
            .is_err()
    );
    assert!(
        session
            .review_artifact_archive("999", SquadPlans, &backup_root, &raw, None)
            .is_err()
    );
    foreign = plan.clone();
    foreign["plans"]["A"]["lockedSlots"]["gk"] = "bad:123".into();
    let (raw, _) = archive(&SquadPlans, &foreign);
    assert!(
        session
            .review_artifact_archive(&id, SquadPlans, &backup_root, &raw, None)
            .is_err()
    );
    for (kind, record) in &records {
        assert!(session.read_artifact(&id, *kind, &root).unwrap().is_none());
        let raw = serde_json::to_string(record).unwrap();
        session
            .write_artifact(&id, *kind, &root, &raw, true)
            .unwrap();
        assert_eq!(
            session.write_artifact(&id, *kind, &root, &raw, true),
            Err(SessionError::StorageConflict)
        );
        let restored = session.read_artifact(&id, *kind, &root).unwrap().unwrap();
        assert_eq!(serde_json::from_str::<Value>(&restored).unwrap(), *record);
        let mut invalid = record.clone();
        invalid["privateCa"] = json!(200);
        assert_eq!(
            session.write_artifact(&id, *kind, &root, &invalid.to_string(), false),
            Err(SessionError::InvalidQuery)
        );
        assert_eq!(
            session.read_artifact(&id, *kind, &root).unwrap().as_deref(),
            Some(restored.as_str())
        );
    }
    let wire = json!({"selection":selection,"squad":session.read_artifact(&id,SquadPlans,&root).unwrap().unwrap(),
        "tactical":session.read_artifact(&id,TacticalScenarios,&root).unwrap().unwrap(),
        "scout":session.read_artifact(&id,ScoutShortlist,&root).unwrap().unwrap()});
    let wire_path = temp.path().join("artifact-wire.json");
    fs::write(&wire_path, wire.to_string()).unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/validate-artifact-ipc.mjs")
            .arg(&wire_path)
            .status()
            .unwrap()
            .success()
    );
    let mut invalid = plan.clone();
    invalid["plans"]["A"]["lockedSlots"]["gk"] = json!(outfield);
    assert_eq!(
        session.write_artifact(&id, SquadPlans, &root, &invalid.to_string(), false),
        Err(SessionError::InvalidQuery)
    );
    let mut invalid = tactical.clone();
    invalid["scenarios"]["A"]["placements"]["possession"]["gk"]["x"] = json!(0);
    assert_eq!(
        session.write_artifact(&id, TacticalScenarios, &root, &invalid.to_string(), false),
        Err(SessionError::InvalidQuery)
    );
    let mut invalid = scout.clone();
    invalid["playerIds"] = json!([gk, gk]);
    assert_eq!(
        session.write_artifact(&id, ScoutShortlist, &root, &invalid.to_string(), false),
        Err(SessionError::InvalidQuery)
    );
    invalid["playerIds"] = json!([format!("{}:99999999", &original[..12])]);
    assert_eq!(
        session.write_artifact(&id, ScoutShortlist, &root, &invalid.to_string(), false),
        Err(SessionError::InvalidQuery)
    );

    let editor = session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        session.read_artifact(&id, SquadPlans, &root),
        Err(SessionError::StaleSelection)
    );
    assert_eq!(
        session.forget_artifact(&id, SquadPlans, &root),
        Err(SessionError::StaleSelection)
    );
    for (kind, record) in &records {
        assert_eq!(
            serde_json::from_str::<Value>(
                &session
                    .read_artifact(&editor, *kind, &root)
                    .unwrap()
                    .unwrap()
            )
            .unwrap(),
            *record
        );
    }
    let club = session
        .page(&editor, EntityKind::Club, 0, 1)
        .unwrap()
        .records[0]
        .uid;
    let club_revision = session
        .set_context(&editor, ReadMode::Realism, Some(club))
        .unwrap()
        .id
        .clone();
    assert!(
        session
            .read_artifact(&club_revision, SquadPlans, &root)
            .unwrap()
            .is_none()
    );
    assert!(
        session
            .read_artifact(&club_revision, TacticalScenarios, &root)
            .unwrap()
            .is_none()
    );
    assert!(
        session
            .read_artifact(&club_revision, ScoutShortlist, &root)
            .unwrap()
            .is_some()
    );
    assert_eq!(
        session.write_artifact(&club_revision, SquadPlans, &root, &plan.to_string(), true),
        Err(SessionError::InvalidQuery)
    );

    // An interrupted temp file is not a published artifact; reopening a session
    // with the same exact save uses the existing records without a browser cache.
    fs::write(root.join(".orphaned-temp"), "partial").unwrap();
    drop(session);
    let mut session = SelectionSession::default();
    let id = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let id = session
        .set_context(&id, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    for (kind, record) in &records {
        assert_eq!(
            serde_json::from_str::<Value>(
                &session.read_artifact(&id, *kind, &root).unwrap().unwrap()
            )
            .unwrap(),
            *record
        );
    }
    let mut updated = plan.clone();
    updated["active"] = json!("A");
    session
        .write_artifact(&id, SquadPlans, &root, &updated.to_string(), false)
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(
            &session
                .read_artifact(&id, SquadPlans, &root)
                .unwrap()
                .unwrap()
        )
        .unwrap(),
        updated
    );
    let corrupt_path = root.join(format!("squad-{digest}.json"));
    fs::write(&corrupt_path, "{broken").unwrap();
    assert_eq!(
        session.read_artifact(&id, SquadPlans, &root),
        Err(SessionError::InvalidQuery)
    );
    assert_eq!(
        session.write_artifact(&id, SquadPlans, &root, &plan.to_string(), false),
        Err(SessionError::InvalidQuery)
    );
    assert_eq!(fs::read_to_string(&corrupt_path).unwrap(), "{broken");
    session.forget_artifact(&id, SquadPlans, &root).unwrap();
    assert!(
        session
            .read_artifact(&id, SquadPlans, &root)
            .unwrap()
            .is_none()
    );
    assert!(
        session
            .read_artifact(&id, TacticalScenarios, &root)
            .unwrap()
            .is_some()
    );
    assert!(root.join(".orphaned-temp").exists());
    let other_path = fixtures.path("13.3.3f359652-compressed.fm");
    let other = session
        .select(open_selected_path(&other_path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    assert!(
        session
            .read_artifact(&other, ScoutShortlist, &root)
            .unwrap()
            .is_none()
    );
    assert_eq!(hash(&fs::read(&path).unwrap()), original);
    assert!(!session.has_pending_drafts());
}

#[test]
fn native_development_library_matches_v1_binding_and_preserves_explicit_revisions() {
    use managerhub_domain::drafts::DraftValue;
    use managerhub_save_session::{DraftAction, DraftEntity, DraftInput};
    let fixtures = fixtures();
    let path = fixtures.path("13.3.3f359652-plain.fm");
    let original = hash(&fs::read(&path).unwrap());
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("artifacts");
    let mut session = SelectionSession::default();
    let id = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let players = session.page(&id, EntityKind::Player, 0, 2).unwrap().records;
    let uid = players[0].uid;
    let other = players[1].uid;
    let empty = session.read_development_library(&id, uid, &root).unwrap();
    assert!(empty.raw.is_none() && empty.token.is_none());
    let source = session.development_source(&id, uid).unwrap();
    let age = json!(session.entity_detail(&id, EntityKind::Player, uid).unwrap())["record"]["calendarAge"].clone();
    let old_passing = source.attributes["passing"] as u8;
    let target = (old_passing + 1).min(20);
    let record = json!({"id":"plan-one","name":"Phương án số 1 ⚽","savedAt":"2026-12-01T12:34:56.789Z",
        "revision":empty.revision,"scenario":{"target":{"position":"MC","roleId":"central-midfielder","duty":"support"},
        "benchmark":16,"overrides":{"passing":target},"locked":[]}});
    let library = |records: Vec<Value>| {
        json!({"schema":"managerhub.development-library.v1","model":"manual-role-what-if-v1",
        "importanceModel":"managerhub-role-importance-v1","scope":empty.scope,"records":records})
    };
    let initial = library(vec![record.clone()]);
    let saved = session
        .write_development_library(&id, uid, &root, &empty.revision, None, &initial.to_string())
        .unwrap();
    let read = session.read_development_library(&id, uid, &root).unwrap();
    assert_eq!(json!(read), json!(saved));
    assert_eq!(
        saved.token.as_deref(),
        Some(hash(saved.raw.as_ref().unwrap().as_bytes()).as_str())
    );
    assert!(
        session
            .read_development_library(&id, other, &root)
            .unwrap()
            .raw
            .is_none()
    );
    assert!(matches!(
        session.read_development_library(&id, i32::MAX, &root),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        session.write_development_library(
            &id,
            other,
            &root,
            &empty.revision,
            None,
            &initial.to_string()
        ),
        Err(SessionError::StaleSelection | SessionError::InvalidQuery)
    ));
    assert!(matches!(
        session.write_development_library(
            &id,
            uid,
            &root,
            &empty.revision,
            None,
            &initial.to_string()
        ),
        Err(SessionError::StorageConflict)
    ));
    let mut renamed = record.clone();
    renamed["name"] = json!("Renamed");
    let renamed_library = library(vec![renamed.clone()]);
    let current = session
        .write_development_library(
            &id,
            uid,
            &root,
            &empty.revision,
            saved.token.as_deref(),
            &renamed_library.to_string(),
        )
        .unwrap();
    assert_ne!(saved.token, current.token);
    assert!(matches!(
        session.write_development_library(
            &id,
            uid,
            &root,
            &empty.revision,
            saved.token.as_deref(),
            &initial.to_string()
        ),
        Err(SessionError::StorageConflict)
    ));
    let mut invalid_records = Vec::new();
    for (key, value) in [
        ("name", json!("\u{0000}invalid")),
        ("name", json!("⚽".repeat(81))),
        ("savedAt", json!("2026-02-30T00:00:00.000Z")),
        ("revision", json!("fake")),
        ("actualCa", json!(200)),
    ] {
        let mut invalid = record.clone();
        invalid[key] = value;
        invalid_records.push(invalid);
    }
    for (key, value) in [
        ("locked", json!(["passing", "passing"])),
        ("locked", json!(["passing"])),
        ("overrides", json!({"passing":0})),
        ("overrides", json!({"hiddenTrait":20})),
        ("benchmark", json!(21)),
        (
            "target",
            json!({"roleId":"unknown","position":"MC","duty":"support"}),
        ),
    ] {
        let mut invalid = record.clone();
        invalid["scenario"][key] = value;
        invalid_records.push(invalid);
    }
    for invalid in invalid_records {
        assert!(matches!(
            session.write_development_library(
                &id,
                uid,
                &root,
                &empty.revision,
                current.token.as_deref(),
                &library(vec![invalid]).to_string()
            ),
            Err(SessionError::InvalidQuery)
        ));
    }
    for invalid in [
        library(vec![record.clone(), record.clone()]),
        library(
            (0..21)
                .map(|i| {
                    let mut r = record.clone();
                    r["id"] = json!(format!("plan-{i}"));
                    r
                })
                .collect(),
        ),
    ] {
        assert!(matches!(
            session.write_development_library(
                &id,
                uid,
                &root,
                &empty.revision,
                current.token.as_deref(),
                &invalid.to_string()
            ),
            Err(SessionError::InvalidQuery)
        ));
    }
    assert!(matches!(
        session.write_development_library(
            &id,
            uid,
            &root,
            &empty.revision,
            current.token.as_deref(),
            &" ".repeat(192_001)
        ),
        Err(SessionError::InvalidQuery)
    ));
    assert_eq!(
        json!(session.read_development_library(&id, uid, &root).unwrap()),
        json!(current)
    );
    assert!(!session.has_pending_drafts());

    let editor = session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.read_development_library(&id, uid, &root),
        Err(SessionError::StaleSelection)
    ));
    let editor_snapshot = session
        .read_development_library(&editor, uid, &root)
        .unwrap();
    assert_eq!(json!(editor_snapshot), json!(current));
    let next = if old_passing == 20 { 19 } else { 20 };
    let preview = session
        .preview_draft(
            &editor,
            vec![DraftInput {
                kind: DraftEntity::Player,
                uid,
                field: "attributes.passing".into(),
                value: DraftValue::Number(next),
            }],
        )
        .unwrap();
    let staged = session
        .apply_draft(&editor, &preview.token)
        .unwrap()
        .id
        .clone();
    let changed = session
        .read_development_library(&staged, uid, &root)
        .unwrap();
    let changed_source = session.development_source(&staged, uid).unwrap();
    assert_eq!(changed.scope, current.scope);
    assert_ne!(changed.revision, current.revision);
    assert_eq!(changed.raw, current.raw);
    assert!(matches!(
        session.write_development_library(
            &staged,
            uid,
            &root,
            &current.revision,
            current.token.as_deref(),
            &initial.to_string()
        ),
        Err(SessionError::StaleSelection)
    ));
    let record_id = renamed["id"].as_str().unwrap();
    let review = session
        .preview_development_rebase(
            &staged,
            uid,
            &root,
            &changed.revision,
            changed.token.as_deref(),
            record_id,
        )
        .unwrap();
    assert!(review.scenario.is_some());
    assert_eq!(review.rows.len(), 1);
    assert_eq!(review.rows[0].key, "passing");
    assert_eq!(review.rows[0].current, Some(next as u8));
    assert_eq!(review.rows[0].previous_target, Some(target));
    assert_eq!(review.rows[0].proposed, Some(target.max(next as u8)));
    assert_eq!(
        review.rows[0].status,
        if i32::from(target) <= next {
            managerhub_save_session::DevelopmentRebaseStatus::Satisfied
        } else {
            managerhub_save_session::DevelopmentRebaseStatus::Retained
        }
    );
    assert_eq!(
        json!(
            session
                .read_development_library(&staged, uid, &root)
                .unwrap()
        ),
        json!(changed)
    );
    assert!(matches!(
        session.preview_development_rebase(&staged, uid, &root, &changed.revision, None, record_id),
        Err(SessionError::StorageConflict)
    ));
    let mut rebased = renamed.clone();
    rebased["id"] = json!("plan-rebased");
    rebased["revision"] = json!(changed.revision);
    rebased["scenario"]["overrides"] = if i32::from(target) <= next {
        json!({})
    } else {
        json!({"passing":target})
    };
    assert_eq!(json!(review.scenario.unwrap()), rebased["scenario"]);
    let both = session
        .write_development_library(
            &staged,
            uid,
            &root,
            &changed.revision,
            changed.token.as_deref(),
            &library(vec![rebased, renamed]).to_string(),
        )
        .unwrap();
    let (archive, exported) = session
        .export_development_archive(
            &staged,
            uid,
            &root,
            &both.revision,
            both.token.as_deref().unwrap(),
        )
        .unwrap();
    assert_eq!(json!(exported), json!(both));
    let wire = json!({"uid":uid,"age":age,"source":source,"current":current,"changedSource":changed_source,"changed":changed,"both":both,"archive":archive});
    let browser_path = temp.path().join("browser-backup.json");
    let wire_path = temp.path().join("development-library-wire.json");
    fs::write(&wire_path, wire.to_string()).unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("tests/native/validate-development-library-ipc.mjs")
            .arg(&wire_path)
            .arg(&browser_path)
            .status()
            .unwrap()
            .success()
    );

    // Real TS output, not a hand-authored copy of the Browser envelope.
    let browser_backup = fs::read_to_string(&browser_path).unwrap();
    let destination = temp.path().join("migration");
    let (reviewed, prior) = session
        .review_development_archive(
            &staged,
            uid,
            &destination,
            &both.revision,
            None,
            &browser_path,
        )
        .unwrap();
    assert_eq!(reviewed.incoming(), both.records().unwrap());
    assert!(prior.raw.is_none());
    assert!(!destination.exists());
    assert_ne!(reviewed.incoming()[1].revision, both.revision);
    // Input changes after review cannot change the frozen import.
    fs::write(&browser_path, "not the reviewed file").unwrap();
    let migrated = session
        .confirm_development_archive(&staged, uid, &destination, reviewed)
        .unwrap();
    assert_eq!(json!(migrated), json!(both));
    fs::write(&browser_path, &browser_backup).unwrap();
    assert!(matches!(
        session.review_development_archive(
            &staged,
            uid,
            &destination,
            &both.revision,
            migrated.token.as_deref(),
            &browser_path
        ),
        Err(SessionError::StorageConflict)
    ));

    let candidate_root = temp.path().join("candidate");
    let bad_path = temp.path().join("invalid.json");
    let mut bad_envelope: Value = serde_json::from_str(&browser_backup).unwrap();
    bad_envelope["sha256"] = json!("0".repeat(64));
    let mut wrong_kind: Value = serde_json::from_str(&browser_backup).unwrap();
    wrong_kind["kind"] = json!("squad_plans");
    let mut wrong_scope: Value = serde_json::from_str(both.raw.as_ref().unwrap()).unwrap();
    wrong_scope["scope"] = json!("0".repeat(64));
    let duplicate_nested = both
        .raw
        .as_ref()
        .unwrap()
        .replace("\"passing\":", "\"passing\":0,\"passing\":");
    assert_ne!(duplicate_nested, *both.raw.as_ref().unwrap());
    for bad in [
        bad_envelope.to_string(),
        wrong_kind.to_string(),
        wrong_scope.to_string(),
        duplicate_nested,
        " ".repeat(384_513),
        archive.replacen("\"kind\":", "\"kind\":\"development_library\",\"kind\":", 1),
        library(vec![]).to_string(),
    ] {
        fs::write(&bad_path, bad).unwrap();
        assert!(
            session
                .review_development_archive(
                    &staged,
                    uid,
                    &candidate_root,
                    &both.revision,
                    None,
                    &bad_path
                )
                .is_err()
        );
        assert!(!candidate_root.exists());
    }
    let other_snapshot = session
        .read_development_library(&staged, other, &candidate_root)
        .unwrap();
    assert!(matches!(
        session.review_development_archive(
            &staged,
            other,
            &candidate_root,
            &other_snapshot.revision,
            None,
            &browser_path
        ),
        Err(SessionError::InvalidQuery)
    ));

    // Legacy raw JSON remains importable; the review cannot be moved to another root.
    fs::write(&bad_path, both.raw.as_ref().unwrap()).unwrap();
    let (raw_review, _) = session
        .review_development_archive(
            &staged,
            uid,
            &candidate_root,
            &both.revision,
            None,
            &bad_path,
        )
        .unwrap();
    assert!(matches!(
        session.confirm_development_archive(&staged, uid, &destination, raw_review),
        Err(SessionError::StaleSelection)
    ));
    let (race_review, _) = session
        .review_development_archive(
            &staged,
            uid,
            &candidate_root,
            &both.revision,
            None,
            &bad_path,
        )
        .unwrap();
    let existing = session
        .write_development_library(
            &staged,
            uid,
            &candidate_root,
            &both.revision,
            None,
            both.raw.as_ref().unwrap(),
        )
        .unwrap();
    assert!(matches!(
        session.confirm_development_archive(&staged, uid, &candidate_root, race_review),
        Err(SessionError::StorageConflict)
    ));
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(candidate_root.join("development.lock"))
        .unwrap();
    lock.try_lock().unwrap();
    assert!(matches!(
        session.write_development_library(
            &staged,
            uid,
            &candidate_root,
            &both.revision,
            existing.token.as_deref(),
            both.raw.as_ref().unwrap()
        ),
        Err(SessionError::StorageConflict)
    ));
    lock.unlock().unwrap();

    // The merge is bounded as a whole and preserves the previous bytes on failure.
    let full = library(
        (0..19)
            .map(|i| {
                let mut record = serde_json::to_value(&both.records().unwrap()[0]).unwrap();
                record["id"] = json!(format!("full-{i}"));
                record
            })
            .collect(),
    );
    let full_snapshot = session
        .write_development_library(
            &staged,
            uid,
            &candidate_root,
            &both.revision,
            existing.token.as_deref(),
            &full.to_string(),
        )
        .unwrap();
    assert!(matches!(
        session.review_development_archive(
            &staged,
            uid,
            &candidate_root,
            &both.revision,
            full_snapshot.token.as_deref(),
            &bad_path
        ),
        Err(SessionError::StorageLimit)
    ));
    assert_eq!(
        json!(
            session
                .read_development_library(&staged, uid, &candidate_root)
                .unwrap()
        ),
        json!(full_snapshot)
    );
    // Non-conflicting merge retains existing rows and incoming revision/identity.
    let merge_root = temp.path().join("merge");
    let solo = library(vec![full["records"][0].clone()]);
    let solo_snapshot = session
        .write_development_library(
            &staged,
            uid,
            &merge_root,
            &both.revision,
            None,
            &solo.to_string(),
        )
        .unwrap();
    let (merge_review, _) = session
        .review_development_archive(
            &staged,
            uid,
            &merge_root,
            &both.revision,
            solo_snapshot.token.as_deref(),
            &bad_path,
        )
        .unwrap();
    let merged = session
        .confirm_development_archive(&staged, uid, &merge_root, merge_review)
        .unwrap();
    assert_eq!(
        merged.records().unwrap(),
        [both.records().unwrap(), solo_snapshot.records().unwrap()].concat()
    );

    let (stale_review, _) = session
        .review_development_archive(
            &staged,
            uid,
            &temp.path().join("stale"),
            &both.revision,
            None,
            &bad_path,
        )
        .unwrap();
    let undone = session
        .draft_action(&staged, DraftAction::Undo)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        session.confirm_development_archive(&undone, uid, &temp.path().join("stale"), stale_review),
        Err(SessionError::StaleSelection)
    ));
    assert_eq!(
        session
            .read_development_library(&undone, uid, &root)
            .unwrap()
            .revision,
        empty.revision
    );
    assert_eq!(
        session
            .selected()
            .unwrap()
            .draft
            .as_ref()
            .unwrap()
            .changed_fields,
        0
    );
    drop(session);
    let mut session = SelectionSession::default();
    let reopened = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let persisted = session
        .read_development_library(&reopened, uid, &root)
        .unwrap();
    assert_eq!(persisted.raw, both.raw);
    assert_eq!(persisted.revision, empty.revision);
    let corrupt = root.join(format!("development-{}.json", persisted.scope));
    fs::write(&corrupt, "broken").unwrap();
    assert!(matches!(
        session.read_development_library(&reopened, uid, &root),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        session.write_development_library(
            &reopened,
            uid,
            &root,
            &empty.revision,
            persisted.token.as_deref(),
            &initial.to_string()
        ),
        Err(SessionError::InvalidQuery)
    ));
    assert_eq!(fs::read_to_string(corrupt).unwrap(), "broken");
    assert_eq!(hash(&fs::read(path).unwrap()), original);
}

#[test]
fn native_workbench_is_source_plan_revision_and_token_bound() {
    use managerhub_domain::drafts::DraftValue;
    use managerhub_save_session::{
        DraftAction, DraftEntity, DraftInput, WorkbenchChange, WorkbenchRequest,
    };
    let fixtures = fixtures();
    let path = fixtures.path("matchday-boundaries.fm");
    let original = hash(&fs::read(&path).unwrap());
    let mut session = SelectionSession::default();
    let initial = session
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let id = session
        .set_context(&initial, ReadMode::Realism, Some(9030))
        .unwrap()
        .id
        .clone();
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("artifacts-v1");
    let plan = json!({"formation":"4-3-3","lockedSlots":{"gk":format!("{}:50000",&original[..12])},"excludedPlayerIds":[]});
    let request = |kind: &str, active: &str| -> WorkbenchRequest {
        serde_json::from_value(json!({"kind":kind,"plan":plan,"active":active})).unwrap()
    };
    let read = |session: &SelectionSession, id: &str, request: &WorkbenchRequest| {
        json!(session.read_workbench(id, request, &root).unwrap())
    };
    let rev = |v: &Value| v["revision"].as_str().unwrap().to_owned();
    let token = |v: &Value| v["token"].as_str().map(str::to_owned);
    let save = |session: &SelectionSession,
                id: &str,
                request: &WorkbenchRequest,
                previous: &Value,
                record_id: &str,
                value: Value| {
        session.change_workbench(
            id,
            request,
            &root,
            &rev(previous),
            token(previous).as_deref(),
            WorkbenchChange::Save {
                record_id: record_id.into(),
                saved_at: "2026-12-03T00:00:00.000Z".into(),
                value,
            },
        )
    };
    let a = request("contingency", "A");
    let base = read(&session, &id, &a);
    assert!(!root.exists());
    assert_eq!(base["raw"], Value::Null);
    assert_eq!(base["starterIds"].as_array().unwrap().len(), 11);
    assert_eq!(base["lineup"].as_object().unwrap().len(), 11);
    let starter = base["starterIds"][0].clone();
    let leader = base["leaderIds"][0].as_str().unwrap_or("");
    let values = [
        (
            "contingency",
            json!({"absentIds":[starter],"strategy":"reorganize"}),
        ),
        ("leadership", json!({"captainId":leader,"viceId":""})),
        ("training", json!(17)),
        (
            "continuity",
            json!({"years":3,"maxAge":34,"maximumWeeklyWageGbp":100000,"minimumAverageFit":70}),
        ),
        (
            "review",
            json!({"opponent":"Harbor City","matchDate":"2013-02-03","goalsFor":1,"goalsAgainst":0,"shotsFor":null,"shotsAgainst":null,"possession":null,"intention":"","observation":"đánh giá","nextAdjustment":""}),
        ),
    ];
    for (kind, value) in &values {
        let req = request(kind, "A");
        let before = read(&session, &id, &req);
        assert_eq!(before["scope"], base["scope"]);
        let stored = json!(save(&session, &id, &req, &before, "first", value.clone()).unwrap());
        let raw = stored["raw"].as_str().unwrap();
        assert_eq!(stored["token"], hash(raw.as_bytes()));
        assert_eq!(
            serde_json::from_str::<Value>(raw).unwrap()["records"][0]["value"],
            *value
        );
        assert_eq!(read(&session, &id, &req), stored);

        // Portable backup: exact bytes and scheme, add-only CAS, no source mutation.
        let schema = "managerhub.football-workbench-archive.v1";
        let make_archive = |raw: &str, storage: &str| {
            json!({"schema":schema,"storage":storage,"kind":kind,"raw":raw,
                "sha256":hash(&serde_json::to_vec(&json!([schema,storage,kind,raw])).unwrap())})
            .to_string()
        };
        let backup = tempfile::tempdir().unwrap();
        let backup_root = backup.path().join("artifacts-v1");
        let import = |archive: String, previous: &Value| {
            session.change_workbench(
                &id,
                &req,
                &backup_root,
                &rev(previous),
                token(previous).as_deref(),
                WorkbenchChange::Import { archive },
            )
        };
        let empty = json!(session.read_workbench(&id, &req, &backup_root).unwrap());
        assert!(matches!(
            import(make_archive(raw, "browser"), &empty),
            Err(SessionError::InvalidQuery)
        ));
        let mut corrupted: Value = serde_json::from_str(&make_archive(raw, "native")).unwrap();
        corrupted["sha256"] = json!("0".repeat(64));
        assert!(matches!(
            import(corrupted.to_string(), &empty),
            Err(SessionError::InvalidQuery)
        ));
        let mut foreign: Value = serde_json::from_str(raw).unwrap();
        foreign["scope"] = json!("a".repeat(64));
        assert!(matches!(
            import(make_archive(&foreign.to_string(), "native"), &empty),
            Err(SessionError::InvalidQuery)
        ));
        let archive = make_archive(raw, "native");
        let restored = json!(import(archive.clone(), &empty).unwrap());
        assert_eq!(restored, stored);
        assert_eq!(json!(import(archive.clone(), &restored).unwrap()), restored);
        assert!(matches!(
            import(archive, &empty),
            Err(SessionError::StorageConflict)
        ));
        let mut conflict: Value = serde_json::from_str(raw).unwrap();
        conflict["records"][0]["savedAt"] = json!("2026-12-02T00:00:00.000Z");
        assert!(matches!(
            import(make_archive(&conflict.to_string(), "native"), &restored),
            Err(SessionError::StorageConflict)
        ));
        assert_eq!(
            json!(session.read_workbench(&id, &req, &backup_root).unwrap()),
            restored
        );
        assert!(matches!(
            save(&session, &id, &req, &before, "stale-token", value.clone()),
            Err(SessionError::StorageConflict)
        ));
        let b = read(&session, &id, &request(kind, "B"));
        assert_ne!(b["scope"], stored["scope"]);
        assert_eq!(b["raw"], Value::Null);
    }
    let training = request("training", "A");
    let mut stored = read(&session, &id, &training);
    for bad in [json!(0), json!(21), json!({"benchmark":15})] {
        assert!(matches!(
            save(&session, &id, &training, &stored, "bad", bad),
            Err(SessionError::InvalidQuery)
        ));
    }
    assert_eq!(read(&session, &id, &training), stored);
    for n in 2..=12 {
        stored = json!(
            save(
                &session,
                &id,
                &training,
                &stored,
                &format!("record-{n}"),
                json!(n)
            )
            .unwrap()
        );
    }
    assert!(matches!(
        save(&session, &id, &training, &stored, "overflow", json!(10)),
        Err(SessionError::StorageLimit)
    ));
    let mut excess: Value = serde_json::from_str(stored["raw"].as_str().unwrap()).unwrap();
    excess["records"] = json!([{"id":"extra","savedAt":"2026-12-03T00:00:00.000Z","revision":rev(&stored),"value":10}]);
    let excess = excess.to_string();
    let schema = "managerhub.football-workbench-archive.v1";
    let archive = json!({"schema":schema,"storage":"native","kind":"training","raw":excess,
        "sha256":hash(&serde_json::to_vec(&json!([schema,"native","training",excess])).unwrap())})
    .to_string();
    assert!(matches!(
        session.change_workbench(
            &id,
            &training,
            &root,
            &rev(&stored),
            token(&stored).as_deref(),
            WorkbenchChange::Import { archive }
        ),
        Err(SessionError::StorageLimit)
    ));
    assert_eq!(read(&session, &id, &training), stored);
    let contingency = read(&session, &id, &a);
    assert!(matches!(
        save(
            &session,
            &id,
            &a,
            &contingency,
            "foreign",
            json!({"absentIds":["other:42"],"strategy":"reorganize"})
        ),
        Err(SessionError::InvalidQuery)
    ));
    let editor = session
        .set_context(&id, ReadMode::Editor, Some(9030))
        .unwrap()
        .id
        .clone();
    assert_eq!(read(&session, &editor, &a)["revision"], base["revision"]);
    let staged = session
        .preview_draft(
            &editor,
            vec![DraftInput {
                kind: DraftEntity::Player,
                uid: 50000,
                field: "attributes.leadership".into(),
                value: DraftValue::Number(1),
            }],
        )
        .unwrap();
    let edited = session
        .apply_draft(&editor, &staged.token)
        .unwrap()
        .id
        .clone();
    let changed = read(&session, &edited, &a);
    assert_ne!(changed["revision"], base["revision"]);
    assert_eq!(changed["raw"], contingency["raw"]);
    let historical = tempfile::tempdir().unwrap();
    let historical_root = historical.path().join("artifacts-v1");
    let raw = contingency["raw"].as_str().unwrap();
    let schema = "managerhub.football-workbench-archive.v1";
    let archive = json!({"schema":schema,"storage":"native","kind":"contingency","raw":raw,
        "sha256":hash(&serde_json::to_vec(&json!([schema,"native","contingency",raw])).unwrap())})
    .to_string();
    let imported = json!(
        session
            .change_workbench(
                &edited,
                &a,
                &historical_root,
                &rev(&changed),
                None,
                WorkbenchChange::Import { archive }
            )
            .unwrap()
    );
    assert_eq!(imported["revision"], changed["revision"]);
    assert_eq!(imported["raw"], contingency["raw"]);
    assert!(matches!(
        save(
            &session,
            &edited,
            &a,
            &contingency,
            "old-revision",
            values[0].1.clone()
        ),
        Err(SessionError::StorageConflict)
    ));
    let undone = session
        .draft_action(&edited, DraftAction::Undo)
        .unwrap()
        .id
        .clone();
    assert_eq!(read(&session, &undone, &a)["revision"], base["revision"]);
    let private = session
        .preview_draft(
            &undone,
            vec![DraftInput {
                kind: DraftEntity::Player,
                uid: 50000,
                field: "actualCa".into(),
                value: DraftValue::Number(131),
            }],
        )
        .unwrap();
    let private_id = session
        .apply_draft(&undone, &private.token)
        .unwrap()
        .id
        .clone();
    assert_eq!(
        read(&session, &private_id, &a)["revision"],
        base["revision"]
    );
    assert_eq!(read(&session, &private_id, &a)["raw"], contingency["raw"]);
    let mut restarted = SelectionSession::default();
    let new = restarted
        .select(open_selected_path(&path, &AtomicBool::new(false)).unwrap())
        .unwrap()
        .id
        .clone();
    let new = restarted
        .set_context(&new, ReadMode::Realism, Some(9030))
        .unwrap()
        .id
        .clone();
    let previous = read(&restarted, &new, &training);
    assert_eq!(previous["raw"], stored["raw"]);
    let removed = json!(
        restarted
            .change_workbench(
                &new,
                &training,
                &root,
                &rev(&previous),
                token(&previous).as_deref(),
                WorkbenchChange::Remove {
                    record_id: "first".into()
                }
            )
            .unwrap()
    );
    assert_eq!(
        serde_json::from_str::<Value>(removed["raw"].as_str().unwrap()).unwrap()["records"]
            .as_array()
            .unwrap()
            .len(),
        11
    );
    let damaged = root.join(format!(
        "workbench-{}-training.json",
        previous["scope"].as_str().unwrap()
    ));
    fs::write(&damaged, b"damaged").unwrap();
    assert!(restarted.read_workbench(&new, &training, &root).is_err());
    assert!(save(&restarted, &new, &training, &removed, "new", json!(9)).is_err());
    assert_eq!(fs::read(&damaged).unwrap(), b"damaged");
    let other = restarted
        .set_context(&new, ReadMode::Realism, Some(9029))
        .unwrap()
        .id
        .clone();
    let other_request: WorkbenchRequest = serde_json::from_value(json!({
        "kind":"training","active":"A","plan":{"formation":"4-3-3","lockedSlots":{},"excludedPlayerIds":[]}
    })).unwrap();
    let other_snapshot = read(&restarted, &other, &other_request);
    assert_ne!(other_snapshot["scope"], base["scope"]);
    assert_eq!(other_snapshot["raw"], Value::Null);
    let all = restarted
        .set_context(&other, ReadMode::Realism, None)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        restarted.read_workbench(&all, &a, &root),
        Err(SessionError::InvalidQuery)
    ));
    assert_eq!(hash(&fs::read(path).unwrap()), original);
}
