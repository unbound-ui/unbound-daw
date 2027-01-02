use super::{
    AccelerationCurveKind, JogWheelInputSample, JogWheelScrubError, JogWheelScrubEvaluator,
    ScrubAccelerationCurveSpec, ScrubCurveProfileRegistry, ScrubWheelMode,
};

fn default_evaluator(mode: ScrubWheelMode) -> JogWheelScrubEvaluator {
    let spec = ScrubAccelerationCurveSpec::default();
    let created = JogWheelScrubEvaluator::new(mode, spec, 48_000.0, 48_000.0, 0.25, 4.0);
    assert!(created.is_ok());
    match created {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "创建评估器失败：{err}");
            loop {}
        }
    }
}

#[test]
fn default_spec_is_valid_and_lut_is_monotonic() {
    let spec = ScrubAccelerationCurveSpec::default();
    assert!(spec.validate().is_ok());

    for kind in [
        AccelerationCurveKind::Linear,
        AccelerationCurveKind::Power,
        AccelerationCurveKind::Exponential,
        AccelerationCurveKind::SCurve,
        AccelerationCurveKind::StepDetent,
    ] {
        let mut current = spec.clone();
        current.curve_kind = kind;
        let lut = current.sample_curve_lut(33);
        assert!(lut.is_ok());
        if let Ok(points) = lut {
            assert_eq!(points.len(), 33);
            assert!((points[0].1 - current.min_multiplier).abs() < 1e-9);
            assert!((points[32].1 - current.max_multiplier).abs() < 1e-9);
            for window in points.windows(2) {
                assert!(window[1].0 > window[0].0);
                assert!(window[1].1 + 1e-9 >= window[0].1);
            }
        }
    }
}

