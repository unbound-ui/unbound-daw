use super::{
    McmMessage, MidiCcEvent, MpeChannelRole, MpeMemberAllocator, MpeZoneConfig, MpeZoneError,
    MpeZoneKind, PitchBendRangeSpec, VoiceState, decode_pitch_bend_14bit, encode_pitch_bend_14bit,
    negotiate_pitch_bend_range,
};

#[test]
fn single_lower_zone_full_channels_and_roles() {
    let cfg = match MpeZoneConfig::new(15, 0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(cfg.is_zone_enabled(MpeZoneKind::Lower));
    assert!(!cfg.is_zone_enabled(MpeZoneKind::Upper));
    assert!(!cfg.is_dual_zone());
    assert_eq!(cfg.master_channel_index(MpeZoneKind::Lower), Some(0));
    assert_eq!(cfg.master_channel_index(MpeZoneKind::Upper), None);
    let expected: Vec<u8> = (1..=15).collect();
    assert_eq!(cfg.member_channels(MpeZoneKind::Lower), expected);
    assert!(cfg.member_channels(MpeZoneKind::Upper).is_empty());
    assert_eq!(
        cfg.classify_channel(0),
        Ok(MpeChannelRole::Master(MpeZoneKind::Lower))
    );
    assert_eq!(
        cfg.classify_channel(7),
        Ok(MpeChannelRole::Member(MpeZoneKind::Lower))
    );
    assert_eq!(
        cfg.classify_channel(15),
        Ok(MpeChannelRole::Member(MpeZoneKind::Lower))
    );
}

#[test]
fn single_upper_zone_full_channels_and_roles() {
    let cfg = match MpeZoneConfig::new(0, 15) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(!cfg.is_zone_enabled(MpeZoneKind::Lower));
    assert!(cfg.is_zone_enabled(MpeZoneKind::Upper));
    assert_eq!(cfg.master_channel_index(MpeZoneKind::Upper), Some(15));
    let expected: Vec<u8> = (0..=14).collect();
    assert_eq!(cfg.member_channels(MpeZoneKind::Upper), expected);
    assert_eq!(
        cfg.classify_channel(15),
        Ok(MpeChannelRole::Master(MpeZoneKind::Upper))
    );
    assert_eq!(
        cfg.classify_channel(0),
        Ok(MpeChannelRole::Member(MpeZoneKind::Upper))
    );
}

#[test]
fn dual_zone_valid_split_and_overlap_rejected() {
    let cfg = match MpeZoneConfig::new(7, 7) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(cfg.is_dual_zone());
    assert_eq!(
        cfg.member_channels(MpeZoneKind::Lower),
        vec![1, 2, 3, 4, 5, 6, 7]
    );
    assert_eq!(
        cfg.member_channels(MpeZoneKind::Upper),
        vec![8, 9, 10, 11, 12, 13, 14]
    );
    assert_eq!(
        cfg.classify_channel(0),
        Ok(MpeChannelRole::Master(MpeZoneKind::Lower))
    );
    assert_eq!(
        cfg.classify_channel(7),
        Ok(MpeChannelRole::Member(MpeZoneKind::Lower))
    );
    assert_eq!(
        cfg.classify_channel(8),
        Ok(MpeChannelRole::Member(MpeZoneKind::Upper))
    );
    assert_eq!(
        cfg.classify_channel(15),
        Ok(MpeChannelRole::Master(MpeZoneKind::Upper))
    );

    let err = MpeZoneConfig::new(8, 7);
    assert_eq!(
        err,
        Err(MpeZoneError::ZoneOverlap {
            lower_count: 8,
            upper_count: 7,
            max_combined: 14,
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("上下分区成员通道重叠"));
    }
}

#[test]
fn dual_zone_leaves_unassigned_gap() {
    let cfg = match MpeZoneConfig::new(4, 3) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(cfg.classify_channel(5), Ok(MpeChannelRole::Unassigned));
    assert_eq!(cfg.classify_channel(11), Ok(MpeChannelRole::Unassigned));
    assert_eq!(
        cfg.classify_channel(12),
        Ok(MpeChannelRole::Member(MpeZoneKind::Upper))
    );
}

#[test]
fn mcm_roundtrip_and_invalid_sequence() {
    let msg = match McmMessage::new(MpeZoneKind::Upper, 6) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let events = msg.to_rpn_cc_events();
    assert_eq!(events.len(), 5);
    assert_eq!(McmMessage::from_rpn_cc_events(&events), Ok(msg));

    let bad_channel = vec![
        MidiCcEvent {
            channel_index: 3,
            controller: 101,
            value: 0,
        },
        MidiCcEvent {
            channel_index: 3,
            controller: 100,
            value: 6,
        },
        MidiCcEvent {
            channel_index: 3,
            controller: 6,
            value: 4,
        },
    ];
    assert_eq!(
        McmMessage::from_rpn_cc_events(&bad_channel),
        Err(MpeZoneError::InvalidMcmChannel { actual: 3 })
    );
}

#[test]
fn pitch_bend_range_negotiation_and_downgrade() {
    let host_master = match PitchBendRangeSpec::new(2, 0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let host_member = match PitchBendRangeSpec::new(48, 0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let device_master = match PitchBendRangeSpec::new(2, 0) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let device_member = match PitchBendRangeSpec::new(24, 50) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let neg = match negotiate_pitch_bend_range(
        MpeZoneKind::Lower,
        host_master,
        host_member,
        device_master,
        device_member,
    ) {
        Ok(n) => n,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(!neg.master_downgraded);
    assert!(neg.member_downgraded);
    assert_eq!(neg.agreed_member.semitones(), 24);
    assert_eq!(neg.agreed_member.cents(), 50);
}

#[test]
fn pitch_bend_14bit_encode_decode_roundtrip() {
    let range = PitchBendRangeSpec::default_member();
    let center = match encode_pitch_bend_14bit(0.0, range) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(center, 8192);

    let encoded = match encode_pitch_bend_14bit(12.0, range) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let decoded = match decode_pitch_bend_14bit(encoded, range) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!((decoded - 12.0).abs() < 0.02);

    assert_eq!(
        encode_pitch_bend_14bit(f64::NAN, range),
        Err(MpeZoneError::NonFinitePitchBend)
    );
    assert_eq!(
        decode_pitch_bend_14bit(20000, range),
        Err(MpeZoneError::RawPitchBendOutOfRange {
            actual: 20000,
            max_allowed: 16383,
        })
    );
}

#[test]
fn pitch_bend_range_validation_bounds() {
    assert!(PitchBendRangeSpec::new(96, 0).is_ok());
    assert!(PitchBendRangeSpec::new(96, 1).is_err());
    assert!(PitchBendRangeSpec::new(97, 0).is_err());
    assert!(PitchBendRangeSpec::new(48, 100).is_err());
}

#[test]
fn allocator_prefers_idle_then_steals_releasing_before_active() {
    let cfg = match MpeZoneConfig::new(2, 0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut alloc = MpeMemberAllocator::new(cfg);

    let o1 = match alloc.note_on(MpeZoneKind::Lower, 101, 60, 10) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let o2 = match alloc.note_on(MpeZoneKind::Lower, 102, 64, 20) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(o1.allocation.channel_index, 1);
    assert_eq!(o2.allocation.channel_index, 2);
    assert!(o1.stolen_voice.is_none());
    assert!(o2.stolen_voice.is_none());

    let rel = match alloc.note_release(102, 30) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(rel.state, VoiceState::Releasing);

    let o3 = match alloc.note_on(MpeZoneKind::Lower, 103, 67, 40) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(o3.allocation.channel_index, 2);
    assert_eq!(o3.stolen_voice.map(|v| v.note_id), Some(102));

    let freed = match alloc.note_off(101) {
        Ok(ch) => ch,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(freed, 1);

    let snap = alloc.snapshot();
    assert_eq!(snap.lower_total, 2);
    assert_eq!(snap.lower_active, 1);
    assert_eq!(snap.lower_releasing, 0);
    assert_eq!(snap.lower_idle, 1);
    assert!(snap.active_note_ids.contains(&103));
}

#[test]
fn allocator_reconfigure_displaces_removed_channels() {
    let cfg = match MpeZoneConfig::new(4, 0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let mut alloc = MpeMemberAllocator::new(cfg);
    assert!(alloc.note_on(MpeZoneKind::Lower, 1, 60, 0).is_ok());
    assert!(alloc.note_on(MpeZoneKind::Lower, 2, 62, 1).is_ok());
    assert!(alloc.note_on(MpeZoneKind::Lower, 3, 64, 2).is_ok());

    let shrunk = match MpeZoneConfig::new(2, 2) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let displaced = alloc.reconfigure(shrunk);
    assert_eq!(displaced.len(), 1);
    assert_eq!(displaced[0].note_id, 3);
    assert_eq!(displaced[0].channel_index, 3);

    let snap = alloc.snapshot();
    assert_eq!(snap.lower_total, 2);
    assert_eq!(snap.upper_total, 2);
    assert_eq!(snap.active_note_ids.len(), 2);
}

#[test]
fn zone_init_messages_include_mcm_and_rpn() {
    let cfg = match MpeZoneConfig::new(2, 0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let msgs = cfg.build_zone_init_messages(MpeZoneKind::Lower);
    assert_eq!(msgs.len(), 5 + 6 + 6 * 2);
    assert_eq!(msgs[0].channel_index, 0);
    assert_eq!(msgs[2].value, 2);
}

#[test]
fn error_messages_are_simplified_chinese_and_non_empty() {
    let errs = vec![
        MpeZoneError::MidiChannelOutOfRange { actual: 16 },
        MpeZoneError::MidiNoteOutOfRange { actual: 128 },
        MpeZoneError::ZoneDisabled {
            zone: MpeZoneKind::Upper,
        },
        MpeZoneError::NonFinitePitchBend,
        MpeZoneError::DuplicateNoteId { note_id: 9 },
        MpeZoneError::NoteNotFound { note_id: 9 },
    ];
    for e in errs {
        let msg = e.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}
