use super::*;

fn ch(raw: u8) -> MidiChannel {
    match MidiChannel::new(raw) {
        Ok(v) => v,
        Err(_) => loop {},
    }
}

fn d7(raw: u8) -> MidiData7 {
    match MidiData7::new(raw, "data7") {
        Ok(v) => v,
        Err(_) => loop {},
    }
}

fn d14(raw: u16) -> MidiData14 {
    match MidiData14::new(raw, "pitch_bend") {
        Ok(v) => v,
        Err(_) => loop {},
    }
}

fn mk_note_on(channel: u8, n: u8, v: u8) -> MidiMessagePayload {
    MidiMessagePayload::NoteOn {
        channel: ch(channel),
        note: d7(n),
        velocity: d7(v),
    }
}

fn mk_note_off(channel: u8, n: u8) -> MidiMessagePayload {
    MidiMessagePayload::NoteOff {
        channel: ch(channel),
        note: d7(n),
        velocity: d7(0),
    }
}

fn mk_cc(channel: u8, controller: u8, value: u8) -> MidiMessagePayload {
    MidiMessagePayload::ControlChange {
        channel: ch(channel),
        controller: d7(controller),
        value: d7(value),
    }
}

fn mk_engine_spsc(capacity: usize) -> MidiRingBufferPolicyEngine {
    let cfg = match WatermarkLadderConfig::default_spsc(capacity) {
        Ok(v) => v,
        Err(_) => loop {},
    };
    match MidiRingBufferPolicyEngine::new(cfg) {
        Ok(v) => v,
        Err(_) => loop {},
    }
}

fn mk_engine_mpsc(capacity: usize, max_producers: usize) -> MidiRingBufferPolicyEngine {
    let cfg = match WatermarkLadderConfig::default_mpsc(capacity, max_producers) {
        Ok(v) => v,
        Err(_) => loop {},
    };
    match MidiRingBufferPolicyEngine::new(cfg) {
        Ok(v) => v,
        Err(_) => loop {},
    }
}

fn must_enqueue(
    engine: &mut MidiRingBufferPolicyEngine,
    producer: ProducerId,
    frame: SampleFrame,
    payload: MidiMessagePayload,
) -> EnqueueDecision {
    match engine.try_enqueue(producer, frame, payload) {
        Ok(v) => v,
        Err(_) => loop {},
    }
}

#[test]
fn test_config_validation_chinese_errors() {
    assert_eq!(
        WatermarkLadderConfig::default_spsc(0),
        Err(MidiRingBufferError::ZeroCapacity)
    );
    assert_eq!(
        WatermarkLadderConfig::default_spsc(4),
        Err(MidiRingBufferError::CapacityTooSmall {
            capacity: 4,
            minimum: 8
        })
    );
    assert_eq!(
        WatermarkLadderConfig::default_spsc(12),
        Err(MidiRingBufferError::CapacityNotPowerOfTwo { capacity: 12 })
    );
    assert_eq!(
        WatermarkLadderConfig::default_mpsc(16, 0),
        Err(MidiRingBufferError::InvalidProducerLimit { limit: 0 })
    );
    assert!(
        MidiRingBufferError::ZeroCapacity
            .to_string()
            .contains("不能为零")
    );
    assert!(matches!(
        MidiChannel::new(16),
        Err(MidiRingBufferError::InvalidChannel { channel: 16 })
    ));
    assert!(MidiData7::new(128, "note").is_err());
    assert!(MidiData14::new(16384, "pitch_bend").is_err());
}

