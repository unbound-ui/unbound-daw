use super::*;
use std::f64::consts::PI;

fn build_sine_cloud(
    count: usize,
    duration_sec: f64,
    cycles: f64,
    amp: f64,
) -> Vec<AutomationPoint> {
    let mut pts = Vec::with_capacity(count);
    for i in 0..count {
        let ratio = if count <= 1 {
            0.0
        } else {
            i as f64 / (count - 1) as f64
        };
        let t = ratio * duration_sec;
        let v = (0.5 + amp * (2.0 * PI * cycles * ratio).sin()).clamp(0.0, 1.0);
        pts.push(AutomationPoint::new(t, v).with_source(RecordingSourceKind::TouchFader));
    }
    pts
}

fn build_linear_cloud(
    count: usize,
    duration_sec: f64,
    start: f64,
    end: f64,
) -> Vec<AutomationPoint> {
    let mut pts = Vec::with_capacity(count);
    for i in 0..count {
        let ratio = if count <= 1 {
            0.0
        } else {
            i as f64 / (count - 1) as f64
        };
        let t = ratio * duration_sec;
        let v = start + (end - start) * ratio;
        pts.push(AutomationPoint::new(t, v).with_source(RecordingSourceKind::MouseDraw));
    }
    pts
}

#[test]
fn test_presets_and_config_validation() {
    let presets = [
        ThinningPresetKind::LosslessMaster,
        ThinningPresetKind::StudioBalanced,
        ThinningPresetKind::LiveTouchSmooth,
        ThinningPresetKind::MidiCcCompact,
        ThinningPresetKind::AggressiveBandwidth,
    ];
    for preset in presets {
        let cfg = ThinningConfig::from_preset(preset);
        assert!(cfg.validate().is_ok());
    }

    let mut bad = ThinningConfig::default();
    bad.epsilon = -0.1;
    let err = bad.validate().err();
    assert!(matches!(
        err,
        Some(ThinningSpecError::InvalidTolerance { .. })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("容差参数"));
    }

    let mut bad_budget = ThinningConfig::default();
    bad_budget.max_output_points = 1;
    assert!(matches!(
        bad_budget.validate(),
        Err(ThinningSpecError::InvalidBudget { .. })
    ));

    let mut bad_tension = ThinningConfig::default();
    bad_tension.tangent_tension = 1.5;
    assert!(matches!(
        bad_tension.validate(),
        Err(ThinningSpecError::InvalidTension { .. })
    ));

    let mut bad_angle = ThinningConfig::default();
    bad_angle.corner_angle_deg = 180.0;
    assert!(matches!(
        bad_angle.validate(),
        Err(ThinningSpecError::InvalidCornerAngle { .. })
    ));

    let mut bad_weight = ThinningConfig::default();
    bad_weight.time_weight = 0.0;
    assert!(matches!(
        bad_weight.validate(),
        Err(ThinningSpecError::InvalidWeight { .. })
    ));
}

#[test]
fn test_parameter_domain_round_trip() {
    let domains = [
        ParameterDomain::unit_linear(),
        ParameterDomain::frequency_hz(20.0, 20000.0),
        ParameterDomain::decibel(-60.0, 6.0),
        ParameterDomain::bipolar_pan(),
        ParameterDomain {
            min_value: 0.0,
            max_value: 10.0,
            scale_kind: ParameterScaleKind::Exponential,
            unit_label: String::from("sec"),
            deadband_ratio: 0.0,
        },
    ];
    for domain in &domains {
        assert!(domain.validate().is_ok());
        for i in 0..=10 {
            let norm = i as f64 / 10.0;
            let raw = domain.denormalize_value(norm);
            let back = domain.normalize_value(raw);
            assert!((back - norm).abs() < 0.02);
        }
    }

    let pan = ParameterDomain::bipolar_pan();
    assert!((pan.normalize_value(0.002) - 0.5).abs() < 1.0e-9);

    let invalid_freq = ParameterDomain::frequency_hz(0.0, 1000.0);
    assert!(matches!(
        invalid_freq.validate(),
        Err(ThinningSpecError::InvalidParameterRange { .. })
    ));
}

