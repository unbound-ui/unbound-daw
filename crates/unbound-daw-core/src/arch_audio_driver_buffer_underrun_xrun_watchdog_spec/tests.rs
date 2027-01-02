use super::*;

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            loop {}
        }
    }
}

fn fast_test_policy() -> WatchdogPolicy {
    WatchdogPolicy {
        profile_name: "unit_fast_profile".to_string(),
        sample_rate_hz: 48_000,
        ladder: BufferLadder::standard_studio(),
        initial_frames: 64,
        max_allowed_latency_us: 12_000,
        jitter_window_size: 16,
        warning_utilization_bps: 7_500,
        critical_utilization_bps: 9_200,
        burst_xrun_threshold: 2,
        burst_window_ms: 2_000,
        cooldown_after_step_up_ms: 500,
        clean_callbacks_before_probe: 6,
        probe_duration_callbacks: 4,
        max_flaps_per_window: 2,
        flap_window_ms: 10_000,
        flap_lockout_ms: 5_000,
        prefer_shadow_swap: true,
    }
}

#[test]
fn presets_pass_validation_and_respect_latency_bounds() {
    let presets = [
        WatchdogPolicy::studio_low_latency(),
        WatchdogPolicy::live_stage_safe(),
        WatchdogPolicy::broadcast_ultra_stable(),
        WatchdogPolicy::mobile_power_saving(),
    ];
    for policy in presets {
        assert!(policy.validate().is_ok());
        assert!(policy.ladder.contains(policy.initial_frames));
        let init_us = BufferLadder::latency_us(policy.initial_frames, policy.sample_rate_hz);
        assert!(init_us <= policy.max_allowed_latency_us);
    }
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let err_empty = DriverEndpointId::new("");
    assert!(err_empty.is_err());
    if let Err(e) = err_empty {
        assert!(e.to_string().contains("不能为空"));
    }

    let err_bad_id = DriverEndpointId::new("bad endpoint!");
    assert!(err_bad_id.is_err());
    if let Err(e) = err_bad_id {
        assert!(e.to_string().contains("非法字符"));
    }

    let err_ladder = BufferLadder::new(vec![128, 128]);
    assert!(err_ladder.is_err());
    if let Err(e) = err_ladder {
        assert!(e.to_string().contains("严格递增"));
    }

    let mut bad_policy = fast_test_policy();
    bad_policy.sample_rate_hz = 12_345;
    let err_rate = bad_policy.validate();
    assert!(err_rate.is_err());
    if let Err(e) = err_rate {
        assert!(e.to_string().contains("赫兹"));
    }

    let id = must_ok(DriverEndpointId::new("win_shared"));
    let shared_policy = WatchdogPolicy::studio_low_latency();
    let err_floor = EndpointWatchdog::new(id, DriverBackendKind::WasapiShared, shared_policy);
    assert!(err_floor.is_err());
    if let Err(e) = err_floor {
        assert!(e.to_string().contains("安全下限"));
    }
}

#[test]
fn monotonic_sequence_and_timestamp_enforced() {
    let id = must_ok(DriverEndpointId::new("asio:main"));
    let mut wd = must_ok(EndpointWatchdog::new(
        id,
        DriverBackendKind::Asio,
        fast_test_policy(),
    ));
    let s1 = CallbackTelemetry::healthy_sample(10, 1_000, 64, 48_000, 400);
    assert!(wd.ingest_callback(s1).is_ok());

    let s_dup_seq = CallbackTelemetry::healthy_sample(10, 1_005, 64, 48_000, 400);
    match wd.ingest_callback(s_dup_seq) {
        Err(WatchdogError::NonMonotonicCallback {
            previous_seq,
            current_seq,
        }) => {
            assert_eq!(previous_seq, 10);
            assert_eq!(current_seq, 10);
        }
        _ => assert!(false, "应拒绝非递增回调序号"),
    }

    let s_back_time = CallbackTelemetry::healthy_sample(11, 999, 64, 48_000, 400);
    match wd.ingest_callback(s_back_time) {
        Err(WatchdogError::NonMonotonicTimestamp {
            previous_ms,
            current_ms,
        }) => {
            assert_eq!(previous_ms, 1_000);
            assert_eq!(current_ms, 999);
        }
        _ => assert!(false, "应拒绝倒退时间戳"),
    }
}

