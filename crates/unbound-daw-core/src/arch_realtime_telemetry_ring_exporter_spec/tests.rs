use super::{
    AlertLevel, AlertReason, AlertStateMachine, AlertThresholds, AudioBudgetConfig, CallbackSample,
    CallbackTimingInput, ExporterConfig, LockFreeTelemetryRing, OverflowPolicy, PushOutcome,
    QuantileSummary, RealtimeTelemetryExporter, SlidingWindowTracker, TelemetryError,
    TelemetryEvent, TelemetryEventKind, ThrottleConfig, ThrottleController, ThrottleDecision,
    ThrottleMode, XRunKind,
};

fn build_default_exporter(
    ring_capacity: usize,
    window_size: usize,
    overflow_policy: OverflowPolicy,
    throttle: ThrottleConfig,
) -> Result<RealtimeTelemetryExporter, String> {
    let budget = AudioBudgetConfig::new(48_000, 240).map_err(|e| e.to_string())?;
    let cfg = ExporterConfig {
        budget,
        ring_capacity,
        window_size,
        overflow_policy,
        throttle,
        alert_thresholds: AlertThresholds::default_realtime(),
    };
    RealtimeTelemetryExporter::new(cfg).map_err(|e| e.to_string())
}

#[test]
fn test_budget_calculation_and_validation_errors() -> Result<(), String> {
    let budget = AudioBudgetConfig::new(48_000, 240).map_err(|e| e.to_string())?;
    assert_eq!(budget.period_budget_ns(), 5_000_000);
    assert!((budget.period_budget_us() - 5_000.0).abs() < 1e-6);
    assert_eq!(budget.compute_load_bps(2_500_000), 5_000);
    assert!((budget.compute_load_percent(2_500_000) - 50.0).abs() < 1e-6);
    assert_eq!(budget.compute_load_bps(5_000_000), 10_000);
    assert_eq!(budget.compute_load_bps(6_000_000), 12_000);

    let bad_sr = AudioBudgetConfig::new(1_000, 256);
    assert!(matches!(
        bad_sr,
        Err(TelemetryError::InvalidSampleRate {
            sample_rate_hz: 1_000
        })
    ));
    if let Err(err) = bad_sr {
        assert_eq!(err.error_code(), 7001);
        assert!(err.to_string().contains("采样率配置无效"));
    }

    let bad_buf = AudioBudgetConfig::new(48_000, 8);
    assert!(matches!(
        bad_buf,
        Err(TelemetryError::InvalidBufferFrames { buffer_frames: 8 })
    ));
    if let Err(err) = bad_buf {
        assert_eq!(err.error_code(), 7002);
        assert!(err.to_string().contains("音频缓冲帧数无效"));
    }

    let zero_budget = AudioBudgetConfig {
        sample_rate_hz: 0,
        buffer_frames: 240,
    };
    assert_eq!(zero_budget.period_budget_ns(), 0);
    assert_eq!(zero_budget.compute_load_bps(100), u32::MAX);
    assert!(TelemetryError::ZeroBudgetDuration.error_code() == 7010);
    assert!(
        TelemetryError::ZeroBudgetDuration
            .to_string()
            .contains("为零纳秒")
    );

    let bad_ring = LockFreeTelemetryRing::new(12, OverflowPolicy::DropNewest);
    assert!(matches!(
        bad_ring,
        Err(TelemetryError::InvalidRingCapacity { capacity: 12 })
    ));
    if let Err(err) = bad_ring {
        assert_eq!(err.error_code(), 7003);
        assert!(err.to_string().contains("二次幂"));
    }

    let bad_win = SlidingWindowTracker::new(2);
    assert!(matches!(
        bad_win,
        Err(TelemetryError::InvalidWindowSize { window_size: 2 })
    ));
    if let Err(err) = bad_win {
        assert_eq!(err.error_code(), 7004);
        assert!(err.to_string().contains("滑动窗口样本容量无效"));
    }

    let bad_stride = ThrottleController::new(ThrottleConfig {
        mode: ThrottleMode::Stride {
            every_n_callbacks: 0,
        },
        bypass_on_xrun: true,
        bypass_on_alert_change: true,
        summary_after_skips: 0,
    });
    assert!(matches!(
        bad_stride,
        Err(TelemetryError::InvalidThrottleConfig { .. })
    ));
    if let Err(err) = bad_stride {
        assert_eq!(err.error_code(), 7005);
        assert!(err.to_string().contains("固定步长降频间隔"));
    }

    let bad_interval = ThrottleController::new(ThrottleConfig {
        mode: ThrottleMode::MinIntervalNs { min_interval_ns: 0 },
        bypass_on_xrun: true,
        bypass_on_alert_change: true,
        summary_after_skips: 0,
    });
    assert!(matches!(
        bad_interval,
        Err(TelemetryError::InvalidThrottleConfig { .. })
    ));

    let bad_adaptive = ThrottleController::new(ThrottleConfig {
        mode: ThrottleMode::AdaptiveLoad {
            normal_stride: 4,
            elevated_load_bps: 7_000,
            elevated_stride: 8,
            critical_load_bps: 9_000,
        },
        bypass_on_xrun: true,
        bypass_on_alert_change: true,
        summary_after_skips: 0,
    });
    assert!(matches!(
        bad_adaptive,
        Err(TelemetryError::InvalidThrottleConfig { .. })
    ));

    let mut bad_thresholds = AlertThresholds::default_realtime();
    bad_thresholds.warning_load_bps = bad_thresholds.elevated_load_bps;
    let bad_sm = AlertStateMachine::new(bad_thresholds);
    assert!(matches!(
        bad_sm,
        Err(TelemetryError::InvalidAlertThresholds { .. })
    ));
    if let Err(err) = bad_sm {
        assert_eq!(err.error_code(), 7006);
        assert!(err.to_string().contains("瞬时负载阈值"));
    }

    Ok(())
}