#[test]
fn test_sanitize_monotonic_and_duplicates() {
    let mut cfg = ThinningConfig::default();
    cfg.enforce_monotonic_x = true;
    cfg.duplicate_time_epsilon = 0.001;

    let raw = vec![
        AutomationPoint::new(0.0, 0.2),
        AutomationPoint::new(0.5, 0.4),
        AutomationPoint::new(0.5005, 0.6).with_anchor(true),
        AutomationPoint::new(0.25, 0.3),
        AutomationPoint::new(1.0, 0.9),
    ];
    let mut warnings = Vec::new();
    let cleaned = sanitize_point_cloud(&raw, &cfg, &mut warnings);
    assert!(cleaned.is_ok());
    if let Ok(pts) = cleaned {
        assert_eq!(pts.len(), 4);
        assert!(pts[0].time_sec <= pts[1].time_sec);
        assert!(pts[1].time_sec <= pts[2].time_sec);
        assert!(pts[2].time_sec <= pts[3].time_sec);
        assert!((pts[2].value - 0.5).abs() < 1.0e-9);
        assert!(pts[2].is_locked_anchor);
    }
    assert!(
        warnings
            .iter()
            .any(|w| w.kind == AutomationWarningKind::NonMonotonicFixed)
    );
    assert!(
        warnings
            .iter()
            .any(|w| w.kind == AutomationWarningKind::DuplicateTimestampMerged)
    );

    cfg.enforce_monotonic_x = false;
    let err = sanitize_point_cloud(&raw, &cfg, &mut warnings);
    assert!(matches!(
        err,
        Err(ThinningSpecError::NonMonotonicTimestamp { .. })
    ));
}

#[test]
fn test_validate_empty_and_non_finite() {
    let empty: Vec<AutomationPoint> = Vec::new();
    assert!(matches!(
        validate_point_cloud(&empty),
        Err(ThinningSpecError::EmptyPointCloud)
    ));

    let bad = vec![AutomationPoint::new(0.0, f64::NAN)];
    assert!(matches!(
        validate_point_cloud(&bad),
        Err(ThinningSpecError::NonFiniteCoordinate { axis: "value", .. })
    ));
}

#[test]
fn test_outlier_rejection() {
    let domain = ParameterDomain::unit_linear();
    let mut pts = build_linear_cloud(25, 2.5, 0.2, 0.4);
    pts[12].value = 0.99;
    let mut warnings = Vec::new();
    let cleaned = reject_outliers(&pts, &domain, 3.0, &mut warnings);
    assert_eq!(cleaned.len(), 24);
    assert!(
        warnings
            .iter()
            .any(|w| w.kind == AutomationWarningKind::OutlierSuppressed)
    );

    pts[12].is_locked_anchor = true;
    let mut locked_warnings = Vec::new();
    let kept_locked = reject_outliers(&pts, &domain, 3.0, &mut locked_warnings);
    assert_eq!(kept_locked.len(), 25);
}

#[test]
fn test_rdp_collinear_and_peak_retention() {
    let domain = ParameterDomain::unit_linear();
    let line = build_linear_cloud(50, 5.0, 0.1, 0.9);
    let norm = normalize_points(&line, &domain);
    let anchors = BTreeSet::new();
    let kept = rdp_keep_indices(
        &norm,
        0.005,
        MetricDistanceMode::EuclideanNormalized,
        1.0,
        1.0,
        &anchors,
    );
    assert_eq!(kept, vec![0, 49]);

    let mut peaked = line.clone();
    peaked[25].value = 0.98;
    let norm_peak = normalize_points(&peaked, &domain);
    let kept_peak = rdp_keep_indices(
        &norm_peak,
        0.01,
        MetricDistanceMode::VerticalValueOnly,
        1.0,
        1.0,
        &anchors,
    );
    assert!(kept_peak.contains(&25));
    assert!(kept_peak.contains(&0));
    assert!(kept_peak.contains(&49));
}

#[test]
fn test_rdp_monotonic_with_epsilon() {
    let domain = ParameterDomain::unit_linear();
    let sine = build_sine_cloud(200, 4.0, 3.0, 0.4);
    let norm = normalize_points(&sine, &domain);
    let anchors = BTreeSet::new();
    let k_tight = rdp_keep_indices(
        &norm,
        0.002,
        MetricDistanceMode::EuclideanNormalized,
        1.0,
        1.0,
        &anchors,
    );
    let k_mid = rdp_keep_indices(
        &norm,
        0.01,
        MetricDistanceMode::EuclideanNormalized,
        1.0,
        1.0,
        &anchors,
    );
    let k_loose = rdp_keep_indices(
        &norm,
        0.05,
        MetricDistanceMode::EuclideanNormalized,
        1.0,
        1.0,
        &anchors,
    );
    assert!(k_tight.len() >= k_mid.len());
    assert!(k_mid.len() >= k_loose.len());
}

