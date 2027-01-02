use super::*;
use std::collections::BTreeSet;

fn make_core(
    logical_id: u32,
    physical_core_id: u32,
    numa_node: u16,
    cluster_id: u16,
    core_class: CoreClass,
    smt_sibling_id: Option<u32>,
    base_freq_mhz: u32,
    max_turbo_mhz: u32,
) -> LogicalCoreDescriptor {
    LogicalCoreDescriptor {
        logical_id,
        physical_core_id,
        numa_node,
        cluster_id,
        core_class,
        smt_sibling_id,
        base_freq_mhz,
        max_turbo_mhz,
        l2_cache_kb: if core_class.is_performance() {
            2048
        } else {
            1024
        },
        supports_rt_pinning: true,
    }
}

fn build_hybrid_topology() -> Result<CpuTopologyModel, WorkerPoolSpecError> {
    let descriptors = vec![
        make_core(0, 0, 0, 0, CoreClass::Performance, Some(1), 3400, 5600),
        make_core(1, 0, 0, 0, CoreClass::Performance, Some(0), 3400, 5600),
        make_core(2, 1, 0, 0, CoreClass::Performance, Some(3), 3400, 5500),
        make_core(3, 1, 0, 0, CoreClass::Performance, Some(2), 3400, 5500),
        make_core(4, 2, 0, 0, CoreClass::Performance, Some(5), 3400, 5400),
        make_core(5, 2, 0, 0, CoreClass::Performance, Some(4), 3400, 5400),
        make_core(6, 3, 1, 1, CoreClass::Performance, Some(7), 3400, 5300),
        make_core(7, 3, 1, 1, CoreClass::Performance, Some(6), 3400, 5300),
        make_core(8, 4, 0, 2, CoreClass::Efficiency, None, 2500, 4200),
        make_core(9, 5, 0, 2, CoreClass::Efficiency, None, 2500, 4200),
        make_core(10, 6, 1, 3, CoreClass::LowPowerEfficiency, None, 1200, 2400),
    ];
    CpuTopologyModel::build(descriptors)
}

#[test]
fn topology_modeling_and_summary_cover_heterogeneous_smt() {
    let topology = match build_hybrid_topology() {
        Ok(model) => model,
        Err(err) => {
            assert!(false, "异构拓扑构建不应失败: {}", err);
            return;
        }
    };

    let summary = topology.summary();
    assert_eq!(summary.total_logical_cores, 11);
    assert_eq!(summary.total_physical_cores, 7);
    assert_eq!(summary.performance_physical_cores, 4);
    assert_eq!(summary.performance_logical_cores, 8);
    assert_eq!(summary.efficiency_logical_cores, 2);
    assert_eq!(summary.low_power_efficiency_logical_cores, 1);
    assert!(summary.smt_enabled);
    assert!(summary.is_heterogeneous);
    assert_eq!(summary.numa_nodes, BTreeSet::from([0, 1]));

    let core0 = topology.get_core(0);
    assert!(core0.is_some());
    if let Some(c0) = core0 {
        assert_eq!(c0.cluster_id, 0);
        assert_eq!(c0.l2_cache_kb, 2048);
        assert!(c0.is_primary_smt_thread());
        assert_eq!(c0.core_class.display_name(), "性能核");
    }

    let core10 = topology.get_core(10);
    assert!(core10.is_some());
    if let Some(c10) = core10 {
        assert_eq!(c10.core_class.display_name(), "超低功耗能效核");
        assert!(c10.is_primary_smt_thread());
    }

    assert_eq!(topology.physical_to_logical().get(&0), Some(&vec![0, 1]));
}

