use super::{
    ClefKind, DiagnosticSeverity, EnharmonicPreference, InstrumentFamily,
    InstrumentTranspositionSpec, KeySignature, KeySignatureMode, KeySignaturePolicy,
    PartTransposeRequest, PitchLetter, PlayableRangeSpec, RangeAssessment, ScoreDisplayMode,
    ScoreTranspositionConfig, SpelledPitch, TransposingInstrumentPreset, TranspositionInterval,
    TranspositionSpecError, build_score_transposition_plan, evaluate_part_transposition,
    sounding_to_written_pitch, transpose_key_signature, written_to_sounding_pitch,
};

#[test]
fn test_all_builtin_presets_pass_validation() -> Result<(), TranspositionSpecError> {
    let presets = TransposingInstrumentPreset::all_builtin();
    assert_eq!(presets.len(), 19);
    for preset in presets {
        let spec = preset.spec();
        spec.validate()?;
        let directive = spec.interval.musicxml_transpose();
        assert_eq!(
            directive.total_sounding_minus_written_semitones(),
            -i16::from(spec.interval.written_minus_sounding_semitones)
        );
        assert_eq!(
            directive.total_sounding_minus_written_diatonic(),
            -i16::from(spec.interval.written_minus_sounding_diatonic)
        );
    }
    Ok(())
}

#[test]
fn test_bb_clarinet_f_horn_eb_alto_sax_exact_pitch_spelling() -> Result<(), TranspositionSpecError>
{
    let concert_c = KeySignature::new(0, KeySignatureMode::Major)?;

    let bb_spec = TransposingInstrumentPreset::BbClarinet.spec();
    let sounding_bb3 = SpelledPitch::new(PitchLetter::B, -1, 3)?;
    let (written_c4, respelled) = sounding_to_written_pitch(
        sounding_bb3,
        bb_spec.interval,
        0,
        true,
        KeySignature::new(2, KeySignatureMode::Major)?,
        EnharmonicPreference::FollowTargetKey,
    )?;
    assert_eq!(written_c4, SpelledPitch::new(PitchLetter::C, 0, 4)?);
    assert!(!respelled);
    let (roundtrip_bb3, _) = written_to_sounding_pitch(
        written_c4,
        bb_spec.interval,
        0,
        true,
        concert_c,
        EnharmonicPreference::FollowTargetKey,
    )?;
    assert_eq!(roundtrip_bb3, sounding_bb3);

    let horn_spec = TransposingInstrumentPreset::FHorn.spec();
    let sounding_f3 = SpelledPitch::new(PitchLetter::F, 0, 3)?;
    let (written_horn_c4, _) = sounding_to_written_pitch(
        sounding_f3,
        horn_spec.interval,
        0,
        true,
        KeySignature::new(1, KeySignatureMode::Major)?,
        EnharmonicPreference::FollowTargetKey,
    )?;
    assert_eq!(written_horn_c4, SpelledPitch::new(PitchLetter::C, 0, 4)?);

    let alto_sax_spec = TransposingInstrumentPreset::EbAltoSax.spec();
    let sounding_fs4 = SpelledPitch::new(PitchLetter::F, 1, 4)?;
    let (written_ds5, _) = sounding_to_written_pitch(
        sounding_fs4,
        alto_sax_spec.interval,
        0,
        true,
        KeySignature::new(3, KeySignatureMode::Major)?,
        EnharmonicPreference::FollowTargetKey,
    )?;
    assert_eq!(written_ds5, SpelledPitch::new(PitchLetter::D, 1, 5)?);
    assert_eq!(written_ds5.midi_note()?, 75);
    Ok(())
}

