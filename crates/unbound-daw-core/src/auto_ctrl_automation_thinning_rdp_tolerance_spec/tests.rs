use std::collections::BTreeSet;

use super::{
    AutomationPoint, InflectionKind, RdpToleranceConfig, ThinningError, ThinningPreset,
    detect_key_inflections, perpendicular_deviation, preset_config, thin_automation_curve,
    verify_tolerance_bound, vertical_deviation,
};

#[test]
fn collinear_points_collapse_to_endpoints() {
    let points = vec![
        AutomationPoint::new(0, 0.0),
        AutomationPoint::new(100, 0.25),
        AutomationPoint::new(200, 0.5),
        AutomationPoint::new(300, 0.75),
        AutomationPoint::new(400, 1.0),
    ];
    let config = RdpToleranceConfig {
        epsilon_value: 0.001,
        preserve_local_extrema: true,
        preserve_zero_crossings: false,
        ..preset_config(ThinningPreset::Mixing)
    };
    let result = match thin_automation_curve(&points, &config, &BTreeSet::new()) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(result.kept_indices, vec![0, 4]);
    assert_eq!(result.stats.removed_count, 3);
    assert!(verify_tolerance_bound(&points, &result, 0.001));
}

#[test]
fn local_peak_and_trough_are_preserved_even_under_large_epsilon() {
    let points = vec![
        AutomationPoint::new(0, 0.0),
        AutomationPoint::new(100, 0.4),
        AutomationPoint::new(200, 0.9),
        AutomationPoint::new(300, 0.3),
        AutomationPoint::new(400, -0.5),
        AutomationPoint::new(500, 0.0),
    ];
    let config = RdpToleranceConfig {
        epsilon_value: 0.8,
        preserve_local_extrema: true,
        preserve_zero_crossings: false,
        ..preset_config(ThinningPreset::LiveDraft)
    };
    let result = match thin_automation_curve(&points, &config, &BTreeSet::new()) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(result.kept_indices.contains(&2));
    assert!(result.kept_indices.contains(&4));
    let peak_kinds = result.stats.preserved_anchors.get(&2);
    assert!(matches!(
        peak_kinds,
        Some(set) if set.contains(&InflectionKind::LocalPeak)
    ));
    let trough_kinds = result.stats.preserved_anchors.get(&4);
    assert!(matches!(
        trough_kinds,
        Some(set) if set.contains(&InflectionKind::LocalTrough)
    ));
}

