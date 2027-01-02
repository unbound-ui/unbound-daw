use super::*;

#[test]
fn vlq_roundtrip_boundaries() -> Result<(), SmfSpecError> {
    let cases = [
        (0u32, vec![0x00]),
        (0x40, vec![0x40]),
        (0x7F, vec![0x7F]),
        (0x80, vec![0x81, 0x00]),
        (0x2000, vec![0xC0, 0x00]),
        (0x3FFF, vec![0xFF, 0x7F]),
        (0x4000, vec![0x81, 0x80, 0x00]),
        (0x1F_FFFF, vec![0xFF, 0xFF, 0x7F]),
        (0x20_0000, vec![0x81, 0x80, 0x80, 0x00]),
        (0x0FFF_FFFF, vec![0xFF, 0xFF, 0xFF, 0x7F]),
    ];
    for (value, expected) in cases {
        let encoded = encode_vlq_vec(value)?;
        assert_eq!(encoded, expected);
        assert_eq!(vlq_byte_len(value)?, expected.len());
        let (decoded, next) = decode_vlq(&encoded, 0)?;
        assert_eq!(decoded, value);
        assert_eq!(next, encoded.len());
    }
    Ok(())
}

#[test]
fn vlq_rejects_invalid_streams() {
    assert_eq!(
        encode_vlq_vec(0x1000_0000),
        Err(SmfSpecError::VlqOverflow { value: 0x1000_0000 })
    );
    assert_eq!(
        decode_vlq(&[], 0),
        Err(SmfSpecError::VlqTruncated { offset: 0 })
    );
    assert_eq!(
        decode_vlq(&[0x81], 0),
        Err(SmfSpecError::VlqTruncated { offset: 1 })
    );
    assert_eq!(
        decode_vlq(&[0x80, 0x01], 0),
        Err(SmfSpecError::VlqNonCanonical { offset: 0 })
    );
    assert_eq!(
        decode_vlq(&[0x81, 0x81, 0x81, 0x81, 0x00], 0),
        Err(SmfSpecError::VlqTooLong {
            offset: 0,
            bytes: 5,
        })
    );
}

#[test]
fn header_and_division_roundtrip_and_errors() -> Result<(), SmfSpecError> {
    let h0 = SmfHeader {
        format: SmfFormat::Type0,
        track_count: 1,
        division: SmfDivision::TicksPerQuarterNote(480),
    };
    let raw0 = h0.encode()?;
    assert_eq!(SmfHeader::decode(&raw0)?, h0);

    let h1 = SmfHeader {
        format: SmfFormat::Type1,
        track_count: 4,
        division: SmfDivision::SmpteFrames {
            fps: -25,
            ticks_per_frame: 40,
        },
    };
    let raw1 = h1.encode()?;
    assert_eq!(SmfHeader::decode(&raw1)?, h1);

    assert_eq!(
        SmfFormat::from_u16(2),
        Err(SmfSpecError::InvalidFormat { raw: 2 })
    );
    assert_eq!(
        SmfDivision::from_raw(0),
        Err(SmfSpecError::InvalidDivision { raw: 0 })
    );
    assert_eq!(
        SmfDivision::SmpteFrames {
            fps: -20,
            ticks_per_frame: 40,
        }
        .to_raw(),
        Err(SmfSpecError::InvalidDivision {
            raw: u16::from_be_bytes([(-20i8) as u8, 40]),
        })
    );
    let bad_type0 = SmfHeader {
        format: SmfFormat::Type0,
        track_count: 2,
        division: SmfDivision::TicksPerQuarterNote(480),
    };
    assert_eq!(
        bad_type0.validate(),
        Err(SmfSpecError::Type0TrackCountMismatch { count: 2 })
    );
    let bad_type1 = SmfHeader {
        format: SmfFormat::Type1,
        track_count: 0,
        division: SmfDivision::TicksPerQuarterNote(480),
    };
    assert_eq!(bad_type1.validate(), Err(SmfSpecError::EmptyTrackList));
    assert!(SmfHeader::decode(b"MThd").is_err());
    Ok(())
}

