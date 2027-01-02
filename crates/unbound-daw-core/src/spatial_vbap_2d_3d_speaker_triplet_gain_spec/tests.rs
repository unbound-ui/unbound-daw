use super::{
    NormalizationMode, SpeakerSpec, VbapConfig, VbapError, VbapLayoutPreset, VbapMesh, VbapMode,
    Vec3,
};
use core::f64::consts::PI;

fn config_2d() -> VbapConfig {
    VbapConfig {
        mode: VbapMode::Mode2d,
        ..VbapConfig::default()
    }
}

fn config_3d() -> VbapConfig {
    VbapConfig {
        mode: VbapMode::Mode3d,
        ..VbapConfig::default()
    }
}

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "actual={actual}, expected={expected}, tol={tol}"
    );
}

#[test]
fn stereo_2d_midpoint_has_equal_energy_normalized_gains() -> Result<(), VbapError> {
    let speakers = VbapLayoutPreset::Stereo.build_speakers()?;
    let mesh = VbapMesh::build(&speakers, config_2d())?;
    let result = mesh.pan_angles(0.0, 0.0)?;
    assert!(!result.used_fallback);
    assert_eq!(result.gains.len(), 2);
    let expected = 0.5_f64.sqrt();
    assert_approx(result.gains[0].linear_gain, expected, 1e-6);
    assert_approx(result.gains[1].linear_gain, expected, 1e-6);
    assert_approx(result.normalized_energy, 1.0, 1e-6);
    Ok(())
}

#[test]
fn surround_51_excludes_lfe_and_pans_to_exact_speaker() -> Result<(), VbapError> {
    let speakers = VbapLayoutPreset::Surround51.build_speakers()?;
    let mesh = VbapMesh::build(&speakers, config_2d())?;
    let diag = mesh.diagnostics();
    assert_eq!(diag.total_speaker_count, 6);
    assert_eq!(diag.active_speaker_count, 5);
    assert_eq!(diag.lfe_speaker_count, 1);

    let center = mesh.pan_angles(0.0, 0.0)?;
    assert!(!center.used_fallback);
    assert_eq!(center.gains.len(), 1);
    assert_eq!(center.gains[0].id, "C");
    assert_approx(center.gains[0].linear_gain, 1.0, 1e-6);
    assert!(!center.gain_by_channel.contains_key(&3));
    Ok(())
}

#[test]
fn quad_2d_amplitude_normalization_sums_to_one() -> Result<(), VbapError> {
    let speakers = VbapLayoutPreset::Quad.build_speakers()?;
    let cfg = VbapConfig {
        mode: VbapMode::Mode2d,
        normalization: NormalizationMode::Amplitude,
        ..VbapConfig::default()
    };
    let mesh = VbapMesh::build(&speakers, cfg)?;
    let res = mesh.pan_angles(0.0, 0.0)?;
    assert_approx(res.normalized_amplitude, 1.0, 1e-6);
    assert_eq!(res.gains.len(), 2);
    assert_approx(res.gains[0].linear_gain, 0.5, 1e-6);
    assert_approx(res.gains[1].linear_gain, 0.5, 1e-6);
    Ok(())
}

#[test]
fn custom_lp_normalization_matches_expected_power_sum() -> Result<(), VbapError> {
    let speakers = VbapLayoutPreset::Quad.build_speakers()?;
    let p = 3.0_f64;
    let cfg = VbapConfig {
        mode: VbapMode::Mode2d,
        normalization: NormalizationMode::Custom { exponent: p },
        ..VbapConfig::default()
    };
    let mesh = VbapMesh::build(&speakers, cfg)?;
    let res = mesh.pan_angles(22.5, 0.0)?;
    let sum_p: f64 = res.gains.iter().map(|g| g.linear_gain.powf(p)).sum();
    assert_approx(sum_p, 1.0, 1e-6);
    Ok(())
}

#[test]
fn octahedron_3d_solid_angle_equals_four_pi() -> Result<(), VbapError> {
    let speakers = VbapLayoutPreset::Octahedron.build_speakers()?;
    let mesh = VbapMesh::build(&speakers, config_3d())?;
    let diag = mesh.diagnostics();
    assert_eq!(diag.basis_count, 8);
    assert!(diag.is_closed_hull);
    assert_approx(diag.total_solid_angle_sr, 4.0 * PI, 1e-5);
    Ok(())
}

#[test]
fn coplanar_cube_3d_triangulates_to_twelve_facets() -> Result<(), VbapError> {
    let speakers = vec![
        SpeakerSpec::from_angles("FLL", 0, -45.0, -35.264389682754654)?,
        SpeakerSpec::from_angles("FRL", 1, 45.0, -35.264389682754654)?,
        SpeakerSpec::from_angles("BRL", 2, -135.0, -35.264389682754654)?,
        SpeakerSpec::from_angles("BRR", 3, 135.0, -35.264389682754654)?,
        SpeakerSpec::from_angles("FLU", 4, -45.0, 35.264389682754654)?,
        SpeakerSpec::from_angles("FRU", 5, 45.0, 35.264389682754654)?,
        SpeakerSpec::from_angles("BLU", 6, -135.0, 35.264389682754654)?,
        SpeakerSpec::from_angles("BRU", 7, 135.0, 35.264389682754654)?,
    ];
    let mesh = VbapMesh::build(&speakers, config_3d())?;
    let diag = mesh.diagnostics();
    assert_eq!(diag.basis_count, 12);
    assert!(diag.is_closed_hull);
    assert_approx(diag.total_solid_angle_sr, 4.0 * PI, 1e-4);
    Ok(())
}

