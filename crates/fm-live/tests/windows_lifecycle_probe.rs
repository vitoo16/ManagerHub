#![cfg(windows)]

use managerhub_fm_live::{
    Admission, LiveError, MAX_PLAYER_PROJECTIONS, ObservationCheck, ObservationMode, PlayerFields,
    check_observation, discover_with_mode,
};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

fn check_label(result: ObservationCheck) -> &'static str {
    match result {
        ObservationCheck::Matched => "matched",
        ObservationCheck::DateChanged(_) => "date-changed",
        ObservationCheck::Expired => "expired",
        ObservationCheck::Rejected(_) => "rejected",
    }
}

#[test]
#[ignore = "requires an operator-controlled reload between disposable FM2013 careers"]
fn reload_rejects_an_in_flight_field_fold() {
    assert_eq!(std::env::var("MANAGERHUB_QA_LIFECYCLE").as_deref(), Ok("1"));
    let cancel = AtomicBool::new(false);
    let origin = Instant::now();
    let Admission::Observed(observation) =
        discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected an admitted disposable FM2013 career");
    };
    let ticket = observation.ticket();
    let mut cohort: Vec<_> = observation
        .roster()
        .players()
        .iter()
        .take(MAX_PLAYER_PROJECTIONS + 1)
        .map(|player| player.uid())
        .collect();
    cohort.sort_unstable();
    assert_eq!(cohort.len(), MAX_PLAYER_PROJECTIONS + 1);

    let mut reduced = 0;
    let result = observation.fold_player_projections(
        &cohort,
        PlayerFields::RATINGS,
        (),
        &cancel,
        |_, batch| {
            reduced += batch.rows().len();
            assert_eq!(reduced, MAX_PLAYER_PROJECTIONS);
            assert_eq!(
                check_observation(ticket, &cancel),
                ObservationCheck::Matched
            );
            println!(
                "event=reload-window-open elapsed_ms={} local_generation={} reduced={reduced}",
                origin.elapsed().as_millis(),
                ticket.generation()
            );
            let deadline = Instant::now() + Duration::from_secs(50);
            loop {
                let outcome = check_observation(ticket, &cancel);
                if outcome != ObservationCheck::Matched {
                    assert_ne!(outcome, ObservationCheck::Expired);
                    println!(
                        "event=source-changed elapsed_ms={} outcome={}",
                        origin.elapsed().as_millis(),
                        check_label(outcome)
                    );
                    return Ok(());
                }
                assert!(Instant::now() < deadline, "reload was not observed");
                thread::sleep(Duration::from_millis(250));
            }
        },
    );
    let error = result.expect_err("the old fold returned a result after source change");
    assert!(matches!(
        error.error,
        LiveError::CareerChanged
            | LiveError::ChangingDate
            | LiveError::ProcessChanged
            | LiveError::NoStableCareer
    ));
    assert_eq!(error.coverage.processed, MAX_PLAYER_PROJECTIONS);
    println!(
        "event=fold-rejected elapsed_ms={} category={:?} processed={reduced}",
        origin.elapsed().as_millis(),
        error.error
    );
}

