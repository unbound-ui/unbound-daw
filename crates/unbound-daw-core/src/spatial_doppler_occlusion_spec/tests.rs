use super::*;

#[test]
fn clear_path_produces_full_cutoff_and_zero_attenuation() {
    let spec = OcclusionSpec::default();
    let result = evaluate_occlusion(&[], &spec, 48_000);
    assert!(result.is_ok());
    if let Ok(eval) = result {
        assert!((eval.occlusion_factor - 0.0).abs() < 1e-12);
        assert!((eval.effective_transmission - 1.0).abs() < 1e-12);
        assert!((eval.lowpass_cutoff_hz - 20_000.0).abs() < 1e-6);
        assert!((eval.attenuation_db - 0.0).abs() < 1e-12);
        assert!((eval.gain_linear - 1.0).abs() < 1e-12);
        assert_eq!(eval.layer_count, 0);
        assert!(!eval.is_fully_occluded);
    }
}

#[test]
fn occlusion_cutoff_is_capped_by_nyquist_safety_factor() {
    let spec = OcclusionSpec::default();
    let result = evaluate_occlusion_factor(0.0, &spec, 16_000);
    assert!(result.is_ok());
    if let Ok(eval) = result {
        assert!((eval.lowpass_cutoff_hz - 7_200.0).abs() < 1e-6);
    }
}

#[test]
fn concrete_layers_monotonically_reduce_cutoff_and_gain() {
    let spec = OcclusionSpec::default();
    let one_layer = [ObstacleLayer::new(ObstacleMaterial::Concrete, 0.25, 1.0)];
    let two_layers = [
        ObstacleLayer::new(ObstacleMaterial::Concrete, 0.25, 1.0),
        ObstacleLayer::new(ObstacleMaterial::Brick, 0.30, 1.0),
    ];

    let r1 = evaluate_occlusion(&one_layer, &spec, 48_000);
    let r2 = evaluate_occlusion(&two_layers, &spec, 48_000);
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok(e1), Ok(e2)) = (r1, r2) {
        assert!(e2.occlusion_factor >= e1.occlusion_factor);
        assert!(e2.lowpass_cutoff_hz <= e1.lowpass_cutoff_hz);
        assert!(e2.attenuation_db <= e1.attenuation_db);
        assert!(e2.gain_linear <= e1.gain_linear);
        assert!(e2.lowpass_cutoff_hz >= spec.min_cutoff_hz);
        assert!(e2.attenuation_db >= -spec.max_attenuation_db);
    }
}

#[test]
fn partial_coverage_scales_layer_occlusion_smoothly() {
    let spec = OcclusionSpec::default();
    let half = [ObstacleLayer::new(ObstacleMaterial::Wood, 0.5, 0.5)];
    let full = [ObstacleLayer::new(ObstacleMaterial::Wood, 0.5, 1.0)];

    let r_half = evaluate_occlusion(&half, &spec, 48_000);
    let r_full = evaluate_occlusion(&full, &spec, 48_000);
    assert!(r_half.is_ok() && r_full.is_ok());
    if let (Ok(e_half), Ok(e_full)) = (r_half, r_full) {
        assert!(e_half.occlusion_factor > 0.0);
        assert!(e_half.occlusion_factor < e_full.occlusion_factor);
        assert!(e_half.lowpass_cutoff_hz > e_full.lowpass_cutoff_hz);
    }
}

#[test]
fn too_many_obstacle_layers_returns_chinese_error() {
    let spec = OcclusionSpec::default();
    let layers = vec![ObstacleLayer::new(ObstacleMaterial::Glass, 0.1, 1.0); 17];
    let result = evaluate_occlusion(&layers, &spec, 48_000);
    assert!(matches!(
        result,
        Err(SpatialDopplerOcclusionError::TooManyObstacleLayers {
            count: 17,
            max_allowed: 16
        })
    ));
    if let Err(err) = result {
        assert!(err.message_zh().contains("障碍物"));
        assert!(err.to_string().contains("17"));
    }
}

#[test]
fn approaching_and_receding_source_shift_pitch_ratio_correctly() {
    let spec = DopplerSpec::default();
    let listener_pos = Vec3::zero();
    let listener_vel = Vec3::zero();
    let source_pos = Vec3::new(10.0, 0.0, 0.0);

    let approaching = evaluate_doppler(
        source_pos,
        Vec3::new(-34.3, 0.0, 0.0),
        listener_pos,
        listener_vel,
        &spec,
        48_000,
    );
    let receding = evaluate_doppler(
        source_pos,
        Vec3::new(34.3, 0.0, 0.0),
        listener_pos,
        listener_vel,
        &spec,
        48_000,
    );
    assert!(approaching.is_ok() && receding.is_ok());
    if let (Ok(app), Ok(rec)) = (approaching, receding) {
        assert!(app.pitch_ratio > 1.0);
        assert!(rec.pitch_ratio < 1.0);
        assert!(app.delay_rate_samples_per_sample < 0.0);
        assert!(rec.delay_rate_samples_per_sample > 0.0);
        assert!(!app.velocity_clamped);
        assert!(!rec.velocity_clamped);
    }
}

