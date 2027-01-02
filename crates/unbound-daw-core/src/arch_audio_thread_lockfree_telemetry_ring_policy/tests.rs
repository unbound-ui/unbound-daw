use super::*;

fn sample_clock() -> AudioClockContext {
    match AudioClockContext::new(48_000, 128, 2, 850) {
        Ok(clock) => clock,
        Err(err) => {
            assert!(false, "创建基准音频时钟失败：{}", err);
            AudioClockContext {
                sample_rate_hz: 48_000,
                buffer_frames: 128,
                channel_count: 2,
                deadline_headroom_permille: 850,
            }
        }
    }
}

fn make_sample(
    node_id: u64,
    kind: AudioNodeKind,
    exec_ns: u64,
    wait_ns: u64,
    allocs: u32,
    locks: u32,
) -> NodeTimingSample {
    NodeTimingSample {
        node_id,
        kind,
        exec_ns,
        wait_ns,
        alloc_violations: allocs,
        lock_contentions: locks,
    }
}

fn make_input(
    cb: u64,
    ts_ns: u64,
    dur_ns: u64,
    gap_ns: u64,
    samples: Vec<NodeTimingSample>,
) -> CallbackTelemetryInput {
    CallbackTelemetryInput {
        callback_index: cb,
        timestamp_ns: ts_ns,
        callback_duration_ns: dur_ns,
        callback_gap_ns: gap_ns,
        buffer_fill_permille: 500,
        explicit_xrun: None,
        node_samples: samples,
    }
}

fn routine_payload(idx: u64) -> TelemetryEventPayload {
    TelemetryEventPayload::RoutineCallback(RoutineCallbackRecord {
        callback_index: idx,
        callback_duration_ns: 800_000,
        node_samples: Vec::new(),
    })
}

fn xrun_payload(idx: u64) -> TelemetryEventPayload {
    let mut snap = XRunContextSnapshot {
        snapshot_id: idx,
        callback_index: idx,
        timestamp_ns: idx * 2_666_666,
        callback_duration_ns: 3_200_000,
        deadline_ns: 2_266_666,
        overrun_margin_ns: 933_334,
        kind: XRunKind::BufferUnderrun,
        root_cause: XRunRootCause::DspGraphOverBudget,
        top_offenders: Vec::new(),
        checksum: 0,
    };
    snap.checksum = snap.compute_checksum();
    TelemetryEventPayload::XRunCaptured(snap)
}

#[test]
fn test_clock_context_and_chinese_error_validation() {
    let clock = sample_clock();
    assert_eq!(clock.callback_period_ns(), 2_666_666);
    assert_eq!(clock.effective_deadline_ns(), 2_266_666);
    assert!(clock.nominal_callbacks_per_second() > 374.0);
    assert_eq!(clock.duration_to_load_permille(1_333_333), 500);

    for res in [
        AudioClockContext::new(4_000, 128, 2, 850),
        AudioClockContext::new(48_000, 8, 2, 850),
        AudioClockContext::new(48_000, 128, 0, 850),
        AudioClockContext::new(48_000, 128, 2, 0),
    ] {
        match res {
            Ok(_) => assert!(false, "非法时钟参数应当被拒绝"),
            Err(err) => assert!(err.to_string().contains("非法")),
        }
    }

    match LockFreeTelemetryRing::new(12, OverflowStrategy::DropNewest) {
        Ok(_) => assert!(false, "非 2 的幂容量应当被拒绝"),
        Err(err) => assert!(err.to_string().contains("2 的幂")),
    }
}

