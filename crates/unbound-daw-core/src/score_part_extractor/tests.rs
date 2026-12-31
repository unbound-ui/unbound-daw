use super::*;

fn sample_metadata() -> ScoreHeaderMetadata {
    ScoreHeaderMetadata {
        title: String::from("第一交响序曲"),
        subtitle: String::from("音乐会版"),
        composer: String::from("林致远"),
        arranger: String::from("周明轩"),
        copyright: String::from("2027 音乐出版"),
        tempo_label: String::from("庄严的快板"),
        quarter_bpm: 112,
    }
}

fn note_ev(id: u64, tick: u32, dur: u32, pitch: u8) -> NoteEvent {
    NoteEvent {
        source_note_id: id,
        start_tick: tick,
        duration_ticks: dur,
        pitch_midi: pitch,
        is_rest: false,
        tie_start: false,
        tie_stop: false,
    }
}

fn rest_ev(id: u64, dur: u32) -> NoteEvent {
    NoteEvent {
        source_note_id: id,
        start_tick: 0,
        duration_ticks: dur,
        pitch_midi: 0,
        is_rest: true,
        tie_start: false,
        tie_stop: false,
    }
}

fn make_measure(
    bar_index: u32,
    key: KeySignature,
    time: TimeSignature,
    rehearsal_mark: Option<&str>,
    tempo_bpm_milli: Option<u32>,
    barline_left: BarlineKind,
    barline_right: BarlineKind,
    events: Vec<NoteEvent>,
) -> PartMeasure {
    let mut voices = BTreeMap::new();
    voices.insert(1, events);
    PartMeasure {
        bar_index,
        time_signature: time,
        key_signature: key,
        tempo_bpm_milli,
        barline_left,
        barline_right,
        rehearsal_mark: rehearsal_mark.map(String::from),
        voices,
    }
}

fn sample_orchestra_score() -> FullScoreInput {
    let key_f = KeySignature {
        fifths: -1,
        mode: KeyMode::Major,
    };
    let ts_44 = TimeSignature::four_four();

    let flute = ScorePartData {
        part_id: String::from("flute_1"),
        display_name: String::from("第一长笛"),
        short_name: String::from("Fl. 1"),
        family: InstrumentFamily::Woodwind,
        clef: ClefKind::Treble,
        transposition: TranspositionPreset::ConcertC,
        is_concert_pitched: true,
        midi_channel: 0,
        include_in_full_score: true,
        include_in_part_batch: true,
        measures: vec![
            make_measure(
                1,
                key_f,
                ts_44,
                Some("A"),
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![note_ev(1, 0, 960, 72), note_ev(2, 960, 960, 74)],
            ),
            make_measure(
                2,
                key_f,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(3, 3840)],
            ),
            make_measure(
                3,
                key_f,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(4, 3840)],
            ),
            make_measure(
                4,
                key_f,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(5, 3840)],
            ),
            make_measure(
                5,
                key_f,
                ts_44,
                Some("B"),
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(6, 3840)],
            ),
            make_measure(
                6,
                key_f,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(7, 3840)],
            ),
            make_measure(
                7,
                key_f,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Final,
                vec![note_ev(8, 0, 3840, 77)],
            ),
        ],
    };

    let bb_clarinet = ScorePartData {
        part_id: String::from("bb_clarinet_1"),
        display_name: String::from("Bb 单簧管"),
        short_name: String::from("Bb Cl."),
        family: InstrumentFamily::Woodwind,
        clef: ClefKind::Treble,
        transposition: TranspositionPreset::BbClarinet,
        is_concert_pitched: true,
        midi_channel: 1,
        include_in_full_score: true,
        include_in_part_batch: true,
        measures: vec![
            make_measure(
                1,
                key_f,
                ts_44,
                Some("A"),
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![note_ev(101, 0, 1920, 60)],
            ),
            make_measure(
                2,
                key_f,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(102, 3840)],
            ),
            make_measure(
                3,
                key_f,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(103, 3840)],
            ),
            make_measure(
                4,
                key_f,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Double,
                vec![rest_ev(104, 3840)],
            ),
            make_measure(
                5,
                key_f,
                ts_44,
                Some("B"),
                None,
                BarlineKind::Double,
                BarlineKind::Single,
                vec![rest_ev(105, 3840)],
            ),
            make_measure(
                6,
                key_f,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(106, 3840)],
            ),
            make_measure(
                7,
                key_f,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Final,
                vec![note_ev(107, 0, 3840, 65)],
            ),
        ],
    };

    let f_horn = ScorePartData {
        part_id: String::from("f_horn_1"),
        display_name: String::from("F 圆号"),
        short_name: String::from("F Hn."),
        family: InstrumentFamily::Brass,
        clef: ClefKind::Treble,
        transposition: TranspositionPreset::FHorn,
        is_concert_pitched: true,
        midi_channel: 2,
        include_in_full_score: true,
        include_in_part_batch: true,
        measures: vec![make_measure(
            1,
            KeySignature::concert_c_major(),
            ts_44,
            Some("A"),
            None,
            BarlineKind::Single,
            BarlineKind::Final,
            vec![note_ev(201, 0, 3840, 60)],
        )],
    };

    let eb_alto_sax = ScorePartData {
        part_id: String::from("eb_alto_sax"),
        display_name: String::from("Eb 中音萨克斯"),
        short_name: String::from("Eb A. Sax."),
        family: InstrumentFamily::Woodwind,
        clef: ClefKind::Treble,
        transposition: TranspositionPreset::EbAltoSax,
        is_concert_pitched: true,
        midi_channel: 3,
        include_in_full_score: true,
        include_in_part_batch: true,
        measures: vec![make_measure(
            1,
            KeySignature::concert_c_major(),
            ts_44,
            Some("A"),
            None,
            BarlineKind::Single,
            BarlineKind::Final,
            vec![note_ev(301, 0, 3840, 60)],
        )],
    };

    let silent_perc = ScorePartData {
        part_id: String::from("perc_silent"),
        display_name: String::from("备用打击乐"),
        short_name: String::from("Perc."),
        family: InstrumentFamily::Percussion,
        clef: ClefKind::Percussion,
        transposition: TranspositionPreset::ConcertC,
        is_concert_pitched: true,
        midi_channel: 9,
        include_in_full_score: true,
        include_in_part_batch: false,
        measures: vec![make_measure(
            1,
            KeySignature::concert_c_major(),
            ts_44,
            None,
            None,
            BarlineKind::Single,
            BarlineKind::Final,
            vec![rest_ev(401, 3840)],
        )],
    };

    FullScoreInput {
        metadata: sample_metadata(),
        ppq: DEFAULT_PPQ,
        parts: vec![flute, bb_clarinet, f_horn, eb_alto_sax, silent_perc],
    }
}

