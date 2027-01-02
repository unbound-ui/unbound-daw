use std::collections::BTreeSet;

use super::{
    ChannelEventKind, DuplicateMetaPolicy, MetaConflictPolicy, MetaEventKind, MidiChannel,
    SmfDivision, SmfDocument, SmfEvent, SmfFormat, SmfHeader, SmfSplitConfig, SmfSplitError,
    SmfTrack, SplitStrategy, SplitWarning, SysExEvent, SysExPlacement, TrackEventPayload,
    merge_conductor_meta_tracks, split_smf_to_type1, summarize_split_zh, validate_document,
    verify_split_invariants,
};

fn ch(raw: u8) -> MidiChannel {
    MidiChannel::new(raw)
        .ok()
        .unwrap_or_else(|| unreachable_channel())
}

fn unreachable_channel() -> MidiChannel {
    loop {}
}

fn note_on(tick: u64, channel: u8, note: u8, velocity: u8) -> SmfEvent {
    SmfEvent {
        abs_tick: tick,
        payload: TrackEventPayload::Channel {
            channel: ch(channel),
            kind: ChannelEventKind::NoteOn { note, velocity },
        },
    }
}

fn note_off(tick: u64, channel: u8, note: u8, velocity: u8) -> SmfEvent {
    SmfEvent {
        abs_tick: tick,
        payload: TrackEventPayload::Channel {
            channel: ch(channel),
            kind: ChannelEventKind::NoteOff { note, velocity },
        },
    }
}

fn tempo(tick: u64, micros_per_quarter: u32) -> SmfEvent {
    SmfEvent {
        abs_tick: tick,
        payload: TrackEventPayload::Meta(MetaEventKind::SetTempo { micros_per_quarter }),
    }
}

fn time_sig(tick: u64, numerator: u8, denominator_power: u8) -> SmfEvent {
    SmfEvent {
        abs_tick: tick,
        payload: TrackEventPayload::Meta(MetaEventKind::TimeSignature {
            numerator,
            denominator_power,
            clocks_per_click: 24,
            thirty_seconds_per_quarter: 8,
        }),
    }
}

fn eot(tick: u64) -> SmfEvent {
    SmfEvent {
        abs_tick: tick,
        payload: TrackEventPayload::Meta(MetaEventKind::EndOfTrack),
    }
}

fn sample_type0_doc() -> SmfDocument {
    SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type0,
            track_count: 1,
            division: SmfDivision::default(),
        },
        tracks: vec![SmfTrack {
            index: 0,
            name: Some(String::from("Single")),
            events: vec![
                tempo(0, 500_000),
                time_sig(0, 4, 2),
                note_on(0, 0, 60, 100),
                note_on(0, 9, 36, 110),
                note_off(480, 0, 60, 0),
                note_off(480, 9, 36, 0),
                note_on(960, 2, 64, 90),
                note_off(1440, 2, 64, 0),
                eot(1440),
            ],
        }],
    }
}

#[test]
fn type0_splits_into_conductor_and_sorted_channel_tracks() {
    let doc = sample_type0_doc();
    let config = SmfSplitConfig::default();
    let result = match split_smf_to_type1(&doc, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "拆轨失败：{err}");
            return;
        }
    };
    assert_eq!(result.document.header.format, SmfFormat::Type1);
    assert_eq!(result.document.tracks.len(), 4);
    assert_eq!(result.stats.conductor_meta_count, 2);
    assert_eq!(result.stats.channel_track_count, 3);
    assert_eq!(result.stats.moved_channel_events, 6);
    assert_eq!(result.stats.unclosed_note_count, 0);
    assert!(result.stats.active_channels.contains(&ch(0)));
    assert!(result.stats.active_channels.contains(&ch(2)));
    assert!(result.stats.active_channels.contains(&ch(9)));
    assert!(
        result.document.tracks[3]
            .name
            .as_deref()
            .is_some_and(|n| n.contains("打击乐"))
    );
    assert!(verify_split_invariants(&doc, &result, &config).is_ok());
}

