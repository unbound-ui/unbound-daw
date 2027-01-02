use super::*;

#[test]
fn test_major_and_minor_scales_derivation() -> Result<(), HarmonyError> {
    let d_major = KeySignature::new(2, KeyMode::Major)?;
    assert_eq!(d_major.fifths(), 2);
    assert_eq!(d_major.mode(), KeyMode::Major);
    assert_eq!(d_major.tonic().label(), "D");
    let d_scale: Vec<String> = d_major.derive_scale()?.iter().map(|p| p.label()).collect();
    assert_eq!(d_scale, vec!["D", "E", "F#", "G", "A", "B", "C#"]);

    let a_nat = KeySignature::new(0, KeyMode::NaturalMinor)?;
    let a_nat_scale: Vec<String> = a_nat.derive_scale()?.iter().map(|p| p.label()).collect();
    assert_eq!(a_nat_scale, vec!["A", "B", "C", "D", "E", "F", "G"]);

    let a_harm = KeySignature::new(0, KeyMode::HarmonicMinor)?;
    let a_harm_scale: Vec<String> = a_harm.derive_scale()?.iter().map(|p| p.label()).collect();
    assert_eq!(a_harm_scale, vec!["A", "B", "C", "D", "E", "F", "G#"]);

    let a_mel_up = KeySignature::new(0, KeyMode::MelodicMinorAscending)?;
    let a_mel_up_scale: Vec<String> = a_mel_up.derive_scale()?.iter().map(|p| p.label()).collect();
    assert_eq!(a_mel_up_scale, vec!["A", "B", "C", "D", "E", "F#", "G#"]);

    let a_mel_down = KeySignature::new(0, KeyMode::MelodicMinorDescending)?;
    let a_mel_down_scale: Vec<String> = a_mel_down
        .derive_scale()?
        .iter()
        .map(|p| p.label())
        .collect();
    assert_eq!(a_mel_down_scale, vec!["A", "B", "C", "D", "E", "F", "G"]);

    let c_minor_harm = KeySignature::new(-3, KeyMode::HarmonicMinor)?;
    let cm_scale: Vec<String> = c_minor_harm
        .derive_scale()?
        .iter()
        .map(|p| p.label())
        .collect();
    assert_eq!(cm_scale, vec!["C", "D", "Eb", "F", "G", "Ab", "B"]);

    let a_sharp_harm = KeySignature::new(7, KeyMode::HarmonicMinor)?;
    let ash_scale: Vec<String> = a_sharp_harm
        .derive_scale()?
        .iter()
        .map(|p| p.label())
        .collect();
    assert_eq!(ash_scale[6], "G##");

    Ok(())
}

#[test]
fn test_invalid_key_signature_and_error_messages() -> Result<(), HarmonyError> {
    let err_high = KeySignature::new(8, KeyMode::Major);
    assert_eq!(
        err_high,
        Err(HarmonyError::InvalidKeySignature { fifths: 8 })
    );
    if let Err(err) = err_high {
        let text = format!("{}", err);
        assert!(text.contains("非法调号升降号数量"));
    }

    let err_low = KeySignature::new(-8, KeyMode::NaturalMinor);
    assert_eq!(
        err_low,
        Err(HarmonyError::InvalidKeySignature { fifths: -8 })
    );

    let err_midi = SatbChord::new(128, 60, 55, 48);
    assert_eq!(err_midi, Err(HarmonyError::InvalidMidiNote { midi: 128 }));

    let c_major = KeySignature::new(0, KeyMode::Major)?;
    let err_empty_chord = analyze_roman_numeral(
        &c_major,
        SpelledPitch::new(PitchLetter::C, Accidental::Natural),
        &[],
    );
    assert_eq!(err_empty_chord, Err(HarmonyError::EmptyChordInput));

    let err_empty_prog = validate_satb_progression(&[]);
    assert_eq!(err_empty_prog, Err(HarmonyError::EmptyProgression));

    Ok(())
}

