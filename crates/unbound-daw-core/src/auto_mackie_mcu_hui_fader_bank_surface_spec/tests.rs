use super::*;

#[test]
fn test_mcu_pitchbend_codec_and_master_channel() -> Result<(), SurfaceError> {
    for ch in 0u8..=8 {
        for raw in [0u16, 1, 127, 128, 8192, 12_608, 16_383] {
            let encoded = encode_mcu_pitchbend(ch, raw)?;
            assert_eq!(encoded[0], 0xE0 | ch);
            assert!(encoded[1] <= 0x7F);
            assert!(encoded[2] <= 0x7F);
            let (dec_ch, dec_raw) = decode_mcu_pitchbend(encoded)?;
            assert_eq!(dec_ch, ch);
            assert_eq!(dec_raw, raw);
        }
    }
    assert!(matches!(
        encode_mcu_pitchbend(9, 100),
        Err(SurfaceError::InvalidHuiZone { zone: 9 })
    ));
    assert!(matches!(
        encode_mcu_pitchbend(0, 16_384),
        Err(SurfaceError::InvalidFaderRawValue { value: 16_384 })
    ));
    assert!(matches!(
        decode_mcu_pitchbend([0xD0, 0, 0]),
        Err(SurfaceError::InvalidMidiStatus { status: 0xD0 })
    ));
    assert!(matches!(
        decode_mcu_pitchbend([0xE0, 0x80, 0]),
        Err(SurfaceError::InvalidMidiDataByte { byte: 0x80 })
    ));
    assert!(matches!(
        decode_mcu_pitchbend([0xE0, 0, 0x81]),
        Err(SurfaceError::InvalidMidiDataByte { byte: 0x81 })
    ));
    Ok(())
}

#[test]
fn test_fader_taper_bijection_and_unity_calibration() -> Result<(), SurfaceError> {
    let unity = 12_608u16;
    assert_eq!(fader_raw_to_db(unity, unity)?, 0.0);
    assert_eq!(fader_db_to_raw(0.0, unity)?, unity);
    assert_eq!(fader_raw_to_db(0, unity)?, -90.0);
    assert_eq!(fader_db_to_raw(-90.0, unity)?, 0);
    assert_eq!(fader_db_to_raw(f64::NEG_INFINITY, unity)?, 0);
    assert_eq!(fader_raw_to_db(16_383, unity)?, 10.0);
    assert_eq!(fader_db_to_raw(10.0, unity)?, 16_383);

    for raw in 0u16..=16_383 {
        let db = fader_raw_to_db(raw, unity)?;
        let roundtrip = fader_db_to_raw(db, unity)?;
        assert_eq!(roundtrip, raw);
        let norm = fader_raw_to_normalized(raw)?;
        assert_eq!(fader_normalized_to_raw(norm)?, raw);
    }

    assert!(matches!(
        fader_db_to_raw(f64::NAN, unity),
        Err(SurfaceError::InvalidDecibelValue { .. })
    ));
    assert!(matches!(
        fader_db_to_raw(12.0, unity),
        Err(SurfaceError::InvalidDecibelValue { .. })
    ));
    assert!(matches!(
        fader_raw_to_db(100, 500),
        Err(SurfaceError::InvalidUnityCalibration { raw: 500 })
    ));
    assert!(matches!(
        fader_normalized_to_raw(1.5),
        Err(SurfaceError::InvalidDecibelValue { .. })
    ));
    Ok(())
}

#[test]
fn test_hui_dual_cc_framing_and_half_packet_protection() -> Result<(), SurfaceError> {
    let pair = encode_hui_fader(3, 12_608)?;
    assert_eq!(pair[0], [0xB0, 3, (12_608 >> 7) as u8]);
    assert_eq!(pair[1], [0xB0, 0x23, (12_608 & 0x7F) as u8]);

    let mut assembler = HuiFaderAssembler::new(50);
    assert_eq!(assembler.feed_cc(pair[0][1], pair[0][2], 100)?, None);
    assert_eq!(
        assembler.feed_cc(pair[1][1], pair[1][2], 120)?,
        Some((3, 12_608))
    );
    assert_eq!(assembler.dropped_count(), 0);

    assert_eq!(assembler.feed_cc(0x21, 0x10, 200)?, None);
    assert_eq!(assembler.dropped_count(), 1);

    assert_eq!(assembler.feed_cc(2, 0x40, 300)?, None);
    assert_eq!(assembler.feed_cc(0x22, 0x10, 400)?, None);
    assert_eq!(assembler.dropped_count(), 2);

    assert_eq!(assembler.feed_cc(4, 0x20, 500)?, None);
    assert_eq!(assembler.feed_cc(4, 0x30, 510)?, None);
    assert_eq!(assembler.dropped_count(), 3);
    assert_eq!(
        assembler.feed_cc(0x24, 0x05, 520)?,
        Some((4, (0x30 << 7) | 0x05))
    );

    assert!(matches!(
        encode_hui_fader(8, 100),
        Err(SurfaceError::InvalidHuiZone { zone: 8 })
    ));
    Ok(())
}

