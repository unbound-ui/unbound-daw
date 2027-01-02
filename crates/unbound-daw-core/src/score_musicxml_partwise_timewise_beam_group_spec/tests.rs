use super::*;

fn sample_note(id: u64, pitch_midi: u8, duration: i64, voice: u32, staff: u8) -> ScoreEvent {
    ScoreEvent {
        id,
        kind: VoiceEventKind::Note {
            pitch_midi,
            is_chord: false,
        },
        duration,
        voice,
        staff,
        beams: Vec::new(),
        is_grace: false,
    }
}

fn sample_chord_note(id: u64, pitch_midi: u8, duration: i64, voice: u32, staff: u8) -> ScoreEvent {
    ScoreEvent {
        id,
        kind: VoiceEventKind::Note {
            pitch_midi,
            is_chord: true,
        },
        duration,
        voice,
        staff,
        beams: Vec::new(),
        is_grace: false,
    }
}

fn sample_rest(id: u64, duration: i64, voice: u32, staff: u8) -> ScoreEvent {
    ScoreEvent {
        id,
        kind: VoiceEventKind::Rest,
        duration,
        voice,
        staff,
        beams: Vec::new(),
        is_grace: false,
    }
}

fn sample_backup(id: u64, duration: i64, voice: u32, staff: u8) -> ScoreEvent {
    ScoreEvent {
        id,
        kind: VoiceEventKind::Backup,
        duration,
        voice,
        staff,
        beams: Vec::new(),
        is_grace: false,
    }
}

fn sample_forward(id: u64, duration: i64, voice: u32, staff: u8) -> ScoreEvent {
    ScoreEvent {
        id,
        kind: VoiceEventKind::Forward,
        duration,
        voice,
        staff,
        beams: Vec::new(),
        is_grace: false,
    }
}

fn sample_partwise_score() -> ScorePartwise {
    let attrs = MeasureAttributes {
        divisions: 2,
        time_signature: TimeSignature {
            beats: 4,
            beat_type: 4,
        },
    };
    let mut e1 = sample_note(1, 60, 1, 1, 1);
    e1.beams.push(BeamTag {
        level: 1,
        kind: BeamKind::Begin,
    });
    let mut e2 = sample_note(2, 62, 1, 1, 1);
    e2.beams.push(BeamTag {
        level: 1,
        kind: BeamKind::End,
    });
    let e3 = sample_note(3, 64, 2, 1, 1);
    let e4 = sample_rest(4, 4, 1, 1);
    let b1 = sample_backup(5, 8, 2, 1);
    let v2 = sample_note(6, 48, 8, 2, 1);

    ScorePartwise {
        title: String::from("双声部测试谱"),
        parts: vec![
            PartInfo {
                id: String::from("P1"),
                name: String::from("钢琴"),
            },
            PartInfo {
                id: String::from("P2"),
                name: String::from("大提琴"),
            },
        ],
        part_data: vec![
            PartwisePart {
                id: String::from("P1"),
                measures: vec![
                    PartwiseMeasure {
                        number: String::from("1"),
                        attributes: Some(attrs),
                        events: vec![e1, e2, e3, e4, b1, v2],
                    },
                    PartwiseMeasure {
                        number: String::from("2"),
                        attributes: None,
                        events: vec![sample_note(7, 67, 8, 1, 1)],
                    },
                ],
            },
            PartwisePart {
                id: String::from("P2"),
                measures: vec![
                    PartwiseMeasure {
                        number: String::from("1"),
                        attributes: Some(attrs),
                        events: vec![sample_note(10, 43, 8, 1, 1)],
                    },
                    PartwiseMeasure {
                        number: String::from("2"),
                        attributes: None,
                        events: vec![sample_note(11, 45, 8, 1, 1)],
                    },
                ],
            },
        ],
    }
}

#[test]
fn roundtrip_partwise_timewise_is_lossless() {
    let original = sample_partwise_score();
    let timewise = match partwise_to_timewise(&original) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "转置失败: {}", err);
            return;
        }
    };
    assert_eq!(timewise.measures.len(), 2);
    assert_eq!(timewise.measures[0].number, "1");
    assert_eq!(timewise.measures[0].parts.len(), 2);
    assert_eq!(timewise.measures[0].parts[0].part_id, "P1");
    assert_eq!(timewise.measures[0].parts[1].part_id, "P2");

    let back = match timewise_to_partwise(&timewise) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "反向转置失败: {}", err);
            return;
        }
    };
    assert_eq!(back, original);
}

