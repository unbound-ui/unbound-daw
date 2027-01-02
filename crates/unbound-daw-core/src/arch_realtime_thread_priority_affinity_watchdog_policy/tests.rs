use super::{
    AffinityAllocator, AffinityMask, AffinityPreference, AffinityRequest, AllocationRationale,
    AudioBufferConfig, AuditSeverity, BlockingCause, CoreClass, CoreId, CpuTopology,
    HeartbeatSample, LinuxScheduleClass, LinuxSchedulePolicy, LogicalProcessorSpec,
    MacOsTimeConstraintPolicy, MacOsWorkgroupKind, PlatformKind, PlatformScheduleProfile,
    PolicyError, PriorityInversionWatchdog, SmtAvoidanceMode, ThreadHealthState, ThreadPoolPolicy,
    ThreadRole, WatchdogActionKind, WatchdogThresholds, WindowsMmcssPriority, WindowsMmcssTask,
    WindowsSchedulePolicy, compile_and_audit_pool_plan,
};

fn hb(
    thread_id: u64,
    role: ThreadRole,
    sequence: u64,
    timestamp_ns: u64,
    elapsed_ns: u64,
    deadline_ns: u64,
    target_priority_rank: u8,
    observed_priority_rank: u8,
    blocking_cause: BlockingCause,
    involuntary_switches: u32,
) -> HeartbeatSample {
    HeartbeatSample {
        thread_id,
        role,
        sequence,
        timestamp_ns,
        elapsed_ns,
        deadline_ns,
        target_priority_rank,
        observed_priority_rank,
        blocking_cause,
        involuntary_switches,
    }
}

#[test]
fn test_platform_and_role_metadata() {
    assert_eq!(PlatformKind::Windows.name(), "Windows");
    assert_eq!(PlatformKind::MacOs.name(), "macOS");
    assert_eq!(PlatformKind::Linux.name(), "Linux");
    assert!(PlatformKind::Windows.supports_hard_affinity());
    assert!(PlatformKind::Linux.supports_hard_affinity());
    assert!(!PlatformKind::MacOs.supports_hard_affinity());

    assert!(ThreadRole::AudioCallback.is_rt_critical());
    assert!(ThreadRole::GraphScheduler.is_rt_critical());
    assert!(ThreadRole::DspWorker.is_rt_critical());
    assert!(ThreadRole::MidiRouter.is_rt_critical());
    assert!(!ThreadRole::DiskStreaming.is_rt_critical());
    assert!(!ThreadRole::MeteringBridge.is_rt_critical());
    assert!(!ThreadRole::WatchdogMonitor.is_rt_critical());
    assert!(ThreadRole::AudioCallback.default_rank() > ThreadRole::DspWorker.default_rank());
    assert!(ThreadRole::AudioCallback.alloc_order() < ThreadRole::MeteringBridge.alloc_order());
    assert_eq!(
        ThreadRole::DiskStreaming.default_affinity_pref(),
        AffinityPreference::StrictEfficiency
    );
    assert_eq!(ThreadRole::AudioCallback.default_stack_kb(), 2048);
    assert!(
        ThreadRole::AudioCallback.default_cpu_budget_bps()
            > ThreadRole::MeteringBridge.default_cpu_budget_bps()
    );
    assert!(!ThreadRole::AudioCallback.name().is_empty());
}

