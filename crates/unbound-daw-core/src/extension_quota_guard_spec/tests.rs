use super::{
    CallbackCycleSample, DEFAULT_INITIAL_COOLDOWN_CYCLES, DEFAULT_MAX_COOLDOWN_CYCLES,
    DEFAULT_MAX_HANDLES, DEFAULT_MAX_MEMORY_BYTES, DEFAULT_MAX_RATIO_BPS,
    DEFAULT_MAX_SINGLE_ALLOC_BYTES, DEFAULT_RECOVERY_PROBE_CYCLES,
    DEFAULT_SMOOTH_BYPASS_RAMP_FRAMES, DEFAULT_WARNING_RATIO_BPS, ExtensionQuotaGuard,
    FULL_RATIO_BPS, FULL_WET_GAIN_PERMILLE, MAX_EXTENSION_ID_LEN, QuotaGuardError, QuotaGuardState,
    QuotaPolicy, compute_backoff_cooldown, compute_cycle_ratio_bps, compute_snapshot_fingerprint,
};

fn build_guard(id: &str, policy: QuotaPolicy) -> Result<ExtensionQuotaGuard, String> {
    ExtensionQuotaGuard::new(id, policy).map_err(|err| err.to_string())
}

#[test]
fn policy_validation_rejects_invalid_bounds() {
    let mut bad_ratio = QuotaPolicy::default();
    bad_ratio.warning_ratio_bps = DEFAULT_MAX_RATIO_BPS + 1;
    assert_eq!(
        bad_ratio.validate(),
        Err(QuotaGuardError::InvalidRatioBounds)
    );

    let mut ratio_over_full = QuotaPolicy::default();
    ratio_over_full.max_ratio_bps = FULL_RATIO_BPS + 1;
    assert_eq!(
        ratio_over_full.validate(),
        Err(QuotaGuardError::InvalidRatioBounds)
    );

    let mut bad_backoff = QuotaPolicy::default();
    bad_backoff.max_cooldown_cycles = bad_backoff.initial_cooldown_cycles - 1;
    assert_eq!(
        bad_backoff.validate(),
        Err(QuotaGuardError::InvalidBackoffConfig)
    );

    let mut bad_memory = QuotaPolicy::default();
    bad_memory.max_single_alloc_bytes = DEFAULT_MAX_MEMORY_BYTES + 1;
    assert_eq!(
        bad_memory.validate(),
        Err(QuotaGuardError::InvalidMemoryConfig)
    );

    let mut bad_handles = QuotaPolicy::default();
    bad_handles.max_handles = 0;
    assert_eq!(
        bad_handles.validate(),
        Err(QuotaGuardError::InvalidHandleLimit)
    );
}

#[test]
fn extension_id_validation_works() {
    let err_empty = ExtensionQuotaGuard::new("   ", QuotaPolicy::default());
    assert!(matches!(err_empty, Err(QuotaGuardError::EmptyExtensionId)));

    let long_id = "x".repeat(MAX_EXTENSION_ID_LEN + 1);
    let err_long = ExtensionQuotaGuard::new(long_id, QuotaPolicy::default());
    assert!(matches!(err_long, Err(QuotaGuardError::ExtensionIdTooLong)));
}