#[test]
fn topology_validation_rejects_invalid_inputs_with_chinese_messages() {
    let empty_err = CpuTopologyModel::build(Vec::new());
    assert_eq!(empty_err, Err(WorkerPoolSpecError::EmptyTopology));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("处理器拓扑为空"));
    }

    let dup_err = CpuTopologyModel::build(vec![
        make_core(0, 0, 0, 0, CoreClass::Performance, None, 3000, 4500),
        make_core(0, 1, 0, 0, CoreClass::Performance, None, 3000, 4500),
    ]);
    assert!(matches!(
        dup_err,
        Err(WorkerPoolSpecError::DuplicateLogicalCore { logical_id: 0 })
    ));

    let freq_err = CpuTopologyModel::build(vec![make_core(
        0,
        0,
        0,
        0,
        CoreClass::Performance,
        None,
        4500,
        4000,
    )]);
    assert!(matches!(
        freq_err,
        Err(WorkerPoolSpecError::InvalidCoreFrequency { logical_id: 0, .. })
    ));

    let self_smt_err = CpuTopologyModel::build(vec![make_core(
        0,
        0,
        0,
        0,
        CoreClass::Performance,
        Some(0),
        3000,
        4500,
    )]);
    assert!(matches!(
        self_smt_err,
        Err(WorkerPoolSpecError::SmtSiblingSelfReference { logical_id: 0 })
    ));

    let missing_smt_err = CpuTopologyModel::build(vec![make_core(
        0,
        0,
        0,
        0,
        CoreClass::Performance,
        Some(99),
        3000,
        4500,
    )]);
    assert!(matches!(
        missing_smt_err,
        Err(WorkerPoolSpecError::SmtSiblingNotFound {
            logical_id: 0,
            sibling_id: 99
        })
    ));

    let asym_err = CpuTopologyModel::build(vec![
        make_core(0, 0, 0, 0, CoreClass::Performance, Some(1), 3000, 4500),
        make_core(1, 0, 0, 0, CoreClass::Performance, None, 3000, 4500),
    ]);
    assert!(matches!(
        asym_err,
        Err(WorkerPoolSpecError::SmtSiblingAsymmetric {
            logical_id: 0,
            sibling_id: 1
        })
    ));

    let phys_mismatch_err = CpuTopologyModel::build(vec![
        make_core(0, 0, 0, 0, CoreClass::Performance, Some(1), 3000, 4500),
        make_core(1, 1, 0, 0, CoreClass::Performance, Some(0), 3000, 4500),
    ]);
    assert!(matches!(
        phys_mismatch_err,
        Err(WorkerPoolSpecError::SmtSiblingPhysicalCoreMismatch {
            logical_id: 0,
            sibling_id: 1
        })
    ));
}

#[test]
fn strict_p_core_affinity_plan_isolates_smt_and_efficiency_cores() {
    let topology = match build_hybrid_topology() {
        Ok(model) => model,
        Err(err) => {
            assert!(false, "构建拓扑失败: {}", err);
            return;
        }
    };

    let config = AffinityPlanConfig {
        realtime_dsp_worker_count: 2,
        smt_policy: SmtAvoidancePolicy::StrictPhysicalIsolation,
        forbid_realtime_on_efficiency_cores: true,
        reserved_os_cores: BTreeSet::new(),
        preferred_numa_node: Some(0),
        include_background_preload_binding: true,
        include_ui_metering_binding: true,
    };

    let plan = match plan_worker_pool_affinity(&topology, &config) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "亲和绑核规划不应失败: {}", err);
            return;
        }
    };

    assert!(plan.p_core_e_core_isolated);
    assert!(plan.smt_conflict_free);
    assert_eq!(plan.realtime_mask.core_count(), 3);
    assert!(plan.realtime_mask.contains(0));
    assert!(plan.realtime_mask.contains(2));
    assert!(plan.realtime_mask.contains(4));
    assert_eq!(plan.excluded_smt_siblings, BTreeSet::from([1, 3, 5]));
    assert!(plan.realtime_mask.is_disjoint(&plan.background_mask));
    assert!(plan.background_mask.contains(8));
    assert!(plan.background_mask.contains(9));
    assert!(plan.background_mask.contains(10));
    assert!(
        plan.realtime_mask
            .intersection(&plan.background_mask)
            .is_empty()
    );

    assert_eq!(plan.bindings.len(), 5);
    assert_eq!(plan.bindings[0].role, ThreadRole::AudioCallbackMaster);
    assert_eq!(
        plan.bindings[0].priority_spec.priority_class,
        RtPriorityClass::AudioCritical
    );
    assert_eq!(plan.bindings[0].priority_spec.posix_fifo_priority, 85);
    assert!(plan.bindings[0].priority_spec.lock_memory_pages);
    assert!(plan.bindings[0].priority_spec.disable_power_throttling);
    assert_eq!(plan.bindings[0].excluded_smt_sibling, Some(1));
    assert_eq!(plan.bindings[0].numa_node, 0);
    assert_eq!(plan.bindings[0].role.display_name(), "主音频回调线程");

    assert_eq!(plan.bindings[3].role, ThreadRole::UiAndMeteringWorker);
    assert_eq!(plan.bindings[3].role.display_name(), "界面与电平表线程");
    assert_eq!(plan.bindings[4].role, ThreadRole::BackgroundPreloadWorker);
    assert_eq!(plan.bindings[4].role.display_name(), "后台预读流线程");
    assert_eq!(plan.diagnostics.len(), 1);
    assert_eq!(plan.diagnostics[0].severity, AuditSeverity::Info);
}

