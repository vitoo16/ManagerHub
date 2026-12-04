use super::super::tests::{create, fixture, installed, record_path};
use super::*;
use crate::writer_candidate::tests::{NEW, OLD, ready};
use std::time::{Duration, Instant};

const TIMEOUT: Duration = Duration::from_secs(30);

fn wait(worker: &mut Worker) -> Outcome {
    let start = Instant::now();
    loop {
        if let Some(outcome) = worker.poll().unwrap() {
            assert_eq!(worker.poll(), Ok(None));
            return outcome;
        }
        assert!(start.elapsed() < TIMEOUT, "recovery worker timed out");
        thread::sleep(Duration::from_millis(1));
    }
}

fn report(worker: &mut Worker) -> Vec<Observation> {
    let Outcome::Scanned(Ok(report)) = wait(worker) else {
        panic!("expected complete report")
    };
    report
}

fn only_review(worker: &mut Worker) -> ReviewId {
    let observations = report(worker);
    assert_eq!(observations.len(), 1);
    observations[0].review.unwrap()
}

fn await_shutdown(worker: &Worker) {
    let start = Instant::now();
    while !worker.finished() {
        assert!(start.elapsed() < TIMEOUT, "worker did not stop");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn empty_startup_is_observational_and_worker_stops_without_background_polling() {
    let cancel = AtomicBool::new(false);
    let (owner, catalogue) = create(&cancel);
    let marker = fs::read(owner.path().join(NAMESPACE)).unwrap();
    let mut worker = Worker::start(catalogue).unwrap();
    assert_eq!(worker.refresh(), Err(SessionError::Busy));
    assert!(report(&mut worker).is_empty());
    assert!(!worker.cancel());
    worker.refresh().unwrap();
    assert!(report(&mut worker).is_empty());
    assert_eq!(fs::read(owner.path().join(NAMESPACE)).unwrap(), marker);
    assert_eq!(fs::read_dir(owner.path().join(RECORDS)).unwrap().count(), 0);
    assert_eq!(
        fs::read_dir(owner.path().join(TRANSACTIONS))
            .unwrap()
            .count(),
        0
    );
    worker.request_shutdown().unwrap();
    await_shutdown(&worker);
    assert_eq!(worker.refresh(), Err(SessionError::Io));
    assert_eq!(worker.poll(), Ok(None));
}

#[test]
fn mixed_report_exposes_only_eligible_review_and_never_mutates_until_confirmation() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let valid = installed(&catalogue, &cancel);
    let unregistered = fixture(&catalogue, &cancel);
    let prepared = fixture(&catalogue, &cancel);
    let opened = required(&prepared.path(SOURCE), &cancel).unwrap();
    assert!(matches!(
        catalogue.commit(ready(&prepared, &opened, &cancel), &cancel, |cut| {
            if cut == CatalogueCut::Sealed {
                Err(SessionError::Io)
            } else {
                Ok(())
            }
        }),
        Err(Block::Invalid(SessionError::Io))
    ));
    let unknown = installed(&catalogue, &cancel);
    let unknown_path = unknown.path("private-unknown-artifact.bin");
    fs::write(&unknown_path, b"retain").unwrap();
    let record = record_path(&catalogue, &valid);
    let raw = fs::read(&record).unwrap();
    let mut worker = Worker::start(catalogue).unwrap();
    let rows = report(&mut worker);
    assert_eq!(rows.len(), 4);
    assert!(
        rows.iter()
            .any(|row| row.state == Err(Blocked::MissingRegistration) && row.review.is_none())
    );
    assert!(
        rows.iter()
            .any(|row| row.state == Ok(Recovery::Prepared) && row.review.is_none())
    );
    assert!(
        rows.iter()
            .any(|row| row.state == Err(Blocked::UnreviewedArtifacts) && row.review.is_none())
    );
    assert_eq!(rows.iter().filter_map(|row| row.review).count(), 1);
    // Boundary report has no artifact name/paths, digests or retained secret.
    assert!(!format!("{rows:?}").contains("private-unknown-artifact"));
    let id = rows.iter().find_map(|row| row.review).unwrap();
    let forged = ReviewId {
        generation: id.generation,
        row: rows.iter().position(|row| row.review.is_none()).unwrap(),
    };
    assert_eq!(
        worker.confirm_restore(forged),
        Err(SessionError::StalePreview)
    );
    assert_eq!(fs::read(valid.path(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(unregistered.path(SOURCE)).unwrap(), OLD);
    assert_eq!(fs::read(prepared.path(SOURCE)).unwrap(), OLD);
    assert_eq!(fs::read(unknown.path(SOURCE)).unwrap(), NEW);
    worker.confirm_restore(id).unwrap();
    assert_eq!(worker.refresh(), Err(SessionError::Busy));
    assert_eq!(
        wait(&mut worker),
        Outcome::Restored(Ok(Recovery::OriginalPreserved))
    );
    assert_eq!(worker.confirm_restore(id), Err(SessionError::StalePreview));
    assert_eq!(fs::read(valid.path(SOURCE)).unwrap(), OLD);
    assert_eq!(fs::read(valid.path(BACKUP)).unwrap(), OLD);
    assert_eq!(fs::read(&record).unwrap(), raw);
    assert_eq!(fs::read(&unknown_path).unwrap(), b"retain");
    assert_eq!(fs::read(unknown.path(SOURCE)).unwrap(), NEW);
    worker.refresh().unwrap();
    assert!(report(&mut worker).iter().all(|row| row.review.is_none()));
}

#[test]
fn refresh_and_independent_worker_never_authorize_an_old_or_foreign_id() {
    let cancel = AtomicBool::new(false);
    let (owner, catalogue) = create(&cancel);
    let fixture = installed(&catalogue, &cancel);
    let mut worker = Worker::start(catalogue).unwrap();
    let old = only_review(&mut worker);
    worker.refresh().unwrap();
    assert_eq!(worker.confirm_restore(old), Err(SessionError::Busy));
    let fresh = only_review(&mut worker);
    assert_ne!(fresh, old);
    assert_eq!(worker.confirm_restore(old), Err(SessionError::StalePreview));
    let mut other = Worker::start(Catalogue::open(owner.path(), &cancel).unwrap()).unwrap();
    let foreign = only_review(&mut other);
    assert_ne!(foreign, fresh);
    assert_eq!(
        worker.confirm_restore(foreign),
        Err(SessionError::StalePreview)
    );
    assert_eq!(
        other.confirm_restore(fresh),
        Err(SessionError::StalePreview)
    );
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    worker.confirm_restore(fresh).unwrap();
    assert_eq!(
        wait(&mut worker),
        Outcome::Restored(Ok(Recovery::OriginalPreserved))
    );
    // The other worker's valid older observation is now stale on disk.
    other.confirm_restore(foreign).unwrap();
    assert!(matches!(wait(&mut other), Outcome::Restored(Err(_))));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), OLD);
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
}

#[test]
fn confirmation_consumes_all_rows_even_if_restore_fails() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let a = installed(&catalogue, &cancel);
    let b = installed(&catalogue, &cancel);
    // Corrupt neither until the complete scan has been observed.
    let mut worker = Worker::start(catalogue).unwrap();
    let ids: Vec<_> = report(&mut worker)
        .into_iter()
        .filter_map(|entry| entry.review)
        .collect();
    assert_eq!(ids.len(), 2);
    let (first, second) = if a.root < b.root { (&a, &b) } else { (&b, &a) };
    fs::write(first.path(SOURCE), b"external change").unwrap();
    worker.confirm_restore(ids[0]).unwrap();
    assert!(matches!(wait(&mut worker), Outcome::Restored(Err(_))));
    assert_eq!(
        worker.confirm_restore(ids[0]),
        Err(SessionError::StalePreview)
    );
    assert_eq!(
        worker.confirm_restore(ids[1]),
        Err(SessionError::StalePreview)
    );
    assert_eq!(fs::read(first.path(SOURCE)).unwrap(), b"external change");
    assert_eq!(fs::read(first.path(BACKUP)).unwrap(), OLD);
    assert_eq!(fs::read(second.path(SOURCE)).unwrap(), NEW);
    worker.refresh().unwrap();
    let remaining: Vec<_> = report(&mut worker)
        .into_iter()
        .filter_map(|entry| entry.review)
        .collect();
    assert_eq!(remaining.len(), 1);
    worker.confirm_restore(remaining[0]).unwrap();
    assert_eq!(
        wait(&mut worker),
        Outcome::Restored(Ok(Recovery::OriginalPreserved))
    );
    assert_eq!(fs::read(second.path(SOURCE)).unwrap(), OLD);
}

