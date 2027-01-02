use super::*;

fn make_event(
    seq: u64,
    key: ParameterKey,
    gesture_id: Option<u64>,
    phase: GesturePhase,
    source: GestureSource,
    value: f64,
    timestamp_us: u64,
) -> ParameterEvent {
    ParameterEvent {
        sequence: EventSequence(seq),
        key,
        gesture_id: gesture_id.map(GestureId),
        phase,
        source,
        normalized_value: value,
        timestamp_us,
        sample_offset: 0,
        block_index: seq / 4,
        priority: if phase.is_boundary() {
            EventPriority::High
        } else {
            EventPriority::Normal
        },
    }
}

#[test]
fn config_validation_and_error_localization() {
    let mut cfg = RingQueueConfig::realtime_default();
    cfg.capacity = 0;
    let err = ParameterGestureCoalesceRing::new(cfg.clone());
    assert!(matches!(
        err,
        Err(GestureRingError::InvalidCapacity { capacity: 0 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("容量非法"));
    }

    cfg.capacity = 16;
    cfg.policy.min_value_delta = -0.1;
    let err2 = ParameterGestureCoalesceRing::new(cfg.clone());
    assert!(matches!(err2, Err(GestureRingError::InvalidConfig { .. })));

    cfg.policy.min_value_delta = 0.001;
    cfg.policy.debounce_window_us = 5000;
    cfg.policy.max_coalesced_age_us = 1000;
    let err3 = ParameterGestureCoalesceRing::new(cfg);
    assert!(matches!(err3, Err(GestureRingError::InvalidConfig { .. })));

    assert!(ParameterGestureCoalesceRing::new(RingQueueConfig::high_precision()).is_ok());
    assert!(ParameterGestureCoalesceRing::new(RingQueueConfig::low_latency_surface()).is_ok());
}

#[test]
fn gesture_lifecycle_and_boundary_preservation() -> Result<(), GestureRingError> {
    let mut ring = ParameterGestureCoalesceRing::new(RingQueueConfig::realtime_default())?;
    let key = ParameterKey::new(10, 3);
    let gid = GestureId(42);

    let o1 = ring.begin_gesture(
        EventSequence(1),
        key,
        gid,
        GestureSource::MouseDrag,
        0.2,
        1000,
    )?;
    assert!(matches!(o1, EnqueueOutcome::Enqueued { .. }));
    assert_eq!(ring.active_gesture_count(), 1);

    let o2 = ring.update_gesture(
        EventSequence(2),
        key,
        gid,
        GestureSource::MouseDrag,
        0.4,
        6000,
    )?;
    assert!(matches!(o2, EnqueueOutcome::Enqueued { .. }));

    let o3 = ring.update_gesture(
        EventSequence(3),
        key,
        gid,
        GestureSource::MouseDrag,
        0.55,
        6500,
    )?;
    assert!(matches!(
        o3,
        EnqueueOutcome::CoalescedIntoSlot {
            coalesced_count: 2,
            ..
        }
    ));

    let o4 = ring.end_gesture(
        EventSequence(4),
        key,
        gid,
        GestureSource::MouseDrag,
        0.6,
        7000,
    )?;
    assert!(matches!(o4, EnqueueOutcome::Enqueued { .. }));
    assert_eq!(ring.active_gesture_count(), 0);

    let drained = ring.drain_ready(10_000, 16);
    assert_eq!(drained.events.len(), 3);
    assert_eq!(drained.events[0].event.phase, GesturePhase::Begin);
    assert_eq!(drained.events[1].event.phase, GesturePhase::Change);
    assert_eq!(drained.events[1].coalesced_count, 2);
    assert_eq!(drained.events[2].event.phase, GesturePhase::End);
    ring.audit_invariants()
}

#[test]
fn deadband_and_debounce_trailing_edge() -> Result<(), GestureRingError> {
    let mut cfg = RingQueueConfig::realtime_default();
    cfg.policy.debounce_mode = DebounceMode::LeadingAndTrailing;
    cfg.policy.debounce_window_us = 5000;
    cfg.policy.min_value_delta = 0.01;
    let mut ring = ParameterGestureCoalesceRing::new(cfg)?;
    let key = ParameterKey::new(1, 0);

    let e1 = make_event(
        1,
        key,
        None,
        GesturePhase::Change,
        GestureSource::MidiController,
        0.2,
        1000,
    );
    assert!(matches!(
        ring.push_event(e1)?,
        EnqueueOutcome::Enqueued { .. }
    ));

    let e2 = make_event(
        2,
        key,
        None,
        GesturePhase::Change,
        GestureSource::MidiController,
        0.205,
        1200,
    );
    assert!(matches!(
        ring.push_event(e2)?,
        EnqueueOutcome::SuppressedByDebounce {
            reason: DebounceSuppressReason::WithinDeadband
        }
    ));

    let first_drain = ring.drain_ready(1500, 10);
    assert_eq!(first_drain.events.len(), 1);

    let e3 = make_event(
        3,
        key,
        None,
        GesturePhase::Change,
        GestureSource::MidiController,
        0.4,
        2000,
    );
    assert!(matches!(
        ring.push_event(e3)?,
        EnqueueOutcome::SuppressedByDebounce {
            reason: DebounceSuppressReason::WithinWindowTrailingPending
        }
    ));

    let e4 = make_event(
        4,
        key,
        None,
        GesturePhase::Change,
        GestureSource::MidiController,
        0.55,
        2500,
    );
    assert!(matches!(
        ring.push_event(e4)?,
        EnqueueOutcome::SuppressedByDebounce {
            reason: DebounceSuppressReason::WithinWindowTrailingPending
        }
    ));
    assert_eq!(ring.pending_trailing_count(), 1);

    let early = ring.drain_ready(4000, 10);
    assert_eq!(early.events.len(), 0);
    assert_eq!(early.remaining_trailing, 1);

    let late = ring.drain_ready(8000, 10);
    assert_eq!(late.events.len(), 1);
    assert_eq!(late.events[0].event.normalized_value, 0.55);
    assert_eq!(late.events[0].coalesced_count, 2);
    assert_eq!(
        late.events[0].flush_reason,
        FlushReason::DebounceWindowExpired
    );
    ring.audit_invariants()
}

#[test]
fn direction_reversal_preserves_extrema() -> Result<(), GestureRingError> {
    let mut cfg = RingQueueConfig::realtime_default();
    cfg.policy.debounce_mode = DebounceMode::None;
    cfg.policy.preserve_direction_reversal = true;
    cfg.policy.min_value_delta = 0.001;
    let mut ring = ParameterGestureCoalesceRing::new(cfg)?;
    let key = ParameterKey::new(2, 7);

    let _ = ring.push_event(make_event(
        1,
        key,
        None,
        GesturePhase::Change,
        GestureSource::MouseDrag,
        0.2,
        100,
    ))?;
    let _ = ring.push_event(make_event(
        2,
        key,
        None,
        GesturePhase::Change,
        GestureSource::MouseDrag,
        0.5,
        200,
    ))?;
    let _ = ring.push_event(make_event(
        3,
        key,
        None,
        GesturePhase::Change,
        GestureSource::MouseDrag,
        0.8,
        300,
    ))?;
    let _ = ring.push_event(make_event(
        4,
        key,
        None,
        GesturePhase::Change,
        GestureSource::MouseDrag,
        0.6,
        400,
    ))?;

    let stats = ring.stats();
    assert_eq!(stats.total_reversals_preserved, 1);
    let batch = ring.drain_ready(1000, 10);
    assert_eq!(batch.events.len(), 2);
    assert_eq!(batch.events[0].event.normalized_value, 0.8);
    assert_eq!(batch.events[1].event.normalized_value, 0.6);
    ring.audit_invariants()
}

#[test]
fn overflow_policies_drop_reject_and_flush() -> Result<(), GestureRingError> {
    let k1 = ParameterKey::new(1, 1);
    let k2 = ParameterKey::new(1, 2);
    let k3 = ParameterKey::new(1, 3);

    let mut cfg_drop = RingQueueConfig::realtime_default();
    cfg_drop.capacity = 2;
    cfg_drop.policy.debounce_mode = DebounceMode::None;
    cfg_drop.policy.overflow_policy = RingOverflowPolicy::DropOldestCoalescable;
    let mut r_drop = ParameterGestureCoalesceRing::new(cfg_drop)?;
    let _ = r_drop.push_event(make_event(
        1,
        k1,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        0.1,
        100,
    ))?;
    let _ = r_drop.push_event(make_event(
        2,
        k2,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        0.2,
        200,
    ))?;
    let o3 = r_drop.push_event(make_event(
        3,
        k3,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        0.3,
        300,
    ))?;
    assert!(matches!(
        o3,
        EnqueueOutcome::DroppedOldestAndEnqueued {
            dropped_sequence: EventSequence(1),
            ..
        }
    ));
    assert_eq!(r_drop.stats().total_dropped_overflow, 1);
    r_drop.audit_invariants()?;

    let mut cfg_rej = RingQueueConfig::realtime_default();
    cfg_rej.capacity = 2;
    cfg_rej.policy.debounce_mode = DebounceMode::None;
    cfg_rej.policy.overflow_policy = RingOverflowPolicy::RejectNew;
    let mut r_rej = ParameterGestureCoalesceRing::new(cfg_rej)?;
    let _ = r_rej.push_event(make_event(
        1,
        k1,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        0.1,
        100,
    ))?;
    let _ = r_rej.push_event(make_event(
        2,
        k2,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        0.2,
        200,
    ))?;
    let rej = r_rej.push_event(make_event(
        3,
        k3,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        0.3,
        300,
    ))?;
    assert!(matches!(rej, EnqueueOutcome::RejectedOverflow));
    assert_eq!(r_rej.stats().total_rejected_overflow, 1);

    let mut cfg_fl = RingQueueConfig::realtime_default();
    cfg_fl.capacity = 2;
    cfg_fl.policy.debounce_mode = DebounceMode::None;
    cfg_fl.policy.overflow_policy = RingOverflowPolicy::FlushOldestToMakeRoom;
    let mut r_fl = ParameterGestureCoalesceRing::new(cfg_fl)?;
    let _ = r_fl.push_event(make_event(
        1,
        k1,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        0.1,
        100,
    ))?;
    let _ = r_fl.push_event(make_event(
        2,
        k2,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        0.2,
        200,
    ))?;
    let fl = r_fl.push_event(make_event(
        3,
        k3,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        0.3,
        300,
    ))?;
    assert!(matches!(
        fl,
        EnqueueOutcome::FlushedOldestAndEnqueued {
            flushed_event: FlushedEvent {
                flush_reason: FlushReason::OverflowRelief,
                ..
            },
            ..
        }
    ));
    assert_eq!(r_fl.stats().total_flushed_overflow, 1);
    r_fl.audit_invariants()
}

#[test]
fn timeout_sweep_and_fingerprint_determinism() -> Result<(), GestureRingError> {
    let mut cfg = RingQueueConfig::realtime_default();
    cfg.gesture_timeout_us = 10_000;
    let mut r1 = ParameterGestureCoalesceRing::new(cfg.clone())?;
    let mut r2 = ParameterGestureCoalesceRing::new(cfg)?;
    let key = ParameterKey::new(7, 9);
    let gid = GestureId(99);

    let _ = r1.begin_gesture(EventSequence(1), key, gid, GestureSource::Touch, 0.3, 1000)?;
    let _ = r1.update_gesture(EventSequence(2), key, gid, GestureSource::Touch, 0.7, 2000)?;
    let _ = r2.begin_gesture(EventSequence(1), key, gid, GestureSource::Touch, 0.3, 1000)?;
    let _ = r2.update_gesture(EventSequence(2), key, gid, GestureSource::Touch, 0.7, 2000)?;

    let fp1 = r1.state_fingerprint();
    let fp2 = r2.state_fingerprint();
    assert!(fp1.starts_with("pgcr-v1:"));
    assert_eq!(fp1, fp2);

    let swept = r1.sweep_timeouts(15_000);
    assert_eq!(swept.len(), 1);
    assert_eq!(swept[0].flush_reason, FlushReason::GestureTimedOut);
    assert_eq!(swept[0].event.normalized_value, 0.7);
    assert_eq!(r1.active_gesture_count(), 0);
    assert_eq!(r1.stats().total_timeouts, 1);
    r1.audit_invariants()
}

#[test]
fn validation_rejects_nan_range_and_regression() -> Result<(), GestureRingError> {
    let mut ring = ParameterGestureCoalesceRing::new(RingQueueConfig::realtime_default())?;
    let key = ParameterKey::new(5, 5);

    let nan_ev = make_event(
        1,
        key,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        f64::NAN,
        100,
    );
    assert!(matches!(
        ring.push_event(nan_ev),
        Err(GestureRingError::NonFiniteValue { .. })
    ));

    let oob_ev = make_event(
        2,
        key,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        1.5,
        200,
    );
    assert!(matches!(
        ring.push_event(oob_ev),
        Err(GestureRingError::ValueOutOfRange { .. })
    ));

    let ok_ev = make_event(
        3,
        key,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        0.5,
        1000,
    );
    assert!(ring.push_event(ok_ev).is_ok());

    let reg_ev = make_event(
        4,
        key,
        None,
        GesturePhase::Change,
        GestureSource::Script,
        0.6,
        900,
    );
    assert!(matches!(
        ring.push_event(reg_ev),
        Err(GestureRingError::TimestampRegression {
            previous_us: 1000,
            current_us: 900
        })
    ));
    Ok(())
}

#[test]
fn flush_parameter_and_reset_clear_state() -> Result<(), GestureRingError> {
    let mut cfg = RingQueueConfig::realtime_default();
    cfg.policy.debounce_mode = DebounceMode::TrailingEdge;
    let mut ring = ParameterGestureCoalesceRing::new(cfg)?;
    let k1 = ParameterKey::new(1, 1);
    let k2 = ParameterKey::new(1, 2);
    let _ = ring.push_event(make_event(
        1,
        k1,
        None,
        GesturePhase::Change,
        GestureSource::ControlSurface,
        0.25,
        100,
    ))?;
    let _ = ring.push_event(make_event(
        2,
        k2,
        None,
        GesturePhase::Change,
        GestureSource::ControlSurface,
        0.75,
        200,
    ))?;
    let _ = ring.push_event(make_event(
        3,
        k1,
        None,
        GesturePhase::Change,
        GestureSource::ControlSurface,
        0.35,
        300,
    ))?;

    let flushed = ring.flush_parameter(k1, 500);
    assert_eq!(flushed.len(), 1);
    assert_eq!(flushed[0].event.normalized_value, 0.35);
    assert_eq!(flushed[0].coalesced_count, 2);
    assert_eq!(ring.pending_trailing_count(), 1);

    let all = ring.flush_all(600);
    assert_eq!(all.events.len(), 1);
    assert_eq!(all.events[0].event.key, k2);

    ring.reset();
    assert!(ring.is_empty());
    assert_eq!(ring.stats().total_flushed, 0);
    ring.audit_invariants()
}
