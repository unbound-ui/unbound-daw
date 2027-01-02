use super::*;

#[test]
fn accessors_match_expected_limits() {
    assert_eq!(default_ppq(), 960);
    assert_eq!(max_euclid_steps(), 256);
    assert_eq!(max_voices(), 16);
    assert_eq!(max_alignment_steps(), 65_536);
    assert_eq!(max_alignment_ticks(), 983_040);
}

#[test]
fn bjorklund_classic_patterns() {
    let tresillo = bjorklund_steps(3, 8);
    assert_eq!(
        tresillo,
        Ok(vec![true, false, false, true, false, false, true, false])
    );

    let cinquillo = bjorklund_steps(5, 8);
    assert_eq!(
        cinquillo,
        Ok(vec![true, false, true, true, false, true, true, false])
    );

    let e_5_13 = bjorklund_steps(5, 13);
    assert!(e_5_13.is_ok());
    if let Ok(hits) = e_5_13 {
        assert_eq!(compute_hit_indices(&hits), vec![0, 3, 5, 8, 10]);
        assert_eq!(compute_inter_onset_intervals(&hits), vec![3, 2, 3, 2, 3]);
    }
}

#[test]
fn bjorklund_boundary_pulses() {
    assert_eq!(bjorklund_steps(0, 6), Ok(vec![false; 6]));
    assert_eq!(bjorklund_steps(6, 6), Ok(vec![true; 6]));
    assert_eq!(bjorklund_steps(1, 1), Ok(vec![true]));
    assert_eq!(bjorklund_steps(0, 1), Ok(vec![false]));
}

#[test]
fn bjorklund_validation_errors_are_chinese() {
    let err_zero = bjorklund_steps(0, 0);
    assert_eq!(err_zero, Err(EuclidBjorkError::EmptySteps));
    if let Err(e) = err_zero {
        assert!(e.to_string().contains("大于 0"));
    }

    let err_exceed = bjorklund_steps(9, 8);
    assert_eq!(
        err_exceed,
        Err(EuclidBjorkError::PulsesExceedSteps {
            pulses: 9,
            steps: 8
        })
    );
    if let Err(e) = err_exceed {
        assert!(e.to_string().contains("脉冲数"));
    }

    let err_max = bjorklund_steps(1, 257);
    assert_eq!(
        err_max,
        Err(EuclidBjorkError::StepsOutOfRange {
            steps: 257,
            max_steps: 256
        })
    );
    if let Err(e) = err_max {
        assert!(e.to_string().contains("上限"));
    }
}

#[test]
fn rotation_positive_negative_and_equivalence() {
    let base = match build_euclid_pattern(&EuclidParams {
        pulses: 3,
        steps: 8,
        rotation: 0,
    }) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let shifted_pos = match build_euclid_pattern(&EuclidParams {
        pulses: 3,
        steps: 8,
        rotation: 2,
    }) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    let shifted_neg = match build_euclid_pattern(&EuclidParams {
        pulses: 3,
        steps: 8,
        rotation: -6,
    }) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    assert_eq!(shifted_pos.normalized_rotation, 2);
    assert_eq!(shifted_neg.normalized_rotation, 2);
    assert_eq!(shifted_pos.hits, shifted_neg.hits);
    assert_eq!(shifted_pos.hit_indices, vec![0, 2, 5]);
    assert!(are_rotationally_equivalent(&base.hits, &shifted_pos.hits));
    assert_eq!(phase_distance(&base.hits, &shifted_pos.hits), Some(0));
    assert_eq!(
        canonical_rotation(&shifted_pos.hits),
        canonical_rotation(&base.hits)
    );
}

#[test]
fn phase_distance_handles_mismatch_and_difference() {
    assert_eq!(phase_distance(&[], &[]), None);
    assert_eq!(phase_distance(&[true, false], &[true]), None);
    assert_eq!(
        phase_distance(&[true, false, false, false], &[true, true, false, false]),
        Some(1)
    );
}

#[test]
fn gcd_and_lcm_helpers() {
    assert_eq!(gcd_u64(12, 18), 6);
    assert_eq!(gcd_u64(0, 7), 7);
    assert_eq!(lcm_u64(4, 6), Ok(12));
    assert_eq!(lcm_u64(3, 5), Ok(15));
    assert_eq!(lcm_u64(0, 9), Ok(0));
    assert_eq!(
        lcm_u64(u64::MAX, 2),
        Err(EuclidBjorkError::ArithmeticOverflow {
            context: "最小公倍数计算"
        })
    );
}