#[test]
fn same_bytes_replaced_record_invalidates_review_before_explicit_restore() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let fixture = installed(&catalogue, &cancel);
    let record = record_path(&catalogue, &fixture);
    let raw = fs::read(&record).unwrap();
    let mut worker = Worker::start(catalogue).unwrap();
    let id = only_review(&mut worker);
    // Keep the old object outside the namespace to prevent identity reuse.
    let displaced = tempfile::tempdir().unwrap();
    fs::rename(&record, displaced.path().join("old-record.json")).unwrap();
    fs::write(&record, &raw).unwrap();
    worker.confirm_restore(id).unwrap();
    assert_eq!(
        wait(&mut worker),
        Outcome::Restored(Err(Blocked::RegistrationMismatch))
    );
    assert_eq!(worker.confirm_restore(id), Err(SessionError::StalePreview));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
    assert_eq!(fs::read(&record).unwrap(), raw);
}

#[test]
fn busy_catalogue_and_transaction_fail_closed_without_implicit_retry() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let fixture = installed(&catalogue, &cancel);
    let held = catalogue.lock(&cancel).unwrap();
    let mut worker = Worker::start(catalogue).unwrap();
    assert_eq!(
        wait(&mut worker),
        Outcome::Scanned(Err(Blocked::Invalid(SessionError::Busy)))
    );
    drop(held);
    let lock = existing_lock(&fixture).unwrap();
    worker.refresh().unwrap();
    assert_eq!(
        report(&mut worker),
        vec![Observation {
            state: Err(Blocked::Invalid(SessionError::Busy)),
            review: None
        }]
    );
    drop(lock);
    assert_eq!(worker.poll(), Ok(None)); // releasing a lock is not an automatic retry
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    worker.refresh().unwrap();
    let id = only_review(&mut worker);
    worker.confirm_restore(id).unwrap();
    assert_eq!(
        wait(&mut worker),
        Outcome::Restored(Ok(Recovery::OriginalPreserved))
    );
}