#[test]
fn channel_and_meta_messages_roundtrip_and_errors() -> Result<(), SmfSpecError> {
    let msgs = [
        ChannelMessage::NoteOff {
            channel: 0,
            key: 60,
            velocity: 40,
        },
        ChannelMessage::NoteOn {
            channel: 1,
            key: 64,
            velocity: 100,
        },
        ChannelMessage::PolyPressure {
            channel: 2,
            key: 67,
            pressure: 55,
        },
        ChannelMessage::ControlChange {
            channel: 3,
            controller: 7,
            value: 112,
        },
        ChannelMessage::ProgramChange {
            channel: 4,
            program: 12,
        },
        ChannelMessage::ChannelPressure {
            channel: 5,
            pressure: 80,
        },
        ChannelMessage::PitchBend {
            channel: 6,
            value: 0x2401,
        },
    ];
    for msg in msgs {
        msg.validate()?;
        let data = msg.data_bytes();
        let (decoded, next) = ChannelMessage::decode(msg.status_byte(), &data, 0)?;
        assert_eq!(decoded, msg);
        assert_eq!(next, data.len());
    }
    assert_eq!(
        ChannelMessage::NoteOn {
            channel: 16,
            key: 60,
            velocity: 100,
        }
        .validate(),
        Err(SmfSpecError::ChannelOutOfRange { channel: 16 })
    );
    assert_eq!(
        ChannelMessage::NoteOn {
            channel: 0,
            key: 128,
            velocity: 100,
        }
        .validate(),
        Err(SmfSpecError::DataByteOutOfRange {
            byte: 128,
            offset: 0,
        })
    );
    assert_eq!(
        ChannelMessage::PitchBend {
            channel: 0,
            value: 0x4000,
        }
        .validate(),
        Err(SmfSpecError::EventPayloadInvalid {
            reason: "弯音值超出 14 位有效范围",
        })
    );
    assert_eq!(
        MetaEvent::decode_body(0x80, &[]),
        Err(SmfSpecError::UnsupportedMetaEvent { meta_type: 0x80 })
    );
    let raw_meta = MetaEvent::Raw {
        meta_type: 0x05,
        data: vec![0x41, 0x42],
    };
    assert_eq!(
        MetaEvent::decode_body(raw_meta.meta_type(), &raw_meta.encode_body()?)?,
        raw_meta
    );
    Ok(())
}

#[test]
fn running_status_compression_and_reset_on_meta_and_sysex() -> Result<(), SmfSpecError> {
    let track = SmfTrack::new(vec![
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Meta(MetaEvent::SetTempo(500_000)),
        },
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Channel(ChannelMessage::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
            }),
        },
        DeltaEvent {
            delta_ticks: 120,
            kind: SmfEventKind::Channel(ChannelMessage::NoteOn {
                channel: 0,
                key: 64,
                velocity: 96,
            }),
        },
        DeltaEvent {
            delta_ticks: 120,
            kind: SmfEventKind::SysEx {
                prefix: 0xF0,
                payload: vec![0x7E, 0x7F, 0x09, 0x01, 0xF7],
            },
        },
        DeltaEvent {
            delta_ticks: 60,
            kind: SmfEventKind::Channel(ChannelMessage::NoteOn {
                channel: 0,
                key: 67,
                velocity: 90,
            }),
        },
        DeltaEvent {
            delta_ticks: 60,
            kind: SmfEventKind::Channel(ChannelMessage::NoteOn {
                channel: 0,
                key: 72,
                velocity: 88,
            }),
        },
        DeltaEvent {
            delta_ticks: 120,
            kind: SmfEventKind::Meta(MetaEvent::EndOfTrack),
        },
    ]);
    let (compressed, comp_stats) = track.encode_chunk(true)?;
    let (uncompressed, raw_stats) = track.encode_chunk(false)?;
    assert_eq!(comp_stats.status_bytes_omitted, 2);
    assert_eq!(raw_stats.status_bytes_omitted, 0);
    assert_eq!(compressed.len() + 2, uncompressed.len());

    let (decoded, consumed, dec_stats) = SmfTrack::decode_chunk(&compressed, 0)?;
    assert_eq!(consumed, compressed.len());
    assert_eq!(decoded, track);
    assert_eq!(dec_stats.status_bytes_omitted, 2);
    assert_eq!(decoded.total_ticks()?, 480);

    let mut running = RunningStatusState::new();
    assert_eq!(running.active(), None);
    let mut buf = Vec::new();
    let _ = running.encode_channel(
        &ChannelMessage::ProgramChange {
            channel: 1,
            program: 5,
        },
        true,
        &mut buf,
    )?;
    assert_eq!(running.active(), Some(0xC1));
    running.reset();
    assert_eq!(running.active(), None);
    Ok(())
}

