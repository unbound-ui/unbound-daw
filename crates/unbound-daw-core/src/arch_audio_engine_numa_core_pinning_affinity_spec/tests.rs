use super::*;

fn make_core(
    core_id: u16,
    numa_node_id: u16,
    l3_domain_id: u16,
    core_class: CoreClass,
    smt_siblings: &[u16],
    base_freq_mhz: u32,
    max_freq_mhz: u32,
    isolated_os: bool,
    thermal_headroom_c: i16,
) -> PhysicalCore {
    PhysicalCore {
        core_id,
        numa_node_id,
        l3_domain_id,
        core_class,
        smt_siblings: smt_siblings.iter().copied().collect(),
        base_freq_mhz,
        max_freq_mhz,
        isolated_os,
        thermal_headroom_c,
        memory_channel_local: true,
    }
}

fn hybrid_dual_numa_topology() -> TopologySnapshot {
    let mut node0_cores = BTreeMap::new();
    node0_cores.insert(
        0,
        make_core(0, 0, 0, CoreClass::Performance, &[1], 3600, 5200, true, 30),
    );
    node0_cores.insert(
        1,
        make_core(1, 0, 0, CoreClass::Performance, &[0], 3600, 5200, true, 29),
    );
    node0_cores.insert(
        2,
        make_core(2, 0, 0, CoreClass::Performance, &[3], 3600, 5100, true, 28),
    );
    node0_cores.insert(
        3,
        make_core(3, 0, 0, CoreClass::Performance, &[2], 3600, 5100, true, 27),
    );
    node0_cores.insert(
        4,
        make_core(4, 0, 1, CoreClass::Efficiency, &[], 2400, 3800, false, 35),
    );
    node0_cores.insert(
        5,
        make_core(
            5,
            0,
            1,
            CoreClass::LowPowerEfficiency,
            &[],
            1800,
            2600,
            false,
            40,
        ),
    );

    let mut node1_cores = BTreeMap::new();
    node1_cores.insert(
        8,
        make_core(8, 1, 2, CoreClass::Performance, &[9], 3600, 5200, false, 26),
    );
    node1_cores.insert(
        9,
        make_core(9, 1, 2, CoreClass::Performance, &[8], 3600, 5200, false, 25),
    );
    node1_cores.insert(
        10,
        make_core(10, 1, 3, CoreClass::Efficiency, &[], 2400, 3800, false, 36),
    );

    let mut nodes = BTreeMap::new();
    nodes.insert(
        0,
        NumaNode {
            node_id: 0,
            local_memory_mb: 32768,
            audio_dma_capable: true,
            cores: node0_cores,
        },
    );
    nodes.insert(
        1,
        NumaNode {
            node_id: 1,
            local_memory_mb: 32768,
            audio_dma_capable: false,
            cores: node1_cores,
        },
    );

    let mut distance_matrix = BTreeMap::new();
    distance_matrix.insert((0, 0), 10);
    distance_matrix.insert((1, 1), 10);
    distance_matrix.insert((0, 1), 21);
    distance_matrix.insert((1, 0), 21);

    TopologySnapshot {
        nodes,
        distance_matrix,
    }
}

