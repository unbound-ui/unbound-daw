use super::{
    BypassTransitionCurve, Complex64, ComplexMat2, ConditionSeverity, FrequencyBypassSpec,
    GainClampSpec, HeadModelKind, HeadPoseOffset, HeadTrackingCompensationSpec,
    OffAxisFallbackMode, OffsetCompensationStatus, RegularizationProfileKind, SpeakerGeometrySpec,
    SpeakerLayoutPreset, TikhonovRegularizationSpec, XtcSpecConfig, XtcSpecError,
    apply_dynamic_gain_clamp, build_log_frequency_grid, build_transfer_matrix_at_freq,
    classify_condition_severity, compute_bypass_alpha, compute_ear_speaker_paths,
    compute_effective_beta, compute_head_delay_compensation, evaluate_head_motion_transition,
    evaluate_xtc_spec, solve_tikhonov_inverse, summarize_report_zh, validate_xtc_config,
};

fn assert_ok<T, E: core::fmt::Display>(result: Result<T, E>) -> Option<T> {
    match result {
        Ok(value) => Some(value),
        Err(err) => {
            assert!(false, "预期成功但返回错误：{}", err);
            None
        }
    }
}

#[test]
fn test_complex_mat2_inverse_and_singular_values() {
    let mat = ComplexMat2::new(
        Complex64::new(2.0, 0.5),
        Complex64::new(0.3, -0.4),
        Complex64::new(-0.2, 0.6),
        Complex64::new(1.8, -0.3),
    );
    let inv = match mat.invert_2x2() {
        Some(v) => v,
        None => {
            assert!(false, "良态 2x2 复数矩阵应当可逆");
            return;
        }
    };
    let prod = mat.mul(inv);
    assert!((prod.m00.re - 1.0).abs() < 1.0e-9);
    assert!(prod.m00.im.abs() < 1.0e-9);
    assert!(prod.m01.norm() < 1.0e-9);
    assert!(prod.m10.norm() < 1.0e-9);
    assert!((prod.m11.re - 1.0).abs() < 1.0e-9);
    assert!(prod.m11.im.abs() < 1.0e-9);

    let (sigma_max, sigma_min) = mat.singular_values();
    assert!(sigma_max >= sigma_min);
    assert!(sigma_min > 0.5);
    assert!((mat.condition_number() - (sigma_max / sigma_min)).abs() < 1.0e-9);
}

#[test]
fn test_symmetric_speaker_geometry_and_ringing_frequency() {
    let geom_dipole = SpeakerGeometrySpec::from_preset(SpeakerLayoutPreset::StereoDipole10Deg, 1.5);
    let geom_wide =
        SpeakerGeometrySpec::from_preset(SpeakerLayoutPreset::StandardTriangle60Deg, 1.5);
    let pose = HeadPoseOffset::centered();

    let paths_dipole = match assert_ok(compute_ear_speaker_paths(&geom_dipole, &pose)) {
        Some(v) => v,
        None => return,
    };
    let paths_wide = match assert_ok(compute_ear_speaker_paths(&geom_wide, &pose)) {
        Some(v) => v,
        None => return,
    };

    assert!(
        (paths_dipole.left_speaker_to_left_ear_m - paths_dipole.right_speaker_to_right_ear_m).abs()
            < 1.0e-9
    );
    assert!(
        (paths_dipole.left_speaker_to_right_ear_m - paths_dipole.right_speaker_to_left_ear_m).abs()
            < 1.0e-9
    );
    assert!(paths_dipole.delta_path_left_m < paths_wide.delta_path_left_m);
    assert!(paths_dipole.first_ringing_freq_hz > paths_wide.first_ringing_freq_hz);
    assert!(paths_dipole.sweet_spot_width_cm > paths_wide.sweet_spot_width_cm);
}

