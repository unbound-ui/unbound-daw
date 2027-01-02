use super::{
    AlertSeverity, BncElectricalReading, BncTerminationStatus, ClockMultiplier,
    ClockSourceTopology, JitterAnalyzer, JitterGrade, NominalSampleRate, SrcInterventionMode,
    SyncEventKind, SyncLockState, WordClockMonitorConfig, WordClockObservation,
    WordClockSyncMonitor, detect_clock_rate_and_multiplier,
};

#[test]
fn test_nominal_lock_48k_bnc_75ohm_clean_signal() -> Result<(), String> {
    let config = WordClockMonitorConfig::studio_default(
        ClockSourceTopology::WordClockBnc,
        NominalSampleRate::Hz48000,
    );
    let mut monitor =
        WordClockSyncMonitor::new(config).map_err(|e| format!("初始化监测器失败：{e}"))?;

    let frame = monitor
        .ingest_observation(WordClockObservation {
            timestamp_ms: 1000,
            bnc_reading: BncElectricalReading::nominal_75ohm(),
            measured_pulse_hz: 48_000.12,
            jitter_sample_ps: 28.0,
        })
        .map_err(|e| format!("输入正常观测帧失败：{e}"))?;

    assert_eq!(
        frame.lock_state,
        SyncLockState::Locked,
        "48kHz 正常 75 欧姆信号应稳定锁定"
    );
    assert_eq!(
        frame.active_topology,
        ClockSourceTopology::WordClockBnc,
        "正常锁定时应保持外置 BNC 时钟拓扑"
    );
    assert_eq!(
        frame.termination_status,
        BncTerminationStatus::Terminated75Ohm,
        "75 欧姆标准端接应判定为健康"
    );
    assert_eq!(
        frame.src_decision.mode,
        SrcInterventionMode::Bypassed,
        "正常锁定时 SRC 必须旁路直通"
    );
    assert_eq!(
        frame.jitter_stats.grade,
        JitterGrade::ReferenceLow,
        "28ps 抖动应归类为参考级超低抖动"
    );
    let summary = monitor.diagnostics_summary();
    assert!(
        summary.active_alerts_zh.is_empty(),
        "正常锁定状态下不应存在活跃告警"
    );
    Ok(())
}

#[test]
fn test_ppm_drift_warning_and_src_tracking() -> Result<(), String> {
    let mut config = WordClockMonitorConfig::studio_default(
        ClockSourceTopology::WordClockBnc,
        NominalSampleRate::Hz48000,
    );
    config.ppm_window_capacity = 4;
    config.ppm_warning_threshold = 20.0;
    config.ppm_unlock_threshold = 100.0;

    let mut monitor =
        WordClockSyncMonitor::new(config).map_err(|e| format!("初始化监测器失败：{e}"))?;

    let mut last_frame = None;
    for step in 0..4 {
        let measured = 48_000.0 * (1.0 + 35.0 / 1_000_000.0);
        let frame = monitor
            .ingest_observation(WordClockObservation {
                timestamp_ms: 1000 + step * 250,
                bnc_reading: BncElectricalReading::nominal_75ohm(),
                measured_pulse_hz: measured,
                jitter_sample_ps: 45.0,
            })
            .map_err(|e| format!("输入频偏观测帧失败：{e}"))?;
        last_frame = Some(frame);
    }

    let frame = last_frame.ok_or_else(|| String::from("未能获取频偏监测结果帧"))?;
    assert_eq!(
        frame.lock_state,
        SyncLockState::DriftWarning,
        "35ppm 频偏超过 20ppm 预警线后必须进入频偏告警态"
    );
    assert!(
        (frame.ppm_snapshot.mean_ppm - 35.0).abs() < 0.05,
        "滑动窗口平均频偏应接近 35ppm"
    );
    assert_eq!(
        frame.src_decision.mode,
        SrcInterventionMode::MicroPitchTracking,
        "频偏预警期间应启用微调重采样跟踪"
    );
    let has_drift_event = monitor.event_log().iter().any(|e| {
        e.kind == SyncEventKind::DriftThresholdExceeded && e.severity == AlertSeverity::Warning
    });
    assert!(has_drift_event, "事件日志中应记录频偏超限告警事件");
    Ok(())
}

