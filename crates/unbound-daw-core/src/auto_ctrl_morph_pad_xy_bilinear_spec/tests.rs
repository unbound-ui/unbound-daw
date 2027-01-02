use super::*;

fn make_params(entries: &[(&str, f64)]) -> BTreeMap<String, f64> {
    let mut map = BTreeMap::new();
    for (k, v) in entries {
        map.insert((*k).to_string(), *v);
    }
    map
}

fn build_demo_spec() -> Result<MorphPadSpec, MorphPadError> {
    let bounds = MorphPadBounds::new(
        AxisBounds::new("x", -10.0, 10.0)?,
        AxisBounds::new("y", 0.0, 100.0)?,
        0.0,
    )?;
    let presets = vec![
        MorphCornerPreset::new(
            MorphCorner::BottomLeft,
            make_params(&[("cutoff", 200.0), ("resonance", 0.1)]),
        ),
        MorphCornerPreset::new(
            MorphCorner::BottomRight,
            make_params(&[("cutoff", 2200.0), ("resonance", 0.3)]),
        ),
        MorphCornerPreset::new(
            MorphCorner::TopLeft,
            make_params(&[("cutoff", 600.0), ("resonance", 0.7)]),
        ),
        MorphCornerPreset::new(
            MorphCorner::TopRight,
            make_params(&[("cutoff", 4600.0), ("resonance", 0.9)]),
        ),
    ];
    MorphPadSpec::new(bounds, presets)
}

#[test]
fn bilinear_weights_center_and_corners() -> Result<(), MorphPadError> {
    let center = BilinearWeights::from_coord(MorphCoord::new(0.5, 0.5)?)?;
    assert!((center.bottom_left - 0.25).abs() < 1e-12);
    assert!((center.bottom_right - 0.25).abs() < 1e-12);
    assert!((center.top_left - 0.25).abs() < 1e-12);
    assert!((center.top_right - 0.25).abs() < 1e-12);
    assert!((center.sum() - 1.0).abs() < 1e-12);

    for corner in MorphCorner::all() {
        let w = BilinearWeights::from_coord(corner.unit_coord())?;
        assert_eq!(w.dominant_corner(), corner);
        assert!((w.sum() - 1.0).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn evaluate_exact_bilinear_formula() -> Result<(), MorphPadError> {
    let spec = build_demo_spec()?;
    let eval = spec.evaluate(-5.0, 25.0, BoundaryPolicy::Reject)?;
    assert!((eval.coord.x - 0.25).abs() < 1e-12);
    assert!((eval.coord.y - 0.25).abs() < 1e-12);

    let expected_cutoff = 0.5625 * 200.0 + 0.1875 * 2200.0 + 0.1875 * 600.0 + 0.0625 * 4600.0;
    let actual_cutoff = match eval.values.get("cutoff") {
        Some(v) => *v,
        None => {
            return Err(MorphPadError::UnknownParameter {
                name: "cutoff".to_string(),
            });
        }
    };
    assert!((actual_cutoff - expected_cutoff).abs() < 1e-9);
    Ok(())
}

#[test]
fn boundary_policies_reject_clamp_reflect() -> Result<(), MorphPadError> {
    let spec = build_demo_spec()?;
    assert!(matches!(
        spec.evaluate(15.0, 50.0, BoundaryPolicy::Reject),
        Err(MorphPadError::OutOfBounds { axis: "x", .. })
    ));

    let clamped = spec.evaluate(15.0, -20.0, BoundaryPolicy::Clamp)?;
    assert!((clamped.coord.x - 1.0).abs() < 1e-12);
    assert!((clamped.coord.y - 0.0).abs() < 1e-12);

    let reflected = spec.evaluate(15.0, 125.0, BoundaryPolicy::Reflect)?;
    assert!((reflected.coord.x - 0.75).abs() < 1e-12);
    assert!((reflected.coord.y - 0.75).abs() < 1e-12);
    Ok(())
}

#[test]
fn dead_zone_snaps_edges_and_rescales_interior() -> Result<(), MorphPadError> {
    let bounds = MorphPadBounds::new(AxisBounds::unit(), AxisBounds::unit(), 0.1)?;
    let low = bounds.normalize_xy(0.05, 0.95, BoundaryPolicy::Reject)?;
    assert_eq!(low.x, 0.0);
    assert_eq!(low.y, 1.0);

    let mid = bounds.normalize_xy(0.5, 0.3, BoundaryPolicy::Reject)?;
    assert!((mid.x - 0.5).abs() < 1e-12);
    assert!((mid.y - 0.25).abs() < 1e-12);
    Ok(())
}

#[test]
fn rejects_invalid_specs_with_chinese_errors() -> Result<(), MorphPadError> {
    let bad_axis = AxisBounds::new("x", 5.0, 5.0);
    match bad_axis {
        Err(err) => assert!(err.to_string().contains("边界无效")),
        Ok(_) => {
            return Err(MorphPadError::InvalidBounds {
                axis: "x",
                min: "5".to_string(),
                max: "5".to_string(),
            });
        }
    }

    let nan_eval = build_demo_spec()?.evaluate(f64::NAN, 10.0, BoundaryPolicy::Clamp);
    match nan_eval {
        Err(err) => assert!(err.to_string().contains("有限实数")),
        Ok(_) => return Err(MorphPadError::NonFiniteInput { field: "x" }),
    }

    let missing_presets = vec![
        MorphCornerPreset::new(MorphCorner::BottomLeft, make_params(&[("gain", 0.0)])),
        MorphCornerPreset::new(MorphCorner::BottomRight, make_params(&[("gain", 1.0)])),
    ];
    match MorphPadSpec::new(MorphPadBounds::unit(), missing_presets) {
        Err(err) => assert!(err.to_string().contains("缺少角点")),
        Ok(_) => {
            return Err(MorphPadError::MissingCorner {
                corner: MorphCorner::TopLeft.label(),
            });
        }
    }

    let mismatched = vec![
        MorphCornerPreset::new(MorphCorner::BottomLeft, make_params(&[("a", 0.0)])),
        MorphCornerPreset::new(MorphCorner::BottomRight, make_params(&[("a", 1.0)])),
        MorphCornerPreset::new(MorphCorner::TopLeft, make_params(&[("a", 0.5)])),
        MorphCornerPreset::new(MorphCorner::TopRight, make_params(&[("b", 1.0)])),
    ];
    match MorphPadSpec::new(MorphPadBounds::unit(), mismatched) {
        Err(err) => assert!(err.to_string().contains("参数集合与其他角点不一致")),
        Ok(_) => {
            return Err(MorphPadError::InconsistentCornerParameter {
                corner: MorphCorner::TopRight.label(),
                name: "a".to_string(),
            });
        }
    }
    Ok(())
}

#[test]
fn grid_audit_and_parameter_range() -> Result<(), MorphPadError> {
    let spec = build_demo_spec()?;
    let (min_v, max_v) = spec.parameter_range("cutoff")?;
    assert!((min_v - 200.0).abs() < 1e-12);
    assert!((max_v - 4600.0).abs() < 1e-12);

    let report = spec.audit_grid(5, 5, 1e-9)?;
    assert_eq!(report.corner_count, 4);
    assert_eq!(report.parameter_count, 2);
    assert!(report.corners_exact);
    assert_eq!(report.sampled_points, 25);
    assert!(report.max_weight_sum_error < 1e-12);

    assert!(matches!(
        spec.sample_grid(1, 4),
        Err(MorphPadError::InvalidStepCount {
            axis: "x",
            steps: 1
        })
    ));
    Ok(())
}
