use super::{
    Mat3, Vbap3dError, Vbap3dTopology, VbapFallbackPolicy, VbapSpeaker, VbapTriplet, Vec3,
};
use std::f64::consts::PI;

fn build_octahedron_topology() -> Result<Vbap3dTopology, Vbap3dError> {
    let speakers = vec![
        VbapSpeaker::new(1, String::from("前"), Vec3::new(1.0, 0.0, 0.0), 1e-9)?,
        VbapSpeaker::new(2, String::from("后"), Vec3::new(-1.0, 0.0, 0.0), 1e-9)?,
        VbapSpeaker::new(3, String::from("左"), Vec3::new(0.0, 1.0, 0.0), 1e-9)?,
        VbapSpeaker::new(4, String::from("右"), Vec3::new(0.0, -1.0, 0.0), 1e-9)?,
        VbapSpeaker::new(5, String::from("顶"), Vec3::new(0.0, 0.0, 1.0), 1e-9)?,
        VbapSpeaker::new(6, String::from("底"), Vec3::new(0.0, 0.0, -1.0), 1e-9)?,
    ];
    let triplets = [
        [1, 3, 5],
        [3, 2, 5],
        [2, 4, 5],
        [4, 1, 5],
        [3, 1, 6],
        [2, 3, 6],
        [4, 2, 6],
        [1, 4, 6],
    ];
    Vbap3dTopology::with_defaults(speakers, &triplets)
}

fn build_single_octant_topology() -> Result<Vbap3dTopology, Vbap3dError> {
    let speakers = vec![
        VbapSpeaker::new(1, String::from("前"), Vec3::new(2.0, 0.0, 0.0), 1e-9)?,
        VbapSpeaker::new(2, String::from("左"), Vec3::new(0.0, 3.0, 0.0), 1e-9)?,
        VbapSpeaker::new(3, String::from("顶"), Vec3::new(0.0, 0.0, 4.0), 1e-9)?,
    ];
    let triplets = [[1, 2, 3]];
    Vbap3dTopology::with_defaults(speakers, &triplets)
}

#[test]
fn vector_normalization_and_angles_work() -> Result<(), Vbap3dError> {
    let v = Vec3::new(3.0, 4.0, 0.0).normalize(1e-9, "测试")?;
    assert!((v.norm() - 1.0).abs() < 1e-12);
    assert!((v.x - 0.6).abs() < 1e-12);
    assert!((v.y - 0.8).abs() < 1e-12);

    let err = Vec3::new(0.0, 0.0, 0.0).normalize(1e-9, "零");
    assert!(matches!(err, Err(Vbap3dError::ZeroLengthVector { .. })));

    let err_nan = Vec3::new(f64::NAN, 1.0, 0.0).normalize(1e-9, "非有限");
    assert!(matches!(err_nan, Err(Vbap3dError::ZeroLengthVector { .. })));

    let top = Vec3::from_azimuth_elevation_deg(35.0, 90.0)?;
    assert!(top.x.abs() < 1e-12);
    assert!(top.y.abs() < 1e-12);
    assert!((top.z - 1.0).abs() < 1e-12);

    let bad_angle = Vec3::from_azimuth_elevation_deg(f64::INFINITY, 0.0);
    assert!(matches!(bad_angle, Err(Vbap3dError::InvalidAngle { .. })));
    Ok(())
}

#[test]
fn speaker_construction_normalizes_and_validates() -> Result<(), Vbap3dError> {
    let s = VbapSpeaker::from_angles_deg(10, String::from("左前高"), 45.0, 30.0, 1e-9)?;
    assert!((s.direction.norm() - 1.0).abs() < 1e-12);
    assert!((s.direction.z - 0.5).abs() < 1e-12);
    Ok(())
}

#[test]
fn degenerate_and_duplicate_triplets_are_rejected() -> Result<(), Vbap3dError> {
    let speakers = vec![
        VbapSpeaker::new(1, String::from("A"), Vec3::new(1.0, 0.0, 0.0), 1e-9)?,
        VbapSpeaker::new(2, String::from("B"), Vec3::new(0.0, 1.0, 0.0), 1e-9)?,
        VbapSpeaker::new(3, String::from("C"), Vec3::new(1.0, 1.0, 0.0), 1e-9)?,
    ];
    let coplanar = VbapTriplet::build(&speakers, [1, 2, 3], 1e-6);
    assert!(matches!(
        coplanar,
        Err(Vbap3dError::DegenerateTriplet { .. })
    ));

    let dup = VbapTriplet::build(&speakers, [1, 1, 2], 1e-6);
    assert!(matches!(
        dup,
        Err(Vbap3dError::DuplicateSpeakerInTriplet { speaker_id: 1 })
    ));

    let missing = VbapTriplet::build(&speakers, [1, 2, 99], 1e-6);
    assert!(matches!(
        missing,
        Err(Vbap3dError::SpeakerNotFound { speaker_id: 99 })
    ));

    let zero_det_mat = Mat3::from_columns(
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(2.0, 0.0, 0.0),
        Vec3::new(0.0, 1.0, 0.0),
    );
    assert!(matches!(
        zero_det_mat.try_inverse(1e-6),
        Err(Vbap3dError::DegenerateTriplet { .. })
    ));
    Ok(())
}

