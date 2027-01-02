use super::*;

fn make_lane(id: &str, steps: usize, pulses: usize, rotation: i32) -> EuclideanLaneSpec {
    EuclideanLaneSpec {
        lane_id: id.to_owned(),
        steps,
        pulses,
        rotation,
        accent_velocity: 112,
        ghost_velocity: 78,
        note_number: 36,
    }
}

#[test]
fn bjorklund_classic_tresillo_and_cinquillo() {
    let tresillo = bjorklund_pattern(8, 3);
    assert_eq!(
        tresillo,
        Ok(vec![true, false, false, true, false, false, true, false])
    );

    let cinquillo = bjorklund_pattern(8, 5);
    assert_eq!(
        cinquillo,
        Ok(vec![true, false, true, true, false, true, true, false])
    );

    let five_sixteen = bjorklund_pattern(16, 5);
    assert_eq!(
        five_sixteen,
        Ok(vec![
            true, false, false, true, false, false, true, false, false, true, false, false, true,
            false, false, false
        ])
    );
}

#[test]
fn bjorklund_edge_cases_and_errors() {
    assert_eq!(
        bjorklund_pattern(4, 0),
        Ok(vec![false, false, false, false])
    );
    assert_eq!(bjorklund_pattern(4, 4), Ok(vec![true, true, true, true]));
    assert_eq!(
        bjorklund_pattern(5, 1),
        Ok(vec![true, false, false, false, false])
    );
    assert!(matches!(
        bjorklund_pattern(0, 0),
        Err(EuclideanPolyrhythmError::ZeroSteps { .. })
    ));
    assert!(matches!(
        bjorklund_pattern(4, 5),
        Err(EuclideanPolyrhythmError::PulsesExceedSteps {
            pulses: 5,
            steps: 4,
            ..
        })
    ));
}

#[test]
fn rotation_wrap_and_strict_policies() {
    let base = vec![true, false, false, true, false, false, true, false];
    let right_one = rotate_pattern_right(&base, 1);
    assert_eq!(
        right_one,
        vec![false, true, false, false, true, false, false, true]
    );

    let wrapped_neg = normalize_rotation(8, -1, RotationPolicy::WrapModulo, "鼓组");
    assert_eq!(wrapped_neg, Ok(7));

    let wrapped_pos = normalize_rotation(8, 10, RotationPolicy::WrapModulo, "鼓组");
    assert_eq!(wrapped_pos, Ok(2));

    let strict_ok = normalize_rotation(8, -7, RotationPolicy::StrictSignedRange, "鼓组");
    assert_eq!(strict_ok, Ok(1));

    let strict_err = normalize_rotation(8, 8, RotationPolicy::StrictSignedRange, "鼓组");
    assert!(matches!(
        strict_err,
        Err(EuclideanPolyrhythmError::RotationOffsetOutOfPolicy {
            rotation: 8,
            steps: 8,
            ..
        })
    ));
}

#[test]
fn lane_pattern_velocities_and_intervals() {
    let lane = make_lane("底鼓", 8, 3, 2);
    let built = build_lane_pattern(&lane, 64, RotationPolicy::WrapModulo);
    assert!(built.is_ok());
    if let Ok(pat) = built {
        assert_eq!(pat.normalized_rotation, 2);
        assert_eq!(pat.active_step_indices(), vec![0, 2, 5]);
        assert_eq!(pat.inter_onset_intervals(), vec![2, 3, 3]);
        assert_eq!(pat.velocities[0], 112);
        assert_eq!(pat.velocities[2], 78);
        assert_eq!(pat.velocities[5], 78);
        assert_eq!(pat.velocities[1], 0);
        assert_eq!(pat.density_basis_points(), 3750);
        assert_eq!(pat.complement_pattern().iter().filter(|v| **v).count(), 5);
    }
}

#[test]
fn lane_validation_rejects_bad_velocity_and_note() {
    let mut bad_accent = make_lane("军鼓", 8, 2, 0);
    bad_accent.accent_velocity = 128;
    assert!(matches!(
        build_lane_pattern(&bad_accent, 64, RotationPolicy::WrapModulo),
        Err(EuclideanPolyrhythmError::InvalidAccentVelocity { velocity: 128, .. })
    ));

    let mut bad_ghost = make_lane("军鼓", 8, 2, 0);
    bad_ghost.ghost_velocity = 0;
    assert!(matches!(
        build_lane_pattern(&bad_ghost, 64, RotationPolicy::WrapModulo),
        Err(EuclideanPolyrhythmError::InvalidGhostVelocity { velocity: 0, .. })
    ));

    let mut bad_order = make_lane("军鼓", 8, 2, 0);
    bad_order.accent_velocity = 60;
    bad_order.ghost_velocity = 90;
    assert!(matches!(
        build_lane_pattern(&bad_order, 64, RotationPolicy::WrapModulo),
        Err(EuclideanPolyrhythmError::VelocityOrderInvalid {
            accent: 60,
            ghost: 90,
            ..
        })
    ));

    let mut bad_note = make_lane("踩镲", 8, 2, 0);
    bad_note.note_number = 128;
    assert!(matches!(
        build_lane_pattern(&bad_note, 64, RotationPolicy::WrapModulo),
        Err(EuclideanPolyrhythmError::InvalidNoteNumber {
            note_number: 128,
            ..
        })
    ));
}

