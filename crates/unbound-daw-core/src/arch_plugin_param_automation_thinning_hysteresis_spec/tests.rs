use super::{
    AutomationPoint, AutomationThinningEngine, ExemptionReason, HysteresisMode, HysteresisState,
    ParameterKind, ParameterLaneSpec, PreservationReason, ThinningError, ThinningPolicy,
};

fn build_engine(policy: ThinningPolicy) -> Result<AutomationThinningEngine, String> {
    AutomationThinningEngine::new(policy).map_err(|e| e.to_string())
}

#[test]
fn presets_are_valid_and_engine_exposes_policy() -> Result<(), String> {
    let presets = [
        ThinningPolicy::studio_balanced(),
        ThinningPolicy::high_fidelity_mastering(),
        ThinningPolicy::ultra_compact(),
        ThinningPolicy::live_recording_safe(),
    ];
    for policy in presets {
        policy.validate().map_err(|e| e.to_string())?;
        let engine = build_engine(policy.clone())?;
        assert_eq!(engine.policy(), &policy);
    }
    Ok(())
}

#[test]
fn hysteresis_state_suppresses_jitter_and_commits_breakout() {
    let mut state = HysteresisState::new(0, 0.5);
    assert!(!state.should_commit(10, 0.505, 0.02, 0.01, HysteresisMode::DirectionalBand, 1, 0));
    assert!(!state.should_commit(20, 0.519, 0.02, 0.01, HysteresisMode::DirectionalBand, 1, 0));
    assert!(state.should_commit(30, 0.55, 0.02, 0.01, HysteresisMode::DirectionalBand, 1, 0));
    assert_eq!(state.direction, 1);
    assert!(!state.should_commit(40, 0.525, 0.02, 0.01, HysteresisMode::DirectionalBand, 1, 0));
    assert!(state.should_commit(50, 0.51, 0.02, 0.01, HysteresisMode::DirectionalBand, 1, 0));
    assert_eq!(state.direction, -1);

    let mut schmitt = HysteresisState::new(0, 0.5);
    assert!(!schmitt.should_commit(2, 0.6, 0.02, 0.01, HysteresisMode::SchmittConfirm, 2, 5));
    assert!(!schmitt.should_commit(6, 0.6, 0.02, 0.01, HysteresisMode::SchmittConfirm, 2, 5));
    assert!(schmitt.should_commit(7, 0.62, 0.02, 0.01, HysteresisMode::SchmittConfirm, 2, 5));
}

#[test]
fn continuous_deadband_thinning_reduces_noise_and_keeps_endpoints() -> Result<(), String> {
    let mut policy = ThinningPolicy::studio_balanced();
    policy.deadband = 0.03;
    policy.exit_margin = 0.01;
    policy.extrema_prominence = 0.05;
    policy.jump_edge_threshold = 0.25;
    policy.max_slope_per_tick = 0.5;
    policy.max_allowed_deviation = 0.05;
    let engine = build_engine(policy)?;

    let spec = ParameterLaneSpec::continuous(101, "主音量", 0.0, 1.0);
    let points = vec![
        AutomationPoint::new(0, 0.50, 0),
        AutomationPoint::new(10, 0.504, 1),
        AutomationPoint::new(20, 0.496, 2),
        AutomationPoint::new(30, 0.508, 3),
        AutomationPoint::new(40, 0.495, 4),
        AutomationPoint::new(50, 0.502, 5),
        AutomationPoint::new(60, 0.55, 6),
        AutomationPoint::new(70, 0.60, 7),
        AutomationPoint::new(80, 0.605, 8),
        AutomationPoint::new(90, 0.598, 9),
        AutomationPoint::new(100, 0.60, 10),
    ];

    let result = engine
        .thin_lane(&spec, &points)
        .map_err(|e| e.to_string())?;
    assert_eq!(result.exemption, ExemptionReason::None);
    assert!(result.validation.passed);
    assert!(result.metrics.dropped_count >= 5);
    assert!(result.metrics.reduction_ratio > 0.4);
    assert!(result.metrics.compression_ratio_bps > 4000);
    assert!(result.metrics.max_abs_deviation <= 0.05);
    assert_eq!(result.retained[0].source_index, 0);
    assert_eq!(result.retained[result.retained.len() - 1].source_index, 10);
    assert!(
        result.retained[0]
            .reasons
            .contains(&PreservationReason::FirstPoint)
    );
    assert!(
        result.retained[result.retained.len() - 1]
            .reasons
            .contains(&PreservationReason::LastPoint)
    );
    Ok(())
}

