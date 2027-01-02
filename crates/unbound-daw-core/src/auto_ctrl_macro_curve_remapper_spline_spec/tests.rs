use super::{
    ClampMode, ControlPoint, CurvePolarity, DeadzoneConfig, DeadzoneMode, InterpolationMode,
    MacroCurveRemapper, OutputLimiter, QuantizeMode, SplineCurveSpec, TargetBinding, audit_curve,
    diff_curves, evaluate_curve, evaluate_curve_detailed, fingerprint_curve_u64,
    preset_bipolar_center_deadzone, preset_linear_full_range, preset_log_cutoff_macro,
    preset_monotone_s_curve, preset_quantized_step_macro, sample_curve, validate_curve,
};

fn close(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn linear_step_and_smoothstep_endpoints_and_midpoint() {
    let mut spec = preset_linear_full_range("线性测试");
    assert!(close(
        evaluate_curve(&spec, 0.0).ok().unwrap_or(-1.0),
        0.0,
        1e-9
    ));
    assert!(close(
        evaluate_curve(&spec, 0.5).ok().unwrap_or(-1.0),
        0.5,
        1e-9
    ));
    assert!(close(
        evaluate_curve(&spec, 1.0).ok().unwrap_or(-1.0),
        1.0,
        1e-9
    ));

    spec.interpolation = InterpolationMode::StepHold;
    assert!(close(
        evaluate_curve(&spec, 0.4).ok().unwrap_or(-1.0),
        0.0,
        1e-9
    ));
    assert!(close(
        evaluate_curve(&spec, 1.0).ok().unwrap_or(-1.0),
        1.0,
        1e-9
    ));

    spec.interpolation = InterpolationMode::SmoothStep;
    assert!(close(
        evaluate_curve(&spec, 0.25).ok().unwrap_or(-1.0),
        0.15625,
        1e-9
    ));
    assert!(close(
        evaluate_curve(&spec, 0.5).ok().unwrap_or(-1.0),
        0.5,
        1e-9
    ));
}

#[test]
fn monotone_spline_avoids_overshoot_and_preserves_order() {
    let spec = preset_monotone_s_curve("单调样条");
    let audit = audit_curve(&spec, 129);
    let Ok(report) = audit else {
        assert!(false);
        return;
    };
    assert!(report.monotonic_non_decreasing);
    assert!(!report.has_overshoot);
    assert!(report.min_sampled >= 0.0);
    assert!(report.max_sampled <= 1.0);
}

#[test]
fn catmull_rom_and_cubic_hermite_evaluation() {
    let catmull = SplineCurveSpec {
        name: "卡特姆样条".to_string(),
        interpolation: InterpolationMode::CatmullRom { tension: 0.2 },
        polarity: CurvePolarity::Unipolar,
        points: vec![
            ControlPoint::new(0.0, 0.0),
            ControlPoint::new(0.3, 0.6),
            ControlPoint::new(0.7, 0.4),
            ControlPoint::new(1.0, 1.0),
        ],
        deadzone: DeadzoneConfig::disabled(),
        limiter: OutputLimiter::unit_hard_clamp(),
    };
    assert!(validate_curve(&catmull).is_ok());
    let mid = evaluate_curve(&catmull, 0.5).ok().unwrap_or(-1.0);
    assert!(mid > 0.35 && mid < 0.65);

    let hermite = SplineCurveSpec {
        name: "埃尔米特样条".to_string(),
        interpolation: InterpolationMode::CubicHermite,
        polarity: CurvePolarity::Unipolar,
        points: vec![
            ControlPoint::with_tangents(0.0, 0.0, 0.0, 2.0),
            ControlPoint::with_tangents(1.0, 1.0, 0.0, 0.0),
        ],
        deadzone: DeadzoneConfig::disabled(),
        limiter: OutputLimiter::unit_hard_clamp(),
    };
    let v = evaluate_curve(&hermite, 0.5).ok().unwrap_or(-1.0);
    assert!(v > 0.7 && v <= 1.0);
}

#[test]
fn exponential_and_logarithmic_curvature() {
    let mut exp_spec = preset_linear_full_range("指数曲线");
    exp_spec.interpolation = InterpolationMode::Exponential { curvature: 4.0 };
    let e_mid = evaluate_curve(&exp_spec, 0.5).ok().unwrap_or(-1.0);
    assert!(e_mid < 0.25);

    let mut log_spec = preset_linear_full_range("对数曲线");
    log_spec.interpolation = InterpolationMode::Logarithmic { curvature: 6.0 };
    let l_mid = evaluate_curve(&log_spec, 0.5).ok().unwrap_or(-1.0);
    assert!(l_mid > 0.7);
}

#[test]
fn deadzone_edges_zero_snap_and_hysteresis() {
    let mut spec = preset_linear_full_range("边缘死区");
    spec.deadzone = DeadzoneConfig::clamp_edges(0.1, 0.9, 0.05);

    let r_low = evaluate_curve_detailed(&spec, 0.05, false, None);
    let Ok(r_low) = r_low else {
        assert!(false);
        return;
    };
    assert!(r_low.deadzone_engaged);
    assert!(close(r_low.final_output, 0.0, 1e-9));

    let r_hyst = evaluate_curve_detailed(&spec, 0.13, true, None);
    let Ok(r_hyst) = r_hyst else {
        assert!(false);
        return;
    };
    assert!(r_hyst.deadzone_engaged);

    let r_free = evaluate_curve_detailed(&spec, 0.13, false, None);
    let Ok(r_free) = r_free else {
        assert!(false);
        return;
    };
    assert!(!r_free.deadzone_engaged);
    assert!(r_free.final_output > 0.0);

    spec.deadzone = DeadzoneConfig {
        mode: DeadzoneMode::ZeroSnap,
        low_edge: 0.1,
        high_edge: 0.9,
        center_width: 0.0,
        hysteresis: 0.0,
        rest_value: 0.5,
    };
    let snapped = evaluate_curve(&spec, 0.05).ok().unwrap_or(-1.0);
    assert!(close(snapped, 0.5, 1e-9));
}

#[test]
fn bipolar_center_deadzone_symmetry() {
    let spec = preset_bipolar_center_deadzone("双极性中心死区", 0.2);
    assert!(close(
        evaluate_curve(&spec, 0.5).ok().unwrap_or(9.0),
        0.0,
        1e-9
    ));
    assert!(close(
        evaluate_curve(&spec, 0.42).ok().unwrap_or(9.0),
        0.0,
        1e-9
    ));
    assert!(close(
        evaluate_curve(&spec, 0.58).ok().unwrap_or(9.0),
        0.0,
        1e-9
    ));
    assert!(close(
        evaluate_curve(&spec, 0.0).ok().unwrap_or(9.0),
        -1.0,
        1e-9
    ));
    assert!(close(
        evaluate_curve(&spec, 1.0).ok().unwrap_or(9.0),
        1.0,
        1e-9
    ));
}

#[test]
fn limiter_clamp_modes_invert_quantize_and_slew() {
    let mut spec = SplineCurveSpec {
        name: "限幅测试".to_string(),
        interpolation: InterpolationMode::CubicHermite,
        polarity: CurvePolarity::Unipolar,
        points: vec![
            ControlPoint::with_tangents(0.0, 0.0, 0.0, 8.0),
            ControlPoint::with_tangents(1.0, 1.0, -8.0, 0.0),
        ],
        deadzone: DeadzoneConfig::disabled(),
        limiter: OutputLimiter {
            clamp_mode: ClampMode::FoldBack,
            out_min: 0.0,
            out_max: 1.0,
            invert: false,
            quantize: QuantizeMode::Disabled,
            max_slew_per_step: None,
        },
    };
    let folded = evaluate_curve(&spec, 0.5).ok().unwrap_or(-1.0);
    assert!(folded >= 0.0 && folded <= 1.0);

    spec.limiter.clamp_mode = ClampMode::WrapModulo;
    let wrapped = evaluate_curve(&spec, 0.5).ok().unwrap_or(-1.0);
    assert!(wrapped >= 0.0 && wrapped <= 1.0);

    spec.limiter.clamp_mode = ClampMode::SoftKnee { knee_width: 0.1 };
    let soft = evaluate_curve(&spec, 0.5).ok().unwrap_or(-1.0);
    assert!(soft >= 0.0 && soft <= 1.0);

    let mut qspec = preset_quantized_step_macro("量化测试", 5);
    assert!(close(
        evaluate_curve(&qspec, 0.11).ok().unwrap_or(-1.0),
        0.0,
        1e-9
    ));
    assert!(close(
        evaluate_curve(&qspec, 0.26).ok().unwrap_or(-1.0),
        0.25,
        1e-9
    ));

    qspec.limiter.quantize = QuantizeMode::SnapPoints {
        values: vec![0.0, 0.2, 0.8, 1.0],
    };
    assert!(close(
        evaluate_curve(&qspec, 0.65).ok().unwrap_or(-1.0),
        0.8,
        1e-9
    ));

    qspec.limiter.quantize = QuantizeMode::Disabled;
    qspec.limiter.invert = true;
    assert!(close(
        evaluate_curve(&qspec, 0.2).ok().unwrap_or(-1.0),
        0.8,
        1e-9
    ));

    qspec.limiter.invert = false;
    qspec.limiter.max_slew_per_step = Some(0.1);
    let slewed = evaluate_curve_detailed(&qspec, 1.0, false, Some(0.2));
    let Ok(slewed) = slewed else {
        assert!(false);
        return;
    };
    assert!(slewed.slew_limited);
    assert!(close(slewed.final_output, 0.3, 1e-9));
}

#[test]
fn validation_errors_emit_simplified_chinese() {
    let mut bad = preset_linear_full_range("");
    let err_empty = validate_curve(&bad).err();
    assert!(
        err_empty
            .as_ref()
            .is_some_and(|e| e.message_zh().contains("不能为空"))
    );

    bad.name = "异常曲线".to_string();
    bad.points = vec![ControlPoint::new(0.0, 0.0)];
    let err_pts = validate_curve(&bad).err();
    assert!(
        err_pts
            .as_ref()
            .is_some_and(|e| e.message_zh().contains("控制点数量不足"))
    );

    bad.points = vec![ControlPoint::new(0.8, 0.0), ControlPoint::new(0.2, 1.0)];
    let err_order = validate_curve(&bad).err();
    assert!(
        err_order
            .as_ref()
            .is_some_and(|e| e.message_zh().contains("乱序"))
    );

    bad.points = vec![ControlPoint::new(0.0, 0.0), ControlPoint::new(1.0, 1.0)];
    bad.deadzone = DeadzoneConfig::clamp_edges(0.8, 0.2, 0.0);
    let err_dz = validate_curve(&bad).err();
    assert!(
        err_dz
            .as_ref()
            .is_some_and(|e| e.message_zh().contains("死区"))
    );
}

#[test]
fn audit_diff_and_fingerprint_determinism() {
    let a = preset_linear_full_range("甲");
    let b = preset_monotone_s_curve("乙");
    let diff = diff_curves(&a, &b, 65);
    let Ok(diff) = diff else {
        assert!(false);
        return;
    };
    assert!(diff.max_abs_diff > 0.05);
    assert!(!diff.endpoint_changed);

    let fp1 = fingerprint_curve_u64(&a).ok().unwrap_or(0);
    let fp2 = fingerprint_curve_u64(&a).ok().unwrap_or(1);
    let fp3 = fingerprint_curve_u64(&b).ok().unwrap_or(0);
    assert_eq!(fp1, fp2);
    assert_ne!(fp1, fp3);

    let samples = sample_curve(&preset_log_cutoff_macro("截止频率"), 33);
    assert!(samples.as_ref().is_ok_and(|s| s.len() == 33));
}

#[test]
fn remapper_multi_target_binding_lock_and_reset() {
    let remapper_res = MacroCurveRemapper::new("macro_1", "主音色宏旋钮", 2);
    let Ok(mut remapper) = remapper_res else {
        assert!(false);
        return;
    };

    assert!(
        remapper
            .add_binding(TargetBinding {
                target_id: "cutoff".to_string(),
                display_name: "滤波器截止频率".to_string(),
                weight: 1.0,
                enabled: true,
                curve: preset_monotone_s_curve("截止曲线"),
            })
            .is_ok()
    );
    assert!(
        remapper
            .add_binding(TargetBinding {
                target_id: "drive".to_string(),
                display_name: "饱和驱动".to_string(),
                weight: 0.5,
                enabled: true,
                curve: preset_linear_full_range("驱动曲线"),
            })
            .is_ok()
    );
    assert_eq!(remapper.binding_count(), 2);

    let cap_err = remapper
        .add_binding(TargetBinding {
            target_id: "extra".to_string(),
            display_name: "超额绑定".to_string(),
            weight: 1.0,
            enabled: true,
            curve: preset_linear_full_range("超额"),
        })
        .err();
    assert!(
        cap_err
            .as_ref()
            .is_some_and(|e| e.message_zh().contains("上限"))
    );

    assert!(remapper.lock_target("drive").is_ok());
    assert!(remapper.is_locked("drive"));

    let out = remapper.evaluate_all(0.5);
    let Ok(out) = out else {
        assert!(false);
        return;
    };
    assert!(out.contains_key("cutoff"));
    assert!(!out.contains_key("drive"));

    assert!(remapper.unlock_target("drive").is_ok());
    remapper.reset_states();
    let out2 = remapper.evaluate_all(0.5);
    assert!(out2.as_ref().is_ok_and(|m| m.len() == 2));
    assert!(remapper.remove_binding("drive").is_ok());
    assert_eq!(remapper.binding_count(), 1);
}
