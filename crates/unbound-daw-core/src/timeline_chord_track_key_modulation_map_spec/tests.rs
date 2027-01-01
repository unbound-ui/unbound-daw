use super::{
    AccidentalPreference, ChordDiatonicStatus, ChordEvent, ChordInversion, ChordQuality,
    ChordTrackError, ChordTrackKeyModulationMap, InputNoteEvent, KeyModulationSegment,
    ModulationRelationship, MusicalPosition, NoteAlignmentPolicy, ScaleMode, TieBreakDirection,
    TimelineGridConfig, analyze_chord_in_key, circle_of_fifths_index,
    compute_circle_of_fifths_distance, pitch_class_name, signed_fifths_step,
};

#[test]
fn grid_config_and_bar_beat_conversion_work_and_validate() -> Result<(), String> {
    let bad_tpb = TimelineGridConfig::new(0, 4, 15360);
    assert!(matches!(
        bad_tpb,
        Err(ChordTrackError::InvalidGridConfig(_))
    ));
    let bad_bpb = TimelineGridConfig::new(480, 0, 15360);
    assert!(matches!(
        bad_bpb,
        Err(ChordTrackError::InvalidGridConfig(_))
    ));
    let bad_len = TimelineGridConfig::new(480, 4, 0);
    assert!(matches!(
        bad_len,
        Err(ChordTrackError::InvalidGridConfig(_))
    ));

    let grid = TimelineGridConfig::new(480, 4, 15360).map_err(|e| e.to_string())?;
    assert_eq!(grid.ticks_per_bar(), 1920);
    assert_eq!(
        grid.bar_beat_to_tick(1, 1, 0).map_err(|e| e.to_string())?,
        0
    );
    assert_eq!(
        grid.bar_beat_to_tick(2, 3, 120)
            .map_err(|e| e.to_string())?,
        1920 + 960 + 120
    );
    let pos = grid.tick_to_bar_beat(1920 + 960 + 120);
    assert_eq!(
        pos,
        MusicalPosition {
            bar: 2,
            beat: 3,
            sub_tick: 120
        }
    );

    assert!(matches!(
        grid.bar_beat_to_tick(0, 1, 0),
        Err(ChordTrackError::InvalidMusicalPosition(_))
    ));
    assert!(matches!(
        grid.bar_beat_to_tick(1, 5, 0),
        Err(ChordTrackError::InvalidMusicalPosition(_))
    ));
    assert!(matches!(
        grid.bar_beat_to_tick(1, 1, 480),
        Err(ChordTrackError::InvalidMusicalPosition(_))
    ));
    Ok(())
}

