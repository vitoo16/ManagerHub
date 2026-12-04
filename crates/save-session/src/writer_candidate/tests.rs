use super::admission::verify_finishing_pair;
use super::*;
use std::io::{Cursor, Error, ErrorKind, Seek, SeekFrom};
use std::sync::atomic::Ordering;

pub(super) const OLD: &[u8] = b"synthetic transaction source, not FM data";
pub(super) const NEW: &[u8] = b"synthetic transaction target, not FM data";

fn unchanged(fixture: &Fixture) {
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), OLD);
}

fn validate_pair(source: &mut File, candidate: &mut File, _: &AtomicBool) -> Result<()> {
    let mut original = Vec::new();
    let mut modified = Vec::new();
    source.read_to_end(&mut original)?;
    candidate.read_to_end(&mut modified)?;
    if original == OLD && modified == NEW {
        Ok(())
    } else {
        Err(SessionError::InvalidQuery)
    }
}

fn setup() -> (Fixture, Stamp) {
    let cancel = AtomicBool::new(false);
    let fixture = Fixture::new(OLD, &cancel).unwrap();
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    (fixture, opened)
}

pub(super) fn ready<'a>(
    fixture: &'a Fixture,
    opened: &Stamp,
    cancel: &AtomicBool,
) -> Prepared<'a, impl Fn(&mut File, &mut File, &AtomicBool) -> Result<()>> {
    fixture.prepare(opened, NEW, validate_pair, cancel).unwrap()
}

#[test]
fn explicit_commit_verifies_backup_and_restore_retains_evidence() {
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    let prepared = ready(&fixture, &opened, &cancel);
    unchanged(&fixture);
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::Prepared
    );
    assert!(!fixture.path(BACKUP).exists());
    let installed = prepared.commit(&cancel, |_| Ok(())).unwrap();
    assert_eq!(installed.state(), Recovery::ReplacementBytesMatch);
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
    assert!(!fixture.path(CANDIDATE).exists());
    let restored = fixture.restore(&installed, &cancel).unwrap();
    assert_eq!(restored.state(), Recovery::OriginalPreserved);
    unchanged(&fixture);
    assert_eq!(restored.backup, installed.backup);
    assert!(fixture.path(JOURNAL).exists());
    assert_eq!(
        fixture.restore(&installed, &cancel),
        Err(SessionError::StorageConflict)
    );
}

#[test]
fn interrupted_commit_inspects_durable_state_without_automatic_mutation() {
    for (cut, state) in [
        (Cut::IntentDurable, Recovery::Prepared),
        (Cut::BackupDurable, Recovery::BackupReady),
        (Cut::Replaced, Recovery::ReplacementBytesMatch),
        (Cut::Verified, Recovery::ReplacementBytesMatch),
    ] {
        let cancel = AtomicBool::new(false);
        let (fixture, opened) = setup();
        let result = ready(&fixture, &opened, &cancel).commit(&cancel, |stage| {
            if stage == cut {
                Err(SessionError::Io)
            } else {
                Ok(())
            }
        });
        assert_eq!(result, Err(SessionError::Io));
        let observed = fixture.inspect(&cancel).unwrap();
        assert_eq!(observed.state(), state);
        match state {
            Recovery::Prepared | Recovery::BackupReady => unchanged(&fixture),
            Recovery::ReplacementBytesMatch => {
                assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
                assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
                fixture.restore(&observed, &cancel).unwrap();
                unchanged(&fixture);
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn refuses_noop_unsupported_validation_and_cancel_before_journal() {
    let (fixture, opened) = setup();
    let cancel = AtomicBool::new(false);
    assert!(matches!(
        fixture.prepare(&opened, OLD, validate_pair, &cancel),
        Err(SessionError::InvalidQuery)
    ));
    assert!(matches!(
        fixture.prepare(&opened, &b"wrong bytes"[..], validate_pair, &cancel),
        Err(SessionError::InvalidQuery)
    ));
    cancel.store(true, Ordering::Relaxed);
    assert!(matches!(
        fixture.prepare(&opened, NEW, validate_pair, &cancel),
        Err(SessionError::Cancelled)
    ));
    cancel.store(false, Ordering::Relaxed);
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::Unprepared
    );
    unchanged(&fixture);
    assert!(!fixture.path(JOURNAL).exists());
    assert!(!fixture.path(BACKUP).exists());
}

#[test]
fn stale_source_and_replaced_identity_fail_closed_before_backup() {
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    let prepared = ready(&fixture, &opened, &cancel);
    // A byte-identical replacement is still a different file identity.
    let temp = stage(&fixture.root, OLD, &cancel).unwrap();
    temp.persist(fixture.path(SOURCE)).unwrap();
    assert_eq!(
        prepared.commit(&cancel, |_| Ok(())),
        Err(SessionError::SourceChanged)
    );
    unchanged(&fixture);
    assert!(!fixture.path(BACKUP).exists());
}

#[test]
fn source_changed_after_backup_never_overwritten_and_backup_is_kept() {
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    let result = ready(&fixture, &opened, &cancel).commit(&cancel, |cut| {
        if cut == Cut::BackupDurable {
            fs::write(fixture.path(SOURCE), b"external change")?;
        }
        Ok(())
    });
    assert_eq!(result, Err(SessionError::SourceChanged));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), b"external change");
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
    let observed = fixture.inspect(&cancel).unwrap();
    assert_eq!(observed.state(), Recovery::Conflict);
    assert_eq!(
        fixture.restore(&observed, &cancel),
        Err(SessionError::StorageConflict)
    );
}

#[test]
fn cancellation_after_backup_keeps_original_and_no_unverified_success() {
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    assert_eq!(
        ready(&fixture, &opened, &cancel).commit(&cancel, |cut| {
            if cut == Cut::BackupDurable {
                cancel.store(true, Ordering::Relaxed);
            }
            Ok(())
        }),
        Err(SessionError::Cancelled)
    );
    cancel.store(false, Ordering::Relaxed);
    unchanged(&fixture);
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::BackupReady
    );
}

