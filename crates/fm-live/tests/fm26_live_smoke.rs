//! Live Windows smoke & CAS roundtrip verification for Football Manager 26 (`26.3.2+2329565`).
//!
//! All tests are `#[ignore]` so normal CI stays offline and deterministic.
//! Run against a live running FM26 career without saving:
//! - Read-only smoke:
//!   `cargo test -p managerhub-fm-live --test fm26_live_smoke readonly_live_fm26_and_multi_edition_discovery -- --ignored --nocapture`
//! - Reversible CAS write + bit-exact undo:
//!   `cargo test -p managerhub-fm-live --test fm26_live_smoke opt_in_live_fm26_cas_write_and_undo_roundtrip -- --ignored --nocapture`

#![cfg(windows)]

use managerhub_fm_live::{
    Admission, ContractObservation, GameEdition, Observation, ObservationCheck, ObservationMode,
    PlayerFields, check_observation, discover_with_mode, observe,
    writer::{
        DraftPatchSet, FieldPatch, LiveField,
        entity_writer::{
            ClubField, EntityField, EntityFieldPatch, EntityPatchBatch, EntityTarget, StadiumField,
            StaffField,
        },
    },
};
use std::{num::NonZeroU32, sync::atomic::AtomicBool};

fn observe_live_fm26(cancel: &AtomicBool) -> Box<Observation> {
    match discover_with_mode(ObservationMode::EditorPreview, cancel) {
        Admission::Observed(obs) => {
            assert_eq!(
                obs.edition(),
                GameEdition::Fm2026,
                "only FM2013 was running; expected FM2026"
            );
            obs
        }
        Admission::Choose(list) => {
            eprintln!("Discovered {} running FM candidate(s):", list.len());
            for c in &list {
                eprintln!("  - {:?} PID {}", c.edition(), c.pid());
            }
            let cand = list
                .into_iter()
                .find(|c| c.edition() == GameEdition::Fm2026)
                .expect("expected a running Football Manager 26 (26.3.2+2329565) process");
            match observe(cand, cancel) {
                Admission::Observed(obs) => obs,
                other => panic!("failed to observe FM26 candidate: {other:?}"),
            }
        }
        other => panic!("unexpected discover_with_mode result: {other:?}"),
    }
}