#[test]
fn test_figured_bass_inversions_and_accidentals() -> Result<(), HarmonyError> {
    let c_major = KeySignature::new(0, KeyMode::Major)?;

    let root_fig = parse_figured_bass("")?;
    assert_eq!(root_fig.inversion, ChordInversion::RootPosition);
    let root_realized = realize_figured_bass(
        &c_major,
        SpelledPitch::new(PitchLetter::C, Accidental::Natural),
        &root_fig,
    )?;
    assert_eq!(root_realized.pitch_classes, BTreeSet::from([0, 4, 7]));

    let first_inv = parse_figured_bass("6")?;
    assert_eq!(first_inv.inversion, ChordInversion::FirstInversion);
    let c6 = realize_figured_bass(
        &c_major,
        SpelledPitch::new(PitchLetter::E, Accidental::Natural),
        &first_inv,
    )?;
    assert_eq!(c6.pitch_classes, BTreeSet::from([0, 4, 7]));

    let second_inv = parse_figured_bass("6/4")?;
    assert_eq!(second_inv.inversion, ChordInversion::SecondInversion);
    let c64 = realize_figured_bass(
        &c_major,
        SpelledPitch::new(PitchLetter::G, Accidental::Natural),
        &second_inv,
    )?;
    assert_eq!(c64.pitch_classes, BTreeSet::from([0, 4, 7]));

    let v7 = parse_figured_bass("7")?;
    assert_eq!(v7.inversion, ChordInversion::RootPosition);
    let v65 = parse_figured_bass("6/5")?;
    assert_eq!(v65.inversion, ChordInversion::FirstInversion);
    let v43 = parse_figured_bass("4/3")?;
    assert_eq!(v43.inversion, ChordInversion::SecondInversion);
    let v42 = parse_figured_bass("4/2")?;
    assert_eq!(v42.inversion, ChordInversion::ThirdInversion);

    let g42 = realize_figured_bass(
        &c_major,
        SpelledPitch::new(PitchLetter::F, Accidental::Natural),
        &v42,
    )?;
    assert_eq!(g42.pitch_classes, BTreeSet::from([2, 5, 7, 11]));

    let a_minor = KeySignature::new(0, KeyMode::NaturalMinor)?;
    let raised_third = parse_figured_bass("#")?;
    let e_major = realize_figured_bass(
        &a_minor,
        SpelledPitch::new(PitchLetter::E, Accidental::Natural),
        &raised_third,
    )?;
    assert_eq!(e_major.pitch_classes, BTreeSet::from([4, 8, 11]));

    let bad_fig = parse_figured_bass("6/11");
    assert!(matches!(
        bad_fig,
        Err(HarmonyError::InvalidFiguredBass { .. })
    ));

    Ok(())
}

#[test]
fn test_roman_numeral_diatonic_inversions_and_seventh_chords() -> Result<(), HarmonyError> {
    let c_major = KeySignature::new(0, KeyMode::Major)?;

    let i_chord = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::C, Accidental::Natural),
        "",
    )?;
    assert_eq!(i_chord.symbol, "I");
    assert_eq!(i_chord.function, HarmonicFunction::Tonic);
    assert_eq!(i_chord.inversion, ChordInversion::RootPosition);

    let i6_chord = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::E, Accidental::Natural),
        "6",
    )?;
    assert_eq!(i6_chord.symbol, "I6");
    assert_eq!(i6_chord.inversion, ChordInversion::FirstInversion);

    let v65 = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::B, Accidental::Natural),
        "6/5",
    )?;
    assert_eq!(v65.symbol, "V6/5");
    assert_eq!(v65.quality, ChordQuality::DominantSeventh);
    assert_eq!(v65.function, HarmonicFunction::Dominant);

    let v43 = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::D, Accidental::Natural),
        "4/3",
    )?;
    assert_eq!(v43.symbol, "V4/3");

    let v42 = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::F, Accidental::Natural),
        "4/2",
    )?;
    assert_eq!(v42.symbol, "V4/2");

    Ok(())
}