#[test]
fn test_visvalingam_whyatt_reduction() {
    let domain = ParameterDomain::unit_linear();
    let sine = build_sine_cloud(120, 3.0, 2.0, 0.45);
    let norm = normalize_points(&sine, &domain);
    let mut anchors = BTreeSet::new();
    anchors.insert(60);
    let kept = visvalingam_whyatt_keep_indices(&norm, 20, f64::INFINITY, &anchors);
    assert_eq!(kept.len(), 20);
    assert!(kept.contains(&0));
    assert!(kept.contains(&60));
    assert!(kept.contains(&119));
}

#[test]
fn test_radial_prefilter_and_extrema_and_corners() {
    let domain = ParameterDomain::unit_linear();
    let mut pts = build_linear_cloud(40, 4.0, 0.5, 0.5);
    pts[10].value = 1.0;
    pts[20].value = 0.0;
    pts[30].value = 0.9;
    let norm = normalize_points(&pts, &domain);

    let radial = radial_distance_filter(&norm, 0.08, true);
    assert!(radial.len() < pts.len());
    assert_eq!(radial.first().copied(), Some(0));
    assert_eq!(radial.last().copied(), Some(pts.len() - 1));

    let extrema = detect_extrema_indices(&norm);
    assert!(extrema.contains(&10));
    assert!(extrema.contains(&20));
    assert!(extrema.contains(&30));

    let mut cfg = ThinningConfig::default();
    cfg.corner_mode = CornerDetectionMode::Combined;
    cfg.corner_angle_deg = 30.0;
    let corners = detect_corner_anchors(&pts, &norm, &cfg);
    assert!(!corners.is_empty());
    assert!(corners.iter().any(|c| c.index == 10));
}

#[test]
fn test_cubic_bezier_evaluation_split_and_monotonic_x() {
    let seg = CubicBezierSegment {
        start_time: 0.0,
        start_value: 0.0,
        ctrl1_time: 0.3,
        ctrl1_value: 0.8,
        ctrl2_time: 0.7,
        ctrl2_value: 0.2,
        end_time: 1.0,
        end_value: 1.0,
        continuity: ContinuityClass::G1Tangent,
        fit_error: 0.001,
        source_start_idx: 0,
        source_end_idx: 10,
    };
    assert!(seg.is_monotonic_x());
    assert!(matches!(seg.evaluate(0.0), Ok((0.0, 0.0))));
    assert!(matches!(seg.evaluate(1.0), Ok((1.0, 1.0))));
    assert!(matches!(
        seg.evaluate(1.2),
        Err(ThinningSpecError::InvalidCurveParameter { .. })
    ));

    let d1 = seg.derivative(0.5);
    let d2 = seg.second_derivative(0.5);
    assert!(d1.is_ok());
    assert!(d2.is_ok());

    let split = seg.split_at(0.5);
    assert!(split.is_ok());
    if let Ok((left, right)) = split {
        assert!((left.end_time - right.start_time).abs() < 1.0e-12);
        assert!((left.end_value - right.start_value).abs() < 1.0e-12);
        let len_full = seg.approximate_arc_length(64);
        let len_parts = left.approximate_arc_length(32) + right.approximate_arc_length(32);
        assert!((len_full - len_parts).abs() < 0.02);
    }

    let v_mid = seg.evaluate_value_at_time(0.5);
    assert!((0.0..=1.0).contains(&v_mid));
}

