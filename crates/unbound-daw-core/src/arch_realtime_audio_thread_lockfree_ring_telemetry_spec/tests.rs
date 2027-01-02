use super::*;

fn sample_geometry(capacity: usize) -> BufferGeometry {
    BufferGeometry::new(capacity, 64, 64, true).unwrap_or(BufferGeometry {
        capacity_slots: 16,
        slot_bytes: 64,
        cache_line_bytes: 64,
        pad_head_tail: true,
    })
}

fn sample_channel_spec(raw_id: u64, capacity: usize, policy: OverflowPolicy) -> RingChannelSpec {
    RingChannelSpec {
        id: RingChannelId::new(raw_id).unwrap_or(RingChannelId(1)),
        name: format!("音频遥测通道-{raw_id}"),
        producer: ProducerDomain::AudioCallback,
        consumer: ConsumerDomain::TelemetryAggregator,
        direction: ChannelDirection::SpscAudioToDiag,
        geometry: sample_geometry(capacity),
        watermarks: WatermarkThresholds::default_balanced(),
        ordering: MemoryOrderingContract::AcquireReleaseSpsc,
        safety_class: RealtimeSafetyClass::HardWaitFree,
        overflow_policy: policy,
        base_priority: TelemetryPriority::MeteringPeak,
        enforce_checksum: true,
        require_monotonic_seq: true,
    }
}

fn make_event(
    event_id: u64,
    seq: u64,
    channel_id: u64,
    epoch: u64,
    priority: TelemetryPriority,
    payload: TelemetryPayload,
    duration_ns: u64,
) -> TelemetryEvent {
    TelemetryEvent {
        event_id,
        sequence: seq,
        channel_id: RingChannelId(channel_id),
        epoch,
        frame_pos: seq.saturating_mul(256),
        timestamp_ns: seq.saturating_mul(5_000_000),
        callback_duration_ns: duration_ns,
        priority,
        payload,
        checksum: 0,
    }
    .seal()
}

fn make_quiet_sample(channel_id: u64, ts_ns: u64) -> XRunSample {
    XRunSample {
        channel_id: RingChannelId(channel_id),
        epoch: 1,
        frame_pos: 256,
        timestamp_ns: ts_ns,
        callback_duration_ns: 1_200_000,
        arrival_jitter_ns: 50_000,
        underrun_frames: 0,
        overrun_frames: 0,
        lock_contention: false,
        page_fault_suspected: false,
        irq_spike_ns: 40_000,
        plugin_peak_ns: 800_000,
        disk_wait_ns: 100_000,
        denormal_detected: false,
        thermal_throttle_suspected: false,
        sample_rate_drift_ppm: 10,
    }
}

#[test]
fn test_channel_id_validation() {
    assert!(matches!(
        RingChannelId::new(0),
        Err(TelemetrySpecError::InvalidChannelId(0))
    ));
    assert_eq!(RingChannelId::new(42).map(|v| v.get()), Ok(42));
}

#[test]
fn test_buffer_geometry_validation_and_footprint() {
    assert!(BufferGeometry::new(15, 64, 64, true).is_err());
    assert!(BufferGeometry::new(24, 64, 64, true).is_err());
    assert!(BufferGeometry::new(32, 62, 64, true).is_err());
    assert!(BufferGeometry::new(32, 64, 96, true).is_err());
    if let Ok(geom) = BufferGeometry::new(64, 128, 64, true) {
        assert_eq!(geom.index_mask(), 63);
        assert_eq!(geom.data_bytes(), 8_192);
        assert_eq!(geom.control_header_bytes(), 192);
        assert_eq!(geom.total_footprint_bytes(), 8_384);
    } else {
        assert!(false, "几何规格校验失败");
    }
}

#[test]
fn test_watermarks_classification() {
    assert!(WatermarkThresholds::new(5_000, 4_000, 7_000, 9_000).is_err());
    assert!(WatermarkThresholds::new(1_000, 3_000, 6_000, 10_001).is_err());
    let wm = WatermarkThresholds::default_balanced();
    assert_eq!(wm.classify(1_000), WatermarkLevel::Low);
    assert_eq!(wm.classify(3_000), WatermarkLevel::Nominal);
    assert_eq!(wm.classify(5_500), WatermarkLevel::Elevated);
    assert_eq!(wm.classify(8_000), WatermarkLevel::High);
    assert_eq!(wm.classify(9_500), WatermarkLevel::Critical);
}

