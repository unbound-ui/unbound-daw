use super::*;

fn ensure(condition: bool, message: &str) -> Result<(), String> {
    if condition {
        Ok(())
    } else {
        Err(String::from(message))
    }
}

fn map_err<T, E: fmt::Display>(res: Result<T, E>, context: &str) -> Result<T, String> {
    res.map_err(|err| format!("{}：{}", context, err))
}

fn make_switch(
    buffer_index: AsioBufferIndex,
    sample_position: u64,
    system_time_ns: u64,
    callback_duration_ns: u64,
    output_ready_signaled: bool,
    direct_process: bool,
) -> DoubleBufferSwitchInput {
    DoubleBufferSwitchInput {
        buffer_index,
        direct_process,
        sample_position,
        system_time_ns,
        callback_duration_ns,
        output_ready_signaled,
    }
}

fn sample_latency_input(output_ready_supported: bool) -> AsioLatencyInput {
    AsioLatencyInput {
        sample_rate_hz: 48_000,
        buffer_size_frames: 128,
        driver_input_latency_frames: 128,
        driver_output_latency_frames: 128,
        adc_converter_extra_frames: 24,
        dac_converter_extra_frames: 24,
        safety_offset_frames: 32,
        plugin_delay_compensation_frames: 64,
        output_ready_supported,
    }
}

fn pow2_caps() -> AsioBufferSizeCaps {
    AsioBufferSizeCaps {
        min_size_frames: 64,
        max_size_frames: 1024,
        preferred_size_frames: 128,
        granularity: -1,
    }
}

#[test]
fn test_double_buffer_flip_contract_and_anomalies() -> Result<(), String> {
    let mut contract = map_err(
        DoubleBufferFlipContract::new(48_000, 128, true, 2_000),
        "创建双缓冲契约失败",
    )?;
    let period_ns = contract.nominal_period_ns();
    ensure(period_ns == 2_666_666, "名义周期计算误差")?;

    let first = map_err(
        contract.evaluate_switch(&make_switch(
            AsioBufferIndex::BufferA,
            0,
            10_000_000,
            900_000,
            true,
            true,
        )),
        "首次回调失败",
    )?;
    let second = map_err(
        contract.evaluate_switch(&make_switch(
            AsioBufferIndex::BufferB,
            128,
            10_000_000 + period_ns,
            950_000,
            true,
            true,
        )),
        "二次回调失败",
    )?;
    ensure(
        first.index_flipped_properly
            && first.anomalies.is_empty()
            && second.index_flipped_properly
            && second.anomalies.is_empty(),
        "正常双缓冲翻转不应产生异常",
    )?;

    let bad = map_err(
        contract.evaluate_switch(&make_switch(
            AsioBufferIndex::BufferB,
            384,
            10_000_000 + period_ns * 2 + 1_200_000,
            1_100_000,
            false,
            false,
        )),
        "异常回调评估失败",
    )?;
    ensure(!bad.index_flipped_properly, "重复索引 B 应判定为未翻转")?;
    for expected in [
        BufferFlipAnomaly::DuplicateIndex,
        BufferFlipAnomaly::SamplePositionGap,
        BufferFlipAnomaly::ExcessivePeriodJitter,
        BufferFlipAnomaly::MissingOutputReadySignal,
        BufferFlipAnomaly::NonDirectProcessFallback,
    ] {
        ensure(bad.anomalies.contains(&expected), "缺少预期翻转异常标记")?;
    }
    let report = contract.report();
    ensure(
        report.total_switches == 3 && report.valid_flips == 2 && report.duplicate_index_count == 1,
        "双缓冲汇总统计不匹配",
    )
}

#[test]
fn test_double_buffer_monotonicity_and_index_errors() -> Result<(), String> {
    if let Err(err) = AsioBufferIndex::from_u8(2) {
        ensure(
            err.to_string().contains("仅允许 0 或 1"),
            "中文错误文案缺失",
        )?;
    } else {
        return Err(String::from("索引 2 必须报错"));
    }

    let mut contract = map_err(
        DoubleBufferFlipContract::new(48_000, 128, false, 2_000),
        "创建契约失败",
    )?;
    map_err(
        contract.evaluate_switch(&make_switch(
            AsioBufferIndex::BufferA,
            512,
            20_000_000,
            500_000,
            false,
            true,
        )),
        "基准回调失败",
    )?;
    let ts_err = contract.evaluate_switch(&make_switch(
        AsioBufferIndex::BufferB,
        640,
        19_000_000,
        500_000,
        false,
        true,
    ));
    let pos_err = contract.evaluate_switch(&make_switch(
        AsioBufferIndex::BufferB,
        256,
        22_666_666,
        500_000,
        false,
        true,
    ));
    ensure(
        matches!(
            ts_err,
            Err(AsioBufferSwitchError::MonotonicityViolation { .. })
        ) && matches!(
            pos_err,
            Err(AsioBufferSwitchError::MonotonicityViolation { .. })
        ),
        "时间戳与采样位置倒退必须报错",
    )
}