#[test]
fn test_windows_macos_linux_policies() {
    let win_cb = WindowsSchedulePolicy::for_role(ThreadRole::AudioCallback);
    assert_eq!(win_cb.task, WindowsMmcssTask::ProAudio);
    assert_eq!(win_cb.priority, WindowsMmcssPriority::Critical);
    assert_eq!(win_cb.priority.numeric(), 2);
    assert_eq!(win_cb.task.task_name(), "Pro Audio");
    assert!(win_cb.validate().is_ok());
    let mut win_bad = win_cb;
    win_bad.timer_resolution_us = 0;
    assert!(matches!(
        win_bad.validate(),
        Err(PolicyError::InvalidThreshold(_))
    ));

    let mac_cb = MacOsTimeConstraintPolicy::for_role(ThreadRole::AudioCallback, 2_666_666);
    assert_eq!(mac_cb.workgroup, MacOsWorkgroupKind::RealTimeAudio);
    assert!(mac_cb.join_audio_workgroup && !mac_cb.preemptible);
    assert!(mac_cb.validate().is_ok());
    let mut mac_bad = mac_cb;
    mac_bad.computation_ns = mac_bad.period_ns + 1;
    assert!(matches!(
        mac_bad.validate(),
        Err(PolicyError::InvalidTimeConstraint { .. })
    ));

    let lin_cb = LinuxSchedulePolicy::for_role(ThreadRole::AudioCallback);
    assert_eq!(lin_cb.class, LinuxScheduleClass::SchedFifo);
    assert!(lin_cb.class.is_realtime());
    assert_eq!(lin_cb.class.name(), "SCHED_FIFO");
    assert!(lin_cb.validate().is_ok());
    let lin_dsp = LinuxSchedulePolicy::for_role(ThreadRole::DspWorker);
    assert_eq!(lin_dsp.class, LinuxScheduleClass::RtKitFifo);
    assert!(lin_dsp.validate().is_ok());
    assert!(lin_cb.rank() > lin_dsp.rank());
    let mut lin_bad = lin_cb;
    lin_bad.priority = 120;
    assert!(matches!(
        lin_bad.validate(),
        Err(PolicyError::InvalidLinuxPriority { .. })
    ));
    let mut rtkit_bad = lin_dsp;
    rtkit_bad.rtkit_max_rttime_us = 0;
    assert!(matches!(
        rtkit_bad.validate(),
        Err(PolicyError::InvalidRtKitTimeout(0))
    ));

    for platform in [
        PlatformKind::Windows,
        PlatformKind::MacOs,
        PlatformKind::Linux,
    ] {
        let profile =
            PlatformScheduleProfile::for_role(platform, ThreadRole::AudioCallback, 2_666_666);
        assert_eq!(profile.platform(), platform);
        assert!(profile.validate().is_ok());
        assert!(profile.is_rt_eligible());
        assert!(profile.rank() >= 85);
    }
}

#[test]
fn test_affinity_mask_operations() {
    let empty = AffinityMask::empty();
    assert!(empty.is_empty());
    assert_eq!(empty.count_ones(), 0);
    assert_eq!(empty.format_hex(), "0x0");

    let Ok(mut mask) = AffinityMask::from_ids(&[0, 2, 64, 130]) else {
        return;
    };
    assert_eq!(mask.count_ones(), 4);
    assert!(mask.contains(64) && !mask.contains(65));
    assert_eq!(mask.to_ids(), vec![0, 2, 64, 130]);
    assert!(mask.format_hex().starts_with("0x"));
    assert!(mask.clear(2).is_ok());
    assert!(!mask.contains(2));

    let Ok(single) = AffinityMask::from_single(64) else {
        return;
    };
    assert!(single.is_subset_of(&mask));
    let sub = mask.subtract(&single);
    assert_eq!(sub.count_ones(), 2);
    assert_eq!(sub.union(&single), mask);
    assert!(matches!(
        AffinityMask::from_single(256),
        Err(PolicyError::LogicalProcessorOutOfRange { .. })
    ));
}

