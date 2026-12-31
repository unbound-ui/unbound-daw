use super::{
    PitchRange, RangeGuardPolicy, ScaleConstraint, TransposeRequest, TransposeVoicingError,
    VoicingRequest, VoicingStyle, analyze_voicing, apply_voicing, arrange_voicing, invert_chord,
    minimal_voice_leading_distance, transpose_notes, validate_chord_notes,
};

#[test]
fn validate_chord_notes_sorts_and_rejects_invalid_inputs() -> Result<(), String> {
    let sorted = validate_chord_notes(&[67, 60, 64]).map_err(|e| e.to_string())?;
    assert_eq!(sorted, vec![60, 64, 67]);

    assert_eq!(
        validate_chord_notes(&[]),
        Err(TransposeVoicingError::EmptyChord)
    );
    assert_eq!(
        validate_chord_notes(&[60]),
        Err(TransposeVoicingError::TooFewNotes { min: 2, actual: 1 })
    );
    assert_eq!(
        validate_chord_notes(&[60, 60, 64]),
        Err(TransposeVoicingError::DuplicatePitchInChord { note: 60 })
    );
    assert_eq!(
        validate_chord_notes(&[60, 128]),
        Err(TransposeVoicingError::InvalidMidiNote { note: 128 })
    );
    let too_many: Vec<u8> = (40..53).collect();
    assert_eq!(
        validate_chord_notes(&too_many),
        Err(TransposeVoicingError::TooManyNotes {
            max: 12,
            actual: 13
        })
    );
    Ok(())
}