#[test]
#[ignore = "requires a running Football Manager 26 (26.3.2+2329565) career on Windows (read-only)"]
fn readonly_live_fm26_and_multi_edition_discovery() {
    let cancel = AtomicBool::new(false);
    let obs = observe_live_fm26(&cancel);

    assert_eq!(obs.edition(), GameEdition::Fm2026);
    assert_eq!(obs.build(), "26.3.2+2329565");
    assert!(!obs.capabilities().has_sweeper_position);
    assert!(!obs.capabilities().has_player_weight);
    assert!(obs.capabilities().has_dual_phase_roles);

    let players = obs.roster().players();
    let clubs = obs.roster().clubs().rows();
    let staff = obs.roster().standalone_staff();
    let humans = obs.roster().human_managers();
    let stadiums = obs.roster().stadiums();
    let nations = obs.roster().nations();
    let comps = obs.roster().competitions();

    eprintln!(
        "FM26 Loaded! Career={:?} Date={} Build={} TotalMs={} IndexingMs={} ScanBytes={:.1} MiB",
        obs.career_name(),
        obs.ticket().date(),
        obs.build(),
        obs.acquisition_timing().validation.as_millis(),
        obs.acquisition_timing().indexing.as_millis(),
        obs.roster().attempted_bytes() as f64 / (1024.0 * 1024.0),
    );
    eprintln!(
        "Counts: players={} clubs={} staff={} humans={} stadiums={} nations={} comps={}",
        players.len(),
        clubs.len(),
        staff.len(),
        humans.len(),
        stadiums.len(),
        nations.len(),
        comps.len(),
    );

    assert!(players.len() > 10_000, "expected >10k FM26 players");
    assert!(clubs.len() > 1_000, "expected >1k FM26 clubs");
    assert!(staff.len() > 5_000, "expected >5k FM26 staff");
    assert!(!humans.is_empty(), "expected at least one human manager");
    assert!(stadiums.len() > 5_000, "expected >5k FM26 stadiums");
    assert!(nations.len() >= 200, "expected >=200 FM26 nations");
    assert!(comps.len() > 1_000, "expected >1k FM26 competitions");

    let human = &humans[0];
    eprintln!(
        "Active Human Manager: {} (UID #{}) club={:?}",
        human.name(),
        human.uid(),
        human.club().map(|c| c.club().name()),
    );

    let sample_uid = obs
        .roster()
        .browse("Bruno Fernandes", 0, 5)
        .and_then(|p| p.rows.first().map(|r| r.uid()))
        .unwrap_or_else(|| players[0].uid());
    let sample = players
        .iter()
        .find(|p| p.uid() == sample_uid)
        .expect("sample player");
    let ed = sample.editor_values().expect("FM26 EditorValues");
    let (wage, contract_club) = match ed.contracts() {
        ContractObservation::Observed(list) => (
            list.first().and_then(|c| c.weekly_wage_gbp()),
            list.first().and_then(|c| c.club()).map(|c| c.name()),
        ),
        _ => (None, None),
    };
    eprintln!(
        "Sample Player: {} (UID #{}) person_club={:?} contract_club={:?} CA/PA={:?} DOB={:?} Height={}cm Value=£{:?} Cond={:?} Morale={:?} Wage={:?}",
        sample.name(),
        sample.uid(),
        sample.club().map(|c| c.club().name()),
        contract_club,
        ed.ability()
            .map(|a| (a.current_ability, a.potential_ability)),
        ed.birth_date(),
        ed.vitals().map(|v| v.height_cm).unwrap_or(0),
        ed.dynamic().map(|d| d.market_value_gbp),
        ed.dynamic().map(|d| d.condition_x100),
        ed.dynamic().map(|d| d.morale),
        wage,
    );
    if let Some(mu_uid) = human.club().map(|c| c.club().uid())
        && let Some(mu_club) = obs.roster().clubs().club(mu_uid)
    {
        let mu_players = obs
            .roster()
            .club_players(mu_uid, 0, 15)
            .map(|p| p.total)
            .unwrap_or(0);
        let sample_names: Vec<&str> = obs
            .roster()
            .club_players(mu_uid, 0, 10)
            .map(|p| p.rows.into_iter().map(|r| r.name()).collect())
            .unwrap_or_default();
        eprintln!(
            "My Club: {} (UID #{}) players={} finance={:?} sample={:?}",
            mu_club.club().name(),
            mu_uid,
            mu_players,
            mu_club.details().and_then(|d| d.finance.as_ref()).map(|f| (
                f.balance_gbp,
                f.remaining_transfer_budget_gbp,
                f.weekly_wage_budget_gbp
            )),
            sample_names,
        );
    }
    assert!(ed.ability().is_some());
    assert!(ed.vitals().is_some());
    assert!(ed.dynamic().is_some());

    // On-demand projection sanity check
    let job = obs
        .prepare_players(&[sample_uid], PlayerFields::ALL)
        .expect("prepare FM26 projection");
    let projected = job.read(&cancel).expect("project FM26 player");
    assert_eq!(projected.rows().len(), 1);
    assert_eq!(projected.rows()[0].uid(), sample_uid);
    assert!(projected.rows()[0].editor_values().is_some());

    // Review double-read verification (both extended and PlayerFields::ALL used by Ctrl+S preflight)
    let review_fields = PlayerFields::RATINGS
        .with(PlayerFields::ABILITY)
        .with(PlayerFields::PERSONALITY);
    let review_job = obs
        .prepare_players(&[sample_uid], review_fields)
        .expect("prepare FM26 review");
    let reviewed = review_job
        .read_for_review(&cancel)
        .expect("FM26 review read");
    assert_eq!(reviewed.rows().len(), 1);
    let all_review_job = obs
        .prepare_players(&[sample_uid], PlayerFields::ALL)
        .expect("prepare FM26 PlayerFields::ALL review");
    let all_reviewed = all_review_job
        .read_for_review(&cancel)
        .expect("FM26 PlayerFields::ALL review read");
    assert_eq!(all_reviewed.rows().len(), 1);

    // Verify PageCache 4 KiB region clamping, FootballWorld separation, and Board Executive classification
    if let Some(enzo) = obs.roster().player(14_229_525) {
        eprintln!(
            "Enzo check: {} club={:?} world={:?}",
            enzo.name(),
            enzo.club().map(|c| c.club().name()),
            enzo.world()
        );
        assert!(
            enzo.club().is_some(),
            "Enzo Fernández must resolve his employing club cleanly across 4 KiB region boundaries"
        );
    }
    assert!(
        obs.roster().has_womens_world(),
        "FM26 should detect Women's football world"
    );
    let board_count = obs
        .roster()
        .standalone_staff()
        .iter()
        .filter(|s| s.is_board_executive())
        .count();
    eprintln!(
        "FM26 active_world={:?} board_executives={board_count}",
        obs.roster().active_world()
    );
    assert!(
        board_count > 100,
        "expected >100 FM26 board executives classified"
    );

    // Heartbeat verification
    assert_eq!(
        check_observation(obs.ticket(), &cancel),
        ObservationCheck::Matched
    );
}

