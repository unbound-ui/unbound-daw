use super::*;

#[test]
fn test_chord_spec_validation_and_inversion() {
    let c_maj = ChordSpec::triad(0, [0, 4, 7]);
    assert!(c_maj.is_ok());
    let chord = match c_maj {
        Ok(c) => c,
        Err(_) => return,
    };
    assert_eq!(chord.ordered_pitch_classes_from_root(), vec![0, 4, 7]);
    assert_eq!(chord.inversion_bass_pc(0), Ok(0));
    assert_eq!(chord.inversion_bass_pc(1), Ok(4));
    assert_eq!(chord.inversion_bass_pc(2), Ok(7));
    assert_eq!(
        chord.inversion_bass_pc(3),
        Err(VoiceLeadingError::InvalidInversionIndex {
            inversion: 3,
            chord_size: 3,
        })
    );
    let first_inv = chord.with_inversion(1);
    assert!(first_inv.is_ok());
    if let Ok(inv) = first_inv {
        assert_eq!(inv.bass_pc, Some(4));
    }
    assert_eq!(
        ChordSpec::new(12, &[0, 4, 7], None),
        Err(VoiceLeadingError::InvalidPitchClass { pc: 12 })
    );
    assert_eq!(
        ChordSpec::new(0, &[], None),
        Err(VoiceLeadingError::EmptyPitchClassSet)
    );
    assert_eq!(
        ChordSpec::new(0, &[0, 4, 7], Some(2)),
        Err(VoiceLeadingError::InvalidBassPitchClass { bass_pc: 2 })
    );
}

#[test]
fn test_voice_range_and_voicing_validation() {
    assert_eq!(
        VoiceRange::new(72, 60),
        Err(VoiceLeadingError::InvalidRange { low: 72, high: 60 })
    );
    assert_eq!(
        VoiceRange::new(0, 128),
        Err(VoiceLeadingError::InvalidMidiNote { note: 128 })
    );
    assert_eq!(
        validate_voicing(&[], true),
        Err(VoiceLeadingError::EmptyVoiceSet)
    );
    assert_eq!(
        validate_voicing(&[60], true),
        Err(VoiceLeadingError::TooFewVoices { count: 1, min: 2 })
    );
    assert_eq!(
        validate_voicing(&[36, 40, 43, 48, 52, 55, 60, 64, 67], true),
        Err(VoiceLeadingError::TooManyVoices { count: 9, max: 8 })
    );
    assert_eq!(
        validate_voicing(&[60, 55, 64], true),
        Err(VoiceLeadingError::UnsortedSourceChord)
    );
    let satb = VoiceRange::default_satb(4);
    assert!(satb.is_ok());
    if let Ok(ranges) = satb {
        assert_eq!(ranges.len(), 4);
        assert!(ranges[0].contains(48));
        assert!(ranges[3].contains(72));
    }
}

#[test]
fn test_motion_classification_and_error_zh() {
    assert_eq!(classify_motion(0), MotionKind::Static);
    assert_eq!(classify_motion(1), MotionKind::Stepwise);
    assert_eq!(classify_motion(2), MotionKind::Stepwise);
    assert_eq!(classify_motion(3), MotionKind::Skip);
    assert_eq!(classify_motion(4), MotionKind::Skip);
    assert_eq!(classify_motion(5), MotionKind::Leap);
    assert_eq!(MotionKind::Static.label_zh(), "保持");
    assert_eq!(MotionKind::Stepwise.label_zh(), "级进");
    assert_eq!(MotionKind::Skip.label_zh(), "小跳");
    assert_eq!(MotionKind::Leap.label_zh(), "大跳");
    let msg = VoiceLeadingError::NoFeasibleVoicing.to_string();
    assert!(msg.contains("可行声部配置"));
}

#[test]
fn test_parallel_and_penalty_detection() {
    assert_eq!(detect_parallel_fifths(&[48, 55], &[50, 57]), 1);
    assert_eq!(detect_parallel_fifths(&[48, 55], &[48, 55]), 0);
    assert_eq!(detect_parallel_octaves(&[48, 60], &[50, 62]), 1);
    assert_eq!(detect_voice_crossings(&[48, 60, 55, 67]), 1);
    assert_eq!(detect_tritone_leaps(&[48, 60], &[54, 60]), 1);
    assert_eq!(detect_large_leaps(&[48, 60], &[62, 60], 12), 1);
    assert_eq!(count_common_tones(&[48, 52, 55, 60], &[48, 53, 57, 60]), 1);
    assert_eq!(count_common_tones(&[48, 52, 55, 60], &[45, 52, 57, 60]), 2);

    let weights = VoiceLeadingWeights::default();
    let breakdown = evaluate_transition(&[48, 55, 60], &[50, 57, 62], None, &weights);
    assert!(breakdown.is_ok());
    if let Ok(b) = breakdown {
        assert_eq!(b.movement_cost, 6);
        assert_eq!(b.parallel_fifths, 1);
        assert!(b.total_penalty >= weights.parallel_fifth_penalty);
    }
}