#[test]
fn test_topology_cascade_extender_banking_and_pinned_channels() -> Result<(), SurfaceError> {
    let mut cfg = SurfaceConfig::default_mcu();
    cfg.units = vec![
        SurfaceUnitConfig::mcu_extender(1),
        SurfaceUnitConfig::mcu_main(0),
    ];
    cfg.bank_step_size = 8;
    let mut engine = SurfaceEngine::new(cfg)?;
    assert_eq!(engine.config().total_slots(), 16);

    for id in 1u32..=24 {
        engine.add_track(TrackState::new(id, format!("Track {}", id)))?;
    }

    engine.pin_track_to_slot(0, 24)?;
    engine.pin_track_to_slot(15, 23)?;

    assert_eq!(engine.find_track_slot(24), Some((1, 0, 0)));
    assert_eq!(engine.find_track_slot(23), Some((0, 7, 15)));
    assert_eq!(engine.find_track_slot(1), Some((1, 1, 1)));

    let offset = engine.shift_bank(BankStepMode::Bank, 1, 1000)?;
    assert_eq!(offset, 8);
    assert_eq!(engine.bank_offset(), 8);
    assert_eq!(engine.find_track_slot(24), Some((1, 0, 0)));
    assert_eq!(engine.find_track_slot(23), Some((0, 7, 15)));
    assert_eq!(engine.find_track_slot(9), Some((1, 1, 1)));

    let offset_ch = engine.shift_bank(BankStepMode::Channel, -1, 1050)?;
    assert_eq!(offset_ch, 7);
    assert_eq!(engine.find_track_slot(8), Some((1, 1, 1)));

    assert!(matches!(
        engine.pin_track_to_slot(0, 2),
        Err(SurfaceError::PinSlotConflict {
            slot: 0,
            existing_track: 24
        })
    ));
    let removed = engine.unpin_slot(0)?;
    assert_eq!(removed, Some(24));
    Ok(())
}

#[test]
fn test_touch_latch_motor_suppression_cooldown_and_deadband() -> Result<(), SurfaceError> {
    let mut cfg = SurfaceConfig::default_mcu();
    cfg.touch_cooldown_ms = 200;
    cfg.fader_deadband = 16;
    let mut engine = SurfaceEngine::new(cfg)?;
    engine.add_track(TrackState::new(1, "Lead Vocal"))?;
    engine.sync_all_slots(0)?;
    let initial = engine.drain_pending_frames();
    assert!(!initial.is_empty());

    engine.set_track_volume(1, 12_615, 10)?;
    assert_eq!(engine.pending_frame_count(), 0);
    assert_eq!(engine.snapshot(10).audit.motor_frames_filtered_deadband, 1);

    engine.handle_mcu_touch_note(0, [0x90, 0x68, 0x7F], 50)?;
    engine.set_track_volume(1, 9_000, 60)?;
    let during_touch: Vec<_> = engine
        .drain_pending_frames()
        .into_iter()
        .filter(|f| f.kind == MidiFrameKind::FaderMotor)
        .collect();
    assert!(during_touch.is_empty());
    assert_eq!(
        engine.snapshot(60).touch_phase_check_slot0(),
        TouchPhase::Touched
    );

    engine.handle_mcu_touch_note(0, [0x90, 0x68, 0x00], 100)?;
    engine.set_track_volume(1, 8_000, 200)?;
    let during_cooldown: Vec<_> = engine
        .drain_pending_frames()
        .into_iter()
        .filter(|f| f.kind == MidiFrameKind::FaderMotor)
        .collect();
    assert!(during_cooldown.is_empty());

    engine.tick(299)?;
    assert_eq!(engine.pending_frame_count(), 0);

    engine.tick(300)?;
    let flushed = engine.drain_pending_frames();
    assert_eq!(flushed.len(), 1);
    assert_eq!(flushed[0].kind, MidiFrameKind::FaderMotor);
    assert_eq!(
        decode_mcu_pitchbend([
            flushed[0].bytes[0],
            flushed[0].bytes[1],
            flushed[0].bytes[2]
        ])?,
        (0, 8_000)
    );

    engine.handle_mcu_touch_note(0, [0x90, 0x70, 0x7F], 400)?;
    engine.set_master_volume(10_000, 410)?;
    assert_eq!(engine.pending_frame_count(), 0);
    engine.handle_mcu_touch_note(0, [0x90, 0x70, 0x00], 420)?;
    engine.tick(620)?;
    let master_flushed = engine.drain_pending_frames();
    assert_eq!(master_flushed.len(), 1);
    assert_eq!(
        decode_mcu_pitchbend([
            master_flushed[0].bytes[0],
            master_flushed[0].bytes[1],
            master_flushed[0].bytes[2]
        ])?,
        (8, 10_000)
    );
    Ok(())
}