#[test]
#[ignore = "verifies FM2013 still connects cleanly alongside running FM26 (zero regression, read-only)"]
fn readonly_live_fm2013_alongside_fm26() {
    let cancel = AtomicBool::new(false);
    let obs = match discover_with_mode(ObservationMode::EditorPreview, &cancel) {
        Admission::Observed(o) if o.edition() == GameEdition::Fm2013 => o,
        Admission::Choose(list) => {
            let cand = list
                .into_iter()
                .find(|c| c.edition() == GameEdition::Fm2013)
                .expect("expected running FM2013 candidate");
            match observe(cand, &cancel) {
                Admission::Observed(o) => o,
                other => panic!("failed to observe FM2013: {other:?}"),
            }
        }
        other => panic!("unexpected discover result for FM2013: {other:?}"),
    };
    assert_eq!(obs.edition(), GameEdition::Fm2013);
    assert_eq!(obs.build(), "13.3.3f359652");
    assert!(obs.capabilities().has_sweeper_position);
    assert!(obs.capabilities().has_player_weight);
    assert!(!obs.capabilities().has_dual_phase_roles);
    assert!(!obs.roster().players().is_empty());
    eprintln!(
        "FM2013 Zero-Regression Verified alongside FM26! Date={} players={} clubs={} staff={}",
        obs.ticket().date(),
        obs.roster().players().len(),
        obs.roster().clubs().rows().len(),
        obs.roster().standalone_staff().len(),
    );
    assert_eq!(
        check_observation(obs.ticket(), &cancel),
        ObservationCheck::Matched
    );
}

#[test]
#[ignore = "verifies fast list_running_games preview returns FM2013 & FM2026 save/date metadata"]
fn readonly_list_running_games_dual_edition() {
    let cancel = AtomicBool::new(false);
    let started = std::time::Instant::now();
    let games = managerhub_fm_live::list_running_games(ObservationMode::EditorPreview, &cancel)
        .expect("list_running_games");
    let elapsed_ms = started.elapsed().as_millis();
    eprintln!(
        "list_running_games found {} game(s) in {elapsed_ms} ms:",
        games.len()
    );
    for g in &games {
        eprintln!(
            "  - {:?} PID {} loaded={} date={:?} career={:?}",
            g.candidate.edition(),
            g.candidate.pid(),
            g.has_loaded_career,
            g.game_date,
            g.career_name
        );
    }
    assert!(
        !games.is_empty(),
        "expected at least one running FM2013 or FM2026 process"
    );
}

