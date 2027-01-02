use super::{
    AffinityPolicyConfig, AudioRealtimeBudget, CoreClass, DspEdgeSpec, DspGraph, DspNodeKind,
    DspNodeSpec, DspNumaScheduleEngine, DspNumaScheduleError, HardwareTopology, LogicalCpu,
    NumaNode, PinningMode, RebalanceAction, RtPriorityClass, RuntimeTelemetrySample, SmtPolicy,
    WorkStealingScope, cpu_mask_for_id, diff_schedule_plans, export_manifest, pin_workers,
    schedule_dsp_graph, verify_manifest_integrity,
};
use std::collections::{BTreeMap, BTreeSet};

fn build_dual_numa_topology() -> Result<HardwareTopology, DspNumaScheduleError> {
    let mut topo = HardwareTopology::new();
    let mut dist0 = BTreeMap::new();
    dist0.insert(0, 10);
    dist0.insert(1, 20);
    topo.add_numa_node(NumaNode {
        node_id: 0,
        local_memory_mib: 65_536,
        audio_dma_local: true,
        distance_to: dist0,
    })?;

    let mut dist1 = BTreeMap::new();
    dist1.insert(0, 20);
    dist1.insert(1, 10);
    topo.add_numa_node(NumaNode {
        node_id: 1,
        local_memory_mib: 65_536,
        audio_dma_local: false,
        distance_to: dist1,
    })?;

    let specs = [
        (0, 0, 0, 0, CoreClass::DedicatedAudio, false, true, 4800),
        (1, 0, 0, 0, CoreClass::DedicatedAudio, true, true, 4800),
        (2, 1, 0, 0, CoreClass::Performance, false, true, 4600),
        (3, 2, 0, 1, CoreClass::Performance, false, false, 4500),
        (4, 3, 0, 1, CoreClass::Efficiency, false, false, 3200),
        (64, 10, 1, 2, CoreClass::Performance, false, true, 4600),
        (65, 11, 1, 2, CoreClass::Performance, false, false, 4500),
        (66, 12, 1, 3, CoreClass::Performance, false, false, 4400),
        (67, 13, 1, 3, CoreClass::Efficiency, false, false, 3100),
    ];

    for (cpu_id, phys, numa, llc, class, smt, iso, mhz) in specs {
        topo.add_cpu(LogicalCpu {
            cpu_id,
            physical_core_id: phys,
            numa_node_id: numa,
            llc_cluster_id: llc,
            core_class: class,
            smt_sibling: smt,
            isolated_for_audio: iso,
            base_clock_mhz: mhz,
            thermal_throttled: false,
        })?;
    }
    Ok(topo)
}

fn build_parallel_mix_graph() -> Result<DspGraph, DspNumaScheduleError> {
    let mut graph = DspGraph::new();
    graph.add_node(DspNodeSpec {
        node_id: 1,
        name: String::from("硬件音频输入"),
        kind: DspNodeKind::AudioInput,
        wcet_us: 80,
        avg_exec_us: 50,
        state_footprint_kib: 64,
        preferred_numa_node: Some(0),
        requires_primary_callback: true,
        simd_width_bits: 256,
        latency_samples: 0,
    })?;

    for track_idx in 0..4u32 {
        let node_id = 10 + track_idx;
        graph.add_node(DspNodeSpec {
            node_id,
            name: format!("并行音轨处理_{}", track_idx),
            kind: DspNodeKind::TrackStrip,
            wcet_us: 320,
            avg_exec_us: 210,
            state_footprint_kib: 256,
            preferred_numa_node: if track_idx < 2 { Some(0) } else { Some(1) },
            requires_primary_callback: false,
            simd_width_bits: 256,
            latency_samples: 64,
        })?;
        graph.add_edge(DspEdgeSpec {
            from_node: 1,
            to_node: node_id,
            channel_count: 2,
            is_sidechain: false,
            buffer_bytes: 2048,
        })?;
    }

    graph.add_node(DspNodeSpec {
        node_id: 50,
        name: String::from("子编组总线"),
        kind: DspNodeKind::SubgroupMix,
        wcet_us: 180,
        avg_exec_us: 120,
        state_footprint_kib: 128,
        preferred_numa_node: Some(0),
        requires_primary_callback: false,
        simd_width_bits: 256,
        latency_samples: 0,
    })?;

    for track_idx in 0..4u32 {
        graph.add_edge(DspEdgeSpec {
            from_node: 10 + track_idx,
            to_node: 50,
            channel_count: 2,
            is_sidechain: false,
            buffer_bytes: 2048,
        })?;
    }

    graph.add_node(DspNodeSpec {
        node_id: 99,
        name: String::from("主总线输出"),
        kind: DspNodeKind::HardwareOutput,
        wcet_us: 120,
        avg_exec_us: 90,
        state_footprint_kib: 96,
        preferred_numa_node: Some(0),
        requires_primary_callback: true,
        simd_width_bits: 256,
        latency_samples: 0,
    })?;
    graph.add_edge(DspEdgeSpec {
        from_node: 50,
        to_node: 99,
        channel_count: 2,
        is_sidechain: false,
        buffer_bytes: 2048,
    })?;
    Ok(graph)
}

