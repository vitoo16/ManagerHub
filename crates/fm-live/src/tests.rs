use super::*;

#[test]
fn career_marker_requires_stable_nonzero_pair_and_rejects_a_changed_save() {
    let a = stable_career_marker(7, 7, 7, 7).unwrap();
    let post_save =
        stable_career_marker(0x0062_098D, 0xB089_722D, 0x0062_098D, 0xB089_722D).unwrap();
    let b = stable_career_marker(19, 19, 19, 19).unwrap();
    assert_eq!(require_same_career(a, a), Ok(()));
    assert_eq!(require_same_career(post_save, post_save), Ok(()));
    assert_eq!(require_same_career(a, b), Err(LiveError::CareerChanged));
    assert_eq!(
        require_same_career(a, post_save),
        Err(LiveError::CareerChanged)
    );
    for (active, mirror, ra, rm) in [
        (0, 0, 0, 0),
        (0, 7, 0, 7),
        (7, 0, 7, 0),
        (7, 19, 8, 19),
        (7, 19, 7, 20),
    ] {
        assert_eq!(
            stable_career_marker(active, mirror, ra, rm),
            Err(LiveError::NoStableCareer)
        );
    }
}

#[test]
fn observation_tickets_expire_without_extension_and_dates_are_not_careers() {
    let now = Instant::now();
    let date = NaiveDate::from_ymd_opt(2013, 1, 1).unwrap();
    let ticket = ObservationTicket {
        generation: next_observation_generation().unwrap(),
        candidate: Candidate {
            pid: 1,
            edition: GameEdition::Fm2013,
            mode: ObservationMode::Public,
            creation_ticks: Ok(42),
        },
        date,
        observed_at: now,
        image_path: PathBuf::from("synthetic"),
        image_base: 0x10000,
        career_marker: (NonZeroU32::MIN, NonZeroU32::MIN),
        incarnation: IncarnationSnapshot::default(),
        #[cfg(windows)]
        fm26_incarnation: None,
    };
    assert!(!ticket.expired_at(now));
    assert!(ticket.expired_at(now + MAX_OBSERVATION_AGE));
    let future = now + Duration::from_secs(1);
    let mut moved_clock = ticket.clone();
    moved_clock.observed_at = future;
    assert!(moved_clock.expired_at(now));
    let mut different_generation = ticket.clone();
    different_generation.generation = next_observation_generation().unwrap();
    assert_ne!(ticket, different_generation);
    assert_eq!(
        classify_observation_date(date, date),
        ObservationCheck::Matched
    );
    let next = date.succ_opt().unwrap();
    assert_eq!(
        classify_observation_date(date, next),
        ObservationCheck::DateChanged(next)
    );
    assert_eq!(
        classify_observation_date(next, date),
        ObservationCheck::DateChanged(date)
    );
    let cancelled = AtomicBool::new(true);
    assert_eq!(
        check_observation(&ticket, &cancelled),
        ObservationCheck::Rejected(LiveError::Cancelled)
    );
    if let Some(past) = now.checked_sub(MAX_OBSERVATION_AGE) {
        let mut expired = ticket.clone();
        expired.observed_at = past;
        assert_eq!(
            check_observation(&expired, &AtomicBool::new(false)),
            ObservationCheck::Expired
        );
    }
    assert!(!format!("{ticket:?}").contains("synthetic"));
}

#[test]
fn existing_exact_profile_is_consistent() {
    let value = profile().unwrap();
    assert_eq!(value.game_date.image_size, 45_297_664);
    assert_eq!(value.game_date.rva, 38_309_656);
}

