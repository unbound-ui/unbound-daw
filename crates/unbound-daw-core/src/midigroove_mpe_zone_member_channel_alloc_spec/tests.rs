use super::{
    MpeZone, MpeZoneAllocator, MpeZoneConfig, MpeZoneError, VoiceStealPolicy,
    encode_pitch_bend_14bit,
};

#[test]
fn config_validates_dual_zone_overlap_and_ranges() {
    let overlap = MpeZoneConfig {
        lower_member_count: 8,
        upper_member_count: 7,
        ..MpeZoneConfig::default()
    };
    let err = MpeZoneAllocator::new(overlap).err();
    assert_eq!(
        err,
        Some(MpeZoneError::ZoneOverlap {
            lower_members: 8,
            upper_members: 7,
        })
    );
    if let Some(msg) = err.map(|e| e.to_string()) {
        assert!(msg.contains("重叠"));
    }

    let valid_dual = MpeZoneConfig {
        lower_member_count: 7,
        upper_member_count: 7,
        ..MpeZoneConfig::default()
    };
    assert!(MpeZoneAllocator::new(valid_dual).is_ok());

    let bad_bend = MpeZoneConfig {
        lower_pitch_bend_range_semitones: 97,
        ..MpeZoneConfig::default()
    };
    assert_eq!(
        MpeZoneAllocator::new(bad_bend).err(),
        Some(MpeZoneError::PitchBendRangeOutOfRange { semitones: 97 })
    );
}

#[test]
fn round_robin_allocates_lower_and_upper_zones_correctly() -> Result<(), MpeZoneError> {
    let config = MpeZoneConfig {
        lower_member_count: 3,
        upper_member_count: 2,
        steal_policy: VoiceStealPolicy::OldestActive,
        ..MpeZoneConfig::default()
    };
    let mut alloc = MpeZoneAllocator::new(config)?;
    assert_eq!(alloc.member_channels(MpeZone::Lower), &[1, 2, 3]);
    assert_eq!(alloc.member_channels(MpeZone::Upper), &[14, 13]);

    let a1 = alloc.allocate_note(MpeZone::Lower, 60, 100, 0)?;
    let a2 = alloc.allocate_note(MpeZone::Lower, 64, 100, 10)?;
    let a3 = alloc.allocate_note(MpeZone::Lower, 67, 100, 20)?;
    assert_eq!([a1.channel, a2.channel, a3.channel], [1, 2, 3]);
    assert!(a1.stolen_voice.is_none());

    let u1 = alloc.allocate_note(MpeZone::Upper, 72, 90, 30)?;
    let u2 = alloc.allocate_note(MpeZone::Upper, 76, 90, 40)?;
    assert_eq!([u1.channel, u2.channel], [14, 13]);

    alloc.retire_channel(MpeZone::Lower, 2)?;
    let a4 = alloc.allocate_note(MpeZone::Lower, 62, 110, 50)?;
    assert_eq!(a4.channel, 2);
    assert!(a4.stolen_voice.is_none());
    Ok(())
}

#[test]
fn released_channel_reused_before_stealing_active_voice() -> Result<(), MpeZoneError> {
    let config = MpeZoneConfig {
        lower_member_count: 2,
        upper_member_count: 0,
        steal_policy: VoiceStealPolicy::OldestActive,
        ..MpeZoneConfig::default()
    };
    let mut alloc = MpeZoneAllocator::new(config)?;
    let v1 = alloc.allocate_note(MpeZone::Lower, 60, 100, 0)?;
    let v2 = alloc.allocate_note(MpeZone::Lower, 62, 100, 10)?;
    assert_eq!([v1.channel, v2.channel], [1, 2]);

    alloc.mark_note_off(MpeZone::Lower, 2, 25)?;
    assert_eq!(alloc.active_voice_count(MpeZone::Lower), 1);
    assert_eq!(alloc.occupied_channel_count(MpeZone::Lower), 2);

    let v3 = alloc.allocate_note(MpeZone::Lower, 64, 95, 30)?;
    assert_eq!(v3.channel, 2);
    assert!(v3.reused_released);
    assert_eq!(v3.stolen_voice.map(|s| s.note), Some(62));
    Ok(())
}

