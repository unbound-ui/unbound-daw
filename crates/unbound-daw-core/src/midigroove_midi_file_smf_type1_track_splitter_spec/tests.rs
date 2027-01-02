use super::{
    ChannelSplitScope, DiagnosticKind, GlobalMetaConflictPolicy, KeySignatureMeta, MetaEventKind,
    MidiEventPayload, OrphanNoteOffPolicy, OverlappingNotePolicy, PpqDivision, SmfDocument,
    SmfFormat, SourceTrack, SplitterConfig, SplitterError, TickRoundingMode, TimeSignatureMeta,
    TimedMidiEvent, TrackRole, UnpairedNoteOnPolicy, canonical_ppq, convert_tick_ppq, decode_vlq,
    drum_midi_channel, encode_vlq, split_smf_document,
};

fn ev(tick: u64, order_hint: u64, payload: MidiEventPayload) -> TimedMidiEvent {
    TimedMidiEvent {
        tick,
        order_hint,
        payload,
    }
}

fn note_on(ch: u8, pitch: u8, vel: u8) -> MidiEventPayload {
    MidiEventPayload::NoteOn {
        channel: ch,
        pitch,
        velocity: vel,
    }
}

fn note_off(ch: u8, pitch: u8, vel: u8) -> MidiEventPayload {
    MidiEventPayload::NoteOff {
        channel: ch,
        pitch,
        velocity: vel,
    }
}

fn ok_msg<T>(res: Result<T, SplitterError>) -> Result<T, String> {
    res.map_err(|e| format!("意外错误: {}", e))
}

#[test]
fn type0_multi_channel_splits_into_track0_and_channels() -> Result<(), String> {
    let doc = SmfDocument {
        format: SmfFormat::Type0,
        ppq: 480,
        tracks: vec![SourceTrack {
            name: Some(String::from("合并轨")),
            events: vec![
                ev(
                    0,
                    0,
                    MidiEventPayload::Meta(MetaEventKind::SetTempo {
                        us_per_quarter: 400_000,
                    }),
                ),
                ev(
                    0,
                    1,
                    MidiEventPayload::Meta(MetaEventKind::TimeSignature(TimeSignatureMeta {
                        numerator: 3,
                        denominator_power: 2,
                        clocks_per_metronome_click: 24,
                        thirty_seconds_per_quarter: 8,
                    })),
                ),
                ev(0, 2, note_on(0, 60, 100)),
                ev(240, 3, note_on(9, 36, 110)),
                ev(480, 4, note_off(0, 60, 0)),
                ev(480, 5, note_on(9, 36, 0)),
                ev(480, 6, MidiEventPayload::Meta(MetaEventKind::EndOfTrack)),
            ],
        }],
    };
    let result = ok_msg(split_smf_document(&doc, &SplitterConfig::default()))?;
    assert_eq!(result.report.output_format, SmfFormat::Type1);
    assert_eq!(result.report.source_ppq, 480);
    assert_eq!(result.report.target_ppq, canonical_ppq());
    assert_eq!(result.tracks[0].role, TrackRole::TempoMeta);
    assert_eq!(result.report.active_channels.len(), 2);
    assert_eq!(result.report.zero_velocity_note_on_count, 1);
    assert_eq!(result.report.resolved_note_count, 2);

    let ch0 = result
        .tracks
        .iter()
        .find(|t| t.channel == Some(0))
        .ok_or_else(|| String::from("缺少通道 0 轨道"))?;
    assert!(!ch0.is_drum_channel);
    assert_eq!(ch0.note_spans[0].start_tick, 0);
    assert_eq!(ch0.note_spans[0].end_tick, 960);

    let ch9 = result
        .tracks
        .iter()
        .find(|t| t.channel == Some(drum_midi_channel()))
        .ok_or_else(|| String::from("缺少打击乐通道 9 轨道"))?;
    assert!(ch9.is_drum_channel);
    assert_eq!(ch9.note_spans[0].start_tick, 480);
    assert_eq!(ch9.note_spans[0].end_tick, 960);
    Ok(())
}