#[test]
fn multi_voice_polyrhythm_lcm_alignment() {
    let voices = vec![
        VoiceConfig {
            voice_id: 1,
            pulses: 3,
            steps: 4,
            rotation: 0,
            step_ticks: 240,
            velocity: 100,
            accent_downbeat_velocity: Some(120),
        },
        VoiceConfig {
            voice_id: 2,
            pulses: 2,
            steps: 3,
            rotation: 0,
            step_ticks: 240,
            velocity: 90,
            accent_downbeat_velocity: None,
        },
    ];

    let aligned = match align_polyrhythm(&voices) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "对齐失败: {e}");
            return;
        }
    };

    assert_eq!(aligned.step_lcm, 12);
    assert_eq!(aligned.cycle_ticks, 12 * 240);
    assert_eq!(aligned.voice_cycles.get(&1), Some(&3));
    assert_eq!(aligned.voice_cycles.get(&2), Some(&4));
    assert!(aligned.all_voice_convergence_ticks.contains(&0));
    assert!(aligned.unison_ticks.contains(&0));
    assert!(is_tick_within_alignment(0, &aligned));
    assert!(!is_tick_within_alignment(aligned.cycle_ticks, &aligned));

    if let Some(at_zero) = aligned.tick_events.get(&0) {
        assert_eq!(at_zero.len(), 2);
        assert_eq!(at_zero[0].voice_id, 1);
        assert_eq!(at_zero[0].velocity, 120);
        assert_eq!(at_zero[1].voice_id, 2);
        assert_eq!(at_zero[1].velocity, 90);
    } else {
        assert!(false, "缺少 tick 0 对齐事件");
    }
}

#[test]
fn polymetric_tick_lcm_differs_from_step_lcm() {
    let voices = vec![
        VoiceConfig {
            voice_id: 10,
            pulses: 2,
            steps: 5,
            rotation: 0,
            step_ticks: 192,
            velocity: 100,
            accent_downbeat_velocity: None,
        },
        VoiceConfig {
            voice_id: 20,
            pulses: 3,
            steps: 4,
            rotation: 1,
            step_ticks: 240,
            velocity: 95,
            accent_downbeat_velocity: None,
        },
    ];

    let aligned = match align_polyrhythm(&voices) {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "异拍对齐失败: {e}");
            return;
        }
    };

    assert_eq!(aligned.step_lcm, 20);
    assert_eq!(aligned.cycle_ticks, 960);
    assert_eq!(aligned.voice_cycles.get(&10), Some(&1));
    assert_eq!(aligned.voice_cycles.get(&20), Some(&1));
}

#[test]
fn alignment_validation_rejects_bad_inputs() {
    assert_eq!(align_polyrhythm(&[]), Err(EuclidBjorkError::EmptyVoices));

    let duplicate = vec![
        VoiceConfig {
            voice_id: 7,
            pulses: 1,
            steps: 4,
            rotation: 0,
            step_ticks: 240,
            velocity: 100,
            accent_downbeat_velocity: None,
        },
        VoiceConfig {
            voice_id: 7,
            pulses: 2,
            steps: 4,
            rotation: 0,
            step_ticks: 240,
            velocity: 100,
            accent_downbeat_velocity: None,
        },
    ];
    assert_eq!(
        align_polyrhythm(&duplicate),
        Err(EuclidBjorkError::DuplicateVoiceId { voice_id: 7 })
    );

    let zero_tick = vec![VoiceConfig {
        voice_id: 1,
        pulses: 1,
        steps: 4,
        rotation: 0,
        step_ticks: 0,
        velocity: 100,
        accent_downbeat_velocity: None,
    }];
    assert_eq!(
        align_polyrhythm(&zero_tick),
        Err(EuclidBjorkError::InvalidStepTicks { step_ticks: 0 })
    );

    let bad_vel = vec![VoiceConfig {
        voice_id: 1,
        pulses: 1,
        steps: 4,
        rotation: 0,
        step_ticks: 240,
        velocity: 0,
        accent_downbeat_velocity: None,
    }];
    assert_eq!(
        align_polyrhythm(&bad_vel),
        Err(EuclidBjorkError::InvalidVelocity { velocity: 0 })
    );

    let too_many: Vec<VoiceConfig> = (0..17)
        .map(|i| VoiceConfig {
            voice_id: i,
            pulses: 1,
            steps: 4,
            rotation: 0,
            step_ticks: 240,
            velocity: 100,
            accent_downbeat_velocity: None,
        })
        .collect();
    assert_eq!(
        align_polyrhythm(&too_many),
        Err(EuclidBjorkError::TooManyVoices {
            count: 17,
            max_voices: 16
        })
    );
}

#[test]
fn presets_are_all_valid_patterns() {
    let presets = common_presets();
    assert!(presets.len() >= 6);
    for preset in presets {
        let built = build_euclid_pattern(&EuclidParams {
            pulses: preset.pulses,
            steps: preset.steps,
            rotation: preset.rotation,
        });
        assert!(built.is_ok(), "预设 {} 构建失败", preset.name);
        if let Ok(pattern) = built {
            assert_eq!(pattern.hit_indices.len(), preset.pulses);
            let ioi_sum: usize = pattern.inter_onset_intervals.iter().sum();
            assert_eq!(ioi_sum, preset.steps);
        }
    }
}
