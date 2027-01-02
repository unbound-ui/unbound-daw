use super::*;

#[test]
fn test_parse_core_jazz_and_pop_qualities() -> Result<(), String> {
    let cases = [
        ("Cmaj7", ChordQuality::MajorSeventh, &[0u8, 4, 7, 11][..]),
        ("Dm7", ChordQuality::MinorSeventh, &[2u8, 5, 9, 0][..]),
        ("Bm7b5", ChordQuality::HalfDiminished, &[11u8, 2, 5, 9][..]),
        ("F#ø7", ChordQuality::HalfDiminished, &[6u8, 9, 0, 4][..]),
        (
            "Gdim7",
            ChordQuality::DiminishedSeventh,
            &[7u8, 10, 1, 4][..],
        ),
        ("Eaug", ChordQuality::Augmented, &[4u8, 8, 0][..]),
        ("Asus2", ChordQuality::SuspendedSecond, &[9u8, 11, 4][..]),
        ("Dsus4", ChordQuality::SuspendedFourth, &[2u8, 7, 9][..]),
        (
            "G7sus4",
            ChordQuality::SeventhSuspendedFourth,
            &[7u8, 0, 2, 5][..],
        ),
        (
            "C7alt",
            ChordQuality::AlteredDominant,
            &[0u8, 4, 10, 1, 3, 6, 8][..],
        ),
        (
            "Fm(maj7)",
            ChordQuality::MinorMajorSeventh,
            &[5u8, 8, 0, 4][..],
        ),
        ("Eb6/9", ChordQuality::SixNine, &[3u8, 7, 10, 0, 5][..]),
        ("A5", ChordQuality::PowerFifth, &[9u8, 4][..]),
        ("Cm6", ChordQuality::MinorSixth, &[0u8, 3, 7, 9][..]),
        (
            "G+Δ7",
            ChordQuality::AugmentedMajorSeventh,
            &[7u8, 11, 3, 6][..],
        ),
    ];

    for (symbol, want_quality, want_pcs) in cases {
        let ast = parse_chord_symbol(symbol).map_err(|e| e.to_string())?;
        assert!(!ast.no_chord);
        let Some(voicing) = &ast.primary else {
            return Err("缺少主和弦结构".to_string());
        };
        assert_eq!(voicing.quality, want_quality);
        let pcs = ast.pitch_classes();
        for pc in want_pcs {
            assert!(pcs.contains(pc));
        }
    }
    Ok(())
}

#[test]
fn test_parse_altered_extensions_and_add_omit() -> Result<(), String> {
    let ast = parse_chord_symbol("G7(#9,b13)").map_err(|e| e.to_string())?;
    let Some(v) = &ast.primary else {
        return Err("主和弦解析为空".to_string());
    };
    assert_eq!(v.root, PitchClassSpell::natural(PitchLetter::G));
    assert_eq!(v.quality, ChordQuality::Dominant);
    assert_eq!(
        v.alterations,
        vec![AlterationKind::SharpNinth, AlterationKind::FlatThirteenth]
    );
    let pcs = ast.pitch_classes();
    for pc in [7u8, 11, 5, 10, 3] {
        assert!(pcs.contains(&pc));
    }

    let add_omit = parse_chord_symbol("Cadd9(no5)").map_err(|e| e.to_string())?;
    let add_pcs = add_omit.pitch_classes();
    assert!(add_pcs.contains(&0));
    assert!(add_pcs.contains(&4));
    assert!(add_pcs.contains(&2));
    assert!(!add_pcs.contains(&7));

    let unicode_alt = parse_chord_symbol("B♭13♯11").map_err(|e| e.to_string())?;
    let Some(uv) = &unicode_alt.primary else {
        return Err("缺少主和弦".to_string());
    };
    assert_eq!(uv.extension, Some(ExtensionDegree::Thirteenth));
    assert_eq!(uv.alterations, vec![AlterationKind::SharpEleventh]);
    Ok(())
}