#[test]
fn cancellation_before_publication_discards_even_a_completed_scan() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let fixture = installed(&catalogue, &cancel);
    let mut worker = Worker::start(catalogue).unwrap();
    // Wait for the actual worker reply without publishing it. Deterministic
    // late-cancellation race: same accept path as the public nonblocking poll.
    let completed = worker
        .outcomes
        .as_ref()
        .unwrap()
        .recv_timeout(TIMEOUT)
        .unwrap();
    let Outcome::Scanned(Ok(rows)) = &completed else {
        panic!("expected successful scan")
    };
    let id = rows[0].review.unwrap();
    assert!(worker.cancel());
    assert_eq!(
        worker.accept(completed).unwrap(),
        Outcome::Scanned(Err(Blocked::Invalid(SessionError::Cancelled)))
    );
    assert_eq!(worker.confirm_restore(id), Err(SessionError::StalePreview));
    assert_eq!(worker.poll(), Ok(None));
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    worker.refresh().unwrap();
    assert_ne!(only_review(&mut worker), id);
}

#[test]
fn late_restore_cancel_never_discards_verified_mutation_and_shutdown_waits_for_outcome() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let fixture = installed(&catalogue, &cancel);
    let mut worker = Worker::start(catalogue).unwrap();
    let id = only_review(&mut worker);
    worker.confirm_restore(id).unwrap();
    let completed = worker
        .outcomes
        .as_ref()
        .unwrap()
        .recv_timeout(TIMEOUT)
        .unwrap();
    assert_eq!(
        completed,
        Outcome::Restored(Ok(Recovery::OriginalPreserved))
    );
    assert_eq!(worker.request_shutdown(), Err(SessionError::Busy));
    assert!(worker.cancel());
    assert_eq!(
        worker.accept(completed).unwrap(),
        Outcome::Restored(Ok(Recovery::OriginalPreserved))
    );
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), OLD);
    worker.request_shutdown().unwrap();
    await_shutdown(&worker);
}