#[test]
fn type1_merges_meta_and_channels_across_tracks() {
    let doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type1,
            track_count: 2,
            division: SmfDivision::Metrical { ppq: 960 },
        },
        tracks: vec![
            SmfTrack {
                index: 0,
                name: None,
                events: vec![
                    tempo(0, 500_000),
                    note_on(0, 1, 60, 90),
                    note_off(240, 1, 60, 0),
                    eot(240),
                ],
            },
            SmfTrack {
                index: 1,
                name: None,
                events: vec![
                    note_on(480, 1, 67, 95),
                    note_off(720, 1, 67, 0),
                    tempo(960, 400_000),
                    eot(960),
                ],
            },
        ],
    };
    let result = match split_smf_to_type1(&doc, &SmfSplitConfig::default()) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "拆轨失败：{err}");
            return;
        }
    };
    assert_eq!(result.document.tracks.len(), 2);
    assert_eq!(result.stats.conductor_meta_count, 2);
    assert_eq!(result.stats.moved_channel_events, 4);
}

#[test]
fn strategy_by_channel_and_source_preserves_separation() {
    let doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type1,
            track_count: 2,
            division: SmfDivision::Metrical { ppq: 960 },
        },
        tracks: vec![
            SmfTrack {
                index: 0,
                name: None,
                events: vec![note_on(0, 1, 60, 80), note_off(120, 1, 60, 0), eot(120)],
            },
            SmfTrack {
                index: 1,
                name: None,
                events: vec![note_on(0, 1, 64, 80), note_off(120, 1, 64, 0), eot(120)],
            },
        ],
    };
    let config = SmfSplitConfig {
        strategy: SplitStrategy::ByChannelAndSourceTrack,
        ..SmfSplitConfig::default()
    };
    let result = match split_smf_to_type1(&doc, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "拆轨失败：{err}");
            return;
        }
    };
    assert_eq!(result.stats.channel_track_count, 2);
    assert_eq!(result.document.tracks.len(), 3);
}

#[test]
fn meta_conflict_policies_behave_as_specified() {
    let tracks = vec![
        SmfTrack {
            index: 0,
            name: None,
            events: vec![tempo(0, 500_000), eot(0)],
        },
        SmfTrack {
            index: 1,
            name: None,
            events: vec![tempo(0, 400_000), eot(0)],
        },
    ];

    let rejected = merge_conductor_meta_tracks(
        &tracks,
        MetaConflictPolicy::Reject,
        DuplicateMetaPolicy::DeduplicateIdentical,
        true,
    );
    assert!(matches!(
        rejected,
        Err(SmfSplitError::MetaConflict {
            abs_tick: 0,
            meta_type: 0x51
        })
    ));

    let first = match merge_conductor_meta_tracks(
        &tracks,
        MetaConflictPolicy::KeepFirst,
        DuplicateMetaPolicy::DeduplicateIdentical,
        false,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "KeepFirst 失败：{err}");
            return;
        }
    };
    assert_eq!(first.0.events.len(), 1);
    assert_eq!(first.3, 1);
    assert!(matches!(
        first.0.events[0].payload,
        TrackEventPayload::Meta(MetaEventKind::SetTempo {
            micros_per_quarter: 500_000
        })
    ));

    let last = match merge_conductor_meta_tracks(
        &tracks,
        MetaConflictPolicy::KeepLast,
        DuplicateMetaPolicy::DeduplicateIdentical,
        false,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "KeepLast 失败：{err}");
            return;
        }
    };
    assert_eq!(last.0.events.len(), 1);
    assert_eq!(last.3, 1);
    assert!(matches!(
        last.0.events[0].payload,
        TrackEventPayload::Meta(MetaEventKind::SetTempo {
            micros_per_quarter: 400_000
        })
    ));
}

