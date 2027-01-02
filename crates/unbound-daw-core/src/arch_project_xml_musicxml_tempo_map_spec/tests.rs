use super::*;

fn basic_parts() -> BTreeSet<String> {
    let mut set = BTreeSet::new();
    set.insert("P1".to_string());
    set.insert("P2".to_string());
    set
}

fn sample_score() -> MusicXmlScoreSpec {
    MusicXmlScoreSpec {
        total_measures: 2,
        part_ids: basic_parts(),
        time_signatures: vec![
            TimeSignatureChange {
                measure: 1,
                offset_divisions: 0,
                signature: TimeSignature {
                    beats: 4,
                    beat_type: 4,
                    symbol: TimeSymbol::Common,
                },
            },
            TimeSignatureChange {
                measure: 2,
                offset_divisions: 0,
                signature: TimeSignature {
                    beats: 3,
                    beat_type: 4,
                    symbol: TimeSymbol::Normal,
                },
            },
        ],
        part_measures: vec![
            PartMeasureInput {
                part_id: "P1".to_string(),
                measure: 1,
                divisions: 480,
                implicit: false,
                forward_divisions: 0,
                note_divisions: 1920,
                backup_divisions: 0,
            },
            PartMeasureInput {
                part_id: "P2".to_string(),
                measure: 1,
                divisions: 4,
                implicit: false,
                forward_divisions: 8,
                note_divisions: 12,
                backup_divisions: 4,
            },
            PartMeasureInput {
                part_id: "P1".to_string(),
                measure: 2,
                divisions: 480,
                implicit: false,
                forward_divisions: 0,
                note_divisions: 1440,
                backup_divisions: 0,
            },
            PartMeasureInput {
                part_id: "P2".to_string(),
                measure: 2,
                divisions: 4,
                implicit: false,
                forward_divisions: 0,
                note_divisions: 12,
                backup_divisions: 0,
            },
        ],
        tempo_inputs: vec![
            TempoMarkInput {
                measure: 1,
                divisions: 480,
                position_divisions: 0,
                sound: Some(SoundTempoMark {
                    tempo_bpm: 120.0,
                    offset_divisions: 0,
                }),
                metronome: Some(MetronomeMark {
                    beat_unit: BeatUnit::Quarter,
                    beat_unit_dots: 0,
                    per_minute: 120.0,
                    parentheses: false,
                }),
            },
            TempoMarkInput {
                measure: 2,
                divisions: 480,
                position_divisions: 0,
                sound: None,
                metronome: Some(MetronomeMark {
                    beat_unit: BeatUnit::Quarter,
                    beat_unit_dots: 1,
                    per_minute: 60.0,
                    parentheses: false,
                }),
            },
        ],
        policy: TempoConsistencyPolicy::default(),
    }
}

#[test]
fn beat_unit_and_dotted_conversion() {
    let dotted_quarter = BeatUnit::from_musicxml("quarter");
    assert_eq!(dotted_quarter, Ok(BeatUnit::Quarter));
    let mark = MetronomeMark {
        beat_unit: BeatUnit::Quarter,
        beat_unit_dots: 1,
        per_minute: 80.0,
        parentheses: false,
    };
    let q_bpm = mark.effective_quarter_bpm();
    assert_eq!(q_bpm, Ok(120.0));

    let half_mark = MetronomeMark {
        beat_unit: BeatUnit::Half,
        beat_unit_dots: 0,
        per_minute: 60.0,
        parentheses: true,
    };
    assert_eq!(half_mark.effective_quarter_bpm(), Ok(120.0));
}

#[test]
fn build_full_tempo_map_and_seconds() {
    let spec = sample_score();
    let report = match validate_and_build_tempo_map(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "验证应通过：{err}");
            return;
        }
    };
    assert_eq!(report.total_ticks, 6720);
    assert_eq!(report.measure_start_ticks.get(&1), Some(&0));
    assert_eq!(report.measure_start_ticks.get(&2), Some(&3840));
    assert_eq!(report.tempo_events.len(), 2);
    assert_eq!(
        report.tempo_events[0].source,
        TempoSource::SoundAndMetronome
    );
    assert_eq!(report.tempo_events[1].quarter_bpm, 90.0);

    let secs_m2 = tick_to_seconds(3840, 960, &report.tempo_events);
    assert_eq!(secs_m2, Ok(2.0));
    let secs_end = tick_to_seconds(6720, 960, &report.tempo_events);
    assert_eq!(secs_end, Ok(4.0));
}

