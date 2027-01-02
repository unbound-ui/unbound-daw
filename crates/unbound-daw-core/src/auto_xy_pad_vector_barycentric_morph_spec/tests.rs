use std::collections::BTreeMap;

use super::{
    CornerPreset, CornerWeights, MorphWeightModel, ParameterBinding, ParameterBlendMode,
    QuadCorner, QuadGeometry, WeightShapingCurve, XyGestureSmoother, XyMorphTrajectory,
    XyPadMorphError, XyPadMorphSpec, XyPoint, XyTrajectoryKeyframe,
};

fn build_demo_spec(
    quad: QuadGeometry,
    model: MorphWeightModel,
    curve: WeightShapingCurve,
    clamp_outside: bool,
) -> Result<XyPadMorphSpec, String> {
    let mut spec =
        XyPadMorphSpec::new(quad, model, curve, clamp_outside).map_err(|e| e.to_string())?;
    spec.add_binding(
        ParameterBinding::new("cutoff_hz", ParameterBlendMode::Logarithmic, 20.0, 20000.0)
            .map_err(|e| e.to_string())?,
    );
    spec.add_binding(
        ParameterBinding::new("drive", ParameterBlendMode::Linear, 0.0, 1.0)
            .map_err(|e| e.to_string())?,
    );
    spec.add_binding(
        ParameterBinding::new("layer_gain", ParameterBlendMode::EqualPowerGain, 0.0, 1.0)
            .map_err(|e| e.to_string())?,
    );
    spec.add_binding(
        ParameterBinding::new(
            "filter_mode",
            ParameterBlendMode::DiscreteDominant,
            0.0,
            3.0,
        )
        .map_err(|e| e.to_string())?,
    );

    let mut tl = BTreeMap::new();
    tl.insert(String::from("cutoff_hz"), 100.0);
    tl.insert(String::from("drive"), 0.2);
    tl.insert(String::from("layer_gain"), 1.0);
    tl.insert(String::from("filter_mode"), 0.0);
    spec.set_corner_preset(QuadCorner::TopLeft, CornerPreset::new("温暖低通", tl));

    let mut tr = BTreeMap::new();
    tr.insert(String::from("cutoff_hz"), 100.0);
    tr.insert(String::from("drive"), 0.8);
    tr.insert(String::from("layer_gain"), 1.0);
    tr.insert(String::from("filter_mode"), 1.0);
    spec.set_corner_preset(QuadCorner::TopRight, CornerPreset::new("饱和冲击", tr));

    let mut br = BTreeMap::new();
    br.insert(String::from("cutoff_hz"), 10000.0);
    br.insert(String::from("drive"), 1.0);
    br.insert(String::from("layer_gain"), 1.0);
    br.insert(String::from("filter_mode"), 2.0);
    spec.set_corner_preset(QuadCorner::BottomRight, CornerPreset::new("明亮金属", br));

    let mut bl = BTreeMap::new();
    bl.insert(String::from("cutoff_hz"), 10000.0);
    bl.insert(String::from("drive"), 0.0);
    bl.insert(String::from("layer_gain"), 1.0);
    bl.insert(String::from("filter_mode"), 3.0);
    spec.set_corner_preset(QuadCorner::BottomLeft, CornerPreset::new("清澈空气", bl));

    Ok(spec)
}