#[test]
fn corrupt_candidate_backup_and_journal_never_restore_or_replace() {
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    let prepared = ready(&fixture, &opened, &cancel);
    fs::write(fixture.path(CANDIDATE), b"bad candidate").unwrap();
    assert_eq!(
        prepared.commit(&cancel, |_| Ok(())),
        Err(SessionError::SourceChanged)
    );
    unchanged(&fixture);
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::Conflict
    );

    let (fixture, opened) = setup();
    let installed = ready(&fixture, &opened, &cancel)
        .commit(&cancel, |_| Ok(()))
        .unwrap();
    fs::write(fixture.path(BACKUP), b"bad backup").unwrap();
    assert_eq!(
        fixture.restore(&installed, &cancel),
        Err(SessionError::StorageConflict)
    );
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::Conflict
    );
    fs::write(fixture.path(JOURNAL), b"{\"version\":1}").unwrap();
    assert_eq!(fixture.inspect(&cancel), Err(SessionError::InvalidQuery));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
}

#[test]
fn missing_source_restore_is_add_only_and_rechecks_confirmation() {
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    ready(&fixture, &opened, &cancel)
        .commit(&cancel, |_| Ok(()))
        .unwrap();
    fs::remove_file(fixture.path(SOURCE)).unwrap();
    let missing = fixture.inspect(&cancel).unwrap();
    assert_eq!(missing.state(), Recovery::RestoreAvailable);
    fs::write(fixture.path(SOURCE), b"new external file").unwrap();
    assert_eq!(
        fixture.restore(&missing, &cancel),
        Err(SessionError::StorageConflict)
    );
    assert_eq!(
        fs::read(fixture.path(SOURCE)).unwrap(),
        b"new external file"
    );
    fs::remove_file(fixture.path(SOURCE)).unwrap();
    let missing = fixture.inspect(&cancel).unwrap();
    assert_eq!(
        fixture.restore(&missing, &cancel).unwrap().state(),
        Recovery::OriginalPreserved
    );
    unchanged(&fixture);
}

#[test]
fn unjournaled_candidate_and_preexisting_backup_are_not_clobbered() {
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    fs::write(fixture.path(CANDIDATE), NEW).unwrap();
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::UnjournaledStage
    );
    assert!(matches!(
        fixture.prepare(&opened, NEW, validate_pair, &cancel),
        Err(SessionError::SourceChanged)
    ));
    fs::remove_file(fixture.path(CANDIDATE)).unwrap();
    let prepared = ready(&fixture, &opened, &cancel);
    fs::write(fixture.path(BACKUP), b"existing backup").unwrap();
    assert_eq!(
        prepared.commit(&cancel, |_| Ok(())),
        Err(SessionError::SourceChanged)
    );
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), b"existing backup");
    unchanged(&fixture);
}

#[test]
fn competing_lock_rejects_mutation() {
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    let prepared = ready(&fixture, &opened, &cancel);
    let guard = fixture.lock().unwrap();
    assert_eq!(
        prepared.commit(&cancel, |_| Ok(())),
        Err(SessionError::StorageConflict)
    );
    drop(guard);
    unchanged(&fixture);
}

#[test]
fn failed_stream_does_not_publish_partial_candidate() {
    struct Broken(bool);
    impl Read for Broken {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            if self.0 {
                return Err(Error::new(
                    ErrorKind::StorageFull,
                    "injected staging failure",
                ));
            }
            self.0 = true;
            buf[..4].copy_from_slice(b"part");
            Ok(4)
        }
    }
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    assert!(matches!(
        fixture.prepare(&opened, Broken(false), validate_pair, &cancel),
        Err(SessionError::Io)
    ));
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::Unprepared
    );
    unchanged(&fixture);
}

#[cfg(unix)]
#[test]
fn symlink_and_same_file_alias_are_rejected() {
    use std::os::unix::fs::symlink;
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    let outside = tempfile::tempdir().unwrap();
    let other = outside.path().join("other.fm");
    fs::write(&other, b"external fixture").unwrap();
    symlink(&other, fixture.path(CANDIDATE)).unwrap();
    assert!(matches!(
        fixture.prepare(&opened, NEW, validate_pair, &cancel),
        Err(SessionError::InvalidPath)
    ));
    assert_eq!(fs::read(&other).unwrap(), b"external fixture");
    fs::remove_file(fixture.path(CANDIDATE)).unwrap();
    let prepared = ready(&fixture, &opened, &cancel);
    fs::hard_link(fixture.path(SOURCE), fixture.path(BACKUP)).unwrap();
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::Conflict
    );
    assert_eq!(
        prepared.commit(&cancel, |_| Ok(())),
        Err(SessionError::SourceChanged)
    );
    unchanged(&fixture);
}