#[test]
fn test_timing_budget_calculations_and_errors() {
    assert!(TimingBudgetSpec::new(4_000, 256, 6_000, 8_000, 200_000).is_err());
    assert!(TimingBudgetSpec::new(48_000, 8, 6_000, 8_000, 200_000).is_err());
    assert!(TimingBudgetSpec::new(48_000, 256, 8_500, 8_000, 200_000).is_err());
    assert!(TimingBudgetSpec::new(48_000, 256, 6_000, 8_000, 9_000_000).is_err());
    let budget = TimingBudgetSpec::default_studio_48k_256();
    assert!(budget.validate().is_ok());
    assert_eq!(budget.callback_period_ns(), 5_333_333);
    assert!(budget.soft_budget_ns() < budget.hard_budget_ns());
    assert!(budget.hard_budget_ns() < budget.callback_period_ns());
}

#[test]
fn test_backpressure_policy_validation() {
    let mut policy = BackpressurePolicy::default_safe();
    assert!(policy.validate().is_ok());
    policy.soft_exit_bps = policy.soft_enter_bps;
    assert!(policy.validate().is_err());
    let mut policy2 = BackpressurePolicy::default_safe();
    policy2.min_hold_cycles = 0;
    assert!(policy2.validate().is_err());
    let mut policy3 = BackpressurePolicy::default_safe();
    policy3.emergency_consecutive_overruns = 0;
    assert!(policy3.validate().is_err());
}

#[test]
fn test_ring_channel_spec_audio_path_guards() {
    let mut spec = sample_channel_spec(1, 32, OverflowPolicy::OverwriteOldest);
    assert!(spec.validate().is_ok());
    spec.safety_class = RealtimeSafetyClass::BackgroundOnly;
    assert!(spec.validate().is_err());
    spec.safety_class = RealtimeSafetyClass::HardWaitFree;
    spec.ordering = MemoryOrderingContract::RelaxedTelemetryOnly;
    assert!(spec.validate().is_err());
    spec.ordering = MemoryOrderingContract::AcquireReleaseSpsc;
    spec.name = String::from("   ");
    assert!(matches!(
        spec.validate(),
        Err(TelemetrySpecError::EmptyChannelName)
    ));
}

#[test]
fn test_telemetry_payload_validation_and_checksum() {
    assert!(
        TelemetryPayload::PeakMeter {
            channel_index: 0,
            peak_millidb: 50_000,
            clipped: true
        }
        .validate()
        .is_err()
    );
    assert!(
        TelemetryPayload::RmsMeter {
            channel_index: 0,
            rms_millidb: -18_000,
            window_frames: 0
        }
        .validate()
        .is_err()
    );
    assert!(
        TelemetryPayload::CallbackTiming {
            duration_ns: 100,
            budget_ns: 0,
            jitter_ns: 5
        }
        .validate()
        .is_err()
    );

    let mut ev = make_event(
        10,
        1,
        1,
        1,
        TelemetryPriority::MeteringPeak,
        TelemetryPayload::PeakMeter {
            channel_index: 0,
            peak_millidb: -3_500,
            clipped: false,
        },
        450_000,
    );
    assert!(ev.verify_checksum());
    ev.frame_pos = 999;
    assert!(!ev.verify_checksum());
}

#[test]
fn test_latency_histogram_percentiles() {
    let mut hist = LatencyHistogram::new();
    assert_eq!(hist.sample_count(), 0);
    assert_eq!(hist.min_ns(), 0);
    assert_eq!(hist.percentile_ns(9_500), 0);

    for _ in 0..80 {
        hist.record(40_000);
    }
    for _ in 0..15 {
        hist.record(400_000);
    }
    for _ in 0..5 {
        hist.record(8_000_000);
    }
    assert_eq!(hist.sample_count(), 100);
    assert_eq!(hist.min_ns(), 40_000);
    assert_eq!(hist.max_ns(), 8_000_000);
    assert!(hist.mean_ns() > 40_000);
    assert_eq!(hist.percentile_ns(5_000), 50_000);
    assert_eq!(hist.percentile_ns(9_500), 500_000);
    assert_eq!(hist.percentile_ns(9_900), 10_000_000);
    hist.reset();
    assert_eq!(hist.sample_count(), 0);
}

