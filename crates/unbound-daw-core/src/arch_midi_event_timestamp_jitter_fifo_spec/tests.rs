use super::*;

fn default_test_config() -> MidiPipelineSpecConfig {
    let mut cfg = MidiPipelineSpecConfig::default();
    cfg.clock.sample_rate_hz = 48_000;
    cfg.clock.block_size_frames = 480;
    cfg.clock.nominal_jitter_guard_ns = 0;
    cfg.clock.regression_window_len = 16;
    cfg.clock.smoothing_alpha = 1.0;
    cfg
}

fn pkt(port_id: u16, channel: u8, hw_ns: u64, seq: u64, kind: MidiMessageKind) -> RawMidiPacket {
    RawMidiPacket {
        port_id,
        channel,
        hw_timestamp_ns: hw_ns,
        arrival_seq: seq,
        kind,
    }
}

fn seed_linear_anchors(
    engine: &mut MidiTimestampJitterFifoEngine,
    base_ns: i64,
    start_frame: u64,
    count: usize,
    drift_ppm: f64,
) {
    let block = engine.config().clock.block_size_frames;
    let sr = f64::from(engine.config().clock.sample_rate_hz);
    let slope = (sr / 1_000_000_000.0) * (1.0 + drift_ppm / 1_000_000.0);
    for i in 0..count {
        let frame = start_frame + (i as u64) * u64::from(block);
        let ns = base_ns + (((frame - start_frame) as f64) / slope).round() as i64;
        assert!(engine.on_audio_block_anchor(ns, frame).is_ok());
    }
}