#[test]
fn test_topology_validation_and_chinese_errors() {
    let empty = HardwareTopology::new();
    let err = empty.validate();
    assert_eq!(err, Err(DspNumaScheduleError::EmptyTopology));
    if let Err(e) = err {
        assert!(e.message_zh().contains("硬件拓扑不能为空"));
    }

    let mut bad_dist = HardwareTopology::new();
    let mut dist = BTreeMap::new();
    dist.insert(0, 15);
    assert!(
        bad_dist
            .add_numa_node(NumaNode {
                node_id: 0,
                local_memory_mib: 16_384,
                audio_dma_local: true,
                distance_to: dist,
            })
            .is_ok()
    );
    assert!(
        bad_dist
            .add_cpu(LogicalCpu {
                cpu_id: 0,
                physical_core_id: 0,
                numa_node_id: 0,
                llc_cluster_id: 0,
                core_class: CoreClass::Performance,
                smt_sibling: false,
                isolated_for_audio: true,
                base_clock_mhz: 4200,
                thermal_throttled: false,
            })
            .is_ok()
    );
    let dist_err = bad_dist.validate();
    assert!(matches!(
        dist_err,
        Err(DspNumaScheduleError::InvalidNumaDistance {
            from: 0,
            to: 0,
            distance: 15
        })
    ));
}

#[test]
fn test_worker_pinning_excludes_ecores_and_smt_siblings() -> Result<(), String> {
    let topo = build_dual_numa_topology().map_err(|e| e.to_string())?;
    let mut policy = AffinityPolicyConfig::realtime_studio_default(4);
    policy.max_workers_per_numa = 2;

    let workers = pin_workers(&topo, &policy).map_err(|e| e.to_string())?;
    assert_eq!(workers.len(), 4);
    assert_eq!(workers[0].role, RtPriorityClass::AudioCallbackPrimary);
    assert_eq!(workers[0].cpu_id, 0);
    assert_eq!(workers[0].numa_node_id, 0);
    assert_eq!(workers[0].rt_priority_level, 95);
    assert!(workers[0].exclusive_core_locked);

    let mut seen_phys: BTreeSet<(u32, u32)> = BTreeSet::new();
    for w in &workers {
        assert_ne!(w.core_class, CoreClass::Efficiency);
        assert_ne!(w.cpu_id, 1);
        assert!(seen_phys.insert((w.numa_node_id, w.physical_core_id)));
        let (lo, hi) = cpu_mask_for_id(w.cpu_id);
        assert_eq!((w.cpu_affinity_mask_lo, w.cpu_affinity_mask_hi), (lo, hi));
        assert!(lo != 0 || hi != 0);
    }

    let has_high_cpu = workers
        .iter()
        .any(|w| w.cpu_id >= 64 && w.cpu_affinity_mask_hi != 0);
    assert!(has_high_cpu);
    Ok(())
}

