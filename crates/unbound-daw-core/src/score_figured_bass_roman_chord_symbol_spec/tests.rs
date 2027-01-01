use std::collections::BTreeSet;

use super::{
    Accidental, ChordAlterationKind, ChordExtensionKind, ChordSeventhKind, ChordSymbol,
    ChordTriadQuality, FigureAccidentalPosition, FiguredBassInversionKind, FiguredBassSymbol,
    HarmonicSlice, HarmonySpecError, KeyMode, KeySignature, PitchClass, PitchLetter,
    RomanInversion, RomanNumeralQuality, RomanNumeralSymbol, ValidationCode, ValidationSeverity,
    VoiceNote, validate_harmonic_progression,
};

fn must_pitch(raw: &str) -> Result<PitchClass, String> {
    PitchClass::parse(raw).map_err(|e| e.to_string())
}

fn must_figure(raw: &str) -> Result<FiguredBassSymbol, String> {
    FiguredBassSymbol::parse(raw).map_err(|e| e.to_string())
}

fn must_roman(raw: &str) -> Result<RomanNumeralSymbol, String> {
    RomanNumeralSymbol::parse(raw).map_err(|e| e.to_string())
}

fn must_chord(raw: &str) -> Result<ChordSymbol, String> {
    ChordSymbol::parse(raw).map_err(|e| e.to_string())
}

fn assert_chinese_error(err: &HarmonySpecError) {
    let text = err.to_string();
    assert!(!text.is_empty());
    assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
}

#[test]
fn pitch_class_parse_transpose_and_key_signature() -> Result<(), String> {
    let c = must_pitch("C")?;
    let f_sharp = must_pitch("F♯")?;
    let b_flat = must_pitch("B♭")?;
    let g_double_sharp = must_pitch("G##")?;
    let e_double_flat = must_pitch("Ebb")?;
    let d_nat = must_pitch("D♮")?;

    assert_eq!(c.semitone(), 0);
    assert_eq!(f_sharp.semitone(), 6);
    assert_eq!(b_flat.semitone(), 10);
    assert_eq!(g_double_sharp.semitone(), 9);
    assert_eq!(e_double_flat.semitone(), 2);
    assert_eq!(d_nat.format_canonical(), "D");
    assert!(g_double_sharp.enharmonic_eq(must_pitch("A")?));
    assert_eq!(format!("{}", f_sharp), "F#");
    assert_eq!(format!("{}", PitchLetter::G), "G");

    let a_sharp = f_sharp
        .transpose_interval(2, 4)
        .map_err(|e| e.to_string())?;
    assert_eq!(a_sharp, PitchClass::new(PitchLetter::A, Accidental::Sharp));

    let g_major = KeySignature::major(must_pitch("G")?);
    assert_eq!(g_major.mode, KeyMode::Major);
    assert_eq!(
        g_major
            .scale_degree_pitch(7, 0)
            .map_err(|e| e.to_string())?,
        PitchClass::new(PitchLetter::F, Accidental::Sharp)
    );
    assert_eq!(
        g_major.leading_tone().map_err(|e| e.to_string())?,
        PitchClass::new(PitchLetter::F, Accidental::Sharp)
    );

    let a_minor = KeySignature::minor(must_pitch("A")?);
    assert_eq!(
        a_minor
            .scale_degree_pitch(7, 0)
            .map_err(|e| e.to_string())?,
        PitchClass::natural(PitchLetter::G)
    );
    assert_eq!(
        a_minor.leading_tone().map_err(|e| e.to_string())?,
        PitchClass::new(PitchLetter::G, Accidental::Sharp)
    );

    if let Err(err) = PitchClass::parse("") {
        assert_chinese_error(&err);
    } else {
        return Err("空音名应当返回错误".to_string());
    }
    if let Err(err) = PitchClass::parse("H#") {
        assert_chinese_error(&err);
    } else {
        return Err("非法音名应当返回错误".to_string());
    }
    if let Err(err) = g_major.scale_degree_pitch(8, 0) {
        assert_chinese_error(&err);
    } else {
        return Err("越界音级应当返回错误".to_string());
    }
    if let Err(err) =
        PitchClass::new(PitchLetter::F, Accidental::DoubleSharp).transpose_interval(0, 2)
    {
        assert_chinese_error(&err);
    } else {
        return Err("超出重升范围应当返回错误".to_string());
    }
    Ok(())
}