#[test]
fn burst_xruns_escalate_buffer_and_trigger_cooldown() {
    let id = must_ok(DriverEndpointId::new("asio:studio-1"));
    let mut wd = must_ok(EndpointWatchdog::new(
        id,
        DriverBackendKind::Asio,
        fast_test_policy(),
    ));

    let mut s1 = CallbackTelemetry::healthy_sample(1, 100, 64, 48_000, 1_400);
    s1.xrun = Some(XRunKind::OutputUnderrun);
    let out1 = must_ok(wd.ingest_callback(s1));
    assert_eq!(out1.state, WatchdogHealthState::XRunBurst);
    assert_eq!(out1.active_frames, 64);

    let mut s2 = CallbackTelemetry::healthy_sample(2, 200, 64, 48_000, 1_450);
    s2.xrun = Some(XRunKind::OutputUnderrun);
    let out2 = must_ok(wd.ingest_callback(s2));
    assert_eq!(out2.state, WatchdogHealthState::CooldownHold);
    assert_eq!(out2.active_frames, 128);
    match out2.directive {
        RecoveryDirective::StepUpBuffer {
            from_frames,
            to_frames,
            handoff,
            ..
        } => {
            assert_eq!(from_frames, 64);
            assert_eq!(to_frames, 128);
            assert_eq!(handoff.strategy, HandoffStrategy::MuteRampSwitch);
        }
        _ => assert!(false, "第二次突发欠载应触发缓冲升档"),
    }
    assert_eq!(wd.step_up_count(), 1);
    assert_eq!(wd.total_xruns(), 2);
}

#[test]
fn callback_timeout_jumps_two_ladder_steps_within_latency_ceiling() {
    let id = must_ok(DriverEndpointId::new("coreaudio:iface"));
    let mut wd = must_ok(EndpointWatchdog::new(
        id,
        DriverBackendKind::CoreAudio,
        fast_test_policy(),
    ));

    let mut s1 = CallbackTelemetry::healthy_sample(1, 100, 64, 48_000, 2_500);
    s1.xrun = Some(XRunKind::CallbackTimeout);
    let out = must_ok(wd.ingest_callback(s1));
    assert_eq!(out.active_frames, 256);
    assert_eq!(out.state, WatchdogHealthState::CooldownHold);
    assert!(wd.audit_invariants().is_ok());
}

#[test]
fn sustained_clean_callbacks_probe_and_commit_step_down() {
    let id = must_ok(DriverEndpointId::new("jack:main"));
    let mut wd = must_ok(EndpointWatchdog::new(
        id,
        DriverBackendKind::Jack,
        fast_test_policy(),
    ));

    let mut x1 = CallbackTelemetry::healthy_sample(1, 100, 64, 48_000, 1_400);
    x1.xrun = Some(XRunKind::OutputUnderrun);
    let _ = must_ok(wd.ingest_callback(x1));
    let mut x2 = CallbackTelemetry::healthy_sample(2, 200, 64, 48_000, 1_400);
    x2.xrun = Some(XRunKind::OutputUnderrun);
    let _ = must_ok(wd.ingest_callback(x2));
    assert_eq!(wd.current_frames(), 128);
    assert_eq!(wd.state(), WatchdogHealthState::CooldownHold);

    let c1 = CallbackTelemetry::healthy_sample(3, 800, 128, 48_000, 600);
    let out_c1 = must_ok(wd.ingest_callback(c1));
    assert_eq!(out_c1.state, WatchdogHealthState::StabilizingProbe);

    let mut seq = 4u64;
    let mut ts = 810u64;
    let mut began_probe = false;
    while seq <= 12 {
        let sample = CallbackTelemetry::healthy_sample(seq, ts, wd.current_frames(), 48_000, 450);
        let out = must_ok(wd.ingest_callback(sample));
        if matches!(
            out.directive,
            RecoveryDirective::BeginStepDownProbe {
                from_frames: 128,
                probe_frames: 64,
                ..
            }
        ) {
            began_probe = true;
            break;
        }
        seq += 1;
        ts += 10;
    }
    assert!(began_probe);
    assert_eq!(wd.state(), WatchdogHealthState::StepDownProbing);
    assert_eq!(wd.current_frames(), 64);

    let mut committed = false;
    for _ in 0..4 {
        seq += 1;
        ts += 10;
        let sample = CallbackTelemetry::healthy_sample(seq, ts, 64, 48_000, 400);
        let out = must_ok(wd.ingest_callback(sample));
        if matches!(
            out.directive,
            RecoveryDirective::CommitStepDown {
                committed_frames: 64
            }
        ) {
            committed = true;
        }
    }
    assert!(committed);
    assert_eq!(wd.state(), WatchdogHealthState::Healthy);
    assert_eq!(wd.current_frames(), 64);
    assert_eq!(wd.step_down_count(), 1);
}

