use std::collections::BTreeMap;

use super::{
    CartesianBoxCoord, ClampReason, ElevationClampPolicy, ElevationCollapseMode,
    ObjectDivergenceSpec, ObjectPanInput, SpatialPanClampError, SpeakerLayoutProfile,
    cartesian_box_to_spherical_dome, clamp_elevation_for_dome, evaluate_batch_pan_specs,
    evaluate_object_pan_spec, normalize_divergence_energy, spherical_dome_to_cartesian_box,
};

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn cartesian_and_spherical_round_trip_cardinal_points() -> Result<(), SpatialPanClampError> {
    let cases = [
        CartesianBoxCoord::new(0.0, 0.0, 0.0)?,
        CartesianBoxCoord::new(0.0, 1.0, 0.0)?,
        CartesianBoxCoord::new(1.0, 0.0, 0.0)?,
        CartesianBoxCoord::new(-1.0, 0.0, 0.0)?,
        CartesianBoxCoord::new(0.0, -1.0, 0.0)?,
        CartesianBoxCoord::new(0.0, 0.0, 1.0)?,
        CartesianBoxCoord::new(0.6, 0.8, 0.5)?,
        CartesianBoxCoord::new(-1.0, 1.0, 1.0)?,
    ];
    for orig in cases {
        let sph = orig.to_spherical_dome()?;
        let back = sph.to_cartesian_box()?;
        assert!(approx_eq(orig.x, back.x, 1e-9));
        assert!(approx_eq(orig.y, back.y, 1e-9));
        assert!(approx_eq(orig.z, back.z, 1e-9));
    }
    Ok(())
}

#[test]
fn cartesian_box_angles_match_expected_conventions() -> Result<(), SpatialPanClampError> {
    let front = cartesian_box_to_spherical_dome(CartesianBoxCoord::new(0.0, 1.0, 0.0)?)?;
    assert!(approx_eq(front.azimuth_deg, 0.0, 1e-9));
    assert!(approx_eq(front.elevation_deg, 0.0, 1e-9));
    assert!(approx_eq(front.radius, 1.0, 1e-9));

    let right = cartesian_box_to_spherical_dome(CartesianBoxCoord::new(1.0, 0.0, 0.0)?)?;
    assert!(approx_eq(right.azimuth_deg, 90.0, 1e-9));
    assert!(approx_eq(right.elevation_deg, 0.0, 1e-9));

    let left = cartesian_box_to_spherical_dome(CartesianBoxCoord::new(-1.0, 0.0, 0.0)?)?;
    assert!(approx_eq(left.azimuth_deg, -90.0, 1e-9));

    let zenith = cartesian_box_to_spherical_dome(CartesianBoxCoord::new(0.0, 0.0, 1.0)?)?;
    assert!(approx_eq(zenith.azimuth_deg, 0.0, 1e-9));
    assert!(approx_eq(zenith.elevation_deg, 90.0, 1e-9));
    assert!(approx_eq(zenith.radius, 1.0, 1e-9));
    Ok(())
}

#[test]
fn negative_zero_and_clamped_constructor_work() -> Result<(), SpatialPanClampError> {
    let c = CartesianBoxCoord::from_clamped(-0.0, 2.5, -0.4)?;
    assert_eq!(c.x.to_bits(), 0.0_f64.to_bits());
    assert!(approx_eq(c.y, 1.0, 1e-12));
    assert_eq!(c.z.to_bits(), 0.0_f64.to_bits());
    Ok(())
}

#[test]
fn spherical_unit_dome_rejects_excess_radius() {
    let res = super::SphericalDomeCoord::new_unit_dome(0.0, 30.0, 1.2);
    assert!(matches!(
        res,
        Err(SpatialPanClampError::CoordinateOutOfRange {
            field: "radius",
            ..
        })
    ));
}

#[test]
fn non_finite_and_out_of_range_errors_have_zh_messages() {
    let err_nan = CartesianBoxCoord::new(f64::NAN, 0.0, 0.0);
    assert!(matches!(
        err_nan,
        Err(SpatialPanClampError::NonFiniteValue { field: "x" })
    ));
    if let Err(err) = err_nan {
        assert!(!err.message_zh().is_empty());
        assert!(err.to_string().contains("NaN"));
    }

    let err_z = CartesianBoxCoord::new(0.0, 0.0, -0.1);
    assert!(matches!(
        err_z,
        Err(SpatialPanClampError::CoordinateOutOfRange { field: "z", .. })
    ));
}

