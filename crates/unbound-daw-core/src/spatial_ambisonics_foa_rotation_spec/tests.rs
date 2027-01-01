use super::{
    EulerAngles, FoaDecodeMatrix, FoaDecoderMode, FoaFormat, FoaFrame, FoaRotationError,
    FoaRotationMatrix, FoaSpeakerPreset, RotationOrder, SpeakerDirection, acn_index_to_fuma,
    assert_energy_conserved, assert_orthogonal, channel_spec_by_acn, channel_spec_by_fuma,
    channel_specs, default_tolerance, fuma_index_to_acn, validate_orthogonality,
};
use std::f64::consts::{FRAC_PI_2, PI, SQRT_2};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn channel_mapping_acn_sn3d_and_fuma_roundtrip() -> Result<(), FoaRotationError> {
    let specs = channel_specs();
    assert_eq!(specs.len(), 4);
    assert_eq!(acn_index_to_fuma(0)?, 0);
    assert_eq!(acn_index_to_fuma(1)?, 2);
    assert_eq!(acn_index_to_fuma(2)?, 3);
    assert_eq!(acn_index_to_fuma(3)?, 1);

    for acn in 0..4 {
        let fuma = acn_index_to_fuma(acn)?;
        assert_eq!(fuma_index_to_acn(fuma)?, acn);
        let s1 = channel_spec_by_acn(acn)?;
        let s2 = channel_spec_by_fuma(fuma)?;
        assert_eq!(s1, s2);
    }

    let original = FoaFrame::new([1.0, 0.25, -0.5, 0.75], FoaFormat::AcnSn3d)?;
    let fuma = original.to_fuma()?;
    assert!(approx_eq(fuma.channels[0], 1.0 / SQRT_2, 1.0e-12));
    assert!(approx_eq(fuma.channels[1], 0.75, 1.0e-12));
    assert!(approx_eq(fuma.channels[2], 0.25, 1.0e-12));
    assert!(approx_eq(fuma.channels[3], -0.5, 1.0e-12));

    let back = fuma.to_acn_sn3d()?;
    for idx in 0..4 {
        assert!(approx_eq(
            original.channels[idx],
            back.channels[idx],
            1.0e-12
        ));
    }
    assert!(approx_eq(original.energy()?, fuma.energy()?, 1.0e-12));
    Ok(())
}

#[test]
fn euler_rotation_matches_expected_cardinal_directions() -> Result<(), FoaRotationError> {
    let yaw_90 = FoaRotationMatrix::from_yaw_pitch_roll_deg(90.0, 0.0, 0.0)?;
    let front_to_left = yaw_90.apply_direction([1.0, 0.0, 0.0])?;
    assert!(approx_eq(front_to_left[0], 0.0, 1.0e-12));
    assert!(approx_eq(front_to_left[1], 1.0, 1.0e-12));
    assert!(approx_eq(front_to_left[2], 0.0, 1.0e-12));

    let pitch_90 = FoaRotationMatrix::from_yaw_pitch_roll_deg(0.0, 90.0, 0.0)?;
    let front_to_down = pitch_90.apply_direction([1.0, 0.0, 0.0])?;
    assert!(approx_eq(front_to_down[0], 0.0, 1.0e-12));
    assert!(approx_eq(front_to_down[1], 0.0, 1.0e-12));
    assert!(approx_eq(front_to_down[2], -1.0, 1.0e-12));

    let roll_90 = FoaRotationMatrix::from_yaw_pitch_roll_deg(0.0, 0.0, 90.0)?;
    let left_to_up = roll_90.apply_direction([0.0, 1.0, 0.0])?;
    assert!(approx_eq(left_to_up[0], 0.0, 1.0e-12));
    assert!(approx_eq(left_to_up[1], 0.0, 1.0e-12));
    assert!(approx_eq(left_to_up[2], 1.0, 1.0e-12));

    let angles = EulerAngles::from_radians(FRAC_PI_2 * 0.5, -0.3, 0.4);
    let ypr = FoaRotationMatrix::from_euler(angles, RotationOrder::YawPitchRoll)?;
    let rpy = FoaRotationMatrix::from_euler(angles, RotationOrder::RollPitchYaw)?;
    assert_ne!(ypr.digest_fnv1a(), rpy.digest_fnv1a());
    Ok(())
}