#[test]
fn test_validation_rejects_invalid_configs_with_chinese_messages() {
    let mut cfg = match assert_ok(XtcSpecConfig::desktop_nearfield_default()) {
        Some(v) => v,
        None => return,
    };

    cfg.geometry.total_span_deg = 2.0;
    let err = validate_xtc_config(&cfg);
    assert!(matches!(err, Err(XtcSpecError::InvalidGeometry(_))));
    if let Err(e) = err {
        let msg = format!("{}", e);
        assert!(msg.contains("扬声器") && msg.contains("总张角"));
    }

    let mut cfg2 = match assert_ok(XtcSpecConfig::desktop_nearfield_default()) {
        Some(v) => v,
        None => return,
    };
    cfg2.regularization.base_beta = 0.0001;
    let err2 = validate_xtc_config(&cfg2);
    assert!(matches!(err2, Err(XtcSpecError::InvalidRegularization(_))));
    if let Err(e) = err2 {
        assert!(format!("{}", e).contains("正则化"));
    }

    let mut cfg3 = match assert_ok(XtcSpecConfig::desktop_nearfield_default()) {
        Some(v) => v,
        None => return,
    };
    cfg3.bypass.high_bypass_stop_hz = 23_900.0;
    let err3 = validate_xtc_config(&cfg3);
    assert!(matches!(err3, Err(XtcSpecError::InvalidBypassConfig(_))));
    if let Err(e) = err3 {
        assert!(format!("{}", e).contains("奈奎斯特"));
    }

    let mut cfg4 = match assert_ok(XtcSpecConfig::desktop_nearfield_default()) {
        Some(v) => v,
        None => return,
    };
    cfg4.gain_clamp.condition_critical_threshold = cfg4.gain_clamp.condition_warn_threshold;
    let err4 = validate_xtc_config(&cfg4);
    assert!(matches!(err4, Err(XtcSpecError::InvalidGainClamp(_))));
}

#[test]
fn test_tikhonov_regularization_bounds_and_adaptive_coupling() {
    let spec = TikhonovRegularizationSpec::default_balanced();
    let mid_low_cond = compute_effective_beta(1_000.0, 2.0, &spec);
    let mid_high_cond = compute_effective_beta(1_000.0, 25.0, &spec);
    let low_band = compute_effective_beta(80.0, 2.0, &spec);
    let high_band = compute_effective_beta(11_000.0, 2.0, &spec);

    assert!(mid_high_cond > mid_low_cond);
    assert!(low_band > mid_low_cond);
    assert!(high_band > mid_low_cond);
    assert!(mid_low_cond >= spec.min_beta && mid_low_cond <= spec.max_beta);
    assert!(mid_high_cond >= spec.min_beta && mid_high_cond <= spec.max_beta);
    assert!(low_band >= spec.min_beta && low_band <= spec.max_beta);
    assert!(high_band >= spec.min_beta && high_band <= spec.max_beta);

    let uniform = TikhonovRegularizationSpec {
        profile: RegularizationProfileKind::UniformBeta,
        ..spec
    };
    let u1 = compute_effective_beta(80.0, 30.0, &uniform);
    let u2 = compute_effective_beta(1_000.0, 2.0, &uniform);
    assert!((u1 - u2).abs() < 1.0e-12);
}

#[test]
fn test_tikhonov_inverse_reduces_crosstalk_in_midband() {
    let geom = SpeakerGeometrySpec::from_preset(SpeakerLayoutPreset::NearfieldDesktop30Deg, 1.2);
    let pose = HeadPoseOffset::centered();
    let paths = match assert_ok(compute_ear_speaker_paths(&geom, &pose)) {
        Some(v) => v,
        None => return,
    };
    let h = build_transfer_matrix_at_freq(&geom, &paths, 1_200.0);
    let raw_sep = 20.0 * (h.m00.norm() / h.m01.norm().max(1.0e-9)).log10();

    let w = match assert_ok(solve_tikhonov_inverse(h, 0.01)) {
        Some(v) => v,
        None => return,
    };
    let cascade = h.mul(w);
    let xtc_sep = 20.0 * (cascade.m00.norm() / cascade.m01.norm().max(1.0e-9)).log10();

    assert!(xtc_sep > raw_sep + 12.0);
    assert!(cascade.m00.norm() > 0.7);
    assert!(cascade.m01.norm() < 0.12);
}

