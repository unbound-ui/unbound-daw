use super::{
    ClipSpan, CrossfadeCurveKind, CrossfadeError, CrossfadeRegistry, SymmetryConstraint,
    SymmetryMode,
};

#[test]
fn linear_curve_preserves_amplitude_sum_and_symmetry() {
    let curve = CrossfadeCurveKind::Linear;
    assert_eq!(curve.label_zh(), "线性");
    for step in 0..=10 {
        let pos = step as f64 / 10.0;
        let amp = curve.amplitude_sum_at(pos);
        assert!(matches!(amp, Ok(v) if (v - 1.0).abs() < 1e-12));
        assert!(matches!(curve.is_symmetric_at(pos, 1e-12), Ok(true)));
    }
}

#[test]
fn equal_power_curve_preserves_energy_sum_and_symmetry() {
    let curve = CrossfadeCurveKind::EqualPower;
    assert_eq!(curve.label_zh(), "等功率");
    for step in 0..=10 {
        let pos = step as f64 / 10.0;
        let energy = curve.energy_sum_at(pos);
        assert!(matches!(energy, Ok(v) if (v - 1.0).abs() < 1e-12));
        assert!(matches!(curve.is_symmetric_at(pos, 1e-12), Ok(true)));
    }
}

#[test]
fn s_curve_preserves_endpoints_and_midpoint_symmetry() {
    let curve = CrossfadeCurveKind::SCurve;
    assert_eq!(curve.label_zh(), "S曲线");
    assert!(matches!(curve.gains_at(0.0), Ok((1.0, 0.0))));
    assert!(matches!(curve.gains_at(1.0), Ok((0.0, 1.0))));
    assert!(
        matches!(curve.gains_at(0.5), Ok((a, b)) if (a - 0.5).abs() < 1e-12 && (b - 0.5).abs() < 1e-12)
    );
    assert!(matches!(curve.is_symmetric_at(0.25, 1e-12), Ok(true)));
}

#[test]
fn curve_rejects_out_of_range_and_non_finite_positions() {
    let err_low = CrossfadeCurveKind::Linear.gains_at(-0.01);
    assert!(matches!(
        err_low,
        Err(CrossfadeError::InvalidPosition { .. })
    ));
    let err_high = CrossfadeCurveKind::EqualPower.gains_at(1.01);
    assert!(matches!(
        err_high,
        Err(CrossfadeError::InvalidPosition { .. })
    ));
    let err_nan = CrossfadeCurveKind::SCurve.gains_at(f64::NAN);
    assert!(matches!(
        err_nan,
        Err(CrossfadeError::InvalidPosition { .. })
    ));
}

#[test]
fn symmetric_center_clips_requested_window_to_overlap_and_balances_halves() {
    let left = match ClipSpan::new(1, 0, 1000) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let right = match ClipSpan::new(2, 600, 1600) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let overlap = match left.overlap_with(&right) {
        Some(w) => w,
        None => {
            assert!(false, "应检测到重叠区间");
            return;
        }
    };
    assert_eq!(overlap.start_sample, 600);
    assert_eq!(overlap.end_sample, 1000);
    assert_eq!(overlap.midpoint_sample(), 800);

    let constraint = SymmetryConstraint {
        mode: SymmetryMode::SymmetricCenter,
        min_samples: 64,
        max_samples: 300,
        ratio_tolerance: 0.0,
    };
    let trimmed = match constraint.resolve_window(&overlap, 500, 1200) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(trimmed.is_clipped());
    assert!(trimmed.is_symmetric(0.0));
    assert_eq!(trimmed.start_sample, 650);
    assert_eq!(trimmed.end_sample, 950);
    assert_eq!(trimmed.duration_samples(), 300);
    assert_eq!(trimmed.left_half_samples, 150);
    assert_eq!(trimmed.right_half_samples, 150);
}

#[test]
fn anchored_modes_trim_from_correct_side() {
    let left = match ClipSpan::new(10, 0, 500) {
        Ok(c) => c,
        Err(_) => return,
    };
    let right = match ClipSpan::new(20, 100, 900) {
        Ok(c) => c,
        Err(_) => return,
    };
    let overlap = match left.overlap_with(&right) {
        Some(w) => w,
        None => return,
    };

    let left_constraint = SymmetryConstraint {
        mode: SymmetryMode::LeftAnchored,
        min_samples: 50,
        max_samples: 200,
        ratio_tolerance: 1.0,
    };
    let left_win = match left_constraint.resolve_window(&overlap, 100, 500) {
        Ok(w) => w,
        Err(_) => return,
    };
    assert_eq!(left_win.start_sample, 100);
    assert_eq!(left_win.end_sample, 300);

    let right_constraint = SymmetryConstraint {
        mode: SymmetryMode::RightAnchored,
        min_samples: 50,
        max_samples: 200,
        ratio_tolerance: 1.0,
    };
    let right_win = match right_constraint.resolve_window(&overlap, 100, 500) {
        Ok(w) => w,
        Err(_) => return,
    };
    assert_eq!(right_win.start_sample, 300);
    assert_eq!(right_win.end_sample, 500);
}

#[test]
fn registry_detects_overlaps_auto_creates_and_cleans_up() {
    let mut registry = CrossfadeRegistry::new();
    let c1 = match ClipSpan::new(1, 0, 400) {
        Ok(c) => c,
        Err(_) => return,
    };
    let c2 = match ClipSpan::new(2, 300, 800) {
        Ok(c) => c,
        Err(_) => return,
    };
    let c3 = match ClipSpan::new(3, 700, 1200) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!(registry.register_clip(c1).is_ok());
    assert!(registry.register_clip(c2).is_ok());
    assert!(registry.register_clip(c3).is_ok());
    assert!(matches!(
        registry.register_clip(c1),
        Err(CrossfadeError::DuplicateClip { clip_id: 1 })
    ));

    let overlaps = registry.detect_overlaps();
    assert_eq!(overlaps.len(), 2);

    let constraint = SymmetryConstraint {
        mode: SymmetryMode::SymmetricCenter,
        min_samples: 32,
        max_samples: 200,
        ratio_tolerance: 0.05,
    };
    let created = match registry.auto_create_all(CrossfadeCurveKind::EqualPower, &constraint) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(created.len(), 2);
    assert!(registry.clip_pair_exists(1, 2));
    assert!(registry.clip_pair_exists(2, 3));
    assert_eq!(registry.list_crossfades().len(), 2);

    let sample_gain = created[0].gain_at_sample(created[0].window.start_sample);
    assert!(matches!(sample_gain, Ok((a, b)) if (a - 1.0).abs() < 1e-12 && b.abs() < 1e-12));

    let out_of_win = created[0].gain_at_sample(created[0].window.end_sample);
    assert!(matches!(
        out_of_win,
        Err(CrossfadeError::SampleOutOfWindow { .. })
    ));

    assert!(registry.remove_clip(2).is_some());
    assert_eq!(registry.list_crossfades().len(), 0);
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = CrossfadeError::WindowTooShort {
        actual: 10,
        min_required: 64,
    };
    let text = err.to_string();
    assert!(text.contains("裁剪后淡化区间长度"));
    assert!(text.contains("最小要求"));
}