#[test]
fn test_bilinear_unit_corners_center_and_edges() -> Result<(), String> {
    let spec = build_demo_spec(
        QuadGeometry::unit_square(),
        MorphWeightModel::BilinearUnit,
        WeightShapingCurve::Linear,
        false,
    )?;

    for corner in QuadCorner::all() {
        let vertex = spec.quad.vertex_for(corner);
        let res = spec.evaluate(vertex).map_err(|e| e.to_string())?;
        assert!(!res.clamped_to_boundary);
        assert_eq!(res.dominant_corner, corner);
        for other in QuadCorner::all() {
            let expected = if other == corner { 1.0 } else { 0.0 };
            assert!((res.geometric_weights.weight_for(other) - expected).abs() < 1e-12);
        }
    }

    let center = XyPoint::new_unit(0.5, 0.5).map_err(|e| e.to_string())?;
    let center_res = spec.evaluate(center).map_err(|e| e.to_string())?;
    assert!((center_res.geometric_weights.sum() - 1.0).abs() < 1e-12);
    for corner in QuadCorner::all() {
        assert!((center_res.geometric_weights.weight_for(corner) - 0.25).abs() < 1e-12);
    }

    let cutoff = center_res
        .parameter_values
        .get("cutoff_hz")
        .copied()
        .ok_or_else(|| String::from("缺少 cutoff_hz"))?;
    assert!((cutoff - 1000.0).abs() < 1e-9);

    let drive = center_res
        .parameter_values
        .get("drive")
        .copied()
        .ok_or_else(|| String::from("缺少 drive"))?;
    assert!((drive - 0.5).abs() < 1e-12);

    let top_mid = XyPoint::new_unit(0.25, 1.0).map_err(|e| e.to_string())?;
    let edge_res = spec.evaluate(top_mid).map_err(|e| e.to_string())?;
    assert!((edge_res.geometric_weights.top_left - 0.75).abs() < 1e-12);
    assert!((edge_res.geometric_weights.top_right - 0.25).abs() < 1e-12);
    assert!(edge_res.geometric_weights.bottom_right.abs() < 1e-12);
    assert!(edge_res.geometric_weights.bottom_left.abs() < 1e-12);

    Ok(())
}

#[test]
fn test_wachspress_and_mean_value_linear_precision_on_trapezoid() -> Result<(), String> {
    let trapezoid = QuadGeometry::from_vertices(
        XyPoint { x: 0.2, y: 0.95 },
        XyPoint { x: 0.85, y: 0.9 },
        XyPoint { x: 1.0, y: 0.1 },
        XyPoint { x: 0.0, y: 0.05 },
    )
    .map_err(|e| e.to_string())?;

    let probe_points = [
        XyPoint { x: 0.5, y: 0.5 },
        XyPoint { x: 0.35, y: 0.7 },
        XyPoint { x: 0.72, y: 0.28 },
        XyPoint { x: 0.525, y: 0.925 },
    ];

    for model in [
        MorphWeightModel::WachspressBarycentric,
        MorphWeightModel::MeanValueBarycentric,
    ] {
        let spec = build_demo_spec(trapezoid, model, WeightShapingCurve::Linear, false)?;
        for point in probe_points {
            let res = spec.evaluate(point).map_err(|e| e.to_string())?;
            assert!((res.geometric_weights.sum() - 1.0).abs() < 1e-11);
            for w in res.geometric_weights.as_array() {
                assert!(w >= -1e-12);
            }
            let reconstructed = res.geometric_weights.reconstruct_point(trapezoid);
            assert!(reconstructed.distance_to(point) < 1e-10);
        }
    }

    Ok(())
}

#[test]
fn test_diagonal_triangulated_barycentric_both_splits() -> Result<(), String> {
    let diamond = QuadGeometry::diamond_vector();
    let probe = XyPoint { x: 0.65, y: 0.55 };

    for split_tl_br in [true, false] {
        let spec = build_demo_spec(
            diamond,
            MorphWeightModel::DiagonalTriangulatedBarycentric { split_tl_br },
            WeightShapingCurve::Linear,
            false,
        )?;
        let res = spec.evaluate(probe).map_err(|e| e.to_string())?;
        assert!((res.geometric_weights.sum() - 1.0).abs() < 1e-12);
        let zero_count = res
            .geometric_weights
            .as_array()
            .iter()
            .filter(|w| **w <= 1e-12)
            .count();
        assert!(zero_count >= 1);
        let reconstructed = res.geometric_weights.reconstruct_point(diamond);
        assert!(reconstructed.distance_to(probe) < 1e-12);
    }

    Ok(())
}

