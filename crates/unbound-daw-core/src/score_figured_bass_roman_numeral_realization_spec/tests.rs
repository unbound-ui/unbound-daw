use super::*;

fn pitch(
    letter: LetterName,
    accidental: Accidental,
    octave: i8,
) -> Result<SpelledPitch, FiguredBassError> {
    SpelledPitch::new(letter, accidental, octave)
}

#[test]
fn parse_shorthand_triad_and_seventh_inversions() -> Result<(), FiguredBassError> {
    let empty = parse_figured_bass("")?;
    assert_eq!(
        empty.entries.iter().map(|e| e.interval).collect::<Vec<_>>(),
        vec![5, 3]
    );
    assert!(empty.entries.iter().all(|e| e.implicit));

    let six = parse_figured_bass("6")?;
    assert_eq!(
        six.entries.iter().map(|e| e.interval).collect::<Vec<_>>(),
        vec![6, 3]
    );

    let six_four = parse_figured_bass("6/4")?;
    assert_eq!(
        six_four
            .entries
            .iter()
            .map(|e| e.interval)
            .collect::<Vec<_>>(),
        vec![6, 4]
    );

    let seven = parse_figured_bass("7")?;
    assert_eq!(
        seven.entries.iter().map(|e| e.interval).collect::<Vec<_>>(),
        vec![7, 5, 3]
    );

    let six_five = parse_figured_bass("6/5")?;
    assert_eq!(
        six_five
            .entries
            .iter()
            .map(|e| e.interval)
            .collect::<Vec<_>>(),
        vec![6, 5, 3]
    );

    let four_three = parse_figured_bass("4/3")?;
    assert_eq!(
        four_three
            .entries
            .iter()
            .map(|e| e.interval)
            .collect::<Vec<_>>(),
        vec![6, 4, 3]
    );

    let four_two = parse_figured_bass("4/2")?;
    let two_only = parse_figured_bass("2")?;
    assert_eq!(
        four_two
            .entries
            .iter()
            .map(|e| e.interval)
            .collect::<Vec<_>>(),
        vec![6, 4, 2]
    );
    assert_eq!(
        two_only
            .entries
            .iter()
            .map(|e| e.interval)
            .collect::<Vec<_>>(),
        vec![6, 4, 2]
    );
    Ok(())
}

#[test]
fn parse_standalone_accidentals_and_suspensions() -> Result<(), FiguredBassError> {
    let sharp_only = parse_figured_bass("#")?;
    assert_eq!(sharp_only.entries.len(), 2);
    assert_eq!(sharp_only.entries[0].interval, 5);
    assert_eq!(sharp_only.entries[1].interval, 3);
    assert_eq!(sharp_only.entries[1].accidental, FigureAccidental::Sharp);

    let susp = parse_figured_bass("4-3/5")?;
    assert_eq!(susp.suspensions.len(), 1);
    assert_eq!(susp.suspensions[0].from_interval, 4);
    assert_eq!(susp.suspensions[0].to_interval, 3);
    assert_eq!(
        susp.entries.iter().map(|e| e.interval).collect::<Vec<_>>(),
        vec![5, 3]
    );

    let nine_eight = parse_figured_bass("9-8/7-6")?;
    assert_eq!(nine_eight.suspensions.len(), 2);
    assert_eq!(nine_eight.suspensions[0].from_interval, 9);
    assert_eq!(nine_eight.suspensions[0].to_interval, 8);
    assert_eq!(nine_eight.suspensions[1].from_interval, 7);
    assert_eq!(nine_eight.suspensions[1].to_interval, 6);

    let aug_six = parse_figured_bass("6+/5/3_")?;
    assert!(aug_six.has_extender);
    assert_eq!(aug_six.entries[0].interval, 6);
    assert_eq!(aug_six.entries[0].accidental, FigureAccidental::Raised);
    Ok(())
}

