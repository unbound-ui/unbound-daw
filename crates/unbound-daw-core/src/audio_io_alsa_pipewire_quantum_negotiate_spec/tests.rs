use super::{
    AlsaHwParamsSpec, AudioBackendKind, ClockSourceDescriptor, ClockSourceKind, ClockSwitchPolicy,
    GraphNodeSpec, JackPortDirection, JackPortSpec, NegotiationHealthGrade, NodeLatencyRequest,
    PipeWireAlsaNegotiator, PipeWireClockConfig, QuantumClampReason, QuantumNegotiateError,
    RateResolutionReason, TopologyRewireReason, XRunCategory, frames_to_micros,
    highest_power_of_two_le, next_power_of_two_clamped,
};
use std::collections::BTreeSet;

fn make_node(
    node_id: &str,
    backend: AudioBackendKind,
    is_driver: bool,
    priority_driver: u32,
    latency: Option<(u32, u32)>,
    preferred_rate_hz: Option<u32>,
) -> GraphNodeSpec {
    let latency_request = match latency {
        Some((frames, rate)) => match NodeLatencyRequest::new(frames, rate) {
            Ok(req) => Some(req),
            Err(_) => None,
        },
        None => None,
    };
    GraphNodeSpec {
        node_id: node_id.to_string(),
        display_name: format!("节点-{node_id}"),
        backend,
        active: true,
        is_driver,
        priority_driver,
        latency_request,
        preferred_rate_hz,
        internal_latency_frames: 0,
        requires_power_of_two: false,
        lock_quantum: false,
    }
}

#[test]
fn node_latency_property_parse_format_and_scaling() {
    let parsed = NodeLatencyRequest::parse_property(" 256 / 48000 ");
    let Ok(req) = parsed else {
        assert!(false, "合法节点延迟属性应解析成功");
        return;
    };
    assert_eq!(req.frames, 256);
    assert_eq!(req.sample_rate_hz, 48_000);
    assert_eq!(req.format_property(), "256/48000");
    assert_eq!(req.duration_micros(), 5_333);

    let scaled_96k = req.scaled_frames_for_rate(96_000);
    assert_eq!(scaled_96k, Ok(512));

    let scaled_44k = req.scaled_frames_for_rate(44_100);
    assert_eq!(scaled_44k, Ok(236));

    assert!(matches!(
        NodeLatencyRequest::parse_property(""),
        Err(QuantumNegotiateError::InvalidNodeLatencySpec { .. })
    ));
    assert!(matches!(
        NodeLatencyRequest::parse_property("128"),
        Err(QuantumNegotiateError::InvalidNodeLatencySpec { .. })
    ));
    assert!(matches!(
        NodeLatencyRequest::parse_property("128/48000/2"),
        Err(QuantumNegotiateError::InvalidNodeLatencySpec { .. })
    ));
    assert!(matches!(
        NodeLatencyRequest::parse_property("0/48000"),
        Err(QuantumNegotiateError::InvalidQuantumValue { frames: 0, .. })
    ));
    assert!(matches!(
        NodeLatencyRequest::parse_property("128/1000"),
        Err(QuantumNegotiateError::InvalidSampleRate { rate_hz: 1_000, .. })
    ));
}

#[test]
fn clock_config_bounds_clamping_and_power_of_two() {
    let mut cfg = PipeWireClockConfig::default();
    cfg.quantum_floor_frames = 16;
    cfg.min_quantum_frames = 64;
    cfg.max_quantum_frames = 2_048;
    cfg.quantum_limit_frames = 4_096;
    cfg.power_of_two_quantum = true;

    assert_eq!(
        cfg.clamp_quantum(8, false),
        Ok((64, QuantumClampReason::ClampedToMin))
    );
    assert_eq!(
        cfg.clamp_quantum(48, false),
        Ok((64, QuantumClampReason::ClampedToMin))
    );
    assert_eq!(
        cfg.clamp_quantum(300, false),
        Ok((512, QuantumClampReason::RoundedToPowerOfTwo))
    );
    assert_eq!(
        cfg.clamp_quantum(5_000, false),
        Ok((2_048, QuantumClampReason::ClampedToMax))
    );
    assert_eq!(
        cfg.clamp_quantum(256, false),
        Ok((256, QuantumClampReason::None))
    );

    cfg.min_quantum_frames = 4_096;
    cfg.max_quantum_frames = 1_024;
    assert!(matches!(
        cfg.validate(),
        Err(QuantumNegotiateError::InvalidQuantumBounds { .. })
    ));
}

