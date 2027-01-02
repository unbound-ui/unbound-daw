use super::*;

#[test]
fn chord_voicing_validation_and_properties() {
    let empty = ChordVoicing::new(vec![]);
    assert_eq!(empty, Err(VoicingError::EmptyChord));

    let invalid_note = ChordVoicing::new(vec![60, 128]);
    assert_eq!(
        invalid_note,
        Err(VoicingError::InvalidMidiNote { note: 128 })
    );

    let non_mono = ChordVoicing::new(vec![60, 60, 64]);
    assert_eq!(non_mono, Err(VoicingError::NonMonotonicVoicing));

    let c_maj7 = match ChordVoicing::new(vec![60, 64, 67, 71]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert_eq!(c_maj7.voice_count(), 4);
    assert_eq!(c_maj7.bass(), Some(60));
    assert_eq!(c_maj7.soprano(), Some(71));
    assert_eq!(c_maj7.span_semitones(), 11);
    assert!(c_maj7.is_close_position());
    assert_eq!(c_maj7.pitch_classes().len(), 4);
}

#[test]
fn normalize_and_inversions_round_trip() {
    let root = match normalize_to_close_voicing(&[0, 4, 7, 11], 5) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "归一化失败: {e}");
            return;
        }
    };
    assert_eq!(root.notes(), &[60, 64, 67, 71]);

    let inv1 = match invert_to(&root, 1) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "第一转位失败: {e}");
            return;
        }
    };
    assert_eq!(inv1.notes(), &[64, 67, 71, 72]);

    let inv2 = match invert_to(&root, 2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "第二转位失败: {e}");
            return;
        }
    };
    assert_eq!(inv2.notes(), &[67, 71, 72, 76]);

    let back = match invert_down(&inv2, 2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "向下转位失败: {e}");
            return;
        }
    };
    assert_eq!(back.notes(), root.notes());

    assert_eq!(
        invert_to(&root, 4),
        Err(VoicingError::InvalidInversion {
            inversion: 4,
            voice_count: 4
        })
    );
}

#[test]
fn drop_voicings_for_four_part_chord() {
    let close = match ChordVoicing::new(vec![60, 64, 67, 71]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造和弦失败: {e}");
            return;
        }
    };

    let drop2 = match apply_drop_voicing(&close, VoicingLayout::Drop2) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "Drop-2 失败: {e}");
            return;
        }
    };
    assert_eq!(drop2.notes(), &[55, 60, 64, 71]);
    assert!(!drop2.is_close_position());

    let drop3 = match apply_drop_voicing(&close, VoicingLayout::Drop3) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "Drop-3 失败: {e}");
            return;
        }
    };
    assert_eq!(drop3.notes(), &[52, 60, 67, 71]);

    let drop24 = match apply_drop_voicing(&close, VoicingLayout::Drop2And4) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "Drop-2&4 失败: {e}");
            return;
        }
    };
    assert_eq!(drop24.notes(), &[48, 55, 64, 71]);

    let open = match apply_drop_voicing(&close, VoicingLayout::Open) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "Open 排列失败: {e}");
            return;
        }
    };
    assert_eq!(open.notes(), drop24.notes());

    let triad = match ChordVoicing::new(vec![60, 64, 67]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造三和弦失败: {e}");
            return;
        }
    };
    assert_eq!(
        apply_drop_voicing(&triad, VoicingLayout::Drop3),
        Err(VoicingError::InsufficientVoicesForDrop {
            required: 4,
            actual: 3
        })
    );
}

#[test]
fn voice_movement_detects_common_tones_and_parallels() {
    let c_triad = match ChordVoicing::new(vec![60, 64, 67]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造 C 和弦失败: {e}");
            return;
        }
    };
    let d_triad = match ChordVoicing::new(vec![62, 66, 69]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造 D 和弦失败: {e}");
            return;
        }
    };
    let plan = match compute_voice_movement(&c_triad, &d_triad, VoicingLayout::Close, 0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "声部移动计算失败: {e}");
            return;
        }
    };
    assert_eq!(plan.total_distance, 6);
    assert_eq!(plan.max_single_leap, 2);
    assert_eq!(plan.common_tone_count, 0);
    assert_eq!(plan.parallel_fifth_count, 1);

    let f_inv = match ChordVoicing::new(vec![60, 65, 69]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造 F 转位失败: {e}");
            return;
        }
    };
    let smooth = match compute_voice_movement(&c_triad, &f_inv, VoicingLayout::Close, 2) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "平滑进行计算失败: {e}");
            return;
        }
    };
    assert_eq!(smooth.total_distance, 3);
    assert_eq!(smooth.common_tone_count, 1);
    assert_eq!(smooth.parallel_fifth_count, 0);
}

#[test]
fn optimal_voice_leading_finds_minimum_distance_and_progression() {
    let start = match ChordVoicing::new(vec![60, 64, 67, 71]) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "构造起始和弦失败: {e}");
            return;
        }
    };
    let config = VoiceLeadingConfig {
        register: RegisterBounds {
            min_note: 48,
            max_note: 79,
        },
        allowed_layouts: vec![VoicingLayout::Close, VoicingLayout::Drop2],
        max_single_leap: Some(7),
        prefer_common_tones: true,
        penalize_parallel_fifths: true,
    };

    let sequence = vec![vec![2, 5, 9, 0], vec![7, 11, 2, 5], vec![0, 4, 7, 11]];
    let plans = match build_progression_voicings(&start, &sequence, &config) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "和弦进行规划失败: {e}");
            return;
        }
    };
    assert_eq!(plans.len(), 3);
    for plan in &plans {
        assert!(plan.target.is_within_register(config.register));
        assert!(plan.max_single_leap <= 7);
    }

    let summary = summarize_voicing_metrics(&plans);
    assert_eq!(summary.get("transition_count").copied(), Some(3));
    assert!(summary.get("total_distance").copied().unwrap_or(0) <= 24);
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = vec![
        VoicingError::EmptyChord,
        VoicingError::InvalidMidiNote { note: 200 },
        VoicingError::InvalidPitchClass { pitch_class: 12 },
        VoicingError::InvalidInversion {
            inversion: 4,
            voice_count: 3,
        },
        VoicingError::InsufficientVoicesForDrop {
            required: 4,
            actual: 2,
        },
        VoicingError::VoiceCountMismatch { from: 3, to: 4 },
        VoicingError::InvalidRegisterBounds {
            min_note: 70,
            max_note: 60,
        },
        VoicingError::NoteOutOfRegister {
            note: 90,
            min_note: 48,
            max_note: 72,
        },
        VoicingError::PitchOverflow { note: 130 },
        VoicingError::DuplicatePitchClassInCloseVoicing { pitch_class: 0 },
        VoicingError::NonMonotonicVoicing,
        VoicingError::NoValidCandidateInRegister,
        VoicingError::EmptyAllowedLayouts,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