#[test]
fn merge_type1_to_type0_and_split_by_channel_and_track_name() -> Result<(), SmfSpecError> {
    let conductor = SmfTrack::new(vec![
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Meta(MetaEvent::TrackName(String::from("指挥轨"))),
        },
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Meta(MetaEvent::TimeSignature {
                numerator: 4,
                denominator_power: 2,
                clocks_per_click: 24,
                thirty_seconds_per_quarter: 8,
            }),
        },
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Meta(MetaEvent::SetTempo(500_000)),
        },
        DeltaEvent {
            delta_ticks: 960,
            kind: SmfEventKind::Meta(MetaEvent::EndOfTrack),
        },
    ]);
    let piano = SmfTrack::new(vec![
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Meta(MetaEvent::TrackName(String::from("钢琴"))),
        },
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Channel(ChannelMessage::NoteOn {
                channel: 0,
                key: 60,
                velocity: 100,
            }),
        },
        DeltaEvent {
            delta_ticks: 480,
            kind: SmfEventKind::Channel(ChannelMessage::NoteOff {
                channel: 0,
                key: 60,
                velocity: 0,
            }),
        },
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Channel(ChannelMessage::NoteOn {
                channel: 0,
                key: 60,
                velocity: 92,
            }),
        },
        DeltaEvent {
            delta_ticks: 480,
            kind: SmfEventKind::Channel(ChannelMessage::NoteOff {
                channel: 0,
                key: 60,
                velocity: 0,
            }),
        },
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Meta(MetaEvent::EndOfTrack),
        },
    ]);
    let bass = SmfTrack::new(vec![
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Meta(MetaEvent::TrackName(String::from("贝斯"))),
        },
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Channel(ChannelMessage::NoteOn {
                channel: 2,
                key: 36,
                velocity: 110,
            }),
        },
        DeltaEvent {
            delta_ticks: 960,
            kind: SmfEventKind::Channel(ChannelMessage::NoteOff {
                channel: 2,
                key: 36,
                velocity: 0,
            }),
        },
        DeltaEvent {
            delta_ticks: 0,
            kind: SmfEventKind::Meta(MetaEvent::EndOfTrack),
        },
    ]);
    let type1 = SmfDocument {
        header: SmfHeader {
            format: SmfFormat::Type1,
            track_count: 3,
            division: SmfDivision::TicksPerQuarterNote(480),
        },
        tracks: vec![conductor, piano, bass],
    };
    let (bytes, enc_stats) = type1.encode(true)?;
    assert_eq!(enc_stats.len(), 3);
    let (decoded_t1, dec_stats) = SmfDocument::decode(&bytes)?;
    assert_eq!(decoded_t1, type1);
    assert_eq!(dec_stats.len(), 3);

    let (merged, merge_report) = merge_type1_to_type0(
        &type1,
        &MergeOptions {
            preserve_track_names: true,
            emit_running_status: true,
            dedup_end_of_track: true,
        },
    )?;
    assert_eq!(merged.header.format, SmfFormat::Type0);
    assert_eq!(merged.tracks.len(), 1);
    assert_eq!(merge_report.source_tracks, 3);
    assert_eq!(merge_report.end_of_track_folded, 3);
    assert_eq!(merge_report.total_ticks, 960);

    let abs_merged = merged.tracks[0].to_absolute(0)?;
    let at_480: Vec<&SmfEventKind> = abs_merged
        .iter()
        .filter(|ev| ev.abs_tick == 480)
        .map(|ev| &ev.kind)
        .collect();
    assert_eq!(at_480.len(), 2);
    assert!(matches!(
        at_480[0],
        SmfEventKind::Channel(ChannelMessage::NoteOff {
            channel: 0,
            key: 60,
            ..
        })
    ));
    assert!(matches!(
        at_480[1],
        SmfEventKind::Channel(ChannelMessage::NoteOn {
            channel: 0,
            key: 60,
            ..
        })
    ));

    let (split_ch, split_ch_report) = split_type0_to_type1(&merged, SplitPolicy::ByChannel)?;
    assert_eq!(split_ch.header.format, SmfFormat::Type1);
    assert_eq!(split_ch_report.output_tracks, 3);
    assert_eq!(split_ch_report.summaries[0].channel, None);
    assert_eq!(split_ch_report.summaries[1].channel, Some(0));
    assert_eq!(split_ch_report.summaries[2].channel, Some(2));
    assert_eq!(split_ch_report.total_events, 14);

    let (split_name, split_name_report) = split_type0_to_type1(&merged, SplitPolicy::ByTrackName)?;
    assert_eq!(split_name.header.format, SmfFormat::Type1);
    assert_eq!(split_name_report.output_tracks, 3);
    assert!(split_name_report.total_events >= 10);
    Ok(())
}

