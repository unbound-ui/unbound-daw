use super::{
    ChannelAllocationPolicy, McmRpnMessage, MidiCcTuple, MpeAllocatorError, MpeZone,
    MpeZoneAllocator, MpeZoneLayout, PitchBendRangeRpnMessage, VoiceStealPolicy,
};

#[test]
fn dual_zone_layout_and_mcm_roundtrip() -> Result<(), MpeAllocatorError> {
    let layout = MpeZoneLayout::new(7, 7)?;
    assert!(layout.is_zone_enabled(MpeZone::Lower));
    assert!(layout.is_zone_enabled(MpeZone::Upper));
    assert_eq!(layout.member_range(MpeZone::Lower), Some((2, 8)));
    assert_eq!(layout.member_range(MpeZone::Upper), Some((9, 15)));
    assert_eq!(layout.classify_channel(1), Some((MpeZone::Lower, true)));
    assert_eq!(layout.classify_channel(8), Some((MpeZone::Lower, false)));
    assert_eq!(layout.classify_channel(9), Some((MpeZone::Upper, false)));
    assert_eq!(layout.classify_channel(16), Some((MpeZone::Upper, true)));

    let mcm_msgs = layout.to_mcm_messages();
    assert_eq!(mcm_msgs.len(), 2);
    let cc_tuples = mcm_msgs[0].to_cc_tuples();
    let parsed = McmRpnMessage::from_cc_tuples(&cc_tuples)?;
    assert_eq!(parsed, mcm_msgs[0]);
    let rebuilt = MpeZoneLayout::from_mcm_messages(&mcm_msgs)?;
    assert_eq!(rebuilt.lower_members, 7);
    assert_eq!(rebuilt.upper_members, 7);
    Ok(())
}

#[test]
fn rejects_overlapping_zones_and_invalid_mcm() {
    let overlap = MpeZoneLayout::new(8, 7);
    assert!(matches!(
        overlap,
        Err(MpeAllocatorError::ZonesOverlap {
            lower_members: 8,
            upper_members: 7
        })
    ));

    let bad_count = MpeZoneLayout::new(16, 0);
    assert!(matches!(
        bad_count,
        Err(MpeAllocatorError::MemberCountOutOfRange {
            zone: MpeZone::Lower,
            count: 16,
            max_allowed: 15
        })
    ));

    let bad_tuples = [
        MidiCcTuple {
            channel: 1,
            controller: 101,
            value: 0,
        },
        MidiCcTuple {
            channel: 1,
            controller: 100,
            value: 5,
        },
        MidiCcTuple {
            channel: 1,
            controller: 6,
            value: 4,
        },
        MidiCcTuple {
            channel: 1,
            controller: 38,
            value: 0,
        },
    ];
    assert!(matches!(
        McmRpnMessage::from_cc_tuples(&bad_tuples),
        Err(MpeAllocatorError::InvalidRpnMessage { .. })
    ));

    let single_upper = MpeZoneLayout::new(0, 15);
    assert!(single_upper.is_ok());
    if let Ok(layout) = single_upper {
        assert_eq!(layout.member_range(MpeZone::Upper), Some((1, 15)));
    }
}

#[test]
fn round_robin_and_least_recently_released_allocation() -> Result<(), MpeAllocatorError> {
    let layout = MpeZoneLayout::new(3, 0)?;
    let mut rr = MpeZoneAllocator::new(
        layout,
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealPolicy::Oldest,
    )?;
    let a = rr.allocate_note(MpeZone::Lower, 1, 60, 100)?;
    let b = rr.allocate_note(MpeZone::Lower, 2, 62, 100)?;
    let c = rr.allocate_note(MpeZone::Lower, 3, 64, 100)?;
    assert_eq!(a.voice.channel, 2);
    assert_eq!(b.voice.channel, 3);
    assert_eq!(c.voice.channel, 4);
    rr.release_note(1)?;
    let d = rr.allocate_note(MpeZone::Lower, 4, 65, 100)?;
    assert_eq!(d.voice.channel, 2);

    let mut lrr = MpeZoneAllocator::new(
        layout,
        ChannelAllocationPolicy::LeastRecentlyReleased,
        VoiceStealPolicy::Oldest,
    )?;
    lrr.allocate_note(MpeZone::Lower, 10, 60, 90)?;
    lrr.allocate_note(MpeZone::Lower, 11, 62, 90)?;
    lrr.allocate_note(MpeZone::Lower, 12, 64, 90)?;
    lrr.release_note(11)?;
    lrr.release_note(10)?;
    let reused_first = lrr.allocate_note(MpeZone::Lower, 13, 67, 90)?;
    let reused_second = lrr.allocate_note(MpeZone::Lower, 14, 69, 90)?;
    assert_eq!(reused_first.voice.channel, 3);
    assert_eq!(reused_second.voice.channel, 2);
    Ok(())
}

