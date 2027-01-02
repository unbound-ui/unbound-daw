use super::*;

fn make_format0_multi_channel_bytes(use_running_status: bool) -> Result<Vec<u8>, SmfError> {
    let file = SmfFile {
        header: SmfHeader {
            format: SmfFormat::Format0,
            track_count: 1,
            division: TimeDivision::TicksPerQuarter(480),
        },
        tracks: vec![SmfTrack {
            events: vec![
                TrackEvent {
                    delta_ticks: 0,
                    kind: TrackEventKind::Meta(MetaEvent::Tempo(500_000)),
                },
                TrackEvent {
                    delta_ticks: 0,
                    kind: TrackEventKind::Meta(MetaEvent::TimeSignature {
                        numerator: 4,
                        denominator_power: 2,
                        clocks_per_click: 24,
                        thirty_seconds_per_quarter: 8,
                    }),
                },
                TrackEvent {
                    delta_ticks: 0,
                    kind: TrackEventKind::Meta(MetaEvent::KeySignature {
                        sharps_flats: -1,
                        minor: 0,
                    }),
                },
                TrackEvent {
                    delta_ticks: 0,
                    kind: TrackEventKind::Meta(MetaEvent::Marker(b"Intro".to_vec())),
                },
                TrackEvent {
                    delta_ticks: 0,
                    kind: TrackEventKind::Channel(ChannelMessage::NoteOn {
                        channel: 0,
                        key: 60,
                        velocity: 100,
                    }),
                },
                TrackEvent {
                    delta_ticks: 120,
                    kind: TrackEventKind::Channel(ChannelMessage::NoteOn {
                        channel: 0,
                        key: 64,
                        velocity: 90,
                    }),
                },
                TrackEvent {
                    delta_ticks: 120,
                    kind: TrackEventKind::Channel(ChannelMessage::NoteOn {
                        channel: 9,
                        key: 36,
                        velocity: 110,
                    }),
                },
                TrackEvent {
                    delta_ticks: 0,
                    kind: TrackEventKind::SysEx {
                        escape: false,
                        data: vec![0x7E, 0x7F, 0x09, 0x01, 0xF7],
                    },
                },
                TrackEvent {
                    delta_ticks: 240,
                    kind: TrackEventKind::Channel(ChannelMessage::NoteOn {
                        channel: 0,
                        key: 60,
                        velocity: 0,
                    }),
                },
                TrackEvent {
                    delta_ticks: 0,
                    kind: TrackEventKind::Channel(ChannelMessage::NoteOff {
                        channel: 0,
                        key: 64,
                        velocity: 64,
                    }),
                },
                TrackEvent {
                    delta_ticks: 0,
                    kind: TrackEventKind::Channel(ChannelMessage::NoteOff {
                        channel: 9,
                        key: 36,
                        velocity: 0,
                    }),
                },
                TrackEvent {
                    delta_ticks: 0,
                    kind: TrackEventKind::Meta(MetaEvent::EndOfTrack),
                },
            ],
        }],
    };
    encode_smf(&file, use_running_status)
}

#[test]
fn vlq_roundtrip_and_errors() -> Result<(), SmfError> {
    let cases = [
        (0u32, 1usize),
        (0x7F, 1),
        (0x80, 2),
        (0x3FFF, 2),
        (0x4000, 3),
        (0x001F_FFFF, 3),
        (0x0020_0000, 4),
        (0x0FFF_FFFF, 4),
    ];
    for (value, expected_len) in cases {
        let mut buf = Vec::new();
        let written = encode_vlq(value, &mut buf)?;
        assert_eq!(written, expected_len);
        assert_eq!(vlq_encoded_len(value)?, expected_len);
        let (decoded, next) = decode_vlq(&buf, 0, 0)?;
        assert_eq!(decoded, value);
        assert_eq!(next, buf.len());
    }
    let mut tmp = Vec::new();
    let too_big = encode_vlq(0x1000_0000, &mut tmp);
    assert!(matches!(too_big, Err(SmfError::VlqValueOutOfRange { .. })));
    assert!(matches!(
        vlq_encoded_len(0x1000_0000),
        Err(SmfError::VlqValueOutOfRange { .. })
    ));

    let overflow_bytes = [0x81u8, 0x80, 0x80, 0x80, 0x00];
    assert!(matches!(
        decode_vlq(&overflow_bytes, 0, 2),
        Err(SmfError::VlqOverflow { track_index: 2, .. })
    ));
    assert!(matches!(
        decode_vlq(&[0x81], 0, 1),
        Err(SmfError::UnexpectedEof { track_index: 1, .. })
    ));
    Ok(())
}

