use super::{
    Data128Status, EndpointKey, GroupRoutingTable, JrClockTracker, Midi1ChannelVoiceMessage,
    Midi1VoiceKind, Midi2ChannelVoiceMessage, Midi2VoiceKind, OwnedUmpPayload, PerNoteKey,
    RouteTargetId, UmpDecodedMessage, UmpError, UmpMessageType, UmpPacketDispatcher, UmpPacketView,
    UmpStreamDecoder, UtilityMessage, downscale_midi2_to_midi1, scale_u7_to_u16, scale_u7_to_u32,
    scale_u14_to_u32, scale_u16_to_u7, scale_u32_to_u7, scale_u32_to_u14,
    ump_word_count_from_header, ump_word_count_from_mt, upscale_midi1_to_midi2,
};

fn must_ok<T, E: std::fmt::Display>(result: Result<T, E>) -> Result<T, String> {
    match result {
        Ok(value) => Ok(value),
        Err(err) => Err(format!("预期成功但收到错误：{err}")),
    }
}

fn must_some<T>(value: Option<T>, message: &str) -> Result<T, String> {
    match value {
        Some(inner) => Ok(inner),
        None => Err(message.to_string()),
    }
}

#[test]
fn test_ump_word_length_and_zero_copy_decoding() -> Result<(), String> {
    assert_eq!(must_ok(ump_word_count_from_mt(0x0))?, 1);
    assert_eq!(must_ok(ump_word_count_from_mt(0x1))?, 1);
    assert_eq!(must_ok(ump_word_count_from_mt(0x2))?, 1);
    assert_eq!(must_ok(ump_word_count_from_mt(0x4))?, 2);
    assert_eq!(must_ok(ump_word_count_from_mt(0x5))?, 4);
    assert_eq!(ump_word_count_from_header(0x4090_3C00), 2);
    assert_eq!(ump_word_count_from_header(0x5004_01AA), 4);
    assert_eq!(UmpMessageType::Utility.raw_value(), 0x0);
    assert_eq!(UmpMessageType::SystemRealTimeAndCommon.raw_value(), 0x1);
    assert_eq!(UmpMessageType::Midi1ChannelVoice.raw_value(), 0x2);
    assert_eq!(UmpMessageType::Data64.raw_value(), 0x3);
    assert_eq!(UmpMessageType::Midi2ChannelVoice.raw_value(), 0x4);
    assert_eq!(UmpMessageType::Data128.raw_value(), 0x5);

    let stream: [u32; 9] = [
        0x0020_1234,
        0x12F8_0000,
        0x2391_3C64,
        0x4592_3C03,
        0xC000_0456,
        0x5104_07AA,
        0xBBCC_DD00,
        0x0000_0000,
        0x0000_0000,
    ];

    let mut decoder = UmpStreamDecoder::new(&stream);
    assert_eq!(decoder.remaining_words(), 9);

    let pkt0 = must_some(must_ok(decoder.next_packet())?, "缺少第1包")?;
    assert_eq!(pkt0.message_type(), UmpMessageType::Utility);
    assert_eq!(pkt0.group(), None);
    assert_eq!(pkt0.words(), &stream[0..1]);
    assert_eq!(
        must_ok(pkt0.decode())?,
        UmpDecodedMessage::Utility(UtilityMessage::JrTimestamp {
            timestamp_16: 0x1234,
        })
    );

    let pkt1 = must_some(must_ok(decoder.next_packet())?, "缺少第2包")?;
    assert_eq!(pkt1.message_type(), UmpMessageType::SystemRealTimeAndCommon);
    assert_eq!(pkt1.group(), Some(2));
    assert_eq!(pkt1.words(), &stream[1..2]);
    let decoded1 = must_ok(pkt1.decode())?;
    assert!(matches!(decoded1, UmpDecodedMessage::System(sys) if sys.status == 0xF8));

    let pkt2 = must_some(must_ok(decoder.next_packet())?, "缺少第3包")?;
    assert_eq!(pkt2.message_type(), UmpMessageType::Midi1ChannelVoice);
    assert_eq!(pkt2.group(), Some(3));
    let decoded2 = must_ok(pkt2.decode())?;
    assert!(matches!(
        decoded2,
        UmpDecodedMessage::Midi1ChannelVoice(Midi1ChannelVoiceMessage {
            group: 3,
            channel: 1,
            kind: Midi1VoiceKind::NoteOn {
                note: 60,
                velocity_7: 100
            }
        })
    ));

    let pkt3 = must_some(must_ok(decoder.next_packet())?, "缺少第4包")?;
    assert_eq!(pkt3.message_type(), UmpMessageType::Midi2ChannelVoice);
    assert_eq!(pkt3.words(), &stream[3..5]);
    let decoded3 = must_ok(pkt3.decode())?;
    assert!(matches!(
        decoded3,
        UmpDecodedMessage::Midi2ChannelVoice(Midi2ChannelVoiceMessage {
            group: 5,
            channel: 2,
            kind: Midi2VoiceKind::NoteOn {
                note: 60,
                attribute_type: 3,
                velocity_16: 0xC000,
                attribute_data: 0x0456
            }
        })
    ));

    let pkt4 = must_some(must_ok(decoder.next_packet())?, "缺少第5包")?;
    assert_eq!(pkt4.message_type(), UmpMessageType::Data128);
    assert_eq!(pkt4.words(), &stream[5..9]);
    let decoded4 = must_ok(pkt4.decode())?;
    match decoded4 {
        UmpDecodedMessage::Data128(d128) => {
            assert_eq!(d128.group, 1);
            assert_eq!(d128.status, Data128Status::SysEx8Complete);
            assert_eq!(d128.byte_count, 4);
            assert_eq!(d128.stream_id, 7);
            assert_eq!(d128.extract_payload(), vec![0xAA, 0xBB, 0xCC, 0xDD]);
        }
        other => return Err(format!("预期128位数据报文，实际得到：{other:?}")),
    }

    assert!(must_ok(decoder.next_packet())?.is_none());
    assert_eq!(decoder.remaining_words(), 0);
    Ok(())
}

