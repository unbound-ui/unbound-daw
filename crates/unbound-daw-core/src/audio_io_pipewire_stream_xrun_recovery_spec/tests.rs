use super::{
    AdaptiveQuantumPolicy, PipewireXrunController, PipewireXrunError, QuantumChangeAction,
    QuantumLadder, ResyncStrategy, StreamHealthState, XrunDirection, XrunEvent, XrunSeverity,
    apply_declick_fade_slice, classify_xrun_severity, compute_cosine_half_fade_gain,
    cycle_budget_us, plan_declick_resync,
};

fn build_event(
    sequence: u64,
    timestamp_us: u64,
    direction: XrunDirection,
    missing_frames: u32,
    elapsed_us: f64,
    quantum_frames: u32,
) -> XrunEvent {
    let budget_us = cycle_budget_us(48_000, quantum_frames).unwrap_or(2_666.666);
    XrunEvent {
        sequence,
        timestamp_us,
        direction,
        missing_or_excess_frames: missing_frames,
        cycle_elapsed_us: elapsed_us,
        cycle_budget_us: budget_us,
        quantum_frames,
    }
}

#[test]
fn quantum_ladder_validation_and_navigation() {
    let ladder = match QuantumLadder::standard_realtime() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "创建标准量子阶梯失败: {err}");
            return;
        }
    };
    assert_eq!(ladder.min_quantum(), 64);
    assert_eq!(ladder.max_quantum(), 2048);
    assert_eq!(ladder.next_higher(128), Some(256));
    assert_eq!(ladder.next_lower(128), Some(64));
    assert_eq!(ladder.next_higher(2048), None);
    assert_eq!(ladder.next_lower(64), None);
    assert_eq!(ladder.emergency_target(128, 1024), 512);
    assert_eq!(ladder.emergency_target(512, 1024), 1024);

    assert_eq!(
        QuantumLadder::new(vec![]),
        Err(PipewireXrunError::EmptyQuantumLadder)
    );
    assert_eq!(
        QuantumLadder::new(vec![128, 128]),
        Err(PipewireXrunError::UnsortedOrDuplicateLadder {
            previous: 128,
            current: 128
        })
    );
    assert_eq!(
        QuantumLadder::new(vec![100]),
        Err(PipewireXrunError::InvalidQuantum {
            quantum_frames: 100
        })
    );
}

#[test]
fn cycle_budget_and_severity_classification() {
    let budget = match cycle_budget_us(48_000, 128) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "计算周期预算失败: {err}");
            return;
        }
    };
    assert!((budget - 2_666.666_666_666_666_5).abs() < 1e-6);
    assert_eq!(
        cycle_budget_us(4_000, 128),
        Err(PipewireXrunError::InvalidSampleRate { rate_hz: 4_000 })
    );

    assert_eq!(classify_xrun_severity(16, 128, 0.3), XrunSeverity::Minor);
    assert_eq!(classify_xrun_severity(64, 128, 0.7), XrunSeverity::Moderate);
    assert_eq!(classify_xrun_severity(128, 128, 1.4), XrunSeverity::Severe);
    assert_eq!(
        classify_xrun_severity(300, 128, 2.5),
        XrunSeverity::Critical
    );
}

#[test]
fn declick_resync_plan_and_fade_processing() {
    let severe_plan = match plan_declick_resync(
        XrunDirection::Underrun,
        XrunSeverity::Severe,
        48_000,
        128,
        128,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "生成严重级别重同步方案失败: {err}");
            return;
        }
    };
    assert_eq!(severe_plan.strategy, ResyncStrategy::ZeroCrossingFade);
    assert!(severe_plan.apply_dc_trim);
    assert_eq!(severe_plan.ring_slip_frames, -128);

    let critical_plan = match plan_declick_resync(
        XrunDirection::Overrun,
        XrunSeverity::Critical,
        48_000,
        128,
        256,
    ) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "生成危急级别重同步方案失败: {err}");
            return;
        }
    };
    assert_eq!(critical_plan.strategy, ResyncStrategy::HardMuteThenRamp);
    assert!(critical_plan.mute_hold_frames > 0);
    assert_eq!(critical_plan.ring_slip_frames, 256);

    assert!(compute_cosine_half_fade_gain(0, 64, true).abs() < 1e-9);
    assert!((compute_cosine_half_fade_gain(64, 64, true) - 1.0).abs() < 1e-9);
    assert!((compute_cosine_half_fade_gain(0, 64, false) - 1.0).abs() < 1e-9);
    assert!(compute_cosine_half_fade_gain(64, 64, false).abs() < 1e-9);

    let mut buffer = vec![1.0f32; 16];
    let applied = match apply_declick_fade_slice(&mut buffer, 8, true) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "应用淡入窗口失败: {err}");
            return;
        }
    };
    assert_eq!(applied, 8);
    assert!(buffer[0].abs() < 1e-6);
    assert!((buffer[15] - 1.0).abs() < 1e-6);
}

