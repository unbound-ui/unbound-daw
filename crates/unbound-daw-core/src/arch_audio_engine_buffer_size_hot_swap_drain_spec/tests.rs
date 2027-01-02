use super::{
    BufferConfig, BufferPolicy, CrossfadeCurve, HotSwapCoordinator, HotSwapError, SwapOutcome,
    SwapPhase, SwapPriority, SwapReason, SwapRequest,
};

#[test]
fn buffer_config_validation_and_metrics() {
    let cfg = match BufferConfig::new(48_000, 256, 2, 3) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "预期配置创建成功: {}", err);
            return;
        }
    };
    assert_eq!(cfg.period_duration_us(), 5_333);
    assert_eq!(cfg.total_ring_frames(), 768);
    assert_eq!(cfg.ring_bytes_f32(), 768 * 2 * 4);

    assert_eq!(
        BufferConfig::new(32_000, 256, 2, 2),
        Err(HotSwapError::InvalidSampleRate { rate_hz: 32_000 })
    );
    assert_eq!(
        BufferConfig::new(48_000, 192, 2, 2),
        Err(HotSwapError::BufferSizeNotPowerOfTwo { frames: 192 })
    );
    assert_eq!(
        BufferConfig::new(48_000, 256, 0, 2),
        Err(HotSwapError::InvalidChannelCount { channels: 0 })
    );
}

#[test]
fn crossfade_curves_boundaries_and_equal_power_energy() {
    let curves = [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::CosineHalf,
        CrossfadeCurve::RaisedCosine,
    ];
    for curve in curves {
        let start = curve.evaluate(0, 128);
        let end = curve.evaluate(128, 128);
        assert!(start.is_ok());
        assert!(end.is_ok());
        if let (Ok((s_out, s_in)), Ok((e_out, e_in))) = (start, end) {
            assert!((s_out - 1.0).abs() < 1e-9);
            assert!(s_in.abs() < 1e-9);
            assert!(e_out.abs() < 1e-9);
            assert!((e_in - 1.0).abs() < 1e-9);
        }
        assert_eq!(
            curve.evaluate(0, 0),
            Err(HotSwapError::InvalidCrossfadeFrames { frames: 0 })
        );
    }

    for i in 0..=64 {
        let eval = CrossfadeCurve::EqualPower.evaluate(i, 64);
        assert!(eval.is_ok());
        if let Ok((out_g, in_g)) = eval {
            let power = out_g * out_g + in_g * in_g;
            assert!((power - 1.0).abs() < 1e-9);
        }
    }
}

#[test]
fn full_hot_swap_lifecycle_and_reclamation() {
    let mut coord = match HotSwapCoordinator::new(BufferPolicy::default()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "协调器创建失败: {}", err);
            return;
        }
    };
    let init_cfg = default_config_checked(256);
    assert!(
        coord
            .register_endpoint("main-out".to_owned(), init_cfg)
            .is_ok()
    );

    let req = SwapRequest {
        request_id: "req-001".to_owned(),
        endpoint_id: "main-out".to_owned(),
        target_buffer_frames: 512,
        reason: SwapReason::DropoutMitigation,
        priority: SwapPriority::Normal,
        crossfade_frames: Some(128),
        now_us: 1_000,
    };
    let ticket = match coord.request_swap(req) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "热切换请求失败: {}", err);
            return;
        }
    };
    assert_eq!(ticket.target_epoch, 2);
    assert_eq!(ticket.drain_initial_frames, 768);

    assert!(coord.begin_crossfade("main-out", 2, 12).is_ok());
    let mid_gain = coord.advance_crossfade("main-out", 64);
    assert!(mid_gain.is_ok());
    assert!(coord.advance_crossfade("main-out", 64).is_ok());

    assert!(coord.begin_drain("main-out").is_ok());
    assert_eq!(
        coord.commit_swap("main-out", 2_000),
        Err(HotSwapError::DrainIncomplete {
            remaining_frames: 768,
            in_flight_callbacks: 2,
        })
    );

    let done1 = coord.record_drain_progress("main-out", 512, 1, 2_500);
    assert_eq!(done1, Ok(false));
    let done2 = coord.record_drain_progress("main-out", 256, 0, 3_000);
    assert_eq!(done2, Ok(true));

    let committed = coord.commit_swap("main-out", 3_500);
    assert!(committed.is_ok());
    if let Ok(cfg) = committed {
        assert_eq!(cfg.buffer_frames, 512);
    }

    if let Some(ep) = coord.endpoint("main-out") {
        assert_eq!(ep.phase, SwapPhase::Steady);
        assert_eq!(ep.epoch, 2);
        assert_eq!(ep.committed_swaps, 1);
        assert_eq!(ep.last_outcome, Some(SwapOutcome::Committed));
    } else {
        assert!(false, "未找到主输出端点");
    }

    assert_eq!(coord.reclamation().pending_len(), 1);
    let reclaimed_none = coord.reclaim_retired("main-out", 0);
    assert_eq!(reclaimed_none.map(|v| v.len()), Ok(0));
    let reclaimed = coord.reclaim_retired("main-out", 1);
    assert_eq!(reclaimed.map(|v| v.len()), Ok(1));
    assert_eq!(coord.reclamation().reclaimed_count(), 1);
    assert_eq!(coord.reclamation().pending_len(), 0);
    assert_eq!(
        coord.reclaim_retired("main-out", 99),
        Err(HotSwapError::InvalidEpoch {
            requested: 99,
            current: 2,
        })
    );
}