#[test]
fn image_hash_requires_exact_bounded_length_and_digest() {
    let image = b"synthetic executable";
    let digest = format!("{:x}", Sha256::digest(image));
    let cancel = AtomicBool::new(false);
    let size = image.len() as u64;
    assert_eq!(verify_image(&image[..], size, &digest, &cancel), Ok(()));
    assert_eq!(
        verify_image(&image[..], size, &"0".repeat(64), &cancel),
        Err(LiveError::UnsupportedBuild)
    );
    for length in [size - 1, size + 1] {
        assert_eq!(
            verify_image(&image[..], length, &digest, &cancel),
            Err(LiveError::ImageUnavailable)
        );
    }
    assert_eq!(
        verify_image(&image[..], MAX_EXECUTABLE + 1, &digest, &cancel),
        Err(LiveError::UnsupportedBuild)
    );
    cancel.store(true, Ordering::Release);
    assert_eq!(
        verify_image(&image[..], size, &digest, &cancel),
        Err(LiveError::Cancelled)
    );
}

#[test]
fn repeated_native_date_rejects_changes_sentinels_and_overflow() {
    let bytes = |day: i16, year: i16| {
        let [a, b] = day.to_le_bytes();
        let [c, d] = year.to_le_bytes();
        [a, b, c, d]
    };
    let leap = bytes(365, 2012);
    assert_eq!(stable_date(leap, leap).unwrap().to_string(), "2012-12-31");
    assert_eq!(decode_date(bytes(365, 2013)), Err(LiveError::InvalidDate));
    assert_eq!(decode_date(bytes(-1, 2013)), Err(LiveError::InvalidDate));
    assert_eq!(decode_date(bytes(0, 0)), Err(LiveError::InvalidDate));
    assert_eq!(
        stable_date(leap, bytes(0, 2013)),
        Err(LiveError::ChangingDate)
    );
}