#[test]
fn figured_bass_inversions_and_shorthand_normalization() -> Result<(), String> {
    let empty = FiguredBassSymbol::empty();
    assert_eq!(empty.inversion_kind(), FiguredBassInversionKind::RootTriad);
    assert_eq!(empty.canonical_string(), "");

    let f63 = must_figure("6/3")?;
    assert_eq!(f63.canonical_string(), "6");
    assert_eq!(
        f63.inversion_kind(),
        FiguredBassInversionKind::FirstInversionTriad
    );

    let f64 = must_figure("6 4")?;
    assert_eq!(f64.canonical_string(), "6/4");
    assert_eq!(
        f64.inversion_kind(),
        FiguredBassInversionKind::SecondInversionTriad
    );

    let f753 = must_figure("7/5/3")?;
    assert_eq!(f753.canonical_string(), "7");
    assert_eq!(f753.inversion_kind(), FiguredBassInversionKind::RootSeventh);

    let f653 = must_figure("6/5/3")?;
    assert_eq!(f653.canonical_string(), "6/5");
    assert_eq!(
        f653.inversion_kind(),
        FiguredBassInversionKind::FirstInversionSeventh
    );

    let f643 = must_figure("6/4/3")?;
    assert_eq!(f643.canonical_string(), "4/3");
    assert_eq!(
        f643.inversion_kind(),
        FiguredBassInversionKind::SecondInversionSeventh
    );

    let f642 = must_figure("6/4/2")?;
    assert_eq!(f642.canonical_string(), "4/2");
    assert_eq!(
        f642.inversion_kind(),
        FiguredBassInversionKind::ThirdInversionSeventh
    );

    Ok(())
}

#[test]
fn figured_bass_accidentals_slash_continuation_and_errors() -> Result<(), String> {
    let standalone_sharp = must_figure("#")?;
    assert_eq!(standalone_sharp.entries.len(), 1);
    assert_eq!(standalone_sharp.entries[0].interval, 3);
    assert_eq!(
        standalone_sharp.entries[0].accidental_position,
        Some(FigureAccidentalPosition::Standalone)
    );
    assert_eq!(standalone_sharp.canonical_string(), "#");

    let key_a_minor = KeySignature::minor(must_pitch("A")?);
    let realized_e_dom = standalone_sharp
        .realize_pitches(&key_a_minor, must_pitch("E")?)
        .map_err(|e| e.to_string())?;
    assert!(realized_e_dom.contains(&PitchClass::new(PitchLetter::G, Accidental::Sharp)));
    assert!(realized_e_dom.contains(&PitchClass::natural(PitchLetter::B)));

    let slashed = must_figure("6/")?;
    assert!(slashed.entries[0].slashed);
    assert_eq!(slashed.canonical_string(), "6+");
    let key_c_major = KeySignature::major(must_pitch("C")?);
    let realized_slash = slashed
        .realize_pitches(&key_c_major, must_pitch("A")?)
        .map_err(|e| e.to_string())?;
    assert!(realized_slash.contains(&PitchClass::new(PitchLetter::F, Accidental::Sharp)));

    let susp = must_figure("4-3")?;
    assert_eq!(
        susp.inversion_kind(),
        FiguredBassInversionKind::SuspensionOrExtended
    );
    assert_eq!(susp.canonical_string(), "4-3");

    let cont = must_figure("6-")?;
    assert!(cont.has_continuation_line);
    assert_eq!(cont.canonical_string(), "6-");

    let cont_only = must_figure("-")?;
    assert!(cont_only.has_continuation_line);
    assert_eq!(cont_only.canonical_string(), "-");

    let natural_third = must_figure("♮3")?;
    let key_f_major = KeySignature::major(must_pitch("F")?);
    let realized_nat = natural_third
        .realize_pitches(&key_f_major, must_pitch("G")?)
        .map_err(|e| e.to_string())?;
    assert!(realized_nat.contains(&PitchClass::natural(PitchLetter::B)));

    for bad in ["1", "14", "b6/", "#6/b6", "#6#", "4-99", "/6"] {
        match FiguredBassSymbol::parse(bad) {
            Err(err) => assert_chinese_error(&err),
            Ok(_) => return Err(format!("非法数字低音 {} 应当报错", bad)),
        }
    }
    Ok(())
}