#[test]
fn discrete_and_stepped_parameters_are_exempt_with_zero_loss() -> Result<(), String> {
    let policy = ThinningPolicy::ultra_compact();
    let engine = build_engine(policy)?;

    let switch_spec = ParameterLaneSpec {
        param_id: 201,
        name: "旁通开关".to_string(),
        kind: ParameterKind::DiscreteSwitch,
        min_value: 0.0,
        max_value: 1.0,
        deadband_override: None,
        dedup_identical_discrete: true,
    };
    let switch_points = vec![
        AutomationPoint::new(0, 0.0, 0),
        AutomationPoint::new(10, 0.1, 1),
        AutomationPoint::new(20, 0.9, 2),
        AutomationPoint::new(30, 0.95, 3),
        AutomationPoint::new(40, 0.2, 4),
        AutomationPoint::new(50, 0.85, 5),
    ];
    let switch_res = engine
        .thin_lane(&switch_spec, &switch_points)
        .map_err(|e| e.to_string())?;
    assert_eq!(switch_res.exemption, ExemptionReason::DiscreteSwitch);
    assert!(switch_res.validation.passed);
    assert_eq!(switch_res.metrics.max_abs_deviation, 0.0);
    assert_eq!(switch_res.metrics.output_count, 4);
    assert_eq!(switch_res.metrics.discrete_preserved_count, 4);

    let stepped_spec = ParameterLaneSpec {
        param_id: 202,
        name: "滤波模式".to_string(),
        kind: ParameterKind::Stepped {
            step_count: 5,
            step_size: 1.0,
        },
        min_value: 0.0,
        max_value: 4.0,
        deadband_override: None,
        dedup_identical_discrete: false,
    };
    let stepped_points = vec![
        AutomationPoint::new(0, 0.0, 0),
        AutomationPoint::new(5, 1.0, 1),
        AutomationPoint::new(10, 1.0, 2),
        AutomationPoint::new(15, 3.0, 3),
    ];
    let stepped_res = engine
        .thin_lane(&stepped_spec, &stepped_points)
        .map_err(|e| e.to_string())?;
    assert_eq!(stepped_res.exemption, ExemptionReason::SteppedTransition);
    assert_eq!(stepped_res.metrics.output_count, stepped_points.len());
    assert_eq!(stepped_res.metrics.dropped_count, 0);
    assert_eq!(stepped_res.metrics.max_abs_deviation, 0.0);

    let enum_spec = ParameterLaneSpec {
        param_id: 203,
        name: "波形选择".to_string(),
        kind: ParameterKind::EnumChoice { variant_count: 4 },
        min_value: 0.0,
        max_value: 3.0,
        deadband_override: None,
        dedup_identical_discrete: true,
    };
    let enum_points = vec![
        AutomationPoint::new(0, 0.0, 0),
        AutomationPoint::new(10, 1.0, 1),
        AutomationPoint::new(20, 2.0, 2),
        AutomationPoint::new(30, 3.0, 3),
    ];
    let enum_res = engine
        .thin_lane(&enum_spec, &enum_points)
        .map_err(|e| e.to_string())?;
    assert_eq!(enum_res.exemption, ExemptionReason::EnumChoice);
    assert_eq!(enum_res.metrics.output_count, 4);

    let toggle_spec = ParameterLaneSpec {
        param_id: 204,
        name: "静音".to_string(),
        kind: ParameterKind::ToggleBool,
        min_value: 0.0,
        max_value: 1.0,
        deadband_override: None,
        dedup_identical_discrete: true,
    };
    let toggle_points = vec![
        AutomationPoint::new(0, 0.0, 0),
        AutomationPoint::forced(10, 0.0, 1),
        AutomationPoint::new(20, 1.0, 2),
    ];
    let toggle_res = engine
        .thin_lane(&toggle_spec, &toggle_points)
        .map_err(|e| e.to_string())?;
    assert_eq!(toggle_res.exemption, ExemptionReason::ToggleBool);
    assert_eq!(toggle_res.metrics.output_count, 3);
    Ok(())
}