#[test]
fn voice_stealing_oldest_quietest_and_same_pitch() -> Result<(), MpeAllocatorError> {
    let layout = MpeZoneLayout::new(3, 0)?;

    let mut oldest = MpeZoneAllocator::new(
        layout,
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealPolicy::Oldest,
    )?;
    oldest.allocate_note(MpeZone::Lower, 1, 60, 120)?;
    oldest.allocate_note(MpeZone::Lower, 2, 64, 40)?;
    oldest.allocate_note(MpeZone::Lower, 3, 67, 80)?;
    let out_old = oldest.allocate_note(MpeZone::Lower, 4, 72, 100)?;
    assert_eq!(out_old.stolen_voice.map(|v| v.note_id), Some(1));
    assert_eq!(out_old.voice.channel, 2);

    let mut quietest = MpeZoneAllocator::new(
        layout,
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealPolicy::Quietest,
    )?;
    quietest.allocate_note(MpeZone::Lower, 10, 60, 110)?;
    quietest.allocate_note(MpeZone::Lower, 11, 64, 25)?;
    quietest.allocate_note(MpeZone::Lower, 12, 67, 95)?;
    let out_quiet = quietest.allocate_note(MpeZone::Lower, 13, 72, 100)?;
    assert_eq!(out_quiet.stolen_voice.map(|v| v.note_id), Some(11));
    assert_eq!(out_quiet.voice.channel, 3);

    let mut same_pitch = MpeZoneAllocator::new(
        layout,
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealPolicy::SamePitch,
    )?;
    same_pitch.allocate_note(MpeZone::Lower, 20, 60, 100)?;
    same_pitch.allocate_note(MpeZone::Lower, 21, 64, 100)?;
    same_pitch.allocate_note(MpeZone::Lower, 22, 67, 100)?;
    let out_same = same_pitch.allocate_note(MpeZone::Lower, 23, 64, 110)?;
    assert_eq!(out_same.stolen_voice.map(|v| v.note_id), Some(21));
    assert_eq!(out_same.voice.channel, 3);
    let out_fallback = same_pitch.allocate_note(MpeZone::Lower, 24, 71, 110)?;
    assert_eq!(out_fallback.stolen_voice.map(|v| v.note_id), Some(20));
    Ok(())
}

#[test]
fn per_member_expression_and_sustain_isolation() -> Result<(), MpeAllocatorError> {
    let layout = MpeZoneLayout::new(2, 2)?.with_pitch_bend_ranges(48, 48, 2, 2)?;
    let mut alloc = MpeZoneAllocator::new(
        layout,
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealPolicy::Oldest,
    )?;
    let lower_a = alloc.allocate_note(MpeZone::Lower, 1, 60, 100)?;
    let lower_b = alloc.allocate_note(MpeZone::Lower, 2, 64, 100)?;
    let upper_a = alloc.allocate_note(MpeZone::Upper, 3, 72, 100)?;

    alloc.set_member_pitch_bend_semitones(MpeZone::Lower, lower_a.voice.channel, 12.0)?;
    alloc.set_member_pitch_bend_semitones(MpeZone::Lower, lower_b.voice.channel, -24.0)?;
    alloc.set_member_slide_cc74(MpeZone::Lower, lower_a.voice.channel, 110)?;
    alloc.set_member_slide_cc74(MpeZone::Lower, lower_b.voice.channel, 12)?;
    alloc.set_member_pressure(MpeZone::Lower, lower_a.voice.channel, 99)?;
    alloc.set_zone_master_pitch_bend_raw(MpeZone::Lower, 16383)?;

    let snap_a = alloc.member_expression_snapshot(MpeZone::Lower, lower_a.voice.channel)?;
    let snap_b = alloc.member_expression_snapshot(MpeZone::Lower, lower_b.voice.channel)?;
    let snap_u = alloc.member_expression_snapshot(MpeZone::Upper, upper_a.voice.channel)?;
    assert!((snap_a.pitch_bend_semitones - 12.0).abs() < 0.05);
    assert!((snap_b.pitch_bend_semitones + 24.0).abs() < 0.05);
    assert_eq!(snap_a.slide_cc74, 110);
    assert_eq!(snap_b.slide_cc74, 12);
    assert_eq!(snap_a.pressure, 99);
    assert_eq!(snap_b.pressure, 0);
    assert_eq!(snap_u.slide_cc74, 64);

    let eff_a = alloc.effective_pitch_bend_semitones(MpeZone::Lower, lower_a.voice.channel)?;
    let eff_u = alloc.effective_pitch_bend_semitones(MpeZone::Upper, upper_a.voice.channel)?;
    assert!((eff_a - 14.0).abs() < 0.05);
    assert!(eff_u.abs() < 0.05);

    alloc.set_member_sustain_pedal(MpeZone::Lower, lower_a.voice.channel, 127)?;
    let rel_a = alloc.release_note(1)?;
    let rel_b = alloc.release_note(2)?;
    assert!(rel_a.deferred_by_sustain);
    assert!(!rel_b.deferred_by_sustain);
    assert!(alloc.active_voice(1).is_some());
    assert!(alloc.active_voice(2).is_none());

    let released = alloc.set_member_sustain_pedal(MpeZone::Lower, lower_a.voice.channel, 0)?;
    assert_eq!(released.len(), 1);
    assert_eq!(released[0].released_note_id, 1);
    assert!(alloc.active_voice(1).is_none());
    Ok(())
}

