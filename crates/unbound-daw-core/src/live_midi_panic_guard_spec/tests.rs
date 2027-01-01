use super::*;

#[test]
fn config_validation_rejects_zero_limits() {
    let bad_timeout = PanicGuardConfig::default().with_stuck_timeout_ms(0);
    assert_eq!(
        MidiPanicGuard::new(bad_timeout),
        Err(PanicGuardError::InvalidTimeout { timeout_ms: 0 })
    );

    let bad_budget = PanicGuardConfig::default().with_max_events_per_frame(0);
    assert_eq!(
        MidiPanicGuard::new(bad_budget),
        Err(PanicGuardError::InvalidFrameBudget { max_events: 0 })
    );
}

#[test]
fn error_display_messages_are_chinese() {
    let cases = [
        PanicGuardError::InvalidChannel { channel: 16 },
        PanicGuardError::InvalidNote { note: 128 },
        PanicGuardError::InvalidVelocity { velocity: 128 },
        PanicGuardError::InvalidController { controller: 128 },
        PanicGuardError::InvalidControllerValue { value: 128 },
        PanicGuardError::InvalidPitchBend { value: 9000 },
        PanicGuardError::InvalidTimeout { timeout_ms: 0 },
        PanicGuardError::InvalidFrameBudget { max_events: 0 },
        PanicGuardError::TimestampRegression {
            previous_ms: 200,
            current_ms: 100,
        },
        PanicGuardError::InvalidChannelMask { mask: 0 },
        PanicGuardError::EmptyResetPlan,
    ];
    for err in cases {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn tracks_note_on_retrigger_and_velocity_zero_off() {
    let mut guard = MidiPanicGuard::default();
    assert_eq!(guard.last_timestamp_ms(), None);
    assert_eq!(guard.config().max_events_per_frame, 32);
    assert!(guard.record_note_on(0, 60, 100, 1000).is_ok());
    assert!(guard.record_note_on(0, 60, 110, 1500).is_ok());
    assert_eq!(guard.total_active_notes(), 1);
    assert_eq!(guard.last_timestamp_ms(), Some(1500));

    let ch = guard.channel_state(0);
    assert!(ch.is_ok());
    if let Ok(state) = ch {
        if let Ok(slot) = state.note_slot(60) {
            assert!(slot.active);
            assert_eq!(slot.velocity, 110);
            assert_eq!(slot.retrigger_count, 1);
            assert_eq!(slot.started_at_ms, 1500);
        } else {
            assert!(false);
        }
    }

    assert!(guard.record_note_on(0, 60, 0, 2000).is_ok());
    assert_eq!(guard.total_active_notes(), 0);
}

#[test]
fn sustain_latches_and_releases_notes() {
    let guard = MidiPanicGuard::new(
        PanicGuardConfig::default()
            .with_stuck_timeout_ms(20_000)
            .with_sustain_grace_ms(3_000),
    )
    .ok();
    assert!(guard.is_some());
    if let Some(mut g) = guard {
        assert!(g.record_control_change(2, 64, 127, 1000).is_ok());
        assert!(g.record_note_on(2, 64, 90, 1100).is_ok());
        assert!(g.record_note_off(2, 64, 1200).is_ok());
        assert_eq!(g.total_active_notes(), 1);
        assert_eq!(g.total_sustained_notes(), 1);

        let early = g.detect_stuck_notes(3500);
        assert!(early.is_ok());
        if let Ok(report) = early {
            assert!(!report.has_stuck_notes());
        }

        let overdue = g.detect_stuck_notes(4100);
        assert!(overdue.is_ok());
        if let Ok(report) = overdue {
            assert!(report.has_stuck_notes());
            assert_eq!(report.affected_channel_mask, 1u16 << 2);
            assert_eq!(report.stuck_notes.len(), 1);
            assert!(report.stuck_notes[0].latched_by_sustain);
        }

        assert!(g.record_control_change(2, 64, 0, 4200).is_ok());
        assert_eq!(g.total_active_notes(), 0);
        assert_eq!(g.total_sustained_notes(), 0);
    }
}

#[test]
fn detects_timeout_stuck_notes_and_rejects_regression() {
    let guard = MidiPanicGuard::new(PanicGuardConfig::default().with_stuck_timeout_ms(5_000)).ok();
    assert!(guard.is_some());
    if let Some(mut g) = guard {
        assert!(g.record_note_on(1, 48, 80, 1000).is_ok());
        assert!(g.record_note_on(3, 72, 95, 4000).is_ok());

        assert_eq!(
            g.detect_stuck_notes(3999),
            Err(PanicGuardError::TimestampRegression {
                previous_ms: 4000,
                current_ms: 3999,
            })
        );

        let scan = g.detect_stuck_notes(6500);
        assert!(scan.is_ok());
        if let Ok(report) = scan {
            assert_eq!(report.total_active_notes, 2);
            assert_eq!(report.stuck_notes.len(), 1);
            assert_eq!(report.stuck_notes[0].channel, 1);
            assert_eq!(report.stuck_notes[0].note, 48);
            assert_eq!(report.stuck_notes[0].age_ms, 5500);
            assert_eq!(report.affected_channel_mask, 1u16 << 1);
        }
    }
}

#[test]
fn plans_frame_rate_limited_panic_and_clears_channel_state() {
    let cfg = PanicGuardConfig::default().with_max_events_per_frame(4);
    let guard_a = MidiPanicGuard::new(cfg).ok();
    let guard_b = MidiPanicGuard::new(cfg).ok();
    assert!(guard_a.is_some() && guard_b.is_some());

    if let (Some(mut a), Some(mut b)) = (guard_a, guard_b) {
        for g in [&mut a, &mut b] {
            assert!(g.record_note_on(0, 60, 100, 100).is_ok());
            assert!(g.record_note_on(0, 64, 100, 100).is_ok());
            assert!(g.record_control_change(0, 64, 127, 110).is_ok());
            assert!(g.record_control_change(0, 66, 127, 120).is_ok());
            assert!(g.record_control_change(0, 1, 88, 130).is_ok());
            assert!(g.record_pitch_bend(0, 2048, 140).is_ok());
            assert!(g.record_channel_pressure(0, 50, 150).is_ok());
        }

        let plan_a = a.plan_and_clear(1u16 << 0, ResetReason::ManualPanic, 200);
        let plan_b = b.plan_and_clear(1u16 << 0, ResetReason::ManualPanic, 200);
        assert!(plan_a.is_ok() && plan_b.is_ok());

        if let (Ok(pa), Ok(pb)) = (plan_a, plan_b) {
            assert_eq!(pa.digest_fnv1a64, pb.digest_fnv1a64);
            assert_eq!(pa.cleared_channels, 1);
            assert_eq!(pa.cleared_notes, 2);
            assert_eq!(pa.total_events, 9);
            assert_eq!(pa.frame_count(), 3);
            assert!(matches!(pa.next_frame(0), Ok(Some(_))));
            assert_eq!(pa.next_frame(3), Ok(None));
            for frame in &pa.frames {
                assert!(frame.events.len() <= 4);
                for ev in &frame.events {
                    assert_eq!(ev.frame_index, frame.frame_index);
                }
            }
            let flat = pa.flatten_events();
            assert_eq!(flat[0].to_status_bytes(), [0x80, 60, 0]);
            assert_eq!(flat[1].to_status_bytes(), [0x80, 64, 0]);
            assert!(a.all_channels_clean());
            assert_eq!(a.total_panics_executed(), 1);
            assert_eq!(a.total_notes_cleared(), 2);
            assert_eq!(a.last_plan_digest(), pa.digest_fnv1a64);
        }
    }
}

#[test]
fn supports_all_reset_reasons_and_frame_cursor() {
    let mut guard = MidiPanicGuard::default();
    for (idx, reason) in [
        ResetReason::DisconnectRecovery,
        ResetReason::TransportStop,
        ResetReason::ChannelOverflow,
    ]
    .into_iter()
    .enumerate()
    {
        let plan = guard.plan_and_clear(1u16 << idx, reason, (idx as u64 + 1) * 100);
        assert!(plan.is_ok());
        if let Ok(p) = plan {
            assert_eq!(p.reason, reason);
            assert_eq!(p.cleared_channels, 1);
            assert!(matches!(p.next_frame(0), Ok(Some(_))));
        }
    }
    assert_eq!(guard.total_panics_executed(), 3);
}

#[test]
fn plan_and_clear_stuck_skips_when_healthy() {
    let mut guard = MidiPanicGuard::default();
    assert!(guard.record_note_on(4, 55, 70, 1000).is_ok());
    let none_plan = guard.plan_and_clear_stuck(ResetReason::StuckTimeout, 2000);
    assert_eq!(none_plan, Ok(None));
    assert_eq!(guard.total_panics_executed(), 0);

    let some_plan = guard.plan_and_clear_stuck(ResetReason::StuckTimeout, 20_000);
    assert!(some_plan.is_ok());
    if let Ok(Some(plan)) = some_plan {
        assert_eq!(plan.channel_mask, 1u16 << 4);
        assert_eq!(plan.cleared_notes, 1);
        assert!(guard.all_channels_clean());
    } else {
        assert!(false);
    }
}

#[test]
fn invalid_inputs_return_specific_errors() {
    let mut guard = MidiPanicGuard::default();
    assert_eq!(
        guard.record_note_on(16, 60, 100, 10),
        Err(PanicGuardError::InvalidChannel { channel: 16 })
    );
    assert_eq!(
        guard.record_note_on(0, 128, 100, 10),
        Err(PanicGuardError::InvalidNote { note: 128 })
    );
    assert_eq!(
        guard.record_note_on(0, 60, 128, 10),
        Err(PanicGuardError::InvalidVelocity { velocity: 128 })
    );
    assert_eq!(
        guard.record_control_change(0, 128, 0, 10),
        Err(PanicGuardError::InvalidController { controller: 128 })
    );
    assert_eq!(
        guard.record_control_change(0, 1, 128, 10),
        Err(PanicGuardError::InvalidControllerValue { value: 128 })
    );
    assert_eq!(
        guard.record_pitch_bend(0, -8193, 10),
        Err(PanicGuardError::InvalidPitchBend { value: -8193 })
    );
    assert_eq!(
        guard.plan_and_clear(0, ResetReason::ManualPanic, 10),
        Err(PanicGuardError::InvalidChannelMask { mask: 0 })
    );
}