#[test]
fn key_segments_enforce_monotonic_non_overlapping_and_bounds() -> Result<(), String> {
    let grid = TimelineGridConfig::new(480, 4, 7680).map_err(|e| e.to_string())?;
    let mut map = ChordTrackKeyModulationMap::new(grid);
    assert_eq!(map.grid(), grid);

    map.add_key_segment_by_bars(
        1,
        MusicalPosition {
            bar: 1,
            beat: 1,
            sub_tick: 0,
        },
        MusicalPosition {
            bar: 3,
            beat: 1,
            sub_tick: 0,
        },
        0,
        ScaleMode::Major,
        AccidentalPreference::Auto,
        String::from("主部 C 大调"),
    )
    .map_err(|e| e.to_string())?;

    let overlap_err = map.add_key_segment(KeyModulationSegment {
        id: 2,
        start_tick: 1920,
        end_tick: 5760,
        tonic: 7,
        mode: ScaleMode::Major,
        accidental_preference: AccidentalPreference::Sharp,
        label: String::from("重叠调性"),
    });
    assert!(matches!(
        overlap_err,
        Err(ChordTrackError::OverlappingKeySegment { existing_id: 1, .. })
    ));

    let oob_err = map.add_key_segment(KeyModulationSegment {
        id: 3,
        start_tick: 3840,
        end_tick: 9600,
        tonic: 5,
        mode: ScaleMode::Lydian,
        accidental_preference: AccidentalPreference::Flat,
        label: String::from("越界调性"),
    });
    assert!(matches!(oob_err, Err(ChordTrackError::OutOfBounds { .. })));

    let bad_pitch = map.add_key_segment(KeyModulationSegment {
        id: 4,
        start_tick: 3840,
        end_tick: 5760,
        tonic: 12,
        mode: ScaleMode::Dorian,
        accidental_preference: AccidentalPreference::Auto,
        label: String::from("无效主音"),
    });
    assert!(matches!(
        bad_pitch,
        Err(ChordTrackError::InvalidPitchClass { value: 12 })
    ));

    let bad_range = map.add_key_segment(KeyModulationSegment {
        id: 5,
        start_tick: 4000,
        end_tick: 4000,
        tonic: 2,
        mode: ScaleMode::Phrygian,
        accidental_preference: AccidentalPreference::Auto,
        label: String::from("空区间"),
    });
    assert!(matches!(
        bad_range,
        Err(ChordTrackError::InvalidTimeRange { .. })
    ));

    let dup_id = map.add_key_segment(KeyModulationSegment {
        id: 1,
        start_tick: 3840,
        end_tick: 7680,
        tonic: 9,
        mode: ScaleMode::NaturalMinor,
        accidental_preference: AccidentalPreference::Auto,
        label: String::from("重复编号"),
    });
    assert!(matches!(
        dup_id,
        Err(ChordTrackError::DuplicateIdentifier { id: 1 })
    ));

    map.add_key_segment(KeyModulationSegment {
        id: 6,
        start_tick: 3840,
        end_tick: 7680,
        tonic: 9,
        mode: ScaleMode::NaturalMinor,
        accidental_preference: AccidentalPreference::Auto,
        label: String::from("副部 A 小调"),
    })
    .map_err(|e| e.to_string())?;

    assert_eq!(map.key_segments().len(), 2);
    let active_0 = map
        .active_key_at(0)
        .ok_or_else(|| String::from("预期 0 时刻存在调性"))?;
    assert_eq!(active_0.id, 1);
    assert_eq!(active_0.format_key_name(), "C 自然大调");
    assert!(!active_0.resolved_prefer_flat());

    let active_end = map.active_key_at(7680);
    assert!(active_end.is_none());

    let stats = map.rejection_stats();
    assert_eq!(stats.overlap_count, 1);
    assert_eq!(stats.out_of_bounds_count, 1);
    assert_eq!(stats.invalid_pitch_count, 1);
    assert_eq!(stats.invalid_range_count, 1);
    assert_eq!(stats.duplicate_id_count, 1);
    assert_eq!(stats.total_rejections(), 5);
    Ok(())
}