#[test]
fn test_bnc_cable_disconnect_fallback_to_internal_clock() -> Result<(), String> {
    let config = WordClockMonitorConfig::studio_default(
        ClockSourceTopology::WordClockBnc,
        NominalSampleRate::Hz96000,
    );
    let mut monitor =
        WordClockSyncMonitor::new(config).map_err(|e| format!("初始化监测器失败：{e}"))?;

    let _ = monitor
        .ingest_observation(WordClockObservation {
            timestamp_ms: 1000,
            bnc_reading: BncElectricalReading::nominal_75ohm(),
            measured_pulse_hz: 96_000.0,
            jitter_sample_ps: 30.0,
        })
        .map_err(|e| format!("首次锁定观测失败：{e}"))?;

    let fallback_frame = monitor
        .ingest_observation(WordClockObservation {
            timestamp_ms: 1200,
            bnc_reading: BncElectricalReading {
                impedance_ohms: 10_000.0,
                vpp_volts: 0.0,
                carrier_detected: false,
            },
            measured_pulse_hz: 0.0,
            jitter_sample_ps: 0.0,
        })
        .map_err(|e| format!("断线失锁观测处理失败：{e}"))?;

    assert_eq!(
        fallback_frame.lock_state,
        SyncLockState::HoldoverFallbackInternal,
        "BNC 断线后必须立即进入失锁回退状态"
    );
    assert_eq!(
        fallback_frame.active_topology,
        ClockSourceTopology::Internal,
        "失锁后有效时钟源必须切换至内部主时钟"
    );
    assert_eq!(
        fallback_frame.termination_status,
        BncTerminationStatus::OpenCableDisconnected,
        "断线状态应识别为 BNC 线缆断线或无载波"
    );
    assert_eq!(
        fallback_frame.src_decision.mode,
        SrcInterventionMode::FullAsynchronousSrc,
        "失锁回退时必须全量介入异步 SRC 防止音频中断"
    );
    let summary = monitor.diagnostics_summary();
    assert_eq!(
        summary
            .severity_counts
            .get(&AlertSeverity::Emergency)
            .copied(),
        Some(1),
        "失锁切换必须产生 1 条紧急失锁级别日志"
    );
    Ok(())
}

#[test]
fn test_multiplier_detection_1x_2x_4x_and_256x_superclock() -> Result<(), String> {
    let cases = [
        (
            NominalSampleRate::Hz44100,
            44_100.0,
            ClockMultiplier::Single1x,
        ),
        (
            NominalSampleRate::Hz44100,
            88_200.0,
            ClockMultiplier::Double2x,
        ),
        (
            NominalSampleRate::Hz48000,
            192_000.0,
            ClockMultiplier::Quad4x,
        ),
        (
            NominalSampleRate::Hz44100,
            11_289_600.0,
            ClockMultiplier::SuperClock256x,
        ),
        (
            NominalSampleRate::Hz48000,
            12_288_000.0,
            ClockMultiplier::SuperClock256x,
        ),
        (
            NominalSampleRate::Hz384000,
            384_000.0,
            ClockMultiplier::Single1x,
        ),
    ];

    for (target_rate, measured_hz, expected_mult) in cases {
        let detected = detect_clock_rate_and_multiplier(measured_hz, target_rate)
            .map_err(|e| format!("倍频识别失败（{measured_hz} Hz）：{e}"))?;
        assert_eq!(
            detected.multiplier, expected_mult,
            "实测频率 {measured_hz} Hz 应识别为对应倍频模式"
        );
        assert!(
            detected.instant_ppm.abs() < 0.01,
            "精确标称频率下的瞬时频偏应接近 0ppm"
        );
    }
    Ok(())
}

