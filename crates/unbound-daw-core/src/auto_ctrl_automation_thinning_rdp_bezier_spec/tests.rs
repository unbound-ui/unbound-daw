use super::{
    AutomationPoint, ThinningConfig, ThinningError, ThinningPreset, detect_extrema_indices,
    enforce_c1_continuity, format_thinning_summary, rdp_thin_indices, sample_fitted_curve,
    thin_and_fit_automation, validate_curve,
};

fn build_sine_curve(count: usize, cycles: f64) -> Vec<AutomationPoint> {
    let mut points = Vec::with_capacity(count);
    for i in 0..count {
        let ratio = (i as f64) / ((count - 1) as f64);
        let tick = (i as u64) * 10;
        let value = 0.5 + 0.45 * (ratio * cycles * std::f64::consts::TAU).sin();
        points.push(AutomationPoint::new(tick, value));
    }
    points
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let config = ThinningConfig::default();

    let empty_err = validate_curve(&[], &config);
    assert_eq!(empty_err, Err(ThinningError::EmptyInput));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("为空"));
    }

    let single = [AutomationPoint::new(0, 0.5)];
    let single_err = validate_curve(&single, &config);
    assert_eq!(
        single_err,
        Err(ThinningError::InsufficientPoints { count: 1 })
    );

    let non_mono = [
        AutomationPoint::new(100, 0.2),
        AutomationPoint::new(100, 0.8),
    ];
    let mono_err = validate_curve(&non_mono, &config);
    assert_eq!(
        mono_err,
        Err(ThinningError::NonMonotonicTick {
            index: 1,
            previous: 100,
            current: 100,
        })
    );

    let nan_pts = [
        AutomationPoint::new(0, 0.2),
        AutomationPoint::new(50, f64::NAN),
    ];
    assert_eq!(
        validate_curve(&nan_pts, &config),
        Err(ThinningError::NonFiniteValue { index: 1 })
    );
}

#[test]
fn rejects_invalid_config_parameters() {
    let mut cfg = ThinningConfig::default();
    cfg.rdp_epsilon = -0.1;
    assert_eq!(
        cfg.validate(),
        Err(ThinningError::InvalidTolerance { tolerance: -0.1 })
    );

    let mut cfg2 = ThinningConfig::default();
    cfg2.min_value = 1.0;
    cfg2.max_value = 0.5;
    assert_eq!(
        cfg2.validate(),
        Err(ThinningError::InvalidValueRange {
            min_value: 1.0,
            max_value: 0.5,
        })
    );

    let mut cfg3 = ThinningConfig::default();
    cfg3.max_segments = 0;
    assert_eq!(
        cfg3.validate(),
        Err(ThinningError::InvalidMaxSegments { max_segments: 0 })
    );

    let mut cfg4 = ThinningConfig::default();
    cfg4.max_fit_iterations = 0;
    assert_eq!(
        cfg4.validate(),
        Err(ThinningError::InvalidBezierIterationLimit { max_iterations: 0 })
    );
}

#[test]
fn linear_ramp_compresses_to_two_anchors_and_one_segment() {
    let points: Vec<AutomationPoint> = (0..101)
        .map(|i| AutomationPoint::new(i * 10, (i as f64) / 100.0))
        .collect();
    let cfg = ThinningConfig::for_preset(ThinningPreset::Balanced);
    let result = thin_and_fit_automation(&points, &cfg);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert_eq!(res.anchors.len(), 2);
        assert_eq!(res.segments.len(), 1);
        assert!(res.stats.compression_ratio > 0.95);
        assert!(res.stats.max_bezier_error < 1e-6);
        assert_eq!(res.anchor_roles.get(&0).map(String::as_str), Some("起点"));
        assert_eq!(
            res.anchor_roles.get(&1000).map(String::as_str),
            Some("终点")
        );
        let mid = sample_fitted_curve(&res, 500);
        assert!(mid.is_some());
        if let Some(val) = mid {
            assert!((val - 0.5).abs() < 1e-4);
        }
    }
}

#[test]
fn preserves_extrema_and_pinned_points() {
    let points = vec![
        AutomationPoint::new(0, 0.1),
        AutomationPoint::new(100, 0.5),
        AutomationPoint::new(200, 0.9),
        AutomationPoint::pinned(300, 0.6),
        AutomationPoint::new(400, 0.2),
        AutomationPoint::new(500, 0.4),
        AutomationPoint::new(600, 0.8),
    ];
    let extrema = detect_extrema_indices(&points);
    assert!(extrema.contains(&2));
    assert!(extrema.contains(&4));

    let cfg = ThinningConfig::for_preset(ThinningPreset::Aggressive);
    let retained = rdp_thin_indices(&points, &cfg);
    assert!(retained.is_ok());
    if let Ok(indices) = retained {
        assert!(indices.contains(&0));
        assert!(indices.contains(&2));
        assert!(indices.contains(&3));
        assert!(indices.contains(&4));
        assert!(indices.contains(&6));
    }
}

#[test]
fn sine_wave_fitting_respects_error_budget_and_monotonicity() {
    let points = build_sine_curve(241, 2.0);
    let cfg = ThinningConfig::for_preset(ThinningPreset::Balanced);
    let result = thin_and_fit_automation(&points, &cfg);
    assert!(result.is_ok());
    if let Ok(res) = result {
        assert!(res.anchors.len() < points.len());
        assert!(res.stats.compression_ratio > 0.5);
        assert!(res.stats.max_bezier_error <= cfg.bezier_max_error);
        for seg in &res.segments {
            assert!(seg.is_tick_monotonic(32));
        }
        let summary = format_thinning_summary(&res);
        assert!(summary.contains("原始点数：241"));
        assert!(summary.contains("压缩率："));
    }
}

#[test]
fn perpendicular_distance_mode_and_c1_continuity_work() {
    let mut points = build_sine_curve(121, 1.5);
    points[40].pinned = true;
    let mut cfg = ThinningConfig::for_preset(ThinningPreset::Compact);
    cfg.use_vertical_distance = false;
    let result = thin_and_fit_automation(&points, &cfg);
    assert!(result.is_ok());
    if let Ok(mut res) = result {
        assert!(res.stats.preserved_pinned_count >= 1);
        let err = enforce_c1_continuity(&mut res.segments, -1.0, 0.0, 1.0, true);
        assert_eq!(
            err,
            Err(ThinningError::InvalidContinuityTolerance { tolerance: -1.0 })
        );
        let adjusted = enforce_c1_continuity(&mut res.segments, 0.05, 0.0, 1.0, true);
        assert!(adjusted.is_ok());
        for seg in &res.segments {
            assert!(seg.is_tick_monotonic(16));
        }
    }
}