#[test]
fn affinity_mask_supports_multi_word_bitmaps_over_64_cores() {
    let empty_mask = AffinityMask::from_cores(Vec::<u32>::new());
    assert!(empty_mask.is_empty());
    assert!(empty_mask.bit_words().is_empty());

    let mask = AffinityMask::from_cores([0, 63, 64, 129]);
    assert_eq!(mask.core_count(), 4);
    assert_eq!(mask.cores().len(), 4);
    let words = mask.bit_words();
    assert_eq!(words.len(), 3);
    assert_eq!(words[0], (1u64 << 0) | (1u64 << 63));
    assert_eq!(words[1], 1u64 << 0);
    assert_eq!(words[2], 1u64 << 1);
}

#[test]
fn smt_overflow_policies_and_error_paths_work_deterministically() {
    let topology = match build_hybrid_topology() {
        Ok(model) => model,
        Err(err) => {
            assert!(false, "构建拓扑失败: {}", err);
            return;
        }
    };

    let strict_too_many = AffinityPlanConfig {
        realtime_dsp_worker_count: 5,
        smt_policy: SmtAvoidancePolicy::StrictPhysicalIsolation,
        forbid_realtime_on_efficiency_cores: true,
        reserved_os_cores: BTreeSet::new(),
        preferred_numa_node: None,
        include_background_preload_binding: false,
        include_ui_metering_binding: false,
    };
    let strict_err = plan_worker_pool_affinity(&topology, &strict_too_many);
    assert!(matches!(
        strict_err,
        Err(WorkerPoolSpecError::InsufficientRealtimeCores {
            requested: 6,
            available: 4
        })
    ));

    let smt_shared_cfg = AffinityPlanConfig {
        realtime_dsp_worker_count: 4,
        smt_policy: SmtAvoidancePolicy::PreferPrimaryLogicalOnly,
        forbid_realtime_on_efficiency_cores: true,
        reserved_os_cores: BTreeSet::new(),
        preferred_numa_node: Some(0),
        include_background_preload_binding: false,
        include_ui_metering_binding: false,
    };
    let smt_shared_plan = match plan_worker_pool_affinity(&topology, &smt_shared_cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "允许超线程共享时应规划成功: {}", err);
            return;
        }
    };
    assert!(!smt_shared_plan.smt_conflict_free);
    assert!(
        smt_shared_plan
            .diagnostics
            .iter()
            .any(|d| d.message.contains("超线程资源"))
    );

    let overflow_e_cfg = AffinityPlanConfig {
        realtime_dsp_worker_count: 4,
        smt_policy: SmtAvoidancePolicy::OverflowToEfficiencyBeforeSmt,
        forbid_realtime_on_efficiency_cores: false,
        reserved_os_cores: BTreeSet::new(),
        preferred_numa_node: Some(0),
        include_background_preload_binding: false,
        include_ui_metering_binding: false,
    };
    let overflow_e_plan = match plan_worker_pool_affinity(&topology, &overflow_e_cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "允许溢流能效核时应规划成功: {}", err);
            return;
        }
    };
    assert!(!overflow_e_plan.p_core_e_core_isolated);
    assert!(overflow_e_plan.smt_conflict_free);
    assert!(
        overflow_e_plan
            .diagnostics
            .iter()
            .any(|d| d.message.contains("溢流分配至能效核"))
    );

    let e_only_topology = match CpuTopologyModel::build(vec![make_core(
        0,
        0,
        0,
        0,
        CoreClass::Efficiency,
        None,
        2400,
        3600,
    )]) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "纯能效核拓扑构建失败: {}", err);
            return;
        }
    };
    let no_p_err = plan_worker_pool_affinity(&e_only_topology, &strict_too_many);
    assert_eq!(
        no_p_err,
        Err(WorkerPoolSpecError::NoPerformanceCoreAvailable)
    );

    let single_p_topology = match CpuTopologyModel::build(vec![make_core(
        0,
        0,
        0,
        0,
        CoreClass::Performance,
        None,
        3200,
        5000,
    )]) {
        Ok(t) => t,
        Err(err) => {
            assert!(false, "单性能核拓扑构建失败: {}", err);
            return;
        }
    };
    let no_bg_cfg = AffinityPlanConfig {
        realtime_dsp_worker_count: 0,
        smt_policy: SmtAvoidancePolicy::StrictPhysicalIsolation,
        forbid_realtime_on_efficiency_cores: true,
        reserved_os_cores: BTreeSet::new(),
        preferred_numa_node: None,
        include_background_preload_binding: true,
        include_ui_metering_binding: true,
    };
    let no_bg_plan = match plan_worker_pool_affinity(&single_p_topology, &no_bg_cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "单核实时回调应可规划并告警后台核不足: {}", err);
            return;
        }
    };
    assert_eq!(no_bg_plan.diagnostics.len(), 2);
}

