use super::{
    MpeAllocError, MpeZoneChannelAllocator, MpeZoneKind, MpeZoneLayout, StealPolicy, VoiceState,
    ZoneConfig,
};

fn default_lower(members: u8) -> ZoneConfig {
    ZoneConfig {
        kind: MpeZoneKind::Lower,
        member_count: members,
        master_pitch_bend_range: 2,
        member_pitch_bend_range: 48,
        default_cc74: 64,
    }
}

fn default_upper(members: u8) -> ZoneConfig {
    ZoneConfig {
        kind: MpeZoneKind::Upper,
        member_count: members,
        master_pitch_bend_range: 2,
        member_pitch_bend_range: 48,
        default_cc74: 64,
    }
}

#[test]
fn validates_single_and_dual_zone_boundaries() {
    let single_lower = MpeZoneLayout::new(default_lower(15), default_upper(0));
    assert!(single_lower.is_ok());
    if let Ok(layout) = single_lower {
        assert_eq!(layout.lower.member_range(), Some((1, 15)));
        assert_eq!(layout.upper.member_range(), None);
        assert_eq!(layout.zone_for_channel(0), Some((MpeZoneKind::Lower, true)));
        assert_eq!(
            layout.zone_for_channel(15),
            Some((MpeZoneKind::Lower, false))
        );
        assert!(layout.is_member_channel(MpeZoneKind::Lower, 1));
        assert!(!layout.is_member_channel(MpeZoneKind::Lower, 0));
    }

    let dual_ok = MpeZoneLayout::new(default_lower(7), default_upper(7));
    assert!(dual_ok.is_ok());
    if let Ok(layout) = dual_ok {
        assert_eq!(layout.lower.member_range(), Some((1, 7)));
        assert_eq!(layout.upper.member_range(), Some((8, 14)));
        assert_eq!(layout.zone_for_channel(0), Some((MpeZoneKind::Lower, true)));
        assert_eq!(
            layout.zone_for_channel(15),
            Some((MpeZoneKind::Upper, true))
        );
        assert_eq!(
            layout.zone_for_channel(8),
            Some((MpeZoneKind::Upper, false))
        );
    }

    let dual_overlap = MpeZoneLayout::new(default_lower(8), default_upper(7));
    assert_eq!(
        dual_overlap,
        Err(MpeAllocError::ZoneChannelOverlap {
            lower_members: 8,
            upper_members: 7,
        })
    );
    if let Err(err) = dual_overlap {
        assert!(err.to_string().contains("上下分区通道重叠"));
    }

    let bad_kind = MpeZoneLayout::new(default_upper(3), default_upper(0));
    assert_eq!(
        bad_kind,
        Err(MpeAllocError::ZoneKindMismatch {
            expected: MpeZoneKind::Lower,
            actual: MpeZoneKind::Upper,
        })
    );

    let bad_count = ZoneConfig::new(MpeZoneKind::Lower, 16, 2, 48, 64);
    assert_eq!(
        bad_count,
        Err(MpeAllocError::MemberCountOutOfRange {
            zone: MpeZoneKind::Lower,
            count: 16,
            max: 15,
        })
    );

    let bad_range = ZoneConfig::new(MpeZoneKind::Lower, 4, 2, 0, 64);
    assert_eq!(
        bad_range,
        Err(MpeAllocError::InvalidPitchBendRange { range: 0 })
    );

    let bad_cc74 = ZoneConfig::new(MpeZoneKind::Lower, 4, 2, 48, 128);
    assert_eq!(
        bad_cc74,
        Err(MpeAllocError::InvalidCc74Value { value: 128 })
    );
}