#[test]
fn test_sliding_window_quantiles_and_xrun_classification() -> Result<(), String> {
    let budget = AudioBudgetConfig::new(48_000, 240).map_err(|e| e.to_string())?;
    let mut tracker = SlidingWindowTracker::new(100).map_err(|e| e.to_string())?;
    assert_eq!(tracker.window_capacity(), 100);
    assert_eq!(tracker.compute_quantiles(), QuantileSummary::empty());

    for idx in 1..=100u64 {
        let duration_ns = idx * 50_000;
        let reported_xrun = match idx {
            25 => XRunKind::Underrun,
            50 => XRunKind::Overrun,
            75 => XRunKind::DriverReset,
            _ => XRunKind::None,
        };
        let input = CallbackTimingInput {
            sequence_id: idx,
            timestamp_ns: idx * 5_000_000,
            duration_ns,
            jitter_ns: if idx % 2 == 0 {
                (idx as i64) * 100
            } else {
                -((idx as i64) * 150)
            },
            active_voices: 16,
            active_nodes: 8,
            reported_xrun,
        };
        let sample = CallbackSample::from_input(&budget, input).map_err(|e| e.to_string())?;
        if idx == 100 {
            assert!((sample.duration_us() - 5_000.0).abs() < 1e-6);
            assert!((sample.budget_us() - 5_000.0).abs() < 1e-6);
            assert!((sample.load_percent() - 100.0).abs() < 1e-6);
            assert!(!sample.is_over_budget());
        }
        tracker.record(sample);
    }

    assert_eq!(tracker.sample_count(), 100);
    assert_eq!(tracker.total_callbacks(), 100);
    assert_eq!(tracker.over_budget_callbacks(), 0);
    assert_eq!(tracker.max_abs_jitter_ns(), 99 * 150);

    let q = tracker.compute_quantiles();
    assert_eq!(q.sample_count, 100);
    assert_eq!(q.min_duration_ns, 50_000);
    assert_eq!(q.p50_duration_ns, 2_500_000);
    assert_eq!(q.p95_duration_ns, 4_750_000);
    assert_eq!(q.p99_duration_ns, 4_950_000);
    assert_eq!(q.max_duration_ns, 5_000_000);
    assert!((q.p50_duration_us() - 2_500.0).abs() < 1e-6);
    assert!((q.p95_duration_us() - 4_750.0).abs() < 1e-6);
    assert!((q.p99_duration_us() - 4_950.0).abs() < 1e-6);
    assert!((q.mean_duration_us() - 2_525.0).abs() < 1e-6);
    assert_eq!(q.p50_load_bps, 5_000);
    assert_eq!(q.p95_load_bps, 9_500);
    assert_eq!(q.p99_load_bps, 9_900);
    assert_eq!(q.max_load_bps, 10_000);

    let deadline_sample = CallbackSample::from_input(
        &budget,
        CallbackTimingInput {
            sequence_id: 101,
            timestamp_ns: 101 * 5_000_000,
            duration_ns: 5_500_000,
            jitter_ns: 12_000,
            active_voices: 24,
            active_nodes: 12,
            reported_xrun: XRunKind::None,
        },
    )
    .map_err(|e| e.to_string())?;
    assert_eq!(deadline_sample.xrun_kind, XRunKind::DeadlineMiss);
    assert!(deadline_sample.is_over_budget());
    tracker.record(deadline_sample);

    let xruns = tracker.xrun_stats();
    assert_eq!(xruns.total_xruns, 4);
    assert_eq!(xruns.window_xruns, 4);
    assert_eq!(xruns.consecutive_xruns, 1);
    assert_eq!(xruns.max_consecutive_xruns, 1);
    assert_eq!(xruns.last_xrun_seq, Some(101));
    assert_eq!(xruns.total_by_kind.get(&XRunKind::Underrun), Some(&1));
    assert_eq!(xruns.total_by_kind.get(&XRunKind::Overrun), Some(&1));
    assert_eq!(xruns.total_by_kind.get(&XRunKind::DriverReset), Some(&1));
    assert_eq!(xruns.total_by_kind.get(&XRunKind::DeadlineMiss), Some(&1));

    assert_eq!(XRunKind::None.label_zh(), "正常");
    assert_eq!(XRunKind::Underrun.label_zh(), "输出欠载");
    assert_eq!(XRunKind::Overrun.label_zh(), "输入过载");
    assert_eq!(XRunKind::DeadlineMiss.label_zh(), "回调超时");
    assert_eq!(XRunKind::DriverReset.label_zh(), "驱动重置");

    Ok(())
}