#[test]
fn type1_extracts_global_meta_and_resolves_conflicts() -> Result<(), String> {
    let doc = SmfDocument {
        format: SmfFormat::Type1,
        ppq: 960,
        tracks: vec![
            SourceTrack {
                name: Some(String::from("主轨")),
                events: vec![
                    ev(
                        0,
                        0,
                        MidiEventPayload::Meta(MetaEventKind::SetTempo {
                            us_per_quarter: 500_000,
                        }),
                    ),
                    ev(0, 1, MidiEventPayload::Meta(MetaEventKind::EndOfTrack)),
                ],
            },
            SourceTrack {
                name: Some(String::from("钢琴")),
                events: vec![
                    ev(
                        0,
                        0,
                        MidiEventPayload::Meta(MetaEventKind::SetTempo {
                            us_per_quarter: 450_000,
                        }),
                    ),
                    ev(
                        960,
                        1,
                        MidiEventPayload::Meta(MetaEventKind::KeySignature(KeySignatureMeta {
                            sharps_flats: -2,
                            mode: 0,
                        })),
                    ),
                    ev(
                        0,
                        2,
                        MidiEventPayload::Meta(MetaEventKind::Lyric(String::from("啦"))),
                    ),
                    ev(0, 3, note_on(1, 64, 90)),
                    ev(960, 4, note_off(1, 64, 64)),
                ],
            },
        ],
    };

    let last_wins = ok_msg(split_smf_document(&doc, &SplitterConfig::default()))?;
    assert_eq!(last_wins.report.moved_global_meta_count, 2);
    assert_eq!(last_wins.report.deduplicated_meta_count, 1);
    let tempo_event = last_wins.tracks[0]
        .events
        .iter()
        .find_map(|e| match &e.payload {
            MidiEventPayload::Meta(MetaEventKind::SetTempo { us_per_quarter }) => {
                Some(*us_per_quarter)
            }
            _ => None,
        })
        .ok_or_else(|| String::from("Track 0 缺少速度事件"))?;
    assert_eq!(tempo_event, 450_000);

    let first_cfg = SplitterConfig {
        global_meta_conflict: GlobalMetaConflictPolicy::FirstWins,
        ..SplitterConfig::default()
    };
    let first_wins = ok_msg(split_smf_document(&doc, &first_cfg))?;
    let first_tempo = first_wins.tracks[0]
        .events
        .iter()
        .find_map(|e| match &e.payload {
            MidiEventPayload::Meta(MetaEventKind::SetTempo { us_per_quarter }) => {
                Some(*us_per_quarter)
            }
            _ => None,
        })
        .ok_or_else(|| String::from("Track 0 缺少速度事件"))?;
    assert_eq!(first_tempo, 500_000);
    assert!(
        first_wins
            .meta_attributions
            .iter()
            .any(|a| a.moved_to_track0 && a.deduplicated)
    );
    Ok(())
}

#[test]
fn ppq_conversion_and_rounding_modes() -> Result<(), String> {
    assert_eq!(
        ok_msg(convert_tick_ppq(480, 480, 960, TickRoundingMode::Nearest))?,
        960
    );
    assert_eq!(
        ok_msg(convert_tick_ppq(1, 384, 960, TickRoundingMode::Floor))?,
        2
    );
    assert_eq!(
        ok_msg(convert_tick_ppq(1, 384, 960, TickRoundingMode::Nearest))?,
        3
    );
    assert_eq!(
        ok_msg(convert_tick_ppq(1, 384, 960, TickRoundingMode::Ceil))?,
        3
    );
    assert_eq!(
        ok_msg(convert_tick_ppq(777, 960, 960, TickRoundingMode::Nearest))?,
        777
    );

    let smpte = PpqDivision::from_header_word(0xE728);
    assert!(matches!(
        smpte,
        Err(SplitterError::UnsupportedSmpteDivision {
            raw_division: 0xE728
        })
    ));
    let zero_ppq = PpqDivision::from_header_word(0);
    assert!(matches!(zero_ppq, Err(SplitterError::ZeroSourcePpq)));
    Ok(())
}

#[test]
fn unpaired_note_on_policies_behave_deterministically() -> Result<(), String> {
    let doc = SmfDocument {
        format: SmfFormat::Type1,
        ppq: 960,
        tracks: vec![
            SourceTrack {
                name: None,
                events: vec![
                    ev(0, 0, note_on(0, 60, 95)),
                    ev(480, 1, note_on(0, 64, 80)),
                    ev(960, 2, note_off(0, 64, 0)),
                ],
            },
            SourceTrack {
                name: None,
                events: vec![
                    ev(0, 0, note_on(1, 55, 90)),
                    ev(2400, 1, note_off(1, 55, 0)),
                ],
            },
        ],
    };

    let song_end = ok_msg(split_smf_document(
        &doc,
        &SplitterConfig {
            unpaired_note_on: UnpairedNoteOnPolicy::CloseAtSongEnd,
            ..SplitterConfig::default()
        },
    ))?;
    assert_eq!(song_end.report.auto_closed_note_on_count, 1);
    let ch0 = song_end
        .tracks
        .iter()
        .find(|t| t.channel == Some(0))
        .ok_or_else(|| String::from("缺少通道 0"))?;
    let c4 = ch0
        .note_spans
        .iter()
        .find(|s| s.pitch == 60)
        .ok_or_else(|| String::from("缺少音高 60"))?;
    assert!(c4.auto_closed);
    assert_eq!(c4.end_tick, 2400);

    let fixed = ok_msg(split_smf_document(
        &doc,
        &SplitterConfig {
            unpaired_note_on: UnpairedNoteOnPolicy::CloseWithFixedDuration(480),
            ..SplitterConfig::default()
        },
    ))?;
    let ch0_fixed = fixed
        .tracks
        .iter()
        .find(|t| t.channel == Some(0))
        .ok_or_else(|| String::from("缺少通道 0"))?;
    let c4_fixed = ch0_fixed
        .note_spans
        .iter()
        .find(|s| s.pitch == 60)
        .ok_or_else(|| String::from("缺少音高 60"))?;
    assert_eq!(c4_fixed.end_tick, 480);

    let dropped = ok_msg(split_smf_document(
        &doc,
        &SplitterConfig {
            unpaired_note_on: UnpairedNoteOnPolicy::DropUnpaired,
            ..SplitterConfig::default()
        },
    ))?;
    assert_eq!(dropped.report.dropped_note_on_count, 1);
    assert!(
        dropped
            .diagnostics
            .iter()
            .any(|d| d.kind == DiagnosticKind::DroppedUnpairedNoteOn)
    );

    let strict = split_smf_document(
        &doc,
        &SplitterConfig {
            unpaired_note_on: UnpairedNoteOnPolicy::Error,
            ..SplitterConfig::default()
        },
    );
    assert!(matches!(strict, Err(SplitterError::UnpairedNoteOn { .. })));
    Ok(())
}