#[test]
fn shutdown_cancels_scan_and_joins_without_removing_evidence() {
    let cancel = AtomicBool::new(false);
    let (owner, catalogue) = create(&cancel);
    let fixture = installed(&catalogue, &cancel);
    let record = record_path(&catalogue, &fixture);
    let raw = fs::read(&record).unwrap();
    let mut worker = Worker::start(catalogue).unwrap();
    worker.request_shutdown().unwrap();
    await_shutdown(&worker);
    assert_eq!(worker.poll(), Ok(None));
    drop(worker);
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), NEW);
    assert_eq!(fs::read(record).unwrap(), raw);
    // The worker has released the existing catalogue/transaction locks.
    let mut fresh = Worker::start(Catalogue::open(owner.path(), &cancel).unwrap()).unwrap();
    assert_eq!(
        report(&mut fresh)[0].state,
        Ok(Recovery::ReplacementBytesMatch)
    );
}

#[test]
fn oversized_catalogue_is_an_explicit_global_error_not_a_partial_success() {
    let cancel = AtomicBool::new(false);
    let (owner, catalogue) = create(&cancel);
    for i in 0..=MAX_TRANSACTIONS {
        fs::create_dir(owner.path().join(TRANSACTIONS).join(format!("txn-{i:012}"))).unwrap();
    }
    let mut worker = Worker::start(catalogue).unwrap();
    assert_eq!(
        wait(&mut worker),
        Outcome::Scanned(Err(Blocked::Invalid(SessionError::StorageLimit)))
    );
    assert_eq!(
        fs::read_dir(owner.path().join(TRANSACTIONS))
            .unwrap()
            .count(),
        MAX_TRANSACTIONS + 1
    );
    assert_eq!(fs::read_dir(owner.path().join(RECORDS)).unwrap().count(), 0);
}

#[test]
fn missing_source_is_restored_only_after_explicit_opaque_confirmation() {
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let fixture = installed(&catalogue, &cancel);
    fs::remove_file(fixture.path(SOURCE)).unwrap();
    let mut worker = Worker::start(catalogue).unwrap();
    let rows = report(&mut worker);
    assert_eq!(rows[0].state, Ok(Recovery::RestoreAvailable));
    assert!(!fixture.path(SOURCE).exists());
    worker.confirm_restore(rows[0].review.unwrap()).unwrap();
    assert_eq!(
        wait(&mut worker),
        Outcome::Restored(Ok(Recovery::OriginalPreserved))
    );
    assert_eq!(fs::read(fixture.path(SOURCE)).unwrap(), OLD);
    assert_eq!(fs::read(fixture.path(BACKUP)).unwrap(), OLD);
}

