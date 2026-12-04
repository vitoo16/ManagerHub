use super::super::super::tests::{NEW, OLD, ready};
use super::*;

pub(super) fn create(cancel: &AtomicBool) -> (TempDir, Catalogue) {
    let owner = tempfile::tempdir().unwrap();
    let catalogue = Catalogue::create(owner.path(), cancel).unwrap();
    (owner, catalogue)
}

pub(super) fn fixture(catalogue: &Catalogue, cancel: &AtomicBool) -> Fixture {
    catalogue.new_fixture(OLD, cancel).unwrap()
}

pub(super) fn installed(catalogue: &Catalogue, cancel: &AtomicBool) -> Fixture {
    let fixture = fixture(catalogue, cancel);
    let opened = required(&fixture.path(SOURCE), cancel).unwrap();
    catalogue
        .commit(ready(&fixture, &opened, cancel), cancel, |_| Ok(()))
        .unwrap();
    fixture
}

fn only<'a>(catalogue: &'a Catalogue, cancel: &AtomicBool) -> Reviewed<CatalogueReview<'a>> {
    let mut entries = catalogue.scan(cancel)?;
    assert_eq!(entries.len(), 1);
    entries.pop().unwrap().result
}

pub(super) fn record_path(catalogue: &Catalogue, fixture: &Fixture) -> PathBuf {
    catalogue.records().join(format!(
        "{}.json",
        fixture.root.file_name().unwrap().to_str().unwrap()
    ))
}

#[test]
fn persisted_registration_survives_owner_drop_and_fresh_open() {
    let cancel = AtomicBool::new(false);
    let (owner, catalogue) = create(&cancel);
    let fixture = installed(&catalogue, &cancel);
    let source = fixture.path(SOURCE);
    let backup = fixture.path(BACKUP);
    let record = record_path(&catalogue, &fixture);
    let record_bytes = fs::read(&record).unwrap();
    assert_eq!(fs::read(&source).unwrap(), NEW);
    drop(fixture);
    drop(catalogue);
    assert_eq!(fs::read(&source).unwrap(), NEW);
    let fresh = Catalogue::open(owner.path(), &cancel).unwrap();
    let review = only(&fresh, &cancel).unwrap();
    assert_eq!(review.state(), Recovery::ReplacementBytesMatch);
    review.restore(&cancel).unwrap();
    assert_eq!(fs::read(&source).unwrap(), OLD);
    assert_eq!(fs::read(&backup).unwrap(), OLD);
    assert_eq!(fs::read(&record).unwrap(), record_bytes);
    let review = only(&fresh, &cancel).unwrap();
    assert_eq!(review.state(), Recovery::OriginalPreserved);
    assert!(matches!(
        review.restore(&cancel),
        Err(Block::Invalid(SessionError::StorageConflict))
    ));
}

