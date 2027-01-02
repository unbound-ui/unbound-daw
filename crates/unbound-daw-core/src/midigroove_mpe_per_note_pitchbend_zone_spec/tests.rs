use super::{
    MpeAllocationPolicy, MpeZoneAllocator, MpeZoneConfig, MpeZoneError, MpeZoneEvent, MpeZoneId,
    MpeZonePair, PitchBendValue,
};

fn must_ok<T, E: std::fmt::Debug>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err:?}");
            loop {}
        }
    }
}

#[test]
fn lower_and_upper_zone_channels_are_ordered_correctly() {
    let lower = must_ok(MpeZoneConfig::default_lower(4));
    let upper = must_ok(MpeZoneConfig::default_upper(3));
    assert_eq!(lower.master_channel(), 1);
    assert_eq!(lower.member_channels(), vec![2, 3, 4, 5]);
    assert_eq!(upper.master_channel(), 16);
    assert_eq!(upper.member_channels(), vec![15, 14, 13]);
}

#[test]
fn zone_config_rejects_invalid_counts_and_bend_ranges() {
    assert_eq!(
        MpeZoneConfig::default_lower(16),
        Err(MpeZoneError::InvalidMemberChannelCount { count: 16 })
    );
    assert_eq!(
        MpeZoneConfig::new(MpeZoneId::Lower, 4, 97, 2, MpeAllocationPolicy::RoundRobin),
        Err(MpeZoneError::InvalidBendRange { semitones: 97 })
    );
    assert_eq!(
        MpeZoneConfig::new(
            MpeZoneId::Upper,
            4,
            48,
            100,
            MpeAllocationPolicy::RoundRobin
        ),
        Err(MpeZoneError::InvalidBendRange { semitones: 100 })
    );
}

#[test]
fn zone_pair_detects_overlap_and_resolves_owners() {
    let lower_ok = must_ok(MpeZoneConfig::default_lower(7));
    let upper_ok = must_ok(MpeZoneConfig::default_upper(7));
    let pair = must_ok(MpeZonePair::new(lower_ok, upper_ok));
    assert_eq!(pair.channel_owner(1), Ok(Some((MpeZoneId::Lower, true))));
    assert_eq!(pair.channel_owner(8), Ok(Some((MpeZoneId::Lower, false))));
    assert_eq!(pair.channel_owner(9), Ok(Some((MpeZoneId::Upper, false))));
    assert_eq!(pair.channel_owner(16), Ok(Some((MpeZoneId::Upper, true))));

    let lower_bad = must_ok(MpeZoneConfig::default_lower(8));
    let upper_bad = must_ok(MpeZoneConfig::default_upper(7));
    assert_eq!(
        MpeZonePair::new(lower_bad, upper_bad),
        Err(MpeZoneError::ZoneChannelOverlap {
            lower_count: 8,
            upper_count: 7
        })
    );
}

#[test]
fn disabled_zone_allows_other_zone_fifteen_channels() {
    let lower_off = must_ok(MpeZoneConfig::default_lower(0));
    let upper_full = must_ok(MpeZoneConfig::default_upper(15));
    let pair = must_ok(MpeZonePair::new(lower_off, upper_full));
    assert_eq!(pair.channel_owner(1), Ok(Some((MpeZoneId::Upper, false))));
    assert_eq!(pair.channel_owner(16), Ok(Some((MpeZoneId::Upper, true))));
}

#[test]
fn pitch_bend_roundtrip_and_lsb_msb_conversion() {
    let center = PitchBendValue::center();
    assert_eq!(center.raw(), 8192);
    assert_eq!(center.as_signed(), 0);
    assert_eq!(center.to_lsb_msb(), (0, 64));
    assert!((center.to_semitones(48) - 0.0).abs() < 1e-9);

    let up_octave = must_ok(PitchBendValue::from_semitones(12.0, 48));
    assert!((up_octave.to_semitones(48) - 12.0).abs() < 0.01);
    assert!((up_octave.to_cents(48) - 1200.0).abs() < 1.0);

    let (lsb, msb) = up_octave.to_lsb_msb();
    let decoded = must_ok(PitchBendValue::from_lsb_msb(lsb, msb));
    assert_eq!(decoded, up_octave);

    let down_max = must_ok(PitchBendValue::from_semitones(-48.0, 48));
    assert_eq!(down_max.raw(), 0);
    assert_eq!(down_max.as_signed(), -8192);
}