#[test]
fn test_hdr_histogram_percentiles_merge_and_diff() {
    let spec = match HdrBucketSpec::new(1_000, 20_000_000, 2) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "构造 HDR 规范失败：{}", err);
            return;
        }
    };
    let mut hist_a = HdrHistogram::new(spec);
    for i in 1..=100u64 {
        hist_a.record_ns(i * 10_000);
    }
    hist_a.record_ns(500);
    hist_a.record_ns(50_000_000);

    assert_eq!(hist_a.total_count(), 102);
    assert_eq!(hist_a.clamped_counts(), (1, 1));
    let pct = hist_a.percentiles();
    assert!(pct.p50_ns >= 450_000 && pct.p50_ns <= 550_000);
    assert!(pct.p95_ns >= 900_000 && pct.p95_ns <= 1_050_000);
    assert!(pct.p99_ns >= pct.p95_ns && pct.max_ns == 50_000_000);
    assert!(hist_a.breach_ratio_permille(900_000) >= 90);

    let mut hist_b = HdrHistogram::new(spec);
    for _ in 0..20 {
        hist_b.record_ns(2_000_000);
    }
    assert!(hist_a.merge_from(&hist_b).is_ok());
    assert_eq!(hist_a.total_count(), 122);
    assert!(hist_a.percentiles().p99_ns >= 1_900_000);
    assert!(matches!(
        hist_a.quantile_ns(1_000_001),
        Err(TelemetryRingError::InvalidPercentileQuery(1_000_001))
    ));
}

#[test]
fn test_node_budget_tracker_ema_hotspots_and_violations() {
    let clock = sample_clock();
    let mut tracker = match NodeBudgetTracker::new(clock, 500) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "初始化节点预算追踪器失败：{}", err);
            return;
        }
    };
    for q in [
        NodeBudgetQuota::new(101, "主合成器", AudioNodeKind::SynthInstrument, 300),
        NodeBudgetQuota::new(102, "卷积混响", AudioNodeKind::InsertEffect, 150),
        NodeBudgetQuota::new(103, "母带总线", AudioNodeKind::MasterBus, 100),
    ] {
        if let Ok(quota) = q {
            tracker.register_quota(quota);
        } else {
            assert!(false, "合法节点配额注册应当成功");
        }
    }
    assert!(matches!(
        tracker.ingest_callback_samples(&[
            make_sample(101, AudioNodeKind::SynthInstrument, 400_000, 0, 0, 0),
            make_sample(101, AudioNodeKind::SynthInstrument, 100_000, 0, 0, 0),
        ]),
        Err(TelemetryRingError::DuplicateNodeSample(101))
    ));

    for _ in 0..4 {
        assert!(
            tracker
                .ingest_callback_samples(&[
                    make_sample(101, AudioNodeKind::SynthInstrument, 600_000, 0, 0, 0),
                    make_sample(102, AudioNodeKind::InsertEffect, 800_000, 100_000, 0, 1),
                    make_sample(103, AudioNodeKind::MasterBus, 150_000, 0, 0, 0),
                ])
                .is_ok()
        );
    }

    let report = tracker.build_report(2);
    assert_eq!(report.total_allocated_permille, 550);
    assert_eq!(report.over_budget_node_count, 1);
    assert_eq!(report.rt_violation_node_count, 1);
    assert_eq!(report.hotspots.len(), 2);
    assert_eq!(report.hotspots[0].node_id, 102);
    assert_eq!(report.hotspots[0].budget_overrun_count, 4);
    assert_eq!(report.hotspots[0].total_lock_contentions, 4);
    assert_eq!(report.hotspots[1].node_id, 101);
}

