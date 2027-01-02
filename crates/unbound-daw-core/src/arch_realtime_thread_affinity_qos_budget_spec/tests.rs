use super::{
    AffinityAllocationPlan, AffinityPlanRequest, CacheDomainId, CallbackBudgetConfig,
    CallbackDeadlineBudget, CoreArchitectureClass, CpuTopologySnapshot, DeadlineBreachSeverity,
    HybridCoreIsolationPolicy, LogicalCpuDescriptor, LogicalCpuId, NumaNodeId,
    OverloadSheddingEngine, PhysicalCoreId, PlatformQosProfile, PluginCriticality,
    PluginShedProfile, QosClass, QosPolicyCatalog, RealtimeAffinityQosError,
    RealtimeAffinityQosSpecEngine, SheddingAction, SheddingLevel, SheddingPolicyConfig,
    SmtAvoidancePolicy, TargetOsPlatform, ThreadRole, XRunTelemetryConfig, XRunTelemetryWindow,
};

fn build_hybrid_desktop_topology() -> CpuTopologySnapshot {
    let mut descriptors = Vec::new();
    for core_idx in 0u16..6u16 {
        for smt_idx in 0u8..2u8 {
            descriptors.push(LogicalCpuDescriptor {
                logical_id: LogicalCpuId(core_idx * 2 + u16::from(smt_idx)),
                physical_core_id: PhysicalCoreId(core_idx),
                core_class: CoreArchitectureClass::PerformanceCore,
                smt_sibling_index: smt_idx,
                l3_cache_domain: CacheDomainId(0),
                numa_node: NumaNodeId(0),
                max_clock_mhz: 5400,
                isolated_by_os: core_idx < 4,
                irq_noise_score: if core_idx == 0 { 5 } else { 10 + core_idx },
            });
        }
    }
    for e_idx in 0u16..4u16 {
        descriptors.push(LogicalCpuDescriptor {
            logical_id: LogicalCpuId(12 + e_idx),
            physical_core_id: PhysicalCoreId(6 + e_idx),
            core_class: CoreArchitectureClass::EfficiencyCore,
            smt_sibling_index: 0,
            l3_cache_domain: CacheDomainId(0),
            numa_node: NumaNodeId(0),
            max_clock_mhz: 3900,
            isolated_by_os: false,
            irq_noise_score: 40 + e_idx,
        });
    }
    match CpuTopologySnapshot::from_descriptors(descriptors) {
        Ok(snapshot) => snapshot,
        Err(err) => {
            assert!(false, "构建混合核心拓扑失败：{}", err);
            fallback_minimal_topology()
        }
    }
}

fn fallback_minimal_topology() -> CpuTopologySnapshot {
    let single = vec![LogicalCpuDescriptor {
        logical_id: LogicalCpuId(0),
        physical_core_id: PhysicalCoreId(0),
        core_class: CoreArchitectureClass::HomogeneousCore,
        smt_sibling_index: 0,
        l3_cache_domain: CacheDomainId(0),
        numa_node: NumaNodeId(0),
        max_clock_mhz: 3000,
        isolated_by_os: true,
        irq_noise_score: 1,
    }];
    match CpuTopologySnapshot::from_descriptors(single) {
        Ok(snap) => snap,
        Err(_) => loop {},
    }
}

fn make_plugin(
    id: &str,
    track: &str,
    criticality: PluginCriticality,
    base_cost_ns: u64,
    oversampling: u8,
    bypassable: bool,
) -> PluginShedProfile {
    PluginShedProfile {
        plugin_id: String::from(id),
        track_name: String::from(track),
        criticality,
        base_cost_ns,
        configured_oversampling: oversampling,
        active_oversampling: oversampling,
        min_oversampling: 1,
        bypassable,
        currently_bypassed: false,
    }
}