#[test]
fn test_transposition_pitch_and_key_round_trip() -> Result<(), ScorePartExtractorError> {
    let presets = [
        TranspositionPreset::ConcertC,
        TranspositionPreset::BbClarinet,
        TranspositionPreset::BbTrumpet,
        TranspositionPreset::BbSopranoSax,
        TranspositionPreset::BbTenorSax,
        TranspositionPreset::BbBassClarinet,
        TranspositionPreset::FHorn,
        TranspositionPreset::FEnglishHorn,
        TranspositionPreset::EbAltoSax,
        TranspositionPreset::EbBaritoneSax,
        TranspositionPreset::EbClarinet,
        TranspositionPreset::AClarinet,
        TranspositionPreset::GAltoFlute,
        TranspositionPreset::DTrumpet,
    ];

    let concert_c = KeySignature::concert_c_major();
    for preset in presets {
        let rule = TranspositionRule::for_preset(preset);
        let written = sounding_to_written_midi(60, rule)?;
        let recovered = written_to_sounding_midi(written, rule)?;
        assert_eq!(recovered, 60);

        let written_key = transpose_key_signature_for_rule(concert_c, rule)?;
        assert!((MIN_KEY_FIFTHS..=MAX_KEY_FIFTHS).contains(&written_key.fifths));
        let recovered_key = written_to_concert_key_signature(written_key, rule)?;
        assert_eq!(recovered_key, concert_c);
    }

    assert_eq!(
        sounding_to_written_midi(
            60,
            TranspositionRule::for_preset(TranspositionPreset::BbClarinet)
        )?,
        62
    );
    assert_eq!(
        sounding_to_written_midi(
            60,
            TranspositionRule::for_preset(TranspositionPreset::FHorn)
        )?,
        67
    );
    assert_eq!(
        sounding_to_written_midi(
            60,
            TranspositionRule::for_preset(TranspositionPreset::EbAltoSax)
        )?,
        69
    );
    assert_eq!(
        transpose_key_signature_for_rule(
            KeySignature::new(-1, KeyMode::Major)?,
            TranspositionRule::for_preset(TranspositionPreset::BbTrumpet),
        )?
        .fifths,
        1
    );
    assert_eq!(
        transpose_key_signature_for_rule(
            concert_c,
            TranspositionRule::for_preset(TranspositionPreset::EbAltoSax),
        )?
        .fifths,
        3
    );
    assert_eq!(
        transpose_key_signature_for_rule(
            concert_c,
            TranspositionRule::for_preset(TranspositionPreset::FHorn),
        )?
        .fifths,
        1
    );
    Ok(())
}

