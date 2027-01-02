use super::*;

#[test]
fn midi_channel_validation_and_conversions() {
    assert_eq!(
        MidiChannel::from_one_based(1).map(|c| c.to_zero_based()),
        Ok(0)
    );
    assert_eq!(
        MidiChannel::from_one_based(16).map(|c| c.to_zero_based()),
        Ok(15)
    );
    assert_eq!(
        MidiChannel::from_zero_based(0).map(|c| c.to_one_based()),
        Ok(1)
    );
    assert_eq!(
        MidiChannel::from_zero_based(15).map(|c| c.to_one_based()),
        Ok(16)
    );
    assert!(matches!(
        MidiChannel::from_one_based(0),
        Err(MpeAllocError::InvalidChannel(0))
    ));
    assert!(matches!(
        MidiChannel::from_one_based(17),
        Err(MpeAllocError::InvalidChannel(17))
    ));
    assert!(matches!(
        MidiChannel::from_zero_based(16),
        Err(MpeAllocError::InvalidChannel(17))
    ));
}

#[test]
fn layout_validation_single_and_dual_zones() {
    let lower_full = MpeLayoutConfig::single_lower(15);
    assert!(lower_full.is_ok());
    let upper_full = MpeLayoutConfig::single_upper(15);
    assert!(upper_full.is_ok());

    let dual_ok = MpeLayoutConfig::dual(
        MpeZoneConfig::default_lower(7)
            .unwrap_or_else(|_| MpeZoneConfig::disabled(MpeZoneId::Lower)),
        MpeZoneConfig::default_upper(7)
            .unwrap_or_else(|_| MpeZoneConfig::disabled(MpeZoneId::Upper)),
    );
    assert!(dual_ok.is_ok());

    let dual_overlap = MpeLayoutConfig::dual(
        MpeZoneConfig::default_lower(8)
            .unwrap_or_else(|_| MpeZoneConfig::disabled(MpeZoneId::Lower)),
        MpeZoneConfig::default_upper(7)
            .unwrap_or_else(|_| MpeZoneConfig::disabled(MpeZoneId::Upper)),
    );
    assert!(matches!(
        dual_overlap,
        Err(MpeAllocError::ZoneOverlap {
            lower_members: 8,
            upper_members: 7
        })
    ));

    let mismatched = MpeLayoutConfig::dual(
        MpeZoneConfig::default_upper(4)
            .unwrap_or_else(|_| MpeZoneConfig::disabled(MpeZoneId::Upper)),
        MpeZoneConfig::default_lower(4)
            .unwrap_or_else(|_| MpeZoneConfig::disabled(MpeZoneId::Lower)),
    );
    assert!(matches!(
        mismatched,
        Err(MpeAllocError::ZoneMismatch { .. })
    ));
}

#[test]
fn pitch_bend_encoding_and_semitone_conversion() {
    let center = PitchBendValue::center();
    assert_eq!(center.raw(), 8192);
    assert_eq!(center.to_midi_bytes(), [0, 64]);
    assert!((center.to_normalized()).abs() < 1e-12);

    let min_pb = PitchBendValue::from_midi_bytes(0, 0);
    assert!(min_pb.is_ok());
    if let Ok(pb) = min_pb {
        assert_eq!(pb.raw(), 0);
        assert!((pb.to_normalized() + 1.0).abs() < 1e-12);
        assert!((pb.to_semitones(48) + 48.0).abs() < 1e-9);
    }

    let max_pb = PitchBendValue::from_midi_bytes(127, 127);
    assert!(max_pb.is_ok());
    if let Ok(pb) = max_pb {
        assert_eq!(pb.raw(), 16383);
        assert!((pb.to_normalized() - 1.0).abs() < 1e-12);
        assert!((pb.to_semitones(48) - 48.0).abs() < 1e-9);
    }

    let semi_pb = PitchBendValue::from_semitones(12.0, 48);
    assert!(semi_pb.is_ok());
    if let Ok(pb) = semi_pb {
        assert!((pb.to_semitones(48) - 12.0).abs() < 0.02);
    }

    assert!(matches!(
        PitchBendValue::from_raw(16384),
        Err(MpeAllocError::InvalidPitchBendValue(16384))
    ));
    assert!(matches!(
        PitchBendValue::from_semitones(f64::NAN, 48),
        Err(MpeAllocError::NonFiniteSemitones)
    ));
    assert!(matches!(
        PitchBendValue::from_midi_bytes(128, 0),
        Err(MpeAllocError::InvalidMidiDataByte(128))
    ));
}

