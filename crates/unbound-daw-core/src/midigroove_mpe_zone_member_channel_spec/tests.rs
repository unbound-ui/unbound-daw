use super::{
    ChannelRole, MpeChannelMessage, MpeDualZoneConfig, MpeMessageKind, MpeZoneKind, MpeZoneSpec,
    MpeZoneSpecError, PitchBendRange, audit_message_routing, decode_pitch_bend_cents,
    default_master_pitch_bend_semitones, default_member_pitch_bend_semitones,
    encode_pitch_bend_14bit, lookup_channel_role, max_dual_zone_member_sum, parse_mcm_member_count,
    validate_dual_zone_config,
};

#[test]
fn single_lower_zone_occupies_all_sixteen_channels() {
    let config = MpeDualZoneConfig::single_lower_default();
    let report = match validate_dual_zone_config(config) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.message_zh(), ""),
    };
    assert_eq!(default_master_pitch_bend_semitones(), 2);
    assert_eq!(default_member_pitch_bend_semitones(), 48);
    assert_eq!(max_dual_zone_member_sum(), 14);
    assert_eq!(report.total_member_channels, 15);
    assert_eq!(report.occupied_channels.len(), 16);
    assert!(report.unassigned_channels.is_empty());
    assert_eq!(
        lookup_channel_role(&report, 0),
        Ok(ChannelRole::LowerMaster)
    );
    assert_eq!(
        lookup_channel_role(&report, 1),
        Ok(ChannelRole::LowerMember)
    );
    assert_eq!(
        lookup_channel_role(&report, 15),
        Ok(ChannelRole::LowerMember)
    );
    let lower = match &report.lower_zone {
        Some(z) => z,
        None => return assert!(false),
    };
    assert_eq!(lower.member_start_channel, 1);
    assert_eq!(lower.member_end_channel, 15);
}

#[test]
fn split_dual_zone_with_fourteen_members_has_zero_overlap() {
    let config = MpeDualZoneConfig::split_default(7, 7);
    let report = match validate_dual_zone_config(config) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.message_zh(), ""),
    };
    assert_eq!(report.total_member_channels, 14);
    assert!(report.unassigned_channels.is_empty());
    assert_eq!(
        lookup_channel_role(&report, 0),
        Ok(ChannelRole::LowerMaster)
    );
    assert_eq!(
        lookup_channel_role(&report, 7),
        Ok(ChannelRole::LowerMember)
    );
    assert_eq!(
        lookup_channel_role(&report, 8),
        Ok(ChannelRole::UpperMember)
    );
    assert_eq!(
        lookup_channel_role(&report, 14),
        Ok(ChannelRole::UpperMember)
    );
    assert_eq!(
        lookup_channel_role(&report, 15),
        Ok(ChannelRole::UpperMaster)
    );
}

#[test]
fn split_dual_zone_tracks_unassigned_channels_and_fingerprint_determinism() {
    let config = MpeDualZoneConfig::split_default(4, 3);
    let r1 = match validate_dual_zone_config(config) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.message_zh(), ""),
    };
    let r2 = match validate_dual_zone_config(config) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.message_zh(), ""),
    };
    assert_eq!(r1.fingerprint_fnv1a64, r2.fingerprint_fnv1a64);
    assert_eq!(r1.total_member_channels, 7);
    assert_eq!(r1.unassigned_channels.len(), 7);
    for ch in 5..=11 {
        assert!(r1.unassigned_channels.contains(&ch));
    }
}

#[test]
fn overlapping_dual_zones_are_rejected_with_conflicting_channels() {
    let config = MpeDualZoneConfig::split_default(8, 7);
    let err = match validate_dual_zone_config(config) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    match err {
        MpeZoneSpecError::ZonesOverlap {
            lower_member_count,
            upper_member_count,
            max_combined_members,
            ref overlapping_channels,
        } => {
            assert_eq!(lower_member_count, 8);
            assert_eq!(upper_member_count, 7);
            assert_eq!(max_combined_members, 14);
            assert!(overlapping_channels.contains(&8));
            assert!(err.message_zh().contains("重叠"));
        }
        other => assert_eq!(other.message_zh(), "预期 ZonesOverlap"),
    }
}

#[test]
fn disabled_zone_with_zero_members_yields_none() {
    let config = MpeDualZoneConfig {
        lower: Some(MpeZoneSpec::lower_default(0)),
        upper: Some(MpeZoneSpec::upper_default(3)),
    };
    let report = match validate_dual_zone_config(config) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.message_zh(), ""),
    };
    assert!(report.lower_zone.is_none());
    assert!(report.upper_zone.is_some());
    assert_eq!(report.total_member_channels, 3);
    assert_eq!(lookup_channel_role(&report, 0), Ok(ChannelRole::Unassigned));
    assert_eq!(
        lookup_channel_role(&report, 15),
        Ok(ChannelRole::UpperMaster)
    );
}