#[test]
fn elevation_collapse_without_overhead_speakers_all_modes() -> Result<(), SpatialPanClampError> {
    let hard = ElevationClampPolicy::new(
        SpeakerLayoutProfile::Stereo20,
        ElevationCollapseMode::HardFloor,
        0.0,
        0.5,
        0.5,
    )?;
    let r_hard = clamp_elevation_for_dome(45.0, hard)?;
    assert!(r_hard.was_clamped);
    assert!(approx_eq(r_hard.clamped_elevation_deg, 0.0, 1e-12));
    assert!(approx_eq(r_hard.energy_gain_scale, 1.0, 1e-12));
    assert_eq!(r_hard.reason, ClampReason::NoOverheadHardFloor);

    let soft = ElevationClampPolicy::new(
        SpeakerLayoutProfile::Surround51,
        ElevationCollapseMode::SoftShoulder,
        0.0,
        0.8,
        0.4,
    )?;
    let r_soft = clamp_elevation_for_dome(60.0, soft)?;
    assert!(r_soft.was_clamped);
    assert!(approx_eq(r_soft.clamped_elevation_deg, 0.0, 1e-12));
    assert!(r_soft.energy_gain_scale >= 0.4 && r_soft.energy_gain_scale < 1.0);
    assert_eq!(r_soft.reason, ClampReason::NoOverheadSoftCollapse);

    let att = ElevationClampPolicy::default_for_layout(SpeakerLayoutProfile::Surround71);
    let r_att = clamp_elevation_for_dome(90.0, att)?;
    assert!(r_att.was_clamped);
    assert!(approx_eq(r_att.clamped_elevation_deg, 0.0, 1e-12));
    assert!(r_att.energy_gain_scale >= 0.5 && r_att.energy_gain_scale < 1.0);
    assert_eq!(r_att.reason, ClampReason::NoOverheadAttenuated);

    let zero_el = clamp_elevation_for_dome(0.0, att)?;
    assert!(!zero_el.was_clamped);
    assert_eq!(zero_el.reason, ClampReason::WithinDome);
    Ok(())
}

#[test]
fn overhead_layouts_apply_dome_cap_and_labels() -> Result<(), SpatialPanClampError> {
    let policy_712 = ElevationClampPolicy::default_for_layout(SpeakerLayoutProfile::Atmos712);
    assert!(SpeakerLayoutProfile::Atmos712.has_overhead_speakers());
    assert_eq!(SpeakerLayoutProfile::Atmos712.channel_count(), 10);
    assert!(!SpeakerLayoutProfile::Atmos712.label_zh().is_empty());

    let inside = clamp_elevation_for_dome(45.0, policy_712)?;
    assert!(!inside.was_clamped);
    assert_eq!(inside.reason, ClampReason::WithinDome);

    let capped = clamp_elevation_for_dome(85.0, policy_712)?;
    assert!(capped.was_clamped);
    assert!(approx_eq(capped.clamped_elevation_deg, 60.0, 1e-12));
    assert_eq!(capped.reason, ClampReason::OverheadCapApplied);
    assert!(!capped.reason.label_zh().is_empty());

    let policy_916 = ElevationClampPolicy::default_for_layout(SpeakerLayoutProfile::Atmos916);
    assert_eq!(SpeakerLayoutProfile::Atmos916.channel_count(), 16);
    let zenith = clamp_elevation_for_dome(90.0, policy_916)?;
    assert!(!zenith.was_clamped);
    Ok(())
}

#[test]
fn invalid_policy_and_channel_count_rejected() {
    let bad_cap = ElevationClampPolicy::new(
        SpeakerLayoutProfile::Atmos714,
        ElevationCollapseMode::HardFloor,
        120.0,
        0.5,
        0.5,
    );
    assert!(matches!(
        bad_cap,
        Err(SpatialPanClampError::InvalidPolicyParameter {
            field: "overhead_cap_deg"
        })
    ));

    let bad_gain = ElevationClampPolicy::new(
        SpeakerLayoutProfile::Stereo20,
        ElevationCollapseMode::AttenuateAndFlatten,
        0.0,
        0.5,
        0.0,
    );
    assert!(matches!(
        bad_gain,
        Err(SpatialPanClampError::InvalidPolicyParameter {
            field: "min_attenuation_gain"
        })
    ));

    let bad_ch = ObjectDivergenceSpec::focused(0);
    assert!(matches!(
        bad_ch,
        Err(SpatialPanClampError::InvalidChannelCount { channel_count: 0 })
    ));

    let bad_ch_hi = ObjectDivergenceSpec::new(0.2, 0.2, 0.2, 0.1, 17);
    assert!(matches!(
        bad_ch_hi,
        Err(SpatialPanClampError::InvalidChannelCount { channel_count: 17 })
    ));
}