#[test]
fn round_robin_and_expression_resets_on_alloc() {
    let layout = match MpeLayoutConfig::single_lower(3) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut alloc = match MpeZoneAllocator::new(layout) {
        Ok(v) => v,
        Err(_) => return,
    };

    let a = alloc.allocate_note(
        MpeZoneId::Lower,
        60,
        100,
        10,
        ChannelAllocPolicy::RoundRobin,
        VoiceStealPolicy::RejectNew,
    );
    let b = alloc.allocate_note(
        MpeZoneId::Lower,
        64,
        100,
        20,
        ChannelAllocPolicy::RoundRobin,
        VoiceStealPolicy::RejectNew,
    );
    let c = alloc.allocate_note(
        MpeZoneId::Lower,
        67,
        100,
        30,
        ChannelAllocPolicy::RoundRobin,
        VoiceStealPolicy::RejectNew,
    );

    assert_eq!(a.as_ref().map(|o| o.channel.to_one_based()), Ok(2));
    assert_eq!(b.as_ref().map(|o| o.channel.to_one_based()), Ok(3));
    assert_eq!(c.as_ref().map(|o| o.channel.to_one_based()), Ok(4));

    if let Ok(outcome) = &a {
        assert!(matches!(
            outcome.commands.first(),
            Some(MpeMidiCommand::PitchBend { value, .. }) if *value == PitchBendValue::center()
        ));
        assert!(matches!(
            outcome.commands.last(),
            Some(MpeMidiCommand::NoteOn {
                note: 60,
                velocity: 100,
                ..
            })
        ));
    }

    let overflow = alloc.allocate_note(
        MpeZoneId::Lower,
        72,
        100,
        40,
        ChannelAllocPolicy::RoundRobin,
        VoiceStealPolicy::RejectNew,
    );
    assert!(matches!(
        overflow,
        Err(MpeAllocError::NoAvailableChannel(MpeZoneId::Lower))
    ));
}

#[test]
fn lru_and_same_note_preferred_policies() {
    let layout = match MpeLayoutConfig::single_lower(3) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut alloc = match MpeZoneAllocator::new(layout) {
        Ok(v) => v,
        Err(_) => return,
    };

    let n1 = alloc.allocate_note(
        MpeZoneId::Lower,
        60,
        90,
        1,
        ChannelAllocPolicy::LowestChannel,
        VoiceStealPolicy::RejectNew,
    );
    let n2 = alloc.allocate_note(
        MpeZoneId::Lower,
        64,
        90,
        2,
        ChannelAllocPolicy::LowestChannel,
        VoiceStealPolicy::RejectNew,
    );
    let (t1, t2) = match (n1, n2) {
        (Ok(o1), Ok(o2)) => (o1.token, o2.token),
        _ => return,
    };

    assert!(alloc.release_note(t1, 0, 10).is_ok());
    assert!(alloc.release_note(t2, 0, 5).is_ok());

    let reused_same = alloc.allocate_note(
        MpeZoneId::Lower,
        60,
        100,
        20,
        ChannelAllocPolicy::SameNotePreferred,
        VoiceStealPolicy::RejectNew,
    );
    assert_eq!(
        reused_same.as_ref().map(|o| o.channel.to_one_based()),
        Ok(2)
    );

    let lru_pick = alloc.allocate_note(
        MpeZoneId::Lower,
        70,
        100,
        21,
        ChannelAllocPolicy::LeastRecentlyUsed,
        VoiceStealPolicy::RejectNew,
    );
    assert_eq!(lru_pick.as_ref().map(|o| o.channel.to_one_based()), Ok(4));
}

#[test]
fn voice_stealing_policies() {
    let layout = match MpeLayoutConfig::single_lower(2) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut alloc = match MpeZoneAllocator::new(layout) {
        Ok(v) => v,
        Err(_) => return,
    };

    let v1 = alloc.allocate_note(
        MpeZoneId::Lower,
        60,
        110,
        10,
        ChannelAllocPolicy::LowestChannel,
        VoiceStealPolicy::RejectNew,
    );
    let v2 = alloc.allocate_note(
        MpeZoneId::Lower,
        64,
        40,
        20,
        ChannelAllocPolicy::LowestChannel,
        VoiceStealPolicy::RejectNew,
    );
    let (t1, t2) = match (v1, v2) {
        (Ok(o1), Ok(o2)) => (o1.token, o2.token),
        _ => return,
    };

    let steal_quiet = alloc.allocate_note(
        MpeZoneId::Lower,
        67,
        90,
        30,
        ChannelAllocPolicy::LowestChannel,
        VoiceStealPolicy::StealLowestVelocity,
    );
    assert_eq!(steal_quiet.as_ref().map(|o| o.stolen_token), Ok(Some(t2)));

    assert!(alloc.enter_release_tail(t1, 35).is_ok());
    let steal_rel = alloc.allocate_note(
        MpeZoneId::Lower,
        72,
        100,
        40,
        ChannelAllocPolicy::LowestChannel,
        VoiceStealPolicy::StealReleasingFirst,
    );
    assert_eq!(steal_rel.as_ref().map(|o| o.stolen_token), Ok(Some(t1)));
}

