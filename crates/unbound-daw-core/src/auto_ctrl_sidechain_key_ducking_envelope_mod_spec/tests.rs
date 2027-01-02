use super::{
    DuckingSlopeCurve, EnvelopeTimingSpec, InverseDuckingSlopeSpec, KeyDetectionMode,
    ModTargetParam, SidechainKeyDuckingRegistry, SidechainKeyModBinding, SidechainModFrameInput,
    SidechainModSpecError, SidechainPolarity, ThresholdMappingDepth, evaluate_threshold_mapping,
    shape_inverse_ducking_slope,
};

fn sample_binding(route_id: u64) -> SidechainKeyModBinding {
    SidechainKeyModBinding {
        source_key_track_id: 1,
        target: ModTargetParam {
            route_id,
            target_track_id: 2,
            target_param_id: 100 + route_id,
            param_name: String::from("低通截止频率"),
            range_min: 20.0,
            range_max: 20000.0,
            baseline_value: 16000.0,
        },
        detection_mode: KeyDetectionMode::Rms,
        polarity: SidechainPolarity::InverseDucking,
        depth: ThresholdMappingDepth {
            threshold_db: -24.0,
            knee_db: 6.0,
            ratio: 4.0,
            max_depth_norm: 0.85,
            floor_value_ratio: 0.1,
        },
        timing: EnvelopeTimingSpec {
            lookahead_ms: 2.0,
            attack_ms: 5.0,
            hold_ms: 10.0,
            release_ms: 80.0,
            sample_rate_hz: 48000,
        },
        slope: InverseDuckingSlopeSpec {
            curve: DuckingSlopeCurve::Exponential,
            slope_exponent: 2.0,
            invert_knee_smoothing: false,
            max_slope_per_ms: 0.5,
        },
        enabled: true,
        allow_self_key: false,
        priority: 10,
    }
}

#[test]
fn registry_register_and_remove_syncs_target_index() {
    let mut registry = SidechainKeyDuckingRegistry::new(4);
    let binding = sample_binding(10);
    assert_eq!(registry.register(binding), Ok(()));
    assert_eq!(registry.count(), 1);
    assert!(registry.target_param_ids().contains(&110));
    assert_eq!(registry.active_routes(), vec![10]);

    let removed = registry.remove(10);
    assert!(removed.is_ok());
    assert_eq!(registry.count(), 0);
    assert!(registry.target_param_ids().is_empty());
}

#[test]
fn self_key_rejected_unless_allowed() {
    let mut registry = SidechainKeyDuckingRegistry::new(4);
    let mut binding = sample_binding(11);
    binding.source_key_track_id = binding.target.target_track_id;
    let err = registry.register(binding.clone());
    assert_eq!(
        err,
        Err(SidechainModSpecError::SelfKeyForbidden { track_id: 2 })
    );

    binding.allow_self_key = true;
    assert_eq!(registry.register(binding), Ok(()));
}

#[test]
fn threshold_mapping_handles_below_knee_and_above() {
    let depth = ThresholdMappingDepth {
        threshold_db: -20.0,
        knee_db: 6.0,
        ratio: 4.0,
        max_depth_norm: 0.8,
        floor_value_ratio: 0.05,
    };

    let below = evaluate_threshold_mapping(&depth, -30.0);
    assert_eq!(below, Ok((0.0, 0.0)));

    let knee = evaluate_threshold_mapping(&depth, -20.0);
    assert!(knee.is_ok());
    if let Ok((over_db, mapped)) = knee {
        assert!(over_db > 0.0);
        assert!(mapped > 0.0 && mapped < depth.max_depth_norm);
    }

    let above = evaluate_threshold_mapping(&depth, -2.0);
    assert!(above.is_ok());
    if let Ok((over_db, mapped)) = above {
        assert!((over_db - 18.0).abs() < 1e-9);
        assert!(mapped > 0.0 && mapped <= depth.max_depth_norm);
    }
}

#[test]
fn inverse_ducking_slope_curves_are_monotonic() {
    for curve in [
        DuckingSlopeCurve::Linear,
        DuckingSlopeCurve::Logarithmic,
        DuckingSlopeCurve::Exponential,
        DuckingSlopeCurve::SCurve,
    ] {
        let spec = InverseDuckingSlopeSpec {
            curve,
            slope_exponent: 2.0,
            invert_knee_smoothing: false,
            max_slope_per_ms: 1.0,
        };
        let low = shape_inverse_ducking_slope(&spec, 0.2);
        let mid = shape_inverse_ducking_slope(&spec, 0.5);
        let high = shape_inverse_ducking_slope(&spec, 0.9);
        assert!(low.is_ok() && mid.is_ok() && high.is_ok());
        if let (Ok(l), Ok(m), Ok(h)) = (low, mid, high) {
            assert!(l <= m && m <= h);
            assert!((0.0..=1.0).contains(&l));
            assert!((0.0..=1.0).contains(&h));
        }
    }
}