trait SnapshotTestExt {
    fn touch_phase_check_slot0(&self) -> TouchPhase;
}

impl SnapshotTestExt for SurfaceSnapshot {
    fn touch_phase_check_slot0(&self) -> TouchPhase {
        self.slots[0].touch_phase
    }
}

#[test]
fn test_flip_mode_and_vpot_led_ring_state_machine() -> Result<(), SurfaceError> {
    let mut engine = SurfaceEngine::new(SurfaceConfig::default_mcu())?;
    engine.add_track(TrackState::new(1, "Bass"))?;
    engine.sync_all_slots(0)?;
    let _ = engine.drain_pending_frames();

    let delta_cw = decode_mcu_vpot_delta(0x03)?;
    assert_eq!(delta_cw, 3);
    assert_eq!(
        apply_vpot_acceleration(delta_cw, VpotAccelProfile::Linear),
        3
    );
    assert_eq!(
        apply_vpot_acceleration(delta_cw, VpotAccelProfile::Medium),
        6
    );
    assert_eq!(
        apply_vpot_acceleration(delta_cw, VpotAccelProfile::Aggressive),
        12
    );

    let delta_ccw = decode_mcu_vpot_delta(0x42)?;
    assert_eq!(delta_ccw, -2);
    assert_eq!(
        apply_vpot_acceleration(delta_ccw, VpotAccelProfile::Medium),
        -4
    );

    let applied = engine.handle_vpot_input(0, 0, 0x03, 10)?;
    assert_eq!(applied, 6);
    let snap = engine.snapshot(10);
    assert_eq!(snap.slots[0].pan, 6);

    let ring = encode_mcu_vpot_ring(0, VpotRingMode::Spread, 5, true)?;
    assert_eq!(ring, [0xB0, 0x30, 0x40 | 0x30 | 5]);
    assert_eq!(
        encode_mcu_vpot_ring(2, VpotRingMode::SingleDot, 3, false)?,
        [0xB0, 0x32, 3]
    );
    assert_eq!(
        encode_mcu_vpot_ring(7, VpotRingMode::Wrap, 11, false)?,
        [0xB0, 0x37, 0x20 | 11]
    );

    engine.set_flip_mode(true, 20)?;
    assert!(engine.is_flip_enabled());
    let _ = engine.drain_pending_frames();

    let pb = encode_mcu_pitchbend(0, pan_to_fader_raw(-32))?;
    engine.handle_mcu_pitchbend_input(0, pb, 30)?;
    assert_eq!(engine.snapshot(30).slots[0].pan, -32);

    let vol_before = engine.snapshot(30).slots[0].fader_raw;
    let _ = engine.handle_vpot_input(0, 0, 0x02, 40)?;
    let snap_flipped = engine.snapshot(40);
    assert_eq!(snap_flipped.slots[0].scribble_row1, "L32");
    assert_eq!(snap_flipped.slots[0].vpot_mode, VpotRingMode::Wrap);
    assert_eq!(vol_before, pan_to_fader_raw(-32));
    Ok(())
}

