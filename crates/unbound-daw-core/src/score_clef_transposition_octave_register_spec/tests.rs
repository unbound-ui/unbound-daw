use super::*;

#[test]
fn test_all_standard_clefs_reference_lines_and_middle_c_positions() -> Result<(), ClefRegisterError>
{
    let cases = [
        (ClefSpec::treble(), 2, 2, -2, "高音谱号"),
        (ClefSpec::bass(), 4, 6, 10, "低音谱号"),
        (ClefSpec::alto(), 3, 4, 4, "中音谱号"),
        (ClefSpec::tenor(), 4, 6, 6, "次中音谱号"),
        (ClefSpec::soprano(), 1, 0, 0, "女高音谱号"),
        (ClefSpec::mezzo_soprano(), 2, 2, 2, "女中音谱号"),
        (ClefSpec::baritone(), 5, 8, 8, "男中音谱号"),
    ];

    let c4 = SpelledPitch::new(PitchLetter::C, 0, 4)?;
    for (clef, ref_line, ref_step, c4_step, zh_name) in cases {
        assert!(clef.kind.is_pitched());
        assert_eq!(clef.reference_line(), ref_line);
        assert_eq!(clef.reference_staff_step(), ref_step);
        assert_eq!(clef.middle_c_staff_step()?, c4_step);
        assert_eq!(clef.staff_step_for_pitch(c4)?, c4_step);
        assert_eq!(clef.kind.display_name_zh(), zh_name);
    }

    let perc = ClefSpec::percussion();
    assert!(!perc.kind.is_pitched());
    assert_eq!(perc.reference_line(), 3);
    assert_eq!(perc.reference_staff_step(), 4);
    assert_eq!(perc.kind.display_name_zh(), "打击乐谱号");
    assert_eq!(
        perc.middle_c_staff_step(),
        Err(ClefRegisterError::NonPitchedClefForPitchedCalculation)
    );
    Ok(())
}

#[test]
fn test_octave_clef_shifts_treble_and_bass() -> Result<(), ClefRegisterError> {
    let c4 = SpelledPitch::new(PitchLetter::C, 0, 4)?;
    let c2 = SpelledPitch::new(PitchLetter::C, 0, 2)?;
    let c5 = SpelledPitch::new(PitchLetter::C, 0, 5)?;

    let treble_8vb = ClefSpec::treble_8vb();
    assert_eq!(treble_8vb.octave_shift.octaves(), -1);
    assert_eq!(treble_8vb.octave_shift.semitones(), -12);
    assert_eq!(treble_8vb.octave_shift.diatonic_steps(), -7);
    assert_eq!(treble_8vb.octave_shift.label(), "8vb");
    assert_eq!(treble_8vb.staff_step_for_pitch(c4)?, 5);

    let treble_8va = ClefSpec::treble_8va();
    assert_eq!(treble_8va.octave_shift.label(), "8va");
    assert_eq!(treble_8va.staff_step_for_pitch(c5)?, -2);

    let bass_8vb = ClefSpec::bass_8vb();
    assert_eq!(bass_8vb.staff_step_for_pitch(c2)?, 3);

    let treble_15ma = ClefSpec::new(ClefKind::Treble, OctaveShift::TwoOctavesUp15ma)?;
    assert_eq!(treble_15ma.octave_shift.semitones(), 24);
    assert_eq!(treble_15ma.octave_shift.label(), "15ma");

    let bass_15mb = ClefSpec::new(ClefKind::Bass, OctaveShift::TwoOctavesDown15mb)?;
    assert_eq!(bass_15mb.octave_shift.semitones(), -24);
    assert_eq!(bass_15mb.octave_shift.label(), "15mb");

    assert_eq!(OctaveShift::None.label(), "原位");
    assert_eq!(
        ClefSpec::new(ClefKind::Percussion, OctaveShift::OctaveDown8vb),
        Err(ClefRegisterError::InvalidOctaveShiftForPercussion)
    );
    Ok(())
}