#[test]
fn error_messages_are_pure_simplified_chinese() {
    let errors = [
        QuotaGuardError::EmptyExtensionId,
        QuotaGuardError::ExtensionIdTooLong,
        QuotaGuardError::InvalidRatioBounds,
        QuotaGuardError::InvalidBackoffConfig,
        QuotaGuardError::InvalidMemoryConfig,
        QuotaGuardError::InvalidHandleLimit,
        QuotaGuardError::InvalidCallbackPeriod,
        QuotaGuardError::InvalidAllocationSize,
        QuotaGuardError::DuplicateAllocationId,
        QuotaGuardError::UnknownAllocationId,
        QuotaGuardError::SingleAllocationExceeded,
        QuotaGuardError::TotalMemoryExceeded,
        QuotaGuardError::DuplicateHandleId,
        QuotaGuardError::UnknownHandleId,
        QuotaGuardError::HandleLimitExceeded,
        QuotaGuardError::GuardBypassed,
        QuotaGuardError::GuardFaultIsolated,
        QuotaGuardError::AllocationOverflow,
    ];
    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn callback_ratio_calculation_and_zero_period_guard() -> Result<(), String> {
    assert_eq!(
        compute_cycle_ratio_bps(500_000, 1_000_000).map_err(|e| e.to_string())?,
        5_000
    );
    assert_eq!(
        compute_cycle_ratio_bps(1_250_000, 1_000_000).map_err(|e| e.to_string())?,
        12_500
    );
    assert_eq!(
        compute_cycle_ratio_bps(100, 0),
        Err(QuotaGuardError::InvalidCallbackPeriod)
    );
    Ok(())
}

#[test]
fn consecutive_over_budget_triggers_safe_bypass_and_exponential_backoff() -> Result<(), String> {
    let mut policy = QuotaPolicy::default();
    policy.consecutive_over_budget_limit = 2;
    policy.max_bypass_rounds_before_isolate = 3;
    policy.initial_cooldown_cycles = DEFAULT_INITIAL_COOLDOWN_CYCLES;
    policy.max_cooldown_cycles = DEFAULT_MAX_COOLDOWN_CYCLES;
    policy.recovery_probe_cycles = DEFAULT_RECOVERY_PROBE_CYCLES;

    let mut guard = build_guard("ext.eq.master", policy)?;
    assert_eq!(guard.extension_id(), "ext.eq.master");
    assert_eq!(guard.policy().warning_ratio_bps, DEFAULT_WARNING_RATIO_BPS);
    assert!(guard.can_execute_callback());

    let warning_out = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 750_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    assert!(warning_out.warning);
    assert!(!warning_out.over_budget);
    assert_eq!(warning_out.state, QuotaGuardState::Warning);

    let first_over = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 900_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    assert!(first_over.over_budget);
    assert_eq!(first_over.state, QuotaGuardState::Warning);

    let second_over = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 950_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(second_over.state, QuotaGuardState::SafeBypass);
    assert_eq!(second_over.backoff_round, 1);
    assert_eq!(second_over.cooldown_remaining, 4);
    assert_eq!(second_over.smooth_bypass_gain_permille, 0);
    assert!(!guard.can_execute_callback());

    assert_eq!(
        guard.record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 100_000,
            period_ns: 1_000_000,
        }),
        Err(QuotaGuardError::GuardBypassed)
    );

    assert_eq!(guard.step_cooldown_cycle(), QuotaGuardState::SafeBypass);
    assert_eq!(guard.step_cooldown_cycle(), QuotaGuardState::SafeBypass);
    assert_eq!(guard.step_cooldown_cycle(), QuotaGuardState::SafeBypass);
    assert_eq!(guard.step_cooldown_cycle(), QuotaGuardState::Warning);
    assert!(guard.can_execute_callback());

    let ramp_half = guard.advance_recovery_ramp(DEFAULT_SMOOTH_BYPASS_RAMP_FRAMES / 2);
    assert_eq!(ramp_half, FULL_WET_GAIN_PERMILLE / 2);
    let ramp_full = guard.advance_recovery_ramp(DEFAULT_SMOOTH_BYPASS_RAMP_FRAMES);
    assert_eq!(ramp_full, FULL_WET_GAIN_PERMILLE);

    let _ = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 920_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    let second_bypass = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 930_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(second_bypass.state, QuotaGuardState::SafeBypass);
    assert_eq!(second_bypass.backoff_round, 2);
    assert_eq!(second_bypass.cooldown_remaining, 8);
    assert_eq!(compute_backoff_cooldown(&policy, 10), 64);

    for _ in 0..8 {
        let _ = guard.step_cooldown_cycle();
    }
    let _ = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 940_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    let isolated = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 960_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(isolated.state, QuotaGuardState::FaultIsolated);
    assert_eq!(
        guard.record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 100_000,
            period_ns: 1_000_000,
        }),
        Err(QuotaGuardError::GuardFaultIsolated)
    );
    assert_eq!(guard.advance_recovery_ramp(16), 0);

    let reset_snap = guard.manual_reset();
    assert_eq!(reset_snap.state, QuotaGuardState::Active);
    assert_eq!(reset_snap.backoff_round, 0);
    assert_eq!(reset_snap.cooldown_remaining, 0);
    assert_eq!(reset_snap.isolate_count, 1);
    assert_eq!(reset_snap.bypass_enter_count, 2);
    assert_eq!(
        reset_snap.smooth_bypass_gain_permille,
        FULL_WET_GAIN_PERMILLE
    );
    Ok(())
}