#[test]
#[ignore = "opt-in reversible live CAS write + bit-exact undo on running FM26 (never saves game)"]
fn opt_in_live_fm26_cas_write_and_undo_roundtrip() {
    let cancel = AtomicBool::new(false);
    let obs = observe_live_fm26(&cancel);

    // 1. Player CAS write + bit-exact Undo (Passing, MC, CA, Morale)
    let player = obs
        .roster()
        .players()
        .iter()
        .find(|p| {
            p.editor_values().is_some_and(|e| {
                e.ability().is_some_and(|a| {
                    a.current_ability > 20 && a.current_ability < a.potential_ability
                }) && e.dynamic().is_some_and(|d| d.morale > 2 && d.morale < 19)
                    && e.vitals().is_some()
                    && e.personality().is_some()
            })
        })
        .expect("suitable FM26 player for CAS test");
    let ed = player.editor_values().expect("player editor");
    let old_passing = obs
        .roster()
        .ratings(player.uid())
        .expect("ratings")
        .find(|(def, _)| def.key() == "passing")
        .expect("passing")
        .1;
    let new_passing = if old_passing < 20 {
        old_passing + 1
    } else {
        old_passing - 1
    };
    let old_mc = obs
        .roster()
        .familiarity(player.uid())
        .expect("positions")
        .find(|(def, _)| def.native_code() == "MC")
        .expect("MC")
        .1;
    let new_mc = if old_mc < 20 { old_mc + 1 } else { old_mc - 1 };
    let old_ca = ed.ability().unwrap().current_ability;
    let new_ca = old_ca + 1;
    let old_morale = ed.dynamic().unwrap().morale;
    let new_morale = old_morale + 1;

    let confirmed = DraftPatchSet::new(
        NonZeroU32::new(player.uid()).unwrap(),
        vec![
            FieldPatch::new(
                LiveField::Attribute("passing".into()),
                i32::from(old_passing),
                i32::from(new_passing),
            )
            .unwrap(),
            FieldPatch::new(
                LiveField::Position("MC".into()),
                i32::from(old_mc),
                i32::from(new_mc),
            )
            .unwrap(),
            FieldPatch::new(
                LiveField::CurrentAbility,
                i32::from(old_ca),
                i32::from(new_ca),
            )
            .unwrap(),
            FieldPatch::new(
                LiveField::Morale,
                i32::from(old_morale),
                i32::from(new_morale),
            )
            .unwrap(),
        ],
    )
    .expect("draft")
    .review_against(&obs)
    .expect("review")
    .confirm(true)
    .expect("confirm player batch");

    let report = obs
        .apply_patches(&confirmed, &cancel)
        .expect("FM26 player CAS write");
    assert_eq!(report.applied().len(), 4);
    eprintln!(
        "FM26 Player CAS Write OK on {} (UID #{}): Passing {}->{}, MC {}->{}, CA {}->{}, Morale {}->{}",
        player.name(),
        player.uid(),
        old_passing,
        new_passing,
        old_mc,
        new_mc,
        old_ca,
        new_ca,
        old_morale,
        new_morale
    );

    let receipt = report
        .compensation_receipt()
        .expect("FM26 compensation receipt");
    let undone = obs
        .compensate_patches(&receipt, &cancel)
        .expect("FM26 player CAS undo");
    assert_eq!(undone.applied().len(), 4);
    eprintln!("FM26 Player Bit-Exact Undo OK!");

    // 2. Club Finance + Reputation CAS roundtrip + Undo
    let club = obs
        .roster()
        .clubs()
        .rows()
        .iter()
        .find(|c| {
            c.details().is_some_and(|d| {
                d.finance.is_some() && d.reputation.is_some_and(|r| r > 100 && r < 9990)
            })
        })
        .expect("suitable FM26 club");
    let fin = club.details().unwrap().finance.as_ref().unwrap();
    let old_bal = fin.balance_gbp;
    let old_rep = club.details().unwrap().reputation.unwrap();

    let club_batch = EntityPatchBatch::confirm(
        obs.ticket().generation(),
        EntityTarget::Club(NonZeroU32::new(club.club().uid()).unwrap()),
        vec![
            EntityFieldPatch::new(
                EntityField::Club(ClubField::BalanceGbp),
                old_bal,
                old_bal + 1,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::Reputation),
                i32::from(old_rep),
                i32::from(old_rep + 1),
            )
            .unwrap(),
        ],
        true,
    )
    .expect("club batch");
    let creport = obs
        .apply_entity_patches(&club_batch, &cancel)
        .expect("FM26 club CAS write");
    assert_eq!(creport.fields_applied, 2);
    let cundone = obs
        .compensate_entity_patches(&creport.receipt, &cancel)
        .expect("FM26 club CAS undo");
    assert_eq!(cundone.fields_applied, 2);
    eprintln!(
        "FM26 Club CAS Write + Bit-Exact Undo OK on {} (UID #{})!",
        club.club().name(),
        club.club().uid()
    );

    // 3. Staff CA CAS roundtrip + Undo
    let staff_page = obs.roster().browse_staff("", 0, 100).expect("staff page");
    let staff = staff_page
        .rows
        .into_iter()
        .find(|s| {
            s.ability_and_ratings().is_some_and(|sd| {
                sd.current_ability > 20 && sd.current_ability < sd.potential_ability
            })
        })
        .expect("suitable FM26 staff");
    let old_sca = staff.ability_and_ratings().unwrap().current_ability;
    let staff_batch = EntityPatchBatch::confirm(
        obs.ticket().generation(),
        EntityTarget::Staff(NonZeroU32::new(staff.uid()).unwrap()),
        vec![
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::CurrentAbility),
                i32::from(old_sca),
                i32::from(old_sca + 1),
            )
            .unwrap(),
        ],
        true,
    )
    .expect("staff batch");
    let sreport = obs
        .apply_entity_patches(&staff_batch, &cancel)
        .expect("FM26 staff CAS write");
    assert_eq!(sreport.fields_applied, 1);
    let sundone = obs
        .compensate_entity_patches(&sreport.receipt, &cancel)
        .expect("FM26 staff CAS undo");
    assert_eq!(sundone.fields_applied, 1);
    eprintln!(
        "FM26 Staff CAS Write + Bit-Exact Undo OK on {} (UID #{})!",
        staff.name(),
        staff.uid()
    );

    // 4. Stadium PitchCondition CAS roundtrip + Undo
    let stadium = obs
        .roster()
        .stadiums()
        .iter()
        .find(|s| {
            s.details()
                .is_some_and(|d| d.pitch_condition > 10 && d.pitch_condition < 195)
        })
        .expect("suitable FM26 stadium");
    let old_cond = stadium.details().unwrap().pitch_condition;
    let stad_batch = EntityPatchBatch::confirm(
        obs.ticket().generation(),
        EntityTarget::Stadium(NonZeroU32::new(stadium.uid()).unwrap()),
        vec![
            EntityFieldPatch::new(
                EntityField::Stadium(StadiumField::PitchCondition),
                i32::from(old_cond),
                i32::from(old_cond - 1),
            )
            .unwrap(),
        ],
        true,
    )
    .expect("stadium batch");
    let streport = obs
        .apply_entity_patches(&stad_batch, &cancel)
        .expect("FM26 stadium CAS write");
    assert_eq!(streport.fields_applied, 1);
    let stundone = obs
        .compensate_entity_patches(&streport.receipt, &cancel)
        .expect("FM26 stadium CAS undo");
    assert_eq!(stundone.fields_applied, 1);
    eprintln!(
        "FM26 Stadium CAS Write + Bit-Exact Undo OK on {} (UID #{})!",
        stadium.name(),
        stadium.uid()
    );
}
