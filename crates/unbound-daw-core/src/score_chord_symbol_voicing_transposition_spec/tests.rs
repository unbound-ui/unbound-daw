use super::{
    Accidental, AddTone, AlterationKind, BassInversion, ChordAlignment, ChordNotationStyle,
    ChordPlacementInput, ChordQuality, ChordSeventh, ChordSixth, ChordSpecError, ChordSymbol,
    EnharmonicPreference, KeySignature, NoteLetter, NoteSpelling, ObstacleKind, OmitTone,
    StaffLayoutConfig, StaffObstacle, TensionExtension, TransposingInstrument, TranspositionConfig,
    TranspositionDirection, TranspositionInterval, audit_transposition_batch, batch_transpose,
    compute_avoidance_layout, parse_chord_symbol,
};

#[test]
fn parse_basic_triads_and_qualities() -> Result<(), String> {
    let major = parse_chord_symbol("C").map_err(|e| e.to_string())?;
    assert_eq!(major.root, NoteSpelling::natural(NoteLetter::C));
    assert_eq!(major.quality, ChordQuality::Major);
    assert_eq!(major.seventh, ChordSeventh::None);
    assert_eq!(major.quality.label_zh(), "大三和弦");

    let minor = parse_chord_symbol("Am").map_err(|e| e.to_string())?;
    assert_eq!(minor.root, NoteSpelling::natural(NoteLetter::A));
    assert_eq!(minor.quality, ChordQuality::Minor);
    assert_eq!(minor.quality.label_zh(), "小三和弦");

    let aug = parse_chord_symbol("F#aug").map_err(|e| e.to_string())?;
    assert_eq!(
        aug.root,
        NoteSpelling::new(NoteLetter::F, Accidental::Sharp)
    );
    assert_eq!(aug.quality, ChordQuality::Augmented);
    assert_eq!(aug.quality.label_zh(), "增三和弦");

    let aug_plus = parse_chord_symbol("G+").map_err(|e| e.to_string())?;
    assert_eq!(aug_plus.quality, ChordQuality::Augmented);

    let dim = parse_chord_symbol("Bdim").map_err(|e| e.to_string())?;
    assert_eq!(dim.quality, ChordQuality::Diminished);
    assert_eq!(dim.quality.label_zh(), "减三和弦");

    let sus2 = parse_chord_symbol("Dsus2").map_err(|e| e.to_string())?;
    assert_eq!(sus2.quality, ChordQuality::Suspended2);
    assert_eq!(sus2.quality.label_zh(), "挂二和弦");

    let sus4 = parse_chord_symbol("Esus4").map_err(|e| e.to_string())?;
    assert_eq!(sus4.quality, ChordQuality::Suspended4);
    assert_eq!(sus4.quality.label_zh(), "挂四和弦");

    let power = parse_chord_symbol("A5").map_err(|e| e.to_string())?;
    assert_eq!(power.quality, ChordQuality::Power5);
    assert_eq!(power.quality.label_zh(), "强力五度");
    Ok(())
}

#[test]
fn parse_sevenths_sixths_and_extensions() -> Result<(), String> {
    let maj9 = parse_chord_symbol("Cmaj9").map_err(|e| e.to_string())?;
    assert_eq!(maj9.seventh, ChordSeventh::Major7);
    assert_eq!(maj9.extension, Some(TensionExtension::Ninth));
    assert_eq!(maj9.voicing_pitch_classes(), vec![0, 2, 4, 7, 11]);

    let min11 = parse_chord_symbol("Dm11").map_err(|e| e.to_string())?;
    assert_eq!(min11.quality, ChordQuality::Minor);
    assert_eq!(min11.seventh, ChordSeventh::Minor7);
    assert_eq!(min11.extension, Some(TensionExtension::Eleventh));
    assert_eq!(min11.voicing_pitch_classes(), vec![0, 2, 4, 5, 7, 9]);

    let dom13 = parse_chord_symbol("G13(b9,#11)").map_err(|e| e.to_string())?;
    assert_eq!(dom13.seventh, ChordSeventh::Dominant7);
    assert_eq!(dom13.extension, Some(TensionExtension::Thirteenth));
    assert!(dom13.alterations.contains(&AlterationKind::Flat9));
    assert!(dom13.alterations.contains(&AlterationKind::Sharp11));

    let half_dim = parse_chord_symbol("F#ø7").map_err(|e| e.to_string())?;
    assert_eq!(half_dim.seventh, ChordSeventh::HalfDiminished7);
    assert!(half_dim.alterations.contains(&AlterationKind::Flat5));

    let dim7 = parse_chord_symbol("B°7").map_err(|e| e.to_string())?;
    assert_eq!(dim7.seventh, ChordSeventh::Diminished7);
    assert_eq!(dim7.voicing_pitch_classes(), vec![2, 5, 8, 11]);

    let min_maj7 = parse_chord_symbol("Cm(maj7)").map_err(|e| e.to_string())?;
    assert_eq!(min_maj7.quality, ChordQuality::Minor);
    assert_eq!(min_maj7.seventh, ChordSeventh::MinorMajor7);

    let sixth = parse_chord_symbol("Eb6").map_err(|e| e.to_string())?;
    assert_eq!(sixth.sixth, ChordSixth::Major6);
    Ok(())
}

