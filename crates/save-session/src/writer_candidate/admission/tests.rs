use super::*;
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

fn assert_pristine(fixture: &Fixture, original: &[u8], cancel: &AtomicBool) {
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
        let fixture = Fixture::new(source.as_slice(), &cancel).unwrap();
        let mut bound = BoundFixture::open(&fixture, oracle.key, &cancel).unwrap();
        let id = enter_editor(&mut bound);
        assert!(matches!(
            bound.preview(&id, oracle.envelope(prefix), &cancel),
            Err(SessionError::InvalidQuery)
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
        assert_pristine(&fixture, &source, &cancel);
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
            Err(SessionError::StalePreview)
        ));
        assert!(matches!(
            bound.preview(&id, oracle.envelope(prefix), &cancel),
            Err(SessionError::SourceChanged)
        ));
        fixture.restore(&installed, &cancel).unwrap();
        assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), source);
        assert_eq!(oracle.read(&format!("{prefix}-source.fm")), source);
    }
}

#[test]
fn stale_revision_pending_proposal_and_tampered_receipt_never_stage() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let fixture = Fixture::new(original.as_slice(), &cancel).unwrap();
    let mut bound = BoundFixture::open(&fixture, oracle.key, &cancel).unwrap();
    let envelope = oracle.envelope("plain");
    let id = revision(&bound);
    assert!(matches!(
        bound.preview(&id, envelope, &cancel),
        Err(SessionError::EditorRequired)
    ));
    enter_editor(&mut bound);
    let id = apply(&mut bound, vec![input("attributes.finishing", 20)]);
    let receipt = bound.preview(&id, envelope, &cancel).unwrap();
    bound.session.draft_action(&id, DraftAction::Undo).unwrap();
    let undone = revision(&bound);
    assert!(matches!(
        bound.confirm(&receipt, &cancel),
        Err(SessionError::StaleSelection)
    ));
    assert!(matches!(
        bound.preview(&undone, envelope, &cancel),
        Err(SessionError::InvalidQuery)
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
        Err(SessionError::StalePreview)
    ));
    assert!(matches!(
        bound.preview(&id, envelope, &cancel),
        Err(SessionError::StalePreview)
    ));
    let id = bound
        .session
        .apply_draft(&id, &proposal.token)
        .unwrap()
        .id
        .clone();
    assert!(matches!(
        bound.preview(&id, envelope, &cancel),
        Err(SessionError::InvalidQuery)
    ));
    bound.session.draft_action(&id, DraftAction::Undo).unwrap();
    let id = revision(&bound);
    let first = bound.preview(&id, envelope, &cancel).unwrap();
    let second = bound.preview(&id, envelope, &cancel).unwrap();
    assert_ne!(first.token, second.token);
    assert!(matches!(
        bound.confirm(&first, &cancel),
        Err(SessionError::StalePreview)
    ));
    assert!(matches!(
        bound.confirm(&second, &cancel),
        Err(SessionError::StalePreview)
    ));
    let mut forged = bound.preview(&id, envelope, &cancel).unwrap();
    forged.replacement.sha256 = "0".repeat(64);
    assert!(matches!(
        bound.confirm(&forged, &cancel),
        Err(SessionError::StalePreview)
    ));
    let receipt = bound.preview(&id, envelope, &cancel).unwrap();
    bound
        .session
        .set_context(&id, ReadMode::Realism, None)
        .unwrap();
    assert!(matches!(
        bound.confirm(&receipt, &cancel),
        Err(SessionError::StaleSelection)
    ));
    assert_pristine(&fixture, &original, &cancel);
}

#[test]
fn independent_fixture_receipts_and_replaced_source_identity_rejected() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let a = Fixture::new(original.as_slice(), &cancel).unwrap();
    let b = Fixture::new(original.as_slice(), &cancel).unwrap();
    let mut left = BoundFixture::open(&a, oracle.key, &cancel).unwrap();
    let mut right = BoundFixture::open(&b, oracle.key, &cancel).unwrap();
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
        Err(SessionError::StalePreview)
    ));
    // Same bytes under a different file identity after preview, not just different content.
    fs::rename(a.path(SOURCE), a.path("external-original.fm")).unwrap();
    fs::write(a.path(SOURCE), &original).unwrap();
    assert!(matches!(
        left.confirm(&receipt, &cancel),
        Err(SessionError::SourceChanged)
    ));
    assert_pristine(&a, &original, &cancel);
    assert_pristine(&b, &original, &cancel);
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
        let fixture = Fixture::new(original.as_slice(), &cancel).unwrap();
        let mut bound = BoundFixture::open(&fixture, oracle.key, &cancel).unwrap();
        enter_editor(&mut bound);
        let id = apply(&mut bound, vec![input("attributes.finishing", 20)]);
        assert_eq!(
            bound.preview(&id, oracle.envelope("plain"), &cancel),
            Err(error)
        );
        assert_pristine(&fixture, &original, &cancel);
    }
}

#[test]
fn admission_rechecks_exact_space_and_cancellation_at_confirmation() {
    use std::{cell::Cell, rc::Rc};
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let mut fixture = Fixture::new(original.as_slice(), &cancel).unwrap();
    let budget = Rc::new(Cell::new(0));
    let probe = Rc::clone(&budget);
    fixture.space = Box::new(move |_| Ok(probe.get()));
    let mut bound = BoundFixture::open(&fixture, oracle.key, &cancel).unwrap();
    enter_editor(&mut bound);
    let id = apply(&mut bound, vec![input("attributes.finishing", 20)]);
    let envelope = oracle.envelope("plain");
    assert_eq!(
        bound.preview(&id, envelope, &cancel),
        Err(SessionError::StorageLimit)
    );
    assert_pristine(&fixture, &original, &cancel);
    budget.set(u64::MAX);
    let receipt = bound.preview(&id, envelope, &cancel).unwrap();
    budget.set(SPACE_MARGIN + receipt.original.size + receipt.replacement.size - 1);
    assert!(matches!(
        bound.confirm(&receipt, &cancel),
        Err(SessionError::StorageLimit)
    ));
    assert!(matches!(
        bound.confirm(&receipt, &cancel),
        Err(SessionError::StalePreview)
    ));
    assert_pristine(&fixture, &original, &cancel);
    budget.set(SPACE_MARGIN + receipt.original.size + receipt.replacement.size);
    let receipt = bound.preview(&id, envelope, &cancel).unwrap();
    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(matches!(
        bound.confirm(&receipt, &cancel),
        Err(SessionError::Cancelled)
    ));
    cancel.store(false, std::sync::atomic::Ordering::Relaxed);
    assert_pristine(&fixture, &original, &cancel);
}

#[test]
fn independent_owner_of_same_fixture_cannot_confirm_and_equivalent_encoding_is_not_exact_receipt() {
    let oracle = Oracle::new();
    let cancel = AtomicBool::new(false);
    let original = oracle.read("plain-source.fm");
    let fixture = Fixture::new(original.as_slice(), &cancel).unwrap();
    let mut left = BoundFixture::open(&fixture, oracle.key, &cancel).unwrap();
    let mut right = BoundFixture::open(&fixture, oracle.key, &cancel).unwrap();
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
        Err(SessionError::StalePreview)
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
    assert_pristine(&fixture, &original, &cancel);
    left.confirm(&receipt, &cancel).unwrap();
}
