use super::*;

#[test]
fn note_bitmap_tracks_boundaries_and_deduplicates() -> Result<(), PanicResetError> {
    let mut bitmap = NoteBitmap::empty();
    assert!(bitmap.is_empty());
    assert_eq!(bitmap.active_count(), 0);

    assert!(bitmap.set(0)?);
    assert!(!bitmap.set(0)?);
    assert!(bitmap.set(63)?);
    assert!(bitmap.set(64)?);
    assert!(bitmap.set(127)?);
    assert_eq!(bitmap.active_count(), 4);
    assert_eq!(bitmap.active_notes(), vec![0, 63, 64, 127]);
    assert!(bitmap.is_set(64)?);
    assert!(!bitmap.is_set(65)?);

    assert!(bitmap.clear(63)?);
    assert!(!bitmap.clear(63)?);
    assert_eq!(bitmap.active_notes(), vec![0, 64, 127]);

    assert_eq!(bitmap.clear_all(), 3);
    assert!(bitmap.is_empty());
    Ok(())
}

#[test]
fn note_bitmap_rejects_out_of_range_notes() {
    let mut bitmap = NoteBitmap::empty();
    assert_eq!(
        bitmap.set(128),
        Err(PanicResetError::InvalidNote { note: 128 })
    );
    assert_eq!(
        bitmap.clear(200),
        Err(PanicResetError::InvalidNote { note: 200 })
    );
    assert_eq!(
        bitmap.is_set(129),
        Err(PanicResetError::InvalidNote { note: 129 })
    );
}

#[test]
fn tracker_handles_note_on_velocity_zero_and_all_16_channels() -> Result<(), PanicResetError> {
    let mut tracker = MidiChannelTracker::new();
    for channel in 0..MIDI_CHANNEL_COUNT as u8 {
        tracker.note_on(channel, 60 + channel, 100)?;
        tracker.set_control_change(channel, MIDI_CC_SUSTAIN_PEDAL, 127)?;
        tracker.set_pitch_bend(channel, MIDI_PITCH_BEND_CENTER + 512)?;
    }

    assert_eq!(tracker.total_active_notes(), 16);
    tracker.note_on(3, 63, 0)?;
    assert!(!tracker.is_note_active(3, 63)?);
    assert_eq!(tracker.total_active_notes(), 15);

    let snapshot = tracker.snapshot();
    assert_eq!(snapshot.active_channel_mask, 0xFFF7);
    assert_eq!(snapshot.sustain_channel_mask, MIDI_ALL_CHANNELS_MASK);
    assert_eq!(snapshot.pitch_bend_offset_mask, MIDI_ALL_CHANNELS_MASK);
    assert!(!snapshot.is_fully_quiesced(MIDI_ALL_CHANNELS_MASK));
    Ok(())
}

#[test]
fn tracker_validates_inputs_with_simplified_chinese_errors() {
    let mut tracker = MidiChannelTracker::new();
    let invalid_channel = tracker.note_on(16, 60, 100);
    assert_eq!(
        invalid_channel,
        Err(PanicResetError::InvalidChannel { channel: 16 })
    );
    if let Err(err) = invalid_channel {
        assert!(err.to_string().contains("通道编号越界"));
    }

    let invalid_velocity = tracker.note_on(0, 60, 128);
    assert!(matches!(
        invalid_velocity,
        Err(PanicResetError::InvalidDataByte { .. })
    ));
    if let Err(err) = invalid_velocity {
        assert!(err.to_string().contains("力度"));
    }

    let invalid_cc = tracker.set_control_change(0, 128, 0);
    assert_eq!(
        invalid_cc,
        Err(PanicResetError::InvalidControlNumber { controller: 128 })
    );
    if let Err(err) = invalid_cc {
        assert!(err.to_string().contains("控制器编号越界"));
    }

    let invalid_bend = tracker.set_pitch_bend(0, 16384);
    assert_eq!(
        invalid_bend,
        Err(PanicResetError::InvalidPitchBend { value: 16384 })
    );
    if let Err(err) = invalid_bend {
        assert!(err.to_string().contains("弯音数值越界"));
    }
}