#[test]
fn transpose_with_policies_and_scale_snap() -> Result<(), String> {
    let range = PitchRange::new(48, 72).map_err(|e| e.to_string())?;
    assert!(range.contains(60));
    assert!(!range.contains(47));
    assert_eq!(range.width_semitones(), 24);

    let default_range = PitchRange::default_piano();
    assert_eq!(default_range.min, 36);
    assert_eq!(default_range.max, 96);

    assert_eq!(
        PitchRange::new(80, 60),
        Err(TransposeVoicingError::InvalidRange { min: 80, max: 60 })
    );
    assert_eq!(
        PitchRange::new(0, 128),
        Err(TransposeVoicingError::RangeOutOfMidiBounds { min: 0, max: 128 })
    );

    let clamp_req = TransposeRequest {
        semitones: 12,
        range,
        policy: RangeGuardPolicy::Clamp,
        scale: None,
    };
    let clamped = transpose_notes(&[60, 67], &clamp_req).map_err(|e| e.to_string())?;
    assert_eq!(clamped[0].final_note, 72);
    assert!(!clamped[0].was_guarded);
    assert_eq!(clamped[1].final_note, 72);
    assert!(clamped[1].was_guarded);

    let fold_req = TransposeRequest {
        semitones: 12,
        range,
        policy: RangeGuardPolicy::FoldOctave,
        scale: None,
    };
    let folded = transpose_notes(&[67], &fold_req).map_err(|e| e.to_string())?;
    assert_eq!(folded[0].final_note, 67);
    assert_eq!(folded[0].octave_shifts, -1);

    let reject_req = TransposeRequest {
        semitones: 12,
        range,
        policy: RangeGuardPolicy::Reject,
        scale: None,
    };
    assert!(matches!(
        transpose_notes(&[67], &reject_req),
        Err(TransposeVoicingError::NoteOutOfRangeAfterTransform { .. })
    ));

    let c_major = ScaleConstraint::new(0b1010_1011_0101).map_err(|e| e.to_string())?;
    assert_eq!(
        ScaleConstraint::new(0),
        Err(TransposeVoicingError::ZeroPitchClassMask)
    );
    let scale_req = TransposeRequest {
        semitones: 1,
        range: default_range,
        policy: RangeGuardPolicy::Clamp,
        scale: Some(c_major),
    };
    let snapped = transpose_notes(&[60], &scale_req).map_err(|e| e.to_string())?;
    assert_eq!(snapped[0].final_note, 60);
    assert!(snapped[0].was_snapped_to_scale);

    let over_req = TransposeRequest {
        semitones: 61,
        range: default_range,
        policy: RangeGuardPolicy::Clamp,
        scale: None,
    };
    assert!(matches!(
        transpose_notes(&[60], &over_req),
        Err(TransposeVoicingError::TransposeOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn invert_chord_rotates_and_handles_octave_lift() -> Result<(), String> {
    let cmaj7 = [60, 64, 67, 71];
    assert_eq!(
        invert_chord(&cmaj7, 0).map_err(|e| e.to_string())?,
        vec![60, 64, 67, 71]
    );
    assert_eq!(
        invert_chord(&cmaj7, 1).map_err(|e| e.to_string())?,
        vec![64, 67, 71, 72]
    );
    assert_eq!(
        invert_chord(&cmaj7, 2).map_err(|e| e.to_string())?,
        vec![67, 71, 72, 76]
    );
    assert_eq!(
        invert_chord(&cmaj7, 4).map_err(|e| e.to_string())?,
        vec![72, 76, 79, 83]
    );
    assert_eq!(
        invert_chord(&cmaj7, 9),
        Err(TransposeVoicingError::InvalidInversionOrder { order: 9, max: 8 })
    );
    Ok(())
}

#[test]
fn voicing_styles_drop2_drop3_drop24_open_close_spread() -> Result<(), String> {
    let cmaj7 = [60, 64, 67, 71];
    assert_eq!(
        apply_voicing(&cmaj7, VoicingStyle::Close).map_err(|e| e.to_string())?,
        vec![60, 64, 67, 71]
    );
    assert_eq!(
        apply_voicing(&cmaj7, VoicingStyle::Open).map_err(|e| e.to_string())?,
        vec![48, 55, 64, 71]
    );
    assert_eq!(
        apply_voicing(&cmaj7, VoicingStyle::Drop2).map_err(|e| e.to_string())?,
        vec![55, 60, 64, 71]
    );
    assert_eq!(
        apply_voicing(&cmaj7, VoicingStyle::Drop3).map_err(|e| e.to_string())?,
        vec![52, 60, 67, 71]
    );
    assert_eq!(
        apply_voicing(&cmaj7, VoicingStyle::Drop2And4).map_err(|e| e.to_string())?,
        vec![48, 55, 64, 71]
    );
    assert_eq!(
        apply_voicing(&[60, 64, 67], VoicingStyle::SpreadTriad).map_err(|e| e.to_string())?,
        vec![60, 67, 76]
    );

    assert_eq!(
        apply_voicing(&[60, 64, 67], VoicingStyle::Drop2),
        Err(TransposeVoicingError::UnsupportedVoicingNoteCount {
            voicing: VoicingStyle::Drop2,
            min: 4,
            actual: 3
        })
    );
    assert_eq!(VoicingStyle::Drop2.to_string(), "Drop-2");
    assert_eq!(VoicingStyle::Drop3.to_string(), "Drop-3");
    assert_eq!(VoicingStyle::Drop2And4.to_string(), "Drop-2&4");
    assert_eq!(VoicingStyle::Close.to_string(), "密集排列");
    assert_eq!(VoicingStyle::Open.to_string(), "开放排列");
    assert_eq!(VoicingStyle::SpreadTriad.to_string(), "扩展三和弦");
    Ok(())
}

#[test]
fn arrange_voicing_end_to_end_and_metrics() -> Result<(), String> {
    let range = PitchRange::new(40, 84).map_err(|e| e.to_string())?;
    let req = VoicingRequest {
        style: VoicingStyle::Drop2,
        inversion: 1,
        transpose_semitones: 2,
        range,
        policy: RangeGuardPolicy::FoldOctave,
        preserve_bass: true,
        scale: None,
    };
    let result = arrange_voicing(&[60, 64, 67, 71], &req).map_err(|e| e.to_string())?;
    assert_eq!(result.notes.len(), 4);
    assert_eq!(result.bass_note % 12, 2);
    assert!(result.bass_note >= 40 && result.top_note <= 84);
    assert_eq!(result.style, VoicingStyle::Drop2);
    assert_eq!(result.inversion, 1);
    assert_eq!(result.adjustments.len(), 4);

    let narrow = PitchRange::new(60, 62).map_err(|e| e.to_string())?;
    let narrow_req = VoicingRequest {
        style: VoicingStyle::Close,
        inversion: 0,
        transpose_semitones: 0,
        range: narrow,
        policy: RangeGuardPolicy::Clamp,
        preserve_bass: false,
        scale: None,
    };
    assert!(matches!(
        arrange_voicing(&[60, 64, 67, 71], &narrow_req),
        Err(TransposeVoicingError::CannotFitIntoRange { .. })
    ));

    let muddy = analyze_voicing(&[36, 40, 43]).map_err(|e| e.to_string())?;
    assert!(muddy.low_interval_muddy);
    assert_eq!(muddy.min_interval, 3);
    assert_eq!(muddy.max_interval, 4);
    assert_eq!(muddy.span_semitones, 7);
    assert_eq!(muddy.adjacent_intervals, vec![4, 3]);
    assert_eq!(muddy.center_midi_tenths, 397);

    let dist_same =
        minimal_voice_leading_distance(&[60, 64, 67], &[60, 65, 69]).map_err(|e| e.to_string())?;
    assert_eq!(dist_same, 3);
    let dist_diff = minimal_voice_leading_distance(&[60, 64, 67], &[60, 64, 67, 71])
        .map_err(|e| e.to_string())?;
    assert_eq!(dist_diff, 4);

    let err_text = TransposeVoicingError::EmptyChord.to_string();
    assert!(err_text.contains("不能为空"));
    Ok(())
}