#[test]
fn test_cpu_topology_validation_and_queries() {
    assert!(matches!(
        CpuTopology::from_specs(Vec::new()),
        Err(PolicyError::EmptyTopology)
    ));
    let dup = vec![
        LogicalProcessorSpec::new(0, 0, 0, 0, CoreClass::Performance, 3200, 5000, 0),
        LogicalProcessorSpec::new(0, 0, 0, 0, CoreClass::Performance, 3200, 5000, 1),
    ];
    assert!(matches!(
        CpuTopology::from_specs(dup),
        Err(PolicyError::DuplicateLogicalProcessor(0))
    ));
    let bad_freq = vec![LogicalProcessorSpec::new(
        0,
        0,
        0,
        0,
        CoreClass::Performance,
        5000,
        3200,
        0,
    )];
    assert!(matches!(
        CpuTopology::from_specs(bad_freq),
        Err(PolicyError::InvalidCoreFrequency { .. })
    ));

    let Ok(t) = CpuTopology::hybrid_desktop(8, 8, true) else {
        return;
    };
    assert_eq!(t.len(), 24);
    assert!(!t.is_empty());
    assert_eq!(t.p_core_count(), 8);
    assert_eq!(t.e_core_count(), 8);
    assert_eq!(t.performance_mask(true).count_ones(), 8);
    assert_eq!(t.performance_mask(false).count_ones(), 16);
    assert_eq!(t.smt_siblings(CoreId(0)).len(), 2);
    assert!(CoreClass::LowPowerEfficiency.is_efficiency());

    if let (Ok(coll), Ok(clean)) = (
        AffinityMask::from_ids(&[0, 1]),
        AffinityMask::from_ids(&[0, 2, 4]),
    ) {
        assert_eq!(t.smt_collisions(&coll), 1);
        assert_eq!(t.smt_collisions(&clean), 0);
    }
}

#[test]
fn test_affinity_allocator_smt_and_fallback() {
    let Ok(topo) = CpuTopology::hybrid_desktop(6, 4, true) else {
        return;
    };
    let mut alloc = AffinityAllocator::new(topo, true);
    assert!(alloc.reserved_os_mask().contains(0) && alloc.reserved_os_mask().contains(1));

    let req_cb = AffinityRequest::for_role(
        ThreadRole::AudioCallback,
        SmtAvoidanceMode::StrictPrimaryOnly,
        1,
    );
    let Ok(plan_cb) = alloc.allocate(&req_cb) else {
        return;
    };
    assert_eq!(
        plan_cb.rationale,
        AllocationRationale::IdealPerformancePrimary
    );
    assert!(!plan_cb.mask.contains(0) && !plan_cb.mask.contains(1));
    assert!(!plan_cb.used_fallback_smt && !plan_cb.used_fallback_efficiency);

    let req_dsp = AffinityRequest::for_role(
        ThreadRole::DspWorker,
        SmtAvoidanceMode::StrictPrimaryOnly,
        3,
    );
    let Ok(plan_dsp) = alloc.allocate(&req_dsp) else {
        return;
    };
    assert_eq!(plan_dsp.physical_cores.len(), 3);
    assert!(plan_cb.mask.intersect(&plan_dsp.mask).is_empty());
    assert!(alloc.assignments().contains_key(&ThreadRole::DspWorker));

    let Ok(small_topo) = CpuTopology::hybrid_desktop(2, 4, false) else {
        return;
    };
    let mut small_alloc = AffinityAllocator::new(small_topo, true);
    assert!(small_alloc.allocate(&req_cb).is_ok());
    let mut req_fb = AffinityRequest::for_role(
        ThreadRole::DspWorker,
        SmtAvoidanceMode::PreferPrimaryAllowFallback,
        3,
    );
    req_fb.preference = AffinityPreference::PreferPerformanceAllowEfficiency;
    let Ok(plan_fb) = small_alloc.allocate(&req_fb) else {
        return;
    };
    assert!(plan_fb.used_fallback_efficiency);
    assert_eq!(plan_fb.rationale, AllocationRationale::EfficiencyFallback);
}