#[test]
fn duplicate_identical_meta_policy_deduplicates_or_keeps() {
    let tracks = vec![
        SmfTrack {
            index: 0,
            name: None,
            events: vec![tempo(0, 500_000), eot(0)],
        },
        SmfTrack {
            index: 1,
            name: None,
            events: vec![tempo(0, 500_000), eot(0)],
        },
    ];
    let dedup = match merge_conductor_meta_tracks(
        &tracks,
        MetaConflictPolicy::Reject,
        DuplicateMetaPolicy::DeduplicateIdentical,
        false,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "去重失败：{err}");
            return;
        }
    };
    assert_eq!(dedup.0.events.len(), 1);
    assert_eq!(dedup.2, 1);

    let kept = match merge_conductor_meta_tracks(
        &tracks,
        MetaConflictPolicy::Reject,
        DuplicateMetaPolicy::KeepAll,
        false,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "保留全部失败：{err}");
            return;
        }
    };
    assert_eq!(kept.0.events.len(), 2);
    assert_eq!(kept.2, 0);
}

#[test]
fn sysex_placement_modes_work() {
    let doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type0,
            track_count: 1,
            division: SmfDivision::default(),
        },
        tracks: vec![SmfTrack {
            index: 0,
            name: None,
            events: vec![
                SmfEvent {
                    abs_tick: 120,
                    payload: TrackEventPayload::SysEx(SysExEvent {
                        is_escaped: false,
                        data: vec![0x7E, 0x7F, 0x09, 0x01, 0xF7],
                    }),
                },
                note_on(240, 0, 60, 100),
                note_off(480, 0, 60, 0),
                eot(480),
            ],
        }],
    };

    let conductor_cfg = SmfSplitConfig {
        sysex_placement: SysExPlacement::ConductorTrack,
        ..SmfSplitConfig::default()
    };
    let r1 = split_smf_to_type1(&doc, &conductor_cfg);
    assert!(r1.is_ok());
    if let Ok(res) = r1 {
        assert_eq!(res.document.tracks.len(), 2);
        assert_eq!(res.stats.sysex_event_count, 1);
    }

    let dedicated_cfg = SmfSplitConfig {
        sysex_placement: SysExPlacement::DedicatedTrack,
        ..SmfSplitConfig::default()
    };
    let r2 = split_smf_to_type1(&doc, &dedicated_cfg);
    assert!(r2.is_ok());
    if let Ok(res) = r2 {
        assert_eq!(res.document.tracks.len(), 3);
        assert_eq!(res.document.tracks[2].name.as_deref(), Some("系统独占轨"));
    }

    let drop_cfg = SmfSplitConfig {
        sysex_placement: SysExPlacement::Drop,
        ..SmfSplitConfig::default()
    };
    let r3 = split_smf_to_type1(&doc, &drop_cfg);
    assert!(r3.is_ok());
    if let Ok(res) = r3 {
        assert_eq!(res.stats.sysex_event_count, 0);
        assert!(
            res.warnings
                .iter()
                .any(|w| matches!(w, SplitWarning::DroppedSysExCount { count: 1 }))
        );
    }
}

#[test]
fn note_pairing_warns_unclosed_and_orphan_note_off_and_accepts_vel0() {
    let doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type0,
            track_count: 1,
            division: SmfDivision::default(),
        },
        tracks: vec![SmfTrack {
            index: 0,
            name: None,
            events: vec![
                note_on(0, 0, 60, 100),
                note_on(120, 0, 60, 0),
                note_on(240, 0, 62, 100),
                note_off(360, 0, 65, 0),
                eot(360),
            ],
        }],
    };
    let result = match split_smf_to_type1(&doc, &SmfSplitConfig::default()) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "拆轨失败：{err}");
            return;
        }
    };
    assert_eq!(result.stats.unclosed_note_count, 1);
    assert!(result.warnings.iter().any(|w| matches!(
        w,
        SplitWarning::UnclosedNote {
            note: 62,
            start_tick: 240,
            ..
        }
    )));
    assert!(result.warnings.iter().any(|w| matches!(
        w,
        SplitWarning::OrphanNoteOff {
            note: 65,
            abs_tick: 360,
            ..
        }
    )));
}