#[test]
fn admission_control_idempotency_cooldown_and_emergency_bypass() {
    let policy = BufferPolicy {
        cooldown_us: 100_000,
        max_jump_ratio: 4,
        ..BufferPolicy::default()
    };
    let mut coord = match HotSwapCoordinator::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "协调器创建失败: {}", err);
            return;
        }
    };
    assert!(
        coord
            .register_endpoint("bus-a".to_owned(), default_config_checked(128))
            .is_ok()
    );

    assert_eq!(
        coord.request_swap(SwapRequest {
            request_id: "jump-too-big".to_owned(),
            endpoint_id: "bus-a".to_owned(),
            target_buffer_frames: 1024,
            reason: SwapReason::UserPreference,
            priority: SwapPriority::Normal,
            crossfade_frames: None,
            now_us: 100,
        }),
        Err(HotSwapError::BufferJumpRatioExceeded {
            from_frames: 128,
            to_frames: 1024,
            max_ratio: 4,
        })
    );

    assert!(
        coord
            .request_swap(SwapRequest {
                request_id: "r1".to_owned(),
                endpoint_id: "bus-a".to_owned(),
                target_buffer_frames: 256,
                reason: SwapReason::UserPreference,
                priority: SwapPriority::Normal,
                crossfade_frames: None,
                now_us: 1_000,
            })
            .is_ok()
    );
    assert_eq!(
        coord.request_swap(SwapRequest {
            request_id: "r1".to_owned(),
            endpoint_id: "bus-a".to_owned(),
            target_buffer_frames: 256,
            reason: SwapReason::UserPreference,
            priority: SwapPriority::Normal,
            crossfade_frames: None,
            now_us: 1_500,
        }),
        Err(HotSwapError::DuplicateRequestId {
            request_id: "r1".to_owned(),
        })
    );
    assert_eq!(
        coord.request_swap(SwapRequest {
            request_id: "r2".to_owned(),
            endpoint_id: "bus-a".to_owned(),
            target_buffer_frames: 512,
            reason: SwapReason::UserPreference,
            priority: SwapPriority::Normal,
            crossfade_frames: None,
            now_us: 1_500,
        }),
        Err(HotSwapError::SwapAlreadyInProgress {
            endpoint_id: "bus-a".to_owned(),
            current_phase: SwapPhase::PreparingNewRing,
        })
    );
    assert!(coord.trigger_rollback("bus-a", 2_000).is_ok());

    assert_eq!(
        coord.request_swap(SwapRequest {
            request_id: "r3".to_owned(),
            endpoint_id: "bus-a".to_owned(),
            target_buffer_frames: 256,
            reason: SwapReason::PowerSaving,
            priority: SwapPriority::Normal,
            crossfade_frames: None,
            now_us: 10_000,
        }),
        Err(HotSwapError::CooldownActive {
            endpoint_id: "bus-a".to_owned(),
            remaining_us: 92_000,
        })
    );

    assert!(
        coord
            .request_swap(SwapRequest {
                request_id: "r-emg".to_owned(),
                endpoint_id: "bus-a".to_owned(),
                target_buffer_frames: 1024,
                reason: SwapReason::DropoutMitigation,
                priority: SwapPriority::Emergency,
                crossfade_frames: None,
                now_us: 10_000,
            })
            .is_ok()
    );
}