#[test]
fn test_a_clarinet_eb_clarinet_d_trumpet_alto_flute_intervals() -> Result<(), TranspositionSpecError>
{
    let a_cl = TransposingInstrumentPreset::AClarinet.spec();
    let sounding_a3 = SpelledPitch::new(PitchLetter::A, 0, 3)?;
    let (written_a_cl, _) = sounding_to_written_pitch(
        sounding_a3,
        a_cl.interval,
        0,
        true,
        KeySignature::new(-3, KeySignatureMode::Major)?,
        EnharmonicPreference::FollowTargetKey,
    )?;
    assert_eq!(written_a_cl, SpelledPitch::new(PitchLetter::C, 0, 4)?);

    let eb_cl = TransposingInstrumentPreset::EbClarinet.spec();
    let sounding_eb4 = SpelledPitch::new(PitchLetter::E, -1, 4)?;
    let (written_eb_cl, _) = sounding_to_written_pitch(
        sounding_eb4,
        eb_cl.interval,
        0,
        true,
        KeySignature::new(0, KeySignatureMode::Major)?,
        EnharmonicPreference::FollowTargetKey,
    )?;
    assert_eq!(written_eb_cl, SpelledPitch::new(PitchLetter::C, 0, 4)?);

    let d_tpt = TransposingInstrumentPreset::DTrumpet.spec();
    let sounding_d4 = SpelledPitch::new(PitchLetter::D, 0, 4)?;
    let (written_d_tpt, _) = sounding_to_written_pitch(
        sounding_d4,
        d_tpt.interval,
        0,
        true,
        KeySignature::new(0, KeySignatureMode::Major)?,
        EnharmonicPreference::FollowTargetKey,
    )?;
    assert_eq!(written_d_tpt, SpelledPitch::new(PitchLetter::C, 0, 4)?);

    let alto_fl = TransposingInstrumentPreset::AltoFluteG.spec();
    let sounding_g3 = SpelledPitch::new(PitchLetter::G, 0, 3)?;
    let (written_alto_fl, _) = sounding_to_written_pitch(
        sounding_g3,
        alto_fl.interval,
        0,
        true,
        KeySignature::new(0, KeySignatureMode::Major)?,
        EnharmonicPreference::FollowTargetKey,
    )?;
    assert_eq!(written_alto_fl, SpelledPitch::new(PitchLetter::C, 0, 4)?);
    Ok(())
}

#[test]
fn test_bass_clarinet_french_treble_vs_german_bass_conventions()
-> Result<(), TranspositionSpecError> {
    let concert_eb = KeySignature::new(-3, KeySignatureMode::Major)?;
    let sounding_bb2 = SpelledPitch::new(PitchLetter::B, -1, 2)?;

    let french_req = PartTransposeRequest {
        part_id: "bcl_french".to_string(),
        instrument: TransposingInstrumentPreset::BbBassClarinetTreble.spec(),
        concert_key: concert_eb,
        sounding_pitches: vec![sounding_bb2],
        override_key_policy: None,
    };
    let german_req = PartTransposeRequest {
        part_id: "bcl_german".to_string(),
        instrument: TransposingInstrumentPreset::BbBassClarinetBass.spec(),
        concert_key: concert_eb,
        sounding_pitches: vec![sounding_bb2],
        override_key_policy: None,
    };

    let cfg = ScoreTranspositionConfig::default();
    let french_res = evaluate_part_transposition(&french_req, cfg)?;
    let german_res = evaluate_part_transposition(&german_req, cfg)?;

    assert_eq!(french_res.active_clef, ClefKind::Treble);
    assert_eq!(german_res.active_clef, ClefKind::Bass);
    assert_eq!(
        french_res.notes[0].written_pitch,
        SpelledPitch::new(PitchLetter::C, 0, 4)?
    );
    assert_eq!(
        german_res.notes[0].written_pitch,
        SpelledPitch::new(PitchLetter::C, 0, 3)?
    );
    assert_eq!(
        french_res.key_signature.written_key,
        Some(KeySignature::new(-1, KeySignatureMode::Major)?)
    );
    assert_eq!(
        german_res.key_signature.written_key,
        Some(KeySignature::new(-1, KeySignatureMode::Major)?)
    );

    let french_xml = french_res
        .musicxml_transpose
        .ok_or(TranspositionSpecError::EmptyPartId)?;
    assert_eq!(french_xml.diatonic, -1);
    assert_eq!(french_xml.chromatic, -2);
    assert_eq!(french_xml.octave_change, -1);

    let german_xml = german_res
        .musicxml_transpose
        .ok_or(TranspositionSpecError::EmptyPartId)?;
    assert_eq!(german_xml.diatonic, -1);
    assert_eq!(german_xml.chromatic, -2);
    assert_eq!(german_xml.octave_change, 0);
    Ok(())
}