#[test]
fn test_transposing_instruments_lossless_roundtrip() -> Result<(), ClefRegisterError> {
    let presets = [
        TransposingInstrumentPreset::ConcertC,
        TransposingInstrumentPreset::PiccoloC8va,
        TransposingInstrumentPreset::ContrabassC8vb,
        TransposingInstrumentPreset::BbClarinet,
        TransposingInstrumentPreset::BbTenorSax,
        TransposingInstrumentPreset::EbAltoSax,
        TransposingInstrumentPreset::EbSopranoClarinet,
        TransposingInstrumentPreset::EbBaritoneSax,
        TransposingInstrumentPreset::FHorn,
        TransposingInstrumentPreset::AClarinet,
        TransposingInstrumentPreset::GAltoFlute,
    ];

    let sample_pitches = [
        SpelledPitch::new(PitchLetter::C, 0, 4)?,
        SpelledPitch::new(PitchLetter::F, 1, 4)?,
        SpelledPitch::new(PitchLetter::B, -1, 4)?,
        SpelledPitch::new(PitchLetter::E, -1, 5)?,
        SpelledPitch::new(PitchLetter::G, 0, 5)?,
    ];

    for preset in presets {
        let spec = TranspositionSpec::from_preset(preset);
        for &written in &sample_pitches {
            let concert = spec.written_to_concert(written)?;
            let roundtrip = spec.concert_to_written(concert)?;
            assert_eq!(roundtrip, written);
        }
    }

    let bb = TranspositionSpec::from_preset(TransposingInstrumentPreset::BbClarinet);
    let written_c4 = SpelledPitch::new(PitchLetter::C, 0, 4)?;
    assert_eq!(
        bb.written_to_concert(written_c4)?,
        SpelledPitch::new(PitchLetter::B, -1, 3)?
    );

    let eb_alto = TranspositionSpec::from_preset(TransposingInstrumentPreset::EbAltoSax);
    let written_fs4 = SpelledPitch::new(PitchLetter::F, 1, 4)?;
    assert_eq!(
        eb_alto.written_to_concert(written_fs4)?,
        SpelledPitch::new(PitchLetter::A, 0, 3)?
    );

    let f_horn = TranspositionSpec::from_preset(TransposingInstrumentPreset::FHorn);
    assert_eq!(
        f_horn.written_to_concert(written_c4)?,
        SpelledPitch::new(PitchLetter::F, 0, 3)?
    );

    let a_cl = TranspositionSpec::from_preset(TransposingInstrumentPreset::AClarinet);
    assert_eq!(
        a_cl.written_to_concert(written_c4)?,
        SpelledPitch::new(PitchLetter::A, 0, 3)?
    );

    let g_flute = TranspositionSpec::from_preset(TransposingInstrumentPreset::GAltoFlute);
    assert_eq!(
        g_flute.written_to_concert(written_c4)?,
        SpelledPitch::new(PitchLetter::G, 0, 3)?
    );
    Ok(())
}

#[test]
fn test_key_signature_transposition_and_enharmonic_normalization() -> Result<(), ClefRegisterError>
{
    let bb = TranspositionSpec::from_preset(TransposingInstrumentPreset::BbClarinet);
    let concert_c = KeySignature::new(0)?;
    let written_d = bb.concert_to_written_key(concert_c, false)?;
    assert_eq!(written_d.key.fifths(), 2);
    assert!(!written_d.enharmonically_normalized);

    let back_to_concert = bb.written_to_concert_key(written_d.key, false)?;
    assert_eq!(back_to_concert.key.fifths(), 0);

    let concert_fs = KeySignature::new(6)?;
    assert_eq!(
        bb.concert_to_written_key(concert_fs, false),
        Err(ClefRegisterError::KeyTranspositionOutOfRange { raw_fifths: 8 })
    );

    let normalized = bb.concert_to_written_key(concert_fs, true)?;
    assert_eq!(normalized.raw_fifths, 8);
    assert_eq!(normalized.key.fifths(), -4);
    assert!(normalized.enharmonically_normalized);

    let eb = TranspositionSpec::from_preset(TransposingInstrumentPreset::EbAltoSax);
    let concert_db = KeySignature::new(-5)?;
    let written_bb = eb.concert_to_written_key(concert_db, false)?;
    assert_eq!(written_bb.key.fifths(), -2);

    let a_cl = TranspositionSpec::from_preset(TransposingInstrumentPreset::AClarinet);
    let concert_gb = KeySignature::new(-6)?;
    let normalized_low = a_cl.concert_to_written_key(concert_gb, true)?;
    assert_eq!(normalized_low.raw_fifths, -9);
    assert_eq!(normalized_low.key.fifths(), 3);
    assert!(normalized_low.enharmonically_normalized);
    Ok(())
}