#[test]
fn test_dynamic_gain_clamp_soft_knee_and_hard_ceiling() {
    let clamp = GainClampSpec {
        max_filter_gain_db: 10.0,
        soft_knee_db: 2.0,
        condition_warn_threshold: 8.0,
        condition_critical_threshold: 20.0,
        min_headroom_margin_db: 3.0,
        preserve_interaural_balance: true,
    };
    let high_gain_mat = ComplexMat2::identity().scale(10.0);
    let (clamped_mat, raw_db, clamped_db, reduction_db) =
        apply_dynamic_gain_clamp(high_gain_mat, &clamp);

    assert!((raw_db - 20.0).abs() < 0.05);
    assert!(clamped_db <= clamp.max_filter_gain_db + 1.0e-9);
    assert!(reduction_db > 9.5);
    assert!(clamped_mat.spectral_norm() <= 10.0_f64.powf(clamp.max_filter_gain_db / 20.0) + 1.0e-6);

    assert_eq!(
        classify_condition_severity(3.0, &clamp),
        ConditionSeverity::Optimal
    );
    assert_eq!(
        classify_condition_severity(6.0, &clamp),
        ConditionSeverity::Elevated
    );
    assert_eq!(
        classify_condition_severity(12.0, &clamp),
        ConditionSeverity::Warning
    );
    assert_eq!(
        classify_condition_severity(25.0, &clamp),
        ConditionSeverity::Critical
    );
}

#[test]
fn test_low_and_high_frequency_bypass_monotonicity() {
    let curves = [
        BypassTransitionCurve::CosineTaper,
        BypassTransitionCurve::LinkwitzRileySquared,
        BypassTransitionCurve::SmoothStepCubic,
    ];
    for curve in curves {
        let bypass = FrequencyBypassSpec {
            curve,
            ..FrequencyBypassSpec::default_smooth()
        };
        let (lo_stop, hi_stop, total_lo) = compute_bypass_alpha(50.0, &bypass);
        assert!((lo_stop - 1.0).abs() < 1.0e-12);
        assert!(hi_stop.abs() < 1.0e-12);
        assert!((total_lo - 1.0).abs() < 1.0e-12);

        let (lo_mid, hi_mid, total_mid) = compute_bypass_alpha(1_200.0, &bypass);
        assert!(lo_mid.abs() < 1.0e-12);
        assert!(hi_mid.abs() < 1.0e-12);
        assert!(total_mid.abs() < 1.0e-12);

        let (lo_hi, hi_hi, total_hi) = compute_bypass_alpha(14_000.0, &bypass);
        assert!(lo_hi.abs() < 1.0e-12);
        assert!((hi_hi - 1.0).abs() < 1.0e-12);
        assert!((total_hi - 1.0).abs() < 1.0e-12);

        let mut prev_hi = 0.0;
        for step in 0..=10 {
            let f = 5_500.0 + (step as f64) * 550.0;
            let (_, hi_a, _) = compute_bypass_alpha(f, &bypass);
            assert!(hi_a + 1.0e-12 >= prev_hi);
            prev_hi = hi_a;
        }
    }
}

#[test]
fn test_head_offset_delay_compensation_and_off_axis_fallback() {
    let geom = SpeakerGeometrySpec::from_preset(SpeakerLayoutPreset::NearfieldDesktop30Deg, 1.2);
    let tracking = HeadTrackingCompensationSpec::default_desktop();

    let shifted_right = HeadPoseOffset {
        lateral_offset_m: 0.14,
        axial_offset_m: 0.0,
        yaw_deg: 5.0,
    };
    let paths_shift = match assert_ok(compute_ear_speaker_paths(&geom, &shifted_right)) {
        Some(v) => v,
        None => return,
    };
    let comp_shift = match assert_ok(compute_head_delay_compensation(
        &geom,
        &tracking,
        &shifted_right,
        &paths_shift,
    )) {
        Some(v) => v,
        None => return,
    };
    assert_eq!(
        comp_shift.status,
        OffsetCompensationStatus::ActiveCompensated
    );
    assert!(comp_shift.right_speaker_trim_delay_ms > comp_shift.left_speaker_trim_delay_ms);
    assert!(comp_shift.right_speaker_trim_samples > 0.0);

    let far_off_axis = HeadPoseOffset {
        lateral_offset_m: 0.55,
        axial_offset_m: 0.0,
        yaw_deg: 0.0,
    };
    let paths_far = match assert_ok(compute_ear_speaker_paths(&geom, &far_off_axis)) {
        Some(v) => v,
        None => return,
    };
    let comp_far = match assert_ok(compute_head_delay_compensation(
        &geom,
        &tracking,
        &far_off_axis,
        &paths_far,
    )) {
        Some(v) => v,
        None => return,
    };
    assert_eq!(comp_far.status, OffsetCompensationStatus::FallbackBypassed);
    assert!(comp_far.off_axis_bypass_mix >= 0.95);

    let strict_tracking = HeadTrackingCompensationSpec {
        fallback_mode: OffAxisFallbackMode::BypassBeyondLimit,
        ..tracking
    };
    let comp_strict = match assert_ok(compute_head_delay_compensation(
        &geom,
        &strict_tracking,
        &far_off_axis,
        &paths_far,
    )) {
        Some(v) => v,
        None => return,
    };
    assert!((comp_strict.off_axis_bypass_mix - 1.0).abs() < 1.0e-12);
}

