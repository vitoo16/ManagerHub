use super::*;
use crate::writer_candidate::startup::Block;
use crate::{DraftAction, DraftInput, ReadMode};
use std::process::Command;

struct Oracle {
    directory: TempDir,
    key: [u8; 32],
}

impl Oracle {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        assert!(
            Command::new("node")
                .current_dir(Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."))
                .arg("--experimental-transform-types")
                .arg("tests/native/generate-writer-transaction-fixtures.mjs")
                .arg(directory.path())
                .status()
                .unwrap()
                .success()
        );
        let key = fs::read(directory.path().join("synthetic-key.bin"))
            .unwrap()
            .try_into()
            .unwrap();
        Self { directory, key }
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.directory.path().join(name)).unwrap()
    }

    fn envelope(&self, prefix: &str) -> [u8; 32] {
        self.read(&format!("{prefix}-envelope.bin"))
            .try_into()
            .unwrap()
    }
}

fn create_catalogue(cancel: &AtomicBool) -> (TempDir, Catalogue) {
    let owner = tempfile::tempdir().unwrap();
    let catalogue = Catalogue::create(owner.path(), cancel).unwrap();
    (owner, catalogue)
}

fn record_path(owner: &TempDir, fixture: &Fixture) -> PathBuf {
    owner.path().join("records").join(format!(
        "{}.json",
        fixture.root.file_name().unwrap().to_str().unwrap()
    ))
}

fn revision(bound: &BoundFixture<'_>) -> String {
    bound.session.selected().unwrap().id.clone()
}

fn enter_editor(bound: &mut BoundFixture<'_>) -> String {
    let id = revision(bound);
    bound
        .session
        .set_context(&id, ReadMode::Editor, None)
        .unwrap()
        .id
        .clone()
}

fn input(field: &str, value: i32) -> DraftInput {
    DraftInput {
        kind: DraftEntity::Player,
        uid: 10011,
        field: field.to_owned(),
        value: DraftValue::Number(value),
    }
}

fn apply(bound: &mut BoundFixture<'_>, inputs: Vec<DraftInput>) -> String {
    let id = revision(bound);
    let draft = bound.session.preview_draft(&id, inputs).unwrap();
    bound
        .session
        .apply_draft(&id, &draft.token)
        .unwrap()
        .id
        .clone()
}

fn assert_pristine(owner: &TempDir, fixture: &Fixture, original: &[u8], cancel: &AtomicBool) {
    assert!(!record_path(owner, fixture).exists());
    assert_eq!(
        fixture.inspect(cancel).unwrap().state(),
        Recovery::Unprepared
    );
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), original);
    for name in [
        CANDIDATE,
        BACKUP,
        JOURNAL,
        RESTORE_STAGE,
        DISPLACED_SOURCE,
        DISPLACED_CANDIDATE,
    ] {
        assert!(!fixture.path(name).exists(), "{name} unexpectedly exists");
    }
}