#[test]
fn timeout_underrun_rollback_and_fault_recovery() {
    let policy = BufferPolicy {
        drain_timeout_us: 1_000,
        max_underruns_before_rollback: 2,
        ..BufferPolicy::default()
    };
    let mut coord = match HotSwapCoordinator::new(policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "协调器创建失败: {}", err);
            return;
        }
    };
    assert!(
        coord
            .register_endpoint("monitor".to_owned(), default_config_checked(64))
            .is_ok()
    );
    assert!(
        coord
            .request_swap(SwapRequest {
                request_id: "t1".to_owned(),
                endpoint_id: "monitor".to_owned(),
                target_buffer_frames: 128,
                reason: SwapReason::LowLatencyMonitoring,
                priority: SwapPriority::High,
                crossfade_frames: Some(32),
                now_us: 5_000,
            })
            .is_ok()
    );
    assert!(coord.begin_crossfade("monitor", 1, 0).is_ok());
    assert!(coord.begin_drain("monitor").is_ok());

    assert_eq!(coord.record_underrun("monitor", 2), Ok(2));
    assert_eq!(
        coord.record_underrun("monitor", 1),
        Err(HotSwapError::UnderrunThresholdExceeded {
            observed: 3,
            max_allowed: 2,
        })
    );
    assert_eq!(
        coord.record_drain_progress("monitor", 10, 0, 7_000),
        Err(HotSwapError::DrainTimeoutExceeded {
            elapsed_us: 2_000,
            timeout_us: 1_000,
        })
    );

    assert!(coord.enter_fault_fallback("monitor").is_ok());
    let recovered = coord.complete_fault_recovery("monitor", 7_500);
    assert!(recovered.is_ok());
    if let Ok(cfg) = recovered {
        assert_eq!(cfg.buffer_frames, 64);
    }
    if let Some(ep) = coord.endpoint("monitor") {
        assert_eq!(ep.fault_fallback_count, 1);
        assert_eq!(ep.last_outcome, Some(SwapOutcome::FaultRecovered));
    } else {
        assert!(false, "未找到监听端点");
    }
}

#[test]
fn invariants_checksum_determinism_and_chinese_diagnostics() {
    let mut c1 = match HotSwapCoordinator::new(BufferPolicy::default()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "协调器创建失败: {}", err);
            return;
        }
    };
    let mut c2 = match HotSwapCoordinator::new(BufferPolicy::default()) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "协调器创建失败: {}", err);
            return;
        }
    };
    assert!(
        c1.register_endpoint("alpha".to_owned(), default_config_checked(128))
            .is_ok()
    );
    assert!(
        c1.register_endpoint("beta".to_owned(), default_config_checked(256))
            .is_ok()
    );
    assert!(
        c2.register_endpoint("beta".to_owned(), default_config_checked(256))
            .is_ok()
    );
    assert!(
        c2.register_endpoint("alpha".to_owned(), default_config_checked(128))
            .is_ok()
    );

    assert_eq!(c1.state_checksum(), c2.state_checksum());
    let report = c1.audit_invariants();
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.endpoint_count, 2);
        assert_eq!(r.busy_endpoints, 0);
        assert!(r.healthy);
    }
    let summary = c1.diagnostic_summary();
    assert!(summary.contains("热切换协调器状态"));
    assert!(summary.contains("alpha"));
    assert!(summary.contains("beta"));
    assert!(summary.contains("稳态运行"));
}

fn default_config_checked(frames: u32) -> BufferConfig {
    BufferConfig {
        sample_rate_hz: 48_000,
        buffer_frames: frames,
        channels: 2,
        ring_periods: 3,
    }
}