#[test]
fn supersonic_velocity_is_clamped_without_nan() {
    let spec = DopplerSpec::default();
    let result = evaluate_doppler(
        Vec3::new(5.0, 0.0, 0.0),
        Vec3::new(-5_000.0, 0.0, 0.0),
        Vec3::zero(),
        Vec3::zero(),
        &spec,
        48_000,
    );
    assert!(result.is_ok());
    if let Ok(eval) = result {
        assert!(eval.velocity_clamped);
        assert!(eval.pitch_ratio.is_finite());
        assert!(eval.clamped_source_speed_mps <= spec.max_source_speed_mps + 1e-9);
        assert!(eval.pitch_ratio >= spec.min_pitch_ratio);
        assert!(eval.pitch_ratio <= spec.max_pitch_ratio);
    }
}

#[test]
fn coincident_source_and_listener_produce_unity_doppler_ratio() {
    let spec = DopplerSpec::default();
    let pos = Vec3::new(1.0, 2.0, 3.0);
    let result = evaluate_doppler(
        pos,
        Vec3::new(20.0, 0.0, 0.0),
        pos,
        Vec3::zero(),
        &spec,
        48_000,
    );
    assert!(result.is_ok());
    if let Ok(eval) = result {
        assert!((eval.pitch_ratio - 1.0).abs() < 1e-12);
        assert!((eval.delay_rate_samples_per_sample - 0.0).abs() < 1e-12);
    }
}

#[test]
fn non_finite_inputs_and_invalid_specs_are_rejected_in_chinese() {
    let occ_spec = OcclusionSpec::default();
    let dop_spec = DopplerSpec::default();

    let nan_occ = evaluate_occlusion_factor(f64::NAN, &occ_spec, 48_000);
    assert!(matches!(
        nan_occ,
        Err(SpatialDopplerOcclusionError::NonFiniteValue { .. })
    ));

    let bad_sr = evaluate_occlusion(&[], &occ_spec, 4_000);
    assert!(matches!(
        bad_sr,
        Err(SpatialDopplerOcclusionError::InvalidSampleRate {
            sample_rate_hz: 4_000
        })
    ));

    let bad_cutoff = OcclusionSpec {
        min_cutoff_hz: 8_000.0,
        max_cutoff_hz: 2_000.0,
        ..OcclusionSpec::default()
    };
    assert!(matches!(
        bad_cutoff.validate(48_000),
        Err(SpatialDopplerOcclusionError::InvalidCutoffOrder { .. })
    ));

    let bad_speed = DopplerSpec {
        speed_of_sound_mps: 10.0,
        ..DopplerSpec::default()
    };
    assert!(matches!(
        bad_speed.validate(),
        Err(SpatialDopplerOcclusionError::SpeedOfSoundOutOfRange { .. })
    ));

    let inf_pos = evaluate_doppler(
        Vec3::new(f64::INFINITY, 0.0, 0.0),
        Vec3::zero(),
        Vec3::zero(),
        Vec3::zero(),
        &dop_spec,
        48_000,
    );
    assert!(matches!(
        inf_pos,
        Err(SpatialDopplerOcclusionError::NonFiniteValue { .. })
    ));
}

#[test]
fn combined_evaluation_produces_deterministic_fingerprint_and_counts() {
    let occ_spec = OcclusionSpec::default();
    let dop_spec = DopplerSpec::default();
    let layers = [
        ObstacleLayer::new(ObstacleMaterial::Drywall, 0.15, 1.0),
        ObstacleLayer::new(ObstacleMaterial::Glass, 0.02, 0.8),
        ObstacleLayer::new(ObstacleMaterial::Drywall, 0.10, 0.5),
    ];

    let r1 = evaluate_combined(
        &layers,
        Vec3::new(8.0, 2.0, 0.0),
        Vec3::new(-12.0, 0.0, 0.0),
        Vec3::zero(),
        Vec3::new(1.0, 0.0, 0.0),
        &occ_spec,
        &dop_spec,
        48_000,
    );
    let r2 = evaluate_combined(
        &layers,
        Vec3::new(8.0, 2.0, 0.0),
        Vec3::new(-12.0, 0.0, 0.0),
        Vec3::zero(),
        Vec3::new(1.0, 0.0, 0.0),
        &occ_spec,
        &dop_spec,
        48_000,
    );
    assert!(r1.is_ok() && r2.is_ok());
    if let (Ok(s1), Ok(s2)) = (r1, r2) {
        assert_eq!(s1.fingerprint_fnv1a64, s2.fingerprint_fnv1a64);
        assert_eq!(
            s1.material_layer_counts.get(&ObstacleMaterial::Drywall),
            Some(&2)
        );
        assert_eq!(
            s1.material_layer_counts.get(&ObstacleMaterial::Glass),
            Some(&1)
        );
        assert_eq!(ObstacleMaterial::all().len(), 8);
    }
}

#[test]
fn denormal_and_negative_zero_are_flushed_to_positive_zero() {
    let flushed_neg = sanitize_zero(-0.0);
    let flushed_tiny = sanitize_zero(1.0e-25);
    assert_eq!(flushed_neg.to_bits(), 0.0_f64.to_bits());
    assert_eq!(flushed_tiny.to_bits(), 0.0_f64.to_bits());
    assert_eq!(sanitize_zero(f64::NAN), 0.0);
}