#[test]
fn roman_numeral_diatonic_secondary_and_chromatic_chords() -> Result<(), String> {
    let c_major = KeySignature::major(must_pitch("C")?);
    let a_minor = KeySignature::minor(must_pitch("A")?);

    let v65 = must_roman("V6/5")?;
    assert_eq!(v65.quality, RomanNumeralQuality::DominantSeventh);
    assert_eq!(v65.inversion, RomanInversion::First);
    assert_eq!(v65.interval_set(), BTreeSet::from([0, 4, 7, 10]));
    assert_eq!(v65.to_figured_bass().canonical_string(), "6/5");
    assert_eq!(v65.canonical_string(), "V6/5");
    let v65_real = v65.realize_harmony(&c_major).map_err(|e| e.to_string())?;
    assert_eq!(v65_real.root, must_pitch("G")?);
    assert_eq!(v65_real.bass, must_pitch("B")?);
    assert_eq!(v65_real.pitch_class_set, BTreeSet::from([7, 11, 2, 5]));

    let sec_dom = must_roman("V7/V")?;
    assert_eq!(sec_dom.canonical_string(), "V7/V");
    let sec_real = sec_dom
        .realize_harmony(&c_major)
        .map_err(|e| e.to_string())?;
    assert_eq!(sec_real.root, must_pitch("D")?);
    assert!(sec_real.tones.contains(&must_pitch("F#")?));
    assert!(sec_real.tones.contains(&must_pitch("C")?));

    let sec_inv = must_roman("V4/2/IV")?;
    let sec_inv_real = sec_inv
        .realize_harmony(&c_major)
        .map_err(|e| e.to_string())?;
    assert_eq!(sec_inv_real.root, must_pitch("C")?);
    assert_eq!(sec_inv_real.bass, must_pitch("Bb")?);

    let sec_lt = must_roman("vii°7/ii")?;
    let sec_lt_real = sec_lt
        .realize_harmony(&c_major)
        .map_err(|e| e.to_string())?;
    assert_eq!(sec_lt_real.root, must_pitch("C#")?);
    assert_eq!(sec_lt_real.pitch_class_set, BTreeSet::from([1, 4, 7, 10]));

    let minor_lt = must_roman("viio7")?;
    let minor_lt_real = minor_lt
        .realize_harmony(&a_minor)
        .map_err(|e| e.to_string())?;
    assert_eq!(minor_lt_real.root, must_pitch("G#")?);
    assert_eq!(minor_lt_real.pitch_class_set, BTreeSet::from([8, 11, 2, 5]));

    let half_dim = must_roman("viiø7")?;
    assert_eq!(half_dim.quality, RomanNumeralQuality::HalfDiminishedSeventh);
    assert_eq!(half_dim.interval_set(), BTreeSet::from([0, 3, 6, 10]));
    assert_eq!(half_dim.canonical_string(), "viiø7");

    Ok(())
}