#[test]
fn test_distance_metrics() {
    let from = [48, 52, 55];
    let to = [48, 53, 57];
    assert_eq!(
        evaluate_movement_cost(&from, &to, DistanceMetric::L1Semitone),
        Ok(3)
    );
    assert_eq!(
        evaluate_movement_cost(&from, &to, DistanceMetric::L2SquaredSemitone),
        Ok(5)
    );
    assert_eq!(
        evaluate_movement_cost(&from, &to, DistanceMetric::LInfMaxLeap),
        Ok(2)
    );
    assert_eq!(
        evaluate_movement_cost(&[48, 52], &[48, 52, 55], DistanceMetric::L1Semitone),
        Err(VoiceLeadingError::VoiceCountMismatch {
            from_count: 2,
            to_count: 3,
        })
    );
}

#[test]
fn test_solve_min_voice_leading_c_to_f_triad() {
    let from = [48_u8, 60, 64, 67];
    let target = match ChordSpec::triad(5, [0, 4, 7]) {
        Ok(c) => c,
        Err(_) => return,
    };
    let ranges = match VoiceRange::default_satb(4) {
        Ok(r) => r,
        Err(_) => return,
    };
    let weights = VoiceLeadingWeights::default();
    let sol = solve_min_voice_leading(&from, &target, &ranges, &weights);
    assert!(sol.is_ok());
    if let Ok(s) = sol {
        assert_eq!(s.to_voicing.len(), 4);
        assert!(s.common_tones >= 1);
        assert!(s.total_l1_distance <= 8);
        assert!(s.to_voicing.windows(2).all(|w| w[0] <= w[1]));
        for &n in &s.to_voicing {
            assert!(target.pitch_classes.contains(&(n % 12)));
        }
        let summary = build_summary_map(&s);
        assert_eq!(summary.get("共同音数量"), Some(&s.common_tones.to_string()));
        assert_eq!(summary.get("总代价"), Some(&s.total_cost.to_string()));
    }
}

#[test]
fn test_rank_all_inversions_deterministic() {
    let from = [48_u8, 55, 60, 64];
    let g7 = match ChordSpec::seventh(7, [0, 4, 7, 10]) {
        Ok(c) => c,
        Err(_) => return,
    };
    let ranges = match VoiceRange::default_satb(4) {
        Ok(r) => r,
        Err(_) => return,
    };
    let weights = VoiceLeadingWeights::smooth_pop();
    let r1 = rank_all_inversions(&from, &g7, &ranges, &weights);
    let r2 = rank_all_inversions(&from, &g7, &ranges, &weights);
    assert!(r1.is_ok());
    assert_eq!(r1, r2);
    if let Ok(list) = r1 {
        assert_eq!(list.len(), 4);
        for w in list.windows(2) {
            assert!(w[0].best_cost <= w[1].best_cost);
        }
    }
}

#[test]
fn test_locked_inversion_bass_respected() {
    let from = [48_u8, 55, 60, 64];
    let c_first_inv = match ChordSpec::triad(0, [0, 4, 7]).and_then(|c| c.with_inversion(1)) {
        Ok(c) => c,
        Err(_) => return,
    };
    let ranges = match VoiceRange::default_satb(4) {
        Ok(r) => r,
        Err(_) => return,
    };
    let weights = VoiceLeadingWeights::strict_classical();
    let sol = solve_min_voice_leading(&from, &c_first_inv, &ranges, &weights);
    assert!(sol.is_ok());
    if let Ok(s) = sol {
        assert_eq!(s.bass_pc, 4);
        assert_eq!(s.inversion_index, 1);
    }
}

#[test]
fn test_chord_progression_greedy_and_dp() {
    let initial = [48_u8, 55, 60, 64];
    let f_maj = match ChordSpec::triad(5, [0, 4, 7]) {
        Ok(c) => c,
        Err(_) => return,
    };
    let g7 = match ChordSpec::seventh(7, [0, 4, 7, 10]) {
        Ok(c) => c,
        Err(_) => return,
    };
    let c_maj = match ChordSpec::triad(0, [0, 4, 7]) {
        Ok(c) => c,
        Err(_) => return,
    };
    let targets = vec![f_maj, g7, c_maj];
    let ranges = match VoiceRange::default_satb(4) {
        Ok(r) => r,
        Err(_) => return,
    };
    let weights = VoiceLeadingWeights::default();

    let greedy = solve_chord_progression(&initial, &targets, &ranges, &weights);
    let dp = solve_chord_progression_dp(&initial, &targets, &ranges, &weights);
    assert!(greedy.is_ok());
    assert!(dp.is_ok());
    if let (Ok(g), Ok(d)) = (greedy, dp) {
        assert_eq!(g.steps.len(), 3);
        assert_eq!(d.steps.len(), 3);
        assert!(d.total_cost <= g.total_cost);
    }
    assert_eq!(
        solve_chord_progression(&initial, &[], &ranges, &weights),
        Err(VoiceLeadingError::EmptyProgression)
    );
}