#[test]
fn incarnation_check_rejects_replaced_roots_or_reallocated_sentinel_anchors() {
    use std::collections::BTreeMap;

    let mut memory = BTreeMap::new();
    let mut put_word = |addr: u32, val: u32| {
        for (i, byte) in val.to_le_bytes().iter().enumerate() {
            memory.insert(addr + i as u32, *byte);
        }
    };
    let anchor = ObjectAnchor {
        person: 0x20164,
        base: 0x20000,
        marker: 0x50000,
        uid: 1001,
        sid: 7,
        attr: 0x40000,
        first_name: 0x30000,
        last_name: 0x31000,
    };
    put_word(anchor.person, anchor.marker);
    put_word(anchor.person + 20, anchor.uid);
    put_word(anchor.person + 24, anchor.sid);
    put_word(anchor.person + 28, anchor.uid);
    put_word(anchor.person + 92, anchor.first_name);
    put_word(anchor.person + 96, anchor.last_name);
    put_word(anchor.base + 228, anchor.attr);

    let roots = RootIncarnation {
        game_vtable: 0x020B_7794,
        database_ptr: 0x063A_21A8,
        database_names_begin: 0x113D_5020,
        database_names_end: 0x1146_CAF8,
        database_summary_ptr: 0x0F90_FC60,
        comp_manager_ptr: 0x424C_6010,
        load_utility_ptr: 0x069C_2FF0,
        save_utility_ptr: 0x06A5_9920,
    };
    let snapshot = IncarnationSnapshot {
        roots,
        anchors: vec![anchor],
    };
    let mut read = |addr: u32, out: &mut [u8]| {
        for (i, byte) in out.iter_mut().enumerate() {
            let Some(value) = memory.get(&(addr + i as u32)) else {
                return false;
            };
            *byte = *value;
        }
        true
    };
    assert_eq!(
        require_same_incarnation(&snapshot, &roots, &mut read),
        Ok(())
    );

    // Inserting a UID shifts the new sample without replacing the old player.
    let earlier = ObjectAnchor { uid: 999, ..anchor };
    assert_eq!(
        require_refresh_continuity(&snapshot, &roots, &[earlier, anchor], &mut read),
        Ok(())
    );
    // Old bytes still match, but the fresh index lost or replaced this UID.
    for locations in [
        vec![earlier],
        vec![ObjectAnchor {
            person: anchor.person + 4,
            ..anchor
        }],
    ] {
        assert_eq!(
            require_refresh_continuity(&snapshot, &roots, &locations, &mut read),
            Err(LiveError::CareerChanged)
        );
    }
    // The index was coherent during the scan but the final live read failed.
    assert_eq!(
        require_refresh_continuity(&snapshot, &roots, &[anchor], &mut |_, _| false),
        Err(LiveError::CareerChanged)
    );

    // Simulate same-career reload where DATABASE* or COMP_MANAGER* changes.
    let mut changed_roots = roots;
    changed_roots.comp_manager_ptr = 0x4300_0010;
    assert_eq!(
        require_same_incarnation(&snapshot, &changed_roots, &mut read),
        Err(LiveError::CareerChanged)
    );

    // Simulate same-career reload where roots somehow matched but a sentinel object's attr pointer moved.
    memory.insert(anchor.base + 228, 0xFF);
    let mut read_moved = |addr: u32, out: &mut [u8]| {
        for (i, byte) in out.iter_mut().enumerate() {
            let Some(value) = memory.get(&(addr + i as u32)) else {
                return false;
            };
            *byte = *value;
        }
        true
    };
    assert_eq!(
        require_same_incarnation(&snapshot, &roots, &mut read_moved),
        Err(LiveError::CareerChanged)
    );

    // Anchor selection stays bounded at MAX_OBJECT_ANCHORS and spans first..last.
    let many: Vec<_> = (0..100u32)
        .map(|i| ObjectAnchor {
            uid: i + 1,
            ..anchor
        })
        .collect();
    let selected = select_object_anchors(&many);
    assert_eq!(selected.len(), MAX_OBJECT_ANCHORS);
    assert_eq!(selected.first().unwrap().uid, 1);
    assert_eq!(selected.last().unwrap().uid, 100);

    // Debug output must never leak native root or anchor coordinates.
    let ticket = ObservationTicket {
        generation: next_observation_generation().unwrap(),
        candidate: Candidate {
            pid: 1,
            edition: GameEdition::Fm2013,
            mode: ObservationMode::Public,
            creation_ticks: Ok(42),
        },
        date: NaiveDate::from_ymd_opt(2012, 7, 17).unwrap(),
        observed_at: Instant::now(),
        image_path: PathBuf::from("synthetic"),
        image_base: 0x000E_0000,
        career_marker: (NonZeroU32::MIN, NonZeroU32::MIN),
        incarnation: snapshot,
        #[cfg(windows)]
        fm26_incarnation: None,
    };
    let debug = format!("{ticket:?}");
    assert!(!debug.contains("063a21a8"));
    assert!(!debug.contains("20164"));
}