#[test]
fn tracker_pitch_bend_lsb_msb_round_trip() -> Result<(), PanicResetError> {
    let mut tracker = MidiChannelTracker::new();
    let combined = tracker.set_pitch_bend_lsb_msb(
        2,
        MIDI_PITCH_BEND_CENTER_LSB,
        MIDI_PITCH_BEND_CENTER_MSB,
    )?;
    assert_eq!(combined, MIDI_PITCH_BEND_CENTER);
    assert!(tracker.channel_state(2)?.is_pitch_bend_centered());

    let max_val = tracker.set_pitch_bend_lsb_msb(2, 127, 127)?;
    assert_eq!(max_val, MIDI_PITCH_BEND_MAX);
    assert!(!tracker.channel_state(2)?.is_pitch_bend_centered());
    Ok(())
}

#[test]
fn build_frames_emits_cc120_cc121_cc123_and_zeroing_in_order() -> Result<(), PanicResetError> {
    let mut tracker = MidiChannelTracker::new();
    tracker.note_on(1, 48, 90)?;
    tracker.note_on(1, 60, 110)?;
    tracker.set_control_change(1, MIDI_CC_SUSTAIN_PEDAL, 127)?;
    tracker.set_control_change(1, MIDI_CC_MODULATION, 80)?;
    tracker.set_control_change(1, MIDI_CC_EXPRESSION, 40)?;
    tracker.set_pitch_bend(1, 12000)?;

    let mut policy = PanicResetPolicy::standard_panic();
    policy.channel_mask = 1u16 << 1;

    let frames = build_panic_reset_frames(&tracker.snapshot(), &policy)?;
    assert_eq!(frames.len(), 11);
    for frame in &frames {
        assert!(frame.is_valid_wire_frame());
        assert_eq!(frame.channel, 1);
    }

    let kinds: Vec<PanicFrameKind> = frames.iter().map(|item| item.kind).collect();
    assert_eq!(
        kinds,
        vec![
            PanicFrameKind::ExplicitNoteOff,
            PanicFrameKind::ExplicitNoteOff,
            PanicFrameKind::SustainPedalReset,
            PanicFrameKind::SostenutoPedalReset,
            PanicFrameKind::SoftPedalReset,
            PanicFrameKind::AllNotesOff,
            PanicFrameKind::AllSoundOff,
            PanicFrameKind::ResetAllControllers,
            PanicFrameKind::PitchBendCenter,
            PanicFrameKind::ModulationReset,
            PanicFrameKind::ExpressionReset,
        ]
    );

    assert_eq!(frames[0].to_bytes(), [0x81, 48, 0]);
    assert_eq!(frames[1].to_bytes(), [0x81, 60, 0]);
    assert_eq!(frames[2].to_bytes(), [0xB1, 64, 0]);
    assert_eq!(frames[5].to_bytes(), [0xB1, 123, 0]);
    assert_eq!(frames[6].to_bytes(), [0xB1, 120, 0]);
    assert_eq!(frames[7].to_bytes(), [0xB1, 121, 0]);
    assert_eq!(
        frames[8].to_bytes(),
        [0xE1, MIDI_PITCH_BEND_CENTER_LSB, MIDI_PITCH_BEND_CENTER_MSB]
    );
    assert_eq!(frames[9].to_bytes(), [0xB1, 1, 0]);
    assert_eq!(frames[10].to_bytes(), [0xB1, 11, MIDI_EXPRESSION_DEFAULT]);
    Ok(())
}

