use std::collections::BTreeSet;

use super::{
    AuV3MidiError, AuV3MidiLimits, MidiEventListSpec, MidiEventPacketSpec, MidiProtocolId,
    UmpMessageType, au_event_sample_time_immediate, encode_midi1_note_on, encode_midi2_note_on,
    is_immediate_timestamp, ump_word_count_for_type, validate_event_list, validate_limits,
};

fn base_limits(max_frame_count: u32) -> AuV3MidiLimits {
    AuV3MidiLimits {
        max_frame_count,
        ..AuV3MidiLimits::default()
    }
}

#[test]
fn protocol_id_roundtrip_and_unknown() {
    assert_eq!(MidiProtocolId::from_raw(1), Ok(MidiProtocolId::Midi1_0));
    assert_eq!(MidiProtocolId::from_raw(2), Ok(MidiProtocolId::Midi2_0));
    assert_eq!(MidiProtocolId::Midi1_0.raw(), 1);
    assert_eq!(MidiProtocolId::Midi2_0.raw(), 2);
    assert!(!MidiProtocolId::Midi1_0.allows_midi2_channel_voice());
    assert!(MidiProtocolId::Midi2_0.allows_midi2_channel_voice());
    assert_eq!(
        MidiProtocolId::from_raw(99),
        Err(AuV3MidiError::UnknownProtocol { raw: 99 })
    );
}

#[test]
fn ump_word_counts_cover_all_message_types() {
    let expected = [
        (0x0, 1),
        (0x1, 1),
        (0x2, 1),
        (0x3, 2),
        (0x4, 2),
        (0x5, 4),
        (0x6, 1),
        (0x7, 1),
        (0x8, 2),
        (0x9, 2),
        (0xA, 2),
        (0xB, 3),
        (0xC, 3),
        (0xD, 4),
        (0xE, 4),
        (0xF, 4),
    ];
    for (nibble, words) in expected {
        assert_eq!(ump_word_count_for_type(nibble), Some(words));
        assert_eq!(UmpMessageType::from_type_nibble(nibble).word_count(), words);
    }
    assert_eq!(ump_word_count_for_type(0x10), None);
}

#[test]
fn validates_empty_event_list() {
    let list = MidiEventListSpec {
        protocol: MidiProtocolId::Midi2_0,
        packets: Vec::new(),
    };
    let report = validate_event_list(&list, &base_limits(512));
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.total_packets, 0);
        assert_eq!(r.total_words, 0);
        assert_eq!(r.total_messages, 0);
        assert_eq!(r.min_sample_offset, None);
        assert_eq!(r.max_sample_offset, None);
    }
}

#[test]
fn validates_immediate_and_monotonic_midi2_packets() {
    let imm = au_event_sample_time_immediate();
    assert!(is_immediate_timestamp(imm));
    let m2 = encode_midi2_note_on(0, 1, 60, 0x8000);
    assert!(m2.is_ok());
    let m1 = encode_midi1_note_on(2, 0, 64, 100);
    assert!(m1.is_ok());
    let (m2_words, m1_word) = match (m2, m1) {
        (Ok(a), Ok(b)) => (a, b),
        _ => return,
    };

    let list = MidiEventListSpec {
        protocol: MidiProtocolId::Midi2_0,
        packets: vec![
            MidiEventPacketSpec {
                timestamp: imm,
                words: vec![m1_word],
            },
            MidiEventPacketSpec {
                timestamp: 0,
                words: vec![m2_words[0], m2_words[1]],
            },
            MidiEventPacketSpec {
                timestamp: 128,
                words: vec![m2_words[0], m2_words[1], m1_word],
            },
        ],
    };

    let report = validate_event_list(&list, &base_limits(256));
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.total_packets, 3);
        assert_eq!(r.total_words, 6);
        assert_eq!(r.total_messages, 4);
        assert_eq!(r.immediate_packets, 1);
        assert_eq!(r.min_sample_offset, Some(0));
        assert_eq!(r.max_sample_offset, Some(128));
        assert_eq!(r.message_type_counts.get(&0x2), Some(&2));
        assert_eq!(r.message_type_counts.get(&0x4), Some(&2));
        assert_eq!(r.group_counts.get(&0), Some(&2));
        assert_eq!(r.group_counts.get(&2), Some(&2));
    }
}

