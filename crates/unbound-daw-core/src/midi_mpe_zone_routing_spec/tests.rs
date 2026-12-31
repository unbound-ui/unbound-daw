use super::{
    McmMessageSpec, MpeChannelRole, MpeExpressionAxis, MpeZoneKind, MpeZoneLayout, MpeZoneRouter,
    MpeZoneRoutingError, PitchBendRangeSpec, VoiceStealPolicy, decode_14bit_pitch_bend,
    encode_14bit_pitch_bend,
};

#[test]
fn zone_kind_metadata() {
    assert_eq!(MpeZoneKind::Lower.master_channel(), 1);
    assert_eq!(MpeZoneKind::Lower.master_channel_zero_based(), 0);
    assert_eq!(MpeZoneKind::Lower.label_zh(), "下分区");
    assert_eq!(MpeZoneKind::Upper.master_channel(), 16);
    assert_eq!(MpeZoneKind::Upper.master_channel_zero_based(), 15);
    assert_eq!(MpeZoneKind::Upper.label_zh(), "上分区");
}

#[test]
fn pitch_bend_range_validation_and_conversion() {
    assert!(matches!(
        PitchBendRangeSpec::new(0, 0),
        Err(MpeZoneRoutingError::InvalidPitchBendRangeSemitones { semitones: 0 })
    ));
    assert!(matches!(
        PitchBendRangeSpec::new(97, 0),
        Err(MpeZoneRoutingError::InvalidPitchBendRangeSemitones { semitones: 97 })
    ));
    assert!(matches!(
        PitchBendRangeSpec::new(48, 100),
        Err(MpeZoneRoutingError::InvalidPitchBendRangeCents { cents: 100 })
    ));

    let member = PitchBendRangeSpec::default_member();
    assert!((member.total_semitones() - 48.0).abs() < 1e-9);
    assert_eq!(member.raw_to_semitones(0), Ok(0.0));
    assert_eq!(member.raw_to_semitones(8191), Ok(48.0));
    assert_eq!(member.raw_to_semitones(-8192), Ok(-48.0));
    assert!(member.raw_to_semitones(8192).is_err());

    let fine = PitchBendRangeSpec::new(12, 50);
    assert!(fine.is_ok());
    if let Ok(spec) = fine {
        assert!((spec.total_semitones() - 12.5).abs() < 1e-9);
        let raw = spec.semitones_to_raw(6.25);
        assert!((raw - 4096).abs() <= 1);
        let rpn = spec.to_rpn_messages();
        assert_eq!(
            rpn.to_cc_sequence(),
            [(101, 0), (100, 0), (6, 12), (38, 50)]
        );
    }

    let master = PitchBendRangeSpec::default_master();
    assert_eq!(master.semitones, 2);
    assert_eq!(master.semitones_to_raw(f64::NAN), 0);
}

#[test]
fn single_and_dual_zone_layouts_and_routing() {
    let single_lower = MpeZoneLayout::single_lower(15);
    assert!(single_lower.is_ok());
    if let Ok(layout) = single_lower {
        assert!(layout.is_zone_enabled(MpeZoneKind::Lower));
        assert!(!layout.is_zone_enabled(MpeZoneKind::Upper));
        assert_eq!(
            layout.member_channel_bounds(MpeZoneKind::Lower),
            Some((2, 16))
        );
        assert_eq!(layout.member_channel_bounds(MpeZoneKind::Upper), None);
        assert_eq!(
            layout.route_channel(1),
            Ok(MpeChannelRole::Master {
                zone: MpeZoneKind::Lower
            })
        );
        assert_eq!(
            layout.route_channel(16),
            Ok(MpeChannelRole::Member {
                zone: MpeZoneKind::Lower
            })
        );
    }

    let single_upper = MpeZoneLayout::single_upper(15);
    assert!(single_upper.is_ok());
    if let Ok(layout) = single_upper {
        assert_eq!(
            layout.member_channel_bounds(MpeZoneKind::Upper),
            Some((1, 15))
        );
        assert_eq!(
            layout.route_channel(16),
            Ok(MpeChannelRole::Master {
                zone: MpeZoneKind::Upper
            })
        );
        assert_eq!(
            layout.route_channel(1),
            Ok(MpeChannelRole::Member {
                zone: MpeZoneKind::Upper
            })
        );
    }

    let overlap = MpeZoneLayout::dual(8, 7);
    assert!(matches!(
        overlap,
        Err(MpeZoneRoutingError::ZoneOverlap {
            lower_members: 8,
            upper_members: 7,
            max_total: 14
        })
    ));

    let dual = MpeZoneLayout::dual(7, 7);
    assert!(dual.is_ok());
    if let Ok(layout) = dual {
        assert_eq!(
            layout.member_channel_bounds(MpeZoneKind::Lower),
            Some((2, 8))
        );
        assert_eq!(
            layout.member_channel_bounds(MpeZoneKind::Upper),
            Some((9, 15))
        );
        assert_eq!(
            layout.effective_bend_range(1),
            Ok(Some(PitchBendRangeSpec::default_master()))
        );
        assert_eq!(
            layout.effective_bend_range(2),
            Ok(Some(PitchBendRangeSpec::default_member()))
        );
        assert_eq!(
            layout.effective_bend_range(15),
            Ok(Some(PitchBendRangeSpec::default_member()))
        );
        assert_eq!(
            layout.effective_bend_range(16),
            Ok(Some(PitchBendRangeSpec::default_master()))
        );
    }

    let disabled = MpeZoneLayout::disabled();
    assert_eq!(disabled.route_channel(4), Ok(MpeChannelRole::Unassigned));
    assert_eq!(disabled.effective_bend_range(4), Ok(None));
    assert!(matches!(
        disabled.route_channel(0),
        Err(MpeZoneRoutingError::InvalidChannel { channel: 0 })
    ));
    assert!(matches!(
        disabled.route_channel(17),
        Err(MpeZoneRoutingError::InvalidChannel { channel: 17 })
    ));
}