#[test]
fn detect_sound_and_metronome_mismatch() {
    let input = TempoMarkInput {
        measure: 1,
        divisions: 480,
        position_divisions: 0,
        sound: Some(SoundTempoMark {
            tempo_bpm: 120.0,
            offset_divisions: 0,
        }),
        metronome: Some(MetronomeMark {
            beat_unit: BeatUnit::Quarter,
            beat_unit_dots: 0,
            per_minute: 132.0,
            parentheses: false,
        }),
    };
    let policy = TempoConsistencyPolicy::default();
    let mut warnings = Vec::new();
    let res = reconcile_tempo_mark(&input, &policy, 0, &mut warnings);
    assert!(matches!(res, Err(MusicXmlTempoError::TempoMismatch { .. })));

    let mut lenient = policy;
    lenient.reject_on_mismatch = false;
    lenient.prefer_metronome = true;
    let ok = reconcile_tempo_mark(&input, &lenient, 0, &mut warnings);
    assert!(matches!(ok, Ok(ev) if (ev.quarter_bpm - 132.0).abs() < 1e-9));
    assert_eq!(warnings.len(), 1);
}

#[test]
fn validate_time_signature_errors() {
    let bad_beats = TimeSignature {
        beats: 0,
        beat_type: 4,
        symbol: TimeSymbol::Normal,
    };
    assert!(matches!(
        bad_beats.validate(),
        Err(MusicXmlTempoError::InvalidTimeSignatureBeats { beats: 0 })
    ));

    let bad_type = TimeSignature {
        beats: 3,
        beat_type: 6,
        symbol: TimeSymbol::Normal,
    };
    assert!(matches!(
        bad_type.validate(),
        Err(MusicXmlTempoError::InvalidTimeSignatureBeatType { beat_type: 6 })
    ));

    let bad_symbol = TimeSignature {
        beats: 3,
        beat_type: 4,
        symbol: TimeSymbol::Cut,
    };
    assert!(matches!(
        bad_symbol.validate(),
        Err(MusicXmlTempoError::TimeSymbolMismatch { .. })
    ));
}

#[test]
fn detect_mid_measure_and_out_of_order_changes() {
    let mid = vec![TimeSignatureChange {
        measure: 1,
        offset_divisions: 240,
        signature: TimeSignature::four_four(),
    }];
    assert!(matches!(
        validate_time_signature_changes(&mid, 2),
        Err(MusicXmlTempoError::MidMeasureTimeSignatureChange { .. })
    ));

    let unordered = vec![
        TimeSignatureChange {
            measure: 2,
            offset_divisions: 0,
            signature: TimeSignature::four_four(),
        },
        TimeSignatureChange {
            measure: 1,
            offset_divisions: 0,
            signature: TimeSignature::four_four(),
        },
    ];
    assert!(matches!(
        validate_time_signature_changes(&unordered, 2),
        Err(MusicXmlTempoError::OutOfOrderTimeSignature { .. })
    ));
}

#[test]
fn detect_cross_part_pickup_mismatch_and_negative_cursor() {
    let mut spec = sample_score();
    spec.part_measures[0].implicit = true;
    spec.part_measures[0].note_divisions = 960;
    let res = validate_and_build_tempo_map(&spec);
    assert!(matches!(
        res,
        Err(MusicXmlTempoError::CrossPartDurationMismatch { measure: 1, .. })
    ));

    let mut neg_spec = sample_score();
    neg_spec.part_measures[1].backup_divisions = 30;
    let neg_res = validate_and_build_tempo_map(&neg_spec);
    assert!(matches!(
        neg_res,
        Err(MusicXmlTempoError::NegativeCursor { measure: 1, .. })
    ));
}

#[test]
fn error_messages_are_chinese() {
    let err = MusicXmlTempoError::ZeroDivisions;
    assert_eq!(err.to_string(), "MusicXML 分度 divisions 不能为 0");
    let err2 = MusicXmlTempoError::MissingInitialTimeSignature;
    assert_eq!(err2.to_string(), "第 1 小节缺少初始拍号定义");
}