#[test]
fn master_and_member_pitch_bend_timbre_and_pressure() {
    let layout = match MpeLayoutConfig::single_upper(4) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut alloc = match MpeZoneAllocator::new(layout) {
        Ok(v) => v,
        Err(_) => return,
    };

    let allocated = alloc.allocate_note(
        MpeZoneId::Upper,
        60,
        100,
        1,
        ChannelAllocPolicy::LowestChannel,
        VoiceStealPolicy::RejectNew,
    );
    let outcome = match allocated {
        Ok(o) => o,
        Err(_) => return,
    };
    assert_eq!(outcome.channel.to_one_based(), 12);

    let master_pb = PitchBendValue::from_semitones(2.0, 2);
    if let Ok(pb) = master_pb {
        assert!(alloc.set_master_pitch_bend(MpeZoneId::Upper, pb).is_ok());
    }
    assert!(
        alloc
            .set_member_pitch_bend_semitones(outcome.token, 12.0)
            .is_ok()
    );
    assert!(alloc.set_member_timbre(outcome.token, 96).is_ok());
    assert!(alloc.set_member_pressure(outcome.token, 80).is_ok());
    assert!(alloc.set_master_timbre(MpeZoneId::Upper, 64).is_ok());
    assert!(alloc.set_master_pressure(MpeZoneId::Upper, 32).is_ok());

    let effective = alloc.effective_pitch_semitones(outcome.token);
    assert!(effective.is_ok());
    if let Ok(pitch) = effective {
        assert!((pitch - 74.0).abs() < 0.05);
    }

    assert!(matches!(
        alloc.set_member_timbre(outcome.token, 128),
        Err(MpeAllocError::InvalidMidiDataByte(128))
    ));
    assert!(matches!(
        alloc.set_member_pressure(outcome.token, 200),
        Err(MpeAllocError::InvalidMidiDataByte(200))
    ));
}

#[test]
fn mcm_messages_reconfigure_and_reset_zone() {
    let layout = match MpeLayoutConfig::single_lower(5) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut alloc = match MpeZoneAllocator::new(layout) {
        Ok(v) => v,
        Err(_) => return,
    };

    let mcm = alloc.build_mcm_messages(MpeZoneId::Lower);
    assert!(mcm.is_ok());
    if let Ok(msgs) = mcm {
        assert_eq!(msgs.len(), 12);
        assert!(matches!(
            msgs.get(2),
            Some(MpeMidiCommand::ControlChange {
                controller: 6,
                value: 5,
                ..
            })
        ));
    }

    let _ = alloc.allocate_note(
        MpeZoneId::Lower,
        60,
        100,
        1,
        ChannelAllocPolicy::LowestChannel,
        VoiceStealPolicy::RejectNew,
    );
    let snap = alloc.snapshot_zone(MpeZoneId::Lower);
    assert_eq!(snap.active_count, 1);
    assert_eq!(snap.idle_count, 4);

    let reset_cmds = alloc.reset_zone(MpeZoneId::Lower, 50);
    assert!(reset_cmds.is_ok());
    assert_eq!(alloc.snapshot_zone(MpeZoneId::Lower).active_count, 0);

    let _ = alloc.allocate_note(
        MpeZoneId::Lower,
        62,
        100,
        60,
        ChannelAllocPolicy::LowestChannel,
        VoiceStealPolicy::RejectNew,
    );
    let shrunken = match MpeLayoutConfig::single_lower(2) {
        Ok(v) => v,
        Err(_) => return,
    };
    let reconf_cmds = alloc.reconfigure_layout(shrunken);
    assert!(reconf_cmds.is_ok());
    assert_eq!(alloc.snapshot_zone(MpeZoneId::Lower).member_count, 2);
}

#[test]
fn error_messages_are_chinese_and_disabled_zone_rejected() {
    let layout = match MpeLayoutConfig::single_lower(4) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut alloc = match MpeZoneAllocator::new(layout) {
        Ok(v) => v,
        Err(_) => return,
    };
    let err = alloc.allocate_note(
        MpeZoneId::Upper,
        60,
        100,
        1,
        ChannelAllocPolicy::RoundRobin,
        VoiceStealPolicy::RejectNew,
    );
    assert!(matches!(
        err,
        Err(MpeAllocError::ZoneDisabled(MpeZoneId::Upper))
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("分区"));
        assert!(msg.contains("未启用"));
    }
}