#[test]
fn test_callback_timeout_tiers_and_stats() -> Result<(), String> {
    let mut monitor = map_err(
        CallbackTimingMonitor::new(48_000, 128, CallbackTimeoutConfig::default()),
        "创建超时监控器失败",
    )?;
    let v1 = monitor.record_callback(1_000_000);
    let v2 = monitor.record_callback(2_100_000);
    let v3 = monitor.record_callback(2_500_000);
    let v4 = monitor.record_callback(3_200_000);
    let v5 = monitor.record_callback(9_000_000);
    let stats = monitor.stats();
    ensure(
        v1.tier == CallbackDeadlineTier::Nominal
            && v2.tier == CallbackDeadlineTier::Warning
            && v3.tier == CallbackDeadlineTier::Critical
            && v4.tier == CallbackDeadlineTier::OverrunDeadline
            && v5.tier == CallbackDeadlineTier::WatchdogStall
            && v5.consecutive_overruns == 2
            && stats.sample_count == 5
            && stats.p50_ns == 2_500_000
            && stats.max_ns == 9_000_000,
        "五级超时判定或分位数统计不匹配",
    )
}

#[test]
fn test_round_trip_latency_and_compliance() -> Result<(), String> {
    let with_ready = map_err(
        calculate_asio_round_trip_latency(&sample_latency_input(true)),
        "计算支持输出就绪延迟失败",
    )?;
    let without_ready = map_err(
        calculate_asio_round_trip_latency(&sample_latency_input(false)),
        "计算不支持输出就绪延迟失败",
    )?;
    let compliance = map_err(
        evaluate_latency_compliance(&sample_latency_input(false), 10.0, 400_000),
        "评估延迟合规失败",
    )?;
    ensure(
        with_ready.output_ready_penalty_frames == 0
            && without_ready.output_ready_penalty_frames == 128
            && without_ready.total_round_trip_frames == with_ready.total_round_trip_frames + 128
            && !compliance.within_target_budget
            && compliance.monitoring_tier == MonitoringLatencyTier::StandardMonitoring
            && compliance.recommended_safety_offset_frames >= 28,
        "RTL 计算或延迟合规分级不符合预期",
    )
}

#[test]
fn test_seamless_reset_fsm_and_rt_thread_guard() -> Result<(), String> {
    let mut fsm = map_err(
        AsioResetStateMachine::new(SeamlessResetConfig::default()),
        "创建状态机失败",
    )?;
    for st in [
        AsioDriverState::Initialized,
        AsioDriverState::Prepared,
        AsioDriverState::Running,
    ] {
        map_err(fsm.transition_lifecycle(st), "生命周期切换失败")?;
    }
    let lat_out = map_err(
        fsm.on_selector_event(AsioSelectorEvent::LatenciesChanged, 1_000, true),
        "延迟变更事件失败",
    )?;
    ensure(
        lat_out.directive == ResetDirective::RefreshLatenciesOnly && fsm.latency_dirty(),
        "延迟变更应标记无中断刷新",
    )?;
    fsm.acknowledge_latency_refresh();

    let reset_ev = map_err(
        fsm.on_selector_event(AsioSelectorEvent::ResetRequest, 2_000, true),
        "重置事件失败",
    )?;
    let fade_out = map_err(fsm.advance_fade_out_block(128), "淡出失败")?;
    let forbidden = fsm.execute_control_thread_rebuild(true);
    let rebuilt = map_err(
        fsm.execute_control_thread_rebuild(false),
        "控制线程重建失败",
    )?;
    let resumed = map_err(fsm.advance_fade_in_block(128), "淡入失败")?;

    ensure(
        reset_ev.state == AsioDriverState::FadingOutForReset
            && fade_out.state == AsioDriverState::Resetting
            && matches!(
                forbidden,
                Err(AsioBufferSwitchError::RealtimeThreadResetForbidden { .. })
            )
            && rebuilt.state == AsioDriverState::FadingInAfterReset
            && resumed.state == AsioDriverState::Running
            && fsm.completed_seamless_resets() == 1,
        "无缝重置状态机流转或实时线程禁令校验失败",
    )
}

