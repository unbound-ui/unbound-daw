use super::*;

fn sample_surface(
    surface_id: u64,
    display_id: u32,
    tier: PluginUiTier,
    gpu_cost_us: u32,
    is_audio_meter_critical: bool,
) -> PluginSurfaceDescriptor {
    PluginSurfaceDescriptor {
        surface_id,
        plugin_name: format!("插件界面_{}", surface_id),
        display_id,
        tier,
        submission_class: GpuSubmissionClass::PluginEditorViewport,
        target_fps_mhz: 60_000,
        min_fps_mhz: 15_000,
        estimated_gpu_cost_us: gpu_cost_us,
        estimated_cpu_prepare_us: 350,
        is_audio_meter_critical,
        supports_cpu_fallback: true,
    }
}

fn nominal_audio_telemetry(seq: u64, duration_us: u32) -> AudioCallbackTelemetry {
    AudioCallbackTelemetry {
        callback_seq: seq,
        callback_duration_us: duration_us,
        callback_period_us: 2_666,
        xrun_count_total: 0,
        audio_side_lock_wait_count: 0,
        audio_side_gpu_fence_wait_count: 0,
        pcie_contention_stall_us: 15,
        priority_inversion_events: 0,
    }
}

#[test]
fn display_vsync_profile_validation_and_deadlines() {
    let p60 = DisplayVSyncProfile::standard_60hz(1);
    assert!(p60.validate().is_ok());
    assert_eq!(p60.frame_period_us(), 16_666);
    assert_eq!(p60.net_render_budget_us(), 12_466);

    let win = p60.compute_deadline_window(10, 100_000);
    assert_eq!(win.target_present_us, 116_666);
    assert_eq!(win.submit_cutoff_us, 114_666);
    assert_eq!(win.plugin_finish_cutoff_us, 112_466);

    let p120 = DisplayVSyncProfile::adaptive_120hz(2);
    assert!(p120.validate().is_ok());
    assert_eq!(
        p120.refresh_mode,
        DisplayRefreshMode::VariableRefreshAdaptive
    );
    assert_eq!(p120.frame_period_us(), 8_333);

    let mut bad_rate = p60.clone();
    bad_rate.nominal_refresh_mhz = 10_000;
    let err = bad_rate.validate();
    assert!(matches!(
        err,
        Err(FramePacingBudgetError::InvalidDisplayProfile(_))
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("显示刷新率"));
    }

    let mut bad_vrr = p120.clone();
    bad_vrr.vrr_min_refresh_mhz = 144_000;
    assert!(matches!(
        bad_vrr.validate(),
        Err(FramePacingBudgetError::InvalidDisplayProfile(_))
    ));

    let mut bad_overhead = p60.clone();
    bad_overhead.host_compositor_overhead_us = 16_000;
    assert!(matches!(
        bad_overhead.validate(),
        Err(FramePacingBudgetError::InvalidDisplayProfile(_))
    ));
}

#[test]
fn vsync_phase_tracker_jitter_and_slip_detection() -> Result<(), FramePacingBudgetError> {
    let profile = DisplayVSyncProfile::standard_60hz(1);
    let mut tracker = VSyncPhaseTracker::new(&profile)?;
    let (drift1, slip1) = tracker.observe_vsync(10_000)?;
    assert_eq!(drift1, 0);
    assert!(!slip1);
    assert_eq!(tracker.total_samples, 1);

    let (drift2, slip2) = tracker.observe_vsync(26_700)?;
    assert!(!slip2);
    assert!(drift2 > 0);

    let (_drift3, slip3) = tracker.observe_vsync(48_000)?;
    assert!(slip3);
    assert_eq!(tracker.phase_slip_count, 1);
    assert!(tracker.max_observed_jitter_us > tracker.slip_tolerance_us);

    assert!(matches!(
        tracker.observe_vsync(48_000),
        Err(FramePacingBudgetError::NonMonotonicTimestamp(_, _))
    ));
    Ok(())
}

