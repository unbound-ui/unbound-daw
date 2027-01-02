use super::{
    CoreArchitectureKind, CpuTopologySnapshot, LogicalCpuDescriptor, PinningPolicyConfig,
    RuntimeLoadTelemetry, SchedulingSpecError, ThermalPressureLevel, ThreadPriorityClass,
    WorkerRole, build_affinity_schedule_plan, evaluate_dynamic_scaling,
};

fn build_hybrid_desktop_topology() -> CpuTopologySnapshot {
    let mut logical_cpus = Vec::new();
    for core_idx in 0..4u32 {
        logical_cpus.push(LogicalCpuDescriptor {
            logical_id: core_idx * 2,
            physical_core_id: core_idx,
            numa_node_id: 0,
            l3_cache_domain_id: 0,
            architecture: CoreArchitectureKind::PerformanceCore,
            base_frequency_mhz: 3600,
            is_smt_secondary: false,
        });
        logical_cpus.push(LogicalCpuDescriptor {
            logical_id: core_idx * 2 + 1,
            physical_core_id: core_idx,
            numa_node_id: 0,
            l3_cache_domain_id: 0,
            architecture: CoreArchitectureKind::PerformanceCore,
            base_frequency_mhz: 3600,
            is_smt_secondary: true,
        });
    }
    for e_idx in 0..4u32 {
        logical_cpus.push(LogicalCpuDescriptor {
            logical_id: 8 + e_idx,
            physical_core_id: 4 + e_idx,
            numa_node_id: 0,
            l3_cache_domain_id: 0,
            architecture: CoreArchitectureKind::EfficiencyCore,
            base_frequency_mhz: 2400,
            is_smt_secondary: false,
        });
    }
    CpuTopologySnapshot {
        logical_cpus,
        audio_device_numa_node: 0,
    }
}

fn nominal_telemetry() -> RuntimeLoadTelemetry {
    RuntimeLoadTelemetry {
        thermal_level: ThermalPressureLevel::Nominal,
        realtime_cpu_utilization_pct: 38,
        xrun_count_last_window: 0,
        active_frequency_ratio_pct: 100,
        background_queue_depth: 4,
    }
}

#[test]
fn test_hybrid_topology_pins_realtime_to_pcores_and_isolates_background_to_ecores()
-> Result<(), String> {
    let topology = build_hybrid_desktop_topology();
    let policy = PinningPolicyConfig {
        requested_dsp_workers: 3,
        requested_io_workers: 2,
        requested_waveform_workers: 2,
        avoid_smt_for_realtime: true,
        prefer_audio_numa_node: true,
        isolate_background_to_ecore: true,
        reserve_os_housekeeping_core: true,
    };

    let plan = build_affinity_schedule_plan(&topology, &policy, &nominal_telemetry())
        .map_err(|err| format!("混合大小核规划意外失败：{}", err))?;

    assert_eq!(
        plan.topology_summary.total_logical_cpus, 12,
        "逻辑核总数应为 12"
    );
    assert_eq!(
        plan.topology_summary.physical_p_cores, 4,
        "物理性能核数量应为 4"
    );
    assert_eq!(
        plan.topology_summary.physical_e_cores, 4,
        "物理能效核数量应为 4"
    );
    assert_eq!(plan.topology_summary.numa_node_count, 1, "内存节点数应为 1");
    assert_eq!(
        plan.topology_summary.l3_domain_count, 1,
        "三级缓存域数量应为 1"
    );
    assert_eq!(
        plan.topology_summary.smt_enabled_physical_cores, 4,
        "开启超线程的物理核数量应为 4"
    );
    assert_eq!(
        plan.smt_conflict_count, 0,
        "实时线程不应存在超线程兄弟核争抢"
    );
    assert_eq!(
        plan.ecore_isolated_background_count, 4,
        "全部后台线程均应隔离至能效核"
    );
    assert_eq!(
        plan.reserved_housekeeping_cpus,
        vec![11],
        "应优先保留编号最大的能效核作为系统守护核"
    );

    let realtime_items: Vec<_> = plan
        .assignments
        .iter()
        .filter(|item| {
            matches!(
                item.role,
                WorkerRole::RealtimeAudioMaster | WorkerRole::RealtimeDspWorker
            )
        })
        .collect();
    assert_eq!(
        realtime_items.len(),
        4,
        "应分配 1 个主线程与 3 个实时处理线程"
    );
    for item in realtime_items {
        assert_eq!(
            item.architecture,
            CoreArchitectureKind::PerformanceCore,
            "实时线程必须绑定在性能核"
        );
        assert!(item.exclusive_physical_core, "实时线程必须独占物理核心");
        assert_eq!(
            item.assigned_logical_cpus.len(),
            1,
            "实时线程应精确绑定单逻辑核"
        );
        assert_eq!(
            item.assigned_logical_cpus[0] % 2,
            0,
            "实时线程应优先绑定主逻辑核"
        );
        assert_eq!(item.numa_node_id, 0, "实时线程应位于本地节点 0");
        assert_eq!(item.l3_cache_domain_id, 0, "实时线程应位于三级缓存域 0");
        assert!(!item.worker_name.is_empty(), "工作线程名称不应为空");
    }

    let bg_items: Vec<_> = plan
        .assignments
        .iter()
        .filter(|item| {
            matches!(
                item.role,
                WorkerRole::DiskStreamingIo | WorkerRole::WaveformRendering
            )
        })
        .collect();
    assert_eq!(
        bg_items.len(),
        4,
        "应分配 2 个磁盘读写线程与 2 个波形渲染线程"
    );
    for item in bg_items {
        assert_eq!(
            item.architecture,
            CoreArchitectureKind::EfficiencyCore,
            "后台线程必须隔离至能效核"
        );
        assert_eq!(
            item.priority,
            ThreadPriorityClass::BackgroundNormal,
            "正常温控下后台线程应为常规优先级"
        );
        assert!(
            item.assigned_logical_cpus.iter().all(|&id| id >= 8),
            "后台线程亲和集合应全部落在能效核范围"
        );
    }

    assert_eq!(
        plan.numa_locality.locality_score_pct, 100,
        "单节点单缓存域局部性评分应为满分"
    );
    assert!(
        plan.numa_locality.summary_note.contains("最优"),
        "局部性摘要应使用简体中文说明达到最优"
    );
    Ok(())
}