#[test]
fn roman_numeral_neapolitan_augmented_sixth_and_errors() -> Result<(), String> {
    let c_major = KeySignature::major(must_pitch("C")?);

    let n6 = must_roman("N6")?;
    assert_eq!(n6.quality, RomanNumeralQuality::Neapolitan);
    assert_eq!(n6.inversion, RomanInversion::First);
    let n6_real = n6.realize_harmony(&c_major).map_err(|e| e.to_string())?;
    assert_eq!(n6_real.root, must_pitch("Db")?);
    assert_eq!(n6_real.bass, must_pitch("F")?);
    assert_eq!(n6_real.pitch_class_set, BTreeSet::from([1, 5, 8]));

    let it6 = must_roman("It+6")?;
    let it6_real = it6.realize_harmony(&c_major).map_err(|e| e.to_string())?;
    assert_eq!(it6_real.bass, must_pitch("Ab")?);
    assert_eq!(it6_real.pitch_class_set, BTreeSet::from([8, 0, 6]));

    let fr6 = must_roman("Fr+6")?;
    let fr6_real = fr6.realize_harmony(&c_major).map_err(|e| e.to_string())?;
    assert_eq!(fr6_real.bass, must_pitch("Ab")?);
    assert_eq!(fr6_real.pitch_class_set, BTreeSet::from([8, 0, 2, 6]));
    assert_eq!(fr6.to_figured_bass().canonical_string(), "#6");

    let ger6 = must_roman("Ger+6")?;
    let ger6_real = ger6.realize_harmony(&c_major).map_err(|e| e.to_string())?;
    assert_eq!(ger6_real.bass, must_pitch("Ab")?);
    assert_eq!(ger6_real.pitch_class_set, BTreeSet::from([8, 0, 3, 6]));

    for bad in ["", "VIII", "V/I", "iiø", "I99", "V/"] {
        match RomanNumeralSymbol::parse(bad) {
            Err(err) => assert_chinese_error(&err),
            Ok(_) => return Err(format!("非法罗马数字 {} 应当报错", bad)),
        }
    }
    Ok(())
}

#[test]
fn chord_symbol_lossless_structure_roundtrip() -> Result<(), String> {
    let cases = [
        "C",
        "Cm",
        "Cdim7",
        "Cmaj7",
        "G7/B",
        "Dm7/G",
        "F#m7b5",
        "C6/9",
        "Bb9#11",
        "G7b9#9b13",
        "Dsus4add9",
        "E5",
        "Amaj13no5",
    ];

    for raw in cases {
        let parsed = must_chord(raw)?;
        let structure = parsed.to_structure().map_err(|e| e.to_string())?;
        let restored = structure.to_chord_symbol();
        assert_eq!(parsed, restored);
        let reparsed = must_chord(&restored.canonical_string())?;
        assert_eq!(parsed, reparsed);
    }

    let alt_chord = must_chord("G7alt")?;
    assert!(
        alt_chord
            .alterations
            .contains(&ChordAlterationKind::FlatFive)
    );
    assert!(
        alt_chord
            .alterations
            .contains(&ChordAlterationKind::SharpFive)
    );
    assert!(
        alt_chord
            .alterations
            .contains(&ChordAlterationKind::FlatNine)
    );
    assert!(
        alt_chord
            .alterations
            .contains(&ChordAlterationKind::SharpNine)
    );

    let half_dim = must_chord("Bø7")?;
    assert_eq!(half_dim.triad, ChordTriadQuality::Minor);
    assert_eq!(half_dim.seventh, ChordSeventhKind::MinorSeventh);
    assert!(
        half_dim
            .alterations
            .contains(&ChordAlterationKind::FlatFive)
    );

    let sus2 = must_chord("Csus2")?;
    assert_eq!(sus2.triad, ChordTriadQuality::Sus2);
    assert_eq!(
        sus2.to_structure()
            .map_err(|e| e.to_string())?
            .intervals_semitones,
        BTreeSet::from([0, 2, 7])
    );

    let add_test = must_chord("Cadd11")?;
    assert!(add_test.extensions.contains(&ChordExtensionKind::Add11));

    for bad in ["", "c7", "C/H", "Cxyz"] {
        match ChordSymbol::parse(bad) {
            Err(err) => assert_chinese_error(&err),
            Ok(_) => return Err(format!("非法和弦记号 {} 应当报错", bad)),
        }
    }
    Ok(())
}