#[test]
fn test_transposition_key_wrapping_and_pitch_bounds() -> Result<(), ScorePartExtractorError> {
    let key_b = KeySignature::new(5, KeyMode::Major)?;
    let eb_rule = TranspositionRule::for_preset(TranspositionPreset::EbAltoSax);
    let wrapped = transpose_key_signature_for_rule(key_b, eb_rule)?;
    assert_eq!(wrapped.fifths, -4);
    let recovered_b = written_to_concert_key_signature(wrapped, eb_rule)?;
    assert!(recovered_b.is_enharmonically_equal(key_b));

    let err_high = sounding_to_written_midi(120, eb_rule);
    assert!(matches!(
        err_high,
        Err(ScorePartExtractorError::PitchOutOfRange { .. })
    ));
    if let Err(err) = err_high {
        assert!(err.to_string().contains("移调后音高超出"));
    }

    let err_invalid = sounding_to_written_midi(128, eb_rule);
    assert!(matches!(
        err_invalid,
        Err(ScorePartExtractorError::InvalidMidiPitch(128))
    ));
    Ok(())
}

#[test]
fn test_extract_single_part_transposes_and_consolidates_rests()
-> Result<(), ScorePartExtractorError> {
    let score = sample_orchestra_score();
    let options = ExtractionOptions::default();

    let clarinet = extract_single_part(&score, "bb_clarinet_1", options)?;
    assert!(!clarinet.header.is_full_score);
    assert_eq!(clarinet.header.title, "第一交响序曲");
    assert_eq!(clarinet.header.composer, "林致远");
    assert_eq!(clarinet.header.transposition_label, "Bb 单簧管");
    assert_eq!(clarinet.header.quarter_bpm, 112);

    assert_eq!(clarinet.rehearsal_marks.len(), 2);
    assert_eq!(clarinet.rehearsal_marks[0].label, "A");
    assert_eq!(clarinet.rehearsal_marks[0].bar_index, 1);
    assert_eq!(clarinet.rehearsal_marks[1].label, "B");
    assert_eq!(clarinet.rehearsal_marks[1].bar_index, 5);

    assert_eq!(clarinet.consolidated_groups, 2);
    assert_eq!(clarinet.consolidated_bars, 5);
    assert_eq!(clarinet.rest_runs.get(&2).map(|r| r.bar_count), Some(3));
    assert_eq!(clarinet.rest_runs.get(&5).map(|r| r.bar_count), Some(2));

    let Some(part) = clarinet.parts.get("bb_clarinet_1") else {
        return Err(ScorePartExtractorError::PartNotFound(String::from(
            "bb_clarinet_1",
        )));
    };
    assert!(!part.is_concert_pitched);
    assert_eq!(part.measures.len(), 4);
    assert_eq!(part.measures[0].key_signature.fifths, 1);
    assert_eq!(
        part.measures[0].voices.get(&1).map(|v| v[0].pitch_midi),
        Some(62)
    );
    assert_eq!(
        part.measures[3].voices.get(&1).map(|v| v[0].pitch_midi),
        Some(67)
    );
    assert_eq!(clarinet.transposition_audit.len(), 2);
    assert_eq!(clarinet.transposition_audit[0].sounding_midi, 60);
    assert_eq!(clarinet.transposition_audit[0].written_midi, 62);
    Ok(())
}

#[test]
fn test_rest_consolidation_breaks_on_meter_key_and_tempo_changes()
-> Result<(), ScorePartExtractorError> {
    let ts_44 = TimeSignature::four_four();
    let ts_34 = TimeSignature::new(3, 4)?;
    let key_c = KeySignature::concert_c_major();
    let key_g = KeySignature::new(1, KeyMode::Major)?;

    let part = ScorePartData {
        part_id: String::from("trumpet_1"),
        display_name: String::from("小号"),
        short_name: String::from("Tpt."),
        family: InstrumentFamily::Brass,
        clef: ClefKind::Treble,
        transposition: TranspositionPreset::BbTrumpet,
        is_concert_pitched: true,
        midi_channel: 0,
        include_in_full_score: true,
        include_in_part_batch: true,
        measures: vec![
            make_measure(
                1,
                key_c,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(1, 3840)],
            ),
            make_measure(
                2,
                key_c,
                ts_44,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(2, 3840)],
            ),
            make_measure(
                3,
                key_c,
                ts_34,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(3, 2880)],
            ),
            make_measure(
                4,
                key_g,
                ts_34,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(4, 2880)],
            ),
            make_measure(
                5,
                key_g,
                ts_34,
                None,
                Some(132000),
                BarlineKind::Single,
                BarlineKind::Single,
                vec![rest_ev(5, 2880)],
            ),
            make_measure(
                6,
                key_g,
                ts_34,
                None,
                None,
                BarlineKind::Single,
                BarlineKind::Final,
                vec![rest_ev(6, 2880)],
            ),
        ],
    };
    let score = FullScoreInput {
        metadata: sample_metadata(),
        ppq: DEFAULT_PPQ,
        parts: vec![part],
    };
    let extracted = extract_single_part(&score, "trumpet_1", ExtractionOptions::default())?;
    assert_eq!(extracted.consolidated_groups, 2);
    assert_eq!(extracted.consolidated_bars, 4);
    assert_eq!(
        extracted
            .rest_runs
            .get(&1)
            .map(|r| (r.start_bar, r.end_bar, r.bar_count)),
        Some((1, 2, 2))
    );
    assert_eq!(
        extracted
            .rest_runs
            .get(&5)
            .map(|r| (r.start_bar, r.end_bar, r.bar_count)),
        Some((5, 6, 2))
    );
    Ok(())
}