#[test]
fn xrun_during_step_down_probe_rolls_back_and_locks_flapping() {
    let id = must_ok(DriverEndpointId::new("pipewire:usb"));
    let mut wd = must_ok(EndpointWatchdog::new(
        id,
        DriverBackendKind::PipeWire,
        fast_test_policy(),
    ));

    let mut x1 = CallbackTelemetry::healthy_sample(1, 100, 64, 48_000, 1_400);
    x1.xrun = Some(XRunKind::OutputUnderrun);
    let _ = must_ok(wd.ingest_callback(x1));
    let mut x2 = CallbackTelemetry::healthy_sample(2, 200, 64, 48_000, 1_400);
    x2.xrun = Some(XRunKind::OutputUnderrun);
    let _ = must_ok(wd.ingest_callback(x2));
    assert_eq!(wd.current_frames(), 128);

    let mut seq = 3u64;
    let mut ts = 800u64;
    while wd.state() != WatchdogHealthState::StepDownProbing && seq < 20 {
        let s = CallbackTelemetry::healthy_sample(seq, ts, wd.current_frames(), 48_000, 400);
        let _ = must_ok(wd.ingest_callback(s));
        seq += 1;
        ts += 10;
    }
    assert_eq!(wd.state(), WatchdogHealthState::StepDownProbing);
    assert_eq!(wd.current_frames(), 64);

    let mut fail = CallbackTelemetry::healthy_sample(seq, ts, 64, 48_000, 1_500);
    fail.xrun = Some(XRunKind::OutputUnderrun);
    let out = must_ok(wd.ingest_callback(fail));
    match out.directive {
        RecoveryDirective::RollbackStepDown {
            from_frames,
            restored_frames,
            ..
        } => {
            assert_eq!(from_frames, 64);
            assert_eq!(restored_frames, 128);
        }
        _ => assert!(false, "试探期发生欠载必须立即回滚"),
    }
    assert_eq!(wd.current_frames(), 128);
    assert_eq!(wd.rollback_count(), 1);
    assert!(wd.is_flap_locked(ts + 100));
}

#[test]
fn ceiling_exhaustion_enters_fault_fallback() {
    let mut policy = fast_test_policy();
    policy.initial_frames = 512;
    policy.max_allowed_latency_us = 11_000;
    let id = must_ok(DriverEndpointId::new("alsa:hw0"));
    let mut wd = must_ok(EndpointWatchdog::new(id, DriverBackendKind::Alsa, policy));

    let mut s1 = CallbackTelemetry::healthy_sample(1, 100, 512, 48_000, 12_000);
    s1.xrun = Some(XRunKind::CallbackTimeout);
    let out = must_ok(wd.ingest_callback(s1));
    assert_eq!(out.state, WatchdogHealthState::FaultFallback);
    match out.directive {
        RecoveryDirective::EnterFaultFallback { safe_frames, .. } => {
            assert_eq!(safe_frames, 512);
        }
        _ => assert!(false, "达到延迟上限且持续欠载应进入故障兜底保护"),
    }
}

#[test]
fn attribution_identifies_plugin_irq_clock_and_page_fault_causes() {
    let metrics = JitterWindowMetrics {
        sample_count: 16,
        budget_us: 1_333,
        p50_exec_us: 600,
        p95_exec_us: 1_100,
        p99_exec_us: 1_300,
        max_exec_us: 1_500,
        mad_interval_us: 40,
        ewma_utilization_bps: 7_800,
        peak_utilization_bps: 11_252,
        xrun_count_in_window: 1,
    };

    let mut plugin_sample = CallbackTelemetry::healthy_sample(1, 100, 64, 48_000, 1_250);
    plugin_sample.plugin_peak_us = 1_100;
    let plugin_report =
        build_attribution_report(&plugin_sample, &metrics, Some(XRunKind::OutputUnderrun));
    assert_eq!(
        plugin_report.primary_factor,
        AttributionFactor::PluginLoadAnomaly
    );
    assert!(plugin_report.summary_zh.contains("单插件耗时异常"));

    let mut clock_sample = CallbackTelemetry::healthy_sample(2, 200, 64, 48_000, 500);
    clock_sample.clock_drift_ppm = -180;
    let clock_report =
        build_attribution_report(&clock_sample, &metrics, Some(XRunKind::ClockDiscontinuity));
    assert_eq!(
        clock_report.primary_factor,
        AttributionFactor::ClockDriftMismatch
    );

    let mut pf_sample = CallbackTelemetry::healthy_sample(3, 300, 64, 48_000, 500);
    pf_sample.page_faults = 5;
    let pf_report = build_attribution_report(&pf_sample, &metrics, Some(XRunKind::OutputUnderrun));
    assert_eq!(
        pf_report.primary_factor,
        AttributionFactor::PageFaultOrAlloc
    );

    let mut usb_sample = CallbackTelemetry::healthy_sample(4, 400, 64, 48_000, 500);
    usb_sample.usb_irq_delay_us = 700;
    let usb_report = build_attribution_report(&usb_sample, &metrics, Some(XRunKind::DuplexSlip));
    assert_eq!(
        usb_report.primary_factor,
        AttributionFactor::UsbIrqContention
    );
}

