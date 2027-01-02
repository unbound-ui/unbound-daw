use super::{
    ChordQuality, ChordSpec, VoiceLeadingError, VoiceLeadingWeights, VoiceRegisterConstraint,
    VoicingLayout, analyze_voice_leading, apply_voicing_layout, build_chord_voicing,
    format_midi_note, invert_close_voicing, pitch_class_name, solve_next_voicing,
    solve_progression,
};

#[test]
fn close_inversion_rotates_notes_cleanly() {
    let c_maj = [60, 64, 67];
    let first = invert_close_voicing(&c_maj, 1);
    assert_eq!(first, Ok(vec![64, 67, 72]));
    let second = invert_close_voicing(&c_maj, 2);
    assert_eq!(second, Ok(vec![67, 72, 76]));
    let bad = invert_close_voicing(&c_maj, 3);
    assert_eq!(
        bad,
        Err(VoiceLeadingError::InvalidInversion {
            inversion: 3,
            voice_count: 3
        })
    );
}

#[test]
fn drop2_and_drop3_open_voicings_work_and_guard_triads() {
    let cmaj7 = [60, 64, 67, 71];
    assert_eq!(
        apply_voicing_layout(&cmaj7, VoicingLayout::Drop2),
        Ok(vec![55, 60, 64, 71])
    );
    assert_eq!(
        apply_voicing_layout(&cmaj7, VoicingLayout::Drop3),
        Ok(vec![52, 60, 67, 71])
    );
    assert_eq!(
        apply_voicing_layout(&cmaj7, VoicingLayout::Drop2And4),
        Ok(vec![48, 55, 64, 71])
    );

    let triad = [60, 64, 67];
    let err = apply_voicing_layout(&triad, VoicingLayout::Drop2);
    assert!(matches!(
        err,
        Err(VoiceLeadingError::DropRequiresFourVoices { .. })
    ));
}

#[test]
fn format_note_and_chord_symbol_match_theory() {
    assert_eq!(pitch_class_name(0), Ok("C"));
    assert_eq!(pitch_class_name(11), Ok("B"));
    assert_eq!(format_midi_note(60), Ok(String::from("C4")));
    assert_eq!(format_midi_note(69), Ok(String::from("A4")));
    assert_eq!(
        format_midi_note(128),
        Err(VoiceLeadingError::InvalidMidiNote { note: 128 })
    );

    let Ok(slash) = ChordSpec::with_bass(7, ChordQuality::Dominant7, 11) else {
        return;
    };
    assert_eq!(slash.symbol(), Ok(String::from("G7/B")));
}

#[test]
fn analyze_detects_parallel_fifths_and_octaves() {
    let constraint = VoiceRegisterConstraint::default_piano();
    let weights = VoiceLeadingWeights::default_balanced();
    let prev = [60, 67, 72];
    let next = [62, 69, 74];
    let metrics = analyze_voice_leading(&prev, &next, &constraint, &weights);
    assert!(metrics.is_ok());
    if let Ok(m) = metrics {
        assert_eq!(m.parallel_fifths, 1);
        assert_eq!(m.parallel_octaves, 1);
        assert_eq!(m.total_semitone_motion, 6);
        assert_eq!(m.common_tones_retained, 0);
    }
}

#[test]
fn chinese_error_messages_are_non_empty_and_localized() {
    let err_empty = VoiceLeadingError::EmptyChordNotes;
    assert_eq!(err_empty.to_string(), "和弦音符列表不能为空");
    let err_range = VoiceLeadingError::InvalidVoiceRange {
        min_note: 80,
        max_note: 50,
    };
    assert!(err_range.to_string().contains("音域上下界非法"));
    let err_none = VoiceLeadingError::NoValidCandidate;
    assert!(err_none.to_string().contains("未找到合法排列"));
}

#[test]
fn solver_minimizes_motion_for_ii_v_i_progression() {
    let constraint = VoiceRegisterConstraint::default_piano();
    let weights = VoiceLeadingWeights::default_balanced();
    let chords = [
        ChordSpec::new(2, ChordQuality::Minor7),
        ChordSpec::new(7, ChordQuality::Dominant7),
        ChordSpec::new(0, ChordQuality::Major7),
    ];
    let mut specs = Vec::new();
    for item in chords {
        if let Ok(c) = item {
            specs.push(c);
        }
    }
    assert_eq!(specs.len(), 3);

    let report = solve_progression(&specs, VoicingLayout::Drop2, &constraint, &weights);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.steps.len(), 3);
        assert_eq!(r.total_parallel_fifths, 0);
        assert_eq!(r.total_parallel_octaves, 0);
        for step in &r.steps {
            assert_eq!(step.notes.len(), 4);
            for note in &step.notes {
                assert!(*note >= constraint.min_note && *note <= constraint.max_note);
            }
            for pair in step.notes.windows(2) {
                assert!(pair[0] < pair[1]);
            }
        }
        assert_eq!(r.layout_histogram.get("Drop2").copied(), Some(3));
        assert!(!r.pitch_class_histogram.is_empty());
    }
}

#[test]
fn solver_handles_triad_fallback_and_tight_range_error() {
    let constraint = VoiceRegisterConstraint {
        min_note: 55,
        max_note: 68,
        enforce_strict_ascending: true,
        min_bass_gap_semitones: 3,
        max_adjacent_gap_semitones: 12,
        max_leap_semitones: 7,
        preferred_center_note: 62,
    };
    let weights = VoiceLeadingWeights::default_balanced();
    let Ok(triad) = ChordSpec::new(0, ChordQuality::Major) else {
        return;
    };
    let sol = solve_next_voicing(&[], &triad, VoicingLayout::Drop2, &constraint, &weights);
    assert!(sol.is_ok());
    if let Ok(s) = sol {
        assert_eq!(s.layout_used, VoicingLayout::ClosePosition);
        assert_eq!(s.notes.len(), 3);
    }

    let tight = VoiceRegisterConstraint {
        min_note: 60,
        max_note: 63,
        enforce_strict_ascending: true,
        min_bass_gap_semitones: 3,
        max_adjacent_gap_semitones: 12,
        max_leap_semitones: 7,
        preferred_center_note: 61,
    };
    let fail = solve_next_voicing(&[], &triad, VoicingLayout::ClosePosition, &tight, &weights);
    assert_eq!(fail, Err(VoiceLeadingError::NoValidCandidate));
}

#[test]
fn build_chord_voicing_supports_seventh_and_slash_chords() {
    let Ok(c) = ChordSpec::new(0, ChordQuality::Major7) else {
        return;
    };
    let close = build_chord_voicing(&c, 4, 0, VoicingLayout::ClosePosition);
    assert_eq!(close, Ok(vec![60, 64, 67, 71]));
    let drop2 = build_chord_voicing(&c, 4, 0, VoicingLayout::Drop2);
    assert_eq!(drop2, Ok(vec![55, 60, 64, 71]));
}
