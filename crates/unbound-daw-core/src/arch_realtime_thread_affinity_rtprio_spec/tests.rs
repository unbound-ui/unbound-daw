use super::*;

fn sample_hybrid_topology() -> CpuTopologySnapshot {
    let mut logical_cpus = Vec::new();
    for phys in 0..4u16 {
        let base_lid = phys * 2;
        for smt in 0..2u8 {
            logical_cpus.push(LogicalCpuDescriptor {
                logical_cpu_id: base_lid + u16::from(smt),
                physical_core_id: phys,
                cache_domain_id: 0,
                numa_node_id: 0,
                core_class: CoreClass::Performance,
                smt_sibling_index: smt,
                base_freq_mhz: 3600,
                current_freq_mhz: 3600,
                is_online: true,
                is_parked: false,
            });
        }
    }
    for idx in 0..4u16 {
        let phys = 4 + idx;
        let lid = 8 + idx;
        logical_cpus.push(LogicalCpuDescriptor {
            logical_cpu_id: lid,
            physical_core_id: phys,
            cache_domain_id: 1,
            numa_node_id: 0,
            core_class: CoreClass::Efficiency,
            smt_sibling_index: 0,
            base_freq_mhz: 2400,
            current_freq_mhz: 2400,
            is_online: true,
            is_parked: false,
        });
    }
    CpuTopologySnapshot {
        architecture: CpuArchitectureKind::X86Hybrid,
        logical_cpus,
    }
}

fn sample_worker_requests() -> Vec<WorkerThreadRequest> {
    vec![
        WorkerThreadRequest {
            thread_id: 1,
            thread_name: String::from("audio-cb-main"),
            role: RealtimeThreadRole::AudioDeviceCallback,
        },
        WorkerThreadRequest {
            thread_id: 2,
            thread_name: String::from("dsp-worker-0"),
            role: RealtimeThreadRole::DspGraphWorker,
        },
        WorkerThreadRequest {
            thread_id: 3,
            thread_name: String::from("dsp-worker-1"),
            role: RealtimeThreadRole::DspGraphWorker,
        },
        WorkerThreadRequest {
            thread_id: 4,
            thread_name: String::from("midi-clock"),
            role: RealtimeThreadRole::MidiTimingClock,
        },
        WorkerThreadRequest {
            thread_id: 5,
            thread_name: String::from("disk-stream-io"),
            role: RealtimeThreadRole::DiskStreamingIo,
        },
        WorkerThreadRequest {
            thread_id: 6,
            thread_name: String::from("control-bg"),
            role: RealtimeThreadRole::ControlPlaneBackground,
        },
    ]
}

#[test]
fn test_hybrid_topology_exclusive_p_core_pinning_and_smt_isolation() {
    let topo = sample_hybrid_topology();
    assert!(topo.architecture.is_heterogeneous());
    assert!(topo.has_heterogeneous_cores());
    let reqs = sample_worker_requests();
    let policy = CoreIsolationPolicy::default();
    let plan = match AffinityTopologyPlanner::build_plan(&topo, &reqs, &policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "意外的规划失败: {}", err);
            return;
        }
    };
    assert_eq!(plan.reserved_os_logical_cpus.len(), 1);
    assert_eq!(plan.exclusive_rt_physical_cores.len(), 4);

    let mut used_phys = BTreeSet::new();
    for tid in 1..=4u32 {
        let binding = match plan.bindings.get(&tid) {
            Some(b) => b,
            None => {
                assert!(false, "缺少实时线程 {} 的绑定", tid);
                return;
            }
        };
        assert!(binding.exclusive_physical_core);
        assert!(!binding.overflowed_to_efficiency);
        assert_eq!(binding.assigned_core_class, CoreClass::Performance);
        assert_eq!(binding.pinned_logical_cpus.len(), 1);
        if let Some(pid) = binding.physical_core_id {
            assert!(used_phys.insert(pid));
        } else {
            assert!(false, "实时线程必须具有物理核心编号");
        }
    }

    for tid in 5..=6u32 {
        let binding = match plan.bindings.get(&tid) {
            Some(b) => b,
            None => {
                assert!(false, "缺少后台线程 {} 的绑定", tid);
                return;
            }
        };
        assert!(!binding.exclusive_physical_core);
        assert_eq!(binding.assigned_core_class, CoreClass::Efficiency);
        for lid in &binding.pinned_logical_cpus {
            if let Some(desc) = topo.find_cpu(*lid) {
                assert!(
                    !plan
                        .exclusive_rt_physical_cores
                        .contains(&desc.physical_core_id)
                );
            }
        }
    }
}

