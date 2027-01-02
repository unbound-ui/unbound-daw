use super::{
    BusId, BypassScope, CompensationAction, ConflictResolutionPolicy, LatencyWarningKind,
    LiveLowLatencyPolicy, ManualOverrideRegistry, ManualOverrideRule, OverrideMode, PdcSpecError,
    PluginCategory, PluginInstanceId, PluginLatencyNode, RuleId, SessionTopology, SidechainLink,
    TrackId, TrackNode, build_live_tracking_preset, build_mastering_strict_preset,
    build_mixing_full_pdc_preset, evaluate_pdc_plan, format_plan_summary, ms_to_samples,
    samples_to_ms, verify_plan_checksum,
};

fn make_plugin(
    id: &str,
    track_id: &str,
    name: &str,
    category: PluginCategory,
    reported_latency_samples: u64,
    order_index: usize,
) -> PluginLatencyNode {
    PluginLatencyNode {
        id: PluginInstanceId(String::from(id)),
        track_id: TrackId(String::from(track_id)),
        display_name: String::from(name),
        category,
        reported_latency_samples,
        bypassed_by_user: false,
        is_essential_for_monitoring: false,
        has_zero_latency_variant: false,
        order_index,
        is_hardware_insert: false,
        dry_wet_ratio: 1.0,
    }
}

fn make_track(id: &str, name: &str, plugins: Vec<PluginLatencyNode>) -> TrackNode {
    TrackNode {
        id: TrackId(String::from(id)),
        display_name: String::from(name),
        record_armed: false,
        input_monitoring: false,
        route_target: None,
        is_master: false,
        is_parallel_group: false,
        parallel_group_id: None,
        plugins,
    }
}

fn make_rule(
    rule_id: &str,
    plugin_id: &str,
    mode: OverrideMode,
    locked: bool,
) -> ManualOverrideRule {
    ManualOverrideRule {
        rule_id: RuleId(String::from(rule_id)),
        plugin_id: PluginInstanceId(String::from(plugin_id)),
        mode,
        priority: 100,
        reason: String::from("测试规则"),
        preserve_on_bypass: false,
        created_revision: 0,
        locked,
    }
}

#[test]
fn test_manual_override_modes_and_negative_clamp() -> Result<(), PdcSpecError> {
    let mut topology = SessionTopology::new(48_000, 128)?;
    let p_auto = make_plugin("p1", "t1", "自动均衡", PluginCategory::Equalizer, 100, 0);
    let p_off = make_plugin("p2", "t1", "偏移压缩", PluginCategory::Dynamics, 200, 1);
    let p_fix = make_plugin(
        "p3",
        "t1",
        "固定限幅",
        PluginCategory::LookaheadLimiter,
        50,
        2,
    );
    let p_zero = make_plugin("p4", "t1", "强制清零", PluginCategory::LinearPhase, 1024, 3);
    let p_neg = make_plugin("p5", "t1", "负偏移钳制", PluginCategory::Other, 30, 4);
    topology.insert_track(make_track(
        "t1",
        "主唱",
        vec![p_auto, p_off, p_fix, p_zero, p_neg],
    ))?;

    let mut registry = ManualOverrideRegistry::new();
    registry.upsert_rule(make_rule("r1", "p1", OverrideMode::Auto, false))?;
    registry.upsert_rule(make_rule("r2", "p2", OverrideMode::ManualOffset(50), false))?;
    registry.upsert_rule(make_rule(
        "r3",
        "p3",
        OverrideMode::FixedLatency(180),
        false,
    ))?;
    registry.upsert_rule(make_rule("r4", "p4", OverrideMode::ZeroForced, false))?;
    registry.upsert_rule(make_rule(
        "r5",
        "p5",
        OverrideMode::ManualOffset(-80),
        false,
    ))?;

    let mut policy = build_mixing_full_pdc_preset();
    policy.clamp_negative_offsets = true;
    let plan = evaluate_pdc_plan(&topology, &registry, &policy)?;

    assert_eq!(
        plan.plugin_decisions
            .get(&PluginInstanceId(String::from("p1")))
            .map(|d| d.effective_samples),
        Some(100)
    );
    assert_eq!(
        plan.plugin_decisions
            .get(&PluginInstanceId(String::from("p2")))
            .map(|d| d.effective_samples),
        Some(250)
    );
    assert_eq!(
        plan.plugin_decisions
            .get(&PluginInstanceId(String::from("p3")))
            .map(|d| d.effective_samples),
        Some(180)
    );
    assert_eq!(
        plan.plugin_decisions
            .get(&PluginInstanceId(String::from("p4")))
            .map(|d| d.effective_samples),
        Some(0)
    );
    assert_eq!(
        plan.plugin_decisions
            .get(&PluginInstanceId(String::from("p5")))
            .map(|d| d.effective_samples),
        Some(0)
    );
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.kind == LatencyWarningKind::NegativeClamped)
    );
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.kind == LatencyWarningKind::OverrideExceedsReported)
    );

    policy.clamp_negative_offsets = false;
    let err = evaluate_pdc_plan(&topology, &registry, &policy);
    assert!(matches!(
        err,
        Err(PdcSpecError::NegativeEffectiveLatency { .. })
    ));
    Ok(())
}