#[test]
fn dispatch_strategies_critical_path_and_work_stealing_balance() {
    let workers = vec![
        WorkerSlotProfile {
            worker_id: 1,
            core_class: CoreClass::Performance,
            numa_node: 0,
        },
        WorkerSlotProfile {
            worker_id: 2,
            core_class: CoreClass::Performance,
            numa_node: 0,
        },
        WorkerSlotProfile {
            worker_id: 3,
            core_class: CoreClass::Efficiency,
            numa_node: 1,
        },
    ];

    let tasks = vec![
        AudioGraphTask {
            task_id: 10,
            track_group_id: 1,
            estimated_us: 600,
            relative_deadline_us: 2000,
            dependencies: BTreeSet::new(),
            requires_p_core: true,
            preferred_numa_node: Some(0),
        },
        AudioGraphTask {
            task_id: 11,
            track_group_id: 1,
            estimated_us: 500,
            relative_deadline_us: 1200,
            dependencies: BTreeSet::new(),
            requires_p_core: true,
            preferred_numa_node: Some(0),
        },
        AudioGraphTask {
            task_id: 12,
            track_group_id: 2,
            estimated_us: 400,
            relative_deadline_us: 1500,
            dependencies: BTreeSet::new(),
            requires_p_core: false,
            preferred_numa_node: Some(0),
        },
        AudioGraphTask {
            task_id: 13,
            track_group_id: 1,
            estimated_us: 700,
            relative_deadline_us: 2500,
            dependencies: BTreeSet::from([10]),
            requires_p_core: true,
            preferred_numa_node: Some(0),
        },
        AudioGraphTask {
            task_id: 14,
            track_group_id: 3,
            estimated_us: 300,
            relative_deadline_us: 2400,
            dependencies: BTreeSet::from([11]),
            requires_p_core: false,
            preferred_numa_node: None,
        },
    ];

    let policy = WorkStealingPolicy::default();

    let cp_schedule = match schedule_audio_block_tasks(
        &workers,
        &tasks,
        DispatchStrategy::CriticalPathHybrid,
        &policy,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "关键路径混合调度失败: {}", err);
            return;
        }
    };
    assert_eq!(cp_schedule.strategy, DispatchStrategy::CriticalPathHybrid);
    assert_eq!(cp_schedule.critical_path_us_by_task.get(&10), Some(&1300));
    assert_eq!(cp_schedule.critical_path_us_by_task.get(&11), Some(&800));
    assert_eq!(cp_schedule.dispatch_order[0], 10);
    assert!(cp_schedule.makespan_us <= 1400);
    assert!(cp_schedule.load_balance_ratio_bps >= 5000);

    let edf_schedule = match schedule_audio_block_tasks(
        &workers,
        &tasks,
        DispatchStrategy::EarliestDeadlineFirst,
        &policy,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "EDF 调度失败: {}", err);
            return;
        }
    };
    assert_eq!(edf_schedule.dispatch_order[0], 11);

    let lpt_schedule = match schedule_audio_block_tasks(
        &workers,
        &tasks,
        DispatchStrategy::LongestProcessingTimeFirst,
        &policy,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "LPT 调度失败: {}", err);
            return;
        }
    };
    assert_eq!(lpt_schedule.dispatch_order[0], 10);

    let e_worker_tasks = lpt_schedule
        .worker_queues
        .get(&3)
        .map(|wq| wq.queued_tasks.clone())
        .unwrap_or_default();
    assert!(!e_worker_tasks.contains(&10));
    assert!(!e_worker_tasks.contains(&11));
    assert!(!e_worker_tasks.contains(&13));
}

