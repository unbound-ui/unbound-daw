use super::*;

#[test]
fn policy_validation_rejects_invalid_configs() {
    let mut bad_threshold = default_policy();
    bad_threshold.max_faults_before_bypass = 0;
    assert_eq!(
        bad_threshold.validate(),
        Err(CrashGuardError::InvalidPolicyThreshold)
    );

    let mut reversed = default_policy();
    reversed.max_faults_before_bypass = 4;
    reversed.max_faults_before_isolate = 2;
    assert_eq!(
        reversed.validate(),
        Err(CrashGuardError::InvalidPolicyThreshold)
    );

    let mut bad_window = default_policy();
    bad_window.fault_window_blocks = 0;
    assert_eq!(
        bad_window.validate(),
        Err(CrashGuardError::InvalidWindowConfig)
    );

    let mut bad_fade = default_policy();
    bad_fade.fade_out_frames = 100_000;
    assert_eq!(bad_fade.validate(), Err(CrashGuardError::InvalidFadeFrames));

    let mut bad_budget = default_policy();
    bad_budget.max_block_budget_us = 0;
    assert_eq!(bad_budget.validate(), Err(CrashGuardError::InvalidBudget));

    assert!(strict_live_policy().validate().is_ok());
    assert!(offline_render_policy().validate().is_ok());
}