#[test]
fn test_relock_hysteresis_and_recovery_after_fault() -> Result<(), String> {
    let mut config = WordClockMonitorConfig::studio_default(
        ClockSourceTopology::WordClockBnc,
        NominalSampleRate::Hz48000,
    );
    config.relock_stable_frames = 3;

    let mut monitor =
        WordClockSyncMonitor::new(config).map_err(|e| format!("初始化监测器失败：{e}"))?;

    let _ = monitor
        .ingest_observation(WordClockObservation {
            timestamp_ms: 100,
            bnc_reading: BncElectricalReading {
                impedance_ohms: 5.0,
                vpp_volts: 0.1,
                carrier_detected: true,
            },
            measured_pulse_hz: 48_000.0,
            jitter_sample_ps: 20.0,
        })
        .map_err(|e| format!("注入短路故障失败：{e}"))?;

    assert_eq!(
        monitor.lock_state(),
        SyncLockState::HoldoverFallbackInternal,
        "短路故障应先回退至内部主时钟"
    );

    let frame1 = monitor
        .ingest_observation(WordClockObservation {
            timestamp_ms: 200,
            bnc_reading: BncElectricalReading::nominal_75ohm(),
            measured_pulse_hz: 48_000.0,
            jitter_sample_ps: 25.0,
        })
        .map_err(|e| format!("第 1 帧恢复观测失败：{e}"))?;
    assert_eq!(
        frame1.lock_state,
        SyncLockState::ReacquiringRelock,
        "恢复第 1 帧应进入重锁过渡态而非立即硬切"
    );
    assert_eq!(
        frame1.src_decision.mode,
        SrcInterventionMode::SmoothCrossfadeEngaged,
        "重锁过渡期间应保持平滑 SRC 淡出"
    );

    let frame2 = monitor
        .ingest_observation(WordClockObservation {
            timestamp_ms: 300,
            bnc_reading: BncElectricalReading::nominal_75ohm(),
            measured_pulse_hz: 48_000.0,
            jitter_sample_ps: 22.0,
        })
        .map_err(|e| format!("第 2 帧恢复观测失败：{e}"))?;
    assert_eq!(
        frame2.lock_state,
        SyncLockState::ReacquiringRelock,
        "尚未满 3 帧稳定窗口时仍应维持重锁过渡态"
    );

    let frame3 = monitor
        .ingest_observation(WordClockObservation {
            timestamp_ms: 400,
            bnc_reading: BncElectricalReading::nominal_75ohm(),
            measured_pulse_hz: 48_000.0,
            jitter_sample_ps: 21.0,
        })
        .map_err(|e| format!("第 3 帧恢复观测失败：{e}"))?;
    assert_eq!(
        frame3.lock_state,
        SyncLockState::Locked,
        "连续满足 3 帧稳定窗口后应完成恢复重锁"
    );
    assert_eq!(
        frame3.active_topology,
        ClockSourceTopology::WordClockBnc,
        "恢复重锁后应切回外置 BNC 时钟"
    );
    assert_eq!(
        frame3.src_decision.mode,
        SrcInterventionMode::Bypassed,
        "恢复重锁完成后应退出 SRC 恢复直通"
    );
    Ok(())
}

#[test]
fn test_termination_anomalies_double_terminated_and_unterminated() -> Result<(), String> {
    let double_term = BncElectricalReading {
        impedance_ohms: 37.5,
        vpp_volts: 2.1,
        carrier_detected: true,
    };
    assert_eq!(
        double_term.evaluate_termination(),
        BncTerminationStatus::DoubleTerminated37Point5Ohm,
        "37.5 欧姆应判定为双重端接阻抗过低异常"
    );

    let unterminated = BncElectricalReading {
        impedance_ohms: 150.0,
        vpp_volts: 4.8,
        carrier_detected: true,
    };
    assert_eq!(
        unterminated.evaluate_termination(),
        BncTerminationStatus::HighImpedanceUnterminated,
        "150 欧姆应判定为高阻未端接异常"
    );

    let config = WordClockMonitorConfig::studio_default(
        ClockSourceTopology::WordClockBnc,
        NominalSampleRate::Hz48000,
    );
    let mut monitor =
        WordClockSyncMonitor::new(config).map_err(|e| format!("初始化监测器失败：{e}"))?;

    let frame = monitor
        .ingest_observation(WordClockObservation {
            timestamp_ms: 500,
            bnc_reading: unterminated,
            measured_pulse_hz: 48_000.0,
            jitter_sample_ps: 40.0,
        })
        .map_err(|e| format!("处理未端接异常帧失败：{e}"))?;

    assert_eq!(
        frame.lock_state,
        SyncLockState::DriftWarning,
        "高阻未端接时应进入告警状态提醒排查端接电阻"
    );
    assert!(
        monitor
            .diagnostics_summary()
            .active_alerts_zh
            .contains("高阻未端接异常"),
        "活跃告警集合必须包含简体中文端接异常条目"
    );
    Ok(())
}

