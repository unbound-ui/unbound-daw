use super::{
    EarSide, InterpolationMode, ItdModelError, SourceDirection, WoodworthHeadSpec,
    WoodworthProfileRegistry, build_fractional_delay_tap, compute_woodworth_itd,
    evaluate_azimuth_sweep,
};
use core::f64::consts::PI;

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn woodworth_center_front_and_back_are_zero() {
    let spec = WoodworthHeadSpec::standard_adult_48k();
    let front = match SourceDirection::new(0.0, 0.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    let back = match SourceDirection::new(180.0, 0.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };

    let res_front = match compute_woodworth_itd(&spec, &front) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    let res_back = match compute_woodworth_itd(&spec, &back) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };

    assert_eq!(res_front.leading_ear, EarSide::Center);
    assert_eq!(res_front.delayed_ear, EarSide::Center);
    assert_eq!(res_front.signed_itd_seconds, 0.0);
    assert_eq!(res_back.signed_itd_seconds, 0.0);
    assert_eq!(res_front.left_ear_delay.total_delay_samples, 0.0);
    assert_eq!(res_front.right_ear_delay.total_delay_samples, 0.0);
}

#[test]
fn woodworth_lateral_90_degrees_matches_analytical_formula() {
    let spec = WoodworthHeadSpec::standard_adult_48k();
    let dir = match SourceDirection::new(90.0, 0.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    let res = match compute_woodworth_itd(&spec, &dir) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };

    let radius_m = 0.56 / (2.0 * PI);
    let expected_itd = (radius_m / 343.0) * (1.0 + PI * 0.5);
    assert!(approx_eq(res.signed_itd_seconds, expected_itd, 1.0e-12));
    assert_eq!(res.leading_ear, EarSide::Right);
    assert_eq!(res.delayed_ear, EarSide::Left);
    assert_eq!(res.right_ear_delay.total_delay_samples, 0.0);
    assert!(res.left_ear_delay.total_delay_samples > 30.0);
}

#[test]
fn woodworth_azimuth_is_antisymmetric_left_vs_right() {
    let spec = WoodworthHeadSpec::standard_adult_48k();
    let left_dir = match SourceDirection::new(-45.0, 15.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    let right_dir = match SourceDirection::new(45.0, 15.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };

    let left_res = match compute_woodworth_itd(&spec, &left_dir) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    let right_res = match compute_woodworth_itd(&spec, &right_dir) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };

    assert!(approx_eq(
        left_res.signed_itd_seconds,
        -right_res.signed_itd_seconds,
        1.0e-12
    ));
    assert_eq!(left_res.leading_ear, EarSide::Left);
    assert_eq!(right_res.leading_ear, EarSide::Right);
}

#[test]
fn elevation_zenith_collapses_itd_to_zero() {
    let spec = WoodworthHeadSpec::standard_adult_48k();
    let dir = match SourceDirection::new(90.0, 90.0) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    let res = match compute_woodworth_itd(&spec, &dir) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    assert_eq!(res.signed_itd_seconds, 0.0);
    assert_eq!(res.leading_ear, EarSide::Center);
}

#[test]
fn fractional_delay_interpolation_weights_sum_to_one() {
    let linear = match build_fractional_delay_tap(12.35, InterpolationMode::Linear, 64) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    assert_eq!(linear.integer_samples, 12);
    assert!(approx_eq(linear.fractional_part, 0.35, 1.0e-12));
    assert!(approx_eq(
        linear.interpolation_weights.iter().sum(),
        1.0,
        1.0e-12
    ));

    let cubic = match build_fractional_delay_tap(12.35, InterpolationMode::LagrangeCubic, 64) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    assert_eq!(cubic.interpolation_weights.len(), 4);
    assert!(approx_eq(
        cubic.interpolation_weights.iter().sum(),
        1.0,
        1.0e-12
    ));
    assert_eq!(cubic.required_history_samples, 16);

    let thiran = match build_fractional_delay_tap(12.35, InterpolationMode::ThiranAllpass, 64) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    assert!(thiran.allpass_coeff.is_some());
}

#[test]
fn domain_validation_rejects_invalid_inputs_with_chinese_errors() {
    let bad_circumference =
        WoodworthHeadSpec::new(0.20, 343.0, 48_000.0, 128, InterpolationMode::Linear);
    assert!(matches!(
        bad_circumference,
        Err(ItdModelError::HeadCircumferenceOutOfRange { .. })
    ));
    if let Err(err) = bad_circumference {
        assert!(err.message_zh().contains("头围"));
    }

    let bad_speed = WoodworthHeadSpec::new(0.56, 500.0, 48_000.0, 128, InterpolationMode::Linear);
    assert!(matches!(
        bad_speed,
        Err(ItdModelError::SpeedOfSoundOutOfRange { .. })
    ));

    let bad_nan = WoodworthHeadSpec::new(f64::NAN, 343.0, 48_000.0, 128, InterpolationMode::Linear);
    assert!(matches!(bad_nan, Err(ItdModelError::NonFiniteInput { .. })));

    let bad_budget = build_fractional_delay_tap(64.0, InterpolationMode::LagrangeCubic, 64);
    assert!(matches!(
        bad_budget,
        Err(ItdModelError::DelayBudgetExceeded { .. })
    ));

    let bad_angle = SourceDirection::new(181.0, 0.0);
    assert!(matches!(
        bad_angle,
        Err(ItdModelError::AngleOutOfRange { .. })
    ));
}

#[test]
fn registry_and_sweep_report_are_deterministic() {
    let registry = match WoodworthProfileRegistry::with_standard_presets() {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    let ids = registry.profile_ids();
    assert_eq!(
        ids,
        vec![
            "adult_average_48k".to_string(),
            "adult_large_96k".to_string(),
            "adult_small_44k1".to_string(),
            "cold_air_studio_48k".to_string(),
        ]
    );

    let spec = match registry.get("adult_average_48k") {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    let azimuths = [-90.0, -45.0, 0.0, 45.0, 90.0];
    let r1 = match evaluate_azimuth_sweep(spec, "adult_average_48k", 0.0, &azimuths) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    let r2 = match evaluate_azimuth_sweep(spec, "adult_average_48k", 0.0, &azimuths) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e.message_zh());
            return;
        }
    };
    assert_eq!(r1.sample_count, 5);
    assert_eq!(r1.fingerprint_fnv1a64, r2.fingerprint_fnv1a64);
    assert_eq!(r1.fingerprint_hex().len(), 16);
    assert!(r1.max_abs_itd_microseconds > 600.0);
}