#[test]
fn running_status_compression_and_reset_on_sysex_meta() -> Result<(), SmfError> {
    let raw_plain = make_format0_multi_channel_bytes(false)?;
    let raw_rs = make_format0_multi_channel_bytes(true)?;
    assert!(raw_rs.len() < raw_plain.len());

    let cfg = SplitterConfig::default();
    let report = parse_smf(&raw_rs, &cfg)?;
    assert_eq!(report.running_status_reuses, 1);
    assert_eq!(report.tempo_changes, 1);
    assert_eq!(report.time_signature_changes, 1);
    assert_eq!(report.key_signature_changes, 1);
    assert!(report.channels_seen.contains(&0));
    assert!(report.channels_seen.contains(&9));

    let mut bad = Vec::new();
    bad.extend_from_slice(b"MThd");
    bad.extend_from_slice(&6u32.to_be_bytes());
    bad.extend_from_slice(&0u16.to_be_bytes());
    bad.extend_from_slice(&1u16.to_be_bytes());
    bad.extend_from_slice(&480u16.to_be_bytes());
    bad.extend_from_slice(b"MTrk");
    bad.extend_from_slice(&3u32.to_be_bytes());
    bad.extend_from_slice(&[0x00, 0x3C, 0x64]);
    let err = parse_smf(&bad, &cfg);
    assert!(matches!(err, Err(SmfError::InvalidRunningStatus { .. })));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("运行状态"));
    }
    Ok(())
}

#[test]
fn format0_split_strips_conductor_and_broadcasts_meta() -> Result<(), SmfError> {
    let raw = make_format0_multi_channel_bytes(true)?;
    let cfg = SplitterConfig {
        meta_broadcast: MetaBroadcastPolicy::BroadcastTempoAndMarkers,
        sysex_placement: SysExPlacement::DedicatedTrack,
        normalize_note_on_zero: true,
        align_tracks_to_end_tick: true,
        ..SplitterConfig::default()
    };
    let result = split_smf_to_format1(&raw, &cfg)?;
    assert_eq!(result.input_format, SmfFormat::Format0);
    assert_eq!(result.file.header.format, SmfFormat::Format1);
    assert_eq!(result.output_track_count, 4);
    assert_eq!(result.total_ticks, 480);
    assert_eq!(result.initial_tempo_us_per_quarter, 500_000);
    assert_eq!(result.broadcasted_meta_count, 8);
    assert_eq!(result.channel_tracks.get(&0), Some(&2));
    assert_eq!(result.channel_tracks.get(&9), Some(&3));
    assert!(result.encoded_fingerprint != 0);

    let conductor = &result.file.tracks[0];
    assert_eq!(conductor.track_name().as_deref(), Some("全局控制轨"));
    assert_eq!(conductor.total_ticks(), 480);
    let has_channel_in_conductor = conductor
        .events
        .iter()
        .any(|e| matches!(e.kind, TrackEventKind::Channel(_)));
    assert!(!has_channel_in_conductor);

    let sysex_track = &result.file.tracks[1];
    assert_eq!(sysex_track.track_name().as_deref(), Some("SysEx"));

    let ch0 = &result.file.tracks[2];
    assert_eq!(ch0.track_name().as_deref(), Some("通道 1"));
    let normalized_note_off = ch0.events.iter().any(|e| {
        matches!(
            e.kind,
            TrackEventKind::Channel(ChannelMessage::NoteOff {
                channel: 0,
                key: 60,
                velocity: 0
            })
        )
    });
    assert!(normalized_note_off);

    let ch9 = &result.file.tracks[3];
    assert_eq!(ch9.track_name().as_deref(), Some("打击乐通道 10"));

    let reencoded = encode_smf(&result.file, true)?;
    let reparsed = parse_smf(&reencoded, &SplitterConfig::default())?;
    assert_eq!(reparsed.file.header.format, SmfFormat::Format1);
    assert_eq!(reparsed.file.tracks.len(), 4);
    Ok(())
}