#[test]
fn error_display_messages_are_chinese_and_non_empty() {
    let errors = [
        SmfSpecError::VlqOverflow { value: 99 },
        SmfSpecError::VlqTruncated { offset: 2 },
        SmfSpecError::VlqTooLong {
            offset: 1,
            bytes: 5,
        },
        SmfSpecError::VlqNonCanonical { offset: 0 },
        SmfSpecError::UnexpectedEndOfTrack { offset: 4 },
        SmfSpecError::InvalidHeader { reason: "错误" },
        SmfSpecError::InvalidDivision { raw: 0 },
        SmfSpecError::InvalidFormat { raw: 9 },
        SmfSpecError::InvalidTrackChunk {
            track_index: 0,
            reason: "错误",
        },
        SmfSpecError::InvalidStatusByte {
            status: 0xF1,
            offset: 3,
        },
        SmfSpecError::RunningStatusUnavailable { offset: 0 },
        SmfSpecError::ChannelOutOfRange { channel: 16 },
        SmfSpecError::DataByteOutOfRange {
            byte: 0x80,
            offset: 1,
        },
        SmfSpecError::EventPayloadInvalid { reason: "错误" },
        SmfSpecError::Type0TrackCountMismatch { count: 2 },
        SmfSpecError::EmptyTrackList,
        SmfSpecError::TickOverflow {
            base: u64::MAX,
            delta: 1,
        },
        SmfSpecError::MissingEndOfTrack { track_index: 1 },
        SmfSpecError::UnsupportedMetaEvent { meta_type: 0xFF },
    ];
    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn decode_rejects_running_status_without_prior_status_and_missing_eot() {
    let mut bad_rs = Vec::new();
    bad_rs.extend_from_slice(b"MTrk");
    bad_rs.extend_from_slice(&3u32.to_be_bytes());
    bad_rs.extend_from_slice(&[0x00, 0x3C, 0x64]);
    assert_eq!(
        SmfTrack::decode_chunk(&bad_rs, 0),
        Err(SmfSpecError::RunningStatusUnavailable { offset: 1 })
    );

    let mut no_eot = Vec::new();
    no_eot.extend_from_slice(b"MTrk");
    no_eot.extend_from_slice(&4u32.to_be_bytes());
    no_eot.extend_from_slice(&[0x00, 0x90, 0x3C, 0x64]);
    assert_eq!(
        SmfTrack::decode_chunk(&no_eot, 0),
        Err(SmfSpecError::MissingEndOfTrack { track_index: 0 })
    );
}
