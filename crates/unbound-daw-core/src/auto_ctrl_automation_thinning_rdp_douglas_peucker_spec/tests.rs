use super::{
    AnchorKind, AutomationPoint, PerceptualModel, ThinningConfig, ThinningErrorCode,
    detect_protected_anchors, evaluate_perceptual_weight, thin_automation_curve,
    vertical_deviation,
};

fn build_linear_ramp(count: usize) -> Vec<AutomationPoint> {
    let mut out = Vec::with_capacity(count);
    let denom = if count <= 1 { 1.0 } else { (count - 1) as f64 };
    for i in 0..count {
        out.push(AutomationPoint {
            time_tick: i as f64,
            value: i as f64 / denom,
        });
    }
    out
}

#[test]
fn collinear_ramp_compresses_to_endpoints() {
    let curve = build_linear_ramp(200);
    let cfg = ThinningConfig {
        tolerance: 0.005,
        ..ThinningConfig::default()
    };
    let result = match thin_automation_curve(&curve, &cfg) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };
    assert_eq!(result.kept_indices, vec![0, 199]);
    assert_eq!(result.stats.original_count, 200);
    assert_eq!(result.stats.kept_count, 2);
    assert_eq!(result.stats.removed_count, 198);
    assert!((result.stats.compression_ratio - 100.0).abs() < 1e-6);
    assert!(result.stats.max_raw_deviation < 1e-12);
    assert!(result.stats.max_weighted_deviation < 1e-12);
}

#[test]
fn step_jump_points_are_force_preserved() {
    let curve = vec![
        AutomationPoint {
            time_tick: 0.0,
            value: 0.1,
        },
        AutomationPoint {
            time_tick: 1.0,
            value: 0.1,
        },
        AutomationPoint {
            time_tick: 2.0,
            value: 0.1,
        },
        AutomationPoint {
            time_tick: 2.5,
            value: 0.9,
        },
        AutomationPoint {
            time_tick: 4.0,
            value: 0.9,
        },
        AutomationPoint {
            time_tick: 5.0,
            value: 0.9,
        },
    ];
    let cfg = ThinningConfig {
        tolerance: 0.5,
        preserve_step_jumps: true,
        step_jump_delta: 0.3,
        step_jump_max_dt: 1.0,
        preserve_local_extrema: false,
        ..ThinningConfig::default()
    };
    let result = match thin_automation_curve(&curve, &cfg) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };
    assert!(result.kept_indices.contains(&2));
    assert!(result.kept_indices.contains(&3));
    assert_eq!(result.stats.step_jump_anchor_count, 2);
    if let Some(kinds) = result.anchors.get(&2) {
        assert!(kinds.contains(&AnchorKind::StepJump));
    } else {
        assert!(false, "缺失阶跃起点锚点");
    }
}

#[test]
fn local_extrema_and_plateau_anchors_are_preserved() {
    let curve = vec![
        AutomationPoint {
            time_tick: 0.0,
            value: 0.2,
        },
        AutomationPoint {
            time_tick: 1.0,
            value: 0.5,
        },
        AutomationPoint {
            time_tick: 2.0,
            value: 0.8,
        },
        AutomationPoint {
            time_tick: 3.0,
            value: 0.8,
        },
        AutomationPoint {
            time_tick: 4.0,
            value: 0.8,
        },
        AutomationPoint {
            time_tick: 5.0,
            value: 0.3,
        },
        AutomationPoint {
            time_tick: 6.0,
            value: 0.1,
        },
        AutomationPoint {
            time_tick: 7.0,
            value: 0.6,
        },
    ];
    let cfg = ThinningConfig {
        tolerance: 0.4,
        preserve_step_jumps: false,
        preserve_local_extrema: true,
        extremum_prominence: 0.15,
        ..ThinningConfig::default()
    };
    let anchors = match detect_protected_anchors(&curve, &cfg) {
        Ok(map) => map,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };
    let max_hit = anchors
        .get(&3)
        .is_some_and(|kinds| kinds.contains(&AnchorKind::LocalMaximum));
    let min_hit = anchors
        .get(&6)
        .is_some_and(|kinds| kinds.contains(&AnchorKind::LocalMinimum));
    assert!(max_hit);
    assert!(min_hit);
}