fn build_sample_plugins() -> Vec<PluginShedProfile> {
    vec![
        make_plugin(
            "meter-spectrum-01",
            "母线频谱表头",
            PluginCriticality::CosmeticOrMetering,
            180_000,
            2,
            true,
        ),
        make_plugin(
            "aux-hall-reverb",
            "辅助大厅混响",
            PluginCriticality::AuxAmbience,
            240_000,
            4,
            true,
        ),
        make_plugin(
            "lead-synth-saturator",
            "主奏合成器饱和",
            PluginCriticality::MusicalCore,
            200_000,
            8,
            true,
        ),
        make_plugin(
            "master-truepeak-limiter",
            "母线真峰值限制器",
            PluginCriticality::MasterBusEssential,
            120_000,
            4,
            false,
        ),
        make_plugin(
            "vocal-live-monitor-eq",
            "人声实时监听均衡",
            PluginCriticality::LiveMonitoringCritical,
            90_000,
            2,
            false,
        ),
    ]
}

fn default_strict_affinity_request() -> AffinityPlanRequest {
    AffinityPlanRequest {
        dsp_worker_count: 3,
        include_midi_thread: true,
        disk_io_threads: 2,
        ui_bridge_threads: 1,
        plugin_gui_threads: 1,
        smt_policy: SmtAvoidancePolicy::StrictSingleThreadPerPhysicalCore,
        hybrid_policy: HybridCoreIsolationPolicy::StrictPCoreOnlyForAudio,
        allow_same_l3_packing: true,
    }
}

#[test]
fn topology_validation_rejects_empty_duplicate_and_conflicting_classes() {
    assert_eq!(
        CpuTopologySnapshot::from_descriptors(Vec::new()),
        Err(RealtimeAffinityQosError::EmptyCpuTopology)
    );
    let cpu0 = LogicalCpuDescriptor {
        logical_id: LogicalCpuId(0),
        physical_core_id: PhysicalCoreId(0),
        core_class: CoreArchitectureClass::PerformanceCore,
        smt_sibling_index: 0,
        l3_cache_domain: CacheDomainId(0),
        numa_node: NumaNodeId(0),
        max_clock_mhz: 5000,
        isolated_by_os: true,
        irq_noise_score: 5,
    };
    assert_eq!(
        CpuTopologySnapshot::from_descriptors(vec![cpu0.clone(), cpu0.clone()]),
        Err(RealtimeAffinityQosError::DuplicateLogicalCpu(0))
    );
    let mut cpu1 = cpu0.clone();
    cpu1.logical_id = LogicalCpuId(1);
    cpu1.core_class = CoreArchitectureClass::EfficiencyCore;
    cpu1.smt_sibling_index = 1;
    assert!(matches!(
        CpuTopologySnapshot::from_descriptors(vec![cpu0, cpu1]),
        Err(RealtimeAffinityQosError::InvalidCoreTopology(_))
    ));
}

#[test]
fn hybrid_topology_strict_p_core_and_smt_isolation_plan() {
    let topology = build_hybrid_desktop_topology();
    assert!(topology.is_hybrid_architecture());
    assert_eq!(topology.logical_cpu_count(), 16);
    assert_eq!(topology.physical_core_count(), 10);
    assert_eq!(
        topology.physical_core_count_by_class(CoreArchitectureClass::PerformanceCore),
        6
    );
    assert_eq!(
        topology.physical_core_count_by_class(CoreArchitectureClass::EfficiencyCore),
        4
    );

    let Ok(qos) =
        QosPolicyCatalog::build_for_platform(TargetOsPlatform::WindowsMmcss, 2_666_666, 1_800_000)
    else {
        assert!(false, "构建服务质量目录失败");
        return;
    };
    let Ok(plan) =
        AffinityAllocationPlan::build(&topology, &default_strict_affinity_request(), &qos)
    else {
        assert!(false, "构建严格大小核隔离亲和性方案失败");
        return;
    };

    assert!(plan.p_core_isolation_verified);
    assert_eq!(plan.smt_contention_count, 0);
    assert_eq!(plan.e_core_spill_count, 0);
    assert_eq!(plan.effective_headroom_derating_permille, 0);
    assert_eq!(plan.audio_physical_cores.len(), 5);
    assert_eq!(plan.reserved_smt_siblings.len(), 5);

    let master_bindings = plan.bindings_by_role(ThreadRole::AudioCallbackMaster);
    assert_eq!(master_bindings.len(), 1);
    assert_eq!(
        master_bindings[0].primary_core_class,
        CoreArchitectureClass::PerformanceCore
    );
    for bg_role in [
        ThreadRole::DiskStreamingIo,
        ThreadRole::UiMeteringBridge,
        ThreadRole::PluginGuiOffload,
    ] {
        for binding in plan.bindings_by_role(bg_role) {
            assert_eq!(
                binding.primary_core_class,
                CoreArchitectureClass::EfficiencyCore
            );
            assert!(!binding.shares_smt_with_audio);
        }
    }
}