#[test]
fn error_messages_are_simplified_chinese_without_ascii_letters() {
    let all_errors = [
        CrashGuardError::InvalidPolicyThreshold,
        CrashGuardError::InvalidWindowConfig,
        CrashGuardError::InvalidFadeFrames,
        CrashGuardError::InvalidBudget,
        CrashGuardError::EmptyPluginId,
        CrashGuardError::DuplicatePluginId,
        CrashGuardError::BufferLengthMismatch,
        CrashGuardError::AlreadyIsolated,
        CrashGuardError::AutoRecoveryExhausted,
        CrashGuardError::CooldownNotElapsed,
        CrashGuardError::InvalidStateTransition,
    ];
    for err in all_errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(!text.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn sanitize_sample_cleans_nan_inf_and_denormals() {
    let (v_nan, nf_nan, dn_nan) = sanitize_sample(f32::NAN);
    assert_eq!(v_nan, 0.0);
    assert!(nf_nan);
    assert!(!dn_nan);

    let (v_inf, nf_inf, dn_inf) = sanitize_sample(f32::INFINITY);
    assert_eq!(v_inf, 0.0);
    assert!(nf_inf);
    assert!(!dn_inf);

    let (v_dn, nf_dn, dn_dn) = sanitize_sample(1.0e-42_f32);
    assert_eq!(v_dn, 0.0);
    assert!(!nf_dn);
    assert!(dn_dn);

    let (v_ok, nf_ok, dn_ok) = sanitize_sample(0.5_f32);
    assert_eq!(v_ok, 0.5_f32);
    assert!(!nf_ok);
    assert!(!dn_ok);
}

#[test]
fn guard_escalates_from_healthy_to_degraded_muted_and_isolated() {
    let mut guard = match PluginCrashGuard::new("eq-pro", default_policy()) {
        Ok(g) => g,
        Err(_) => return,
    };
    assert_eq!(guard.state(), SandboxHealthState::Healthy);

    let t1 = guard.record_fault(FaultEvent {
        block_index: 10,
        kind: SandboxFaultKind::NonFiniteOutput,
        detail_count: 1,
        elapsed_us: 100,
    });
    assert!(t1.is_ok());
    assert_eq!(guard.state(), SandboxHealthState::Degraded);

    let t2 = guard.record_fault(FaultEvent {
        block_index: 12,
        kind: SandboxFaultKind::NonFiniteOutput,
        detail_count: 2,
        elapsed_us: 120,
    });
    assert!(t2.is_ok());
    assert_eq!(guard.state(), SandboxHealthState::MutedFallback);
    assert!(!guard.state().allows_plugin_audio());

    for block in [13, 14, 15] {
        let res = guard.record_fault(FaultEvent {
            block_index: block,
            kind: SandboxFaultKind::BudgetOverrun,
            detail_count: 0,
            elapsed_us: 5_000,
        });
        assert!(res.is_ok());
    }
    assert_eq!(guard.state(), SandboxHealthState::FaultIsolated);
    assert_eq!(guard.total_faults(), 5);
    assert_eq!(guard.fault_count_of(SandboxFaultKind::NonFiniteOutput), 2);
    assert_eq!(guard.fault_count_of(SandboxFaultKind::BudgetOverrun), 3);
}

#[test]
fn auto_recovery_respects_cooldown_probe_and_limit() {
    let policy = CrashGuardPolicy {
        max_faults_before_bypass: 1,
        max_faults_before_isolate: 4,
        fault_window_blocks: 32,
        cooldown_blocks: 3,
        recovery_probe_blocks: 2,
        max_auto_recoveries: 1,
        fallback_mode: FallbackMode::DryBypass,
        fade_out_frames: 16,
        fade_in_frames: 16,
        max_denormal_samples_per_block: 8,
        max_block_budget_us: 1_000,
    };
    let mut guard = match PluginCrashGuard::new("comp-v2", policy) {
        Ok(g) => g,
        Err(_) => return,
    };

    let _ = guard.record_fault(FaultEvent {
        block_index: 1,
        kind: SandboxFaultKind::BudgetOverrun,
        detail_count: 0,
        elapsed_us: 1_500,
    });
    assert_eq!(guard.state(), SandboxHealthState::SafeBypass);
    assert_eq!(
        guard.request_auto_recovery(2),
        Err(CrashGuardError::CooldownNotElapsed)
    );

    assert!(guard.record_clean_block(2).is_none());
    assert!(guard.record_clean_block(3).is_none());
    assert!(guard.record_clean_block(4).is_none());
    assert_eq!(guard.cooldown_remaining(), 0);

    let recover = guard.request_auto_recovery(5);
    assert!(recover.is_ok());
    assert_eq!(guard.state(), SandboxHealthState::Recovering);
    assert_eq!(guard.auto_recovery_attempts(), 1);

    assert!(guard.record_clean_block(6).is_none());
    let done = guard.record_clean_block(7);
    assert!(done.is_some());
    assert_eq!(guard.state(), SandboxHealthState::Healthy);

    let _ = guard.record_fault(FaultEvent {
        block_index: 50,
        kind: SandboxFaultKind::BudgetOverrun,
        detail_count: 0,
        elapsed_us: 1_500,
    });
    for b in 51..=53 {
        let _ = guard.record_clean_block(b);
    }
    assert_eq!(
        guard.request_auto_recovery(54),
        Err(CrashGuardError::AutoRecoveryExhausted)
    );

    let reset = guard.force_manual_reset(60);
    assert_eq!(reset.to, SandboxHealthState::Healthy);
    assert_eq!(guard.auto_recovery_attempts(), 0);
}

#[test]
fn sanitize_and_apply_fallback_handles_buffers_and_mismatch() {
    let mut policy = default_policy();
    policy.max_faults_before_bypass = 1;
    policy.fallback_mode = FallbackMode::HardMute;

    let mut guard = match PluginCrashGuard::new("limiter-fx", policy) {
        Ok(g) => g,
        Err(_) => return,
    };

    let dry = [0.2_f32, 0.4_f32, -0.3_f32, 0.1_f32];
    let mut short_wet = [0.0_f32; 2];
    assert_eq!(
        guard.sanitize_and_apply_fallback(&dry, &mut short_wet, 1, 50),
        Err(CrashGuardError::BufferLengthMismatch)
    );

    let mut wet = [0.2_f32, f32::NAN, 0.5_f32, -0.1_f32];
    let report = match guard.sanitize_and_apply_fallback(&dry, &mut wet, 2, 100) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.non_finite_replaced, 1);
    assert_eq!(
        report.triggered_fault,
        Some(SandboxFaultKind::NonFiniteOutput)
    );
    assert_eq!(report.fallback_applied, Some(FallbackMode::HardMute));
    assert_eq!(wet, [0.0_f32; 4]);
    assert_eq!(guard.state(), SandboxHealthState::MutedFallback);
}

#[test]
fn registry_tracks_and_resets_multiple_plugins() {
    let mut registry = SandboxCrashGuardRegistry::new();
    assert!(registry.is_empty());
    assert_eq!(
        registry.register("   ", default_policy()),
        Err(CrashGuardError::EmptyPluginId)
    );
    assert!(registry.register("plugin-a", strict_live_policy()).is_ok());
    assert_eq!(
        registry.register("plugin-a", default_policy()),
        Err(CrashGuardError::DuplicatePluginId)
    );
    assert!(registry.register("plugin-b", default_policy()).is_ok());
    assert_eq!(registry.len(), 2);

    if let Some(guard_a) = registry.get_mut("plugin-a") {
        let _ = guard_a.record_fault(FaultEvent {
            block_index: 1,
            kind: SandboxFaultKind::PanicTrap,
            detail_count: 1,
            elapsed_us: 100,
        });
        let _ = guard_a.record_fault(FaultEvent {
            block_index: 2,
            kind: SandboxFaultKind::PanicTrap,
            detail_count: 1,
            elapsed_us: 100,
        });
    }

    assert_eq!(registry.isolated_plugins(), vec!["plugin-a".to_string()]);
    assert_eq!(registry.snapshots().len(), 2);
    assert_eq!(registry.reset_all(100), 2);
    assert!(registry.isolated_plugins().is_empty());
    assert!(registry.remove("plugin-b").is_some());
    assert_eq!(registry.len(), 1);
}