#[test]
fn audio_isolation_spec_and_core_affinity_rules() {
    let spec = AudioThreadIsolationSpec::studio_realtime_default();
    assert!(spec.validate().is_ok());
    assert_eq!(spec.audio_callback_period_us(), 2_666);
    assert!(spec.is_core_affinity_disjoint());
    assert!(
        spec.resolve_domain_cores(ThreadAffinityClass::AudioRealtimeExclusive)
            .contains(&0)
    );
    assert!(
        spec.resolve_domain_cores(ThreadAffinityClass::GpuSubmitWorker)
            .contains(&2)
    );
    assert!(
        spec.resolve_domain_cores(ThreadAffinityClass::BackgroundTelemetry)
            .contains(&4)
    );

    let mut overlap_spec = spec.clone();
    overlap_spec.ui_and_gpu_cores.insert(1);
    let overlap_err = overlap_spec.validate();
    assert!(matches!(
        overlap_err,
        Err(FramePacingBudgetError::AudioUiCoreOverlap(_))
    ));
    if let Err(e) = overlap_err {
        assert!(e.to_string().contains("严格零抢占隔离失败"));
    }

    let mut empty_audio = spec.clone();
    empty_audio.audio_realtime_cores.clear();
    assert!(matches!(
        empty_audio.validate(),
        Err(FramePacingBudgetError::EmptyCoreAssignment(_))
    ));

    let mut unsafe_fence = spec.clone();
    unsafe_fence.forbid_blocking_gpu_fence_on_audio = false;
    assert!(matches!(
        unsafe_fence.validate(),
        Err(FramePacingBudgetError::AudioIsolationHardViolation(_))
    ));

    let mut bad_rate = spec.clone();
    bad_rate.sample_rate_hz = 8_000;
    assert!(matches!(
        bad_rate.validate(),
        Err(FramePacingBudgetError::InvalidAudioConfig(_, _))
    ));
}

#[test]
fn audio_isolation_guard_escalation_and_circuit_breaker() -> Result<(), FramePacingBudgetError> {
    let mut guard = AudioIsolationGuard::new(AudioThreadIsolationSpec::studio_realtime_default())?;

    let nominal = guard.evaluate(&nominal_audio_telemetry(1, 800));
    assert_eq!(nominal.severity, PreemptionRiskSeverity::Nominal);
    assert_eq!(nominal.recommended_action, BackpressureAction::KeepCadence);
    assert_eq!(nominal.ui_gpu_budget_scale_permille, 1000);

    let elevated = guard.evaluate(&nominal_audio_telemetry(2, 1_850));
    assert_eq!(elevated.severity, PreemptionRiskSeverity::Elevated);
    assert_eq!(
        elevated.recommended_action,
        BackpressureAction::DropNonCriticalPluginFrame
    );
    assert_eq!(elevated.ui_gpu_budget_scale_permille, 650);
    assert_eq!(guard.total_elevated_ticks, 1);

    let critical = guard.evaluate(&nominal_audio_telemetry(3, 2_300));
    assert_eq!(critical.severity, PreemptionRiskSeverity::Critical);
    assert_eq!(
        critical.recommended_action,
        BackpressureAction::DownshiftRefreshDivisor
    );
    assert_eq!(critical.ui_gpu_budget_scale_permille, 300);
    assert_eq!(guard.total_critical_ticks, 1);

    let mut violation_tel = nominal_audio_telemetry(4, 1_000);
    violation_tel.audio_side_gpu_fence_wait_count = 1;
    violation_tel.xrun_count_total = 1;
    let violation = guard.evaluate(&violation_tel);
    assert_eq!(violation.severity, PreemptionRiskSeverity::Violation);
    assert_eq!(
        violation.recommended_action,
        BackpressureAction::TripAudioSafetyCircuit
    );
    assert_eq!(violation.ui_gpu_budget_scale_permille, 0);
    assert_eq!(violation.new_xruns_detected, 1);
    assert_eq!(violation.isolation_breaches.len(), 2);
    assert_eq!(guard.total_violation_count, 1);
    assert_eq!(guard.circuit_breaker_cooldown_frames, 12);

    let mut clean_after = nominal_audio_telemetry(5, 700);
    clean_after.xrun_count_total = 1;
    let cooldown = guard.evaluate(&clean_after);
    assert_eq!(cooldown.severity, PreemptionRiskSeverity::Critical);
    assert_eq!(
        cooldown.recommended_action,
        BackpressureAction::PausePluginAnimation
    );
    assert_eq!(guard.circuit_breaker_cooldown_frames, 11);
    Ok(())
}