#[test]
fn test_xrun_attribution_engine_causes_and_checksum() {
    let clock = sample_clock();
    let policy = XRunCapturePolicy {
        max_offenders_per_snapshot: 2,
        single_node_spike_share_permille: 600,
        scheduler_preemption_gap_permille: 300,
        max_retained_snapshots: 8,
    };
    let mut engine = match XRunAttributionEngine::new(clock, policy) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化 XRun 归因引擎失败：{}", err);
            return;
        }
    };

    let nominal = make_input(
        1,
        1_000_000,
        1_000_000,
        2_666_666,
        vec![make_sample(
            1,
            AudioNodeKind::SynthInstrument,
            500_000,
            0,
            0,
            0,
        )],
    );
    assert!(engine.detect_and_capture(&nominal).is_none());

    let alloc_xrun = make_input(
        2,
        4_000_000,
        3_100_000,
        2_666_666,
        vec![
            make_sample(
                10,
                AudioNodeKind::PluginSandboxBridge,
                2_200_000,
                100_000,
                2,
                0,
            ),
            make_sample(11, AudioNodeKind::MasterBus, 300_000, 0, 0, 0),
        ],
    );
    if let Some(snap) = engine.detect_and_capture(&alloc_xrun) {
        assert_eq!(snap.kind, XRunKind::BufferUnderrun);
        assert_eq!(snap.root_cause, XRunRootCause::RealtimeHeapAllocation);
        assert!(snap.verify_checksum().is_ok());
        let mut tampered = snap.clone();
        tampered.overrun_margin_ns = tampered.overrun_margin_ns.saturating_add(1);
        assert!(matches!(
            tampered.verify_checksum(),
            Err(TelemetryRingError::ChecksumMismatch(_, _))
        ));
    } else {
        assert!(false, "预期捕获堆分配引发的 XRun");
    }

    let spike_xrun = make_input(
        3,
        7_000_000,
        2_900_000,
        2_666_666,
        vec![
            make_sample(20, AudioNodeKind::InsertEffect, 2_300_000, 0, 0, 0),
            make_sample(21, AudioNodeKind::SendBus, 200_000, 0, 0, 0),
            make_sample(22, AudioNodeKind::MasterBus, 150_000, 0, 0, 0),
        ],
    );
    if let Some(snap) = engine.detect_and_capture(&spike_xrun) {
        assert_eq!(snap.root_cause, XRunRootCause::SingleNodeCpuSpike);
        assert_eq!(snap.top_offenders.len(), 2);
        assert_eq!(snap.top_offenders[0].node_id, 20);
    } else {
        assert!(false, "预期捕获单节点尖峰 XRun");
    }

    let stall = make_input(
        4,
        15_000_000,
        1_000_000,
        6_500_000,
        vec![make_sample(
            20,
            AudioNodeKind::InsertEffect,
            400_000,
            0,
            0,
            0,
        )],
    );
    if let Some(snap) = engine.detect_and_capture(&stall) {
        assert_eq!(snap.kind, XRunKind::DriverCallbackStall);
        assert_eq!(snap.root_cause, XRunRootCause::DriverJitterBurst);
    } else {
        assert!(false, "预期捕获驱动停滞 XRun");
    }
    assert_eq!(engine.summary().total_xruns, 3);
}

#[test]
fn test_lockfree_ring_overflow_strategies_and_batch_drain() {
    let mut ring_ov = match LockFreeTelemetryRing::new(8, OverflowStrategy::OverwriteOldest) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "创建覆写环形队列失败：{}", err);
            return;
        }
    };
    for i in 1..=10u64 {
        let out = ring_ov.try_publish_rt(routine_payload(i));
        assert!(if i <= 8 {
            matches!(out, WriteOutcome::Enqueued { .. })
        } else {
            matches!(out, WriteOutcome::OverwroteOldest { .. })
        });
    }
    assert_eq!(
        ring_ov
            .health_metrics()
            .drop_counters
            .overwritten_oldest_routine,
        2
    );
    if let Ok(batch) = ring_ov.drain_batch_ui(4) {
        assert_eq!(batch.events.len(), 4);
        assert_eq!(batch.events[0].sequence_no, 3);
        assert_eq!(batch.remaining_in_ring, 4);
    } else {
        assert!(false, "覆写环形队列批量消费应当成功");
    }

    let mut ring_prio =
        match LockFreeTelemetryRing::new(8, OverflowStrategy::PrioritizeXRunOverRoutine) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "创建抢占环形队列失败：{}", err);
                return;
            }
        };
    for i in 1..=8u64 {
        let _ = ring_prio.try_publish_rt(routine_payload(i));
    }
    assert!(matches!(
        ring_prio.try_publish_rt(routine_payload(9)),
        WriteOutcome::DroppedNewest {
            was_xrun: false,
            ..
        }
    ));
    assert!(matches!(
        ring_prio.try_publish_rt(xrun_payload(10)),
        WriteOutcome::PreemptedRoutineForXRun {
            evicted_sequence_no: 1,
            ..
        }
    ));
    if let Ok(drained) = ring_prio.drain_batch_ui(8) {
        assert!(drained.events.iter().any(|e| e.payload.is_xrun()));
    } else {
        assert!(false, "抢占环形队列消费应当成功");
    }
    assert_eq!(
        ring_prio
            .health_metrics()
            .drop_counters
            .preempted_routine_for_xrun,
        1
    );
}

