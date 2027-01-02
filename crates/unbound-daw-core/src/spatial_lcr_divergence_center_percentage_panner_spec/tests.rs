use super::{
    CenterRoutingMode, DivergenceLaw, LcrAutomationLane, LcrChannel, LcrDownmixSpec, LcrFrame,
    LcrPanLaw, LcrPannerError, LcrPannerParams, LcrPresetRegistry, StereoInputMode,
    compute_lcr_gains, compute_lcr_gains_db, compute_stereo_lcr_matrix,
    evaluate_downmix_compatibility, process_mono_block, process_mono_sample, process_stereo_block,
    process_stereo_sample, run_spec_audit,
};

#[test]
fn test_hard_pan_and_center_routing_modes() {
    let left_p = LcrPannerParams {
        pan: -1.0,
        divergence: 0.0,
        center_pct: 100.0,
        ..LcrPannerParams::default()
    };
    let g_left = match compute_lcr_gains(left_p) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!((g_left.left - 1.0).abs() < 1.0e-9);
    assert!(g_left.center.abs() < 1.0e-9);
    assert!(g_left.right.abs() < 1.0e-9);
    assert_eq!(g_left.dominant_channel(), LcrChannel::Left);

    let right_p = LcrPannerParams { pan: 1.0, ..left_p };
    let g_right = match compute_lcr_gains(right_p) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(g_right.left.abs() < 1.0e-9);
    assert!(g_right.center.abs() < 1.0e-9);
    assert!((g_right.right - 1.0).abs() < 1.0e-9);
    assert_eq!(g_right.dominant_channel(), LcrChannel::Right);

    let discrete_c = LcrPannerParams {
        pan: 0.0,
        divergence: 0.0,
        center_pct: 0.0,
        center_mode: CenterRoutingMode::DiscreteCenter,
        ..LcrPannerParams::default()
    };
    let g_dc = match compute_lcr_gains(discrete_c) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!((g_dc.center - 1.0).abs() < 1.0e-9);
    assert!(g_dc.left.abs() < 1.0e-9);
    assert!(g_dc.right.abs() < 1.0e-9);

    let phantom_c = LcrPannerParams {
        pan: 0.0,
        divergence: 0.0,
        center_pct: 100.0,
        center_mode: CenterRoutingMode::PhantomOnly,
        ..LcrPannerParams::default()
    };
    let g_pc = match compute_lcr_gains(phantom_c) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(g_pc.center.abs() < 1.0e-9);
    assert!((g_pc.left - g_pc.right).abs() < 1.0e-9);
    assert!((g_pc.total_power() - 1.0).abs() < 1.0e-6);
}

#[test]
fn test_divergence_spread_and_constant_power_conservation() {
    let p_full_div = LcrPannerParams {
        pan: 0.0,
        divergence: 1.0,
        center_pct: 100.0,
        pan_law: LcrPanLaw::ConstantPower,
        center_mode: CenterRoutingMode::HybridCenterPct,
        divergence_law: DivergenceLaw::ConstantPower,
        ..LcrPannerParams::default()
    };
    let g = match compute_lcr_gains(p_full_div) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let expected = (1.0_f64 / 3.0_f64).sqrt();
    assert!((g.left - expected).abs() < 1.0e-6);
    assert!((g.center - expected).abs() < 1.0e-6);
    assert!((g.right - expected).abs() < 1.0e-6);
    assert!((g.total_power() - 1.0).abs() < 1.0e-6);

    let p_linear = LcrPannerParams {
        pan: -0.4,
        divergence: 0.8,
        center_pct: 60.0,
        pan_law: LcrPanLaw::EqualGainLinear,
        divergence_law: DivergenceLaw::LinearBlend,
        ..LcrPannerParams::default()
    };
    let g_lin = match compute_lcr_gains(p_linear) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!((g_lin.total_amplitude() - 1.0).abs() < 1.0e-6);

    let p_smooth = LcrPannerParams {
        pan: 0.3,
        divergence: 0.5,
        center_pct: 50.0,
        divergence_law: DivergenceLaw::SmoothCosine,
        ..LcrPannerParams::default()
    };
    let g_sm = match compute_lcr_gains(p_smooth) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!((g_sm.total_power() - 1.0).abs() < 1.0e-6);
}

#[test]
fn test_parameter_validation_and_chinese_errors() {
    let bad_pan = LcrPannerParams {
        pan: 1.5,
        ..LcrPannerParams::default()
    };
    let err = compute_lcr_gains(bad_pan);
    assert!(matches!(
        err,
        Err(LcrPannerError::OutOfRangeParameter { .. })
    ));
    if let Err(e) = err {
        assert!(!e.message_zh().is_empty());
        assert!(e.message_zh().contains("范围"));
    }

    let nan_div = LcrPannerParams {
        divergence: f64::NAN,
        ..LcrPannerParams::default()
    };
    let err2 = compute_lcr_gains(nan_div);
    assert!(matches!(
        err2,
        Err(LcrPannerError::NonFiniteParameter { .. })
    ));
    if let Err(e) = err2 {
        assert!(e.message_zh().contains("非法数值"));
    }

    let bad_pct = LcrPannerParams {
        center_pct: -5.0,
        ..LcrPannerParams::default()
    };
    assert!(matches!(
        compute_lcr_gains_db(bad_pct),
        Err(LcrPannerError::OutOfRangeParameter { .. })
    ));

    let bad_sample = process_mono_sample(f64::INFINITY, LcrPannerParams::default().pipe_zero());
    assert!(matches!(
        bad_sample,
        Err(LcrPannerError::NonFiniteAudioSample { .. })
    ));
}