#[test]
fn exact_draft_receipt_commits_and_restores_all_four_archive_shapes() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    for prefix in ["plain", "compressed", "plain-nested", "compressed-nested"] {
        let source = oracle.read(&format!("{prefix}-source.fm"));
        let (owner, catalogue) = create_catalogue(&cancel);
        let fixture = catalogue.new_fixture(source.as_slice(), &cancel).unwrap();
        let mut bound = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
        let id = enter_editor(&mut bound);
        assert!(matches!(
            bound.preview(&id, oracle.envelope(prefix), &cancel),
            Err(Block::Invalid(SessionError::InvalidQuery))
        ));
        let id = apply(&mut bound, vec![input("attributes.finishing", 20)]);
        let receipt = bound
            .preview(&id, oracle.envelope(prefix), &cancel)
            .unwrap();
        assert_eq!(receipt.destination, fixture.path(SOURCE));
        assert_eq!(receipt.backup, fixture.path(BACKUP));
        assert_eq!(receipt.original, digest(&source));
        assert_eq!(receipt.change.key.uid, 10011);
        assert_eq!(receipt.change.value, DraftValue::Number(20));
        assert_eq!(receipt.revision, id);
        assert_eq!(
            receipt.session,
            bound.session.selected().unwrap().session_id
        );
        assert_pristine(&owner, &fixture, &source, &cancel);
        let installed = bound.confirm(&receipt, &cancel).unwrap();
        assert_eq!(installed.state(), Recovery::ReplacementBytesMatch);
        assert_eq!(
            digest(&fs::read(fixture.path(SOURCE)).unwrap()),
            receipt.replacement
        );
        assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), source);
        let selected = bound.session.selected().unwrap();
        assert!(!selected.source.write_capability);
        assert!(selected.draft_pending); // no production rebase or draft clearance simulated
        assert_eq!(selected.id, id);
        assert!(matches!(
            bound.confirm(&receipt, &cancel),
            Err(Block::Invalid(SessionError::StalePreview))
        ));
        assert!(matches!(
            bound.preview(&id, oracle.envelope(prefix), &cancel),
            Err(Block::RegistrationMismatch)
        ));
        // The durable record binds the exact receipt digests, not process-local
        // confirmation IDs or an HMAC key. Reopen with no session object.
        let record = record_path(&owner, &fixture);
        let raw = fs::read(&record).unwrap();
        let registration: serde_json::Value = serde_json::from_slice(&raw).unwrap();
        assert_eq!(
            registration["intent"]["original"],
            serde_json::to_value(&receipt.original).unwrap()
        );
        assert_eq!(
            registration["intent"]["replacement"],
            serde_json::to_value(&receipt.replacement).unwrap()
        );
        assert!(registration.get("token").is_none());
        assert!(registration.get("session").is_none());
        assert!(registration.get("revision").is_none());
        drop(bound);
        drop(catalogue);
        let fresh = Catalogue::open(owner.path(), &cancel).unwrap();
        let review = fresh.scan(&cancel).unwrap().pop().unwrap().result.unwrap();
        assert_eq!(review.state(), Recovery::ReplacementBytesMatch);
        review.restore(&cancel).unwrap();
        assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), source);
        assert_eq!(fs::read(record).unwrap(), raw);
        assert_eq!(oracle.read(&format!("{prefix}-source.fm")), source);
    }
}

#[test]
fn stale_revision_pending_proposal_and_tampered_receipt_never_stage() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let (owner, catalogue) = create_catalogue(&cancel);
    let fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
    let mut bound = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
    let envelope = oracle.envelope("plain");
    let id = revision(&bound);
    assert!(matches!(
        bound.preview(&id, envelope, &cancel),
        Err(Block::Invalid(SessionError::EditorRequired))
    ));
    enter_editor(&mut bound);
    let id = apply(&mut bound, vec![input("attributes.finishing", 20)]);
    let receipt = bound.preview(&id, envelope, &cancel).unwrap();
    bound.session.draft_action(&id, DraftAction::Undo).unwrap();
    let undone = revision(&bound);
    assert!(matches!(
        bound.confirm(&receipt, &cancel),
        Err(Block::Invalid(SessionError::StaleSelection))
    ));
    assert!(matches!(
        bound.preview(&undone, envelope, &cancel),
        Err(Block::Invalid(SessionError::InvalidQuery))
    ));
    bound
        .session
        .draft_action(&undone, DraftAction::Redo)
        .unwrap();
    let id = revision(&bound);
    let receipt = bound.preview(&id, envelope, &cancel).unwrap();
    let proposal = bound
        .session
        .preview_draft(&id, vec![input("attributes.passing", 20)])
        .unwrap();
    assert!(matches!(
        bound.confirm(&receipt, &cancel),
        Err(Block::Invalid(SessionError::StalePreview))
    ));
    assert!(matches!(
        bound.preview(&id, envelope, &cancel),
        Err(Block::Invalid(SessionError::StalePreview))
    ));
    let id = bound
        .session
        .apply_draft(&id, &proposal.token)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        bound.preview(&id, envelope, &cancel),
        Err(Block::Invalid(SessionError::InvalidQuery))
    ));
    bound.session.draft_action(&id, DraftAction::Undo).unwrap();
    let id = revision(&bound);
    let first = bound.preview(&id, envelope, &cancel).unwrap();
    let second = bound.preview(&id, envelope, &cancel).unwrap();
    assert_ne!(first.token, second.token);
    assert!(matches!(
        bound.confirm(&first, &cancel),
        Err(Block::Invalid(SessionError::StalePreview))
    ));
    assert!(matches!(
        bound.confirm(&second, &cancel),
        Err(Block::Invalid(SessionError::StalePreview))
    ));
    let mut forged = bound.preview(&id, envelope, &cancel).unwrap();
    forged.replacement.sha256 = "0".repeat(64);
    assert!(matches!(
        bound.confirm(&forged, &cancel),
        Err(Block::Invalid(SessionError::StalePreview))
    ));
    let receipt = bound.preview(&id, envelope, &cancel).unwrap();
    bound
        .session
        .set_context(&id, ReadMode::Realism, None)
        .unwrap();
    assert!(matches!(
        bound.confirm(&receipt, &cancel),
        Err(Block::Invalid(SessionError::StaleSelection))
    ));
    assert_pristine(&owner, &fixture, &original, &cancel);
}