#[test]
fn test_bezier_fit_modes_and_continuity() {
    let pts = build_sine_cloud(160, 4.0, 1.5, 0.38);
    let domain = ParameterDomain::unit_linear();
    let modes = [
        BezierFitMode::LinearChord,
        BezierFitMode::QuadraticConstrained,
        BezierFitMode::CubicCatmullRom,
        BezierFitMode::CubicSchneider,
        BezierFitMode::HybridPiecewise,
    ];
    for mode in modes {
        let mut cfg = ThinningConfig::from_preset(ThinningPresetKind::StudioBalanced);
        cfg.bezier_mode = mode;
        cfg.continuity = ContinuityClass::G1Tangent;
        let res = execute_thinning_pipeline("lane_mode", &domain, &pts, &cfg);
        assert!(res.is_ok());
        if let Ok(out) = res {
            assert!(!out.bezier_segments.is_empty());
            for seg in &out.bezier_segments {
                assert!(seg.is_monotonic_x());
            }
            assert!(out.metrics.max_abs_error < 0.12);
        }
    }
}

#[test]
fn test_execute_pipeline_all_algorithms_and_budget() {
    let domain = ParameterDomain::unit_linear();
    let pts = build_sine_cloud(300, 6.0, 3.0, 0.42);
    let algos = [
        ThinningAlgorithmKind::RamerDouglasPeucker,
        ThinningAlgorithmKind::RadialDistance,
        ThinningAlgorithmKind::PerpendicularDistance,
        ThinningAlgorithmKind::VisvalingamWhyatt,
        ThinningAlgorithmKind::HybridRdpBezier,
    ];
    for algo in algos {
        let mut cfg = ThinningConfig::from_preset(ThinningPresetKind::StudioBalanced);
        cfg.algorithm = algo;
        cfg.max_output_points = 40;
        let res = execute_thinning_pipeline("lane_algo", &domain, &pts, &cfg);
        assert!(res.is_ok());
        if let Ok(out) = res {
            assert!(out.reduced_points.len() <= 40);
            assert!(out.metrics.compression_ratio >= 1.0);
            assert!(!out.stage_telemetry.is_empty());
            let summary = format_result_summary_zh(&out);
            assert!(summary.contains("抽稀完成"));
            assert!(summary.contains("压缩比"));
        }
    }
}

#[test]
fn test_flat_region_collapse_and_quantization() {
    let domain = ParameterDomain::unit_linear();
    let pts = build_linear_cloud(80, 4.0, 0.5, 0.5);
    let mut cfg = ThinningConfig::from_preset(ThinningPresetKind::StudioBalanced);
    cfg.quantization_step = 1.0 / 127.0;
    let res = execute_thinning_pipeline("flat_lane", &domain, &pts, &cfg);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert_eq!(out.reduced_points.len(), 2);
        assert!(
            out.warnings
                .iter()
                .any(|w| w.kind == AutomationWarningKind::FlatRegionCollapsed)
        );
        assert!(
            out.warnings
                .iter()
                .any(|w| w.kind == AutomationWarningKind::SteppedSnapApplied)
        );
    }
}

#[test]
fn test_batch_thinning_and_duplicate_detection() {
    let inputs = vec![
        BatchThinningLaneInput {
            lane_id: String::from("volume_main"),
            domain: ParameterDomain::decibel(-60.0, 6.0),
            points: build_sine_cloud(180, 6.0, 1.0, 0.3),
            config_override: None,
        },
        BatchThinningLaneInput {
            lane_id: String::from("cutoff_hz"),
            domain: ParameterDomain::frequency_hz(40.0, 16000.0),
            points: build_sine_cloud(180, 6.0, 2.0, 0.35),
            config_override: Some(ThinningConfig::from_preset(
                ThinningPresetKind::LosslessMaster,
            )),
        },
    ];
    let default_cfg = ThinningConfig::from_preset(ThinningPresetKind::StudioBalanced);
    let batch = execute_batch_thinning(&inputs, &default_cfg);
    assert!(batch.is_ok());
    if let Ok(summary) = batch {
        assert_eq!(summary.lane_results.len(), 2);
        assert_eq!(summary.total_raw_points, 360);
        assert!(summary.total_reduced_points < 360);
        assert!(summary.overall_compression_ratio > 1.0);
        assert!(summary.worst_lane_id.is_some());
        assert!(!summary.grade_distribution.is_empty());

        let guard = ThinningPolicyGuard {
            min_compression_ratio: 1.0,
            max_allowed_error: 0.25,
            max_allowed_rmse: 0.15,
            require_endpoint_lock: true,
            min_quality_grade: QualityGrade::Draft,
            max_points_per_lane: 2048,
        };
        let audit = audit_batch_against_policy(&summary, &guard);
        assert!(audit.compliant);
        assert_eq!(audit.checked_lanes, 2);
        assert_eq!(audit.passed_lanes, 2);
        assert!(audit.violations.is_empty());
    }

    let dup_inputs = vec![inputs[0].clone(), inputs[0].clone()];
    let dup_err = execute_batch_thinning(&dup_inputs, &default_cfg);
    assert!(matches!(
        dup_err,
        Err(ThinningSpecError::DuplicateLaneId { .. })
    ));
}