#[test]
fn post_replace_semantic_failure_keeps_recoverable_backup() {
    use std::cell::Cell;
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    let calls = Cell::new(0);
    let prepared = fixture
        .prepare(
            &opened,
            NEW,
            |source, candidate, cancel| {
                calls.set(calls.get() + 1);
                if calls.get() == 1 {
                    validate_pair(source, candidate, cancel)
                } else {
                    Err(SessionError::InvalidQuery)
                }
            },
            &cancel,
        )
        .unwrap();
    assert_eq!(
        prepared.commit(&cancel, |_| Ok(())),
        Err(SessionError::InvalidQuery)
    );
    let observed = fixture.inspect(&cancel).unwrap();
    // Disk bytes are known; this is not a semantic-success receipt.
    assert_eq!(observed.state(), Recovery::ReplacementBytesMatch);
    fixture.restore(&observed, &cancel).unwrap();
    unchanged(&fixture);
}

#[test]
fn streaming_fixture_roundtrip_keeps_full_content() {
    let cancel = AtomicBool::new(false);
    let bytes = vec![0x55; 2 * 1024 * 1024 + 17];
    let mut candidate = bytes.clone();
    *candidate.last_mut().unwrap() = 0x77;
    let fixture = Fixture::new(Cursor::new(&bytes), &cancel).unwrap();
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    let verified = fixture
        .prepare(
            &opened,
            Cursor::new(&candidate),
            |a, b, _| {
                assert_eq!(a.metadata()?.len(), b.metadata()?.len());
                a.seek(SeekFrom::End(-1))?;
                b.seek(SeekFrom::End(-1))?;
                let mut old = [0];
                let mut new = [0];
                a.read_exact(&mut old)?;
                b.read_exact(&mut new)?;
                assert_eq!((old, new), ([0x55], [0x77]));
                Ok(())
            },
            &cancel,
        )
        .unwrap()
        .commit(&cancel, |_| Ok(()))
        .unwrap();
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), candidate);
    fixture.restore(&verified, &cancel).unwrap();
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), bytes);
}