#[test]
fn test_lock_free_ring_drop_newest_and_overwrite_oldest() -> Result<(), String> {
    let drop_ring =
        LockFreeTelemetryRing::new(8, OverflowPolicy::DropNewest).map_err(|e| e.to_string())?;
    assert_eq!(drop_ring.capacity(), 8);
    assert_eq!(drop_ring.overflow_policy(), OverflowPolicy::DropNewest);

    for i in 1..=12u64 {
        let ev = TelemetryEvent {
            event_seq: 0,
            callback_seq: i,
            timestamp_ns: i * 5_000_000,
            kind: TelemetryEventKind::CallbackTiming,
            duration_ns: 1_000_000,
            budget_ns: 5_000_000,
            load_bps: 2_000,
            xrun_kind: XRunKind::None,
            alert_level: AlertLevel::Normal,
            dropped_before_this: 0,
        };
        let outcome = drop_ring.try_push(ev);
        if i <= 8 {
            assert_eq!(outcome, PushOutcome::Enqueued { event_seq: i });
        } else {
            assert_eq!(
                outcome,
                PushOutcome::DroppedQueueFull {
                    dropped_total: i - 8
                }
            );
        }
    }

    let metrics = drop_ring.health_metrics();
    assert_eq!(metrics.pending_depth, 8);
    assert_eq!(metrics.high_watermark, 8);
    assert_eq!(metrics.occupancy_bps, 10_000);
    assert_eq!(metrics.enqueued_total, 8);
    assert_eq!(metrics.dropped_total, 4);
    assert_eq!(metrics.overwritten_total, 0);
    assert_eq!(metrics.drop_rate_bps, 3_333);

    let mut batch = Vec::new();
    let bad_drain = drop_ring.drain_batch(0, &mut batch);
    assert!(matches!(
        bad_drain,
        Err(TelemetryError::InvalidBatchLimit { max_events: 0 })
    ));
    if let Err(err) = bad_drain {
        assert_eq!(err.error_code(), 7009);
        assert!(err.to_string().contains("必须大于零"));
    }

    let (count1, dropped1) = drop_ring
        .drain_batch(5, &mut batch)
        .map_err(|e| e.to_string())?;
    assert_eq!(count1, 5);
    assert_eq!(dropped1, 4);
    assert_eq!(batch[0].callback_seq, 1);
    assert_eq!(batch[4].callback_seq, 5);

    batch.clear();
    let (count2, dropped2) = drop_ring
        .drain_batch(8, &mut batch)
        .map_err(|e| e.to_string())?;
    assert_eq!(count2, 3);
    assert_eq!(dropped2, 0);
    assert_eq!(batch[0].callback_seq, 6);
    assert_eq!(batch[2].callback_seq, 8);
    assert_eq!(drop_ring.pending_depth(), 0);

    let overwrite_ring = LockFreeTelemetryRing::new(8, OverflowPolicy::OverwriteOldest)
        .map_err(|e| e.to_string())?;
    for i in 1..=11u64 {
        let ev = TelemetryEvent {
            event_seq: 0,
            callback_seq: i,
            timestamp_ns: i * 5_000_000,
            kind: TelemetryEventKind::CallbackTiming,
            duration_ns: 1_200_000,
            budget_ns: 5_000_000,
            load_bps: 2_400,
            xrun_kind: XRunKind::None,
            alert_level: AlertLevel::Normal,
            dropped_before_this: 0,
        };
        let outcome = overwrite_ring.try_push(ev);
        if i <= 8 {
            assert_eq!(outcome, PushOutcome::Enqueued { event_seq: i });
        } else {
            assert_eq!(
                outcome,
                PushOutcome::EnqueuedAfterOverwrite {
                    event_seq: i,
                    overwritten_total: i - 8,
                }
            );
        }
    }

    batch.clear();
    let (ow_count, ow_dropped) = overwrite_ring
        .drain_batch(16, &mut batch)
        .map_err(|e| e.to_string())?;
    assert_eq!(ow_count, 8);
    assert_eq!(ow_dropped, 3);
    assert_eq!(batch[0].callback_seq, 4);
    assert_eq!(batch[7].callback_seq, 11);
    assert_eq!(batch[7].dropped_before_this, 3);

    Ok(())
}