#[test]
fn test_registry_locking_and_clear_unlocked() -> Result<(), PdcSpecError> {
    let mut registry = ManualOverrideRegistry::new();
    let rev1 = registry.upsert_rule(make_rule("r1", "p1", OverrideMode::ZeroForced, true))?;
    let rev2 =
        registry.upsert_rule(make_rule("r2", "p2", OverrideMode::FixedLatency(64), false))?;
    assert!(rev2 > rev1);
    assert_eq!(registry.len(), 2);

    let locked_update = registry.upsert_rule(make_rule("r1b", "p1", OverrideMode::Auto, false));
    assert!(matches!(
        locked_update,
        Err(PdcSpecError::LockedRuleProtected { .. })
    ));

    let locked_remove = registry.remove_rule(&PluginInstanceId(String::from("p1")));
    assert!(matches!(
        locked_remove,
        Err(PdcSpecError::LockedRuleProtected { .. })
    ));

    let cleared = registry.clear_unlocked();
    assert_eq!(cleared, 1);
    assert_eq!(registry.len(), 1);

    registry.set_locked(&PluginInstanceId(String::from("p1")), false)?;
    let removed = registry.remove_rule(&PluginInstanceId(String::from("p1")))?;
    assert_eq!(removed.rule_id.0, "r1");
    assert!(registry.is_empty());
    Ok(())
}