#[test]
fn chord_symbol_and_roman_numeral_bidirectional_conversion() -> Result<(), String> {
    let c_major = KeySignature::major(must_pitch("C")?);

    let roman_v65 = must_roman("V6/5")?;
    let chord_from_roman =
        ChordSymbol::from_roman_numeral(&roman_v65, &c_major).map_err(|e| e.to_string())?;
    assert_eq!(chord_from_roman.canonical_string(), "G7/B");
    let roman_back = chord_from_roman
        .to_roman_numeral(&c_major)
        .map_err(|e| e.to_string())?;
    assert_eq!(roman_back, roman_v65);

    let roman_n6 = must_roman("N6")?;
    let chord_n6 =
        ChordSymbol::from_roman_numeral(&roman_n6, &c_major).map_err(|e| e.to_string())?;
    assert_eq!(chord_n6.canonical_string(), "Db/F");
    let n6_back = chord_n6
        .to_roman_numeral(&c_major)
        .map_err(|e| e.to_string())?;
    assert_eq!(n6_back, roman_n6);

    let roman_it6 = must_roman("It+6")?;
    let chord_it6 =
        ChordSymbol::from_roman_numeral(&roman_it6, &c_major).map_err(|e| e.to_string())?;
    assert!(chord_it6.omissions.contains(&5));

    let sus_for_roman = must_chord("Csus4")?;
    if let Err(err) = sus_for_roman.to_roman_numeral(&c_major) {
        assert_chinese_error(&err);
    } else {
        return Err("挂四和弦转罗马数字应报错".to_string());
    }
    Ok(())
}

#[test]
fn voice_leading_clean_cadence_passes_validation() -> Result<(), String> {
    let c_major = KeySignature::major(must_pitch("C")?);

    let clean_progression = vec![
        HarmonicSlice {
            measure: 1,
            beat_numerator: 1,
            beat_denominator: 4,
            key: c_major,
            voices_low_to_high: vec![
                VoiceNote::new(48, must_pitch("C")?),
                VoiceNote::new(55, must_pitch("G")?),
                VoiceNote::new(64, must_pitch("E")?),
                VoiceNote::new(72, must_pitch("C")?),
            ],
            figured_bass: Some(must_figure("5/3")?),
            roman_numeral: Some(must_roman("I")?),
            chord_symbol: Some(must_chord("C")?),
        },
        HarmonicSlice {
            measure: 1,
            beat_numerator: 2,
            beat_denominator: 4,
            key: c_major,
            voices_low_to_high: vec![
                VoiceNote::new(43, must_pitch("G")?),
                VoiceNote::new(55, must_pitch("G")?),
                VoiceNote::new(62, must_pitch("D")?),
                VoiceNote::new(71, must_pitch("B")?),
            ],
            figured_bass: Some(must_figure("5/3")?),
            roman_numeral: Some(must_roman("V")?),
            chord_symbol: Some(must_chord("G")?),
        },
        HarmonicSlice {
            measure: 2,
            beat_numerator: 1,
            beat_denominator: 4,
            key: c_major,
            voices_low_to_high: vec![
                VoiceNote::new(48, must_pitch("C")?),
                VoiceNote::new(55, must_pitch("G")?),
                VoiceNote::new(64, must_pitch("E")?),
                VoiceNote::new(72, must_pitch("C")?),
            ],
            figured_bass: Some(must_figure("5/3")?),
            roman_numeral: Some(must_roman("I")?),
            chord_symbol: Some(must_chord("C")?),
        },
    ];

    let clean_report = validate_harmonic_progression(&clean_progression);
    assert!(clean_report.is_valid);
    assert_eq!(clean_report.error_count, 0);
    assert_eq!(clean_report.warning_count, 0);
    assert_eq!(clean_report.info_count, 0);
    assert_eq!(clean_report.slice_count, 3);
    Ok(())
}