#[test]
fn realize_pitches_respects_key_signature_and_alterations() -> Result<(), FiguredBassError> {
    let g_minor = KeySignature::new(-2, KeyMode::Minor)?;
    let bass_d = pitch(LetterName::D, Accidental::Natural, 3)?;
    let fig_sharp = parse_figured_bass("#")?;
    let chord = realize_figured_bass_pitches(&g_minor, &bass_d, &fig_sharp)?;
    let names: Vec<String> = chord
        .upper_pitches
        .iter()
        .map(|p| p.format_name())
        .collect();
    assert_eq!(names, vec![String::from("A3"), String::from("F#3")]);

    let fig_susp = parse_figured_bass("4-3")?;
    let susp_chord = realize_figured_bass_pitches(&g_minor, &bass_d, &fig_susp)?;
    assert_eq!(susp_chord.suspension_pitches.len(), 1);
    assert_eq!(susp_chord.suspension_pitches[0].0.format_name(), "G3");
    assert_eq!(susp_chord.suspension_pitches[0].1.format_name(), "F3");
    Ok(())
}

#[test]
fn roman_numeral_analysis_and_bidirectional_mapping() -> Result<(), FiguredBassError> {
    let c_major = KeySignature::new(0, KeyMode::Major)?;

    let bass_c = pitch(LetterName::C, Accidental::Natural, 3)?;
    let tonic_chord = realize_figured_bass_pitches(&c_major, &bass_c, &parse_figured_bass("")?)?;
    let rn_i = analyze_roman_numeral(&c_major, &tonic_chord)?;
    assert_eq!(rn_i.formatted, "I");

    let bass_f = pitch(LetterName::F, Accidental::Natural, 2)?;
    let ii6_chord = realize_figured_bass_pitches(&c_major, &bass_f, &parse_figured_bass("6")?)?;
    let rn_ii6 = analyze_roman_numeral(&c_major, &ii6_chord)?;
    assert_eq!(rn_ii6.formatted, "ii6");

    let bass_b = pitch(LetterName::B, Accidental::Natural, 2)?;
    let v65_chord = realize_figured_bass_pitches(&c_major, &bass_b, &parse_figured_bass("6/5")?)?;
    let rn_v65 = analyze_roman_numeral(&c_major, &v65_chord)?;
    assert_eq!(rn_v65.formatted, "V6/5");

    let c_minor = KeySignature::new(-3, KeyMode::Minor)?;
    let bass_bnat = pitch(LetterName::B, Accidental::Natural, 2)?;
    let viio7_chord =
        realize_figured_bass_pitches(&c_minor, &bass_bnat, &parse_figured_bass("7")?)?;
    let rn_viio7 = analyze_roman_numeral(&c_minor, &viio7_chord)?;
    assert_eq!(rn_viio7.formatted, "viio7");

    let n6_chord = realize_figured_bass_pitches(&c_minor, &bass_f, &parse_figured_bass("b6")?)?;
    let rn_n6 = analyze_roman_numeral(&c_minor, &n6_chord)?;
    assert_eq!(rn_n6.formatted, "N6");
    assert!(rn_n6.is_neapolitan);

    let bass_d = pitch(LetterName::D, Accidental::Natural, 3)?;
    let sec_dom_chord =
        realize_figured_bass_pitches(&c_major, &bass_d, &parse_figured_bass("7/#3")?)?;
    let rn_v7_v = analyze_roman_numeral(&c_major, &sec_dom_chord)?;
    assert_eq!(rn_v7_v.formatted, "V7/V");

    let bass_ab = pitch(LetterName::A, Accidental::Flat, 2)?;
    let ger_chord =
        realize_figured_bass_pitches(&c_minor, &bass_ab, &parse_figured_bass("6+/5/3")?)?;
    let rn_ger = analyze_roman_numeral(&c_minor, &ger_chord)?;
    assert_eq!(rn_ger.formatted, "Ger+6");

    let (rt_bass, rt_fig) = roman_numeral_to_figured_bass(&c_major, &rn_v7_v)?;
    let rt_chord = realize_figured_bass_pitches(&c_major, &rt_bass, &rt_fig)?;
    let rt_rn = analyze_roman_numeral(&c_major, &rt_chord)?;
    assert_eq!(rt_rn.formatted, "V7/V");

    let typo = compute_roman_numeral_typography(&rn_v65, 16.0, 100.0, 80.0)?;
    assert_eq!(typo.superscript_offsets.len(), 2);
    assert!(typo.total_width > 0.0);
    Ok(())
}