#[test]
fn parse_add_omit_and_slash_chords() -> Result<(), String> {
    let chord = parse_chord_symbol("Cadd9(no5)/E").map_err(|e| e.to_string())?;
    assert!(chord.add_tones.contains(&AddTone::Add9));
    assert!(chord.omit_tones.contains(&OmitTone::No5));
    assert_eq!(chord.bass, Some(NoteSpelling::natural(NoteLetter::E)));
    assert_eq!(
        chord.classify_bass_inversion(),
        BassInversion::FirstInversion
    );
    assert_eq!(chord.classify_bass_inversion().label_zh(), "第一转位");
    assert_eq!(chord.voicing_pitch_classes(), vec![0, 2, 4]);

    let second = parse_chord_symbol("G/D").map_err(|e| e.to_string())?;
    assert_eq!(
        second.classify_bass_inversion(),
        BassInversion::SecondInversion
    );

    let third = parse_chord_symbol("G7/F").map_err(|e| e.to_string())?;
    assert_eq!(
        third.classify_bass_inversion(),
        BassInversion::ThirdInversion
    );

    let pedal = parse_chord_symbol("F/C").map_err(|e| e.to_string())?;
    assert_eq!(
        pedal.classify_bass_inversion(),
        BassInversion::SecondInversion
    );

    let non_chord = parse_chord_symbol("D/C#").map_err(|e| e.to_string())?;
    assert_eq!(
        non_chord.classify_bass_inversion(),
        BassInversion::NonChordBass
    );
    assert_eq!(non_chord.classify_bass_inversion().label_zh(), "外音低音");

    let root_pos = parse_chord_symbol("Am/A").map_err(|e| e.to_string())?;
    assert_eq!(
        root_pos.classify_bass_inversion(),
        BassInversion::RootPosition
    );
    Ok(())
}

#[test]
fn parse_error_messages_are_chinese() {
    let empty = parse_chord_symbol("   ");
    assert_eq!(empty, Err(ChordSpecError::EmptySymbol));
    if let Err(err) = empty {
        assert!(err.to_string().contains("不能为空"));
    }

    let dup_slash = parse_chord_symbol("C/E/G");
    assert_eq!(dup_slash, Err(ChordSpecError::DuplicateSlashSeparator));
    if let Err(err) = dup_slash {
        assert!(err.to_string().contains("多个斜杠"));
    }

    let bad_root = parse_chord_symbol("Hmaj7");
    assert_eq!(bad_root, Err(ChordSpecError::InvalidRootLetter('H')));
    if let Err(err) = bad_root {
        assert!(err.to_string().contains("无效的根音"));
    }

    let bad_bass = parse_chord_symbol("C/Z");
    assert!(bad_bass.is_err());

    let bad_mod = parse_chord_symbol("C(add99)");
    assert!(bad_mod.is_err());

    let bad_key = KeySignature::new(9, false);
    assert_eq!(bad_key, Err(ChordSpecError::InvalidKeyFifths(9)));
    if let Err(err) = bad_key {
        assert!(err.to_string().contains("调号"));
    }
}

#[test]
fn format_styles_roundtrip_and_unicode() -> Result<(), String> {
    let chord = parse_chord_symbol("Bb7b9#11/Ab").map_err(|e| e.to_string())?;
    let compact = chord.format_with_style(ChordNotationStyle::CompactLeadSheet);
    assert_eq!(compact, "Bb7b9#11/Ab");

    let jazz = chord.format_with_style(ChordNotationStyle::JazzAscii);
    assert_eq!(jazz, "Bb7(b9,#11)/Ab");

    let unicode = chord.format_with_style(ChordNotationStyle::UnicodeGlyph);
    assert_eq!(unicode, "B♭7♭9♯11/A♭");

    let reparsed = ChordSymbol::parse(&unicode).map_err(|e| e.to_string())?;
    assert_eq!(reparsed.root, chord.root);
    assert_eq!(reparsed.bass, chord.bass);
    assert_eq!(reparsed.alterations, chord.alterations);
    Ok(())
}