#[test]
fn voice_leading_detects_parallels_alignment_conflicts_and_determinism() -> Result<(), String> {
    let c_major = KeySignature::major(must_pitch("C")?);

    let flawed_progression = vec![
        HarmonicSlice {
            measure: 1,
            beat_numerator: 1,
            beat_denominator: 4,
            key: c_major,
            voices_low_to_high: vec![
                VoiceNote::new(48, must_pitch("C")?),
                VoiceNote::new(55, must_pitch("G")?),
                VoiceNote::new(60, must_pitch("C")?),
                VoiceNote::new(64, must_pitch("E")?),
            ],
            figured_bass: Some(must_figure("6-")?),
            roman_numeral: Some(must_roman("I")?),
            chord_symbol: Some(must_chord("C")?),
        },
        HarmonicSlice {
            measure: 2,
            beat_numerator: 1,
            beat_denominator: 4,
            key: c_major,
            voices_low_to_high: vec![
                VoiceNote::new(50, must_pitch("D")?),
                VoiceNote::new(57, must_pitch("A")?),
                VoiceNote::new(62, must_pitch("D")?),
                VoiceNote::new(65, must_pitch("F")?),
            ],
            figured_bass: None,
            roman_numeral: Some(must_roman("V")?),
            chord_symbol: Some(must_chord("Dm")?),
        },
    ];

    let report_a = validate_harmonic_progression(&flawed_progression);
    let report_b = validate_harmonic_progression(&flawed_progression);
    assert_eq!(report_a, report_b);
    assert!(!report_a.is_valid);
    assert!(
        report_a
            .counts_by_code
            .contains_key(&ValidationCode::ParallelFifth)
    );
    assert!(
        report_a
            .counts_by_code
            .contains_key(&ValidationCode::ParallelOctave)
    );
    assert!(
        report_a
            .counts_by_code
            .contains_key(&ValidationCode::BassChordMismatch)
    );
    assert!(
        report_a
            .counts_by_code
            .contains_key(&ValidationCode::RomanChordSymbolConflict)
    );
    assert!(
        report_a
            .counts_by_code
            .contains_key(&ValidationCode::CrossBarContinuationBroken)
    );
    assert!(
        report_a
            .counts_by_code
            .contains_key(&ValidationCode::FiguredBassPitchMismatch)
    );

    for issue in &report_a.issues {
        assert!(
            issue
                .message
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
        );
    }
    Ok(())
}

#[test]
fn voice_leading_leading_tone_outer_warning_and_inner_info() -> Result<(), String> {
    let c_major = KeySignature::major(must_pitch("C")?);

    let outer_unresolved = vec![
        HarmonicSlice {
            measure: 1,
            beat_numerator: 4,
            beat_denominator: 4,
            key: c_major,
            voices_low_to_high: vec![
                VoiceNote::new(43, must_pitch("G")?),
                VoiceNote::new(55, must_pitch("G")?),
                VoiceNote::new(62, must_pitch("D")?),
                VoiceNote::new(71, must_pitch("B")?),
            ],
            figured_bass: None,
            roman_numeral: Some(must_roman("V")?),
            chord_symbol: Some(must_chord("G")?),
        },
        HarmonicSlice {
            measure: 2,
            beat_numerator: 1,
            beat_denominator: 4,
            key: c_major,
            voices_low_to_high: vec![
                VoiceNote::new(48, must_pitch("C")?),
                VoiceNote::new(55, must_pitch("G")?),
                VoiceNote::new(64, must_pitch("E")?),
                VoiceNote::new(67, must_pitch("G")?),
            ],
            figured_bass: None,
            roman_numeral: Some(must_roman("I")?),
            chord_symbol: Some(must_chord("C")?),
        },
    ];

    let outer_report = validate_harmonic_progression(&outer_unresolved);
    assert!(outer_report.is_valid);
    assert_eq!(outer_report.warning_count, 1);
    assert_eq!(
        outer_report.issues[0].code,
        ValidationCode::UnresolvedLeadingTone
    );
    assert_eq!(outer_report.issues[0].severity, ValidationSeverity::Warning);

    let inner_unresolved = vec![
        HarmonicSlice {
            measure: 1,
            beat_numerator: 4,
            beat_denominator: 4,
            key: c_major,
            voices_low_to_high: vec![
                VoiceNote::new(43, must_pitch("G")?),
                VoiceNote::new(59, must_pitch("B")?),
                VoiceNote::new(62, must_pitch("D")?),
                VoiceNote::new(67, must_pitch("G")?),
            ],
            figured_bass: None,
            roman_numeral: Some(must_roman("V")?),
            chord_symbol: Some(must_chord("G")?),
        },
        HarmonicSlice {
            measure: 2,
            beat_numerator: 1,
            beat_denominator: 4,
            key: c_major,
            voices_low_to_high: vec![
                VoiceNote::new(48, must_pitch("C")?),
                VoiceNote::new(55, must_pitch("G")?),
                VoiceNote::new(64, must_pitch("E")?),
                VoiceNote::new(67, must_pitch("G")?),
            ],
            figured_bass: None,
            roman_numeral: Some(must_roman("I")?),
            chord_symbol: Some(must_chord("C")?),
        },
    ];

    let inner_report = validate_harmonic_progression(&inner_unresolved);
    assert!(inner_report.is_valid);
    assert_eq!(inner_report.info_count, 1);
    assert_eq!(
        inner_report.issues[0].code,
        ValidationCode::UnresolvedLeadingTone
    );
    assert_eq!(inner_report.issues[0].severity, ValidationSeverity::Info);
    Ok(())
}