#[test]
fn test_compile_and_audit_pool_plan() {
    assert!(matches!(
        AudioBufferConfig::new(4000, 128, 1500, 2),
        Err(PolicyError::InvalidSampleRate(4000))
    ));
    assert!(matches!(
        AudioBufferConfig::new(48000, 100, 1500, 2),
        Err(PolicyError::InvalidBufferFrames(100))
    ));
    assert!(matches!(
        AudioBufferConfig::new(48000, 128, 6000, 2),
        Err(PolicyError::InvalidRatioBps { .. })
    ));
    assert!(matches!(
        AudioBufferConfig::new(48000, 128, 1500, 0),
        Err(PolicyError::InvalidWorkerCount(0))
    ));

    let Ok(cfg) = AudioBufferConfig::new(48000, 128, 1500, 3) else {
        return;
    };
    assert_eq!(cfg.period_ns(), 2_666_666);
    assert!(cfg.safe_deadline_ns() < cfg.period_ns());

    let Ok(topo) = CpuTopology::hybrid_desktop(8, 8, true) else {
        return;
    };
    let win_policy = ThreadPoolPolicy::default_daw(PlatformKind::Windows, cfg.clone());
    let Ok((win_plan, win_audit)) = compile_and_audit_pool_plan(&topo, &win_policy) else {
        return;
    };
    assert!(win_audit.passed);
    assert_eq!(win_audit.smt_collision_count, 0);
    assert!(win_plan.combined_rt_mask().count_ones() >= 5);
    assert!(win_audit.p_core_utilization_bps > 0);
    assert_eq!(win_audit.inversion_risk_score, 0);

    let mac_policy = ThreadPoolPolicy::default_daw(PlatformKind::MacOs, cfg);
    let Ok((_mac_plan, mac_audit)) = compile_and_audit_pool_plan(&topo, &mac_policy) else {
        return;
    };
    assert!(mac_audit.passed);
    assert!(mac_audit.findings.iter().any(|f| {
        f.code == "ARCH_W116_SOFT_AFFINITY_PLATFORM" && f.severity == AuditSeverity::Info
    }));
}