trait PipeZero {
    fn pipe_zero(self) -> super::LcrGains;
}

impl PipeZero for LcrPannerParams {
    fn pipe_zero(self) -> super::LcrGains {
        super::LcrGains::zero()
    }
}

#[test]
fn test_stereo_matrix_and_block_processing() {
    let base = LcrPannerParams {
        pan: 0.0,
        divergence: 0.2,
        center_pct: 50.0,
        ..LcrPannerParams::default()
    };
    let matrix = match compute_stereo_lcr_matrix(StereoInputMode::MidSideSplit { width: 1.0 }, base)
    {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!((matrix.power_conservation_ratio - 1.0).abs() < 1.0e-5);

    let sample_res = process_stereo_sample(0.5, -0.5, matrix);
    assert!(sample_res.is_ok());

    let input = [0.25, -0.5, 0.75, 0.0];
    let mut out_l = [0.0; 4];
    let mut out_c = [0.0; 4];
    let mut out_r = [0.0; 4];
    let mono_gains = match process_mono_block(&input, &mut out_l, &mut out_c, &mut out_r, base) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    for i in 0..4 {
        assert!((out_l[i] - input[i] * mono_gains.left).abs() < 1.0e-9);
        assert!((out_c[i] - input[i] * mono_gains.center).abs() < 1.0e-9);
        assert!((out_r[i] - input[i] * mono_gains.right).abs() < 1.0e-9);
    }

    let in_l = [0.5, 0.25];
    let in_r = [-0.5, 0.25];
    let mut sl = [0.0; 2];
    let mut sc = [0.0; 2];
    let mut sr = [0.0; 2];
    let sres = process_stereo_block(
        &in_l,
        &in_r,
        &mut sl,
        &mut sc,
        &mut sr,
        StereoInputMode::SumToMono,
        base,
    );
    assert!(sres.is_ok());
    assert!(sl[0].abs() < 1.0e-9);
    assert!(sc[0].abs() < 1.0e-9);
    assert!(sr[0].abs() < 1.0e-9);
}

#[test]
fn test_downmix_compatibility_and_polarity_invert() {
    let p = LcrPannerParams {
        pan: 0.0,
        divergence: 0.0,
        center_pct: 100.0,
        invert_center_polarity: true,
        ..LcrPannerParams::default()
    };
    let g = match compute_lcr_gains(p) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!((g.center + 1.0).abs() < 1.0e-9);

    let dm = match evaluate_downmix_compatibility(g, LcrDownmixSpec::default()) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!((dm.power_delta_db).abs() < 0.02);

    let frame = LcrFrame {
        left: 0.4,
        center: 0.6,
        right: 0.2,
    };
    assert!(frame.downmix_stereo(3.0).is_err());
}

#[test]
fn test_automation_lane_and_preset_registry() {
    let mut lane = match LcrAutomationLane::new(48_000) {
        Ok(l) => l,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let start_p = LcrPannerParams {
        pan: -1.0,
        divergence: 0.0,
        center_pct: 0.0,
        ..LcrPannerParams::default()
    };
    let end_p = LcrPannerParams {
        pan: 1.0,
        divergence: 1.0,
        center_pct: 100.0,
        ..LcrPannerParams::default()
    };
    assert!(lane.insert_point(0, start_p).is_ok());
    assert!(lane.insert_point(100, end_p).is_ok());
    assert!(matches!(
        lane.insert_point(100, end_p),
        Err(LcrPannerError::DuplicateAutomationOffset { .. })
    ));

    let mid = match lane.sample_params_at(50) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(mid.pan.abs() < 1.0e-9);
    assert!((mid.divergence - 0.5).abs() < 1.0e-9);
    assert!((mid.center_pct - 50.0).abs() < 1.0e-9);

    let traj = match lane.evaluate_gains_trajectory(0, 101, 25) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert_eq!(traj.len(), 5);
    assert_eq!(lane.fingerprint(), lane.fingerprint());

    let registry = LcrPresetRegistry::with_builtin_presets();
    assert!(registry.count() >= 6);
    assert!(registry.get("对白独立中置").is_ok());
    assert!(matches!(
        registry.get("不存在预设"),
        Err(LcrPannerError::PresetNotFound { .. })
    ));
    assert!(!registry.list_by_tag("基础").is_empty());
}

#[test]
fn test_full_spec_audit_passes_deterministically() {
    let r1 = match run_spec_audit() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "规范审计失败: {}", e);
            return;
        }
    };
    let r2 = match run_spec_audit() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "规范审计失败: {}", e);
            return;
        }
    };
    assert_eq!(r1.checked_points, 225);
    assert!(r1.all_finite);
    assert!(r1.center_monotonic_ok);
    assert!(r1.max_power_error < 1.0e-6);
    assert!(r1.max_symmetry_error < 1.0e-9);
    assert_eq!(r1.fingerprint, r2.fingerprint);
}