#[test]
fn clock_config_rate_resolution_and_force_rate() {
    let mut cfg = PipeWireClockConfig::default();
    assert_eq!(
        cfg.resolve_rate(None),
        Ok((48_000, RateResolutionReason::DefaultRate))
    );
    assert_eq!(
        cfg.resolve_rate(Some(96_000)),
        Ok((96_000, RateResolutionReason::ClientRequested))
    );
    assert_eq!(
        cfg.resolve_rate(Some(46_000)),
        Ok((44_100, RateResolutionReason::NearestAllowed))
    );

    cfg.force_rate_hz = Some(48_000);
    assert_eq!(
        cfg.resolve_rate(Some(192_000)),
        Ok((48_000, RateResolutionReason::OverriddenByForceRate))
    );

    cfg.force_rate_hz = Some(64_000);
    assert!(matches!(
        cfg.validate(),
        Err(QuantumNegotiateError::SampleRateNotAllowed {
            requested_hz: 64_000,
            ..
        })
    ));
}

#[test]
fn alsa_period_divisibility_and_alignment_checks() {
    let mut alsa = AlsaHwParamsSpec::default();
    alsa.period_frames = 256;
    alsa.period_count = 3;
    alsa.buffer_frames = 768;
    alsa.headroom_frames = 64;

    let report_res = alsa.evaluate_alignment(512, 48_000);
    let Ok(report) = report_res else {
        assert!(false, "合法 ALSA 参数应通过对齐评估");
        return;
    };
    assert!(report.quantum_divisible_by_period);
    assert!(!report.period_divisible_by_quantum);
    assert_eq!(report.effective_hardware_latency_frames, 320);
    assert_eq!(report.irq_wakeups_per_second, 188);
    assert!(report.warnings.is_empty());

    let mut bad_div = alsa.clone();
    bad_div.buffer_frames = 700;
    assert!(matches!(
        bad_div.validate(),
        Err(QuantumNegotiateError::AlsaPeriodDivisibilityViolation {
            buffer_frames: 700,
            period_frames: 256,
            period_count: 3
        })
    ));

    let mut bad_periods = alsa.clone();
    bad_periods.period_count = 1;
    bad_periods.buffer_frames = 256;
    assert!(matches!(
        bad_periods.validate(),
        Err(QuantumNegotiateError::AlsaHardwareRangeViolation {
            field: "period_count",
            ..
        })
    ));

    let mut batch_alsa = alsa.clone();
    batch_alsa.batch_mode = true;
    batch_alsa.disable_mmap = true;
    let Ok(batch_report) = batch_alsa.evaluate_alignment(192, 48_000) else {
        assert!(false, "批量模式对齐评估应成功");
        return;
    };
    assert!(!batch_report.quantum_divisible_by_period);
    assert!(!batch_report.period_divisible_by_quantum);
    assert_eq!(batch_report.effective_hardware_latency_frames, 576);
    assert!(batch_report.warnings.len() >= 3);
}