/// Independent Rust structural/HMAC/semantic readback of the existing experimental
/// TypeScript writer's synthetic output. No offsets or proprietary keys in the kernel.
#[test]
fn synthetic_afe_candidate_roundtrip_with_independent_rust_reparse() {
    use managerhub_fm_save::{
        Archive, DecodeError, MAX_GAME_DB_BYTES,
        candidate::{FinishingEdit, encode_finishing_fixture},
        parse_game_db_index,
    };
    use std::process::Command;

    let oracle = tempfile::tempdir().unwrap();
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("--experimental-transform-types")
            .arg("tests/native/generate-writer-transaction-fixtures.mjs")
            .arg(oracle.path())
            .status()
            .unwrap()
            .success()
    );
    let key: [u8; 32] = fs::read(oracle.path().join("synthetic-key.bin"))
        .unwrap()
        .try_into()
        .unwrap();
    let cancel = AtomicBool::new(false);
    let verify = |before: &mut File, after: &mut File, verify_cancel: &AtomicBool| {
        verify_finishing_pair(before, after, verify_cancel, &key, 10011, None, 20)
    };
    for (prefix, candidate, expected) in [
        ("summaryless", "plain-candidate", SessionError::InvalidQuery),
        ("wrong-build", "plain-candidate", SessionError::InvalidQuery),
        (
            "wrong-key-source",
            "wrong-key-candidate",
            SessionError::Decode(managerhub_fm_save::DecodeError::TamperedChecksum),
        ),
    ] {
        let source = oracle.path().join(format!("{prefix}.fm"));
        let fixture = Fixture::new(File::open(&source).unwrap(), &cancel).unwrap();
        let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
        assert!(matches!(
            fixture.prepare(&opened, File::open(oracle.path().join(format!("{candidate}.fm"))).unwrap(), verify, &cancel),
            Err(err) if err == expected
        ));
        assert_eq!(
            fixture.inspect(&cancel).unwrap().state(),
            Recovery::Unprepared
        );
        assert_eq!(required(&fixture.path(SOURCE), &cancel).unwrap(), opened);
    }
    for prefix in ["plain", "compressed", "plain-nested", "compressed-nested"] {
        let source_path = oracle.path().join(format!("{prefix}-source.fm"));
        let source_bytes = fs::read(&source_path).unwrap();
        let fixture = Fixture::new(File::open(&source_path).unwrap(), &cancel).unwrap();
        let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
        assert!(matches!(
            fixture.prepare(
                &opened,
                File::open(oracle.path().join(format!("{prefix}-unrelated.fm"))).unwrap(),
                verify,
                &cancel
            ),
            Err(SessionError::InvalidQuery)
        ));
        assert_eq!(
            fixture.inspect(&cancel).unwrap().state(),
            Recovery::Unprepared
        );
        let candidate_path = oracle.path().join(format!("{prefix}-candidate.fm"));
        let installed = fixture
            .prepare(
                &opened,
                File::open(&candidate_path).unwrap(),
                verify,
                &cancel,
            )
            .unwrap()
            .commit(&cancel, |_| Ok(()))
            .unwrap();
        assert_eq!(
            fs::read(fixture.path(SOURCE)).unwrap(),
            fs::read(candidate_path).unwrap()
        );
        assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), source_bytes);
        fixture.restore(&installed, &cancel).unwrap();
        assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), source_bytes);
        assert_eq!(fs::read(&source_path).unwrap(), source_bytes);

        // Rust produces the candidate independently; no TS-generated patch bytes are inputs.
        let mut input = Cursor::new(&source_bytes);
        let archive = Archive::read(&mut input, source_bytes.len() as u64).unwrap();
        let db = archive
            .read_member(&mut input, "game_db.dat", MAX_GAME_DB_BYTES)
            .unwrap()
            .unwrap();
        let index = parse_game_db_index(&db, Some(&key), &cancel).unwrap();
        let expected = index.public_player_attributes(10011).unwrap()["finishing"];
        let edit = FinishingEdit {
            uid: 10011,
            expected,
            value: 20,
        };
        let envelope: [u8; 32] = fs::read(oracle.path().join(format!("{prefix}-envelope.bin")))
            .unwrap()
            .try_into()
            .unwrap();
        let native =
            encode_finishing_fixture(&source_bytes, &key, edit, envelope, &cancel).unwrap();
        fs::write(oracle.path().join(format!("{prefix}-native.fm")), &native).unwrap();
        let fixture = Fixture::new(source_bytes.as_slice(), &cancel).unwrap();
        let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
        let installed = fixture
            .prepare(&opened, native.as_slice(), verify, &cancel)
            .unwrap()
            .commit(&cancel, |_| Ok(()))
            .unwrap();
        assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), native);
        assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), source_bytes);
        fixture.restore(&installed, &cancel).unwrap();
        assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), source_bytes);
        assert_eq!(fs::read(&source_path).unwrap(), source_bytes);

        // Boundary and stale preview checks fail before producing any candidate.
        for bad in [
            FinishingEdit { uid: -1, ..edit },
            FinishingEdit {
                expected: 20,
                ..edit
            },
            FinishingEdit {
                expected: if expected == 1 { 2 } else { 1 },
                ..edit
            },
            FinishingEdit { value: 0, ..edit },
            FinishingEdit { value: 21, ..edit },
            FinishingEdit {
                value: expected,
                ..edit
            },
        ] {
            assert_eq!(
                encode_finishing_fixture(&source_bytes, &key, bad, envelope, &cancel),
                Err(DecodeError::CorruptDatabase)
            );
        }
        let old_db = archive
            .members()
            .iter()
            .find(|m| m.path == "game_db.dat")
            .unwrap();
        let offset = 18 + old_db.offset as usize;
        let old_envelope = source_bytes[offset + 8..offset + 40].try_into().unwrap();
        assert_eq!(
            encode_finishing_fixture(&source_bytes, &key, edit, old_envelope, &cancel),
            Err(DecodeError::CorruptMember)
        );
        assert_eq!(
            encode_finishing_fixture(&source_bytes, &[0; 32], edit, envelope, &cancel),
            Err(DecodeError::TamperedChecksum)
        );
        assert!(
            encode_finishing_fixture(
                &source_bytes[..source_bytes.len() - 1],
                &key,
                edit,
                envelope,
                &cancel
            )
            .is_err()
        );
        let mut corrupt = source_bytes.clone();
        corrupt[offset + 40] ^= 1;
        assert!(encode_finishing_fixture(&corrupt, &key, edit, envelope, &cancel).is_err());
        let stopped = AtomicBool::new(true);
        assert_eq!(
            encode_finishing_fixture(&source_bytes, &key, edit, envelope, &stopped),
            Err(DecodeError::Cancelled)
        );
    }

    let edit = FinishingEdit {
        uid: 10011,
        expected: 1,
        value: 20,
    };
    for (name, error) in [
        ("summaryless", DecodeError::CorruptMember),
        ("wrong-build", DecodeError::UnsupportedDbVersion),
        ("wrong-version", DecodeError::UnsupportedDbVersion),
        ("wrong-key-source", DecodeError::TamperedChecksum),
    ] {
        let bytes = fs::read(oracle.path().join(format!("{name}.fm"))).unwrap();
        assert_eq!(
            encode_finishing_fixture(&bytes, &key, edit, [0x42; 32], &cancel),
            Err(error),
            "{name}"
        );
    }
    assert_eq!(
        encode_finishing_fixture(
            &vec![0; 8 * 1024 * 1024 + 1],
            &key,
            edit,
            [0x42; 32],
            &cancel
        ),
        Err(DecodeError::SizeLimitExceeded)
    );
    assert!(
        Command::new("node")
            .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
            .arg("--experimental-transform-types")
            .arg("tests/native/verify-native-candidate-fixtures.mjs")
            .arg(oracle.path())
            .status()
            .unwrap()
            .success()
    );
}

#[test]
fn staging_limit_refuses_oversized_stream_without_publication() {
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    let too_large = std::io::repeat(0).take(MAX_SAVE_BYTES + 1);
    assert!(matches!(
        fixture.prepare(&opened, too_large, validate_pair, &cancel),
        Err(SessionError::StorageLimit)
    ));
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::Unprepared
    );
    unchanged(&fixture);
}

