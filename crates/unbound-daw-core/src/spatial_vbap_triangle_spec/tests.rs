use super::{GainNormalization, SpeakerNode, VbapSpecError, VbapTriangulationSpec, Vec3};

fn octahedron_speakers() -> Vec<SpeakerNode> {
    vec![
        SpeakerNode::new(1, Vec3::new(1.0, 0.0, 0.0)),
        SpeakerNode::new(2, Vec3::new(-1.0, 0.0, 0.0)),
        SpeakerNode::new(3, Vec3::new(0.0, 1.0, 0.0)),
        SpeakerNode::new(4, Vec3::new(0.0, -1.0, 0.0)),
        SpeakerNode::new(5, Vec3::new(0.0, 0.0, 1.0)),
        SpeakerNode::new(6, Vec3::new(0.0, 0.0, -1.0)),
    ]
}

fn atmos_714_speakers() -> Result<Vec<SpeakerNode>, String> {
    let entries: [(u16, f64, f64); 12] = [
        (1, -30.0, 0.0),
        (2, 30.0, 0.0),
        (3, 0.0, 0.0),
        (4, -90.0, 0.0),
        (5, 90.0, 0.0),
        (6, -135.0, 0.0),
        (7, 135.0, 0.0),
        (8, -45.0, 45.0),
        (9, 45.0, 45.0),
        (10, -135.0, 45.0),
        (11, 135.0, 45.0),
        (12, 0.0, 90.0),
    ];
    let mut nodes = Vec::with_capacity(entries.len());
    for (id, az, el) in entries {
        let dir = Vec3::from_spherical_deg(az, el).map_err(|e| e.to_string())?;
        nodes.push(SpeakerNode::new(id, dir));
    }
    Ok(nodes)
}