#[test]
fn test_smt_avoidance_blocks_sibling_and_reports_conflict_when_disabled() -> Result<(), String> {
    let topology = CpuTopologySnapshot {
        logical_cpus: vec![
            LogicalCpuDescriptor {
                logical_id: 0,
                physical_core_id: 0,
                numa_node_id: 0,
                l3_cache_domain_id: 0,
                architecture: CoreArchitectureKind::PerformanceCore,
                base_frequency_mhz: 4000,
                is_smt_secondary: false,
            },
            LogicalCpuDescriptor {
                logical_id: 1,
                physical_core_id: 0,
                numa_node_id: 0,
                l3_cache_domain_id: 0,
                architecture: CoreArchitectureKind::PerformanceCore,
                base_frequency_mhz: 4000,
                is_smt_secondary: true,
            },
            LogicalCpuDescriptor {
                logical_id: 2,
                physical_core_id: 1,
                numa_node_id: 0,
                l3_cache_domain_id: 0,
                architecture: CoreArchitectureKind::PerformanceCore,
                base_frequency_mhz: 4000,
                is_smt_secondary: false,
            },
            LogicalCpuDescriptor {
                logical_id: 3,
                physical_core_id: 1,
                numa_node_id: 0,
                l3_cache_domain_id: 0,
                architecture: CoreArchitectureKind::PerformanceCore,
                base_frequency_mhz: 4000,
                is_smt_secondary: true,
            },
        ],
        audio_device_numa_node: 0,
    };

    let strict_policy = PinningPolicyConfig {
        requested_dsp_workers: 3,
        requested_io_workers: 0,
        requested_waveform_workers: 0,
        avoid_smt_for_realtime: true,
        prefer_audio_numa_node: true,
        isolate_background_to_ecore: false,
        reserve_os_housekeeping_core: false,
    };
    let strict_plan = build_affinity_schedule_plan(&topology, &strict_policy, &nominal_telemetry())
        .map_err(|err| format!("严格规避超线程规划意外失败：{}", err))?;
    assert_eq!(
        strict_plan.smt_conflict_count, 0,
        "严格模式下不允许出现超线程争抢"
    );
    assert_eq!(
        strict_plan.assignments.len(),
        2,
        "仅有 2 个物理核时严格模式最多分配 2 个实时线程"
    );
    assert!(
        strict_plan
            .diagnostics
            .iter()
            .any(|msg| msg.contains("超线程规避策略")),
        "严格模式收缩时应输出简体中文诊断说明"
    );

    let relaxed_policy = PinningPolicyConfig {
        avoid_smt_for_realtime: false,
        ..strict_policy
    };
    let relaxed_plan =
        build_affinity_schedule_plan(&topology, &relaxed_policy, &nominal_telemetry())
            .map_err(|err| format!("宽松超线程规划意外失败：{}", err))?;
    assert_eq!(
        relaxed_plan.assignments.len(),
        4,
        "宽松模式应利用超线程兄弟核满足 4 个实时线程"
    );
    assert_eq!(
        relaxed_plan.smt_conflict_count, 2,
        "应统计出 2 处超线程兄弟核争抢"
    );
    assert!(
        relaxed_plan
            .diagnostics
            .iter()
            .any(|msg| msg.contains("抖动风险")),
        "存在超线程争抢时应输出简体中文风险提示"
    );
    Ok(())
}