#[test]
fn test_key_signature_enharmonic_simplification_and_note_respelling()
-> Result<(), TranspositionSpecError> {
    let concert_fs_major = KeySignature::new(6, KeySignatureMode::Major)?;
    let bb_spec = TransposingInstrumentPreset::BbClarinet.spec();

    let key_res = transpose_key_signature(
        concert_fs_major,
        bb_spec.interval,
        KeySignaturePolicy::StandardAutoTranspose,
    )?;
    assert_eq!(key_res.raw_fifths, 8);
    assert_eq!(key_res.enharmonic_shift_fifths, -12);
    assert_eq!(
        key_res.written_key,
        Some(KeySignature::new(-4, KeySignatureMode::Major)?)
    );

    let req = PartTransposeRequest {
        part_id: "cl_bb_enh".to_string(),
        instrument: bb_spec,
        concert_key: concert_fs_major,
        sounding_pitches: vec![
            SpelledPitch::new(PitchLetter::F, 1, 4)?,
            SpelledPitch::new(PitchLetter::C, 1, 5)?,
        ],
        override_key_policy: None,
    };
    let part_res = evaluate_part_transposition(&req, ScoreTranspositionConfig::default())?;
    assert_eq!(
        part_res.notes[0].written_pitch,
        SpelledPitch::new(PitchLetter::A, -1, 4)?
    );
    assert_eq!(
        part_res.notes[1].written_pitch,
        SpelledPitch::new(PitchLetter::E, -1, 5)?
    );
    assert_eq!(part_res.enharmonic_respelled_note_count, 2);
    assert!(
        part_res
            .diagnostics
            .iter()
            .any(|d| d.severity == DiagnosticSeverity::Info && d.message.contains("等音简化"))
    );

    let concert_b_major = KeySignature::new(5, KeySignatureMode::Major)?;
    let key_six_res = transpose_key_signature(
        concert_b_major,
        TransposingInstrumentPreset::FHorn.spec().interval,
        KeySignaturePolicy::EnharmonicSimplifyAtSixAccidentals,
    )?;
    assert_eq!(key_six_res.raw_fifths, 6);
    assert_eq!(key_six_res.enharmonic_shift_fifths, -12);
    assert_eq!(
        key_six_res.written_key,
        Some(KeySignature::new(-6, KeySignatureMode::Major)?)
    );
    Ok(())
}

#[test]
fn test_keyless_horn_traditional_vs_modern_keyed_horn() -> Result<(), TranspositionSpecError> {
    let concert_d = KeySignature::new(2, KeySignatureMode::Major)?;
    let horn_req_trad = PartTransposeRequest {
        part_id: "horn_1".to_string(),
        instrument: TransposingInstrumentPreset::FHorn.spec(),
        concert_key: concert_d,
        sounding_pitches: vec![SpelledPitch::new(PitchLetter::D, 0, 4)?],
        override_key_policy: None,
    };
    let trad_res =
        evaluate_part_transposition(&horn_req_trad, ScoreTranspositionConfig::default())?;
    assert!(!trad_res.key_signature.key_signature_visible);
    assert_eq!(trad_res.key_signature.written_key, None);
    assert_eq!(
        trad_res.notes[0].written_pitch,
        SpelledPitch::new(PitchLetter::A, 0, 4)?
    );
    assert!(
        trad_res
            .diagnostics
            .iter()
            .any(|d| d.message.contains("隐藏调号"))
    );

    let horn_req_modern = PartTransposeRequest {
        override_key_policy: Some(KeySignaturePolicy::StandardAutoTranspose),
        ..horn_req_trad
    };
    let modern_res =
        evaluate_part_transposition(&horn_req_modern, ScoreTranspositionConfig::default())?;
    assert!(modern_res.key_signature.key_signature_visible);
    assert_eq!(
        modern_res.key_signature.written_key,
        Some(KeySignature::new(3, KeySignatureMode::Major)?)
    );
    Ok(())
}

