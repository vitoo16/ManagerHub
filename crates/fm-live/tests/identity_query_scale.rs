#![cfg(feature = "test-fixtures")]

use managerhub_fm_live::{
    CandidateKind, ObservationMode, PlayerOrder, PlayerUidLookup, RosterObservation,
    SyntheticPlayerFixture,
};
use std::{hint::black_box, sync::atomic::AtomicBool, time::Instant};

fn identities(count: u32) -> RosterObservation {
    RosterObservation::synthetic_player_fixture(
        ObservationMode::Public,
        (1..=count)
            .rev()
            .map(|uid| SyntheticPlayerFixture {
                uid,
                kind: if uid.is_multiple_of(5) {
                    CandidateKind::PlayerStaff
                } else {
                    CandidateKind::Player
                },
                name: format!("Cầu thủ {uid:06}"),
                ..SyntheticPlayerFixture::default()
            })
            .collect(),
    )
}

#[test]
fn identity_queries_keep_order_and_are_bound_to_the_original_index() {
    let roster = identities(100);
    assert!(
        matches!(roster.lookup_player_uid(99), PlayerUidLookup::Observed(row) if row.uid() == 99)
    );
    assert!(matches!(
        roster.lookup_player_uid(101),
        PlayerUidLookup::MissingFromSelectedMappings
    ));
    let job = roster
        .prepare_player_search(
            "  CẦU THỦ  ",
            Some(CandidateKind::PlayerStaff),
            PlayerOrder::Name,
        )
        .unwrap();
    let result = job.run(&AtomicBool::new(false)).unwrap();
    let page = result.page(&roster, 5, 5).unwrap();
    assert_eq!(page.total, 20);
    assert_eq!(
        page.rows.iter().map(|row| row.uid()).collect::<Vec<_>>(),
        [30, 35, 40, 45, 50]
    );
    assert!(result.page(&identities(100), 5, 5).is_none());
    assert!(result.page(&roster, 0, 101).is_none());
    let cancelled = roster
        .prepare_player_search("cầu", None, PlayerOrder::Uid)
        .unwrap();
    assert!(matches!(
        cancelled.run(&AtomicBool::new(true)),
        Err(managerhub_fm_live::LiveError::Cancelled)
    ));
}

#[test]
#[ignore = "release-mode benchmark of synthetic, address-free identities"]
fn measures_identity_queries() {
    let cancel = AtomicBool::new(false);
    for count in [10_000, 50_000, 150_000] {
        let acquire = Instant::now();
        let roster = identities(count);
        let index_us = acquire.elapsed().as_micros();
        let first = Instant::now();
        assert_eq!(roster.browse("", 0, 25).unwrap().rows.len(), 25);
        let first_page_us = first.elapsed().as_micros();
        let lookup = Instant::now();
        for i in 0..10_000 {
            assert!(black_box(roster.player((i * 1117) % count + 1)).is_some());
        }
        let lookup_ns = lookup.elapsed().as_nanos() / 10_000;
        let exact = Instant::now();
        for i in 0..1000 {
            let uid = (i * 1117) % count + 1;
            let input = format!("uid:{uid}");
            let result = roster
                .prepare_player_search(&input, None, PlayerOrder::Uid)
                .unwrap()
                .run(&cancel)
                .unwrap();
            let page = result.page(&roster, 0, 25).unwrap();
            assert_eq!(black_box(page.rows[0].uid()), uid);
        }
        let uid_query_ns = exact.elapsed().as_nanos() / 1000;
        let started = Instant::now();
        let result = roster
            .prepare_player_search("cầu thủ 0", None, PlayerOrder::Uid)
            .unwrap()
            .run(&cancel)
            .unwrap();
        let search_us = started.elapsed().as_micros();
        let page = result.page(&roster, 0, 25).unwrap();
        let total = page.total;
        let next = Instant::now();
        for i in 0..1000 {
            black_box(result.page(&roster, (i * 25) % total, 25).unwrap());
        }
        let page_ns = next.elapsed().as_nanos() / 1000;
        let abort = Instant::now();
        let job = roster
            .prepare_player_search("cầu", None, PlayerOrder::Uid)
            .unwrap();
        assert!(job.run(&AtomicBool::new(true)).is_err());
        let cancel_us = abort.elapsed().as_micros();
        let release = Instant::now();
        drop(result);
        drop(roster);
        let drop_us = release.elapsed().as_micros();
        println!(
            "{count} index_us={index_us} first_page_us={first_page_us} lookup_avg_ns={lookup_ns} uid_query_avg_ns={uid_query_ns} search_us={search_us} page_avg_ns={page_ns} cancel_us={cancel_us} drop_us={drop_us}"
        );
    }
}