#[test]
fn steals_using_lru_policy_and_resets_expression() {
    let layout = MpeZoneLayout::new(default_lower(3), default_upper(0));
    assert!(layout.is_ok());
    let Ok(layout) = layout else {
        return;
    };
    let alloc = MpeZoneChannelAllocator::new(layout, StealPolicy::Lru);
    assert!(alloc.is_ok());
    let Ok(mut alloc) = alloc else {
        return;
    };

    let o1 = alloc.allocate_note(MpeZoneKind::Lower, 60, 100);
    let o2 = alloc.allocate_note(MpeZoneKind::Lower, 62, 90);
    let o3 = alloc.allocate_note(MpeZoneKind::Lower, 64, 80);
    assert!(o1.is_ok() && o2.is_ok() && o3.is_ok());
    let (Ok(o1), Ok(o2), Ok(o3)) = (o1, o2, o3) else {
        return;
    };
    assert_eq!((o1.channel, o2.channel, o3.channel), (1, 2, 3));

    assert!(alloc.set_pitch_bend(o1.channel, 16383).is_ok());
    assert!(alloc.set_cc74_slide(o1.channel, 120).is_ok());
    assert!(alloc.set_channel_pressure(o1.channel, 99).is_ok());

    let o4 = alloc.allocate_note(MpeZoneKind::Lower, 67, 110);
    assert!(o4.is_ok());
    let Ok(o4) = o4 else {
        return;
    };
    assert_eq!(o4.channel, o2.channel);
    assert_eq!(o4.stolen_note, Some(62));
    assert!(o4.reset_applied);

    let st2 = alloc.channel_state(o2.channel);
    assert!(st2.is_ok());
    if let Ok(st2) = st2 {
        assert_eq!(st2.note, Some(67));
        assert_eq!(st2.pitch_bend_raw, 8192);
        assert_eq!(st2.cc74_slide, 64);
        assert_eq!(st2.channel_pressure, 0);
    }

    let st1 = alloc.channel_state(o1.channel);
    assert!(st1.is_ok());
    if let Ok(st1) = st1 {
        assert_eq!(st1.pitch_bend_raw, 16383);
        assert_eq!(st1.cc74_slide, 120);
        assert_eq!(st1.channel_pressure, 99);
    }
}

#[test]
fn steals_lowest_velocity_and_reuses_same_pitch() {
    let layout = MpeZoneLayout::new(default_lower(2), default_upper(2));
    assert!(layout.is_ok());
    let Ok(layout) = layout else {
        return;
    };
    let alloc = MpeZoneChannelAllocator::new(layout, StealPolicy::LowestVelocity);
    assert!(alloc.is_ok());
    let Ok(mut alloc) = alloc else {
        return;
    };

    assert!(alloc.allocate_note(MpeZoneKind::Lower, 60, 110).is_ok());
    assert!(alloc.allocate_note(MpeZoneKind::Lower, 64, 42).is_ok());
    let stolen = alloc.allocate_note(MpeZoneKind::Lower, 67, 95);
    assert!(stolen.is_ok());
    if let Ok(stolen) = stolen {
        assert_eq!(stolen.channel, 2);
        assert_eq!(stolen.stolen_note, Some(64));
        assert!(!stolen.reused_same_pitch);
    }

    alloc.set_policy(StealPolicy::SamePitchReuse);
    assert_eq!(alloc.policy(), StealPolicy::SamePitchReuse);
    assert!(alloc.set_cc74_slide(1, 100).is_ok());
    let reused = alloc.allocate_note(MpeZoneKind::Lower, 60, 120);
    assert!(reused.is_ok());
    if let Ok(reused) = reused {
        assert_eq!(reused.channel, 1);
        assert_eq!(reused.stolen_note, Some(60));
        assert!(reused.reused_same_pitch);
    }
    let st1 = alloc.channel_state(1);
    assert!(st1.is_ok());
    if let Ok(st1) = st1 {
        assert_eq!(st1.cc74_slide, 64);
        assert_eq!(st1.velocity, 120);
    }
}