#[test]
fn test_dag_analysis_and_cycle_detection() -> Result<(), String> {
    let graph = build_parallel_mix_graph().map_err(|e| e.to_string())?;
    let dag = graph.analyze_dag().map_err(|e| e.to_string())?;
    assert_eq!(dag.wavefront_count, 4);
    assert_eq!(dag.serial_wcet_us, 80 + 4 * 320 + 180 + 120);
    assert_eq!(dag.critical_path_us, 80 + 320 + 180 + 120);
    assert!(dag.max_parallelism_milli > 2_000);
    assert_eq!(dag.critical_path_nodes.len(), 4);

    let mut cyclic = DspGraph::new();
    for id in [1u32, 2u32] {
        cyclic
            .add_node(DspNodeSpec {
                node_id: id,
                name: format!("循环节点_{}", id),
                kind: DspNodeKind::InsertEffect,
                wcet_us: 100,
                avg_exec_us: 80,
                state_footprint_kib: 32,
                preferred_numa_node: None,
                requires_primary_callback: false,
                simd_width_bits: 128,
                latency_samples: 0,
            })
            .map_err(|e| e.to_string())?;
    }
    cyclic
        .add_edge(DspEdgeSpec {
            from_node: 1,
            to_node: 2,
            channel_count: 2,
            is_sidechain: false,
            buffer_bytes: 1024,
        })
        .map_err(|e| e.to_string())?;
    cyclic
        .add_edge(DspEdgeSpec {
            from_node: 2,
            to_node: 1,
            channel_count: 2,
            is_sidechain: false,
            buffer_bytes: 1024,
        })
        .map_err(|e| e.to_string())?;

    let cycle_res = cyclic.analyze_dag();
    assert!(matches!(
        cycle_res,
        Err(DspNumaScheduleError::GraphCycleDetected(_))
    ));
    if let Err(e) = cycle_res {
        assert!(e.message_zh().contains("有向环路"));
    }
    Ok(())
}

#[test]
fn test_parallel_numa_schedule_speedup_and_determinism() -> Result<(), String> {
    let topo = build_dual_numa_topology().map_err(|e| e.to_string())?;
    let mut policy = AffinityPolicyConfig::realtime_studio_default(4);
    policy.max_workers_per_numa = 2;
    let budget = AudioRealtimeBudget {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        safety_headroom_bps: 8_000,
        sync_barrier_overhead_us: 15,
    };
    let graph = build_parallel_mix_graph().map_err(|e| e.to_string())?;

    let plan_a = schedule_dsp_graph(&topo, &policy, &budget, &graph).map_err(|e| e.to_string())?;
    let plan_b = schedule_dsp_graph(&topo, &policy, &budget, &graph).map_err(|e| e.to_string())?;

    assert_eq!(plan_a.plan_fingerprint, plan_b.plan_fingerprint);
    assert_eq!(plan_a.tasks.len(), 7);
    assert!(plan_a.makespan_us < plan_a.serial_wcet_us);
    assert!(plan_a.speedup_milli > 1_500);
    assert!(plan_a.meets_hard_deadline);
    assert!(plan_a.meets_safe_headroom);

    for t in &plan_a.tasks {
        if t.node_id == 1 || t.node_id == 99 {
            assert_eq!(t.assigned_worker_id, 0);
        }
    }
    Ok(())
}

#[test]
fn test_hard_deadline_enforcement_rejects_overrun() -> Result<(), String> {
    let topo = build_dual_numa_topology().map_err(|e| e.to_string())?;
    let mut policy = AffinityPolicyConfig::realtime_studio_default(2);
    policy.enforce_hard_deadline = true;
    let tight_budget = AudioRealtimeBudget {
        sample_rate_hz: 96_000,
        buffer_frames: 32,
        safety_headroom_bps: 8_000,
        sync_barrier_overhead_us: 20,
    };
    let graph = build_parallel_mix_graph().map_err(|e| e.to_string())?;
    let res = schedule_dsp_graph(&topo, &policy, &tight_budget, &graph);
    assert!(matches!(
        res,
        Err(DspNumaScheduleError::HardDeadlineExceeded { .. })
    ));
    if let Err(e) = res {
        assert!(e.message_zh().contains("硬截止时间"));
    }
    Ok(())
}