#[test]
fn incarnation_tolerates_single_player_retirement_among_sixteen_anchors_but_rejects_reload() {
    use std::collections::BTreeMap;

    let mut memory = BTreeMap::new();
    let mut put_word = |addr: u32, val: u32| {
        for (i, byte) in val.to_le_bytes().iter().enumerate() {
            memory.insert(addr + i as u32, *byte);
        }
    };

    let anchors: Vec<ObjectAnchor> = (0..16u32)
        .map(|i| {
            let base = 0x20000 + i * 0x1000;
            let anchor = ObjectAnchor {
                person: base + 0x164,
                base,
                marker: 0x50000,
                uid: 1000 + i,
                sid: 10 + i,
                attr: 0x40000 + i * 0x100,
                first_name: 0x30000 + i * 0x10,
                last_name: 0x31000 + i * 0x10,
            };
            put_word(anchor.person, anchor.marker);
            put_word(anchor.person + 20, anchor.uid);
            put_word(anchor.person + 24, anchor.sid);
            put_word(anchor.person + 28, anchor.uid);
            put_word(anchor.person + 92, anchor.first_name);
            put_word(anchor.person + 96, anchor.last_name);
            put_word(anchor.base + 228, anchor.attr);
            anchor
        })
        .collect();

    let roots = RootIncarnation {
        game_vtable: 0x020B_7794,
        database_ptr: 0x063A_21A8,
        database_names_begin: 0x113D_5020,
        database_names_end: 0x1146_CAF8,
        database_summary_ptr: 0x0F90_FC60,
        comp_manager_ptr: 0x424C_6010,
        load_utility_ptr: 0x069C_2FF0,
        save_utility_ptr: 0x06A5_9920,
    };
    let snapshot = IncarnationSnapshot {
        roots,
        anchors: anchors.clone(),
    };

    let read_from = |mem: &BTreeMap<u32, u8>, addr: u32, out: &mut [u8]| -> bool {
        for (i, byte) in out.iter_mut().enumerate() {
            let Some(value) = mem.get(&(addr + i as u32)) else {
                return false;
            };
            *byte = *value;
        }
        true
    };

    // 16/16 match passes.
    assert_eq!(
        require_same_incarnation(&snapshot, &roots, &mut |a, o| read_from(&memory, a, o)),
        Ok(())
    );
    assert_eq!(
        require_refresh_continuity(&snapshot, &roots, &anchors, &mut |a, o| read_from(
            &memory, a, o
        )),
        Ok(())
    );

    // 15/16 match (1 retired player reallocated / removed from fresh roster) -> Ok(()) with same roots.
    let mut one_retired_mem = memory.clone();
    one_retired_mem.insert(anchors[7].base + 228, 0xFF);
    let mut fifteen_locations = anchors.clone();
    fifteen_locations.remove(7);
    assert_eq!(
        require_same_incarnation(&snapshot, &roots, &mut |a, o| read_from(
            &one_retired_mem,
            a,
            o
        )),
        Ok(())
    );
    assert_eq!(
        require_refresh_continuity(&snapshot, &roots, &fifteen_locations, &mut |a, o| {
            read_from(&one_retired_mem, a, o)
        }),
        Ok(())
    );

    // 8/16 match -> Err(LiveError::CareerChanged).
    let mut eight_lost_mem = memory.clone();
    for anchor in &anchors[8..] {
        eight_lost_mem.insert(anchor.base + 228, 0xFF);
    }
    assert_eq!(
        require_same_incarnation(&snapshot, &roots, &mut |a, o| read_from(
            &eight_lost_mem,
            a,
            o
        )),
        Err(LiveError::CareerChanged)
    );
    assert_eq!(
        require_refresh_continuity(&snapshot, &roots, &anchors[..8], &mut |a, o| read_from(
            &eight_lost_mem,
            a,
            o
        )),
        Err(LiveError::CareerChanged)
    );

    // Changed roots with all 16 anchors intact -> Err(LiveError::CareerChanged).
    let mut changed_roots = roots;
    changed_roots.database_ptr = 0x0700_0000;
    assert_eq!(
        require_same_incarnation(&snapshot, &changed_roots, &mut |a, o| read_from(
            &memory, a, o
        )),
        Err(LiveError::CareerChanged)
    );
}