#[test]
fn test_priority_stratification_and_keep_alive() {
    assert_eq!(
        mk_note_off(0, 60).priority_tier(),
        MidiPriorityTier::EmergencyKeepAlive
    );
    assert_eq!(
        mk_note_on(0, 60, 0).priority_tier(),
        MidiPriorityTier::EmergencyKeepAlive
    );
    assert!(MidiMessagePayload::AllNotesOff { channel: ch(0) }.is_keep_alive());
    assert!(MidiMessagePayload::AllSoundOff { channel: ch(1) }.is_keep_alive());
    assert!(MidiMessagePayload::ResetAllControllers { channel: ch(2) }.is_keep_alive());
    assert_eq!(
        mk_note_on(0, 60, 100).priority_tier(),
        MidiPriorityTier::PerformanceNoteOn
    );
    assert_eq!(
        mk_cc(0, 7, 90).priority_tier(),
        MidiPriorityTier::ControlCoalescible
    );
    assert_eq!(
        MidiMessagePayload::PitchBend {
            channel: ch(0),
            value: d14(8192)
        }
        .priority_tier(),
        MidiPriorityTier::ControlCoalescible
    );
    assert_eq!(
        MidiMessagePayload::ProgramChange {
            channel: ch(0),
            program: d7(1)
        }
        .priority_tier(),
        MidiPriorityTier::StateTransition
    );
    assert_eq!(
        MidiMessagePayload::SysExChunk {
            stream_id: 1,
            chunk_index: 0,
            chunk_count: 1,
            payload_len: 16,
            is_final: true
        }
        .priority_tier(),
        MidiPriorityTier::BulkSysEx
    );
    assert!(!MidiPriorityTier::EmergencyKeepAlive.droppable_at(WatermarkLevel::Overflow));
    assert!(MidiPriorityTier::PerformanceNoteOn.droppable_at(WatermarkLevel::Overflow));
}

#[test]
fn test_watermark_thresholds_and_hysteresis() {
    let thresholds = match WatermarkThresholds::new(50, 70, 85, 95, 5, 4, 32) {
        Ok(v) => v,
        Err(_) => loop {},
    };
    let mut state = WatermarkLadderState::new();
    assert_eq!(state.current, WatermarkLevel::Normal);

    let up = state.update(thresholds, 72);
    assert_eq!(up, Some((WatermarkLevel::Normal, WatermarkLevel::High)));
    assert_eq!(state.current, WatermarkLevel::High);

    assert_eq!(state.update(thresholds, 66), None);
    assert_eq!(state.current, WatermarkLevel::High);

    let down = state.update(thresholds, 65);
    assert_eq!(down, Some((WatermarkLevel::High, WatermarkLevel::Elevated)));

    let down_normal = state.update(thresholds, 40);
    assert_eq!(
        down_normal,
        Some((WatermarkLevel::Elevated, WatermarkLevel::Normal))
    );
    assert_eq!(state.transitions_up, 1);
    assert_eq!(state.transitions_down, 2);

    assert!(WatermarkThresholds::new(70, 50, 85, 95, 5, 4, 32).is_err());
    assert!(WatermarkThresholds::new(50, 70, 85, 95, 50, 4, 32).is_err());
    assert!(WatermarkThresholds::new(50, 70, 85, 95, 5, 0, 32).is_err());
}

#[test]
fn test_spsc_and_mpsc_producer_admission() {
    let mut spsc = mk_engine_spsc(16);
    assert!(
        spsc.try_enqueue(ProducerId(1), SampleFrame(10), mk_note_on(0, 60, 100))
            .is_ok()
    );
    assert_eq!(
        spsc.try_enqueue(ProducerId(2), SampleFrame(20), mk_note_on(0, 62, 100)),
        Err(MidiRingBufferError::SpscProducerViolation {
            allowed: 1,
            actual: 2
        })
    );
    assert_eq!(spsc.audit_log.counters.total_dropped, 1);

    let mut mpsc = mk_engine_mpsc(16, 2);
    assert!(
        mpsc.try_enqueue(ProducerId(10), SampleFrame(10), mk_note_on(0, 60, 90))
            .is_ok()
    );
    assert!(
        mpsc.try_enqueue(ProducerId(20), SampleFrame(20), mk_note_on(1, 64, 90))
            .is_ok()
    );
    assert_eq!(
        mpsc.try_enqueue(ProducerId(30), SampleFrame(30), mk_note_on(2, 67, 90)),
        Err(MidiRingBufferError::MpscProducerLimitExceeded {
            limit: 2,
            producer: 30
        })
    );
}

