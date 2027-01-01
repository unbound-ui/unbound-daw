use super::{
    Direction3, NormalizationMode, SpeakerPair, SpeakerPosition, SpeakerTriplet, VbapDimension,
    VbapError, VbapLayout, VbapLayoutPreset,
};

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "actual={actual} expected={expected} tol={tol}"
    );
}

#[test]
fn presets_have_expected_channel_counts() {
    let stereo = VbapLayout::from_preset(VbapLayoutPreset::Stereo20);
    assert_eq!(stereo.speakers().len(), 2);
    assert_eq!(stereo.pairs().len(), 1);
    assert!(stereo.triplets().is_empty());

    let surround = VbapLayout::from_preset(VbapLayoutPreset::Surround51);
    assert_eq!(surround.speakers().len(), 5);
    assert_eq!(surround.pairs().len(), 5);

    let atmos = VbapLayout::from_preset(VbapLayoutPreset::Atmos714);
    assert_eq!(atmos.speakers().len(), 11);
    assert!(!atmos.triplets().is_empty());
}

#[test]
fn center_speaker_passthrough_is_unit_gain() -> Result<(), VbapError> {
    let layout = VbapLayout::from_preset(VbapLayoutPreset::Surround51);
    let result = layout.pan_2d(Direction3::horizontal(0.0), NormalizationMode::EqualPower)?;
    assert_eq!(result.dimension, VbapDimension::TwoD);
    assert_eq!(result.active_indices, vec![2]);
    assert_eq!(result.active_mask, 1u64 << 2);
    assert_approx(result.energy_l2, 1.0, 1e-6);
    for entry in &result.gains {
        if entry.channel_index == 2 {
            assert_approx(entry.gain, 1.0, 1e-6);
        } else {
            assert_approx(entry.gain, 0.0, 1e-6);
        }
    }
    Ok(())
}

#[test]
fn stereo_midpoint_equal_power_and_equal_amplitude() -> Result<(), VbapError> {
    let layout = VbapLayout::from_preset(VbapLayoutPreset::Stereo20);
    let l2 = layout.pan_2d(Direction3::horizontal(0.0), NormalizationMode::EqualPower)?;
    let expected_l2 = 0.5_f64.sqrt();
    assert_eq!(l2.active_indices, vec![0, 1]);
    assert_eq!(l2.active_mask, 0b11);
    assert_approx(l2.energy_l2, 1.0, 1e-6);
    assert_approx(l2.gain_for_channel(0).unwrap_or(-1.0), expected_l2, 1e-6);
    assert_approx(l2.gain_for_channel(1).unwrap_or(-1.0), expected_l2, 1e-6);

    let l1 = layout.pan_2d(
        Direction3::horizontal(0.0),
        NormalizationMode::EqualAmplitude,
    )?;
    assert_approx(l1.amplitude_l1, 1.0, 1e-6);
    assert_approx(l1.gain_for_channel(0).unwrap_or(-1.0), 0.5, 1e-6);
    assert_approx(l1.gain_for_channel(1).unwrap_or(-1.0), 0.5, 1e-6);
    Ok(())
}

#[test]
fn atmos_3d_height_channel_passthrough() -> Result<(), VbapError> {
    let layout = VbapLayout::from_preset(VbapLayoutPreset::Atmos714);
    let ltf = layout.pan_3d(Direction3::new(-45.0, 45.0), NormalizationMode::EqualPower)?;
    assert_eq!(ltf.dimension, VbapDimension::ThreeD);
    assert_eq!(ltf.active_indices, vec![7]);
    assert_eq!(ltf.active_mask, 1u64 << 7);
    assert_approx(ltf.gain_for_channel(7).unwrap_or(-1.0), 1.0, 1e-6);
    assert_approx(ltf.energy_l2, 1.0, 1e-6);

    let mid_high = layout.pan_3d(Direction3::new(0.0, 30.0), NormalizationMode::EqualPower)?;
    assert_approx(mid_high.energy_l2, 1.0, 1e-6);
    assert_approx(
        mid_high.gain_for_channel(7).unwrap_or(-1.0),
        mid_high.gain_for_channel(8).unwrap_or(-2.0),
        1e-6,
    );
    assert!(mid_high.gain_for_channel(7).unwrap_or(0.0) > 0.0);
    Ok(())
}