#[test]
fn test_hybrid_pinning_assigns_p_cores_and_isolates_smt() {
    let topology = hybrid_dual_numa_topology();
    let policy = EnergyThrottlingPolicy::default_realtime();
    let threads = vec![
        ThreadWorkloadSpec {
            thread_id: String::from("audio-driver"),
            role: AudioThreadRole::RealtimeDriverCallback,
            preferred_numa_node: Some(0),
            buffer_memory_node: Some(0),
            estimated_budget_pct: 40,
            pin_strict: true,
        },
        ThreadWorkloadSpec {
            thread_id: String::from("dsp-worker-1"),
            role: AudioThreadRole::RealtimeDspWorker,
            preferred_numa_node: Some(0),
            buffer_memory_node: Some(0),
            estimated_budget_pct: 35,
            pin_strict: true,
        },
        ThreadWorkloadSpec {
            thread_id: String::from("disk-stream"),
            role: AudioThreadRole::DiskStreamingIo,
            preferred_numa_node: Some(0),
            buffer_memory_node: Some(0),
            estimated_budget_pct: 15,
            pin_strict: false,
        },
        ThreadWorkloadSpec {
            thread_id: String::from("offline-bounce"),
            role: AudioThreadRole::BackgroundBounce,
            preferred_numa_node: Some(0),
            buffer_memory_node: Some(0),
            estimated_budget_pct: 20,
            pin_strict: false,
        },
    ];

    let plan = match NumaAffinityPlanner::plan(&topology, &threads, &policy) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "规划失败: {err}");
            return;
        }
    };

    let drv = &plan.decisions["audio-driver"];
    assert_eq!(drv.core_class, CoreClass::Performance);
    assert_eq!(drv.numa_node_id, 0);
    assert_eq!(drv.assigned_core_id, 0);
    assert!(drv.exclusive);
    assert!(drv.smt_sibling_reserved);
    assert!(plan.blocked_smt_siblings.contains(&1));

    let dsp = &plan.decisions["dsp-worker-1"];
    assert_eq!(dsp.core_class, CoreClass::Performance);
    assert_eq!(dsp.numa_node_id, 0);
    assert_eq!(dsp.assigned_core_id, 2);
    assert_eq!(dsp.l3_domain_id, drv.l3_domain_id);
    assert!(plan.blocked_smt_siblings.contains(&3));

    let disk = &plan.decisions["disk-stream"];
    assert_eq!(disk.core_class, CoreClass::Efficiency);
    assert_eq!(disk.assigned_core_id, 4);

    let bounce = &plan.decisions["offline-bounce"];
    assert_eq!(bounce.core_class, CoreClass::LowPowerEfficiency);
    assert_eq!(bounce.assigned_core_id, 5);
    assert!(plan.cross_numa_warnings.is_empty());

    let quantum = AudioQuantumSpec {
        sample_rate_hz: 48_000,
        buffer_frames: 64,
    };
    let report = match audit_plan(&plan, &quantum, &policy) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "审计失败: {err}");
            return;
        }
    };
    assert!(report.compliant);
    assert_eq!(report.pinned_rt_cores, 2);
    assert_eq!(report.smt_isolated_count, 2);
    assert_eq!(report.cross_numa_count, 0);
}

#[test]
fn test_strict_cross_numa_rejection_when_memory_node_has_no_p_core() {
    let mut topology = hybrid_dual_numa_topology();
    if let Some(node1) = topology.nodes.get_mut(&1) {
        node1.cores.remove(&8);
        node1.cores.remove(&9);
    }
    let policy = EnergyThrottlingPolicy::default_realtime();
    let threads = vec![ThreadWorkloadSpec {
        thread_id: String::from("strict-driver"),
        role: AudioThreadRole::RealtimeDriverCallback,
        preferred_numa_node: Some(1),
        buffer_memory_node: Some(1),
        estimated_budget_pct: 50,
        pin_strict: true,
    }];

    let res = NumaAffinityPlanner::plan(&topology, &threads, &policy);
    assert!(matches!(
        res,
        Err(NumaAffinityError::CrossNumaMemoryForbidden {
            compute_node: 0,
            memory_node: 1,
            distance: 21,
            ..
        })
    ));
}

#[test]
fn test_throttling_monitor_triggers_migration_after_consecutive_breaches() {
    let topology = hybrid_dual_numa_topology();
    let policy = EnergyThrottlingPolicy::default_realtime();
    let mut monitor = ThrottlingMonitor::new();

    for i in 0..3 {
        let sample = CoreTelemetrySample {
            core_id: 0,
            timestamp_us: i * 10_000,
            observed_freq_mhz: 2800,
            nominal_base_mhz: 3600,
            current_c_state: 2,
            core_parked: false,
            package_temp_c: 88,
            throttle_flags: flag_os_efficiency_mode(),
        };
        let eval = match monitor.evaluate_sample(&topology, &policy, sample) {
            Ok(val) => val,
            Err(err) => {
                assert!(false, "遥测评估失败: {err}");
                return;
            }
        };
        assert_eq!(eval.consecutive_breaches, (i + 1) as u32);
        assert!(eval.actions.contains(&MitigationAction::CapMaxCStateToC1));
        assert!(
            eval.actions
                .contains(&MitigationAction::PinPowerPlanHighPerformance)
        );
        assert!(
            eval.actions
                .contains(&MitigationAction::RaiseFreqFloor { target_mhz: 3600 })
        );
        if i == 2 {
            assert_eq!(eval.severity, ThrottleSeverity::Critical);
            assert!(
                eval.actions
                    .contains(&MitigationAction::MigrateToSiblingCore {
                        from_core_id: 0,
                        to_core_id: 2,
                    })
            );
        }
    }

    monitor.reset_core(0);
    assert_eq!(monitor.breach_count(0), 0);
}

