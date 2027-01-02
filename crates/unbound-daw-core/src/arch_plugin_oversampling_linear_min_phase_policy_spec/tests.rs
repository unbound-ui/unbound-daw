use super::*;

fn sample_eq_profile() -> PluginOversamplingProfile {
    let mut supported_factors = BTreeSet::new();
    supported_factors.insert(OversamplingFactor::X1);
    supported_factors.insert(OversamplingFactor::X2);
    supported_factors.insert(OversamplingFactor::X4);
    supported_factors.insert(OversamplingFactor::X8);

    let mut supported_phases = BTreeSet::new();
    supported_phases.insert(PhaseMode::MinimumPhase);
    supported_phases.insert(PhaseMode::LinearPhase);
    supported_phases.insert(PhaseMode::Hybrid);

    PluginOversamplingProfile {
        plugin_id: "eq.pro".to_string(),
        plugin_name: "精密母带均衡器".to_string(),
        category: PluginCategory::Eq,
        supported_factors,
        supported_phases,
        default_factor: OversamplingFactor::X2,
        default_phase: PhaseMode::MinimumPhase,
        nonlinear_harmonic_risk: 0.35,
        supports_dual_path_transition: true,
        base_internal_latency_samples: 0,
    }
}

fn sample_saturator_profile() -> PluginOversamplingProfile {
    let mut supported_factors = BTreeSet::new();
    supported_factors.insert(OversamplingFactor::X1);
    supported_factors.insert(OversamplingFactor::X2);
    supported_factors.insert(OversamplingFactor::X4);
    supported_factors.insert(OversamplingFactor::X8);
    supported_factors.insert(OversamplingFactor::X16);

    let mut supported_phases = BTreeSet::new();
    supported_phases.insert(PhaseMode::MinimumPhase);
    supported_phases.insert(PhaseMode::Hybrid);

    PluginOversamplingProfile {
        plugin_id: "sat.tube".to_string(),
        plugin_name: "电子管饱和器".to_string(),
        category: PluginCategory::Saturator,
        supported_factors,
        supported_phases,
        default_factor: OversamplingFactor::X4,
        default_phase: PhaseMode::MinimumPhase,
        nonlinear_harmonic_risk: 0.85,
        supports_dual_path_transition: false,
        base_internal_latency_samples: 12,
    }
}

#[test]
fn test_oversampling_factor_conversion_and_validation() {
    assert_eq!(
        OversamplingFactor::from_multiplier(1),
        Ok(OversamplingFactor::X1)
    );
    assert_eq!(
        OversamplingFactor::from_multiplier(4),
        Ok(OversamplingFactor::X4)
    );
    assert_eq!(
        OversamplingFactor::from_multiplier(32),
        Ok(OversamplingFactor::X32)
    );
    assert_eq!(OversamplingFactor::X8.stages(), 3);
    assert_eq!(OversamplingFactor::X16.as_str(), "16x");
    let err = OversamplingFactor::from_multiplier(3);
    assert!(matches!(err, Err(e) if e.code == PolicyIssueCode::InvalidFactor));
}

#[test]
fn test_default_policy_spec_is_valid() {
    let spec = OversamplingPolicySpec::new_default(48_000, 128);
    assert!(spec.is_ok());
    if let Ok(policy) = spec {
        assert_eq!(policy.validate(), Ok(()));
        assert_eq!(policy.filter_specs.len(), 6 * 3 * 4);
        assert_eq!(policy.context_budgets.len(), 4);
        assert_eq!(policy.switching_policies.len(), 4);
        let summary = policy.export_snapshot_summary();
        assert!(summary.contains("48000Hz"));
    }
}