#[test]
fn work_stealing_rebalances_skewed_p_core_queue_and_respects_constraints() {
    let workers = vec![
        WorkerSlotProfile {
            worker_id: 1,
            core_class: CoreClass::Performance,
            numa_node: 0,
        },
        WorkerSlotProfile {
            worker_id: 2,
            core_class: CoreClass::Performance,
            numa_node: 1,
        },
        WorkerSlotProfile {
            worker_id: 3,
            core_class: CoreClass::Efficiency,
            numa_node: 0,
        },
    ];

    let tasks = vec![
        AudioGraphTask {
            task_id: 1,
            track_group_id: 1,
            estimated_us: 600,
            relative_deadline_us: 2000,
            dependencies: BTreeSet::new(),
            requires_p_core: true,
            preferred_numa_node: Some(0),
        },
        AudioGraphTask {
            task_id: 2,
            track_group_id: 1,
            estimated_us: 500,
            relative_deadline_us: 2100,
            dependencies: BTreeSet::new(),
            requires_p_core: true,
            preferred_numa_node: Some(0),
        },
        AudioGraphTask {
            task_id: 3,
            track_group_id: 1,
            estimated_us: 400,
            relative_deadline_us: 2200,
            dependencies: BTreeSet::new(),
            requires_p_core: true,
            preferred_numa_node: Some(0),
        },
        AudioGraphTask {
            task_id: 4,
            track_group_id: 2,
            estimated_us: 300,
            relative_deadline_us: 2300,
            dependencies: BTreeSet::new(),
            requires_p_core: true,
            preferred_numa_node: Some(0),
        },
    ];

    let policy = WorkStealingPolicy {
        imbalance_threshold_us: 200,
        min_victim_queue_len: 2,
        max_steals_per_block: 4,
        prefer_same_numa_steal: true,
        forbid_stealing_p_core_task_to_e_core: true,
    };

    let schedule = match schedule_audio_block_tasks(
        &workers,
        &tasks,
        DispatchStrategy::EarliestDeadlineFirst,
        &policy,
    ) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "工作窃取测试调度失败: {}", err);
            return;
        }
    };

    assert!(!schedule.steal_transfers.is_empty());
    let first_steal = &schedule.steal_transfers[0];
    assert_eq!(first_steal.from_worker_id, 1);
    assert_eq!(first_steal.to_worker_id, 2);
    assert!(!first_steal.same_numa);
    assert!(first_steal.reason.contains("跨节点负载均衡窃取"));
    assert_eq!(
        schedule
            .worker_queues
            .get(&3)
            .map(|wq| wq.queued_tasks.len()),
        Some(0)
    );
    assert_eq!(
        schedule
            .worker_queues
            .values()
            .map(|wq| wq.steal_count_in)
            .sum::<u32>(),
        schedule.steal_transfers.len() as u32
    );
    assert_eq!(
        schedule
            .worker_queues
            .values()
            .map(|wq| wq.steal_count_out)
            .sum::<u32>(),
        schedule.steal_transfers.len() as u32
    );
}