#[test]
fn independent_fixture_receipts_and_replaced_source_identity_rejected() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let (owner, catalogue) = create_catalogue(&cancel);
    let a = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
    let b = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
    let mut left = BoundFixture::open(&catalogue, &a, oracle.key, &cancel).unwrap();
    let mut right = BoundFixture::open(&catalogue, &b, oracle.key, &cancel).unwrap();
    let envelope = oracle.envelope("plain");
    enter_editor(&mut left);
    enter_editor(&mut right);
    let left_id = apply(&mut left, vec![input("attributes.finishing", 20)]);
    let right_id = apply(&mut right, vec![input("attributes.finishing", 20)]);
    let receipt = left.preview(&left_id, envelope, &cancel).unwrap();
    let other = right.preview(&right_id, envelope, &cancel).unwrap();
    assert_eq!(receipt.revision, other.revision);
    assert_ne!(receipt.token, other.token);
    assert!(matches!(
        right.confirm(&receipt, &cancel),
        Err(Block::Invalid(SessionError::StalePreview))
    ));
    // Same bytes under a different file identity after preview, not just different content.
    let displaced = tempfile::tempdir().unwrap();
    fs::rename(
        a.path(SOURCE),
        displaced.path().join("external-original.fm"),
    )
    .unwrap();
    fs::write(a.path(SOURCE), &original).unwrap();
    assert!(matches!(
        left.confirm(&receipt, &cancel),
        Err(Block::Invalid(SessionError::SourceChanged))
    ));
    assert_pristine(&owner, &a, &original, &cancel);
    assert_pristine(&owner, &b, &original, &cancel);
}

#[test]
fn wrong_build_missing_summary_and_wrong_signing_key_never_stage() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    for (name, error) in [
        ("wrong-build.fm", SessionError::InvalidQuery),
        ("summaryless.fm", SessionError::InvalidQuery),
        (
            "wrong-key-source.fm",
            SessionError::Decode(managerhub_fm_save::DecodeError::TamperedChecksum),
        ),
    ] {
        let original = oracle.read(name);
        let (owner, catalogue) = create_catalogue(&cancel);
        let fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
        let mut bound = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
        enter_editor(&mut bound);
        let id = apply(&mut bound, vec![input("attributes.finishing", 20)]);
        assert_eq!(
            bound.preview(&id, oracle.envelope("plain"), &cancel),
            Err(Block::Invalid(error))
        );
        assert_pristine(&owner, &fixture, &original, &cancel);
    }
}

#[test]
fn admission_rechecks_exact_space_and_cancellation_at_confirmation() {
    use std::{cell::Cell, rc::Rc};
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let (owner, catalogue) = create_catalogue(&cancel);
    let mut fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
    let budget = Rc::new(Cell::new(0));
    let probe = Rc::clone(&budget);
    fixture.space = Box::new(move |_| Ok(probe.get()));
    let mut bound = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
    enter_editor(&mut bound);
    let id = apply(&mut bound, vec![input("attributes.finishing", 20)]);
    let envelope = oracle.envelope("plain");
    assert_eq!(
        bound.preview(&id, envelope, &cancel),
        Err(Block::Invalid(SessionError::StorageLimit))
    );
    assert_pristine(&owner, &fixture, &original, &cancel);
    budget.set(u64::MAX);
    let receipt = bound.preview(&id, envelope, &cancel).unwrap();
    budget.set(SPACE_MARGIN + receipt.original.size + receipt.replacement.size - 1);
    assert!(matches!(
        bound.confirm(&receipt, &cancel),
        Err(Block::Invalid(SessionError::StorageLimit))
    ));
    assert!(matches!(
        bound.confirm(&receipt, &cancel),
        Err(Block::Invalid(SessionError::StalePreview))
    ));
    assert_pristine(&owner, &fixture, &original, &cancel);
    budget.set(SPACE_MARGIN + receipt.original.size + receipt.replacement.size);
    let receipt = bound.preview(&id, envelope, &cancel).unwrap();
    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(matches!(
        bound.confirm(&receipt, &cancel),
        Err(Block::Invalid(SessionError::Cancelled))
    ));
    cancel.store(false, std::sync::atomic::Ordering::Relaxed);
    assert_pristine(&owner, &fixture, &original, &cancel);
}