#[test]
fn test_midi1_midi2_precision_scaling_roundtrip() -> Result<(), String> {
    assert_eq!(must_ok(scale_u7_to_u16(0x00))?, 0x0000);
    assert_eq!(must_ok(scale_u7_to_u16(0x40))?, 0x8000);
    assert_eq!(must_ok(scale_u7_to_u16(0x7F))?, 0xFFFF);

    assert_eq!(must_ok(scale_u7_to_u32(0x00))?, 0x0000_0000);
    assert_eq!(must_ok(scale_u7_to_u32(0x40))?, 0x8000_0000);
    assert_eq!(must_ok(scale_u7_to_u32(0x7F))?, 0xFFFF_FFFF);

    assert_eq!(must_ok(scale_u14_to_u32(0x0000))?, 0x0000_0000);
    assert_eq!(must_ok(scale_u14_to_u32(0x2000))?, 0x8000_0000);
    assert_eq!(must_ok(scale_u14_to_u32(0x3FFF))?, 0xFFFF_FFFF);

    for v in 0u8..=127 {
        let up16 = must_ok(scale_u7_to_u16(v))?;
        assert_eq!(scale_u16_to_u7(up16), v);
        let up32 = must_ok(scale_u7_to_u32(v))?;
        assert_eq!(scale_u32_to_u7(up32), v);
    }

    for v in [0u16, 1, 4096, 8192, 12288, 16382, 16383] {
        let up32 = must_ok(scale_u14_to_u32(v))?;
        assert_eq!(scale_u32_to_u14(up32), v);
    }

    let m1_pb = Midi1ChannelVoiceMessage {
        group: 4,
        channel: 7,
        kind: Midi1VoiceKind::PitchBend { value_14: 0x2000 },
    };
    let m2_pb = must_ok(upscale_midi1_to_midi2(m1_pb))?;
    assert_eq!(
        m2_pb,
        Midi2ChannelVoiceMessage {
            group: 4,
            channel: 7,
            kind: Midi2VoiceKind::PitchBend {
                value_32: 0x8000_0000,
            },
        }
    );
    assert_eq!(must_ok(downscale_midi2_to_midi1(m2_pb))?, m1_pb);

    let m2_tiny_note_on = Midi2ChannelVoiceMessage {
        group: 0,
        channel: 0,
        kind: Midi2VoiceKind::NoteOn {
            note: 64,
            attribute_type: 0,
            velocity_16: 1,
            attribute_data: 0,
        },
    };
    let m1_tiny = must_ok(downscale_midi2_to_midi1(m2_tiny_note_on))?;
    assert_eq!(
        m1_tiny.kind,
        Midi1VoiceKind::NoteOn {
            note: 64,
            velocity_7: 1,
        }
    );

    let m2_per_note = Midi2ChannelVoiceMessage {
        group: 0,
        channel: 0,
        kind: Midi2VoiceKind::PerNotePitchBend {
            note: 60,
            value_32: 0x9000_0000,
        },
    };
    let down_err = downscale_midi2_to_midi1(m2_per_note);
    assert_eq!(down_err, Err(UmpError::CannotDownscalePerNoteMessage));
    Ok(())
}