#[test]
fn transpose_bb_eb_f_instruments_and_enharmonic_simplification() -> Result<(), String> {
    let chord = parse_chord_symbol("Bbmaj7/D").map_err(|e| e.to_string())?;

    let bb_cfg = TranspositionConfig {
        instrument: TransposingInstrument::InstrumentBb,
        direction: TranspositionDirection::ConcertToWritten,
        preference: EnharmonicPreference::KeySignature,
        source_key: KeySignature::new(-2, false).map_err(|e| e.to_string())?,
        simplify_double_accidentals: true,
        simplify_rare_naturals: true,
        transpose_bass_synchronously: true,
        sync_bass_preference_with_root: true,
    };
    let bb_res = chord.transpose(&bb_cfg).map_err(|e| e.to_string())?;
    assert_eq!(bb_res.transposed.root, NoteSpelling::natural(NoteLetter::C));
    assert_eq!(
        bb_res.transposed.bass,
        Some(NoteSpelling::natural(NoteLetter::E))
    );
    assert_eq!(bb_res.target_key, KeySignature::c_major());
    assert_eq!(bb_res.inversion, BassInversion::FirstInversion);
    assert_eq!(bb_res.instrument_label, "Bb 调移调乐器");

    let eb_cfg = TranspositionConfig {
        instrument: TransposingInstrument::InstrumentEb,
        direction: TranspositionDirection::ConcertToWritten,
        preference: EnharmonicPreference::KeySignature,
        source_key: KeySignature::new(-2, false).map_err(|e| e.to_string())?,
        simplify_double_accidentals: true,
        simplify_rare_naturals: true,
        transpose_bass_synchronously: true,
        sync_bass_preference_with_root: true,
    };
    let eb_res = chord.transpose(&eb_cfg).map_err(|e| e.to_string())?;
    assert_eq!(eb_res.transposed.root, NoteSpelling::natural(NoteLetter::G));
    assert_eq!(
        eb_res.transposed.bass,
        Some(NoteSpelling::natural(NoteLetter::B))
    );
    assert_eq!(
        eb_res.target_key,
        KeySignature::new(1, false).map_err(|e| e.to_string())?
    );

    let f_cfg = TranspositionConfig {
        instrument: TransposingInstrument::InstrumentF,
        direction: TranspositionDirection::ConcertToWritten,
        preference: EnharmonicPreference::KeySignature,
        source_key: KeySignature::new(-2, false).map_err(|e| e.to_string())?,
        simplify_double_accidentals: true,
        simplify_rare_naturals: true,
        transpose_bass_synchronously: true,
        sync_bass_preference_with_root: true,
    };
    let f_res = chord.transpose(&f_cfg).map_err(|e| e.to_string())?;
    assert_eq!(f_res.transposed.root, NoteSpelling::natural(NoteLetter::F));
    assert_eq!(
        f_res.transposed.bass,
        Some(NoteSpelling::natural(NoteLetter::A))
    );
    assert_eq!(
        f_res.target_key,
        KeySignature::new(-1, false).map_err(|e| e.to_string())?
    );
    Ok(())
}

#[test]
fn simplify_double_accidentals_and_rare_naturals() -> Result<(), String> {
    let double_sharp = NoteSpelling::new(NoteLetter::F, Accidental::DoubleSharp);
    let (simplified, changed) =
        double_sharp.simplify(EnharmonicPreference::SimplifyOnly, None, true, true);
    assert!(changed);
    assert_eq!(simplified, NoteSpelling::natural(NoteLetter::G));

    let double_flat = NoteSpelling::new(NoteLetter::E, Accidental::DoubleFlat);
    let (simplified_flat, changed_flat) =
        double_flat.simplify(EnharmonicPreference::SimplifyOnly, None, true, true);
    assert!(changed_flat);
    assert_eq!(simplified_flat, NoteSpelling::natural(NoteLetter::D));

    let cb = NoteSpelling::new(NoteLetter::C, Accidental::Flat);
    assert!(cb.is_rare_natural_enharmonic());
    let (cb_fixed, cb_changed) = cb.simplify(EnharmonicPreference::Auto, None, true, true);
    assert!(cb_changed);
    assert_eq!(cb_fixed, NoteSpelling::natural(NoteLetter::B));

    let f_sharp_key = KeySignature::new(6, false).map_err(|e| e.to_string())?;
    let e_sharp = NoteSpelling::new(NoteLetter::E, Accidental::Sharp);
    let (e_sharp_fixed, e_changed) = e_sharp.simplify(
        EnharmonicPreference::KeySignature,
        Some(f_sharp_key),
        true,
        true,
    );
    assert!(e_changed);
    assert_eq!(e_sharp_fixed, NoteSpelling::natural(NoteLetter::F));

    let interval = TranspositionInterval::new(1, 2).map_err(|e| e.to_string())?;
    assert_eq!(
        interval.inverse(),
        TranspositionInterval {
            diatonic_steps: -1,
            semitones: -2
        }
    );
    Ok(())
}