#[test]
fn test_parked_and_thermal_core_emit_critical_actions() {
    let topology = hybrid_dual_numa_topology();
    let policy = EnergyThrottlingPolicy::default_realtime();
    let mut monitor = ThrottlingMonitor::new();
    let sample = CoreTelemetrySample {
        core_id: 2,
        timestamp_us: 1000,
        observed_freq_mhz: 3500,
        nominal_base_mhz: 3600,
        current_c_state: 0,
        core_parked: true,
        package_temp_c: 96,
        throttle_flags: flag_thermal_throttle() | flag_power_limit_throttle(),
    };
    let eval = match monitor.evaluate_sample(&topology, &policy, sample) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "遥测评估失败: {err}");
            return;
        }
    };
    assert_eq!(eval.severity, ThrottleSeverity::Critical);
    assert!(eval.actions.contains(&MitigationAction::DisableCoreParking));
    assert!(eval.actions.contains(&MitigationAction::EmitThermalAlert {
        core_id: 2,
        temp_c: 96,
    }));
}

#[test]
fn test_normal_sample_resets_breach_streak() {
    let topology = hybrid_dual_numa_topology();
    let policy = EnergyThrottlingPolicy::default_realtime();
    let mut monitor = ThrottlingMonitor::new();

    let bad = CoreTelemetrySample {
        core_id: 0,
        timestamp_us: 1000,
        observed_freq_mhz: 2600,
        nominal_base_mhz: 3600,
        current_c_state: 0,
        core_parked: false,
        package_temp_c: 65,
        throttle_flags: 0,
    };
    let good = CoreTelemetrySample {
        core_id: 0,
        timestamp_us: 2000,
        observed_freq_mhz: 3600,
        nominal_base_mhz: 3600,
        current_c_state: 0,
        core_parked: false,
        package_temp_c: 62,
        throttle_flags: 0,
    };

    assert!(monitor.evaluate_sample(&topology, &policy, bad).is_ok());
    assert_eq!(monitor.breach_count(0), 1);

    let eval = match monitor.evaluate_sample(&topology, &policy, good) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "正常遥测评估失败: {err}");
            return;
        }
    };
    assert_eq!(eval.severity, ThrottleSeverity::Normal);
    assert_eq!(eval.actions, vec![MitigationAction::HoldCurrent]);
    assert_eq!(monitor.breach_count(0), 0);
}

#[test]
fn test_topology_validation_and_error_messages_are_chinese() {
    let empty = TopologySnapshot {
        nodes: BTreeMap::new(),
        distance_matrix: BTreeMap::new(),
    };
    let err = empty.validate().err();
    assert!(matches!(err, Some(NumaAffinityError::EmptyTopology)));
    if let Some(e) = err {
        assert!(e.to_string().contains("NUMA拓扑为空"));
    }

    let mut bad_freq = hybrid_dual_numa_topology();
    if let Some(node0) = bad_freq.nodes.get_mut(&0)
        && let Some(core0) = node0.cores.get_mut(&0)
    {
        core0.max_freq_mhz = 1000;
    }
    assert!(matches!(
        bad_freq.validate(),
        Err(NumaAffinityError::InvalidCoreFrequency { core_id: 0, .. })
    ));

    let bad_quantum = AudioQuantumSpec {
        sample_rate_hz: 0,
        buffer_frames: 64,
    };
    assert!(matches!(
        bad_quantum.quantum_duration_us(),
        Err(NumaAffinityError::InvalidBufferConfig { .. })
    ));
}