#[test]
fn polyrhythm_cycle_length_and_coincidences() {
    let spec = PolyrhythmSequencerSpec {
        lanes: vec![
            make_lane("轨道A", 3, 2, 0),
            make_lane("轨道B", 4, 2, 0),
            make_lane("轨道C", 5, 3, 1),
        ],
        max_steps_per_lane: 32,
        max_cycle_steps: 128,
        rotation_policy: RotationPolicy::WrapModulo,
        meter_numerator: 4,
        meter_denominator: 4,
    };

    let report = validate_polyrhythm_sequencer(&spec);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.cycle_steps, 60);
        assert_eq!(rep.polymetric_bar_count, Some(15));
        assert_eq!(rep.per_lane_repetitions.get("轨道A"), Some(&20));
        assert_eq!(rep.per_lane_repetitions.get("轨道B"), Some(&15));
        assert_eq!(rep.per_lane_repetitions.get("轨道C"), Some(&12));
        assert_eq!(
            rep.pairwise_lcm_steps
                .get(&(String::from("轨道A"), String::from("轨道B"))),
            Some(&12)
        );
        assert_eq!(
            rep.pairwise_lcm_steps
                .get(&(String::from("轨道B"), String::from("轨道C"))),
            Some(&20)
        );
        assert_eq!(rep.active_triggers_per_cycle, 20 * 2 + 15 * 2 + 12 * 3);
        assert!(rep.simultaneous_accent_steps.contains(&0));

        let events = collect_cycle_events(&rep, 5);
        assert_eq!(events.len(), 5);
        assert_eq!(events[0].0, 0);
    }
}

#[test]
fn polyrhythm_rejects_duplicates_limit_overflow_and_meter() {
    let dup_spec = PolyrhythmSequencerSpec {
        lanes: vec![make_lane("重复轨", 3, 1, 0), make_lane("重复轨", 4, 1, 0)],
        max_steps_per_lane: 32,
        max_cycle_steps: 64,
        rotation_policy: RotationPolicy::WrapModulo,
        meter_numerator: 4,
        meter_denominator: 4,
    };
    assert!(matches!(
        validate_polyrhythm_sequencer(&dup_spec),
        Err(EuclideanPolyrhythmError::DuplicateLaneId { .. })
    ));

    let over_cycle = PolyrhythmSequencerSpec {
        lanes: vec![
            make_lane("质数轨A", 7, 3, 0),
            make_lane("质数轨B", 11, 4, 0),
        ],
        max_steps_per_lane: 32,
        max_cycle_steps: 64,
        rotation_policy: RotationPolicy::WrapModulo,
        meter_numerator: 4,
        meter_denominator: 4,
    };
    assert!(matches!(
        validate_polyrhythm_sequencer(&over_cycle),
        Err(EuclideanPolyrhythmError::CycleLengthExceedsLimit {
            cycle_steps: 77,
            max_cycle_steps: 64
        })
    ));

    let bad_meter = PolyrhythmSequencerSpec {
        lanes: vec![make_lane("轨道", 4, 2, 0)],
        max_steps_per_lane: 32,
        max_cycle_steps: 64,
        rotation_policy: RotationPolicy::WrapModulo,
        meter_numerator: 3,
        meter_denominator: 6,
    };
    assert!(matches!(
        validate_polyrhythm_sequencer(&bad_meter),
        Err(EuclideanPolyrhythmError::InvalidMeterDenominator { denominator: 6 })
    ));

    assert!(matches!(
        lcm_checked_u64(u64::MAX, 2),
        Err(EuclideanPolyrhythmError::CycleLengthOverflow { .. })
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let err = EuclideanPolyrhythmError::CycleLengthExceedsLimit {
        cycle_steps: 96,
        max_cycle_steps: 64,
    };
    let text = err.to_string();
    assert!(text.contains("复节奏总循环长度"));
    assert!(text.contains("96"));
    assert!(text.contains("64"));
}