#[test]
fn independent_owner_of_same_fixture_cannot_confirm_and_equivalent_encoding_is_not_exact_receipt() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let (owner, catalogue) = create_catalogue(&cancel);
    let fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
    let mut left = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
    let mut right = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
    let envelope = oracle.envelope("plain");
    enter_editor(&mut left);
    enter_editor(&mut right);
    let id = apply(&mut left, vec![input("attributes.finishing", 20)]);
    let other_id = apply(&mut right, vec![input("attributes.finishing", 20)]);
    let receipt = left.preview(&id, envelope, &cancel).unwrap();
    let other = right.preview(&other_id, envelope, &cancel).unwrap();
    assert_eq!(receipt.session, other.session);
    assert_eq!(receipt.revision, other.revision);
    assert_eq!(receipt.destination, other.destination);
    assert_eq!(receipt.replacement, other.replacement);
    assert_ne!(receipt.token, other.token);
    assert!(matches!(
        right.confirm(&receipt, &cancel),
        Err(Block::Invalid(SessionError::StalePreview))
    ));
    // A second valid encoding of exactly the same semantic edit must not satisfy
    // the first preview's byte identity, even though the independent parser accepts it.
    let edit = left.pending.as_ref().unwrap().edit;
    let mut different_envelope = envelope;
    different_envelope[0] ^= 1;
    let equivalent =
        encode_finishing_fixture(&original, &oracle.key, edit, different_envelope, &cancel)
            .unwrap();
    let mut different = tempfile::tempfile().unwrap();
    different.write_all(&equivalent).unwrap();
    verify_finishing_pair(
        &mut open_readonly(&fixture.path(SOURCE)).unwrap(),
        &mut different,
        &cancel,
        &oracle.key,
        edit.uid,
        Some(edit.expected),
        edit.value,
    )
    .unwrap();
    assert_eq!(
        verify_receipt_pair(
            &mut open_readonly(&fixture.path(SOURCE)).unwrap(),
            &mut different,
            &cancel,
            &oracle.key,
            &receipt,
            edit,
        ),
        Err(SessionError::SourceMismatch),
    );
    assert_pristine(&owner, &fixture, &original, &cancel);
    left.confirm(&receipt, &cancel).unwrap();
}

fn preview_edit(bound: &mut BoundFixture<'_>, oracle: &Oracle, cancel: &AtomicBool) -> Receipt {
    enter_editor(bound);
    let revision = apply(bound, vec![input("attributes.finishing", 20)]);
    bound
        .preview(&revision, oracle.envelope("plain"), cancel)
        .unwrap()
}

#[test]
fn foreign_catalogue_and_nonmember_fixture_cannot_open_session() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let (owner, catalogue) = create_catalogue(&cancel);
    let (_foreign_owner, foreign) = create_catalogue(&cancel);
    let fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
    let unmanaged = Fixture::new(original.as_slice(), &cancel).unwrap();
    for (catalogue, fixture) in [(&foreign, &fixture), (&catalogue, &unmanaged)] {
        assert!(matches!(
            BoundFixture::open(catalogue, fixture, oracle.key, &cancel),
            Err(Block::RegistrationMismatch)
        ));
    }
    assert_pristine(&owner, &fixture, &original, &cancel);
    assert!(!unmanaged.path(LOCK).exists());
    assert_eq!(fs::read(unmanaged.path(SOURCE)).unwrap(), original);
}

