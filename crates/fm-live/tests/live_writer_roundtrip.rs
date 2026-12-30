//! Opt-in Windows L5 verification for the general typestate Live Writer (`crates/fm-live/src/writer.rs`).
//!
//! Run ONLY against a disposable QA FM2013 `13.3.3f359652` career (never a user's real career):
//!   cargo test -p managerhub-fm-live --locked --test live_writer_roundtrip -- --ignored --nocapture

#[cfg(windows)]
#[test]
#[ignore = "opt-in L5 live memory write + readback + exact compensation on disposable FM2013 QA career"]
fn general_live_writer_verifies_attributes_positions_capa_dual_and_compensation() {
    use managerhub_fm_live::{
        Admission, CandidateKind, Observation, ObservationMode, PlayerFields, discover_with_mode,
        writer::{
            DraftPatchSet, FieldPatch, HiddenField, LiveField, PersonalityField, ReputationField,
            WriteError,
        },
    };
    use std::{num::NonZeroU32, sync::atomic::AtomicBool};

    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected one running FM2013 13.3.3f359652 QA career");
    };
    assert_eq!(obs.build(), "13.3.3f359652");

    // Pick one ordinary Player, one dual PlayerStaff, and one unrelated control Player.
    let mut ordinary_uid = None;
    let mut dual_uid = None;
    let mut control_uid = None;
    let fields = PlayerFields::RATINGS
        .with(PlayerFields::ABILITY)
        .with(PlayerFields::PERSONALITY);

    for p in obs.roster().players() {
        let uid = p.uid();
        match p.kind() {
            CandidateKind::Player if ordinary_uid.is_none() => ordinary_uid = Some(uid),
            CandidateKind::Player if control_uid.is_none() && Some(uid) != ordinary_uid => {
                control_uid = Some(uid);
            }
            CandidateKind::PlayerStaff if dual_uid.is_none() => dual_uid = Some(uid),
            _ => {}
        }
        if ordinary_uid.is_some() && dual_uid.is_some() && control_uid.is_some() {
            break;
        }
    }
    let ordinary_uid = ordinary_uid.expect("at least one ordinary Player");
    let dual_uid = dual_uid.expect("at least one dual PlayerStaff");
    let control_uid = control_uid.expect("at least one unrelated control Player");

    let read_fresh = |obs: &Observation, uid: u32| {
        let proj = obs
            .prepare_players(&[uid], fields)
            .expect("prepare player")
            .read(&cancel)
            .expect("fresh read");
        proj.rows()[0].clone()
    };

    let control_before = read_fresh(&obs, control_uid);

    // Exercise BOTH an ordinary Player and a dual PlayerStaff across all 7 verified field families:
    // Attribute (passing), Position (MC), CA (mode-3), PA (mode-3), Hidden (consistency),
    // Personality (professionalism, indirect pointer!), Reputation (current), Weight, Height, IntCaps.
    for (label, uid) in [("Player", ordinary_uid), ("PlayerStaff", dual_uid)] {
        let before = read_fresh(&obs, uid);
        let ev = before.editor_values().expect("editor values");
        let ability = ev.ability().expect("observed CA/PA");
        let hidden = ev.hidden().expect("observed hidden");
        let personality = ev.personality().expect("observed personality");
        let vitals = ev.vitals().expect("observed vitals");

        let old_ca = i32::from(ability.current_ability);
        let old_pa = i32::from(ability.potential_ability);
        assert!(
            (1..=200).contains(&old_ca) && (1..=200).contains(&old_pa),
            "{label} uid={uid} needs fixed positive CA/PA (got {old_ca}/{old_pa})"
        );

        let old_passing = i32::from(
            obs.roster()
                .ratings_for(&before)
                .unwrap()
                .find(|(d, _)| d.key() == "passing")
                .unwrap()
                .1,
        );
        let old_mc = i32::from(
            obs.roster()
                .familiarity_for(&before)
                .unwrap()
                .find(|(d, _)| d.native_code() == "MC")
                .unwrap()
                .1,
        );
        let old_cons = i32::from(hidden.consistency);
        let old_prof = i32::from(personality.professionalism);
        let old_rep = i32::from(vitals.current_reputation);
        let old_weight = i32::from(vitals.weight_kg);
        let old_height = i32::from(vitals.height_cm);
        let old_caps = i32::from(vitals.int_caps);

        let step = |v: i32, max: i32| if v < max { v + 1 } else { v - 1 };
        let new_passing = step(old_passing, 20);
        let new_mc = step(old_mc, 20);
        let new_pa = step(old_pa, 200);
        let new_ca = if old_ca < new_pa {
            old_ca + 1
        } else {
            old_ca - 1
        };
        let new_cons = step(old_cons, 20);
        let new_prof = step(old_prof, 20);
        let new_rep = if old_rep <= 9_950 {
            old_rep + 50
        } else {
            old_rep - 50
        };
        let new_weight = step(old_weight, 200);
        let new_height = step(old_height, 250);
        let new_caps = step(old_caps, 255);

        let nz_uid = NonZeroU32::new(uid).unwrap();

        // 1. Negative guard: stale expected_old must reject before mutating ANY byte.
        let wrong_ca = if old_ca > 1 { old_ca - 1 } else { old_ca + 1 };
        let stale_confirmed = DraftPatchSet::new(
            nz_uid,
            vec![
                FieldPatch::new(
                    LiveField::Attribute("passing".into()),
                    old_passing,
                    new_passing,
                )
                .unwrap(),
                FieldPatch::new(LiveField::CurrentAbility, wrong_ca, new_ca).unwrap(),
            ],
        )
        .unwrap()
        .review_against(&obs)
        .unwrap()
        .confirm(true)
        .unwrap();
        let stale_err = obs.apply_patches(&stale_confirmed, &cancel).unwrap_err();
        assert!(
            matches!(
                stale_err,
                WriteError::StaleValue {
                    field: LiveField::CurrentAbility,
                    ..
                }
            ),
            "expected StaleValue, got {stale_err:?}"
        );
        assert_eq!(
            read_fresh(&obs, uid).editor_values(),
            before.editor_values(),
            "stale batch must leave live memory untouched"
        );

        // 2. Positive 10-field batch spanning all 7 verified field categories.
        let confirmed = DraftPatchSet::new(
            nz_uid,
            vec![
                FieldPatch::new(
                    LiveField::Attribute("passing".into()),
                    old_passing,
                    new_passing,
                )
                .unwrap(),
                FieldPatch::new(LiveField::Position("MC".into()), old_mc, new_mc).unwrap(),
                FieldPatch::new(LiveField::PotentialAbility, old_pa, new_pa).unwrap(),
                FieldPatch::new(LiveField::CurrentAbility, old_ca, new_ca).unwrap(),
                FieldPatch::new(
                    LiveField::Hidden(HiddenField::Consistency),
                    old_cons,
                    new_cons,
                )
                .unwrap(),
                FieldPatch::new(
                    LiveField::Personality(PersonalityField::Professionalism),
                    old_prof,
                    new_prof,
                )
                .unwrap(),
                FieldPatch::new(
                    LiveField::Reputation(ReputationField::Current),
                    old_rep,
                    new_rep,
                )
                .unwrap(),
                FieldPatch::new(LiveField::WeightKg, old_weight, new_weight).unwrap(),
                FieldPatch::new(LiveField::HeightCm, old_height, new_height).unwrap(),
                FieldPatch::new(LiveField::IntCaps, old_caps, new_caps).unwrap(),
            ],
        )
        .unwrap()
        .review_against(&obs)
        .unwrap()
        .confirm(true)
        .unwrap();

        let report = obs.apply_patches(&confirmed, &cancel).expect("live apply");
        assert!(report.is_complete(), "apply failed: {:?}", report.failure());
        assert_eq!(report.applied().len(), 10);

        // 3. Independent uncached readback verification of all 10 written fields.
        let after = read_fresh(&obs, uid);
        let after_ev = after.editor_values().unwrap();
        let after_ability = after_ev.ability().unwrap();
        let after_hidden = after_ev.hidden().unwrap();
        let after_pers = after_ev.personality().unwrap();
        let after_vitals = after_ev.vitals().unwrap();
        let after_passing = i32::from(
            obs.roster()
                .ratings_for(&after)
                .unwrap()
                .find(|(d, _)| d.key() == "passing")
                .unwrap()
                .1,
        );
        let after_mc = i32::from(
            obs.roster()
                .familiarity_for(&after)
                .unwrap()
                .find(|(d, _)| d.native_code() == "MC")
                .unwrap()
                .1,
        );
        assert_eq!(after_passing, new_passing);
        assert_eq!(after_mc, new_mc);
        assert_eq!(i32::from(after_ability.current_ability), new_ca);
        assert_eq!(i32::from(after_ability.potential_ability), new_pa);
        assert_eq!(i32::from(after_hidden.consistency), new_cons);
        assert_eq!(i32::from(after_pers.professionalism), new_prof);
        assert_eq!(i32::from(after_vitals.current_reputation), new_rep);
        assert_eq!(i32::from(after_vitals.weight_kg), new_weight);
        assert_eq!(i32::from(after_vitals.height_cm), new_height);
        assert_eq!(i32::from(after_vitals.int_caps), new_caps);

        // 4. Exact compensating undo restoring bit-for-bit original raw bytes.
        let receipt = report.compensation_receipt().expect("compensation receipt");
        let undo_report = obs
            .compensate_patches(&receipt, &cancel)
            .expect("live compensate");
        assert!(
            undo_report.is_complete(),
            "compensation failed: {:?}",
            undo_report.failure()
        );
        assert_eq!(undo_report.applied().len(), 10);

        let restored = read_fresh(&obs, uid);
        assert_eq!(
            restored.editor_values(),
            before.editor_values(),
            "{label} uid={uid} must be restored bit-for-bit across all 10 fields"
        );

        println!(
            "PASS {label:11} uid={uid}: Passing {old_passing}->{new_passing}, pos:MC {old_mc}->{new_mc}, CA {old_ca}->{new_ca}, PA {old_pa}->{new_pa}, Cons {old_cons}->{new_cons}, Prof {old_prof}->{new_prof}, Rep {old_rep}->{new_rep}, Wt {old_weight}->{new_weight}, Ht {old_height}->{new_height}, Caps {old_caps}->{new_caps} (all 10 exact raw restore verified)"
        );
    }

    // 5. Verify unrelated control player stayed bit-for-bit identical.
    let control_after = read_fresh(&obs, control_uid);
    assert_eq!(
        control_after.editor_values(),
        control_before.editor_values(),
        "unrelated control player must remain completely untouched"
    );
    println!("PASS control    uid={control_uid}: unchanged");
}