#[test]
fn isolates_pitch_bend_cc74_and_resets_cleanly() {
    let layout = MpeZoneLayout::new(default_lower(2), default_upper(2));
    assert!(layout.is_ok());
    let Ok(layout) = layout else {
        return;
    };
    let alloc = MpeZoneChannelAllocator::new(layout, StealPolicy::Lru);
    assert!(alloc.is_ok());
    let Ok(mut alloc) = alloc else {
        return;
    };

    let lo = alloc.allocate_note(MpeZoneKind::Lower, 50, 100);
    let up = alloc.allocate_note(MpeZoneKind::Upper, 72, 105);
    assert!(lo.is_ok() && up.is_ok());
    let (Ok(lo), Ok(up)) = (lo, up) else {
        return;
    };
    assert_eq!(lo.zone, MpeZoneKind::Lower);
    assert_eq!(up.zone, MpeZoneKind::Upper);
    assert_eq!(up.channel, 13);

    let pb_lo = alloc.set_pitch_bend(lo.channel, 0);
    assert!(pb_lo.is_ok());
    if let Ok(st) = pb_lo {
        assert!((st + 48.0).abs() < 1e-6);
    }
    assert!(
        alloc
            .update_pitch_bend_range(MpeZoneKind::Lower, 24)
            .is_ok()
    );
    let st_lo = alloc.channel_state(lo.channel);
    assert!(st_lo.is_ok());
    if let Ok(st_lo) = st_lo {
        assert!((st_lo.pitch_bend_semitones + 24.0).abs() < 1e-6);
    }

    let up_pb = alloc.set_pitch_bend(up.channel, 16383);
    assert!(up_pb.is_ok());
    if let Ok(st) = up_pb {
        assert!((st - 48.0).abs() < 1e-6);
    }

    let slide_norm = alloc.set_cc74_slide(up.channel, 127);
    assert!(slide_norm.is_ok());
    if let Ok(norm) = slide_norm {
        assert!((norm - 1.0).abs() < 1e-6);
    }

    let rel = alloc.release_note(MpeZoneKind::Lower, 50);
    assert_eq!(rel, Ok(Some(lo.channel)));
    let st_lo_after = alloc.channel_state(lo.channel);
    assert!(st_lo_after.is_ok());
    if let Ok(st_lo_after) = st_lo_after {
        assert_eq!(st_lo_after.state, VoiceState::Released);
        assert_eq!(st_lo_after.pitch_bend_raw, 8192);
        assert_eq!(st_lo_after.cc74_slide, 64);
    }

    assert!(alloc.release_channel(up.channel).is_ok());
    assert_eq!(alloc.active_count(MpeZoneKind::Upper), 0);
    assert_eq!(alloc.idle_count(MpeZoneKind::Upper), 2);

    assert!(alloc.reset_zone(MpeZoneKind::Lower).is_ok());
    assert_eq!(alloc.idle_count(MpeZoneKind::Lower), 2);
    assert!(alloc.reset_channel(lo.channel).is_ok());

    let d1 = alloc.state_digest();
    alloc.reset_all();
    let d2 = alloc.state_digest();
    assert_eq!(d1, d2);

    let new_layout = MpeZoneLayout::new(default_lower(3), default_upper(0));
    assert!(new_layout.is_ok());
    if let Ok(new_layout) = new_layout {
        assert!(alloc.reconfigure_layout(new_layout).is_ok());
        assert_eq!(alloc.layout().lower.member_count, 3);
        assert_eq!(
            alloc.allocate_note(MpeZoneKind::Upper, 60, 80),
            Err(MpeAllocError::ZoneDisabled {
                zone: MpeZoneKind::Upper
            })
        );
    }
}

#[test]
fn rejects_invalid_inputs_and_master_channels() {
    let layout = MpeZoneLayout::new(default_lower(4), default_upper(0));
    assert!(layout.is_ok());
    let Ok(layout) = layout else {
        return;
    };
    let alloc = MpeZoneChannelAllocator::new(layout, StealPolicy::Lru);
    assert!(alloc.is_ok());
    let Ok(mut alloc) = alloc else {
        return;
    };

    assert_eq!(
        alloc.set_pitch_bend(0, 8192),
        Err(MpeAllocError::NotMemberChannel { channel: 0 })
    );
    assert_eq!(
        alloc.set_cc74_slide(16, 64),
        Err(MpeAllocError::InvalidChannel { channel: 16 })
    );
    assert_eq!(
        alloc.set_pitch_bend(1, 16384),
        Err(MpeAllocError::InvalidPitchBendRaw { value: 16384 })
    );
    assert_eq!(
        alloc.set_cc74_slide(1, 128),
        Err(MpeAllocError::InvalidCc74Value { value: 128 })
    );
    assert_eq!(
        alloc.set_channel_pressure(1, 128),
        Err(MpeAllocError::InvalidPressureValue { value: 128 })
    );
    assert_eq!(
        alloc.allocate_note(MpeZoneKind::Lower, 128, 80),
        Err(MpeAllocError::InvalidNote { note: 128 })
    );
    assert_eq!(
        alloc.allocate_note(MpeZoneKind::Lower, 60, 128),
        Err(MpeAllocError::InvalidVelocity { velocity: 128 })
    );
    assert_eq!(
        alloc.update_pitch_bend_range(MpeZoneKind::Lower, 97),
        Err(MpeAllocError::InvalidPitchBendRange { range: 97 })
    );
}