#[test]
fn multi_node_negotiation_min_quantum_and_force_override() {
    let cfg = PipeWireClockConfig::default();
    let alsa = AlsaHwParamsSpec::default();
    let Ok(mut engine) = PipeWireAlsaNegotiator::new(cfg, alsa) else {
        assert!(false, "初始化协商器不应失败");
        return;
    };

    let driver = make_node(
        "alsa-sink-0",
        AudioBackendKind::PipeWireAlsaPcm,
        true,
        1_000,
        Some((512, 48_000)),
        Some(48_000),
    );
    let mut daw_client = make_node(
        "daw-main",
        AudioBackendKind::PipeWireJackBridge,
        false,
        0,
        Some((128, 48_000)),
        Some(96_000),
    );
    daw_client.lock_quantum = true;
    daw_client.internal_latency_frames = 32;

    assert!(engine.register_node(driver, 10_000).is_ok());
    assert!(engine.register_node(daw_client, 20_000).is_ok());

    let Ok(outcome) = engine.negotiate() else {
        assert!(false, "多节点协商应成功");
        return;
    };
    assert_eq!(
        outcome.active_driver_node_id.as_deref(),
        Some("alsa-sink-0")
    );
    assert_eq!(outcome.negotiated_rate_hz, 96_000);
    assert_eq!(outcome.rate_reason, RateResolutionReason::ClientRequested);
    assert_eq!(outcome.raw_requested_quantum_frames, 256);
    assert_eq!(outcome.negotiated_quantum_frames, 256);
    assert_eq!(outcome.clamp_reason, QuantumClampReason::None);

    let Some(driver_lat) = outcome.node_latencies.get("alsa-sink-0") else {
        assert!(false, "应包含驱动节点延迟信息");
        return;
    };
    assert!(driver_lat.resampler_active);
    assert_eq!(driver_lat.resampler_delay_frames, 64);

    assert!(engine.set_force_quantum(Some(512)).is_ok());
    let Ok(forced_out) = engine.negotiate() else {
        assert!(false, "强制量子覆盖协商应成功");
        return;
    };
    assert_eq!(forced_out.negotiated_quantum_frames, 512);
    assert_eq!(
        forced_out.clamp_reason,
        QuantumClampReason::OverriddenByForceQuantum
    );
    assert!(
        forced_out
            .warnings
            .iter()
            .any(|w| w.contains("已被全局强制量子"))
    );

    assert!(engine.set_force_quantum(Some(300)).is_ok());
    assert!(matches!(
        engine.negotiate(),
        Err(QuantumNegotiateError::ForceLockConflict { .. })
    ));
}

#[test]
fn alsa_direct_driver_locks_sample_rate() {
    let cfg = PipeWireClockConfig::default();
    let alsa = AlsaHwParamsSpec::default();
    let Ok(mut engine) = PipeWireAlsaNegotiator::new(cfg, alsa) else {
        assert!(false, "初始化协商器不应失败");
        return;
    };

    let direct_driver = make_node(
        "alsa-direct-0",
        AudioBackendKind::AlsaDirectHw,
        true,
        2_000,
        Some((256, 48_000)),
        Some(48_000),
    );
    let hi_res_client = make_node(
        "synth-192k",
        AudioBackendKind::PipeWireNative,
        false,
        0,
        Some((512, 192_000)),
        Some(192_000),
    );

    assert!(engine.register_node(direct_driver, 1_000).is_ok());
    assert!(engine.register_node(hi_res_client, 2_000).is_ok());

    let Ok(outcome) = engine.negotiate() else {
        assert!(false, "直通驱动协商应成功");
        return;
    };
    assert_eq!(outcome.negotiated_rate_hz, 48_000);
    assert_eq!(
        outcome.rate_reason,
        RateResolutionReason::DriverHardwareLocked
    );
    assert_eq!(outcome.negotiated_quantum_frames, 128);
}