#[test]
fn test_jitter_rms_statistics_and_severe_jitter_alert() -> Result<(), String> {
    let mut analyzer =
        JitterAnalyzer::new(4, 200.0, 500.0).map_err(|e| format!("创建抖动分析器失败：{e}"))?;
    let samples = [300.0, 400.0, 600.0, 700.0];
    let mut last_stats = None;
    for value in samples {
        last_stats = Some(
            analyzer
                .push(value)
                .map_err(|e| format!("写入抖动样本失败：{e}"))?,
        );
    }
    let stats = last_stats.ok_or_else(|| String::from("未能计算抖动统计结果"))?;
    let expected_rms = ((90_000.0_f64 + 160_000.0 + 360_000.0 + 490_000.0) / 4.0).sqrt();
    assert!(
        (stats.rms_ps - expected_rms).abs() < 0.01,
        "RMS 抖动计算值应与均方根解析值一致"
    );
    assert!(
        (stats.peak_to_peak_ps - 400.0).abs() < 0.01,
        "峰峰值抖动应等于最大值与最小值之差 400ps"
    );
    assert_eq!(
        stats.grade,
        JitterGrade::CriticalExcess,
        "超过 500ps RMS 应判定为抖动严重超限"
    );

    let config = WordClockMonitorConfig::studio_default(
        ClockSourceTopology::WordClockBnc,
        NominalSampleRate::Hz48000,
    );
    let mut monitor =
        WordClockSyncMonitor::new(config).map_err(|e| format!("初始化监测器失败：{e}"))?;
    let frame = monitor
        .ingest_observation(WordClockObservation {
            timestamp_ms: 800,
            bnc_reading: BncElectricalReading::nominal_75ohm(),
            measured_pulse_hz: 48_000.0,
            jitter_sample_ps: 620.0,
        })
        .map_err(|e| format!("输入高抖动观测失败：{e}"))?;
    assert_eq!(
        frame.src_decision.mode,
        SrcInterventionMode::SmoothCrossfadeEngaged,
        "严重抖动时必须平滑切入 SRC 隔离时钟毛刺"
    );
    Ok(())
}

#[test]
fn test_invalid_config_and_loop_sync_topology_validation() -> Result<(), String> {
    let mut bad_config = WordClockMonitorConfig::studio_default(
        ClockSourceTopology::LoopSync,
        NominalSampleRate::Hz192000,
    );
    bad_config.ppm_warning_threshold = 120.0;
    bad_config.ppm_unlock_threshold = 100.0;

    let err = match WordClockSyncMonitor::new(bad_config) {
        Ok(_) => return Err(String::from("非法阈值顺序本应被拒绝")),
        Err(e) => e,
    };
    let msg = err.to_string();
    assert!(
        msg.contains("阈值配置顺序无效"),
        "错误描述必须使用简体中文说明阈值顺序错误"
    );

    let loop_config = WordClockMonitorConfig::studio_default(
        ClockSourceTopology::LoopSync,
        NominalSampleRate::Hz192000,
    );
    let mut monitor =
        WordClockSyncMonitor::new(loop_config).map_err(|e| format!("初始化 LoopSync 失败：{e}"))?;
    let frame = monitor
        .ingest_observation(WordClockObservation {
            timestamp_ms: 1000,
            bnc_reading: BncElectricalReading::nominal_75ohm(),
            measured_pulse_hz: 192_000.0,
            jitter_sample_ps: 18.0,
        })
        .map_err(|e| format!("LoopSync 观测处理失败：{e}"))?;
    assert_eq!(
        frame.lock_state,
        SyncLockState::Locked,
        "LoopSync 192kHz 正常信号应稳定锁定"
    );
    assert_eq!(
        frame.active_topology,
        ClockSourceTopology::LoopSync,
        "LoopSync 锁定时应保持 LoopSync 拓扑"
    );
    assert_eq!(
        monitor.active_topology(),
        ClockSourceTopology::LoopSync,
        "监测器查询接口应返回 LoopSync 拓扑"
    );
    Ok(())
}