#[test]
fn test_ring_model_push_pop_and_underrun() {
    let Ok(mut ring) =
        LockFreeRingModel::new(sample_channel_spec(1, 16, OverflowPolicy::DropNewest))
    else {
        assert!(false, "初始化失败");
        return;
    };
    assert!(ring.pop().is_none());
    let snap_empty = ring.snapshot();
    assert_eq!(snap_empty.total_underruns, 1);
    assert_eq!(
        snap_empty
            .drops_by_reason
            .get(&DropReason::RingEmptyUnderrun)
            .copied(),
        Some(1)
    );

    let ev = make_event(
        1,
        1,
        1,
        1,
        TelemetryPriority::StateTransition,
        TelemetryPayload::Heartbeat { alive_cycles: 1 },
        100_000,
    );
    let outcome = ring.push(ev, TelemetryPriority::DiagnosticVerbose, false);
    assert!(matches!(
        outcome,
        Ok(PushOutcome::Accepted { used_slots: 1, .. })
    ));
    assert!(ring.pop().is_some());
    assert_eq!(ring.snapshot().total_popped, 1);
}

#[test]
fn test_ring_model_overflow_overwrite_and_drop_newest() {
    let Ok(mut ring_ow) =
        LockFreeRingModel::new(sample_channel_spec(2, 16, OverflowPolicy::OverwriteOldest))
    else {
        assert!(false, "初始化失败");
        return;
    };
    for seq in 1..=16_u64 {
        let ev = make_event(
            seq,
            seq,
            2,
            1,
            TelemetryPriority::XRunEvent,
            TelemetryPayload::Heartbeat { alive_cycles: seq },
            200_000,
        );
        assert!(
            ring_ow
                .push(ev, TelemetryPriority::DiagnosticVerbose, false)
                .is_ok()
        );
    }
    let extra = make_event(
        17,
        17,
        2,
        1,
        TelemetryPriority::XRunEvent,
        TelemetryPayload::Heartbeat { alive_cycles: 17 },
        200_000,
    );
    assert!(matches!(
        ring_ow.push(extra, TelemetryPriority::DiagnosticVerbose, false),
        Ok(PushOutcome::OverwroteOldest {
            dropped_event_id: 1
        })
    ));
    assert_eq!(ring_ow.snapshot().total_overwritten, 1);

    let Ok(mut ring_dn) =
        LockFreeRingModel::new(sample_channel_spec(3, 16, OverflowPolicy::DropNewest))
    else {
        assert!(false, "初始化失败");
        return;
    };
    for seq in 1..=16_u64 {
        let ev = make_event(
            seq,
            seq,
            3,
            1,
            TelemetryPriority::XRunEvent,
            TelemetryPayload::Heartbeat { alive_cycles: seq },
            200_000,
        );
        assert!(
            ring_dn
                .push(ev, TelemetryPriority::DiagnosticVerbose, false)
                .is_ok()
        );
    }
    let extra_dn = make_event(
        17,
        17,
        3,
        1,
        TelemetryPriority::XRunEvent,
        TelemetryPayload::Heartbeat { alive_cycles: 17 },
        200_000,
    );
    assert!(matches!(
        ring_dn.push(extra_dn, TelemetryPriority::DiagnosticVerbose, false),
        Ok(PushOutcome::DroppedNewest {
            reason: DropReason::RingFullDropNewest
        })
    ));
}