#[test]
fn db_fader_weighting_increases_sensitivity_near_unity() {
    let model = PerceptualModel::DbFader {
        min_db: -60.0,
        max_db: 6.0,
        unity_focus_weight: 4.0,
    };
    let low_w = match evaluate_perceptual_weight(model, 0.1) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };
    let unity_norm = 60.0 / 66.0;
    let unity_w = match evaluate_perceptual_weight(model, unity_norm) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };
    assert!(unity_w > low_w);

    let left = AutomationPoint {
        time_tick: 0.0,
        value: unity_norm - 0.02,
    };
    let right = AutomationPoint {
        time_tick: 10.0,
        value: unity_norm - 0.02,
    };
    let sample = AutomationPoint {
        time_tick: 5.0,
        value: unity_norm,
    };
    let (raw_err, weighted_err) = match vertical_deviation(left, right, sample, model) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };
    assert!(weighted_err > raw_err * 2.0);
}

#[test]
fn log_frequency_weighting_applies_valid_compensation() {
    let model = PerceptualModel::LogFrequency {
        min_hz: 20.0,
        max_hz: 20_000.0,
        sensitivity_weight: 3.0,
    };
    let mid_w = match evaluate_perceptual_weight(model, 0.5) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };
    let edge_w = match evaluate_perceptual_weight(model, 0.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };
    assert!(mid_w > edge_w);
    assert!(mid_w <= 3.0 + 1e-12);
}

#[test]
fn iterative_rdp_handles_large_curve_without_recursion() {
    let count = 20_000usize;
    let mut curve = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f64;
        let phase = t * 0.02;
        let value = (0.5 + 0.45 * phase.sin()).clamp(0.0, 1.0);
        curve.push(AutomationPoint {
            time_tick: t,
            value,
        });
    }
    let cfg = ThinningConfig {
        tolerance: 0.002,
        preserve_step_jumps: false,
        preserve_local_extrema: false,
        max_stack_limit: 40_000,
        ..ThinningConfig::default()
    };
    let result = match thin_automation_curve(&curve, &cfg) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };
    assert!(result.stats.kept_count < count);
    assert!(result.stats.kept_count > 10);
    assert!(result.stats.max_weighted_deviation <= cfg.tolerance + 1e-9);
    assert!(result.stats.max_stack_depth > 0);
}

#[test]
fn pinned_indices_are_always_retained() {
    let curve = build_linear_ramp(50);
    let mut cfg = ThinningConfig {
        tolerance: 0.5,
        ..ThinningConfig::default()
    };
    cfg.pinned_indices.insert(17);
    let result = match thin_automation_curve(&curve, &cfg) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            return;
        }
    };
    assert!(result.kept_indices.contains(&17));
    assert_eq!(result.stats.pinned_anchor_count, 1);
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_messages() {
    let empty_err = thin_automation_curve(&[], &ThinningConfig::default());
    assert!(matches!(
        empty_err,
        Err(ref e) if e.code == ThinningErrorCode::EmptyInput && !e.message.is_empty()
    ));

    let bad_pt = AutomationPoint::new(0.0, 1.5);
    assert!(matches!(
        bad_pt,
        Err(ref e) if e.code == ThinningErrorCode::ValueOutOfRange
    ));

    let unordered = vec![
        AutomationPoint {
            time_tick: 5.0,
            value: 0.2,
        },
        AutomationPoint {
            time_tick: 4.0,
            value: 0.3,
        },
    ];
    let order_err = thin_automation_curve(&unordered, &ThinningConfig::default());
    assert!(matches!(
        order_err,
        Err(ref e) if e.code == ThinningErrorCode::NonMonotonicTime
    ));

    let bad_cfg = ThinningConfig {
        tolerance: -0.1,
        ..ThinningConfig::default()
    };
    let tol_err = thin_automation_curve(&build_linear_ramp(3), &bad_cfg);
    assert!(matches!(
        tol_err,
        Err(ref e) if e.code == ThinningErrorCode::InvalidTolerance
    ));
}