#[test]
fn test_resync_escalation_within_window() -> Result<(), String> {
    let mut fsm = map_err(
        AsioResetStateMachine::new(SeamlessResetConfig {
            fade_out_frames: 64,
            fade_in_frames: 64,
            resync_escalation_threshold: 3,
            resync_escalation_window_ms: 4_000,
            max_audit_entries: 32,
        }),
        "创建状态机失败",
    )?;
    for st in [
        AsioDriverState::Initialized,
        AsioDriverState::Prepared,
        AsioDriverState::Running,
    ] {
        map_err(fsm.transition_lifecycle(st), "启动状态机失败")?;
    }
    let r1 = map_err(
        fsm.on_selector_event(AsioSelectorEvent::ResyncRequest, 1_000, true),
        "第 1 次重同步失败",
    )?;
    let r2 = map_err(
        fsm.on_selector_event(AsioSelectorEvent::ResyncRequest, 2_000, true),
        "第 2 次重同步失败",
    )?;
    let r3 = map_err(
        fsm.on_selector_event(AsioSelectorEvent::ResyncRequest, 3_500, true),
        "第 3 次重同步失败",
    )?;
    ensure(
        !r1.escalated_from_resync
            && !r2.escalated_from_resync
            && r3.escalated_from_resync
            && r3.state == AsioDriverState::FadingOutForReset,
        "窗口内第 3 次重同步必须升级为异步无缝重置",
    )
}

#[test]
fn test_xrun_backoff_escalation_and_circuit_breaker() -> Result<(), String> {
    let policy = XrunBackoffPolicy {
        resync_streak_threshold: 2,
        step_up_streak_threshold: 3,
        sliding_window_ms: 10_000,
        sliding_window_step_up_score: 25,
        base_cooldown_ms: 500,
        max_cooldown_ms: 2_000,
        max_self_heal_attempts: 2,
        recovery_stable_callbacks: 4,
    };
    let mut tracker = map_err(XrunBackoffTracker::new(policy), "创建退避器失败")?;
    let events = [
        (
            1_000,
            XrunSeverity::SoftUnderrun,
            XrunCause::CallbackOverrun,
            128,
        ),
        (
            1_010,
            XrunSeverity::SoftUnderrun,
            XrunCause::CallbackOverrun,
            128,
        ),
        (
            1_020,
            XrunSeverity::SoftUnderrun,
            XrunCause::CallbackOverrun,
            128,
        ),
        (
            1_200,
            XrunSeverity::HardDropout,
            XrunCause::DuplicateBufferIndex,
            128,
        ),
        (
            1_600,
            XrunSeverity::HardDropout,
            XrunCause::DuplicateBufferIndex,
            128,
        ),
        (
            3_000,
            XrunSeverity::FatalStall,
            XrunCause::WatchdogTimeout,
            256,
        ),
    ];
    let decisions: Vec<XrunBackoffDecision> = events
        .into_iter()
        .map(|(timestamp_ms, severity, cause, dropped_frames)| {
            tracker.record_xrun(XrunEvent {
                timestamp_ms,
                severity,
                cause,
                dropped_frames,
            })
        })
        .collect();
    ensure(
        decisions[0].action == SelfHealingAction::MonitorOnly
            && decisions[1].action == SelfHealingAction::RequestResync
            && decisions[2].action == SelfHealingAction::StepUpBufferAndReset
            && decisions[2].backoff_cooldown_ms == 500
            && decisions[3].action == SelfHealingAction::CooldownHold
            && decisions[4].action == SelfHealingAction::StepUpBufferAndReset
            && decisions[4].backoff_cooldown_ms == 1_000
            && decisions[5].action == SelfHealingAction::TripFaultCircuitBreaker
            && tracker.summary().total_dropped_frames == 896,
        "XRun 分级退避与熔断决策序列不符合预期",
    )
}