#[test]
fn test_scribble_abbreviation_disambiguation_and_dirty_diff_sysex() -> Result<(), SurfaceError> {
    assert_eq!(abbreviate_strip_label("Lead Vocal 12", 7), "LdVcl12");
    assert_eq!(abbreviate_strip_label("Kick", 7), "Kick");
    assert_eq!(abbreviate_strip_label("Acoustic Guitar", 4), "Acst");

    let unique = disambiguate_strip_labels(
        &[
            "Guitar Lead".to_string(),
            "Guitar Loop".to_string(),
            "Guitar Lift".to_string(),
        ],
        4,
    );
    assert_eq!(unique.len(), 3);
    assert_ne!(unique[0], unique[1]);
    assert_ne!(unique[1], unique[2]);
    assert_ne!(unique[0], unique[2]);

    assert_eq!(format_gain_db_label(0.0, 7), "0.0dB");
    assert_eq!(format_gain_db_label(-6.0, 7), "-6.0dB");
    assert_eq!(format_gain_db_label(-90.0, 7), "-inf");
    assert_eq!(format_pan_label(0), "C");
    assert_eq!(format_pan_label(-32), "L32");
    assert_eq!(format_pan_label(63), "R63");

    let mut engine = SurfaceEngine::new(SurfaceConfig::default_mcu())?;
    engine.add_track(TrackState::new(1, "Kick Drum"))?;
    engine.add_track(TrackState::new(2, "Snare Top"))?;
    engine.sync_all_slots(0)?;
    let first_sysex: Vec<_> = engine
        .drain_pending_frames()
        .into_iter()
        .filter(|f| f.kind == MidiFrameKind::ScribbleSysEx)
        .collect();
    assert_eq!(first_sysex.len(), 1);
    assert_eq!(
        &first_sysex[0].bytes[0..7],
        &[0xF0, 0x00, 0x00, 0x66, 0x14, 0x12, 0x00]
    );
    assert_eq!(first_sysex[0].bytes.last().copied(), Some(0xF7));
    assert_eq!(first_sysex[0].bytes.len(), 8 + 112);

    let minus_6_raw = fader_db_to_raw(-6.0, 12_608)?;
    engine.set_track_volume(2, minus_6_raw, 100)?;
    let diff_sysex: Vec<_> = engine
        .drain_pending_frames()
        .into_iter()
        .filter(|f| f.kind == MidiFrameKind::ScribbleSysEx)
        .collect();
    assert_eq!(diff_sysex.len(), 1);
    assert!(diff_sysex[0].bytes.len() < 20);
    assert!(diff_sysex[0].bytes[6] >= 56 + 7);
    assert_eq!(diff_sysex[0].bytes.last().copied(), Some(0xF7));
    Ok(())
}

#[test]
fn test_hui_scribble_and_touch_flow() -> Result<(), SurfaceError> {
    let mut engine = SurfaceEngine::new(SurfaceConfig::default_hui())?;
    engine.add_track(TrackState::new(1, "Overheads"))?;
    engine.sync_all_slots(0)?;
    let frames = engine.drain_pending_frames();
    let sysex: Vec<_> = frames
        .iter()
        .filter(|f| f.kind == MidiFrameKind::ScribbleSysEx)
        .collect();
    assert_eq!(sysex.len(), 8);
    assert_eq!(
        &sysex[0].bytes[0..8],
        &[0xF0, 0x00, 0x00, 0x66, 0x05, 0x00, 0x10, 0x00]
    );
    assert_eq!(sysex[0].bytes.last().copied(), Some(0xF7));

    engine.handle_hui_cc_input(0, [0xB0, 0x0F, 0x00], 10)?;
    engine.handle_hui_cc_input(0, [0xB0, 0x2F, 0x40], 11)?;
    assert_eq!(
        engine.snapshot(11).slots[0].touch_phase,
        TouchPhase::Touched
    );

    let pair = encode_hui_fader(0, 10_000)?;
    assert_eq!(engine.handle_hui_cc_input(0, pair[0], 20)?, None);
    assert_eq!(
        engine.handle_hui_cc_input(0, pair[1], 25)?,
        Some((0, 10_000))
    );
    assert_eq!(engine.snapshot(25).slots[0].fader_raw, 10_000);
    Ok(())
}

