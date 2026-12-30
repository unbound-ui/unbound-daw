use super::{
    CrossfadeParams, FadeCurveKind, FadeCurveSpec, FadeDspError, FadeEvaluator,
    compute_equal_power_deviation_db, eval_crossfade_pair, render_crossfade_into,
    render_crossfade_stereo_into,
};

const ALL_KINDS: [FadeCurveKind; 6] = [
    FadeCurveKind::Linear,
    FadeCurveKind::EqualPower,
    FadeCurveKind::Logarithmic,
    FadeCurveKind::Exponential,
    FadeCurveKind::SCurve,
    FadeCurveKind::TensionScaled,
];

#[test]
fn test_all_six_curves_endpoints_exact() {
    for kind in ALL_KINDS {
        let eval = FadeEvaluator::new(FadeCurveSpec::new(kind, 0.35));
        assert_eq!(eval.gain_at(0.0), 0.0);
        assert_eq!(eval.gain_at(1.0), 1.0);
    }
}

#[test]
fn test_all_six_curves_monotonic_non_decreasing() {
    let steps = 100usize;
    for kind in ALL_KINDS {
        for tension in [-0.8_f32, 0.0_f32, 0.8_f32] {
            let eval = FadeEvaluator::new(FadeCurveSpec::new(kind, tension));
            let mut prev = 0.0_f32;
            for step in 0..=steps {
                let progress = step as f32 / steps as f32;
                let gain = eval.gain_at(progress);
                assert!(gain.is_finite());
                assert!(gain >= 0.0 && gain <= 1.0);
                assert!(gain + 1.0e-6 >= prev);
                prev = gain;
            }
        }
    }
}

#[test]
fn test_curve_shapes_relative_curvature() {
    let linear = FadeEvaluator::new(FadeCurveSpec::linear()).gain_at(0.5);
    let log = FadeEvaluator::new(FadeCurveSpec::new(FadeCurveKind::Logarithmic, 0.0)).gain_at(0.5);
    let exp = FadeEvaluator::new(FadeCurveSpec::new(FadeCurveKind::Exponential, 0.0)).gain_at(0.5);
    let scurve = FadeEvaluator::new(FadeCurveSpec::new(FadeCurveKind::SCurve, 0.0)).gain_at(0.5);

    assert!((linear - 0.5).abs() < 1.0e-6);
    assert!((scurve - 0.5).abs() < 1.0e-6);
    assert!(log > linear);
    assert!(exp < linear);
}

#[test]
fn test_tension_scaled_behavior() {
    let flat =
        FadeEvaluator::new(FadeCurveSpec::new(FadeCurveKind::TensionScaled, 0.0)).gain_at(0.5);
    let convex =
        FadeEvaluator::new(FadeCurveSpec::new(FadeCurveKind::TensionScaled, -0.75)).gain_at(0.5);
    let concave =
        FadeEvaluator::new(FadeCurveSpec::new(FadeCurveKind::TensionScaled, 0.75)).gain_at(0.5);
    let clamped_hi =
        FadeEvaluator::new(FadeCurveSpec::new(FadeCurveKind::TensionScaled, 3.0)).gain_at(0.5);
    let limit_hi =
        FadeEvaluator::new(FadeCurveSpec::new(FadeCurveKind::TensionScaled, 1.0)).gain_at(0.5);

    assert!((flat - 0.5).abs() < 1.0e-6);
    assert!(convex < flat);
    assert!(concave > flat);
    assert!((clamped_hi - limit_hi).abs() < 1.0e-6);
}

#[test]
fn test_gain_at_clamps_out_of_range_and_non_finite() {
    let eval = FadeEvaluator::new(FadeCurveSpec::equal_power());
    assert_eq!(eval.gain_at(-0.5), 0.0);
    assert_eq!(eval.gain_at(1.5), 1.0);
    assert_eq!(eval.gain_at(f32::NAN), 0.0);
    assert_eq!(eval.gain_at(f32::NEG_INFINITY), 0.0);
    assert_eq!(eval.gain_at(f32::INFINITY), 1.0);
}