#[test]
fn task_graph_errors_cover_cycle_duplicate_unknown_and_worker_mismatch() {
    let policy = WorkStealingPolicy::default();
    let p_worker = vec![WorkerSlotProfile {
        worker_id: 1,
        core_class: CoreClass::Performance,
        numa_node: 0,
    }];
    let e_worker = vec![WorkerSlotProfile {
        worker_id: 2,
        core_class: CoreClass::Efficiency,
        numa_node: 0,
    }];

    assert_eq!(
        schedule_audio_block_tasks(&[], &[], DispatchStrategy::CriticalPathHybrid, &policy),
        Err(WorkerPoolSpecError::EmptyWorkerPool)
    );
    assert_eq!(
        schedule_audio_block_tasks(
            &p_worker,
            &[],
            DispatchStrategy::CriticalPathHybrid,
            &policy
        ),
        Err(WorkerPoolSpecError::EmptyTaskGraph)
    );

    let dup_tasks = vec![
        AudioGraphTask {
            task_id: 1,
            track_group_id: 1,
            estimated_us: 100,
            relative_deadline_us: 500,
            dependencies: BTreeSet::new(),
            requires_p_core: false,
            preferred_numa_node: None,
        },
        AudioGraphTask {
            task_id: 1,
            track_group_id: 1,
            estimated_us: 100,
            relative_deadline_us: 500,
            dependencies: BTreeSet::new(),
            requires_p_core: false,
            preferred_numa_node: None,
        },
    ];
    assert!(matches!(
        schedule_audio_block_tasks(
            &p_worker,
            &dup_tasks,
            DispatchStrategy::CriticalPathHybrid,
            &policy
        ),
        Err(WorkerPoolSpecError::DuplicateTaskId { task_id: 1 })
    ));

    let self_dep = vec![AudioGraphTask {
        task_id: 7,
        track_group_id: 1,
        estimated_us: 100,
        relative_deadline_us: 500,
        dependencies: BTreeSet::from([7]),
        requires_p_core: false,
        preferred_numa_node: None,
    }];
    assert!(matches!(
        schedule_audio_block_tasks(
            &p_worker,
            &self_dep,
            DispatchStrategy::CriticalPathHybrid,
            &policy
        ),
        Err(WorkerPoolSpecError::SelfTaskDependency { task_id: 7 })
    ));

    let unknown_dep = vec![AudioGraphTask {
        task_id: 8,
        track_group_id: 1,
        estimated_us: 100,
        relative_deadline_us: 500,
        dependencies: BTreeSet::from([99]),
        requires_p_core: false,
        preferred_numa_node: None,
    }];
    assert!(matches!(
        schedule_audio_block_tasks(
            &p_worker,
            &unknown_dep,
            DispatchStrategy::CriticalPathHybrid,
            &policy
        ),
        Err(WorkerPoolSpecError::UnknownTaskDependency {
            task_id: 8,
            dependency_id: 99
        })
    ));

    let cyclic = vec![
        AudioGraphTask {
            task_id: 1,
            track_group_id: 1,
            estimated_us: 100,
            relative_deadline_us: 500,
            dependencies: BTreeSet::from([2]),
            requires_p_core: false,
            preferred_numa_node: None,
        },
        AudioGraphTask {
            task_id: 2,
            track_group_id: 1,
            estimated_us: 100,
            relative_deadline_us: 500,
            dependencies: BTreeSet::from([1]),
            requires_p_core: false,
            preferred_numa_node: None,
        },
    ];
    let cycle_res = schedule_audio_block_tasks(
        &p_worker,
        &cyclic,
        DispatchStrategy::CriticalPathHybrid,
        &policy,
    );
    assert!(matches!(
        cycle_res,
        Err(WorkerPoolSpecError::TaskGraphCycleDetected { .. })
    ));

    let p_only_task = vec![AudioGraphTask {
        task_id: 42,
        track_group_id: 1,
        estimated_us: 100,
        relative_deadline_us: 500,
        dependencies: BTreeSet::new(),
        requires_p_core: true,
        preferred_numa_node: None,
    }];
    assert!(matches!(
        schedule_audio_block_tasks(
            &e_worker,
            &p_only_task,
            DispatchStrategy::CriticalPathHybrid,
            &policy
        ),
        Err(WorkerPoolSpecError::NoEligibleWorkerForTask { task_id: 42 })
    ));
}