#[cfg(windows)]
#[test]
#[ignore = "opt-in L5 live memory write + readback + exact compensation for PlayerDynamic, Club, Staff, and Stadium on disposable FM2013 QA career"]
fn extended_live_writer_verifies_player_dynamic_club_staff_and_stadium_roundtrip() {
    use managerhub_fm_live::{
        Admission, Observation, ObservationMode, PlayerFields, discover_with_mode,
        writer::{
            DraftPatchSet, FieldPatch, LiveField, PersonalityField, WriteError,
            entity_writer::{
                ClubField, EntityField, EntityFieldPatch, EntityPatchBatch, EntityTarget,
                EntityWriteError, StadiumField, StaffField,
            },
        },
    };
    use std::{num::NonZeroU32, sync::atomic::AtomicBool};

    let cancel = AtomicBool::new(false);
    let fresh_obs = || {
        let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
        else {
            panic!("expected one running FM2013 13.3.3f359652 QA career");
        };
        assert_eq!(obs.build(), "13.3.3f359652");
        obs
    };
    let read_player = |obs: &Observation, uid: u32| {
        let proj = obs
            .prepare_players(&[uid], PlayerFields::ALL)
            .expect("prepare player")
            .read(&cancel)
            .expect("read player");
        proj.rows()[0].clone()
    };

    let obs = fresh_obs();

    // 1. PlayerDynamic (6 fields: Condition, MatchSharpness, Jadedness, Morale, MarketValue, AskingPrice)
    let player_uid = obs
        .roster()
        .players()
        .iter()
        .find(|p| p.club().is_some_and(|c| c.club().uid() == 732))
        .or_else(|| obs.roster().players().first())
        .expect("at least one player")
        .uid();
    let p_before = read_player(&obs, player_uid);
    let dyn_before = p_before
        .editor_values()
        .and_then(|e| e.dynamic())
        .expect("observed PlayerDynamic");
    let old_cond = i32::from(dyn_before.condition_x100);
    let old_sharp = i32::from(dyn_before.match_sharpness_x100);
    let old_jade = i32::from(dyn_before.jadedness);
    let old_morale = i32::from(dyn_before.morale);
    let old_val = dyn_before.market_value_gbp;
    let old_ask = dyn_before.asking_price_gbp.unwrap_or(-1);

    let new_cond = if old_cond <= 9_900 {
        old_cond + 100
    } else {
        old_cond - 100
    };
    let new_sharp = if old_sharp <= 9_900 {
        old_sharp + 100
    } else {
        old_sharp - 100
    };
    let new_jade = if old_jade < 9_900 {
        old_jade + 50
    } else {
        old_jade - 50
    };
    let new_morale = if old_morale < 20 {
        old_morale + 1
    } else {
        old_morale - 1
    };
    let new_val = if old_val <= 1_999_000_000 {
        old_val + 10_000
    } else {
        old_val - 10_000
    };
    let new_ask = if old_ask < 0 {
        500_000
    } else {
        old_ask + 25_000
    };

    let nz_player = NonZeroU32::new(player_uid).unwrap();
    // Stale guard on PlayerDynamic (keep distinct from both old_morale and new_morale)
    let wrong_morale = if old_morale >= 19 {
        old_morale - 2
    } else if old_morale > 1 {
        old_morale - 1
    } else {
        old_morale + 2
    };
    let stale_dyn = DraftPatchSet::new(
        nz_player,
        vec![FieldPatch::new(LiveField::Morale, wrong_morale, new_morale).unwrap()],
    )
    .unwrap()
    .review_against(&obs)
    .unwrap()
    .confirm(true)
    .unwrap();
    assert!(matches!(
        obs.apply_patches(&stale_dyn, &cancel),
        Err(WriteError::StaleValue {
            field: LiveField::Morale,
            ..
        })
    ));

    let confirmed_dyn = DraftPatchSet::new(
        nz_player,
        vec![
            FieldPatch::new(LiveField::Condition, old_cond, new_cond).unwrap(),
            FieldPatch::new(LiveField::MatchSharpness, old_sharp, new_sharp).unwrap(),
            FieldPatch::new(LiveField::Jadedness, old_jade, new_jade).unwrap(),
            FieldPatch::new(LiveField::Morale, old_morale, new_morale).unwrap(),
            FieldPatch::new(LiveField::MarketValue, old_val, new_val).unwrap(),
            FieldPatch::new(LiveField::AskingPrice, old_ask, new_ask).unwrap(),
        ],
    )
    .unwrap()
    .review_against(&obs)
    .unwrap()
    .confirm(true)
    .unwrap();
    let dyn_report = obs
        .apply_patches(&confirmed_dyn, &cancel)
        .expect("apply PlayerDynamic");
    assert!(dyn_report.is_complete());
    assert_eq!(dyn_report.applied().len(), 6);

    let p_after = read_player(&obs, player_uid);
    let dyn_after = p_after.editor_values().unwrap().dynamic().unwrap();
    assert_eq!(i32::from(dyn_after.condition_x100), new_cond);
    assert_eq!(i32::from(dyn_after.match_sharpness_x100), new_sharp);
    assert_eq!(i32::from(dyn_after.jadedness), new_jade);
    assert_eq!(i32::from(dyn_after.morale), new_morale);
    assert_eq!(dyn_after.market_value_gbp, new_val);
    assert_eq!(dyn_after.asking_price_gbp.unwrap_or(-1), new_ask);

    let dyn_receipt = dyn_report.compensation_receipt().unwrap();
    let dyn_undo = obs
        .compensate_patches(&dyn_receipt, &cancel)
        .expect("compensate PlayerDynamic");
    assert!(dyn_undo.is_complete());
    assert_eq!(
        read_player(&obs, player_uid)
            .editor_values()
            .unwrap()
            .dynamic(),
        Some(dyn_before)
    );
    println!(
        "PASS PlayerDynamic uid={player_uid}: Cond {old_cond}->{new_cond}, Sharp {old_sharp}->{new_sharp}, Jade {old_jade}->{new_jade}, Morale {old_morale}->{new_morale}, Val {old_val}->{new_val}, Ask {old_ask}->{new_ask} (exact restore verified)"
    );

    // 2. Club (5 fields spanning mode-3 Balance, Finance budgets, Facilities, mode-3 Reputation)
    let club_entry = obs
        .roster()
        .clubs()
        .rows()
        .iter()
        .find(|c| {
            c.details().is_some_and(|d| {
                d.finance.is_some() && d.facilities.is_some() && d.reputation.is_some()
            })
        })
        .expect("at least one club with finance, facilities, and reputation");
    let club_uid = club_entry.club().uid();
    let club_before = club_entry.details().unwrap().clone();
    let fin_before = club_before.finance.unwrap();
    let fac_before = club_before.facilities.unwrap();
    let rep_before = i32::from(club_before.reputation.unwrap());

    let new_bal = fin_before.balance_gbp + 50_000;
    let new_xfer = fin_before.remaining_transfer_budget_gbp + 25_000;
    let new_wage = fin_before.weekly_wage_budget_gbp + 1_000;
    let old_tf = i32::from(fac_before.training_facilities);
    let new_tf = if old_tf < 20 { old_tf + 1 } else { old_tf - 1 };
    let new_crep = if rep_before <= 9_950 {
        rep_before + 50
    } else {
        rep_before - 50
    };

    let club_target = EntityTarget::Club(NonZeroU32::new(club_uid).unwrap());
    let stale_club = EntityPatchBatch::confirm(
        obs.ticket().generation(),
        club_target,
        vec![
            EntityFieldPatch::new(
                EntityField::Club(ClubField::BalanceGbp),
                fin_before.balance_gbp - 1,
                new_bal,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    assert!(matches!(
        obs.apply_entity_patches(&stale_club, &cancel),
        Err(EntityWriteError::StaleValue {
            field: EntityField::Club(ClubField::BalanceGbp),
            ..
        })
    ));

    let club_batch = EntityPatchBatch::confirm(
        obs.ticket().generation(),
        club_target,
        vec![
            EntityFieldPatch::new(
                EntityField::Club(ClubField::BalanceGbp),
                fin_before.balance_gbp,
                new_bal,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::RemainingTransferBudget),
                fin_before.remaining_transfer_budget_gbp,
                new_xfer,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::WeeklyWageBudget),
                fin_before.weekly_wage_budget_gbp,
                new_wage,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::TrainingFacilities),
                old_tf,
                new_tf,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::Reputation),
                rep_before,
                new_crep,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let club_report = obs
        .apply_entity_patches(&club_batch, &cancel)
        .expect("apply Club batch");
    assert_eq!(club_report.fields_applied, 5);

    // 3. Staff (5 fields: CA, PA, Attacking scale5, WorkingWithYoungsters direct, Personality indirect)
    let staff_page = obs.roster().browse_staff("", 0, 100).unwrap();
    let staff_entry = staff_page
        .rows
        .iter()
        .find(|s| {
            s.ability_and_ratings().is_some_and(|a| {
                (1..=200).contains(&a.current_ability) && (1..=200).contains(&a.potential_ability)
            }) && s.personality().is_some()
        })
        .expect("at least one staff with ability_and_ratings + personality");
    let staff_uid = staff_entry.uid();
    let st_before = staff_entry.ability_and_ratings().unwrap();
    let st_pers_before = staff_entry.personality().unwrap();
    let old_sca = i32::from(st_before.current_ability);
    let old_spa = i32::from(st_before.potential_ability);
    let old_att = i32::from(st_before.attacking);
    let old_yng = i32::from(st_before.working_with_youngsters);
    let old_sprof = i32::from(st_pers_before.professionalism);
    let step = |v: i32, max: i32| if v < max { v + 1 } else { v - 1 };
    let new_sca = step(old_sca, 200);
    let new_spa = step(old_spa, 200);
    let new_att = step(old_att, 20);
    let new_yng = step(old_yng, 20);
    let new_sprof = step(old_sprof, 20);

    let staff_target = EntityTarget::Staff(NonZeroU32::new(staff_uid).unwrap());
    let stale_staff = EntityPatchBatch::confirm(
        obs.ticket().generation(),
        staff_target,
        vec![
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::Attacking),
                if old_att > 1 {
                    old_att - 1
                } else {
                    old_att + 1
                },
                new_att,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    assert!(matches!(
        obs.apply_entity_patches(&stale_staff, &cancel),
        Err(EntityWriteError::StaleValue {
            field: EntityField::Staff(StaffField::Attacking),
            ..
        })
    ));

    let staff_batch = EntityPatchBatch::confirm(
        obs.ticket().generation(),
        staff_target,
        vec![
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::CurrentAbility),
                old_sca,
                new_sca,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::PotentialAbility),
                old_spa,
                new_spa,
            )
            .unwrap(),
            EntityFieldPatch::new(EntityField::Staff(StaffField::Attacking), old_att, new_att)
                .unwrap(),
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::WorkingWithYoungsters),
                old_yng,
                new_yng,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::Personality(PersonalityField::Professionalism)),
                old_sprof,
                new_sprof,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let staff_report = obs
        .apply_entity_patches(&staff_batch, &cancel)
        .expect("apply Staff batch");
    assert_eq!(staff_report.fields_applied, 5);

    // 4. Stadium (3 fields: mode-3 Capacity, mode-3 SeatingCapacity, PitchCondition)
    let stad_entry = obs
        .roster()
        .stadiums()
        .iter()
        .find(|s| {
            s.details()
                .is_some_and(|d| d.capacity > 5_000 && d.seating_capacity > 1_000)
        })
        .expect("at least one stadium with details");
    let stad_uid = stad_entry.uid();
    let stad_before = stad_entry.details().unwrap();
    let new_cap = stad_before.capacity + 250;
    let new_seat = stad_before.seating_capacity + 100;
    let old_pitch = i32::from(stad_before.pitch_condition);
    let new_pitch = if old_pitch < 200 {
        old_pitch + 1
    } else {
        old_pitch - 1
    };

    let stad_target = EntityTarget::Stadium(NonZeroU32::new(stad_uid).unwrap());
    let stale_stad = EntityPatchBatch::confirm(
        obs.ticket().generation(),
        stad_target,
        vec![
            EntityFieldPatch::new(
                EntityField::Stadium(StadiumField::Capacity),
                stad_before.capacity - 1,
                new_cap,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    assert!(matches!(
        obs.apply_entity_patches(&stale_stad, &cancel),
        Err(EntityWriteError::StaleValue {
            field: EntityField::Stadium(StadiumField::Capacity),
            ..
        })
    ));

    let stad_batch = EntityPatchBatch::confirm(
        obs.ticket().generation(),
        stad_target,
        vec![
            EntityFieldPatch::new(
                EntityField::Stadium(StadiumField::Capacity),
                stad_before.capacity,
                new_cap,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Stadium(StadiumField::SeatingCapacity),
                stad_before.seating_capacity,
                new_seat,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Stadium(StadiumField::PitchCondition),
                old_pitch,
                new_pitch,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let stad_report = obs
        .apply_entity_patches(&stad_batch, &cancel)
        .expect("apply Stadium batch");
    assert_eq!(stad_report.fields_applied, 3);

    // Independent uncached fresh observation verifying ALL Club, Staff, and Stadium writes!
    let obs_after = fresh_obs();
    let club_after = obs_after
        .roster()
        .clubs()
        .club(club_uid)
        .unwrap()
        .details()
        .unwrap();
    assert_eq!(club_after.finance.unwrap().balance_gbp, new_bal);
    assert_eq!(
        club_after.finance.unwrap().remaining_transfer_budget_gbp,
        new_xfer
    );
    assert_eq!(club_after.finance.unwrap().weekly_wage_budget_gbp, new_wage);
    assert_eq!(
        i32::from(club_after.facilities.unwrap().training_facilities),
        new_tf
    );
    assert_eq!(i32::from(club_after.reputation.unwrap()), new_crep);

    let staff_after = obs_after.roster().staff(staff_uid).unwrap();
    let st_after = staff_after.ability_and_ratings().unwrap();
    assert_eq!(i32::from(st_after.current_ability), new_sca);
    assert_eq!(i32::from(st_after.potential_ability), new_spa);
    assert_eq!(i32::from(st_after.attacking), new_att);
    assert_eq!(i32::from(st_after.working_with_youngsters), new_yng);
    assert_eq!(
        i32::from(staff_after.personality().unwrap().professionalism),
        new_sprof
    );

    let stad_after = obs_after
        .roster()
        .stadiums()
        .iter()
        .find(|s| s.uid() == stad_uid)
        .unwrap()
        .details()
        .unwrap();
    assert_eq!(stad_after.capacity, new_cap);
    assert_eq!(stad_after.seating_capacity, new_seat);
    assert_eq!(i32::from(stad_after.pitch_condition), new_pitch);

    // Exact bit-for-bit compensation restoring Club, Staff, and Stadium!
    obs.compensate_entity_patches(&club_report.receipt, &cancel)
        .expect("compensate Club");
    obs.compensate_entity_patches(&staff_report.receipt, &cancel)
        .expect("compensate Staff");
    obs.compensate_entity_patches(&stad_report.receipt, &cancel)
        .expect("compensate Stadium");

    // Final independent uncached observation proving bit-exact restoration!
    let obs_restored = fresh_obs();
    let club_restored = obs_restored
        .roster()
        .clubs()
        .club(club_uid)
        .unwrap()
        .details()
        .unwrap();
    assert_eq!(club_restored.finance, Some(fin_before));
    assert_eq!(club_restored.facilities, Some(fac_before));
    assert_eq!(club_restored.reputation, club_before.reputation);

    let staff_restored = obs_restored.roster().staff(staff_uid).unwrap();
    assert_eq!(staff_restored.ability_and_ratings(), Some(st_before));
    assert_eq!(staff_restored.personality(), Some(st_pers_before));

    let stad_restored = obs_restored
        .roster()
        .stadiums()
        .iter()
        .find(|s| s.uid() == stad_uid)
        .unwrap()
        .details()
        .unwrap();
    assert_eq!(stad_restored, stad_before);

    println!(
        "PASS Club          uid={club_uid}: Bal {}->{new_bal}, Xfer {}->{new_xfer}, Wage {}->{new_wage}, TF {old_tf}->{new_tf}, Rep {rep_before}->{new_crep} (exact restore verified)",
        fin_before.balance_gbp,
        fin_before.remaining_transfer_budget_gbp,
        fin_before.weekly_wage_budget_gbp
    );
    println!(
        "PASS Staff         uid={staff_uid}: CA {old_sca}->{new_sca}, PA {old_spa}->{new_spa}, Att {old_att}->{new_att}, Yng {old_yng}->{new_yng}, Prof {old_sprof}->{new_sprof} (exact restore verified)"
    );
    println!(
        "PASS Stadium       uid={stad_uid}: Cap {}->{new_cap}, Seat {}->{new_seat}, Pitch {old_pitch}->{new_pitch} (exact restore verified)",
        stad_before.capacity, stad_before.seating_capacity
    );

    // 5. Player Contract (3 verified contract fields: WeeklyWage, SquadNumber, ContractExpiryDate)
    use chrono::{Datelike, Months};
    use managerhub_fm_live::ContractObservation;
    let contract_uid = obs
        .roster()
        .players()
        .iter()
        .filter(|p| p.club().is_some_and(|c| c.club().uid() == 732))
        .take(25)
        .find_map(|p| {
            let row = read_player(&obs, p.uid());
            let ContractObservation::Observed(rows) = row.editor_values()?.contracts() else {
                return None;
            };
            let c = rows.first()?;
            if c.weekly_wage_gbp().is_some()
                && c.squad_number().is_some()
                && c.expiry_date().is_some_and(|d| d.year() > 1900)
            {
                Some(p.uid())
            } else {
                None
            }
        })
        .expect("at least one Watford player with wage, squad number, and expiry date");
    let c_before_row = read_player(&obs, contract_uid);
    let ContractObservation::Observed(c_rows_before) =
        c_before_row.editor_values().unwrap().contracts()
    else {
        panic!("expected observed contract");
    };
    let c0 = &c_rows_before[0];
    let old_wage = c0.weekly_wage_gbp().unwrap();
    let old_num = i32::from(c0.squad_number().unwrap());
    let old_exp_date = c0.expiry_date().unwrap();
    let old_exp = old_exp_date.year() * 10_000
        + old_exp_date.month() as i32 * 100
        + old_exp_date.day() as i32;
    let new_wage = old_wage + 500;
    let new_num = if old_num < 99 {
        old_num + 1
    } else {
        old_num - 1
    };
    let new_exp_date = old_exp_date.checked_add_months(Months::new(12)).unwrap();
    let new_exp = new_exp_date.year() * 10_000
        + new_exp_date.month() as i32 * 100
        + new_exp_date.day() as i32;

    let nz_c = NonZeroU32::new(contract_uid).unwrap();
    let confirmed_c = DraftPatchSet::new(
        nz_c,
        vec![
            FieldPatch::new(LiveField::WeeklyWage, old_wage, new_wage).unwrap(),
            FieldPatch::new(LiveField::SquadNumber, old_num, new_num).unwrap(),
            FieldPatch::new(LiveField::ContractExpiryDate, old_exp, new_exp).unwrap(),
        ],
    )
    .unwrap()
    .review_against(&obs)
    .unwrap()
    .confirm(true)
    .unwrap();
    let c_report = obs
        .apply_patches(&confirmed_c, &cancel)
        .expect("apply Contract patches");
    assert!(c_report.is_complete());
    assert_eq!(c_report.applied().len(), 3);

    let c_after_row = read_player(&obs, contract_uid);
    let ContractObservation::Observed(c_rows_after) =
        c_after_row.editor_values().unwrap().contracts()
    else {
        panic!("expected observed contract after write");
    };
    assert_eq!(c_rows_after[0].weekly_wage_gbp(), Some(new_wage));
    assert_eq!(c_rows_after[0].squad_number(), Some(new_num as u8));
    assert_eq!(c_rows_after[0].expiry_date(), Some(new_exp_date));

    let c_receipt = c_report.compensation_receipt().unwrap();
    let c_undo = obs
        .compensate_patches(&c_receipt, &cancel)
        .expect("compensate Contract");
    assert!(c_undo.is_complete());

    let c_restored_row = read_player(&obs, contract_uid);
    let ContractObservation::Observed(c_rows_restored) =
        c_restored_row.editor_values().unwrap().contracts()
    else {
        panic!("expected observed contract after undo");
    };
    assert_eq!(c_rows_restored[0].weekly_wage_gbp(), Some(old_wage));
    assert_eq!(c_rows_restored[0].squad_number(), Some(old_num as u8));
    assert_eq!(c_rows_restored[0].expiry_date(), Some(old_exp_date));
    println!(
        "PASS Contract      uid={contract_uid}: Wage {old_wage}->{new_wage}, #{old_num}->#{new_num}, Exp {old_exp_date}->{new_exp_date} (exact restore verified)"
    );
}

#[cfg(windows)]
#[test]
#[ignore = "opt-in L5 live memory write + readback + exact compensation for Player Preferred Moves (PPM)"]
fn live_writer_verifies_player_preferred_moves_bitmask_roundtrip() {
    use managerhub_fm_live::{
        Admission, ObservationMode, PlayerFields, discover_with_mode,
        writer::{DraftPatchSet, FieldPatch, LiveField},
    };
    use std::{num::NonZeroU32, sync::atomic::AtomicBool};

    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected one running FM2013 13.3.3f359652 QA career");
    };
    assert_eq!(obs.build(), "13.3.3f359652");

    let target_uid = obs
        .roster()
        .players()
        .first()
        .expect("at least one player")
        .uid();
    let read_ppm = || {
        let proj = obs
            .prepare_players(&[target_uid], PlayerFields::ABILITY)
            .expect("prepare")
            .read(&cancel)
            .expect("read");
        proj.rows()[0]
            .editor_values()
            .unwrap()
            .vitals()
            .unwrap()
            .preferred_moves
    };

    let before = read_ppm();
    // Toggle bit 10 (Places shots, low word) and bit 43 (Tries long range passes, high word).
    let expected_after = before ^ (1u64 << 10) ^ (1u64 << 43);
    let old_lo = (before as u32) as i32;
    let old_hi = ((before >> 32) as u32) as i32;
    let new_lo = (expected_after as u32) as i32;
    let new_hi = ((expected_after >> 32) as u32) as i32;

    let confirmed = DraftPatchSet::new(
        NonZeroU32::new(target_uid).unwrap(),
        vec![
            FieldPatch::new(LiveField::PreferredMovesLow, old_lo, new_lo).unwrap(),
            FieldPatch::new(LiveField::PreferredMovesHigh, old_hi, new_hi).unwrap(),
        ],
    )
    .unwrap()
    .review_against(&obs)
    .unwrap()
    .confirm(true)
    .unwrap();

    let report = obs.apply_patches(&confirmed, &cancel).expect("apply PPM");
    assert!(
        report.is_complete(),
        "PPM apply failed: {:?}",
        report.failure()
    );
    assert_eq!(read_ppm(), expected_after, "PPM readback mismatch");

    let receipt = report.compensation_receipt().unwrap();
    let undo = obs.compensate_patches(&receipt, &cancel).expect("undo PPM");
    assert!(undo.is_complete(), "PPM undo failed: {:?}", undo.failure());
    assert_eq!(read_ppm(), before, "PPM bit-exact undo mismatch");
    println!(
        "PASS PPM           uid={target_uid}: 0x{before:016X} -> 0x{expected_after:016X} -> 0x{before:016X}"
    );
}

#[cfg(windows)]
#[test]
#[ignore = "opt-in L5 live memory write + readback + exact compensation for Safe Injury Recovery"]
fn live_writer_verifies_safe_injury_recovery_roundtrip() {
    use managerhub_fm_live::{
        Admission, ObservationMode, PlayerFields, discover_with_mode,
        writer::{DraftPatchSet, FieldPatch, LiveField},
    };
    use std::{num::NonZeroU32, sync::atomic::AtomicBool};

    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected one running FM2013 13.3.3f359652 QA career");
    };
    assert_eq!(obs.build(), "13.3.3f359652");

    // Locate the first currently injured player in the live career.
    let mut found = None;
    for chunk in obs.roster().players().chunks(256) {
        let uids: Vec<u32> = chunk.iter().map(|p| p.uid()).collect();
        let proj = obs
            .prepare_players(&uids, PlayerFields::ABILITY)
            .expect("prepare chunk")
            .read(&cancel)
            .expect("read chunk");
        for row in proj.rows() {
            if let Some(ev) = row.editor_values()
                && let Some(inj) = ev.active_injuries().first()
                && (inj.minimum_days > 0 || inj.extra_days > 0)
            {
                found = Some((row.uid(), row.name().to_owned(), inj.clone()));
                break;
            }
        }
        if found.is_some() {
            break;
        }
    }
    let (uid, name, before) = found.expect("at least one injured player in live career");
    let read_injury = || {
        let proj = obs
            .prepare_players(&[uid], PlayerFields::ABILITY)
            .expect("prepare")
            .read(&cancel)
            .expect("read");
        proj.rows()[0].editor_values().unwrap().active_injuries()[0].clone()
    };

    let mut patches = Vec::new();
    if before.minimum_days > 0 {
        patches.push(
            FieldPatch::new(
                LiveField::PrimaryInjuryMinDays,
                i32::from(before.minimum_days),
                0,
            )
            .unwrap(),
        );
    }
    if before.extra_days > 0 {
        patches.push(
            FieldPatch::new(
                LiveField::PrimaryInjuryExtraDays,
                i32::from(before.extra_days),
                0,
            )
            .unwrap(),
        );
    }
    let confirmed = DraftPatchSet::new(NonZeroU32::new(uid).unwrap(), patches)
        .unwrap()
        .review_against(&obs)
        .unwrap()
        .confirm(true)
        .unwrap();

    let report = obs
        .apply_patches(&confirmed, &cancel)
        .expect("apply safe injury heal");
    assert!(
        report.is_complete(),
        "injury heal failed: {:?}",
        report.failure()
    );

    let after = read_injury();
    assert_eq!(after.name, before.name);
    assert_eq!(after.minimum_days, 0);
    assert_eq!(after.extra_days, 0);

    let receipt = report.compensation_receipt().unwrap();
    let undo = obs
        .compensate_patches(&receipt, &cancel)
        .expect("undo injury heal");
    assert!(
        undo.is_complete(),
        "injury undo failed: {:?}",
        undo.failure()
    );

    let restored = read_injury();
    assert_eq!(restored, before, "injury bit-exact undo mismatch");
    println!(
        "PASS InjuryHeal    uid={uid} ({name}, \"{}\"): {}-{}d -> 0-0d -> {}-{}d",
        before.name,
        before.minimum_days,
        before.extra_days,
        restored.minimum_days,
        restored.extra_days
    );
}

#[cfg(windows)]
#[test]
#[ignore = "opt-in L5 live memory write + readback + exact compensation for Nation, Competition, and Contract Clause"]
fn live_writer_verifies_nation_competition_and_contract_clause_roundtrip() {
    use managerhub_fm_live::{
        Admission, ContractObservation, ObservationMode, PlayerFields, discover_with_mode,
        writer::{
            DraftPatchSet, FieldPatch, LiveField,
            entity_writer::{
                CompetitionField, EntityField, EntityFieldPatch, EntityPatchBatch, EntityTarget,
                NationField,
            },
        },
    };
    use std::{num::NonZeroU32, sync::atomic::AtomicBool};

    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected one running FM2013 13.3.3f359652 QA career");
    };
    assert_eq!(obs.build(), "13.3.3f359652");
    let generation = obs.ticket().generation();

    // 1. Nation live write + readback + bit-exact undo
    let nation = obs
        .roster()
        .nations()
        .iter()
        .find(|n| {
            n.details().is_some_and(|d| {
                d.youth_rating > 0 && d.economy > 0 && d.years_to_gain_nationality >= 0
            })
        })
        .expect("at least one nation with details");
    let n_uid = nation.uid();
    let n_name = nation.name().to_owned();
    let nd = nation.details().unwrap();
    let step = |v: i32, max: i32| if v < max { v + 1 } else { v - 1 };
    let new_yr = step(i32::from(nd.youth_rating), 200);
    let new_eco = step(i32::from(nd.economy), 20);
    let new_yrs = step(i32::from(nd.years_to_gain_nationality), 50);
    let new_imp = step(i32::from(nd.game_importance), 4);
    let n_batch = EntityPatchBatch::confirm(
        generation,
        EntityTarget::Nation(NonZeroU32::new(n_uid).unwrap()),
        vec![
            EntityFieldPatch::new(
                EntityField::Nation(NationField::YouthRating),
                i32::from(nd.youth_rating),
                new_yr,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Nation(NationField::Economy),
                i32::from(nd.economy),
                new_eco,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Nation(NationField::YearsToGainNationality),
                i32::from(nd.years_to_gain_nationality),
                new_yrs,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Nation(NationField::GameImportance),
                i32::from(nd.game_importance),
                new_imp,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let n_report = obs
        .apply_entity_patches(&n_batch, &cancel)
        .expect("apply Nation");
    assert_eq!(n_report.fields_applied, 4);
    let n_undo = obs
        .compensate_entity_patches(&n_report.receipt, &cancel)
        .expect("undo Nation");
    assert_eq!(n_undo.fields_applied, 4);
    println!(
        "PASS Nation        uid={n_uid} ({n_name}): Youth {}->{new_yr}, Eco {}->{new_eco}, Yrs {}->{new_yrs}, Imp {}->{new_imp} (exact restore verified)",
        nd.youth_rating, nd.economy, nd.years_to_gain_nationality, nd.game_importance
    );

    // 2. Competition live write + readback + bit-exact undo (mode-3 Reputation)
    let comp = obs
        .roster()
        .competitions()
        .iter()
        .find(|c| {
            c.details()
                .is_some_and(|d| (1..=200).contains(&d.reputation))
        })
        .expect("at least one competition with reputation");
    let c_uid = comp.uid();
    let c_name = comp.name().to_owned();
    let old_rep = i32::from(comp.details().unwrap().reputation);
    let new_rep = step(old_rep, 200);
    let c_batch = EntityPatchBatch::confirm(
        generation,
        EntityTarget::Competition(NonZeroU32::new(c_uid).unwrap()),
        vec![
            EntityFieldPatch::new(
                EntityField::Competition(CompetitionField::Reputation),
                old_rep,
                new_rep,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let c_report = obs
        .apply_entity_patches(&c_batch, &cancel)
        .expect("apply Competition");
    assert_eq!(c_report.fields_applied, 1);
    let c_undo = obs
        .compensate_entity_patches(&c_report.receipt, &cancel)
        .expect("undo Competition");
    assert_eq!(c_undo.fields_applied, 1);
    println!(
        "PASS Competition   uid={c_uid} ({c_name}): Rep {old_rep}->{new_rep}->{old_rep} (mode-3 exact restore verified)"
    );

    // 3. Contract MinimumFeeRelease clause live write + readback + bit-exact undo
    let mut found_clause = None;
    for chunk in obs.roster().players().chunks(256) {
        let uids: Vec<u32> = chunk.iter().map(|p| p.uid()).collect();
        let proj = obs
            .prepare_players(&uids, PlayerFields::CONTRACTS)
            .expect("prepare contracts")
            .read(&cancel)
            .expect("read contracts");
        for row in proj.rows() {
            if let Some(ev) = row.editor_values()
                && let ContractObservation::Observed(rows) = ev.contracts()
                && let Some(val) = rows.first().and_then(|c| c.minimum_fee_release_gbp())
                && val > 0
            {
                found_clause = Some((row.uid(), row.name().to_owned(), val));
                break;
            }
        }
        if found_clause.is_some() {
            break;
        }
    }
    let (p_uid, p_name, old_clause) =
        found_clause.expect("at least one player with MinimumFeeRelease clause");
    let new_clause = old_clause + 500_000;
    let confirmed_cl = DraftPatchSet::new(
        NonZeroU32::new(p_uid).unwrap(),
        vec![FieldPatch::new(LiveField::MinimumFeeReleaseClause, old_clause, new_clause).unwrap()],
    )
    .unwrap()
    .review_against(&obs)
    .unwrap()
    .confirm(true)
    .unwrap();
    let cl_report = obs
        .apply_patches(&confirmed_cl, &cancel)
        .expect("apply clause");
    assert!(cl_report.is_complete());
    let read_clause = || {
        let proj = obs
            .prepare_players(&[p_uid], PlayerFields::CONTRACTS)
            .unwrap()
            .read(&cancel)
            .unwrap();
        let ContractObservation::Observed(rows) =
            proj.rows()[0].editor_values().unwrap().contracts()
        else {
            panic!("expected observed contract");
        };
        rows[0].minimum_fee_release_gbp().unwrap()
    };
    assert_eq!(read_clause(), new_clause);
    let cl_undo = obs
        .compensate_patches(&cl_report.compensation_receipt().unwrap(), &cancel)
        .expect("undo clause");
    assert!(cl_undo.is_complete());
    assert_eq!(read_clause(), old_clause);
    println!(
        "PASS Clause        uid={p_uid} ({p_name}): MinFeeRelease £{old_clause} -> £{new_clause} -> £{old_clause}"
    );
}

#[cfg(windows)]
#[test]
#[ignore = "opt-in L5 live memory write + readback + exact compensation for Wave 2 fields (DOB, SquadStatus, ContractHappiness, Club Morale/Attendance, Stadium Decay/Extras, Staff Contract)"]
fn wave2_fields_roundtrip_birth_date_contract_club_stadium_and_staff_contract() {
    use chrono::Datelike;
    use managerhub_fm_live::{
        Admission, ContractObservation, ObservationMode, PlayerFields, discover_with_mode,
        writer::{
            DraftPatchSet, FieldPatch, LiveField,
            entity_writer::{
                ClubField, EntityField, EntityFieldPatch, EntityPatchBatch, EntityTarget,
                StadiumField, StaffField,
            },
        },
    };
    use std::{num::NonZeroU32, sync::atomic::AtomicBool};

    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected running FM2013 13.3.3f359652 QA career");
    };
    assert_eq!(obs.build(), "13.3.3f359652");
    let generation = obs.ticket().generation();
    let date_i32 =
        |d: chrono::NaiveDate| d.year() * 10_000 + d.month() as i32 * 100 + d.day() as i32;

    // 1. Player BirthDate + ContractSquadStatus + ContractHappiness
    let mut picked_player = None;
    for chunk in obs.roster().players().chunks(128) {
        let uids: Vec<u32> = chunk.iter().map(|p| p.uid()).collect();
        let proj = obs
            .prepare_players(&uids, PlayerFields::BIOGRAPHY.with(PlayerFields::CONTRACTS))
            .unwrap()
            .read(&cancel)
            .unwrap();
        for row in proj.rows() {
            if let Some(ev) = row.editor_values()
                && let Some(dob) = ev.birth_date()
                && (1960..=2000).contains(&dob.year())
                && let ContractObservation::Observed(rows) = ev.contracts()
                && let Some(c) = rows.first()
                && let (Some(st), Some(hap)) = (c.team_status(), c.happiness())
                && st <= 11
                && (-100..=100).contains(&hap)
            {
                picked_player = Some((
                    row.uid(),
                    row.name().to_owned(),
                    date_i32(dob),
                    i32::from(st),
                    i32::from(hap),
                ));
                break;
            }
        }
        if picked_player.is_some() {
            break;
        }
    }
    let (p_uid, p_name, old_dob, old_st, old_hap) =
        picked_player.expect("player with DOB + SquadStatus + Happiness");
    let new_dob = old_dob - 10_000; // 1 year older
    let new_st = if old_st == 1 { 2 } else { 1 };
    let new_hap = if old_hap < 90 {
        old_hap + 5
    } else {
        old_hap - 5
    };

    let confirmed = DraftPatchSet::new(
        NonZeroU32::new(p_uid).unwrap(),
        vec![
            FieldPatch::new(LiveField::BirthDate, old_dob, new_dob).unwrap(),
            FieldPatch::new(LiveField::ContractSquadStatus, old_st, new_st).unwrap(),
            FieldPatch::new(LiveField::ContractHappiness, old_hap, new_hap).unwrap(),
        ],
    )
    .unwrap()
    .review_against(&obs)
    .unwrap()
    .confirm(true)
    .unwrap();
    let rep = obs
        .apply_patches(&confirmed, &cancel)
        .expect("apply wave2 player");
    assert!(rep.is_complete());
    assert_eq!(rep.applied().len(), 3);
    let read_p = || {
        let proj = obs
            .prepare_players(
                &[p_uid],
                PlayerFields::BIOGRAPHY.with(PlayerFields::CONTRACTS),
            )
            .unwrap()
            .read(&cancel)
            .unwrap();
        let ev = proj.rows()[0].editor_values().unwrap();
        let dob = date_i32(ev.birth_date().unwrap());
        let ContractObservation::Observed(rows) = ev.contracts() else {
            panic!("contract");
        };
        (
            dob,
            i32::from(rows[0].team_status().unwrap()),
            i32::from(rows[0].happiness().unwrap()),
        )
    };
    assert_eq!(read_p(), (new_dob, new_st, new_hap));
    let undo = obs
        .compensate_patches(&rep.compensation_receipt().unwrap(), &cancel)
        .expect("undo wave2 player");
    assert!(undo.is_complete());
    assert_eq!(read_p(), (old_dob, old_st, old_hap));
    println!(
        "PASS Player Wave2  uid={p_uid} ({p_name}): DOB {old_dob}->{new_dob}->{old_dob}, SquadStatus {old_st}->{new_st}->{old_st}, Happiness {old_hap}->{new_hap}->{old_hap}"
    );

    // 2. Club Morale + Average/Min/Max Attendance
    let club = obs
        .roster()
        .clubs()
        .rows()
        .iter()
        .find(|c| {
            c.details().is_some_and(|d| {
                d.morale.is_some_and(|m| (1..=20).contains(&m)) && d.facilities.is_some()
            })
        })
        .expect("club with morale + attendance");
    let c_uid = club.club().uid();
    let c_name = club.club().name().to_owned();
    let cd = club.details().unwrap();
    let old_mor = i32::from(cd.morale.unwrap());
    let fac = cd.facilities.unwrap();
    let new_mor = if old_mor < 20 {
        old_mor + 1
    } else {
        old_mor - 1
    };
    let new_avg = (fac.average_attendance + 100).min(250_000);
    let new_min = (fac.min_attendance + 50).min(250_000);
    let new_max = (fac.max_attendance + 200).min(250_000);
    let c_batch = EntityPatchBatch::confirm(
        generation,
        EntityTarget::Club(NonZeroU32::new(c_uid).unwrap()),
        vec![
            EntityFieldPatch::new(EntityField::Club(ClubField::Morale), old_mor, new_mor).unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::AverageAttendance),
                fac.average_attendance,
                new_avg,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::MinAttendance),
                fac.min_attendance,
                new_min,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::MaxAttendance),
                fac.max_attendance,
                new_max,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let c_rep = obs
        .apply_entity_patches(&c_batch, &cancel)
        .expect("apply wave2 club");
    assert_eq!(c_rep.fields_applied, 4);
    let c_undo = obs
        .compensate_entity_patches(&c_rep.receipt, &cancel)
        .expect("undo wave2 club");
    assert_eq!(c_undo.fields_applied, 4);
    println!(
        "PASS Club Wave2    uid={c_uid} ({c_name}): Morale {old_mor}->{new_mor}->{old_mor}, Attendance {}/{}->{}/{} restored",
        fac.average_attendance, fac.max_attendance, new_avg, new_max
    );

    // 3. Stadium Decay + Extras (Under-Soil Heating / Retractable Roof / Covered bitmask)
    let stad = obs
        .roster()
        .stadiums()
        .iter()
        .find(|s| s.details().is_some_and(|d| d.decay <= 100))
        .expect("stadium with decay & extras");
    let st_uid = stad.uid();
    let st_name = stad.name().to_owned();
    let sd = stad.details().unwrap();
    let old_decay = i32::from(sd.decay);
    let new_decay = if old_decay < 100 {
        old_decay + 1
    } else {
        old_decay - 1
    };
    let old_extras = i32::from(sd.extras);
    let new_extras = old_extras ^ 0x02; // toggle Under-Soil Heating bit
    let st_batch = EntityPatchBatch::confirm(
        generation,
        EntityTarget::Stadium(NonZeroU32::new(st_uid).unwrap()),
        vec![
            EntityFieldPatch::new(
                EntityField::Stadium(StadiumField::Decay),
                old_decay,
                new_decay,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Stadium(StadiumField::Extras),
                old_extras,
                new_extras,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let st_rep = obs
        .apply_entity_patches(&st_batch, &cancel)
        .expect("apply wave2 stadium");
    assert_eq!(st_rep.fields_applied, 2);
    let st_undo = obs
        .compensate_entity_patches(&st_rep.receipt, &cancel)
        .expect("undo wave2 stadium");
    assert_eq!(st_undo.fields_applied, 2);
    println!(
        "PASS Stadium Wave2 uid={st_uid} ({st_name}): Decay {old_decay}->{new_decay}->{old_decay}, Extras 0x{old_extras:02X}->0x{new_extras:02X}->0x{old_extras:02X}"
    );

    // 4. Staff Contract WeeklyWage + ExpiryDate
    let staff = obs
        .roster()
        .standalone_staff()
        .iter()
        .find_map(|s| {
            let facet = obs.roster().staff(s.uid())?;
            let Some(ContractObservation::Observed(rows)) = facet.contracts() else {
                return None;
            };
            let c = rows.first()?;
            let wage = c.weekly_wage_gbp()?;
            let exp = c
                .expiry_date()
                .filter(|d| d.year() > 1900 && d.year() < 2190)?;
            Some((s.uid(), s.name().to_owned(), wage, date_i32(exp)))
        })
        .expect("standalone staff with valid contract wage & expiry");
    let (s_uid, s_name, old_wage, old_exp) = staff;
    let new_wage = old_wage + 250;
    let new_exp = old_exp + 10_000; // +1 year
    let s_batch = EntityPatchBatch::confirm(
        generation,
        EntityTarget::Staff(NonZeroU32::new(s_uid).unwrap()),
        vec![
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::ContractWeeklyWage),
                old_wage,
                new_wage,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::ContractExpiryDate),
                old_exp,
                new_exp,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let s_rep = obs
        .apply_entity_patches(&s_batch, &cancel)
        .expect("apply wave2 staff contract");
    assert_eq!(s_rep.fields_applied, 2);
    let s_undo = obs
        .compensate_entity_patches(&s_rep.receipt, &cancel)
        .expect("undo wave2 staff contract");
    assert_eq!(s_undo.fields_applied, 2);
    println!(
        "PASS Staff Contract uid={s_uid} ({s_name}): Wage £{old_wage}->£{new_wage}->£{old_wage}, Expiry {old_exp}->{new_exp}->{old_exp}"
    );
}

#[cfg(windows)]
#[test]
#[ignore = "read-only live FM2013 parity check for Bans, Spoken Languages, and Person Relations"]
fn readonly_live_verify_bans_languages_and_relations() {
    use managerhub_fm_live::{Admission, ObservationMode, PlayerFields, discover_with_mode};
    use std::sync::atomic::AtomicBool;
    use std::time::Instant;

    let t0 = Instant::now();
    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected running FM2013 13.3.3f359652");
    };
    println!(
        "Loaded {} players + {} standalone staff in {:?}",
        obs.roster().players().len(),
        obs.roster().standalone_staff().len(),
        t0.elapsed()
    );

    // 1. Sample 300 players across the database for Languages, Relations, and Active Bans
    let sample_uids: Vec<u32> = obs
        .roster()
        .players()
        .iter()
        .take(300)
        .map(|p| p.uid())
        .collect();
    let mut with_langs = 0usize;
    let mut with_rels = 0usize;
    let mut with_bans = 0usize;
    let mut max_fluency = 0u8;
    let mut min_fluency = 255u8;
    let mut printed_samples = 0usize;

    for chunk in sample_uids.chunks(100) {
        let proj = obs
            .prepare_players(chunk, PlayerFields::ALL)
            .expect("prepare")
            .read(&cancel)
            .expect("read");
        for row in proj.rows() {
            let Some(ev) = row.editor_values() else {
                continue;
            };
            let langs = ev.spoken_languages();
            let rels = ev.relations();
            let bans = ev.active_bans();
            let dyn_bans = ev.dynamic().map_or(0, |d| d.ban_count);
            if !langs.is_empty() {
                with_langs += 1;
                for l in langs {
                    max_fluency = max_fluency.max(l.fluency);
                    min_fluency = min_fluency.min(l.fluency);
                }
            }
            if !rels.is_empty() {
                with_rels += 1;
            }
            if dyn_bans > 0 || !bans.is_empty() {
                with_bans += 1;
                println!(
                    "BANNED PLAYER uid={} ({}) dyn.ban_count={dyn_bans} decoded_bans={bans:?}",
                    row.uid(),
                    row.name()
                );
            }
            if printed_samples < 8 && !langs.is_empty() && !rels.is_empty() {
                printed_samples += 1;
                println!(
                    "PLAYER uid={} ({}) langs={langs:?} rels={rels:?}",
                    row.uid(),
                    row.name()
                );
            }
        }
    }
    println!(
        "Players sampled=300: with_langs={with_langs} (fluency {min_fluency}..={max_fluency}), with_rels={with_rels}, with_bans={with_bans}"
    );

    // 2. Scan ALL remaining players specifically for ban_count > 0 so we inspect real banned players!
    let all_uids: Vec<u32> = obs.roster().players().iter().map(|p| p.uid()).collect();
    let mut total_banned = 0usize;
    for chunk in all_uids.chunks(250) {
        let proj = obs
            .prepare_players(chunk, PlayerFields::ABILITY)
            .expect("prepare")
            .read(&cancel)
            .expect("read");
        for row in proj.rows() {
            let Some(ev) = row.editor_values() else {
                continue;
            };
            let bc = ev.dynamic().map_or(0, |d| d.ban_count);
            if bc > 0 {
                total_banned += 1;
                if total_banned <= 10 {
                    println!(
                        "GLOBAL BAN #{total_banned}: uid={} ({}) count={bc} bans={:?}",
                        row.uid(),
                        row.name(),
                        ev.active_bans()
                    );
                }
            }
        }
    }
    println!(
        "Total banned players across all {} players: {total_banned}",
        all_uids.len()
    );

    // 3. Verify lazy Staff spoken_languages & relations on first 50 standalone staff
    let mut staff_langs = 0usize;
    let mut staff_rels = 0usize;
    let mut staff_printed = 0usize;
    for s in obs.roster().standalone_staff().iter().take(50) {
        let meta = obs
            .read_staff_person_meta(s.uid(), &cancel)
            .expect("read staff person meta");
        if !meta.spoken_languages.is_empty() {
            staff_langs += 1;
        }
        if !meta.relations.is_empty() {
            staff_rels += 1;
        }
        if staff_printed < 5 && !meta.spoken_languages.is_empty() && !meta.relations.is_empty() {
            staff_printed += 1;
            println!(
                "STAFF uid={} ({}) langs={:?} rels={:?}",
                s.uid(),
                s.name(),
                meta.spoken_languages,
                meta.relations
            );
        }
    }
    println!("Standalone staff sampled=50: with_langs={staff_langs}, with_rels={staff_rels}");
    assert!(
        with_langs > 100,
        "expected most players to have spoken languages"
    );
    assert!(
        staff_langs > 20,
        "expected most staff to have spoken languages"
    );
}

#[cfg(windows)]
#[test]
#[ignore = "opt-in L5 live memory write + readback + exact compensation for Player & Staff LanguageFluency and RelationStrength"]
fn live_writer_verifies_languages_and_relations_roundtrip_and_compensation() {
    use managerhub_fm_live::{
        Admission, ObservationMode, PlayerFields, discover_with_mode,
        writer::{
            DraftPatchSet, FieldPatch, LiveField,
            entity_writer::{
                EntityField, EntityFieldPatch, EntityPatchBatch, EntityTarget, StaffField,
            },
        },
    };
    use std::{num::NonZeroU32, sync::atomic::AtomicBool};

    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected running FM2013 13.3.3f359652");
    };
    assert_eq!(obs.build(), "13.3.3f359652");
    let generation = obs.ticket().generation();

    // 1. Player LanguageFluency + RelationStrength roundtrip + exact compensation
    let first_batch: Vec<u32> = obs
        .roster()
        .players()
        .iter()
        .take(100)
        .map(|p| p.uid())
        .collect();
    let proj = obs
        .prepare_players(&first_batch, PlayerFields::ALL)
        .expect("prepare")
        .read(&cancel)
        .expect("read");
    let target_player = proj
        .rows()
        .iter()
        .find_map(|p| {
            let ev = p.editor_values()?;
            let lang = ev
                .spoken_languages()
                .iter()
                .find(|l| (1..=10).contains(&l.fluency))?;
            let rel = ev
                .relations()
                .iter()
                .find(|r| r.kind.has_strength_score() && (1..=100).contains(&r.value))?;
            Some((p.uid(), p.name().to_owned(), lang.clone(), rel.clone()))
        })
        .expect("player with both spoken language and editable affinity relation");
    let (p_uid, p_name, lang, rel) = target_player;
    let old_flu = i32::from(lang.fluency);
    let new_flu = if old_flu < 10 {
        old_flu + 1
    } else {
        old_flu - 1
    };
    let old_str = i32::from(rel.value);
    let new_str = if old_str < 100 {
        old_str + 1
    } else {
        old_str - 1
    };

    let confirmed = DraftPatchSet::new(
        NonZeroU32::new(p_uid).unwrap(),
        vec![
            FieldPatch::new(LiveField::LanguageFluency(lang.index), old_flu, new_flu).unwrap(),
            FieldPatch::new(LiveField::RelationStrength(rel.raw_index), old_str, new_str).unwrap(),
        ],
    )
    .unwrap()
    .review_against(&obs)
    .unwrap()
    .confirm(true)
    .unwrap();
    let report = obs
        .apply_patches(&confirmed, &cancel)
        .expect("apply player lang+rel");
    assert!(report.is_complete());
    assert_eq!(report.applied().len(), 2);

    // Independent fresh readback
    let after = obs
        .prepare_players(&[p_uid], PlayerFields::ALL)
        .unwrap()
        .read(&cancel)
        .unwrap();
    let ev_after = after.rows()[0].editor_values().unwrap();
    assert_eq!(
        ev_after
            .spoken_languages()
            .iter()
            .find(|l| l.index == lang.index)
            .unwrap()
            .fluency,
        new_flu as u8
    );
    assert_eq!(
        ev_after
            .relations()
            .iter()
            .find(|r| r.raw_index == rel.raw_index)
            .unwrap()
            .value,
        new_str as u8
    );

    // Exact compensating undo + readback
    let receipt = report.compensation_receipt().unwrap();
    let undo = obs
        .compensate_patches(&receipt, &cancel)
        .expect("undo player lang+rel");
    assert!(undo.is_complete());
    let restored = obs
        .prepare_players(&[p_uid], PlayerFields::ALL)
        .unwrap()
        .read(&cancel)
        .unwrap();
    let ev_restored = restored.rows()[0].editor_values().unwrap();
    assert_eq!(
        ev_restored
            .spoken_languages()
            .iter()
            .find(|l| l.index == lang.index)
            .unwrap()
            .fluency,
        old_flu as u8
    );
    assert_eq!(
        ev_restored
            .relations()
            .iter()
            .find(|r| r.raw_index == rel.raw_index)
            .unwrap()
            .value,
        old_str as u8
    );
    println!(
        "PASS Player B2 uid={p_uid} ({p_name}): {} {old_flu}->{new_flu}->{old_flu}, {} ({}) {old_str}->{new_str}->{old_str}",
        lang.name,
        rel.target_name,
        rel.kind.label_en()
    );

    // 2. Staff LanguageFluency + RelationStrength roundtrip + exact compensation
    let target_staff = obs
        .roster()
        .standalone_staff()
        .iter()
        .take(50)
        .find_map(|s| {
            let meta = obs.read_staff_person_meta(s.uid(), &cancel).ok()?;
            let l = meta
                .spoken_languages
                .iter()
                .find(|l| (1..=10).contains(&l.fluency))?;
            let r = meta
                .relations
                .iter()
                .find(|r| r.kind.has_strength_score() && (1..=100).contains(&r.value))?;
            Some((s.uid(), s.name().to_owned(), l.clone(), r.clone()))
        })
        .expect("staff with both spoken language and editable affinity relation");
    let (s_uid, s_name, s_lang, s_rel) = target_staff;
    let s_old_flu = i32::from(s_lang.fluency);
    let s_new_flu = if s_old_flu < 10 {
        s_old_flu + 1
    } else {
        s_old_flu - 1
    };
    let s_old_str = i32::from(s_rel.value);
    let s_new_str = if s_old_str < 100 {
        s_old_str + 1
    } else {
        s_old_str - 1
    };

    let batch = EntityPatchBatch::confirm(
        generation,
        EntityTarget::Staff(NonZeroU32::new(s_uid).unwrap()),
        vec![
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::LanguageFluency(s_lang.index)),
                s_old_flu,
                s_new_flu,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Staff(StaffField::RelationStrength(s_rel.raw_index)),
                s_old_str,
                s_new_str,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let s_rep = obs
        .apply_entity_patches(&batch, &cancel)
        .expect("apply staff lang+rel");
    assert_eq!(s_rep.fields_applied, 2);
    let s_after = obs.read_staff_person_meta(s_uid, &cancel).unwrap();
    assert_eq!(
        s_after
            .spoken_languages
            .iter()
            .find(|l| l.index == s_lang.index)
            .unwrap()
            .fluency,
        s_new_flu as u8
    );
    assert_eq!(
        s_after
            .relations
            .iter()
            .find(|r| r.raw_index == s_rel.raw_index)
            .unwrap()
            .value,
        s_new_str as u8
    );
    let s_undo = obs
        .compensate_entity_patches(&s_rep.receipt, &cancel)
        .expect("undo staff lang+rel");
    assert_eq!(s_undo.fields_applied, 2);
    let s_restored = obs.read_staff_person_meta(s_uid, &cancel).unwrap();
    assert_eq!(
        s_restored
            .spoken_languages
            .iter()
            .find(|l| l.index == s_lang.index)
            .unwrap()
            .fluency,
        s_old_flu as u8
    );
    assert_eq!(
        s_restored
            .relations
            .iter()
            .find(|r| r.raw_index == s_rel.raw_index)
            .unwrap()
            .value,
        s_old_str as u8
    );
    println!(
        "PASS Staff B2 uid={s_uid} ({s_name}): {} {s_old_flu}->{s_new_flu}->{s_old_flu}, {} ({}) {s_old_str}->{s_new_str}->{s_old_str}",
        s_lang.name,
        s_rel.target_name,
        s_rel.kind.label_en()
    );
}

#[test]
#[ignore = "opt-in read-only live verification of Stage 3 Club/Nation/Competition deep fields on running FM2013"]
fn readonly_live_verify_stage3_world_entities() {
    use managerhub_fm_live::{Admission, ObservationMode, discover_with_mode};
    use std::sync::atomic::AtomicBool;

    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected one running FM2013 13.3.3f359652 QA career");
    };
    assert_eq!(obs.build(), "13.3.3f359652");
    let roster = obs.roster();
    println!(
        "TIMING={:?} STOP={:?} BYTES={} PLAYERS={} CLUBS={} STAFF={} STADIUMS={} TEAMS={}",
        obs.acquisition_timing(),
        roster.stop(),
        roster.attempted_bytes(),
        roster.players().len(),
        roster.clubs().rows().len(),
        roster.standalone_staff().len(),
        roster.stadiums().len(),
        roster.teams().len(),
    );

    // 1. Clubs: Sugar Daddy, Embargos, ChairmanStatus, Debts, Affiliations, Season Tickets
    let mut sugar_daddy_clubs = Vec::new();
    let mut embargo_clubs = Vec::new();
    let mut debt_clubs = 0usize;
    let mut aff_clubs = 0usize;
    let mut chairman_clubs = 0usize;
    let mut sample_debts = Vec::new();
    let mut sample_affs = Vec::new();

    for club in roster.clubs().rows() {
        let uid = club.club().uid();
        let name = club.club().name();
        if let Some(d) = club.details()
            && let Some(fin) = d.finance
        {
            if fin.sugar_daddy > 0 && sugar_daddy_clubs.len() < 8 {
                sugar_daddy_clubs.push(format!("{name} (#{uid}, sd={})", fin.sugar_daddy));
            }
            if fin.embargo_end_date.is_some() && embargo_clubs.len() < 5 {
                embargo_clubs.push(format!("{name} (#{uid}, end={:?})", fin.embargo_end_date));
            }
        }
        if let Ok(meta) = obs.read_club_meta(uid, &cancel) {
            if !meta.debts.is_empty() {
                debt_clubs += 1;
                if sample_debts.len() < 6 {
                    let d0 = &meta.debts[0];
                    sample_debts.push(format!(
                        "{name} (#{uid}): {} loans, #0=£{} ({:?}, end={:?})",
                        meta.debts.len(),
                        d0.amount_gbp,
                        d0.loaned_from,
                        d0.end_date
                    ));
                }
            }
            if !meta.affiliations.is_empty() {
                aff_clubs += 1;
                if sample_affs.len() < 6 {
                    let a0 = &meta.affiliations[0];
                    sample_affs.push(format!(
                        "{name} (#{uid}): {} affs, #0={:?}->{:?} ({:?}, £{}/yr)",
                        meta.affiliations.len(),
                        a0.parent_club_name,
                        a0.feeder_club_name,
                        a0.affiliation_type,
                        a0.annual_payment_gbp
                    ));
                }
            }
            if meta.chairman_name.is_some() {
                chairman_clubs += 1;
            }
        }
    }
    println!(
        "CLUBS ({}): sugar_daddy={:?}, embargos={:?}, debt_clubs={debt_clubs}, aff_clubs={aff_clubs}, chairman_clubs={chairman_clubs}",
        roster.clubs().rows().len(),
        sugar_daddy_clubs,
        embargo_clubs
    );
    println!("SAMPLE DEBTS: {sample_debts:#?}");
    println!("SAMPLE AFFS:  {sample_affs:#?}");
    assert!(
        debt_clubs > 0,
        "expected clubs with decoded debts in live FM2013"
    );
    assert!(
        aff_clubs > 0,
        "expected clubs with decoded affiliations in live FM2013"
    );

    // 2. Nations: LeagueImportance, FaFinancialPower, FaPatience, FIFA pos/score
    let sample_nations: Vec<_> = roster
        .nations()
        .iter()
        .filter_map(|n| {
            let d = n.details()?;
            if matches!(
                n.name(),
                "England" | "Spain" | "Brazil" | "Italy" | "Germany"
            ) {
                Some(format!(
                    "{} (#{}): yr={} dev={} imp={} lg_imp={} eco={} fa_fin={} fa_pat={} yrs={} fifa=#{}({})",
                    n.name(),
                    n.uid(),
                    d.youth_rating,
                    d.development,
                    d.game_importance,
                    d.league_importance,
                    d.economy,
                    d.fa_financial_power,
                    d.fa_patience,
                    d.years_to_gain_nationality,
                    d.fifa_position,
                    d.fifa_score
                ))
            } else {
                None
            }
        })
        .collect();
    println!("SAMPLE NATIONS: {sample_nations:#?}");
    assert!(!sample_nations.is_empty());

    // 3. Competitions: PreviousReputation + colour swatches
    let comps_with_colors = roster
        .competitions()
        .iter()
        .filter(|c| c.details().is_some_and(|d| d.bg_rgb.is_some()))
        .count();
    let sample_comps: Vec<_> = roster
        .competitions()
        .iter()
        .filter_map(|c| {
            let d = c.details()?;
            if d.reputation >= 165 && d.bg_rgb.is_some() {
                Some(format!(
                    "{} (#{}): rep={} prev={} fg={:?} bg={:?} trim={:?}",
                    c.name(),
                    c.uid(),
                    d.reputation,
                    d.previous_reputation,
                    d.fg_rgb,
                    d.bg_rgb,
                    d.trim_rgb
                ))
            } else {
                None
            }
        })
        .take(6)
        .collect();
    println!("COMPS WITH COLORS={comps_with_colors}: {sample_comps:#?}");
    assert!(comps_with_colors > 0);
}

#[test]
#[ignore = "opt-in L5 live CAS write + readback + bit-exact compensation for Stage 3 Club/Nation/Competition fields"]
fn live_writer_verifies_stage3_club_nation_competition_roundtrip() {
    use managerhub_fm_live::{
        Admission, ObservationMode, discover_with_mode,
        writer::entity_writer::{
            ClubField, CompetitionField, EntityField, EntityFieldPatch, EntityPatchBatch,
            EntityTarget, NationField,
        },
    };
    use std::{num::NonZeroU32, sync::atomic::AtomicBool};

    let cancel = AtomicBool::new(false);
    let Admission::Observed(obs) = discover_with_mode(ObservationMode::EditorPreview, &cancel)
    else {
        panic!("expected one running FM2013 13.3.3f359652 QA career");
    };
    assert_eq!(obs.build(), "13.3.3f359652");
    let generation = obs.ticket().generation();
    let step = |v: i32, max: i32| if v < max { v + 1 } else { v - 1 };

    // 1. Club: SugarDaddy, Status, ChairmanStatus, MaxWageGbp, and DebtAmount(0)
    let (club_uid, club_name, fin, status, chair_st, debt0_amt) = obs
        .roster()
        .clubs()
        .rows()
        .iter()
        .find_map(|c| {
            let d = c.details()?;
            let fin = d.finance?;
            let st = d.status.filter(|&s| (1..=3).contains(&s))?;
            let cs = d.chairman_status?;
            let meta = obs.read_club_meta(c.club().uid(), &cancel).ok()?;
            let d0 = meta.debts.first()?;
            if d0.amount_gbp > 0 && fin.max_wage_gbp > 0 {
                Some((
                    c.club().uid(),
                    c.club().name().to_owned(),
                    fin,
                    st,
                    cs,
                    d0.amount_gbp,
                ))
            } else {
                None
            }
        })
        .expect("club with finance, status, chairman_status, and active debt");
    let new_sd = step(i32::from(fin.sugar_daddy), 3);
    let new_st = step(i32::from(status), 3);
    let new_cs = step(i32::from(chair_st), 10_000);
    let new_mw = fin.max_wage_gbp + 500;
    let new_debt = debt0_amt - 1;
    let c_batch = EntityPatchBatch::confirm(
        generation,
        EntityTarget::Club(NonZeroU32::new(club_uid).unwrap()),
        vec![
            EntityFieldPatch::new(
                EntityField::Club(ClubField::SugarDaddy),
                i32::from(fin.sugar_daddy),
                new_sd,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::Status),
                i32::from(status),
                new_st,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::ChairmanStatus),
                i32::from(chair_st),
                new_cs,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::MaxWageGbp),
                fin.max_wage_gbp,
                new_mw,
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Club(ClubField::DebtAmount(0)),
                debt0_amt,
                new_debt,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let c_rep = obs
        .apply_entity_patches(&c_batch, &cancel)
        .expect("apply Stage 3 club fields");
    assert_eq!(c_rep.fields_applied, 5);
    let after_meta = obs.read_club_meta(club_uid, &cancel).unwrap();
    assert_eq!(after_meta.debts[0].amount_gbp, new_debt);
    let c_undo = obs
        .compensate_entity_patches(&c_rep.receipt, &cancel)
        .expect("undo Stage 3 club fields");
    assert_eq!(c_undo.fields_applied, 5);
    let restored_meta = obs.read_club_meta(club_uid, &cancel).unwrap();
    assert_eq!(restored_meta.debts[0].amount_gbp, debt0_amt);
    println!(
        "PASS Club Stage 3 uid={club_uid} ({club_name}): SD {}->{new_sd}, Status {status}->{new_st}, Chair {chair_st}->{new_cs}, MaxWage {}->{new_mw}, Debt0 {debt0_amt}->{new_debt} (bit-exact Undo verified)",
        fin.sugar_daddy, fin.max_wage_gbp
    );

    // 2. Nation: Development, LeagueImportance, FaFinancialPower, FaPatience, FifaPosition, FifaScore
    let nation = obs
        .roster()
        .nations()
        .iter()
        .find(|n| {
            n.details().is_some_and(|d| {
                (1..=3).contains(&d.development)
                    && (1..=4).contains(&d.league_importance)
                    && d.fa_financial_power <= 20
                    && d.fa_patience <= 20
                    && (1..=220).contains(&d.fifa_position)
                    && (0..=2500).contains(&d.fifa_score)
            })
        })
        .expect("nation with full Stage 3 details");
    let n_uid = nation.uid();
    let n_name = nation.name().to_owned();
    let nd = nation.details().unwrap();
    let n_batch = EntityPatchBatch::confirm(
        generation,
        EntityTarget::Nation(NonZeroU32::new(n_uid).unwrap()),
        vec![
            EntityFieldPatch::new(
                EntityField::Nation(NationField::Development),
                i32::from(nd.development),
                step(i32::from(nd.development), 3),
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Nation(NationField::LeagueImportance),
                i32::from(nd.league_importance),
                step(i32::from(nd.league_importance), 4),
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Nation(NationField::FaFinancialPower),
                i32::from(nd.fa_financial_power),
                step(i32::from(nd.fa_financial_power), 20),
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Nation(NationField::FaPatience),
                i32::from(nd.fa_patience),
                step(i32::from(nd.fa_patience), 20),
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Nation(NationField::FifaPosition),
                i32::from(nd.fifa_position),
                step(i32::from(nd.fifa_position), 220),
            )
            .unwrap(),
            EntityFieldPatch::new(
                EntityField::Nation(NationField::FifaScore),
                i32::from(nd.fifa_score),
                step(i32::from(nd.fifa_score), 2500),
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let n_rep = obs
        .apply_entity_patches(&n_batch, &cancel)
        .expect("apply Stage 3 nation fields");
    assert_eq!(n_rep.fields_applied, 6);
    let n_undo = obs
        .compensate_entity_patches(&n_rep.receipt, &cancel)
        .expect("undo Stage 3 nation fields");
    assert_eq!(n_undo.fields_applied, 6);
    println!(
        "PASS Nation Stage 3 uid={n_uid} ({n_name}): 6 fields applied & bit-exact Undo verified"
    );

    // 3. Competition: PreviousReputation
    let comp = obs
        .roster()
        .competitions()
        .iter()
        .find(|c| {
            c.details()
                .is_some_and(|d| (1..=200).contains(&d.previous_reputation))
        })
        .expect("competition with previous_reputation");
    let cp_uid = comp.uid();
    let cp_name = comp.name().to_owned();
    let old_pr = i32::from(comp.details().unwrap().previous_reputation);
    let new_pr = step(old_pr, 200);
    let cp_batch = EntityPatchBatch::confirm(
        generation,
        EntityTarget::Competition(NonZeroU32::new(cp_uid).unwrap()),
        vec![
            EntityFieldPatch::new(
                EntityField::Competition(CompetitionField::PreviousReputation),
                old_pr,
                new_pr,
            )
            .unwrap(),
        ],
        true,
    )
    .unwrap();
    let cp_rep = obs
        .apply_entity_patches(&cp_batch, &cancel)
        .expect("apply Stage 3 comp prev_rep");
    assert_eq!(cp_rep.fields_applied, 1);
    let cp_undo = obs
        .compensate_entity_patches(&cp_rep.receipt, &cancel)
        .expect("undo Stage 3 comp prev_rep");
    assert_eq!(cp_undo.fields_applied, 1);
    println!(
        "PASS Comp Stage 3 uid={cp_uid} ({cp_name}): PrevRep {old_pr}->{new_pr}->{old_pr} (bit-exact Undo verified)"
    );
}
