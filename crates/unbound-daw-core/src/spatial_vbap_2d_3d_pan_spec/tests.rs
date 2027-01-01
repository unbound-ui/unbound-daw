use super::{
    Direction2d, Direction3d, Speaker2d, Speaker3d, SpreadConfig, VbapError, VbapLayout2d,
    VbapLayout3d, compute_energy, fingerprint_solution, invert_matrix_2x2, invert_matrix_3x3,
    map_spread_directions_2d, map_spread_directions_3d, normalize_gains_l2,
};

fn build_quad_layout() -> Result<VbapLayout2d, VbapError> {
    let speakers = vec![
        Speaker2d {
            id: 1,
            direction: Direction2d::from_azimuth_deg(-30.0)?,
        },
        Speaker2d {
            id: 2,
            direction: Direction2d::from_azimuth_deg(30.0)?,
        },
        Speaker2d {
            id: 3,
            direction: Direction2d::from_azimuth_deg(110.0)?,
        },
        Speaker2d {
            id: 4,
            direction: Direction2d::from_azimuth_deg(-110.0)?,
        },
    ];
    VbapLayout2d::from_speakers(speakers)
}

fn build_tetra_layout_3d() -> Result<VbapLayout3d, VbapError> {
    let speakers = vec![
        Speaker3d {
            id: 10,
            direction: Direction3d::new(0.0, 1.0, 0.0)?,
        },
        Speaker3d {
            id: 20,
            direction: Direction3d::new(1.0, 0.0, 0.0)?,
        },
        Speaker3d {
            id: 30,
            direction: Direction3d::new(0.0, 0.0, 1.0)?,
        },
        Speaker3d {
            id: 40,
            direction: Direction3d::new(-1.0, -1.0, -1.0)?,
        },
    ];
    let triangles = vec![[0, 1, 2], [0, 2, 3], [1, 3, 2], [0, 3, 1]];
    VbapLayout3d::from_speakers_and_triangles(speakers, triangles)
}

