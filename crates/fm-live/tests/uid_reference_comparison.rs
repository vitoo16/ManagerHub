//! QA-only comparison against an independently collected same-career UID list.
//! No reference file or UID data enters the production runtime.
use managerhub_fm_live::CandidateKind;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq, Eq)]
struct Reference<'a> {
    build: &'a str,
    date: &'a str,
    rows: BTreeMap<u32, Option<CandidateKind>>,
    duplicates: usize,
    invalid: usize,
}

fn parse_reference(input: &str) -> Result<Reference<'_>, &'static str> {
    let mut lines = input.lines();
    let build = lines
        .next()
        .and_then(|line| line.strip_prefix("build\t"))
        .filter(|value| !value.is_empty())
        .ok_or("missing build metadata")?;
    let date = lines
        .next()
        .and_then(|line| line.strip_prefix("date\t"))
        .filter(|value| !value.is_empty())
        .ok_or("missing date metadata")?;
    if lines.next() != Some("uid\tkind") {
        return Err("expected uid/kind header");
    }
    let mut reference = Reference {
        build,
        date,
        rows: BTreeMap::new(),
        duplicates: 0,
        invalid: 0,
    };
    for line in lines {
        let row = line.split_once('\t').and_then(|(uid, kind)| {
            if uid.is_empty() || !uid.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            let uid = uid.parse::<u32>().ok().filter(|uid| *uid != 0)?;
            let kind = match kind {
                "Player" => Some(CandidateKind::Player),
                "PlayerStaff" => Some(CandidateKind::PlayerStaff),
                "Unknown" => None,
                _ => return None,
            };
            Some((uid, kind))
        });
        match row {
            Some((uid, kind)) => {
                if reference.rows.insert(uid, kind).is_some() {
                    reference.duplicates += 1;
                }
            }
            None => reference.invalid += 1,
        }
    }
    Ok(reference)
}

#[derive(Debug, PartialEq, Eq)]
struct Comparison {
    actual_unique: usize,
    reference_unique: usize,
    actual_duplicates: usize,
    actual_invalid: usize,
    missing: Vec<u32>,
    unexpected: Vec<u32>,
    class_mismatches: Vec<u32>,
    class_unknown: usize,
}

impl Comparison {
    fn uid_match(&self, reference: &Reference<'_>) -> bool {
        self.reference_unique > 0
            && reference.invalid == 0
            && reference.duplicates == 0
            && self.actual_invalid == 0
            && self.actual_duplicates == 0
            && self.missing.is_empty()
            && self.unexpected.is_empty()
    }
}

fn compare(
    reference: &Reference<'_>,
    actual: impl IntoIterator<Item = (u32, CandidateKind)>,
) -> Comparison {
    let mut rows = BTreeMap::new();
    let mut actual_duplicates = 0;
    let mut actual_invalid = 0;
    for (uid, kind) in actual {
        if uid == 0 {
            actual_invalid += 1;
        } else if rows.insert(uid, kind).is_some() {
            actual_duplicates += 1;
        }
    }
    let expected_ids: BTreeSet<_> = reference.rows.keys().copied().collect();
    let actual_ids: BTreeSet<_> = rows.keys().copied().collect();
    let mut class_mismatches = Vec::new();
    let mut class_unknown = 0;
    for uid in expected_ids.intersection(&actual_ids) {
        match reference.rows[uid] {
            Some(kind) if kind != rows[uid] => class_mismatches.push(*uid),
            None => class_unknown += 1,
            _ => {}
        }
    }
    Comparison {
        actual_unique: actual_ids.len(),
        reference_unique: expected_ids.len(),
        actual_duplicates,
        actual_invalid,
        missing: expected_ids.difference(&actual_ids).copied().collect(),
        unexpected: actual_ids.difference(&expected_ids).copied().collect(),
        class_mismatches,
        class_unknown,
    }
}

#[test]
fn equal_counts_are_not_equal_uid_sets() {
    let reference =
        parse_reference("build\tfixture\ndate\t2012-07-17\nuid\tkind\n1\tPlayer\n2\tPlayerStaff\n")
            .unwrap();
    let result = compare(
        &reference,
        [(1, CandidateKind::Player), (3, CandidateKind::PlayerStaff)],
    );
    assert_eq!(result.actual_unique, result.reference_unique);
    assert_eq!(result.missing, vec![2]);
    assert_eq!(result.unexpected, vec![3]);
    assert!(!result.uid_match(&reference));
}

#[test]
fn duplicates_invalid_rows_and_empty_reference_cannot_pass() {
    let reference = parse_reference(
        "build\tfixture\ndate\t2012-07-17\nuid\tkind\n1\tPlayer\n1\tUnknown\n0\tPlayer\n2\tStaff\n",
    )
    .unwrap();
    let result = compare(
        &reference,
        [
            (1, CandidateKind::Player),
            (1, CandidateKind::Player),
            (0, CandidateKind::Player),
        ],
    );
    assert_eq!((reference.duplicates, reference.invalid), (1, 2));
    assert_eq!((result.actual_duplicates, result.actual_invalid), (1, 1));
    assert!(!result.uid_match(&reference));
    let empty = parse_reference("build\tfixture\ndate\t2012-07-17\nuid\tkind\n").unwrap();
    assert!(!compare(&empty, []).uid_match(&empty));
    assert!(parse_reference("uid\tkind\n1\tPlayer\n").is_err());
}