#[test]
fn rejects_non_monotonic_and_strict_equal_timestamps() {
    let word = match encode_midi1_note_on(0, 0, 60, 100) {
        Ok(w) => w,
        Err(_) => return,
    };
    let decreasing = MidiEventListSpec {
        protocol: MidiProtocolId::Midi1_0,
        packets: vec![
            MidiEventPacketSpec {
                timestamp: 64,
                words: vec![word],
            },
            MidiEventPacketSpec {
                timestamp: 32,
                words: vec![word],
            },
        ],
    };
    assert_eq!(
        validate_event_list(&decreasing, &base_limits(128)),
        Err(AuV3MidiError::TimestampNonMonotonic {
            packet_index: 1,
            previous: 64,
            current: 32,
            strict: false,
        })
    );

    let equal = MidiEventListSpec {
        protocol: MidiProtocolId::Midi1_0,
        packets: vec![
            MidiEventPacketSpec {
                timestamp: 64,
                words: vec![word],
            },
            MidiEventPacketSpec {
                timestamp: 64,
                words: vec![word],
            },
        ],
    };
    let mut strict_limits = base_limits(128);
    strict_limits.require_strict_monotonic = true;
    assert_eq!(
        validate_event_list(&equal, &strict_limits),
        Err(AuV3MidiError::TimestampNonMonotonic {
            packet_index: 1,
            previous: 64,
            current: 64,
            strict: true,
        })
    );
}

#[test]
fn rejects_immediate_after_sampled_and_out_of_range_timestamp() {
    let word = match encode_midi1_note_on(0, 0, 60, 90) {
        Ok(w) => w,
        Err(_) => return,
    };
    let imm_after = MidiEventListSpec {
        protocol: MidiProtocolId::Midi1_0,
        packets: vec![
            MidiEventPacketSpec {
                timestamp: 10,
                words: vec![word],
            },
            MidiEventPacketSpec {
                timestamp: au_event_sample_time_immediate(),
                words: vec![word],
            },
        ],
    };
    assert_eq!(
        validate_event_list(&imm_after, &base_limits(64)),
        Err(AuV3MidiError::ImmediateAfterSampled {
            packet_index: 1,
            previous: 10,
        })
    );

    let out_of_range = MidiEventListSpec {
        protocol: MidiProtocolId::Midi1_0,
        packets: vec![MidiEventPacketSpec {
            timestamp: 64,
            words: vec![word],
        }],
    };
    assert_eq!(
        validate_event_list(&out_of_range, &base_limits(64)),
        Err(AuV3MidiError::TimestampOutOfRange {
            packet_index: 0,
            timestamp: 64,
            frame_count: 64,
        })
    );
}

#[test]
fn rejects_protocol_mismatch_and_reserved_and_truncated_ump() {
    let m2 = match encode_midi2_note_on(0, 0, 60, 0xFFFF) {
        Ok(w) => w,
        Err(_) => return,
    };
    let mismatch = MidiEventListSpec {
        protocol: MidiProtocolId::Midi1_0,
        packets: vec![MidiEventPacketSpec {
            timestamp: 0,
            words: vec![m2[0], m2[1]],
        }],
    };
    assert_eq!(
        validate_event_list(&mismatch, &base_limits(128)),
        Err(AuV3MidiError::ProtocolMismatch {
            packet_index: 0,
            word_offset: 0,
            protocol: 1,
            message_type: 0x4,
        })
    );

    let truncated = MidiEventListSpec {
        protocol: MidiProtocolId::Midi2_0,
        packets: vec![MidiEventPacketSpec {
            timestamp: 0,
            words: vec![m2[0]],
        }],
    };
    assert_eq!(
        validate_event_list(&truncated, &base_limits(128)),
        Err(AuV3MidiError::TruncatedUmpMessage {
            packet_index: 0,
            word_offset: 0,
            message_type: 0x4,
            required: 2,
            remaining: 1,
        })
    );

    let reserved = MidiEventListSpec {
        protocol: MidiProtocolId::Midi2_0,
        packets: vec![MidiEventPacketSpec {
            timestamp: 0,
            words: vec![0x6000_0000],
        }],
    };
    assert_eq!(
        validate_event_list(&reserved, &base_limits(128)),
        Err(AuV3MidiError::ReservedMessageType {
            packet_index: 0,
            word_offset: 0,
            message_type: 0x6,
        })
    );
}