#[test]
fn abrupt_child_exit_recovers_from_disk_without_live_preview() {
    const PARENT_ENV: &str = "MANAGERHUB_D4_TEST_PARENT";
    const CUT_ENV: &str = "MANAGERHUB_D4_TEST_CUT";
    const EXIT_CODE: i32 = 77;
    let cancel = AtomicBool::new(false);

    use super::startup::{Block, Workspace};

    // The subprocess creates a NEW private random subdirectory, never attaches to an
    // existing career. exit() bypasses destructors, including TempDir and lock cleanup.
    if let Some(parent) = std::env::var_os(PARENT_ENV) {
        let cut = std::env::var(CUT_ENV).unwrap();
        let fixture = Workspace::new_fixture(Path::new(&parent), OLD, &cancel).unwrap();
        let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
        if cut == "abandoned-stage" {
            // Read once, write one chunk, then die while the temporary is unpublished.
            struct ExitDuringStage(bool);
            impl Read for ExitDuringStage {
                fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                    if self.0 {
                        std::process::exit(EXIT_CODE);
                    }
                    self.0 = true;
                    buffer[..NEW.len()].copy_from_slice(NEW);
                    Ok(NEW.len())
                }
            }
            let _ = fixture.prepare(&opened, ExitDuringStage(false), validate_pair, &cancel);
            panic!("stage did not reach process exit");
        }
        let prepared = ready(&fixture, &opened, &cancel);
        if cut == "missing-source" {
            let _ = prepared.commit_with_replace(
                &cancel,
                |_| Ok(()),
                |source, _, _| {
                    // Inject a partial failure outcome, not a claim about the native API.
                    fs::remove_file(source)?;
                    std::process::exit(EXIT_CODE);
                },
            );
            panic!("partial replacement did not reach process exit");
        }
        if cut == "restore-stage" {
            let installed = prepared.commit(&cancel, |_| Ok(())).unwrap();
            let _ = fixture.restore_with_replace(&installed, &cancel, |_, _, _| {
                std::process::exit(EXIT_CODE);
            });
            panic!("restore did not reach process exit");
        }
        let cut = match cut.as_str() {
            "intent" => Cut::IntentDurable,
            "backup" => Cut::BackupDurable,
            "replaced" => Cut::Replaced,
            _ => panic!("unexpected cut"),
        };
        prepared
            .commit(&cancel, |point| {
                if point == cut {
                    std::process::exit(EXIT_CODE);
                }
                Ok(())
            })
            .unwrap();
        panic!("child did not reach requested cut");
    }

    for (cut, expected) in [
        ("intent", Some(Recovery::Prepared)),
        ("backup", Some(Recovery::BackupReady)),
        ("replaced", Some(Recovery::ReplacementBytesMatch)),
        ("restore-stage", Some(Recovery::ReplacementBytesMatch)),
        ("missing-source", Some(Recovery::RestoreAvailable)),
        ("abandoned-stage", None),
    ] {
        let workspace = Workspace::new().unwrap();
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "writer_candidate::tests::abrupt_child_exit_recovers_from_disk_without_live_preview"])
            .env(PARENT_ENV, workspace.path())
            .env(CUT_ENV, cut)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(EXIT_CODE), "{:?}", output);
        let mut entries = workspace.scan(&cancel).unwrap();
        assert_eq!(entries.len(), 1);
        let entry = entries.pop().unwrap();
        let root = workspace.path().join(&entry.name);
        let Some(expected) = expected else {
            let Err(Block::UnreviewedArtifacts(artifacts)) = entry.reviewed() else {
                panic!("unpublished orphan must be retained and block recovery");
            };
            assert_eq!(artifacts.len(), 1);
            assert_eq!(fs::read(root.join(&artifacts[0])).unwrap(), NEW);
            assert_eq!(fs::read(root.join(SOURCE)).unwrap(), OLD);
            assert!(!root.join(JOURNAL).exists());
            continue;
        };
        let review = entry.reviewed().unwrap();
        assert_eq!(review.state(), expected);
        if matches!(
            expected,
            Recovery::ReplacementBytesMatch | Recovery::RestoreAvailable
        ) {
            if expected == Recovery::ReplacementBytesMatch {
                assert_eq!(fs::read(root.join(SOURCE)).unwrap(), NEW);
            } else {
                assert!(!root.join(SOURCE).exists());
            }
            assert_eq!(fs::read(root.join(BACKUP)).unwrap(), OLD);
            if cut == "restore-stage" {
                assert_eq!(fs::read(root.join(RESTORE_STAGE)).unwrap(), OLD);
            }
            review.restore(&cancel).unwrap();
        } else {
            assert!(matches!(
                review.restore(&cancel),
                Err(Block::Invalid(SessionError::StorageConflict))
            ));
        }
        assert_eq!(fs::read(root.join(SOURCE)).unwrap(), OLD);
        assert!(root.join(JOURNAL).is_file());
    }
}

#[test]
fn cancellation_after_replacement_cannot_interrupt_disk_verification() {
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    let prepared = fixture
        .prepare(
            &opened,
            NEW,
            |source, candidate, verify_cancel| {
                check_cancel(verify_cancel)?;
                validate_pair(source, candidate, verify_cancel)
            },
            &cancel,
        )
        .unwrap();
    let installed = prepared
        .commit(&cancel, |point| {
            if point == Cut::Replaced {
                cancel.store(true, Ordering::Relaxed);
            }
            Ok(())
        })
        .unwrap();
    assert_eq!(installed.state(), Recovery::ReplacementBytesMatch);
    assert!(cancel.load(Ordering::Relaxed));
    cancel.store(false, Ordering::Relaxed);
    fixture.restore(&installed, &cancel).unwrap();
    unchanged(&fixture);
}

