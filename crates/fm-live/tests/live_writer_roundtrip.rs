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