#[test]
fn test_buffer_negotiator_granularity_and_oscillation_guard() -> Result<(), String> {
    let fixed = map_err(
        AsioBufferSizeCaps {
            min_size_frames: 256,
            max_size_frames: 256,
            preferred_size_frames: 256,
            granularity: 0,
        }
        .enumerate_valid_sizes(),
        "固定粒度枚举失败",
    )?;
    let linear = map_err(
        AsioBufferSizeCaps {
            min_size_frames: 64,
            max_size_frames: 256,
            preferred_size_frames: 128,
            granularity: 64,
        }
        .enumerate_valid_sizes(),
        "线性粒度枚举失败",
    )?;
    let mut negotiator = map_err(
        AsioBufferNegotiator::new(pow2_caps(), 5_000),
        "创建协商器失败",
    )?;
    let balanced = map_err(
        negotiator.negotiate_for_preference(48_000, BufferNegotiationPreference::Balanced, 1_000),
        "均衡协商失败",
    )?;
    let up = map_err(negotiator.negotiate_step_up(48_000, 2_000), "升档失败")?;
    let blocked = negotiator.negotiate_step_down(48_000, 4_000);
    let down = map_err(negotiator.negotiate_step_down(48_000, 8_000), "降档失败")?;

    ensure(
        fixed.len() == 1
            && linear.len() == 4
            && balanced.selected_frames == 256
            && up.selected_frames == 512
            && matches!(
                blocked,
                Err(AsioBufferSwitchError::OscillationGuardActive { .. })
            )
            && down.selected_frames == 256,
        "缓冲尺寸协商或防振荡护栏校验失败",
    )
}

#[test]
fn test_coordinator_end_to_end_self_heal_and_reset() -> Result<(), String> {
    let policy = XrunBackoffPolicy {
        resync_streak_threshold: 2,
        step_up_streak_threshold: 2,
        sliding_window_ms: 10_000,
        sliding_window_step_up_score: 6,
        base_cooldown_ms: 500,
        max_cooldown_ms: 4_000,
        max_self_heal_attempts: 3,
        recovery_stable_callbacks: 5,
    };
    let mut coordinator = map_err(
        AsioBufferSwitchXrunCoordinator::new(
            sample_latency_input(true),
            pow2_caps(),
            CallbackTimeoutConfig::default(),
            SeamlessResetConfig {
                fade_out_frames: 256,
                fade_in_frames: 256,
                resync_escalation_threshold: 3,
                resync_escalation_window_ms: 5_000,
                max_audit_entries: 64,
            },
            policy,
            12.0,
            1_000,
        ),
        "创建协调器失败",
    )?;
    map_err(coordinator.start_stream(), "启动流失败")?;

    let period_ns = 2_666_666u64;
    let _ = map_err(
        coordinator.process_buffer_switch(&make_switch(
            AsioBufferIndex::BufferA,
            0,
            100_000_000,
            3_100_000,
            true,
            true,
        )),
        "第 1 次超时失败",
    )?;
    let _ = map_err(
        coordinator.process_buffer_switch(&make_switch(
            AsioBufferIndex::BufferB,
            128,
            100_000_000 + period_ns,
            3_200_000,
            true,
            true,
        )),
        "第 2 次超时失败",
    )?;
    ensure(
        coordinator.active_buffer_size_frames() == 256
            && coordinator.driver_state() == AsioDriverState::FadingOutForReset,
        "连续超时后应升档至 256 帧并进入淡出",
    )?;
    let _ = map_err(
        coordinator.process_buffer_switch(&make_switch(
            AsioBufferIndex::BufferA,
            256,
            110_000_000,
            800_000,
            true,
            true,
        )),
        "推进淡出失败",
    )?;
    map_err(
        coordinator.complete_control_thread_reset(256, 256, false),
        "控制线程重建失败",
    )?;
    let _ = map_err(
        coordinator.process_buffer_switch(&make_switch(
            AsioBufferIndex::BufferB,
            512,
            115_333_333,
            800_000,
            true,
            true,
        )),
        "推进淡入失败",
    )?;
    let report = map_err(coordinator.build_health_report(), "健康报告生成失败")?;
    ensure(
        report.driver_state == AsioDriverState::Running
            && report.completed_seamless_resets == 1
            && report.active_buffer_size_frames == 256
            && !report.diagnostics_zh.is_empty(),
        "端到端无缝重置后健康报告状态不匹配",
    )
}

#[test]
fn test_config_and_parameter_validation_errors() -> Result<(), String> {
    let bad_timeout = CallbackTimingMonitor::new(
        48_000,
        128,
        CallbackTimeoutConfig {
            warning_bps: 9_500,
            critical_bps: 9_000,
            ..CallbackTimeoutConfig::default()
        },
    );
    ensure(
        matches!(
            bad_timeout,
            Err(AsioBufferSwitchError::InvalidConfig { .. })
        ) && matches!(
            DoubleBufferFlipContract::new(4_000, 128, true, 2_000),
            Err(AsioBufferSwitchError::InvalidSampleRate { .. })
        ) && matches!(
            BufferGranularityKind::from_asio_granularity(-2),
            Err(AsioBufferSwitchError::InvalidConfig { .. })
        ),
        "参数与配置校验错误",
    )
}
