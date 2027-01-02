use super::*;

#[test]
fn inverse_distance_clamped_unity_at_reference_radius() {
    let config = NearfieldRolloffConfig::default();
    let sample = match evaluate_attenuation(&config, 1.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!((sample.raw_gain_linear - 1.0).abs() < 1e-12);
    assert!((sample.clamped_gain_linear - 1.0).abs() < 1e-12);
    assert!(!sample.was_nearfield_clamped);
    assert!(!sample.was_ceiling_clamped);
}

#[test]
fn inverse_distance_halves_at_double_reference_radius() {
    let config = NearfieldRolloffConfig {
        curve_model: RolloffCurveModel::InverseDistanceClamped,
        clamp_mode: NearfieldClampMode::HardCeiling,
        min_reference_radius_m: 2.0,
        max_distance_m: 200.0,
        rolloff_factor: 1.0,
        max_gain_db: 6.0,
        soft_knee_db: 0.0,
        nearfield_blend_radius_m: 0.5,
        floor_gain_linear: 0.0,
    };
    let sample = match evaluate_attenuation(&config, 4.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!((sample.clamped_gain_linear - 0.5).abs() < 1e-12);
    assert!((sample.gain_db - (-6.020_599_913_279_624)).abs() < 1e-9);
}

#[test]
fn exponential_curve_with_nearfield_hard_ceiling() {
    let config = NearfieldRolloffConfig {
        curve_model: RolloffCurveModel::Exponential,
        clamp_mode: NearfieldClampMode::HardCeiling,
        min_reference_radius_m: 1.0,
        max_distance_m: 50.0,
        rolloff_factor: 2.0,
        max_gain_db: 6.0,
        soft_knee_db: 0.0,
        nearfield_blend_radius_m: 0.8,
        floor_gain_linear: 0.0,
    };
    let near = match evaluate_attenuation(&config, 0.25) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let max_linear = match config.max_gain_linear() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(near.was_ceiling_clamped);
    assert!((near.clamped_gain_linear - max_linear).abs() < 1e-12);

    let far = match evaluate_attenuation(&config, 2.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!((far.clamped_gain_linear - 0.25).abs() < 1e-12);
}

#[test]
fn soft_knee_ceiling_stays_below_hard_limit_and_monotonic() {
    let config = NearfieldRolloffConfig {
        curve_model: RolloffCurveModel::InverseDistance,
        clamp_mode: NearfieldClampMode::SoftKneeCeiling,
        min_reference_radius_m: 1.0,
        max_distance_m: 100.0,
        rolloff_factor: 1.0,
        max_gain_db: 6.0,
        soft_knee_db: 3.0,
        nearfield_blend_radius_m: 0.9,
        floor_gain_linear: 0.0,
    };
    let distances = [0.05, 0.1, 0.2, 0.35, 0.5, 0.8, 1.0, 2.0, 4.0, 10.0, 50.0];
    let audit = match audit_rolloff_curve(&config, &distances) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let max_linear = match config.max_gain_linear() {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(audit.is_monotonically_non_increasing);
    assert!(audit.peak_gain_linear <= max_linear + 1e-12);
    assert!(audit.ceiling_clamp_count >= 1);
    assert_eq!(audit.nearfield_clamp_count, 1);

    let repeat_audit = match audit_rolloff_curve(&config, &distances) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(
        audit.fingerprint_fnv1a64(),
        repeat_audit.fingerprint_fnv1a64()
    );
}

#[test]
fn linear_curve_and_floor_clamp_behave_as_specified() {
    let config = NearfieldRolloffConfig {
        curve_model: RolloffCurveModel::Linear,
        clamp_mode: NearfieldClampMode::UnityAtReference,
        min_reference_radius_m: 1.0,
        max_distance_m: 11.0,
        rolloff_factor: 1.0,
        max_gain_db: 6.0,
        soft_knee_db: 0.0,
        nearfield_blend_radius_m: 0.0,
        floor_gain_linear: 0.1,
    };
    let mid = match evaluate_attenuation(&config, 6.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!((mid.clamped_gain_linear - 0.5).abs() < 1e-12);

    let far = match evaluate_attenuation(&config, 25.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(far.was_floor_clamped);
    assert!((far.clamped_gain_linear - 0.1).abs() < 1e-12);
}

#[test]
fn registry_and_3d_distance_evaluation() {
    let mut registry = SpatialAttenuationRegistry::new();
    let cfg_a = recommended_nearfield_config(RolloffCurveModel::InverseDistanceClamped);
    let cfg_b = recommended_nearfield_config(RolloffCurveModel::Linear);

    assert!(registry.register(10, cfg_a).is_ok());
    assert!(registry.register(20, cfg_b).is_ok());
    assert_eq!(registry.source_ids().len(), 2);

    let distance = match evaluate_3d_distance(3.0, 4.0, 0.0, 0.0, 0.0, 0.0) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!((distance - 5.0).abs() < 1e-12);

    let mut inputs = BTreeMap::new();
    inputs.insert(10, distance);
    inputs.insert(20, 1.0);
    let batch = match registry.evaluate_all(&inputs) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(batch.len(), 2);
    assert!(registry.evaluate_source(999, 1.0).is_err());
    assert!(registry.remove(20).is_some());
    assert!(registry.get(20).is_none());
}

#[test]
fn validation_rejects_invalid_and_non_finite_parameters() {
    let mut cfg = NearfieldRolloffConfig::default();
    cfg.min_reference_radius_m = f64::NAN;
    assert_eq!(
        cfg.validate(),
        Err(NearfieldRolloffError::NonFiniteParameter {
            field: "min_reference_radius_m"
        })
    );

    let bad_bounds = NearfieldRolloffConfig {
        min_reference_radius_m: 10.0,
        max_distance_m: 5.0,
        ..NearfieldRolloffConfig::default()
    };
    assert!(matches!(
        bad_bounds.validate(),
        Err(NearfieldRolloffError::InvalidDistanceBounds { .. })
    ));

    let valid = NearfieldRolloffConfig::default();
    assert!(matches!(
        evaluate_attenuation(&valid, -0.5),
        Err(NearfieldRolloffError::NegativeDistance { .. })
    ));
    assert_eq!(
        audit_rolloff_curve(&valid, &[]),
        Err(NearfieldRolloffError::EmptySampleDistances)
    );
    assert!(matches!(
        audit_rolloff_curve(&valid, &[1.0, 1.0]),
        Err(NearfieldRolloffError::DuplicateSampleDistance { .. })
    ));
    assert_eq!(sanitize_f64(-0.0).to_bits(), 0.0_f64.to_bits());
}
