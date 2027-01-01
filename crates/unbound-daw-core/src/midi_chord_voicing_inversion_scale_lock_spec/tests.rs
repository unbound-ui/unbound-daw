use super::*;

#[test]
fn test_root_position_and_inversions_c_major() -> Result<(), String> {
    let root = build_root_position_notes(PitchClass::C, ChordQuality::Major, 4)
        .map_err(|e| e.to_string())?;
    assert_eq!(root, vec![60, 64, 67]);

    let inv0 = apply_inversion(&root, 0).map_err(|e| e.to_string())?;
    assert_eq!(inv0, vec![60, 64, 67]);

    let inv1 = apply_inversion(&root, 1).map_err(|e| e.to_string())?;
    assert_eq!(inv1, vec![64, 67, 72]);

    let inv2 = apply_inversion(&root, 2).map_err(|e| e.to_string())?;
    assert_eq!(inv2, vec![67, 72, 76]);

    let invalid = apply_inversion(&root, 3);
    assert_eq!(
        invalid,
        Err(SpecError::InversionOutOfRange {
            inversion: 3,
            note_count: 3,
        })
    );
    Ok(())
}

#[test]
fn test_voicing_styles_close_open_drop2_drop3_spread() -> Result<(), String> {
    let cmaj7 = build_root_position_notes(PitchClass::C, ChordQuality::Major7, 4)
        .map_err(|e| e.to_string())?;
    assert_eq!(cmaj7, vec![60, 64, 67, 71]);

    let close = apply_voicing_style(&cmaj7, VoicingStyle::Close).map_err(|e| e.to_string())?;
    assert_eq!(close, vec![60, 64, 67, 71]);

    let open = apply_voicing_style(&cmaj7, VoicingStyle::Open).map_err(|e| e.to_string())?;
    assert_eq!(open, vec![60, 67, 76, 83]);

    let drop2 = apply_voicing_style(&cmaj7, VoicingStyle::Drop2).map_err(|e| e.to_string())?;
    assert_eq!(drop2, vec![55, 60, 64, 71]);

    let drop3 = apply_voicing_style(&cmaj7, VoicingStyle::Drop3).map_err(|e| e.to_string())?;
    assert_eq!(drop3, vec![52, 60, 67, 71]);

    let spread = apply_voicing_style(
        &cmaj7,
        VoicingStyle::Spread {
            min_span_semitones: 24,
            bass_drop_octaves: 1,
        },
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(spread[0], 48);
    assert!(spread[spread.len() - 1] - spread[0] >= 24);
    Ok(())
}

#[test]
fn test_voicing_insufficient_notes_error_zh() {
    let power5 = vec![60, 67];
    let err_open = apply_voicing_style(&power5, VoicingStyle::Open);
    assert!(matches!(
        err_open,
        Err(SpecError::InsufficientNotesForVoicing {
            required: 3,
            actual: 2,
            ..
        })
    ));
    if let Err(err) = err_open {
        assert!(err.to_string().contains("开放排列"));
    }

    let triad = vec![60, 64, 67];
    let err_drop3 = apply_voicing_style(&triad, VoicingStyle::Drop3);
    assert!(matches!(
        err_drop3,
        Err(SpecError::InsufficientNotesForVoicing {
            required: 4,
            actual: 3,
            ..
        })
    ));
}

#[test]
fn test_slash_bass_auto_and_explicit_octave() -> Result<(), String> {
    let c_major = vec![60, 64, 67];
    let c_over_g = apply_slash_bass(
        &c_major,
        SlashBassSpec {
            bass_pitch_class: PitchClass::G,
            preferred_octave: None,
            remove_duplicate_pitch_class_in_upper: false,
        },
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(c_over_g, vec![55, 60, 64, 67]);

    let c_over_e_dedup = apply_slash_bass(
        &c_major,
        SlashBassSpec {
            bass_pitch_class: PitchClass::E,
            preferred_octave: Some(2),
            remove_duplicate_pitch_class_in_upper: true,
        },
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(c_over_e_dedup, vec![40, 60, 67]);
    Ok(())
}

#[test]
fn test_scale_lock_all_scales_and_directions() -> Result<(), String> {
    let full = MidiRangeSpec::full_midi();

    let c_major_up = ScaleLockSpec {
        root: PitchClass::C,
        kind: ScaleKind::Major,
        direction: ScaleSnapDirection::Up,
        deduplicate_after_snap: false,
    };
    let res_up = snap_note_to_scale(61, c_major_up, full).map_err(|e| e.to_string())?;
    assert_eq!(res_up.snapped_note, 62);
    assert_eq!(res_up.semitone_delta, 1);
    assert!(res_up.was_adjusted);

    let c_major_down = ScaleLockSpec {
        root: PitchClass::C,
        kind: ScaleKind::Major,
        direction: ScaleSnapDirection::Down,
        deduplicate_after_snap: false,
    };
    let res_down = snap_note_to_scale(61, c_major_down, full).map_err(|e| e.to_string())?;
    assert_eq!(res_down.snapped_note, 60);
    assert_eq!(res_down.semitone_delta, -1);

    let c_major_nearest_up = ScaleLockSpec {
        root: PitchClass::C,
        kind: ScaleKind::Major,
        direction: ScaleSnapDirection::Nearest {
            prefer_up_on_tie: true,
        },
        deduplicate_after_snap: false,
    };
    let res_tie_up = snap_note_to_scale(61, c_major_nearest_up, full).map_err(|e| e.to_string())?;
    assert_eq!(res_tie_up.snapped_note, 62);

    let c_major_nearest_down = ScaleLockSpec {
        root: PitchClass::C,
        kind: ScaleKind::Major,
        direction: ScaleSnapDirection::Nearest {
            prefer_up_on_tie: false,
        },
        deduplicate_after_snap: false,
    };
    let res_tie_down =
        snap_note_to_scale(61, c_major_nearest_down, full).map_err(|e| e.to_string())?;
    assert_eq!(res_tie_down.snapped_note, 60);

    let kinds = [
        (ScaleKind::Major, 7),
        (ScaleKind::NaturalMinor, 7),
        (ScaleKind::HarmonicMinor, 7),
        (ScaleKind::MelodicMinor, 7),
        (ScaleKind::Dorian, 7),
        (ScaleKind::Mixolydian, 7),
        (ScaleKind::MajorPentatonic, 5),
        (ScaleKind::MinorPentatonic, 5),
        (ScaleKind::Blues, 6),
    ];
    for (kind, expected_len) in kinds {
        let lock = ScaleLockSpec {
            root: PitchClass::A,
            kind,
            direction: ScaleSnapDirection::Nearest {
                prefer_up_on_tie: true,
            },
            deduplicate_after_snap: false,
        };
        assert_eq!(lock.allowed_pitch_classes().len(), expected_len);
        assert!(!kind.name_zh().is_empty());
    }
    Ok(())
}

#[test]
fn test_scale_lock_harmonic_minor_blues_and_dedup() -> Result<(), String> {
    let range = MidiRangeSpec::full_midi();
    let a_harmonic_minor = ScaleLockSpec {
        root: PitchClass::A,
        kind: ScaleKind::HarmonicMinor,
        direction: ScaleSnapDirection::Up,
        deduplicate_after_snap: true,
    };
    assert!(a_harmonic_minor.contains_midi(68));
    assert!(!a_harmonic_minor.contains_midi(67));

    let report =
        lock_chord_to_scale(&[67, 68, 69], a_harmonic_minor, range).map_err(|e| e.to_string())?;
    assert_eq!(report.notes, vec![68, 69]);
    assert_eq!(report.adjusted_count, 1);
    assert_eq!(report.deduplicated_count, 1);

    let c_blues = ScaleLockSpec {
        root: PitchClass::C,
        kind: ScaleKind::Blues,
        direction: ScaleSnapDirection::Nearest {
            prefer_up_on_tie: false,
        },
        deduplicate_after_snap: false,
    };
    assert!(c_blues.contains_midi(66));
    let blues_snap = snap_note_to_scale(64, c_blues, range).map_err(|e| e.to_string())?;
    assert_eq!(blues_snap.snapped_note, 63);
    Ok(())
}

#[test]
fn test_voice_leading_minimal_displacement_c_to_f_and_g() -> Result<(), String> {
    let cfg = VoiceLeadingConfig {
        range: MidiRangeSpec::piano_standard(),
        allow_voice_crossing: false,
        max_single_voice_leap: Some(4),
        preserve_bass_pitch_class: None,
    };

    let c_major = [60, 64, 67];
    let f_major_raw = [65, 69, 72];
    let vl_f = optimize_voice_leading(&c_major, &f_major_raw, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(vl_f.target_notes, vec![60, 65, 69]);
    assert_eq!(vl_f.total_semitone_displacement, 3);
    assert_eq!(vl_f.common_tone_count, 1);
    assert_eq!(vl_f.max_single_leap, 2);

    let g_major_raw = [67, 71, 74];
    let vl_g = optimize_voice_leading(&c_major, &g_major_raw, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(vl_g.target_notes, vec![59, 62, 67]);
    assert_eq!(vl_g.total_semitone_displacement, 3);
    assert_eq!(vl_g.common_tone_count, 1);
    assert_eq!(vl_g.max_single_leap, 2);
    Ok(())
}

#[test]
fn test_voice_leading_preserve_bass_and_leap_limit() -> Result<(), String> {
    let cfg = VoiceLeadingConfig {
        range: MidiRangeSpec::piano_standard(),
        allow_voice_crossing: false,
        max_single_voice_leap: Some(12),
        preserve_bass_pitch_class: Some(PitchClass::F),
    };
    let prev = [60, 64, 67];
    let target = [65, 69, 72];
    let vl = optimize_voice_leading(&prev, &target, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(PitchClass::from_midi(vl.target_notes[0]), PitchClass::F);
    assert_eq!(vl.target_notes, vec![53, 60, 69]);

    let strict_cfg = VoiceLeadingConfig {
        range: MidiRangeSpec::piano_standard(),
        allow_voice_crossing: false,
        max_single_voice_leap: Some(1),
        preserve_bass_pitch_class: None,
    };
    let impossible = optimize_voice_leading(&[60, 64, 67], &[66, 70, 73], &strict_cfg);
    assert_eq!(impossible, Err(SpecError::NoValidVoiceLeadingCandidate));
    Ok(())
}

#[test]
fn test_voice_leading_different_voice_counts() -> Result<(), String> {
    let cfg = VoiceLeadingConfig {
        range: MidiRangeSpec::piano_standard(),
        allow_voice_crossing: false,
        max_single_voice_leap: None,
        preserve_bass_pitch_class: None,
    };
    let prev_triad = [60, 64, 67];
    let target_seventh = [65, 69, 72, 76];
    let vl =
        optimize_voice_leading(&prev_triad, &target_seventh, &cfg).map_err(|e| e.to_string())?;
    assert_eq!(vl.target_notes.len(), 4);
    assert!(vl.common_tone_count >= 2);
    assert!(vl.total_semitone_displacement <= 4);
    Ok(())
}

#[test]
fn test_midi_range_folding_and_clamping() -> Result<(), String> {
    let full = MidiRangeSpec::full_midi();
    let high_fold = fold_chord_to_range(&[120, 124, 127, 131], full).map_err(|e| e.to_string())?;
    assert_eq!(high_fold.whole_chord_octave_shift, -1);
    assert_eq!(high_fold.notes, vec![108, 112, 115, 119]);
    assert_eq!(high_fold.clamped_note_count, 0);

    let low_fold = fold_chord_to_range(&[-12, -8, -5], full).map_err(|e| e.to_string())?;
    assert_eq!(low_fold.whole_chord_octave_shift, 1);
    assert_eq!(low_fold.notes, vec![0, 4, 7]);

    let narrow = MidiRangeSpec::new(60, 64, RangeFoldPolicy::OctaveFoldThenClamp)
        .map_err(|e| e.to_string())?;
    let (clamped_g, _, was_clamped) = fold_pitch_to_range(67, narrow).map_err(|e| e.to_string())?;
    assert_eq!(clamped_g, 64);
    assert!(was_clamped);

    let bad_range = MidiRangeSpec::new(80, 60, RangeFoldPolicy::OctaveFoldThenClamp);
    assert_eq!(
        bad_range,
        Err(SpecError::InvalidMidiRange {
            min_note: 80,
            max_note: 60,
        })
    );
    Ok(())
}

#[test]
fn test_realize_chord_voicing_end_to_end_pipeline() -> Result<(), String> {
    let range = MidiRangeSpec::new(36, 84, RangeFoldPolicy::WholeChordShiftThenFold)
        .map_err(|e| e.to_string())?;
    let req = ChordVoicingRequest {
        root: PitchClass::D,
        quality: ChordQuality::Dominant7,
        base_octave: 4,
        inversion: 1,
        style: VoicingStyle::Drop2,
        slash_bass: Some(SlashBassSpec {
            bass_pitch_class: PitchClass::A,
            preferred_octave: Some(2),
            remove_duplicate_pitch_class_in_upper: false,
        }),
        scale_lock: Some(ScaleLockSpec {
            root: PitchClass::C,
            kind: ScaleKind::Major,
            direction: ScaleSnapDirection::Down,
            deduplicate_after_snap: true,
        }),
        previous_voicing: None,
        voice_leading: None,
        range,
    };

    let result = realize_chord_voicing(&req).map_err(|e| e.to_string())?;
    assert!(result.lowest_note >= 36 && result.highest_note <= 84);
    assert_eq!(result.bass_pitch_class, PitchClass::A);
    assert_eq!(result.applied_inversion, 1);
    assert!(result.scale_lock_report.is_some());

    let c_major_lock = ScaleLockSpec {
        root: PitchClass::C,
        kind: ScaleKind::Major,
        direction: ScaleSnapDirection::Down,
        deduplicate_after_snap: true,
    };
    for &note in &result.notes {
        assert!(c_major_lock.contains_midi(note));
    }

    let histogram_sum: usize = result.octave_histogram.values().sum();
    assert_eq!(histogram_sum, result.notes.len());
    Ok(())
}

#[test]
fn test_realize_chord_voicing_with_voice_leading_chain() -> Result<(), String> {
    let range = MidiRangeSpec::piano_standard();
    let req1 = ChordVoicingRequest {
        root: PitchClass::C,
        quality: ChordQuality::Major7,
        base_octave: 4,
        inversion: 0,
        style: VoicingStyle::Drop2,
        slash_bass: None,
        scale_lock: None,
        previous_voicing: None,
        voice_leading: None,
        range,
    };
    let r1 = realize_chord_voicing(&req1).map_err(|e| e.to_string())?;
    assert_eq!(r1.notes, vec![55, 60, 64, 71]);

    let req2 = ChordVoicingRequest {
        root: PitchClass::A,
        quality: ChordQuality::Minor7,
        base_octave: 4,
        inversion: 0,
        style: VoicingStyle::Close,
        slash_bass: None,
        scale_lock: None,
        previous_voicing: Some(r1.notes.clone()),
        voice_leading: Some(VoiceLeadingConfig {
            range,
            allow_voice_crossing: false,
            max_single_voice_leap: Some(5),
            preserve_bass_pitch_class: None,
        }),
        range,
    };
    let r2 = realize_chord_voicing(&req2).map_err(|e| e.to_string())?;
    assert!(r2.voice_leading_result.is_some());
    if let Some(vl) = &r2.voice_leading_result {
        assert_eq!(vl.common_tone_count, 3);
        assert_eq!(vl.total_semitone_displacement, 2);
    }
    Ok(())
}

#[test]
fn test_pitch_class_and_error_display_messages_zh() {
    assert_eq!(PitchClass::C.transpose(7), PitchClass::G);
    assert_eq!(PitchClass::C.transpose(-1), PitchClass::B);
    assert_eq!(PitchClass::FSharp.name_zh(), "升F音");
    assert_eq!(ChordQuality::HalfDiminished7.name_zh(), "半减七和弦");
    assert_eq!(midi_note_octave(60), 4);
    assert_eq!(midi_note_octave(0), -1);

    let err = pitch_class_in_octave(PitchClass::GSharp, 9);
    assert!(matches!(
        err,
        Err(SpecError::PitchOutOfRange { note: 128 } | SpecError::PitchOutOfRange { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("超出合法范围"));
    }

    let empty_err = apply_inversion(&[], 0);
    assert_eq!(empty_err, Err(SpecError::EmptyNotes));
}