#[test]
fn chord_events_roman_numeral_and_borrowed_secondary_analysis() -> Result<(), String> {
    let grid = TimelineGridConfig::new(480, 4, 9600).map_err(|e| e.to_string())?;
    let mut map = ChordTrackKeyModulationMap::new(grid);

    map.add_key_segment(KeyModulationSegment {
        id: 10,
        start_tick: 0,
        end_tick: 7680,
        tonic: 0,
        mode: ScaleMode::Major,
        accidental_preference: AccidentalPreference::Flat,
        label: String::from("C 大调主段"),
    })
    .map_err(|e| e.to_string())?;

    map.add_chord_event(ChordEvent {
        id: 101,
        start_tick: 0,
        end_tick: 1920,
        root: 0,
        quality: ChordQuality::Major7,
        bass: Some(4),
    })
    .map_err(|e| e.to_string())?;

    map.add_chord_event(ChordEvent {
        id: 102,
        start_tick: 1920,
        end_tick: 3840,
        root: 2,
        quality: ChordQuality::Dominant7,
        bass: None,
    })
    .map_err(|e| e.to_string())?;

    map.add_chord_event(ChordEvent {
        id: 103,
        start_tick: 3840,
        end_tick: 5760,
        root: 5,
        quality: ChordQuality::Minor,
        bass: Some(0),
    })
    .map_err(|e| e.to_string())?;

    map.add_chord_event(ChordEvent {
        id: 104,
        start_tick: 5760,
        end_tick: 7680,
        root: 1,
        quality: ChordQuality::Augmented7,
        bass: Some(6),
    })
    .map_err(|e| e.to_string())?;

    map.add_chord_event(ChordEvent {
        id: 105,
        start_tick: 7680,
        end_tick: 9600,
        root: 7,
        quality: ChordQuality::Sus4,
        bass: None,
    })
    .map_err(|e| e.to_string())?;

    let overlap_chord = map.add_chord_event(ChordEvent {
        id: 106,
        start_tick: 1000,
        end_tick: 2000,
        root: 7,
        quality: ChordQuality::Major,
        bass: None,
    });
    assert!(matches!(
        overlap_chord,
        Err(ChordTrackError::OverlappingChordEvent {
            existing_id: 101,
            ..
        })
    ));

    let bad_bass = map.add_chord_event(ChordEvent {
        id: 107,
        start_tick: 0,
        end_tick: 100,
        root: 0,
        quality: ChordQuality::Major,
        bass: Some(15),
    });
    assert!(matches!(
        bad_bass,
        Err(ChordTrackError::InvalidPitchClass { value: 15 })
    ));

    assert_eq!(map.chord_events().len(), 5);

    let a1 = map
        .analyze_chord_at(100)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| String::from("预期 100 时刻存在和弦"))?;
    assert_eq!(a1.chord_symbol, "Cmaj7/E");
    assert_eq!(a1.roman_numeral, "Imaj7/E");
    assert_eq!(a1.status, ChordDiatonicStatus::Diatonic);
    assert_eq!(a1.inversion, ChordInversion::FirstInversion);
    assert_eq!(a1.inversion.label_zh(), "第一转位");
    assert!(!a1.is_non_diatonic());

    let a2 = map
        .analyze_chord_at(2000)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| String::from("预期 2000 时刻存在和弦"))?;
    assert_eq!(a2.chord_symbol, "D7");
    assert_eq!(a2.roman_numeral, "V7/V");
    assert_eq!(
        a2.status,
        ChordDiatonicStatus::SecondaryDominant { target_degree: 5 }
    );
    assert!(a2.is_non_diatonic());

    let a3 = map
        .analyze_chord_at(4000)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| String::from("预期 4000 时刻存在和弦"))?;
    assert_eq!(a3.chord_symbol, "Fm/C");
    assert_eq!(a3.roman_numeral, "iv/C");
    assert!(matches!(
        a3.status,
        ChordDiatonicStatus::BorrowedModal {
            source_mode: ScaleMode::NaturalMinor
        }
    ));
    assert_eq!(a3.inversion, ChordInversion::SecondInversion);

    let a4 = map
        .analyze_chord_at(6000)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| String::from("预期 6000 时刻存在和弦"))?;
    assert_eq!(a4.status, ChordDiatonicStatus::ChromaticNonDiatonic);
    assert_eq!(a4.inversion, ChordInversion::SlashNonChordBass);
    assert!(!a4.out_of_scale_tones.is_empty());

    let a5 = map.analyze_chord_at(8000);
    assert!(matches!(
        a5,
        Err(ChordTrackError::NoActiveKeyAtTick { tick: 7680 })
    ));

    let all = map.analyze_all_chords();
    assert_eq!(all.len(), 5);
    assert!(all[0].is_ok());
    assert!(all[4].is_err());

    let direct_key = map
        .active_key_at(0)
        .ok_or_else(|| String::from("预期存在调性"))?;
    let direct_chord = map
        .active_chord_at(0)
        .ok_or_else(|| String::from("预期存在和弦"))?;
    let direct_analysis = analyze_chord_in_key(direct_chord, direct_key);
    assert_eq!(direct_analysis, a1);
    Ok(())
}