#[test]
fn test_filter_spec_validation_rejects_invalid_phase_and_pre_ringing() {
    let bad_min_phase = FilterSpec {
        factor: OversamplingFactor::X4,
        phase_mode: PhaseMode::MinimumPhase,
        quality: FilterQuality::Standard,
        tap_count: 65,
        stopband_attenuation_db: 96.0,
        passband_ripple_db: 0.01,
        transition_band_ratio: 0.12,
        group_delay_samples_at_base: 16,
        pre_ringing_samples_at_base: 4,
        cpu_cost_weight: 1.5,
        memory_bytes: 2048,
    };
    assert!(matches!(
        bad_min_phase.validate(),
        Err(e) if e.code == PolicyIssueCode::InvalidFilterSpec
    ));

    let bad_bypass = FilterSpec {
        factor: OversamplingFactor::X1,
        phase_mode: PhaseMode::LinearPhase,
        quality: FilterQuality::Draft,
        tap_count: 1,
        stopband_attenuation_db: 120.0,
        passband_ripple_db: 0.0,
        transition_band_ratio: 0.2,
        group_delay_samples_at_base: 8,
        pre_ringing_samples_at_base: 0,
        cpu_cost_weight: 0.0,
        memory_bytes: 0,
    };
    assert!(matches!(
        bad_bypass.validate(),
        Err(e) if e.code == PolicyIssueCode::InvalidFilterSpec
    ));
}

#[test]
fn test_recommend_for_live_tracking_avoids_linear_phase() {
    let mut spec = match OversamplingPolicySpec::new_default(48_000, 64) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert_eq!(spec.register_plugin(sample_eq_profile()), Ok(()));

    let rec = spec.recommend_for_context("eq.pro", OperatingContext::LiveTracking);
    assert!(rec.is_ok());
    if let Ok((factor, phase, quality)) = rec {
        assert_eq!(phase, PhaseMode::MinimumPhase);
        assert_eq!(quality, FilterQuality::Draft);
        assert!(factor.multiplier() <= 2);
    }
}

#[test]
fn test_recommend_for_mastering_prefers_linear_phase_for_eq() {
    let mut spec = match OversamplingPolicySpec::new_default(96_000, 256) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert_eq!(spec.register_plugin(sample_eq_profile()), Ok(()));

    let rec = spec.recommend_for_context("eq.pro", OperatingContext::Mastering);
    assert!(rec.is_ok());
    if let Ok((factor, phase, quality)) = rec {
        assert_eq!(phase, PhaseMode::LinearPhase);
        assert_eq!(quality, FilterQuality::Mastering);
        assert_eq!(factor, OversamplingFactor::X8);
    }
}

#[test]
fn test_evaluate_switch_degrades_linear_phase_in_live_tracking() {
    let mut spec = match OversamplingPolicySpec::new_default(48_000, 64) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert_eq!(spec.register_plugin(sample_eq_profile()), Ok(()));

    let req = SwitchRequest {
        plugin_id: "eq.pro".to_string(),
        context: OperatingContext::LiveTracking,
        trigger: SwitchTrigger::ManualUser,
        sample_rate_hz: 48_000,
        block_size_samples: 64,
        current_factor: OversamplingFactor::X1,
        current_phase: PhaseMode::MinimumPhase,
        current_quality: FilterQuality::Draft,
        target_factor: OversamplingFactor::X8,
        target_phase: PhaseMode::LinearPhase,
        target_quality: FilterQuality::Mastering,
    };

    let decision = spec.evaluate_switch(&req);
    assert!(decision.is_ok());
    if let Ok(d) = decision {
        assert!(d.approved);
        assert!(d.degraded);
        assert_eq!(d.effective_phase, PhaseMode::MinimumPhase);
        assert!(d.effective_factor.multiplier() <= 2);
        assert!(d.compensation_plan.click_free);
        assert_eq!(spec.audit_history.len(), 1);
    }
}

#[test]
fn test_evaluate_switch_forbids_automation_in_mixing() {
    let mut spec = match OversamplingPolicySpec::new_default(48_000, 128) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert_eq!(spec.register_plugin(sample_saturator_profile()), Ok(()));

    let req = SwitchRequest {
        plugin_id: "sat.tube".to_string(),
        context: OperatingContext::Mixing,
        trigger: SwitchTrigger::AutomationLane,
        sample_rate_hz: 48_000,
        block_size_samples: 128,
        current_factor: OversamplingFactor::X2,
        current_phase: PhaseMode::MinimumPhase,
        current_quality: FilterQuality::Standard,
        target_factor: OversamplingFactor::X4,
        target_phase: PhaseMode::Hybrid,
        target_quality: FilterQuality::Standard,
    };

    let err = spec.evaluate_switch(&req);
    assert!(matches!(err, Err(e) if e.code == PolicyIssueCode::AutomationSwitchForbidden));
}