#[test]
fn deadline_and_thermal_auditor_detects_healthy_degraded_and_critical_states() {
    let timing = AudioBlockTimingSpec {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        safety_margin_bps: 8_000,
    };
    assert_eq!(timing.block_budget_us(), 2_666);
    assert_eq!(timing.warning_threshold_us(), 2_132);

    let thresholds = AuditThresholds::default();

    let healthy_samples = vec![WorkerBlockTelemetry {
        block_index: 1,
        worker_id: 0,
        expected_core: 0,
        observed_core: 0,
        observed_core_class: CoreClass::Performance,
        expected_freq_mhz: 5000,
        observed_freq_mhz: 4900,
        execution_us: 1200,
        wakeup_jitter_us: 40,
        queue_wait_us: 20,
        page_faults: 0,
        voluntary_ctx_switches: 1,
        involuntary_ctx_switches: 0,
    }];
    let healthy_report =
        match audit_realtime_block_telemetry(&timing, &thresholds, &healthy_samples) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "健康遥测审计失败: {}", err);
                return;
            }
        };
    assert_eq!(healthy_report.health_grade, RealtimeHealthGrade::Healthy);
    assert!(healthy_report.findings.is_empty());
    assert!(healthy_report.summary_zh.contains("实时调度健康"));

    let degraded_samples = vec![WorkerBlockTelemetry {
        block_index: 2,
        worker_id: 1,
        expected_core: 2,
        observed_core: 4,
        observed_core_class: CoreClass::Performance,
        expected_freq_mhz: 5000,
        observed_freq_mhz: 3800,
        execution_us: 1850,
        wakeup_jitter_us: 300,
        queue_wait_us: 50,
        page_faults: 0,
        voluntary_ctx_switches: 2,
        involuntary_ctx_switches: 5,
    }];
    let degraded_report =
        match audit_realtime_block_telemetry(&timing, &thresholds, &degraded_samples) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "退化遥测审计失败: {}", err);
                return;
            }
        };
    assert_eq!(degraded_report.health_grade, RealtimeHealthGrade::Degraded);
    assert_eq!(degraded_report.thermal_throttle_events, 1);
    assert_eq!(degraded_report.core_migration_events, 1);
    assert_eq!(degraded_report.findings.len(), 5);
    assert!(degraded_report.summary_zh.contains("实时性能退化告警"));

    let critical_samples = vec![
        WorkerBlockTelemetry {
            block_index: 3,
            worker_id: 0,
            expected_core: 0,
            observed_core: 8,
            observed_core_class: CoreClass::Efficiency,
            expected_freq_mhz: 5000,
            observed_freq_mhz: 3500,
            execution_us: 2600,
            wakeup_jitter_us: 150,
            queue_wait_us: 100,
            page_faults: 2,
            voluntary_ctx_switches: 1,
            involuntary_ctx_switches: 1,
        },
        WorkerBlockTelemetry {
            block_index: 4,
            worker_id: 0,
            expected_core: 0,
            observed_core: 0,
            observed_core_class: CoreClass::Performance,
            expected_freq_mhz: 5000,
            observed_freq_mhz: 5000,
            execution_us: 2700,
            wakeup_jitter_us: 20,
            queue_wait_us: 10,
            page_faults: 0,
            voluntary_ctx_switches: 0,
            involuntary_ctx_switches: 0,
        },
    ];
    let critical_report =
        match audit_realtime_block_telemetry(&timing, &thresholds, &critical_samples) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "高危遥测审计失败: {}", err);
                return;
            }
        };
    assert_eq!(
        critical_report.health_grade,
        RealtimeHealthGrade::CriticalXRunRisk
    );
    assert_eq!(critical_report.deadline_overrun_count, 2);
    assert_eq!(critical_report.max_consecutive_overruns, 2);
    assert_eq!(critical_report.e_core_downgrade_events, 1);
    assert_eq!(critical_report.total_samples_audited, 2);
    assert!(critical_report.peak_utilization_bps > 10_000);
    assert!(
        critical_report
            .findings
            .iter()
            .any(|f| f.kind == AuditIssueKind::PageFaultInRealtime)
    );
    assert!(
        critical_report
            .findings
            .iter()
            .any(|f| f.kind == AuditIssueKind::DowngradedToEfficiencyCore)
    );
    assert!(critical_report.summary_zh.contains("高危断音风险"));
}