#[test]
fn test_live_low_latency_bypass_and_substitution() -> Result<(), PdcSpecError> {
    let mut topology = SessionTopology::new(48_000, 64)?;
    let mut p_heavy = make_plugin(
        "p1",
        "t1",
        "线性相位均衡",
        PluginCategory::LinearPhase,
        1024,
        0,
    );
    p_heavy.has_zero_latency_variant = true;
    let p_conv = make_plugin(
        "p2",
        "t1",
        "卷积混响",
        PluginCategory::ConvolutionReverb,
        2048,
        1,
    );
    let mut p_essential = make_plugin("p3", "t1", "监听箱头", PluginCategory::Dynamics, 512, 2);
    p_essential.is_essential_for_monitoring = true;
    let p_util = make_plugin("p4", "t1", "增益工具", PluginCategory::Utility, 300, 3);

    let mut armed = make_track("t1", "录音吉他", vec![p_heavy, p_conv, p_essential, p_util]);
    armed.record_armed = true;
    topology.insert_track(armed)?;

    let p_bg = make_plugin(
        "p5",
        "t2",
        "背景母带限幅",
        PluginCategory::LookaheadLimiter,
        1024,
        0,
    );
    topology.insert_track(make_track("t2", "伴奏", vec![p_bg]))?;

    let registry = ManualOverrideRegistry::new();
    let policy = build_live_tracking_preset(48_000);
    let plan = evaluate_pdc_plan(&topology, &registry, &policy)?;

    assert_eq!(
        plan.plugin_decisions
            .get(&PluginInstanceId(String::from("p1")))
            .map(|d| d.action),
        Some(CompensationAction::SubstituteZeroLatency)
    );
    assert_eq!(
        plan.plugin_decisions
            .get(&PluginInstanceId(String::from("p2")))
            .map(|d| d.action),
        Some(CompensationAction::BypassDropLatency)
    );
    assert_eq!(
        plan.plugin_decisions
            .get(&PluginInstanceId(String::from("p3")))
            .map(|d| d.action),
        Some(CompensationAction::KeepActive)
    );
    assert_eq!(
        plan.plugin_decisions
            .get(&PluginInstanceId(String::from("p4")))
            .map(|d| d.action),
        Some(CompensationAction::KeepActive)
    );
    assert_eq!(
        plan.plugin_decisions
            .get(&PluginInstanceId(String::from("p5")))
            .map(|d| d.action),
        Some(CompensationAction::KeepActive)
    );

    let t1_sum = plan.track_summaries.get(&TrackId(String::from("t1")));
    assert_eq!(t1_sum.map(|s| s.compensation_delay_samples), Some(0));
    assert_eq!(t1_sum.map(|s| s.bypassed_plugin_count), Some(2));
    assert_eq!(t1_sum.map(|s| s.total_effective_samples), Some(812));
    Ok(())
}

#[test]
fn test_conflict_resolution_policies() -> Result<(), PdcSpecError> {
    let mut topology = SessionTopology::new(48_000, 128)?;
    let p1 = make_plugin(
        "p1",
        "t1",
        "母带压限",
        PluginCategory::LookaheadLimiter,
        512,
        0,
    );
    let mut track = make_track("t1", "人声监听", vec![p1]);
    track.input_monitoring = true;
    topology.insert_track(track)?;

    let mut registry = ManualOverrideRegistry::new();
    registry.upsert_rule(make_rule(
        "r1",
        "p1",
        OverrideMode::FixedLatency(400),
        false,
    ))?;

    let mut prefer_manual = build_live_tracking_preset(48_000);
    prefer_manual.conflict_policy = ConflictResolutionPolicy::PreferManualOverride;
    let plan_manual = evaluate_pdc_plan(&topology, &registry, &prefer_manual)?;
    assert_eq!(
        plan_manual
            .plugin_decisions
            .get(&PluginInstanceId(String::from("p1")))
            .map(|d| d.effective_samples),
        Some(400)
    );
    assert_eq!(
        plan_manual
            .plugin_decisions
            .get(&PluginInstanceId(String::from("p1")))
            .map(|d| d.action),
        Some(CompensationAction::KeepActive)
    );

    let mut prefer_live = build_live_tracking_preset(48_000);
    prefer_live.conflict_policy = ConflictResolutionPolicy::PreferLiveLowLatency;
    let plan_live = evaluate_pdc_plan(&topology, &registry, &prefer_live)?;
    assert_eq!(
        plan_live
            .plugin_decisions
            .get(&PluginInstanceId(String::from("p1")))
            .map(|d| d.effective_samples),
        Some(0)
    );
    assert_eq!(
        plan_live
            .plugin_decisions
            .get(&PluginInstanceId(String::from("p1")))
            .map(|d| d.action),
        Some(CompensationAction::BypassDropLatency)
    );

    let mut strict = build_live_tracking_preset(48_000);
    strict.conflict_policy = ConflictResolutionPolicy::StrictReject;
    let strict_res = evaluate_pdc_plan(&topology, &registry, &strict);
    assert!(matches!(
        strict_res,
        Err(PdcSpecError::OverrideConflictRejected { .. })
    ));

    let mut strict_master = build_mastering_strict_preset();
    strict_master.enabled = true;
    strict_master.scope = BypassScope::GlobalLiveLowLatency;
    strict_master.max_track_latency_ms = 1.0;
    let strict_master_res = evaluate_pdc_plan(&topology, &registry, &strict_master);
    assert!(matches!(
        strict_master_res,
        Err(PdcSpecError::OverrideConflictRejected { .. })
    ));
    Ok(())
}