#[test]
fn busy_catalogue_or_transaction_consumes_receipt_without_staging() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let (owner, catalogue) = create_catalogue(&cancel);
    let fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
    let mut bound = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
    let mut receipt = preview_edit(&mut bound, &oracle, &cancel);
    for path in [owner.path().join("catalogue.lock"), fixture.path(LOCK)] {
        let held = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .unwrap();
        held.try_lock().unwrap();
        assert!(matches!(
            bound.confirm(&receipt, &cancel),
            Err(Block::Invalid(SessionError::Busy))
        ));
        held.unlock().unwrap();
        assert!(matches!(
            bound.confirm(&receipt, &cancel),
            Err(Block::Invalid(SessionError::StalePreview))
        ));
        assert_pristine(&owner, &fixture, &original, &cancel);
        receipt = bound
            .preview(&revision(&bound), oracle.envelope("plain"), &cancel)
            .unwrap();
    }
    bound.confirm(&receipt, &cancel).unwrap();
}

#[test]
fn missing_or_substituted_transaction_lock_is_never_recreated_or_accepted() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    for substitute in [false, true] {
        let (owner, catalogue) = create_catalogue(&cancel);
        let fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
        let mut bound = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
        let receipt = preview_edit(&mut bound, &oracle, &cancel);
        // Retain the old lock outside the namespace to prevent ID reuse.
        let displaced = tempfile::tempdir().unwrap();
        fs::rename(fixture.path(LOCK), displaced.path().join(LOCK)).unwrap();
        if substitute {
            fs::write(fixture.path(LOCK), []).unwrap();
        }
        let expected = if substitute {
            Block::RegistrationMismatch
        } else {
            Block::MissingLock
        };
        assert_eq!(bound.confirm(&receipt, &cancel).unwrap_err(), expected);
        assert!(matches!(
            bound.confirm(&receipt, &cancel),
            Err(Block::Invalid(SessionError::StalePreview))
        ));
        assert_eq!(fixture.path(LOCK).exists(), substitute);
        assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), original);
        assert!(!fixture.path(CANDIDATE).exists());
        assert!(!fixture.path(JOURNAL).exists());
        assert!(!fixture.path(BACKUP).exists());
        assert!(!record_path(&owner, &fixture).exists());
    }
}

#[test]
fn record_collision_and_unknown_artifact_block_confirmation_before_preparation() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    for collision in [false, true] {
        let (owner, catalogue) = create_catalogue(&cancel);
        let fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
        let mut bound = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
        let receipt = preview_edit(&mut bound, &oracle, &cancel);
        let path = if collision {
            record_path(&owner, &fixture)
        } else {
            fixture.path("unexpected.bin")
        };
        fs::write(&path, b"retain").unwrap();
        let error = bound.confirm(&receipt, &cancel).unwrap_err();
        if collision {
            assert_eq!(error, Block::RegistrationMismatch);
        } else {
            assert!(matches!(error, Block::UnreviewedArtifacts(_)));
        }
        assert_eq!(fs::read(&path).unwrap(), b"retain");
        assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), original);
        assert!(!fixture.path(CANDIDATE).exists());
        assert!(!fixture.path(JOURNAL).exists());
        assert!(!fixture.path(BACKUP).exists());
        assert!(matches!(
            bound.confirm(&receipt, &cancel),
            Err(Block::Invalid(SessionError::StalePreview))
        ));
    }
}

#[test]
fn independent_receipts_for_same_fixture_cannot_commit_after_first_registration() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let (owner, catalogue) = create_catalogue(&cancel);
    let fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
    let mut first = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
    let mut second = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
    let receipt = preview_edit(&mut first, &oracle, &cancel);
    let other = preview_edit(&mut second, &oracle, &cancel);
    first.confirm(&receipt, &cancel).unwrap();
    let path = record_path(&owner, &fixture);
    let raw = fs::read(&path).unwrap();
    assert!(matches!(
        second.confirm(&other, &cancel),
        Err(Block::RegistrationMismatch)
    ));
    assert!(matches!(
        second.confirm(&other, &cancel),
        Err(Block::Invalid(SessionError::StalePreview))
    ));
    assert_eq!(fs::read(path).unwrap(), raw);
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), original);
    assert!(!fixture.path(CANDIDATE).exists());
}