fn assert_err_code<T>(res: Result<T, MidiJitterSpecError>, want: ErrorCode) {
    match res {
        Ok(_) => assert!(false),
        Err(e) => {
            assert_eq!(e.code(), want);
            assert!(!e.message().is_empty());
            assert!(!format!("{}", e).is_empty());
        }
    }
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_messages() {
    let mut c = MidiPipelineSpecConfig::default();
    c.clock.sample_rate_hz = 1_000;
    assert_err_code(c.validate(), ErrorCode::InvalidSampleRate);

    c = MidiPipelineSpecConfig::default();
    c.clock.block_size_frames = 8;
    assert_err_code(c.validate(), ErrorCode::InvalidBlockSize);

    c = MidiPipelineSpecConfig::default();
    c.clock.regression_window_len = 2;
    assert_err_code(c.validate(), ErrorCode::InvalidRegressionWindow);

    c = MidiPipelineSpecConfig::default();
    c.clock.max_drift_ppm = 0.0;
    assert_err_code(c.validate(), ErrorCode::InvalidDriftBound);

    c = MidiPipelineSpecConfig::default();
    c.clock.nominal_jitter_guard_ns = -1;
    assert_err_code(c.validate(), ErrorCode::InvalidJitterGuard);

    c = MidiPipelineSpecConfig::default();
    c.clock.outlier_residual_ns = 0;
    assert_err_code(c.validate(), ErrorCode::InvalidOutlierThreshold);

    c = MidiPipelineSpecConfig::default();
    c.clock.smoothing_alpha = 1.5;
    assert_err_code(c.validate(), ErrorCode::InvalidSmoothingAlpha);

    c = MidiPipelineSpecConfig::default();
    c.fifo.capacity = 2;
    assert_err_code(c.validate(), ErrorCode::InvalidFifoCapacity);

    c = MidiPipelineSpecConfig::default();
    c.fifo.high_watermark_ratio_pct = 20;
    assert_err_code(c.validate(), ErrorCode::InvalidWatermarkRatio);

    c = MidiPipelineSpecConfig::default();
    c.clamp.max_early_horizon_frames = 10;
    assert_err_code(c.validate(), ErrorCode::InvalidClampHorizon);
}

#[test]
fn midi_packet_validation_and_canonicalization() {
    let n_on = MidiMessageKind::NoteOn {
        note: 60,
        velocity: 100,
    };
    assert_err_code(
        pkt(0, 16, 1_000, 1, n_on).validate(),
        ErrorCode::InvalidMidiChannel,
    );
    assert_err_code(
        pkt(
            0,
            0,
            1_000,
            2,
            MidiMessageKind::PitchBend {
                value_14bit: 20_000,
            },
        )
        .validate(),
        ErrorCode::InvalidPitchBendValue,
    );
    assert_err_code(
        pkt(
            0,
            0,
            1_000,
            3,
            MidiMessageKind::PolyAftertouch {
                note: 128,
                pressure: 64,
            },
        )
        .validate(),
        ErrorCode::InvalidMidiDataByte,
    );

    let zero_vel = MidiMessageKind::NoteOn {
        note: 64,
        velocity: 0,
    };
    assert_eq!(
        zero_vel.canonicalize(),
        MidiMessageKind::NoteOff {
            note: 64,
            velocity: 0
        }
    );
    assert_eq!(zero_vel.drop_criticality(), DropCriticality::CriticalState);

    let msb = MidiMessageKind::ControlChange {
        controller: 0,
        value: 5,
    };
    assert_eq!(
        msb.canonicalize(),
        MidiMessageKind::BankSelectMsb { value: 5 }
    );
    assert_eq!(msb.dispatch_priority(), DispatchPriorityTier::BankSelectMsb);

    let lsb = MidiMessageKind::ControlChange {
        controller: 32,
        value: 9,
    };
    assert_eq!(
        lsb.canonicalize(),
        MidiMessageKind::BankSelectLsb { value: 9 }
    );
    assert_eq!(lsb.dispatch_priority(), DispatchPriorityTier::BankSelectLsb);

    let sustain = MidiMessageKind::ControlChange {
        controller: 64,
        value: 127,
    };
    assert_eq!(sustain.drop_criticality(), DropCriticality::CriticalState);
    assert_eq!(sustain.coalesce_key(), None);
}

#[test]
fn hardware_timestamp_calibrator_enforces_monotonicity_and_clamps_spikes() {
    let Ok(mut cal) = HardwareTimestampCalibrator::new(50_000_000) else {
        assert!(false);
        return;
    };
    let n_on = MidiMessageKind::NoteOn {
        note: 60,
        velocity: 90,
    };
    let n_off = MidiMessageKind::NoteOff {
        note: 60,
        velocity: 0,
    };
    let pc = MidiMessageKind::ProgramChange { program: 12 };

    let Ok(e1) = cal.calibrate(pkt(1, 0, 100_000_000, 1, n_on)) else {
        assert!(false);
        return;
    };
    assert_eq!(e1.correction, MonotonicCorrectionKind::InitialAnchor);
    assert_eq!(e1.calibrated_ns, 100_000_000);

    let Ok(e2) = cal.calibrate(pkt(1, 0, 95_000_000, 2, n_off)) else {
        assert!(false);
        return;
    };
    assert_eq!(e2.correction, MonotonicCorrectionKind::BackwardClamped);
    assert_eq!(e2.calibrated_ns, 100_000_000);
    assert_eq!(cal.port_backward_clamps(1), 1);

    let Ok(e3) = cal.calibrate(pkt(1, 0, 400_000_000, 3, pc)) else {
        assert!(false);
        return;
    };
    assert_eq!(e3.correction, MonotonicCorrectionKind::ForwardSpikeClamped);
    assert_eq!(e3.calibrated_ns, 150_000_000);
    assert_eq!(cal.port_forward_spike_clamps(1), 1);
    assert!(cal.tracked_port_ids().contains(&1));
}

#[test]
fn linear_regression_tracks_clock_drift_and_rejects_outliers() {
    let mut cfg = default_test_config();
    cfg.clock.max_drift_ppm = 500.0;
    cfg.clock.outlier_residual_ns = 3_000_000;
    let Ok(mut est) = ClockDomainDriftEstimator::new(cfg.clock) else {
        assert!(false);
        return;
    };

    let base_ns: i64 = 1_000_000_000;
    let true_drift_ppm = 120.0_f64;
    let true_slope = (48_000.0 / 1_000_000_000.0) * (1.0 + true_drift_ppm / 1_000_000.0);

    for i in 0..10_u64 {
        let frame = i * 480;
        let ns = base_ns + ((frame as f64) / true_slope).round() as i64;
        assert_eq!(est.observe_anchor(ns, frame), Ok(true));
    }

    let snap = est.snapshot();
    assert!((snap.drift_ppm - true_drift_ppm).abs() < 2.0);
    assert!(snap.r_squared > 0.9999);
    assert!(snap.rms_residual_frames < 0.05);

    let outlier_frame = 10 * 480;
    let outlier_ns = base_ns + ((outlier_frame as f64) / true_slope).round() as i64 + 12_000_000;
    assert_eq!(est.observe_anchor(outlier_ns, outlier_frame), Ok(false));
    assert_eq!(est.snapshot().outlier_reject_count, 1);

    let Ok(back_ns) = est.predict_system_ns(4_800) else {
        assert!(false);
        return;
    };
    let want_ns = base_ns + (4_800.0 / true_slope).round() as i64;
    assert!((back_ns - want_ns).abs() <= 5_000);
}

#[test]
fn same_sample_frame_stable_sorting_respects_bank_pc_cc_noteon_noteoff() {
    let Ok(mut engine) = MidiTimestampJitterFifoEngine::new(default_test_config()) else {
        assert!(false);
        return;
    };
    let base_ns: i64 = 10_000_000_000;
    seed_linear_anchors(&mut engine, base_ns, 0, 6, 0.0);

    let t = (base_ns + 5_000_000) as u64;
    let packets = [
        pkt(
            0,
            0,
            t,
            1,
            MidiMessageKind::NoteOff {
                note: 60,
                velocity: 0,
            },
        ),
        pkt(
            0,
            0,
            t,
            2,
            MidiMessageKind::NoteOn {
                note: 60,
                velocity: 110,
            },
        ),
        pkt(
            0,
            0,
            t,
            3,
            MidiMessageKind::ControlChange {
                controller: 7,
                value: 100,
            },
        ),
        pkt(0, 0, t, 4, MidiMessageKind::ProgramChange { program: 42 }),
        pkt(
            0,
            0,
            t,
            5,
            MidiMessageKind::ControlChange {
                controller: 32,
                value: 2,
            },
        ),
        pkt(
            0,
            0,
            t,
            6,
            MidiMessageKind::ControlChange {
                controller: 0,
                value: 1,
            },
        ),
    ];
    for p in packets {
        assert!(engine.ingest_raw_packet(p).is_ok());
    }

    let Ok(batch) = engine.dispatch_audio_block(0, 480) else {
        assert!(false);
        return;
    };
    assert_eq!(batch.events.len(), 6);
    for ev in &batch.events {
        assert_eq!(ev.frame_offset, 240);
    }
    let tiers: Vec<DispatchPriorityTier> = batch.events.iter().map(|e| e.priority).collect();
    assert_eq!(
        tiers,
        vec![
            DispatchPriorityTier::BankSelectMsb,
            DispatchPriorityTier::BankSelectLsb,
            DispatchPriorityTier::ProgramChange,
            DispatchPriorityTier::ControlChange,
            DispatchPriorityTier::NoteOn,
            DispatchPriorityTier::NoteOff,
        ]
    );
    assert_eq!(batch.frame_histogram.get(&240), Some(&6));
}

#[test]
fn late_and_early_clamping_drop_and_future_block_deferral() {
    let mut cfg = default_test_config();
    cfg.clamp.late_strategy = LateEventStrategy::StretchIntoEarlyWindow;
    cfg.clamp.stretch_window_frames = 4;
    cfg.clamp.early_strategy = EarlyEventStrategy::DeferToFutureBlock;
    let Ok(mut engine) = MidiTimestampJitterFifoEngine::new(cfg) else {
        assert!(false);
        return;
    };

    let base_ns: i64 = 5_000_000_000;
    seed_linear_anchors(&mut engine, base_ns, 1_000, 5, 0.0);
    let n1 = MidiMessageKind::NoteOn {
        note: 60,
        velocity: 100,
    };
    let n2 = MidiMessageKind::NoteOn {
        note: 64,
        velocity: 100,
    };
    let noff = MidiMessageKind::NoteOff {
        note: 60,
        velocity: 0,
    };

    assert!(
        engine
            .ingest_raw_packet(pkt(0, 0, (base_ns - 2_000_000) as u64, 1, n1))
            .is_ok()
    );
    assert!(
        engine
            .ingest_raw_packet(pkt(0, 0, (base_ns - 1_000_000) as u64, 2, n2))
            .is_ok()
    );
    assert!(
        engine
            .ingest_raw_packet(pkt(0, 0, (base_ns + 12_000_000) as u64, 3, noff))
            .is_ok()
    );

    let Ok(b1) = engine.dispatch_audio_block(1_000, 480) else {
        assert!(false);
        return;
    };
    assert_eq!(b1.events.len(), 2);
    assert_eq!(b1.events[0].frame_offset, 0);
    assert_eq!(b1.events[1].frame_offset, 1);
    assert_eq!(b1.clamped_in_block, 2);
    assert_eq!(b1.deferred_remaining, 1);

    let Ok(b2) = engine.dispatch_audio_block(1_480, 480) else {
        assert!(false);
        return;
    };
    assert_eq!(b2.events.len(), 1);
    assert_eq!(b2.events[0].frame_offset, 96);
    assert_eq!(b2.deferred_remaining, 0);

    let mut drop_cfg = default_test_config();
    drop_cfg.clamp.late_strategy = LateEventStrategy::DropIfBeyondThreshold;
    drop_cfg.clamp.max_late_frames = 100;
    drop_cfg.clamp.early_strategy = EarlyEventStrategy::DropIfBeyondHorizon;
    drop_cfg.clamp.max_early_horizon_frames = 600;
    let Ok(mut drop_engine) = MidiTimestampJitterFifoEngine::new(drop_cfg) else {
        assert!(false);
        return;
    };
    seed_linear_anchors(&mut drop_engine, base_ns, 2_000, 4, 0.0);
    let clk = MidiMessageKind::RealtimeClock;
    assert!(
        drop_engine
            .ingest_raw_packet(pkt(0, 0, (base_ns - 50_000_000) as u64, 1, clk))
            .is_ok()
    );
    assert!(
        drop_engine
            .ingest_raw_packet(pkt(0, 0, (base_ns + 50_000_000) as u64, 2, clk))
            .is_ok()
    );
    let Ok(db) = drop_engine.dispatch_audio_block(2_000, 480) else {
        assert!(false);
        return;
    };
    assert_eq!(db.events.len(), 0);
    assert_eq!(db.dropped_in_block, 2);
}

#[test]
fn fifo_overflow_protects_critical_note_off_and_coalesces_continuous_cc() {
    let policy = FifoOverflowPolicy {
        capacity: 4,
        high_watermark_ratio_pct: 75,
        drop_strategy: OverflowDropStrategy::CoalesceContinuousControllers,
        coalesce_cc_and_pitch_bend: true,
    };
    let Ok(mut fifo) = TieredMidiRingFifo::new(policy) else {
        assert!(false);
        return;
    };
    let make_q = |seq: u64, kind: MidiMessageKind, frame: f64| QueuedMidiEvent {
        calibrated: CalibratedMidiEvent {
            port_id: 0,
            channel: 0,
            raw_hw_timestamp_ns: seq * 1_000,
            calibrated_ns: (seq * 1_000) as i64,
            arrival_seq: seq,
            correction: MonotonicCorrectionKind::CleanAdvance,
            kind,
        },
        predicted_frame: frame,
        criticality: kind.drop_criticality(),
        priority: kind.dispatch_priority(),
    };

    let cc1 = MidiMessageKind::ControlChange {
        controller: 1,
        value: 10,
    };
    let cc2 = MidiMessageKind::ControlChange {
        controller: 1,
        value: 80,
    };
    let pb = MidiMessageKind::PitchBend { value_14bit: 8192 };
    let n_on = MidiMessageKind::NoteOn {
        note: 60,
        velocity: 100,
    };
    let pc = MidiMessageKind::ProgramChange { program: 7 };
    let n_off = MidiMessageKind::NoteOff {
        note: 60,
        velocity: 0,
    };

    assert_eq!(fifo.enqueue(make_q(1, cc1, 10.0)), EnqueueOutcome::Enqueued);
    assert_eq!(
        fifo.enqueue(make_q(2, cc2, 10.5)),
        EnqueueOutcome::CoalescedInPlace
    );
    assert_eq!(fifo.len(), 1);
    assert_eq!(fifo.enqueue(make_q(3, pb, 20.0)), EnqueueOutcome::Enqueued);
    assert_eq!(
        fifo.enqueue(make_q(4, n_on, 30.0)),
        EnqueueOutcome::Enqueued
    );
    assert_eq!(fifo.enqueue(make_q(5, pc, 40.0)), EnqueueOutcome::Enqueued);

    let outcome = fifo.enqueue(make_q(6, n_off, 50.0));
    assert_eq!(
        outcome,
        EnqueueOutcome::EvictedLowerPriority {
            evicted_seq: 1,
            evicted_criticality: DropCriticality::ContinuousExpression,
        }
    );
    assert_eq!(fifo.telemetry().evicted_queued_total, 1);
    assert_eq!(fifo.telemetry().coalesced_total, 1);
    assert!(fifo.telemetry().high_watermark_hits >= 2);
}

#[test]
fn multi_block_simulation_errors_and_invariant_audit() {
    let Ok(mut engine) = MidiTimestampJitterFifoEngine::new(default_test_config()) else {
        assert!(false);
        return;
    };
    assert_err_code(
        engine.ingest_raw_packet(pkt(0, 0, 1_000, 1, MidiMessageKind::SystemReset)),
        ErrorCode::InsufficientClockAnchors,
    );

    let base_ns: i64 = 2_000_000_000;
    let block_ns = engine.config().clock.block_duration_ns();
    assert_eq!(block_ns, 10_000_000);

    let ts = [
        base_ns,
        base_ns + block_ns,
        base_ns + 2 * block_ns,
        base_ns + 3 * block_ns,
    ];
    for (idx, &anchor_ns) in ts.iter().enumerate() {
        let frame = (idx as u64) * 480;
        assert_eq!(engine.on_audio_block_anchor(anchor_ns, frame), Ok(true));
        let Ok(batch) = engine.dispatch_audio_block(frame, 480) else {
            assert!(false);
            return;
        };
        assert_eq!(batch.events.len(), 0);
    }
    assert_eq!(engine.health_snapshot().pending_fifo_len, 0);

    assert_err_code(
        engine.dispatch_audio_block(1_920, 256),
        ErrorCode::BlockSizeMismatch,
    );
    assert_err_code(
        engine.dispatch_audio_block(960, 480),
        ErrorCode::NonMonotonicAudioBlock,
    );

    let audit = engine.audit_invariants();
    assert!(audit.all_checks_passed);
    assert!(audit.summary_zh.contains("全部不变量通过"));
    assert_eq!(engine.total_ingested_packets(), 0);
    assert_eq!(engine.total_dispatched_events(), 0);
    assert_eq!(engine.calibrator().tracked_port_ids().len(), 1);
    assert!(engine.drift_estimator().snapshot().total_anchors_accepted >= 4);
}