#[test]
fn channel_filter_extracts_subset() {
    let doc = sample_type0_doc();
    let mut filter = BTreeSet::new();
    filter.insert(ch(9));
    let config = SmfSplitConfig {
        channel_filter: Some(filter),
        ..SmfSplitConfig::default()
    };
    let result = match split_smf_to_type1(&doc, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "过滤拆轨失败：{err}");
            return;
        }
    };
    assert_eq!(result.stats.channel_track_count, 1);
    assert_eq!(result.stats.moved_channel_events, 2);
    assert_eq!(result.stats.dropped_channel_events, 4);
}

#[test]
fn target_ppq_rescales_ticks_deterministically() {
    let doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type0,
            track_count: 1,
            division: SmfDivision::Metrical { ppq: 480 },
        },
        tracks: vec![SmfTrack {
            index: 0,
            name: None,
            events: vec![note_on(240, 0, 60, 100), note_off(480, 0, 60, 0), eot(480)],
        }],
    };
    let config = SmfSplitConfig {
        target_ppq: Some(960),
        include_channel_name_meta: false,
        ..SmfSplitConfig::default()
    };
    let result = match split_smf_to_type1(&doc, &config) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "重采样失败：{err}");
            return;
        }
    };
    assert_eq!(
        result.document.header.division,
        SmfDivision::Metrical { ppq: 960 }
    );
    assert_eq!(result.document.tracks[1].events[0].abs_tick, 480);
    assert_eq!(result.document.tracks[1].events[1].abs_tick, 960);
}

#[test]
fn validation_rejects_invalid_inputs_with_zh_errors() {
    let type2 = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type2,
            track_count: 0,
            division: SmfDivision::default(),
        },
        tracks: Vec::new(),
    };
    let err = validate_document(&type2);
    assert!(matches!(err, Err(SmfSplitError::UnsupportedFormatType2)));
    if let Err(e) = err {
        assert!(e.to_string().contains("不支持"));
    }

    let mismatch = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type1,
            track_count: 2,
            division: SmfDivision::default(),
        },
        tracks: vec![SmfTrack {
            index: 0,
            name: None,
            events: vec![eot(0)],
        }],
    };
    assert!(matches!(
        validate_document(&mismatch),
        Err(SmfSplitError::TrackCountMismatch { .. })
    ));

    let non_mono = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type0,
            track_count: 1,
            division: SmfDivision::default(),
        },
        tracks: vec![SmfTrack {
            index: 0,
            name: None,
            events: vec![note_on(100, 0, 60, 80), note_off(50, 0, 60, 0), eot(100)],
        }],
    };
    assert!(matches!(
        validate_document(&non_mono),
        Err(SmfSplitError::NonMonotonicTick { .. })
    ));

    let bad_byte = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type0,
            track_count: 1,
            division: SmfDivision::default(),
        },
        tracks: vec![SmfTrack {
            index: 0,
            name: None,
            events: vec![note_on(0, 0, 128, 80), eot(0)],
        }],
    };
    assert!(matches!(
        validate_document(&bad_byte),
        Err(SmfSplitError::InvalidDataByte { .. })
    ));
}

#[test]
fn fingerprint_is_deterministic_and_summary_is_zh() {
    let doc = sample_type0_doc();
    let cfg = SmfSplitConfig::default();
    let a = split_smf_to_type1(&doc, &cfg);
    let b = split_smf_to_type1(&doc, &cfg);
    if let (Ok(ra), Ok(rb)) = (a, b) {
        assert_eq!(ra.stats.fingerprint, rb.stats.fingerprint);
        let summary = summarize_split_zh(&ra);
        assert!(summary.contains("拆轨完成"));
        assert!(summary.contains("通道轨 3 条"));
    } else {
        assert!(false, "拆轨结果不应失败");
    }
}
