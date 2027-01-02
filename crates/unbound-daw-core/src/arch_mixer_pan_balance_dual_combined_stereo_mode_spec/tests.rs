use super::*;

fn approx_eq(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_balance_mode_behavior_and_detent() {
    let mut params = StereoPanParams::default();
    let center = match params.resolve() {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(approx_eq(center.ll, 1.0, 1e-12));
    assert!(approx_eq(center.rr, 1.0, 1e-12));
    assert!(approx_eq(center.rl, 0.0, 1e-12));
    assert!(approx_eq(center.lr, 0.0, 1e-12));

    params.balance = 0.015;
    let detented = match params.resolve() {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(approx_eq(detented.ll, 1.0, 1e-12));
    assert!(approx_eq(detented.rr, 1.0, 1e-12));

    params.balance = -0.5;
    let left_biased = match params.resolve() {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(approx_eq(left_biased.ll, 1.0, 1e-12));
    assert!(approx_eq(left_biased.rr, 0.5, 1e-12));
}

#[test]
fn test_dual_pan_boundary_policies() {
    let mut params = StereoPanParams {
        mode: StereoPanMode::DualPan,
        dual_left: 0.6,
        dual_right: -0.2,
        dual_policy: DualBoundaryPolicy::AllowSwap,
        center_detent: 0.0,
        ..StereoPanParams::default()
    };

    let swap_matrix = match params.resolve() {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(swap_matrix.swapped);
    assert!(!swap_matrix.clamped);

    params.dual_policy = DualBoundaryPolicy::ClampNoCross;
    match params.resolve_dual_bounds() {
        Ok((l, r, clamped)) => {
            assert!(approx_eq(l, 0.2, 1e-12));
            assert!(approx_eq(r, 0.2, 1e-12));
            assert!(clamped);
        }
        Err(e) => assert!(false, "ClampNoCross 不应失败: {}", e),
    }

    params.dual_policy = DualBoundaryPolicy::RejectCross;
    assert_eq!(
        params.resolve_dual_bounds(),
        Err(StereoPanSpecError::DualBoundaryCrossed {
            left: 0.6,
            right: -0.2
        })
    );
}

#[test]
fn test_combined_stereo_fold_policies() {
    let mut params = StereoPanParams {
        mode: StereoPanMode::CombinedStereo,
        combined_center: 0.7,
        combined_width: 1.0,
        combined_policy: CombinedFoldPolicy::PreserveCenter,
        center_detent: 0.0,
        ..StereoPanParams::default()
    };

    let preserve = match params.resolve() {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(preserve.folded);
    assert!(approx_eq(preserve.effective_left, 0.4, 1e-12));
    assert!(approx_eq(preserve.effective_right, 1.0, 1e-12));

    params.combined_policy = CombinedFoldPolicy::ClampEdges;
    let clamped = match params.resolve() {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    assert!(clamped.folded);
    assert!(approx_eq(clamped.effective_left, 0.2, 1e-12));
    assert!(approx_eq(clamped.effective_right, 1.0, 1e-12));

    params.combined_policy = CombinedFoldPolicy::RejectOverflow;
    assert_eq!(
        params.resolve_combined_bounds(),
        Err(StereoPanSpecError::CombinedOverflow {
            center: 0.7,
            width: 1.0
        })
    );
}

#[test]
fn test_pan_laws_monotonicity_and_center() {
    let laws = [
        PanLaw::Linear,
        PanLaw::ConstantPowerMinus3Db,
        PanLaw::BalancedMinus4p5Db,
        PanLaw::ConstantGainMinus6Db,
        PanLaw::ConstantPowerTaperedMinus3Db,
    ];
    for law in laws {
        let (ll, lr) = law.eval(-1.0);
        let (cl, cr) = law.eval(0.0);
        let (rl, rr) = law.eval(1.0);
        assert!(approx_eq(ll, 1.0, 1e-12) && approx_eq(lr, 0.0, 1e-12));
        assert!(approx_eq(cl, cr, 1e-12));
        assert!(approx_eq(rl, 0.0, 1e-12) && approx_eq(rr, 1.0, 1e-12));
        assert!(law.center_attenuation_db() <= -3.0);
    }
}

#[test]
fn test_mode_conversion_and_mono_fold_polarity() {
    let mut params = StereoPanParams {
        mode: StereoPanMode::DualPan,
        dual_left: -0.6,
        dual_right: 0.2,
        polarity_left: PhasePolarity::Inverted,
        mono_fold: MonoFoldMode::MidSum,
        center_detent: 0.0,
        ..StereoPanParams::default()
    };

    let matrix = match params.resolve() {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "意外错误: {}", e);
            return;
        }
    };
    let (ol, or) = matrix.process_sample(0.5, 0.5);
    assert!(approx_eq(ol, or, 1e-12));

    assert!(params.convert_mode(StereoPanMode::CombinedStereo).is_ok());
    assert_eq!(params.mode, StereoPanMode::CombinedStereo);
    assert!(approx_eq(params.combined_center, -0.2, 1e-12));
    assert!(approx_eq(params.combined_width, 0.8, 1e-12));

    assert!(params.convert_mode(StereoPanMode::Balance).is_ok());
    assert_eq!(params.mode, StereoPanMode::Balance);
    assert!(approx_eq(params.balance, -0.2, 1e-12));
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let mut params = StereoPanParams::default();
    params.balance = f64::NAN;
    let msg = match params.validate() {
        Ok(()) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(msg.contains("有限数值"));

    params.balance = 1.5;
    let range_msg = match params.validate() {
        Ok(()) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(range_msg.contains("超出允许范围"));

    params.balance = 0.0;
    params.output_trim_db = 20.0;
    let trim_msg = match params.validate() {
        Ok(()) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(trim_msg.contains("输出微调增益"));
}

#[test]
fn test_console_registry_presets_locking_and_audit() {
    let mut reg = StereoPanConsoleRegistry::new();
    let p_wide = StereoPanParams {
        mode: StereoPanMode::CombinedStereo,
        combined_center: 0.7,
        combined_width: 1.0,
        combined_policy: CombinedFoldPolicy::PreserveCenter,
        center_detent: 0.0,
        ..StereoPanParams::default()
    };
    assert!(reg.save_preset("wide_right", p_wide).is_ok());
    assert!(
        reg.register_channel("ch_drum", StereoPanParams::default())
            .is_ok()
    );
    assert!(
        reg.register_channel("ch_synth", StereoPanParams::default())
            .is_ok()
    );
    assert!(reg.apply_preset("ch_synth", "wide_right").is_ok());
    assert!(reg.set_channel_locked("ch_drum", true).is_ok());
    assert!(matches!(
        reg.convert_channel_mode("ch_drum", StereoPanMode::DualPan),
        Err(StereoPanSpecError::ParameterLocked(_))
    ));
    assert_eq!(reg.set_batch_mono_fold(MonoFoldMode::MidSum), 1);
    assert_eq!(reg.locked_channel_ids(), vec!["ch_drum".to_string()]);

    let audit_a = match reg.audit() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "审计失败: {}", e);
            return;
        }
    };
    let audit_b = match reg.audit() {
        Ok(a) => a,
        Err(e) => {
            assert!(false, "审计失败: {}", e);
            return;
        }
    };
    assert_eq!(audit_a, audit_b);
    assert_eq!(audit_a.channel_count, 2);
    assert_eq!(audit_a.locked_count, 1);
    assert_eq!(audit_a.folded_count, 1);
    assert_eq!(audit_a.mono_folded_count, 1);
    assert_ne!(audit_a.fingerprint_fnv64, 0);
}