#[test]
fn reject_duplicate_part_id_and_measure_mismatch() {
    let mut bad = sample_partwise_score();
    bad.parts[1].id = String::from("P1");
    assert_eq!(
        partwise_to_timewise(&bad),
        Err(MusicXmlTransposeError::DuplicatePartId(String::from("P1")))
    );

    let mut mismatch = sample_partwise_score();
    mismatch.part_data[1].measures.pop();
    assert_eq!(
        partwise_to_timewise(&mismatch),
        Err(MusicXmlTransposeError::PartMeasureMismatch {
            part_id: String::from("P2"),
            expected: 2,
            actual: 1,
        })
    );
}

#[test]
fn reject_measure_number_mismatch() {
    let mut bad = sample_partwise_score();
    bad.part_data[1].measures[1].number = String::from("2a");
    assert_eq!(
        partwise_to_timewise(&bad),
        Err(MusicXmlTransposeError::MeasureNumberMismatch {
            part_id: String::from("P2"),
            measure_index: 1,
            expected: String::from("2"),
            actual: String::from("2a"),
        })
    );
}

#[test]
fn align_multivoice_backup_forward_and_chord() {
    let ts = TimeSignature {
        beats: 4,
        beat_type: 4,
    };
    let events = vec![
        sample_note(1, 60, 2, 1, 1),
        sample_chord_note(2, 64, 2, 1, 1),
        sample_forward(3, 2, 1, 1),
        sample_note(4, 67, 4, 1, 1),
        sample_backup(5, 8, 2, 1),
        sample_note(6, 48, 4, 2, 1),
        sample_rest(7, 4, 2, 1),
    ];

    let aligned = match align_measure_events("P1", "1", 2, Some(ts), &events) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "对齐失败: {}", err);
            return;
        }
    };
    assert_eq!(aligned.expected_measure_ticks, Some(8));
    assert_eq!(aligned.total_ticks, 8);
    assert_eq!(aligned.final_cursor, 8);
    assert_eq!(aligned.events[0].start_tick, 0);
    assert_eq!(aligned.events[1].start_tick, 0);
    assert_eq!(aligned.events[3].start_tick, 4);
    assert_eq!(aligned.events[5].start_tick, 0);
    assert_eq!(aligned.events[6].start_tick, 4);
    assert_eq!(aligned.voice_reports.get(&1).map(|r| r.note_count), Some(3));
    assert_eq!(aligned.voice_reports.get(&2).map(|r| r.rest_count), Some(1));
}

#[test]
fn reject_backup_before_measure_start() {
    let events = vec![sample_note(1, 60, 2, 1, 1), sample_backup(2, 4, 1, 1)];
    assert_eq!(
        align_measure_events("P1", "1", 2, None, &events),
        Err(MusicXmlTransposeError::InvalidBackupOffset {
            part_id: String::from("P1"),
            measure_number: String::from("1"),
            cursor: 2,
            backup: 4,
        })
    );
}

#[test]
fn canonicalize_backup_sequence_preserves_alignment() {
    let raw = vec![
        sample_forward(1, 2, 1, 1),
        sample_note(2, 67, 2, 1, 1),
        sample_backup(3, 4, 2, 1),
        sample_note(4, 48, 4, 2, 1),
        sample_backup(5, 4, 1, 1),
        sample_note(6, 60, 2, 1, 1),
        sample_chord_note(7, 64, 2, 1, 1),
    ];
    let canon = match canonicalize_backup_sequence("P1", "1", 2, &raw) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "规范化失败: {}", err);
            return;
        }
    };
    let aligned_raw = match align_measure_events("P1", "1", 2, None, &raw) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "原始对齐失败: {}", err);
            return;
        }
    };
    let aligned_canon = match align_measure_events("P1", "1", 2, None, &canon) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "规范化对齐失败: {}", err);
            return;
        }
    };
    assert_eq!(aligned_raw.total_ticks, aligned_canon.total_ticks);
    let mut raw_notes: Vec<(u64, i64, u32)> = aligned_raw
        .events
        .iter()
        .filter(|e| matches!(e.kind, VoiceEventKind::Note { .. }))
        .map(|e| (e.id, e.start_tick, e.voice))
        .collect();
    let mut canon_notes: Vec<(u64, i64, u32)> = aligned_canon
        .events
        .iter()
        .filter(|e| matches!(e.kind, VoiceEventKind::Note { .. }))
        .map(|e| (e.id, e.start_tick, e.voice))
        .collect();
    raw_notes.sort();
    canon_notes.sort();
    assert_eq!(raw_notes, canon_notes);
}