#[test]
fn smt_overflow_and_e_core_spill_apply_budget_derating() {
    let topology = build_hybrid_desktop_topology();
    let Ok(qos) =
        QosPolicyCatalog::build_for_platform(TargetOsPlatform::LinuxRtFifo, 1_333_333, 900_000)
    else {
        assert!(false, "构建 Linux 实时优先级目录失败");
        return;
    };

    let mut req = default_strict_affinity_request();
    req.dsp_worker_count = 7;
    req.include_midi_thread = false;
    assert!(matches!(
        AffinityAllocationPlan::build(&topology, &req, &qos),
        Err(RealtimeAffinityQosError::InsufficientPerformanceCores(_, _))
    ));

    req.smt_policy = SmtAvoidancePolicy::PrimaryAudioExclusiveWorkersShared;
    let Ok(shared_plan) = AffinityAllocationPlan::build(&topology, &req, &qos) else {
        assert!(false, "允许工作线程共享超线程方案构建失败");
        return;
    };
    assert_eq!(shared_plan.smt_contention_count, 2);
    assert_eq!(shared_plan.e_core_spill_count, 0);
    assert!(shared_plan.effective_headroom_derating_permille > 0);

    req.smt_policy = SmtAvoidancePolicy::StrictSingleThreadPerPhysicalCore;
    req.hybrid_policy = HybridCoreIsolationPolicy::PCoreCallbackMixedWorkers;
    let Ok(spill_plan) = AffinityAllocationPlan::build(&topology, &req, &qos) else {
        assert!(false, "允许小核溢出方案构建失败");
        return;
    };
    assert_eq!(spill_plan.smt_contention_count, 0);
    assert_eq!(spill_plan.e_core_spill_count, 2);
    assert!(!spill_plan.p_core_isolation_verified);
    assert!(spill_plan.effective_headroom_derating_permille >= 240);
}

#[test]
fn qos_catalog_monotonic_across_all_platforms_and_validates_priority() {
    for platform in [
        TargetOsPlatform::WindowsMmcss,
        TargetOsPlatform::MacOsAudioWorkgroup,
        TargetOsPlatform::LinuxRtFifo,
        TargetOsPlatform::LinuxSchedDeadline,
    ] {
        let Ok(catalog) = QosPolicyCatalog::build_for_platform(platform, 2_666_666, 1_800_000)
        else {
            assert!(false, "平台 {:?} 的优先级目录构建失败", platform);
            return;
        };
        assert!(catalog.verify_monotonic_hierarchy());
        assert_eq!(catalog.all_profiles().len(), 6);
        if let Some(master) = catalog.profile(ThreadRole::AudioCallbackMaster) {
            assert_eq!(master.qos_class, QosClass::AudioRealtimeCritical);
            assert!(master.power_throttling_disabled);
            assert!(master.priority_inheritance_guard);
            if matches!(
                platform,
                TargetOsPlatform::LinuxSchedDeadline | TargetOsPlatform::MacOsAudioWorkgroup
            ) {
                assert!(master.deadline_runtime_ns.is_some());
                assert_eq!(master.deadline_period_ns, Some(2_666_666));
            }
        } else {
            assert!(false, "缺少主回调线程服务质量配置");
        }
    }

    let bad_profile = PlatformQosProfile {
        platform: TargetOsPlatform::LinuxRtFifo,
        role: ThreadRole::AudioCallbackMaster,
        qos_class: QosClass::AudioRealtimeCritical,
        priority_level: 120,
        scheduler_policy_name: String::from("SCHED_FIFO"),
        deadline_runtime_ns: None,
        deadline_period_ns: None,
        priority_inheritance_guard: true,
        power_throttling_disabled: true,
    };
    assert!(matches!(
        bad_profile.validate(),
        Err(RealtimeAffinityQosError::InvalidQosPriorityRange(
            TargetOsPlatform::LinuxRtFifo,
            120
        ))
    ));
}

