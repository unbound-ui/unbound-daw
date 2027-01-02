use super::*;

fn sample_format0_doc() -> SmfDocument {
    SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Format0,
            track_count: 1,
            division: TimeDivision::TicksPerQuarter(480),
        },
        tracks: vec![SmfTrack {
            index: 0,
            name: Some(String::from("主混合轨")),
            events: vec![
                SmfEvent {
                    tick: 0,
                    order: 0,
                    payload: SmfEventPayload::Meta(MetaEventKind::SetTempo {
                        micros_per_quarter: 500_000,
                    }),
                },
                SmfEvent {
                    tick: 0,
                    order: 1,
                    payload: SmfEventPayload::Meta(MetaEventKind::TimeSignature {
                        numerator: 4,
                        denominator_power: 2,
                        clocks_per_tick: 24,
                        thirty_seconds_per_quarter: 8,
                    }),
                },
                SmfEvent {
                    tick: 0,
                    order: 2,
                    payload: SmfEventPayload::Channel {
                        channel: 0,
                        kind: ChannelEventKind::ProgramChange { program: 0 },
                    },
                },
                SmfEvent {
                    tick: 0,
                    order: 3,
                    payload: SmfEventPayload::Channel {
                        channel: 0,
                        kind: ChannelEventKind::NoteOn {
                            key: 60,
                            velocity: 100,
                        },
                    },
                },
                SmfEvent {
                    tick: 120,
                    order: 4,
                    payload: SmfEventPayload::Channel {
                        channel: 2,
                        kind: ChannelEventKind::NoteOn {
                            key: 64,
                            velocity: 92,
                        },
                    },
                },
                SmfEvent {
                    tick: 240,
                    order: 5,
                    payload: SmfEventPayload::SysEx(vec![0x7E, 0x7F, 0x09, 0x01]),
                },
                SmfEvent {
                    tick: 480,
                    order: 6,
                    payload: SmfEventPayload::Channel {
                        channel: 0,
                        kind: ChannelEventKind::NoteOff {
                            key: 60,
                            velocity: 0,
                        },
                    },
                },
                SmfEvent {
                    tick: 480,
                    order: 7,
                    payload: SmfEventPayload::Channel {
                        channel: 2,
                        kind: ChannelEventKind::NoteOff {
                            key: 64,
                            velocity: 0,
                        },
                    },
                },
                SmfEvent {
                    tick: 480,
                    order: 8,
                    payload: SmfEventPayload::Meta(MetaEventKind::EndOfTrack),
                },
                SmfEvent {
                    tick: 480,
                    order: 9,
                    payload: SmfEventPayload::Meta(MetaEventKind::EndOfTrack),
                },
            ],
        }],
    }
}

#[test]
fn test_classify_meta_ownership() {
    assert_eq!(
        classify_meta_ownership(&MetaEventKind::SetTempo {
            micros_per_quarter: 500_000
        }),
        MetaOwnership::ConductorGlobal
    );
    assert_eq!(
        classify_meta_ownership(&MetaEventKind::KeySignature {
            sharps_flats: -2,
            is_minor: true,
        }),
        MetaOwnership::ConductorGlobal
    );
    assert_eq!(
        classify_meta_ownership(&MetaEventKind::TrackName(String::from("钢琴"))),
        MetaOwnership::TrackLocal
    );
    assert_eq!(
        classify_meta_ownership(&MetaEventKind::Lyric(String::from("测试"))),
        MetaOwnership::TrackLocal
    );
    assert_eq!(
        classify_meta_ownership(&MetaEventKind::EndOfTrack),
        MetaOwnership::TrackTerminator
    );
}

#[test]
fn test_split_format0_to_format1_and_merge_roundtrip() {
    let doc0 = sample_format0_doc();
    let split_policy = SplitPolicy::default();
    let split_result = split_format0_to_format1(&doc0, &split_policy);
    assert!(split_result.is_ok());
    let (doc1, split_report) = match split_result {
        Ok(value) => value,
        Err(_) => return,
    };

    assert_eq!(doc1.header.format, SmfFormat::Format1);
    assert_eq!(doc1.header.track_count, 3);
    assert_eq!(split_report.output_track_count, 3);
    assert_eq!(split_report.sysex_event_count, 1);
    assert_eq!(split_report.dropped_duplicate_eot_count, 1);
    assert!(split_report.channels_present.contains(&0));
    assert!(split_report.channels_present.contains(&2));
    assert_eq!(split_report.channel_event_counts.get(&0), Some(&3));
    assert_eq!(split_report.channel_event_counts.get(&2), Some(&2));

    let merge_policy = MergePolicy::default();
    let merge_result = merge_format1_to_format0(&doc1, &merge_policy);
    assert!(merge_result.is_ok());
    let (merged, merge_report) = match merge_result {
        Ok(value) => value,
        Err(_) => return,
    };

    assert_eq!(merged.header.format, SmfFormat::Format0);
    assert_eq!(merge_report.source_track_count, 3);
    assert_eq!(merge_report.sysex_events_kept, 1);
    assert_eq!(merge_report.conductor_meta_kept, 2);

    let parity = verify_roundtrip_event_parity(&doc0, &merged);
    assert!(parity.is_ok());
    if let Ok(report) = parity {
        assert!(report.is_matched);
        assert_eq!(report.original_channel_events, 5);
        assert_eq!(report.roundtripped_channel_events, 5);
        assert_eq!(report.original_sysex_events, 1);
        assert_eq!(report.roundtripped_sysex_events, 1);
    }
}