#[test]
fn test_cc_coalescing_overwrites_latest_value_under_congestion() {
    let mut engine = mk_engine_spsc(16);
    let p = ProducerId(1);
    for i in 0..8_u64 {
        must_enqueue(
            &mut engine,
            p,
            SampleFrame(i * 10),
            mk_cc(0, 74, (i * 5) as u8),
        );
    }
    assert_eq!(engine.ladder.current, WatermarkLevel::Elevated);

    let d1 = must_enqueue(&mut engine, p, SampleFrame(100), mk_cc(0, 74, 111));
    assert!(matches!(
        d1.action,
        BackpressureAction::CoalesceOverwrite { .. }
    ));
    assert_eq!(
        d1.coalesced_key,
        Some(CoalesceKey::ControlChange {
            channel: 0,
            controller: 74
        })
    );

    let d2 = must_enqueue(&mut engine, p, SampleFrame(110), mk_cc(0, 74, 127));
    assert!(matches!(
        d2.action,
        BackpressureAction::CoalesceOverwrite { .. }
    ));
    assert_eq!(engine.audit_log.counters.total_coalesced, 2);

    let drained = engine.drain_up_to(16);
    assert_eq!(drained.len(), 8);
    assert_eq!(drained[7].payload, mk_cc(0, 74, 127));
    assert_eq!(drained[7].overwrite_count, 2);
}

#[test]
fn test_aftertouch_and_pitch_bend_coalescing() {
    let mut engine = mk_engine_spsc(16);
    let p = ProducerId(1);
    for i in 0..7_u64 {
        must_enqueue(
            &mut engine,
            p,
            SampleFrame(i * 10),
            mk_note_on(0, (48 + i) as u8, 80),
        );
    }
    must_enqueue(
        &mut engine,
        p,
        SampleFrame(80),
        MidiMessagePayload::PitchBend {
            channel: ch(0),
            value: d14(9000),
        },
    );
    assert_eq!(engine.ladder.current, WatermarkLevel::Elevated);

    let merged = must_enqueue(
        &mut engine,
        p,
        SampleFrame(90),
        MidiMessagePayload::PitchBend {
            channel: ch(0),
            value: d14(12000),
        },
    );
    assert!(matches!(
        merged.action,
        BackpressureAction::CoalesceOverwrite { .. }
    ));
    assert_eq!(
        merged.coalesced_key,
        Some(CoalesceKey::PitchBend { channel: 0 })
    );
}

#[test]
fn test_sysex_fragmentation_and_rate_limiting() {
    let mut limiter = match SysExRateLimiter::new(128, 64) {
        Ok(v) => v,
        Err(_) => loop {},
    };
    let plan = match limiter.plan_fragments(150) {
        Ok(v) => v,
        Err(_) => loop {},
    };
    assert_eq!(plan.chunks.len(), 3);
    assert_eq!(plan.total_bytes, 150);

    assert!(limiter.try_consume_chunk(plan.stream_id, 64, false).is_ok());
    assert!(limiter.try_consume_chunk(plan.stream_id, 64, false).is_ok());
    assert_eq!(limiter.active_stream_count(), 1);
    assert_eq!(
        limiter.try_consume_chunk(plan.stream_id, 22, true),
        Err(MidiRingBufferError::SysExStreamBudgetExceeded {
            requested_bytes: 22,
            remaining_bytes: 0
        })
    );
    assert_eq!(limiter.dropped_chunks, 1);

    limiter.refill_block();
    assert!(limiter.try_consume_chunk(plan.stream_id, 22, true).is_ok());
    assert_eq!(limiter.completed_streams, 1);
    assert_eq!(limiter.active_stream_count(), 0);
}