#[test]
fn test_epsilon_sweep_and_optimal_selection() {
    let domain = ParameterDomain::unit_linear();
    let pts = build_sine_cloud(150, 5.0, 2.0, 0.4);
    let base_cfg = ThinningConfig::from_preset(ThinningPresetKind::StudioBalanced);
    let epsilons = [0.002, 0.008, 0.02, 0.05];
    let sweep = sweep_epsilon_curve("sweep_lane", &domain, &pts, &base_cfg, &epsilons);
    assert!(sweep.is_ok());
    if let Ok(samples) = sweep {
        assert_eq!(samples.len(), 4);
        assert!(samples[0].reduced_count >= samples[3].reduced_count);
        let picked = select_optimal_epsilon_for_error(&samples, 0.06);
        assert!(picked.is_some());
    }
}

#[test]
fn test_compare_diff_and_snapshot_determinism() {
    let domain = ParameterDomain::unit_linear();
    let pts = build_sine_cloud(200, 5.0, 2.0, 0.4);
    let cfg_master = ThinningConfig::from_preset(ThinningPresetKind::LosslessMaster);
    let cfg_studio = ThinningConfig::from_preset(ThinningPresetKind::StudioBalanced);

    let r1 = execute_thinning_pipeline("cmp_lane", &domain, &pts, &cfg_master);
    let r2 = execute_thinning_pipeline("cmp_lane", &domain, &pts, &cfg_studio);
    assert!(r1.is_ok());
    assert!(r2.is_ok());
    if let (Ok(base), Ok(cand)) = (r1, r2) {
        let diff = compare_thinning_results(&base, &cand, 0.08);
        assert!(diff.summary_zh.contains("回归对比"));
        let s1 = build_lane_snapshot(&base);
        let s2 = build_lane_snapshot(&base);
        assert_eq!(s1.checksum_fnv64, s2.checksum_fnv64);
        assert_eq!(s1.schema_version, 1);
    }
}

#[test]
fn test_policy_audit_detects_violations() {
    let domain = ParameterDomain::unit_linear();
    let pts = build_sine_cloud(120, 4.0, 2.0, 0.4);
    let cfg = ThinningConfig::from_preset(ThinningPresetKind::AggressiveBandwidth);
    let inputs = vec![BatchThinningLaneInput {
        lane_id: String::from("strict_lane"),
        domain,
        points: pts,
        config_override: Some(cfg.clone()),
    }];
    let batch = execute_batch_thinning(&inputs, &cfg);
    assert!(batch.is_ok());
    if let Ok(summary) = batch {
        let strict_guard = ThinningPolicyGuard {
            min_compression_ratio: 100.0,
            max_allowed_error: 0.0001,
            max_allowed_rmse: 0.0001,
            require_endpoint_lock: true,
            min_quality_grade: QualityGrade::Master,
            max_points_per_lane: 2,
        };
        let audit = audit_batch_against_policy(&summary, &strict_guard);
        assert!(!audit.compliant);
        assert_eq!(audit.passed_lanes, 0);
        assert!(!audit.violations.is_empty());
    }
}

#[test]
fn test_dense_point_cloud_stress_and_error_bounds() {
    let domain = ParameterDomain::unit_linear();
    let pts = build_sine_cloud(2000, 20.0, 8.0, 0.45);
    let cfg = ThinningConfig::from_preset(ThinningPresetKind::StudioBalanced);
    let res = execute_thinning_pipeline("stress_lane", &domain, &pts, &cfg);
    assert!(res.is_ok());
    if let Ok(out) = res {
        assert!(out.reduced_points.len() < pts.len());
        assert!(out.metrics.compression_ratio > 1.0);
        assert!(out.metrics.estimated_byte_savings > 0);
        assert!(out.metrics.area_preservation_ratio > 0.85);
        assert!(out.metrics.area_preservation_ratio < 1.15);
    }
}