#[test]
#[ignore = "Run the 64 MiB streamed transaction resource probe explicitly in Release"]
fn streamed_transaction_resource_probe() {
    use std::time::Instant;
    const BYTES: u64 = 64 * 1024 * 1024;
    let input = |last| {
        std::io::repeat(0x55)
            .take(BYTES - 1)
            .chain(Cursor::new([last]))
    };
    let cancel = AtomicBool::new(false);
    let start = Instant::now();
    let fixture = Fixture::new(input(0x55), &cancel).unwrap();
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    let open_ms = start.elapsed().as_millis();

    let start = Instant::now();
    let prepared = fixture
        .prepare(
            &opened,
            input(0x77),
            |a, b, _| {
                assert_eq!((a.metadata()?.len(), b.metadata()?.len()), (BYTES, BYTES));
                a.seek(SeekFrom::End(-1))?;
                b.seek(SeekFrom::End(-1))?;
                let mut old = [0];
                let mut new = [0];
                a.read_exact(&mut old)?;
                b.read_exact(&mut new)?;
                assert_eq!((old, new), ([0x55], [0x77]));
                Ok(())
            },
            &cancel,
        )
        .unwrap();
    let preview_ms = start.elapsed().as_millis();

    let start = Instant::now();
    let installed = prepared.commit(&cancel, |_| Ok(())).unwrap();
    let commit_ms = start.elapsed().as_millis();
    assert_eq!(installed.backup.as_ref().unwrap().digest, opened.digest);
    let start = Instant::now();
    let restored = fixture.restore(&installed, &cancel).unwrap();
    let restore_ms = start.elapsed().as_millis();
    assert_eq!(restored.source.as_ref().unwrap().digest, opened.digest);
    println!(
        "fixture_bytes={BYTES} open_ms={open_ms} preview_ms={preview_ms} commit_ms={commit_ms} restore_ms={restore_ms}"
    );
    #[cfg(target_os = "linux")]
    for line in fs::read_to_string("/proc/self/status")
        .unwrap()
        .lines()
        .filter(|line| line.starts_with("VmRSS:") || line.starts_with("VmHWM:"))
    {
        println!("{line}");
    }
}