#[test]
fn test_parse_slash_bass_and_polychord() -> Result<(), String> {
    let slash = parse_chord_symbol("Cmaj9/E").map_err(|e| e.to_string())?;
    assert_eq!(
        slash.lower,
        BassOrPolychord::SlashBass(PitchClassSpell::natural(PitchLetter::E))
    );
    assert!(!slash.has_redundant_slash_bass());

    let six_nine_slash = parse_chord_symbol("C6/9/G").map_err(|e| e.to_string())?;
    assert_eq!(
        six_nine_slash.lower,
        BassOrPolychord::SlashBass(PitchClassSpell::natural(PitchLetter::G))
    );

    let redundant = parse_chord_symbol("C#m7/Db").map_err(|e| e.to_string())?;
    assert!(redundant.has_redundant_slash_bass());

    let poly = parse_chord_symbol("D|Cmaj7").map_err(|e| e.to_string())?;
    match &poly.lower {
        BassOrPolychord::Polychord(low) => {
            assert_eq!(low.root, PitchClassSpell::natural(PitchLetter::C));
            assert_eq!(low.quality, ChordQuality::MajorSeventh);
        }
        _ => return Err("多和弦解析失败".to_string()),
    }
    let pcs = poly.pitch_classes();
    for pc in [2u8, 6, 9, 0, 11] {
        assert!(pcs.contains(&pc));
    }

    let nc = parse_chord_symbol("N.C.").map_err(|e| e.to_string())?;
    assert!(nc.no_chord);
    assert!(nc.pitch_classes().is_empty());
    assert_eq!(nc.format_text(true, true), "N.C.");
    Ok(())
}

#[test]
fn test_parse_errors_are_simplified_chinese() {
    let bad_inputs = [
        "",
        "Hmaj7",
        "C7(#9",
        "Cmaj7/",
        "D|Cmaj7|G7",
        "Csus4add4",
        "G7(#9,#9)",
        "Cxyz",
        "Dm7/Z",
    ];
    for raw in bad_inputs {
        let res = parse_chord_symbol(raw);
        assert!(res.is_err());
        if let Err(err) = res {
            let msg = err.to_string();
            assert!(!msg.is_empty());
            assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
        }
    }
    let bad_key = KeySignatureContext::new(9, KeyMode::Major);
    assert!(bad_key.is_err());
    if let Err(err) = bad_key {
        assert!(err.to_string().contains("调号五度圈升降数"));
    }
}

#[test]
fn test_enharmonic_spelling_adapts_to_key_signature() -> Result<(), String> {
    let eb_major = KeySignatureContext::new(-3, KeyMode::Major).map_err(|e| e.to_string())?;
    let a_major = KeySignatureContext::new(3, KeyMode::Major).map_err(|e| e.to_string())?;

    assert_eq!(
        spell_pitch_for_key(10, eb_major, EnharmonicPolicy::AutoKeySignature),
        PitchClassSpell::new(PitchLetter::B, Accidental::Flat)
    );
    assert_eq!(
        spell_pitch_for_key(8, eb_major, EnharmonicPolicy::AutoKeySignature),
        PitchClassSpell::new(PitchLetter::A, Accidental::Flat)
    );
    assert_eq!(
        spell_pitch_for_key(1, a_major, EnharmonicPolicy::AutoKeySignature),
        PitchClassSpell::new(PitchLetter::C, Accidental::Sharp)
    );
    assert_eq!(
        spell_pitch_for_key(6, a_major, EnharmonicPolicy::AutoKeySignature),
        PitchClassSpell::new(PitchLetter::F, Accidental::Sharp)
    );
    assert_eq!(
        spell_pitch_for_key(10, eb_major, EnharmonicPolicy::PreferSharps),
        PitchClassSpell::new(PitchLetter::A, Accidental::Sharp)
    );
    assert_eq!(
        spell_pitch_for_key(1, a_major, EnharmonicPolicy::PreferFlats),
        PitchClassSpell::new(PitchLetter::D, Accidental::Flat)
    );
    Ok(())
}