#[test]
fn seal_loss_during_confirm_preserves_exact_backup_and_never_reports_success() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    for cut in [Cut::BackupDurable, Cut::Replaced] {
        let (owner, catalogue) = create_catalogue(&cancel);
        let fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
        let mut bound = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
        let receipt = preview_edit(&mut bound, &oracle, &cancel);
        let record = record_path(&owner, &fixture);
        let error = bound
            .confirm_with_checkpoint(&receipt, &cancel, |point| {
                if point == CatalogueCut::Transaction(cut) {
                    fs::remove_file(&record)?;
                }
                Ok(())
            })
            .unwrap_err();
        match cut {
            Cut::BackupDurable => assert_eq!(error, Block::Invalid(SessionError::StorageConflict)),
            Cut::Replaced => assert_eq!(error, Block::MissingRegistration),
            _ => unreachable!(),
        }
        assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), original);
        let actual = digest(&fs::read(fixture.path(SOURCE)).unwrap());
        assert_eq!(
            actual,
            if cut == Cut::BackupDurable {
                receipt.original.clone()
            } else {
                receipt.replacement.clone()
            }
        );
        assert!(matches!(
            bound.confirm(&receipt, &cancel),
            Err(Block::Invalid(SessionError::StalePreview))
        ));
        assert!(bound.session.selected().unwrap().draft_pending);
        assert!(matches!(
            catalogue.scan(&cancel).unwrap().pop().unwrap().result,
            Err(Block::MissingRegistration)
        ));
    }
}

#[test]
fn abrupt_draft_commit_exits_reopen_with_no_session_or_receipt_authority() {
    const ROOT_ENV: &str = "MANAGERHUB_D4_DRAFT_ROOT";
    const CUT_ENV: &str = "MANAGERHUB_D4_DRAFT_CUT";
    const EXIT: i32 = 79;
    let cancel = AtomicBool::new(false);
    let oracle = Oracle::new();
    let original = oracle.read("plain-source.fm");
    if let Some(root) = std::env::var_os(ROOT_ENV) {
        let catalogue = Catalogue::open(Path::new(&root), &cancel).unwrap();
        let fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
        let mut bound = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
        let receipt = preview_edit(&mut bound, &oracle, &cancel);
        let cut = std::env::var(CUT_ENV).unwrap();
        if cut == "preview" {
            std::process::exit(EXIT);
        }
        let target = match cut.as_str() {
            "prepared" => CatalogueCut::Prepared,
            "sealed" => CatalogueCut::Sealed,
            "backup" => CatalogueCut::Transaction(Cut::BackupDurable),
            "replaced" => CatalogueCut::Transaction(Cut::Replaced),
            "verified" => CatalogueCut::Transaction(Cut::Verified),
            _ => panic!("unknown draft cut"),
        };
        bound
            .confirm_with_checkpoint(&receipt, &cancel, |point| {
                if point == target {
                    std::process::exit(EXIT);
                }
                Ok(())
            })
            .unwrap();
        panic!("child did not reach cut");
    }
    for (cut, expected) in [
        ("preview", None),
        ("prepared", None),
        ("sealed", Some(Recovery::Prepared)),
        ("backup", Some(Recovery::BackupReady)),
        ("replaced", Some(Recovery::ReplacementBytesMatch)),
        ("verified", Some(Recovery::ReplacementBytesMatch)),
    ] {
        let (owner, catalogue) = create_catalogue(&cancel);
        drop(catalogue);
        let output = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "writer_candidate::admission::tests::abrupt_draft_commit_exits_reopen_with_no_session_or_receipt_authority"])
            .env(ROOT_ENV, owner.path()).env(CUT_ENV, cut).output().unwrap();
        assert_eq!(output.status.code(), Some(EXIT), "{output:?}");
        let fresh = Catalogue::open(owner.path(), &cancel).unwrap();
        let mut entries = fresh.scan(&cancel).unwrap();
        assert_eq!(entries.len(), 1);
        let entry = entries.pop().unwrap();
        let root = owner.path().join("transactions").join(entry.name);
        let source = root.join(SOURCE);
        let backup = root.join(BACKUP);
        match expected {
            None => {
                assert!(matches!(entry.result, Err(Block::MissingRegistration)));
                assert_eq!(fs::read(source).unwrap(), original);
                assert!(!backup.exists());
                assert_eq!(root.join(JOURNAL).exists(), cut == "prepared");
                assert_eq!(root.join(CANDIDATE).exists(), cut == "prepared");
            }
            Some(state) => {
                let review = entry.result.unwrap();
                assert_eq!(review.state(), state);
                if state == Recovery::ReplacementBytesMatch {
                    let installed = fs::read(&source).unwrap();
                    assert_ne!(installed, original);
                    assert_eq!(fs::read(&backup).unwrap(), original);
                    verify_finishing_pair(
                        &mut File::open(&backup).unwrap(),
                        &mut File::open(&source).unwrap(),
                        &cancel,
                        &oracle.key,
                        10011,
                        None,
                        20,
                    )
                    .unwrap();
                    review.restore(&cancel).unwrap();
                } else {
                    assert!(matches!(
                        review.restore(&cancel),
                        Err(Block::Invalid(SessionError::StorageConflict))
                    ));
                }
                assert_eq!(fs::read(source).unwrap(), original);
            }
        }
    }
}