#[test]
fn test_sysex_throttled_under_backpressure() {
    let mut engine = mk_engine_spsc(16);
    let p = ProducerId(1);
    for i in 0..8_u64 {
        must_enqueue(
            &mut engine,
            p,
            SampleFrame(i * 10),
            mk_note_on(0, (40 + i) as u8, 80),
        );
    }
    let decision = must_enqueue(
        &mut engine,
        p,
        SampleFrame(100),
        MidiMessagePayload::SysExChunk {
            stream_id: 1,
            chunk_index: 0,
            chunk_count: 2,
            payload_len: 32,
            is_final: false,
        },
    );
    assert_eq!(decision.action, BackpressureAction::ThrottleSysEx);
}

#[test]
fn test_emergency_reserve_protects_note_off_when_general_full() {
    let mut engine = mk_engine_spsc(16);
    let p = ProducerId(1);
    let general_cap = engine.config.general_capacity();
    assert_eq!(general_cap, 14);

    for i in 0..general_cap {
        must_enqueue(
            &mut engine,
            p,
            SampleFrame(i as u64 * 10),
            mk_note_on(0, (40 + i) as u8, 100),
        );
    }

    let drop_note_on = must_enqueue(&mut engine, p, SampleFrame(200), mk_note_on(0, 90, 100));
    assert!(matches!(
        drop_note_on.action,
        BackpressureAction::DropByPriority { .. }
    ));

    let reserve_off = must_enqueue(&mut engine, p, SampleFrame(210), mk_note_off(0, 40));
    assert_eq!(reserve_off.action, BackpressureAction::AcceptIntoReserve);
    assert_eq!(engine.audit_log.counters.total_reserve_used, 1);

    let reserve_all_off = must_enqueue(
        &mut engine,
        p,
        SampleFrame(220),
        MidiMessagePayload::AllNotesOff { channel: ch(0) },
    );
    assert_eq!(
        reserve_all_off.action,
        BackpressureAction::AcceptIntoReserve
    );

    let overflow_guard = must_enqueue(&mut engine, p, SampleFrame(230), mk_note_off(0, 41));
    assert!(overflow_guard.guard_triggered);
    assert!(matches!(
        overflow_guard.action,
        BackpressureAction::RejectAndTriggerGuard { .. }
    ));
}

#[test]
fn test_stuck_note_guard_stale_detection_and_emergency_panic() {
    let cfg = match WatermarkLadderConfig::default_spsc(16)
        .and_then(|c| c.with_stuck_timeout_frames(1000))
        .and_then(|c| c.with_release_rate(8))
    {
        Ok(v) => v,
        Err(_) => loop {},
    };
    let mut engine = match MidiRingBufferPolicyEngine::new(cfg) {
        Ok(v) => v,
        Err(_) => loop {},
    };
    let p = ProducerId(1);
    must_enqueue(&mut engine, p, SampleFrame(100), mk_note_on(0, 60, 100));
    must_enqueue(&mut engine, p, SampleFrame(150), mk_cc(2, 64, 127));
    assert_eq!(engine.stuck_guard.active_note_count(), 1);
    assert_eq!(engine.stuck_guard.sustained_channel_count(), 1);

    let stale_plan = match engine.build_stale_note_release_plan(SampleFrame(1200)) {
        Ok(v) => v,
        Err(_) => loop {},
    };
    assert_eq!(stale_plan.severity, GuardSeverity::Warning);
    assert_eq!(stale_plan.events.len(), 1);
    assert!(stale_plan.events[0].is_synthetic);
    assert_eq!(stale_plan.events[0].payload, mk_note_off(0, 60));

    must_enqueue(&mut engine, p, SampleFrame(1300), mk_note_on(1, 64, 90));
    let panic_plan = match engine.trigger_emergency_panic(SampleFrame(1400)) {
        Ok(v) => v,
        Err(_) => loop {},
    };
    assert_eq!(panic_plan.severity, GuardSeverity::EmergencyPanic);
    assert!(panic_plan.affected_channels.contains(&1));
    assert!(panic_plan.affected_channels.contains(&2));
    assert_eq!(panic_plan.events.len(), 4);
    assert_eq!(engine.stuck_guard.active_note_count(), 0);
    assert_eq!(engine.stuck_guard.sustained_channel_count(), 0);
}