#[test]
fn note_alignment_policies_and_chromatic_passing_preservation() -> Result<(), String> {
    let grid = TimelineGridConfig::new(480, 4, 7680).map_err(|e| e.to_string())?;
    let mut map = ChordTrackKeyModulationMap::new(grid);

    map.add_key_segment(KeyModulationSegment {
        id: 1,
        start_tick: 0,
        end_tick: 7680,
        tonic: 0,
        mode: ScaleMode::Major,
        accidental_preference: AccidentalPreference::Auto,
        label: String::from("C 大调"),
    })
    .map_err(|e| e.to_string())?;

    map.add_chord_event(ChordEvent {
        id: 1,
        start_tick: 0,
        end_tick: 3840,
        root: 0,
        quality: ChordQuality::Major,
        bass: None,
    })
    .map_err(|e| e.to_string())?;

    let down_snap = map
        .align_note(
            480,
            61,
            NoteAlignmentPolicy::NearestScaleTone {
                tie_break: TieBreakDirection::Down,
            },
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(down_snap.mapped_midi, 60);
    assert_eq!(down_snap.semitone_delta, -1);
    assert!(down_snap.was_modified);
    assert!(down_snap.used_scale_tone);
    assert!(down_snap.used_chord_tone);

    let up_snap = map
        .align_note(
            480,
            61,
            NoteAlignmentPolicy::NearestScaleTone {
                tie_break: TieBreakDirection::Up,
            },
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(up_snap.mapped_midi, 62);
    assert_eq!(up_snap.semitone_delta, 1);

    let chord_snap = map
        .align_note(
            480,
            62,
            NoteAlignmentPolicy::ChordTonePriority {
                max_chord_pull_semitones: 2,
                tie_break: TieBreakDirection::Down,
            },
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(chord_snap.mapped_midi, 60);
    assert!(chord_snap.used_chord_tone);

    let chord_no_pull = map
        .align_note(
            480,
            62,
            NoteAlignmentPolicy::ChordTonePriority {
                max_chord_pull_semitones: 1,
                tie_break: TieBreakDirection::Down,
            },
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(chord_no_pull.mapped_midi, 62);
    assert!(!chord_no_pull.was_modified);
    assert!(chord_no_pull.used_scale_tone);

    let melody = [
        InputNoteEvent {
            tick: 0,
            midi_note: 60,
        },
        InputNoteEvent {
            tick: 240,
            midi_note: 61,
        },
        InputNoteEvent {
            tick: 480,
            midi_note: 62,
        },
        InputNoteEvent {
            tick: 720,
            midi_note: 66,
        },
    ];
    let aligned_seq = map
        .align_note_sequence(
            &melody,
            NoteAlignmentPolicy::PreserveChromaticPassing {
                chord_tone_priority: false,
                max_chord_pull_semitones: 2,
                tie_break: TieBreakDirection::Down,
            },
        )
        .map_err(|e| e.to_string())?;
    assert_eq!(aligned_seq.len(), 4);
    assert_eq!(aligned_seq[1].mapped_midi, 61);
    assert!(aligned_seq[1].preserved_passing);
    assert!(!aligned_seq[1].was_modified);
    assert_eq!(aligned_seq[3].mapped_midi, 65);
    assert!(!aligned_seq[3].preserved_passing);
    assert!(aligned_seq[3].was_modified);

    let invalid_midi = map.align_note(
        0,
        128,
        NoteAlignmentPolicy::NearestScaleTone {
            tie_break: TieBreakDirection::Down,
        },
    );
    assert!(matches!(
        invalid_midi,
        Err(ChordTrackError::InvalidMidiNote { value: 128 })
    ));
    Ok(())
}

#[test]
fn circle_of_fifths_distance_and_modulation_transitions() -> Result<(), String> {
    assert_eq!(circle_of_fifths_index(0), 0);
    assert_eq!(circle_of_fifths_index(7), 1);
    assert_eq!(circle_of_fifths_index(5), 11);
    assert_eq!(signed_fifths_step(0, 7), 1);
    assert_eq!(signed_fifths_step(0, 5), -1);
    assert_eq!(signed_fifths_step(0, 6), 6);

    let rel = compute_circle_of_fifths_distance(0, ScaleMode::Major, 9, ScaleMode::NaturalMinor);
    assert_eq!(rel.key_signature_fifths_distance, 0);
    assert_eq!(rel.common_tone_count, 7);
    assert_eq!(rel.relationship, ModulationRelationship::Relative);
    assert_eq!(rel.relationship.label_zh(), "关系大小调转调");

    let par = compute_circle_of_fifths_distance(0, ScaleMode::Major, 0, ScaleMode::NaturalMinor);
    assert_eq!(par.tonic_fifths_distance, 0);
    assert_eq!(par.key_signature_fifths_distance, 3);
    assert_eq!(par.key_signature_signed_fifths, -3);
    assert_eq!(par.common_tone_count, 4);
    assert_eq!(par.relationship, ModulationRelationship::Parallel);

    let close = compute_circle_of_fifths_distance(0, ScaleMode::Major, 7, ScaleMode::Major);
    assert_eq!(close.key_signature_fifths_distance, 1);
    assert_eq!(close.common_tone_count, 6);
    assert_eq!(close.relationship, ModulationRelationship::CloselyRelated);

    let mediant = compute_circle_of_fifths_distance(0, ScaleMode::Major, 4, ScaleMode::Major);
    assert_eq!(mediant.key_signature_fifths_distance, 4);
    assert_eq!(
        mediant.relationship,
        ModulationRelationship::MediantOrSubmediant
    );

    let distant = compute_circle_of_fifths_distance(0, ScaleMode::Major, 6, ScaleMode::Major);
    assert_eq!(distant.key_signature_fifths_distance, 6);
    assert_eq!(distant.relationship, ModulationRelationship::Distant);

    let grid = TimelineGridConfig::new(480, 4, 7680).map_err(|e| e.to_string())?;
    let mut map = ChordTrackKeyModulationMap::new(grid);
    map.add_key_segment(KeyModulationSegment {
        id: 1,
        start_tick: 0,
        end_tick: 1920,
        tonic: 0,
        mode: ScaleMode::Major,
        accidental_preference: AccidentalPreference::Auto,
        label: String::from("段一"),
    })
    .map_err(|e| e.to_string())?;
    map.add_key_segment(KeyModulationSegment {
        id: 2,
        start_tick: 2400,
        end_tick: 5760,
        tonic: 7,
        mode: ScaleMode::Mixolydian,
        accidental_preference: AccidentalPreference::Auto,
        label: String::from("段二"),
    })
    .map_err(|e| e.to_string())?;
    map.add_key_segment(KeyModulationSegment {
        id: 3,
        start_tick: 5760,
        end_tick: 7680,
        tonic: 6,
        mode: ScaleMode::Major,
        accidental_preference: AccidentalPreference::Sharp,
        label: String::from("段三"),
    })
    .map_err(|e| e.to_string())?;

    let transitions = map.modulation_transitions();
    assert_eq!(transitions.len(), 2);
    assert_eq!(transitions[0].gap_ticks, 480);
    assert_eq!(
        transitions[0].distance.relationship,
        ModulationRelationship::Relative
    );
    assert_eq!(transitions[1].distance.key_signature_fifths_distance, 6);
    assert_eq!(
        transitions[1].distance.relationship,
        ModulationRelationship::Distant
    );
    Ok(())
}

#[test]
fn deterministic_fingerprint_and_chinese_diagnostic_report() -> Result<(), String> {
    let grid = TimelineGridConfig::new(480, 4, 7680).map_err(|e| e.to_string())?;
    let mut map_a = ChordTrackKeyModulationMap::new(grid);
    let mut map_b = ChordTrackKeyModulationMap::new(grid);

    let seg_1 = KeyModulationSegment {
        id: 1,
        start_tick: 0,
        end_tick: 3840,
        tonic: 0,
        mode: ScaleMode::Major,
        accidental_preference: AccidentalPreference::Auto,
        label: String::from("A 段"),
    };
    let seg_2 = KeyModulationSegment {
        id: 2,
        start_tick: 3840,
        end_tick: 7680,
        tonic: 5,
        mode: ScaleMode::Major,
        accidental_preference: AccidentalPreference::Auto,
        label: String::from("B 段"),
    };
    map_a
        .add_key_segment(seg_1.clone())
        .map_err(|e| e.to_string())?;
    map_a
        .add_key_segment(seg_2.clone())
        .map_err(|e| e.to_string())?;

    map_b.add_key_segment(seg_2).map_err(|e| e.to_string())?;
    map_b.add_key_segment(seg_1).map_err(|e| e.to_string())?;

    let c1 = ChordEvent {
        id: 11,
        start_tick: 0,
        end_tick: 1920,
        root: 0,
        quality: ChordQuality::Major,
        bass: None,
    };
    let c2 = ChordEvent {
        id: 12,
        start_tick: 1920,
        end_tick: 3840,
        root: 5,
        quality: ChordQuality::Minor,
        bass: None,
    };
    map_a
        .add_chord_event(c1.clone())
        .map_err(|e| e.to_string())?;
    map_a
        .add_chord_event(c2.clone())
        .map_err(|e| e.to_string())?;
    map_b.add_chord_event(c2).map_err(|e| e.to_string())?;
    map_b.add_chord_event(c1).map_err(|e| e.to_string())?;

    assert_eq!(
        map_a.snapshot_fingerprint_fnv1a64(),
        map_b.snapshot_fingerprint_fnv1a64()
    );

    let _ = map_a.add_chord_event(ChordEvent {
        id: 13,
        start_tick: 1000,
        end_tick: 2000,
        root: 7,
        quality: ChordQuality::Dominant7,
        bass: None,
    });
    assert_ne!(
        map_a.snapshot_fingerprint_fnv1a64(),
        map_b.snapshot_fingerprint_fnv1a64()
    );

    let report = map_a.diagnostic_report();
    assert_eq!(report.key_segment_count, 2);
    assert_eq!(report.modulation_count, 1);
    assert_eq!(report.chord_event_count, 2);
    assert_eq!(report.diatonic_chord_count, 1);
    assert_eq!(report.borrowed_chord_count, 1);
    assert_eq!(report.non_diatonic_chord_count, 1);
    assert_eq!(report.rejection_stats.overlap_count, 1);
    assert_eq!(report.max_fifths_distance, 1);
    assert_eq!(report.cumulative_fifths_distance, 1);
    assert_eq!(report.fingerprint, map_a.snapshot_fingerprint_fnv1a64());
    assert!(report.summary_zh.contains("调性区间 2 个"));
    assert!(report.summary_zh.contains("转调 1 次"));
    assert!(report.summary_zh.contains("离调 1"));
    assert!(report.summary_zh.contains("重叠 1"));
    Ok(())
}

#[test]
fn enum_metadata_and_error_messages_are_chinese() {
    for mode in ScaleMode::all_modes() {
        assert!(!mode.display_name_zh().is_empty());
        assert!(mode.code_id() > 0);
        assert_eq!(mode.intervals().len(), 7);
    }

    let qualities = [
        ChordQuality::Major,
        ChordQuality::Minor,
        ChordQuality::Diminished,
        ChordQuality::Augmented,
        ChordQuality::Sus2,
        ChordQuality::Sus4,
        ChordQuality::Power5,
        ChordQuality::Dominant7,
        ChordQuality::Major7,
        ChordQuality::Minor7,
        ChordQuality::HalfDiminished7,
        ChordQuality::Diminished7,
        ChordQuality::MinorMajor7,
        ChordQuality::Augmented7,
        ChordQuality::Add9,
        ChordQuality::Sixth,
        ChordQuality::MinorSixth,
    ];
    for q in qualities {
        assert!(!q.intervals().is_empty());
        assert!(q.code_id() > 0);
        let _ = q.symbol_suffix();
        let _ = q.roman_suffix();
    }

    assert_eq!(pitch_class_name(1, false), "C#");
    assert_eq!(pitch_class_name(1, true), "Db");

    let inversions = [
        ChordInversion::RootPosition,
        ChordInversion::FirstInversion,
        ChordInversion::SecondInversion,
        ChordInversion::ThirdInversion,
        ChordInversion::SlashNonChordBass,
    ];
    for inv in inversions {
        assert!(!inv.label_zh().is_empty());
    }

    let rels = [
        ModulationRelationship::Identical,
        ModulationRelationship::Relative,
        ModulationRelationship::Parallel,
        ModulationRelationship::CloselyRelated,
        ModulationRelationship::MediantOrSubmediant,
        ModulationRelationship::Distant,
    ];
    for rel in rels {
        assert!(!rel.label_zh().is_empty());
    }

    let err_samples = [
        ChordTrackError::InvalidGridConfig(String::from("参数错误")),
        ChordTrackError::InvalidMusicalPosition(String::from("拍位错误")),
        ChordTrackError::InvalidPitchClass { value: 12 },
        ChordTrackError::InvalidMidiNote { value: 128 },
        ChordTrackError::InvalidTimeRange {
            start_tick: 10,
            end_tick: 5,
        },
        ChordTrackError::OutOfBounds {
            start_tick: 0,
            end_tick: 100,
            timeline_end_tick: 50,
        },
        ChordTrackError::OverlappingKeySegment {
            existing_id: 1,
            new_start_tick: 0,
            new_end_tick: 10,
        },
        ChordTrackError::OverlappingChordEvent {
            existing_id: 2,
            new_start_tick: 0,
            new_end_tick: 10,
        },
        ChordTrackError::DuplicateIdentifier { id: 3 },
        ChordTrackError::NoActiveKeyAtTick { tick: 42 },
    ];
    for err in err_samples {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
