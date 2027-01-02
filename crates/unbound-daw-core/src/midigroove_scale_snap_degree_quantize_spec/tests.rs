use super::*;

#[test]
fn c_major_degree_mapping_and_reverse_roundtrip() -> Result<(), ScaleSnapError> {
    let in_scale = map_note_to_degree(64, 0, ScaleMode::Major)?;
    assert!(in_scale.in_scale);
    assert_eq!(in_scale.degree_index, 2);
    assert_eq!(in_scale.octave, 4);
    assert_eq!(in_scale.accidental_semitones, 0);

    let out_of_scale = map_note_to_degree(61, 0, ScaleMode::Major)?;
    assert!(!out_of_scale.in_scale);
    assert_eq!(out_of_scale.pitch_class, 1);

    let note_c5 = degree_to_midi_note(0, ScaleMode::Major, 4, 7)?;
    assert_eq!(note_c5, 72);
    let note_b3 = degree_to_midi_note(0, ScaleMode::Major, 4, -1)?;
    assert_eq!(note_b3, 59);
    Ok(())
}

#[test]
fn custom_scale_mask_validation_and_labels() -> Result<(), ScaleSnapError> {
    let empty_err = ScaleMode::Custom(0).relative_intervals();
    assert_eq!(empty_err, Err(ScaleSnapError::EmptyScaleMask));

    let overflow_err = ScaleMode::Custom(0x1000).relative_intervals();
    assert_eq!(
        overflow_err,
        Err(ScaleSnapError::InvalidScaleMask { mask: 0x1000 })
    );

    let mask = ScaleMode::Major.pitch_class_mask(0)?;
    assert_eq!(mask, 0b1010_1011_0101);
    assert_eq!(ScaleMode::Major.degree_count()?, 7);
    assert_eq!(ScaleMode::Major.label_zh(), "自然大调");
    assert_eq!(ScaleMode::Dorian.label_zh(), "多利亚调式");
    Ok(())
}

#[test]
fn build_lookup_table_covers_twelve_pitch_classes() -> Result<(), ScaleSnapError> {
    let table = build_degree_lookup_table(0, ScaleMode::Major)?;
    assert_eq!(table.len(), 12);
    assert_eq!(table.get(&0), Some(&0));
    assert_eq!(table.get(&2), Some(&1));
    assert_eq!(table.get(&4), Some(&2));
    assert_eq!(table.get(&11), Some(&6));
    Ok(())
}

#[test]
fn semitone_wrap_policies_behave_deterministically() -> Result<(), ScaleSnapError> {
    assert_eq!(
        apply_semitone_wrap(50, SemitoneWrapPolicy::Clamp, 60, 72)?,
        (60, true)
    );
    assert_eq!(
        apply_semitone_wrap(50, SemitoneWrapPolicy::FoldOctave, 60, 72)?,
        (62, true)
    );
    assert_eq!(
        apply_semitone_wrap(74, SemitoneWrapPolicy::Reflect, 60, 72)?,
        (70, true)
    );
    assert_eq!(
        apply_semitone_wrap(66, SemitoneWrapPolicy::NearestInRange, 60, 72)?,
        (66, false)
    );
    Ok(())
}

#[test]
fn degree_transpose_wraps_cleanly() -> Result<(), ScaleSnapError> {
    let up = transpose_by_degree(
        60,
        0,
        ScaleMode::Major,
        2,
        SemitoneWrapPolicy::Clamp,
        48,
        84,
    )?;
    assert_eq!(up, 64);

    let folded = transpose_by_degree(
        71,
        0,
        ScaleMode::Major,
        1,
        SemitoneWrapPolicy::FoldOctave,
        60,
        71,
    )?;
    assert_eq!(folded, 60);
    Ok(())
}

#[test]
fn chord_avoidance_detects_minor_second_and_shifts() -> Result<(), ScaleSnapError> {
    let c_major_chord = notes_to_pitch_class_mask(&[60, 64, 67])?;
    let policy = ChordAvoidPolicy {
        enabled: true,
        avoid_minor_second: true,
        avoid_major_seventh: true,
        prefer_chord_tones: false,
        max_avoid_shift: 2,
    };

    let eval_f = evaluate_chord_avoidance(65, c_major_chord, &policy)?;
    assert!(eval_f.clashes_with_chord);
    assert_eq!(eval_f.clash_interval, Some(1));

    let eval_e = evaluate_chord_avoidance(64, c_major_chord, &policy)?;
    assert!(!eval_e.clashes_with_chord);
    assert!(eval_e.is_chord_tone);

    let cfg = ScaleSnapConfig {
        root_pc: 0,
        mode: ScaleMode::Major,
        wrap_policy: SemitoneWrapPolicy::FoldOctave,
        tie_breaker: TieBreaker::PreferLower,
        min_note: 48,
        max_note: 84,
        avoid_policy: policy,
    };
    let decision = snap_note_to_scale(65, &cfg, SnapDirection::Nearest, Some(c_major_chord))?;
    assert!(decision.avoided_clash);
    assert_eq!(decision.snapped_note, 64);
    assert_eq!(decision.shift_semitones, -1);
    Ok(())
}