#[test]
fn test_transpose_chord_and_slash_bass_with_key_context() -> Result<(), String> {
    let chord = parse_chord_symbol("Cmaj7/E").map_err(|e| e.to_string())?;
    let bb_major = KeySignatureContext::new(-2, KeyMode::Major).map_err(|e| e.to_string())?;
    let transposed = transpose_chord_symbol(
        &chord,
        TransposeInterval::chromatic(-2),
        bb_major,
        EnharmonicPolicy::AutoKeySignature,
        false,
    );
    assert_eq!(transposed.format_text(false, false), "Bbmaj7/D");

    let e_major = KeySignatureContext::new(4, KeyMode::Major).map_err(|e| e.to_string())?;
    let sharp_t = transpose_chord_symbol(
        &chord,
        TransposeInterval::diatonic(4, 2),
        e_major,
        EnharmonicPolicy::StrictDiatonicInterval,
        false,
    );
    assert_eq!(sharp_t.format_text(false, false), "Emaj7/G#");

    let bb_inst = transpose_chord_symbol(
        &parse_chord_symbol("Bbmaj7/D").map_err(|e| e.to_string())?,
        TransposeInterval::concert_to_bb_instrument(),
        KeySignatureContext::c_major(),
        EnharmonicPolicy::StrictDiatonicInterval,
        false,
    );
    assert_eq!(bb_inst.format_text(false, false), "Cmaj7/E");

    let red = parse_chord_symbol("C#m7/Db").map_err(|e| e.to_string())?;
    let collapsed = transpose_chord_symbol(
        &red,
        TransposeInterval::chromatic(2),
        bb_major,
        EnharmonicPolicy::AutoKeySignature,
        true,
    );
    assert_eq!(collapsed.lower, BassOrPolychord::None);
    assert_eq!(collapsed.format_text(false, false), "Ebm7");
    Ok(())
}

#[test]
fn test_transpose_polychord_updates_both_layers() -> Result<(), String> {
    let poly = parse_chord_symbol("D|Cmaj7").map_err(|e| e.to_string())?;
    let f_major = KeySignatureContext::new(-1, KeyMode::Major).map_err(|e| e.to_string())?;
    let shifted = transpose_chord_symbol(
        &poly,
        TransposeInterval::chromatic(5),
        f_major,
        EnharmonicPolicy::AutoKeySignature,
        false,
    );
    assert_eq!(shifted.format_text(false, false), "G|Fmaj7");

    let eb_inst = transpose_chord_symbol(
        &poly,
        TransposeInterval::concert_to_eb_instrument(),
        KeySignatureContext::new(3, KeyMode::Major).map_err(|e| e.to_string())?,
        EnharmonicPolicy::AutoKeySignature,
        false,
    );
    assert_eq!(eb_inst.format_text(false, false), "B|Amaj7");
    Ok(())
}

#[test]
fn test_engrave_superscript_and_stacked_alterations() -> Result<(), String> {
    let ast = parse_chord_symbol("G7(#9,b13)").map_err(|e| e.to_string())?;
    let style = ChordSymbolStyleProfile::jazz_lead_sheet();
    let box_out = engrave_chord_symbol(&ast, &style, 1.0).map_err(|e| e.to_string())?;

    let sup_runs: Vec<&GlyphRun> = box_out
        .runs
        .iter()
        .filter(|r| r.role == GlyphRunRole::SuperscriptExtension)
        .collect();
    let alt_runs: Vec<&GlyphRun> = box_out
        .runs
        .iter()
        .filter(|r| r.role == GlyphRunRole::StackedAlteration)
        .collect();
    assert_eq!(sup_runs.len(), 1);
    assert_eq!(alt_runs.len(), 2);
    assert!(sup_runs[0].baseline_y_sp > 0.0);
    assert!(alt_runs[0].baseline_y_sp > alt_runs[1].baseline_y_sp);
    assert!(box_out.bounds.width() > 2.0);
    Ok(())
}

#[test]
fn test_engrave_slash_bass_modes_no_overlap_with_root() -> Result<(), String> {
    let ast = parse_chord_symbol("Abmaj9#11/Gb").map_err(|e| e.to_string())?;
    let modes = [
        SlashBassLayoutMode::InlineDiagonal,
        SlashBassLayoutMode::DiagonalSubscript,
        SlashBassLayoutMode::StackedCompact,
    ];
    for mode in modes {
        let mut style = ChordSymbolStyleProfile::jazz_lead_sheet();
        style.slash_mode = mode;
        let engraved = engrave_chord_symbol(&ast, &style, 1.0).map_err(|e| e.to_string())?;
        let slash = engraved
            .runs
            .iter()
            .find(|r| r.role == GlyphRunRole::SlashStroke);
        let bass = engraved
            .runs
            .iter()
            .find(|r| r.role == GlyphRunRole::SlashBassLetter);
        let (Some(s_run), Some(b_run)) = (slash, bass) else {
            return Err("斜杠或低音字形缺失".to_string());
        };
        assert!(b_run.bounds.min_x > s_run.bounds.max_x);
        if mode != SlashBassLayoutMode::InlineDiagonal {
            assert!(b_run.baseline_y_sp < 0.0);
        }
    }
    Ok(())
}

