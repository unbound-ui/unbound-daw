use super::{
    MpeSpecError, MpeVoiceAllocator, MpeZoneConfig, MpeZoneKind, PitchBendRangeSpec, VoiceKey,
    combine_pitch_bend_lsb_msb, default_master_bend_semitones, default_member_bend_semitones,
    pitch_bend_14bit_to_semitones, pitch_bend_center_value, semitones_to_pitch_bend_14bit,
    split_pitch_bend_lsb_msb,
};

#[test]
fn single_lower_zone_channel_layout() {
    let config = match MpeZoneConfig::single_lower(15) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert!(config.is_zone_enabled(MpeZoneKind::Lower));
    assert!(!config.is_zone_enabled(MpeZoneKind::Upper));
    assert_eq!(config.member_channels(MpeZoneKind::Lower).len(), 15);
    assert_eq!(config.member_channels(MpeZoneKind::Lower)[0], 1);
    assert_eq!(config.member_channels(MpeZoneKind::Lower)[14], 15);
    assert_eq!(config.is_master_channel(0), Ok(Some(MpeZoneKind::Lower)));
    assert_eq!(config.is_master_channel(15), Ok(None));
    assert_eq!(
        config.member_zone_of_channel(5),
        Ok(Some(MpeZoneKind::Lower))
    );
    assert!(config.unassigned_channels().is_empty());
}