#[test]
fn test_watchdog_inversion_demotion_recovery_quarantine() {
    let mut bad = WatchdogThresholds::default();
    bad.warn_ratio_bps = 0;
    assert!(matches!(
        bad.validate(),
        Err(PolicyError::InvalidRatioBps { .. })
    ));

    let thresholds = WatchdogThresholds {
        consecutive_miss_limit: 2,
        demotion_cooldown_ns: 10_000_000,
        recovery_clean_beats: 3,
        max_demotions_before_quarantine: 2,
        ..WatchdogThresholds::default()
    };
    let Ok(mut wd) = PriorityInversionWatchdog::new(thresholds, 64) else {
        return;
    };
    assert!(wd.register_thread(1, ThreadRole::AudioCallback, 96).is_ok());
    assert!(matches!(
        wd.register_thread(1, ThreadRole::AudioCallback, 96),
        Err(PolicyError::ThreadAlreadyRegistered(1))
    ));
    assert!(matches!(
        wd.ingest_heartbeat(&hb(
            99,
            ThreadRole::AudioCallback,
            1,
            1000,
            100,
            2000,
            96,
            96,
            BlockingCause::None,
            0
        )),
        Err(PolicyError::ThreadNotRegistered(99))
    ));

    let Ok(a1) = wd.ingest_heartbeat(&hb(
        1,
        ThreadRole::AudioCallback,
        1,
        1_000_000,
        1_000_000,
        2_000_000,
        96,
        70,
        BlockingCause::MutexContention,
        6,
    )) else {
        return;
    };
    assert_eq!(a1.action, WatchdogActionKind::BoostPriorityHint);
    assert_eq!(a1.next_state, ThreadHealthState::SuspectInversion);

    let Ok(a2) = wd.ingest_heartbeat(&hb(
        1,
        ThreadRole::AudioCallback,
        2,
        2_000_000,
        1_200_000,
        2_000_000,
        96,
        68,
        BlockingCause::MutexContention,
        8,
    )) else {
        return;
    };
    assert_eq!(a2.action, WatchdogActionKind::DemoteToNormal);
    assert_eq!(a2.next_state, ThreadHealthState::Demoted);
    assert!(a2.cooldown_until_ns.is_some());

    assert!(matches!(
        wd.ingest_heartbeat(&hb(
            1,
            ThreadRole::AudioCallback,
            3,
            1_500_000,
            500_000,
            2_000_000,
            96,
            96,
            BlockingCause::None,
            0
        )),
        Err(PolicyError::NonMonotonicTimestamp { .. })
    ));

    let Ok(ar1) = wd.ingest_heartbeat(&hb(
        1,
        ThreadRole::AudioCallback,
        4,
        13_000_000,
        400_000,
        2_000_000,
        96,
        96,
        BlockingCause::None,
        0,
    )) else {
        return;
    };
    assert_eq!(ar1.action, WatchdogActionKind::BeginRecovery);
    assert!(
        wd.ingest_heartbeat(&hb(
            1,
            ThreadRole::AudioCallback,
            5,
            15_000_000,
            400_000,
            2_000_000,
            96,
            96,
            BlockingCause::None,
            0
        ))
        .is_ok()
    );
    let Ok(ar3) = wd.ingest_heartbeat(&hb(
        1,
        ThreadRole::AudioCallback,
        6,
        17_000_000,
        400_000,
        2_000_000,
        96,
        96,
        BlockingCause::None,
        0,
    )) else {
        return;
    };
    assert_eq!(ar3.action, WatchdogActionKind::RestoreRealtime);
    assert_eq!(ar3.next_state, ThreadHealthState::Healthy);

    assert!(
        wd.ingest_heartbeat(&hb(
            1,
            ThreadRole::AudioCallback,
            7,
            19_000_000,
            2_500_000,
            2_000_000,
            96,
            96,
            BlockingCause::AllocationSpike,
            1
        ))
        .is_ok()
    );
    let Ok(aq) = wd.ingest_heartbeat(&hb(
        1,
        ThreadRole::AudioCallback,
        8,
        21_000_000,
        2_800_000,
        2_000_000,
        96,
        96,
        BlockingCause::AllocationSpike,
        1,
    )) else {
        return;
    };
    assert_eq!(aq.action, WatchdogActionKind::QuarantineThread);
    assert_eq!(
        wd.evaluate_global_starvation(),
        Some(WatchdogActionKind::TriggerSafeBypass)
    );

    let snap = wd.snapshot();
    assert_eq!(snap.quarantined, 1);
    assert!(snap.global_starvation);
    assert!(snap.total_events > 0 && !wd.events().is_empty());
    assert!(wd.status(1).is_some_and(|s| s.total_demotions >= 2));
    assert!(wd.unregister_thread(1).is_ok());
}

#[test]
fn test_watchdog_stale_scan_and_chinese_errors() {
    let Ok(mut wd) = PriorityInversionWatchdog::new(WatchdogThresholds::default(), 32) else {
        return;
    };
    assert!(wd.register_thread(2, ThreadRole::DspWorker, 82).is_ok());
    for seq in 1..=3_u64 {
        let Ok(act) = wd.ingest_heartbeat(&hb(
            2,
            ThreadRole::DspWorker,
            seq,
            seq * 2_000_000,
            1_700_000,
            2_000_000,
            82,
            82,
            BlockingCause::None,
            0,
        )) else {
            return;
        };
        if seq == 3 {
            assert_eq!(act.action, WatchdogActionKind::RebindAffinity);
        } else {
            assert_eq!(act.action, WatchdogActionKind::EmitWarning);
        }
    }
    let stale = wd.scan_stale(100_000_000);
    assert_eq!(stale.len(), 1);
    assert_eq!(stale[0].action, WatchdogActionKind::DemoteToNormal);

    let errs = [
        PolicyError::EmptyTopology,
        PolicyError::EmptyRoleSet,
        PolicyError::NoAvailableCores(ThreadRole::AudioCallback),
        PolicyError::InvalidRolePriorityOrder {
            higher: ThreadRole::AudioCallback,
            lower: ThreadRole::DspWorker,
        },
        PolicyError::InvalidStackSize(32),
    ];
    for err in errs {
        assert!(
            err.to_string()
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
}