#[test]
fn test_alert_state_machine_hysteresis_storm_and_cooldown() {
    let thresholds = AlertThresholds {
        p99_load_warn_permille: 700,
        p99_load_critical_permille: 900,
        xrun_burst_warn_count: 1,
        xrun_storm_count: 3,
        drop_rate_warn_permille: 20,
        drop_rate_critical_permille: 150,
        enter_confirm_windows: 2,
        recovery_confirm_windows: 2,
        cooldown_windows: 2,
    };
    let mut sm = match AlertStateMachine::new(thresholds, 32) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "创建告警状态机失败：{}", err);
            return;
        }
    };
    let win = |ts, _cb, p99, xr| AlertWindowMetrics {
        timestamp_ns: ts,
        p99_load_permille: p99,
        window_xrun_count: xr,
        window_drop_rate_permille: 0,
        window_rt_violations: 0,
    };

    assert!(sm.evaluate(win(1_000, 10, 750, 0)).is_none());
    assert_eq!(sm.state(), AlertState::Normal);
    assert!(sm.evaluate(win(2_000, 20, 780, 0)).is_some());
    assert_eq!(sm.state(), AlertState::ElevatedWarning);
    assert!(sm.evaluate(win(3_000, 30, 950, 4)).is_some());
    assert_eq!(sm.state(), AlertState::SustainedXRunStorm);
    assert_eq!(sm.state().severity(), AlertSeverity::Emergency);

    assert!(sm.evaluate(win(4_000, 40, 300, 0)).is_none());
    assert!(sm.evaluate(win(5_000, 50, 300, 0)).is_some());
    assert_eq!(sm.state(), AlertState::RecoveryCooldown);
    assert!(sm.evaluate(win(6_000, 60, 300, 0)).is_none());
    assert!(sm.evaluate(win(7_000, 70, 300, 0)).is_some());
    assert_eq!(sm.state(), AlertState::Normal);
    assert_eq!(sm.history().len(), 4);
}