#[test]
fn jack_bridge_latency_report_and_roundtrip() {
    let cfg = PipeWireClockConfig::default();
    let mut alsa = AlsaHwParamsSpec::default();
    alsa.period_frames = 128;
    alsa.period_count = 3;
    alsa.buffer_frames = 384;
    alsa.headroom_frames = 32;

    let Ok(mut engine) = PipeWireAlsaNegotiator::new(cfg, alsa) else {
        assert!(false, "初始化协商器不应失败");
        return;
    };

    let mut jack_node = make_node(
        "jack-daw",
        AudioBackendKind::PipeWireJackBridge,
        true,
        900,
        Some((128, 48_000)),
        Some(48_000),
    );
    jack_node.internal_latency_frames = 16;
    assert!(engine.register_node(jack_node, 1_000).is_ok());

    let in_port = JackPortSpec {
        port_id: String::from("system:capture_1"),
        owner_node_id: String::from("jack-daw"),
        direction: JackPortDirection::Input,
        physical_terminal: true,
        extra_dsp_latency_frames: 8,
    };
    let out_port = JackPortSpec {
        port_id: String::from("system:playback_1"),
        owner_node_id: String::from("jack-daw"),
        direction: JackPortDirection::Output,
        physical_terminal: true,
        extra_dsp_latency_frames: 12,
    };
    assert!(engine.register_jack_port(in_port).is_ok());
    assert!(engine.register_jack_port(out_port).is_ok());

    let Ok(report) = engine.compute_jack_latency_report() else {
        assert!(false, "JACK 延迟上报应成功");
        return;
    };
    assert_eq!(report.sample_rate_hz, 48_000);
    assert_eq!(report.jack_buffer_frames, 128);

    let Some(in_entry) = report.port_entries.get("system:capture_1") else {
        assert!(false, "应包含输入端口延迟条目");
        return;
    };
    assert_eq!(in_entry.range_frames.min_frames, 152);
    assert_eq!(in_entry.range_frames.max_frames, 184);

    let Some(out_entry) = report.port_entries.get("system:playback_1") else {
        assert!(false, "应包含输出端口延迟条目");
        return;
    };
    assert_eq!(out_entry.range_frames.min_frames, 156);
    assert_eq!(out_entry.range_frames.max_frames, 316);

    assert_eq!(report.roundtrip_min_frames, 308);
    assert_eq!(report.roundtrip_max_frames, 500);
    assert_eq!(report.roundtrip_max_us, frames_to_micros(500, 48_000));
}

#[test]
fn clock_source_switching_policies_and_constraints() {
    let mut cfg = PipeWireClockConfig::default();
    cfg.clock_switch_policy = ClockSwitchPolicy::StrictLocked;
    let Ok(mut engine) = PipeWireAlsaNegotiator::new(cfg.clone(), AlsaHwParamsSpec::default())
    else {
        assert!(false, "初始化协商器不应失败");
        return;
    };

    assert!(matches!(
        engine.switch_clock_source(ClockSourceKind::InternalMonotonic, 100_000),
        Err(QuantumNegotiateError::ClockSwitchRejected { .. })
    ));

    let ptp_desc = ClockSourceDescriptor {
        kind: ClockSourceKind::PtpNetworkMaster,
        available: true,
        seamless_capable: true,
        estimated_drift_ppm: 5,
        switch_relock_us: 10_000,
        supported_rates_hz: BTreeSet::from([48_000, 96_000]),
    };
    let word_clock_offline = ClockSourceDescriptor {
        kind: ClockSourceKind::ExternalWordClock,
        available: false,
        seamless_capable: false,
        estimated_drift_ppm: 2,
        switch_relock_us: 40_000,
        supported_rates_hz: BTreeSet::from([48_000]),
    };
    engine.clock_controller_mut().register_source(ptp_desc);
    engine
        .clock_controller_mut()
        .register_source(word_clock_offline);

    cfg.clock_switch_policy = ClockSwitchPolicy::AllowSeamlessOnly;
    assert!(engine.update_clock_config(cfg.clone()).is_ok());

    assert!(matches!(
        engine.switch_clock_source(ClockSourceKind::ExternalWordClock, 150_000),
        Err(QuantumNegotiateError::ClockSourceUnavailable {
            source: ClockSourceKind::ExternalWordClock,
            ..
        })
    ));

    let Ok(transition) = engine.switch_clock_source(ClockSourceKind::PtpNetworkMaster, 200_000)
    else {
        assert!(false, "无缝切换至 PTP 时钟应成功");
        return;
    };
    assert_eq!(transition.from, ClockSourceKind::AlsaHardwareIrq);
    assert_eq!(transition.to, ClockSourceKind::PtpNetworkMaster);
    assert_eq!(transition.mute_fade_frames, 0);
    assert_eq!(transition.drift_delta_ppm, 10);
    assert_eq!(
        engine.clock_controller().active_source(),
        ClockSourceKind::PtpNetworkMaster
    );

    cfg.clock_switch_policy = ClockSwitchPolicy::AllowWithMuteFade;
    assert!(engine.update_clock_config(cfg).is_ok());
    let Ok(fade_tx) = engine.switch_clock_source(ClockSourceKind::InternalMonotonic, 900_000)
    else {
        assert!(false, "静音淡变切换应成功");
        return;
    };
    assert_eq!(fade_tx.mute_fade_frames, 480);
    assert!(fade_tx.grace_window_us >= 500_000);
}

