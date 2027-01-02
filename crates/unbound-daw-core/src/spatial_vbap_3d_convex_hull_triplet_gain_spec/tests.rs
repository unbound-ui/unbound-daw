use super::{
    HullBuildConfig, NormalizationMode, SolveConfig, SpeakerLayoutPreset, SpeakerNode, SpeakerRole,
    SphericalDir, SpreadSolveConfig, VbapError, VbapSolver, Vec3, VirtualHandling, diff_gain_maps,
};
use core::f64::consts::PI;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn spherical_cartesian_round_trip() -> Result<(), VbapError> {
    let cases = [
        (0.0, 0.0),
        (30.0, 0.0),
        (-45.0, 35.0),
        (135.0, -25.0),
        (180.0, 0.0),
        (0.0, 90.0),
        (0.0, -90.0),
    ];
    for (az, el) in cases {
        let dir = SphericalDir::new(az, el)?;
        let v = dir.to_unit_vec3()?;
        assert!(approx_eq(v.norm(), 1.0, 1e-12));
        let back = v.to_spherical()?;
        assert!(approx_eq(back.elevation_deg, el, 1e-9));
        if el.abs() < 89.9 {
            assert!(approx_eq(back.azimuth_deg, az, 1e-9));
        }
    }
    Ok(())
}

#[test]
fn symmetric_hulls_are_closed_and_cover_full_sphere() -> Result<(), VbapError> {
    let strict_cfg = HullBuildConfig {
        auto_virtual_nadir: false,
        auto_virtual_zenith: false,
        require_origin_inside: true,
        min_elevation_span_deg: 5.0,
    };

    let oct = VbapSolver::from_preset(SpeakerLayoutPreset::Octahedron6, &strict_cfg)?;
    let oct_audit = oct.audit();
    assert_eq!(oct_audit.triplet_count, 8);
    assert_eq!(oct_audit.euler_characteristic, 2);
    assert!(oct_audit.origin_inside);
    assert_eq!(oct_audit.virtual_speaker_count, 0);
    assert!(approx_eq(oct_audit.total_solid_angle_sr, 4.0 * PI, 1e-6));

    let cube = VbapSolver::from_preset(SpeakerLayoutPreset::Cube8, &strict_cfg)?;
    let cube_audit = cube.audit();
    assert_eq!(cube_audit.triplet_count, 12);
    assert_eq!(cube_audit.euler_characteristic, 2);
    assert!(cube_audit.origin_inside);
    assert!(approx_eq(cube_audit.total_solid_angle_sr, 4.0 * PI, 1e-6));
    Ok(())
}

#[test]
fn atmos_and_surround_presets_build_with_virtual_poles() -> Result<(), VbapError> {
    let cfg = HullBuildConfig::default();
    let presets = [
        SpeakerLayoutPreset::Quad40,
        SpeakerLayoutPreset::Surround50,
        SpeakerLayoutPreset::Surround70,
        SpeakerLayoutPreset::Atmos704,
        SpeakerLayoutPreset::Atmos906,
    ];
    for preset in presets {
        let solver = VbapSolver::from_preset(preset, &cfg)?;
        let audit = solver.audit();
        assert!(audit.origin_inside);
        assert_eq!(audit.euler_characteristic, 2);
        assert!(approx_eq(audit.total_solid_angle_sr, 4.0 * PI, 1e-5));
        assert!(audit.virtual_speaker_count >= 1);
    }
    Ok(())
}

#[test]
fn direct_speaker_hit_and_midpoint_constant_power() -> Result<(), VbapError> {
    let cfg = HullBuildConfig {
        auto_virtual_nadir: false,
        auto_virtual_zenith: false,
        require_origin_inside: true,
        min_elevation_span_deg: 5.0,
    };
    let solver = VbapSolver::from_preset(SpeakerLayoutPreset::Octahedron6, &cfg)?;
    let solve_cfg = SolveConfig::default();

    for speaker in &solver.hull().speakers {
        let sol = solver.solve_direction(speaker.direction, &solve_cfg)?;
        let g = sol.gains.get(&speaker.id).copied().unwrap_or(0.0);
        assert!(approx_eq(g, 1.0, 1e-6));
        assert_eq!(sol.dominant_speaker_id, speaker.id);
        assert!(approx_eq(sol.energy_l2, 1.0, 1e-6));
    }

    let mid = solver.solve_spherical(45.0, 0.0, &solve_cfg)?;
    assert!(approx_eq(mid.energy_l2, 1.0, 1e-6));
    let g_front = mid.gains.get(&1).copied().unwrap_or(0.0);
    let g_right = mid.gains.get(&2).copied().unwrap_or(0.0);
    let expected = (0.5_f64).sqrt();
    assert!(approx_eq(g_front, expected, 1e-6));
    assert!(approx_eq(g_right, expected, 1e-6));

    let l1_cfg = SolveConfig {
        normalization: NormalizationMode::ConstantAmplitude,
        ..SolveConfig::default()
    };
    let l1_sol = solver.solve_spherical(45.0, 20.0, &l1_cfg)?;
    assert!(approx_eq(l1_sol.amplitude_l1, 1.0, 1e-6));
    Ok(())
}