#[test]
fn allocator_priority_fairness_and_budget_non_oversubscription()
-> Result<(), FramePacingBudgetError> {
    let profile = DisplayVSyncProfile::standard_60hz(1);
    let mut allocator = FrameBudgetAllocator::new(1, BudgetAllocationPolicy::studio_default())?;

    allocator.register_surface(sample_surface(
        101,
        1,
        PluginUiTier::FocusedActive,
        2_400,
        false,
    ))?;
    allocator.register_surface(sample_surface(
        102,
        1,
        PluginUiTier::VisiblePrimary,
        2_600,
        true,
    ))?;
    allocator.register_surface(sample_surface(
        103,
        1,
        PluginUiTier::VisibleSecondary,
        3_200,
        false,
    ))?;
    allocator.register_surface(sample_surface(
        104,
        1,
        PluginUiTier::OccludedHidden,
        1_500,
        false,
    ))?;
    assert!(matches!(
        allocator.register_surface(sample_surface(101, 1, PluginUiTier::MeterOnly, 500, true)),
        Err(FramePacingBudgetError::DuplicateSurfaceId(101))
    ));

    let audio_ok = IsolationGuardReport {
        severity: PreemptionRiskSeverity::Nominal,
        audio_load_permille: 300,
        recommended_action: BackpressureAction::KeepCadence,
        ui_gpu_budget_scale_permille: 1000,
        new_xruns_detected: 0,
        isolation_breaches: Vec::new(),
    };
    let deadline = profile.compute_deadline_window(2, 33_332);
    let plan =
        allocator.allocate_frame(&profile, deadline, PacingDegradeLevel::FullRate, &audio_ok)?;

    assert!(plan.total_granted_gpu_us <= plan.net_plugin_gpu_pool_us);
    assert_eq!(plan.scheduled_surface_count + plan.skipped_surface_count, 4);
    assert!(
        plan.grants
            .get(&101)
            .is_some_and(|g| g.should_render && g.granted_gpu_us > 0)
    );
    assert!(plan.grants.get(&104).is_some_and(
        |g| !g.should_render && g.skip_reason == Some(FrameSkipReason::OccludedOrHidden)
    ));

    allocator.set_focused_surface(102)?;
    assert_eq!(
        allocator.surface_record(102).map(|r| r.descriptor.tier),
        Some(PluginUiTier::FocusedActive)
    );
    assert_eq!(
        allocator.surface_record(101).map(|r| r.descriptor.tier),
        Some(PluginUiTier::VisiblePrimary)
    );

    allocator.isolate_faulted_surface(103)?;
    assert!(matches!(
        allocator.update_surface_tier(103, PluginUiTier::VisiblePrimary),
        Err(FramePacingBudgetError::SurfaceNotPlannableInState(
            103,
            SurfaceLifecycleState::FaultedIsolated
        ))
    ));
    allocator.unregister_surface(104)?;
    assert_eq!(allocator.surface_count(), 3);
    Ok(())
}

