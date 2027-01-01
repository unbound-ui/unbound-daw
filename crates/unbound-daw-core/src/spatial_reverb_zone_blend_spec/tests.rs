use super::{
    AcousticPortalSpec, CrossfadeCurve, DryWetMixPolicy, ReverbZoneAcousticProfile,
    ReverbZoneShape, ReverbZoneSpec, SpatialBlendError, SpatialReverbZoneBlendSolver, Vec3,
    crossfade_dry_wet_pair,
};

fn make_profile(
    rt60: f64,
    pre_delay: f64,
    damping: f64,
    wet_trim_db: f64,
) -> ReverbZoneAcousticProfile {
    ReverbZoneAcousticProfile {
        rt60_seconds: rt60,
        pre_delay_ms: pre_delay,
        early_reflection_gain: 0.65,
        late_tail_gain: 0.75,
        hf_damping_hz: damping,
        wet_trim_db,
    }
}

fn make_box_zone(
    zone_id: u32,
    label_zh: &str,
    center: (f64, f64, f64),
    half: (f64, f64, f64),
    margin: f64,
    priority: i32,
    is_fallback: bool,
    profile: ReverbZoneAcousticProfile,
) -> ReverbZoneSpec {
    ReverbZoneSpec {
        zone_id,
        label_zh: label_zh.to_string(),
        center_m: Vec3 {
            x: center.0,
            y: center.1,
            z: center.2,
        },
        shape: ReverbZoneShape::AxisAlignedBox {
            half_extents_m: Vec3 {
                x: half.0,
                y: half.1,
                z: half.2,
            },
        },
        blend_margin_m: margin,
        priority,
        is_fallback,
        profile,
    }
}

#[test]
fn crossfade_curve_endpoints_and_equal_power_conservation() -> Result<(), SpatialBlendError> {
    let curves = [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::SmoothStep,
        CrossfadeCurve::QuinticHermite,
    ];
    for curve in curves {
        let (a0, b0) = curve.evaluate_pair(0.0)?;
        let (a1, b1) = curve.evaluate_pair(1.0)?;
        assert!((a0 - 1.0).abs() < 1e-12);
        assert!(b0.abs() < 1e-12);
        assert!(a1.abs() < 1e-12);
        assert!((b1 - 1.0).abs() < 1e-12);
    }

    let (ea, eb) = CrossfadeCurve::EqualPower.evaluate_pair(0.37)?;
    assert!((ea * ea + eb * eb - 1.0).abs() < 1e-12);
    Ok(())
}

#[test]
fn dry_wet_mix_policies_respect_bounds_and_energy() -> Result<(), SpatialBlendError> {
    let ep = DryWetMixPolicy::EqualPower.compute_gains(0.5, 0.0)?;
    assert!((ep.energy_sum - 1.0).abs() < 1e-12);
    assert!((ep.dry_gain - ep.wet_gain).abs() < 1e-12);

    let lin = DryWetMixPolicy::Linear.compute_gains(0.25, 0.0)?;
    assert!((lin.dry_gain + lin.wet_gain - 1.0).abs() < 1e-12);

    let cgs = DryWetMixPolicy::ConstantGainSum.compute_gains(0.4, 0.0)?;
    assert!((cgs.dry_gain + cgs.wet_gain - 1.0).abs() < 1e-12);

    let err = DryWetMixPolicy::EqualPower.compute_gains(1.5, 0.0);
    assert_eq!(err, Err(SpatialBlendError::InvalidDryWetRatio));
    Ok(())
}

