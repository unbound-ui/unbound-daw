use super::*;

#[test]
fn c_major_mask_and_in_scale_checks() {
    let mask = rotated_scale_mask(0, ScaleKind::Major);
    assert_eq!(mask, Ok(0b1010_1011_0101));
    let m = match mask {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            0
        }
    };
    assert_eq!(is_pitch_in_scale(60, 0, m), Ok(true));
    assert_eq!(is_pitch_in_scale(61, 0, m), Ok(false));
    assert_eq!(is_pitch_in_scale(62, 0, m), Ok(true));
    assert_eq!(is_pitch_in_scale(64, 0, m), Ok(true));
    assert_eq!(is_pitch_in_scale(65, 0, m), Ok(true));
    assert_eq!(is_pitch_in_scale(67, 0, m), Ok(true));
    assert_eq!(is_pitch_in_scale(69, 0, m), Ok(true));
    assert_eq!(is_pitch_in_scale(71, 0, m), Ok(true));
}

#[test]
fn d_major_rotation_matches_transposed_degrees() {
    let mask = rotated_scale_mask(2, ScaleKind::Major);
    let m = match mask {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(is_pitch_in_scale(62, 2, m), Ok(true));
    assert_eq!(is_pitch_in_scale(64, 2, m), Ok(true));
    assert_eq!(is_pitch_in_scale(66, 2, m), Ok(true));
    assert_eq!(is_pitch_in_scale(65, 2, m), Ok(false));
    assert_eq!(is_pitch_in_scale(61, 2, m), Ok(true));
}

#[test]
fn nearest_tie_break_policies_are_deterministic() {
    let mut cfg = ScaleSnapConfig::default();
    cfg.direction = SnapDirection::Nearest;
    cfg.tie_break = TieBreakPolicy::PreferDown;
    assert_eq!(snap_midi_note(61, &cfg), Ok(60));
    cfg.tie_break = TieBreakPolicy::PreferUp;
    assert_eq!(snap_midi_note(61, &cfg), Ok(62));
}

#[test]
fn up_and_down_snap_directions_work() {
    let mut cfg = ScaleSnapConfig::default();
    cfg.direction = SnapDirection::Up;
    assert_eq!(snap_midi_note(61, &cfg), Ok(62));
    assert_eq!(snap_midi_note(66, &cfg), Ok(67));
    cfg.direction = SnapDirection::Down;
    assert_eq!(snap_midi_note(61, &cfg), Ok(60));
    assert_eq!(snap_midi_note(66, &cfg), Ok(65));
}

#[test]
fn bias_policies_preserve_clamp_fold_and_reject() {
    let note = ScaleSnapInputNote {
        note_id: 10,
        note_on_tick: 960,
        raw_midi_note: 126,
        semitone_bias: 5,
        pitch_bend_cents: 120,
    };
    let mut cfg = ScaleSnapConfig::default();
    cfg.max_note = 127;
    cfg.direction = SnapDirection::Down;

    cfg.bias_policy = SemitoneBiasPolicy::PreserveSignedOffset;
    let res_preserve = match evaluate_note(&note, &cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(res_preserve.snapped_midi_note, 125);
    assert_eq!(res_preserve.effective_pitch_semitones, 130);
    assert_eq!(res_preserve.applied_semitone_bias, 5);
    assert!(!res_preserve.bias_clamped);
    assert!(!res_preserve.octave_folded);

    cfg.bias_policy = SemitoneBiasPolicy::Clamp;
    let res_clamp = match evaluate_note(&note, &cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(res_clamp.effective_pitch_semitones, 127);
    assert_eq!(res_clamp.applied_semitone_bias, 2);
    assert!(res_clamp.bias_clamped);

    cfg.bias_policy = SemitoneBiasPolicy::FoldOctave;
    let res_fold = match evaluate_note(&note, &cfg) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(res_fold.effective_pitch_semitones, 118);
    assert!(res_fold.octave_folded);

    cfg.bias_policy = SemitoneBiasPolicy::RejectOutOfRange;
    assert_eq!(
        evaluate_note(&note, &cfg),
        Err(ScaleSnapError::BiasOutOfRangeAfterSnap {
            note_id: 10,
            effective_pitch: 130,
            min_note: 0,
            max_note: 127,
        })
    );
}

#[test]
fn timeline_segment_lookup_and_batch_report() {
    let seg_a = ScaleSnapSegment {
        start_tick: 0,
        end_tick: 1920,
        config: ScaleSnapConfig::default(),
    };
    let mut g_major = ScaleSnapConfig::default();
    g_major.root_pc = 7;
    let seg_b = ScaleSnapSegment {
        start_tick: 1920,
        end_tick: 3840,
        config: g_major,
    };
    let segments = [seg_a, seg_b];
    let notes = [
        ScaleSnapInputNote {
            note_id: 1,
            note_on_tick: 480,
            raw_midi_note: 66,
            semitone_bias: 0,
            pitch_bend_cents: 0,
        },
        ScaleSnapInputNote {
            note_id: 2,
            note_on_tick: 2400,
            raw_midi_note: 66,
            semitone_bias: 2,
            pitch_bend_cents: -50,
        },
    ];
    let report = match evaluate_batch_with_timeline(&notes, &segments, &ScaleSnapConfig::default())
    {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(report.results.len(), 2);
    assert_eq!(report.results[0].snapped_midi_note, 65);
    assert_eq!(report.results[1].snapped_midi_note, 66);
    assert_eq!(report.results[1].effective_pitch_semitones, 68);
    assert_eq!(report.modified_count, 1);
    assert_eq!(compute_bias_preservation_delta(&report.results), 0);
    assert!(report.active_pitch_classes.contains(&5));
    assert!(report.active_pitch_classes.contains(&6));
}

#[test]
fn validation_errors_emit_chinese_messages() {
    let err_root = rotated_scale_mask(12, ScaleKind::Major);
    assert!(matches!(
        err_root,
        Err(ScaleSnapError::InvalidRootPitchClass { value: 12 })
    ));
    if let Err(err) = err_root {
        assert!(err.to_string().contains("根音音级无效"));
    }

    let err_empty = rotated_scale_mask(0, ScaleKind::Custom(0));
    assert_eq!(err_empty, Err(ScaleSnapError::EmptyScaleMask));
    if let Err(err) = err_empty {
        assert!(err.to_string().contains("音阶掩码不能为空"));
    }

    let dup_notes = [
        ScaleSnapInputNote {
            note_id: 7,
            note_on_tick: 0,
            raw_midi_note: 60,
            semitone_bias: 0,
            pitch_bend_cents: 0,
        },
        ScaleSnapInputNote {
            note_id: 7,
            note_on_tick: 480,
            raw_midi_note: 62,
            semitone_bias: 0,
            pitch_bend_cents: 0,
        },
    ];
    let err_dup = evaluate_batch(&dup_notes, &ScaleSnapConfig::default());
    assert_eq!(err_dup, Err(ScaleSnapError::DuplicateNoteId { note_id: 7 }));
}

#[test]
fn diatonic_transposition_and_degree_index_match_scale() {
    let cfg = ScaleSnapConfig::default();
    assert_eq!(scale_degree_index(60, &cfg), Ok(Some(0)));
    assert_eq!(scale_degree_index(64, &cfg), Ok(Some(2)));
    assert_eq!(scale_degree_index(66, &cfg), Ok(None));
    assert_eq!(transpose_by_scale_degrees(60, 2, &cfg), Ok(64));
    assert_eq!(transpose_by_scale_degrees(64, -2, &cfg), Ok(60));
    assert_eq!(transpose_by_scale_degrees(60, 7, &cfg), Ok(72));
}