#[test]
fn test_2d_center_pan_and_energy() -> Result<(), VbapError> {
    let layout = build_quad_layout()?;
    let solution = layout.pan(Direction2d::from_azimuth_deg(0.0)?, None)?;
    assert!(!solution.used_fallback);
    assert_eq!(solution.gains.len(), 2);
    assert!((solution.energy - 1.0).abs() < 1.0e-12);
    let g1 = solution.gains[0].gain;
    let g2 = solution.gains[1].gain;
    assert!((g1 - g2).abs() < 1.0e-9);
    assert!(g1 > 0.0 && g2 > 0.0);
    assert!((compute_energy(&solution.gains) - 1.0).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn test_2d_exact_speaker_alignment() -> Result<(), VbapError> {
    let layout = build_quad_layout()?;
    let solution = layout.pan(Direction2d::from_azimuth_deg(30.0)?, None)?;
    assert!(!solution.used_fallback);
    assert!((solution.energy - 1.0).abs() < 1.0e-12);
    let found = match solution.gains.iter().find(|entry| entry.speaker_id == 2) {
        Some(entry) => entry.gain,
        None => 0.0,
    };
    assert!((found - 1.0).abs() < 1.0e-9);
    Ok(())
}

#[test]
fn test_2d_spread_maps_multiple_speakers() -> Result<(), VbapError> {
    let layout = build_quad_layout()?;
    let spread = SpreadConfig::new(120.0, 5)?;
    let dirs = map_spread_directions_2d(Direction2d::from_azimuth_deg(0.0)?, spread)?;
    assert_eq!(dirs.len(), 5);
    let solution = layout.pan(Direction2d::from_azimuth_deg(0.0)?, Some(spread))?;
    assert!(solution.gains.len() >= 3);
    assert!((solution.energy - 1.0).abs() < 1.0e-12);
    assert_eq!(solution.spread_angle_deg, 120.0);
    Ok(())
}

#[test]
fn test_2d_rejects_degenerate_and_invalid_arcs() -> Result<(), VbapError> {
    let speakers = vec![
        Speaker2d {
            id: 1,
            direction: Direction2d::from_azimuth_deg(0.0)?,
        },
        Speaker2d {
            id: 2,
            direction: Direction2d::from_azimuth_deg(180.0)?,
        },
    ];
    let err = VbapLayout2d::from_speakers_with_arcs(speakers, vec![[0, 1]], 1.0e-6);
    assert!(matches!(err, Err(VbapError::InvalidArcSpan { .. })));

    let dup_speakers = vec![
        Speaker2d {
            id: 1,
            direction: Direction2d::from_azimuth_deg(15.0)?,
        },
        Speaker2d {
            id: 1,
            direction: Direction2d::from_azimuth_deg(45.0)?,
        },
    ];
    let dup_err = VbapLayout2d::from_speakers(dup_speakers);
    assert!(matches!(dup_err, Err(VbapError::DuplicateSpeakerId(1))));
    Ok(())
}

#[test]
fn test_2d_fallback_when_uncovered() -> Result<(), VbapError> {
    let speakers = vec![
        Speaker2d {
            id: 1,
            direction: Direction2d::from_azimuth_deg(-30.0)?,
        },
        Speaker2d {
            id: 2,
            direction: Direction2d::from_azimuth_deg(30.0)?,
        },
    ];
    let layout = VbapLayout2d::from_speakers_with_arcs(speakers, vec![[0, 1]], 1.0e-6)?;
    let solution = layout.pan(Direction2d::from_azimuth_deg(180.0)?, None)?;
    assert!(solution.used_fallback);
    assert_eq!(solution.gains.len(), 1);
    assert!((solution.energy - 1.0).abs() < 1.0e-12);
    Ok(())
}

#[test]
fn test_3d_interior_triangle_pan_and_energy() -> Result<(), VbapError> {
    let layout = build_tetra_layout_3d()?;
    let target = Direction3d::new(1.0, 1.0, 1.0)?;
    let solution = layout.pan(target, None)?;
    assert!(!solution.used_fallback);
    assert_eq!(solution.gains.len(), 3);
    assert!((solution.energy - 1.0).abs() < 1.0e-12);
    let target_gain = (1.0_f64 / 3.0_f64).sqrt();
    for entry in &solution.gains {
        assert!((entry.gain - target_gain).abs() < 1.0e-9);
    }
    Ok(())
}

#[test]
fn test_3d_spread_and_fingerprint_determinism() -> Result<(), VbapError> {
    let layout = build_tetra_layout_3d()?;
    let spread = SpreadConfig::new(60.0, 7)?;
    let center = Direction3d::from_spherical_deg(45.0, 35.0)?;
    let dirs = map_spread_directions_3d(center, spread)?;
    assert_eq!(dirs.len(), 7);
    let sol_a = layout.pan(center, Some(spread))?;
    let sol_b = layout.pan(center, Some(spread))?;
    assert!((sol_a.energy - 1.0).abs() < 1.0e-12);
    assert_eq!(fingerprint_solution(&sol_a), fingerprint_solution(&sol_b));
    Ok(())
}

#[test]
fn test_3d_rejects_coplanar_degenerate_matrix() -> Result<(), VbapError> {
    let speakers = vec![
        Speaker3d {
            id: 1,
            direction: Direction3d::new(1.0, 0.0, 0.0)?,
        },
        Speaker3d {
            id: 2,
            direction: Direction3d::new(0.0, 1.0, 0.0)?,
        },
        Speaker3d {
            id: 3,
            direction: Direction3d::new(-1.0, 1.0, 0.0)?,
        },
    ];
    let err = VbapLayout3d::from_speakers_and_triangles(speakers, vec![[0, 1, 2]]);
    assert!(matches!(err, Err(VbapError::DegenerateMatrix3d { .. })));
    Ok(())
}

#[test]
fn test_matrix_inversion_and_gain_normalization() -> Result<(), VbapError> {
    assert!(invert_matrix_2x2([[1.0, 2.0], [2.0, 4.0]], 1.0e-6).is_none());
    assert!(
        invert_matrix_3x3([[1.0, 0.0, 1.0], [0.0, 1.0, 1.0], [1.0, 1.0, 2.0]], 1.0e-6).is_none()
    );

    let mut gains = vec![3.0, 4.0];
    let raw_energy = normalize_gains_l2(&mut gains)?;
    assert!((raw_energy - 25.0).abs() < 1.0e-12);
    assert!((gains[0] - 0.6).abs() < 1.0e-12);
    assert!((gains[1] - 0.8).abs() < 1.0e-12);

    let mut zero_gains = vec![0.0, 0.0];
    assert!(matches!(
        normalize_gains_l2(&mut zero_gains),
        Err(VbapError::EnergyNormalizationFailed(_))
    ));
    Ok(())
}

#[test]
fn test_error_messages_are_simplified_chinese() {
    let errors = [
        VbapError::InvalidFiniteValue("方向"),
        VbapError::ZeroLengthVector("目标"),
        VbapError::InvalidThreshold(-1.0),
        VbapError::InsufficientSpeakers {
            required: 3,
            actual: 2,
        },
        VbapError::DuplicateSpeakerId(7),
        VbapError::DuplicateSpeakerDirection {
            first: 1,
            second: 2,
        },
        VbapError::InvalidSpeakerIndex { index: 5, count: 4 },
        VbapError::InvalidArcSpan {
            first: 1,
            second: 2,
            span_deg: 180.0,
        },
        VbapError::InvalidTriangleIndices(0, 1, 1),
        VbapError::DegenerateMatrix2d {
            first: 1,
            second: 2,
            determinant: 0.0,
        },
        VbapError::DegenerateMatrix3d {
            first: 1,
            second: 2,
            third: 3,
            determinant: 0.0,
        },
        VbapError::NoActiveBasis,
        VbapError::SpreadOutOfRange(200.0),
        VbapError::InvalidSpreadSamples(0),
        VbapError::EnergyNormalizationFailed(0.0),
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