#[test]
fn governor_hysteresis_downshift_and_conservative_recovery() -> Result<(), FramePacingBudgetError> {
    let mut gov = FramePacingGovernor::new(PacingGovernorConfig {
        history_window_size: 16,
        downshift_overrun_frames: 2,
        recovery_clean_frames: 4,
        overrun_threshold_permille: 900,
        recovery_headroom_permille: 650,
    })?;

    for seq in 1..=2 {
        let lvl = gov.observe_frame(FrameExecutionSample {
            frame_seq: seq,
            actual_gpu_us: 7_800,
            actual_cpu_us: 900,
            planned_gpu_pool_us: 8_000,
            missed_vsync_deadline: false,
            audio_severity: PreemptionRiskSeverity::Nominal,
            per_surface_actual_gpu_us: BTreeMap::new(),
        });
        assert_eq!(
            lvl,
            if seq == 1 {
                PacingDegradeLevel::FullRate
            } else {
                PacingDegradeLevel::HalfRate
            }
        );
    }
    assert_eq!(gov.total_downshifts, 1);

    for seq in 3..=6 {
        let _ = gov.observe_frame(FrameExecutionSample {
            frame_seq: seq,
            actual_gpu_us: 3_500,
            actual_cpu_us: 600,
            planned_gpu_pool_us: 8_000,
            missed_vsync_deadline: false,
            audio_severity: PreemptionRiskSeverity::Nominal,
            per_surface_actual_gpu_us: BTreeMap::new(),
        });
    }
    assert_eq!(gov.current_level, PacingDegradeLevel::FullRate);
    assert_eq!(gov.total_recoveries, 1);

    let after_violation = gov.observe_frame(FrameExecutionSample {
        frame_seq: 7,
        actual_gpu_us: 1_000,
        actual_cpu_us: 400,
        planned_gpu_pool_us: 8_000,
        missed_vsync_deadline: true,
        audio_severity: PreemptionRiskSeverity::Violation,
        per_surface_actual_gpu_us: BTreeMap::new(),
    });
    assert_eq!(after_violation, PacingDegradeLevel::SuspendedStatic);
    assert_eq!(gov.total_missed_deadlines, 1);
    assert_eq!(gov.total_committed_frames, 7);

    let summary = gov.telemetry_summary();
    assert_eq!(summary.sample_count, 7);
    assert!(summary.p95_gpu_us >= summary.p50_gpu_us);
    assert_eq!(summary.max_gpu_us, 7_800);
    Ok(())
}

#[test]
fn lockfree_meter_bridge_overflow_and_monotonicity() -> Result<(), FramePacingBudgetError> {
    assert!(matches!(
        LockFreeMeterBridge::new(6, MeterOverflowPolicy::OverwriteOldest),
        Err(FramePacingBudgetError::InvalidCapacityOrThreshold(_, 6))
    ));

    let mut bridge = LockFreeMeterBridge::new(4, MeterOverflowPolicy::OverwriteOldest)?;

    for seq in 1..=6 {
        let slot = MeterFrameSlot {
            sequence: seq,
            surface_id: 201,
            audio_timestamp_us: seq * 2_666,
            peak_left_millidb: -600,
            peak_right_millidb: -650,
            rms_left_millidb: -1_400,
            rms_right_millidb: -1_450,
        };
        assert!(bridge.publish_from_audio_thread(slot)?);
    }
    assert_eq!(bridge.pending_len(), 4);
    assert_eq!(bridge.total_overwritten_or_dropped, 2);
    assert_eq!(bridge.audio_side_wait_events, 0);

    assert!(matches!(
        bridge.publish_from_audio_thread(MeterFrameSlot {
            sequence: 6,
            surface_id: 201,
            audio_timestamp_us: 20_000,
            peak_left_millidb: -500,
            peak_right_millidb: -500,
            rms_left_millidb: -1_200,
            rms_right_millidb: -1_200,
        }),
        Err(FramePacingBudgetError::NonMonotonicSequence(_, 6, 6))
    ));

    let drained = bridge.drain_for_ui_thread(10);
    assert_eq!(drained.len(), 4);
    assert_eq!(drained[0].sequence, 3);
    assert_eq!(drained[3].sequence, 6);
    assert_eq!(bridge.total_consumed, 4);
    assert_eq!(bridge.total_published, 6);

    let mut drop_bridge = LockFreeMeterBridge::new(4, MeterOverflowPolicy::DropIncoming)?;
    for seq in 1..=5 {
        let accepted = drop_bridge.publish_from_audio_thread(MeterFrameSlot {
            sequence: seq,
            surface_id: 202,
            audio_timestamp_us: seq * 2_666,
            peak_left_millidb: -300,
            peak_right_millidb: -300,
            rms_left_millidb: -900,
            rms_right_millidb: -900,
        })?;
        assert_eq!(accepted, seq <= 4);
    }
    assert_eq!(drop_bridge.total_overwritten_or_dropped, 1);
    Ok(())
}

