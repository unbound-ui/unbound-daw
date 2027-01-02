use super::{
    RangeClampPolicy, VoicingConfig, VoicingError, VoicingStyle, apply_voicing,
    batch_apply_voicings, clamp_midi_note, fold_note_into_range, is_valid_midi_note,
    required_voices, validate_voicing_config,
};

#[test]
fn close_voicing_sorts_and_reports_pitch_classes() {
    let config = VoicingConfig::default();
    let report = apply_voicing(&[67, 60, 64, 71], &config);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.input_sorted_notes, vec![60, 64, 67, 71]);
        assert_eq!(r.output_notes, vec![60, 64, 67, 71]);
        assert_eq!(r.span_semitones, 11);
        assert_eq!(r.clamped_count, 0);
        assert_eq!(r.folded_count, 0);
        assert_eq!(r.unique_pitch_classes.len(), 4);
        assert_eq!(r.pitch_class_counts.get(&0), Some(&1));
        assert_eq!(r.pitch_class_counts.get(&4), Some(&1));
        assert_eq!(r.pitch_class_counts.get(&7), Some(&1));
        assert_eq!(r.pitch_class_counts.get(&11), Some(&1));
    }
}

#[test]
fn drop2_drops_second_highest_voice_by_one_octave() {
    let config = VoicingConfig {
        style: VoicingStyle::Drop2,
        ..VoicingConfig::default()
    };
    let report = apply_voicing(&[60, 64, 67, 71], &config);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.output_notes, vec![55, 60, 64, 71]);
        assert_eq!(r.span_semitones, 16);
        assert_eq!(r.adjustments[2].original_note, 67);
        assert_eq!(r.adjustments[2].dropped_octaves, -1);
        assert_eq!(r.adjustments[2].final_note, 55);
    }
}

#[test]
fn drop3_drops_third_highest_voice_by_one_octave() {
    let config = VoicingConfig {
        style: VoicingStyle::Drop3,
        ..VoicingConfig::default()
    };
    let report = apply_voicing(&[60, 64, 67, 71], &config);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.output_notes, vec![52, 60, 67, 71]);
        assert_eq!(r.span_semitones, 19);
        assert_eq!(r.adjustments[1].original_note, 64);
        assert_eq!(r.adjustments[1].dropped_octaves, -1);
        assert_eq!(r.adjustments[1].final_note, 52);
    }
}

#[test]
fn spread_voicing_shifts_odd_voices_up_one_octave() {
    let config = VoicingConfig {
        style: VoicingStyle::Spread,
        ..VoicingConfig::default()
    };
    let triad = apply_voicing(&[60, 64, 67], &config);
    assert!(triad.is_ok());
    if let Ok(r) = triad {
        assert_eq!(r.output_notes, vec![60, 67, 76]);
        assert_eq!(r.span_semitones, 16);
    }
    let seventh = apply_voicing(&[60, 64, 67, 71], &config);
    assert!(seventh.is_ok());
    if let Ok(r) = seventh {
        assert_eq!(r.output_notes, vec![60, 67, 76, 83]);
        assert_eq!(r.span_semitones, 23);
    }
}

#[test]
fn octave_shift_and_reject_policy_catch_overflow() {
    let low_config = VoicingConfig {
        style: VoicingStyle::Drop2,
        octave_shift: -1,
        clamp_policy: RangeClampPolicy::Reject,
        ..VoicingConfig::default()
    };
    let err = apply_voicing(&[12, 16, 19, 23], &low_config);
    assert_eq!(
        err,
        Err(VoicingError::OutOfRangeOutput { index: 2, note: -5 })
    );
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("超出允许音域"));
    }

    let high_config = VoicingConfig {
        style: VoicingStyle::Spread,
        octave_shift: 1,
        clamp_policy: RangeClampPolicy::Reject,
        ..VoicingConfig::default()
    };
    let high_err = apply_voicing(&[100, 108], &high_config);
    assert_eq!(
        high_err,
        Err(VoicingError::OutOfRangeOutput {
            index: 1,
            note: 132
        })
    );
}

#[test]
fn clamp_policy_clamps_to_custom_bounds_and_tracks_count() {
    let config = VoicingConfig {
        style: VoicingStyle::Drop3,
        octave_shift: -1,
        min_note: 48,
        max_note: 72,
        clamp_policy: RangeClampPolicy::Clamp,
        sort_output: true,
        deduplicate_output: false,
    };
    let report = apply_voicing(&[60, 64, 67, 71], &config);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.output_notes, vec![48, 48, 55, 59]);
        assert_eq!(r.clamped_count, 1);
        assert_eq!(r.folded_count, 0);
    }
}