#[test]
fn test_head_motion_slew_limiting_prevents_zipper_artifacts() {
    let cfg = match assert_ok(XtcSpecConfig::desktop_nearfield_default()) {
        Some(v) => v,
        None => return,
    };
    let from_pose = HeadPoseOffset::centered();
    let to_pose = HeadPoseOffset {
        lateral_offset_m: 0.25,
        axial_offset_m: 0.0,
        yaw_deg: 0.0,
    };
    let fast_step = match assert_ok(evaluate_head_motion_transition(
        &cfg, &from_pose, &to_pose, 10.0,
    )) {
        Some(v) => v,
        None => return,
    };
    assert!(fast_step.slew_clamped);
    assert!(fast_step.remaining_delay_error_ms > 0.0);
    assert!(fast_step.applied_step_right_ms.abs() <= 0.0151);

    let slow_step = match assert_ok(evaluate_head_motion_transition(
        &cfg, &from_pose, &to_pose, 500.0,
    )) {
        Some(v) => v,
        None => return,
    };
    assert!(!slow_step.slew_clamped);
    assert!(slow_step.remaining_delay_error_ms < 1.0e-9);
}

#[test]
fn test_full_xtc_evaluation_deterministic_digest_and_band_summaries() {
    let cfg = match assert_ok(XtcSpecConfig::stereo_dipole_default()) {
        Some(v) => v,
        None => return,
    };
    let pose = HeadPoseOffset::centered();
    let report_a = match assert_ok(evaluate_xtc_spec(&cfg, &pose)) {
        Some(v) => v,
        None => return,
    };
    let report_b = match assert_ok(evaluate_xtc_spec(&cfg, &pose)) {
        Some(v) => v,
        None => return,
    };

    assert_eq!(report_a.audit_digest_fnv1a, report_b.audit_digest_fnv1a);
    assert_eq!(report_a.bins.len(), 32);
    assert!(report_a.band_summaries.contains_key("低频旁路区"));
    assert!(report_a.band_summaries.contains_key("有效消除核心区"));
    assert!(report_a.band_summaries.contains_key("高频平滑过渡与旁路区"));
    assert!(report_a.mean_midband_separation_db > 10.0);
    assert!(report_a.recommended_input_trim_db <= -cfg.gain_clamp.min_headroom_margin_db);

    let summary_text = summarize_report_zh(&report_a);
    assert!(summary_text.contains("双扬声器 XTC 评估完成"));
    assert!(summary_text.contains("审计摘要"));
}

#[test]
fn test_free_field_vs_spherical_head_shadow_and_log_grid() {
    let grid = match assert_ok(build_log_frequency_grid(50.0, 12_000.0, 16)) {
        Some(v) => v,
        None => return,
    };
    assert_eq!(grid.len(), 16);
    assert!((grid[0] - 50.0).abs() < 1.0e-6);
    assert!((grid[15] - 12_000.0).abs() < 1.0e-6);

    let mut cfg_free = match assert_ok(XtcSpecConfig::desktop_nearfield_default()) {
        Some(v) => v,
        None => return,
    };
    cfg_free.geometry.head_model = HeadModelKind::FreeFieldPointEars;
    let mut cfg_shadow = match assert_ok(XtcSpecConfig::desktop_nearfield_default()) {
        Some(v) => v,
        None => return,
    };
    cfg_shadow.geometry.head_model = HeadModelKind::SphericalWoodworthShadow;

    let r_free = match assert_ok(evaluate_xtc_spec(&cfg_free, &HeadPoseOffset::centered())) {
        Some(v) => v,
        None => return,
    };
    let r_shadow = match assert_ok(evaluate_xtc_spec(&cfg_shadow, &HeadPoseOffset::centered())) {
        Some(v) => v,
        None => return,
    };
    assert_ne!(r_free.audit_digest_fnv1a, r_shadow.audit_digest_fnv1a);
}