#[test]
fn voice_leading_cross_bar_continuation_sustained_and_invalid_slices() -> Result<(), String> {
    let c_major = KeySignature::major(must_pitch("C")?);

    let sustained = vec![
        HarmonicSlice {
            measure: 1,
            beat_numerator: 4,
            beat_denominator: 4,
            key: c_major,
            voices_low_to_high: vec![
                VoiceNote::new(48, must_pitch("C")?),
                VoiceNote::new(55, must_pitch("G")?),
                VoiceNote::new(64, must_pitch("E")?),
            ],
            figured_bass: Some(must_figure("5/3-")?),
            roman_numeral: Some(must_roman("I")?),
            chord_symbol: Some(must_chord("C")?),
        },
        HarmonicSlice {
            measure: 2,
            beat_numerator: 1,
            beat_denominator: 4,
            key: c_major,
            voices_low_to_high: vec![
                VoiceNote::new(48, must_pitch("C")?),
                VoiceNote::new(55, must_pitch("G")?),
                VoiceNote::new(64, must_pitch("E")?),
            ],
            figured_bass: Some(must_figure("-")?),
            roman_numeral: Some(must_roman("I")?),
            chord_symbol: Some(must_chord("C")?),
        },
    ];
    let sustained_report = validate_harmonic_progression(&sustained);
    assert!(sustained_report.is_valid);
    assert_eq!(sustained_report.warning_count, 0);

    let invalid_slice = vec![HarmonicSlice {
        measure: 0,
        beat_numerator: 1,
        beat_denominator: 3,
        key: c_major,
        voices_low_to_high: vec![VoiceNote::new(60, must_pitch("C")?)],
        figured_bass: None,
        roman_numeral: None,
        chord_symbol: None,
    }];
    let invalid_report = validate_harmonic_progression(&invalid_slice);
    assert!(!invalid_report.is_valid);
    assert_eq!(
        invalid_report
            .counts_by_code
            .get(&ValidationCode::InvalidSliceStructure),
        Some(&2)
    );

    let crossed_and_mismatched = vec![HarmonicSlice {
        measure: 1,
        beat_numerator: 1,
        beat_denominator: 4,
        key: c_major,
        voices_low_to_high: vec![
            VoiceNote::new(64, must_pitch("E")?),
            VoiceNote::new(60, must_pitch("D")?),
        ],
        figured_bass: None,
        roman_numeral: None,
        chord_symbol: None,
    }];
    let cross_report = validate_harmonic_progression(&crossed_and_mismatched);
    assert!(!cross_report.is_valid);
    assert_eq!(cross_report.error_count, 1);
    assert_eq!(cross_report.warning_count, 1);
    Ok(())
}
