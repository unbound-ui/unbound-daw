use super::*;

fn sample(seq: u64, elapsed_us: u64) -> BlockUsageSample {
    BlockUsageSample {
        block_seq: seq,
        elapsed_us,
        sample_rate_hz: 48_000,
        block_frames: 128,
        heap_alloc_bytes: 0,
        param_events: 4,
        non_finite_outputs: 0,
    }
}

#[test]
fn tier_default_policies_are_valid() {
    for tier in [
        QuotaTier::Lightweight,
        QuotaTier::Standard,
        QuotaTier::HeavyDsp,
        QuotaTier::OfflineOnly,
    ] {
        let policy = default_policy_for_tier(tier);
        assert_eq!(policy.tier, tier);
        assert!(policy.validate().is_ok());
    }
}

#[test]
fn policy_and_id_validation_emit_chinese_errors() {
    let mut policy = default_policy_for_tier(QuotaTier::Standard);
    policy.warning_ratio_bps = 12_000;
    policy.trip_ratio_bps = 10_000;
    let err = policy.validate().err();
    assert_eq!(err, Some(QuotaBreakerError::InvalidThresholdOrder));
    if let Some(e) = err {
        let text = e.to_string();
        assert!(!text.is_empty());
        assert!(!text.chars().any(|c| c.is_ascii_alphabetic()));
    }

    let empty = PluginCpuQuotaBreaker::new("   ", default_policy_for_tier(QuotaTier::Standard));
    assert_eq!(empty.err(), Some(QuotaBreakerError::EmptyPluginId));
}

#[test]
fn warning_open_half_open_and_recovery_lifecycle() {
    let mut policy = default_policy_for_tier(QuotaTier::Standard);
    policy.budget_us_per_block = 1_000;
    policy.warning_ratio_bps = 7_500;
    policy.trip_ratio_bps = 10_000;
    policy.hard_abort_ratio_bps = 18_000;
    policy.max_consecutive_overruns = 2;
    policy.cooldown_blocks = 2;
    policy.probe_success_required = 2;
    policy.max_open_trips_before_isolate = 3;

    let mut breaker = match PluginCpuQuotaBreaker::new("eq-pro", policy) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let d1 = breaker.observe_block(sample(1, 800));
    assert!(matches!(
        d1,
        Ok(BreakerDecision {
            state: BreakerState::Warning,
            action: BreakerAction::WarnAndAllow,
            ..
        })
    ));

    let d2 = breaker.observe_block(sample(2, 1_100));
    assert!(matches!(
        d2,
        Ok(BreakerDecision {
            state: BreakerState::Warning,
            ..
        })
    ));

    let d3 = breaker.observe_block(sample(3, 1_150));
    assert!(matches!(
        d3,
        Ok(BreakerDecision {
            state: BreakerState::Open,
            action: BreakerAction::SafeBypass,
            trip_reason: TripReason::ConsecutiveCpuOverrun,
            ..
        })
    ));

    let d4 = breaker.observe_block(sample(4, 200));
    assert!(matches!(
        d4,
        Ok(BreakerDecision {
            state: BreakerState::Open,
            action: BreakerAction::SafeBypass,
            ..
        })
    ));

    let d5 = breaker.observe_block(sample(5, 200));
    assert!(matches!(
        d5,
        Ok(BreakerDecision {
            state: BreakerState::HalfOpen,
            action: BreakerAction::ProbeAllow,
            ..
        })
    ));

    let d6 = breaker.observe_block(sample(6, 300));
    assert!(matches!(
        d6,
        Ok(BreakerDecision {
            state: BreakerState::HalfOpen,
            action: BreakerAction::ProbeAllow,
            ..
        })
    ));

    let d7 = breaker.observe_block(sample(7, 300));
    assert!(matches!(
        d7,
        Ok(BreakerDecision {
            state: BreakerState::Closed,
            action: BreakerAction::Allow,
            trip_reason: TripReason::None,
            ..
        })
    ));

    assert!(breaker.audit_log().len() >= 4);
}

