use super::*;
use std::collections::BTreeSet;

fn fmt_cfg(rate: u32, block: u32) -> AudioStreamFormat {
    AudioStreamFormat {
        sample_rate: SampleRateHz(rate),
        block_size: BlockSizeFrames(block),
        input_channels: 2,
        output_channels: 2,
        clock_source: ClockSourceKind::InternalMaster,
    }
}

fn transport_cfg(playing: bool, sample_pos: u64, beats: f64) -> TransportSnapshot {
    TransportSnapshot {
        is_playing: playing,
        sample_position: sample_pos,
        musical_beats: beats,
        tempo_bpm: 120.0,
        wall_time_us: 1_000_000,
        loop_enabled: false,
        loop_start_beats: 0.0,
        loop_end_beats: 16.0,
        total_pdc_samples: 128,
    }
}

fn node_cfg(
    id: &str,
    kind: DspNodeKind,
    ch: u16,
    delay_ms: f64,
    cutoff: Option<f64>,
    fft_ms: Option<f64>,
    pdc: bool,
) -> GraphNodeDescriptor {
    GraphNodeDescriptor {
        node_id: id.to_string(),
        kind,
        channel_count: ch,
        base_delay_ms: delay_ms,
        cutoff_hz: cutoff,
        fft_window_ms: fft_ms,
        contributes_to_pdc: pdc,
    }
}

fn plugin_cfg(
    id: &str,
    format: PluginFormatKind,
    main_thread: bool,
    critical: bool,
    lat: u32,
) -> PluginDescriptor {
    PluginDescriptor {
        plugin_id: id.to_string(),
        format,
        requires_main_thread_prepare: main_thread,
        critical_for_master_bus: critical,
        initial_latency_samples: lat,
    }
}

fn default_nodes() -> Vec<GraphNodeDescriptor> {
    vec![
        node_cfg(
            "eq-master",
            DspNodeKind::BiquadIirFilter,
            2,
            0.0,
            Some(18_000.0),
            None,
            false,
        ),
        node_cfg(
            "delay-send",
            DspNodeKind::DelayLine,
            2,
            25.0,
            None,
            None,
            true,
        ),
        node_cfg(
            "fir-cab",
            DspNodeKind::FirConvolver,
            2,
            4.0,
            None,
            None,
            true,
        ),
        node_cfg(
            "fft-meter",
            DspNodeKind::FftAnalyzer,
            2,
            0.0,
            None,
            Some(32.0),
            false,
        ),
        node_cfg(
            "lfo-mod",
            DspNodeKind::TempoSyncedLfo,
            1,
            0.0,
            None,
            None,
            false,
        ),
    ]
}

fn default_plugins() -> Vec<PluginDescriptor> {
    vec![
        plugin_cfg("vst3-limiter", PluginFormatKind::Vst3, true, true, 64),
        plugin_cfg("clap-reverb", PluginFormatKind::Clap, false, false, 32),
        plugin_cfg(
            "builtin-chorus",
            PluginFormatKind::BuiltinDsp,
            false,
            false,
            0,
        ),
        plugin_cfg(
            "au-saturator",
            PluginFormatKind::AudioUnit,
            false,
            false,
            16,
        ),
    ]
}

fn default_endpoints() -> Vec<AudioEndpointBinding> {
    let rates: BTreeSet<SampleRateHz> = [44_100, 48_000, 96_000]
        .into_iter()
        .map(SampleRateHz)
        .collect();
    let blocks: BTreeSet<BlockSizeFrames> = [128, 256, 512, 1024]
        .into_iter()
        .map(BlockSizeFrames)
        .collect();
    let mk = |id: &str, drv: DeviceDriverKind, role: EndpointRole| AudioEndpointBinding {
        endpoint_id: id.to_string(),
        driver: drv,
        role,
        supported_rates: rates.clone(),
        supported_blocks: blocks.clone(),
        state: EndpointApplyState::Verified,
        last_error: None,
    };
    vec![
        mk(
            "ep-master-out",
            DeviceDriverKind::Asio,
            EndpointRole::MasterClockOutput,
        ),
        mk(
            "ep-main-in",
            DeviceDriverKind::Asio,
            EndpointRole::PrimaryInput,
        ),
        mk(
            "ep-aux-cue",
            DeviceDriverKind::WasapiExclusive,
            EndpointRole::AuxiliaryMonitorOutput,
        ),
    ]
}