#[test]
fn worker_reopens_actual_draft_process_crashes_without_receipt_or_auto_restore() {
    let cancel = AtomicBool::new(false);
    for (cut, state) in [
        ("prepared", Err(Blocked::MissingRegistration)),
        ("backup", Ok(Recovery::BackupReady)),
        ("replaced", Ok(Recovery::ReplacementBytesMatch)),
    ] {
        let (owner, catalogue) = create(&cancel);
        drop(catalogue);
        // Reuse the existing real SelectionSession/draft subprocess, not a
        // fake report or a second fixture encoder/transaction implementation.
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "writer_candidate::admission::tests::abrupt_draft_commit_exits_reopen_with_no_session_or_receipt_authority"])
            .env("MANAGERHUB_D4_DRAFT_ROOT", owner.path())
            .env("MANAGERHUB_D4_DRAFT_CUT", cut)
            .output().unwrap();
        assert_eq!(output.status.code(), Some(79), "{output:?}");
        let transaction = fs::read_dir(owner.path().join(TRANSACTIONS))
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        let source = transaction.join(SOURCE);
        let before = fs::read(&source).unwrap();
        let mut worker = Worker::start(Catalogue::open(owner.path(), &cancel).unwrap()).unwrap();
        let rows = report(&mut worker);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].state, state);
        assert_eq!(fs::read(&source).unwrap(), before);
        if cut == "replaced" {
            let backup = fs::read(transaction.join(BACKUP)).unwrap();
            assert_ne!(backup, before);
            worker.confirm_restore(rows[0].review.unwrap()).unwrap();
            assert_eq!(
                wait(&mut worker),
                Outcome::Restored(Ok(Recovery::OriginalPreserved))
            );
            assert_eq!(fs::read(&source).unwrap(), backup);
        } else {
            assert!(rows[0].review.is_none());
            assert_eq!(fs::read(&source).unwrap(), before);
        }
    }
}

#[test]
#[ignore = "Run the bounded asynchronous recovery scan resource probe explicitly in Release"]
fn streamed_recovery_worker_resource_probe() {
    use std::io::{Cursor, Seek, SeekFrom};
    const BYTES: u64 = 64 * 1024 * 1024;
    let input = |last| {
        std::io::repeat(0x55)
            .take(BYTES - 1)
            .chain(Cursor::new([last]))
    };
    let cancel = AtomicBool::new(false);
    let (_owner, catalogue) = create(&cancel);
    let fixture = catalogue.new_fixture(input(0x55), &cancel).unwrap();
    let opened = required(&fixture.path(SOURCE), &cancel).unwrap();
    let prepared = fixture
        .prepare(
            &opened,
            input(0x77),
            |before, after, _| {
                assert_eq!(
                    (before.metadata()?.len(), after.metadata()?.len()),
                    (BYTES, BYTES)
                );
                before.seek(SeekFrom::End(-1))?;
                after.seek(SeekFrom::End(-1))?;
                let mut old = [0];
                let mut new = [0];
                before.read_exact(&mut old)?;
                after.read_exact(&mut new)?;
                assert_eq!((old, new), ([0x55], [0x77]));
                Ok(())
            },
            &cancel,
        )
        .unwrap();
    let installed = catalogue.commit(prepared, &cancel, |_| Ok(())).unwrap();
    let start = Instant::now();
    let mut worker = Worker::start(catalogue).unwrap();
    let dispatch_us = start.elapsed().as_micros();
    let id = only_review(&mut worker);
    let scan_ms = start.elapsed().as_millis();
    worker.refresh().unwrap();
    let start = Instant::now();
    assert!(worker.cancel());
    assert_eq!(
        wait(&mut worker),
        Outcome::Scanned(Err(Blocked::Invalid(SessionError::Cancelled)))
    );
    let cancel_ms = start.elapsed().as_millis();
    assert_eq!(worker.confirm_restore(id), Err(SessionError::StalePreview));
    let start = Instant::now();
    worker.request_shutdown().unwrap();
    await_shutdown(&worker);
    let shutdown_ms = start.elapsed().as_millis();
    assert_eq!(fixture.inspect(&cancel).unwrap(), installed);
    println!(
        "fixture_bytes={BYTES} dispatch_us={dispatch_us} scan_ms={scan_ms} cancel_ms={cancel_ms} shutdown_ms={shutdown_ms}"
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