#[test]
fn topology_rewire_grace_window_and_xrun_escalation() {
    let cfg = PipeWireClockConfig::default();
    let Ok(mut engine) = PipeWireAlsaNegotiator::new(cfg, AlsaHwParamsSpec::default()) else {
        assert!(false, "初始化协商器不应失败");
        return;
    };

    let node = make_node(
        "mix-bus",
        AudioBackendKind::PipeWireNative,
        true,
        500,
        Some((256, 48_000)),
        Some(48_000),
    );
    assert!(engine.register_node(node, 1_000_000).is_ok());

    let Ok(transient_rec) =
        engine.record_xrun(1_100_000, "mix-bus", XRunCategory::AlsaBufferUnderrun, 420)
    else {
        assert!(false, "宽限期内 XRun 记录应成功");
        return;
    };
    assert!(transient_rec.within_grace_window);
    assert_eq!(transient_rec.category, XRunCategory::GraphRewireTransient);

    let Ok(snap1) = engine.xrun_snapshot(1_200_000, 1_000_000) else {
        assert!(false, "查询 XRun 快照应成功");
        return;
    };
    assert_eq!(snap1.total_xruns, 1);
    assert_eq!(snap1.transient_xruns, 1);
    assert_eq!(snap1.steady_state_xruns, 0);
    assert_eq!(snap1.health_grade, NegotiationHealthGrade::Optimal);
    assert_eq!(snap1.recommended_quantum_frames, None);

    for idx in 0..3u64 {
        let ts = 2_000_000 + idx * 100_000;
        let Ok(rec) =
            engine.record_xrun(ts, "mix-bus", XRunCategory::DriverDeadlineMiss, 800 + idx)
        else {
            assert!(false, "稳态 XRun 记录应成功");
            return;
        };
        assert!(!rec.within_grace_window);
        assert_eq!(rec.category, XRunCategory::DriverDeadlineMiss);
    }

    let Ok(snap2) = engine.xrun_snapshot(2_500_000, 1_000_000) else {
        assert!(false, "查询升级后的 XRun 快照应成功");
        return;
    };
    assert_eq!(snap2.steady_state_xruns, 3);
    assert_eq!(snap2.consecutive_steady_xruns, 3);
    assert_eq!(snap2.health_grade, NegotiationHealthGrade::Critical);
    assert_eq!(snap2.recommended_quantum_frames, Some(512));

    let Ok(summary) = engine.build_diagnostic_summary(2_500_000, 1_000_000) else {
        assert!(false, "构建综合诊断摘要应成功");
        return;
    };
    assert_eq!(summary.negotiated_quantum_frames, 256);
    assert_eq!(summary.health_grade, NegotiationHealthGrade::Critical);
    assert_eq!(summary.recommended_quantum_frames, Some(512));

    engine.record_clean_cycle();
    assert!(engine.set_node_active("mix-bus", false, 3_000_000).is_ok());
    assert!(engine.remove_node("mix-bus", 3_100_000).is_ok());
    assert_eq!(
        engine
            .xrun_tracker()
            .rewire_events()
            .last()
            .map(|e| e.reason),
        Some(TopologyRewireReason::NodeRemoved)
    );
}

#[test]
fn power_of_two_helpers_and_chinese_error_display() {
    assert_eq!(highest_power_of_two_le(0), 0);
    assert_eq!(highest_power_of_two_le(1), 1);
    assert_eq!(highest_power_of_two_le(300), 256);
    assert_eq!(next_power_of_two_clamped(300, 1_024), 512);
    assert_eq!(next_power_of_two_clamped(300, 400), 256);

    let err = QuantumNegotiateError::AlsaPeriodDivisibilityViolation {
        buffer_frames: 500,
        period_frames: 128,
        period_count: 4,
    };
    let msg = err.to_string();
    assert!(msg.contains("ALSA 缓冲帧整除校验失败"));
    assert!(msg.contains("500"));
}