#[test]
fn test_dual_numa_locality_scoring_and_audio_node_preference() -> Result<(), String> {
    let mut logical_cpus = Vec::new();
    for idx in 0..4u32 {
        logical_cpus.push(LogicalCpuDescriptor {
            logical_id: idx,
            physical_core_id: idx,
            numa_node_id: 0,
            l3_cache_domain_id: 0,
            architecture: CoreArchitectureKind::PerformanceCore,
            base_frequency_mhz: 3500,
            is_smt_secondary: false,
        });
    }
    for idx in 4..8u32 {
        logical_cpus.push(LogicalCpuDescriptor {
            logical_id: idx,
            physical_core_id: idx,
            numa_node_id: 1,
            l3_cache_domain_id: 1,
            architecture: CoreArchitectureKind::PerformanceCore,
            base_frequency_mhz: 3500,
            is_smt_secondary: false,
        });
    }
    let topology = CpuTopologySnapshot {
        logical_cpus,
        audio_device_numa_node: 1,
    };

    let local_policy = PinningPolicyConfig {
        requested_dsp_workers: 3,
        requested_io_workers: 1,
        requested_waveform_workers: 0,
        avoid_smt_for_realtime: true,
        prefer_audio_numa_node: true,
        isolate_background_to_ecore: false,
        reserve_os_housekeeping_core: false,
    };
    let local_plan = build_affinity_schedule_plan(&topology, &local_policy, &nominal_telemetry())
        .map_err(|err| format!("双节点本地优先规划意外失败：{}", err))?;
    assert_eq!(
        local_plan.numa_locality.audio_numa_node, 1,
        "声卡节点应为 1"
    );
    assert_eq!(
        local_plan.numa_locality.realtime_workers_on_local_numa, 4,
        "4 个实时线程应全部优先分配至节点 1"
    );
    assert_eq!(
        local_plan.numa_locality.realtime_workers_on_remote_numa, 0,
        "不应跨节点分配"
    );
    assert_eq!(
        local_plan.numa_locality.realtime_l3_domains_used, 1,
        "应仅使用 1 个三级缓存域"
    );
    assert_eq!(
        local_plan.numa_locality.locality_score_pct, 100,
        "局部性评分应为 100"
    );

    let cross_policy = PinningPolicyConfig {
        requested_dsp_workers: 5,
        ..local_policy
    };
    let cross_plan = build_affinity_schedule_plan(&topology, &cross_policy, &nominal_telemetry())
        .map_err(|err| format!("双节点跨节点规划意外失败：{}", err))?;
    assert_eq!(
        cross_plan.numa_locality.realtime_workers_on_local_numa, 4,
        "本地节点应满额分配 4 个实时线程"
    );
    assert_eq!(
        cross_plan.numa_locality.realtime_workers_on_remote_numa, 2,
        "超出部分应有 2 个实时线程跨至远端节点 0"
    );
    assert_eq!(
        cross_plan.numa_locality.realtime_l3_domains_used, 2,
        "跨节点后应使用 2 个三级缓存域"
    );
    assert!(
        cross_plan.numa_locality.locality_score_pct < 70,
        "跨节点分配后局部性评分应明显下降"
    );
    assert!(
        cross_plan.numa_locality.summary_note.contains("远端内存域"),
        "跨节点摘要应明确提示远端内存域开销"
    );
    Ok(())
}