#[test]
fn mcm_message_application_shrinks_opposite_zone() {
    let invalid_mcm = McmMessageSpec::new(2, 7);
    assert!(matches!(
        invalid_mcm,
        Err(MpeZoneRoutingError::InvalidMcmMessage { master_channel: 2 })
    ));
    let invalid_count = McmMessageSpec::new(1, 16);
    assert!(matches!(
        invalid_count,
        Err(MpeZoneRoutingError::MemberCountOutOfRange {
            zone: MpeZoneKind::Lower,
            count: 16,
            max_allowed: 15
        })
    ));

    let layout_res = MpeZoneLayout::dual(7, 7);
    assert!(layout_res.is_ok());
    if let Ok(mut layout) = layout_res {
        let mcm = layout.mcm_for_zone(MpeZoneKind::Lower);
        assert_eq!(mcm.to_cc_sequence(), [(101, 0), (100, 6), (6, 7), (38, 0)]);

        let expand_lower = McmMessageSpec::new(1, 10);
        assert!(expand_lower.is_ok());
        if let Ok(msg) = expand_lower {
            assert_eq!(layout.apply_mcm(msg), Ok(()));
            assert_eq!(layout.lower_members, 10);
            assert_eq!(layout.upper_members, 4);
        }

        let max_upper = McmMessageSpec::new(16, 15);
        assert!(max_upper.is_ok());
        if let Ok(msg) = max_upper {
            assert_eq!(layout.apply_mcm(msg), Ok(()));
            assert_eq!(layout.lower_members, 0);
            assert_eq!(layout.upper_members, 15);
        }
    }
}

#[test]
fn router_allocation_lru_and_steal_policies() {
    let layout_res = MpeZoneLayout::single_lower(2);
    assert!(layout_res.is_ok());
    let layout = match layout_res {
        Ok(v) => v,
        Err(_) => return,
    };

    let router_res = MpeZoneRouter::new(layout, VoiceStealPolicy::OldestActive);
    assert!(router_res.is_ok());
    if let Ok(mut router) = router_res {
        assert_eq!(router.steal_policy(), VoiceStealPolicy::OldestActive);
        assert_eq!(router.layout().member_count(MpeZoneKind::Lower), 2);

        let a1 = router.allocate_note(MpeZoneKind::Lower, 60, 100);
        let a2 = router.allocate_note(MpeZoneKind::Lower, 64, 80);
        assert!(a1.is_ok() && a2.is_ok());
        assert_eq!(router.active_voice_count(MpeZoneKind::Lower), 2);

        let a3 = router.allocate_note(MpeZoneKind::Lower, 67, 110);
        assert!(a3.is_ok());
        if let Ok(outcome) = a3 {
            assert_eq!(outcome.channel, 2);
            assert!(matches!(outcome.evicted, Some(v) if v.note == 60));
        }

        assert!(router.release_note(MpeZoneKind::Lower, 3, 64).is_ok());
        assert!(router.channel_state(3).is_ok());
        assert_eq!(router.channel_state(3), Ok(None));
        assert!(router.release_note(MpeZoneKind::Lower, 3, 64).is_err());

        let cleared = router.all_notes_off(MpeZoneKind::Lower);
        assert_eq!(cleared, Ok(1));
        assert_eq!(router.active_voice_count(MpeZoneKind::Lower), 0);
    }

    let reject_res = MpeZoneRouter::new(layout, VoiceStealPolicy::RejectWhenFull);
    assert!(reject_res.is_ok());
    if let Ok(mut router) = reject_res {
        assert!(router.allocate_note(MpeZoneKind::Lower, 60, 90).is_ok());
        assert!(router.allocate_note(MpeZoneKind::Lower, 62, 90).is_ok());
        assert!(matches!(
            router.allocate_note(MpeZoneKind::Lower, 64, 90),
            Err(MpeZoneRoutingError::NoAvailableMemberChannel {
                zone: MpeZoneKind::Lower
            })
        ));
    }

    let vel_res = MpeZoneRouter::new(layout, VoiceStealPolicy::LowestVelocity);
    assert!(vel_res.is_ok());
    if let Ok(mut router) = vel_res {
        assert!(router.allocate_note(MpeZoneKind::Lower, 60, 120).is_ok());
        assert!(router.allocate_note(MpeZoneKind::Lower, 62, 35).is_ok());
        let evicted = router.allocate_note(MpeZoneKind::Lower, 64, 100);
        assert!(matches!(
            evicted,
            Ok(out) if out.channel == 3 && matches!(out.evicted, Some(v) if v.note == 62)
        ));
    }
}