#[test]
fn pitch_bend_validation_rejects_out_of_range_values() {
    assert!(PitchBendValue::from_raw(16384).is_err());
    assert!(PitchBendValue::from_signed(-8193).is_err());
    assert!(PitchBendValue::from_signed(8192).is_err());
    assert!(PitchBendValue::from_lsb_msb(128, 64).is_err());
    assert!(PitchBendValue::from_lsb_msb(0, 128).is_err());
    assert!(PitchBendValue::from_semitones(49.0, 48).is_err());
    assert!(PitchBendValue::from_semitones(f64::NAN, 48).is_err());
    assert!(PitchBendValue::from_semitones(1.0, 0).is_err());
    assert_eq!(
        must_ok(PitchBendValue::from_semitones(0.0, 0)),
        PitchBendValue::center()
    );
}

#[test]
fn round_robin_allocation_and_steal_oldest() {
    let cfg = must_ok(MpeZoneConfig::default_lower(3));
    let mut alloc = must_ok(MpeZoneAllocator::new(cfg));

    let e1 = must_ok(alloc.note_on(60, 100));
    let e2 = must_ok(alloc.note_on(64, 90));
    let e3 = must_ok(alloc.note_on(67, 80));
    assert_eq!(
        e1,
        MpeZoneEvent::NoteOn {
            note: 60,
            velocity: 100,
            assigned_channel: 2,
            stolen_note: None
        }
    );
    assert_eq!(
        e2,
        MpeZoneEvent::NoteOn {
            note: 64,
            velocity: 90,
            assigned_channel: 3,
            stolen_note: None
        }
    );
    assert_eq!(
        e3,
        MpeZoneEvent::NoteOn {
            note: 67,
            velocity: 80,
            assigned_channel: 4,
            stolen_note: None
        }
    );
    assert_eq!(alloc.free_channel_count(), 0);

    let e4 = must_ok(alloc.note_on(72, 110));
    assert_eq!(
        e4,
        MpeZoneEvent::NoteOn {
            note: 72,
            velocity: 110,
            assigned_channel: 2,
            stolen_note: Some(60)
        }
    );
    assert_eq!(alloc.channels_for_note(60), Vec::<u8>::new());
    assert_eq!(alloc.channels_for_note(72), vec![2]);
}

#[test]
fn lowest_velocity_steal_prefers_quietest_voice() {
    let cfg = must_ok(MpeZoneConfig::new(
        MpeZoneId::Lower,
        2,
        48,
        2,
        MpeAllocationPolicy::LowestVelocitySteal,
    ));
    let mut alloc = must_ok(MpeZoneAllocator::new(cfg));
    must_ok(alloc.note_on(60, 110));
    must_ok(alloc.note_on(64, 35));
    let stolen = must_ok(alloc.note_on(67, 100));
    assert_eq!(
        stolen,
        MpeZoneEvent::NoteOn {
            note: 67,
            velocity: 100,
            assigned_channel: 3,
            stolen_note: Some(64)
        }
    );
}

#[test]
fn reuse_same_pitch_first_reuses_existing_channel() {
    let cfg = must_ok(MpeZoneConfig::new(
        MpeZoneId::Lower,
        3,
        48,
        2,
        MpeAllocationPolicy::ReuseSamePitchFirst,
    ));
    let mut alloc = must_ok(MpeZoneAllocator::new(cfg));
    must_ok(alloc.note_on(60, 90));
    let reused = must_ok(alloc.note_on(60, 120));
    assert_eq!(
        reused,
        MpeZoneEvent::NoteOn {
            note: 60,
            velocity: 120,
            assigned_channel: 2,
            stolen_note: Some(60)
        }
    );
    assert_eq!(alloc.active_voice_count(), 1);
}