#[test]
fn test_end_to_end_coordinator_export_cooldown_and_invariants() {
    let clock = sample_clock();
    let mut cfg = match TelemetryPolicyConfig::default_low_latency(clock) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建默认策略失败：{}", err);
            return;
        }
    };
    cfg.ring_capacity = 16;
    cfg.ui_batch_drain_limit = 16;
    cfg.export_policy.min_interval_ns = 1_000_000_000;

    let mut coord = match AudioTelemetrySpecCoordinator::new(clock, cfg) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建协调器失败：{}", err);
            return;
        }
    };
    if let Ok(q) = NodeBudgetQuota::new(1, "主合成器", AudioNodeKind::SynthInstrument, 300) {
        coord.register_node_quota(q);
    }
    if let Ok(q) = NodeBudgetQuota::new(2, "效果链", AudioNodeKind::InsertEffect, 250) {
        coord.register_node_quota(q);
    }

    for i in 1..=6u64 {
        let input = make_input(
            i,
            i * 2_666_666,
            900_000,
            2_666_666,
            vec![
                make_sample(1, AudioNodeKind::SynthInstrument, 500_000, 0, 0, 0),
                make_sample(2, AudioNodeKind::InsertEffect, 350_000, 0, 0, 0),
            ],
        );
        assert!(coord.record_rt_callback(input).is_ok());
    }
    if let Ok(f1) = coord.poll_ui_batch(50_000_000) {
        assert_eq!(f1.drained_event_count, 6);
        assert_eq!(f1.alert_state, AlertState::Normal);
        assert!(f1.auto_export_bundle.is_none());
    } else {
        assert!(false, "首次 UI 批量消费应当成功");
    }

    for i in 7..=9u64 {
        let input = make_input(
            i,
            i * 2_666_666,
            3_300_000,
            2_666_666,
            vec![
                make_sample(1, AudioNodeKind::SynthInstrument, 2_400_000, 0, 0, 0),
                make_sample(2, AudioNodeKind::InsertEffect, 600_000, 0, 0, 0),
            ],
        );
        assert!(coord.record_rt_callback(input).is_ok());
    }
    if let Ok(f2) = coord.poll_ui_batch(100_000_000) {
        assert_eq!(f2.alert_state, AlertState::SustainedXRunStorm);
        if let Some(bundle) = f2.auto_export_bundle {
            assert!(bundle.verify_integrity().is_ok());
            assert!(bundle.payload_text.contains("XRun 风暴自动触发"));
        } else {
            assert!(false, "XRun 风暴应当自动生成非阻塞诊断导出包");
        }
    } else {
        assert!(false, "风暴窗口 UI 批量消费应当成功");
    }

    assert!(matches!(
        coord.request_diagnostic_export(ExportTriggerKind::PeriodicHealthSnapshot, 200_000_000),
        Ok(None)
    ));
    assert!(matches!(
        coord.request_diagnostic_export(ExportTriggerKind::ManualUserRequest, 200_000_000),
        Ok(Some(_))
    ));
    assert!(coord.pop_export_for_io_worker().is_some());
    assert!(coord.pop_export_for_io_worker().is_some());
    assert_eq!(coord.export_stats().total_completed_writes, 2);
    assert_eq!(coord.export_stats().total_suppressed_by_cooldown, 1);

    let audit = coord.audit_invariants();
    assert!(
        audit.event_conservation_ok && audit.histogram_alignment_ok && audit.checksum_integrity_ok
    );
    assert_eq!(audit.total_callbacks_recorded, 9);
    assert_eq!(audit.verified_xrun_snapshots, 3);
}

#[test]
fn test_export_formats_truncation_and_timestamp_regression() {
    let clock = sample_clock();
    let mut cfg = match TelemetryPolicyConfig::default_low_latency(clock) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建默认策略失败：{}", err);
            return;
        }
    };
    cfg.export_policy.max_bundle_bytes = 256;

    let mut coord = match AudioTelemetrySpecCoordinator::new(clock, cfg) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "创建协调器失败：{}", err);
            return;
        }
    };
    assert!(matches!(
        coord.request_diagnostic_export(ExportTriggerKind::ManualUserRequest, 1_000),
        Err(TelemetryRingError::EmptyExportSnapshot)
    ));

    let first = make_input(
        1,
        10_000_000,
        3_000_000,
        2_666_666,
        vec![
            make_sample(1, AudioNodeKind::SynthInstrument, 1_500_000, 0, 0, 0),
            make_sample(2, AudioNodeKind::InsertEffect, 900_000, 0, 0, 0),
        ],
    );
    assert!(coord.record_rt_callback(first).is_ok());
    assert!(matches!(
        coord.record_rt_callback(make_input(2, 9_000_000, 500_000, 2_666_666, Vec::new())),
        Err(TelemetryRingError::InvalidTimestampRegression(
            10_000_000, 9_000_000
        ))
    ));
    assert!(coord.poll_ui_batch(20_000_000).is_ok());

    if let Ok(Some(bundle)) =
        coord.request_diagnostic_export(ExportTriggerKind::ManualUserRequest, 25_000_000)
    {
        assert!(bundle.payload_text.len() <= 256);
        assert!(bundle.payload_text.starts_with("{\"trigger\":"));
        assert!(bundle.verify_integrity().is_ok());
    } else {
        assert!(false, "预期生成诊断导出包");
    }
    assert!(coord.node_profile(1).is_some());
    assert!(!coord.recent_xruns().is_empty());
}