#[test]
fn end_to_end_engine_tick_and_compliance_audit() -> Result<(), FramePacingBudgetError> {
    let mut engine = FramePacingEngine::studio_default(1)?;
    engine.allocator.register_surface(sample_surface(
        1,
        1,
        PluginUiTier::FocusedActive,
        1_800,
        false,
    ))?;
    engine
        .allocator
        .register_surface(sample_surface(2, 1, PluginUiTier::MeterOnly, 700, true))?;

    for seq in 1..=10_u64 {
        let report = engine.ingest_audio_telemetry(&nominal_audio_telemetry(seq, 900));
        assert_eq!(report.severity, PreemptionRiskSeverity::Nominal);
        let _ = engine
            .meter_bridge
            .publish_from_audio_thread(MeterFrameSlot {
                sequence: seq,
                surface_id: 2,
                audio_timestamp_us: seq * 16_666,
                peak_left_millidb: -800,
                peak_right_millidb: -820,
                rms_left_millidb: -1_600,
                rms_right_millidb: -1_620,
            })?;
        let plan = engine.plan_next_frame(seq, seq * 16_666)?;
        assert!(plan.total_granted_gpu_us <= plan.net_plugin_gpu_pool_us);

        let actual_map = BTreeMap::from([(1, 1_750), (2, 680)]);
        let level = engine.commit_frame_result(FrameExecutionSample {
            frame_seq: seq,
            actual_gpu_us: 2_430,
            actual_cpu_us: 700,
            planned_gpu_pool_us: plan.net_plugin_gpu_pool_us,
            missed_vsync_deadline: false,
            audio_severity: report.severity,
            per_surface_actual_gpu_us: actual_map,
        })?;
        assert_eq!(level, PacingDegradeLevel::FullRate);
        assert_eq!(engine.meter_bridge.drain_for_ui_thread(4).len(), 1);
    }

    let audit = engine.run_compliance_audit();
    assert!(audit.all_passed);
    assert!(audit.failed_invariants().is_empty());
    let summary_text = audit.format_summary_zh();
    assert!(summary_text.contains("架构合规审计结论：全部通过"));
    assert!(summary_text.contains("音频与界面核心严格隔离"));
    assert!(summary_text.contains("无锁电平桥容量有界"));
    Ok(())
}

#[test]
fn adaptive_120hz_engine_and_enum_metadata_coverage() -> Result<(), FramePacingBudgetError> {
    let mut engine = FramePacingEngine::new(
        DisplayVSyncProfile::adaptive_120hz(2),
        AudioThreadIsolationSpec::studio_realtime_default(),
        BudgetAllocationPolicy::studio_default(),
        PacingGovernorConfig::studio_default(),
        64,
    )?;
    assert_eq!(engine.display_profile.display_id, 2);
    assert_eq!(
        engine.audio_guard.spec.mode,
        AudioIsolationMode::StrictZeroPreemption
    );
    assert_eq!(engine.governor.current_level, PacingDegradeLevel::FullRate);
    engine
        .allocator
        .register_surface(sample_surface(21, 2, PluginUiTier::MeterOnly, 600, true))?;
    assert_eq!(engine.allocator.surface_count(), 1);
    let plan = engine.plan_next_frame(1, 8_333)?;
    assert!(plan.total_granted_gpu_us <= plan.net_plugin_gpu_pool_us);

    assert_eq!(PacingDegradeLevel::FullRate.label_zh(), "全帧率步调");
    assert_eq!(PacingDegradeLevel::HalfRate.label_zh(), "半帧率步调");
    assert_eq!(
        PacingDegradeLevel::QuarterRate.label_zh(),
        "四分之一帧率步调"
    );
    assert_eq!(
        PacingDegradeLevel::MeterThrottle.label_zh(),
        "仅关键电平节流"
    );
    assert_eq!(
        PacingDegradeLevel::SuspendedStatic.label_zh(),
        "静态冻结挂起"
    );
    assert!(
        GpuSubmissionClass::DeferredReadback.pcie_contention_weight_permille()
            > GpuSubmissionClass::UiCompositorPass.pcie_contention_weight_permille()
    );
    Ok(())
}
