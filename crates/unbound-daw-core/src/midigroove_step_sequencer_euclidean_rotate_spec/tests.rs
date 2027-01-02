use super::*;

#[test]
fn bjorklund_classic_rhythms_match_known_strings() {
    let cases: [(usize, usize, &str); 6] = [
        (8, 3, "x..x..x."),
        (8, 5, "x.xx.xx."),
        (16, 4, "x...x...x...x..."),
        (16, 5, "x..x..x..x..x..."),
        (12, 7, "x.xx.x.xx.x."),
        (12, 4, "x..x..x..x.."),
    ];
    for (steps, pulses, expected) in cases {
        let pat = bjorklund_pattern(steps, pulses);
        assert!(pat.is_ok(), "E({pulses},{steps}) should succeed");
        if let Ok(bits) = pat {
            assert_eq!(bits.len(), steps);
            assert_eq!(bits.iter().filter(|&&b| b).count(), pulses);
            assert!(is_maximally_even(&bits));
            assert_eq!(pattern_to_string(&bits), expected);
        }
    }
}

#[test]
fn bjorklund_zero_and_full_pulses() {
    let empty = bjorklund_pattern(8, 0);
    assert_eq!(empty, Ok(vec![false; 8]));
    let full = bjorklund_pattern(8, 8);
    assert_eq!(full, Ok(vec![true; 8]));
    let single = bjorklund_pattern(1, 1);
    assert_eq!(single, Ok(vec![true]));
}

#[test]
fn bjorklund_rejects_invalid_bounds() {
    assert_eq!(
        bjorklund_pattern(0, 0),
        Err(EuclideanRotateError::InvalidStepCount { steps: 0 })
    );
    assert_eq!(
        bjorklund_pattern(65, 4),
        Err(EuclideanRotateError::InvalidStepCount { steps: 65 })
    );
    assert_eq!(
        bjorklund_pattern(8, 9),
        Err(EuclideanRotateError::PulsesExceedSteps {
            pulses: 9,
            steps: 8
        })
    );
}

#[test]
fn rotation_positive_negative_and_directional() {
    let pat = bjorklund_pattern(8, 3);
    assert!(pat.is_ok());
    if let Ok(bits) = pat {
        assert_eq!(pattern_to_string(&rotate_pattern(&bits, 0)), "x..x..x.");
        assert_eq!(pattern_to_string(&rotate_pattern(&bits, 1)), ".x..x..x");
        assert_eq!(pattern_to_string(&rotate_pattern(&bits, -1)), "..x..x.x");
        assert_eq!(pattern_to_string(&rotate_pattern(&bits, 8)), "x..x..x.");
        assert_eq!(
            rotate_pattern_with_direction(&bits, 2, RotationDirection::Right),
            rotate_pattern(&bits, 2)
        );
        assert_eq!(
            rotate_pattern_with_direction(&bits, 2, RotationDirection::Left),
            rotate_pattern(&bits, -2)
        );
        assert!(are_rotation_equivalent(&bits, &rotate_pattern(&bits, 3)));
        assert!(are_rotation_equivalent(&bits, &rotate_pattern(&bits, -5)));
        let (shift, canon) = canonical_rotation(&rotate_pattern(&bits, 3));
        assert!(shift >= 0 && shift < 8);
        assert_eq!(canon, canonical_rotation(&bits).1);
    }
}

#[test]
fn pattern_metrics_and_periodicity() {
    let pat = bjorklund_pattern(16, 4);
    assert!(pat.is_ok());
    if let Ok(bits) = pat {
        let metrics = analyze_pattern(&bits);
        assert_eq!(metrics.steps, 16);
        assert_eq!(metrics.pulses, 4);
        assert_eq!(metrics.rests, 12);
        assert_eq!(metrics.density_permille, 250);
        assert_eq!(metrics.min_gap, 4);
        assert_eq!(metrics.max_gap, 4);
        assert!(metrics.maximally_even);
        assert_eq!(metrics.period_steps, 4);
        assert_eq!(metrics.inter_onset_intervals, vec![4, 4, 4, 4]);
    }
}

#[test]
fn bitmask_roundtrip_and_bounds() {
    let pat = bjorklund_pattern(16, 7);
    assert!(pat.is_ok());
    if let Ok(bits) = pat {
        let mask = pattern_to_bitmask(&bits);
        assert!(mask.is_ok());
        if let Ok(m) = mask {
            let restored = pattern_from_bitmask(m, 16);
            assert_eq!(restored, Ok(bits));
        }
    }
    assert_eq!(
        pattern_from_bitmask(0, 0),
        Err(EuclideanRotateError::InvalidStepCount { steps: 0 })
    );
    assert_eq!(
        pattern_to_bitmask(&[]),
        Err(EuclideanRotateError::InvalidStepCount { steps: 0 })
    );
}

