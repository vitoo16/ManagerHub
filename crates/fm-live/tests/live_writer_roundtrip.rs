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
        writer::{DraftPatchSet, FieldPatch, LiveField, WriteError},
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
    let fields = PlayerFields::RATINGS.with(PlayerFields::ABILITY);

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

    // Exercise BOTH an ordinary Player and a dual PlayerStaff with 4 fields each:
    // Attribute (passing), Position (MC), CA (mode-3 u16), PA (mode-3 u16).
    for (label, uid) in [("Player", ordinary_uid), ("PlayerStaff", dual_uid)] {
        let before = read_fresh(&obs, uid);
        let ability = before
            .editor_values()
            .and_then(|v| v.ability())
            .expect("observed CA/PA");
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

        let new_passing = if old_passing < 20 {
            old_passing + 1
        } else {
            old_passing - 1
        };
        let new_mc = if old_mc < 20 { old_mc + 1 } else { old_mc - 1 };
        let new_pa = if old_pa < 200 { old_pa + 1 } else { old_pa - 1 };
        let new_ca = if old_ca < new_pa {
            old_ca + 1
        } else {
            old_ca - 1
        };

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

        // 2. Positive batch: write Passing + pos:MC + CA (mode-3) + PA (mode-3) together.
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
            ],
        )
        .unwrap()
        .review_against(&obs)
        .unwrap()
        .confirm(true)
        .unwrap();

        let report = obs.apply_patches(&confirmed, &cancel).expect("live apply");
        assert!(report.is_complete(), "apply failed: {:?}", report.failure());
        assert_eq!(report.applied().len(), 4);

        // 3. Independent uncached readback verification of all 4 written fields.
        let after = read_fresh(&obs, uid);
        let after_ability = after.editor_values().unwrap().ability().unwrap();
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
        assert_eq!(undo_report.applied().len(), 4);

        let restored = read_fresh(&obs, uid);
        assert_eq!(
            restored.editor_values(),
            before.editor_values(),
            "{label} uid={uid} must be restored bit-for-bit (including ratings_fingerprint & CA/PA)"
        );

        println!(
            "PASS {label:11} uid={uid}: Passing {old_passing}->{new_passing}->{old_passing}, pos:MC {old_mc}->{new_mc}->{old_mc}, CA {old_ca}->{new_ca}->{old_ca}, PA {old_pa}->{new_pa}->{old_pa} (exact raw restore verified)"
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