#[test]
fn test_equal_power_and_power_focus_shaping_curves() -> Result<(), String> {
    let eq_spec = build_demo_spec(
        QuadGeometry::unit_square(),
        MorphWeightModel::BilinearUnit,
        WeightShapingCurve::EqualPower,
        false,
    )?;
    let probe = XyPoint { x: 0.3, y: 0.7 };
    let eq_res = eq_spec.evaluate(probe).map_err(|e| e.to_string())?;
    let energy: f64 = eq_res.shaped_weights.as_array().iter().map(|g| g * g).sum();
    assert!((energy - 1.0).abs() < 1e-12);

    let center_res = eq_spec
        .evaluate(XyPoint { x: 0.5, y: 0.5 })
        .map_err(|e| e.to_string())?;
    for g in center_res.shaped_weights.as_array() {
        assert!((g - 0.5).abs() < 1e-12);
    }

    let focus_spec = build_demo_spec(
        QuadGeometry::unit_square(),
        MorphWeightModel::BilinearUnit,
        WeightShapingCurve::PowerFocus { exponent: 3.0 },
        false,
    )?;
    let focus_res = focus_spec
        .evaluate(XyPoint { x: 0.2, y: 0.85 })
        .map_err(|e| e.to_string())?;
    assert!(focus_res.shaped_weights.top_left > focus_res.geometric_weights.top_left);
    assert!((focus_res.shaped_weights.sum() - 1.0).abs() < 1e-12);

    Ok(())
}

#[test]
fn test_out_of_bounds_clamping_and_strict_rejection() -> Result<(), String> {
    let diamond = QuadGeometry::diamond_vector();
    let outside = XyPoint { x: 0.95, y: 0.95 };

    let strict_spec = build_demo_spec(
        diamond,
        MorphWeightModel::MeanValueBarycentric,
        WeightShapingCurve::Linear,
        false,
    )?;
    let err = match strict_spec.evaluate(outside) {
        Ok(_) => return Err(String::from("严格模式下外部坐标应当返回错误")),
        Err(e) => e,
    };
    assert!(matches!(err, XyPadMorphError::PointOutsideQuad { .. }));
    assert!(err.to_string().contains("控制面外部"));

    let clamp_spec = build_demo_spec(
        diamond,
        MorphWeightModel::MeanValueBarycentric,
        WeightShapingCurve::Linear,
        true,
    )?;
    let clamped_res = clamp_spec.evaluate(outside).map_err(|e| e.to_string())?;
    assert!(clamped_res.clamped_to_boundary);
    assert!((clamped_res.effective_point.x - 0.75).abs() < 1e-12);
    assert!((clamped_res.effective_point.y - 0.75).abs() < 1e-12);
    assert!((clamped_res.geometric_weights.top_left - 0.5).abs() < 1e-12);
    assert!((clamped_res.geometric_weights.top_right - 0.5).abs() < 1e-12);

    Ok(())
}

#[test]
fn test_quad_geometry_validation_rejects_concave_and_degenerate() -> Result<(), String> {
    let concave = QuadGeometry::from_vertices(
        XyPoint { x: 0.0, y: 1.0 },
        XyPoint { x: 1.0, y: 1.0 },
        XyPoint { x: 0.2, y: 0.8 },
        XyPoint { x: 0.0, y: 0.0 },
    );
    match concave {
        Ok(_) => return Err(String::from("凹四边形应当被拒绝")),
        Err(err) => {
            assert!(matches!(err, XyPadMorphError::InvalidQuadGeometry { .. }));
            assert!(err.to_string().contains("严格凸多边形"));
        }
    }

    let collinear = QuadGeometry::from_vertices(
        XyPoint { x: 0.0, y: 0.0 },
        XyPoint { x: 0.5, y: 0.0 },
        XyPoint { x: 1.0, y: 0.0 },
        XyPoint { x: 0.5, y: 1.0 },
    );
    match collinear {
        Ok(_) => return Err(String::from("三点共线退化四边形应当被拒绝")),
        Err(err) => {
            assert!(matches!(err, XyPadMorphError::InvalidQuadGeometry { .. }));
            assert!(err.to_string().contains("三点共线"));
        }
    }

    let nan_res = XyPoint::new_unit(f64::NAN, 0.5);
    assert!(matches!(
        nan_res,
        Err(XyPadMorphError::NonFiniteCoordinate { .. })
    ));

    let clamped = XyPoint {
        x: 1.8,
        y: f64::NEG_INFINITY,
    }
    .clamped_unit();
    assert!((clamped.x - 1.0).abs() < 1e-12);
    assert!(clamped.y.abs() < 1e-12);

    Ok(())
}