#[test]
fn topology_validation_rejects_invalid_inputs() -> Result<(), Vbap3dError> {
    let empty = Vbap3dTopology::with_defaults(vec![], &[[1, 2, 3]]);
    assert!(matches!(empty, Err(Vbap3dError::EmptySpeakerSet)));

    let s = vec![VbapSpeaker::new(
        1,
        String::from("前"),
        Vec3::new(1.0, 0.0, 0.0),
        1e-9,
    )?];
    let no_triplets = Vbap3dTopology::with_defaults(s, &[]);
    assert!(matches!(no_triplets, Err(Vbap3dError::EmptyTripletSet)));

    let dup_speakers = vec![
        VbapSpeaker::new(7, String::from("甲"), Vec3::new(1.0, 0.0, 0.0), 1e-9)?,
        VbapSpeaker::new(7, String::from("乙"), Vec3::new(0.0, 1.0, 0.0), 1e-9)?,
        VbapSpeaker::new(8, String::from("丙"), Vec3::new(0.0, 0.0, 1.0), 1e-9)?,
    ];
    let dup_err = Vbap3dTopology::with_defaults(dup_speakers, &[[7, 7, 8]]);
    assert!(matches!(
        dup_err,
        Err(Vbap3dError::DuplicateSpeakerId { speaker_id: 7 })
    ));

    let msg = format!("{}", Vbap3dError::NoCoveringTriplet);
    assert!(msg.contains("未找到覆盖目标声源方向"));
    Ok(())
}

#[test]
fn octahedron_projects_with_constant_power_and_full_coverage() -> Result<(), Vbap3dError> {
    let topo = build_octahedron_topology()?;
    let coverage_sr = topo.total_coverage_solid_angle_sr();
    assert!((coverage_sr - 4.0 * PI).abs() < 1e-9);
    assert!((topo.coverage_fraction() - 1.0).abs() < 1e-9);

    for triplet in &topo.triplets {
        assert!((triplet.coverage_solid_angle_sr() - (PI / 2.0)).abs() < 1e-9);
        assert!((triplet.max_pair_angle_deg() - 90.0).abs() < 1e-9);
    }

    let center_sol = topo.solve(Vec3::new(1.0, 1.0, 1.0), VbapFallbackPolicy::Error)?;
    assert!(!center_sol.used_fallback);
    assert!((center_sol.normalized_energy() - 1.0).abs() < 1e-12);
    let expected = (1.0_f64 / 3.0).sqrt();
    for g in &center_sol.gains {
        assert!((*g - expected).abs() < 1e-12);
    }

    let on_speaker = topo.solve(Vec3::new(0.0, 0.0, 5.0), VbapFallbackPolicy::Error)?;
    assert!((on_speaker.gain_for(5) - 1.0).abs() < 1e-12);
    assert!((on_speaker.normalized_energy() - 1.0).abs() < 1e-12);

    let angled = topo.solve_from_angles_deg(-135.0, -30.0, VbapFallbackPolicy::Error)?;
    assert!(!angled.used_fallback);
    assert!((angled.normalized_energy() - 1.0).abs() < 1e-12);
    assert!(angled.gains.iter().all(|&g| g >= 0.0));
    Ok(())
}

#[test]
fn fallback_policies_handle_uncovered_direction() -> Result<(), Vbap3dError> {
    let topo = build_single_octant_topology()?;
    assert!((topo.coverage_fraction() - 0.125).abs() < 1e-9);

    let outside = Vec3::new(-0.9, -0.2, 0.1);
    let strict = topo.solve(outside, VbapFallbackPolicy::Error);
    assert!(matches!(strict, Err(Vbap3dError::NoCoveringTriplet)));

    let nearest = topo.solve(outside, VbapFallbackPolicy::NearestSpeaker)?;
    assert!(nearest.used_fallback);
    assert_eq!(nearest.speaker_ids.len(), 1);
    assert!((nearest.normalized_energy() - 1.0).abs() < 1e-12);

    let pair = topo.solve(Vec3::new(0.8, 0.6, -0.2), VbapFallbackPolicy::NearestPair)?;
    assert!(pair.used_fallback);
    assert_eq!(pair.speaker_ids.len(), 2);
    assert!((pair.normalized_energy() - 1.0).abs() < 1e-12);

    let clamped = topo.solve(
        Vec3::new(0.8, 0.6, -0.2),
        VbapFallbackPolicy::ClampedBestTriplet,
    )?;
    assert!(clamped.used_fallback);
    assert!(clamped.triplet_index.is_some());
    assert!((clamped.normalized_energy() - 1.0).abs() < 1e-12);
    assert!(clamped.gains.iter().all(|&g| g >= 0.0));
    assert!(clamped.gain_for(1) > clamped.gain_for(2));
    Ok(())
}

#[test]
fn gain_matrix_matches_individual_solutions() -> Result<(), Vbap3dError> {
    let topo = build_octahedron_topology()?;
    let directions = [
        Vec3::new(1.0, 0.0, 0.0),
        Vec3::new(1.0, 1.0, 0.0),
        Vec3::new(-1.0, -1.0, 1.0),
    ];
    let matrix = topo.build_gain_matrix(&directions, VbapFallbackPolicy::Error)?;
    assert_eq!(matrix.len(), directions.len());
    for (row, &dir) in matrix.iter().zip(directions.iter()) {
        assert_eq!(row.len(), topo.speakers.len());
        let energy: f64 = row.iter().map(|g| g * g).sum();
        assert!((energy - 1.0).abs() < 1e-12);
        let sol = topo.solve(dir, VbapFallbackPolicy::Error)?;
        for (col, speaker) in topo.speakers.iter().enumerate() {
            assert!((row[col] - sol.gain_for(speaker.id)).abs() < 1e-12);
        }
    }
    Ok(())
}
