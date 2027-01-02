use super::{
    ClipFadeEnvelope, ClipId, FadeCurveLaw, FadeCurveRegistry, FadeDirection, FadeHandleError,
    FadeHandleId, FadeHandleSpec, HandleDragDelta, check_equal_power_pair, curvature_to_exponent,
    default_fade_range_ms, equal_power_tolerance, evaluate_equal_power_pair, evaluate_fade_curve,
    evaluate_logarithmic, evaluate_power_law, evaluate_s_curve, exponent_to_curvature,
    max_curvature, min_curvature, ms_to_frames_clamped,
};

fn sample_handle(
    id: u64,
    direction: FadeDirection,
    curve_law: FadeCurveLaw,
    length_frames: u64,
    curvature: f64,
) -> FadeHandleSpec {
    FadeHandleSpec {
        handle_id: FadeHandleId(id),
        direction,
        curve_law,
        length_frames,
        curvature,
        min_length_frames: 0,
        max_length_frames: 4800,
        zero_cross_snap_radius_frames: 240,
    }
}

#[test]
fn power_law_curvature_exponent_roundtrip() {
    let values = [-1.0, -0.5, 0.0, 0.25, 0.75, 1.0];
    for c in values {
        let exp = curvature_to_exponent(c);
        let back = exponent_to_curvature(exp);
        assert_eq!(back.is_ok(), true);
        if let Ok(restored) = back {
            assert!((restored - c).abs() < 1e-12);
        }
    }
    assert!((curvature_to_exponent(0.0) - 1.0).abs() < 1e-12);
    assert!(curvature_to_exponent(-1.0) < 0.2);
    assert!(curvature_to_exponent(1.0) > 7.9);
    assert_eq!(
        exponent_to_curvature(-1.0),
        Err(FadeHandleError::NonFiniteCurvature)
    );
    assert_eq!(
        exponent_to_curvature(f64::NAN),
        Err(FadeHandleError::NonFiniteCurvature)
    );
    assert_eq!(
        exponent_to_curvature(16.0),
        Err(FadeHandleError::CurvatureOutOfRange)
    );
}

#[test]
fn power_law_monotonic_and_endpoints() {
    for c in [-1.0, -0.35, 0.0, 0.5, 1.0] {
        assert!((evaluate_power_law(0.0, c) - 0.0).abs() < 1e-12);
        assert!((evaluate_power_law(1.0, c) - 1.0).abs() < 1e-12);
        let mut prev = 0.0;
        for step in 1..=20 {
            let t = (step as f64) / 20.0;
            let y = evaluate_power_law(t, c);
            assert!(y >= prev);
            prev = y;
        }
    }
}

#[test]
fn s_curve_symmetry_and_monotonicity() {
    for c in [-1.0, -0.5, 0.0, 0.5, 1.0] {
        assert!((evaluate_s_curve(0.0, c) - 0.0).abs() < 1e-12);
        assert!((evaluate_s_curve(0.5, c) - 0.5).abs() < 1e-12);
        assert!((evaluate_s_curve(1.0, c) - 1.0).abs() < 1e-12);
        let mut prev = 0.0;
        for step in 1..=20 {
            let t = (step as f64) / 20.0;
            let y = evaluate_s_curve(t, c);
            assert!(y >= prev);
            let mirror = evaluate_s_curve(1.0 - t, c);
            assert!((y + mirror - 1.0).abs() < 1e-12);
            prev = y;
        }
    }
}

#[test]
fn logarithmic_endpoints_and_concavity() {
    assert!((evaluate_logarithmic(0.0, 0.0) - 0.0).abs() < 1e-12);
    assert!((evaluate_logarithmic(1.0, 0.0) - 1.0).abs() < 1e-12);
    assert!(evaluate_logarithmic(0.5, 0.0) > 0.5);
    assert!(evaluate_logarithmic(0.2, 0.5) > 0.2);
}

#[test]
fn equal_power_invariant_across_curvatures() {
    let tol = equal_power_tolerance();
    for c in [-1.0, -0.5, 0.0, 0.5, 1.0] {
        let report = check_equal_power_pair(c, c, 257, tol);
        assert!(report.is_ok());
        if let Ok(rep) = report {
            assert_eq!(rep.sample_count, 257);
            assert!(rep.within_tolerance);
            assert!(rep.max_power_sum_deviation < 1e-12);
        }
        let (in_mid, out_mid) = evaluate_equal_power_pair(0.5, c);
        assert!((in_mid * in_mid + out_mid * out_mid - 1.0).abs() < 1e-12);
    }
}

#[test]
fn equal_power_validation_errors() {
    assert_eq!(
        check_equal_power_pair(f64::NAN, 0.0, 16, 1e-5),
        Err(FadeHandleError::NonFiniteCurvature)
    );
    assert_eq!(
        check_equal_power_pair(0.0, 0.0, 1, 1e-5),
        Err(FadeHandleError::InvalidSampleCount)
    );
    assert_eq!(
        check_equal_power_pair(0.0, 0.0, 16, 0.0),
        Err(FadeHandleError::InvalidTolerance)
    );
}