#[test]
fn uid_equality_does_not_establish_classification() {
    let reference =
        parse_reference("build\tfixture\ndate\t2012-07-17\nuid\tkind\n1\tPlayer\n2\tUnknown\n")
            .unwrap();
    let result = compare(
        &reference,
        [(1, CandidateKind::PlayerStaff), (2, CandidateKind::Player)],
    );
    assert!(result.uid_match(&reference));
    assert_eq!(result.class_mismatches, vec![1]);
    assert_eq!(result.class_unknown, 1);
}

#[test]
fn exact_typed_reference_matches_independent_of_order() {
    let reference = parse_reference(
        "build\tfixture\r\ndate\t2012-07-17\r\nuid\tkind\r\n2\tPlayerStaff\r\n1\tPlayer\r\n",
    )
    .unwrap();
    let result = compare(
        &reference,
        [(1, CandidateKind::Player), (2, CandidateKind::PlayerStaff)],
    );
    assert!(result.uid_match(&reference));
    assert!(result.class_mismatches.is_empty());
    assert_eq!(result.class_unknown, 0);
}

#[cfg(windows)]
#[test]
#[ignore = "requires a disposable loaded FM2013 career and independent UID reference on Windows"]
fn compares_running_fm2013_with_independent_reference() {
    use managerhub_fm_live::{Admission, ObservationCheck, ScanStop, check_observation, discover};
    use std::{fs::File, io::Read, sync::atomic::AtomicBool};

    const MAX_REFERENCE_BYTES: u64 = 16 * 1024 * 1024;
    let path = std::env::var_os("MANAGERHUB_QA_UID_REFERENCE").expect("set local reference path");
    let mut input = String::new();
    File::open(path)
        .expect("open independent reference")
        .take(MAX_REFERENCE_BYTES + 1)
        .read_to_string(&mut input)
        .expect("read UTF-8 reference");
    assert!(input.len() as u64 <= MAX_REFERENCE_BYTES);
    let reference = parse_reference(&input).expect("parse reference");
    let cancel = AtomicBool::new(false);
    let Admission::Observed(observation) = discover(&cancel) else {
        panic!("expected one supported running FM2013 career");
    };
    assert_eq!(reference.build, observation.build(), "build differs");
    assert_eq!(
        reference.date,
        observation.candidate_game_date().to_string(),
        "game date differs"
    );
    let roster = observation.roster();
    let result = compare(
        &reference,
        roster
            .players()
            .iter()
            .map(|player| (player.uid(), player.kind())),
    );
    let ordinary = roster
        .players()
        .iter()
        .filter(|player| player.kind() == CandidateKind::Player)
        .count();
    let dual = roster.players().len() - ordinary;
    println!(
        "build={} date={} Player={ordinary} PlayerStaff={dual} attempted_bytes={} stop={:?} rejected={} scan_duplicates={} read_faults={}",
        observation.build(),
        observation.candidate_game_date(),
        roster.attempted_bytes(),
        roster.stop(),
        roster.rejected(),
        roster.duplicate_records(),
        roster.read_faults()
    );
    println!(
        "reference_unique={} actual_unique={} missing={} unexpected={} reference_duplicates={} actual_duplicates={} reference_invalid={} actual_invalid={} class_mismatches={} class_unknown={}",
        result.reference_unique,
        result.actual_unique,
        result.missing.len(),
        result.unexpected.len(),
        reference.duplicates,
        result.actual_duplicates,
        reference.invalid,
        result.actual_invalid,
        result.class_mismatches.len(),
        result.class_unknown
    );
    println!(
        "missing={:?} unexpected={:?} class_mismatches={:?}",
        result.missing, result.unexpected, result.class_mismatches
    );
    assert_eq!(
        check_observation(observation.ticket(), &cancel),
        ObservationCheck::Matched,
        "post-capture observation changed"
    );
    assert_eq!(roster.stop(), ScanStop::SelectedMappingsExhausted);
    assert_eq!(roster.rejected(), 0);
    assert_eq!(roster.duplicate_records(), 0);
    assert_eq!(roster.read_faults(), 0);
    assert!(result.uid_match(&reference), "UID comparison failed");
    assert!(result.class_mismatches.is_empty(), "classification differs");
    if result.class_unknown > 0 {
        println!("CLASSIFICATION: NOT TESTED for unknown reference rows");
    }
    println!(
        "UID SET: MATCH for supplied reference only; independent scope and load stability must be verified manually"
    );
}