#[test]
fn test_bus_dag_alignment_and_cycle_detection() -> Result<(), PdcSpecError> {
    let mut topology = SessionTopology::new(48_000, 128)?;
    topology.insert_bus_route(
        BusId(String::from("bus_drums")),
        Some(BusId(String::from("bus_mix"))),
    )?;
    topology.insert_bus_route(BusId(String::from("bus_mix")), None)?;

    let mut t_kick = make_track(
        "t_kick",
        "底鼓",
        vec![make_plugin(
            "pk",
            "t_kick",
            "瞬态整形",
            PluginCategory::Dynamics,
            600,
            0,
        )],
    );
    t_kick.route_target = Some(BusId(String::from("bus_drums")));
    topology.insert_track(t_kick)?;

    let mut t_snare = make_track(
        "t_snare",
        "军鼓",
        vec![make_plugin(
            "ps",
            "t_snare",
            "均衡器",
            PluginCategory::Equalizer,
            100,
            0,
        )],
    );
    t_snare.route_target = Some(BusId(String::from("bus_drums")));
    topology.insert_track(t_snare)?;

    let t_bass = make_track(
        "t_bass",
        "贝斯",
        vec![make_plugin(
            "pb",
            "t_bass",
            "低频压缩",
            PluginCategory::Dynamics,
            200,
            0,
        )],
    );
    topology.insert_track(t_bass)?;

    let plan = evaluate_pdc_plan(
        &topology,
        &ManualOverrideRegistry::new(),
        &build_mixing_full_pdc_preset(),
    )?;
    assert_eq!(plan.critical_path_latency_samples, 600);
    assert_eq!(
        plan.bus_latencies.get(&BusId(String::from("bus_mix"))),
        Some(&600)
    );
    assert_eq!(
        plan.track_summaries
            .get(&TrackId(String::from("t_bass")))
            .map(|s| s.compensation_delay_samples),
        Some(400)
    );

    let mut cyclic = SessionTopology::new(48_000, 128)?;
    cyclic.insert_bus_route(BusId(String::from("a")), Some(BusId(String::from("b"))))?;
    cyclic.insert_bus_route(BusId(String::from("b")), Some(BusId(String::from("a"))))?;
    let err = evaluate_pdc_plan(
        &cyclic,
        &ManualOverrideRegistry::new(),
        &build_mixing_full_pdc_preset(),
    );
    assert!(matches!(err, Err(PdcSpecError::BusRouteCycle { .. })));
    Ok(())
}