#[test]
fn policy_rejects_empty_mask_and_invalid_repeat_count() {
    let mut empty_mask = PanicResetPolicy::soft_default();
    empty_mask.channel_mask = 0;
    assert_eq!(
        empty_mask.validate(),
        Err(PanicResetError::EmptyChannelMask)
    );

    let mut bad_repeat = PanicResetPolicy::hard_emergency();
    bad_repeat.repeat_count = 4;
    assert_eq!(
        bad_repeat.validate(),
        Err(PanicResetError::InvalidRepeatCount { repeat_count: 4 })
    );
}

#[test]
fn scheduler_rate_limits_batches_and_preserves_monotonic_timestamps() -> Result<(), PanicResetError>
{
    let config = PortRateLimitConfig {
        port_id: 7,
        port_name: "主舞台键盘口".to_owned(),
        max_frames_per_tick: 3,
        min_inter_frame_us: 1_000,
        tick_interval_us: 5_000,
        max_drain_duration_us: 100_000,
        max_queue_capacity: 16,
    };

    let mut scheduler = PortDrainScheduler::new(config)?;
    let frames = vec![
        MidiFrame::note_off(0, 60)?,
        MidiFrame::note_off(0, 64)?,
        MidiFrame::note_off(0, 67)?,
        MidiFrame::control_change(
            0,
            MIDI_CC_SUSTAIN_PEDAL,
            0,
            PanicFrameKind::SustainPedalReset,
        )?,
        MidiFrame::control_change(0, MIDI_CC_ALL_NOTES_OFF, 0, PanicFrameKind::AllNotesOff)?,
    ];

    let plan = scheduler.build_drain_plan(frames.clone(), 10_000)?;
    assert_eq!(plan.total_frames, 5);
    assert_eq!(plan.total_batches, 2);
    assert_eq!(plan.wire_bytes_total, 15);
    assert_eq!(plan.batches[0].frames.len(), 3);
    assert_eq!(plan.batches[0].frames[0].scheduled_offset_us, 10_000);
    assert_eq!(plan.batches[0].frames[1].scheduled_offset_us, 11_000);
    assert_eq!(plan.batches[0].frames[2].scheduled_offset_us, 12_000);
    assert_eq!(plan.batches[1].frames.len(), 2);
    assert_eq!(plan.batches[1].frames[0].scheduled_offset_us, 15_000);
    assert_eq!(plan.batches[1].frames[1].scheduled_offset_us, 16_000);
    assert_eq!(plan.estimated_duration_us, 7_000);
    plan.validate_monotonic_timestamps()?;

    scheduler.enqueue_frames(frames)?;
    assert_eq!(scheduler.remaining_frames(), 5);
    assert!(!scheduler.is_drained());
    let first_batch = scheduler.pop_next_batch(0);
    assert!(matches!(first_batch, Some(ref b) if b.frames.len() == 3));
    let second_batch = scheduler.pop_next_batch(5_000);
    assert!(matches!(second_batch, Some(ref b) if b.frames.len() == 2));
    assert!(scheduler.pop_next_batch(10_000).is_none());
    assert!(scheduler.is_drained());
    assert_eq!(scheduler.dispatched_count(), 5);
    Ok(())
}