#[test]
fn test_thermal_throttling_shrinks_dsp_workers_and_demotes_background() -> Result<(), String> {
    let topology = build_hybrid_desktop_topology();
    let policy = PinningPolicyConfig {
        requested_dsp_workers: 4,
        requested_io_workers: 1,
        requested_waveform_workers: 3,
        avoid_smt_for_realtime: true,
        prefer_audio_numa_node: true,
        isolate_background_to_ecore: true,
        reserve_os_housekeeping_core: true,
    };
    let throttling_telemetry = RuntimeLoadTelemetry {
        thermal_level: ThermalPressureLevel::Throttling,
        realtime_cpu_utilization_pct: 72,
        xrun_count_last_window: 1,
        active_frequency_ratio_pct: 70,
        background_queue_depth: 10,
    };

    let plan = build_affinity_schedule_plan(&topology, &policy, &throttling_telemetry)
        .map_err(|err| format!("热降频策略评估意外失败：{}", err))?;

    assert_eq!(
        plan.scaling_decision.effective_dsp_workers, 3,
        "热降频时 4 个实时处理线程应收缩为 3 个"
    );
    assert_eq!(
        plan.scaling_decision.effective_waveform_workers, 1,
        "热降频时波形渲染线程应限制为 1 个"
    );
    assert_eq!(
        plan.scaling_decision.realtime_priority,
        ThreadPriorityClass::RealtimeCritical,
        "热降频时实时线程优先级应提升为关键级"
    );
    assert_eq!(
        plan.scaling_decision.background_priority,
        ThreadPriorityClass::BackgroundLow,
        "热降频时后台线程优先级应降为低优先级"
    );
    assert!(
        !plan.scaling_decision.suspend_non_essential_waveform,
        "中度热降频不应完全暂停波形渲染"
    );
    assert!(
        plan.scaling_decision.shrink_reason.contains("热降频"),
        "收缩原因应包含简体中文热降频说明"
    );
    Ok(())
}

#[test]
fn test_critical_overload_and_xruns_suspend_waveform_rendering() -> Result<(), String> {
    let topology = build_hybrid_desktop_topology();
    let policy = PinningPolicyConfig {
        requested_dsp_workers: 4,
        requested_io_workers: 1,
        requested_waveform_workers: 2,
        avoid_smt_for_realtime: true,
        prefer_audio_numa_node: true,
        isolate_background_to_ecore: true,
        reserve_os_housekeeping_core: true,
    };
    let critical_telemetry = RuntimeLoadTelemetry {
        thermal_level: ThermalPressureLevel::Critical,
        realtime_cpu_utilization_pct: 95,
        xrun_count_last_window: 6,
        active_frequency_ratio_pct: 60,
        background_queue_depth: 24,
    };

    let plan = build_affinity_schedule_plan(&topology, &policy, &critical_telemetry)
        .map_err(|err| format!("严重过载策略评估意外失败：{}", err))?;

    assert_eq!(
        plan.scaling_decision.effective_dsp_workers, 2,
        "严重过载时实时处理线程应收缩一半至 2 个"
    );
    assert_eq!(
        plan.scaling_decision.effective_waveform_workers, 0,
        "严重过载时波形渲染线程数应归零"
    );
    assert!(
        plan.scaling_decision.suspend_non_essential_waveform,
        "严重过载时必须标记暂停非关键波形渲染"
    );
    let waveform_count = plan
        .assignments
        .iter()
        .filter(|item| item.role == WorkerRole::WaveformRendering)
        .count();
    assert_eq!(waveform_count, 0, "分配表中不应包含任何波形渲染线程");
    assert!(
        plan.diagnostics
            .iter()
            .any(|msg| msg.contains("暂停全部后台波形渲染线程")),
        "诊断列表应包含暂停波形渲染的简体中文说明"
    );
    Ok(())
}

#[test]
fn test_pure_pcore_topology_falls_back_background_gracefully() -> Result<(), String> {
    let topology = CpuTopologySnapshot {
        logical_cpus: (0..4u32)
            .map(|idx| LogicalCpuDescriptor {
                logical_id: idx,
                physical_core_id: idx,
                numa_node_id: 0,
                l3_cache_domain_id: 0,
                architecture: CoreArchitectureKind::PerformanceCore,
                base_frequency_mhz: 3800,
                is_smt_secondary: false,
            })
            .collect(),
        audio_device_numa_node: 0,
    };
    let policy = PinningPolicyConfig {
        requested_dsp_workers: 2,
        requested_io_workers: 1,
        requested_waveform_workers: 1,
        avoid_smt_for_realtime: true,
        prefer_audio_numa_node: true,
        isolate_background_to_ecore: true,
        reserve_os_housekeeping_core: true,
    };

    let plan = build_affinity_schedule_plan(&topology, &policy, &nominal_telemetry())
        .map_err(|err| format!("纯性能核回退规划意外失败：{}", err))?;

    assert_eq!(
        plan.ecore_isolated_background_count, 0,
        "无能效核拓扑中能效核隔离计数应为 0"
    );
    assert!(
        plan.diagnostics
            .iter()
            .any(|msg| msg.contains("回退至非实时共享核")),
        "无能效核时应输出简体中文回退诊断"
    );
    assert_eq!(
        plan.reserved_housekeeping_cpus,
        vec![3],
        "无能效核时应保留末尾性能核作为系统守护核"
    );
    Ok(())
}