#[test]
fn orphan_note_off_and_overlap_policies() -> Result<(), String> {
    let doc = SmfDocument {
        format: SmfFormat::Type0,
        ppq: 960,
        tracks: vec![SourceTrack {
            name: None,
            events: vec![
                ev(0, 0, note_off(2, 70, 0)),
                ev(120, 1, note_on(2, 60, 100)),
                ev(360, 2, note_on(2, 60, 105)),
                ev(720, 3, note_off(2, 60, 0)),
            ],
        }],
    };

    let dropped = ok_msg(split_smf_document(&doc, &SplitterConfig::default()))?;
    assert_eq!(dropped.report.dropped_orphan_note_off_count, 1);
    assert_eq!(dropped.report.overlap_closed_count, 1);
    assert_eq!(dropped.report.resolved_note_count, 2);

    let kept = ok_msg(split_smf_document(
        &doc,
        &SplitterConfig {
            orphan_note_off: OrphanNoteOffPolicy::KeepAsEvent,
            overlapping_notes: OverlappingNotePolicy::Lifo,
            ..SplitterConfig::default()
        },
    ))?;
    assert_eq!(kept.report.kept_orphan_note_off_count, 1);
    assert_eq!(kept.report.overlap_closed_count, 0);

    let strict = split_smf_document(
        &doc,
        &SplitterConfig {
            orphan_note_off: OrphanNoteOffPolicy::Error,
            ..SplitterConfig::default()
        },
    );
    assert!(matches!(strict, Err(SplitterError::OrphanNoteOff { .. })));
    Ok(())
}

#[test]
fn per_source_track_scope_and_fingerprint_determinism() -> Result<(), String> {
    let doc = SmfDocument {
        format: SmfFormat::Type1,
        ppq: 480,
        tracks: vec![
            SourceTrack {
                name: Some(String::from("左吉他")),
                events: vec![ev(0, 0, note_on(0, 64, 90)), ev(240, 1, note_off(0, 64, 0))],
            },
            SourceTrack {
                name: Some(String::from("右吉他")),
                events: vec![ev(0, 0, note_on(0, 67, 88)), ev(240, 1, note_off(0, 67, 0))],
            },
        ],
    };
    let cfg = SplitterConfig {
        split_scope: ChannelSplitScope::PerSourceTrackAndChannel,
        ..SplitterConfig::default()
    };
    let first = ok_msg(split_smf_document(&doc, &cfg))?;
    let second = ok_msg(split_smf_document(&doc, &cfg))?;
    assert_eq!(first.tracks.len(), 3);
    assert_eq!(first.report.fingerprint, second.report.fingerprint);
    assert!(first.tracks[1].name.contains("左吉他"));
    assert!(first.tracks[2].name.contains("右吉他"));
    Ok(())
}

#[test]
fn vlq_roundtrip_and_chinese_errors() -> Result<(), String> {
    for sample in [0_u32, 0x7F, 0x80, 0x3FFF, 0x4000, 0x0FFF_FFFF] {
        let mut bytes = Vec::new();
        encode_vlq(sample, &mut bytes);
        let (decoded, next) = ok_msg(decode_vlq(&bytes, 0))?;
        assert_eq!(decoded, sample);
        assert_eq!(next, bytes.len());
    }
    let bad = decode_vlq(&[0x81, 0x82], 0);
    assert!(matches!(bad, Err(SplitterError::InvalidVlqEncoding { .. })));

    let empty = SmfDocument {
        format: SmfFormat::Type1,
        ppq: 960,
        tracks: Vec::new(),
    };
    let err = split_smf_document(&empty, &SplitterConfig::default());
    match err {
        Err(e) => assert!(e.to_string().contains("轨道")),
        Ok(_) => return Err(String::from("空轨道列表应当报错")),
    }
    let bad_fmt = SmfFormat::from_u16(2);
    match bad_fmt {
        Err(e) => assert!(e.to_string().contains("格式")),
        Ok(_) => return Err(String::from("SMF Type 2 应当报错")),
    }
    Ok(())
}