#[test]
fn zone_sustain_and_pitch_bend_rpn_messages() -> Result<(), MpeAllocatorError> {
    let layout = MpeZoneLayout::new(2, 1)?.with_pitch_bend_ranges(48, 24, 2, 12)?;
    let rpns = layout.pitch_bend_rpn_messages();
    assert_eq!(rpns.len(), 5);
    assert_eq!(rpns[0], PitchBendRangeRpnMessage::new(1, 2, 0)?);
    assert_eq!(rpns[1], PitchBendRangeRpnMessage::new(2, 48, 0)?);
    assert_eq!(rpns[3], PitchBendRangeRpnMessage::new(16, 12, 0)?);
    assert_eq!(rpns[4], PitchBendRangeRpnMessage::new(15, 24, 0)?);

    let mut alloc = MpeZoneAllocator::new(
        layout,
        ChannelAllocationPolicy::RoundRobin,
        VoiceStealPolicy::Oldest,
    )?;
    alloc.allocate_note(MpeZone::Lower, 100, 60, 80)?;
    alloc.allocate_note(MpeZone::Upper, 200, 72, 80)?;
    alloc.set_zone_sustain_pedal(MpeZone::Lower, 100)?;
    assert!(alloc.release_note(100)?.deferred_by_sustain);
    assert!(!alloc.release_note(200)?.deferred_by_sustain);
    let lifted = alloc.set_zone_sustain_pedal(MpeZone::Lower, 0)?;
    assert_eq!(lifted.len(), 1);
    assert_eq!(lifted[0].released_note_id, 100);
    assert_eq!(alloc.active_voice_count(MpeZone::Lower), 0);
    assert_eq!(alloc.free_channel_count(MpeZone::Lower), 2);
    Ok(())
}

#[test]
fn chinese_error_messages_and_edge_guards() {
    let layout = MpeZoneLayout::new(2, 0);
    assert!(layout.is_ok());
    if let Ok(cfg) = layout
        && let Ok(mut alloc) = MpeZoneAllocator::new(
            cfg,
            ChannelAllocationPolicy::RoundRobin,
            VoiceStealPolicy::Oldest,
        )
    {
        let disabled = alloc.allocate_note(MpeZone::Upper, 1, 60, 100);
        if let Err(err) = disabled {
            let text = err.to_string();
            assert!(text.contains("上声区"));
            assert!(text.contains("未启用"));
        } else {
            assert!(disabled.is_err());
        }

        let bad_channel = alloc.set_member_slide_cc74(MpeZone::Lower, 1, 64);
        if let Err(err) = bad_channel {
            assert!(err.to_string().contains("不属于下声区"));
        } else {
            assert!(bad_channel.is_err());
        }

        let bad_pb = alloc.set_member_pitch_bend_semitones(MpeZone::Lower, 2, 60.0);
        if let Err(err) = bad_pb {
            assert!(err.to_string().contains("超出当前通道弯音范围"));
        } else {
            assert!(bad_pb.is_err());
        }
    }
}