#[test]
fn coordinator_snapshot_round_trip_and_tamper_detection() {
    let mut coord = XRunWatchdogCoordinator::new();
    let id1 = must_ok(DriverEndpointId::new("asio:primary"));
    let id2 = must_ok(DriverEndpointId::new("coreaudio:monitor"));
    assert!(
        coord
            .register_endpoint(
                id1.clone(),
                DriverBackendKind::Asio,
                WatchdogPolicy::studio_low_latency()
            )
            .is_ok()
    );
    assert!(
        coord
            .register_endpoint(
                id2.clone(),
                DriverBackendKind::CoreAudio,
                WatchdogPolicy::live_stage_safe()
            )
            .is_ok()
    );
    assert!(
        coord
            .register_endpoint(
                id1.clone(),
                DriverBackendKind::Asio,
                WatchdogPolicy::studio_low_latency()
            )
            .is_err()
    );

    let mut x1 = CallbackTelemetry::healthy_sample(1, 100, 64, 48_000, 1_500);
    x1.xrun = Some(XRunKind::OutputUnderrun);
    assert!(coord.ingest_for_endpoint(&id1, x1).is_ok());

    let c2 = CallbackTelemetry::healthy_sample(1, 100, 128, 48_000, 800);
    assert!(coord.ingest_for_endpoint(&id2, c2).is_ok());
    assert!(coord.audit_all_invariants().is_ok());

    let fp_before = coord.deterministic_fingerprint_fnv1a64();
    let encoded = coord.encode_snapshot();
    let decoded = must_ok(XRunWatchdogCoordinator::decode_snapshot(&encoded));
    let fp_after = decoded.deterministic_fingerprint_fnv1a64();
    assert_eq!(fp_before, fp_after);
    assert_eq!(decoded.endpoint_ids().len(), 2);

    let summary = decoded.render_chinese_health_summary();
    assert!(summary.contains("asio:primary"));
    assert!(summary.contains("coreaudio:monitor"));

    let tampered = encoded.replace("asio:primary", "asio:tamperd");
    match XRunWatchdogCoordinator::decode_snapshot(&tampered) {
        Err(WatchdogError::SnapshotChecksumMismatch { .. }) => {}
        _ => assert!(false, "篡改快照后必须触发校验和不匹配错误"),
    }

    assert!(coord.unregister_endpoint(&id2).is_ok());
    assert!(coord.unregister_endpoint(&id2).is_err());
}

#[test]
fn jitter_warning_triggers_on_high_utilization_and_recovers() {
    let id = must_ok(DriverEndpointId::new("wasapi:excl"));
    let mut wd = must_ok(EndpointWatchdog::new(
        id,
        DriverBackendKind::WasapiExclusive,
        fast_test_policy(),
    ));

    let high = CallbackTelemetry::healthy_sample(1, 100, 64, 48_000, 1_100);
    let out1 = must_ok(wd.ingest_callback(high));
    assert_eq!(out1.state, WatchdogHealthState::JitterWarning);
    assert!(matches!(
        out1.directive,
        RecoveryDirective::EmitWarningOnly { .. }
    ));

    for idx in 2..=12 {
        let calm = CallbackTelemetry::healthy_sample(idx, 100 + idx * 10, 64, 48_000, 300);
        let _ = must_ok(wd.ingest_callback(calm));
    }
    assert_eq!(wd.state(), WatchdogHealthState::Healthy);
    assert_eq!(wd.current_frames(), 64);
}
