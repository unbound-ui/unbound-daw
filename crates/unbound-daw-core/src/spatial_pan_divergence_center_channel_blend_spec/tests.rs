use super::{
    CenterBlendLaw, CenterDivergenceError, CenterDivergenceProfile, CenterDivergenceRegistry,
    DivergenceConfig, LcrChannelId, SurroundCenterLayout, compute_lcr_gains,
    compute_phantom_energy_split, db_to_linear, evaluate_center_phantom_transition, linear_to_db,
};
use core::f64::consts::FRAC_1_SQRT_2;

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tol,
        "预期 {expected}，实际 {actual}，误差 {diff} 超出容差 {tol}"
    );
}

#[test]
fn discrete_center_endpoint_routes_all_energy_to_center() {
    let cfg = DivergenceConfig::new(0.0, 0.0);
    let frame = match compute_lcr_gains(&cfg) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "不应返回错误：{err}");
            return;
        }
    };
    assert_approx(frame.left, 0.0, 1.0e-12);
    assert_approx(frame.center, 1.0, 1.0e-12);
    assert_approx(frame.right, 0.0, 1.0e-12);
    assert_approx(frame.total_energy, 1.0, 1.0e-12);
    assert_approx(frame.discrete_center_ratio, 1.0, 1.0e-12);
    assert_approx(frame.phantom_ratio, 0.0, 1.0e-12);
}

#[test]
fn phantom_center_endpoint_splits_power_equally_to_lr() {
    let cfg = DivergenceConfig::new(1.0, 0.0);
    let frame = match compute_lcr_gains(&cfg) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "不应返回错误：{err}");
            return;
        }
    };
    assert_approx(frame.left, FRAC_1_SQRT_2, 1.0e-12);
    assert_approx(frame.center, 0.0, 1.0e-12);
    assert_approx(frame.right, FRAC_1_SQRT_2, 1.0e-12);
    assert_approx(frame.left_energy, 0.5, 1.0e-12);
    assert_approx(frame.right_energy, 0.5, 1.0e-12);
    assert_approx(frame.total_energy, 1.0, 1.0e-12);
    assert_approx(frame.phantom_ratio, 1.0, 1.0e-12);
    assert_approx(frame.discrete_center_ratio, 0.0, 1.0e-12);
}

#[test]
fn hard_left_and_right_have_zero_center_leakage_across_divergence() {
    let divs = [0.0, 0.25, 0.5, 0.75, 1.0];
    for div in divs {
        let left_cfg = DivergenceConfig::new(div, -1.0);
        let right_cfg = DivergenceConfig::new(div, 1.0);
        let left_frame = match compute_lcr_gains(&left_cfg) {
            Ok(f) => f,
            Err(err) => {
                assert!(false, "左侧计算失败：{err}");
                return;
            }
        };
        let right_frame = match compute_lcr_gains(&right_cfg) {
            Ok(f) => f,
            Err(err) => {
                assert!(false, "右侧计算失败：{err}");
                return;
            }
        };
        assert_approx(left_frame.left, 1.0, 1.0e-12);
        assert_approx(left_frame.center, 0.0, 1.0e-12);
        assert_approx(left_frame.right, 0.0, 1.0e-12);
        assert_approx(right_frame.left, 0.0, 1.0e-12);
        assert_approx(right_frame.center, 0.0, 1.0e-12);
        assert_approx(right_frame.right, 1.0, 1.0e-12);
    }
}

#[test]
fn constant_power_conserves_energy_and_mirror_symmetry() {
    let divs = [0.0, 0.15, 0.35, 0.5, 0.65, 0.85, 1.0];
    let pans = [-0.9, -0.6, -0.3, 0.0, 0.3, 0.6, 0.9];
    for div in divs {
        for pan in pans {
            let pos = match compute_lcr_gains(&DivergenceConfig::new(div, pan)) {
                Ok(f) => f,
                Err(err) => {
                    assert!(false, "计算失败：{err}");
                    return;
                }
            };
            let neg = match compute_lcr_gains(&DivergenceConfig::new(div, -pan)) {
                Ok(f) => f,
                Err(err) => {
                    assert!(false, "镜像计算失败：{err}");
                    return;
                }
            };
            assert_approx(pos.total_energy, 1.0, 1.0e-12);
            assert_approx(pos.left, neg.right, 1.0e-12);
            assert_approx(pos.right, neg.left, 1.0e-12);
            assert_approx(pos.center, neg.center, 1.0e-12);
        }
    }
}

#[test]
fn transition_sweep_verifies_monotonicity_and_endpoints() {
    let base = DivergenceConfig::new(0.0, 0.0);
    let metrics = match evaluate_center_phantom_transition(&base, 101, 1.0e-12) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "过渡评估失败：{err}");
            return;
        }
    };
    assert_eq!(metrics.steps, 101);
    assert!(metrics.energy_within_tolerance);
    assert!(metrics.is_center_monotonic_decreasing);
    assert!(metrics.is_phantom_monotonic_increasing);
    assert_approx(metrics.endpoint_discrete_center_error, 0.0, 1.0e-12);
    assert_approx(metrics.endpoint_phantom_center_error, 0.0, 1.0e-12);
    assert_approx(metrics.symmetry_error, 0.0, 1.0e-12);
}