#[test]
fn test_warnings_parallel_sidechain_and_hardware() -> Result<(), PdcSpecError> {
    let mut topology = SessionTopology::new(48_000, 128)?;
    let mut hw = make_plugin(
        "p_hw",
        "t1",
        "模拟压缩器",
        PluginCategory::HardwareInsert,
        0,
        0,
    );
    hw.is_hardware_insert = true;
    let mut par = make_plugin("p_par", "t1", "并联饱和", PluginCategory::Dynamics, 128, 1);
    par.dry_wet_ratio = 0.5;
    let mut t1 = make_track("t1", "并联组A", vec![hw, par]);
    t1.is_parallel_group = true;
    t1.parallel_group_id = Some(String::from("grp1"));
    topology.insert_track(t1)?;

    let mut t2 = make_track(
        "t2",
        "并联组B",
        vec![make_plugin(
            "p_b",
            "t2",
            "线性均衡",
            PluginCategory::LinearPhase,
            512,
            0,
        )],
    );
    t2.is_parallel_group = true;
    t2.parallel_group_id = Some(String::from("grp1"));
    topology.insert_track(t2)?;

    topology.add_sidechain_link(SidechainLink {
        source_track_id: TrackId(String::from("t1")),
        target_plugin_id: PluginInstanceId(String::from("p_b")),
        target_track_id: TrackId(String::from("t2")),
    })?;

    let policy = LiveLowLatencyPolicy {
        warn_total_latency_ms: 5.0,
        ..build_mixing_full_pdc_preset()
    };
    let plan = evaluate_pdc_plan(&topology, &ManualOverrideRegistry::new(), &policy)?;

    assert!(
        plan.warnings
            .iter()
            .any(|w| w.kind == LatencyWarningKind::UncompensatedHardwareInsert)
    );
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.kind == LatencyWarningKind::ParallelPhaseRisk)
    );
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.kind == LatencyWarningKind::SidechainMismatch)
    );
    assert!(
        plan.warnings
            .iter()
            .any(|w| w.kind == LatencyWarningKind::ExcessiveTotalLatency)
    );
    Ok(())
}

#[test]
fn test_validation_errors_and_chinese_messages() {
    let err_rate = SessionTopology::new(1000, 128);
    assert!(matches!(
        err_rate,
        Err(PdcSpecError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err_rate {
        assert!(e.to_string().contains("采样率无效"));
    }

    let err_buf = SessionTopology::new(48_000, 4);
    assert!(matches!(
        err_buf,
        Err(PdcSpecError::InvalidBufferSize { .. })
    ));
    if let Err(e) = err_buf {
        assert!(e.to_string().contains("缓冲区大小无效"));
    }

    let mut topology = SessionTopology {
        sample_rate_hz: 48_000,
        buffer_size_samples: 128,
        tracks: std::collections::BTreeMap::new(),
        bus_routes: std::collections::BTreeMap::new(),
        sidechain_links: Vec::new(),
    };
    let mut bad_plugin = make_plugin("p_bad", "t1", "异常插件", PluginCategory::Other, 10, 0);
    bad_plugin.dry_wet_ratio = 1.5;
    topology.tracks.insert(
        TrackId(String::from("t1")),
        make_track("t1", "测试", vec![bad_plugin]),
    );
    let err_dw = topology.validate();
    assert!(matches!(
        err_dw,
        Err(PdcSpecError::InvalidDryWetRatio { .. })
    ));
}

#[test]
fn test_checksum_summary_and_unit_conversions() -> Result<(), PdcSpecError> {
    assert_eq!(ms_to_samples(10.0, 48_000), 480);
    assert!((samples_to_ms(480, 48_000) - 10.0).abs() < 1e-6);

    let mut topology = SessionTopology::new(48_000, 128)?;
    topology.insert_track(make_track(
        "t1",
        "主输出",
        vec![make_plugin(
            "p1",
            "t1",
            "限幅器",
            PluginCategory::LookaheadLimiter,
            240,
            0,
        )],
    ))?;

    let plan = evaluate_pdc_plan(
        &topology,
        &ManualOverrideRegistry::new(),
        &build_mixing_full_pdc_preset(),
    )?;
    verify_plan_checksum(&plan, &plan.plan_checksum_hex)?;

    let mismatch = verify_plan_checksum(&plan, "0000000000000000");
    assert!(matches!(
        mismatch,
        Err(PdcSpecError::ChecksumMismatch { .. })
    ));

    let summary = format_plan_summary(&plan);
    assert!(summary.contains("插件延迟补偿计划"));
    assert!(summary.contains("关键路径总延迟"));
    assert!(summary.contains(&plan.plan_checksum_hex));
    Ok(())
}