#[test]
fn octahedron_builds_eight_triplets_with_full_solid_angle() -> Result<(), String> {
    let spec = VbapTriangulationSpec::build(&octahedron_speakers()).map_err(|e| e.to_string())?;
    assert_eq!(spec.triplets().len(), 8);
    let report = spec
        .validate_layout_coverage(16, 9)
        .map_err(|e| e.to_string())?;
    assert_eq!(report.uncovered_samples, 0);
    let expected_sr = 4.0 * std::f64::consts::PI;
    assert!((report.total_solid_angle_sr - expected_sr).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn pan_on_speaker_axis_yields_unit_gain_only_on_that_speaker() -> Result<(), String> {
    let spec = VbapTriangulationSpec::build(&octahedron_speakers()).map_err(|e| e.to_string())?;
    let res = spec
        .pan_strict(Vec3::new(0.0, 1.0, 0.0), GainNormalization::ConstantPower)
        .map_err(|e| e.to_string())?;
    assert!(res.exact_coverage);
    assert!((res.gains[2] - 1.0).abs() < 1.0e-9);
    for (idx, g) in res.gains.iter().enumerate() {
        if idx != 2 {
            assert!(g.abs() < 1.0e-9);
        }
    }
    Ok(())
}

#[test]
fn pan_constant_power_preserves_unit_energy() -> Result<(), String> {
    let spec = VbapTriangulationSpec::build(&octahedron_speakers()).map_err(|e| e.to_string())?;
    let dir = Vec3::from_spherical_deg(37.5, 28.0).map_err(|e| e.to_string())?;
    let res = spec
        .pan_strict(dir, GainNormalization::ConstantPower)
        .map_err(|e| e.to_string())?;
    let energy: f64 = res.gains.iter().map(|g| g * g).sum();
    assert!((energy - 1.0).abs() < 1.0e-9);
    assert!(res.gains.iter().all(|g| *g >= 0.0));
    Ok(())
}

#[test]
fn pan_constant_amplitude_sums_to_one() -> Result<(), String> {
    let spec = VbapTriangulationSpec::build(&octahedron_speakers()).map_err(|e| e.to_string())?;
    let dir = Vec3::from_spherical_deg(-120.0, -35.0).map_err(|e| e.to_string())?;
    let res = spec
        .pan_strict(dir, GainNormalization::ConstantAmplitude)
        .map_err(|e| e.to_string())?;
    let sum: f64 = res.gains.iter().sum();
    assert!((sum - 1.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn spread_distributes_energy_across_multiple_speakers() -> Result<(), String> {
    let spec = VbapTriangulationSpec::build(&octahedron_speakers()).map_err(|e| e.to_string())?;
    let res = spec
        .pan_with_spread(
            Vec3::new(0.0, 1.0, 0.0),
            35.0,
            GainNormalization::ConstantPower,
        )
        .map_err(|e| e.to_string())?;
    let active_count = res.gains.iter().filter(|g| **g > 1.0e-4).count();
    assert!(active_count >= 4);
    let energy: f64 = res.gains.iter().map(|g| g * g).sum();
    assert!((energy - 1.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn spherical_round_trip_matches_input() -> Result<(), String> {
    let dir = Vec3::from_spherical_deg(-42.5, 31.25).map_err(|e| e.to_string())?;
    let (az, el) = dir.to_spherical_deg().map_err(|e| e.to_string())?;
    assert!((az - (-42.5)).abs() < 1.0e-9);
    assert!((el - 31.25).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn atmos_upper_hemisphere_layout_pans_and_fingerprints_deterministically() -> Result<(), String> {
    let speakers = atmos_714_speakers()?;
    let spec_a = VbapTriangulationSpec::build(&speakers).map_err(|e| e.to_string())?;
    let spec_b = VbapTriangulationSpec::build(&speakers).map_err(|e| e.to_string())?;
    assert_eq!(spec_a.fingerprint_fnv1a64(), spec_b.fingerprint_fnv1a64());
    let dir = Vec3::from_spherical_deg(15.0, 22.0).map_err(|e| e.to_string())?;
    let res = spec_a
        .pan_strict(dir, GainNormalization::ConstantPower)
        .map_err(|e| e.to_string())?;
    let energy: f64 = res.gains.iter().map(|g| g * g).sum();
    assert!((energy - 1.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let two = vec![
        SpeakerNode::new(1, Vec3::new(1.0, 0.0, 0.0)),
        SpeakerNode::new(2, Vec3::new(0.0, 1.0, 0.0)),
    ];
    let err_count = VbapTriangulationSpec::build(&two);
    assert!(matches!(
        err_count,
        Err(VbapSpecError::InsufficientSpeakers { count: 2 })
    ));
    if let Err(err) = err_count {
        assert!(err.message_zh().contains("至少需要 3 个扬声器"));
    }

    let dup = vec![
        SpeakerNode::new(7, Vec3::new(1.0, 0.0, 0.0)),
        SpeakerNode::new(7, Vec3::new(0.0, 1.0, 0.0)),
        SpeakerNode::new(8, Vec3::new(0.0, 0.0, 1.0)),
    ];
    assert!(matches!(
        VbapTriangulationSpec::build(&dup),
        Err(VbapSpecError::DuplicateSpeakerId { id: 7 })
    ));

    let coplanar = vec![
        SpeakerNode::new(1, Vec3::new(1.0, 0.0, 0.0)),
        SpeakerNode::new(2, Vec3::new(-1.0, 0.0, 0.0)),
        SpeakerNode::new(3, Vec3::new(0.0, 1.0, 0.0)),
        SpeakerNode::new(4, Vec3::new(0.0, -1.0, 0.0)),
    ];
    assert!(matches!(
        VbapTriangulationSpec::build(&coplanar),
        Err(VbapSpecError::CoplanarSpeakers)
    ));

    let nan_res = Vec3::from_spherical_deg(f64::NAN, 0.0);
    assert!(matches!(nan_res, Err(VbapSpecError::NonFiniteInput { .. })));

    let zero_res = Vec3::new(0.0, 0.0, 0.0).normalized("test");
    assert!(matches!(
        zero_res,
        Err(VbapSpecError::ZeroLengthVector { .. })
    ));
}

#[test]
fn explicit_from_triplets_validates_bounds_and_degeneracy() -> Result<(), String> {
    let speakers = octahedron_speakers();
    let bad_index = VbapTriangulationSpec::from_triplets(&speakers, &[[0, 1, 9]]);
    assert!(matches!(
        bad_index,
        Err(VbapSpecError::InvalidTriangleIndex { index: 9, count: 6 })
    ));

    let degen = VbapTriangulationSpec::from_triplets(&speakers, &[[0, 1, 2]]);
    assert!(matches!(
        degen,
        Err(VbapSpecError::DegenerateTriangle { indices: [0, 1, 2] })
    ));

    let ok_spec =
        VbapTriangulationSpec::from_triplets(&speakers, &[[0, 2, 4]]).map_err(|e| e.to_string())?;
    assert_eq!(ok_spec.triplets().len(), 1);
    let outside = ok_spec.pan_strict(
        Vec3::new(-1.0, -1.0, -1.0),
        GainNormalization::ConstantPower,
    );
    assert!(matches!(outside, Err(VbapSpecError::InvalidActiveSet)));
    Ok(())
}

#[test]
fn rejects_invalid_spread_and_grid() -> Result<(), String> {
    let spec = VbapTriangulationSpec::build(&octahedron_speakers()).map_err(|e| e.to_string())?;
    let neg_spread = spec.pan_with_spread(
        Vec3::new(0.0, 1.0, 0.0),
        -5.0,
        GainNormalization::ConstantPower,
    );
    assert!(matches!(
        neg_spread,
        Err(VbapSpecError::InvalidSpreadAngle { .. })
    ));
    let bad_grid = spec.validate_layout_coverage(0, 4);
    assert!(matches!(bad_grid, Err(VbapSpecError::InvalidSampleGrid)));
    Ok(())
}