#[test]
fn invalid_spec_parameters_return_chinese_errors() {
    let mut bad_nan = ScrubAccelerationCurveSpec::default();
    bad_nan.exponent = f64::NAN;
    let err = bad_nan.validate();
    assert!(matches!(
        err,
        Err(JogWheelScrubError::NonFiniteParameter { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("有限数值"));
    }

    let mut bad_range = ScrubAccelerationCurveSpec::default();
    bad_range.min_multiplier = 8.0;
    bad_range.max_multiplier = 2.0;
    let err_range = bad_range.validate();
    assert!(matches!(
        err_range,
        Err(JogWheelScrubError::InvalidRange { .. })
    ));

    let mut bad_alpha = ScrubAccelerationCurveSpec::default();
    bad_alpha.velocity_smoothing_alpha = 1.5;
    assert!(matches!(
        bad_alpha.validate(),
        Err(JogWheelScrubError::InvalidUnitInterval { .. })
    ));

    let mut bad_detent = ScrubAccelerationCurveSpec::default();
    bad_detent.shuttle_detent_multipliers = vec![1.0, 4.0, 2.0];
    assert!(matches!(
        bad_detent.validate(),
        Err(JogWheelScrubError::InvalidDetentTable { .. })
    ));

    let mut empty_detent = ScrubAccelerationCurveSpec::default();
    empty_detent.shuttle_detent_multipliers = Vec::new();
    assert!(matches!(
        empty_detent.validate(),
        Err(JogWheelScrubError::InvalidDetentTable { .. })
    ));
}

#[test]
fn jog_deadzone_saturation_and_direction_symmetry() {
    let mut fwd = default_evaluator(ScrubWheelMode::Jog);
    let mut rev = default_evaluator(ScrubWheelMode::Jog);

    let tiny = JogWheelInputSample {
        delta_ticks: 1,
        ticks_per_revolution: 3600,
        delta_time_ms: 100.0,
        fine_modifier_active: false,
        coarse_modifier_active: false,
    };
    let dz = fwd.evaluate_jog_sample(&tiny);
    assert!(dz.is_ok());
    if let Ok(out) = dz {
        assert!(out.is_in_deadzone);
        assert_eq!(out.scrub_delta_frames, 0.0);
        assert_eq!(out.shuttle_playback_rate, 0.0);
    }

    fwd.reset_motion_state();
    let fast_fwd = JogWheelInputSample {
        delta_ticks: 120,
        ticks_per_revolution: 120,
        delta_time_ms: 50.0,
        fine_modifier_active: false,
        coarse_modifier_active: false,
    };
    let fast_rev = JogWheelInputSample {
        delta_ticks: -120,
        ..fast_fwd
    };
    let out_f = fwd.evaluate_jog_sample(&fast_fwd);
    let out_r = rev.evaluate_jog_sample(&fast_rev);
    assert!(out_f.is_ok() && out_r.is_ok());
    if let (Ok(of), Ok(or)) = (out_f, out_r) {
        assert!(!of.is_in_deadzone);
        assert!(of.is_saturated);
        assert!((of.effective_multiplier - or.effective_multiplier).abs() < 1e-9);
        assert!((of.scrub_delta_frames + or.scrub_delta_frames).abs() < 1e-9);
        assert!(of.scrub_delta_frames > 0.0);
        assert!(or.scrub_delta_frames < 0.0);
    }
}

#[test]
fn modifier_keys_scale_jog_multiplier() {
    let sample = JogWheelInputSample {
        delta_ticks: 16,
        ticks_per_revolution: 120,
        delta_time_ms: 100.0,
        fine_modifier_active: false,
        coarse_modifier_active: false,
    };
    let mut normal_eval = default_evaluator(ScrubWheelMode::Jog);
    let mut fine_eval = default_evaluator(ScrubWheelMode::Jog);
    let mut coarse_eval = default_evaluator(ScrubWheelMode::Jog);

    let fine_sample = JogWheelInputSample {
        fine_modifier_active: true,
        ..sample
    };
    let coarse_sample = JogWheelInputSample {
        coarse_modifier_active: true,
        ..sample
    };

    let n = normal_eval.evaluate_jog_sample(&sample);
    let f = fine_eval.evaluate_jog_sample(&fine_sample);
    let c = coarse_eval.evaluate_jog_sample(&coarse_sample);
    assert!(n.is_ok() && f.is_ok() && c.is_ok());
    if let (Ok(nv), Ok(fv), Ok(cv)) = (n, f, c) {
        assert!((fv.effective_multiplier - nv.effective_multiplier * 0.25).abs() < 1e-9);
        assert!((cv.effective_multiplier - nv.effective_multiplier * 4.0).abs() < 1e-9);
    }
}

#[test]
fn hybrid_auto_switches_to_shuttle_at_high_velocity() {
    let mut evaluator = default_evaluator(ScrubWheelMode::HybridAuto);
    let slow = JogWheelInputSample {
        delta_ticks: 5,
        ticks_per_revolution: 120,
        delta_time_ms: 100.0,
        fine_modifier_active: false,
        coarse_modifier_active: false,
    };
    let slow_out = evaluator.evaluate_jog_sample(&slow);
    assert!(slow_out.is_ok());
    if let Ok(out) = slow_out {
        assert_eq!(out.resolved_mode, ScrubWheelMode::Jog);
    }

    let fast = JogWheelInputSample {
        delta_ticks: 200,
        ticks_per_revolution: 120,
        delta_time_ms: 40.0,
        fine_modifier_active: false,
        coarse_modifier_active: false,
    };
    let fast_out = evaluator.evaluate_jog_sample(&fast);
    assert!(fast_out.is_ok());
    if let Ok(out) = fast_out {
        assert_eq!(out.resolved_mode, ScrubWheelMode::Shuttle);
        assert!(out.shuttle_playback_rate > 0.0);
        assert!(evaluator.last_shuttle_detent_index().is_some());
    }
}

#[test]
fn shuttle_deflection_maps_deadzone_and_detents() {
    let mut evaluator = default_evaluator(ScrubWheelMode::Shuttle);
    let center = evaluator.evaluate_shuttle_deflection(0.002);
    assert!(center.is_ok());
    if let Ok(out) = center {
        assert!(out.is_in_deadzone);
        assert_eq!(out.shuttle_playback_rate, 0.0);
        assert_eq!(evaluator.last_shuttle_detent_index(), None);
    }

    let full_rev = evaluator.evaluate_shuttle_deflection(-1.5);
    assert!(full_rev.is_ok());
    if let Ok(out) = full_rev {
        assert!(!out.is_in_deadzone);
        assert!(out.is_saturated);
        assert!((out.shuttle_playback_rate + 16.0).abs() < 1e-9);
        assert_eq!(evaluator.last_shuttle_detent_index(), Some(6));
    }

    let bad = evaluator.evaluate_shuttle_deflection(f64::INFINITY);
    assert!(matches!(
        bad,
        Err(JogWheelScrubError::NonFiniteParameter { .. })
    ));
}

#[test]
fn zero_ppr_and_non_positive_dt_are_rejected() {
    let mut evaluator = default_evaluator(ScrubWheelMode::Jog);
    let zero_ppr = JogWheelInputSample {
        delta_ticks: 10,
        ticks_per_revolution: 0,
        delta_time_ms: 10.0,
        fine_modifier_active: false,
        coarse_modifier_active: false,
    };
    assert!(matches!(
        evaluator.evaluate_jog_sample(&zero_ppr),
        Err(JogWheelScrubError::ZeroTicksPerRevolution)
    ));

    let bad_dt = JogWheelInputSample {
        ticks_per_revolution: 120,
        delta_time_ms: 0.0,
        ..zero_ppr
    };
    assert!(matches!(
        evaluator.evaluate_jog_sample(&bad_dt),
        Err(JogWheelScrubError::NonPositiveParameter { .. })
    ));

    let spec = ScrubAccelerationCurveSpec::default();
    assert!(matches!(
        spec.sample_curve_lut(1),
        Err(JogWheelScrubError::InvalidLutPointCount { .. })
    ));
}

#[test]
fn registry_presets_crud_and_sorted_keys() {
    let mut registry = ScrubCurveProfileRegistry::new();
    assert!(registry.is_empty());
    assert!(registry.register_builtin_presets().is_ok());
    assert_eq!(registry.len(), 4);

    let ids: Vec<String> = registry.profile_ids().into_iter().collect();
    assert_eq!(
        ids,
        vec![
            "balanced_mix",
            "fast_timeline",
            "precision_edit",
            "shuttle_broadcast"
        ]
    );

    assert!(registry.get("precision_edit").is_ok());
    assert!(matches!(
        registry.register("balanced_mix", ScrubAccelerationCurveSpec::default()),
        Err(JogWheelScrubError::DuplicateProfileId { .. })
    ));
    assert!(matches!(
        registry.register("   ", ScrubAccelerationCurveSpec::default()),
        Err(JogWheelScrubError::EmptyProfileId)
    ));
    assert!(matches!(
        registry.get("unknown"),
        Err(JogWheelScrubError::ProfileNotFound { .. })
    ));
    assert!(registry.remove("fast_timeline").is_ok());
    assert_eq!(registry.len(), 3);
}