#[test]
fn root_incarnation_rejects_null_unreadable_wrong_vtable_busy_or_invalid_vectors() {
    use std::collections::BTreeMap;

    let base: usize = 0x000E_0000;
    let base_u32 = base as u32;
    let make_env = || {
        let mut img = BTreeMap::<u32, u32>::new();
        let mut mem = BTreeMap::<u32, u8>::new();
        let mut put_w = |addr: u32, val: u32| {
            for (i, b) in val.to_le_bytes().iter().enumerate() {
                mem.insert(addr + i as u32, *b);
            }
        };
        img.insert(GAME_SINGLETON_RVA, base_u32 + GAME_VTABLE_RVA);
        img.insert(GAME_LOAD_UTILITY_RVA, 0x069C_2FF0);
        img.insert(GAME_SAVE_UTILITY_RVA, 0x06A5_9920);
        img.insert(DATABASE_PTR_RVA, 0x063A_21A8);
        img.insert(DATABASE_SUMMARY_PTR_RVA, 0x0F90_FC60);
        img.insert(GAME_COMP_MANAGER_RVA, 0x424C_6010);

        put_w(0x069C_2FF0, base_u32 + LOAD_UTILITY_VTABLE_RVA);
        put_w(0x069C_2FF0 + UTILITY_STATE_TAG_OFFSET, UTILITY_STATE_NONE);
        put_w(0x06A5_9920, base_u32 + SAVE_UTILITY_VTABLE_RVA);
        put_w(0x06A5_9920 + UTILITY_STATE_TAG_OFFSET, UTILITY_STATE_NONE);
        put_w(0x06A5_9920 + UTILITY_ACTIVE_OFFSET, 0);
        put_w(0x063A_21A8, base_u32 + DATABASE_VTABLE_RVA);
        put_w(0x063A_21A8 + DATABASE_PERSON_NAMES_OFFSET, 0x113D_5020);
        put_w(0x063A_21A8 + DATABASE_PERSON_NAMES_OFFSET + 4, 0x1146_CAF8);
        put_w(0x0F90_FC60, base_u32 + DATABASE_SUMMARY_VTABLE_RVA);
        put_w(0x424C_6010, base_u32 + COMP_MANAGER_VTABLE_RVA);
        (img, mem)
    };
    let run = |img: &BTreeMap<u32, u32>, mem: &BTreeMap<u32, u8>| {
        validate_root_incarnation(
            base,
            &mut |rva| img.get(&rva).copied().ok_or(LiveError::MemoryUnavailable),
            &mut |addr, out| {
                for (i, b) in out.iter_mut().enumerate() {
                    let Some(v) = mem.get(&(addr + i as u32)) else {
                        return false;
                    };
                    *b = *v;
                }
                true
            },
        )
    };

    // 1. Complete valid roots pass and bind save_utility_ptr.
    let (img, mem) = make_env();
    let valid = run(&img, &mem).ok().unwrap();
    assert_eq!(valid.save_utility_ptr, 0x06A5_9920);
    assert_eq!(valid.load_utility_ptr, 0x069C_2FF0);

    // 2. Null load_utility_ptr or save_utility_ptr fails closed (never skipped!).
    for slot in [
        GAME_LOAD_UTILITY_RVA,
        GAME_SAVE_UTILITY_RVA,
        DATABASE_PTR_RVA,
        DATABASE_SUMMARY_PTR_RVA,
        GAME_COMP_MANAGER_RVA,
    ] {
        let (mut img, mem) = make_env();
        img.insert(slot, 0);
        assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));
    }

    // 3. Post-save idle SAVE_UTILITY ("SAVE" with +0x34 == 0) passes;
    // active (+0x34 != 0), unreadable +0x34, or non-idle state tag fails closed.
    {
        let (img, mut mem) = make_env();
        for (i, b) in UTILITY_STATE_SAVE.to_le_bytes().iter().enumerate() {
            mem.insert(0x06A5_9920u32 + UTILITY_STATE_TAG_OFFSET + i as u32, *b);
        }
        assert!(run(&img, &mem).is_ok());

        for (i, b) in 1u32.to_le_bytes().iter().enumerate() {
            mem.insert(0x06A5_9920u32 + UTILITY_ACTIVE_OFFSET + i as u32, *b);
        }
        assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));

        mem.remove(&(0x06A5_9920u32 + UTILITY_ACTIVE_OFFSET));
        assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));
    }
    for util in [0x069C_2FF0u32, 0x06A5_9920u32] {
        let (img, mut mem) = make_env();
        for (i, b) in 0x4C4F_4144u32.to_le_bytes().iter().enumerate() {
            mem.insert(util + UTILITY_STATE_TAG_OFFSET + i as u32, *b);
        }
        assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));
    }

    // 4. Unreadable or invalid DATABASE person_names vector fails closed (no (0, 0) fallback!).
    let (img, mut mem) = make_env();
    mem.remove(&(0x063A_21A8 + DATABASE_PERSON_NAMES_OFFSET));
    assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));

    let (img, mut mem) = make_env();
    // Inverted vector (end < begin) must fail closed.
    for (i, b) in 0x113D_5000u32.to_le_bytes().iter().enumerate() {
        mem.insert(
            0x063A_21A8 + DATABASE_PERSON_NAMES_OFFSET + 4 + i as u32,
            *b,
        );
    }
    assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));

    // 5. Wrong vtable on DATABASE or LOAD_UTILITY fails closed.
    let (img, mut mem) = make_env();
    for (i, b) in 0xDEAD_BEEFu32.to_le_bytes().iter().enumerate() {
        mem.insert(0x063A_21A8 + i as u32, *b);
    }
    assert_eq!(run(&img, &mem).err(), Some(LiveError::NoStableCareer));
}