#[test]
fn test_dsp_e_core_overflow_and_insufficient_core_error() {
    let topo = sample_hybrid_topology();
    let mut reqs = sample_worker_requests();
    reqs.push(WorkerThreadRequest {
        thread_id: 7,
        thread_name: String::from("dsp-worker-overflow"),
        role: RealtimeThreadRole::DspGraphWorker,
    });

    let strict_policy = CoreIsolationPolicy::default();
    let err = AffinityTopologyPlanner::build_plan(&topo, &reqs, &strict_policy);
    assert!(matches!(
        err,
        Err(RealtimeAffinityError::InsufficientDedicatedCores {
            required: 5,
            available: 4
        })
    ));

    let overflow_policy = CoreIsolationPolicy {
        allow_e_core_overflow_for_dsp: true,
        ..CoreIsolationPolicy::default()
    };
    let plan = match AffinityTopologyPlanner::build_plan(&topo, &reqs, &overflow_policy) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "允许溢出策略应规划成功: {}", e);
            return;
        }
    };
    let ovf = match plan.bindings.get(&7) {
        Some(b) => b,
        None => {
            assert!(false, "缺少溢出线程 7");
            return;
        }
    };
    assert!(ovf.overflowed_to_efficiency);
    assert_eq!(ovf.assigned_core_class, CoreClass::Efficiency);
    assert!(!plan.advisories_zh.is_empty());
}

#[test]
fn test_cross_platform_rt_schedule_mapping_and_fallbacks() {
    let full_caps = PlatformPrivilegeCapabilities::default();

    let win = match RtSchedulePolicyMapper::map_role_policy(
        TargetOsPlatform::Windows,
        RealtimeThreadRole::AudioDeviceCallback,
        2_666,
        &full_caps,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "Windows 映射失败: {}", e);
            return;
        }
    };
    assert!(win.privilege_satisfied);
    assert!(!win.fallback_active);
    assert!(matches!(
        win.policy,
        PlatformRtSchedulePolicy::WindowsMmcss {
            profile: WindowsMmcssProfile::ProAudio,
            avrt_priority: WindowsAvrtPriority::Critical,
            enable_power_throttling_bypass: true,
            disable_dynamic_priority_boost: true,
        }
    ));

    let mac = match RtSchedulePolicyMapper::map_role_policy(
        TargetOsPlatform::MacOs,
        RealtimeThreadRole::AudioDeviceCallback,
        2_666,
        &full_caps,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "macOS 映射失败: {}", e);
            return;
        }
    };
    assert!(mac.privilege_satisfied);
    assert!(matches!(
        mac.policy,
        PlatformRtSchedulePolicy::MacOsAudioWorkgroup {
            period_us: 2_666,
            preemptible: false,
            join_os_audio_workgroup: true,
            ..
        }
    ));

    let restricted_linux = PlatformPrivilegeCapabilities {
        linux_cap_sys_nice: false,
        linux_rlimit_rtprio_max: 0,
        linux_rtkit_dbus_available: true,
        linux_memlock_sufficient: false,
        ..PlatformPrivilegeCapabilities::default()
    };
    let linux_rtkit = match RtSchedulePolicyMapper::map_role_policy(
        TargetOsPlatform::Linux,
        RealtimeThreadRole::DspGraphWorker,
        2_666,
        &restricted_linux,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "Linux RTKit 回退失败: {}", e);
            return;
        }
    };
    assert!(linux_rtkit.privilege_satisfied);
    assert!(linux_rtkit.fallback_active);
    assert_eq!(linux_rtkit.warnings_zh.len(), 2);
    assert!(matches!(
        linux_rtkit.policy,
        PlatformRtSchedulePolicy::LinuxSchedFifo {
            rt_priority: 20,
            use_rtkit_fallback: true,
            reset_on_fork: true,
            memlock_required: true,
            ..
        }
    ));

    let invalid_period = RtSchedulePolicyMapper::map_role_policy(
        TargetOsPlatform::MacOs,
        RealtimeThreadRole::AudioDeviceCallback,
        50,
        &full_caps,
    );
    assert!(matches!(
        invalid_period,
        Err(RealtimeAffinityError::InvalidAudioWorkgroupPeriod { period_us: 50, .. })
    ));
}

