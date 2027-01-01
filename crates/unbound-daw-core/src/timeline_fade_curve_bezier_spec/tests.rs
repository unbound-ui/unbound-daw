use super::*;

#[test]
fn bezier_control_point_validation_rejects_out_of_range() {
    assert!(matches!(
        BezierControlPoints::new(-0.1, 0.2, 0.8, 0.8),
        Err(FadeCurveError::InvalidControlPoint { axis: "x1", .. })
    ));
    assert!(matches!(
        BezierControlPoints::new(0.2, 1.2, 0.8, 0.8),
        Err(FadeCurveError::InvalidControlPoint { axis: "y1", .. })
    ));
    assert!(matches!(
        BezierControlPoints::new(0.2, 0.2, f64::NAN, 0.8),
        Err(FadeCurveError::InvalidControlPoint { axis: "x2", .. })
    ));
    assert!(matches!(
        BezierControlPoints::new(0.2, 0.2, 0.8, f64::INFINITY),
        Err(FadeCurveError::InvalidControlPoint { axis: "y2", .. })
    ));
}

#[test]
fn bezier_endpoints_and_monotonic_presets() {
    let presets = [
        FadeCurvePreset::Linear,
        FadeCurvePreset::EqualPower,
        FadeCurvePreset::Exponential,
        FadeCurvePreset::Logarithmic,
        FadeCurvePreset::SCurve,
        FadeCurvePreset::CustomBezier,
    ];
    for preset in presets {
        let cp = BezierControlPoints::from_preset(preset);
        let start = cp.evaluate_gain(0.0, FadeDirection::FadeIn);
        let end = cp.evaluate_gain(1.0, FadeDirection::FadeIn);
        assert_eq!(start, Ok(0.0));
        assert_eq!(end, Ok(1.0));

        let mut prev = -1.0;
        for step in 0..=32 {
            let t = step as f64 / 32.0;
            let gain = match cp.evaluate_gain(t, FadeDirection::FadeIn) {
                Ok(v) => v,
                Err(err) => return assert!(false, "{err}"),
            };
            assert!(gain >= prev - 1e-9);
            prev = gain;
        }
    }
}

#[test]
fn fade_in_and_fade_out_are_complementary_for_bezier() {
    let cp = match BezierControlPoints::new(0.42, 0.0, 0.58, 1.0) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    for step in 0..=20 {
        let t = step as f64 / 20.0;
        let fade_in = match cp.evaluate_gain(t, FadeDirection::FadeIn) {
            Ok(v) => v,
            Err(err) => return assert!(false, "{err}"),
        };
        let fade_out = match cp.evaluate_gain(t, FadeDirection::FadeOut) {
            Ok(v) => v,
            Err(err) => return assert!(false, "{err}"),
        };
        assert!((fade_in + fade_out - 1.0).abs() < 1e-12);
    }
}

#[test]
fn equal_power_crossfade_preserves_unit_power() {
    let pair = match CrossfadePairSpec::equal_power(48_000, 48_000) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let deviation = match pair.verify_equal_power_tolerance(101, 1e-12) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(deviation <= 1e-12);

    let mid = match pair.evaluate_gains(0.5) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let expected = std::f64::consts::FRAC_1_SQRT_2;
    assert!((mid.out_gain() - expected).abs() < 1e-12);
    assert!((mid.in_gain() - expected).abs() < 1e-12);
    assert!((mid.total_power() - 1.0).abs() < 1e-12);
}

#[test]
fn linear_crossfade_fails_equal_power_tolerance() {
    let fade_out = match FadeSegmentSpec::from_preset(
        FadeDirection::FadeOut,
        FadeCurvePreset::Linear,
        24_000,
        48_000,
    ) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let fade_in = match FadeSegmentSpec::from_preset(
        FadeDirection::FadeIn,
        FadeCurvePreset::Linear,
        24_000,
        48_000,
    ) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let pair = match CrossfadePairSpec::new(fade_out, fade_in, false) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let mid = match pair.evaluate_gains(0.5) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!((mid.amplitude_sum() - 1.0).abs() < 1e-12);
    assert!((mid.total_power() - 0.5).abs() < 1e-12);
    assert!(matches!(
        pair.verify_equal_power_tolerance(17, 0.05),
        Err(FadeCurveError::EqualPowerDeviationExceeded { .. })
    ));
}

#[test]
fn fade_segment_lookup_table_and_sample_bounds() {
    let seg = match FadeSegmentSpec::from_preset(
        FadeDirection::FadeIn,
        FadeCurvePreset::SCurve,
        4_800,
        48_000,
    ) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!((seg.duration_seconds() - 0.1).abs() < 1e-12);
    assert_eq!(seg.evaluate_at_sample(0), Ok(0.0));
    assert_eq!(seg.evaluate_at_sample(4_800), Ok(1.0));
    assert!(matches!(
        seg.evaluate_at_sample(4_801),
        Err(FadeCurveError::SampleOffsetOutOfRange { .. })
    ));
    let lut = match seg.build_lookup_table(16) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(lut.len(), 16);
    assert_eq!(lut.first().copied(), Some(0.0));
    assert_eq!(lut.last().copied(), Some(1.0));
    assert!(matches!(
        seg.build_lookup_table(1),
        Err(FadeCurveError::InvalidLookupSteps { value: 1 })
    ));
}

#[test]
fn crossfade_pair_validation_errors_are_chinese() {
    let out_a = match FadeSegmentSpec::from_preset(
        FadeDirection::FadeOut,
        FadeCurvePreset::Linear,
        1_000,
        48_000,
    ) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let in_short = match FadeSegmentSpec::from_preset(
        FadeDirection::FadeIn,
        FadeCurvePreset::Linear,
        500,
        48_000,
    ) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let in_rate = match FadeSegmentSpec::from_preset(
        FadeDirection::FadeIn,
        FadeCurvePreset::Linear,
        1_000,
        44_100,
    ) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };

    let err_dir = CrossfadePairSpec::new(in_short, out_a, false);
    assert!(matches!(err_dir, Err(FadeCurveError::DirectionMismatch)));
    if let Err(err) = err_dir {
        assert!(err.to_string().contains("交叉淡化方向不匹配"));
    }

    let err_dur = CrossfadePairSpec::new(out_a, in_short, false);
    assert!(matches!(
        err_dur,
        Err(FadeCurveError::CrossfadeDurationMismatch { .. })
    ));
    if let Err(err) = err_dur {
        assert!(err.to_string().contains("采样时长不一致"));
    }

    let err_rate = CrossfadePairSpec::new(out_a, in_rate, false);
    assert!(matches!(
        err_rate,
        Err(FadeCurveError::CrossfadeSampleRateMismatch { .. })
    ));
    if let Err(err) = err_rate {
        assert!(err.to_string().contains("采样率不一致"));
    }
}

#[test]
fn db_conversion_roundtrip_and_floor() {
    let floor = default_min_gain_db();
    assert_eq!(floor, -60.0);
    assert_eq!(linear_gain_to_db(0.0, floor), Ok(floor));
    assert_eq!(db_to_linear_gain(floor, floor), Ok(0.0));
    assert_eq!(db_to_linear_gain(-72.0, floor), Ok(0.0));
    let db = match linear_gain_to_db(0.5, floor) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    let gain = match db_to_linear_gain(db, floor) {
        Ok(v) => v,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!((gain - 0.5).abs() < 1e-12);
    assert!(matches!(
        linear_gain_to_db(0.5, 0.0),
        Err(FadeCurveError::InvalidGainFloorDb { .. })
    ));
}
