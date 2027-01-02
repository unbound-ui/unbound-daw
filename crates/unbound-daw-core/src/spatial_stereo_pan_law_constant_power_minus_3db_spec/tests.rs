use super::{
    CenterCompensationMode, ChannelGains, PanLawError, PanLawKind, PanLawRegistry, PanLawSpec,
    PanMode, PanSmootherState, compute_dual_pan_matrix, compute_mono_gains,
    compute_stereo_balance_gains, db_to_linear, linear_to_db,
    recommend_pan_law_for_mono_compatibility, sweep_pan_law,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

#[test]
fn constant_power_minus_3db_center_and_edges() -> Result<(), PanLawError> {
    let center = compute_mono_gains(
        PanLawKind::ConstantPowerMinus3Db,
        0.0,
        CenterCompensationMode::None,
    )?;
    assert!(approx_eq(
        center.left,
        core::f64::consts::FRAC_1_SQRT_2,
        1.0e-12
    ));
    assert!(approx_eq(
        center.right,
        core::f64::consts::FRAC_1_SQRT_2,
        1.0e-12
    ));
    assert!(approx_eq(center.power_sum(), 1.0, 1.0e-12));
    assert!(approx_eq(
        linear_to_db(center.left),
        -3.010299956639812,
        1.0e-6
    ));

    let left = compute_mono_gains(
        PanLawKind::ConstantPowerMinus3Db,
        -1.0,
        CenterCompensationMode::None,
    )?;
    assert!(approx_eq(left.left, 1.0, 1.0e-12));
    assert!(approx_eq(left.right, 0.0, 1.0e-12));

    let right = compute_mono_gains(
        PanLawKind::ConstantPowerMinus3Db,
        1.0,
        CenterCompensationMode::None,
    )?;
    assert!(approx_eq(right.left, 0.0, 1.0e-12));
    assert!(approx_eq(right.right, 1.0, 1.0e-12));
    Ok(())
}

#[test]
fn hybrid_minus_4_5db_and_constant_gain_minus_6db_center() -> Result<(), PanLawError> {
    let hybrid = compute_mono_gains(
        PanLawKind::HybridMinus4Point5Db,
        0.0,
        CenterCompensationMode::None,
    )?;
    assert!(approx_eq(
        linear_to_db(hybrid.left),
        -4.515449934959718,
        1.0e-6
    ));
    assert!(approx_eq(hybrid.left, hybrid.right, 1.0e-12));

    let minus6 = compute_mono_gains(
        PanLawKind::ConstantGainMinus6Db,
        0.0,
        CenterCompensationMode::None,
    )?;
    assert!(approx_eq(minus6.left, 0.5, 1.0e-12));
    assert!(approx_eq(minus6.right, 0.5, 1.0e-12));
    assert!(approx_eq(minus6.amplitude_sum(), 1.0, 1.0e-12));
    assert!(approx_eq(
        linear_to_db(minus6.left),
        -6.020599913279624,
        1.0e-6
    ));
    Ok(())
}

#[test]
fn linear_balance_law_preserves_unity_edge() -> Result<(), PanLawError> {
    let center = compute_mono_gains(PanLawKind::LinearBalance, 0.0, CenterCompensationMode::None)?;
    assert!(approx_eq(center.left, 1.0, 1.0e-12));
    assert!(approx_eq(center.right, 1.0, 1.0e-12));

    let left_half = compute_mono_gains(
        PanLawKind::LinearBalance,
        -0.5,
        CenterCompensationMode::None,
    )?;
    assert!(approx_eq(left_half.left, 1.0, 1.0e-12));
    assert!(approx_eq(left_half.right, 0.5, 1.0e-12));

    let right_half =
        compute_mono_gains(PanLawKind::LinearBalance, 0.5, CenterCompensationMode::None)?;
    assert!(approx_eq(right_half.left, 0.5, 1.0e-12));
    assert!(approx_eq(right_half.right, 1.0, 1.0e-12));
    Ok(())
}

#[test]
fn center_compensation_normalize_to_unity_all_laws() -> Result<(), PanLawError> {
    for law in PanLawKind::all() {
        let center = compute_mono_gains(law, 0.0, CenterCompensationMode::NormalizeCenterToUnity)?;
        assert!(approx_eq(center.left, 1.0, 1.0e-12));
        assert!(approx_eq(center.right, 1.0, 1.0e-12));
    }
    let fixed = compute_mono_gains(
        PanLawKind::ConstantPowerMinus3Db,
        0.0,
        CenterCompensationMode::FixedBoostDb(3.0),
    )?;
    let expected = core::f64::consts::FRAC_1_SQRT_2 * db_to_linear(3.0);
    assert!(approx_eq(fixed.left, expected, 1.0e-12));
    assert!(approx_eq(fixed.right, expected, 1.0e-12));
    Ok(())
}

#[test]
fn sweep_verifies_constant_power_and_mono_sum_invariance() -> Result<(), PanLawError> {
    let cp = sweep_pan_law(
        PanLawKind::ConstantPowerMinus3Db,
        CenterCompensationMode::None,
        101,
    )?;
    assert!(cp.max_power_deviation_db < 1.0e-10);
    assert!(approx_eq(cp.peak_gain_db, 0.0, 1.0e-10));

    let cg = sweep_pan_law(
        PanLawKind::ConstantGainMinus6Db,
        CenterCompensationMode::None,
        101,
    )?;
    assert!(cg.max_mono_sum_deviation_db < 1.0e-10);
    assert!(approx_eq(cg.peak_gain_db, 0.0, 1.0e-10));

    let cp_norm = sweep_pan_law(
        PanLawKind::ConstantPowerMinus3Db,
        CenterCompensationMode::NormalizeCenterToUnity,
        101,
    )?;
    assert!(cp_norm.max_power_deviation_db < 1.0e-10);
    assert!(approx_eq(cp_norm.peak_gain_db, 3.010299956639812, 1.0e-6));
    Ok(())
}

#[test]
fn dual_pan_matrix_hard_stereo_and_mono_collapse() -> Result<(), PanLawError> {
    let hard = compute_dual_pan_matrix(
        PanLawKind::ConstantPowerMinus3Db,
        -1.0,
        1.0,
        CenterCompensationMode::None,
    )?;
    assert!(approx_eq(hard.l_to_l, 1.0, 1.0e-12));
    assert!(approx_eq(hard.l_to_r, 0.0, 1.0e-12));
    assert!(approx_eq(hard.r_to_l, 0.0, 1.0e-12));
    assert!(approx_eq(hard.r_to_r, 1.0, 1.0e-12));
    assert!(hard.crosstalk_db() <= -119.0);

    let (out_l, out_r) = hard.apply_stereo(0.8, -0.4);
    assert!(approx_eq(out_l, 0.8, 1.0e-12));
    assert!(approx_eq(out_r, -0.4, 1.0e-12));

    let mono_collapse = compute_dual_pan_matrix(
        PanLawKind::ConstantGainMinus6Db,
        0.0,
        0.0,
        CenterCompensationMode::None,
    )?;
    assert!(approx_eq(
        mono_collapse.apply_mono_sum(1.0, 1.0),
        2.0,
        1.0e-12
    ));
    assert!(approx_eq(
        mono_collapse.uncorrelated_power(1.0, 1.0),
        1.0,
        1.0e-12
    ));
    Ok(())
}

#[test]
fn stereo_balance_center_is_unity_without_boost() -> Result<(), PanLawError> {
    for law in PanLawKind::all() {
        let gains = compute_stereo_balance_gains(law, 0.0, CenterCompensationMode::None)?;
        assert!(approx_eq(gains.left, 1.0, 1.0e-12));
        assert!(approx_eq(gains.right, 1.0, 1.0e-12));
    }
    Ok(())
}

#[test]
fn registry_manages_channels_and_rejects_duplicates() -> Result<(), PanLawError> {
    let mut registry = PanLawRegistry::new();
    let spec = PanLawSpec::default_constant_power();
    registry.register("主总线", spec.clone())?;
    assert_eq!(registry.len(), 1);
    assert!(registry.guarded_channels().contains("主总线"));

    let dup_err = registry.register("主总线", spec);
    assert!(matches!(
        dup_err,
        Err(PanLawError::DuplicateChannelId { .. })
    ));

    let dual_spec = PanLawSpec {
        law: PanLawKind::ConstantGainMinus6Db,
        mode: PanMode::DualPan {
            left_pan: -0.5,
            right_pan: 0.5,
        },
        compensation: CenterCompensationMode::NormalizeCenterToUnity,
        mono_sum_check_enabled: false,
        max_boost_db: 8.0,
    };
    registry.register("合成器轨", dual_spec)?;
    assert_eq!(registry.len(), 2);
    assert!(!registry.guarded_channels().contains("合成器轨"));

    let matrices = registry.evaluate_all_matrices()?;
    assert_eq!(matrices.len(), 2);
    assert!(matrices.contains_key("主总线"));
    assert!(matrices.contains_key("合成器轨"));
    Ok(())
}

#[test]
fn smoother_converges_without_discontinuity() -> Result<(), PanLawError> {
    let start = ChannelGains {
        left: 1.0,
        right: 0.0,
    };
    let end = ChannelGains {
        left: 0.0,
        right: 1.0,
    };
    let mut smoother = PanSmootherState::new(48000.0, 5.0, start)?;
    smoother.set_target(end)?;
    let first = smoother.next_sample();
    assert!(first.left < 1.0 && first.left > 0.0);
    assert!(first.right > 0.0 && first.right < 1.0);
    for _ in 0..2400 {
        smoother.next_sample();
    }
    assert!(smoother.is_settled(1.0e-3)?);
    Ok(())
}

#[test]
fn validation_returns_chinese_errors() {
    let bad_pan = compute_mono_gains(
        PanLawKind::ConstantPowerMinus3Db,
        1.5,
        CenterCompensationMode::None,
    );
    if let Err(err) = bad_pan {
        assert!(err.to_string().contains("声像范围"));
    } else {
        assert!(bad_pan.is_err());
    }

    let bad_nan = compute_mono_gains(
        PanLawKind::ConstantPowerMinus3Db,
        f64::NAN,
        CenterCompensationMode::None,
    );
    if let Err(err) = bad_nan {
        assert!(err.to_string().contains("非有限数值"));
    } else {
        assert!(bad_nan.is_err());
    }

    let bad_comp = compute_mono_gains(
        PanLawKind::ConstantPowerMinus3Db,
        0.0,
        CenterCompensationMode::FixedBoostDb(20.0),
    );
    if let Err(err) = bad_comp {
        assert!(err.to_string().contains("超出允许范围"));
    } else {
        assert!(bad_comp.is_err());
    }

    let bad_sweep = sweep_pan_law(
        PanLawKind::ConstantPowerMinus3Db,
        CenterCompensationMode::None,
        2,
    );
    if let Err(err) = bad_sweep {
        assert!(err.to_string().contains("采样点数"));
    } else {
        assert!(bad_sweep.is_err());
    }

    let spec = PanLawSpec {
        law: PanLawKind::ConstantGainMinus6Db,
        mode: PanMode::MonoToStereo { pan: 0.0 },
        compensation: CenterCompensationMode::NormalizeCenterToUnity,
        mono_sum_check_enabled: true,
        max_boost_db: 3.0,
    };
    let bad_boost = spec.validate();
    if let Err(err) = bad_boost {
        assert!(err.to_string().contains("超过配置上限"));
    } else {
        assert!(bad_boost.is_err());
    }

    assert_eq!(
        recommend_pan_law_for_mono_compatibility(true),
        PanLawKind::HybridMinus4Point5Db
    );
    assert_eq!(
        recommend_pan_law_for_mono_compatibility(false),
        PanLawKind::ConstantGainMinus6Db
    );
}