/// These are deliberately injected disk postconditions, not Windows execution.
/// A return code alone is never the basis for choosing a recovery action.
#[test]
fn replacement_errors_reconcile_disk_instead_of_retrying_or_claiming_success() {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Movement {
        None,
        Displaced,
        Installed,
        Unknown,
    }
    use Movement::*;
    let cancel = AtomicBool::new(false);
    for (code, movement, expected) in [
        (1175, None, Recovery::BackupReady), // unable to remove replaced
        (1176, None, Recovery::BackupReady), // unable to move replacement, backup name specified
        (1177, Displaced, Recovery::RestoreAvailable), // old source moved to explicit displacement
        (112, None, Recovery::BackupReady),  // disk full (injected, not physical)
        (5, None, Recovery::BackupReady),    // access denied (injected)
        (32, None, Recovery::BackupReady),   // sharing violation (injected)
        (5, Installed, Recovery::ReplacementBytesMatch), // even an error with new bytes is not success
        (1177, Unknown, Recovery::Conflict), // unexpected content must never be overwritten
    ] {
        let (fixture, opened) = setup();
        let mut calls = 0;
        let mut checkpoints = Vec::new();
        let result = ready(&fixture, &opened, &cancel).commit_with_replace(
            &cancel,
            |cut| {
                checkpoints.push(cut);
                Ok(())
            },
            |source, candidate, displaced| {
                calls += 1;
                if matches!(movement, Displaced | Installed) {
                    fs::rename(source, displaced)?;
                }
                if movement == Installed {
                    fs::rename(candidate, source)?;
                }
                if movement == Unknown {
                    fs::write(source, b"unknown external bytes")?;
                }
                // Cancellation cannot suppress reinspection after an attempted mutation.
                cancel.store(true, Ordering::Relaxed);
                Err(Error::from_raw_os_error(code))
            },
        );
        let expected_error = if expected == Recovery::Conflict {
            SessionError::StorageConflict
        } else {
            SessionError::Io
        };
        assert_eq!(
            result,
            Err(expected_error),
            "code {code}, movement {movement:?}"
        );
        cancel.store(false, Ordering::Relaxed);
        assert_eq!(calls, 1);
        assert_eq!(checkpoints, [Cut::IntentDurable, Cut::BackupDurable]);
        let observed = fixture.inspect(&cancel).unwrap();
        assert_eq!(observed.state(), expected);
        assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
        assert!(fixture.path(JOURNAL).exists());
        if matches!(movement, Displaced | Installed) {
            assert_eq!(fs::read(fixture.path(DISPLACED_SOURCE)).unwrap(), OLD);
        }
        match expected {
            Recovery::BackupReady => {
                unchanged(&fixture);
                assert_eq!(fs::read(fixture.path(CANDIDATE)).unwrap(), NEW);
                assert_eq!(
                    fixture.restore(&observed, &cancel),
                    Err(SessionError::StorageConflict)
                );
            }
            Recovery::RestoreAvailable | Recovery::ReplacementBytesMatch => {
                let restored = fixture.restore(&observed, &cancel).unwrap();
                assert!(restored.restored());
                unchanged(&fixture);
                assert_eq!(fs::read(fixture.path(DISPLACED_SOURCE)).unwrap(), OLD);
                assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
            }
            Recovery::Conflict => {
                assert_eq!(
                    fixture.restore(&observed, &cancel),
                    Err(SessionError::StorageConflict)
                );
                assert_eq!(
                    fs::read(fixture.path(SOURCE)).unwrap(),
                    b"unknown external bytes"
                );
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn restore_errors_keep_stage_and_displacements_for_fresh_confirmation() {
    let cancel = AtomicBool::new(false);
    for (code, move_source) in [(1175, false), (1176, false), (1177, true), (112, false)] {
        let (fixture, opened) = setup();
        let installed = ready(&fixture, &opened, &cancel)
            .commit(&cancel, |_| Ok(()))
            .unwrap();
        let result =
            fixture.restore_with_replace(&installed, &cancel, |source, staged, displaced| {
                assert_eq!(fs::read(staged)?, OLD);
                if move_source {
                    fs::rename(source, displaced)?;
                }
                Err(Error::from_raw_os_error(code))
            });
        assert_eq!(result, Err(SessionError::Io));
        assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
        assert_eq!(fs::read(fixture.path(RESTORE_STAGE)).unwrap(), OLD);
        assert_eq!(
            fixture.restore(&installed, &cancel),
            Err(SessionError::StorageConflict)
        );
        let observed = fixture.inspect(&cancel).unwrap();
        assert_eq!(
            observed.state(),
            if move_source {
                Recovery::RestoreAvailable
            } else {
                Recovery::ReplacementBytesMatch
            }
        );
        let restored = fixture.restore(&observed, &cancel).unwrap();
        assert!(restored.restored());
        unchanged(&fixture);
        if move_source {
            assert_eq!(fs::read(fixture.path(DISPLACED_CANDIDATE)).unwrap(), NEW);
            // Add-only recovery did not discard the stage from the failed native operation.
            assert_eq!(fs::read(fixture.path(RESTORE_STAGE)).unwrap(), OLD);
        } else {
            assert!(!fixture.path(RESTORE_STAGE).exists());
        }
        assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
    }
}

#[test]
fn unexpected_or_corrupted_native_evidence_blocks_replacement_and_restore() {
    let cancel = AtomicBool::new(false);
    let (fixture, opened) = setup();
    let prepared = ready(&fixture, &opened, &cancel);
    let result = prepared.commit_with_replace(
        &cancel,
        |cut| {
            if cut == Cut::BackupDurable {
                fs::write(fixture.path(DISPLACED_SOURCE), b"preexisting displacement")?;
            }
            Ok(())
        },
        |_, _, _| panic!("must not replace a changed receipt"),
    );
    assert_eq!(result, Err(SessionError::SourceChanged));
    unchanged(&fixture);
    assert_eq!(
        fs::read(fixture.path(DISPLACED_SOURCE)).unwrap(),
        b"preexisting displacement"
    );
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::Conflict
    );

    for evidence in [RESTORE_STAGE, DISPLACED_SOURCE, DISPLACED_CANDIDATE] {
        let (fixture, opened) = setup();
        let installed = ready(&fixture, &opened, &cancel)
            .commit(&cancel, |_| Ok(()))
            .unwrap();
        fs::write(fixture.path(evidence), b"corrupt native recovery evidence").unwrap();
        assert_eq!(
            fixture.restore(&installed, &cancel),
            Err(SessionError::StorageConflict)
        );
        let corrupt = fixture.inspect(&cancel).unwrap();
        assert_eq!(corrupt.state(), Recovery::Conflict);
        assert_eq!(
            fixture.restore(&corrupt, &cancel),
            Err(SessionError::StorageConflict)
        );
        assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
        assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
        assert_eq!(
            fs::read(fixture.path(evidence)).unwrap(),
            b"corrupt native recovery evidence"
        );
    }
}

#[cfg(windows)]
#[test]
fn windows_native_replacement_displaces_both_verified_payloads() {
    let cancel = AtomicBool::new(false);
    let directory = Builder::new()
        .prefix("managerhub-fixture-đ-")
        .tempdir()
        .unwrap();
    let fixture = Fixture::create(directory, OLD, &cancel).unwrap();
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    let prepared = ready(&fixture, &opened, &cancel);
    let incoming = prepared.snapshot.candidate.as_ref().unwrap().identity;
    let installed = prepared.commit(&cancel, |_| Ok(())).unwrap();
    assert_eq!(installed.source.as_ref().unwrap().identity, incoming);
    assert_eq!(
        installed.displaced_source.as_ref().unwrap().identity,
        opened.identity
    );
    assert_eq!(fs::read(fixture.path(DISPLACED_SOURCE)).unwrap(), OLD);
    let restored = fixture.restore(&installed, &cancel).unwrap();
    assert_eq!(
        restored.displaced_candidate.as_ref().unwrap().identity,
        incoming
    );
    assert_eq!(fs::read(fixture.path(DISPLACED_CANDIDATE)).unwrap(), NEW);
    assert_eq!(fs::read(fixture.path(DISPLACED_SOURCE)).unwrap(), OLD);
    unchanged(&fixture);
}

#[cfg(windows)]
#[test]
fn windows_sharing_locks_refuse_native_replace_without_fallback() {
    use std::{fs::OpenOptions, os::windows::fs::OpenOptionsExt};
    let cancel = AtomicBool::new(false);
    for name in [SOURCE, CANDIDATE] {
        let (fixture, opened) = setup();
        let mut held = None;
        let mut native_error = None;
        let result = ready(&fixture, &opened, &cancel).commit_with_replace(
            &cancel,
            |_| Ok(()),
            |source, candidate, displaced| {
                // Acquire the handle after final preflight, then actually invoke
                // ReplaceFileW. A preflight refusal alone would not prove the API test.
                held = Some(
                    OpenOptions::new()
                        .read(true)
                        .share_mode(1)
                        .open(if name == SOURCE { source } else { candidate })?,
                );
                let result = replace_file(source, candidate, displaced);
                native_error = result.as_ref().err().and_then(Error::raw_os_error);
                result
            },
        );
        assert_eq!(result, Err(SessionError::Io));
        assert!(
            native_error.is_some(),
            "native replacement must actually return an OS error"
        );
        drop(held);
        assert_eq!(
            fixture.inspect(&cancel).unwrap().state(),
            Recovery::BackupReady
        );
        unchanged(&fixture);
        assert_eq!(fs::read(fixture.path(CANDIDATE)).unwrap(), NEW);
        assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
        assert!(!fixture.path(DISPLACED_SOURCE).exists());
    }
}

#[test]
fn disk_preflight_rechecks_candidate_backup_replacement_and_restore() {
    use std::{cell::Cell, rc::Rc};
    let cancel = AtomicBool::new(false);
    let budget = Rc::new(Cell::new(u64::MAX));
    let mut fixture = Fixture::new(OLD, &cancel).unwrap();
    let probe = Rc::clone(&budget);
    fixture.space = Box::new(move |_| Ok(probe.get()));
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    let needed = SPACE_MARGIN + OLD.len() as u64 + NEW.len() as u64;
    budget.set(needed - 1);
    assert!(matches!(
        fixture.prepare_bytes(&opened, NEW, validate_pair, &cancel),
        Err(SessionError::StorageLimit)
    ));
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::Unprepared
    );
    unchanged(&fixture);
    budget.set(needed);
    let prepared = fixture
        .prepare_bytes(&opened, NEW, validate_pair, &cancel)
        .unwrap();
    budget.set(SPACE_MARGIN + OLD.len() as u64 - 1);
    assert!(matches!(
        prepared.commit(&cancel, |_| Ok(())),
        Err(SessionError::StorageLimit)
    ));
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::Prepared
    );
    assert!(!fixture.path(BACKUP).exists());
    unchanged(&fixture);

    let mut fixture = Fixture::new(OLD, &cancel).unwrap();
    let probe = Rc::clone(&budget);
    fixture.space = Box::new(move |_| Ok(probe.get()));
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    budget.set(needed);
    let prepared = fixture
        .prepare_bytes(&opened, NEW, validate_pair, &cancel)
        .unwrap();
    assert!(matches!(
        prepared.commit(&cancel, |cut| {
            if cut == Cut::BackupDurable {
                budget.set(SPACE_MARGIN - 1);
            }
            Ok(())
        }),
        Err(SessionError::StorageLimit)
    ));
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::BackupReady
    );
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
    unchanged(&fixture);

    let mut fixture = Fixture::new(OLD, &cancel).unwrap();
    let probe = Rc::clone(&budget);
    fixture.space = Box::new(move |_| Ok(probe.get()));
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    budget.set(needed);
    let installed = fixture
        .prepare_bytes(&opened, NEW, validate_pair, &cancel)
        .unwrap()
        .commit(&cancel, |_| Ok(()))
        .unwrap();
    budget.set(SPACE_MARGIN + OLD.len() as u64 - 1);
    assert!(matches!(
        fixture.restore(&installed, &cancel),
        Err(SessionError::StorageLimit)
    ));
    assert_eq!(fixture.inspect(&cancel).unwrap(), installed);
    assert!(!fixture.path(RESTORE_STAGE).exists());
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
    budget.set(SPACE_MARGIN + OLD.len() as u64);
    fixture.restore(&installed, &cancel).unwrap();
    unchanged(&fixture);
}