#[test]
fn rotation_matrix_orthogonality_and_composition() -> Result<(), FoaRotationError> {
    let tol = default_tolerance();
    let r1 = FoaRotationMatrix::from_yaw_pitch_roll_deg(37.5, -18.2, 64.0)?;
    let r2 = FoaRotationMatrix::from_yaw_pitch_roll_deg(-125.0, 41.0, -15.5)?;
    let report1 = assert_orthogonal(&r1, tol)?;
    assert!(report1.is_valid);
    assert!(approx_eq(report1.determinant, 1.0, tol));

    let combined = r1.multiply(&r2);
    let report_combined = assert_orthogonal(&combined, tol)?;
    assert!(report_combined.is_valid);

    let frame = FoaFrame::encode_direction(0.7, -0.4, 1.2, FoaFormat::AcnSn3d)?;
    let seq = r1.apply_frame(&r2.apply_frame(&frame)?)?;
    let direct = combined.apply_frame(&frame)?;
    for idx in 0..4 {
        assert!(approx_eq(seq.channels[idx], direct.channels[idx], tol));
    }

    let inv = r1.transpose();
    let roundtrip = inv.apply_frame(&r1.apply_frame(&frame)?)?;
    for idx in 0..4 {
        assert!(approx_eq(roundtrip.channels[idx], frame.channels[idx], tol));
    }
    Ok(())
}

#[test]
fn energy_conservation_across_formats_and_slices() -> Result<(), FoaRotationError> {
    let tol = default_tolerance();
    let rot = FoaRotationMatrix::from_yaw_pitch_roll_deg(112.0, -33.0, 47.0)?;

    let acn = FoaFrame::encode_direction(PI / 5.0, -PI / 7.0, 0.85, FoaFormat::AcnSn3d)?;
    let acn_rot = rot.apply_frame(&acn)?;
    let acn_energy = assert_energy_conserved(&acn, &acn_rot, tol)?;
    assert!(acn_energy.is_conserved);

    let fuma = acn.to_fuma()?;
    let fuma_rot = rot.apply_frame(&fuma)?;
    let fuma_energy = assert_energy_conserved(&fuma, &fuma_rot, tol)?;
    assert!(fuma_energy.is_conserved);

    let acn_rot_from_fuma = fuma_rot.to_acn_sn3d()?;
    for idx in 0..4 {
        assert!(approx_eq(
            acn_rot.channels[idx],
            acn_rot_from_fuma.channels[idx],
            tol
        ));
    }

    let mut out_buf = [0.0; 4];
    rot.apply_slice(&fuma.channels, &mut out_buf, FoaFormat::FuMa)?;
    for idx in 0..4 {
        assert!(approx_eq(out_buf[idx], fuma_rot.channels[idx], tol));
    }
    Ok(())
}