#[test]
fn timing_and_threshold_validation_and_error_display_coverage() {
    let bad_sr = AudioBlockTimingSpec {
        sample_rate_hz: 1000,
        buffer_frames: 128,
        safety_margin_bps: 8000,
    };
    assert!(matches!(
        bad_sr.validate(),
        Err(WorkerPoolSpecError::InvalidTimingSpec { .. })
    ));

    let bad_frames = AudioBlockTimingSpec {
        sample_rate_hz: 48_000,
        buffer_frames: 0,
        safety_margin_bps: 8000,
    };
    assert!(matches!(
        bad_frames.validate(),
        Err(WorkerPoolSpecError::InvalidTimingSpec { .. })
    ));

    let bad_margin = AudioBlockTimingSpec {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        safety_margin_bps: 12_000,
    };
    assert!(matches!(
        bad_margin.validate(),
        Err(WorkerPoolSpecError::InvalidTimingSpec { .. })
    ));

    let bad_thermal = AuditThresholds {
        thermal_drop_bps: 0,
        ..AuditThresholds::default()
    };
    assert!(matches!(
        bad_thermal.validate(),
        Err(WorkerPoolSpecError::InvalidAuditThreshold { .. })
    ));

    let bad_consec = AuditThresholds {
        consecutive_overrun_limit: 0,
        ..AuditThresholds::default()
    };
    assert!(matches!(
        bad_consec.validate(),
        Err(WorkerPoolSpecError::InvalidAuditThreshold { .. })
    ));

    let all_errors = vec![
        WorkerPoolSpecError::EmptyTopology,
        WorkerPoolSpecError::DuplicateLogicalCore { logical_id: 1 },
        WorkerPoolSpecError::InvalidCoreFrequency {
            logical_id: 1,
            base_mhz: 0,
            max_mhz: 0,
        },
        WorkerPoolSpecError::SmtSiblingNotFound {
            logical_id: 1,
            sibling_id: 2,
        },
        WorkerPoolSpecError::SmtSiblingSelfReference { logical_id: 1 },
        WorkerPoolSpecError::SmtSiblingAsymmetric {
            logical_id: 1,
            sibling_id: 2,
        },
        WorkerPoolSpecError::SmtSiblingPhysicalCoreMismatch {
            logical_id: 1,
            sibling_id: 2,
        },
        WorkerPoolSpecError::NoPerformanceCoreAvailable,
        WorkerPoolSpecError::InsufficientRealtimeCores {
            requested: 4,
            available: 2,
        },
        WorkerPoolSpecError::InvalidTimingSpec {
            reason: String::from("测试原因"),
        },
        WorkerPoolSpecError::EmptyTaskGraph,
        WorkerPoolSpecError::DuplicateTaskId { task_id: 1 },
        WorkerPoolSpecError::UnknownTaskDependency {
            task_id: 1,
            dependency_id: 2,
        },
        WorkerPoolSpecError::SelfTaskDependency { task_id: 1 },
        WorkerPoolSpecError::TaskGraphCycleDetected {
            involved_tasks: vec![1, 2],
        },
        WorkerPoolSpecError::NoEligibleWorkerForTask { task_id: 1 },
        WorkerPoolSpecError::EmptyWorkerPool,
        WorkerPoolSpecError::InvalidAuditThreshold {
            reason: String::from("测试原因"),
        },
    ];
    for err in all_errors {
        assert!(!err.to_string().is_empty());
    }
}