#[test]
fn step_route_applies_inverse_ducking_and_floor_guard() {
    let mut registry = SidechainKeyDuckingRegistry::new(4);
    let mut binding = sample_binding(12);
    binding.depth.max_depth_norm = 1.0;
    binding.depth.ratio = 64.0;
    binding.depth.floor_value_ratio = 0.25;
    binding.slope.curve = DuckingSlopeCurve::Linear;
    binding.slope.max_slope_per_ms = 2.0;
    binding.timing.attack_ms = 0.5;
    assert_eq!(registry.register(binding), Ok(()));

    let loud = SidechainModFrameInput {
        sample_index: 10,
        key_level_db: 0.0,
        delta_ms: 10.0,
    };
    let output = registry.step_route(12, &loud);
    assert!(output.is_ok());
    if let Ok(frame) = output {
        assert!(frame.ducking_active);
        assert!(frame.modulated_value < 16000.0);
        let floor_value = 20.0 + (20000.0 - 20.0) * 0.25;
        assert!(frame.modulated_value >= floor_value);
    }
}

#[test]
fn step_route_respects_hold_and_release() {
    let mut registry = SidechainKeyDuckingRegistry::new(4);
    let binding = sample_binding(13);
    assert_eq!(registry.register(binding), Ok(()));

    let attack = registry.step_route(
        13,
        &SidechainModFrameInput {
            sample_index: 1,
            key_level_db: -2.0,
            delta_ms: 10.0,
        },
    );
    assert!(attack.is_ok());
    let env_after_attack = match attack {
        Ok(frame) => frame.raw_envelope_norm,
        Err(_) => 0.0,
    };

    let hold = registry.step_route(
        13,
        &SidechainModFrameInput {
            sample_index: 2,
            key_level_db: -60.0,
            delta_ms: 5.0,
        },
    );
    assert!(hold.is_ok());
    if let Ok(frame) = hold {
        assert!((frame.raw_envelope_norm - env_after_attack).abs() < 1e-9);
    }

    let after_hold_1 = registry.step_route(
        13,
        &SidechainModFrameInput {
            sample_index: 3,
            key_level_db: -60.0,
            delta_ms: 10.0,
        },
    );
    assert!(after_hold_1.is_ok());

    let releasing = registry.step_route(
        13,
        &SidechainModFrameInput {
            sample_index: 4,
            key_level_db: -60.0,
            delta_ms: 40.0,
        },
    );
    assert!(releasing.is_ok());
    if let Ok(frame) = releasing {
        assert!(frame.raw_envelope_norm < env_after_attack);
    }
}

#[test]
fn step_route_rejects_sample_index_regression_and_bad_delta() {
    let mut registry = SidechainKeyDuckingRegistry::new(4);
    assert_eq!(registry.register(sample_binding(14)), Ok(()));
    assert!(
        registry
            .step_route(
                14,
                &SidechainModFrameInput {
                    sample_index: 20,
                    key_level_db: -10.0,
                    delta_ms: 1.0,
                }
            )
            .is_ok()
    );

    let regressed = registry.step_route(
        14,
        &SidechainModFrameInput {
            sample_index: 19,
            key_level_db: -10.0,
            delta_ms: 1.0,
        },
    );
    assert_eq!(
        regressed,
        Err(SidechainModSpecError::SampleIndexRegression {
            route_id: 14,
            previous: 20,
            current: 19,
        })
    );

    let bad_delta = registry.step_route(
        14,
        &SidechainModFrameInput {
            sample_index: 21,
            key_level_db: -10.0,
            delta_ms: -1.0,
        },
    );
    assert_eq!(
        bad_delta,
        Err(SidechainModSpecError::InvalidFrameDelta { delta_ms: -1.0 })
    );
}

#[test]
fn chinese_error_messages_and_reset_work() {
    let mut registry = SidechainKeyDuckingRegistry::new(1);
    assert_eq!(registry.register(sample_binding(15)), Ok(()));

    let cap_err = registry.register(sample_binding(16));
    assert_eq!(
        cap_err,
        Err(SidechainModSpecError::RouteCapacityExceeded { limit: 1 })
    );
    if let Err(err) = cap_err {
        assert!(err.to_string().contains("上限"));
    }

    assert!(registry.reset_route_state(15).is_ok());
    let snap = registry.build_audit_snapshot();
    assert_eq!(snap.len(), 1);
    if let Some(state) = snap.get(&15) {
        assert_eq!(state.envelope_norm, 0.0);
        assert!(!state.ducking_active);
    }
}
