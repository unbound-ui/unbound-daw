use super::*;

fn sample_profile(id: u32, model: DistanceRolloffModel) -> SourceDistanceProfile {
    SourceDistanceProfile {
        source_id: id,
        label: format!("声源-{id}"),
        attenuation: DistanceAttenuationConfig {
            model,
            reference_distance_m: 1.0,
            max_distance_m: 20.0,
            rolloff_factor: 1.0,
            min_gain_linear: 0.0,
            max_gain_linear: 1.0,
            clamp_distance: true,
        },
        air_absorption_enabled: true,
    }
}

#[test]
fn linear_rolloff_evaluates_expected_points() {
    let cfg = DistanceAttenuationConfig {
        model: DistanceRolloffModel::Linear,
        reference_distance_m: 2.0,
        max_distance_m: 10.0,
        rolloff_factor: 1.0,
        min_gain_linear: 0.0,
        max_gain_linear: 1.0,
        clamp_distance: true,
    };
    let (near, n_clamp, f_clamp) = match cfg.evaluate_gain(1.0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!((near - 1.0).abs() < 1e-12);
    assert!(n_clamp);
    assert!(!f_clamp);

    let (mid, _, _) = match cfg.evaluate_gain(6.0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!((mid - 0.5).abs() < 1e-12);

    let (far, n_far, f_far) = match cfg.evaluate_gain(25.0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!((far - 0.0).abs() < 1e-12);
    assert!(!n_far);
    assert!(f_far);
}

#[test]
fn inverse_and_exponential_rolloff_decrease_monotonically() {
    let inv = DistanceAttenuationConfig {
        model: DistanceRolloffModel::Inverse,
        reference_distance_m: 1.0,
        max_distance_m: 100.0,
        rolloff_factor: 1.0,
        min_gain_linear: 0.0,
        max_gain_linear: 1.0,
        clamp_distance: true,
    };
    let exp = DistanceAttenuationConfig {
        model: DistanceRolloffModel::Exponential,
        reference_distance_m: 1.0,
        max_distance_m: 100.0,
        rolloff_factor: 1.5,
        min_gain_linear: 0.0,
        max_gain_linear: 1.0,
        clamp_distance: true,
    };
    let distances = [1.0, 2.0, 5.0, 10.0, 50.0, 100.0];
    let mut prev_inv = 1.1;
    let mut prev_exp = 1.1;
    for d in distances {
        let g_inv = match inv.evaluate_gain(d) {
            Ok((g, _, _)) => g,
            Err(err) => return assert!(false, "{err}"),
        };
        let g_exp = match exp.evaluate_gain(d) {
            Ok((g, _, _)) => g,
            Err(err) => return assert!(false, "{err}"),
        };
        assert!(g_inv < prev_inv);
        assert!(g_exp < prev_exp);
        prev_inv = g_inv;
        prev_exp = g_exp;
    }
    assert!((prev_inv - 0.01).abs() < 1e-12);
    assert!((prev_exp - 0.001).abs() < 1e-12);
}

#[test]
fn air_absorption_increases_with_frequency_and_distance() {
    let cfg = AirAbsorptionConfig::default();
    let a_1k = match cfg.coefficient_db_per_m(1_000.0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let a_4k = match cfg.coefficient_db_per_m(4_000.0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let a_16k = match cfg.coefficient_db_per_m(16_000.0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(a_1k > 0.0);
    assert!(a_4k > a_1k);
    assert!(a_16k > a_4k);

    let d10 = match cfg.absorption_db_at_distance(10.0, 8_000.0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let d30 = match cfg.absorption_db_at_distance(30.0, 8_000.0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(d30 > d10);
    assert!(((d30 / d10) - 3.0).abs() < 1e-9);
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_messages() {
    let bad_dist = DistanceAttenuationConfig {
        reference_distance_m: f64::NAN,
        ..DistanceAttenuationConfig::default()
    };
    let err = bad_dist.validate().err();
    assert!(matches!(
        err,
        Some(DistanceAirAbsError::InvalidReferenceDistance { .. })
    ));
    if let Some(e) = err {
        assert!(!e.message_zh().is_empty());
    }

    let bad_air = AirAbsorptionConfig {
        relative_humidity_percent: 0.0,
        ..AirAbsorptionConfig::default()
    };
    let air_err = bad_air.validate().err();
    assert!(matches!(
        air_err,
        Some(DistanceAirAbsError::InvalidHumidity { .. })
    ));

    let empty_freqs = AirAbsorptionConfig {
        reference_frequencies_hz: BTreeSet::new(),
        ..AirAbsorptionConfig::default()
    };
    assert_eq!(
        empty_freqs.validate().err(),
        Some(DistanceAirAbsError::EmptyFrequencySet)
    );
}

#[test]
fn spec_evaluates_source_and_computes_deterministic_fingerprint() {
    let mut spec_a = SpatialDistanceAirAbsSpec::default();
    assert!(
        spec_a
            .upsert_source(sample_profile(2, DistanceRolloffModel::Inverse))
            .is_ok()
    );
    assert!(
        spec_a
            .upsert_source(sample_profile(1, DistanceRolloffModel::Linear))
            .is_ok()
    );

    let mut spec_b = SpatialDistanceAirAbsSpec::default();
    assert!(
        spec_b
            .upsert_source(sample_profile(1, DistanceRolloffModel::Linear))
            .is_ok()
    );
    assert!(
        spec_b
            .upsert_source(sample_profile(2, DistanceRolloffModel::Inverse))
            .is_ok()
    );

    let fp_a = match spec_a.fingerprint_fnv1a64() {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let fp_b = match spec_b.fingerprint_fnv1a64() {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(fp_a, fp_b);

    let eval = match spec_a.evaluate_source(2, 10.0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!((eval.distance_gain_linear - 0.1).abs() < 1e-12);
    assert!(eval.distance_attenuation_db < -19.0);
    assert_eq!(eval.air_absorption_db_by_freq_hz.len(), 5);
    assert_eq!(eval.combined_gain_by_freq_hz.len(), 5);

    let g_1k = eval.combined_gain_by_freq_hz.get(&1_000).copied();
    let g_16k = eval.combined_gain_by_freq_hz.get(&16_000).copied();
    assert!(g_1k > g_16k);
}

#[test]
fn source_budget_and_mismatch_are_enforced() {
    let mut spec = SpatialDistanceAirAbsSpec {
        max_source_count: 1,
        ..SpatialDistanceAirAbsSpec::default()
    };
    assert!(
        spec.upsert_source(sample_profile(1, DistanceRolloffModel::Inverse))
            .is_ok()
    );
    assert!(matches!(
        spec.upsert_source(sample_profile(2, DistanceRolloffModel::Linear)),
        Err(DistanceAirAbsError::SourceBudgetExceeded {
            requested: 2,
            max_allowed: 1
        })
    ));

    let mut mismatch = SpatialDistanceAirAbsSpec::default();
    mismatch
        .sources
        .insert(99, sample_profile(1, DistanceRolloffModel::Exponential));
    assert!(matches!(
        mismatch.validate(),
        Err(DistanceAirAbsError::SourceIdMismatch {
            map_key: 99,
            profile_id: 1
        })
    ));
}