#[test]
fn truncation_fault_tolerance_recovers_events() -> Result<(), SmfError> {
    let mut raw = make_format0_multi_channel_bytes(false)?;
    let truncated_len = raw.len().saturating_sub(5);
    raw.truncate(truncated_len);

    let strict_cfg = SplitterConfig {
        truncation_mode: TruncationMode::Strict,
        ..SplitterConfig::default()
    };
    assert!(matches!(
        parse_smf(&raw, &strict_cfg),
        Err(SmfError::TruncatedTrackData { .. })
    ));

    let lenient_cfg = SplitterConfig {
        truncation_mode: TruncationMode::LenientRecover,
        sysex_placement: SysExPlacement::Drop,
        ..SplitterConfig::default()
    };
    let result = split_smf_to_format1(&raw, &lenient_cfg)?;
    assert!(!result.warnings.is_empty());
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.kind == WarningKind::TruncatedTrackData)
    );
    assert!(
        result
            .warnings
            .iter()
            .any(|w| w.kind == WarningKind::MissingEndOfTrack)
    );
    assert_eq!(result.file.header.format, SmfFormat::Format1);
    assert!(result.channels_used.contains(&0));
    assert!(result.channels_used.contains(&9));
    for track in &result.file.tracks {
        let last_is_eot = track
            .events
            .last()
            .is_some_and(|e| matches!(e.kind, TrackEventKind::Meta(MetaEvent::EndOfTrack)));
        assert!(last_is_eot);
    }
    Ok(())
}

#[test]
fn header_errors_smpte_division_and_format2_rejection() -> Result<(), SmfError> {
    assert!(matches!(parse_smf_header(&[]), Err(SmfError::EmptyInput)));
    assert!(matches!(
        parse_smf_header(b"MThd\x00\x00\x00\x06"),
        Err(SmfError::HeaderTooShort { .. })
    ));
    assert!(matches!(
        parse_smf_header(b"RIFF\x00\x00\x00\x06\x00\x00\x00\x01\x01\xe0"),
        Err(SmfError::InvalidHeaderMagic { .. })
    ));
    assert!(matches!(
        parse_smf_header(b"MThd\x00\x00\x00\x04\x00\x00\x00\x01\x01\xe0"),
        Err(SmfError::InvalidHeaderLength { length: 4 })
    ));
    assert!(matches!(
        parse_smf_header(b"MThd\x00\x00\x00\x06\x00\x03\x00\x01\x01\xe0"),
        Err(SmfError::UnsupportedFormat { format: 3 })
    ));
    assert!(matches!(
        parse_smf_header(b"MThd\x00\x00\x00\x06\x00\x00\x00\x00\x01\xe0"),
        Err(SmfError::ZeroTracks)
    ));
    assert!(matches!(
        TimeDivision::from_u16(0),
        Err(SmfError::ZeroDivision)
    ));

    let smpte = TimeDivision::Smpte {
        fps: -25,
        ticks_per_frame: 40,
    };
    let raw_div = smpte.to_u16()?;
    assert_eq!(TimeDivision::from_u16(raw_div)?, smpte);

    let f2 = SmfFile {
        header: SmfHeader {
            format: SmfFormat::Format2,
            track_count: 1,
            division: smpte,
        },
        tracks: vec![SmfTrack {
            events: vec![TrackEvent {
                delta_ticks: 0,
                kind: TrackEventKind::Meta(MetaEvent::EndOfTrack),
            }],
        }],
    };
    let f2_bytes = encode_smf(&f2, false)?;
    assert!(matches!(
        split_smf_to_format1(&f2_bytes, &SplitterConfig::default()),
        Err(SmfError::Format2NotSupported)
    ));

    let meta_tempo = MetaEvent::Tempo(500_000);
    assert_eq!(meta_tempo.tempo_bpm(), Some(120.0));
    let meta_ts = MetaEvent::TimeSignature {
        numerator: 6,
        denominator_power: 3,
        clocks_per_click: 24,
        thirty_seconds_per_quarter: 8,
    };
    assert_eq!(meta_ts.time_signature_denominator(), Some(8));
    assert!(MetaEvent::Tempo(0).validate().is_err());
    Ok(())
}