#[test]
fn steal_policies_match_contract() -> Result<(), MpeZoneError> {
    let low_vel_cfg = MpeZoneConfig {
        lower_member_count: 2,
        upper_member_count: 0,
        steal_policy: VoiceStealPolicy::LowestVelocity,
        ..MpeZoneConfig::default()
    };
    let mut alloc_vel = MpeZoneAllocator::new(low_vel_cfg)?;
    let _ = alloc_vel.allocate_note(MpeZone::Lower, 60, 110, 0)?;
    let _ = alloc_vel.allocate_note(MpeZone::Lower, 64, 42, 10)?;
    let stolen_vel = alloc_vel.allocate_note(MpeZone::Lower, 67, 100, 20)?;
    assert_eq!(stolen_vel.channel, 2);
    assert_eq!(stolen_vel.stolen_voice.map(|s| s.velocity), Some(42));

    let reject_cfg = MpeZoneConfig {
        lower_member_count: 1,
        upper_member_count: 0,
        steal_policy: VoiceStealPolicy::RejectWhenFull,
        ..MpeZoneConfig::default()
    };
    let mut alloc_reject = MpeZoneAllocator::new(reject_cfg)?;
    let _ = alloc_reject.allocate_note(MpeZone::Lower, 60, 100, 0)?;
    let err = alloc_reject
        .allocate_note(MpeZone::Lower, 62, 100, 10)
        .err();
    assert_eq!(
        err,
        Some(MpeZoneError::ZoneExhausted {
            zone: MpeZone::Lower
        })
    );
    Ok(())
}

#[test]
fn pitch_bend_range_sync_emits_rpn0_for_master_and_members() -> Result<(), MpeZoneError> {
    let config = MpeZoneConfig {
        lower_member_count: 2,
        upper_member_count: 0,
        ..MpeZoneConfig::default()
    };
    let mut alloc = MpeZoneAllocator::new(config)?;
    let v1 = alloc.allocate_note(MpeZone::Lower, 60, 100, 0)?;
    let report = alloc.sync_pitch_bend_range(MpeZone::Lower, 24, 4)?;
    assert_eq!(report.zone, MpeZone::Lower);
    assert_eq!(report.master_semitones, 4);
    assert_eq!(report.member_semitones, 24);
    assert_eq!(report.messages.len(), 18);
    assert_eq!(report.messages[0].channel, 0);
    assert_eq!(report.messages[2].value, 4);
    assert_eq!(report.messages[6].channel, 1);
    assert_eq!(report.messages[8].value, 24);
    assert_eq!(report.messages[12].channel, 2);
    assert_eq!(report.messages[14].value, 24);
    assert_eq!(alloc.sync_revision(MpeZone::Lower), 1);
    assert_eq!(
        alloc
            .voice(MpeZone::Lower, v1.channel)
            .map(|v| v.pitch_bend_range_semitones),
        Some(24)
    );
    Ok(())
}

#[test]
fn pitch_bend_encoding_and_expression_update() -> Result<(), MpeZoneError> {
    assert_eq!(encode_pitch_bend_14bit(0.0, 48)?, 8192);
    assert_eq!(encode_pitch_bend_14bit(48.0, 48)?, 16383);
    assert_eq!(encode_pitch_bend_14bit(-48.0, 48)?, 0);

    let mut alloc = MpeZoneAllocator::new(MpeZoneConfig::default())?;
    let v = alloc.allocate_note(MpeZone::Lower, 60, 90, 0)?;
    let encoded = alloc.update_expression(MpeZone::Lower, v.channel, 12.0, 100, 88)?;
    assert_eq!(encoded, 10240);
    let stored = alloc.voice(MpeZone::Lower, v.channel);
    assert_eq!(stored.map(|s| s.slide_cc74), Some(100));
    assert_eq!(stored.map(|s| s.pressure), Some(88));
    Ok(())
}

#[test]
fn reconfigure_evicts_voices_on_removed_channels() -> Result<(), MpeZoneError> {
    let config = MpeZoneConfig {
        lower_member_count: 4,
        upper_member_count: 0,
        ..MpeZoneConfig::default()
    };
    let mut alloc = MpeZoneAllocator::new(config)?;
    let _ = alloc.allocate_note(MpeZone::Lower, 60, 100, 0)?;
    let _ = alloc.allocate_note(MpeZone::Lower, 62, 100, 5)?;
    let _ = alloc.allocate_note(MpeZone::Lower, 64, 100, 10)?;
    let _ = alloc.allocate_note(MpeZone::Lower, 65, 100, 15)?;

    let shrunk = MpeZoneConfig {
        lower_member_count: 2,
        upper_member_count: 2,
        lower_pitch_bend_range_semitones: 24,
        ..config
    };
    let evicted = alloc.reconfigure(shrunk)?;
    assert_eq!(evicted.len(), 2);
    assert_eq!(evicted[0].channel, 3);
    assert_eq!(evicted[1].channel, 4);
    assert_eq!(alloc.occupied_channel_count(MpeZone::Lower), 2);
    assert_eq!(
        alloc
            .voice(MpeZone::Lower, 1)
            .map(|v| v.pitch_bend_range_semitones),
        Some(24)
    );
    Ok(())
}