#[test]
fn callback_deadline_budget_math_and_severity_classification() {
    let cfg = CallbackBudgetConfig::balanced_pro_audio(48_000, 128);
    let Ok(budget) = CallbackDeadlineBudget::compute(&cfg, 0) else {
        assert!(false, "计算 48kHz 128 帧回调预算失败");
        return;
    };
    assert_eq!(budget.period_ns, 2_666_666);
    assert_eq!(
        budget.driver_io_ns
            + budget.dsp_graph_ns
            + budget.worker_sync_ns
            + budget.safety_headroom_ns,
        budget.period_ns
    );
    assert_eq!(
        budget.evaluate_callback(1_200_000).severity,
        DeadlineBreachSeverity::Nominal
    );
    assert_eq!(
        budget.evaluate_callback(2_100_000).severity,
        DeadlineBreachSeverity::Elevated
    );
    assert_eq!(
        budget.evaluate_callback(2_400_000).severity,
        DeadlineBreachSeverity::SoftBreach
    );
    let xrun = budget.evaluate_callback(2_900_000);
    assert_eq!(xrun.severity, DeadlineBreachSeverity::HardXRun);
    assert!(xrun.headroom_remaining_ns < 0);

    let mut invalid_ratio = cfg;
    invalid_ratio.safety_headroom_permille = 200;
    assert_eq!(
        CallbackDeadlineBudget::compute(&invalid_ratio, 0),
        Err(RealtimeAffinityQosError::InvalidBudgetRatio(1050))
    );
    assert_eq!(
        CallbackDeadlineBudget::compute(&CallbackBudgetConfig::balanced_pro_audio(1_000, 128), 0),
        Err(RealtimeAffinityQosError::InvalidSampleRate(1_000))
    );
}

#[test]
fn telemetry_window_tracks_burst_percentiles_and_rejects_regression() {
    let Ok(budget) =
        CallbackDeadlineBudget::compute(&CallbackBudgetConfig::balanced_pro_audio(48_000, 128), 0)
    else {
        assert!(false, "预算初始化失败");
        return;
    };
    let Ok(mut window) = XRunTelemetryWindow::new(XRunTelemetryConfig {
        window_capacity: 16,
        burst_window_cycles: 8,
        burst_xrun_threshold: 3,
        ewma_alpha_permille: 250,
    }) else {
        assert!(false, "统计窗口初始化失败");
        return;
    };
    for seq in 1u64..=10u64 {
        assert!(window.record_sample(seq, 1_100_000, &budget).is_ok());
    }
    assert_eq!(
        window.record_sample(10, 1_100_000, &budget),
        Err(RealtimeAffinityQosError::TelemetryTimestampRegression(
            10, 10
        ))
    );
    for seq in 11u64..=13u64 {
        assert!(window.record_sample(seq, 2_850_000, &budget).is_ok());
    }
    let stats = window.snapshot_stats();
    assert_eq!(stats.window_sample_count, 13);
    assert_eq!(stats.hard_xrun_count, 3);
    assert_eq!(stats.consecutive_xruns, 3);
    assert!(stats.burst_overload_active);
    assert!(stats.p99_observed_ns >= stats.p95_observed_ns);
    assert!(stats.jitter_ratio_permille > 2000);
}