#[test]
fn divergence_energy_is_constant_power_normalized() -> Result<(), SpatialPanClampError> {
    let focused = normalize_divergence_energy(ObjectDivergenceSpec::focused(6)?, true)?;
    assert!(approx_eq(focused.direct_energy_weight, 1.0, 1e-12));
    assert!(approx_eq(focused.diffuse_energy_weight, 0.0, 1e-12));
    assert!(approx_eq(focused.total_energy, 1.0, 1e-9));
    assert!(approx_eq(focused.energy_deviation_db, 0.0, 1e-9));
    assert_eq!(focused.per_channel_gains.len(), 6);

    let full_div =
        normalize_divergence_energy(ObjectDivergenceSpec::new(1.0, 1.0, 1.0, 1.0, 12)?, true)?;
    assert!(approx_eq(full_div.direct_energy_weight, 0.0, 1e-12));
    assert!(approx_eq(full_div.diffuse_energy_weight, 1.0, 1e-12));
    assert!(approx_eq(full_div.total_energy, 1.0, 1e-9));
    let expected_each = (1.0_f64 / 12.0).sqrt();
    for g in full_div.per_channel_gains.values() {
        assert!(approx_eq(*g, expected_each, 1e-9));
    }

    let no_overhead =
        normalize_divergence_energy(ObjectDivergenceSpec::new(0.0, 0.0, 1.0, 0.0, 2)?, false)?;
    assert_eq!(no_overhead.per_axis_weights, [0.0, 0.0, 0.0]);
    assert!(approx_eq(no_overhead.total_energy, 1.0, 1e-9));
    Ok(())
}

#[test]
fn full_evaluation_and_batch_report_are_deterministic() -> Result<(), SpatialPanClampError> {
    let policy = ElevationClampPolicy::default_for_layout(SpeakerLayoutProfile::Surround51);
    let input_elevated = ObjectPanInput {
        position: CartesianBoxCoord::new(0.5, 0.5, 0.8)?,
        divergence: ObjectDivergenceSpec::new(0.4, 0.3, 0.7, 0.5, 6)?,
        gain_linear: 1.0,
    };
    let eval = evaluate_object_pan_spec(input_elevated, policy)?;
    assert!(eval.clamp_result.was_clamped);
    assert!(approx_eq(eval.cartesian_clamped.z, 0.0, 1e-12));
    assert!(approx_eq(eval.normalized_energy.total_energy, 1.0, 1e-9));
    assert!(eval.effective_gain_linear < 1.0 && eval.effective_gain_linear >= 0.5);

    let input_floor = ObjectPanInput {
        position: CartesianBoxCoord::new(-0.5, 0.5, 0.0)?,
        divergence: ObjectDivergenceSpec::focused(6)?,
        gain_linear: 0.8,
    };
    let mut batch = BTreeMap::new();
    batch.insert(101, input_elevated);
    batch.insert(202, input_floor);
    let report = evaluate_batch_pan_specs(&batch, policy)?;
    assert_eq!(report.results.len(), 2);
    assert!(report.clamped_object_ids.contains(&101));
    assert!(!report.clamped_object_ids.contains(&202));
    assert_eq!(
        report.reason_counts.get(&ClampReason::NoOverheadAttenuated),
        Some(&1)
    );
    assert_eq!(report.reason_counts.get(&ClampReason::WithinDome), Some(&1));

    let empty = BTreeMap::new();
    assert!(matches!(
        evaluate_batch_pan_specs(&empty, policy),
        Err(SpatialPanClampError::EmptyBatch)
    ));
    Ok(())
}

#[test]
fn spherical_round_trip_rejects_invalid_azimuth() {
    let res = spherical_dome_to_cartesian_box(super::SphericalDomeCoord {
        azimuth_deg: 200.0,
        elevation_deg: 10.0,
        radius: 0.5,
    });
    assert!(matches!(
        res,
        Err(SpatialPanClampError::CoordinateOutOfRange {
            field: "azimuth_deg",
            ..
        })
    ));
}