#[test]
fn test_throttle_modes_and_xrun_alert_bypass() -> Result<(), String> {
    let stride_cfg = ThrottleConfig {
        mode: ThrottleMode::Stride {
            every_n_callbacks: 3,
        },
        bypass_on_xrun: true,
        bypass_on_alert_change: true,
        summary_after_skips: 2,
    };
    let mut exporter = build_default_exporter(32, 32, OverflowPolicy::DropNewest, stride_cfg)?;

    let r1 = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 1,
            timestamp_ns: 5_000_000,
            duration_ns: 1_000_000,
            jitter_ns: 0,
            active_voices: 4,
            active_nodes: 4,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(r1.throttle_decision, ThrottleDecision::EmitDirect);
    assert!(r1.push_outcome.is_some());

    let r2 = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 2,
            timestamp_ns: 10_000_000,
            duration_ns: 1_500_000,
            jitter_ns: 10,
            active_voices: 4,
            active_nodes: 4,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(r2.throttle_decision, ThrottleDecision::Skip);
    assert!(r2.push_outcome.is_none());

    let r3 = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 3,
            timestamp_ns: 15_000_000,
            duration_ns: 2_200_000,
            jitter_ns: 20,
            active_voices: 4,
            active_nodes: 4,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(r3.throttle_decision, ThrottleDecision::Skip);

    let r4 = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 4,
            timestamp_ns: 20_000_000,
            duration_ns: 1_100_000,
            jitter_ns: 5,
            active_voices: 4,
            active_nodes: 4,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(r4.throttle_decision, ThrottleDecision::EmitSummary);

    let r5 = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 5,
            timestamp_ns: 25_000_000,
            duration_ns: 1_200_000,
            jitter_ns: 5,
            active_voices: 4,
            active_nodes: 4,
            reported_xrun: XRunKind::Underrun,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(r5.throttle_decision, ThrottleDecision::EmitBypassed);

    let snap = exporter.export_snapshot(16).map_err(|e| e.to_string())?;
    assert_eq!(snap.drained_count, 3);
    assert_eq!(snap.throttled_skipped_total, 2);
    assert_eq!(snap.events[0].kind, TelemetryEventKind::CallbackTiming);
    assert_eq!(snap.events[1].kind, TelemetryEventKind::ThrottleSummary);
    assert_eq!(snap.events[1].duration_ns, 2_200_000);
    assert_eq!(snap.events[1].load_bps, 4_400);
    assert_eq!(snap.events[2].kind, TelemetryEventKind::XRunDetected);
    assert_eq!(snap.events[2].xrun_kind, XRunKind::Underrun);

    let adaptive_cfg = ThrottleConfig {
        mode: ThrottleMode::AdaptiveLoad {
            normal_stride: 4,
            elevated_load_bps: 6_000,
            elevated_stride: 2,
            critical_load_bps: 9_000,
        },
        bypass_on_xrun: true,
        bypass_on_alert_change: false,
        summary_after_skips: 0,
    };
    let mut adaptive_exp =
        build_default_exporter(32, 16, OverflowPolicy::DropNewest, adaptive_cfg)?;
    let a1 = adaptive_exp
        .record_callback(CallbackTimingInput {
            sequence_id: 1,
            timestamp_ns: 5_000_000,
            duration_ns: 1_000_000,
            jitter_ns: 0,
            active_voices: 2,
            active_nodes: 2,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(a1.throttle_decision, ThrottleDecision::EmitDirect);

    let a2 = adaptive_exp
        .record_callback(CallbackTimingInput {
            sequence_id: 2,
            timestamp_ns: 10_000_000,
            duration_ns: 4_600_000,
            jitter_ns: 0,
            active_voices: 30,
            active_nodes: 16,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(a2.throttle_decision, ThrottleDecision::EmitDirect);

    let min_interval_cfg = ThrottleConfig {
        mode: ThrottleMode::MinIntervalNs {
            min_interval_ns: 10_000_000,
        },
        bypass_on_xrun: true,
        bypass_on_alert_change: true,
        summary_after_skips: 0,
    };
    let mut interval_exp =
        build_default_exporter(32, 16, OverflowPolicy::DropNewest, min_interval_cfg)?;
    let m1 = interval_exp
        .record_callback(CallbackTimingInput {
            sequence_id: 1,
            timestamp_ns: 10_000_000,
            duration_ns: 500_000,
            jitter_ns: 0,
            active_voices: 1,
            active_nodes: 1,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(m1.throttle_decision, ThrottleDecision::EmitDirect);
    let m2 = interval_exp
        .record_callback(CallbackTimingInput {
            sequence_id: 2,
            timestamp_ns: 15_000_000,
            duration_ns: 500_000,
            jitter_ns: 0,
            active_voices: 1,
            active_nodes: 1,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(m2.throttle_decision, ThrottleDecision::Skip);
    let m3 = interval_exp
        .record_callback(CallbackTimingInput {
            sequence_id: 3,
            timestamp_ns: 20_000_000,
            duration_ns: 500_000,
            jitter_ns: 0,
            active_voices: 1,
            active_nodes: 1,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(m3.throttle_decision, ThrottleDecision::EmitDirect);

    Ok(())
}

#[test]
fn test_alert_grading_hysteresis_and_deescalation() -> Result<(), String> {
    let mut exporter = build_default_exporter(
        32,
        8,
        OverflowPolicy::DropNewest,
        ThrottleConfig::disabled(),
    )?;

    let elevated = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 1,
            timestamp_ns: 5_000_000,
            duration_ns: 3_100_000,
            jitter_ns: 0,
            active_voices: 12,
            active_nodes: 6,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(
        elevated.alert_evaluation.current_level,
        AlertLevel::Elevated
    );
    assert!(elevated.alert_evaluation.transitioned);
    assert!(
        elevated
            .alert_evaluation
            .reasons
            .contains(&AlertReason::InstantLoadElevated)
    );
    assert!(elevated.alert_evaluation.summary_zh.contains("偏高"));

    let within_hysteresis = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 2,
            timestamp_ns: 10_000_000,
            duration_ns: 2_900_000,
            jitter_ns: 0,
            active_voices: 10,
            active_nodes: 6,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(
        within_hysteresis.alert_evaluation.current_level,
        AlertLevel::Elevated
    );
    assert!(!within_hysteresis.alert_evaluation.transitioned);
    assert_eq!(within_hysteresis.alert_evaluation.deescalation_streak, 0);

    for seq in 3..=5u64 {
        let low = exporter
            .record_callback(CallbackTimingInput {
                sequence_id: seq,
                timestamp_ns: seq * 5_000_000,
                duration_ns: 1_000_000,
                jitter_ns: 0,
                active_voices: 4,
                active_nodes: 4,
                reported_xrun: XRunKind::None,
            })
            .map_err(|e| e.to_string())?;
        assert_eq!(low.alert_evaluation.current_level, AlertLevel::Elevated);
        assert_eq!(low.alert_evaluation.deescalation_streak, seq - 2);
    }

    let deescalated = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 6,
            timestamp_ns: 30_000_000,
            duration_ns: 1_000_000,
            jitter_ns: 0,
            active_voices: 4,
            active_nodes: 4,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(
        deescalated.alert_evaluation.current_level,
        AlertLevel::Normal
    );
    assert!(deescalated.alert_evaluation.transitioned);

    let warn = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 7,
            timestamp_ns: 35_000_000,
            duration_ns: 4_100_000,
            jitter_ns: 0,
            active_voices: 24,
            active_nodes: 12,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(warn.alert_evaluation.current_level, AlertLevel::Warning);
    assert!(
        warn.alert_evaluation
            .reasons
            .contains(&AlertReason::InstantLoadWarning)
    );

    let crit = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 8,
            timestamp_ns: 40_000_000,
            duration_ns: 5_200_000,
            jitter_ns: 0,
            active_voices: 40,
            active_nodes: 20,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(crit.alert_evaluation.current_level, AlertLevel::Critical);
    assert!(
        crit.alert_evaluation
            .reasons
            .contains(&AlertReason::InstantLoadCritical)
    );
    assert!(
        crit.alert_evaluation
            .reasons
            .contains(&AlertReason::WindowP99LoadCritical)
    );

    let crit2 = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 9,
            timestamp_ns: 45_000_000,
            duration_ns: 5_300_000,
            jitter_ns: 0,
            active_voices: 40,
            active_nodes: 20,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert!(
        crit2
            .alert_evaluation
            .reasons
            .contains(&AlertReason::SustainedOverBudget)
    );

    assert_eq!(exporter.alerts().current_level(), AlertLevel::Critical);
    assert_eq!(exporter.alerts().transitions_total(), 4);
    let summary = exporter.health_summary();
    assert_eq!(summary.current_alert_level, AlertLevel::Critical);
    assert!(summary.diagnostic_zh.contains("严重"));

    Ok(())
}

#[test]
fn test_monotonic_guards_overflow_marker_and_deterministic_fingerprint() -> Result<(), String> {
    let mut exp_a = build_default_exporter(
        8,
        16,
        OverflowPolicy::DropNewest,
        ThrottleConfig::disabled(),
    )?;
    let mut exp_b = build_default_exporter(
        8,
        16,
        OverflowPolicy::DropNewest,
        ThrottleConfig::disabled(),
    )?;

    assert_eq!(exp_a.config().ring_capacity, 8);
    assert_eq!(exp_a.window().window_capacity(), 16);
    assert_eq!(exp_a.ring().capacity(), 8);

    for seq in 1..=10u64 {
        let input = CallbackTimingInput {
            sequence_id: seq,
            timestamp_ns: seq * 5_000_000,
            duration_ns: 1_000_000 + seq * 100_000,
            jitter_ns: (seq as i64) * 50,
            active_voices: 8,
            active_nodes: 4,
            reported_xrun: XRunKind::None,
        };
        exp_a.record_callback(input).map_err(|e| e.to_string())?;
        exp_b.record_callback(input).map_err(|e| e.to_string())?;
    }

    let bad_seq = exp_a.record_callback(CallbackTimingInput {
        sequence_id: 10,
        timestamp_ns: 60_000_000,
        duration_ns: 1_000_000,
        jitter_ns: 0,
        active_voices: 8,
        active_nodes: 4,
        reported_xrun: XRunKind::None,
    });
    assert!(matches!(
        bad_seq,
        Err(TelemetryError::NonMonotonicSequence {
            previous: 10,
            current: 10
        })
    ));
    if let Err(err) = bad_seq {
        assert_eq!(err.error_code(), 7007);
        assert!(err.to_string().contains("单调递增"));
    }

    let bad_ts = exp_a.record_callback(CallbackTimingInput {
        sequence_id: 11,
        timestamp_ns: 45_000_000,
        duration_ns: 1_000_000,
        jitter_ns: 0,
        active_voices: 8,
        active_nodes: 4,
        reported_xrun: XRunKind::None,
    });
    assert!(matches!(
        bad_ts,
        Err(TelemetryError::NonMonotonicTimestamp {
            previous_ns: 50_000_000,
            current_ns: 45_000_000
        })
    ));
    if let Err(err) = bad_ts {
        assert_eq!(err.error_code(), 7008);
        assert!(err.to_string().contains("时间戳发生倒退"));
    }

    let snap_a1 = exp_a.export_snapshot(8).map_err(|e| e.to_string())?;
    let snap_b1 = exp_b.export_snapshot(8).map_err(|e| e.to_string())?;
    assert_eq!(snap_a1.fingerprint, snap_b1.fingerprint);
    assert_eq!(snap_a1.drained_count, 8);
    assert_eq!(snap_a1.dropped_since_last_export, 2);
    assert_eq!(snap_a1.ring_health.dropped_total, 2);

    exp_a
        .record_callback(CallbackTimingInput {
            sequence_id: 11,
            timestamp_ns: 55_000_000,
            duration_ns: 1_200_000,
            jitter_ns: 0,
            active_voices: 8,
            active_nodes: 4,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    let snap_after_overflow = exp_a.export_snapshot(8).map_err(|e| e.to_string())?;
    assert_eq!(snap_after_overflow.drained_count, 1);
    assert_eq!(
        snap_after_overflow.events[0].kind,
        TelemetryEventKind::RingOverflowMarker
    );
    assert_eq!(
        TelemetryEventKind::RingOverflowMarker.label_zh(),
        "队列溢出恢复标记"
    );
    assert_eq!(
        TelemetryEventKind::AlertTransition.label_zh(),
        "告警等级跃迁事件"
    );
    assert_eq!(
        TelemetryEventKind::CallbackTiming.label_zh(),
        "常规回调遥测"
    );
    assert_eq!(
        TelemetryEventKind::XRunDetected.label_zh(),
        "欠载过载故障事件"
    );
    assert_eq!(
        TelemetryEventKind::ThrottleSummary.label_zh(),
        "降频窗口聚合摘要"
    );

    exp_a.reset_statistics();
    let snap_reset = exp_a.export_snapshot(8).map_err(|e| e.to_string())?;
    assert_eq!(snap_reset.drained_count, 0);
    assert_eq!(snap_reset.total_callbacks, 0);
    assert_eq!(snap_reset.current_alert_level, AlertLevel::Normal);

    Ok(())
}

#[test]
fn test_alert_reason_labels_and_ring_drop_rate_alerts() -> Result<(), String> {
    let all_reasons = [
        AlertReason::InstantLoadElevated,
        AlertReason::InstantLoadWarning,
        AlertReason::InstantLoadCritical,
        AlertReason::WindowP95LoadWarning,
        AlertReason::WindowP99LoadCritical,
        AlertReason::WindowXRunWarning,
        AlertReason::WindowXRunCritical,
        AlertReason::RingDropRateWarning,
        AlertReason::RingDropRateCritical,
        AlertReason::SustainedOverBudget,
    ];
    for reason in all_reasons {
        assert!(!reason.label_zh().is_empty());
    }

    let mut exporter = build_default_exporter(
        8,
        16,
        OverflowPolicy::DropNewest,
        ThrottleConfig::disabled(),
    )?;
    for seq in 1..=10u64 {
        exporter
            .record_callback(CallbackTimingInput {
                sequence_id: seq,
                timestamp_ns: seq * 5_000_000,
                duration_ns: 500_000,
                jitter_ns: 0,
                active_voices: 2,
                active_nodes: 2,
                reported_xrun: XRunKind::None,
            })
            .map_err(|e| e.to_string())?;
    }
    let last_res = exporter
        .record_callback(CallbackTimingInput {
            sequence_id: 11,
            timestamp_ns: 55_000_000,
            duration_ns: 500_000,
            jitter_ns: 0,
            active_voices: 2,
            active_nodes: 2,
            reported_xrun: XRunKind::None,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(
        last_res.alert_evaluation.current_level,
        AlertLevel::Critical
    );
    assert!(
        last_res
            .alert_evaluation
            .reasons
            .contains(&AlertReason::RingDropRateCritical)
    );

    Ok(())
}