#[test]
fn scheduler_rejects_invalid_config_overflow_and_budget_exceeded() -> Result<(), PanicResetError> {
    let empty_name = PortRateLimitConfig {
        port_name: "   ".to_owned(),
        ..PortRateLimitConfig::classic_din(1, "占位")
    };
    assert_eq!(empty_name.validate(), Err(PanicResetError::EmptyPortName));

    let zero_rate = PortRateLimitConfig {
        max_frames_per_tick: 0,
        ..PortRateLimitConfig::classic_din(1, "口一")
    };
    assert!(matches!(
        zero_rate.validate(),
        Err(PanicResetError::InvalidRateLimit { .. })
    ));

    let tight_capacity = PortRateLimitConfig {
        max_queue_capacity: 2,
        ..PortRateLimitConfig::classic_din(2, "口二")
    };
    let mut cap_scheduler = PortDrainScheduler::new(tight_capacity)?;
    let three_frames = vec![
        MidiFrame::note_off(0, 60)?,
        MidiFrame::note_off(0, 61)?,
        MidiFrame::note_off(0, 62)?,
    ];
    assert_eq!(
        cap_scheduler.enqueue_frames(three_frames.clone()),
        Err(PanicResetError::QueueCapacityExceeded {
            port_id: 2,
            capacity: 2,
            requested: 3,
        })
    );

    let tight_budget = PortRateLimitConfig {
        max_drain_duration_us: 1_500,
        min_inter_frame_us: 1_000,
        ..PortRateLimitConfig::usb_high_speed(3, "口三")
    };
    let budget_scheduler = PortDrainScheduler::new(tight_budget)?;
    assert_eq!(
        budget_scheduler.build_drain_plan(three_frames, 0),
        Err(PanicResetError::DrainBudgetExceeded {
            port_id: 3,
            estimated_us: 3_000,
            budget_us: 1_500,
        })
    );
    Ok(())
}

#[test]
fn end_to_end_session_produces_fully_quiesced_audit_report() -> Result<(), PanicResetError> {
    let mut tracker = MidiChannelTracker::new();
    tracker.note_on(0, 60, 100)?;
    tracker.note_on(0, 64, 100)?;
    tracker.set_control_change(0, MIDI_CC_SUSTAIN_PEDAL, 127)?;
    tracker.set_control_change(0, MIDI_CC_MODULATION, 64)?;
    tracker.set_control_change(0, MIDI_CC_EXPRESSION, 30)?;
    tracker.set_pitch_bend(0, 4096)?;

    tracker.note_on(15, 72, 95)?;
    tracker.set_control_change(15, MIDI_CC_SUSTAIN_PEDAL, 100)?;

    let config = PortRateLimitConfig::classic_din(10, "现场主控输出");
    let policy = PanicResetPolicy::hard_emergency();
    let (plan, report) = execute_panic_reset_session(&mut tracker, &config, &policy, 5_000)?;

    assert_eq!(plan.total_frames, report.total_frames_planned);
    assert_eq!(report.total_frames_planned, report.total_frames_dispatched);
    assert_eq!(report.total_cleared_notes, 3);
    assert_eq!(report.cleared_sustain_channels, 2);
    assert_eq!(report.centered_pitch_bend_channels, 1);
    assert!(report.is_fully_quiesced);
    assert_eq!(report.residual_active_notes, 0);
    assert_eq!(report.residual_sustain_mask, 0);
    assert_eq!(report.residual_pitch_bend_mask, 0);
    assert_eq!(report.channel_diffs.len(), MIDI_CHANNEL_COUNT);

    let summary = report.format_summary_zh();
    assert!(summary.contains("已完全静默"));
    assert!(summary.contains("硬紧急复位"));
    assert!(summary.contains("清除音符 3 个"));
    Ok(())
}

#[test]
fn soft_panic_reports_residual_pitch_bend_and_modulation() -> Result<(), PanicResetError> {
    let mut tracker = MidiChannelTracker::new();
    tracker.note_on(4, 67, 110)?;
    tracker.set_control_change(4, MIDI_CC_SUSTAIN_PEDAL, 127)?;
    tracker.set_pitch_bend(4, 15000)?;

    let config = PortRateLimitConfig::usb_high_speed(1, "备份音源");
    let mut policy = PanicResetPolicy::soft_default();
    policy.channel_mask = 1u16 << 4;

    let (_plan, report) = execute_panic_reset_session(&mut tracker, &config, &policy, 0)?;
    assert!(!report.is_fully_quiesced);
    assert_eq!(report.total_cleared_notes, 1);
    assert_eq!(report.residual_active_notes, 0);
    assert_eq!(report.residual_sustain_mask, 0);
    assert_eq!(report.residual_pitch_bend_mask, 1u16 << 4);
    assert!(report.format_summary_zh().contains("存在残留状态"));
    Ok(())
}