#[test]
fn live_simulation_date_reads_current_date_singleton_and_fails_closed() {
    use std::collections::BTreeMap;

    let base: usize = 0x00F9_0000;
    let base_u32 = base as u32;
    let cd_ptr: u32 = 0x069A_2528;
    let si_ptr: u32 = 0x06A7_3648;
    let put_w = |mem: &mut BTreeMap<u32, u8>, addr: u32, val: u32| {
        for (i, b) in val.to_le_bytes().iter().enumerate() {
            mem.insert(addr + i as u32, *b);
        }
    };
    let make_env = |date_word: u32| {
        let mut img = BTreeMap::<u32, u32>::new();
        let mut mem = BTreeMap::<u32, u8>::new();
        img.insert(CURRENT_DATE_PTR_RVA, cd_ptr);
        put_w(&mut mem, cd_ptr, base_u32 + CURRENT_DATE_VTABLE_RVA);
        put_w(&mut mem, cd_ptr + 4, si_ptr);
        put_w(&mut mem, si_ptr, base_u32 + SI_DATE_VTABLE_RVA);
        put_w(&mut mem, si_ptr + 4, date_word);
        (img, mem)
    };
    let run = |img: &BTreeMap<u32, u32>, mem: &BTreeMap<u32, u8>| {
        read_live_simulation_date(
            base,
            &mut |rva| img.get(&rva).copied().ok_or(LiveError::MemoryUnavailable),
            &mut |addr, buf| {
                for (i, slot) in buf.iter_mut().enumerate() {
                    let Some(&byte) = mem.get(&(addr + i as u32)) else {
                        return false;
                    };
                    *slot = byte;
                }
                true
            },
        )
    };

    // 1. Valid live simulation date (2012-11-15 -> doy=319, year=2012)
    let (img, mem) = make_env((2012u32 << 16) | 319u32);
    assert_eq!(
        run(&img, &mem),
        Ok(NaiveDate::from_ymd_opt(2012, 11, 15).unwrap())
    );

    // 2. Advances cleanly to 2012-11-16 without touching legacy GAME+0x80
    let (img2, mem2) = make_env((2012u32 << 16) | 320u32);
    assert_eq!(
        run(&img2, &mem2),
        Ok(NaiveDate::from_ymd_opt(2012, 11, 16).unwrap())
    );

    // 3. Null CURRENT_DATE or wrong vtable fails closed
    let (mut img_null, mem_null) = make_env((2012u32 << 16) | 319u32);
    img_null.insert(CURRENT_DATE_PTR_RVA, 0);
    assert_eq!(run(&img_null, &mem_null), Err(LiveError::NoStableCareer));

    let (img_badvt, mut mem_badvt) = make_env((2012u32 << 16) | 319u32);
    put_w(&mut mem_badvt, si_ptr, 0xDEAD_BEEF);
    assert_eq!(run(&img_badvt, &mem_badvt), Err(LiveError::NoStableCareer));

    // 4. Mid-transition date change between repeat reads returns ChangingDate
    let (img_chg, mem_chg) = make_env((2012u32 << 16) | 319u32);
    let mut date_reads = 0usize;
    let res = read_live_simulation_date(
        base,
        &mut |rva| {
            img_chg
                .get(&rva)
                .copied()
                .ok_or(LiveError::MemoryUnavailable)
        },
        &mut |addr, buf| {
            if addr == si_ptr + 4 {
                date_reads += 1;
                let w = if date_reads == 1 {
                    (2012u32 << 16) | 319u32
                } else {
                    (2012u32 << 16) | 320u32
                };
                buf.copy_from_slice(&w.to_le_bytes());
                return true;
            }
            for (i, slot) in buf.iter_mut().enumerate() {
                let Some(&byte) = mem_chg.get(&(addr + i as u32)) else {
                    return false;
                };
                *slot = byte;
            }
            true
        },
    );
    assert_eq!(res, Err(LiveError::ChangingDate));

    // 5. Sentinel 0/0 date returns InvalidDate
    let (img_zero, mem_zero) = make_env(0);
    assert_eq!(run(&img_zero, &mem_zero), Err(LiveError::InvalidDate));
}