#[test]
fn healthy_probe_cycles_restore_active_state() -> Result<(), String> {
    let mut policy = QuotaPolicy::default();
    policy.consecutive_over_budget_limit = 1;
    policy.initial_cooldown_cycles = 1;
    policy.recovery_probe_cycles = 2;

    let mut guard = build_guard("ext.comp", policy)?;
    let _ = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 950_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(guard.state(), QuotaGuardState::SafeBypass);
    assert_eq!(guard.step_cooldown_cycle(), QuotaGuardState::Warning);

    let first_ok = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 200_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(first_ok.state, QuotaGuardState::Warning);

    let second_ok = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 200_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(second_ok.state, QuotaGuardState::Active);
    assert_eq!(second_ok.backoff_round, 0);
    Ok(())
}

#[test]
fn memory_and_handle_quotas_are_enforced_deterministically() -> Result<(), String> {
    let mut policy = QuotaPolicy::default();
    policy.max_single_alloc_bytes = 1_024;
    policy.max_memory_bytes = 1_536;
    policy.max_handles = 2;

    let mut guard = build_guard("ext.reverb", policy)?;
    assert_eq!(
        guard.allocate_memory(1, 0),
        Err(QuotaGuardError::InvalidAllocationSize)
    );
    assert_eq!(
        guard.allocate_memory(1, 2_048),
        Err(QuotaGuardError::SingleAllocationExceeded)
    );

    let s1 = guard
        .allocate_memory(20, 1_024)
        .map_err(|e| e.to_string())?;
    assert_eq!(s1.used_memory_bytes, 1_024);
    assert_eq!(s1.peak_memory_bytes, 1_024);
    let rec = match guard.allocation_record(20) {
        Some(value) => value,
        None => return Err("missing allocation record".to_string()),
    };
    assert_eq!(rec.bytes, 1_024);
    assert_eq!(rec.sequence, 1);

    assert_eq!(
        guard.allocate_memory(20, 128),
        Err(QuotaGuardError::DuplicateAllocationId)
    );
    assert_eq!(
        guard.allocate_memory(10, 600),
        Err(QuotaGuardError::TotalMemoryExceeded)
    );
    let s2 = guard.allocate_memory(10, 512).map_err(|e| e.to_string())?;
    assert_eq!(s2.active_allocation_ids, vec![10, 20]);
    assert_eq!(s2.used_memory_bytes, 1_536);

    assert_eq!(
        guard.release_memory(999),
        Err(QuotaGuardError::UnknownAllocationId)
    );
    let freed = guard.release_memory(20).map_err(|e| e.to_string())?;
    assert_eq!(freed, 1_024);
    assert_eq!(guard.snapshot().used_memory_bytes, 512);

    let h1 = guard.acquire_handle(5).map_err(|e| e.to_string())?;
    assert_eq!(h1.active_handles, 1);
    assert_eq!(
        guard.acquire_handle(5),
        Err(QuotaGuardError::DuplicateHandleId)
    );
    let h2 = guard.acquire_handle(2).map_err(|e| e.to_string())?;
    assert_eq!(h2.active_handle_ids, vec![2, 5]);
    assert_eq!(h2.peak_handles, 2);
    assert_eq!(
        guard.acquire_handle(8),
        Err(QuotaGuardError::HandleLimitExceeded)
    );
    assert_eq!(
        guard.release_handle(999),
        Err(QuotaGuardError::UnknownHandleId)
    );
    let h3 = guard.release_handle(2).map_err(|e| e.to_string())?;
    assert_eq!(h3.active_handles, 1);
    assert_eq!(h3.rejected_memory_requests, 4);
    assert_eq!(h3.rejected_handle_requests, 2);
    Ok(())
}