#[test]
fn test_concert_pitch_score_octave_preservation_policy() -> Result<(), TranspositionSpecError> {
    let concert_c = KeySignature::new(0, KeySignatureMode::Major)?;
    let picc_req = PartTransposeRequest {
        part_id: "piccolo".to_string(),
        instrument: TransposingInstrumentPreset::Piccolo.spec(),
        concert_key: concert_c,
        sounding_pitches: vec![SpelledPitch::new(PitchLetter::C, 0, 6)?],
        override_key_policy: None,
    };
    let bb_req = PartTransposeRequest {
        part_id: "clarinet".to_string(),
        instrument: TransposingInstrumentPreset::BbClarinet.spec(),
        concert_key: concert_c,
        sounding_pitches: vec![SpelledPitch::new(PitchLetter::B, -1, 4)?],
        override_key_policy: None,
    };

    let preserve_cfg = ScoreTranspositionConfig {
        display_mode: ScoreDisplayMode::ConcertPitchScore,
        preserve_octave_transposition_in_concert_score: true,
        ..ScoreTranspositionConfig::default()
    };
    let picc_preserve = evaluate_part_transposition(&picc_req, preserve_cfg)?;
    let bb_preserve = evaluate_part_transposition(&bb_req, preserve_cfg)?;
    assert!(picc_preserve.transposition_applied);
    assert_eq!(
        picc_preserve.notes[0].written_pitch,
        SpelledPitch::new(PitchLetter::C, 0, 5)?
    );
    assert!(!bb_preserve.transposition_applied);
    assert_eq!(
        bb_preserve.notes[0].written_pitch,
        SpelledPitch::new(PitchLetter::B, -1, 4)?
    );

    let strict_concert_cfg = ScoreTranspositionConfig {
        display_mode: ScoreDisplayMode::ConcertPitchScore,
        preserve_octave_transposition_in_concert_score: false,
        ..ScoreTranspositionConfig::default()
    };
    let picc_strict = evaluate_part_transposition(&picc_req, strict_concert_cfg)?;
    assert!(!picc_strict.transposition_applied);
    assert_eq!(picc_strict.active_clef, ClefKind::TrebleOctaveUp);
    assert_eq!(
        picc_strict.notes[0].written_pitch,
        SpelledPitch::new(PitchLetter::C, 0, 6)?
    );
    Ok(())
}

#[test]
fn test_playable_range_assessment_and_chinese_warnings() -> Result<(), TranspositionSpecError> {
    let req = PartTransposeRequest {
        part_id: "trumpet_1".to_string(),
        instrument: TransposingInstrumentPreset::BbTrumpet.spec(),
        concert_key: KeySignature::new(0, KeySignatureMode::Major)?,
        sounding_pitches: vec![
            SpelledPitch::new(PitchLetter::C, 0, 3)?,
            SpelledPitch::new(PitchLetter::C, 0, 4)?,
            SpelledPitch::new(PitchLetter::E, 0, 3)?,
            SpelledPitch::new(PitchLetter::D, 0, 6)?,
        ],
        override_key_policy: None,
    };
    let res = evaluate_part_transposition(&req, ScoreTranspositionConfig::default())?;
    assert_eq!(res.comfortable_note_count, 1);
    assert_eq!(res.extreme_register_note_count, 1);
    assert_eq!(res.out_of_range_note_count, 2);
    assert_eq!(
        res.notes[0].range_assessment,
        RangeAssessment::BelowPlayableLimit { semitones_out: 4 }
    );
    assert_eq!(res.notes[1].range_assessment, RangeAssessment::Comfortable);
    assert_eq!(
        res.notes[2].range_assessment,
        RangeAssessment::ExtremePlayableRegister
    );
    assert_eq!(
        res.notes[3].range_assessment,
        RangeAssessment::AbovePlayableLimit { semitones_out: 2 }
    );
    let warning_count = res
        .diagnostics
        .iter()
        .filter(|d| d.severity == DiagnosticSeverity::Warning)
        .count();
    assert_eq!(warning_count, 2);
    assert!(res.diagnostics[0].message.contains("低于"));
    assert!(res.diagnostics[1].message.contains("高于"));
    Ok(())
}