#[test]
fn local_extrema_jump_edges_and_forced_keyframes_are_preserved() -> Result<(), String> {
    let mut policy = ThinningPolicy::studio_balanced();
    policy.deadband = 0.05;
    policy.extrema_prominence = 0.04;
    policy.jump_edge_threshold = 0.25;
    policy.max_slope_per_tick = 0.1;
    policy.max_allowed_deviation = 0.1;
    let engine = build_engine(policy)?;

    let spec = ParameterLaneSpec::continuous(301, "截止频率", 0.0, 1.0);
    let points = vec![
        AutomationPoint::new(0, 0.20, 0),
        AutomationPoint::new(10, 0.35, 1),
        AutomationPoint::new(20, 0.18, 2),
        AutomationPoint::forced(30, 0.26, 3),
        AutomationPoint::new(40, 0.21, 4),
        AutomationPoint::new(42, 0.85, 5),
        AutomationPoint::new(50, 0.84, 6),
    ];

    let result = engine
        .thin_lane(&spec, &points)
        .map_err(|e| e.to_string())?;
    assert!(result.metrics.peak_count >= 1);
    assert!(result.metrics.valley_count >= 1);
    assert!(result.metrics.jump_edge_count >= 1);

    let peak = result
        .retained
        .iter()
        .find(|p| p.source_index == 1)
        .ok_or_else(|| "缺失局部峰值点".to_string())?;
    assert!(peak.reasons.contains(&PreservationReason::LocalPeak));

    let valley = result
        .retained
        .iter()
        .find(|p| p.source_index == 2)
        .ok_or_else(|| "缺失局部谷值点".to_string())?;
    assert!(valley.reasons.contains(&PreservationReason::LocalValley));

    let forced = result
        .retained
        .iter()
        .find(|p| p.source_index == 3)
        .ok_or_else(|| "缺失强制关键帧".to_string())?;
    assert!(forced.reasons.contains(&PreservationReason::ForcedKeyframe));

    let edge_before = result
        .retained
        .iter()
        .find(|p| p.source_index == 4)
        .ok_or_else(|| "缺失跳变沿起点".to_string())?;
    assert!(
        edge_before
            .reasons
            .contains(&PreservationReason::JumpEdgeBefore)
    );

    let edge_after = result
        .retained
        .iter()
        .find(|p| p.source_index == 5)
        .ok_or_else(|| "缺失跳变沿终点".to_string())?;
    assert!(
        edge_after
            .reasons
            .contains(&PreservationReason::JumpEdgeAfter)
    );
    Ok(())
}

#[test]
fn deviation_repair_and_validation_report_enforce_budgets() -> Result<(), String> {
    let mut repair_policy = ThinningPolicy::studio_balanced();
    repair_policy.deadband = 0.2;
    repair_policy.extrema_prominence = 0.9;
    repair_policy.jump_edge_threshold = 0.9;
    repair_policy.max_slope_per_tick = 1.0;
    repair_policy.max_allowed_deviation = 0.02;
    repair_policy.enable_deviation_repair = true;
    let repair_engine = build_engine(repair_policy)?;

    let spec = ParameterLaneSpec::continuous(401, "混响湿度", 0.0, 1.0);
    let points = vec![
        AutomationPoint::new(0, 0.0, 0),
        AutomationPoint::new(10, 0.05, 1),
        AutomationPoint::new(20, 0.15, 2),
        AutomationPoint::new(30, 0.30, 3),
        AutomationPoint::new(40, 0.50, 4),
    ];
    let repaired = repair_engine
        .thin_lane(&spec, &points)
        .map_err(|e| e.to_string())?;
    assert!(repaired.validation.passed);
    assert!(repaired.metrics.repair_inserted_count >= 1);
    assert!(repaired.metrics.max_abs_deviation <= 0.02);

    let mut strict_policy = ThinningPolicy::studio_balanced();
    strict_policy.deadband = 0.5;
    strict_policy.extrema_prominence = 0.9;
    strict_policy.jump_edge_threshold = 0.9;
    strict_policy.max_slope_per_tick = 1.0;
    strict_policy.max_allowed_deviation = 0.01;
    strict_policy.min_reduction_ratio = 0.8;
    strict_policy.enable_deviation_repair = false;
    let strict_engine = build_engine(strict_policy)?;
    let failed = strict_engine
        .thin_lane(&spec, &points)
        .map_err(|e| e.to_string())?;
    assert!(!failed.validation.passed);
    assert!(!failed.validation.violations.is_empty());
    let samples = strict_engine.evaluate_reconstruction(&spec, &points, &failed.retained);
    assert_eq!(samples.len(), points.len());
    Ok(())
}