#[test]
fn portal_occlusion_reduces_transmission_and_lowpass_cutoff() -> Result<(), SpatialBlendError> {
    let mut solver = SpatialReverbZoneBlendSolver::new();
    solver.register_zone(make_box_zone(
        1,
        "大厅",
        (-5.0, 0.0, 0.0),
        (4.0, 4.0, 3.0),
        2.0,
        10,
        false,
        make_profile(2.2, 24.0, 12_000.0, 0.0),
    ))?;
    solver.register_zone(make_box_zone(
        2,
        "走廊",
        (5.0, 0.0, 0.0),
        (4.0, 3.0, 2.5),
        2.0,
        5,
        false,
        make_profile(0.9, 8.0, 8_000.0, -3.0),
    ))?;

    solver.register_portal(AcousticPortalSpec {
        portal_id: 100,
        zone_a: 1,
        zone_b: 2,
        center_m: Vec3::new(0.0, 0.0, 0.0)?,
        width_m: 2.0,
        height_m: 2.2,
        opening_ratio: 1.0,
        wall_occlusion: 0.1,
        diffraction_factor: 0.4,
    })?;
    solver.register_portal(AcousticPortalSpec {
        portal_id: 101,
        zone_a: 1,
        zone_b: 2,
        center_m: Vec3::new(0.0, 0.0, 0.0)?,
        width_m: 2.0,
        height_m: 2.2,
        opening_ratio: 0.1,
        wall_occlusion: 0.85,
        diffraction_factor: 0.2,
    })?;

    let listener = Vec3::new(-4.0, 0.0, 0.0)?;
    let source = Vec3::new(4.0, 0.0, 0.0)?;
    let open_tx = solver.evaluate_portal(100, listener, source)?;
    let closed_tx = solver.evaluate_portal(101, listener, source)?;

    assert!(open_tx.combined_transmission > closed_tx.combined_transmission);
    assert!(open_tx.lowpass_cutoff_hz > closed_tx.lowpass_cutoff_hz);
    assert!(open_tx.effective_occlusion < closed_tx.effective_occlusion);
    assert!(open_tx.propagation_delay_ms > 0.0);
    Ok(())
}

#[test]
fn solver_blends_zones_deterministically_with_normalized_weights() -> Result<(), SpatialBlendError>
{
    let mut solver = SpatialReverbZoneBlendSolver::new();
    solver.register_zone(make_box_zone(
        10,
        "演奏厅",
        (-3.0, 0.0, 0.0),
        (3.0, 4.0, 3.0),
        4.0,
        10,
        false,
        make_profile(2.8, 30.0, 14_000.0, 0.0),
    ))?;
    solver.register_zone(make_box_zone(
        20,
        "控制室",
        (3.0, 0.0, 0.0),
        (3.0, 4.0, 3.0),
        4.0,
        8,
        true,
        make_profile(0.45, 4.0, 18_000.0, -2.0),
    ))?;
    solver.register_portal(AcousticPortalSpec {
        portal_id: 7,
        zone_a: 10,
        zone_b: 20,
        center_m: Vec3::new(0.0, 0.0, 0.0)?,
        width_m: 1.5,
        height_m: 2.1,
        opening_ratio: 0.6,
        wall_occlusion: 0.35,
        diffraction_factor: 0.3,
    })?;

    let listener = Vec3::new(0.0, 0.0, 0.0)?;
    let source = Vec3::new(-2.0, 0.0, 0.0)?;
    let run_a = solver.solve(
        listener,
        source,
        0.35,
        CrossfadeCurve::QuinticHermite,
        DryWetMixPolicy::EqualPower,
    )?;
    let run_b = solver.solve(
        listener,
        source,
        0.35,
        CrossfadeCurve::QuinticHermite,
        DryWetMixPolicy::EqualPower,
    )?;

    assert_eq!(run_a.fingerprint_fnv1a64, run_b.fingerprint_fnv1a64);
    assert!((run_a.total_weight_sum - 1.0).abs() < 1e-9);
    assert_eq!(run_a.active_zone_count, 2);
    assert!(run_a.blended_rt60_seconds > 0.45 && run_a.blended_rt60_seconds < 2.8);
    Ok(())
}

