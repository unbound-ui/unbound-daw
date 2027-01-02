use super::{
    DiscreteEnumSpec, DiscreteSnapRegistry, EnumStepItem, HysteresisDebounceConfig,
    ParameterQuantizeLane, QuantizeSampleInput, SnapDecisionReason, SnapDirection,
    StepDistribution, StepQuantizeSpecError, ThresholdMode,
};

fn build_filter_mode_spec() -> Result<DiscreteEnumSpec, StepQuantizeSpecError> {
    DiscreteEnumSpec::from_uniform_labels(
        "filter.mode",
        "滤波器模式",
        vec![
            (0, "低通".to_string()),
            (1, "高通".to_string()),
            (2, "带通".to_string()),
            (3, "陷波".to_string()),
        ],
    )
}

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "actual={actual}, expected={expected}, tol={tol}"
    );
}

#[test]
fn uniform_spec_validation_and_lookup() -> Result<(), StepQuantizeSpecError> {
    let spec = build_filter_mode_spec()?;
    assert_eq!(spec.len(), 4);
    assert_eq!(spec.distribution(), StepDistribution::Uniform);
    assert_eq!(spec.index_by_code(2), Some(2));
    assert_eq!(spec.index_by_label("高通"), Some(1));
    assert_approx(spec.item_at(1)?.normalized_center, 1.0 / 3.0, 1e-12);

    let err_few =
        DiscreteEnumSpec::from_uniform_labels("one", "单值", vec![(0, "仅一项".to_string())]);
    assert_eq!(err_few, Err(StepQuantizeSpecError::InvalidStepCount(1)));

    let err_dup = DiscreteEnumSpec::from_uniform_labels(
        "dup",
        "重复",
        vec![(1, "甲".to_string()), (1, "乙".to_string())],
    );
    assert_eq!(err_dup, Err(StepQuantizeSpecError::DuplicateItemCode(1)));
    Ok(())
}

#[test]
fn explicit_centers_and_static_snap_directions() -> Result<(), StepQuantizeSpecError> {
    let items = vec![
        EnumStepItem {
            index: 0,
            code: 10,
            label: "关".to_string(),
            normalized_center: 0.0,
        },
        EnumStepItem {
            index: 1,
            code: 20,
            label: "弱".to_string(),
            normalized_center: 0.2,
        },
        EnumStepItem {
            index: 2,
            code: 30,
            label: "强".to_string(),
            normalized_center: 1.0,
        },
    ];
    let spec = DiscreteEnumSpec::from_explicit_items("drive.mode", "驱动模式", items)?;
    assert_eq!(spec.distribution(), StepDistribution::ExplicitCenters);
    assert_eq!(
        spec.snap_static(0.55, SnapDirection::Nearest, 0.5, true),
        Ok(1)
    );
    assert_eq!(
        spec.snap_static(0.65, SnapDirection::Nearest, 0.5, true),
        Ok(2)
    );
    assert_eq!(
        spec.snap_static(0.95, SnapDirection::Floor, 0.5, true),
        Ok(1)
    );
    assert_eq!(
        spec.snap_static(0.25, SnapDirection::Ceil, 0.5, true),
        Ok(2)
    );

    let bad_order = vec![
        EnumStepItem {
            index: 0,
            code: 0,
            label: "甲".to_string(),
            normalized_center: 0.5,
        },
        EnumStepItem {
            index: 1,
            code: 1,
            label: "乙".to_string(),
            normalized_center: 0.5,
        },
    ];
    assert_eq!(
        DiscreteEnumSpec::from_explicit_items("bad", "异常", bad_order),
        Err(StepQuantizeSpecError::CentersNotStrictlyAscending { index: 1 })
    );
    Ok(())
}

#[test]
fn hysteresis_blocks_jitter_around_midpoint() -> Result<(), StepQuantizeSpecError> {
    let spec = DiscreteEnumSpec::from_uniform_labels(
        "osc.shape",
        "波形",
        vec![(0, "正弦".to_string()), (1, "方波".to_string())],
    )?;
    let cfg = HysteresisDebounceConfig {
        hysteresis_ratio: 0.1,
        threshold_mode: ThresholdMode::SymmetricMidpoint,
        debounce_min_frames: 0,
        debounce_min_hits: 1,
        snap_direction: SnapDirection::Nearest,
        clamp_input: true,
        reset_debounce_on_return: true,
    };
    let mut lane = ParameterQuantizeLane::new(spec, cfg, 0, 16)?;

    let d1 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.55,
        sample_frame: 100,
    })?;
    assert!(!d1.changed);
    assert_eq!(d1.active_index, 0);
    assert_eq!(d1.reason, SnapDecisionReason::HeldByHysteresis);

    let d2 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.61,
        sample_frame: 120,
    })?;
    assert!(d2.changed);
    assert_eq!(d2.active_index, 1);
    assert_eq!(d2.reason, SnapDecisionReason::SnappedUp);

    let d3 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.45,
        sample_frame: 140,
    })?;
    assert!(!d3.changed);
    assert_eq!(d3.active_index, 1);
    assert_eq!(d3.reason, SnapDecisionReason::HeldByHysteresis);

    let d4 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.39,
        sample_frame: 160,
    })?;
    assert!(d4.changed);
    assert_eq!(d4.active_index, 0);
    assert_eq!(d4.reason, SnapDecisionReason::SnappedDown);
    assert_eq!(lane.stats().suppressed_by_hysteresis, 2);
    assert_eq!(lane.stats().accepted_transitions, 2);
    Ok(())
}