#[test]
fn master_channel_mismatch_and_member_count_bounds_fail() {
    let mut bad_master = MpeZoneSpec::lower_default(4);
    bad_master.master_channel = 1;
    let err = match validate_dual_zone_config(MpeDualZoneConfig {
        lower: Some(bad_master),
        upper: None,
    }) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        MpeZoneSpecError::MasterChannelMismatch {
            zone: MpeZoneKind::Lower,
            expected: 0,
            actual: 1
        }
    ));
    assert!(err.message_zh().contains("主通道不匹配"));

    let err_count = match validate_dual_zone_config(MpeDualZoneConfig {
        lower: None,
        upper: Some(MpeZoneSpec::upper_default(16)),
    }) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert!(matches!(
        err_count,
        MpeZoneSpecError::MemberCountOutOfRange {
            zone: MpeZoneKind::Upper,
            actual: 16,
            max_allowed: 15
        }
    ));
    assert!(parse_mcm_member_count(16).is_err());
    assert_eq!(parse_mcm_member_count(15), Ok(15));
}

#[test]
fn pitch_bend_range_validation_and_roundtrip_conversion() {
    assert!(PitchBendRange::new(97, 0).is_err());
    assert!(PitchBendRange::new(48, 100).is_err());
    let member_pb = match PitchBendRange::new(48, 0) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.message_zh(), ""),
    };
    assert_eq!(member_pb.total_cents(), 4800);
    assert_eq!(encode_pitch_bend_14bit(0, member_pb), Ok(8192));
    assert_eq!(encode_pitch_bend_14bit(4800, member_pb), Ok(16383));
    assert_eq!(encode_pitch_bend_14bit(-4800, member_pb), Ok(0));
    assert_eq!(decode_pitch_bend_cents(8192, member_pb), Ok(0));
    assert_eq!(decode_pitch_bend_cents(16383, member_pb), Ok(4800));
    assert_eq!(decode_pitch_bend_cents(0, member_pb), Ok(-4800));
    let mid_raw = match encode_pitch_bend_14bit(2400, member_pb) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.message_zh(), ""),
    };
    let mid_cents = match decode_pitch_bend_cents(mid_raw, member_pb) {
        Ok(v) => v,
        Err(err) => return assert_eq!(err.message_zh(), ""),
    };
    assert!((mid_cents - 2400).abs() <= 1);
    assert!(encode_pitch_bend_14bit(4801, member_pb).is_err());
    assert!(decode_pitch_bend_cents(16384, member_pb).is_err());
}

#[test]
fn routing_audit_accepts_valid_mpe_stream() {
    let report = match validate_dual_zone_config(MpeDualZoneConfig::split_default(5, 4)) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.message_zh(), ""),
    };
    let messages = [
        MpeChannelMessage {
            channel: 0,
            kind: MpeMessageKind::McmRpn { member_count: 5 },
        },
        MpeChannelMessage {
            channel: 1,
            kind: MpeMessageKind::NoteOn,
        },
        MpeChannelMessage {
            channel: 1,
            kind: MpeMessageKind::PitchBend { value_14bit: 9000 },
        },
        MpeChannelMessage {
            channel: 1,
            kind: MpeMessageKind::ControlChange {
                controller: 74,
                value: 80,
            },
        },
        MpeChannelMessage {
            channel: 14,
            kind: MpeMessageKind::ChannelPressure { value: 64 },
        },
        MpeChannelMessage {
            channel: 8,
            kind: MpeMessageKind::PolyKeyPressure { value: 32 },
        },
    ];
    let audit = match audit_message_routing(&report, &messages) {
        Ok(a) => a,
        Err(err) => return assert_eq!(err.message_zh(), ""),
    };
    assert_eq!(audit.total_messages, 6);
    assert_eq!(audit.master_channel_messages, 1);
    assert_eq!(audit.member_channel_messages, 4);
    assert_eq!(audit.unassigned_channel_messages, 1);
    assert_eq!(audit.slide_cc74_messages, 1);
    assert_eq!(audit.mcm_update_messages, 1);
    assert_eq!(audit.pitch_bend_messages, 1);
    assert_eq!(audit.zone_message_counts.get(&MpeZoneKind::Lower), Some(&4));
    assert_eq!(audit.zone_message_counts.get(&MpeZoneKind::Upper), Some(&1));
}

#[test]
fn routing_audit_rejects_note_on_master_and_poly_pressure_in_zone() {
    let report = match validate_dual_zone_config(MpeDualZoneConfig::split_default(5, 4)) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.message_zh(), ""),
    };
    let bad_note = [MpeChannelMessage {
        channel: 0,
        kind: MpeMessageKind::NoteOn,
    }];
    let err_note = match audit_message_routing(&report, &bad_note) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert!(matches!(
        err_note,
        MpeZoneSpecError::NoteOnMasterChannelForbidden {
            zone: MpeZoneKind::Lower,
            channel: 0
        }
    ));

    let bad_poly = [MpeChannelMessage {
        channel: 12,
        kind: MpeMessageKind::PolyKeyPressure { value: 50 },
    }];
    let err_poly = match audit_message_routing(&report, &bad_poly) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert!(matches!(
        err_poly,
        MpeZoneSpecError::PolyKeyPressureForbidden {
            zone: MpeZoneKind::Upper,
            channel: 12
        }
    ));

    let bad_mcm = [MpeChannelMessage {
        channel: 3,
        kind: MpeMessageKind::McmRpn { member_count: 2 },
    }];
    let err_mcm = match audit_message_routing(&report, &bad_mcm) {
        Ok(_) => return assert!(false),
        Err(e) => e,
    };
    assert!(matches!(
        err_mcm,
        MpeZoneSpecError::McmOnNonMasterChannel { channel: 3 }
    ));
}