#[test]
fn test_engine_audit_thermal_migration_xrun_and_diff() -> Result<(), String> {
    let topo = build_dual_numa_topology().map_err(|e| e.to_string())?;
    let mut policy = AffinityPolicyConfig::realtime_studio_default(3);
    policy.max_workers_per_numa = 2;
    policy.work_stealing_scope = WorkStealingScope::IntraNumaOnly;
    let budget = AudioRealtimeBudget {
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        safety_headroom_bps: 8_000,
        sync_barrier_overhead_us: 10,
    };
    let graph = build_parallel_mix_graph().map_err(|e| e.to_string())?;

    let mut engine = DspNumaScheduleEngine::new(topo, policy, budget).map_err(|e| e.to_string())?;
    let old_plan = engine
        .compile_and_activate(&graph)
        .map_err(|e| e.to_string())?
        .clone();
    assert_eq!(engine.revision(), 1);

    let mut throttled = BTreeSet::new();
    throttled.insert(old_plan.workers[1].cpu_id);
    let mut hot_nodes = BTreeMap::new();
    hot_nodes.insert(10, 410);

    let mut last_report = None;
    for cb in 1..=3u64 {
        let sample = RuntimeTelemetrySample {
            callback_index: cb,
            actual_makespan_us: 2_800,
            xrun_detected: true,
            throttled_cpus: throttled.clone(),
            hot_nodes_us: hot_nodes.clone(),
        };
        last_report = Some(
            engine
                .audit_active_plan(&graph, Some(&sample))
                .map_err(|e| e.to_string())?,
        );
    }

    let report = match last_report {
        Some(r) => r,
        None => return Err(String::from("审计报告缺失")),
    };
    assert!(report.health_score_bps < 6_000);
    assert!(
        report
            .recommended_actions
            .iter()
            .any(|a| matches!(a, RebalanceAction::DegradeToReducedParallelism { .. }))
    );
    assert!(
        report
            .recommended_actions
            .iter()
            .any(|a| matches!(a, RebalanceAction::MigrateWorkerFromThrottledCpu { .. }))
    );

    let migrated_cpu = report.recommended_actions.iter().find_map(|a| match a {
        RebalanceAction::MigrateWorkerFromThrottledCpu { new_cpu, .. } => Some(*new_cpu),
        _ => None,
    });
    if let Some(target_cpu) = migrated_cpu {
        let updated_w = engine
            .relocate_worker_cpu(1, target_cpu)
            .map_err(|e| e.to_string())?;
        assert_eq!(updated_w.cpu_id, target_cpu);
        assert_eq!(engine.revision(), 2);
        if let Some(new_plan) = engine.active_plan() {
            let diff = diff_schedule_plans(&old_plan, new_plan);
            assert!(diff.worker_cpu_changes.contains_key(&1));
        }
    }
    Ok(())
}

#[test]
fn test_manifest_export_and_tamper_detection() -> Result<(), String> {
    let topo = build_dual_numa_topology().map_err(|e| e.to_string())?;
    let mut policy = AffinityPolicyConfig::realtime_studio_default(2);
    policy.pinning_mode = PinningMode::HybridPerformanceFirst;
    policy.smt_policy = SmtPolicy::AvoidSmtSiblings;
    let budget = AudioRealtimeBudget {
        sample_rate_hz: 48_000,
        buffer_frames: 256,
        safety_headroom_bps: 8_500,
        sync_barrier_overhead_us: 10,
    };
    let graph = build_parallel_mix_graph().map_err(|e| e.to_string())?;
    let plan = schedule_dsp_graph(&topo, &policy, &budget, &graph).map_err(|e| e.to_string())?;

    let mut manifest = export_manifest(&plan, 7);
    assert!(verify_manifest_integrity(&manifest).is_ok());

    manifest.makespan_us = manifest.makespan_us.saturating_add(1);
    let err = verify_manifest_integrity(&manifest);
    assert!(matches!(
        err,
        Err(DspNumaScheduleError::ManifestIntegrityMismatch { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("校验和不匹配"));
    }
    Ok(())
}