#[test]
fn batch_processing_fingerprints_and_error_messages_work() -> Result<(), String> {
    let engine = build_engine(ThinningPolicy::live_recording_safe())?;
    let lane_a = (
        ParameterLaneSpec::continuous(1, "声像", -1.0, 1.0),
        vec![
            AutomationPoint::new(0, -0.5, 0),
            AutomationPoint::new(10, -0.495, 1),
            AutomationPoint::new(20, 0.0, 2),
            AutomationPoint::new(30, 0.5, 3),
        ],
    );
    let lane_b = (
        ParameterLaneSpec {
            param_id: 2,
            name: "压缩旁通".to_string(),
            kind: ParameterKind::DiscreteSwitch,
            min_value: 0.0,
            max_value: 1.0,
            deadband_override: None,
            dedup_identical_discrete: true,
        },
        vec![
            AutomationPoint::new(0, 0.0, 0),
            AutomationPoint::new(10, 1.0, 1),
        ],
    );

    let report_1 = engine
        .thin_batch(&[lane_a.clone(), lane_b.clone()])
        .map_err(|e| e.to_string())?;
    let report_2 = engine
        .thin_batch(&[lane_a.clone(), lane_b])
        .map_err(|e| e.to_string())?;
    assert!(report_1.all_passed);
    assert_eq!(report_1.total_input_points, 6);
    assert_eq!(report_1.batch_fingerprint, report_2.batch_fingerprint);
    assert!(report_1.overall_reduction_ratio >= 0.0);

    let dup_err = engine.thin_batch(&[lane_a.clone(), lane_a]);
    assert!(matches!(
        dup_err,
        Err(ThinningError::DuplicateParamId { param_id: 1 })
    ));
    if let Err(err) = dup_err {
        assert!(err.to_string().contains("重复"));
    }

    let empty_spec = ParameterLaneSpec::continuous(9, "增益", 0.0, 1.0);
    let empty_err = engine.thin_lane(&empty_spec, &[]);
    assert!(matches!(
        empty_err,
        Err(ThinningError::EmptyAutomationLane { param_id: 9 })
    ));

    let bad_ts_err = engine.thin_lane(
        &empty_spec,
        &[
            AutomationPoint::new(10, 0.2, 0),
            AutomationPoint::new(10, 0.3, 1),
        ],
    );
    assert!(matches!(
        bad_ts_err,
        Err(ThinningError::NonMonotonicTimestamp { .. })
    ));

    let nan_err = engine.thin_lane(&empty_spec, &[AutomationPoint::new(0, f64::NAN, 0)]);
    assert!(matches!(nan_err, Err(ThinningError::NonFiniteValue { .. })));

    let oor_err = engine.thin_lane(&empty_spec, &[AutomationPoint::new(0, 1.5, 0)]);
    assert!(matches!(
        oor_err,
        Err(ThinningError::ValueOutOfRange { .. })
    ));

    let mut bad_policy = ThinningPolicy::studio_balanced();
    bad_policy.max_allowed_deviation = -1.0;
    let bad_policy_err = AutomationThinningEngine::new(bad_policy);
    assert!(matches!(
        bad_policy_err,
        Err(ThinningError::InvalidDeviationBudget { .. })
    ));

    Ok(())
}