fn must_ok<T, E: fmt::Display>(res: Result<T, E>, ctx: &str) -> T {
    match res {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}：{}", ctx, err);
            loop {}
        }
    }
}

fn build_orch(policy: ReconfigPolicyConfig) -> ReconfigBarrierOrchestrator {
    must_ok(
        ReconfigBarrierOrchestrator::new(
            policy,
            fmt_cfg(48_000, 256),
            transport_cfg(true, 96_000, 4.0),
            default_nodes(),
            default_plugins(),
            default_endpoints(),
        ),
        "初始化编排器失败",
    )
}

#[test]
fn policy_validation_rejects_invalid_configs_with_zh_messages() {
    let mut cfg = ReconfigPolicyConfig::default();
    cfg.fade_out_duration_ms = 0;
    assert!(
        cfg.validate()
            .is_err_and(|e| e.to_string().contains("淡出时长"))
    );

    let mut cfg2 = ReconfigPolicyConfig::default();
    cfg2.silence_threshold_dbfs = -20.0;
    assert!(
        cfg2.validate()
            .is_err_and(|e| e.to_string().contains("静默底噪判定阈值"))
    );

    let mut cfg3 = ReconfigPolicyConfig::default();
    cfg3.timeout_policy.total_reconfig_timeout_ms = 100;
    assert!(
        cfg3.validate()
            .is_err_and(|e| e.to_string().contains("重配置总超时"))
    );

    let mut cfg4 = ReconfigPolicyConfig::default();
    cfg4.max_rebuild_memory_bytes = 512;
    assert!(
        cfg4.validate()
            .is_err_and(|e| e.to_string().contains("内存上限"))
    );
}

#[test]
fn audio_format_and_ratio_calculations_are_exact() {
    assert!(SampleRateHz(50_000).validate(false).is_err());
    assert!(SampleRateHz(50_000).validate(true).is_ok());
    assert!(BlockSizeFrames(300).validate(true).is_err());
    assert!(BlockSizeFrames(300).validate(false).is_ok());

    let r1 = must_ok(
        SampleRateRatio::from_rates(SampleRateHz(48_000), SampleRateHz(96_000)),
        "比率失败",
    );
    assert_eq!((r1.numerator, r1.denominator), (2, 1));
    assert_eq!(r1.scale_round(1_200), 2_400);
    assert_eq!(r1.scale_ceil(1_201), 2_402);

    let r2 = must_ok(
        SampleRateRatio::from_rates(SampleRateHz(44_100), SampleRateHz(48_000)),
        "44.1k->48k失败",
    );
    assert_eq!((r2.numerator, r2.denominator), (160, 147));
}