#[test]
fn test_group_and_channel_routing_matrix() -> Result<(), String> {
    let mut table = GroupRoutingTable::new();
    let ep_g2_c5 = must_ok(EndpointKey::new(2, 5))?;
    let ep_g2_c6 = must_ok(EndpointKey::new(2, 6))?;
    let ep_g15_c15 = must_ok(EndpointKey::new(15, 15))?;

    let t1 = RouteTargetId::new(101);
    let t2 = RouteTargetId::new(202);
    let t3 = RouteTargetId::new(303);

    must_ok(table.bind_endpoint(ep_g2_c5, t2))?;
    must_ok(table.bind_endpoint(ep_g2_c5, t1))?;
    must_ok(table.bind_group_broadcast(2, t2))?;
    must_ok(table.bind_group_broadcast(2, t3))?;
    must_ok(table.bind_endpoint(ep_g15_c15, t1))?;

    assert_eq!(table.active_endpoint_count(), 2);
    assert_eq!(table.resolve_targets(ep_g2_c5), vec![t1, t2, t3]);
    assert_eq!(table.resolve_targets(ep_g2_c6), vec![t2, t3]);
    assert_eq!(table.resolve_targets(ep_g15_c15), vec![t1]);
    assert_eq!(t1.raw(), 101);

    table.set_endpoint_muted(ep_g2_c5, true);
    assert!(table.resolve_targets(ep_g2_c5).is_empty());
    assert_eq!(table.resolve_targets(ep_g2_c6), vec![t2, t3]);

    table.set_endpoint_muted(ep_g2_c5, false);
    must_ok(table.set_group_muted(2, true))?;
    assert!(table.resolve_targets(ep_g2_c5).is_empty());
    assert!(must_ok(table.resolve_group_targets(2))?.is_empty());

    must_ok(table.set_group_muted(2, false))?;
    assert!(table.unbind_endpoint(ep_g2_c5, t1));
    assert!(!table.unbind_endpoint(ep_g2_c5, t1));
    assert_eq!(table.resolve_targets(ep_g2_c5), vec![t2, t3]);
    Ok(())
}

#[test]
fn test_per_note_32bit_attributes_and_management() -> Result<(), String> {
    let mut dispatcher = UmpPacketDispatcher::new(32, false);
    let ep = must_ok(EndpointKey::new(1, 3))?;
    must_ok(
        dispatcher
            .routing_table_mut()
            .bind_endpoint(ep, RouteTargetId::new(10)),
    )?;
    assert_eq!(dispatcher.routing_table().active_endpoint_count(), 1);

    let packets: [u32; 12] = [
        0x4193_3C01,
        0xD000_0042,
        0x4163_3C00,
        0xA000_1234,
        0x4103_3C07,
        0x7FFF_FFFF,
        0x4113_3C12,
        0x1234_5678,
        0x41A3_3C00,
        0x5555_AAAA,
        0x41F3_3C03,
        0x0000_0000,
    ];

    let count = must_ok(dispatcher.ingest_words(&packets[..10]))?;
    assert_eq!(count, 5);

    let note_key = must_ok(PerNoteKey::new(1, 3, 60))?;
    assert_eq!(note_key.group(), 1);
    assert_eq!(note_key.channel(), 3);
    assert_eq!(note_key.note(), 60);

    let state = must_some(dispatcher.per_note_state(note_key), "缺少每音符状态")?;
    assert!(state.active);
    assert_eq!(state.velocity_16, 0xD000);
    assert_eq!(state.attribute_type, 1);
    assert_eq!(state.attribute_data, 0x0042);
    assert_eq!(state.pitch_bend_32, 0xA000_1234);
    assert_eq!(state.poly_pressure_32, 0x5555_AAAA);
    assert_eq!(state.registered_controllers.get(&7), Some(&0x7FFF_FFFF));
    assert_eq!(state.assignable_controllers.get(&0x12), Some(&0x1234_5678));
    assert!(!state.detached_controllers);

    must_ok(dispatcher.ingest_words(&packets[10..12]))?;
    let reset_state = must_some(dispatcher.per_note_state(note_key), "缺少重置后状态")?;
    assert!(reset_state.detached_controllers);
    assert_eq!(reset_state.pitch_bend_32, 0x8000_0000);
    assert!(reset_state.registered_controllers.is_empty());
    assert!(reset_state.assignable_controllers.is_empty());
    Ok(())
}