#[test]
fn test_ledger_line_metrics_and_passage_cost() -> Result<(), ClefRegisterError> {
    let treble = ClefSpec::treble();
    let e4 = SpelledPitch::new(PitchLetter::E, 0, 4)?;
    let d4 = SpelledPitch::new(PitchLetter::D, 0, 4)?;
    let c4 = SpelledPitch::new(PitchLetter::C, 0, 4)?;
    let a3 = SpelledPitch::new(PitchLetter::A, 0, 3)?;
    let g5 = SpelledPitch::new(PitchLetter::G, 0, 5)?;
    let a5 = SpelledPitch::new(PitchLetter::A, 0, 5)?;
    let c6 = SpelledPitch::new(PitchLetter::C, 0, 6)?;

    assert_eq!(
        evaluate_pitch_ledger_lines(treble, e4)?.total_ledger_lines,
        0
    );
    assert_eq!(
        evaluate_pitch_ledger_lines(treble, d4)?.total_ledger_lines,
        0
    );
    let m_c4 = evaluate_pitch_ledger_lines(treble, c4)?;
    assert_eq!(m_c4.ledger_lines_below, 1);
    assert_eq!(m_c4.ledger_lines_above, 0);
    assert_eq!(
        evaluate_pitch_ledger_lines(treble, a3)?.ledger_lines_below,
        2
    );
    assert_eq!(
        evaluate_pitch_ledger_lines(treble, g5)?.total_ledger_lines,
        0
    );
    assert_eq!(
        evaluate_pitch_ledger_lines(treble, a5)?.ledger_lines_above,
        1
    );
    assert_eq!(
        evaluate_pitch_ledger_lines(treble, c6)?.ledger_lines_above,
        2
    );

    let cfg = LedgerCostConfig::default_balanced();
    let low_passage = [
        SpelledPitch::new(PitchLetter::C, 0, 3)?,
        SpelledPitch::new(PitchLetter::E, 0, 3)?,
        SpelledPitch::new(PitchLetter::G, 0, 3)?,
    ];
    let treble_cost = evaluate_passage_clef_cost(ClefSpec::treble(), &low_passage, &cfg)?;
    let bass_cost = evaluate_passage_clef_cost(ClefSpec::bass(), &low_passage, &cfg)?;
    assert!(bass_cost.total_cost < treble_cost.total_cost);
    assert_eq!(bass_cost.out_of_staff_notes, 0);
    assert_eq!(treble_cost.out_of_staff_notes, 3);
    Ok(())
}

#[test]
fn test_clef_switch_advisor_hysteresis_prevents_chatter() -> Result<(), ClefRegisterError> {
    let high_bar = vec![
        SpelledPitch::new(PitchLetter::A, 0, 4)?,
        SpelledPitch::new(PitchLetter::C, 0, 5)?,
        SpelledPitch::new(PitchLetter::E, 0, 5)?,
    ];
    let low_bar = vec![
        SpelledPitch::new(PitchLetter::C, 0, 3)?,
        SpelledPitch::new(PitchLetter::E, 0, 3)?,
        SpelledPitch::new(PitchLetter::G, 0, 3)?,
    ];

    let measures = vec![
        MeasurePitchSpan {
            measure_index: 1,
            pitches: low_bar.clone(),
        },
        MeasurePitchSpan {
            measure_index: 2,
            pitches: high_bar.clone(),
        },
        MeasurePitchSpan {
            measure_index: 3,
            pitches: low_bar.clone(),
        },
        MeasurePitchSpan {
            measure_index: 4,
            pitches: high_bar.clone(),
        },
        MeasurePitchSpan {
            measure_index: 5,
            pitches: high_bar.clone(),
        },
        MeasurePitchSpan {
            measure_index: 6,
            pitches: high_bar.clone(),
        },
    ];

    let cfg = ClefSwitchAdvisorConfig {
        min_dwell_measures: 3,
        switch_cost_penalty: 60,
        min_improvement_margin: 20,
        lookahead_measures: 1,
        cost_config: LedgerCostConfig::default_balanced(),
    };
    let candidates = [ClefSpec::bass(), ClefSpec::treble(), ClefSpec::tenor()];
    let plan = advise_clef_switches(ClefSpec::bass(), &candidates, &measures, &cfg)?;

    assert_eq!(plan.assignments.len(), 6);
    assert_eq!(plan.assignments[0].active_clef, ClefSpec::bass());
    assert!(plan.assignments[1].hysteresis_suppressed);
    assert_eq!(plan.assignments[1].active_clef, ClefSpec::bass());
    assert!(plan.suppressed_switch_count >= 1);
    assert_eq!(plan.changes.len(), 1);
    assert_eq!(plan.changes[0].measure_index, 4);
    assert_eq!(plan.changes[0].from_clef, ClefSpec::bass());
    assert_eq!(plan.changes[0].to_clef, ClefSpec::treble());
    assert!(plan.optimized_total_cost < plan.baseline_total_cost);
    Ok(())
}