#[test]
fn immediate_faults_trip_and_probe_failure_isolates() {
    let mut policy = default_policy_for_tier(QuotaTier::Lightweight);
    policy.budget_us_per_block = 500;
    policy.cooldown_blocks = 1;
    policy.max_open_trips_before_isolate = 3;

    let mut breaker = match PluginCpuQuotaBreaker::new("comp-rt", policy) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut alloc_sample = sample(1, 200);
    alloc_sample.heap_alloc_bytes = 64;
    let d1 = breaker.observe_block(alloc_sample);
    assert!(matches!(
        d1,
        Ok(BreakerDecision {
            state: BreakerState::Open,
            trip_reason: TripReason::RealtimeHeapAllocation,
            ..
        })
    ));

    let d2 = breaker.observe_block(sample(2, 100));
    assert!(matches!(
        d2,
        Ok(BreakerDecision {
            state: BreakerState::HalfOpen,
            ..
        })
    ));

    let mut nan_sample = sample(3, 100);
    nan_sample.non_finite_outputs = 1;
    let d3 = breaker.observe_block(nan_sample);
    assert!(matches!(
        d3,
        Ok(BreakerDecision {
            state: BreakerState::Isolated,
            action: BreakerAction::IsolatePlugin,
            trip_reason: TripReason::NonFiniteOutputStorm,
            ..
        })
    ));

    breaker.manual_reset();
    assert_eq!(breaker.state(), BreakerState::Closed);
}

#[test]
fn non_monotonic_sequence_is_rejected() {
    let policy = default_policy_for_tier(QuotaTier::Standard);
    let mut breaker = match PluginCpuQuotaBreaker::new("reverb-hall", policy) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(breaker.observe_block(sample(10, 200)).is_ok());
    assert_eq!(
        breaker.observe_block(sample(10, 200)).err(),
        Some(QuotaBreakerError::NonMonotonicBlockSequence)
    );
    assert_eq!(
        breaker.observe_block(sample(9, 200)).err(),
        Some(QuotaBreakerError::NonMonotonicBlockSequence)
    );
}

#[test]
fn deadline_and_usage_math_are_accurate() {
    let deadline = compute_block_deadline_us(48_000, 128);
    assert_eq!(deadline, Ok(2_666));
    let usage = compute_usage_bps(600, 1_200);
    assert_eq!(usage, Ok(5_000));
    assert_eq!(
        compute_block_deadline_us(0, 128).err(),
        Some(QuotaBreakerError::InvalidSampleRate)
    );
    assert_eq!(
        compute_usage_bps(100, 0).err(),
        Some(QuotaBreakerError::InvalidBudgetUs)
    );
}

#[test]
fn cluster_registry_tracks_budget_and_shed_order() {
    let mut registry = match BreakerClusterRegistry::new(1_000) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let mut p_low = default_policy_for_tier(QuotaTier::Lightweight);
    p_low.budget_us_per_block = 500;
    let mut p_high = default_policy_for_tier(QuotaTier::Standard);
    p_high.budget_us_per_block = 1_000;

    assert!(registry.register("alpha", p_low).is_ok());
    assert!(registry.register("beta", p_high).is_ok());
    assert_eq!(
        registry.register("alpha", p_low).err(),
        Some(QuotaBreakerError::DuplicatePluginId)
    );

    assert!(registry.record_block("alpha", sample(1, 300)).is_ok());
    assert!(registry.record_block("beta", sample(1, 850)).is_ok());

    let summary = registry.cluster_summary();
    assert_eq!(summary.total_plugins, 2);
    assert_eq!(summary.closed_count, 1);
    assert_eq!(summary.warning_count, 1);
    assert!(summary.over_cluster_budget);

    let candidates = registry.shed_candidates();
    assert_eq!(candidates, vec!["beta".to_owned(), "alpha".to_owned()]);
}

#[test]
fn snapshot_canonical_encoding_and_fingerprint_are_deterministic() {
    let mut breaker = match PluginCpuQuotaBreaker::new(
        "limiter-master",
        default_policy_for_tier(QuotaTier::HeavyDsp),
    ) {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(breaker.observe_block(sample(1, 1_400)).is_ok());
    let snap = breaker.snapshot();
    let enc1 = encode_snapshot_canonical(&snap);
    let enc2 = encode_snapshot_canonical(&snap);
    assert_eq!(enc1, enc2);
    assert_eq!(
        compute_snapshot_fnv1a64(&snap),
        compute_snapshot_fnv1a64(&snap)
    );
    assert!(enc1.contains("正常运行"));
}