#[test]
fn test_wakeup_jitter_telemetry_percentiles_xrun_and_migration() {
    let mut collector = WakeupJitterTelemetryCollector::new();
    let thresholds = JitterTelemetryThresholds::default();

    for i in 0..10u64 {
        let jitter = 20_000 + i * 5_000;
        let res = collector.record_sample(WakeupSample {
            thread_id: 1,
            scheduled_wakeup_ns: 1_000_000 * (i + 1),
            actual_wakeup_ns: 1_000_000 * (i + 1) + jitter,
            callback_duration_ns: 800_000,
            callback_budget_ns: 2_666_000,
            observed_cpu_id: 0,
            expected_cpu_id: 0,
        });
        assert!(res.is_ok());
    }

    for i in 0..3u64 {
        let res = collector.record_sample(WakeupSample {
            thread_id: 2,
            scheduled_wakeup_ns: 1_000_000 * (i + 1),
            actual_wakeup_ns: 1_000_000 * (i + 1) + 600_000,
            callback_duration_ns: 2_500_000,
            callback_budget_ns: 2_666_000,
            observed_cpu_id: 8,
            expected_cpu_id: 2,
        });
        assert!(res.is_ok());
    }

    let report = match collector.audit(&thresholds) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "抖动审计失败: {}", e);
            return;
        }
    };
    assert_eq!(report.overall_grade, TelemetryHealthGrade::Critical);
    assert_eq!(report.total_samples, 13);
    assert_eq!(report.total_xruns, 3);
    assert_eq!(report.total_cpu_migrations, 3);

    let s1 = match report.thread_summaries.get(&1) {
        Some(v) => v,
        None => {
            assert!(false, "缺少线程 1 摘要");
            return;
        }
    };
    assert_eq!(s1.health_grade, TelemetryHealthGrade::Healthy);
    assert_eq!(s1.total_xruns, 0);

    let s2 = match report.thread_summaries.get(&2) {
        Some(v) => v,
        None => {
            assert!(false, "缺少线程 2 摘要");
            return;
        }
    };
    assert_eq!(s2.health_grade, TelemetryHealthGrade::Critical);
    assert_eq!(s2.max_consecutive_xruns, 3);
    assert_eq!(s2.cpu_migration_count, 3);
    assert!(s2.alerts_zh.len() >= 3);
}

#[test]
fn test_thermal_hotplug_degradation_and_hysteresis_recovery() {
    let mut topo = sample_hybrid_topology();
    let cfg = DegradationPolicyConfig {
        min_p_core_freq_ratio_permille: 700,
        thermal_critical_celsius_tenths: 920,
        recovery_hysteresis_ms: 5_000,
        min_online_p_cores_for_nominal: 2,
    };
    let mut ctrl = match ThermalHotplugDegradationController::new(cfg) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化控制器失败: {}", e);
            return;
        }
    };

    let d1 = match ctrl.apply_event(
        &mut topo,
        &TopologyChangeEvent {
            timestamp_ms: 1_000,
            kind: TopologyEventKind::PowerThermalChanged {
                new_state: PowerThermalState::ThermalThrottling {
                    package_temp_celsius_tenths: 950,
                },
            },
        },
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "温控事件处理失败: {}", e);
            return;
        }
    };
    assert_eq!(d1.current_level, DegradationLevel::BufferExpansionSafeMode);
    assert_eq!(d1.recommended_buffer_multiplier, 2);

    let d2 = match ctrl.apply_event(
        &mut topo,
        &TopologyChangeEvent {
            timestamp_ms: 3_000,
            kind: TopologyEventKind::PowerThermalChanged {
                new_state: PowerThermalState::AcHighPerformance,
            },
        },
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "滞回期事件处理失败: {}", e);
            return;
        }
    };
    assert!(d2.recovery_held_by_hysteresis);
    assert_eq!(d2.current_level, DegradationLevel::BufferExpansionSafeMode);

    let d3 = match ctrl.apply_event(
        &mut topo,
        &TopologyChangeEvent {
            timestamp_ms: 7_000,
            kind: TopologyEventKind::PowerThermalChanged {
                new_state: PowerThermalState::AcHighPerformance,
            },
        },
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "恢复事件处理失败: {}", e);
            return;
        }
    };
    assert!(!d3.recovery_held_by_hysteresis);
    assert_eq!(d3.current_level, DegradationLevel::Nominal);

    for lid in 0..8u16 {
        let _ = ctrl.apply_event(
            &mut topo,
            &TopologyChangeEvent {
                timestamp_ms: 8_000 + u64::from(lid),
                kind: TopologyEventKind::CpuOffline {
                    logical_cpu_id: lid,
                },
            },
        );
    }
    assert_eq!(
        ctrl.current_level(),
        DegradationLevel::EmergencySingleCoreFallback
    );
    assert_eq!(ctrl.current_level().recommended_buffer_multiplier(), 4);
}