#[test]
fn atmos_714_3d_pans_elevated_front_and_preserves_energy() -> Result<(), VbapError> {
    let speakers = VbapLayoutPreset::Atmos714.build_speakers()?;
    let mesh = VbapMesh::build(&speakers, config_3d())?;
    let diag = mesh.diagnostics();
    assert_eq!(diag.active_speaker_count, 11);
    assert_eq!(diag.lfe_speaker_count, 1);
    assert!(diag.basis_count >= 12);

    let res = mesh.pan_angles(25.0, 30.0)?;
    assert!(!res.used_fallback);
    assert_approx(res.normalized_energy, 1.0, 1e-6);
    assert!(res.gains.len() <= 3);
    let full = mesh.full_gain_vector(&res);
    assert_eq!(full.len(), 11);
    let sum_sq: f64 = full.iter().map(|v| v * v).sum();
    assert_approx(sum_sq, 1.0, 1e-6);
    Ok(())
}

#[test]
fn spread_3d_distributes_energy_across_more_speakers() -> Result<(), VbapError> {
    let speakers = VbapLayoutPreset::Octahedron.build_speakers()?;
    let tight = VbapMesh::build(&speakers, config_3d())?;
    let wide_cfg = VbapConfig {
        mode: VbapMode::Mode3d,
        spread_deg: 60.0,
        spread_samples: 8,
        ..VbapConfig::default()
    };
    let wide = VbapMesh::build(&speakers, wide_cfg)?;

    let tight_res = tight.pan_angles(0.0, 0.0)?;
    let wide_res = wide.pan_angles(0.0, 0.0)?;
    assert_eq!(tight_res.gains.len(), 1);
    assert!(wide_res.gains.len() > tight_res.gains.len());
    assert_approx(wide_res.normalized_energy, 1.0, 1e-6);
    Ok(())
}

#[test]
fn speaker_trim_db_scales_output_gain_when_enabled() -> Result<(), VbapError> {
    let speakers = vec![
        SpeakerSpec::from_angles("L", 0, -30.0, 0.0)?.with_gain_trim_db(-6.020599913279624)?,
        SpeakerSpec::from_angles("R", 1, 30.0, 0.0)?,
    ];
    let cfg = VbapConfig {
        mode: VbapMode::Mode2d,
        apply_speaker_trim: true,
        ..VbapConfig::default()
    };
    let mesh = VbapMesh::build(&speakers, cfg)?;
    let res = mesh.pan_angles(0.0, 0.0)?;
    let base = 0.5_f64.sqrt();
    assert_approx(res.gains[0].linear_gain, base * 0.5, 1e-5);
    assert_approx(res.gains[1].linear_gain, base, 1e-6);
    Ok(())
}

#[test]
fn validation_rejects_duplicates_insufficient_and_invalid_parameters() -> Result<(), VbapError> {
    let dup_id = vec![
        SpeakerSpec::from_angles("L", 0, -30.0, 0.0)?,
        SpeakerSpec::from_angles("L", 1, 30.0, 0.0)?,
    ];
    assert!(matches!(
        VbapMesh::build(&dup_id, config_2d()),
        Err(VbapError::DuplicateSpeakerId { .. })
    ));

    let dup_ch = vec![
        SpeakerSpec::from_angles("L", 0, -30.0, 0.0)?,
        SpeakerSpec::from_angles("R", 0, 30.0, 0.0)?,
    ];
    assert!(matches!(
        VbapMesh::build(&dup_ch, config_2d()),
        Err(VbapError::DuplicateChannelIndex { .. })
    ));

    let too_few = vec![SpeakerSpec::from_angles("L", 0, -30.0, 0.0)?];
    assert!(matches!(
        VbapMesh::build(&too_few, config_2d()),
        Err(VbapError::InsufficientSpeakers {
            mode: VbapMode::Mode2d,
            required: 2,
            actual: 1
        })
    ));

    let bad_dir = vec![
        SpeakerSpec::from_angles("L", 0, -30.0, 0.0)?,
        SpeakerSpec::from_angles("L2", 1, -30.0, 0.0)?,
    ];
    assert!(matches!(
        VbapMesh::build(&bad_dir, config_2d()),
        Err(VbapError::DuplicateSpeakerDirection { .. })
    ));

    let zero_err = Vec3::new(0.0, 0.0, 0.0).try_normalize();
    assert!(matches!(zero_err, Err(VbapError::ZeroLengthVector)));

    let invalid_el = Vec3::from_azimuth_elevation_deg(0.0, 95.0);
    assert!(matches!(
        invalid_el,
        Err(VbapError::ElevationOutOfRange { .. })
    ));
    Ok(())
}

#[test]
fn summary_map_uses_chinese_labels_and_consistent_counts() -> Result<(), VbapError> {
    let speakers = VbapLayoutPreset::Atmos514.build_speakers()?;
    let mesh = VbapMesh::build(&speakers, config_3d())?;
    let summary = mesh.summary_map();
    assert_eq!(summary.get("模式").map(String::as_str), Some("三维球面"));
    assert_eq!(summary.get("总扬声器数").map(String::as_str), Some("10"));
    assert_eq!(summary.get("有效扬声器数").map(String::as_str), Some("9"));
    assert_eq!(summary.get("低频效果声道数").map(String::as_str), Some("1"));
    Ok(())
}