#[test]
fn per_note_pitch_bend_is_independent_and_combines_with_master() {
    let cfg = must_ok(MpeZoneConfig::default_lower(3));
    let mut alloc = must_ok(MpeZoneAllocator::new(cfg));
    must_ok(alloc.note_on(60, 100));
    must_ok(alloc.note_on(64, 100));

    must_ok(alloc.set_note_pitch_bend_semitones(2, 5.0));
    must_ok(alloc.set_note_pitch_bend_semitones(3, -7.0));
    must_ok(alloc.set_master_pitch_bend(must_ok(PitchBendValue::from_semitones(1.0, 2))));

    let off_ch2 = must_ok(alloc.effective_pitch_offset_semitones(2));
    let off_ch3 = must_ok(alloc.effective_pitch_offset_semitones(3));
    assert!((off_ch2 - 6.0).abs() < 0.02);
    assert!((off_ch3 - (-6.0)).abs() < 0.02);
}

#[test]
fn pressure_slide_and_sustain_lifecycle_work_properly() {
    let cfg = must_ok(MpeZoneConfig::default_lower(2));
    let mut alloc = must_ok(MpeZoneAllocator::new(cfg));
    must_ok(alloc.note_on(60, 95));

    let p_evt = must_ok(alloc.set_note_pressure(2, 88));
    assert_eq!(
        p_evt,
        MpeZoneEvent::PressureUpdated {
            note: 60,
            channel: 2,
            pressure: 88
        }
    );

    let s_evt = must_ok(alloc.set_note_slide(2, 102));
    assert_eq!(
        s_evt,
        MpeZoneEvent::SlideUpdated {
            note: 60,
            channel: 2,
            slide_cc74: 102
        }
    );

    alloc.set_sustain(true);
    let off_deferred = must_ok(alloc.note_off(60, 2));
    assert_eq!(
        off_deferred,
        MpeZoneEvent::NoteOff {
            note: 60,
            channel: 2,
            deferred_by_sustain: true
        }
    );
    assert_eq!(alloc.active_voice_count(), 1);

    let released = alloc.set_sustain(false);
    assert_eq!(
        released,
        MpeZoneEvent::SustainChanged {
            active: false,
            released_channels: vec![2]
        }
    );
    assert_eq!(alloc.active_voice_count(), 0);
}

#[test]
fn rpn_messages_and_summary_and_reset_match_spec() {
    let cfg = must_ok(MpeZoneConfig::default_lower(4));
    let mut alloc = must_ok(MpeZoneAllocator::new(cfg));
    let setup = alloc.rpn_zone_setup_messages();
    assert_eq!(setup.len(), 6);
    assert_eq!(setup[0], [0xB0, 101, 0]);
    assert_eq!(setup[1], [0xB0, 100, 6]);
    assert_eq!(setup[2], [0xB0, 6, 4]);

    let member_msgs = alloc.rpn_member_bend_range_messages();
    assert_eq!(member_msgs.len(), 24);
    assert_eq!(member_msgs[0], [0xB1, 101, 0]);
    assert_eq!(member_msgs[2], [0xB1, 6, 48]);

    must_ok(alloc.note_on(60, 100));
    let summary = alloc.summary();
    assert_eq!(summary.zone_id, MpeZoneId::Lower);
    assert_eq!(summary.master_channel, 1);
    assert_eq!(summary.active_voices, 1);
    assert_eq!(summary.free_channels, 3);

    alloc.reset_all();
    assert_eq!(alloc.active_voice_count(), 0);
    assert_eq!(alloc.free_channel_count(), 4);
    assert!(!alloc.is_sustain_active());
    assert_eq!(alloc.master_pitch_bend(), PitchBendValue::center());
}

#[test]
fn error_messages_are_chinese_and_disabled_zone_rejects_note_on() {
    let cfg = must_ok(MpeZoneConfig::default_lower(0));
    let mut alloc = must_ok(MpeZoneAllocator::new(cfg));
    let err = alloc.note_on(60, 100).err();
    assert!(err.is_some());
    if let Some(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("下分区"));
        assert!(msg.contains("未启用"));
    }
}