#[test]
fn fold_policy_folds_notes_into_target_octave_window() {
    let (low_folded, low_oct, low_clamped) = fold_note_into_range(36, 48, 72);
    assert_eq!(low_folded, 48);
    assert_eq!(low_oct, 1);
    assert!(!low_clamped);

    let (high_folded, high_oct, high_clamped) = fold_note_into_range(132, 0, 127);
    assert_eq!(high_folded, 120);
    assert_eq!(high_oct, -1);
    assert!(!high_clamped);

    let config = VoicingConfig {
        style: VoicingStyle::Spread,
        octave_shift: 0,
        min_note: 48,
        max_note: 72,
        clamp_policy: RangeClampPolicy::FoldOctave,
        sort_output: true,
        deduplicate_output: true,
    };
    let report = apply_voicing(&[60, 64, 67, 71], &config);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.output_notes, vec![60, 64, 67, 71]);
        assert_eq!(r.folded_count, 2);
        assert_eq!(r.clamped_count, 0);
    }
}

#[test]
fn invalid_inputs_and_config_return_chinese_errors() {
    let default_cfg = VoicingConfig::default();

    let empty = apply_voicing(&[], &default_cfg);
    assert_eq!(empty, Err(VoicingError::EmptyChord));
    if let Err(e) = empty {
        assert!(e.to_string().contains("不能为空"));
    }

    let too_many = [60u8; 17];
    let too_many_err = apply_voicing(&too_many, &default_cfg);
    assert_eq!(
        too_many_err,
        Err(VoicingError::TooManyNotes { count: 17, max: 16 })
    );

    let out_of_range = apply_voicing(&[60, 128], &default_cfg);
    assert_eq!(
        out_of_range,
        Err(VoicingError::OutOfRangeInput {
            index: 1,
            note: 128
        })
    );

    let drop3_cfg = VoicingConfig {
        style: VoicingStyle::Drop3,
        ..VoicingConfig::default()
    };
    let short = apply_voicing(&[60, 64], &drop3_cfg);
    assert_eq!(
        short,
        Err(VoicingError::InsufficientVoicesForStyle {
            style: VoicingStyle::Drop3,
            count: 2,
            required: 3,
        })
    );

    let bad_bounds = VoicingConfig {
        min_note: 72,
        max_note: 60,
        ..VoicingConfig::default()
    };
    assert_eq!(
        validate_voicing_config(&bad_bounds),
        Err(VoicingError::InvalidRangeBounds {
            min_note: 72,
            max_note: 60
        })
    );

    let bad_shift = VoicingConfig {
        octave_shift: 9,
        ..VoicingConfig::default()
    };
    assert_eq!(
        validate_voicing_config(&bad_shift),
        Err(VoicingError::InvalidOctaveShift { shift: 9 })
    );
}

#[test]
fn helpers_and_batch_apply_work_consistently() {
    assert!(is_valid_midi_note(0));
    assert!(is_valid_midi_note(127));
    assert!(!is_valid_midi_note(128));
    assert_eq!(required_voices(VoicingStyle::Close), 1);
    assert_eq!(required_voices(VoicingStyle::Drop2), 2);
    assert_eq!(required_voices(VoicingStyle::Drop3), 3);
    assert_eq!(required_voices(VoicingStyle::Spread), 2);

    assert_eq!(clamp_midi_note(-5, 0, 127), (0, true));
    assert_eq!(clamp_midi_note(64, 0, 127), (64, false));
    assert_eq!(clamp_midi_note(140, 0, 127), (127, true));

    let config = VoicingConfig {
        style: VoicingStyle::Drop2,
        sort_output: false,
        ..VoicingConfig::default()
    };
    let c1: &[u8] = &[60, 64, 67, 71];
    let c2: &[u8] = &[62, 65, 69, 72];
    let batch = batch_apply_voicings(&[c1, c2], &config);
    assert!(batch.is_ok());
    if let Ok(reports) = batch {
        assert_eq!(reports.len(), 2);
        assert_eq!(reports[0].output_notes, vec![60, 64, 55, 71]);
        assert_eq!(reports[1].output_notes, vec![62, 65, 57, 72]);
    }
}
