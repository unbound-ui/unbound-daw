use super::{
    CurveKind, NoteVelocityEvent, VelocityCurveSpec, VelocityLimits, VelocityOverrideMode,
    VelocitySpecError, evaluate_normalized, validate_curve, validate_limits, validate_override,
};
use std::collections::BTreeMap;

#[test]
fn linear_identity_maps_full_range() {
    let spec = VelocityCurveSpec::default();
    let table = match spec.build_lookup_table(None) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(table[0], 0);
    for vel in 1u8..=127u8 {
        assert_eq!(table[usize::from(vel)], vel);
    }
    let violations = match spec.verify_monotonicity(None) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(violations.is_empty());
}

#[test]
fn power_curve_soft_and_hard_response() {
    let soft = VelocityCurveSpec {
        curve: CurveKind::Power { exponent: 0.5 },
        ..VelocityCurveSpec::default()
    };
    let hard = VelocityCurveSpec {
        curve: CurveKind::Power { exponent: 2.0 },
        ..VelocityCurveSpec::default()
    };
    let soft_mid = match soft.apply_velocity(0, 0, 60, 64) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    let hard_mid = match hard.apply_velocity(0, 0, 60, 64) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert!(soft_mid.mapped_velocity > 64);
    assert!(hard_mid.mapped_velocity < 64);
    assert_eq!(soft.verify_monotonicity(None).map(|v| v.len()), Ok(0));
    assert_eq!(hard.verify_monotonicity(None).map(|v| v.len()), Ok(0));
}

#[test]
fn scurve_normalized_endpoints_and_monotonic() {
    let curve = CurveKind::SCurve {
        steepness: 8.0,
        midpoint: 0.5,
    };
    let y0 = evaluate_normalized(&curve, 0.0);
    let y1 = evaluate_normalized(&curve, 1.0);
    let y_mid = evaluate_normalized(&curve, 0.5);
    assert!(y0.is_ok());
    assert!(y1.is_ok());
    assert!(y_mid.is_ok());
    if let (Ok(a), Ok(b), Ok(m)) = (y0, y1, y_mid) {
        assert!((a - 0.0).abs() < 1e-12);
        assert!((b - 1.0).abs() < 1e-12);
        assert!((m - 0.5).abs() < 1e-9);
    }
    let spec = VelocityCurveSpec {
        curve,
        ..VelocityCurveSpec::default()
    };
    assert_eq!(spec.verify_monotonicity(None).map(|v| v.len()), Ok(0));
}

#[test]
fn compression_and_bounds_clamping_work() {
    let spec = VelocityCurveSpec {
        curve: CurveKind::Linear,
        limits: VelocityLimits {
            min_velocity: 20,
            max_velocity: 110,
            threshold_velocity: 80,
            compression_ratio: 4.0,
            makeup_offset: 0,
        },
        override_mode: VelocityOverrideMode::None,
        preserve_note_off_zero: true,
    };
    let low = match spec.apply_velocity(0, 0, 36, 5) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(low.mapped_velocity, 20);
    assert!(low.was_clamped);
    assert!(!low.was_compressed);

    let high = match spec.apply_velocity(0, 0, 36, 120) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(high.mapped_velocity, 90);
    assert!(high.was_compressed);
    assert!(!high.was_clamped);
}

#[test]
fn makeup_offset_can_trigger_upper_clamp() {
    let spec = VelocityCurveSpec {
        curve: CurveKind::Linear,
        limits: VelocityLimits {
            min_velocity: 1,
            max_velocity: 100,
            threshold_velocity: 100,
            compression_ratio: 1.0,
            makeup_offset: 30,
        },
        override_mode: VelocityOverrideMode::None,
        preserve_note_off_zero: true,
    };
    let mapped = match spec.apply_velocity(10, 1, 64, 90) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(mapped.mapped_velocity, 100);
    assert!(mapped.was_clamped);
}

#[test]
fn fixed_override_and_by_note_override_work() {
    let fixed_spec = VelocityCurveSpec {
        curve: CurveKind::Power { exponent: 2.0 },
        limits: VelocityLimits {
            min_velocity: 10,
            max_velocity: 100,
            threshold_velocity: 100,
            compression_ratio: 1.0,
            makeup_offset: 0,
        },
        override_mode: VelocityOverrideMode::Fixed(115),
        preserve_note_off_zero: true,
    };
    let mapped_fixed = match fixed_spec.apply_velocity(0, 0, 60, 42) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(mapped_fixed.mapped_velocity, 100);
    assert!(mapped_fixed.was_overridden);
    assert!(mapped_fixed.was_clamped);

    let mut map = BTreeMap::new();
    map.insert(36u8, 120u8);
    let note_spec = VelocityCurveSpec {
        curve: CurveKind::Linear,
        limits: VelocityLimits::default(),
        override_mode: VelocityOverrideMode::ByNote { map },
        preserve_note_off_zero: true,
    };
    let kick = match note_spec.apply_velocity(0, 9, 36, 30) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    let snare = match note_spec.apply_velocity(0, 9, 38, 30) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(kick.mapped_velocity, 120);
    assert!(kick.was_overridden);
    assert_eq!(snare.mapped_velocity, 30);
    assert!(!snare.was_overridden);
}