#[test]
fn format1_passthrough_and_global_broadcast_and_channel_validation() -> Result<(), SmfError> {
    let f1 = SmfFile {
        header: SmfHeader {
            format: SmfFormat::Format1,
            track_count: 2,
            division: TimeDivision::TicksPerQuarter(960),
        },
        tracks: vec![
            SmfTrack {
                events: vec![
                    TrackEvent {
                        delta_ticks: 0,
                        kind: TrackEventKind::Meta(MetaEvent::Tempo(400_000)),
                    },
                    TrackEvent {
                        delta_ticks: 0,
                        kind: TrackEventKind::Meta(MetaEvent::EndOfTrack),
                    },
                ],
            },
            SmfTrack {
                events: vec![
                    TrackEvent {
                        delta_ticks: 0,
                        kind: TrackEventKind::Channel(ChannelMessage::ProgramChange {
                            channel: 2,
                            program: 48,
                        }),
                    },
                    TrackEvent {
                        delta_ticks: 0,
                        kind: TrackEventKind::Channel(ChannelMessage::PolyAftertouch {
                            channel: 2,
                            key: 62,
                            pressure: 40,
                        }),
                    },
                    TrackEvent {
                        delta_ticks: 0,
                        kind: TrackEventKind::Channel(ChannelMessage::ControlChange {
                            channel: 2,
                            controller: 7,
                            value: 100,
                        }),
                    },
                    TrackEvent {
                        delta_ticks: 0,
                        kind: TrackEventKind::Channel(ChannelMessage::ChannelAftertouch {
                            channel: 2,
                            pressure: 30,
                        }),
                    },
                    TrackEvent {
                        delta_ticks: 0,
                        kind: TrackEventKind::Channel(ChannelMessage::PitchBend {
                            channel: 2,
                            value: 8192,
                        }),
                    },
                    TrackEvent {
                        delta_ticks: 0,
                        kind: TrackEventKind::Meta(MetaEvent::EndOfTrack),
                    },
                ],
            },
        ],
    };
    let bytes = encode_smf(&f1, true)?;
    let cfg = SplitterConfig {
        resplit_format1_channels: false,
        meta_broadcast: MetaBroadcastPolicy::BroadcastGlobalToAllTracks,
        ..SplitterConfig::default()
    };
    let res = split_smf_to_format1(&bytes, &cfg)?;
    assert_eq!(res.input_format, SmfFormat::Format1);
    assert_eq!(res.output_track_count, 2);
    assert_eq!(res.broadcasted_meta_count, 1);
    assert_eq!(res.initial_tempo_us_per_quarter, 400_000);

    let (with_rs, saved) = encode_smf_with_stats(&f1, true)?;
    assert!(saved == 0);
    assert!(!with_rs.is_empty());

    assert!(
        ChannelMessage::NoteOn {
            channel: 16,
            key: 60,
            velocity: 100,
        }
        .validate()
        .is_err()
    );
    assert!(
        ChannelMessage::PitchBend {
            channel: 0,
            value: 0x4000,
        }
        .validate()
        .is_err()
    );
    Ok(())
}