#[test]
fn step_jump_endpoints_are_both_locked() {
    let points = vec![
        AutomationPoint::new(0, 0.1),
        AutomationPoint::new(100, 0.1),
        AutomationPoint::new(110, 0.9),
        AutomationPoint::new(210, 0.9),
    ];
    let config = RdpToleranceConfig {
        epsilon_value: 0.5,
        min_tick_span: 24,
        step_jump_threshold: 0.5,
        preserve_local_extrema: false,
        preserve_zero_crossings: false,
        ..preset_config(ThinningPreset::Mastering)
    };
    let anchors = match detect_key_inflections(&points, &config, &BTreeSet::new()) {
        Ok(map) => map,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(matches!(
        anchors.get(&1),
        Some(set) if set.contains(&InflectionKind::StepJump)
    ));
    assert!(matches!(
        anchors.get(&2),
        Some(set) if set.contains(&InflectionKind::StepJump)
    ));
}

#[test]
fn zero_crossings_are_detected_when_enabled() {
    let points = vec![
        AutomationPoint::new(0, -0.4),
        AutomationPoint::new(100, -0.2),
        AutomationPoint::new(200, 0.3),
        AutomationPoint::new(300, 0.5),
    ];
    let config = RdpToleranceConfig {
        epsilon_value: 0.5,
        preserve_local_extrema: false,
        preserve_zero_crossings: true,
        reference_value: 0.0,
        step_jump_threshold: 2.0,
        ..preset_config(ThinningPreset::Mastering)
    };
    let result = match thin_automation_curve(&points, &config, &BTreeSet::new()) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(result.kept_indices, vec![0, 1, 2, 3]);
    assert!(matches!(
        result.stats.preserved_anchors.get(&1),
        Some(set) if set.contains(&InflectionKind::ZeroCrossing)
    ));
    assert!(matches!(
        result.stats.preserved_anchors.get(&2),
        Some(set) if set.contains(&InflectionKind::ZeroCrossing)
    ));
}

#[test]
fn manual_lock_is_always_retained() {
    let points = vec![
        AutomationPoint::new(0, 0.0),
        AutomationPoint::new(100, 0.25),
        AutomationPoint::new(200, 0.5),
        AutomationPoint::new(300, 0.75),
        AutomationPoint::new(400, 1.0),
    ];
    let mut locks = BTreeSet::new();
    locks.insert(2);
    let config = preset_config(ThinningPreset::LiveDraft);
    let result = match thin_automation_curve(&points, &config, &locks) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(result.kept_indices, vec![0, 2, 4]);
    assert!(matches!(
        result.stats.preserved_anchors.get(&2),
        Some(set) if set.contains(&InflectionKind::LockedAnchor)
    ));
}

#[test]
fn max_output_points_prunes_lowest_error_interior_points() {
    let points = vec![
        AutomationPoint::new(0, 0.0),
        AutomationPoint::new(100, 0.12),
        AutomationPoint::new(200, 0.21),
        AutomationPoint::new(300, 0.55),
        AutomationPoint::new(400, 0.72),
        AutomationPoint::new(500, 1.0),
    ];
    let config = RdpToleranceConfig {
        epsilon_value: 0.0,
        preserve_local_extrema: false,
        preserve_zero_crossings: false,
        step_jump_threshold: 2.0,
        max_output_points: Some(3),
        ..preset_config(ThinningPreset::Lossless)
    };
    let result = match thin_automation_curve(&points, &config, &BTreeSet::new()) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(result.points.len(), 3);
    assert!(result.kept_indices.contains(&0));
    assert!(result.kept_indices.contains(&5));
}

#[test]
fn perpendicular_and_vertical_deviations_match_geometry() {
    let start = AutomationPoint::new(0, 0.0);
    let end = AutomationPoint::new(480, 1.0);
    let mid = AutomationPoint::new(240, 1.0);
    let v_err = vertical_deviation(mid, start, end);
    let p_err = perpendicular_deviation(mid, start, end, 480.0);
    assert!((v_err - 0.5).abs() < 1e-9);
    assert!((p_err - (0.5_f64 / 2.0_f64.sqrt())).abs() < 1e-9);
}

#[test]
fn perpendicular_mode_thinning_keeps_curve_within_tolerance() {
    let points = vec![
        AutomationPoint::new(0, 0.0),
        AutomationPoint::new(120, 0.35),
        AutomationPoint::new(240, 0.5),
        AutomationPoint::new(360, 0.85),
        AutomationPoint::new(480, 1.0),
    ];
    let config = RdpToleranceConfig {
        epsilon_value: 0.05,
        use_vertical_distance: false,
        tick_scale: 480.0,
        preserve_local_extrema: false,
        preserve_zero_crossings: false,
        step_jump_threshold: 2.0,
        ..preset_config(ThinningPreset::Mixing)
    };
    let result = match thin_automation_curve(&points, &config, &BTreeSet::new()) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert!(result.kept_indices.len() >= 2);
    assert!(result.stats.max_vertical_error < 0.2);
}

#[test]
fn validation_errors_return_chinese_messages() {
    let config = preset_config(ThinningPreset::Mixing);
    let too_few = vec![AutomationPoint::new(0, 0.0)];
    assert!(matches!(
        thin_automation_curve(&too_few, &config, &BTreeSet::new()),
        Err(ThinningError::TooFewPoints)
    ));
    if let Err(err) = thin_automation_curve(&too_few, &config, &BTreeSet::new()) {
        assert!(err.to_string().contains("点数不足"));
    }

    let non_mono = vec![
        AutomationPoint::new(100, 0.0),
        AutomationPoint::new(100, 0.5),
    ];
    assert!(matches!(
        thin_automation_curve(&non_mono, &config, &BTreeSet::new()),
        Err(ThinningError::NonMonotonicTick { .. })
    ));

    let non_finite = vec![
        AutomationPoint::new(0, 0.0),
        AutomationPoint::new(100, f64::NAN),
    ];
    assert!(matches!(
        thin_automation_curve(&non_finite, &config, &BTreeSet::new()),
        Err(ThinningError::NonFiniteValue { index: 1 })
    ));

    let bad_tol = RdpToleranceConfig {
        epsilon_value: -0.1,
        ..config
    };
    let valid_pts = vec![AutomationPoint::new(0, 0.0), AutomationPoint::new(100, 1.0)];
    assert!(matches!(
        thin_automation_curve(&valid_pts, &bad_tol, &BTreeSet::new()),
        Err(ThinningError::InvalidTolerance { .. })
    ));

    let mut bad_lock = BTreeSet::new();
    bad_lock.insert(5);
    assert!(matches!(
        thin_automation_curve(&valid_pts, &config, &bad_lock),
        Err(ThinningError::LockedIndexOutOfBounds {
            index: 5,
            length: 2
        })
    ));
}