#[test]
fn test_engrave_polychord_horizontal_rule_clearance() -> Result<(), String> {
    let ast = parse_chord_symbol("F#maj7|Cm7b5").map_err(|e| e.to_string())?;
    let style = ChordSymbolStyleProfile::jazz_lead_sheet();
    let engraved = engrave_chord_symbol(&ast, &style, 1.0).map_err(|e| e.to_string())?;
    let Some(rule) = &engraved.polychord_rule else {
        return Err("多和弦缺少水平横线".to_string());
    };
    let rule_bounds = rule.bounds();

    for run in &engraved.runs {
        if matches!(
            run.role,
            GlyphRunRole::RootLetter
                | GlyphRunRole::RootAccidental
                | GlyphRunRole::QualityCore
                | GlyphRunRole::SuperscriptExtension
                | GlyphRunRole::StackedAlteration
        ) {
            assert!(
                run.bounds.min_y >= rule_bounds.max_y + style.polychord_rule.upper_gap_sp - 1e-6
            );
        } else if matches!(
            run.role,
            GlyphRunRole::PolychordLowerRoot | GlyphRunRole::PolychordLowerDetail
        ) {
            assert!(
                run.bounds.max_y <= rule_bounds.min_y - style.polychord_rule.lower_gap_sp + 1e-6
            );
        }
    }
    assert!(rule.end_x_sp - rule.start_x_sp > 2.0 * style.polychord_rule.overhang_sp);
    Ok(())
}

#[test]
fn test_system_baseline_alignment_and_collision_resolution() -> Result<(), String> {
    let style = ChordSymbolStyleProfile::jazz_lead_sheet();
    let anchors = vec![
        MeasureChordAnchor {
            measure_index: 1,
            beat_position: 1.0,
            anchor_x_sp: 2.0,
            staff_top_clearance_sp: 4.0,
            chord: parse_chord_symbol("Dm9").map_err(|e| e.to_string())?,
        },
        MeasureChordAnchor {
            measure_index: 1,
            beat_position: 2.0,
            anchor_x_sp: 3.0,
            staff_top_clearance_sp: 4.5,
            chord: parse_chord_symbol("G7(#9,b13)/F").map_err(|e| e.to_string())?,
        },
        MeasureChordAnchor {
            measure_index: 2,
            beat_position: 1.0,
            anchor_x_sp: 18.0,
            staff_top_clearance_sp: 9.5,
            chord: parse_chord_symbol("Cmaj9#11").map_err(|e| e.to_string())?,
        },
    ];

    let layout = solve_system_chord_line(&anchors, 40.0, 4.0, &style).map_err(|e| e.to_string())?;
    assert_eq!(layout.placed_chords.len(), 3);
    assert!(!layout.audit.has_any_overlap);
    assert!(layout.audit.shifted_count >= 1);
    assert!(layout.audit.compressed_count >= 1);
    assert_eq!(layout.audit.locally_lifted_count, 1);

    let first = &layout.placed_chords[0];
    let second = &layout.placed_chords[1];
    let third = &layout.placed_chords[2];
    assert!((first.baseline_y_sp - second.baseline_y_sp).abs() < 1e-6);
    assert!(
        second.system_bounds.min_x
            >= first.system_bounds.max_x + style.min_horizontal_gap_sp - 1e-6
    );
    assert!(third.baseline_y_sp > first.baseline_y_sp);
    assert!(third.system_bounds.min_y >= 9.5 + style.min_staff_clearance_sp - 1e-6);
    Ok(())
}