#[test]
fn test_grand_staff_voice_splitting_with_hysteresis_and_hand_span() -> Result<(), ClefRegisterError>
{
    let cfg = GrandStaffSplitConfig::default_piano();
    let notes = vec![
        GrandStaffNoteInput {
            note_id: 1,
            onset_tick: 0,
            voice_id: 1,
            pitch: SpelledPitch::new(PitchLetter::E, 0, 4)?,
        },
        GrandStaffNoteInput {
            note_id: 2,
            onset_tick: 480,
            voice_id: 1,
            pitch: SpelledPitch::new(PitchLetter::B, 0, 3)?,
        },
        GrandStaffNoteInput {
            note_id: 3,
            onset_tick: 960,
            voice_id: 2,
            pitch: SpelledPitch::new(PitchLetter::C, 0, 3)?,
        },
        GrandStaffNoteInput {
            note_id: 4,
            onset_tick: 960,
            voice_id: 1,
            pitch: SpelledPitch::new(PitchLetter::C, 0, 4)?,
        },
        GrandStaffNoteInput {
            note_id: 5,
            onset_tick: 960,
            voice_id: 1,
            pitch: SpelledPitch::new(PitchLetter::E, 0, 5)?,
        },
    ];

    let plan = split_grand_staff_voices(&notes, &cfg)?;
    assert_eq!(plan.assignments.len(), 5);
    assert_eq!(plan.upper_note_count + plan.lower_note_count, 5);

    let find_hand = |id: u64| -> Option<GrandStaffHand> {
        plan.assignments
            .iter()
            .find(|a| a.note_id == id)
            .map(|a| a.hand)
    };
    assert_eq!(find_hand(1), Some(GrandStaffHand::Upper));
    assert_eq!(find_hand(2), Some(GrandStaffHand::Upper));
    assert_eq!(find_hand(3), Some(GrandStaffHand::Lower));
    assert_eq!(find_hand(4), Some(GrandStaffHand::Lower));
    assert_eq!(find_hand(5), Some(GrandStaffHand::Upper));
    assert!(plan.hand_span_split_adjustments >= 1);
    Ok(())
}

#[test]
fn test_midi_conversion_custom_transposition_and_error_rejections() -> Result<(), ClefRegisterError>
{
    let sharp = SpelledPitch::from_midi_prefer_flats(61, false)?;
    assert_eq!(sharp, SpelledPitch::new(PitchLetter::C, 1, 4)?);
    let flat = SpelledPitch::from_midi_prefer_flats(61, true)?;
    assert_eq!(flat, SpelledPitch::new(PitchLetter::D, -1, 4)?);
    assert_eq!(sharp.midi_note(), 61);
    assert_eq!(flat.midi_note(), 61);

    let custom = TranspositionSpec::new(-2, -3, 3, 0)?;
    let c4 = SpelledPitch::new(PitchLetter::C, 0, 4)?;
    assert_eq!(
        custom.written_to_concert(c4)?,
        SpelledPitch::new(PitchLetter::A, 0, 3)?
    );

    let errors = [
        SpelledPitch::new(PitchLetter::C, 3, 4).err(),
        SpelledPitch::new(PitchLetter::C, 0, 11).err(),
        SpelledPitch::from_midi_prefer_flats(128, false).err(),
        KeySignature::new(8).err(),
        TranspositionSpec::new(30, 50, 0, 0).err(),
        advise_clef_switches(
            ClefSpec::treble(),
            &[],
            &[],
            &ClefSwitchAdvisorConfig::default_balanced(),
        )
        .err(),
        advise_clef_switches(
            ClefSpec::treble(),
            &[ClefSpec::bass()],
            &[],
            &ClefSwitchAdvisorConfig {
                min_dwell_measures: 0,
                ..ClefSwitchAdvisorConfig::default_balanced()
            },
        )
        .err(),
        advise_clef_switches(
            ClefSpec::treble(),
            &[ClefSpec::bass()],
            &[],
            &ClefSwitchAdvisorConfig {
                lookahead_measures: 0,
                ..ClefSwitchAdvisorConfig::default_balanced()
            },
        )
        .err(),
        advise_clef_switches(
            ClefSpec::treble(),
            &[ClefSpec::bass()],
            &[
                MeasurePitchSpan {
                    measure_index: 2,
                    pitches: vec![],
                },
                MeasurePitchSpan {
                    measure_index: 2,
                    pitches: vec![],
                },
            ],
            &ClefSwitchAdvisorConfig::default_balanced(),
        )
        .err(),
        split_grand_staff_voices(
            &[],
            &GrandStaffSplitConfig {
                upper_clef: ClefSpec::bass(),
                lower_clef: ClefSpec::treble(),
                ..GrandStaffSplitConfig::default_piano()
            },
        )
        .err(),
        split_grand_staff_voices(
            &[],
            &GrandStaffSplitConfig {
                split_point_midi: 120,
                ..GrandStaffSplitConfig::default_piano()
            },
        )
        .err(),
        split_grand_staff_voices(
            &[],
            &GrandStaffSplitConfig {
                max_hand_span_semitones: 0,
                ..GrandStaffSplitConfig::default_piano()
            },
        )
        .err(),
    ];

    for maybe_err in errors {
        let Some(err) = maybe_err else {
            assert!(false, "预期返回错误但得到正常结果");
            return Ok(());
        };
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
    Ok(())
}