#[test]
fn satb_realization_produces_clean_baroque_cadence() -> Result<(), FiguredBassError> {
    let c_major = KeySignature::new(0, KeyMode::Major)?;
    let steps = vec![
        (
            pitch(LetterName::C, Accidental::Natural, 3)?,
            parse_figured_bass("")?,
        ),
        (
            pitch(LetterName::F, Accidental::Natural, 2)?,
            parse_figured_bass("6")?,
        ),
        (
            pitch(LetterName::G, Accidental::Natural, 2)?,
            parse_figured_bass("7")?,
        ),
        (
            pitch(LetterName::C, Accidental::Natural, 3)?,
            parse_figured_bass("")?,
        ),
    ];

    let result = realize_satb_progression(&c_major, &steps, &RealizationConfig::default())?;
    assert_eq!(result.voicings.len(), 4);
    assert_eq!(
        result
            .roman_numerals
            .iter()
            .map(|r| r.formatted.as_str())
            .collect::<Vec<_>>(),
        vec!["I", "ii6", "V7", "I"]
    );
    assert!(result.audit.is_clean);
    assert!(result.audit.violations.is_empty());

    for v in &result.voicings {
        assert!(v.soprano >= v.alto && v.soprano - v.alto <= 12);
        assert!(v.alto >= v.tenor && v.alto - v.tenor <= 12);
        assert!(v.tenor >= v.bass);
    }
    Ok(())
}

#[test]
fn audit_detects_parallel_fifths_octaves_crossing_and_resolutions() -> Result<(), FiguredBassError>
{
    let c_major = KeySignature::new(0, KeyMode::Major)?;
    let chord_c = realize_figured_bass_pitches(
        &c_major,
        &pitch(LetterName::C, Accidental::Natural, 3)?,
        &parse_figured_bass("")?,
    )?;
    let chord_d = realize_figured_bass_pitches(
        &c_major,
        &pitch(LetterName::D, Accidental::Natural, 3)?,
        &parse_figured_bass("")?,
    )?;
    let bad_voicings = vec![
        SatbVoicing {
            bass: 48,
            tenor: 55,
            alto: 60,
            soprano: 64,
        },
        SatbVoicing {
            bass: 50,
            tenor: 57,
            alto: 62,
            soprano: 65,
        },
    ];
    let report = audit_satb_progression(&c_major, &[chord_c, chord_d], &bad_voicings);
    assert!(!report.is_clean);
    assert!(report.violations.iter().any(|v| matches!(
        v.kind,
        CounterpointViolationKind::ParallelFifths {
            lower: VoicePart::Bass,
            upper: VoicePart::Tenor
        }
    )));
    assert!(report.violations.iter().any(|v| matches!(
        v.kind,
        CounterpointViolationKind::ParallelOctaves {
            lower: VoicePart::Bass,
            upper: VoicePart::Alto
        }
    )));

    let chord_g7 = realize_figured_bass_pitches(
        &c_major,
        &pitch(LetterName::G, Accidental::Natural, 2)?,
        &parse_figured_bass("7")?,
    )?;
    let chord_c2 = realize_figured_bass_pitches(
        &c_major,
        &pitch(LetterName::C, Accidental::Natural, 3)?,
        &parse_figured_bass("")?,
    )?;
    let unresolved = vec![
        SatbVoicing {
            bass: 43,
            tenor: 53,
            alto: 62,
            soprano: 71,
        },
        SatbVoicing {
            bass: 48,
            tenor: 64,
            alto: 60,
            soprano: 67,
        },
    ];
    let report2 = audit_satb_progression(&c_major, &[chord_g7, chord_c2], &unresolved);
    assert!(report2.violations.iter().any(|v| matches!(
        v.kind,
        CounterpointViolationKind::VoiceCrossing {
            lower: VoicePart::Tenor,
            upper: VoicePart::Alto
        }
    )));
    assert!(report2.violations.iter().any(|v| matches!(
        v.kind,
        CounterpointViolationKind::UnresolvedLeadingTone {
            voice: VoicePart::Soprano
        }
    )));
    assert!(report2.violations.iter().any(|v| matches!(
        v.kind,
        CounterpointViolationKind::UnresolvedChordalSeventh {
            voice: VoicePart::Tenor
        }
    )));
    Ok(())
}