#[test]
#[ignore = "operator-controlled read-only QA probe for a disposable FM2013 career"]
fn observe_bounded_lifecycle_during_local_qa() {
    assert_eq!(
        std::env::var("MANAGERHUB_QA_LIFECYCLE").as_deref(),
        Ok("1"),
        "enable the probe only for a disposable QA career"
    );
    let origin = Instant::now();
    let cancel = AtomicBool::new(false);
    let elapsed = || origin.elapsed().as_micros();
    println!("event=observation-start elapsed_us={}", elapsed());
    let Admission::Observed(observation) =
        discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected an admitted disposable FM2013 career");
    };
    let ticket = observation.ticket();
    let generation = ticket.generation();
    println!(
        "event=observation-ready elapsed_us={} local_generation={} timing={:?}",
        elapsed(),
        generation,
        observation.acquisition_timing()
    );

    let mut cohort: Vec<_> = observation
        .roster()
        .players()
        .iter()
        .take(2 * MAX_PLAYER_PROJECTIONS)
        .map(|player| player.uid())
        .collect();
    cohort.sort_unstable();
    assert!(
        !cohort.is_empty(),
        "expected a nonempty observed player index"
    );
    for sample in 1..=5 {
        let fold_started = Instant::now();
        println!(
            "event=query-start elapsed_us={} sample={sample} count={}",
            elapsed(),
            cohort.len()
        );
        let mut previous = Instant::now();
        let mut measurements = Vec::with_capacity(2);
        let folded = observation.fold_player_projections(
            &cohort,
            PlayerFields::RATINGS,
            0,
            &cancel,
            |count, batch| {
                let validated = Instant::now();
                let read_through_validation = validated.duration_since(previous);
                *count += batch.rows().len();
                previous = Instant::now();
                measurements.push((
                    validated.duration_since(origin),
                    batch.rows().len(),
                    read_through_validation,
                    previous.duration_since(validated),
                ));
                Ok(())
            },
        );
        let duration = fold_started.elapsed();
        for (at, rows, read, reduce) in measurements {
            assert!(rows <= MAX_PLAYER_PROJECTIONS);
            println!(
                "event=batch-validated elapsed_us={} sample={sample} count={rows} read_through_validation_us={} reducer_us={}",
                at.as_micros(),
                read.as_micros(),
                reduce.as_micros()
            );
        }
        match folded {
            Ok(count) => {
                assert_eq!(count, cohort.len());
                println!(
                    "event=query-complete elapsed_us={} sample={sample} duration_us={} count={count}",
                    (fold_started.duration_since(origin) + duration).as_micros(),
                    duration.as_micros()
                );
            }
            Err(failure) => {
                println!(
                    "event=query-rejected elapsed_us={} category={:?} progress={:?}",
                    elapsed(),
                    failure.error,
                    failure.coverage
                );
                panic!("ordinary QA query rejected");
            }
        }
    }

    let aborted = observation.fold_player_projections(
        &cohort[..1],
        PlayerFields::RATINGS,
        (),
        &cancel,
        |_, _| {
            println!("event=cancellation-requested elapsed_us={}", elapsed());
            cancel.store(true, Ordering::Release);
            Ok(())
        },
    );
    assert!(matches!(aborted, Err(failure) if failure.error == LiveError::Cancelled));
    println!("event=cancellation-acknowledged elapsed_us={}", elapsed());
    cancel.store(false, Ordering::Release);

    for sample in 0..=8 {
        let result = check_observation(ticket, &cancel);
        println!(
            "event=heartbeat elapsed_us={} local_generation={} outcome={}",
            elapsed(),
            generation,
            check_label(result)
        );
        if result != ObservationCheck::Matched {
            println!("event=source-rejected elapsed_us={}", elapsed());
            break;
        }
        if sample < 8 {
            thread::sleep(Duration::from_secs(5));
        }
    }
    drop(observation);
    println!("event=observation-released elapsed_us={}", elapsed());
}

/// Deliberately miss every transient loading state. The operator must complete
/// the requested reload and return to the same date before the quiet gap ends.
#[test]
#[ignore = "operator-controlled settled reload of a disposable FM2013 career"]
fn settled_reload_invalidates_previous_read_paths() {
    check_settled_paths(true);
}

#[test]
#[ignore = "keep the disposable FM2013 career unchanged during the quiet gap"]
fn settled_unchanged_career_preserves_read_paths() {
    check_settled_paths(false);
}