#[test]
fn single_upper_zone_channel_layout() {
    let config = match MpeZoneConfig::single_upper(4) {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert!(!config.is_zone_enabled(MpeZoneKind::Lower));
    assert!(config.is_zone_enabled(MpeZoneKind::Upper));
    assert_eq!(
        config.member_channels(MpeZoneKind::Upper),
        vec![14, 13, 12, 11]
    );
    assert_eq!(config.is_master_channel(15), Ok(Some(MpeZoneKind::Upper)));
    assert_eq!(config.is_master_channel(0), Ok(None));
    assert_eq!(
        config.member_zone_of_channel(11),
        Ok(Some(MpeZoneKind::Upper))
    );
    assert_eq!(config.unassigned_channels().len(), 11);
}

#[test]
fn dual_zone_overlap_and_limit_checks() {
    let valid = MpeZoneConfig::new(7, 7, PitchBendRangeSpec::default_spec());
    assert!(valid.is_ok());

    let overlap = MpeZoneConfig::new(8, 7, PitchBendRangeSpec::default_spec());
    assert_eq!(
        overlap,
        Err(MpeSpecError::ZonesOverlap {
            lower_members: 8,
            upper_members: 7,
            limit: 14,
        })
    );

    let single_overflow = MpeZoneConfig::single_lower(16);
    assert_eq!(
        single_overflow,
        Err(MpeSpecError::MemberCountExceedsSingleLimit {
            zone: MpeZoneKind::Lower,
            requested: 16,
            limit: 15,
        })
    );
}

#[test]
fn pitch_bend_default_range_48_semitones_roundtrip() {
    assert_eq!(default_member_bend_semitones(), 48);
    assert_eq!(default_master_bend_semitones(), 2);
    assert_eq!(pitch_bend_center_value(), 8192);

    let center = semitones_to_pitch_bend_14bit(0.0, 48);
    assert_eq!(center, Ok(8192));
    let max_raw = semitones_to_pitch_bend_14bit(48.0, 48);
    assert_eq!(max_raw, Ok(16383));
    let min_raw = semitones_to_pitch_bend_14bit(-48.0, 48);
    assert_eq!(min_raw, Ok(0));

    let up_12 = match semitones_to_pitch_bend_14bit(12.0, 48) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let back_12 = match pitch_bend_14bit_to_semitones(up_12, 48) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert!((back_12 - 12.0).abs() < 0.01);

    let (lsb, msb) = match split_pitch_bend_lsb_msb(up_12) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    assert_eq!(combine_pitch_bend_lsb_msb(lsb, msb), Ok(up_12));
}

#[test]
fn pitch_bend_validation_errors_are_chinese() {
    let err = match semitones_to_pitch_bend_14bit(49.0, 48) {
        Ok(_) => {
            assert!(false, "应当拒绝超范围弯音");
            return;
        }
        Err(e) => e,
    };
    assert!(err.to_string().contains("半音偏移量"));

    let bad_lsb = combine_pitch_bend_lsb_msb(128, 0);
    assert!(bad_lsb.is_err());

    let bad_raw = pitch_bend_14bit_to_semitones(16384, 48);
    assert!(bad_raw.is_err());

    let bad_range = PitchBendRangeSpec::new(2, 97);
    assert!(bad_range.is_err());
}

#[test]
fn round_robin_allocation_and_busy_channel_reuse() {
    let cfg = match MpeZoneConfig::new(3, 2, PitchBendRangeSpec::default_spec()) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };
    let mut alloc = MpeVoiceAllocator::new(cfg);

    let k1 = match VoiceKey::new(60, 1) {
        Ok(k) => k,
        Err(_) => return,
    };
    let k2 = match VoiceKey::new(64, 2) {
        Ok(k) => k,
        Err(_) => return,
    };
    let k3 = match VoiceKey::new(67, 3) {
        Ok(k) => k,
        Err(_) => return,
    };
    let k4 = match VoiceKey::new(72, 4) {
        Ok(k) => k,
        Err(_) => return,
    };

    let a1 = match alloc.allocate(MpeZoneKind::Lower, k1) {
        Ok(a) => a,
        Err(_) => return,
    };
    let a2 = match alloc.allocate(MpeZoneKind::Lower, k2) {
        Ok(a) => a,
        Err(_) => return,
    };
    let a3 = match alloc.allocate(MpeZoneKind::Lower, k3) {
        Ok(a) => a,
        Err(_) => return,
    };
    assert_eq!(a1.channel, 1);
    assert_eq!(a2.channel, 2);
    assert_eq!(a3.channel, 3);
    assert!(!a1.reused_busy_channel);
    assert!(!a2.reused_busy_channel);
    assert!(!a3.reused_busy_channel);

    let a4 = match alloc.allocate(MpeZoneKind::Lower, k4) {
        Ok(a) => a,
        Err(_) => return,
    };
    assert_eq!(a4.channel, 1);
    assert!(a4.reused_busy_channel);
    assert_eq!(alloc.active_count_on_channel(MpeZoneKind::Lower, 1), 2);

    let released = alloc.release(k2);
    assert!(released.is_ok());

    let k5 = match VoiceKey::new(65, 5) {
        Ok(k) => k,
        Err(_) => return,
    };
    let a5 = match alloc.allocate(MpeZoneKind::Lower, k5) {
        Ok(a) => a,
        Err(_) => return,
    };
    assert_eq!(a5.channel, 2);
    assert!(!a5.reused_busy_channel);

    let dup = alloc.allocate(MpeZoneKind::Lower, k5);
    assert!(dup.is_err());

    let u1 = match VoiceKey::new(76, 10) {
        Ok(k) => k,
        Err(_) => return,
    };
    let u2 = match VoiceKey::new(79, 11) {
        Ok(k) => k,
        Err(_) => return,
    };
    let au1 = match alloc.allocate(MpeZoneKind::Upper, u1) {
        Ok(a) => a,
        Err(_) => return,
    };
    let au2 = match alloc.allocate(MpeZoneKind::Upper, u2) {
        Ok(a) => a,
        Err(_) => return,
    };
    assert_eq!(au1.channel, 14);
    assert_eq!(au2.channel, 13);
    assert_eq!(alloc.active_voices_in_zone(MpeZoneKind::Upper).len(), 2);
    assert_eq!(alloc.active_count(), 6);
}

#[test]
fn disabled_zone_and_invalid_key_errors() {
    let cfg = match MpeZoneConfig::single_lower(4) {
        Ok(c) => c,
        Err(_) => return,
    };
    let mut alloc = MpeVoiceAllocator::new(cfg);
    let key = match VoiceKey::new(60, 1) {
        Ok(k) => k,
        Err(_) => return,
    };
    assert_eq!(
        alloc.allocate(MpeZoneKind::Upper, key),
        Err(MpeSpecError::ZoneDisabled {
            zone: MpeZoneKind::Upper
        })
    );
    assert_eq!(
        VoiceKey::new(128, 2),
        Err(MpeSpecError::InvalidNote { note: 128 })
    );
    assert_eq!(
        alloc.release(key),
        Err(MpeSpecError::VoiceNotFound {
            note: 60,
            note_id: 1
        })
    );
}