#[cfg(not(windows))]
#[test]
fn non_windows_does_not_claim_attachment() {
    let cancel = AtomicBool::new(false);
    assert_eq!(
        discover(&cancel),
        Admission::Rejected(LiveError::UnsupportedPlatform)
    );
    cancel.store(true, Ordering::Release);
    assert_eq!(discover(&cancel), Admission::Rejected(LiveError::Cancelled));
}

#[cfg(test)]
mod bounded_batch_tests {
    use super::*;

    #[test]
    fn complete_cohorts_are_not_truncated_at_the_transport_limit() {
        for size in [0u32, 255, 256, 257, 1_000, 10_000, 50_000, 150_000] {
            let uids: Vec<_> = (1..=size).collect();
            let cancel = AtomicBool::new(false);
            let result = fold_bounded_player_batches(
                &uids,
                (0usize, 0u64),
                &cancel,
                |(processed, sum), batch| {
                    assert!(batch.len() <= MAX_PLAYER_PROJECTIONS);
                    *processed += batch.len();
                    *sum += batch.iter().map(|&uid| u64::from(uid)).sum::<u64>();
                    Ok(())
                },
                || Ok(()),
            )
            .unwrap();
            let n = u64::from(size);
            assert_eq!(result, (size as usize, n * (n + 1) / 2));
        }
    }

    #[test]
    fn cancellation_and_source_failure_prevent_final_publication() {
        let uids: Vec<_> = (1..=1_000).collect();
        let cancel = AtomicBool::new(false);
        let mut batches = 0;
        let result = fold_bounded_player_batches(
            &uids,
            (),
            &cancel,
            |_, _| {
                batches += 1;
                cancel.store(true, Ordering::Release);
                Ok(())
            },
            || panic!("cancelled query must not reach final validation"),
        );
        assert_eq!(result, Err(LiveError::Cancelled));
        assert_eq!(batches, 1);
        cancel.store(false, Ordering::Release);
        assert_eq!(
            fold_bounded_player_batches(
                &uids,
                (),
                &cancel,
                |_, _| Ok(()),
                || { Err(LiveError::CareerChanged) }
            ),
            Err(LiveError::CareerChanged)
        );
    }

    #[test]
    fn duplicate_across_batch_boundary_is_rejected() {
        let mut uids: Vec<_> = (1..=257).collect();
        uids[256] = 256;
        let cancel = AtomicBool::new(false);
        assert_eq!(
            fold_bounded_player_batches(
                &uids,
                (),
                &cancel,
                |_, _| Ok(()),
                || { panic!("invalid cohort must not publish") }
            ),
            Err(LiveError::MemoryUnavailable)
        );
    }
}