#[test]
fn linear_amplitude_law_preserves_amplitude_sum() {
    let cfg = DivergenceConfig::new(0.4, -0.25).with_blend_law(CenterBlendLaw::LinearAmplitude);
    let frame = match compute_lcr_gains(&cfg) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "线性过渡计算失败：{err}");
            return;
        }
    };
    assert_approx(frame.total_amplitude, 1.0, 1.0e-12);
    assert!(frame.left > frame.right);
}

#[test]
fn compensated_power_normalized_keeps_unit_energy() {
    let cfg = DivergenceConfig::new(0.5, 0.0)
        .with_blend_law(CenterBlendLaw::CompensatedPower)
        .with_center_trim_db(-3.0)
        .with_normalize_energy(true);
    let frame = match compute_lcr_gains(&cfg) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "补偿式恒功率计算失败：{err}");
            return;
        }
    };
    assert_approx(frame.total_energy, 1.0, 1.0e-12);
    assert!(frame.center_energy < 0.5);
    assert_approx(frame.left, frame.right, 1.0e-12);
}

#[test]
fn phantom_energy_split_matches_center_and_edges() {
    let center = match compute_phantom_energy_split(30.0, 0.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "幻象中置分离失败：{err}");
            return;
        }
    };
    assert_approx(center.0, 0.5, 1.0e-12);
    assert_approx(center.1, 0.5, 1.0e-12);

    let left = match compute_phantom_energy_split(30.0, -1.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "幻象左边缘分离失败：{err}");
            return;
        }
    };
    assert_approx(left.0, 1.0, 1.0e-12);
    assert_approx(left.1, 0.0, 1.0e-12);

    let right = match compute_phantom_energy_split(45.0, 1.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "幻象右边缘分离失败：{err}");
            return;
        }
    };
    assert_approx(right.0, 0.0, 1.0e-12);
    assert_approx(right.1, 1.0, 1.0e-12);
}

#[test]
fn validation_rejects_nan_and_out_of_range_values() {
    let nan_div = DivergenceConfig::new(f64::NAN, 0.0);
    assert_eq!(
        compute_lcr_gains(&nan_div),
        Err(CenterDivergenceError::NonFiniteInput {
            field: "divergence"
        })
    );

    let over_pan = DivergenceConfig::new(0.5, 1.5);
    assert_eq!(
        compute_lcr_gains(&over_pan),
        Err(CenterDivergenceError::OutOfRange {
            field: "pan",
            value: 1.5,
            min: -1.0,
            max: 1.0,
        })
    );

    let bad_angle = DivergenceConfig::new(0.5, 0.0).with_front_half_angle_deg(75.0);
    assert_eq!(
        compute_lcr_gains(&bad_angle),
        Err(CenterDivergenceError::InvalidCenterAngle { angle_deg: 75.0 })
    );

    let bad_steps = evaluate_center_phantom_transition(&DivergenceConfig::new(0.0, 0.0), 1, 1.0e-6);
    assert_eq!(
        bad_steps,
        Err(CenterDivergenceError::InvalidStepCount { steps: 1 })
    );
}

#[test]
fn db_and_linear_roundtrip_and_zero_rejection() {
    let gain = db_to_linear(-6.0);
    let back = match linear_to_db(gain) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "分贝换算失败：{err}");
            return;
        }
    };
    assert_approx(back, -6.0, 1.0e-12);
    assert!(matches!(
        linear_to_db(0.0),
        Err(CenterDivergenceError::OutOfRange {
            field: "linear",
            ..
        })
    ));
}

#[test]
fn registry_checksum_is_deterministic_and_rejects_duplicates() {
    let mut reg_a = match CenterDivergenceRegistry::with_defaults() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "默认注册表构建失败：{err}");
            return;
        }
    };
    let reg_b = match CenterDivergenceRegistry::with_defaults() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "默认注册表构建失败：{err}");
            return;
        }
    };
    assert_eq!(reg_a.checksum_fnv1a64(), reg_b.checksum_fnv1a64());
    assert_eq!(reg_a.active_channels.len(), 3);

    let dup = match CenterDivergenceProfile::new(
        "dialogue_discrete",
        "重复配置",
        DivergenceConfig::new(0.0, 0.0).with_layout(SurroundCenterLayout::Lcr30),
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "构建测试预设失败：{err}");
            return;
        }
    };
    assert_eq!(
        reg_a.register(dup),
        Err(CenterDivergenceError::DuplicateProfileId {
            profile_id: "dialogue_discrete".to_string()
        })
    );
}

#[test]
fn channel_maps_and_error_messages_are_chinese() {
    let frame = match compute_lcr_gains(&DivergenceConfig::new(0.5, 0.0)) {
        Ok(f) => f,
        Err(err) => {
            assert!(false, "计算失败：{err}");
            return;
        }
    };
    let gain_map = frame.as_channel_map();
    let energy_map = frame.as_energy_map();
    assert_eq!(gain_map.len(), 3);
    assert_eq!(energy_map.len(), 3);
    assert_approx(
        frame.gain_for(LcrChannelId::Center),
        gain_map[&LcrChannelId::Center],
        1.0e-12,
    );
    assert_approx(
        frame.energy_for(LcrChannelId::Left),
        energy_map[&LcrChannelId::Left],
        1.0e-12,
    );

    let err = CenterDivergenceError::EmptyProfileId;
    assert!(err.message_zh().contains("不能为空"));
}