#[test]
fn asymmetric_midpoint_threshold_behavior() -> Result<(), StepQuantizeSpecError> {
    let spec = DiscreteEnumSpec::from_uniform_labels(
        "gate.state",
        "门限状态",
        vec![(0, "关闭".to_string()), (1, "开启".to_string())],
    )?;
    let cfg = HysteresisDebounceConfig {
        hysteresis_ratio: 0.0,
        threshold_mode: ThresholdMode::Asymmetric {
            up_threshold_ratio: 0.7,
            down_threshold_ratio: 0.3,
        },
        debounce_min_frames: 0,
        debounce_min_hits: 1,
        snap_direction: SnapDirection::Nearest,
        clamp_input: true,
        reset_debounce_on_return: true,
    };
    let mut lane = ParameterQuantizeLane::new(spec, cfg, 0, 8)?;

    let d1 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.65,
        sample_frame: 1,
    })?;
    assert!(!d1.changed);
    assert_eq!(d1.active_index, 0);

    let d2 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.71,
        sample_frame: 2,
    })?;
    assert!(d2.changed);
    assert_eq!(d2.active_index, 1);

    let d3 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.35,
        sample_frame: 3,
    })?;
    assert!(!d3.changed);
    assert_eq!(d3.active_index, 1);

    let d4 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.29,
        sample_frame: 4,
    })?;
    assert!(d4.changed);
    assert_eq!(d4.active_index, 0);
    Ok(())
}

#[test]
fn debounce_frames_and_hits_and_multistep_jump() -> Result<(), StepQuantizeSpecError> {
    let spec = build_filter_mode_spec()?;
    let cfg = HysteresisDebounceConfig {
        hysteresis_ratio: 0.05,
        threshold_mode: ThresholdMode::SymmetricMidpoint,
        debounce_min_frames: 256,
        debounce_min_hits: 2,
        snap_direction: SnapDirection::Nearest,
        clamp_input: true,
        reset_debounce_on_return: true,
    };
    let mut lane = ParameterQuantizeLane::new(spec, cfg, 0, 4)?;

    let d1 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.99,
        sample_frame: 100,
    })?;
    assert!(!d1.changed);
    assert_eq!(d1.reason, SnapDecisionReason::HeldByDebounceHits);

    let d2 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.99,
        sample_frame: 120,
    })?;
    assert!(d2.changed);
    assert_eq!(d2.active_index, 3);
    assert_eq!(d2.reason, SnapDecisionReason::DirectJumpMultiStep);

    let d3 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.0,
        sample_frame: 200,
    })?;
    assert!(!d3.changed);
    assert_eq!(d3.reason, SnapDecisionReason::HeldByDebounceFrames);

    let d4 = lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.0,
        sample_frame: 400,
    })?;
    assert!(d4.changed);
    assert_eq!(d4.active_index, 0);
    assert_eq!(d4.reason, SnapDecisionReason::DirectJumpMultiStep);
    assert_eq!(lane.stats().multi_step_jumps, 2);
    Ok(())
}

#[test]
fn registry_lock_batch_and_chinese_errors() -> Result<(), StepQuantizeSpecError> {
    let mut registry = DiscreteSnapRegistry::new();
    let spec = build_filter_mode_spec()?;
    let lane = ParameterQuantizeLane::new(spec, HysteresisDebounceConfig::default(), 0, 8)?;
    registry.register_lane(lane)?;
    registry.set_lock("filter.mode", true)?;

    let remove_err = registry.unregister_lane("filter.mode");
    assert!(matches!(
        remove_err,
        Err(StepQuantizeSpecError::ParameterLocked(_))
    ));
    if let Err(err) = remove_err {
        assert!(err.to_string().contains("参数已锁定"));
    }

    let locked_res = registry.process_batch(&[(
        "filter.mode".to_string(),
        QuantizeSampleInput {
            raw_normalized: 1.0,
            sample_frame: 10,
        },
    )])?;
    assert_eq!(locked_res.len(), 1);
    assert!(!locked_res[0].changed);

    registry.set_lock("filter.mode", false)?;
    let unlocked_res = registry.process_batch(&[(
        "filter.mode".to_string(),
        QuantizeSampleInput {
            raw_normalized: 1.0,
            sample_frame: 20,
        },
    )])?;
    assert_eq!(unlocked_res.len(), 1);
    assert!(unlocked_res[0].changed);
    assert_eq!(unlocked_res[0].active_index, 3);

    let summary = registry.summary();
    assert_eq!(summary.lane_count, 1);
    assert_eq!(summary.locked_count, 0);
    assert_eq!(summary.total_transitions, 1);
    assert_ne!(summary.fingerprint, 0);
    Ok(())
}

#[test]
fn error_guards_for_non_finite_and_monotonic_frames() -> Result<(), StepQuantizeSpecError> {
    let spec = build_filter_mode_spec()?;
    let cfg = HysteresisDebounceConfig {
        clamp_input: false,
        ..HysteresisDebounceConfig::default()
    };
    let mut lane = ParameterQuantizeLane::new(spec, cfg, 0, 4)?;

    assert_eq!(
        lane.process_sample(QuantizeSampleInput {
            raw_normalized: f64::NAN,
            sample_frame: 1,
        }),
        Err(StepQuantizeSpecError::NonFiniteValue("raw_normalized"))
    );
    assert!(matches!(
        lane.process_sample(QuantizeSampleInput {
            raw_normalized: 1.2,
            sample_frame: 2,
        }),
        Err(StepQuantizeSpecError::InputOutOfRange { .. })
    ));
    lane.process_sample(QuantizeSampleInput {
        raw_normalized: 0.1,
        sample_frame: 50,
    })?;
    assert_eq!(
        lane.process_sample(QuantizeSampleInput {
            raw_normalized: 0.2,
            sample_frame: 40,
        }),
        Err(StepQuantizeSpecError::NonMonotonicFrame {
            previous: 50,
            current: 40,
        })
    );
    Ok(())
}