#[test]
fn batch_transpose_and_audit_summary() -> Result<(), String> {
    let inputs = [
        parse_chord_symbol("Cmaj7").map_err(|e| e.to_string())?,
        parse_chord_symbol("F#m7b5/C").map_err(|e| e.to_string())?,
        parse_chord_symbol("Db9/F").map_err(|e| e.to_string())?,
    ];
    let config = TranspositionConfig {
        instrument: TransposingInstrument::InstrumentBb,
        direction: TranspositionDirection::ConcertToWritten,
        preference: EnharmonicPreference::PreferFlat,
        source_key: KeySignature::c_major(),
        simplify_double_accidentals: true,
        simplify_rare_naturals: true,
        transpose_bass_synchronously: true,
        sync_bass_preference_with_root: true,
    };
    let results = batch_transpose(&inputs, &config).map_err(|e| e.to_string())?;
    assert_eq!(results.len(), 3);
    assert_eq!(results[0].transposed.root.format_ascii(), "D");
    assert_eq!(results[1].transposed.root.format_ascii(), "Ab");
    assert_eq!(
        results[1].transposed.bass.map(|b| b.format_ascii()),
        Some("D".to_string())
    );
    assert_eq!(results[2].transposed.root.format_ascii(), "Eb");
    assert_eq!(
        results[2].transposed.bass.map(|b| b.format_ascii()),
        Some("G".to_string())
    );

    let summary = audit_transposition_batch(&results);
    assert_eq!(summary.total_chords, 3);
    assert_eq!(summary.slash_chord_count, 2);
    assert_eq!(summary.root_histogram.get("D"), Some(&1));
    assert_eq!(summary.root_histogram.get("Ab"), Some(&1));
    assert_eq!(summary.root_histogram.get("Eb"), Some(&1));
    Ok(())
}

#[test]
fn transpose_roundtrip_concert_written_concert() -> Result<(), String> {
    let original = parse_chord_symbol("Abmaj9/C").map_err(|e| e.to_string())?;
    let to_written = TranspositionConfig {
        instrument: TransposingInstrument::InstrumentEb,
        direction: TranspositionDirection::ConcertToWritten,
        preference: EnharmonicPreference::KeySignature,
        source_key: KeySignature::new(-4, false).map_err(|e| e.to_string())?,
        simplify_double_accidentals: true,
        simplify_rare_naturals: true,
        transpose_bass_synchronously: true,
        sync_bass_preference_with_root: true,
    };
    let written = original.transpose(&to_written).map_err(|e| e.to_string())?;
    assert_eq!(
        written.transposed.root,
        NoteSpelling::natural(NoteLetter::F)
    );
    assert_eq!(
        written.transposed.bass,
        Some(NoteSpelling::natural(NoteLetter::A))
    );

    let back_to_concert = TranspositionConfig {
        direction: TranspositionDirection::WrittenToConcert,
        source_key: written.target_key,
        ..to_written
    };
    let restored = written
        .transposed
        .transpose(&back_to_concert)
        .map_err(|e| e.to_string())?;
    assert!(restored.transposed.root.is_enharmonic_with(original.root));
    assert_eq!(restored.inversion, original.classify_bass_inversion());
    Ok(())
}