#[test]
fn test_warm_pressure_with_deep_background_queue_caps_waveform_workers() -> Result<(), String> {
    let policy = PinningPolicyConfig {
        requested_dsp_workers: 4,
        requested_io_workers: 1,
        requested_waveform_workers: 5,
        avoid_smt_for_realtime: true,
        prefer_audio_numa_node: true,
        isolate_background_to_ecore: true,
        reserve_os_housekeeping_core: true,
    };
    let warm_telemetry = RuntimeLoadTelemetry {
        thermal_level: ThermalPressureLevel::Warm,
        realtime_cpu_utilization_pct: 55,
        xrun_count_last_window: 0,
        active_frequency_ratio_pct: 92,
        background_queue_depth: 20,
    };

    let decision = evaluate_dynamic_scaling(&policy, &warm_telemetry)
        .map_err(|err| format!("轻度升温评估意外失败：{}", err))?;

    assert_eq!(
        decision.effective_dsp_workers, 4,
        "轻度升温不应收缩实时处理线程"
    );
    assert_eq!(
        decision.effective_waveform_workers, 2,
        "后台队列积压时波形渲染并发数应被限制为 2"
    );
    assert_eq!(
        decision.background_priority,
        ThreadPriorityClass::BackgroundLow,
        "后台队列积压叠加升温时后台优先级应下调"
    );
    assert!(
        decision.shrink_reason.contains("轻度升温"),
        "诊断说明应指出轻度升温与队列积压"
    );
    Ok(())
}