#[test]
fn test_priority_inversion_guard_detects_all_violation_classes() {
    let ceilings = vec![PriorityCeilingEntry {
        resource_id: String::from("preset_bus"),
        ceiling_priority_rank: 70,
        allow_spin_fallback: false,
    }];
    let guard = match PriorityInversionGuard::new(50_000, ceilings) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化守卫失败: {}", e);
            return;
        }
    };

    let ops = vec![
        CriticalSectionOperation {
            thread_id: 1,
            role: RealtimeThreadRole::AudioDeviceCallback,
            resource_id: String::from("audio_ring"),
            primitive: SynchronizationPrimitiveKind::LockFreeSpscRingBuffer,
            held_resources_before: Vec::new(),
            estimated_wcet_ns: 2_000,
            allows_priority_inheritance: false,
        },
        CriticalSectionOperation {
            thread_id: 2,
            role: RealtimeThreadRole::DspGraphWorker,
            resource_id: String::from("preset_bus"),
            primitive: SynchronizationPrimitiveKind::AdaptiveSpinLock,
            held_resources_before: vec![String::from("lock_a")],
            estimated_wcet_ns: 90_000,
            allows_priority_inheritance: false,
        },
        CriticalSectionOperation {
            thread_id: 5,
            role: RealtimeThreadRole::DiskStreamingIo,
            resource_id: String::from("preset_bus"),
            primitive: SynchronizationPrimitiveKind::BlockingMutex,
            held_resources_before: Vec::new(),
            estimated_wcet_ns: 120_000,
            allows_priority_inheritance: false,
        },
        CriticalSectionOperation {
            thread_id: 3,
            role: RealtimeThreadRole::MidiTimingClock,
            resource_id: String::from("lock_a"),
            primitive: SynchronizationPrimitiveKind::BlockingMutex,
            held_resources_before: vec![String::from("preset_bus")],
            estimated_wcet_ns: 10_000,
            allows_priority_inheritance: false,
        },
    ];

    let report = match guard.audit_operations(&ops) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "临界区审计失败: {}", e);
            return;
        }
    };
    assert!(!report.compliant);
    assert_eq!(report.checked_operations, 4);
    assert_eq!(report.lock_free_ratio_permille, 250);

    let kinds: BTreeSet<PriorityInversionRiskKind> =
        report.violations.iter().map(|v| v.risk_kind).collect();
    assert!(kinds.contains(&PriorityInversionRiskKind::BlockingPrimitiveInStrictRt));
    assert!(kinds.contains(&PriorityInversionRiskKind::WcetBudgetExceeded));
    assert!(kinds.contains(&PriorityInversionRiskKind::PriorityCeilingViolation));
    assert!(kinds.contains(&PriorityInversionRiskKind::CrossPriorityContention));
    assert!(kinds.contains(&PriorityInversionRiskKind::LockOrderCycleDetected));
}

#[test]
fn test_end_to_end_spec_engine_compliance_and_validation_errors() {
    let mut topo = sample_hybrid_topology();
    let reqs = sample_worker_requests();
    let mut engine = match RealtimeThreadAffinitySpecEngine::new(
        TargetOsPlatform::Linux,
        2_666,
        PlatformPrivilegeCapabilities::default(),
        CoreIsolationPolicy::default(),
        JitterTelemetryThresholds::default(),
        DegradationPolicyConfig::default(),
        50_000,
        Vec::new(),
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "初始化规范引擎失败: {}", e);
            return;
        }
    };

    assert!(
        engine
            .record_wakeup_sample(WakeupSample {
                thread_id: 1,
                scheduled_wakeup_ns: 10_000_000,
                actual_wakeup_ns: 10_025_000,
                callback_duration_ns: 900_000,
                callback_budget_ns: 2_666_000,
                observed_cpu_id: 0,
                expected_cpu_id: 0,
            })
            .is_ok()
    );

    let safe_ops = vec![CriticalSectionOperation {
        thread_id: 1,
        role: RealtimeThreadRole::AudioDeviceCallback,
        resource_id: String::from("dsp_param_ring"),
        primitive: SynchronizationPrimitiveKind::LockFreeSpscRingBuffer,
        held_resources_before: Vec::new(),
        estimated_wcet_ns: 4_000,
        allows_priority_inheritance: false,
    }];

    let report = match engine.evaluate_compliance(&topo, &reqs, &safe_ops) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "端到端合规评估失败: {}", e);
            return;
        }
    };
    assert_eq!(report.schema_version, spec_schema_version());
    assert!(report.overall_compliant);
    assert_eq!(report.schedule_mappings.len(), reqs.len());
    assert!(report.summary_zh.contains("审计通过"));

    let evt = engine.handle_topology_event(
        &mut topo,
        &TopologyChangeEvent {
            timestamp_ms: 500,
            kind: TopologyEventKind::CoreParked { logical_cpu_id: 10 },
        },
    );
    assert!(evt.is_ok());

    let empty_err = AffinityTopologyPlanner::build_plan(
        &CpuTopologySnapshot {
            architecture: CpuArchitectureKind::X86Homogeneous,
            logical_cpus: Vec::new(),
        },
        &reqs,
        &CoreIsolationPolicy::default(),
    );
    assert!(matches!(
        empty_err,
        Err(RealtimeAffinityError::EmptyTopology)
    ));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }
}