#[test]
fn layout_metrics_stack_figures_align_accidentals_and_avoid_collision()
-> Result<(), FiguredBassError> {
    let low_bass = pitch(LetterName::C, Accidental::Natural, 2)?;
    let figured = parse_figured_bass("#6/b5/3_")?;
    let cfg = LayoutConfig::default();
    let layout = compute_figured_bass_layout(&low_bass, &figured, 120.0, Some(200.0), &cfg)?;

    assert_eq!(layout.rows.len(), 3);
    assert!(layout.rows[0].baseline_y < layout.rows[1].baseline_y);
    assert!(layout.rows[1].baseline_y < layout.rows[2].baseline_y);
    assert_eq!(layout.rows[0].accidental_x, layout.rows[1].accidental_x);
    assert!(layout.rows[0].accidental_x.is_some());
    assert!(layout.rows[2].accidental_x.is_none());

    let note_bottom = 4.0 * cfg.staff_space + 2.0 * cfg.staff_space + cfg.staff_space * 0.55;
    assert!(layout.anchor_y - cfg.figure_font_size >= note_bottom);

    assert_eq!(layout.extenders.len(), 1);
    assert!(layout.extenders[0].start_x > layout.column_x);
    assert!(layout.extenders[0].end_x < 200.0);

    let above_cfg = LayoutConfig {
        placement: PlacementSide::AboveStaff,
        ..LayoutConfig::default()
    };
    let high_bass = pitch(LetterName::C, Accidental::Natural, 4)?;
    let above_layout = compute_figured_bass_layout(&high_bass, &figured, 120.0, None, &above_cfg)?;
    assert!(above_layout.bounding_box.3 < 0.0);
    Ok(())
}

#[test]
fn boundary_errors_return_simplified_chinese_messages() {
    let bad_key = KeySignature::new(9, KeyMode::Major);
    assert!(matches!(
        bad_key,
        Err(FiguredBassError::KeySignatureOutOfRange(9))
    ));
    if let Err(err) = bad_key {
        assert!(err.to_string().contains("调号升降号数量越界"));
    }

    let bad_syntax = parse_figured_bass("6/x4");
    assert!(matches!(
        bad_syntax,
        Err(FiguredBassError::InvalidFigureSyntax(_))
    ));
    if let Err(err) = bad_syntax {
        assert!(err.to_string().contains("非法数字低音记号语法"));
    }

    let bad_interval = parse_figured_bass("15");
    assert!(matches!(
        bad_interval,
        Err(FiguredBassError::InvalidIntervalNumber(15))
    ));
    if let Err(err) = bad_interval {
        assert!(err.to_string().contains("音程数字越界"));
    }

    let bad_susp = parse_figured_bass("4-4");
    assert!(matches!(
        bad_susp,
        Err(FiguredBassError::InvalidSuspensionSyntax(_))
    ));
    if let Err(err) = bad_susp {
        assert!(err.to_string().contains("非法挂留与解决记号格式"));
    }

    if let (Ok(key), Ok(high_bass), Ok(fig)) = (
        KeySignature::new(0, KeyMode::Major),
        pitch(LetterName::C, Accidental::Natural, 5),
        parse_figured_bass(""),
    ) {
        let bad_bass = realize_figured_bass_pitches(&key, &high_bass, &fig);
        assert!(matches!(
            bad_bass,
            Err(FiguredBassError::InvalidBassPitch(72))
        ));
        if let Err(err) = bad_bass {
            assert!(err.to_string().contains("无效低音音高"));
        }

        let empty_prog = realize_satb_progression(&key, &[], &RealizationConfig::default());
        assert!(matches!(
            empty_prog,
            Err(FiguredBassError::EmptyProgression)
        ));
        if let Err(err) = empty_prog {
            assert!(err.to_string().contains("不能为空"));
        }
    }

    if let (Ok(bass), Ok(fig)) = (
        pitch(LetterName::C, Accidental::Natural, 3),
        parse_figured_bass("6"),
    ) {
        let bad_cfg = LayoutConfig {
            staff_space: -1.0,
            ..LayoutConfig::default()
        };
        let bad_layout = compute_figured_bass_layout(&bass, &fig, 10.0, None, &bad_cfg);
        assert!(matches!(
            bad_layout,
            Err(FiguredBassError::InvalidLayoutMetric(_))
        ));
        if let Err(err) = bad_layout {
            assert!(err.to_string().contains("排版度量参数无效"));
        }
    }
}