#[test]
fn test_invalid_topology_and_telemetry_validation_errors() -> Result<(), String> {
    let empty_topology = CpuTopologySnapshot {
        logical_cpus: Vec::new(),
        audio_device_numa_node: 0,
    };
    let empty_err = empty_topology
        .validate()
        .err()
        .ok_or_else(|| String::from("空拓扑应当返回校验错误"))?;
    assert_eq!(empty_err, SchedulingSpecError::EmptyTopology);
    assert!(
        empty_err.to_string().contains("为空"),
        "错误信息应为简体中文"
    );

    let dup_topology = CpuTopologySnapshot {
        logical_cpus: vec![
            LogicalCpuDescriptor {
                logical_id: 0,
                physical_core_id: 0,
                numa_node_id: 0,
                l3_cache_domain_id: 0,
                architecture: CoreArchitectureKind::PerformanceCore,
                base_frequency_mhz: 3200,
                is_smt_secondary: false,
            },
            LogicalCpuDescriptor {
                logical_id: 0,
                physical_core_id: 1,
                numa_node_id: 0,
                l3_cache_domain_id: 0,
                architecture: CoreArchitectureKind::PerformanceCore,
                base_frequency_mhz: 3200,
                is_smt_secondary: false,
            },
        ],
        audio_device_numa_node: 0,
    };
    assert_eq!(
        dup_topology.validate(),
        Err(SchedulingSpecError::DuplicateLogicalCpu(0)),
        "重复逻辑核编号必须被拦截"
    );

    let zero_freq_topology = CpuTopologySnapshot {
        logical_cpus: vec![LogicalCpuDescriptor {
            logical_id: 2,
            physical_core_id: 0,
            numa_node_id: 0,
            l3_cache_domain_id: 0,
            architecture: CoreArchitectureKind::PerformanceCore,
            base_frequency_mhz: 0,
            is_smt_secondary: false,
        }],
        audio_device_numa_node: 0,
    };
    assert_eq!(
        zero_freq_topology.validate(),
        Err(SchedulingSpecError::InvalidFrequency { logical_id: 2 }),
        "零主频必须被拦截"
    );

    let inconsistent_topology = CpuTopologySnapshot {
        logical_cpus: vec![
            LogicalCpuDescriptor {
                logical_id: 0,
                physical_core_id: 0,
                numa_node_id: 0,
                l3_cache_domain_id: 0,
                architecture: CoreArchitectureKind::PerformanceCore,
                base_frequency_mhz: 3200,
                is_smt_secondary: false,
            },
            LogicalCpuDescriptor {
                logical_id: 1,
                physical_core_id: 0,
                numa_node_id: 1,
                l3_cache_domain_id: 0,
                architecture: CoreArchitectureKind::PerformanceCore,
                base_frequency_mhz: 3200,
                is_smt_secondary: true,
            },
        ],
        audio_device_numa_node: 0,
    };
    assert_eq!(
        inconsistent_topology.validate(),
        Err(SchedulingSpecError::InconsistentPhysicalCore {
            physical_core_id: 0
        }),
        "同物理核跨节点不一致必须被拦截"
    );

    let bad_smt_topology = CpuTopologySnapshot {
        logical_cpus: vec![LogicalCpuDescriptor {
            logical_id: 1,
            physical_core_id: 0,
            numa_node_id: 0,
            l3_cache_domain_id: 0,
            architecture: CoreArchitectureKind::PerformanceCore,
            base_frequency_mhz: 3200,
            is_smt_secondary: true,
        }],
        audio_device_numa_node: 0,
    };
    assert_eq!(
        bad_smt_topology.validate(),
        Err(SchedulingSpecError::InvalidSmtTopology {
            physical_core_id: 0
        }),
        "缺少主逻辑核的超线程拓扑必须被拦截"
    );

    let bad_numa_topology = CpuTopologySnapshot {
        logical_cpus: vec![LogicalCpuDescriptor {
            logical_id: 0,
            physical_core_id: 0,
            numa_node_id: 0,
            l3_cache_domain_id: 0,
            architecture: CoreArchitectureKind::PerformanceCore,
            base_frequency_mhz: 3200,
            is_smt_secondary: false,
        }],
        audio_device_numa_node: 3,
    };
    assert_eq!(
        bad_numa_topology.validate(),
        Err(SchedulingSpecError::AudioNumaNodeNotFound(3)),
        "不存在的声卡内存节点必须被拦截"
    );

    let valid_policy = PinningPolicyConfig {
        requested_dsp_workers: 2,
        requested_io_workers: 1,
        requested_waveform_workers: 1,
        avoid_smt_for_realtime: true,
        prefer_audio_numa_node: true,
        isolate_background_to_ecore: true,
        reserve_os_housekeeping_core: true,
    };
    let bad_util = RuntimeLoadTelemetry {
        realtime_cpu_utilization_pct: 101,
        ..nominal_telemetry()
    };
    assert_eq!(
        evaluate_dynamic_scaling(&valid_policy, &bad_util),
        Err(SchedulingSpecError::InvalidTelemetryUtilization(101)),
        "超过 100 的占用率必须被拦截"
    );

    let bad_ratio = RuntimeLoadTelemetry {
        active_frequency_ratio_pct: 0,
        ..nominal_telemetry()
    };
    assert_eq!(
        evaluate_dynamic_scaling(&valid_policy, &bad_ratio),
        Err(SchedulingSpecError::InvalidFrequencyRatio(0)),
        "零主频比例必须被拦截"
    );

    let excessive_policy = PinningPolicyConfig {
        requested_dsp_workers: 128,
        ..valid_policy
    };
    assert_eq!(
        evaluate_dynamic_scaling(&excessive_policy, &nominal_telemetry()),
        Err(SchedulingSpecError::ExcessiveWorkerRequest {
            requested: 128,
            limit: 64
        }),
        "超限实时线程数请求必须被拦截"
    );

    let sample_errors = [
        SchedulingSpecError::EmptyTopology,
        SchedulingSpecError::DuplicateLogicalCpu(1),
        SchedulingSpecError::InvalidFrequency { logical_id: 2 },
        SchedulingSpecError::InconsistentPhysicalCore {
            physical_core_id: 3,
        },
        SchedulingSpecError::InvalidSmtTopology {
            physical_core_id: 4,
        },
        SchedulingSpecError::AudioNumaNodeNotFound(5),
        SchedulingSpecError::InvalidTelemetryUtilization(120),
        SchedulingSpecError::InvalidFrequencyRatio(250),
        SchedulingSpecError::ExcessiveWorkerRequest {
            requested: 80,
            limit: 64,
        },
    ];
    for err in sample_errors {
        let text = err.to_string();
        assert!(!text.is_empty(), "错误展示文案不应为空");
        assert!(
            text.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "错误展示文案必须包含简体中文"
        );
    }
    Ok(())
}