#[test]
fn adaptive_step_up_emergency_fallback_and_pin_lock() {
    let policy = match AdaptiveQuantumPolicy::default_for_sample_rate(48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "构建默认策略失败: {err}");
            return;
        }
    };
    let mut ctrl = match PipewireXrunController::new(policy, 128) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化控制器失败: {err}");
            return;
        }
    };

    let d1 = ctrl.record_xrun(build_event(
        1,
        100_000,
        XrunDirection::Underrun,
        16,
        900.0,
        128,
    ));
    assert!(matches!(d1, Ok(ref d) if d.action == QuantumChangeAction::Hold));
    let d2 = ctrl.record_xrun(build_event(
        2,
        200_000,
        XrunDirection::Overrun,
        16,
        950.0,
        128,
    ));
    assert!(matches!(d2, Ok(ref d) if d.action == QuantumChangeAction::Hold));
    let d3 = ctrl.record_xrun(build_event(
        3,
        300_000,
        XrunDirection::Underrun,
        24,
        1_100.0,
        128,
    ));
    match d3 {
        Ok(decision) => {
            assert_eq!(decision.action, QuantumChangeAction::StepUp);
            assert_eq!(decision.previous_quantum, 128);
            assert_eq!(decision.next_quantum, 256);
            assert_eq!(decision.health_state, StreamHealthState::Recovering);
        }
        Err(err) => assert!(false, "触发升档失败: {err}"),
    }

    let emergency = ctrl.record_xrun(build_event(
        4,
        400_000,
        XrunDirection::GraphStall,
        600,
        12_000.0,
        256,
    ));
    match emergency {
        Ok(decision) => {
            assert_eq!(decision.action, QuantumChangeAction::EmergencyFallback);
            assert_eq!(decision.next_quantum, 1024);
            assert_eq!(decision.health_state, StreamHealthState::Faulted);
        }
        Err(err) => assert!(false, "触发紧急降级失败: {err}"),
    }

    ctrl.set_quantum_pin(true);
    let pinned = ctrl.record_xrun(build_event(
        5,
        500_000,
        XrunDirection::DriverLate,
        3000,
        50_000.0,
        1024,
    ));
    match pinned {
        Ok(decision) => {
            assert_eq!(decision.action, QuantumChangeAction::PinLocked);
            assert_eq!(decision.next_quantum, 1024);
        }
        Err(err) => assert!(false, "锁定模式测试失败: {err}"),
    }
}

#[test]
fn adaptive_step_down_after_clean_window_and_telemetry() {
    let mut policy = match AdaptiveQuantumPolicy::default_for_sample_rate(48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "构建默认策略失败: {err}");
            return;
        }
    };
    policy.step_down_clean_cycles = 4;
    policy.cooldown_cycles = 2;

    let mut ctrl = match PipewireXrunController::new(policy, 512) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化控制器失败: {err}");
            return;
        }
    };
    ctrl.flag_node(String::from("alsa_output.pci-0000_00_1f.3"));

    let mut last_action = QuantumChangeAction::Hold;
    for cycle in 1..=4u64 {
        let decision = match ctrl.record_clean_cycle(cycle, cycle * 100_000, 3_000.0) {
            Ok(value) => value,
            Err(err) => {
                assert!(false, "记录正常周期失败: {err}");
                return;
            }
        };
        last_action = decision.action;
    }
    assert_eq!(last_action, QuantumChangeAction::StepDown);
    assert_eq!(ctrl.current_quantum(), 256);

    let snapshot = ctrl.telemetry_snapshot(500_000);
    assert_eq!(snapshot.total_step_downs, 1);
    assert_eq!(snapshot.window_stats.total_events, 0);
    assert!(
        snapshot
            .flagged_nodes
            .contains("alsa_output.pci-0000_00_1f.3")
    );
}

#[test]
fn rejects_regressing_timestamps_and_invalid_timings() {
    let policy = match AdaptiveQuantumPolicy::default_for_sample_rate(48_000) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "构建默认策略失败: {err}");
            return;
        }
    };
    let mut ctrl = match PipewireXrunController::new(policy, 128) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "初始化控制器失败: {err}");
            return;
        }
    };
    assert!(ctrl.record_clean_cycle(1, 500_000, 500.0).is_ok());
    assert_eq!(
        ctrl.record_clean_cycle(2, 400_000, 500.0),
        Err(PipewireXrunError::InvalidEventTimestamp {
            event_us: 400_000,
            last_us: 500_000
        })
    );
    assert!(matches!(
        ctrl.record_clean_cycle(3, 600_000, f64::NAN),
        Err(PipewireXrunError::InvalidCycleTiming { .. })
    ));
}