#[test]
fn test_snapshots_and_interpolation_workflow() -> Result<(), String> {
    let mut spec = build_demo_spec(
        QuadGeometry::unit_square(),
        MorphWeightModel::BilinearUnit,
        WeightShapingCurve::Linear,
        true,
    )?;

    spec.register_snapshot("主歌", XyPoint { x: 0.0, y: 1.0 })
        .map_err(|e| e.to_string())?;
    spec.register_snapshot("副歌", XyPoint { x: 1.0, y: 0.0 })
        .map_err(|e| e.to_string())?;

    let verse = spec.evaluate_snapshot("主歌").map_err(|e| e.to_string())?;
    assert_eq!(verse.dominant_corner, QuadCorner::TopLeft);

    let mid = spec
        .interpolate_snapshots("主歌", "副歌", 0.5)
        .map_err(|e| e.to_string())?;
    assert!((mid.effective_point.x - 0.5).abs() < 1e-12);
    assert!((mid.effective_point.y - 0.5).abs() < 1e-12);

    let missing = spec.evaluate_snapshot("不存在快照");
    match missing {
        Ok(_) => return Err(String::from("未知快照名应当返回错误")),
        Err(err) => {
            assert!(matches!(err, XyPadMorphError::UnknownSnapshotName { .. }));
            assert!(err.to_string().contains("未找到名为"));
        }
    }

    Ok(())
}

#[test]
fn test_gesture_smoother_and_trajectory_sampling() -> Result<(), String> {
    let spec = build_demo_spec(
        QuadGeometry::unit_square(),
        MorphWeightModel::WachspressBarycentric,
        WeightShapingCurve::Linear,
        true,
    )?;

    let mut smoother =
        XyGestureSmoother::new(XyPoint { x: 0.0, y: 0.0 }, 0.5).map_err(|e| e.to_string())?;
    let step1 = smoother
        .step(XyPoint { x: 1.0, y: 1.0 })
        .map_err(|e| e.to_string())?;
    assert!((step1.x - 0.5).abs() < 1e-12);
    assert!((step1.y - 0.5).abs() < 1e-12);
    let step2 = smoother
        .step(XyPoint { x: 1.0, y: 1.0 })
        .map_err(|e| e.to_string())?;
    assert!((step2.x - 0.75).abs() < 1e-12);
    assert!((smoother.current().y - 0.75).abs() < 1e-12);
    smoother
        .reset(XyPoint { x: 0.2, y: 0.4 })
        .map_err(|e| e.to_string())?;
    assert!((smoother.current().x - 0.2).abs() < 1e-12);

    let bad_smoother = XyGestureSmoother::new(XyPoint { x: 0.0, y: 0.0 }, 0.0);
    assert!(matches!(
        bad_smoother,
        Err(XyPadMorphError::InvalidSmoothingRate { .. })
    ));

    let trajectory = XyMorphTrajectory::new(vec![
        XyTrajectoryKeyframe {
            beat_position: 0.0,
            point: XyPoint { x: 0.0, y: 1.0 },
        },
        XyTrajectoryKeyframe {
            beat_position: 4.0,
            point: XyPoint { x: 1.0, y: 0.0 },
        },
    ])
    .map_err(|e| e.to_string())?;
    assert_eq!(trajectory.keyframes().len(), 2);

    let before = trajectory
        .sample_point_at_beat(-1.0)
        .map_err(|e| e.to_string())?;
    assert!((before.y - 1.0).abs() < 1e-12);
    let after = trajectory
        .sample_point_at_beat(8.0)
        .map_err(|e| e.to_string())?;
    assert!((after.x - 1.0).abs() < 1e-12);

    let eval_mid = trajectory
        .evaluate_at_beat(&spec, 2.0)
        .map_err(|e| e.to_string())?;
    assert!((eval_mid.effective_point.x - 0.5).abs() < 1e-12);
    assert!((eval_mid.effective_point.y - 0.5).abs() < 1e-12);

    let empty_err = XyMorphTrajectory::new(Vec::new());
    assert!(matches!(empty_err, Err(XyPadMorphError::EmptyTrajectory)));

    let disorder_err = XyMorphTrajectory::new(vec![
        XyTrajectoryKeyframe {
            beat_position: 4.0,
            point: XyPoint { x: 0.0, y: 0.0 },
        },
        XyTrajectoryKeyframe {
            beat_position: 2.0,
            point: XyPoint { x: 1.0, y: 1.0 },
        },
    ]);
    assert!(matches!(
        disorder_err,
        Err(XyPadMorphError::InvalidTrajectoryOrder { .. })
    ));

    Ok(())
}