#[test]
fn test_fade_evaluator_validate_rejects_non_finite() {
    let nan_eval = FadeEvaluator::new(FadeCurveSpec::new(FadeCurveKind::TensionScaled, f32::NAN));
    let inf_eval =
        FadeEvaluator::new(FadeCurveSpec::new(FadeCurveKind::TensionScaled, f32::INFINITY));
    let ok_eval = FadeEvaluator::new(FadeCurveSpec::new(FadeCurveKind::TensionScaled, 0.25));

    assert_eq!(nan_eval.validate(), Err(FadeDspError::NonFiniteParameter));
    assert_eq!(inf_eval.validate(), Err(FadeDspError::NonFiniteParameter));
    assert_eq!(ok_eval.validate(), Ok(()));
}

#[test]
fn test_apply_fade_in_inplace_endpoints_and_midpoint() -> Result<(), FadeDspError> {
    let eval = FadeEvaluator::new(FadeCurveSpec::linear());
    let mut buf = [1.0_f32; 5];
    eval.apply_fade_in_inplace(&mut buf)?;

    assert_eq!(buf[0], 0.0);
    assert!((buf[1] - 0.25).abs() < 1.0e-6);
    assert!((buf[2] - 0.5).abs() < 1.0e-6);
    assert!((buf[3] - 0.75).abs() < 1.0e-6);
    assert_eq!(buf[4], 1.0);
    Ok(())
}

#[test]
fn test_apply_fade_out_inplace_symmetry_with_fade_in() -> Result<(), FadeDspError> {
    let eval = FadeEvaluator::new(FadeCurveSpec::equal_power());
    let mut fade_in = [1.0_f32; 9];
    let mut fade_out = [1.0_f32; 9];
    eval.apply_fade_in_inplace(&mut fade_in)?;
    eval.apply_fade_out_inplace(&mut fade_out)?;

    assert_eq!(fade_out[0], 1.0);
    assert_eq!(fade_out[8], 0.0);
    for idx in 0..9 {
        assert!((fade_in[idx] - fade_out[8 - idx]).abs() < 1.0e-6);
    }
    Ok(())
}

#[test]
fn test_apply_fade_zero_length_and_single_sample() -> Result<(), FadeDspError> {
    let eval = FadeEvaluator::new(FadeCurveSpec::linear());
    let mut empty: [f32; 0] = [];
    assert_eq!(
        eval.apply_fade_in_inplace(&mut empty),
        Err(FadeDspError::ZeroLength)
    );
    assert_eq!(
        eval.apply_fade_out_inplace(&mut empty),
        Err(FadeDspError::ZeroLength)
    );

    let mut single_in = [0.8_f32];
    eval.apply_fade_in_inplace(&mut single_in)?;
    assert!((single_in[0] - 0.8).abs() < 1.0e-6);

    let mut single_out = [0.8_f32];
    eval.apply_fade_out_inplace(&mut single_out)?;
    assert_eq!(single_out[0], 0.0);
    Ok(())
}

#[test]
fn test_equal_power_crossfade_energy_deviation_within_limit() -> Result<(), FadeDspError> {
    let params = CrossfadeParams::equal_power();
    let deviation_db = compute_equal_power_deviation_db(params, 256)?;
    assert!(deviation_db <= 0.05);
    Ok(())
}

#[test]
fn test_equal_power_crossfade_asymmetric_energy_conserved() -> Result<(), FadeDspError> {
    for symmetry in [-0.7_f32, -0.25_f32, 0.25_f32, 0.7_f32] {
        let params = CrossfadeParams::new(
            FadeCurveSpec::equal_power(),
            FadeCurveSpec::equal_power(),
            symmetry,
            1.0,
        );
        let deviation_db = compute_equal_power_deviation_db(params, 256)?;
        assert!(deviation_db <= 0.05);
    }
    Ok(())
}

#[test]
fn test_linear_crossfade_midpoint_dip_detected() -> Result<(), FadeDspError> {
    let params = CrossfadeParams::new(FadeCurveSpec::linear(), FadeCurveSpec::linear(), 0.0, 1.0);
    let deviation_db = compute_equal_power_deviation_db(params, 128)?;
    assert!(deviation_db > 2.9 && deviation_db < 3.15);
    Ok(())
}