#[test]
fn abrupt_exit_catalogue_reopens_without_in_memory_authority() {
    const ROOT_ENV: &str = "MANAGERHUB_D4_DURABLE_ROOT";
    const CUT_ENV: &str = "MANAGERHUB_D4_DURABLE_CUT";
    const EXIT: i32 = 78;
    let cancel = AtomicBool::new(false);
    if let Some(root) = std::env::var_os(ROOT_ENV) {
        let catalogue = Catalogue::open(Path::new(&root), &cancel).unwrap();
        let fixture = fixture(&catalogue, &cancel);
        let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
        let prepared = ready(&fixture, &opened, &cancel);
        let cut = std::env::var(CUT_ENV).unwrap();
        if cut == "before-seal" {
            std::process::exit(EXIT);
        }
        let cut = match cut.as_str() {
            "sealed" => CatalogueCut::Sealed,
            "backup" => CatalogueCut::Transaction(Cut::BackupDurable),
            "replaced" => CatalogueCut::Transaction(Cut::Replaced),
            _ => panic!("unknown durable cut"),
        };
        catalogue
            .commit(prepared, &cancel, |point| {
                if point == cut {
                    std::process::exit(EXIT);
                }
                Ok(())
            })
            .unwrap();
        panic!("child did not reach cut");
    }
    for (cut, expected) in [
        ("before-seal", None),
        ("sealed", Some(Recovery::Prepared)),
        ("backup", Some(Recovery::BackupReady)),
        ("replaced", Some(Recovery::ReplacementBytesMatch)),
    ] {
        let (owner, catalogue) = create(&cancel);
        drop(catalogue);
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "writer_candidate::startup::durable::tests::abrupt_exit_catalogue_reopens_without_in_memory_authority"])
            .env(ROOT_ENV, owner.path())
            .env(CUT_ENV, cut)
            .output().unwrap();
        assert_eq!(output.status.code(), Some(EXIT), "{output:?}");
        let fresh = Catalogue::open(owner.path(), &cancel).unwrap();
        let mut entries = fresh.scan(&cancel).unwrap();
        assert_eq!(entries.len(), 1);
        let entry = entries.pop().unwrap();
        let root = fresh.workspace.path().join(&entry.name);
        let Some(expected) = expected else {
            assert!(matches!(entry.result, Err(Block::MissingRegistration)));
            assert_eq!(fs::read(root.join(SOURCE)).unwrap(), OLD);
            assert!(root.join(JOURNAL).exists());
            continue;
        };
        let review = entry.result.unwrap();
        assert_eq!(review.state(), expected);
        if expected == Recovery::ReplacementBytesMatch {
            assert_eq!(fs::read(root.join(SOURCE)).unwrap(), NEW);
            review.restore(&cancel).unwrap();
        } else {
            assert!(matches!(
                review.restore(&cancel),
                Err(Block::Invalid(SessionError::StorageConflict))
            ));
        }
        assert_eq!(fs::read(root.join(SOURCE)).unwrap(), OLD);
    }
}

#[test]
fn registration_is_add_only_and_aborted_seal_cannot_retry() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let fixture = fixture(&catalogue, &cancel);
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    let prepared = ready(&fixture, &opened, &cancel);
    assert!(matches!(
        catalogue.commit(prepared, &cancel, |point| {
            assert_eq!(point, CatalogueCut::Sealed);
            Err(SessionError::Cancelled)
        }),
        Err(Block::Invalid(SessionError::Cancelled))
    ));
    let path = record_path(&catalogue, &fixture);
    let original_record = fs::read(&path).unwrap();
    let name = fixture.root.file_name().unwrap().to_str().unwrap();
    let stored = catalogue.record(name).unwrap();
    assert_eq!(
        publish_record(&catalogue.records(), &format!("{name}.json"), &stored.value),
        Err(SessionError::StorageConflict)
    );
    assert_eq!(fs::read(path).unwrap(), original_record);
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), OLD);
    assert!(!fixture.path(BACKUP).exists());
    let review = only(&catalogue, &cancel).unwrap();
    assert_eq!(review.state(), Recovery::Prepared);
    assert!(matches!(
        review.restore(&cancel),
        Err(Block::Invalid(SessionError::StorageConflict))
    ));
}

#[test]
fn replaced_same_bytes_and_changed_registration_refuse_restore() {
    let cancel = AtomicBool::new(false);
    let (owner, catalogue) = create(&cancel);
    let fixture = installed(&catalogue, &cancel);
    let review = only(&catalogue, &cancel).unwrap();
    let record = record_path(&catalogue, &fixture);
    let bytes = fs::read(&record).unwrap();
    fs::rename(&record, owner.path().join("records").join("old-record")).unwrap();
    fs::write(&record, &bytes).unwrap();
    // An unreviewed record also blocks the namespace; never remove it automatically.
    assert!(matches!(
        review.restore(&cancel),
        Err(Block::UnreviewedArtifacts(_))
    ));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    // Test setup only: relocate old evidence outside the catalogue.
    let outside = tempfile::tempdir().unwrap();
    fs::rename(
        catalogue.records().join("old-record"),
        outside.path().join("old-record"),
    )
    .unwrap();

    let review = only(&catalogue, &cancel).unwrap();
    fs::rename(&record, outside.path().join("previous-record")).unwrap();
    fs::write(&record, &bytes).unwrap();
    assert!(matches!(
        review.restore(&cancel),
        Err(Block::RegistrationMismatch)
    ));
    let source = fixture.path(SOURCE);
    fs::rename(&source, outside.path().join("old-source")).unwrap();
    fs::write(&source, NEW).unwrap();
    assert!(matches!(
        only(&catalogue, &cancel),
        Err(Block::RegistrationMismatch)
    ));
    assert_eq!(fs::read(&source).unwrap(), NEW);
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
}