#[test]
fn mdap_spread_widens_active_speaker_set() -> Result<(), VbapError> {
    let solver =
        VbapSolver::from_preset(SpeakerLayoutPreset::Atmos704, &HullBuildConfig::default())?;
    let target = SphericalDir::new(0.0, 0.0)?.to_unit_vec3()?;

    let narrow = SpreadSolveConfig {
        spread_deg: 0.0,
        ring_count: 2,
        samples_per_ring: 8,
        solve: SolveConfig::default(),
    };
    let wide = SpreadSolveConfig {
        spread_deg: 100.0,
        ring_count: 3,
        samples_per_ring: 10,
        solve: SolveConfig::default(),
    };

    let s_narrow = solver.solve_with_spread(target, &narrow)?;
    let s_wide = solver.solve_with_spread(target, &wide)?;
    assert!(approx_eq(s_narrow.energy_l2, 1.0, 1e-6));
    assert!(approx_eq(s_wide.energy_l2, 1.0, 1e-6));
    assert!(s_wide.gains.len() > s_narrow.gains.len());

    let diff = diff_gain_maps(&s_narrow.gains, &s_wide.gains);
    assert!(diff.max_channel_delta > 0.1);
    assert!(!diff.added_speakers.is_empty());
    Ok(())
}

#[test]
fn virtual_pole_redistribution_policies() -> Result<(), VbapError> {
    let solver = VbapSolver::from_preset(SpeakerLayoutPreset::Quad40, &HullBuildConfig::default())?;
    let downward = Vec3::new(0.2, 0.2, -0.95)?;

    let discard_cfg = SolveConfig {
        virtual_handling: VirtualHandling::Discard,
        ..SolveConfig::default()
    };
    let equal_cfg = SolveConfig {
        virtual_handling: VirtualHandling::RedistributeEqual,
        ..SolveConfig::default()
    };
    let nearest_cfg = SolveConfig {
        virtual_handling: VirtualHandling::RedistributeNearest,
        ..SolveConfig::default()
    };

    let s_discard = solver.solve_direction(downward, &discard_cfg)?;
    let s_equal = solver.solve_direction(downward, &equal_cfg)?;
    let s_nearest = solver.solve_direction(downward, &nearest_cfg)?;

    assert_eq!(s_discard.virtual_energy_redistributed, 0.0);
    assert!(s_equal.virtual_energy_redistributed > 0.0);
    assert!(s_nearest.virtual_energy_redistributed > 0.0);
    for sol in [&s_discard, &s_equal, &s_nearest] {
        for &sid in sol.gains.keys() {
            let spk = solver.speaker_by_id(sid)?;
            assert_eq!(spk.role, SpeakerRole::Physical);
        }
    }
    Ok(())
}

#[test]
fn snapshot_round_trip_and_tamper_detection() -> Result<(), VbapError> {
    let solver =
        VbapSolver::from_preset(SpeakerLayoutPreset::Atmos704, &HullBuildConfig::default())?;
    let snap = solver.export_snapshot();
    VbapSolver::verify_snapshot(&snap)?;
    let restored = VbapSolver::from_snapshot(&snap)?;
    assert_eq!(solver.hull().fingerprint(), restored.hull().fingerprint());

    let mut tampered = snap.clone();
    tampered.checksum ^= 1;
    let err = VbapSolver::verify_snapshot(&tampered);
    assert!(matches!(
        err,
        Err(VbapError::SnapshotChecksumMismatch { .. })
    ));
    if let Err(e) = err {
        assert!(e.message_zh().contains("校验和"));
    }

    let mut bad_ver = snap;
    bad_ver.version = 99;
    let ver_err = VbapSolver::verify_snapshot(&bad_ver);
    assert!(matches!(
        ver_err,
        Err(VbapError::SnapshotVersionMismatch { .. })
    ));
    if let Err(e) = ver_err {
        assert!(e.message_zh().contains("版本"));
    }
    Ok(())
}

#[test]
fn error_validation_and_chinese_messages() -> Result<(), VbapError> {
    let empty = VbapSolver::from_speakers(&[], &HullBuildConfig::default());
    assert!(matches!(empty, Err(VbapError::EmptySpeakerArray)));

    let dup_a = SpeakerNode::from_spherical(1, "甲", 0.0, 0.0)?;
    let dup_b = SpeakerNode::from_spherical(1, "乙", 90.0, 0.0)?;
    let dup_err = VbapSolver::from_speakers(&[dup_a, dup_b], &HullBuildConfig::default());
    assert!(matches!(
        dup_err,
        Err(VbapError::DuplicateSpeakerId { id: 1 })
    ));
    if let Err(e) = dup_err {
        assert!(e.message_zh().contains("重复"));
    }

    let solver = VbapSolver::from_preset(
        SpeakerLayoutPreset::Octahedron6,
        &HullBuildConfig::default(),
    )?;
    let zero_err = solver.solve_direction(Vec3::from_raw(0.0, 0.0, 0.0), &SolveConfig::default());
    assert!(matches!(zero_err, Err(VbapError::ZeroLengthVector { .. })));
    if let Err(e) = zero_err {
        assert!(e.message_zh().contains("长度为零"));
    }

    let nan_err =
        solver.solve_direction(Vec3::from_raw(f64::NAN, 1.0, 0.0), &SolveConfig::default());
    assert!(matches!(nan_err, Err(VbapError::NonFiniteInput { .. })));
    if let Err(e) = nan_err {
        assert!(e.message_zh().contains("非有限"));
    }

    let coplanar = SpeakerLayoutPreset::Quad40.build_speakers()?;
    let no_poles = HullBuildConfig {
        auto_virtual_nadir: false,
        auto_virtual_zenith: false,
        require_origin_inside: true,
        min_elevation_span_deg: 5.0,
    };
    let deg_err = VbapSolver::from_speakers(&coplanar, &no_poles);
    assert!(matches!(deg_err, Err(VbapError::DegenerateHull { .. })));
    if let Err(e) = deg_err {
        assert!(e.message_zh().contains("共面"));
    }
    Ok(())
}
