use super::super::tests::{NEW, OLD, ready};
use super::*;

fn make(workspace: &Workspace, cancel: &AtomicBool) -> Fixture {
    Workspace::new_fixture(workspace.path(), OLD, cancel).unwrap()
}

fn installed(workspace: &Workspace, cancel: &AtomicBool) -> Fixture {
    let fixture = make(workspace, cancel);
    let opened = required(&fixture.path(SOURCE), cancel).unwrap();
    ready(&fixture, &opened, cancel)
        .commit(cancel, |_| Ok(()))
        .unwrap();
    fixture
}

fn only<'a>(workspace: &'a Workspace, cancel: &AtomicBool) -> Reviewed<Review<'a>> {
    let mut entries = workspace.scan(cancel).unwrap();
    assert_eq!(entries.len(), 1);
    entries.pop().unwrap().reviewed()
}

fn remove<'a>(entries: &mut Vec<Discovery<'a>>, f: &Fixture) -> Discovery<'a> {
    entries.remove(
        entries
            .iter()
            .position(|entry| f.root.file_name().unwrap() == entry.name)
            .unwrap(),
    )
}

#[test]
fn discovery_never_creates_lock_or_traverses_unrecognized_entries() {
    let workspace = Workspace::new().unwrap();
    let cancel = AtomicBool::new(false);
    let fixture = make(&workspace, &cancel);
    assert!(matches!(only(&workspace, &cancel), Err(Block::MissingLock)));
    assert!(!fixture.path(LOCK).exists());
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), OLD);
    let unknown = workspace.path().join("not-a-fixture");
    fs::create_dir(&unknown).unwrap();
    fs::write(unknown.join("user-save.fm"), NEW).unwrap();
    let entries = workspace.scan(&cancel).unwrap();
    assert_eq!(entries.len(), 2);
    let other = entries
        .into_iter()
        .find(|entry| entry.name == "not-a-fixture")
        .unwrap();
    assert!(matches!(other.reviewed(), Err(Block::UnknownEntry)));
    assert_eq!(fs::read(unknown.join("user-save.fm")).unwrap(), NEW);
    assert!(!unknown.join(LOCK).exists());
}