#[test]
fn multi_level_shedding_escalation_emergency_protection_and_hysteresis_recovery() {
    let Ok(mut engine) = RealtimeAffinityQosSpecEngine::initialize(
        build_hybrid_desktop_topology(),
        TargetOsPlatform::MacOsAudioWorkgroup,
        default_strict_affinity_request(),
        CallbackBudgetConfig::balanced_pro_audio(48_000, 128),
        XRunTelemetryConfig {
            window_capacity: 64,
            burst_window_cycles: 16,
            burst_xrun_threshold: 3,
            ewma_alpha_permille: 400,
        },
        SheddingPolicyConfig {
            level1_ewma_permille: 750,
            level2_ewma_permille: 830,
            level3_ewma_permille: 900,
            level4_emergency_single_cycle_permille: 1350,
            consecutive_soft_breach_escalate: 3,
            consecutive_xrun_escalate: 2,
            recovery_ceiling_permille: 600,
            min_nominal_cycles_for_recovery: 6,
            min_cooldown_cycles_between_changes: 2,
        },
    ) else {
        assert!(false, "初始化规范引擎失败");
        return;
    };
    for plugin in build_sample_plugins() {
        assert!(engine.register_plugin(plugin).is_ok());
    }
    assert!(engine.audit_spec_compliance().overall_compliant);

    let Ok(step1) = engine.ingest_callback_telemetry(1, 2_150_000) else {
        assert!(false, "注入周期 1 失败");
        return;
    };
    assert_eq!(
        step1.shedding_decision.next_level,
        SheddingLevel::Level1OversamplingStepDown
    );
    assert!(
        step1
            .shedding_decision
            .actions
            .iter()
            .any(|act| matches!(act, SheddingAction::ReduceOversampling { .. }))
    );

    let Ok(emergency) = engine.ingest_callback_telemetry(2, 3_800_000) else {
        assert!(false, "注入紧急过载周期失败");
        return;
    };
    assert_eq!(
        emergency.shedding_decision.next_level,
        SheddingLevel::Level4EmergencySafeMode
    );
    assert_eq!(emergency.shedding_decision.protected_plugins_preserved, 2);
    assert!(
        engine
            .plugin("master-truepeak-limiter")
            .is_some_and(|p| !p.currently_bypassed)
    );
    assert!(
        engine
            .plugin("vocal-live-monitor-eq")
            .is_some_and(|p| !p.currently_bypassed)
    );
    assert!(
        engine
            .plugin("meter-spectrum-01")
            .is_some_and(|p| p.currently_bypassed)
    );

    for seq in 3u64..=36u64 {
        assert!(engine.ingest_callback_telemetry(seq, 900_000).is_ok());
    }
    assert_eq!(engine.shedding_level(), SheddingLevel::Level0Nominal);
    assert!(
        engine
            .plugin("meter-spectrum-01")
            .is_some_and(|p| !p.currently_bypassed && p.active_oversampling == 2)
    );
    assert!(
        engine
            .plugin("lead-synth-saturator")
            .is_some_and(|p| !p.currently_bypassed && p.active_oversampling == 8)
    );
}

#[test]
fn shedding_engine_validation_and_chinese_error_display_coverage() {
    let mut bad_policy = SheddingPolicyConfig::default_pro_audio();
    bad_policy.level2_ewma_permille = 700;
    assert!(matches!(
        OverloadSheddingEngine::new(bad_policy),
        Err(RealtimeAffinityQosError::InvalidThresholdOrder(_))
    ));

    let errors = [
        RealtimeAffinityQosError::InvalidSampleRate(4000),
        RealtimeAffinityQosError::InvalidBufferFrames(4),
        RealtimeAffinityQosError::EmptyCpuTopology,
        RealtimeAffinityQosError::DuplicateLogicalCpu(2),
        RealtimeAffinityQosError::InvalidCoreTopology(String::from("拓扑异常")),
        RealtimeAffinityQosError::InsufficientPerformanceCores(8, 4),
        RealtimeAffinityQosError::InvalidWorkerRoleCount(ThreadRole::DspGraphWorker, 0),
        RealtimeAffinityQosError::InvalidBudgetRatio(950),
        RealtimeAffinityQosError::InvalidThresholdOrder(String::from("阈值顺序错误")),
        RealtimeAffinityQosError::InvalidWindowSize(2),
        RealtimeAffinityQosError::InvalidOversamplingFactor(3),
        RealtimeAffinityQosError::DuplicatePluginNode(String::from("p1")),
        RealtimeAffinityQosError::InvalidQosPriorityRange(TargetOsPlatform::WindowsMmcss, 99),
        RealtimeAffinityQosError::TelemetryTimestampRegression(9, 8),
        RealtimeAffinityQosError::ZeroDeadlineBudget,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