#[test]
fn router_expression_routing_and_14bit_roundtrip() {
    let custom_member = match PitchBendRangeSpec::new(24, 0) {
        Ok(v) => v,
        Err(_) => return,
    };
    let custom_master = match PitchBendRangeSpec::new(2, 0) {
        Ok(v) => v,
        Err(_) => return,
    };
    let layout = match MpeZoneLayout::dual(6, 4)
        .and_then(|l| l.with_pitch_bend_ranges(MpeZoneKind::Lower, custom_member, custom_master))
    {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut router = match MpeZoneRouter::new(layout, VoiceStealPolicy::OldestActive) {
        Ok(v) => v,
        Err(_) => return,
    };

    let pb_member = router.route_pitch_bend(2, 8191);
    assert!(matches!(
        pb_member,
        Ok(expr) if expr.zone == MpeZoneKind::Lower
            && !expr.is_master
            && expr.axis == MpeExpressionAxis::PitchBend
            && expr.semitones == Some(24.0)
    ));
    let pb_master = router.route_pitch_bend(1, -8192);
    assert!(matches!(
        pb_master,
        Ok(expr) if expr.zone == MpeZoneKind::Lower
            && expr.is_master
            && expr.semitones == Some(-2.0)
    ));

    let slide = router.route_slide_cc74(15, 127);
    assert!(matches!(
        slide,
        Ok(expr) if expr.zone == MpeZoneKind::Upper
            && !expr.is_master
            && expr.axis == MpeExpressionAxis::SlideCc74
            && (expr.normalized - 1.0).abs() < 1e-9
    ));
    let pressure = router.route_pressure(16, 64);
    assert!(matches!(
        pressure,
        Ok(expr) if expr.zone == MpeZoneKind::Upper
            && expr.is_master
            && expr.axis == MpeExpressionAxis::ChannelPressure
    ));
    assert!(matches!(
        router.route_slide_cc74(10, 64),
        Err(MpeZoneRoutingError::ChannelNotRoutable { channel: 10 })
    ));

    assert!(router.set_layout(MpeZoneLayout::disabled()).is_ok());
    assert!(router.all_notes_off(MpeZoneKind::Lower).is_err());

    for raw in [-8192i16, -4096, -1, 0, 1, 4096, 8191] {
        let enc = encode_14bit_pitch_bend(raw);
        assert!(enc.is_ok());
        if let Ok((lsb, msb)) = enc {
            assert_eq!(decode_14bit_pitch_bend(lsb, msb), Ok(raw));
        }
    }
    assert!(decode_14bit_pitch_bend(128, 0).is_err());
    assert!(encode_14bit_pitch_bend(8192).is_err());
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        MpeZoneRoutingError::InvalidChannel { channel: 0 },
        MpeZoneRoutingError::MemberCountOutOfRange {
            zone: MpeZoneKind::Lower,
            count: 20,
            max_allowed: 15,
        },
        MpeZoneRoutingError::ZoneOverlap {
            lower_members: 9,
            upper_members: 8,
            max_total: 14,
        },
        MpeZoneRoutingError::InvalidPitchBendRangeSemitones { semitones: 0 },
        MpeZoneRoutingError::InvalidPitchBendRangeCents { cents: 120 },
        MpeZoneRoutingError::PitchBendValueOutOfRange { value: 9000 },
        MpeZoneRoutingError::InvalidNoteNumber { note: 200 },
        MpeZoneRoutingError::InvalidControlValue { cc: 74, value: 200 },
        MpeZoneRoutingError::InvalidRpnData { msb: 128, lsb: 0 },
        MpeZoneRoutingError::InvalidMcmMessage { master_channel: 5 },
        MpeZoneRoutingError::ZoneDisabled {
            zone: MpeZoneKind::Upper,
        },
        MpeZoneRoutingError::NoAvailableMemberChannel {
            zone: MpeZoneKind::Lower,
        },
        MpeZoneRoutingError::VoiceNotFound {
            zone: MpeZoneKind::Lower,
            channel: 2,
            note: 60,
        },
        MpeZoneRoutingError::ChannelNotRoutable { channel: 9 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
