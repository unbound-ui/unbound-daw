use super::*;

fn make_guard() -> LiveMidiPanicGuard {
    let config = MidiPanicGuardConfig {
        sample_rate_hz: 48_000,
        stuck_timeout_ms: 1_000,
        panic_ramp_ms: 5.0,
        reset_pitch_bend_on_panic: true,
        clear_pedals_on_panic: true,
        send_all_sound_off: true,
        send_reset_all_controllers: true,
        auto_detect_stuck_notes: true,
    };
    match LiveMidiPanicGuard::new(config) {
        Ok(guard) => guard,
        Err(err) => {
            assert!(false, "初始化失败: {}", err.message_zh());
            loop {}
        }
    }
}

#[test]
fn test_config_validation_chinese_errors() {
    let mut cfg = MidiPanicGuardConfig::default();
    cfg.sample_rate_hz = 100;
    let err = LiveMidiPanicGuard::new(cfg).err();
    assert_eq!(
        err,
        Some(MidiGuardError::InvalidSampleRate {
            sample_rate_hz: 100
        })
    );
    if let Some(e) = err {
        assert!(e.message_zh().contains("采样率"));
    }

    let mut cfg2 = MidiPanicGuardConfig::default();
    cfg2.stuck_timeout_ms = 0;
    let err2 = LiveMidiPanicGuard::new(cfg2).err();
    assert_eq!(
        err2,
        Some(MidiGuardError::InvalidTimeoutMs { timeout_ms: 0 })
    );

    let mut cfg3 = MidiPanicGuardConfig::default();
    cfg3.panic_ramp_ms = f32::NAN;
    let err3 = LiveMidiPanicGuard::new(cfg3).err();
    assert_eq!(err3, Some(MidiGuardError::InvalidRampMs));
}

#[test]
fn test_note_on_off_and_velocity_zero() {
    let mut guard = make_guard();
    assert!(
        guard
            .process_event(GuardEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            })
            .is_ok()
    );
    assert!(guard.is_note_active(0, 60));
    assert_eq!(guard.channel_active_note_count(0), 1);
    assert_eq!(guard.active_channel_mask(), 1);

    assert!(
        guard
            .process_event(GuardEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 110,
            })
            .is_ok()
    );
    assert_eq!(guard.channel_active_note_count(0), 1);
    assert_eq!(guard.telemetry().duplicate_note_on_count, 1);

    assert!(
        guard
            .process_event(GuardEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 0,
            })
            .is_ok()
    );
    assert!(!guard.is_note_active(0, 60));
    assert_eq!(guard.channel_active_note_count(0), 0);

    assert!(
        guard
            .process_event(GuardEvent::NoteOff {
                channel: 0,
                note: 64,
                velocity: 0,
            })
            .is_ok()
    );
    assert_eq!(guard.telemetry().orphan_note_off_count, 1);
}

#[test]
fn test_sustain_pedal_holds_and_releases_notes() {
    let mut guard = make_guard();
    assert!(
        guard
            .process_event(GuardEvent::ControlChange {
                channel: 2,
                controller: CC_SUSTAIN_PEDAL,
                value: 127,
            })
            .is_ok()
    );
    assert!(
        guard
            .process_event(GuardEvent::NoteOn {
                channel: 2,
                note: 48,
                velocity: 90,
            })
            .is_ok()
    );
    assert!(
        guard
            .process_event(GuardEvent::NoteOff {
                channel: 2,
                note: 48,
                velocity: 0,
            })
            .is_ok()
    );
    assert!(guard.is_note_active(2, 48));
    assert_eq!(guard.telemetry().held_by_sustain_count, 1);
    assert_eq!(guard.telemetry().sustain_active_channels_mask, 1u16 << 2);

    assert!(
        guard
            .process_event(GuardEvent::ControlChange {
                channel: 2,
                controller: CC_SUSTAIN_PEDAL,
                value: 0,
            })
            .is_ok()
    );
    assert!(!guard.is_note_active(2, 48));
    assert_eq!(guard.telemetry().held_by_sustain_count, 0);
    assert_eq!(
        guard.pop_event(),
        Some(GuardEvent::NoteOff {
            channel: 2,
            note: 48,
            velocity: 0,
        })
    );
}

#[test]
fn test_sostenuto_captures_only_currently_held_notes() {
    let mut guard = make_guard();
    assert!(
        guard
            .process_event(GuardEvent::NoteOn {
                channel: 1,
                note: 60,
                velocity: 100,
            })
            .is_ok()
    );
    assert!(
        guard
            .process_event(GuardEvent::ControlChange {
                channel: 1,
                controller: CC_SOSTENUTO_PEDAL,
                value: 127,
            })
            .is_ok()
    );
    assert!(
        guard
            .process_event(GuardEvent::NoteOn {
                channel: 1,
                note: 67,
                velocity: 100,
            })
            .is_ok()
    );
    assert!(
        guard
            .process_event(GuardEvent::NoteOff {
                channel: 1,
                note: 60,
                velocity: 0,
            })
            .is_ok()
    );
    assert!(
        guard
            .process_event(GuardEvent::NoteOff {
                channel: 1,
                note: 67,
                velocity: 0,
            })
            .is_ok()
    );
    assert!(guard.is_note_active(1, 60));
    assert!(!guard.is_note_active(1, 67));

    assert!(
        guard
            .process_event(GuardEvent::ControlChange {
                channel: 1,
                controller: CC_SOSTENUTO_PEDAL,
                value: 0,
            })
            .is_ok()
    );
    assert!(!guard.is_note_active(1, 60));
}