#[test]
fn both_locks_remain_held_during_staging_and_backup_space_checks() {
    use std::{cell::Cell, rc::Rc};
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let (owner, catalogue) = create_catalogue(&cancel);
    let mut fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
    let paths = [owner.path().join("catalogue.lock"), fixture.path(LOCK)];
    let checks = Rc::new(Cell::new(0));
    let checked = Rc::clone(&checks);
    let armed = Rc::new(Cell::new(false));
    let confirming = Rc::clone(&armed);
    fixture.space = Box::new(move |_| {
        if confirming.get() {
            for path in &paths {
                let file = fs::OpenOptions::new().read(true).write(true).open(path)?;
                assert!(matches!(
                    file.try_lock(),
                    Err(std::fs::TryLockError::WouldBlock)
                ));
            }
            checked.set(checked.get() + 1);
        }
        Ok(u64::MAX)
    });
    let mut bound = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
    let receipt = preview_edit(&mut bound, &oracle, &cancel);
    armed.set(true);
    bound.confirm(&receipt, &cancel).unwrap();
    assert!(checks.get() >= 5); // candidate stage/publication, backup stage/publication, replacement
}

#[test]
fn draft_confirmation_cancels_before_replacement_but_finishes_verification_after_it() {
    let oracle = Oracle::new();
    let original = oracle.read("plain-source.fm");
    for cut in [Cut::BackupDurable, Cut::Replaced] {
        let cancel = AtomicBool::new(false);
        let (owner, catalogue) = create_catalogue(&cancel);
        let fixture = catalogue.new_fixture(original.as_slice(), &cancel).unwrap();
        let mut bound = BoundFixture::open(&catalogue, &fixture, oracle.key, &cancel).unwrap();
        let receipt = preview_edit(&mut bound, &oracle, &cancel);
        let result = bound.confirm_with_checkpoint(&receipt, &cancel, |point| {
            if point == CatalogueCut::Transaction(cut) {
                cancel.store(true, Ordering::Relaxed);
            }
            Ok(())
        });
        cancel.store(false, Ordering::Relaxed);
        assert!(record_path(&owner, &fixture).exists());
        assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), original);
        let review = catalogue
            .scan(&cancel)
            .unwrap()
            .pop()
            .unwrap()
            .result
            .unwrap();
        if cut == Cut::BackupDurable {
            assert_eq!(result.unwrap_err(), Block::Invalid(SessionError::Cancelled));
            assert_eq!(review.state(), Recovery::BackupReady);
            assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), original);
            assert!(matches!(
                review.restore(&cancel),
                Err(Block::Invalid(SessionError::StorageConflict))
            ));
        } else {
            assert_eq!(result.unwrap().state(), Recovery::ReplacementBytesMatch);
            assert_eq!(review.state(), Recovery::ReplacementBytesMatch);
            review.restore(&cancel).unwrap();
            assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), original);
        }
        assert!(matches!(
            bound.confirm(&receipt, &cancel),
            Err(Block::Invalid(SessionError::StalePreview))
        ));
    }
}