#[test]
fn audit_snapshot_and_fingerprint_are_deterministic() -> Result<(), String> {
    let mut g1 = build_guard("ext.delay", QuotaPolicy::default())?;
    let mut g2 = build_guard("ext.delay", QuotaPolicy::default())?;

    let _ = g1.allocate_memory(30, 2_048).map_err(|e| e.to_string())?;
    let _ = g1.allocate_memory(10, 4_096).map_err(|e| e.to_string())?;
    let _ = g1.acquire_handle(7).map_err(|e| e.to_string())?;
    let _ = g1.acquire_handle(3).map_err(|e| e.to_string())?;

    let _ = g2.allocate_memory(10, 4_096).map_err(|e| e.to_string())?;
    let _ = g2.allocate_memory(30, 2_048).map_err(|e| e.to_string())?;
    let _ = g2.acquire_handle(3).map_err(|e| e.to_string())?;
    let _ = g2.acquire_handle(7).map_err(|e| e.to_string())?;

    let snap1 = g1.snapshot();
    let snap2 = g2.snapshot();
    assert_eq!(snap1, snap2);
    assert_eq!(
        snap1.fingerprint_fnv1a64,
        compute_snapshot_fingerprint(&snap1)
    );
    assert_eq!(snap1.to_canonical_text(), snap2.to_canonical_text());
    assert!(snap1.to_canonical_text().contains("state=正常运行"));
    assert_eq!(snap1.max_memory_bytes, DEFAULT_MAX_MEMORY_BYTES);
    assert_eq!(snap1.max_handles, DEFAULT_MAX_HANDLES);
    assert_eq!(
        g1.policy().max_single_alloc_bytes,
        DEFAULT_MAX_SINGLE_ALLOC_BYTES
    );
    Ok(())
}

#[test]
fn bypass_and_isolate_reject_new_memory_and_handle_requests() -> Result<(), String> {
    let mut policy = QuotaPolicy::default();
    policy.consecutive_over_budget_limit = 1;
    policy.max_bypass_rounds_before_isolate = 2;
    policy.initial_cooldown_cycles = 1;

    let mut guard = build_guard("ext.limiter", policy)?;
    let _ = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 950_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(guard.state(), QuotaGuardState::SafeBypass);
    assert_eq!(
        guard.allocate_memory(1, 64),
        Err(QuotaGuardError::GuardBypassed)
    );
    assert_eq!(guard.acquire_handle(1), Err(QuotaGuardError::GuardBypassed));

    assert_eq!(guard.step_cooldown_cycle(), QuotaGuardState::Warning);
    let _ = guard
        .record_callback_cycle(CallbackCycleSample {
            elapsed_ns: 950_000,
            period_ns: 1_000_000,
        })
        .map_err(|e| e.to_string())?;
    assert_eq!(guard.state(), QuotaGuardState::FaultIsolated);
    assert_eq!(
        guard.allocate_memory(2, 64),
        Err(QuotaGuardError::GuardFaultIsolated)
    );
    assert_eq!(
        guard.acquire_handle(2),
        Err(QuotaGuardError::GuardFaultIsolated)
    );
    Ok(())
}