#[test]
fn rejects_singular_2d_and_coplanar_3d_matrices() -> Result<(), VbapError> {
    let collinear_2d = VbapLayout::custom(
        vec![
            SpeakerPosition::new(0, "F", 0.0, 0.0),
            SpeakerPosition::new(1, "B", 180.0, 0.0),
        ],
        vec![SpeakerPair::new(0, 1)],
        Vec::new(),
    )?;
    let err_2d = collinear_2d.pan_2d(Direction3::horizontal(90.0), NormalizationMode::EqualPower);
    assert!(matches!(
        err_2d,
        Err(VbapError::SingularMatrix {
            dimension: VbapDimension::TwoD,
            ..
        })
    ));
    if let Err(err) = err_2d {
        let msg = err.to_string();
        assert!(msg.contains("奇异"));
    }

    let coplanar_3d = VbapLayout::custom(
        vec![
            SpeakerPosition::new(0, "L", -30.0, 0.0),
            SpeakerPosition::new(1, "C", 0.0, 0.0),
            SpeakerPosition::new(2, "R", 30.0, 0.0),
        ],
        Vec::new(),
        vec![SpeakerTriplet::new(0, 1, 2)],
    )?;
    let err_3d = coplanar_3d.pan_3d(Direction3::new(0.0, 20.0), NormalizationMode::EqualPower);
    assert!(matches!(
        err_3d,
        Err(VbapError::SingularMatrix {
            dimension: VbapDimension::ThreeD,
            ..
        })
    ));
    if let Err(err) = err_3d {
        let msg = err.to_string();
        assert!(msg.contains("共面"));
    }
    Ok(())
}

#[test]
fn rejects_non_finite_coordinates() {
    let layout = VbapLayout::from_preset(VbapLayoutPreset::Atmos714);
    let err_nan = layout.pan_2d(
        Direction3::new(f64::NAN, 0.0),
        NormalizationMode::EqualPower,
    );
    assert!(matches!(err_nan, Err(VbapError::NonFiniteDirection { .. })));

    let err_inf = layout.pan_3d(
        Direction3::new(0.0, f64::INFINITY),
        NormalizationMode::EqualPower,
    );
    assert!(matches!(err_inf, Err(VbapError::NonFiniteDirection { .. })));

    let err_spk = VbapLayout::custom(
        vec![SpeakerPosition::new(0, "X", f64::NEG_INFINITY, 0.0)],
        Vec::new(),
        Vec::new(),
    );
    assert!(matches!(
        err_spk,
        Err(VbapError::NonFiniteSpeakerCoordinate { channel_index: 0 })
    ));
    if let Err(err) = err_spk {
        assert!(err.to_string().contains("非有限"));
    }
}

#[test]
fn left_right_mirror_symmetry_holds() -> Result<(), VbapError> {
    let surround = VbapLayout::from_preset(VbapLayoutPreset::Surround51);
    let left_dir = Direction3::horizontal(-20.0);
    let right_dir = left_dir.mirrored_azimuth();
    let res_l = surround.pan_2d(left_dir, NormalizationMode::EqualPower)?;
    let res_r = surround.pan_2d(right_dir, NormalizationMode::EqualPower)?;
    assert_approx(
        res_l.gain_for_channel(0).unwrap_or(-1.0),
        res_r.gain_for_channel(1).unwrap_or(-2.0),
        1e-6,
    );
    assert_approx(
        res_l.gain_for_channel(2).unwrap_or(-1.0),
        res_r.gain_for_channel(2).unwrap_or(-2.0),
        1e-6,
    );

    let atmos = VbapLayout::from_preset(VbapLayoutPreset::Atmos714);
    let dir_l = Direction3::new(-55.0, 22.0);
    let dir_r = dir_l.mirrored_azimuth();
    let a_l = atmos.pan_3d(dir_l, NormalizationMode::EqualPower)?;
    let a_r = atmos.pan_3d(dir_r, NormalizationMode::EqualPower)?;
    assert_approx(
        a_l.gain_for_channel(0).unwrap_or(-1.0),
        a_r.gain_for_channel(1).unwrap_or(-2.0),
        1e-6,
    );
    assert_approx(
        a_l.gain_for_channel(3).unwrap_or(-1.0),
        a_r.gain_for_channel(4).unwrap_or(-2.0),
        1e-6,
    );
    assert_approx(
        a_l.gain_for_channel(7).unwrap_or(-1.0),
        a_r.gain_for_channel(8).unwrap_or(-2.0),
        1e-6,
    );
    Ok(())
}

#[test]
fn deterministic_gain_table_ordering() -> Result<(), VbapError> {
    let layout = VbapLayout::custom(
        vec![
            SpeakerPosition::new(4, "Rs", 110.0, 0.0),
            SpeakerPosition::new(0, "L", -30.0, 0.0),
            SpeakerPosition::new(2, "C", 0.0, 0.0),
        ],
        vec![SpeakerPair::new(0, 2), SpeakerPair::new(2, 4)],
        Vec::new(),
    )?;
    let result = layout.pan_2d(Direction3::horizontal(15.0), NormalizationMode::EqualPower)?;
    let order: Vec<usize> = result
        .gains
        .iter()
        .map(|entry| entry.channel_index)
        .collect();
    assert_eq!(order, vec![0, 2, 4]);
    assert_eq!(result.active_indices, vec![2, 4]);
    assert_eq!(result.active_mask, (1u64 << 2) | (1u64 << 4));
    Ok(())
}