#[test]
fn validate_beams_accepts_nested_and_hooks() {
    let mut n1 = sample_note(1, 60, 1, 1, 1);
    n1.beams = vec![
        BeamTag {
            level: 1,
            kind: BeamKind::Begin,
        },
        BeamTag {
            level: 2,
            kind: BeamKind::ForwardHook,
        },
    ];
    let mut n2 = sample_note(2, 62, 1, 1, 1);
    n2.beams = vec![
        BeamTag {
            level: 1,
            kind: BeamKind::Continue,
        },
        BeamTag {
            level: 2,
            kind: BeamKind::Begin,
        },
    ];
    let mut n3 = sample_note(3, 64, 1, 1, 1);
    n3.beams = vec![
        BeamTag {
            level: 1,
            kind: BeamKind::End,
        },
        BeamTag {
            level: 2,
            kind: BeamKind::End,
        },
    ];
    let aligned = match align_measure_events("P1", "1", 4, None, &[n1, n2, n3]) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "对齐失败: {}", err);
            return;
        }
    };
    let summary = match validate_measure_beams(&aligned) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "符尾校验失败: {}", err);
            return;
        }
    };
    assert_eq!(summary.groups.len(), 2);
    assert_eq!(summary.hook_count, 1);
    assert_eq!(summary.max_level_used, 2);
}

#[test]
fn reject_unclosed_and_level_one_hook_beams() {
    let mut open = sample_note(1, 60, 1, 1, 1);
    open.beams.push(BeamTag {
        level: 1,
        kind: BeamKind::Begin,
    });
    let aligned_open = match align_measure_events("P1", "1", 2, None, &[open]) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "对齐失败: {}", err);
            return;
        }
    };
    assert_eq!(
        validate_measure_beams(&aligned_open),
        Err(MusicXmlTransposeError::UnclosedBeam {
            part_id: String::from("P1"),
            measure_number: String::from("1"),
            voice: 1,
            staff: 1,
            level: 1,
        })
    );

    let mut bad_hook = sample_note(2, 62, 1, 1, 1);
    bad_hook.beams.push(BeamTag {
        level: 1,
        kind: BeamKind::BackwardHook,
    });
    let aligned_hook = match align_measure_events("P1", "1", 2, None, &[bad_hook]) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "对齐失败: {}", err);
            return;
        }
    };
    assert!(matches!(
        validate_measure_beams(&aligned_hook),
        Err(MusicXmlTransposeError::InvalidBeamTransition { .. })
    ));
}

#[test]
fn auto_beam_groups_compound_meter_6_8_and_apply() {
    let ts = TimeSignature {
        beats: 6,
        beat_type: 8,
    };
    let mut events = vec![
        sample_note(1, 60, 1, 1, 1),
        sample_note(2, 62, 1, 1, 1),
        sample_note(3, 64, 1, 1, 1),
        sample_note(4, 65, 1, 1, 1),
        sample_note(5, 67, 1, 1, 1),
        sample_note(6, 69, 1, 1, 1),
    ];
    let aligned = match align_measure_events("P1", "1", 2, Some(ts), &events) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "对齐失败: {}", err);
            return;
        }
    };
    let groups = match compute_auto_beam_groups(&aligned, ts) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "自动分组失败: {}", err);
            return;
        }
    };
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].event_ids, vec![1, 2, 3]);
    assert_eq!(groups[1].event_ids, vec![4, 5, 6]);

    let apply_res = apply_beam_groups(&mut events, &groups);
    assert_eq!(apply_res, Ok(()));
    assert_eq!(
        events[0].beams,
        vec![BeamTag {
            level: 1,
            kind: BeamKind::Begin
        }]
    );
    assert_eq!(
        events[1].beams,
        vec![BeamTag {
            level: 1,
            kind: BeamKind::Continue
        }]
    );
    assert_eq!(
        events[2].beams,
        vec![BeamTag {
            level: 1,
            kind: BeamKind::End
        }]
    );
}

#[test]
fn validate_full_partwise_and_timewise_consistency() {
    let partwise = sample_partwise_score();
    let report = match validate_partwise_score(&partwise) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "一致性校验失败: {}", err);
            return;
        }
    };
    assert_eq!(report.part_count, 2);
    assert_eq!(report.measure_count, 2);
    assert_eq!(report.total_beam_groups, 1);
    assert_eq!(report.total_backups, 1);
    assert_eq!(report.total_forwards, 0);

    let timewise = match partwise_to_timewise(&partwise) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "转置失败: {}", err);
            return;
        }
    };
    let report_tw = validate_timewise_score(&timewise);
    assert_eq!(report_tw, Ok(report));
}