#[test]
fn test_active_sensing_suppressed_and_clock_decimated() {
    let mut engine = mk_engine_spsc(16);
    let p = ProducerId(1);
    for i in 0..12_u64 {
        must_enqueue(
            &mut engine,
            p,
            SampleFrame(i * 10),
            mk_note_on(0, (36 + i) as u8, 80),
        );
    }
    assert!(engine.ladder.current.rank() >= WatermarkLevel::High.rank());

    let sensing = must_enqueue(
        &mut engine,
        p,
        SampleFrame(200),
        MidiMessagePayload::ActiveSensing,
    );
    assert_eq!(
        sensing.action,
        BackpressureAction::DropByPriority {
            reason: DropReason::ActiveSensingSuppressed
        }
    );

    let clock1 = must_enqueue(
        &mut engine,
        p,
        SampleFrame(210),
        MidiMessagePayload::TimingClock,
    );
    assert_eq!(
        clock1.action,
        BackpressureAction::DropByPriority {
            reason: DropReason::ClockDecimated
        }
    );

    let clock2 = must_enqueue(
        &mut engine,
        p,
        SampleFrame(220),
        MidiMessagePayload::TimingClock,
    );
    assert_eq!(clock2.action, BackpressureAction::AcceptDirect);
}

#[test]
fn test_recovery_epoch_and_bounded_audit_report() {
    let cfg = match WatermarkLadderConfig::default_spsc(16).and_then(|c| c.with_audit_capacity(4)) {
        Ok(v) => v,
        Err(_) => loop {},
    };
    let mut engine = match MidiRingBufferPolicyEngine::new(cfg) {
        Ok(v) => v,
        Err(_) => loop {},
    };
    let p = ProducerId(1);
    for i in 0..8_u64 {
        must_enqueue(
            &mut engine,
            p,
            SampleFrame(i * 5),
            mk_note_on(0, (50 + i) as u8, 95),
        );
    }
    assert_eq!(engine.audit_log.entries.len(), 4);

    let report = engine.audit_report();
    assert_eq!(report.drop_rate_bp, 0);
    assert_eq!(report.keep_alive_preservation_bp, 10000);
    assert_eq!(report.health_score, 100);
    assert!(!report.diagnostics.is_empty());

    let next_epoch = match engine.recover_with_new_epoch(SampleFrame(500)) {
        Ok(v) => v,
        Err(_) => loop {},
    };
    assert_eq!(next_epoch, QueueEpoch(2));
    assert_eq!(engine.snapshot().occupancy, 0);
    assert_eq!(engine.snapshot().watermark_level, WatermarkLevel::Normal);
    assert_eq!(
        engine.try_enqueue(p, SampleFrame(400), mk_note_on(0, 60, 100)),
        Err(MidiRingBufferError::FrameRegression {
            previous: 500,
            current: 400
        })
    );
    assert_eq!(engine.try_dequeue(), Err(MidiRingBufferError::EmptyQueue));
}

#[test]
fn test_advance_block_refills_sysex_budget() {
    let mut engine = mk_engine_spsc(16);
    assert!(engine.sysex_limiter.try_consume_chunk(1, 64, false).is_ok());
    assert!(engine.sysex_limiter.bytes_remaining < 256);
    assert!(engine.advance_block(SampleFrame(128)).is_ok());
    assert_eq!(engine.sysex_limiter.bytes_remaining, 256);
}