#[test]
fn audit_detects_hidden_fifths_and_augmented_second_in_minor() -> Result<(), FiguredBassError> {
    let c_minor = KeySignature::new(-3, KeyMode::Minor)?;
    let chord_iv = realize_figured_bass_pitches(
        &c_minor,
        &pitch(LetterName::F, Accidental::Natural, 2)?,
        &parse_figured_bass("")?,
    )?;
    let chord_v = realize_figured_bass_pitches(
        &c_minor,
        &pitch(LetterName::G, Accidental::Natural, 2)?,
        &parse_figured_bass("n3")?,
    )?;
    let voicings = vec![
        SatbVoicing {
            bass: 41,
            tenor: 53,
            alto: 60,
            soprano: 68,
        },
        SatbVoicing {
            bass: 43,
            tenor: 55,
            alto: 62,
            soprano: 71,
        },
    ];
    let report = audit_satb_progression(&c_minor, &[chord_iv, chord_v], &voicings);
    assert!(!report.is_clean);
    assert!(report.violations.iter().any(|v| matches!(
        v.kind,
        CounterpointViolationKind::AugmentedSecondLeap {
            voice: VoicePart::Soprano
        }
    )));

    let c_major = KeySignature::new(0, KeyMode::Major)?;
    let ch1 = realize_figured_bass_pitches(
        &c_major,
        &pitch(LetterName::C, Accidental::Natural, 3)?,
        &parse_figured_bass("")?,
    )?;
    let ch2 = realize_figured_bass_pitches(
        &c_major,
        &pitch(LetterName::G, Accidental::Natural, 3)?,
        &parse_figured_bass("")?,
    )?;
    let hidden_voicings = vec![
        SatbVoicing {
            bass: 48,
            tenor: 55,
            alto: 60,
            soprano: 64,
        },
        SatbVoicing {
            bass: 55,
            tenor: 59,
            alto: 62,
            soprano: 74,
        },
    ];
    let report_hidden = audit_satb_progression(&c_major, &[ch1, ch2], &hidden_voicings);
    assert!(
        report_hidden
            .violations
            .iter()
            .any(|v| matches!(v.kind, CounterpointViolationKind::HiddenFifths))
    );
    Ok(())
}

#[test]
fn minor_key_progression_and_neapolitan_roundtrip() -> Result<(), FiguredBassError> {
    let g_minor = KeySignature::new(-2, KeyMode::Minor)?;
    let steps = vec![
        (
            pitch(LetterName::G, Accidental::Natural, 2)?,
            parse_figured_bass("")?,
        ),
        (
            pitch(LetterName::C, Accidental::Natural, 3)?,
            parse_figured_bass("")?,
        ),
        (
            pitch(LetterName::D, Accidental::Natural, 3)?,
            parse_figured_bass("#")?,
        ),
        (
            pitch(LetterName::G, Accidental::Natural, 2)?,
            parse_figured_bass("")?,
        ),
    ];
    let res = realize_satb_progression(&g_minor, &steps, &RealizationConfig::default())?;
    assert!(res.audit.is_clean);
    assert_eq!(
        res.roman_numerals
            .iter()
            .map(|r| r.formatted.as_str())
            .collect::<Vec<_>>(),
        vec!["i", "iv", "V", "i"]
    );

    let c_minor = KeySignature::new(-3, KeyMode::Minor)?;
    let n6_chord = realize_figured_bass_pitches(
        &c_minor,
        &pitch(LetterName::F, Accidental::Natural, 2)?,
        &parse_figured_bass("b6")?,
    )?;
    let rn_n6 = analyze_roman_numeral(&c_minor, &n6_chord)?;
    let (rt_bass, rt_fig) = roman_numeral_to_figured_bass(&c_minor, &rn_n6)?;
    let rt_chord = realize_figured_bass_pitches(&c_minor, &rt_bass, &rt_fig)?;
    assert_eq!(analyze_roman_numeral(&c_minor, &rt_chord)?.formatted, "N6");
    Ok(())
}