#[test]
fn drag_boundary_protection_clamps_and_prevents_overlap() {
    let fade_in = sample_handle(1, FadeDirection::FadeIn, FadeCurveLaw::EqualPower, 600, 0.0);
    let fade_out = sample_handle(2, FadeDirection::FadeOut, FadeCurveLaw::SCurve, 700, 0.2);
    let env_res = ClipFadeEnvelope::new(ClipId(10), 1000, fade_in, fade_out);
    assert_eq!(env_res, Err(FadeHandleError::FadeOverlapDetected));

    let fade_in_ok = sample_handle(1, FadeDirection::FadeIn, FadeCurveLaw::EqualPower, 400, 0.0);
    let fade_out_ok = sample_handle(2, FadeDirection::FadeOut, FadeCurveLaw::SCurve, 400, 0.2);
    let created = ClipFadeEnvelope::new(ClipId(10), 1000, fade_in_ok, fade_out_ok);
    assert!(created.is_ok());
    if let Ok(mut env) = created {
        let report_res = env.apply_drag(HandleDragDelta {
            direction: FadeDirection::FadeIn,
            delta_length_frames: 500,
            delta_curvature: 5.0,
        });
        assert!(report_res.is_ok());
        if let Ok(report) = report_res {
            assert!(report.prevented_overlap);
            assert!(report.clamped_curvature);
            assert_eq!(report.applied_length_frames, 600);
            assert!((report.applied_curvature - max_curvature()).abs() < 1e-12);
            assert_eq!(
                env.fade_in.length_frames + env.fade_out.length_frames,
                env.clip_length_frames
            );
        }

        let underflow_res = env.apply_drag(HandleDragDelta {
            direction: FadeDirection::FadeOut,
            delta_length_frames: -900,
            delta_curvature: -5.0,
        });
        assert!(underflow_res.is_ok());
        if let Ok(report) = underflow_res {
            assert!(report.clamped_length);
            assert!(report.clamped_curvature);
            assert_eq!(report.applied_length_frames, 0);
            assert!((report.applied_curvature - min_curvature()).abs() < 1e-12);
        }

        let nan_res = env.apply_drag(HandleDragDelta {
            direction: FadeDirection::FadeIn,
            delta_length_frames: 0,
            delta_curvature: f64::INFINITY,
        });
        assert_eq!(nan_res, Err(FadeHandleError::NonFiniteCurvature));
    }
}

#[test]
fn registry_lock_unlock_and_gain_evaluation() {
    let mut reg = FadeCurveRegistry::new();
    let fade_in = sample_handle(1, FadeDirection::FadeIn, FadeCurveLaw::Linear, 200, 0.0);
    let fade_out = sample_handle(2, FadeDirection::FadeOut, FadeCurveLaw::Linear, 200, 0.0);
    let env_res = ClipFadeEnvelope::new(ClipId(42), 1000, fade_in, fade_out);
    assert!(env_res.is_ok());
    if let Ok(env) = env_res {
        assert_eq!(reg.register_clip(env), Ok(()));
        assert_eq!(
            reg.register_clip(env),
            Err(FadeHandleError::DuplicateClip(ClipId(42)))
        );
    }

    assert_eq!(reg.clip_count(), 1);
    assert_eq!(reg.locked_count(), 0);
    assert_eq!(reg.lock_clip(ClipId(42)), Ok(()));
    assert_eq!(reg.locked_count(), 1);

    let blocked = reg.apply_handle_drag(
        ClipId(42),
        HandleDragDelta {
            direction: FadeDirection::FadeIn,
            delta_length_frames: 50,
            delta_curvature: 0.1,
        },
    );
    assert_eq!(blocked, Err(FadeHandleError::ClipLocked(ClipId(42))));

    assert_eq!(reg.unlock_clip(ClipId(42)), Ok(()));
    assert_eq!(reg.locked_count(), 0);

    assert_eq!(reg.evaluate_clip_gain_at(ClipId(42), 0), Ok(0.0));
    assert_eq!(reg.evaluate_clip_gain_at(ClipId(42), 100), Ok(0.5));
    assert_eq!(reg.evaluate_clip_gain_at(ClipId(42), 500), Ok(1.0));
    assert_eq!(reg.evaluate_clip_gain_at(ClipId(42), 900), Ok(0.5));
    assert_eq!(reg.evaluate_clip_gain_at(ClipId(42), 1000), Ok(0.0));

    let digest = reg.summary_digest();
    assert_eq!(digest.get(&ClipId(42)), Some(&(200, 200, false)));
    assert!(reg.get(ClipId(42)).is_some());
}

#[test]
fn helpers_labels_and_chinese_errors() {
    let (min_ms, max_ms) = default_fade_range_ms();
    assert!((min_ms - 2.0).abs() < 1e-12);
    assert!((max_ms - 50.0).abs() < 1e-12);

    assert_eq!(ms_to_frames_clamped(10.0, 48_000), Ok(480));
    assert_eq!(ms_to_frames_clamped(0.1, 48_000), Ok(96));
    assert_eq!(ms_to_frames_clamped(120.0, 48_000), Ok(2400));
    assert_eq!(
        ms_to_frames_clamped(10.0, 0),
        Err(FadeHandleError::ZeroSampleRate)
    );

    let handle_in = sample_handle(1, FadeDirection::FadeIn, FadeCurveLaw::PowerLaw, 100, 0.25);
    let handle_out = sample_handle(2, FadeDirection::FadeOut, FadeCurveLaw::SCurve, 100, -0.25);
    assert_eq!(handle_in.label_zh(), "指数律淡入");
    assert_eq!(handle_out.label_zh(), "S曲线淡出");

    let fade_out_val = evaluate_fade_curve(0.25, FadeCurveLaw::Linear, 0.0, FadeDirection::FadeOut);
    assert!((fade_out_val - 0.75).abs() < 1e-12);

    let msg_overlap = format!("{}", FadeHandleError::FadeOverlapDetected);
    assert!(msg_overlap.contains("淡入"));
    let msg_locked = format!("{}", FadeHandleError::ClipLocked(ClipId(7)));
    assert!(msg_locked.contains("锁定"));
}