#[test]
fn full_five_phase_reconfig_happy_path_commits_and_bumps_epoch() {
    let mut orch = build_orch(ReconfigPolicyConfig::default());
    let target = fmt_cfg(96_000, 512);

    let pre = must_ok(orch.preflight_plan(&target), "预检失败");
    assert_eq!(pre.node_plans.len(), 5);

    assert_eq!(must_ok(orch.begin_reconfig(target, 1_000), "启动失败"), 1);
    assert_eq!(orch.phase(), ReconfigBarrierPhase::FadeOutSilence);
    assert_eq!(
        must_ok(
            orch.advance_fade_out(512, -24.0, 2, 1, 128, 1_010),
            "淡出推进"
        ),
        ReconfigBarrierPhase::FadeOutSilence
    );
    assert_eq!(
        must_ok(
            orch.advance_fade_out(512, -135.0, 1, 1, 64, 1_020),
            "淡出确认"
        ),
        ReconfigBarrierPhase::CallbackDrainBarrier
    );

    assert!(orch.ack_callback_drain(1, 0, 0, 1_025).is_err());
    assert_eq!(
        must_ok(orch.ack_callback_drain(0, 0, 0, 1_030), "排空确认"),
        ReconfigBarrierPhase::GraphAndDelayRebuild
    );

    let rebuild = must_ok(orch.execute_graph_rebuild(1_045), "图重建");
    assert_eq!(
        rebuild
            .node_plans
            .get("delay-send")
            .map(|n| n.delay_line_samples),
        Some(2_400)
    );
    assert_eq!(orch.phase(), ReconfigBarrierPhase::PluginPrepareHandshake);

    for (pid, lat) in [
        ("vst3-limiter", 128_u32),
        ("clap-reverb", 64),
        ("builtin-chorus", 0),
        ("au-saturator", 32),
    ] {
        let out = PluginHandshakeOutcome::Prepared {
            reported_latency_samples: lat,
            elapsed_ms: 12,
        };
        assert_eq!(
            must_ok(orch.submit_plugin_handshake(pid, out, 1_060), "插件握手"),
            PluginHandshakeState::PreparedReady
        );
    }

    let summary = must_ok(orch.complete_plugin_handshake_phase(1_070), "插件结算");
    assert_eq!((summary.ready_plugins, summary.degraded), (4, false));
    assert_eq!(orch.phase(), ReconfigBarrierPhase::FadeInResume);

    for ep_id in orch.endpoint_apply_order() {
        assert_eq!(
            must_ok(
                orch.record_endpoint_apply(&ep_id, true, None, 1_075),
                "端点应用"
            ),
            EndpointApplyState::Verified
        );
    }

    assert_eq!(
        must_ok(orch.advance_fade_in(2_048, -6.0, 1_090), "淡入恢复"),
        ReconfigBarrierPhase::Idle
    );
    assert_eq!(orch.config_epoch(), 2);
    assert_eq!(orch.stable_format().sample_rate, SampleRateHz(96_000));
    assert_eq!(orch.stable_format().block_size, BlockSizeFrames(512));
    assert_eq!(
        orch.diagnostic_snapshot().severity,
        BarrierHealthSeverity::Healthy
    );
}

#[test]
fn timeout_degradation_forces_silence_and_fences_drain() {
    let mut orch = build_orch(ReconfigPolicyConfig::default());
    assert!(orch.begin_reconfig(fmt_cfg(96_000, 256), 2_000).is_ok());
    assert_eq!(
        must_ok(orch.evaluate_timeout(2_100), "淡出超时"),
        Some(DegradationAction::ForceZeroMuteAndProceed)
    );
    assert_eq!(orch.phase(), ReconfigBarrierPhase::CallbackDrainBarrier);
    assert_eq!(
        must_ok(orch.evaluate_timeout(2_300), "排空超时"),
        Some(DegradationAction::FenceDropInFlightAndProceed)
    );
    assert_eq!(orch.phase(), ReconfigBarrierPhase::GraphAndDelayRebuild);
    assert_eq!(
        orch.diagnostic_snapshot().severity,
        BarrierHealthSeverity::DegradedWarning
    );
}

#[test]
fn non_critical_plugin_timeout_bypasses_while_critical_triggers_rollback() {
    let mut orch = build_orch(ReconfigPolicyConfig::default());
    assert!(orch.begin_reconfig(fmt_cfg(96_000, 256), 100).is_ok());
    assert!(orch.advance_fade_out(1_024, -140.0, 0, 0, 0, 110).is_ok());
    assert!(orch.ack_callback_drain(0, 0, 0, 115).is_ok());
    assert!(orch.execute_graph_rebuild(120).is_ok());

    let to = PluginHandshakeOutcome::TimedOut { elapsed_ms: 1_600 };
    assert_eq!(
        must_ok(
            orch.submit_plugin_handshake("clap-reverb", to, 200),
            "非关键旁路"
        ),
        PluginHandshakeState::BypassedDegraded
    );

    let fail = PluginHandshakeOutcome::Failed {
        reason: "内部缓冲分配失败".to_string(),
        elapsed_ms: 40,
    };
    assert!(
        orch.submit_plugin_handshake("vst3-limiter", fail, 210)
            .is_err()
    );
    assert_eq!(orch.phase(), ReconfigBarrierPhase::RollingBack);
}