#[test]
fn test_channel_routing_and_extract_map() {
    let doc0 = sample_format0_doc();
    let doc1 = match split_format0_to_format1(&doc0, &SplitPolicy::default()) {
        Ok((doc, _)) => doc,
        Err(_) => return,
    };

    let rules = vec![ChannelRoutingRule {
        source_channel: 2,
        target_channel: 9,
        target_track: Some(1),
        port_override: Some(3),
    }];

    let routed = apply_channel_routing(&doc1, &rules);
    assert!(routed.is_ok());
    let routed_doc = match routed {
        Ok(doc) => doc,
        Err(_) => return,
    };

    let map = extract_channel_map(&routed_doc);
    assert!(map.is_ok());
    if let Ok(channel_map) = map {
        assert!(channel_map.get(&2).is_none());
        let ch9_tracks = channel_map.get(&9);
        assert!(ch9_tracks.is_some());
        if let Some(tracks) = ch9_tracks {
            assert!(tracks.contains(&1));
        }
    }
}

#[test]
fn test_audit_meta_ownership_conflict_strategies() {
    let doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Format1,
            track_count: 2,
            division: TimeDivision::TicksPerQuarter(480),
        },
        tracks: vec![
            SmfTrack {
                index: 0,
                name: Some(String::from("指挥轨")),
                events: vec![
                    SmfEvent {
                        tick: 0,
                        order: 0,
                        payload: SmfEventPayload::Meta(MetaEventKind::SetTempo {
                            micros_per_quarter: 500_000,
                        }),
                    },
                    SmfEvent {
                        tick: 0,
                        order: 1,
                        payload: SmfEventPayload::Meta(MetaEventKind::EndOfTrack),
                    },
                ],
            },
            SmfTrack {
                index: 1,
                name: Some(String::from("乐器轨")),
                events: vec![
                    SmfEvent {
                        tick: 0,
                        order: 0,
                        payload: SmfEventPayload::Meta(MetaEventKind::SetTempo {
                            micros_per_quarter: 400_000,
                        }),
                    },
                    SmfEvent {
                        tick: 0,
                        order: 1,
                        payload: SmfEventPayload::Meta(MetaEventKind::EndOfTrack),
                    },
                ],
            },
        ],
    };

    let keep_first = audit_meta_ownership(&doc, MetaConflictStrategy::KeepFirst);
    assert!(keep_first.is_ok());
    if let Ok(audit) = keep_first {
        assert_eq!(audit.misplaced_conductor_events, 1);
        assert_eq!(
            audit.resolved_global_meta.get(&0),
            Some(&vec![MetaEventKind::SetTempo {
                micros_per_quarter: 500_000
            }])
        );
    }

    let keep_last = audit_meta_ownership(&doc, MetaConflictStrategy::KeepLast);
    assert!(keep_last.is_ok());
    if let Ok(audit) = keep_last {
        assert_eq!(
            audit.resolved_global_meta.get(&0),
            Some(&vec![MetaEventKind::SetTempo {
                micros_per_quarter: 400_000
            }])
        );
    }

    let reject = audit_meta_ownership(&doc, MetaConflictStrategy::RejectConflict);
    assert!(matches!(reject, Err(SmfSplitError::MetaConflict { .. })));
}

#[test]
fn test_validation_errors_in_chinese() {
    let invalid_doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Format0,
            track_count: 1,
            division: TimeDivision::TicksPerQuarter(0),
        },
        tracks: vec![SmfTrack {
            index: 0,
            name: None,
            events: vec![],
        }],
    };
    let err = validate_document(&invalid_doc);
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("时间分辨率"));
    }

    let invalid_channel_doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Format0,
            track_count: 1,
            division: TimeDivision::TicksPerQuarter(480),
        },
        tracks: vec![SmfTrack {
            index: 0,
            name: None,
            events: vec![SmfEvent {
                tick: 0,
                order: 0,
                payload: SmfEventPayload::Channel {
                    channel: 16,
                    kind: ChannelEventKind::ProgramChange { program: 1 },
                },
            }],
        }],
    };
    let err = validate_document(&invalid_channel_doc);
    assert!(matches!(
        err,
        Err(SmfSplitError::InvalidChannel { channel: 16 })
    ));
}

#[test]
fn test_merge_strict_rejects_misplaced_conductor_meta() {
    let doc = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Format1,
            track_count: 2,
            division: TimeDivision::TicksPerQuarter(480),
        },
        tracks: vec![
            SmfTrack {
                index: 0,
                name: None,
                events: vec![SmfEvent {
                    tick: 0,
                    order: 0,
                    payload: SmfEventPayload::Meta(MetaEventKind::EndOfTrack),
                }],
            },
            SmfTrack {
                index: 1,
                name: None,
                events: vec![
                    SmfEvent {
                        tick: 0,
                        order: 0,
                        payload: SmfEventPayload::Meta(MetaEventKind::SetTempo {
                            micros_per_quarter: 500_000,
                        }),
                    },
                    SmfEvent {
                        tick: 0,
                        order: 1,
                        payload: SmfEventPayload::Meta(MetaEventKind::EndOfTrack),
                    },
                ],
            },
        ],
    };

    let policy = MergePolicy {
        strict_format1_conductor_first: true,
        ..MergePolicy::default()
    };
    let result = merge_format1_to_format0(&doc, &policy);
    assert!(matches!(
        result,
        Err(SmfSplitError::MisplacedConductorMeta { track_index: 1, .. })
    ));
}