#[test]
fn test_system_right_margin_overflow_and_redundant_slash_diagnostics() -> Result<(), String> {
    let style = ChordSymbolStyleProfile::real_book_compact();
    let anchors = vec![
        MeasureChordAnchor {
            measure_index: 1,
            beat_position: 1.0,
            anchor_x_sp: 1.0,
            staff_top_clearance_sp: 4.0,
            chord: parse_chord_symbol("C#m7/Db").map_err(|e| e.to_string())?,
        },
        MeasureChordAnchor {
            measure_index: 1,
            beat_position: 3.0,
            anchor_x_sp: 11.0,
            staff_top_clearance_sp: 4.0,
            chord: parse_chord_symbol("G13(#9,b13)/F").map_err(|e| e.to_string())?,
        },
    ];
    let layout = solve_system_chord_line(&anchors, 12.0, 4.0, &style).map_err(|e| e.to_string())?;
    assert_eq!(layout.audit.overflow_count, 1);
    assert_eq!(
        layout
            .audit
            .diagnostic_counts
            .get(&EngraveDiagnosticCode::RedundantSlashBass),
        Some(&1)
    );
    assert_eq!(
        layout
            .audit
            .diagnostic_counts
            .get(&EngraveDiagnosticCode::SystemRightMarginOverflow),
        Some(&1)
    );
    Ok(())
}

#[test]
fn test_baseline_modes_and_invalid_parameters() -> Result<(), String> {
    let mut bottom_style = ChordSymbolStyleProfile::jazz_lead_sheet();
    bottom_style.baseline_mode = BaselineAlignmentMode::BottomEdge;
    let anchors = vec![
        MeasureChordAnchor {
            measure_index: 1,
            beat_position: 1.0,
            anchor_x_sp: 1.0,
            staff_top_clearance_sp: 4.0,
            chord: parse_chord_symbol("Cmaj7").map_err(|e| e.to_string())?,
        },
        MeasureChordAnchor {
            measure_index: 1,
            beat_position: 3.0,
            anchor_x_sp: 12.0,
            staff_top_clearance_sp: 4.0,
            chord: parse_chord_symbol("D|Cmaj7").map_err(|e| e.to_string())?,
        },
    ];
    let layout =
        solve_system_chord_line(&anchors, 30.0, 4.0, &bottom_style).map_err(|e| e.to_string())?;
    assert!(
        (layout.placed_chords[0].system_bounds.min_y - layout.placed_chords[1].system_bounds.min_y)
            .abs()
            < 1e-6
    );

    let mut bad_style = ChordSymbolStyleProfile::jazz_lead_sheet();
    bad_style.root_font_sp = 0.1;
    assert!(solve_system_chord_line(&anchors, 30.0, 4.0, &bad_style).is_err());

    let bad_width = solve_system_chord_line(&anchors, -5.0, 4.0, &bottom_style);
    assert!(bad_width.is_err());
    Ok(())
}

#[test]
fn test_transpose_and_engrave_system_end_to_end() -> Result<(), String> {
    let style = ChordSymbolStyleProfile::pop_commercial();
    let anchors = vec![
        MeasureChordAnchor {
            measure_index: 1,
            beat_position: 1.0,
            anchor_x_sp: 1.0,
            staff_top_clearance_sp: 4.0,
            chord: parse_chord_symbol("C/G").map_err(|e| e.to_string())?,
        },
        MeasureChordAnchor {
            measure_index: 1,
            beat_position: 3.0,
            anchor_x_sp: 10.0,
            staff_top_clearance_sp: 4.0,
            chord: parse_chord_symbol("Fmaj7/A").map_err(|e| e.to_string())?,
        },
    ];
    let db_major = KeySignatureContext::new(-5, KeyMode::Major).map_err(|e| e.to_string())?;
    let layout = transpose_and_engrave_system(
        &anchors,
        TransposeInterval::chromatic(1),
        db_major,
        EnharmonicPolicy::AutoKeySignature,
        false,
        30.0,
        4.0,
        &style,
    )
    .map_err(|e| e.to_string())?;

    assert_eq!(layout.placed_chords[0].engraved.display_text, "Db/Ab");
    assert_eq!(layout.placed_chords[1].engraved.display_text, "Gbmaj7/Bb");
    assert!(!layout.audit.has_any_overlap);
    Ok(())
}