#[test]
fn test_jr_timestamp_ordering_and_wraparound() -> Result<(), String> {
    let mut tracker = JrClockTracker::new();
    assert_eq!(tracker.observe_raw_16(0xFFF0), 0x0000_FFF0);
    assert_eq!(tracker.observe_raw_16(0x0010), 0x0001_0010);
    assert_eq!(tracker.latest_tick(), 0x0001_0010);

    let mut dispatcher = UmpPacketDispatcher::new(16, false);
    let ep = must_ok(EndpointKey::new(0, 0))?;
    must_ok(
        dispatcher
            .routing_table_mut()
            .bind_endpoint(ep, RouteTargetId::new(1)),
    )?;

    let batch: [u32; 13] = [
        0x0010_FFF0,
        0x0020_0020,
        0x4090_4000,
        0x8000_0000,
        0x0020_FFF8,
        0x4090_3C00,
        0x9000_0000,
        0x0020_0010,
        0x4090_3E00,
        0xA000_0000,
        0x0020_0010,
        0x4090_3F00,
        0xB000_0000,
    ];

    let count = must_ok(dispatcher.ingest_words(&batch))?;
    assert_eq!(count, 4);
    assert_eq!(dispatcher.queued_len(), 4);

    let window = dispatcher.drain_ready_events(0x0001_0010);
    assert_eq!(window.len(), 3);
    assert_eq!(window[0].jr_tick, 0x0000_FFF8);
    assert_eq!(window[1].jr_tick, 0x0001_0010);
    assert_eq!(window[2].jr_tick, 0x0001_0010);
    assert!(window[1].sequence_no < window[2].sequence_no);

    let last = must_some(dispatcher.pop_next_event(), "缺少最后一个延后事件")?;
    assert_eq!(last.jr_tick, 0x0001_0020);
    assert_eq!(dispatcher.queued_len(), 0);
    Ok(())
}

#[test]
fn test_malformed_packets_error_messages_and_stats() -> Result<(), String> {
    let mut dispatcher = UmpPacketDispatcher::new(1, false);

    let truncated = dispatcher.ingest_words(&[0x4090_3C00]);
    assert_eq!(
        truncated,
        Err(UmpError::TruncatedPacket {
            expected: 2,
            actual: 1,
        })
    );
    if let Err(err) = truncated {
        assert!(err.to_string().contains("字长不足"));
    }

    let bad_mt = dispatcher.ingest_words(&[0xF000_0000, 0, 0, 0]);
    assert_eq!(bad_mt, Err(UmpError::UnsupportedMessageType(0xF)));
    if let Err(err) = bad_mt {
        assert!(err.to_string().contains("报文类型"));
    }

    let bad_status = dispatcher.ingest_words(&[0x10F4_0000]);
    assert_eq!(bad_status, Err(UmpError::InvalidSystemStatus(0xF4)));
    if let Err(err) = bad_status {
        assert!(err.to_string().contains("系统公共或实时"));
    }

    let bad_note = dispatcher.ingest_words(&[0x4090_8000, 0x8000_0000]);
    assert_eq!(bad_note, Err(UmpError::SevenBitOutOfRange(0x80)));
    if let Err(err) = bad_note {
        assert!(err.to_string().contains("7位数据值越界"));
    }

    let orphan_jr = dispatcher.ingest_words(&[0x0020_0055]);
    assert_eq!(
        orphan_jr,
        Err(UmpError::OrphanJrTimestamp {
            timestamp_16: 0x0055,
        })
    );
    if let Err(err) = orphan_jr {
        assert!(err.to_string().contains("孤立的抖动消除时间戳"));
    }

    must_ok(dispatcher.ingest_words(&[0x2090_3C40]))?;
    let queue_full = dispatcher.ingest_words(&[0x2090_3E40]);
    assert_eq!(
        queue_full,
        Err(UmpError::QueueCapacityExceeded { capacity: 1 })
    );
    if let Err(err) = queue_full {
        assert!(err.to_string().contains("队列已满"));
    }

    let stats = dispatcher.stats();
    assert_eq!(stats.truncated_packets, 1);
    assert_eq!(stats.invalid_message_type, 1);
    assert_eq!(stats.invalid_status_byte, 1);
    assert_eq!(stats.out_of_range_field, 1);
    assert_eq!(stats.orphan_jr_timestamp, 1);
    assert_eq!(stats.dropped_queue_full, 1);
    assert_eq!(stats.total_errors(), 6);

    assert_eq!(EndpointKey::new(16, 0), Err(UmpError::GroupOutOfRange(16)));
    assert_eq!(
        EndpointKey::new(0, 16),
        Err(UmpError::ChannelOutOfRange(16))
    );
    assert_eq!(
        scale_u14_to_u32(0x4000),
        Err(UmpError::FourteenBitOutOfRange(0x4000))
    );
    assert!(UmpPacketView::parse(&[]).is_err());
    Ok(())
}