#[test]
fn test_evaluate_switch_falls_back_from_dual_path_to_crossfade() {
    let mut spec = match OversamplingPolicySpec::new_default(48_000, 128) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert_eq!(spec.register_plugin(sample_saturator_profile()), Ok(()));

    let req = SwitchRequest {
        plugin_id: "sat.tube".to_string(),
        context: OperatingContext::Mixing,
        trigger: SwitchTrigger::PresetRecall,
        sample_rate_hz: 48_000,
        block_size_samples: 128,
        current_factor: OversamplingFactor::X2,
        current_phase: PhaseMode::MinimumPhase,
        current_quality: FilterQuality::Standard,
        target_factor: OversamplingFactor::X4,
        target_phase: PhaseMode::Hybrid,
        target_quality: FilterQuality::Standard,
    };

    let decision = spec.evaluate_switch(&req);
    assert!(decision.is_ok());
    if let Ok(d) = decision {
        assert!(d.approved);
        assert_eq!(d.compensation_plan.strategy, TransitionStrategy::Crossfade);
        assert!(d.compensation_plan.pdc_update_required);
        assert!(d.warnings.iter().any(|w| w.contains("交叉淡化")));
    }
}

#[test]
fn test_chain_latency_and_parallel_alignment() {
    let mut spec = match OversamplingPolicySpec::new_default(48_000, 128) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert_eq!(spec.register_plugin(sample_eq_profile()), Ok(()));
    assert_eq!(spec.register_plugin(sample_saturator_profile()), Ok(()));

    let slots = vec![
        (
            0,
            "eq.pro".to_string(),
            false,
            OversamplingFactor::X4,
            PhaseMode::LinearPhase,
            FilterQuality::Standard,
        ),
        (
            1,
            "sat.tube".to_string(),
            false,
            OversamplingFactor::X2,
            PhaseMode::MinimumPhase,
            FilterQuality::Standard,
        ),
        (
            2,
            "eq.pro".to_string(),
            true,
            OversamplingFactor::X8,
            PhaseMode::LinearPhase,
            FilterQuality::Ultra,
        ),
    ];

    let summary = spec.compute_chain_latency("track.vocal", &slots, OperatingContext::Mixing);
    assert!(summary.is_ok());
    if let Ok(s) = summary {
        assert_eq!(s.entries.len(), 3);
        assert_eq!(s.entries[2].total_latency_samples, 0);
        assert!(s.total_chain_latency_samples > 0);
        assert!(s.within_budget);
    }

    let mut branches = BTreeMap::new();
    branches.insert("dry".to_string(), 0);
    branches.insert("wet_a".to_string(), 64);
    branches.insert("wet_b".to_string(), 192);
    let delays = spec.compute_parallel_alignment_delays(&branches);
    assert_eq!(delays.get("dry"), Some(&192));
    assert_eq!(delays.get("wet_a"), Some(&128));
    assert_eq!(delays.get("wet_b"), Some(&0));
}

#[test]
fn test_pdc_limit_exceeded_rejected() {
    let mut spec = match OversamplingPolicySpec::new_default(48_000, 128) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    spec.global_pdc_limit_samples = 16;
    assert_eq!(spec.register_plugin(sample_eq_profile()), Ok(()));

    let req = SwitchRequest {
        plugin_id: "eq.pro".to_string(),
        context: OperatingContext::Mastering,
        trigger: SwitchTrigger::ManualUser,
        sample_rate_hz: 48_000,
        block_size_samples: 128,
        current_factor: OversamplingFactor::X1,
        current_phase: PhaseMode::MinimumPhase,
        current_quality: FilterQuality::Draft,
        target_factor: OversamplingFactor::X8,
        target_phase: PhaseMode::LinearPhase,
        target_quality: FilterQuality::Mastering,
    };

    let err = spec.evaluate_switch(&req);
    assert!(matches!(err, Err(e) if e.code == PolicyIssueCode::PdcLimitExceeded));
}