#[test]
fn test_diagnostics_zh_and_error_variants() -> Result<(), String> {
    let spec = build_demo_spec(
        QuadGeometry::unit_square(),
        MorphWeightModel::MeanValueBarycentric,
        WeightShapingCurve::Linear,
        true,
    )?;

    let report = spec
        .diagnose_zh(XyPoint { x: 0.85, y: 0.15 })
        .map_err(|e| e.to_string())?;
    assert_eq!(report.dominant_corner_zh, "右下角 C");
    assert!(report.partition_of_unity_error < 1e-12);
    assert!(report.linear_precision_error < 1e-12);
    assert!((report.equal_power_energy_sum - 1.0).abs() < 1e-12);
    assert!(report.summary_zh.contains("主导角点：右下角 C"));

    let bad_log = ParameterBinding::new("freq", ParameterBlendMode::Logarithmic, 0.0, 1000.0);
    assert!(matches!(
        bad_log,
        Err(XyPadMorphError::InvalidParameterValue { .. })
    ));

    let bad_curve = WeightShapingCurve::PowerFocus { exponent: -1.0 }.validate();
    assert!(matches!(
        bad_curve,
        Err(XyPadMorphError::InvalidMorphCurve { .. })
    ));

    let bad_weights = CornerWeights {
        top_left: 0.0,
        top_right: 0.0,
        bottom_right: 0.0,
        bottom_left: 0.0,
    }
    .normalized();
    assert!(matches!(
        bad_weights,
        Err(XyPadMorphError::InvalidWeightSum { .. })
    ));

    let mut incomplete_spec = XyPadMorphSpec::new(
        QuadGeometry::unit_square(),
        MorphWeightModel::BilinearUnit,
        WeightShapingCurve::Linear,
        false,
    )
    .map_err(|e| e.to_string())?;
    incomplete_spec.add_binding(
        ParameterBinding::new("mix", ParameterBlendMode::Linear, 0.0, 1.0)
            .map_err(|e| e.to_string())?,
    );
    assert!(matches!(
        incomplete_spec.validate(),
        Err(XyPadMorphError::EmptyCornerPreset { .. })
    ));

    for corner in QuadCorner::all() {
        incomplete_spec.set_corner_preset(corner, CornerPreset::new("空预设", BTreeMap::new()));
    }
    assert!(matches!(
        incomplete_spec.validate(),
        Err(XyPadMorphError::MissingCornerParameter { .. })
    ));

    Ok(())
}