#[test]
fn test_secondary_dominant_neapolitan_and_augmented_sixth() -> Result<(), HarmonyError> {
    let c_major = KeySignature::new(0, KeyMode::Major)?;

    let v_of_v = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::D, Accidental::Natural),
        "#",
    )?;
    assert_eq!(v_of_v.symbol, "V/V");
    assert_eq!(v_of_v.target_degree, Some(5));
    assert_eq!(v_of_v.function, HarmonicFunction::SecondaryDominant);

    let v7_of_v = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::D, Accidental::Natural),
        "7/#3",
    )?;
    assert_eq!(v7_of_v.symbol, "V7/V");
    assert_eq!(v7_of_v.quality, ChordQuality::DominantSeventh);
    assert_eq!(v7_of_v.target_degree, Some(5));

    let n6 = analyze_roman_numeral(
        &c_major,
        SpelledPitch::new(PitchLetter::F, Accidental::Natural),
        &[
            SpelledPitch::new(PitchLetter::F, Accidental::Natural),
            SpelledPitch::new(PitchLetter::A, Accidental::Flat),
            SpelledPitch::new(PitchLetter::D, Accidental::Flat),
        ],
    )?;
    assert_eq!(n6.symbol, "N6");
    assert_eq!(n6.inversion, ChordInversion::FirstInversion);
    assert_eq!(n6.function, HarmonicFunction::PredominantChromatic);

    let it6 = analyze_roman_numeral(
        &c_major,
        SpelledPitch::new(PitchLetter::A, Accidental::Flat),
        &[
            SpelledPitch::new(PitchLetter::A, Accidental::Flat),
            SpelledPitch::new(PitchLetter::C, Accidental::Natural),
            SpelledPitch::new(PitchLetter::F, Accidental::Sharp),
        ],
    )?;
    assert_eq!(it6.symbol, "It+6");
    assert_eq!(it6.quality, ChordQuality::ItalianAugmentedSixth);
    assert_eq!(it6.function, HarmonicFunction::PredominantChromatic);

    let fr6 = analyze_roman_numeral(
        &c_major,
        SpelledPitch::new(PitchLetter::A, Accidental::Flat),
        &[
            SpelledPitch::new(PitchLetter::A, Accidental::Flat),
            SpelledPitch::new(PitchLetter::C, Accidental::Natural),
            SpelledPitch::new(PitchLetter::D, Accidental::Natural),
            SpelledPitch::new(PitchLetter::F, Accidental::Sharp),
        ],
    )?;
    assert_eq!(fr6.symbol, "Fr+6");
    assert_eq!(fr6.quality, ChordQuality::FrenchAugmentedSixth);

    let ger6 = analyze_roman_numeral(
        &c_major,
        SpelledPitch::new(PitchLetter::A, Accidental::Flat),
        &[
            SpelledPitch::new(PitchLetter::A, Accidental::Flat),
            SpelledPitch::new(PitchLetter::C, Accidental::Natural),
            SpelledPitch::new(PitchLetter::E, Accidental::Flat),
            SpelledPitch::new(PitchLetter::F, Accidental::Sharp),
        ],
    )?;
    assert_eq!(ger6.symbol, "Ger+6");
    assert_eq!(ger6.quality, ChordQuality::GermanAugmentedSixth);

    Ok(())
}

#[test]
fn test_satb_parallel_and_contrary_fifths_octaves_detection() -> Result<(), HarmonyError> {
    let parallel_prog = [
        SatbChord::new(72, 67, 64, 48)?,
        SatbChord::new(74, 69, 65, 50)?,
    ];
    let report = validate_satb_progression(&parallel_prog)?;
    assert!(!report.is_clean());
    assert!(
        report
            .counts_by_kind
            .get(&VoiceLeadingViolationKind::ParallelFifths)
            .copied()
            .map_or(0, |v| v)
            >= 1
    );
    assert!(
        report
            .counts_by_kind
            .get(&VoiceLeadingViolationKind::ParallelOctaves)
            .copied()
            .map_or(0, |v| v)
            >= 1
    );

    let contrary_prog = [
        SatbChord::new(72, 64, 60, 48)?,
        SatbChord::new(62, 60, 57, 50)?,
    ];
    let contrary_report = validate_satb_progression(&contrary_prog)?;
    assert!(
        contrary_report
            .counts_by_kind
            .get(&VoiceLeadingViolationKind::ContraryOctaves)
            .copied()
            .map_or(0, |v| v)
            >= 1
    );

    Ok(())
}