#[test]
fn test_stuck_note_auto_timeout_sweep() {
    let mut guard = make_guard();
    assert!(
        guard
            .process_event(GuardEvent::NoteOn {
                channel: 0,
                note: 72,
                velocity: 88,
            })
            .is_ok()
    );
    assert_eq!(guard.advance_samples(24_000), 0);
    assert!(
        guard
            .process_event(GuardEvent::NoteOn {
                channel: 0,
                note: 76,
                velocity: 92,
            })
            .is_ok()
    );
    assert_eq!(guard.advance_samples(24_000), 1);
    assert!(!guard.is_note_active(0, 72));
    assert!(guard.is_note_active(0, 76));
    assert_eq!(guard.telemetry().stuck_note_timeout_count, 1);
    assert_eq!(
        guard.pop_event(),
        Some(GuardEvent::NoteOff {
            channel: 0,
            note: 72,
            velocity: 0,
        })
    );
}

#[test]
fn test_full_emergency_panic_single_channel_and_audio_ramp() {
    let mut guard = make_guard();
    assert!(
        guard
            .process_event(GuardEvent::NoteOn {
                channel: 3,
                note: 55,
                velocity: 120,
            })
            .is_ok()
    );
    assert!(
        guard
            .process_event(GuardEvent::NoteOn {
                channel: 4,
                note: 62,
                velocity: 120,
            })
            .is_ok()
    );
    assert!(
        guard
            .process_event(GuardEvent::PitchBend {
                channel: 3,
                bend: 4096,
            })
            .is_ok()
    );

    let emitted = guard.trigger_panic(PanicScope::SingleChannel(3), PanicResetMode::FullEmergency);
    assert!(emitted >= 8);
    assert!(!guard.is_note_active(3, 55));
    assert!(guard.is_note_active(4, 62));

    let mut left = [1.0f32; 300];
    let mut right = [1.0f32; 300];
    left[0] = f32::NAN;
    right[1] = f32::INFINITY;
    left[2] = 1.0e-35;
    let sanitized = guard.process_audio_block(&mut left, &mut right);
    assert!(sanitized >= 3);
    assert_eq!(left[0], 0.0);
    assert_eq!(right[1], 0.0);
    assert_eq!(left[2], 0.0);
    assert_eq!(left[299], 0.0);
    assert_eq!(right[299], 0.0);
    assert!(guard.telemetry().audio_muted);

    guard.resume_audio();
    assert!(!guard.telemetry().audio_muted);
    assert_eq!(guard.telemetry().current_gain, 1.0);
}

#[test]
fn test_panic_all_channels_and_queue_overflow_accounting() {
    let mut guard = make_guard();
    let mut ch = 0u8;
    while ch < 16 {
        let mut n = 0u8;
        while n < 16 {
            assert!(
                guard
                    .process_event(GuardEvent::NoteOn {
                        channel: ch,
                        note: n,
                        velocity: 100,
                    })
                    .is_ok()
            );
            n += 1;
        }
        ch += 1;
    }
    let emitted = guard.trigger_panic(PanicScope::AllChannels, PanicResetMode::SoftNotesOff);
    assert_eq!(emitted, MAX_PENDING_RESET_EVENTS);
    assert!(guard.telemetry().dropped_reset_event_count > 0);
    assert_eq!(guard.telemetry().active_note_count, 0);

    let mut buf = [GuardEvent::default(); 64];
    let drained = guard.drain_events(&mut buf);
    assert_eq!(drained, 64);
    assert_eq!(guard.pending_event_count(), MAX_PENDING_RESET_EVENTS - 64);
}

#[test]
fn test_midi_byte_encoding_and_validation() {
    let ev = GuardEvent::PitchBend {
        channel: 5,
        bend: 0,
    };
    assert_eq!(ev.to_midi_bytes(), [0xE5, 0x00, 0x40]);

    let bad = GuardEvent::NoteOn {
        channel: 16,
        note: 60,
        velocity: 100,
    };
    assert_eq!(
        bad.validate(),
        Err(MidiGuardError::InvalidChannel { channel: 16 })
    );

    let bad_bend = GuardEvent::PitchBend {
        channel: 0,
        bend: 9000,
    };
    assert_eq!(
        bad_bend.validate(),
        Err(MidiGuardError::InvalidPitchBend { bend: 9000 })
    );

    let note_on = GuardEvent::NoteOn {
        channel: 1,
        note: 60,
        velocity: 127,
    };
    assert_eq!(note_on.to_midi_bytes(), [0x91, 60, 127]);
}

#[test]
fn test_reset_all_restores_clean_state() {
    let mut guard = make_guard();
    assert!(
        guard
            .process_event(GuardEvent::NoteOn {
                channel: 0,
                note: 60,
                velocity: 100,
            })
            .is_ok()
    );
    let _ = guard.advance_samples(500);
    let _ = guard.trigger_panic(PanicScope::AllChannels, PanicResetMode::FullEmergency);
    guard.reset_all();
    assert_eq!(guard.sample_clock(), 0);
    assert_eq!(guard.pending_event_count(), 0);
    let t = guard.telemetry();
    assert_eq!(t.active_note_count, 0);
    assert_eq!(t.panic_trigger_count, 0);
    assert!(!t.audio_muted);
    assert_eq!(t.current_gain, 1.0);
}