#[test]
fn degraded_plugin_ratio_exceeded_and_memory_budget_trigger_rollback() {
    let mut orch = build_orch(ReconfigPolicyConfig::default());
    assert!(orch.begin_reconfig(fmt_cfg(96_000, 256), 100).is_ok());
    assert!(orch.advance_fade_out(1_024, -140.0, 0, 0, 0, 110).is_ok());
    assert!(orch.ack_callback_drain(0, 0, 0, 115).is_ok());
    assert!(orch.execute_graph_rebuild(120).is_ok());

    let ok64 = PluginHandshakeOutcome::Prepared {
        reported_latency_samples: 64,
        elapsed_ms: 10,
    };
    let ok16 = PluginHandshakeOutcome::Prepared {
        reported_latency_samples: 16,
        elapsed_ms: 10,
    };
    let to = PluginHandshakeOutcome::TimedOut { elapsed_ms: 1_600 };
    assert!(
        orch.submit_plugin_handshake("vst3-limiter", ok64, 130)
            .is_ok()
    );
    assert!(
        orch.submit_plugin_handshake("clap-reverb", to.clone(), 140)
            .is_ok()
    );
    assert!(
        orch.submit_plugin_handshake("builtin-chorus", to, 145)
            .is_ok()
    );
    assert!(
        orch.submit_plugin_handshake("au-saturator", ok16, 150)
            .is_ok()
    );
    assert!(orch.complete_plugin_handshake_phase(160).is_err());
    assert_eq!(orch.phase(), ReconfigBarrierPhase::RollingBack);

    let mut policy = ReconfigPolicyConfig::default();
    policy.max_rebuild_memory_bytes = 1_048_576;
    let mut big_nodes = default_nodes();
    big_nodes.push(node_cfg(
        "huge-reverb",
        DspNodeKind::ReverbTank,
        16,
        2_000.0,
        None,
        None,
        false,
    ));
    let mut orch2 = must_ok(
        ReconfigBarrierOrchestrator::new(
            policy,
            fmt_cfg(48_000, 256),
            transport_cfg(false, 0, 0.0),
            big_nodes,
            default_plugins(),
            default_endpoints(),
        ),
        "构建内存上限测试失败",
    );
    assert!(orch2.begin_reconfig(fmt_cfg(96_000, 512), 100).is_ok());
    assert!(orch2.advance_fade_out(1_024, -140.0, 0, 0, 0, 110).is_ok());
    assert!(orch2.ack_callback_drain(0, 0, 0, 115).is_ok());
    assert!(
        orch2
            .execute_graph_rebuild(120)
            .is_err_and(|e| e.kind == BarrierErrorKind::RebuildFailed)
    );
    assert_eq!(orch2.phase(), ReconfigBarrierPhase::RollingBack);
}

#[test]
fn transport_clock_continuity_handles_beat_wall_freeze_and_loop_wrap() {
    let mut snap = transport_cfg(true, 96_000, 15.9);
    snap.loop_enabled = true;
    snap.loop_start_beats = 4.0;
    snap.loop_end_beats = 16.0;

    let (after_beat, adj_beat) = must_ok(
        reconcile_transport_clock(
            &snap,
            SampleRateHz(48_000),
            SampleRateHz(96_000),
            100_000,
            256,
            ClockContinuityMode::PreserveMusicalBeat,
        ),
        "节拍连续性换算失败",
    );
    assert!(
        adj_beat.loop_wrapped && adj_beat.monotonic_verified && adj_beat.pdc_delta_samples == 128
    );
    assert!(after_beat.musical_beats >= 4.0 && after_beat.musical_beats < 4.5);

    let (after_wall, adj_wall) = must_ok(
        reconcile_transport_clock(
            &transport_cfg(true, 48_000, 2.0),
            SampleRateHz(48_000),
            SampleRateHz(96_000),
            50_000,
            128,
            ClockContinuityMode::PreserveWallClockSeconds,
        ),
        "墙钟连续性换算失败",
    );
    assert_eq!(after_wall.sample_position, 100_800);
    assert!(adj_wall.sub_sample_phase_error < 1e-6);

    let (after_freeze, _) = must_ok(
        reconcile_transport_clock(
            &transport_cfg(true, 48_000, 2.0),
            SampleRateHz(48_000),
            SampleRateHz(96_000),
            100_000,
            128,
            ClockContinuityMode::FreezeDuringReconfig,
        ),
        "冻结模式换算失败",
    );
    assert_eq!(after_freeze.sample_position, 96_000);
    assert!((after_freeze.musical_beats - 2.0).abs() < 1e-9);
}