#[test]
fn test_multi_part_score_plan_determinism_and_fingerprint() -> Result<(), TranspositionSpecError> {
    let key = KeySignature::new(-2, KeySignatureMode::Major)?;
    let part_a = PartTransposeRequest {
        part_id: "01_clarinet_bb".to_string(),
        instrument: TransposingInstrumentPreset::BbClarinet.spec(),
        concert_key: key,
        sounding_pitches: vec![
            SpelledPitch::new(PitchLetter::B, -1, 3)?,
            SpelledPitch::new(PitchLetter::F, 0, 4)?,
        ],
        override_key_policy: None,
    };
    let part_b = PartTransposeRequest {
        part_id: "02_horn_f".to_string(),
        instrument: TransposingInstrumentPreset::FHorn.spec(),
        concert_key: key,
        sounding_pitches: vec![
            SpelledPitch::new(PitchLetter::F, 0, 3)?,
            SpelledPitch::new(PitchLetter::B, -1, 3)?,
        ],
        override_key_policy: None,
    };
    let part_c = PartTransposeRequest {
        part_id: "03_baritone_sax_eb".to_string(),
        instrument: TransposingInstrumentPreset::EbBaritoneSax.spec(),
        concert_key: key,
        sounding_pitches: vec![SpelledPitch::new(PitchLetter::E, -1, 2)?],
        override_key_policy: None,
    };

    let cfg = ScoreTranspositionConfig {
        display_mode: ScoreDisplayMode::TransposedScore,
        ..ScoreTranspositionConfig::default()
    };
    let plan_forward =
        build_score_transposition_plan(&[part_a.clone(), part_b.clone(), part_c.clone()], cfg)?;
    let plan_reversed = build_score_transposition_plan(&[part_c, part_a, part_b], cfg)?;

    assert_eq!(
        plan_forward.deterministic_fingerprint,
        plan_reversed.deterministic_fingerprint
    );
    assert_eq!(plan_forward.total_notes, 5);
    assert_eq!(
        plan_forward
            .family_part_counts
            .get(&InstrumentFamily::Woodwind),
        Some(&2)
    );
    assert_eq!(
        plan_forward
            .family_part_counts
            .get(&InstrumentFamily::Brass),
        Some(&1)
    );
    assert!(plan_forward.active_clefs.contains(&ClefKind::Treble));
    Ok(())
}

#[test]
fn test_custom_instrument_and_error_diagnostics_in_chinese() -> Result<(), TranspositionSpecError> {
    let custom_g_horn = InstrumentTranspositionSpec::custom(
        "G调古典自然圆号",
        "Hn. (G)",
        InstrumentFamily::Brass,
        TranspositionInterval::from_parts(5, 3, -1),
        ClefKind::Treble,
        ClefKind::Treble,
        KeySignaturePolicy::KeylessHornTraditional,
        PlayableRangeSpec::new(38, 79, 43, 74),
    )?;
    assert_eq!(custom_g_horn.preset, TransposingInstrumentPreset::Custom);
    assert!(!custom_g_horn.octave_only);

    let bad_interval = TranspositionInterval::from_parts(2, 1, 5).validate();
    match bad_interval {
        Err(err) => assert!(err.to_string().contains("不一致")),
        Ok(()) => return Err(TranspositionSpecError::EmptyInstrumentName),
    }

    let bad_key = KeySignature::new(9, KeySignatureMode::Major);
    match bad_key {
        Err(err) => assert!(err.to_string().contains("超出有效范围")),
        Ok(_) => return Err(TranspositionSpecError::EmptyInstrumentName),
    }

    let bad_name = InstrumentTranspositionSpec::custom(
        "   ",
        "X",
        InstrumentFamily::Custom,
        TranspositionInterval::from_parts(0, 0, 0),
        ClefKind::Treble,
        ClefKind::Treble,
        KeySignaturePolicy::StandardAutoTranspose,
        PlayableRangeSpec::new(36, 84, 48, 72),
    );
    match bad_name {
        Err(err) => assert!(err.to_string().contains("不能为空")),
        Ok(_) => return Err(TranspositionSpecError::EmptyInstrumentName),
    }

    let dup_req = PartTransposeRequest {
        part_id: "dup_part".to_string(),
        instrument: TransposingInstrumentPreset::ConcertC.spec(),
        concert_key: KeySignature::new(0, KeySignatureMode::Major)?,
        sounding_pitches: vec![SpelledPitch::new(PitchLetter::C, 0, 4)?],
        override_key_policy: None,
    };
    let dup_err = build_score_transposition_plan(
        &[dup_req.clone(), dup_req],
        ScoreTranspositionConfig::default(),
    );
    match dup_err {
        Err(err) => assert!(err.to_string().contains("重复的声部标识符")),
        Ok(_) => return Err(TranspositionSpecError::EmptyPartId),
    }
    Ok(())
}
