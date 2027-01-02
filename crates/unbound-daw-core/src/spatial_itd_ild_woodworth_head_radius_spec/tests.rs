use super::{
    EarSide, HeadProfilePreset, HeadShadowModelKind, ItdIldError, WoodworthHeadSpec, sanitize_f64,
};

fn build_adult_spec() -> Result<WoodworthHeadSpec, ItdIldError> {
    WoodworthHeadSpec::from_preset(HeadProfilePreset::StandardAdult, 48000)
}

#[test]
fn woodworth_center_and_rear_have_zero_itd_and_ild() -> Result<(), ItdIldError> {
    let spec = build_adult_spec()?;
    for az in [0.0, 180.0, -180.0] {
        let cue = spec.evaluate_cue(az, 0.0, 4000.0)?;
        assert_eq!(cue.leading_ear, None);
        assert!(cue.itd_microseconds.abs() < 1.0e-6);
        assert!(cue.ild_db.abs() < 1.0e-6);
        assert!((cue.left_gain_linear - cue.right_gain_linear).abs() < 1.0e-9);
    }
    Ok(())
}

#[test]
fn woodworth_max_itd_matches_adult_sphere_formula() -> Result<(), ItdIldError> {
    let spec = build_adult_spec()?;
    let max_us = spec.max_theoretical_itd_us()?;
    let side = spec.evaluate_cue(90.0, 0.0, 4000.0)?;
    assert_eq!(side.leading_ear, Some(EarSide::Right));
    assert!((max_us - 655.805_8).abs() < 0.05);
    assert!((side.itd_microseconds - max_us).abs() < 1.0e-6);
    assert!((side.delay_samples - 31.478_7).abs() < 0.05);
    Ok(())
}

#[test]
fn elevation_reduces_lateral_itd_to_zero_at_zenith() -> Result<(), ItdIldError> {
    let spec = build_adult_spec()?;
    let horizon = spec.evaluate_cue(90.0, 0.0, 4000.0)?;
    let mid_el = spec.evaluate_cue(90.0, 45.0, 4000.0)?;
    let zenith = spec.evaluate_cue(90.0, 90.0, 4000.0)?;
    assert!(horizon.itd_microseconds > mid_el.itd_microseconds);
    assert!(mid_el.itd_microseconds > zenith.itd_microseconds);
    assert!(zenith.itd_microseconds.abs() < 1.0e-6);
    assert_eq!(zenith.leading_ear, None);
    Ok(())
}

#[test]
fn left_right_and_shadow_models_are_consistent() -> Result<(), ItdIldError> {
    let adult = build_adult_spec()?;
    let left_cue = adult.evaluate_cue(-60.0, 0.0, 6000.0)?;
    let right_cue = adult.evaluate_cue(60.0, 0.0, 6000.0)?;
    assert_eq!(left_cue.leading_ear, Some(EarSide::Left));
    assert_eq!(right_cue.leading_ear, Some(EarSide::Right));
    assert!((left_cue.itd_microseconds + right_cue.itd_microseconds).abs() < 1.0e-9);
    assert!((left_cue.ild_db + right_cue.ild_db).abs() < 1.0e-9);

    let mut rayleigh = adult;
    rayleigh.shadow_model = HeadShadowModelKind::RayleighSphereApprox;
    let r_low = rayleigh.evaluate_cue(90.0, 0.0, 150.0)?;
    let r_high = rayleigh.evaluate_cue(90.0, 0.0, 8000.0)?;
    assert!(r_high.ild_db > r_low.ild_db);
    Ok(())
}

#[test]
fn validation_suite_and_deterministic_digest_pass() -> Result<(), ItdIldError> {
    let spec = build_adult_spec()?;
    let r1 = spec.validate_azimuth_suite(200.0, 6000.0, 1.0e-4)?;
    let r2 = spec.validate_azimuth_suite(200.0, 6000.0, 1.0e-4)?;
    assert!(r1.passed);
    assert!(r1.first_quadrant_monotonic);
    assert!(r1.high_freq_exceeds_low_freq_ild);
    assert_eq!(r1.cue_digest_fnv1a64, r2.cue_digest_fnv1a64);
    assert!(r1.peak_abs_ild_db > 10.0);
    Ok(())
}

#[test]
fn sweep_profile_uses_deterministic_btreemap_keys() -> Result<(), ItdIldError> {
    let spec = WoodworthHeadSpec::from_preset(HeadProfilePreset::LargeAdult, 96000)?;
    let profile = spec.build_sweep_profile(
        HeadProfilePreset::LargeAdult,
        &[90, -90, 0, 45, -45],
        0.0,
        5000.0,
    )?;
    let keys: Vec<i32> = profile.entries.keys().copied().collect();
    assert_eq!(keys, vec![-90, -45, 0, 45, 90]);
    assert!(profile.checked_frequencies_hz.contains(&5000));
    Ok(())
}

#[test]
fn error_paths_return_chinese_messages_and_reject_invalid_inputs() {
    let bad_radius = WoodworthHeadSpec {
        head_radius_m: 0.01,
        sound_speed_mps: 343.0,
        sample_rate_hz: 48000,
        shadow_model: HeadShadowModelKind::BrownDudaOnePole,
        shadow_alpha: 0.85,
        lagrange_order: 4,
        max_delay_samples: 512,
    };
    let err = bad_radius.validate();
    assert!(matches!(
        err,
        Err(ItdIldError::InvalidHeadRadiusMeters { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("球头半径"));
    }

    let ok_spec = WoodworthHeadSpec::from_preset(HeadProfilePreset::Compact, 48000);
    assert!(ok_spec.is_ok());
    if let Ok(spec) = ok_spec {
        assert!(matches!(
            spec.evaluate_cue(181.0, 0.0, 1000.0),
            Err(ItdIldError::InvalidAzimuthDeg { .. })
        ));
        assert!(matches!(
            spec.evaluate_cue(0.0, 91.0, 1000.0),
            Err(ItdIldError::InvalidElevationDeg { .. })
        ));
        assert!(matches!(
            spec.evaluate_cue(0.0, 0.0, 10.0),
            Err(ItdIldError::InvalidFrequencyHz { .. })
        ));
        assert!(matches!(
            spec.build_sweep_profile(HeadProfilePreset::Compact, &[], 0.0, 1000.0),
            Err(ItdIldError::EmptyCueTable)
        ));
    }

    let nan_err = sanitize_f64(f64::NAN, "itd");
    assert!(matches!(nan_err, Err(ItdIldError::NonFiniteMetric { .. })));
}