#[test]
fn test_ring_model_sequence_gap_regression_and_coalesce() {
    let Ok(mut ring) =
        LockFreeRingModel::new(sample_channel_spec(4, 16, OverflowPolicy::DropNewest))
    else {
        assert!(false, "初始化失败");
        return;
    };
    let e1 = make_event(
        1,
        1,
        4,
        1,
        TelemetryPriority::MeteringPeak,
        TelemetryPayload::PeakMeter {
            channel_index: 0,
            peak_millidb: -6_000,
            clipped: false,
        },
        100_000,
    );
    assert!(
        ring.push(e1, TelemetryPriority::DiagnosticVerbose, true)
            .is_ok()
    );

    let e2 = make_event(
        2,
        4,
        4,
        1,
        TelemetryPriority::MeteringPeak,
        TelemetryPayload::PeakMeter {
            channel_index: 0,
            peak_millidb: -2_000,
            clipped: false,
        },
        100_000,
    );
    assert!(matches!(
        ring.push(e2, TelemetryPriority::DiagnosticVerbose, true),
        Ok(PushOutcome::CoalescedLatest)
    ));
    assert_eq!(ring.snapshot().sequence_gaps, 2);

    let reg = make_event(
        3,
        3,
        4,
        1,
        TelemetryPriority::MeteringPeak,
        TelemetryPayload::Heartbeat { alive_cycles: 3 },
        100_000,
    );
    assert!(matches!(
        ring.push(reg, TelemetryPriority::DiagnosticVerbose, false),
        Err(TelemetrySpecError::SequenceRegression(4, 4, 3))
    ));

    let low = make_event(
        4,
        5,
        4,
        1,
        TelemetryPriority::DiagnosticVerbose,
        TelemetryPayload::Heartbeat { alive_cycles: 5 },
        100_000,
    );
    assert!(matches!(
        ring.push(low, TelemetryPriority::StateTransition, false),
        Ok(PushOutcome::DroppedNewest {
            reason: DropReason::PolicyLowPriorityDrop
        })
    ));
}

#[test]
fn test_ring_model_epoch_and_drain_errors() {
    let Ok(mut ring) =
        LockFreeRingModel::new(sample_channel_spec(5, 16, OverflowPolicy::RejectWithCode))
    else {
        assert!(false, "初始化失败");
        return;
    };
    let e1 = make_event(
        1,
        1,
        5,
        1,
        TelemetryPriority::StateTransition,
        TelemetryPayload::Heartbeat { alive_cycles: 1 },
        100_000,
    );
    assert!(
        ring.push(e1, TelemetryPriority::DiagnosticVerbose, false)
            .is_ok()
    );
    assert!(matches!(
        ring.drain_up_to(0),
        Err(TelemetrySpecError::DrainLimitInvalid(0))
    ));
    assert_eq!(ring.advance_epoch(2), Ok(1));
    assert!(matches!(
        ring.advance_epoch(1),
        Err(TelemetrySpecError::EpochRegression(5, 2, 1))
    ));
    let old_ev = make_event(
        2,
        1,
        5,
        1,
        TelemetryPriority::StateTransition,
        TelemetryPayload::Heartbeat { alive_cycles: 2 },
        100_000,
    );
    assert!(matches!(
        ring.push(old_ev, TelemetryPriority::DiagnosticVerbose, false),
        Err(TelemetrySpecError::EpochRegression(5, 2, 1))
    ));
}

#[test]
fn test_xrun_attributor_scoring_and_window_summary() {
    let Ok(mut attr) = XRunAttributor::new(TimingBudgetSpec::default_studio_48k_256(), 50_000_000)
    else {
        assert!(false, "初始化归因器失败");
        return;
    };
    assert!(
        attr.analyze_sample(&make_quiet_sample(1, 10_000_000))
            .is_none()
    );

    let mut lock_sample = make_quiet_sample(1, 100_000_000);
    lock_sample.lock_contention = true;
    lock_sample.overrun_frames = 512;
    lock_sample.callback_duration_ns = 7_000_000;
    lock_sample.plugin_peak_ns = 4_900_000;
    if let Some(r) = attr.analyze_sample(&lock_sample) {
        assert_eq!(r.primary_kind, XRunKind::LockContentionDetected);
        assert_eq!(r.confidence, AttributionConfidence::Verified);
        assert_eq!(r.severity, XRunSeverity::Fatal);
        assert!(r.secondary_kinds.contains(&XRunKind::BufferOverrun));
        assert!(
            r.recommended_actions
                .contains(&RecoveryAction::IsolateChannel)
        );
    } else {
        assert!(false, "应生成 XRun 归因记录");
    }

    let mut plugin_sample = make_quiet_sample(1, 120_000_000);
    plugin_sample.plugin_peak_ns = 5_000_000;
    assert!(attr.analyze_sample(&plugin_sample).is_some());

    let summary = attr.summarize_window(130_000_000);
    assert_eq!(summary.total_xruns, 2);
    assert_eq!(summary.total_dropped_frames, 512);
    assert_eq!(summary.highest_severity, Some(XRunSeverity::Fatal));
    assert!(summary.dominant_kind.is_some());
}