#[test]
fn test_full_score_hide_empty_staves_and_batch_extract() -> Result<(), ScorePartExtractorError> {
    let score = sample_orchestra_score();
    let options = ExtractionOptions {
        hide_empty_staves: true,
        ..ExtractionOptions::default()
    };
    let full = extract_full_score(&score, options)?;
    assert!(full.header.is_full_score);
    assert_eq!(full.part_order.len(), 4);
    assert!(!full.parts.contains_key("perc_silent"));

    let batch = extract_batch_parts(&score, ExtractionOptions::default())?;
    assert_eq!(batch.len(), 4);
    assert_eq!(batch[0].header.part_id, "flute_1");
    assert_eq!(batch[1].header.part_id, "bb_clarinet_1");
    assert_eq!(batch[2].header.part_id, "f_horn_1");
    assert_eq!(batch[3].header.part_id, "eb_alto_sax");
    Ok(())
}

#[test]
fn test_deterministic_digest_verification() -> Result<(), ScorePartExtractorError> {
    let score = sample_orchestra_score();
    let opts = ExtractionOptions::default();
    let a = extract_single_part(&score, "bb_clarinet_1", opts)?;
    let b = extract_single_part(&score, "bb_clarinet_1", opts)?;
    assert_eq!(a.digest_hex.len(), 16);
    assert_eq!(a.digest_hex, b.digest_hex);
    assert_eq!(compute_extracted_digest_hex(&a), a.digest_hex);

    let mut mutated = score;
    mutated.metadata.quarter_bpm = 124;
    let c = extract_single_part(&mutated, "bb_clarinet_1", opts)?;
    assert_ne!(a.digest_hex, c.digest_hex);
    Ok(())
}

#[test]
fn test_filename_sanitization_safety() -> Result<(), ScorePartExtractorError> {
    assert_eq!(sanitize_part_filename("../dir/Bb Cl.:1*?")?, "dir_Bb_Cl._1");
    assert_eq!(sanitize_part_filename("CON")?, "part_CON");
    assert_eq!(sanitize_part_filename("nul.svg")?, "part_nul.svg");
    assert!(matches!(
        sanitize_part_filename(&format!("{}{}\\", '/', '/')),
        Err(ScorePartExtractorError::InvalidFilename(_))
    ));
    Ok(())
}

#[test]
fn test_validation_errors_in_simplified_chinese() {
    let empty = FullScoreInput {
        metadata: sample_metadata(),
        ppq: DEFAULT_PPQ,
        parts: Vec::new(),
    };
    let err = extract_full_score(&empty, ExtractionOptions::default());
    assert!(matches!(err, Err(ScorePartExtractorError::EmptyScore)));
    if let Err(e) = err {
        assert!(e.to_string().contains("空"));
    }

    let score = sample_orchestra_score();
    let bad_opts = ExtractionOptions {
        min_multi_rest_bars: 1,
        ..ExtractionOptions::default()
    };
    let err_rest = extract_single_part(&score, "flute_1", bad_opts);
    assert!(matches!(
        err_rest,
        Err(ScorePartExtractorError::InvalidMinRestBars(1))
    ));
    if let Err(e) = err_rest {
        assert!(e.to_string().contains("小于 2"));
    }

    let missing = extract_single_part(&score, "oboe_1", ExtractionOptions::default());
    assert!(matches!(
        missing,
        Err(ScorePartExtractorError::PartNotFound(_))
    ));
    if let Err(e) = missing {
        assert!(e.to_string().contains("未找到"));
    }
}