#[test]
fn test_eval_crossfade_pair_rejects_non_finite_params() {
    let bad_sym = CrossfadeParams::new(
        FadeCurveSpec::equal_power(),
        FadeCurveSpec::equal_power(),
        f32::NAN,
        1.0,
    );
    let bad_trim = CrossfadeParams::new(
        FadeCurveSpec::equal_power(),
        FadeCurveSpec::equal_power(),
        0.0,
        f32::INFINITY,
    );
    let bad_curve = CrossfadeParams::new(
        FadeCurveSpec::new(FadeCurveKind::TensionScaled, f32::NAN),
        FadeCurveSpec::equal_power(),
        0.0,
        1.0,
    );
    let ok = CrossfadeParams::equal_power();

    assert_eq!(
        eval_crossfade_pair(bad_sym, 0.5),
        Err(FadeDspError::NonFiniteParameter)
    );
    assert_eq!(
        eval_crossfade_pair(bad_trim, 0.5),
        Err(FadeDspError::NonFiniteParameter)
    );
    assert_eq!(
        eval_crossfade_pair(bad_curve, 0.5),
        Err(FadeDspError::NonFiniteParameter)
    );
    assert_eq!(
        eval_crossfade_pair(ok, f32::NAN),
        Err(FadeDspError::NonFiniteParameter)
    );
}

#[test]
fn test_render_crossfade_into_mono_exact_and_gain_trim() -> Result<(), FadeDspError> {
    let outgoing = [2.0_f32; 5];
    let incoming = [4.0_f32; 5];
    let mut out = [0.0_f32; 5];
    let params = CrossfadeParams::new(FadeCurveSpec::linear(), FadeCurveSpec::linear(), 0.0, 0.5);

    render_crossfade_into(&outgoing, &incoming, &mut out, params)?;

    assert!((out[0] - 1.0).abs() < 1.0e-6);
    assert!((out[2] - 1.5).abs() < 1.0e-6);
    assert!((out[4] - 2.0).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn test_render_crossfade_stereo_into_preserves_channels() -> Result<(), FadeDspError> {
    let outgoing_l = [1.0_f32; 5];
    let outgoing_r = [-1.0_f32; 5];
    let incoming_l = [0.5_f32; 5];
    let incoming_r = [2.0_f32; 5];
    let mut out_l = [0.0_f32; 5];
    let mut out_r = [0.0_f32; 5];
    let params = CrossfadeParams::equal_power();

    render_crossfade_stereo_into(
        &outgoing_l,
        &outgoing_r,
        &incoming_l,
        &incoming_r,
        &mut out_l,
        &mut out_r,
        params,
    )?;

    assert!((out_l[0] - 1.0).abs() < 1.0e-6);
    assert!((out_r[0] - (-1.0)).abs() < 1.0e-6);
    assert!((out_l[4] - 0.5).abs() < 1.0e-6);
    assert!((out_r[4] - 2.0).abs() < 1.0e-6);

    let (g_out, g_in) = eval_crossfade_pair(params, 0.5)?;
    assert!((out_l[2] - (g_out + 0.5 * g_in)).abs() < 1.0e-6);
    assert!((out_r[2] - (-g_out + 2.0 * g_in)).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn test_render_crossfade_error_interception() {
    let empty: [f32; 0] = [];
    let mut empty_out: [f32; 0] = [];
    let a = [1.0_f32; 4];
    let b = [1.0_f32; 3];
    let mut out = [0.0_f32; 4];
    let mut out_r = [0.0_f32; 4];
    let params = CrossfadeParams::equal_power();

    assert_eq!(
        render_crossfade_into(&empty, &empty, &mut empty_out, params),
        Err(FadeDspError::ZeroLength)
    );
    assert_eq!(
        render_crossfade_into(&a, &b, &mut out, params),
        Err(FadeDspError::BufferLengthMismatch)
    );
    assert_eq!(
        render_crossfade_stereo_into(&a, &a, &a, &b, &mut out, &mut out_r, params),
        Err(FadeDspError::BufferLengthMismatch)
    );
    assert_eq!(
        compute_equal_power_deviation_db(params, 0),
        Err(FadeDspError::ZeroLength)
    );
}