#[test]
fn test_backpressure_controller_escalation_and_hysteresis_recovery() {
    let Ok(mut ctrl) = BackpressureController::new(BackpressurePolicy::default_safe()) else {
        assert!(false, "初始化背压控制器失败");
        return;
    };
    let d1 = ctrl.evaluate(&BackpressureInput {
        max_fill_bps: 6_500,
        critical_channels: 0,
        recent_drop_rate_bps: 0,
        consecutive_overruns: 0,
        has_critical_xrun: false,
    });
    assert_eq!(d1.mode, BackpressureMode::CoalesceUpdates);
    assert!(d1.transitioned && d1.coalesce_metering);

    let hold = ctrl.evaluate(&BackpressureInput {
        max_fill_bps: 2_000,
        critical_channels: 0,
        recent_drop_rate_bps: 0,
        consecutive_overruns: 0,
        has_critical_xrun: false,
    });
    assert_eq!(hold.mode, BackpressureMode::CoalesceUpdates);
    let _ = ctrl.evaluate(&BackpressureInput {
        max_fill_bps: 2_000,
        critical_channels: 0,
        recent_drop_rate_bps: 0,
        consecutive_overruns: 0,
        has_critical_xrun: false,
    });
    let recover = ctrl.evaluate(&BackpressureInput {
        max_fill_bps: 2_000,
        critical_channels: 0,
        recent_drop_rate_bps: 0,
        consecutive_overruns: 0,
        has_critical_xrun: false,
    });
    assert_eq!(recover.mode, BackpressureMode::SoftThrottle);

    let emergency = ctrl.evaluate(&BackpressureInput {
        max_fill_bps: 9_500,
        critical_channels: 1,
        recent_drop_rate_bps: 3_000,
        consecutive_overruns: 5,
        has_critical_xrun: true,
    });
    assert_eq!(emergency.mode, BackpressureMode::EmergencyFreeze);
    assert_eq!(
        emergency.min_allowed_priority,
        TelemetryPriority::CriticalAudioPath
    );
    assert!(emergency.actions.contains(&RecoveryAction::IsolateChannel));
}

#[test]
fn test_telemetry_hub_end_to_end_and_digest_determinism() {
    let Ok(mut hub) = RealtimeTelemetryHub::new(TelemetryBusSpec::default_studio()) else {
        assert!(false, "初始化总线失败");
        return;
    };
    let c1 = RingChannelId(1);
    assert!(
        hub.register_channel(sample_channel_spec(1, 32, OverflowPolicy::OverwriteOldest))
            .is_ok()
    );
    assert!(matches!(
        hub.register_channel(sample_channel_spec(1, 32, OverflowPolicy::OverwriteOldest)),
        Err(TelemetrySpecError::ChannelAlreadyExists(1))
    ));

    let ev = make_event(
        1,
        1,
        1,
        1,
        TelemetryPriority::XRunEvent,
        TelemetryPayload::XRunMarker {
            kind: XRunKind::BufferUnderrun,
            dropped_frames: 128,
            overrun_ns: 6_000_000,
        },
        6_000_000,
    );
    assert!(hub.publish_event(ev).is_ok());
    assert_eq!(hub.drain_channel(c1, 8).map(|v| v.len()), Ok(1));

    let mut sample = make_quiet_sample(1, 20_000_000);
    sample.underrun_frames = 256;
    assert!(hub.record_callback_sample(&sample).is_some());
    assert!(hub.evaluate_backpressure(25_000_000).ui_decimation_factor >= 1);

    let report = hub.build_health_report(25_000_000);
    assert_eq!(report.total_channels, 1);
    assert_eq!(report.xrun_summary.total_xruns, 1);
    assert_eq!(hub.export_audit_digest(), hub.export_audit_digest());

    assert!(hub.isolate_channel(c1).is_ok());
    let blocked = make_event(
        2,
        2,
        1,
        1,
        TelemetryPriority::CriticalAudioPath,
        TelemetryPayload::Heartbeat { alive_cycles: 2 },
        100_000,
    );
    assert!(matches!(
        hub.publish_event(blocked),
        Err(TelemetrySpecError::ChannelIsolated(1))
    ));
    assert!(hub.restore_channel(c1).is_ok());
    assert!(hub.advance_all_epochs(2).is_ok());
    assert!(hub.unregister_channel(c1).is_ok());
}