#[test]
fn catalogue_reports_missing_transaction_unregistered_and_malformed_records() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let missing = installed(&catalogue, &cancel);
    let orphan = fixture(&catalogue, &cancel);
    let corrupt = installed(&catalogue, &cancel);
    let missing_name = missing.root.file_name().unwrap().to_os_string();
    let orphan_name = orphan.root.file_name().unwrap().to_os_string();
    let corrupt_name = corrupt.root.file_name().unwrap().to_os_string();
    // Drop handles before moving the directory on Windows.
    let missing_root = missing.root.clone();
    drop(missing);
    let outside = tempfile::tempdir().unwrap();
    fs::rename(missing_root, outside.path().join("retained")).unwrap();
    fs::write(record_path(&catalogue, &corrupt), b"{invalid").unwrap();
    let entries = catalogue.scan(&cancel).unwrap();
    assert_eq!(entries.len(), 3);
    for entry in entries {
        if entry.name == missing_name {
            assert!(matches!(entry.result, Err(Block::MissingTransaction)));
        } else if entry.name == orphan_name {
            assert!(matches!(entry.result, Err(Block::MissingRegistration)));
        } else {
            assert_eq!(entry.name, corrupt_name);
            assert!(matches!(
                entry.result,
                Err(Block::Invalid(SessionError::InvalidQuery))
            ));
        }
    }
    assert_eq!(fs::read(orphan.path(SOURCE)).unwrap(), OLD);
    assert_eq!(fs::read(corrupt.path(SOURCE)).unwrap(), NEW);
    assert_eq!(
        fs::read(outside.path().join("retained").join(BACKUP)).unwrap(),
        OLD
    );
}

#[test]
fn copied_namespace_and_missing_lock_are_not_repaired() {
    let cancel = AtomicBool::new(false);
    let (owner, catalogue) = create(&cancel);
    let copy = tempfile::tempdir().unwrap();
    fs::create_dir(copy.path().join(RECORDS)).unwrap();
    fs::create_dir(copy.path().join(TRANSACTIONS)).unwrap();
    fs::copy(owner.path().join(NAMESPACE), copy.path().join(NAMESPACE)).unwrap();
    fs::copy(
        owner.path().join(CATALOGUE_LOCK),
        copy.path().join(CATALOGUE_LOCK),
    )
    .unwrap();
    assert!(matches!(
        Catalogue::open(copy.path(), &cancel),
        Err(Block::RegistrationMismatch)
    ));
    drop(catalogue);
    fs::remove_file(owner.path().join(CATALOGUE_LOCK)).unwrap();
    assert!(Catalogue::open(owner.path(), &cancel).is_err());
    assert!(!owner.path().join(CATALOGUE_LOCK).exists());
}

#[test]
fn lock_contention_bounds_and_cancellation_retain_all_evidence() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let first = installed(&catalogue, &cancel);
    let lock = catalogue.lock(&cancel).unwrap();
    assert!(matches!(
        catalogue.scan(&cancel),
        Err(Block::Invalid(SessionError::Busy))
    ));
    drop(lock);
    cancel.store(true, std::sync::atomic::Ordering::Relaxed);
    assert!(matches!(
        catalogue.scan(&cancel),
        Err(Block::Invalid(SessionError::Cancelled))
    ));
    cancel.store(false, std::sync::atomic::Ordering::Relaxed);
    for _ in 1..MAX_TRANSACTIONS {
        drop(fixture(&catalogue, &cancel));
    }
    assert!(matches!(
        catalogue.new_fixture(OLD, &cancel),
        Err(Block::Invalid(SessionError::StorageLimit))
    ));
    assert_eq!(catalogue.scan(&cancel).unwrap().len(), MAX_TRANSACTIONS);
    assert_eq!(fs::read(first.path(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(first.path(BACKUP)).unwrap(), OLD);
}

#[test]
fn journal_replacement_after_seal_blocks_without_backup_or_mutation() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let fixture = fixture(&catalogue, &cancel);
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    let outside = tempfile::tempdir().unwrap();
    assert!(matches!(
        catalogue.commit(ready(&fixture, &opened, &cancel), &cancel, |point| {
            assert_eq!(point, CatalogueCut::Sealed);
            let path = fixture.path(JOURNAL);
            let bytes = fs::read(&path)?;
            fs::rename(&path, outside.path().join("original-journal"))?;
            fs::write(path, bytes)?;
            Ok(())
        }),
        Err(Block::RegistrationMismatch)
    ));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), OLD);
    assert!(!fixture.path(BACKUP).exists());
    assert!(matches!(
        only(&catalogue, &cancel),
        Err(Block::RegistrationMismatch)
    ));
}