#[test]
fn fallback_zone_and_chinese_error_messages_work() -> Result<(), SpatialBlendError> {
    let mut solver = SpatialReverbZoneBlendSolver::new();
    let empty_err = solver.solve(
        Vec3::new(0.0, 0.0, 0.0)?,
        Vec3::new(1.0, 0.0, 0.0)?,
        0.5,
        CrossfadeCurve::Linear,
        DryWetMixPolicy::Linear,
    );
    assert_eq!(empty_err, Err(SpatialBlendError::EmptyZoneRegistry));
    if let Err(err) = empty_err {
        assert!(!err.message_zh().is_empty());
        assert!(err.message_zh().contains("混响区域"));
    }

    solver.register_zone(ReverbZoneSpec {
        zone_id: 99,
        label_zh: "室外默认域".to_string(),
        center_m: Vec3::new(0.0, 0.0, 0.0)?,
        shape: ReverbZoneShape::Sphere { radius_m: 1.0 },
        blend_margin_m: 0.5,
        priority: -1,
        is_fallback: true,
        profile: make_profile(0.35, 12.0, 16_000.0, -6.0),
    })?;

    let state = solver.solve(
        Vec3::new(100.0, 0.0, 0.0)?,
        Vec3::new(101.0, 0.0, 0.0)?,
        0.25,
        CrossfadeCurve::SmoothStep,
        DryWetMixPolicy::Linear,
    )?;
    assert_eq!(state.dominant_zone_id, 99);
    assert_eq!(state.active_zone_count, 1);

    let nan_err = Vec3::new(f64::NAN, 0.0, 0.0);
    assert_eq!(
        nan_err,
        Err(SpatialBlendError::NonFiniteInput { field: "x" })
    );
    if let Err(err) = nan_err {
        assert!(err.message_zh().contains("非法数值"));
    }
    Ok(())
}

#[test]
fn portal_validation_rejects_self_loop_and_unknown_zone() -> Result<(), SpatialBlendError> {
    let mut solver = SpatialReverbZoneBlendSolver::new();
    solver.register_zone(make_box_zone(
        1,
        "录音棚",
        (0.0, 0.0, 0.0),
        (3.0, 3.0, 2.5),
        1.0,
        1,
        false,
        make_profile(0.6, 5.0, 15_000.0, 0.0),
    ))?;

    let self_loop = solver.register_portal(AcousticPortalSpec {
        portal_id: 1,
        zone_a: 1,
        zone_b: 1,
        center_m: Vec3::new(0.0, 0.0, 0.0)?,
        width_m: 1.0,
        height_m: 2.0,
        opening_ratio: 0.5,
        wall_occlusion: 0.2,
        diffraction_factor: 0.2,
    });
    assert_eq!(
        self_loop,
        Err(SpatialBlendError::SelfLoopPortal { portal_id: 1 })
    );

    let unknown = solver.register_portal(AcousticPortalSpec {
        portal_id: 2,
        zone_a: 1,
        zone_b: 404,
        center_m: Vec3::new(0.0, 0.0, 0.0)?,
        width_m: 1.0,
        height_m: 2.0,
        opening_ratio: 0.5,
        wall_occlusion: 0.2,
        diffraction_factor: 0.2,
    });
    assert_eq!(
        unknown,
        Err(SpatialBlendError::UnknownPortalEndpoint {
            portal_id: 2,
            zone_id: 404,
        })
    );
    Ok(())
}

#[test]
fn crossfade_dry_wet_pair_mixes_cleanly() -> Result<(), SpatialBlendError> {
    let out_start = crossfade_dry_wet_pair(
        1.0,
        0.5,
        -0.5,
        0.0,
        0.5,
        CrossfadeCurve::Linear,
        DryWetMixPolicy::Linear,
    )?;
    assert!((out_start - 0.75).abs() < 1e-12);

    let out_end = crossfade_dry_wet_pair(
        1.0,
        0.5,
        -0.5,
        1.0,
        0.5,
        CrossfadeCurve::Linear,
        DryWetMixPolicy::Linear,
    )?;
    assert!((out_end - 0.25).abs() < 1e-12);
    Ok(())
}
