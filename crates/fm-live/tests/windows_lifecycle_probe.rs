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