#[test]
fn mixed_transactions_are_isolated_and_lock_conflict_does_not_hide_others() {
    let workspace = Workspace::new().unwrap();
    let cancel = AtomicBool::new(false);
    let good = installed(&workspace, &cancel);
    let busy = make(&workspace, &cancel);
    let _lock = busy.lock().unwrap();
    let corrupt = installed(&workspace, &cancel);
    fs::write(corrupt.path(JOURNAL), b"{not a journal}").unwrap();
    let orphan = installed(&workspace, &cancel);
    fs::write(orphan.path("abandoned-partial.fm"), b"unique orphan").unwrap();
    let mut entries = workspace.scan(&cancel).unwrap();
    assert_eq!(entries.len(), 4);

    assert!(matches!(
        remove(&mut entries, &busy).reviewed(),
        Err(Block::Invalid(SessionError::Busy))
    ));
    assert!(matches!(
        remove(&mut entries, &corrupt).reviewed(),
        Err(Block::Invalid(SessionError::InvalidQuery))
    ));
    assert!(
        matches!(remove(&mut entries, &orphan).reviewed(), Err(Block::UnreviewedArtifacts(names)) if names == ["abandoned-partial.fm"])
    );
    let review = remove(&mut entries, &good).reviewed().unwrap();
    assert_eq!(review.state(), Recovery::ReplacementBytesMatch);
    assert_eq!(fs::read(good.path(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(good.path(BACKUP)).unwrap(), OLD);
    review.restore(&cancel).unwrap();
    assert_eq!(fs::read(good.path(SOURCE)).unwrap(), OLD);
    assert_eq!(
        fs::read(orphan.path("abandoned-partial.fm")).unwrap(),
        b"unique orphan"
    );
    assert_eq!(fs::read(corrupt.path(JOURNAL)).unwrap(), b"{not a journal}");
    assert_eq!(fs::read(orphan.path(SOURCE)).unwrap(), NEW);
}

#[test]
fn confirmation_requires_unchanged_inventory_lock_journal_and_source() {
    let workspace = Workspace::new().unwrap();
    let cancel = AtomicBool::new(false);
    let fixture = installed(&workspace, &cancel);
    let review = only(&workspace, &cancel).unwrap();
    fs::write(fixture.path("abandoned"), b"do not remove").unwrap();
    assert!(matches!(
        review.restore(&cancel),
        Err(Block::UnreviewedArtifacts(_))
    ));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    assert_eq!(
        fs::read(fixture.path("abandoned")).unwrap(),
        b"do not remove"
    );
    // Removal here is test setup only, not recovery behavior.
    fs::remove_file(fixture.path("abandoned")).unwrap();

    let review = only(&workspace, &cancel).unwrap();
    let journal = fs::read(fixture.path(JOURNAL)).unwrap();
    fs::rename(fixture.path(JOURNAL), workspace.path().join("old-journal")).unwrap();
    fs::write(fixture.path(JOURNAL), journal).unwrap();
    assert!(matches!(
        review.restore(&cancel),
        Err(Block::Invalid(SessionError::StorageConflict))
    ));
    fs::remove_file(workspace.path().join("old-journal")).unwrap();

    let review = only(&workspace, &cancel).unwrap();
    fs::rename(fixture.path(LOCK), workspace.path().join("old-lock")).unwrap();
    fs::write(fixture.path(LOCK), b"").unwrap();
    assert!(matches!(
        review.restore(&cancel),
        Err(Block::Invalid(SessionError::StorageConflict))
    ));
    fs::remove_file(workspace.path().join("old-lock")).unwrap();

    let review = only(&workspace, &cancel).unwrap();
    fs::rename(fixture.path(SOURCE), workspace.path().join("old-source")).unwrap();
    fs::write(fixture.path(SOURCE), NEW).unwrap();
    assert!(matches!(
        review.restore(&cancel),
        Err(Block::Invalid(SessionError::StorageConflict))
    ));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
}

#[test]
fn aliases_and_unknown_payload_never_authorize_recovery() {
    let workspace = Workspace::new().unwrap();
    let cancel = AtomicBool::new(false);
    let fixture = installed(&workspace, &cancel);
    fs::hard_link(fixture.path(BACKUP), fixture.path(RESTORE_STAGE)).unwrap();
    assert!(matches!(
        only(&workspace, &cancel),
        Err(Block::Invalid(SessionError::StorageConflict))
    ));
    fs::remove_file(fixture.path(RESTORE_STAGE)).unwrap();
    fs::write(fixture.path(SOURCE), b"externally changed").unwrap();
    let review = only(&workspace, &cancel).unwrap();
    assert_eq!(review.state(), Recovery::Conflict);
    assert!(matches!(
        review.restore(&cancel),
        Err(Block::Invalid(SessionError::StorageConflict))
    ));
    assert_eq!(
        fs::read(fixture.path(SOURCE)).unwrap(),
        b"externally changed"
    );
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
}

#[test]
fn entry_and_hash_budgets_and_cancellation_fail_closed() {
    let workspace = Workspace::new().unwrap();
    let cancel = AtomicBool::new(false);
    let fixture = installed(&workspace, &cancel);
    let entries = workspace.scan_bounded(1, &cancel).unwrap();
    assert!(matches!(
        entries.into_iter().next().unwrap().reviewed(),
        Err(Block::Invalid(SessionError::StorageLimit))
    ));
    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(matches!(
        workspace.scan(&cancel),
        Err(SessionError::Cancelled)
    ));
    cancel.store(false, std::sync::atomic::Ordering::Relaxed);
    for i in 0..MAX_ENTRIES {
        fs::write(fixture.path(&format!("extra-{i}")), b"retain").unwrap();
    }
    assert!(matches!(
        only(&workspace, &cancel),
        Err(Block::Invalid(SessionError::StorageLimit))
    ));
    for i in 0..MAX_TRANSACTIONS {
        fs::write(workspace.path().join(format!("extra-{i}")), b"retain").unwrap();
    }
    assert!(matches!(
        workspace.scan(&cancel),
        Err(SessionError::StorageLimit)
    ));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
}

#[cfg(unix)]
#[test]
fn symlink_fixture_and_symlink_payload_are_not_followed() {
    let workspace = Workspace::new().unwrap();
    let cancel = AtomicBool::new(false);
    let external = tempfile::tempdir().unwrap();
    fs::write(external.path().join(SOURCE), NEW).unwrap();
    let linked = workspace.path().join("txn-abcdefghijkl");
    std::os::unix::fs::symlink(external.path(), &linked).unwrap();
    assert!(matches!(
        only(&workspace, &cancel),
        Err(Block::Invalid(SessionError::InvalidPath))
    ));
    assert!(!external.path().join(LOCK).exists());
    fs::remove_file(linked).unwrap();
    let fixture = installed(&workspace, &cancel);
    fs::remove_file(fixture.path(SOURCE)).unwrap();
    std::os::unix::fs::symlink(external.path().join(SOURCE), fixture.path(SOURCE)).unwrap();
    assert!(matches!(
        only(&workspace, &cancel),
        Err(Block::Invalid(SessionError::InvalidPath))
    ));
    assert_eq!(fs::read(external.path().join(SOURCE)).unwrap(), NEW);
}

#[test]
fn scan_budget_is_shared_across_transactions_and_dropping_reviews_preserves_evidence() {
    let workspace = Workspace::new().unwrap();
    let cancel = AtomicBool::new(false);
    let a = make(&workspace, &cancel);
    let b = make(&workspace, &cancel);
    a.inspect(&cancel).unwrap();
    b.inspect(&cancel).unwrap();
    let entries = workspace.scan_bounded(OLD.len() as u64, &cancel).unwrap();
    assert_eq!(entries.len(), 2);
    let mut entries = entries.into_iter();
    let review = entries.next().unwrap().reviewed().unwrap();
    assert_eq!(review.state(), Recovery::Unprepared);
    drop(review);
    assert!(matches!(
        entries.next().unwrap().reviewed(),
        Err(Block::Invalid(SessionError::StorageLimit))
    ));
    for fixture in [&a, &b] {
        assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), OLD);
        assert!(fixture.path(LOCK).exists());
        assert!(!fixture.path(JOURNAL).exists());
    }
}

#[cfg(unix)]
#[test]
fn directory_swap_invalidates_restart_confirmation() {
    let workspace = Workspace::new().unwrap();
    let cancel = AtomicBool::new(false);
    let fixture = installed(&workspace, &cancel);
    let review = only(&workspace, &cancel).unwrap();
    let moved = workspace.path().join("moved-original-fixture");
    fs::rename(&fixture.root, &moved).unwrap();
    fs::create_dir(&fixture.root).unwrap();
    fs::write(fixture.path(SOURCE), b"unrelated source").unwrap();
    assert!(matches!(
        review.restore(&cancel),
        Err(Block::Invalid(SessionError::StorageConflict))
    ));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), b"unrelated source");
    assert_eq!(fs::read(moved.join(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(moved.join(BACKUP)).unwrap(), OLD);
}