#[test]
fn test_satb_voice_crossing_spacing_range_and_clean_progression() -> Result<(), HarmonyError> {
    let bad_chord = [SatbChord::new(84, 70, 72, 36)?];
    let bad_report = validate_satb_progression(&bad_chord)?;
    assert!(
        bad_report
            .counts_by_kind
            .get(&VoiceLeadingViolationKind::RangeOutOfBounds)
            .copied()
            .map_or(0, |v| v)
            >= 2
    );
    assert!(
        bad_report
            .counts_by_kind
            .get(&VoiceLeadingViolationKind::VoiceCrossing)
            .copied()
            .map_or(0, |v| v)
            >= 1
    );
    assert!(
        bad_report
            .counts_by_kind
            .get(&VoiceLeadingViolationKind::ExcessiveSpacing)
            .copied()
            .map_or(0, |v| v)
            >= 1
    );

    let clean_prog = [
        SatbChord::new(72, 64, 55, 48)?,
        SatbChord::new(72, 65, 57, 53)?,
        SatbChord::new(71, 62, 55, 43)?,
        SatbChord::new(72, 64, 55, 48)?,
    ];
    let clean_report = validate_satb_progression(&clean_prog)?;
    assert!(clean_report.is_clean());

    Ok(())
}

#[test]
fn test_cadence_classification() -> Result<(), HarmonyError> {
    let c_major = KeySignature::new(0, KeyMode::Major)?;
    let tonic_i = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::C, Accidental::Natural),
        "",
    )?;
    let tonic_i6 = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::E, Accidental::Natural),
        "6",
    )?;
    let dom_v = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::G, Accidental::Natural),
        "",
    )?;
    let subdom_iv = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::F, Accidental::Natural),
        "",
    )?;
    let submed_vi = analyze_figured_bass_harmony(
        &c_major,
        SpelledPitch::new(PitchLetter::A, Accidental::Natural),
        "",
    )?;

    let pac = detect_cadence(&c_major, &dom_v, &tonic_i, Some(0));
    assert_eq!(pac.kind, CadenceKind::PerfectAuthentic);

    let iac = detect_cadence(&c_major, &dom_v, &tonic_i, Some(4));
    assert_eq!(iac.kind, CadenceKind::ImperfectAuthentic);

    let iac_inv = detect_cadence(&c_major, &dom_v, &tonic_i6, Some(0));
    assert_eq!(iac_inv.kind, CadenceKind::ImperfectAuthentic);

    let hc = detect_cadence(&c_major, &subdom_iv, &dom_v, Some(2));
    assert_eq!(hc.kind, CadenceKind::HalfCadence);

    let pc = detect_cadence(&c_major, &subdom_iv, &tonic_i, Some(0));
    assert_eq!(pc.kind, CadenceKind::PlagalCadence);

    let dc = detect_cadence(&c_major, &dom_v, &submed_vi, Some(0));
    assert_eq!(dc.kind, CadenceKind::DeceptiveCadence);

    let a_minor = KeySignature::new(0, KeyMode::NaturalMinor)?;
    let iv6 = analyze_figured_bass_harmony(
        &a_minor,
        SpelledPitch::new(PitchLetter::F, Accidental::Natural),
        "6",
    )?;
    let minor_v = analyze_figured_bass_harmony(
        &a_minor,
        SpelledPitch::new(PitchLetter::E, Accidental::Natural),
        "#",
    )?;
    let phrygian = detect_cadence(&a_minor, &iv6, &minor_v, Some(11));
    assert_eq!(phrygian.kind, CadenceKind::PhrygianHalfCadence);

    Ok(())
}