#[test]
fn snap_direction_and_tie_breaker_work() -> Result<(), ScaleSnapError> {
    let cfg_low = ScaleSnapConfig {
        root_pc: 0,
        mode: ScaleMode::Major,
        wrap_policy: SemitoneWrapPolicy::Clamp,
        tie_breaker: TieBreaker::PreferLower,
        min_note: 48,
        max_note: 84,
        avoid_policy: ChordAvoidPolicy::default(),
    };
    let d_low = snap_note_to_scale(61, &cfg_low, SnapDirection::Nearest, None)?;
    assert_eq!(d_low.snapped_note, 60);

    let cfg_high = ScaleSnapConfig {
        tie_breaker: TieBreaker::PreferHigher,
        ..cfg_low
    };
    let d_high = snap_note_to_scale(61, &cfg_high, SnapDirection::Nearest, None)?;
    assert_eq!(d_high.snapped_note, 62);

    let d_up = snap_note_to_scale(61, &cfg_low, SnapDirection::Up, None)?;
    assert_eq!(d_up.snapped_note, 62);

    let d_down = snap_note_to_scale(61, &cfg_low, SnapDirection::Down, None)?;
    assert_eq!(d_down.snapped_note, 60);
    Ok(())
}

#[test]
fn segment_validation_and_batch_quantize() -> Result<(), ScaleSnapError> {
    let c_maj_mask = notes_to_pitch_class_mask(&[60, 64, 67])?;
    let g_dom_mask = notes_to_pitch_class_mask(&[67, 71, 74, 77])?;
    let segments = [
        ChordScaleSegment {
            start_tick: 0,
            end_tick: 960,
            root_pc: 0,
            mode: ScaleMode::Major,
            chord_mask: c_maj_mask,
            bass_pc: 0,
        },
        ChordScaleSegment {
            start_tick: 960,
            end_tick: 1920,
            root_pc: 7,
            mode: ScaleMode::Mixolydian,
            chord_mask: g_dom_mask,
            bass_pc: 7,
        },
    ];

    validate_segments(&segments)?;
    assert_eq!(
        lookup_segment_at_tick(&segments, 0).map(|s| s.root_pc),
        Some(0)
    );
    assert_eq!(
        lookup_segment_at_tick(&segments, 960).map(|s| s.root_pc),
        Some(7)
    );
    assert!(lookup_segment_at_tick(&segments, 2400).is_none());

    let notes = [
        NoteEventSpec {
            note_id: 1,
            start_tick: 120,
            midi_note: 65,
            preserve_sustained: false,
        },
        NoteEventSpec {
            note_id: 2,
            start_tick: 1000,
            midi_note: 67,
            preserve_sustained: true,
        },
        NoteEventSpec {
            note_id: 3,
            start_tick: 2500,
            midi_note: 61,
            preserve_sustained: false,
        },
    ];
    let avoid = ChordAvoidPolicy {
        enabled: true,
        ..ChordAvoidPolicy::default()
    };
    let report = quantize_notes_against_segments(
        &notes,
        &segments,
        SemitoneWrapPolicy::FoldOctave,
        TieBreaker::PreferLower,
        SnapDirection::Nearest,
        &avoid,
        48,
        84,
    )?;
    assert_eq!(report.decisions.len(), 3);
    assert_eq!(report.avoided_count, 1);
    assert_eq!(report.moved_count, 1);
    assert_eq!(report.untouched_count, 2);
    assert_eq!(report.decisions.get(&1).map(|d| d.snapped_note), Some(64));
    assert_eq!(report.decisions.get(&2).map(|d| d.snapped_note), Some(67));
    assert_eq!(report.decisions.get(&3).map(|d| d.snapped_note), Some(61));
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = ScaleSnapError::InvalidMidiNote { note: 200 };
    assert!(err.to_string().contains("MIDI 音高超出合法范围"));
    let err_seg = ScaleSnapError::UnsortedSegments { index: 1 };
    assert!(err_seg.to_string().contains("未按时间升序排列"));
}

#[test]
fn invalid_inputs_return_explicit_errors() {
    assert_eq!(
        map_note_to_degree(128, 0, ScaleMode::Major),
        Err(ScaleSnapError::InvalidMidiNote { note: 128 })
    );
    assert_eq!(
        map_note_to_degree(60, 12, ScaleMode::Major),
        Err(ScaleSnapError::InvalidPitchClass { pitch_class: 12 })
    );
    assert_eq!(
        apply_semitone_wrap(60, SemitoneWrapPolicy::Clamp, 72, 60),
        Err(ScaleSnapError::InvalidNoteRange {
            min_note: 72,
            max_note: 60
        })
    );
}