#[test]
fn staff_avoidance_baseline_and_system_lock() -> Result<(), String> {
    let inputs = [
        ChordPlacementInput {
            symbol_id: "c1".to_string(),
            measure_index: 1,
            system_index: 0,
            anchor_tick: 0,
            anchor_x: 20.0,
            symbol: parse_chord_symbol("Cmaj7").map_err(|e| e.to_string())?,
        },
        ChordPlacementInput {
            symbol_id: "c2".to_string(),
            measure_index: 1,
            system_index: 0,
            anchor_tick: 480,
            anchor_x: 120.0,
            symbol: parse_chord_symbol("G13/B").map_err(|e| e.to_string())?,
        },
    ];
    let obstacles = [
        StaffObstacle {
            id: "stem-high".to_string(),
            measure_index: 1,
            start_tick: 460,
            end_tick: 520,
            left_x: 112.0,
            right_x: 128.0,
            top_y: 28.0,
            kind: ObstacleKind::Stem,
        },
        StaffObstacle {
            id: "art-high".to_string(),
            measure_index: 1,
            start_tick: 470,
            end_tick: 500,
            left_x: 116.0,
            right_x: 124.0,
            top_y: 35.0,
            kind: ObstacleKind::Articulation,
        },
    ];
    let config = StaffLayoutConfig {
        staff_top_line_y: 0.0,
        staff_space_pt: 7.0,
        alignment: ChordAlignment::RootAligned,
        system_baseline_lock: true,
        ..StaffLayoutConfig::default()
    };
    let report =
        compute_avoidance_layout(&inputs, &obstacles, &config).map_err(|e| e.to_string())?;
    assert_eq!(report.placements.len(), 2);
    assert_eq!(report.total_collisions, 0);
    assert_eq!(report.total_overflows, 0);
    assert!(
        report.placements[1]
            .avoided_obstacle_ids
            .contains("stem-high")
    );
    assert!(
        report.placements[1]
            .avoided_obstacle_ids
            .contains("art-high")
    );
    assert!((report.placements[0].baseline_y - report.placements[1].baseline_y).abs() < 1e-6);
    assert!(report.placements[1].bottom_y > 35.0);
    let sys0 = report
        .system_summaries
        .get(&0)
        .ok_or_else(|| "缺少系统汇总".to_string())?;
    assert_eq!(sys0.placement_count, 2);
    assert_eq!(report.measure_counts.get(&1), Some(&2));
    Ok(())
}

#[test]
fn staff_horizontal_collision_stacks_rows_and_detects_overflow() -> Result<(), String> {
    let inputs = [
        ChordPlacementInput {
            symbol_id: "d1".to_string(),
            measure_index: 2,
            system_index: 1,
            anchor_tick: 0,
            anchor_x: 50.0,
            symbol: parse_chord_symbol("Cmaj9/E").map_err(|e| e.to_string())?,
        },
        ChordPlacementInput {
            symbol_id: "d2".to_string(),
            measure_index: 2,
            system_index: 1,
            anchor_tick: 120,
            anchor_x: 54.0,
            symbol: parse_chord_symbol("F#m7b5/C").map_err(|e| e.to_string())?,
        },
        ChordPlacementInput {
            symbol_id: "d3".to_string(),
            measure_index: 2,
            system_index: 1,
            anchor_tick: 240,
            anchor_x: 58.0,
            symbol: parse_chord_symbol("G7(b9,#11)").map_err(|e| e.to_string())?,
        },
    ];
    let config = StaffLayoutConfig {
        max_stack_rows: 2,
        system_baseline_lock: false,
        ..StaffLayoutConfig::default()
    };
    let report = compute_avoidance_layout(&inputs, &[], &config).map_err(|e| e.to_string())?;
    assert_eq!(report.placements[0].stack_row, 0);
    assert_eq!(report.placements[1].stack_row, 1);
    assert!(report.placements[1].had_horizontal_collision);
    assert!(report.placements[2].had_overflow_warning);
    assert_eq!(report.total_overflows, 1);
    assert!(report.placements[1].baseline_y > report.placements[0].baseline_y);
    Ok(())
}

#[test]
fn staff_layout_validation_rejects_invalid_geometry() {
    let mut cfg = StaffLayoutConfig::default();
    cfg.staff_space_pt = 0.0;
    assert!(compute_avoidance_layout(&[], &[], &cfg).is_err());

    let mut cfg2 = StaffLayoutConfig::default();
    cfg2.max_stack_rows = 0;
    assert!(compute_avoidance_layout(&[], &[], &cfg2).is_err());

    let bad_obs = StaffObstacle {
        id: "bad-time".to_string(),
        measure_index: 1,
        start_tick: 500,
        end_tick: 100,
        left_x: 0.0,
        right_x: 10.0,
        top_y: 10.0,
        kind: ObstacleKind::Beam,
    };
    let res = compute_avoidance_layout(&[], &[bad_obs], &StaffLayoutConfig::default());
    assert!(matches!(res, Err(ChordSpecError::InvalidTimeSpan { .. })));

    let all_letters = NoteLetter::all_letters();
    assert_eq!(all_letters.len(), 7);
}