#[test]
fn step_duration_and_swing_offsets() {
    let ppq = default_ppq();
    assert_eq!(ppq, 960);
    assert_eq!(step_duration_ticks(ppq, 4), Ok(960));
    assert_eq!(step_duration_ticks(ppq, 8), Ok(480));
    assert_eq!(step_duration_ticks(ppq, 16), Ok(240));
    assert_eq!(step_duration_ticks(ppq, 12), Ok(320));
    assert_eq!(swing_offset_ticks(0, 240, 6667), Ok(0));
    assert_eq!(swing_offset_ticks(1, 240, 5000), Ok(0));
    assert_eq!(swing_offset_ticks(1, 240, 6000), Ok(48));
    assert_eq!(swing_offset_ticks(1, 240, 6667), Ok(80));
    assert!(swing_offset_ticks(1, 240, 4999).is_err());
    assert!(swing_offset_ticks(1, 240, 7501).is_err());
}

#[test]
fn sequencer_bank_render_rotate_mute_and_collisions() {
    let bank_res = EuclideanSequencerBank::new(default_ppq());
    assert!(bank_res.is_ok());
    if let Ok(mut bank) = bank_res {
        let kick_res = EuclideanPatternSpec::new(16, 4, 36);
        let clap_res = EuclideanPatternSpec::new(16, 4, 39);
        assert!(kick_res.is_ok());
        assert!(clap_res.is_ok());
        if let (Ok(kick), Ok(mut clap)) = (kick_res, clap_res) {
            assert!(bank.insert_lane(1, "底鼓".to_owned(), kick).is_ok());
            clap.rotation = 0;
            assert!(bank.insert_lane(2, "拍手".to_owned(), clap).is_ok());

            let initial_collisions = bank.collision_ticks(0, 1);
            assert!(initial_collisions.is_ok());
            if let Ok(map) = initial_collisions {
                assert_eq!(map.len(), 4);
                assert!(map.contains_key(&0));
            }

            assert!(bank.set_step_probability(2, 0, 500).is_ok());
            assert!(bank.rotate_lane(2, 2).is_ok());
            if let Some(lane) = bank.lane(2) {
                assert_eq!(lane.steps[2].probability_permille, 500);
            }

            let shifted_collisions = bank.collision_ticks(0, 1);
            assert_eq!(shifted_collisions, Ok(BTreeMap::new()));

            let events = bank.render_cycle_events(0, 2);
            assert!(events.is_ok());
            if let Ok(evs) = events {
                assert_eq!(evs.len(), 16);
                for pair in evs.windows(2) {
                    assert!(pair[0].start_tick <= pair[1].start_tick);
                }
            }

            assert!(bank.set_lane_muted(2, true).is_ok());
            assert_eq!(bank.active_lane_ids(), vec![1]);
            assert!(bank.muted_lane_ids().contains(&2));
            let muted_events = bank.render_cycle_events(0, 1);
            assert!(muted_events.is_ok());
            if let Ok(evs) = muted_events {
                assert_eq!(evs.len(), 4);
            }
        }
    }
}

#[test]
fn presets_are_valid_and_deterministic_probability_holds() {
    let presets = preset_pattern_specs();
    assert_eq!(presets.len(), 7);
    for spec in presets.values() {
        assert!(spec.validate().is_ok());
        assert!(build_euclidean_steps(spec, default_ppq()).is_ok());
    }
    assert!(!deterministic_should_trigger(42, 1, 0, 0, 0));
    assert!(deterministic_should_trigger(42, 1, 0, 0, 1000));
    let first = deterministic_should_trigger(99, 3, 5, 2, 500);
    let second = deterministic_should_trigger(99, 3, 5, 2, 500);
    assert_eq!(first, second);
}

#[test]
fn errors_render_simplified_chinese() {
    let err = EuclideanRotateError::PulsesExceedSteps {
        pulses: 10,
        steps: 8,
    };
    let text = err.to_string();
    assert!(text.contains("脉冲数"));
    assert!(text.contains("总步数"));
    let overflow = EuclideanRotateError::TickOverflow.to_string();
    assert!(overflow.contains("溢出"));
}