fn check_settled_paths(reload: bool) {
    use managerhub_fm_live::refresh_observation;
    assert_eq!(std::env::var("MANAGERHUB_QA_LIFECYCLE").as_deref(), Ok("1"));
    let cancel = AtomicBool::new(false);
    let observe = || {
        let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
        else {
            panic!("expected one loaded disposable career")
        };
        obs
    };
    let before = observe();
    let uid = before.roster().players().first().unwrap().uid();
    let prepare = || {
        before
            .prepare_players(&[uid], PlayerFields::RATINGS)
            .unwrap()
    };
    let job = prepare();
    assert!(prepare().read(&cancel).is_ok());
    assert_eq!(
        check_observation(before.ticket(), &cancel),
        ObservationCheck::Matched
    );
    println!(
        "event=quiet-gap-start seconds=60 date={} count={}",
        before.candidate_game_date(),
        before.roster().players().len()
    );
    thread::sleep(Duration::from_secs(60));
    let after = observe();
    assert_eq!(before.pid(), after.pid());
    assert_eq!(before.candidate_game_date(), after.candidate_game_date());
    assert_eq!(
        before.roster().players().len(),
        after.roster().players().len()
    );
    assert_eq!(
        check_observation(after.ticket(), &cancel),
        ObservationCheck::Matched
    );
    assert!(
        after
            .prepare_players(&[uid], PlayerFields::RATINGS)
            .unwrap()
            .read(&cancel)
            .is_ok()
    );
    let heartbeat = check_observation(before.ticket(), &cancel);
    let stale_job = job.read(&cancel).err();
    let refresh = match refresh_observation(before.ticket(), &cancel) {
        Admission::Rejected(error) => Some(error),
        Admission::Observed(_) => None,
        _ => panic!("refresh did not return a definitive admission result"),
    };
    println!("event=settled heartbeat={heartbeat:?} job={stale_job:?} refresh={refresh:?}");
    assert!(!before.ticket().expired());
    if !reload {
        assert_eq!(heartbeat, ObservationCheck::Matched);
        assert_eq!(stale_job, None);
        assert_eq!(refresh, None);
        return;
    }
    assert_eq!(
        heartbeat,
        ObservationCheck::Rejected(LiveError::CareerChanged)
    );
    assert_eq!(stale_job, Some(LiveError::CareerChanged));
    assert_eq!(refresh, Some(LiveError::CareerChanged));
}

#[test]
#[ignore = "requires the unedited disposable Watford B fixture"]
fn watford_passing_is_stable_across_fresh_reads() {
    assert_eq!(std::env::var("MANAGERHUB_QA_LIFECYCLE").as_deref(), Ok("1"));
    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected the loaded Watford B fixture")
    };
    assert_eq!(obs.candidate_game_date().to_string(), "2012-07-17");
    assert_eq!(obs.roster().players().len(), 5087);
    let read = || {
        obs.prepare_players(&[66], PlayerFields::RATINGS.with(PlayerFields::ABILITY))
            .unwrap()
            .read_for_review(&cancel)
            .unwrap()
    };
    let first = read();
    let second = read();
    for projection in [&first, &second] {
        let [row] = projection.rows() else {
            panic!("expected one player")
        };
        assert_eq!(row.uid(), 66);
        let passing = obs
            .roster()
            .ratings_for(row)
            .unwrap()
            .find(|(field, _)| field.key() == "passing")
            .unwrap()
            .1;
        println!("uid=66 passing={passing}");
        assert_eq!(passing, 14);
    }
    assert!(
        first.rows()[0]
            .editor_values()
            .unwrap()
            .same_rating_inputs(second.rows()[0].editor_values().unwrap())
    );
    assert_eq!(
        check_observation(obs.ticket(), &cancel),
        ObservationCheck::Matched
    );
}

#[test]
#[ignore = "reload Watford B once during the announced observation window"]
fn watford_review_rejects_reload() {
    assert_eq!(std::env::var("MANAGERHUB_QA_LIFECYCLE").as_deref(), Ok("1"));
    let cancel = AtomicBool::new(false);
    let observe = || {
        let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
        else {
            panic!("expected Watford B");
        };
        assert_eq!(obs.candidate_game_date().to_string(), "2012-07-17");
        assert_eq!(obs.roster().players().len(), 5087);
        obs
    };
    let before = observe();
    let fields = PlayerFields::RATINGS.with(PlayerFields::ABILITY);
    let prepare = || before.prepare_players(&[66], fields).unwrap();
    let queued = prepare();
    prepare().read_for_review(&cancel).unwrap();
    println!("event=reload-now seconds=45");
    let start = Instant::now();
    let mut rejection = None;
    while start.elapsed() < Duration::from_secs(45) {
        thread::sleep(Duration::from_millis(500));
        if let Err(error) = prepare().read_for_review(&cancel) {
            println!("first rejection after {:?}: {error:?}", start.elapsed());
            rejection = Some(error);
            break;
        }
    }
    assert!(rejection.is_some(), "no rejection during reload window");
    thread::sleep(Duration::from_secs(12));
    let after = observe();
    assert_eq!(after.pid(), before.pid());
    after
        .prepare_players(&[66], fields)
        .unwrap()
        .read_for_review(&cancel)
        .unwrap();
    assert!(!before.ticket().expired());
    assert_eq!(
        queued.read_for_review(&cancel).unwrap_err(),
        LiveError::CareerChanged
    );
}