#[test]
fn disk_query_error_fails_closed_before_candidate_or_missing_source_restore() {
    use std::{cell::Cell, rc::Rc};
    let cancel = AtomicBool::new(false);
    let available = Rc::new(Cell::new(false));
    let probe = Rc::clone(&available);
    let mut fixture = Fixture::new(OLD, &cancel).unwrap();
    fixture.space = Box::new(move |_| {
        if probe.get() {
            Ok(u64::MAX)
        } else {
            Err(Error::other("injected volume query failure"))
        }
    });
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    assert!(matches!(
        fixture.prepare_bytes(&opened, NEW, validate_pair, &cancel),
        Err(SessionError::Io)
    ));
    assert_eq!(
        fixture.inspect(&cancel).unwrap().state(),
        Recovery::Unprepared
    );
    unchanged(&fixture);
    available.set(true);
    fixture
        .prepare_bytes(&opened, NEW, validate_pair, &cancel)
        .unwrap()
        .commit(&cancel, |_| Ok(()))
        .unwrap();
    fs::remove_file(fixture.path(SOURCE)).unwrap();
    let missing = fixture.inspect(&cancel).unwrap();
    assert_eq!(missing.state(), Recovery::RestoreAvailable);
    available.set(false);
    assert!(matches!(
        fixture.restore(&missing, &cancel),
        Err(SessionError::Io)
    ));
    assert_eq!(fixture.inspect(&cancel).unwrap(), missing);
    assert!(!fixture.path(SOURCE).exists());
    available.set(true);
    fixture.restore(&missing, &cancel).unwrap();
    unchanged(&fixture);
}