#[test]
fn test_midi1_to_midi2_auto_upscale_dispatch() -> Result<(), String> {
    let mut dispatcher = UmpPacketDispatcher::new(16, true);
    let ep = must_ok(EndpointKey::new(3, 4))?;
    must_ok(
        dispatcher
            .routing_table_mut()
            .bind_endpoint(ep, RouteTargetId::new(77)),
    )?;

    let words: [u32; 2] = [0x2394_3C7F, 0x2394_3C00];
    let count = must_ok(dispatcher.ingest_words(&words))?;
    assert_eq!(count, 2);

    let first = must_some(dispatcher.pop_next_event(), "缺少升频后的按下事件")?;
    assert_eq!(first.targets, vec![RouteTargetId::new(77)]);
    assert_eq!(
        first.payload,
        OwnedUmpPayload::Midi2ChannelVoice(Midi2ChannelVoiceMessage {
            group: 3,
            channel: 4,
            kind: Midi2VoiceKind::NoteOn {
                note: 60,
                attribute_type: 0,
                velocity_16: 0xFFFF,
                attribute_data: 0,
            },
        })
    );

    let second = must_some(dispatcher.pop_next_event(), "缺少零力度转抬起事件")?;
    assert_eq!(
        second.payload,
        OwnedUmpPayload::Midi2ChannelVoice(Midi2ChannelVoiceMessage {
            group: 3,
            channel: 4,
            kind: Midi2VoiceKind::NoteOff {
                note: 60,
                attribute_type: 0,
                velocity_16: 0,
                attribute_data: 0,
            },
        })
    );

    let state = must_some(
        dispatcher.per_note_state(must_ok(PerNoteKey::new(3, 4, 60))?),
        "缺少音符状态",
    )?;
    assert!(!state.active);
    Ok(())
}

#[test]
fn test_data128_sysex8_payload_extraction_and_bounds() -> Result<(), String> {
    let mut dispatcher = UmpPacketDispatcher::new(8, false);
    must_ok(
        dispatcher
            .routing_table_mut()
            .bind_group_broadcast(6, RouteTargetId::new(900)),
    )?;

    let valid_sysex8: [u32; 4] = [0x5605_0211, 0x2233_4455, 0x0000_0000, 0x0000_0000];
    let count = must_ok(dispatcher.ingest_words(&valid_sysex8))?;
    assert_eq!(count, 1);
    let evt = must_some(dispatcher.pop_next_event(), "缺少128位系统独占事件")?;
    assert_eq!(evt.targets, vec![RouteTargetId::new(900)]);
    assert_eq!(
        evt.payload,
        OwnedUmpPayload::Data128 {
            group: 6,
            status: Data128Status::SysEx8Complete,
            stream_id: 2,
            payload: vec![0x11, 0x22, 0x33, 0x44, 0x55],
        }
    );

    let invalid_count_sysex8: [u32; 4] = [0x560F_0211, 0, 0, 0];
    let err = dispatcher.ingest_words(&invalid_count_sysex8);
    assert_eq!(err, Err(UmpError::Data128ByteCountOutOfRange(15)));
    Ok(())
}