#[test]
fn test_channel_meter_decay_clip_throttle_and_timecode() -> Result<(), SurfaceError> {
    let mut cfg = SurfaceConfig::default_mcu();
    cfg.meter_decay_steps_per_sec = 10.0;
    cfg.meter_min_interval_ms = 50;
    let mut engine = SurfaceEngine::new(cfg)?;

    assert!(engine.update_channel_meter(0, 2, 10, false, 100)?);
    let frames = engine.drain_pending_frames();
    assert_eq!(frames.len(), 1);
    assert_eq!(frames[0].bytes, vec![0xD0, (2 << 4) | 10]);

    assert!(!engine.update_channel_meter(0, 2, 8, false, 120)?);
    assert_eq!(engine.snapshot(120).audit.meter_frames_throttled, 1);

    assert!(engine.update_channel_meter(0, 2, 0, false, 600)?);
    let decayed = engine.drain_pending_frames();
    assert_eq!(decayed.len(), 1);
    assert_eq!(decayed[0].bytes, vec![0xD0, (2 << 4) | 5]);

    assert!(engine.update_channel_meter(0, 2, 12, true, 620)?);
    let clipped = engine.drain_pending_frames();
    assert_eq!(clipped.len(), 2);
    assert_eq!(clipped[0].bytes, vec![0xD0, (2 << 4) | 0x0E]);
    assert_eq!(clipped[1].bytes, vec![0xD0, (2 << 4) | 12]);

    engine.clear_channel_meter_clip(0, 2)?;
    let cleared = engine.drain_pending_frames();
    assert_eq!(cleared.len(), 1);
    assert_eq!(cleared[0].bytes, vec![0xD0, (2 << 4) | 0x0F]);

    engine.set_timecode_display(0, "01.02.03.120")?;
    let tc_first = engine.drain_pending_frames();
    assert_eq!(tc_first.len(), 10);

    engine.set_timecode_display(0, "01.02.03.121")?;
    let tc_diff = engine.drain_pending_frames();
    assert_eq!(tc_diff.len(), 1);
    assert_eq!(tc_diff[0].bytes, vec![0xB0, 0x40, b'1']);
    assert_eq!(engine.snapshot(700).timecode, "01.02.03.121");
    Ok(())
}

#[test]
fn test_error_messages_are_simplified_chinese_and_validation_boundaries() {
    let errors = vec![
        SurfaceError::EmptyTopology,
        SurfaceError::InvalidChannelWidth { width: 0 },
        SurfaceError::DuplicateUnitId { unit_id: 1 },
        SurfaceError::InvalidSlotIndex {
            slot: 9,
            total_slots: 8,
        },
        SurfaceError::InvalidTrackId { track_id: 42 },
        SurfaceError::DuplicateTrackId { track_id: 1 },
        SurfaceError::InvalidMidiDataByte { byte: 0x80 },
        SurfaceError::InvalidFaderRawValue { value: 20_000 },
        SurfaceError::InvalidDecibelValue { millidb: 15_000 },
        SurfaceError::InvalidHuiZone { zone: 9 },
        SurfaceError::InvalidMeterChannel { channel: 8 },
        SurfaceError::InvalidMeterLevel { level: 13 },
        SurfaceError::InvalidVpotChannel { channel: 8 },
        SurfaceError::InvalidVpotPosition { position: 12 },
        SurfaceError::InvalidTimecodeLength { actual: 0 },
        SurfaceError::InvalidTimecodeChar { ch: 'X' },
        SurfaceError::PinSlotConflict {
            slot: 0,
            existing_track: 5,
        },
        SurfaceError::InvalidCooldownMs { ms: 99_999 },
        SurfaceError::InvalidDeadband { deadband: 5_000 },
        SurfaceError::InvalidMeterThrottleMs { ms: 9_000 },
        SurfaceError::InvalidUnityCalibration { raw: 100 },
        SurfaceError::InvalidMidiStatus { status: 0xFF },
        SurfaceError::UnknownUnitId { unit_id: 7 },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }

    let mut bad_cfg = SurfaceConfig::default_mcu();
    bad_cfg.units.clear();
    assert_eq!(bad_cfg.validate(), Err(SurfaceError::EmptyTopology));

    let mut dup_cfg = SurfaceConfig::default_mcu();
    dup_cfg.units.push(SurfaceUnitConfig::mcu_extender(0));
    assert_eq!(
        dup_cfg.validate(),
        Err(SurfaceError::DuplicateUnitId { unit_id: 0 })
    );
}