#[test]
fn multi_device_rollback_supports_aux_detach_and_critical_halt_reset() {
    let mut orch = build_orch(ReconfigPolicyConfig::default());
    assert_eq!(
        orch.endpoint_rollback_order(),
        vec!["ep-aux-cue", "ep-main-in", "ep-master-out"]
    );
    assert!(orch.begin_reconfig(fmt_cfg(96_000, 256), 500).is_ok());
    assert!(
        orch.record_endpoint_apply(
            "ep-master-out",
            false,
            Some("ASIO 时钟锁定失败".to_string()),
            510
        )
        .is_ok()
    );
    assert_eq!(orch.phase(), ReconfigBarrierPhase::RollingBack);

    assert_eq!(
        orch.record_endpoint_rollback("ep-aux-cue", false, Some("副设备拔出".to_string()), 520),
        Ok(EndpointApplyState::DetachedDegraded)
    );
    assert_eq!(
        orch.record_endpoint_rollback("ep-main-in", true, None, 525),
        Ok(EndpointApplyState::RolledBack)
    );
    assert_eq!(
        orch.record_endpoint_rollback("ep-master-out", true, None, 530),
        Ok(EndpointApplyState::RolledBack)
    );
    let outcome = must_ok(orch.finalize_rollback(535), "主链路回滚");
    assert!(!outcome.fully_restored && outcome.detached_auxiliary_endpoints == vec!["ep-aux-cue"]);
    assert_eq!(orch.phase(), ReconfigBarrierPhase::RolledBack);

    assert!(orch.begin_reconfig(fmt_cfg(96_000, 256), 600).is_ok());
    assert!(orch.begin_rollback("模拟双端故障".to_string(), 610).is_ok());
    assert_eq!(
        orch.record_endpoint_rollback("ep-master-out", false, Some("硬件无响应".to_string()), 620),
        Ok(EndpointApplyState::RollbackFailed)
    );
    assert!(
        orch.finalize_rollback(630)
            .is_err_and(|e| e.kind == BarrierErrorKind::RollbackFailed)
    );
    assert_eq!(orch.phase(), ReconfigBarrierPhase::FaultHalted);
    assert_eq!(
        orch.diagnostic_snapshot().severity,
        BarrierHealthSeverity::CriticalFault
    );

    assert!(orch.begin_reconfig(fmt_cfg(96_000, 256), 640).is_err());
    assert!(orch.reset_from_fault_halt(650).is_ok());
    assert_eq!(orch.phase(), ReconfigBarrierPhase::Idle);
}

#[test]
fn block_fallback_reentrant_rejection_and_global_timeout_work() {
    let mut policy = ReconfigPolicyConfig::default();
    policy.timeout_policy.graph_rebuild.action =
        DegradationAction::DowngradeBlockSizeToSafeFallback;
    let mut orch = build_orch(policy);

    assert!(
        orch.ack_callback_drain(0, 0, 0, 10)
            .is_err_and(|e| e.kind == BarrierErrorKind::InvalidTransition)
    );
    assert!(orch.begin_reconfig(fmt_cfg(48_000, 256), 20).is_err());

    assert!(orch.begin_reconfig(fmt_cfg(96_000, 128), 100).is_ok());
    assert!(
        orch.begin_reconfig(fmt_cfg(44_100, 256), 105)
            .is_err_and(|e| e.kind == BarrierErrorKind::ReentrantRejected)
    );
    assert!(orch.advance_fade_out(1_024, -140.0, 0, 0, 0, 110).is_ok());
    assert!(orch.ack_callback_drain(0, 0, 0, 115).is_ok());
    assert_eq!(
        must_ok(orch.evaluate_timeout(600), "降级块长"),
        Some(DegradationAction::DowngradeBlockSizeToSafeFallback)
    );
    assert_eq!(orch.phase(), ReconfigBarrierPhase::DegradedFallback);
    assert!(orch.resume_from_degraded_block_fallback(610).is_ok());
    assert_eq!(orch.phase(), ReconfigBarrierPhase::GraphAndDelayRebuild);
    assert_eq!(
        must_ok(orch.evaluate_timeout(5_000), "全局超时"),
        Some(DegradationAction::TriggerDeviceRollback)
    );
    assert_eq!(orch.phase(), ReconfigBarrierPhase::RollingBack);
    assert!(orch.diagnostic_snapshot().audit_count >= 6);
}