#[test]
fn validates_sysex7_and_sysex8_framing() {
    let sysex7_start = (0x3_u32 << 28) | (1_u32 << 20) | (6_u32 << 16);
    let sysex7_cont = (0x3_u32 << 28) | (2_u32 << 20) | (6_u32 << 16);
    let sysex7_end = (0x3_u32 << 28) | (3_u32 << 20) | (4_u32 << 16);
    let sysex8_single = (0x5_u32 << 28) | (1_u32 << 24) | (13_u32 << 16);

    let list = MidiEventListSpec {
        protocol: MidiProtocolId::Midi2_0,
        packets: vec![
            MidiEventPacketSpec {
                timestamp: 0,
                words: vec![sysex7_start, 0, sysex7_cont, 0, sysex7_end, 0],
            },
            MidiEventPacketSpec {
                timestamp: 16,
                words: vec![sysex8_single, 0, 0, 0],
            },
        ],
    };
    let report = validate_event_list(&list, &base_limits(128));
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.sysex7_completed_count, 1);
        assert_eq!(r.sysex8_completed_count, 1);
    }

    let unclosed = MidiEventListSpec {
        protocol: MidiProtocolId::Midi2_0,
        packets: vec![MidiEventPacketSpec {
            timestamp: 0,
            words: vec![sysex7_start, 0],
        }],
    };
    assert_eq!(
        validate_event_list(&unclosed, &base_limits(128)),
        Err(AuV3MidiError::UnclosedSysExSequence {
            group: 0,
            is_sysex8: false,
        })
    );
}

#[test]
fn rejects_group_not_allowed_and_invalid_limits_and_midi1_high_bit() {
    let mut allowed = BTreeSet::new();
    allowed.insert(0);
    let mut limits = base_limits(128);
    limits.enabled_groups = Some(allowed);
    assert!(validate_limits(&limits).is_ok());

    let word_g2 = match encode_midi1_note_on(2, 0, 60, 100) {
        Ok(w) => w,
        Err(_) => return,
    };
    let list_g2 = MidiEventListSpec {
        protocol: MidiProtocolId::Midi1_0,
        packets: vec![MidiEventPacketSpec {
            timestamp: 0,
            words: vec![word_g2],
        }],
    };
    assert_eq!(
        validate_event_list(&list_g2, &limits),
        Err(AuV3MidiError::GroupNotAllowed {
            packet_index: 0,
            word_offset: 0,
            group: 2,
        })
    );

    let bad_data = MidiEventListSpec {
        protocol: MidiProtocolId::Midi1_0,
        packets: vec![MidiEventPacketSpec {
            timestamp: 0,
            words: vec![(0x2_u32 << 28) | (0x90_u32 << 16) | (0x80_u32 << 8)],
        }],
    };
    assert_eq!(
        validate_event_list(&bad_data, &base_limits(128)),
        Err(AuV3MidiError::InvalidMidi1DataByte {
            packet_index: 0,
            word_offset: 0,
            byte_value: 0x80,
        })
    );

    let err_text = AuV3MidiError::InvalidMaxFrameCount { value: 0 }.to_string();
    assert!(err_text.contains("采样帧数"));
}