#[test]
fn clamp_only_skips_curve_and_compression() {
    let spec = VelocityCurveSpec {
        curve: CurveKind::Power { exponent: 4.0 },
        limits: VelocityLimits {
            min_velocity: 15,
            max_velocity: 95,
            threshold_velocity: 50,
            compression_ratio: 8.0,
            makeup_offset: 10,
        },
        override_mode: VelocityOverrideMode::ClampOnly,
        preserve_note_off_zero: true,
    };
    let mapped = match spec.apply_velocity(0, 0, 60, 70) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(mapped.mapped_velocity, 70);
    assert!(!mapped.was_compressed);
    assert!(!mapped.was_clamped);
    assert!(!mapped.was_overridden);
}

#[test]
fn note_off_zero_policy_respected() {
    let keep = VelocityCurveSpec {
        override_mode: VelocityOverrideMode::Fixed(100),
        preserve_note_off_zero: true,
        ..VelocityCurveSpec::default()
    };
    let kept = match keep.apply_velocity(0, 0, 60, 0) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(kept.mapped_velocity, 0);
    assert!(!kept.was_overridden);

    let replace = VelocityCurveSpec {
        override_mode: VelocityOverrideMode::Fixed(100),
        preserve_note_off_zero: false,
        ..VelocityCurveSpec::default()
    };
    let replaced = match replace.apply_velocity(0, 0, 60, 0) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(replaced.mapped_velocity, 100);
    assert!(replaced.was_overridden);
}

#[test]
fn validation_errors_are_chinese_and_accurate() {
    let bad_exp = validate_curve(&CurveKind::Power { exponent: 0.0 });
    assert_eq!(bad_exp, Err(VelocitySpecError::InvalidExponent(0.0)));
    if let Err(err) = bad_exp {
        assert!(err.to_string().contains("幂曲线指数无效"));
    }

    let bad_steep = validate_curve(&CurveKind::SCurve {
        steepness: 99.0,
        midpoint: 0.5,
    });
    assert_eq!(bad_steep, Err(VelocitySpecError::InvalidSteepness(99.0)));

    let bad_mid = validate_curve(&CurveKind::SCurve {
        steepness: 4.0,
        midpoint: 0.95,
    });
    assert_eq!(bad_mid, Err(VelocitySpecError::InvalidMidpoint(0.95)));

    let bad_limits = validate_limits(&VelocityLimits {
        min_velocity: 100,
        max_velocity: 50,
        threshold_velocity: 60,
        compression_ratio: 1.0,
        makeup_offset: 0,
    });
    assert_eq!(
        bad_limits,
        Err(VelocitySpecError::InvalidLimitsOrder {
            min_velocity: 100,
            max_velocity: 50,
        })
    );

    let bad_threshold = validate_limits(&VelocityLimits {
        min_velocity: 20,
        max_velocity: 100,
        threshold_velocity: 110,
        compression_ratio: 2.0,
        makeup_offset: 0,
    });
    assert_eq!(
        bad_threshold,
        Err(VelocitySpecError::InvalidThreshold {
            threshold: 110,
            min_velocity: 20,
            max_velocity: 100,
        })
    );

    let empty_map = validate_override(&VelocityOverrideMode::ByNote {
        map: BTreeMap::new(),
    });
    assert_eq!(empty_map, Err(VelocitySpecError::EmptyNoteOverrideMap));

    let bad_channel = VelocityCurveSpec::default().apply_velocity(0, 16, 60, 64);
    assert_eq!(bad_channel, Err(VelocitySpecError::InvalidChannel(16)));

    let bad_note = VelocityCurveSpec::default().apply_velocity(0, 0, 128, 64);
    assert_eq!(bad_note, Err(VelocitySpecError::InvalidNote(128)));

    let bad_vel = VelocityCurveSpec::default().apply_velocity(0, 0, 60, 128);
    assert_eq!(bad_vel, Err(VelocitySpecError::InvalidVelocity(128)));
}

#[test]
fn batch_report_aggregates_counts_histogram_and_notes() {
    let mut map = BTreeMap::new();
    map.insert(36u8, 108u8);
    let spec = VelocityCurveSpec {
        curve: CurveKind::Linear,
        limits: VelocityLimits {
            min_velocity: 20,
            max_velocity: 115,
            threshold_velocity: 90,
            compression_ratio: 2.0,
            makeup_offset: 0,
        },
        override_mode: VelocityOverrideMode::ByNote { map },
        preserve_note_off_zero: true,
    };
    let events = vec![
        NoteVelocityEvent {
            tick: 0,
            channel: 0,
            note: 36,
            velocity: 60,
        },
        NoteVelocityEvent {
            tick: 120,
            channel: 0,
            note: 38,
            velocity: 10,
        },
        NoteVelocityEvent {
            tick: 240,
            channel: 0,
            note: 42,
            velocity: 110,
        },
        NoteVelocityEvent {
            tick: 360,
            channel: 0,
            note: 38,
            velocity: 0,
        },
    ];
    let report = match spec.apply_batch(&events) {
        Ok(val) => val,
        Err(err) => return assert!(false, "{err}"),
    };
    assert_eq!(report.events.len(), 4);
    assert_eq!(report.overridden_count, 1);
    assert_eq!(report.clamped_count, 1);
    assert_eq!(report.compressed_count, 1);
    assert_eq!(report.note_off_preserved_count, 1);
    assert_eq!(report.min_output, 0);
    assert_eq!(report.max_output, 108);
    assert_eq!(report.affected_notes.len(), 3);
    assert_eq!(report.velocity_histogram.get(&108), Some(&1));
    assert_eq!(report.velocity_histogram.get(&20), Some(&1));
    assert_eq!(report.velocity_histogram.get(&100), Some(&1));
    assert_eq!(report.velocity_histogram.get(&0), Some(&1));
    assert_eq!(report.monotonic_violations, 0);
}
