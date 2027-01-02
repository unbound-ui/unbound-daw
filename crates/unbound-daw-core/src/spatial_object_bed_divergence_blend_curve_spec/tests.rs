use super::{
    BinauralDivergencePolicy, DivergenceBlendCurveKind, DivergenceCurveParams, DivergenceLut,
    DivergenceMode, DivergenceSpecError, ObjectBedDivergenceMatrix, ObjectBedDivergenceRoute,
    SpatialObjectPosition, UnifiedBedLayout, compute_divergence_fingerprint, compute_energy_sum,
    default_lut_samples, default_params_for_layout, evaluate_blend_curve,
    evaluate_curve_with_binaural, max_atmos_total_channels, max_speaker_channels, sanitize_f64,
    verify_curve_monotonicity,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_route(
    route_id: u32,
    divergence: f64,
    params: DivergenceCurveParams,
    channels: &[usize],
) -> Result<ObjectBedDivergenceRoute, DivergenceSpecError> {
    let mut target_bed_channels = BTreeSet::new();
    for &ch in channels {
        target_bed_channels.insert(ch);
    }
    Ok(ObjectBedDivergenceRoute {
        route_id,
        label_zh: String::from("主唱空间对象"),
        divergence,
        position: SpatialObjectPosition::new(0.25, 0.5, 0.3)?,
        params,
        muted: false,
        solo: false,
        target_bed_channels,
    })
}

#[test]
fn layout_channel_budgets_match_atmos_limit() {
    let layouts = [
        (UnifiedBedLayout::Stereo20, 2, 126, false),
        (UnifiedBedLayout::Surround51, 6, 122, false),
        (UnifiedBedLayout::Atmos712, 10, 118, true),
        (UnifiedBedLayout::Atmos714, 12, 116, true),
        (UnifiedBedLayout::Atmos914, 14, 114, true),
        (UnifiedBedLayout::Atmos916, 16, 112, true),
    ];
    for (layout, expected_ch, expected_obj, expected_height) in layouts {
        assert_eq!(layout.channel_count(), expected_ch);
        assert_eq!(layout.max_object_count(), expected_obj);
        assert_eq!(
            layout.channel_count() + layout.max_object_count(),
            max_atmos_total_channels()
        );
        assert_eq!(layout.has_height_bed(), expected_height);
        assert!(!layout.label_zh().is_empty());
    }
    assert_eq!(max_speaker_channels(), 16);
    assert_eq!(default_lut_samples(), 65);
}

#[test]
fn equal_power_curves_conserve_energy() -> Result<(), DivergenceSpecError> {
    let kinds = [
        DivergenceBlendCurveKind::EqualPower,
        DivergenceBlendCurveKind::SCurveEqualPower,
        DivergenceBlendCurveKind::ExponentialFocus,
        DivergenceBlendCurveKind::CenterWeighted,
    ];
    for kind in kinds {
        let params = DivergenceCurveParams {
            kind,
            exponent: 2.0,
            center_bias: 0.75,
            ..DivergenceCurveParams::default()
        };
        for step in 0..=20 {
            let d = (step as f64) / 20.0;
            let gains = evaluate_blend_curve(d, &params)?;
            assert!(gains.is_energy_conserved(1e-9));
            assert!(gains.energy_error_db().abs() < 1e-6);
        }
    }
    Ok(())
}

#[test]
fn linear_and_smoothstep_curves_conserve_amplitude() -> Result<(), DivergenceSpecError> {
    for kind in [
        DivergenceBlendCurveKind::Linear,
        DivergenceBlendCurveKind::SmoothStep,
    ] {
        let params = DivergenceCurveParams {
            kind,
            ..DivergenceCurveParams::default()
        };
        for step in 0..=10 {
            let d = (step as f64) / 10.0;
            let gains = evaluate_blend_curve(d, &params)?;
            assert!((gains.amplitude_sum - 1.0).abs() < 1e-9);
        }
    }
    Ok(())
}

#[test]
fn mode_overrides_and_height_coupling_behave_as_specified() -> Result<(), DivergenceSpecError> {
    let disabled = DivergenceCurveParams {
        mode: DivergenceMode::Disabled,
        ..DivergenceCurveParams::default()
    };
    let g_disabled = evaluate_blend_curve(0.8, &disabled)?;
    assert_eq!(g_disabled.effective_divergence, 0.0);
    assert!((g_disabled.object_gain - 1.0).abs() < 1e-12);
    assert_eq!(g_disabled.bed_gain, 0.0);
    assert_eq!(g_disabled.height_bed_gain, 0.0);

    let bed_lock = DivergenceCurveParams {
        mode: DivergenceMode::BedLock,
        height_coupling: 0.5,
        ..DivergenceCurveParams::default()
    };
    let g_lock = evaluate_blend_curve(0.2, &bed_lock)?;
    assert_eq!(g_lock.effective_divergence, 1.0);
    assert!(g_lock.object_gain.abs() < 1e-12);
    assert!((g_lock.bed_gain - 1.0).abs() < 1e-12);
    assert!((g_lock.height_bed_gain - 0.5).abs() < 1e-12);

    let pan_only = DivergenceCurveParams {
        mode: DivergenceMode::PanOnly,
        height_coupling: 1.0,
        ..DivergenceCurveParams::default()
    };
    let g_pan = evaluate_blend_curve(0.5, &pan_only)?;
    assert_eq!(g_pan.height_bed_gain, 0.0);
    assert!(g_pan.bed_gain > 0.5);
    Ok(())
}

#[test]
fn all_curve_kinds_are_monotonic() -> Result<(), DivergenceSpecError> {
    let kinds = [
        DivergenceBlendCurveKind::Linear,
        DivergenceBlendCurveKind::EqualPower,
        DivergenceBlendCurveKind::SmoothStep,
        DivergenceBlendCurveKind::SCurveEqualPower,
        DivergenceBlendCurveKind::ExponentialFocus,
        DivergenceBlendCurveKind::CenterWeighted,
    ];
    for kind in kinds {
        let params = DivergenceCurveParams {
            kind,
            exponent: 1.8,
            center_bias: 0.4,
            ..DivergenceCurveParams::default()
        };
        assert!(verify_curve_monotonicity(&params, 65)?);
    }
    Ok(())
}

#[test]
fn lut_interpolation_matches_direct_evaluation() -> Result<(), DivergenceSpecError> {
    let params = DivergenceCurveParams::default();
    let lut = DivergenceLut::build(params, default_lut_samples())?;
    assert_eq!(lut.len(), 65);
    assert!(!lut.is_empty());

    let mid_lut = lut.lookup_interpolated(0.37)?;
    let mid_direct = evaluate_blend_curve(0.37, &params)?;
    assert!((mid_lut.object_gain - mid_direct.object_gain).abs() < 1e-3);
    assert!((mid_lut.bed_gain - mid_direct.bed_gain).abs() < 1e-3);

    let lut_repeat = DivergenceLut::build(params, default_lut_samples())?;
    assert_eq!(lut.fingerprint_fnv1a64(), lut_repeat.fingerprint_fnv1a64());
    Ok(())
}

#[test]
fn binaural_focus_policy_and_crossfeed_interlock() -> Result<(), DivergenceSpecError> {
    let params = DivergenceCurveParams {
        binaural_policy: BinauralDivergencePolicy::PreserveObjectFocus,
        ..DivergenceCurveParams::default()
    };
    let normal = evaluate_curve_with_binaural(0.8, &params, false)?;
    let binaural = evaluate_curve_with_binaural(0.8, &params, true)?;
    assert!(binaural.object_gain > normal.object_gain);
    assert!(binaural.bed_gain < normal.bed_gain);

    let mut matrix = ObjectBedDivergenceMatrix::new(UnifiedBedLayout::Atmos714);
    assert!(!matrix.binaural_monitor_enabled());
    assert!(!matrix.crossfeed_auto_bypassed());
    matrix.set_binaural_monitor(true);
    assert!(matrix.binaural_monitor_enabled());
    assert!(matrix.crossfeed_auto_bypassed());
    matrix.set_binaural_monitor(false);
    assert!(!matrix.crossfeed_auto_bypassed());
    Ok(())
}

#[test]
fn matrix_crud_solo_mute_and_determinism() -> Result<(), DivergenceSpecError> {
    let mut matrix = ObjectBedDivergenceMatrix::new(UnifiedBedLayout::Atmos712);
    let params = default_params_for_layout(UnifiedBedLayout::Atmos712);
    let r1 = make_route(1, 0.2, params, &[0, 1])?;
    let r2 = make_route(2, 0.7, params, &[2, 8, 9])?;
    matrix.insert_route(r1)?;
    matrix.insert_route(r2)?;
    assert_eq!(matrix.route_count(), 2);

    let dup_err = matrix.insert_route(make_route(1, 0.5, params, &[0])?);
    assert!(matches!(
        dup_err,
        Err(DivergenceSpecError::DuplicateRouteId { route_id: 1 })
    ));

    let fp1 = matrix.fingerprint_fnv1a64()?;
    let fp2 = matrix.fingerprint_fnv1a64()?;
    assert_eq!(fp1, fp2);

    let mut solo_route = make_route(2, 0.7, params, &[2, 8, 9])?;
    solo_route.solo = true;
    matrix.update_route(solo_route)?;
    let active = matrix.active_route_ids();
    assert_eq!(active.len(), 1);
    assert!(active.contains(&2));
    let eval = matrix.evaluate_all()?;
    assert_eq!(eval.get(&1).map(|g| g.object_gain), Some(0.0));
    assert!(matches!(eval.get(&2), Some(g) if g.bed_gain > 0.0));

    let removed = matrix.remove_route(1)?;
    assert_eq!(removed.route_id, 1);
    assert_eq!(matrix.route_count(), 1);
    Ok(())
}

#[test]
fn matrix_enforces_channel_budget_and_weight_normalization() -> Result<(), DivergenceSpecError> {
    let mut matrix = ObjectBedDivergenceMatrix::new(UnifiedBedLayout::Atmos916);
    let params = default_params_for_layout(UnifiedBedLayout::Atmos916);
    let max_obj = UnifiedBedLayout::Atmos916.max_object_count();
    for id in 0..max_obj {
        matrix.insert_route(make_route(id as u32, 0.5, params, &[0, 1])?)?;
    }
    let overflow = matrix.insert_route(make_route(999, 0.5, params, &[0])?);
    assert!(matches!(
        overflow,
        Err(DivergenceSpecError::ChannelBudgetExceeded { .. })
    ));

    let mut weights = BTreeMap::new();
    weights.insert(0usize, 3.0);
    weights.insert(1usize, 4.0);
    let norm = matrix.normalize_bed_weights(&weights)?;
    let w0 = match norm.get(&0) {
        Some(v) => *v,
        None => 0.0,
    };
    let w1 = match norm.get(&1) {
        Some(v) => *v,
        None => 0.0,
    };
    assert!((compute_energy_sum(w0, w1) - 1.0).abs() < 1e-9);
    assert!((w0 - 0.6).abs() < 1e-9);
    assert!((w1 - 0.8).abs() < 1e-9);
    Ok(())
}

#[test]
fn sanitization_and_chinese_error_messages_cover_invalid_inputs() {
    assert_eq!(sanitize_f64(f64::NAN), 0.0);
    assert_eq!(sanitize_f64(f64::INFINITY), 0.0);
    assert_eq!(sanitize_f64(1e-25), 0.0);
    assert_eq!(sanitize_f64(-0.0), 0.0);

    let params = DivergenceCurveParams::default();
    let nan_err = evaluate_blend_curve(f64::NAN, &params);
    assert!(matches!(
        nan_err,
        Err(DivergenceSpecError::NonFiniteInput { .. })
    ));
    let range_err = evaluate_blend_curve(1.5, &params);
    assert!(matches!(
        range_err,
        Err(DivergenceSpecError::OutOfRangeDivergence { .. })
    ));
    if let Err(err) = range_err {
        assert!(!err.message_zh().is_empty());
        assert_eq!(format!("{err}"), err.message_zh());
    }

    let pos_err = SpatialObjectPosition::new(1.2, 0.0, 0.0);
    assert!(matches!(
        pos_err,
        Err(DivergenceSpecError::InvalidCoordinate { .. })
    ));
    let lut_err = DivergenceLut::build(params, 1);
    assert!(matches!(
        lut_err,
        Err(DivergenceSpecError::InvalidLutSize { size: 1 })
    ));
    let mono_err = verify_curve_monotonicity(&params, 1);
    assert!(matches!(
        mono_err,
        Err(DivergenceSpecError::InvalidStepCount { steps: 1 })
    ));

    let g = DivergenceBlendCurveKind::EqualPower;
    assert!(!g.label_zh().is_empty());
    let fp = compute_divergence_fingerprint(
        UnifiedBedLayout::Atmos714,
        &super::DivergenceBlendGains {
            effective_divergence: 0.5,
            object_gain: 0.7071067811865476,
            bed_gain: 0.7071067811865476,
            height_bed_gain: 0.7071067811865476,
            energy_sum: 1.0,
            amplitude_sum: 1.4142135623730951,
        },
    );
    assert_ne!(fp, 0);
}