#[test]
fn sealed_directory_identity_cannot_be_substituted_across_fresh_catalogue_open() {
    let cancel = AtomicBool::new(false);
    let (owner, catalogue) = create(&cancel);
    let fixture = installed(&catalogue, &cancel);
    let root = fixture.root.clone();
    drop(fixture);
    drop(catalogue);
    let outside = tempfile::tempdir().unwrap();
    let original = outside.path().join("original-transaction");
    fs::rename(&root, &original).unwrap();
    fs::create_dir(&root).unwrap();
    for entry in fs::read_dir(&original).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), root.join(entry.file_name())).unwrap();
    }
    let fresh = Catalogue::open(owner.path(), &cancel).unwrap();
    assert!(matches!(
        only(&fresh, &cancel),
        Err(Block::RegistrationMismatch)
    ));
    assert_eq!(fs::read(root.join(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(original.join(BACKUP)).unwrap(), OLD);
}

#[test]
fn prepared_fixture_in_another_namespace_never_acquires_catalogue_authority() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let (_other_owner, other) = create(&cancel);
    let fixture = fixture(&other, &cancel);
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    assert!(matches!(
        catalogue.commit(ready(&fixture, &opened, &cancel), &cancel, |_| Ok(())),
        Err(Block::RegistrationMismatch)
    ));
    assert!(catalogue.scan(&cancel).unwrap().is_empty());
    assert!(matches!(
        only(&other, &cancel),
        Err(Block::MissingRegistration)
    ));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), OLD);
    assert!(!fixture.path(BACKUP).exists());
}

#[test]
fn lost_registration_after_backup_never_replaces_source() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let fixture = fixture(&catalogue, &cancel);
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    let record = record_path(&catalogue, &fixture);
    let outside = tempfile::tempdir().unwrap();
    assert!(matches!(
        catalogue.commit(ready(&fixture, &opened, &cancel), &cancel, |point| {
            if point == CatalogueCut::Transaction(Cut::BackupDurable) {
                fs::rename(&record, outside.path().join("retained-registration"))?;
            }
            Ok(())
        }),
        Err(Block::Invalid(SessionError::StorageConflict))
    ));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), OLD);
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
    assert_eq!(fs::read(fixture.path(CANDIDATE)).unwrap(), NEW);
    assert!(matches!(
        only(&catalogue, &cancel),
        Err(Block::MissingRegistration)
    ));
    assert!(outside.path().join("retained-registration").is_file());
}

#[test]
fn lost_registration_after_replacement_does_not_report_success_or_remove_backup() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let fixture = fixture(&catalogue, &cancel);
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    let record = record_path(&catalogue, &fixture);
    let outside = tempfile::tempdir().unwrap();
    assert!(matches!(
        catalogue.commit(ready(&fixture, &opened, &cancel), &cancel, |point| {
            if point == CatalogueCut::Transaction(Cut::Replaced) {
                fs::rename(&record, outside.path().join("retained-registration"))?;
            }
            Ok(())
        }),
        Err(Block::MissingRegistration)
    ));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
    assert!(matches!(
        only(&catalogue, &cancel),
        Err(Block::MissingRegistration)
    ));
    assert!(outside.path().join("retained-registration").is_file());
}