#[test]
fn decoder_presets_and_spherical_energy() -> Result<(), FoaRotationError> {
    let oct = FoaDecodeMatrix::from_preset(
        FoaSpeakerPreset::Octahedron6,
        FoaDecoderMode::Basic,
        FoaFormat::AcnSn3d,
    )?;
    let oct_report = oct.verify_spherical_energy(256, 1.0e-9)?;
    assert!(oct_report.is_conserved);
    assert!(approx_eq(oct_report.mean_energy, 4.0 / 3.0, 1.0e-9));
    assert!(approx_eq(oct_report.ripple_db, 0.0, 1.0e-9));

    let cube_max_re = FoaDecodeMatrix::from_preset(
        FoaSpeakerPreset::Cube8,
        FoaDecoderMode::MaxRe,
        FoaFormat::FuMa,
    )?;
    let cube_report = cube_max_re.verify_spherical_energy(256, 1.0e-9)?;
    assert!(cube_report.is_conserved);
    assert!(approx_eq(cube_report.mean_energy, 10.0 / 9.0, 1.0e-9));
    assert!(approx_eq(cube_report.ripple_db, 0.0, 1.0e-9));

    let quad = FoaDecodeMatrix::from_preset(
        FoaSpeakerPreset::Quad,
        FoaDecoderMode::InPhase,
        FoaFormat::AcnSn3d,
    )?;
    let frame = FoaFrame::encode_direction(0.0, 0.0, 1.0, FoaFormat::AcnSn3d)?;
    let decoded = quad.decode_frame(&frame)?;
    assert_eq!(decoded.len(), 4);
    assert!(decoded[0] > decoded[1]);
    assert!(approx_eq(decoded[0], decoded[3], 1.0e-12));

    let surr = FoaDecodeMatrix::from_preset(
        FoaSpeakerPreset::Surround50,
        FoaDecoderMode::Basic,
        FoaFormat::AcnSn3d,
    )?;
    assert_eq!(surr.weights.len(), 5);
    Ok(())
}

#[test]
fn error_messages_and_boundary_validation() {
    let idx_err = acn_index_to_fuma(4);
    assert!(matches!(
        idx_err,
        Err(FoaRotationError::InvalidChannelIndex { index: 4 })
    ));
    if let Err(err) = idx_err {
        assert!(err.message_zh().contains("越界"));
    }

    let nan_err = FoaFrame::new([f64::NAN, 0.0, 0.0, 0.0], FoaFormat::AcnSn3d);
    assert!(matches!(
        nan_err,
        Err(FoaRotationError::NonFiniteValue { .. })
    ));
    if let Err(err) = nan_err {
        assert!(err.message_zh().contains("非有限"));
    }

    let mut bad_matrix = FoaRotationMatrix::identity();
    bad_matrix.entries[1][1] = 2.0;
    let ortho_check = validate_orthogonality(&bad_matrix, 1.0e-6);
    assert!(ortho_check.is_ok());
    if let Ok(report) = ortho_check {
        assert!(!report.is_valid);
    }
    let ortho_err = assert_orthogonal(&bad_matrix, 1.0e-6);
    assert!(matches!(
        ortho_err,
        Err(FoaRotationError::MatrixNotOrthogonal { .. })
    ));

    let mut out_short = [0.0; 2];
    let slice_err = FoaRotationMatrix::identity().apply_slice(
        &[1.0, 0.0, 0.0, 0.0],
        &mut out_short,
        FoaFormat::AcnSn3d,
    );
    assert!(matches!(
        slice_err,
        Err(FoaRotationError::InvalidSliceLength {
            expected: 4,
            actual: 2
        })
    ));

    let empty_err =
        FoaDecodeMatrix::from_speakers(vec![], FoaDecoderMode::Basic, FoaFormat::AcnSn3d);
    assert!(matches!(empty_err, Err(FoaRotationError::EmptySpeakers)));

    let dup_err = FoaDecodeMatrix::from_speakers(
        vec![
            SpeakerDirection {
                label: "L".to_string(),
                azimuth_deg: 30.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
            SpeakerDirection {
                label: "L".to_string(),
                azimuth_deg: -30.0,
                elevation_deg: 0.0,
                gain: 1.0,
            },
        ],
        FoaDecoderMode::Basic,
        FoaFormat::AcnSn3d,
    );
    assert!(matches!(
        dup_err,
        Err(FoaRotationError::DuplicateSpeakerLabel { .. })
    ));

    let bad_gain = FoaDecodeMatrix::from_speakers(
        vec![SpeakerDirection {
            label: "C".to_string(),
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            gain: 0.0,
        }],
        FoaDecoderMode::Basic,
        FoaFormat::AcnSn3d,
    );
    assert!(matches!(
        bad_gain,
        Err(FoaRotationError::InvalidSpeakerGain { .. })
    ));
}
