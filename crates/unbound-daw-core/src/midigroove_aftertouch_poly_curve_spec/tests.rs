use std::error::Error;

use super::{
    AftertouchCurveError, ControlPoint, CurveProfile, CurveShape, DeadZoneConfig, FilterConfig,
    NoteKey, OutputRange, PiecewiseCurve, PolyAftertouchFilterBank, PolyAftertouchSample,
    analyze_profile,
};

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn linear_profile_matches_identity() -> TestResult {
    let profile = CurveProfile::default_linear();
    let lut = profile.build_lut()?;
    for (i, &v) in lut.iter().enumerate() {
        assert_eq!(v, i as u8);
    }
    Ok(())
}

#[test]
fn dead_zone_remaps_and_clamps_bounds() -> TestResult {
    let profile = CurveProfile {
        shape: CurveShape::Linear,
        dead_zone: DeadZoneConfig {
            lower: 20,
            upper: 100,
            hysteresis: 0,
        },
        output_range: OutputRange::full_range(),
        sensitivity: 1.0,
        invert: false,
        clamp_below_lower_to_zero: true,
    };
    assert_eq!(profile.evaluate_u7(0)?, 0);
    assert_eq!(profile.evaluate_u7(20)?, 0);
    assert_eq!(profile.evaluate_u7(60)?, 64);
    assert_eq!(profile.evaluate_u7(100)?, 127);
    assert_eq!(profile.evaluate_u7(127)?, 127);
    Ok(())
}

#[test]
fn exponential_and_logarithmic_shapes_diverge_at_midpoint() -> TestResult {
    let mut exp_profile = CurveProfile::default_linear();
    exp_profile.shape = CurveShape::Exponential(2.0);
    let mut log_profile = CurveProfile::default_linear();
    log_profile.shape = CurveShape::Logarithmic(2.0);
    let exp_mid = exp_profile.evaluate_u7(64)?;
    let log_mid = log_profile.evaluate_u7(64)?;
    assert!(exp_mid < 64);
    assert!(log_mid > 64);
    Ok(())
}

#[test]
fn scurve_is_symmetric_around_center() -> TestResult {
    let mut profile = CurveProfile::default_linear();
    profile.shape = CurveShape::SCurve(2.0);
    assert_eq!(profile.evaluate_u7(0)?, 0);
    assert_eq!(profile.evaluate_u7(127)?, 127);
    let mid = profile.evaluate_normalized(64)?;
    assert!((mid - 0.5).abs() < 0.02);
    Ok(())
}

#[test]
fn stepped_curve_quantizes_outputs() -> TestResult {
    let mut profile = CurveProfile::default_linear();
    profile.shape = CurveShape::Stepped(5);
    let lut = profile.build_lut()?;
    for &v in &lut {
        assert!(v == 0 || v == 32 || v == 64 || v == 95 || v == 127);
    }
    Ok(())
}

#[test]
fn invert_and_output_range_compose() -> TestResult {
    let profile = CurveProfile {
        shape: CurveShape::Linear,
        dead_zone: DeadZoneConfig::full_range(),
        output_range: OutputRange {
            min_out: 20,
            max_out: 100,
        },
        sensitivity: 1.0,
        invert: true,
        clamp_below_lower_to_zero: true,
    };
    assert_eq!(profile.evaluate_u7(0)?, 100);
    assert_eq!(profile.evaluate_u7(127)?, 20);
    Ok(())
}

#[test]
fn validation_rejects_bad_parameters_with_chinese_messages() {
    let bad_dz = DeadZoneConfig {
        lower: 80,
        upper: 80,
        hysteresis: 0,
    };
    let err = bad_dz.validate();
    assert_eq!(
        err,
        Err(AftertouchCurveError::InvalidDeadZone {
            lower: 80,
            upper: 80
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("死区阈值无效"));
    }

    let bad_shape = CurveShape::Exponential(f64::NAN);
    let shape_err = bad_shape.validate();
    assert!(shape_err.is_err());
    if let Err(e) = shape_err {
        assert!(e.to_string().contains("曲线指数无效"));
    }

    let bad_note = NoteKey::new(16, 60);
    assert_eq!(
        bad_note,
        Err(AftertouchCurveError::InvalidChannel { channel: 16 })
    );
}

#[test]
fn piecewise_curve_interpolates_and_validates() -> TestResult {
    let curve = PiecewiseCurve::new(vec![
        ControlPoint {
            input: 0,
            output: 10,
        },
        ControlPoint {
            input: 50,
            output: 110,
        },
        ControlPoint {
            input: 100,
            output: 60,
        },
    ])?;
    assert_eq!(curve.evaluate_u7(0)?, 10);
    assert_eq!(curve.evaluate_u7(25)?, 60);
    assert_eq!(curve.evaluate_u7(50)?, 110);
    assert_eq!(curve.evaluate_u7(75)?, 85);
    assert_eq!(curve.evaluate_u7(127)?, 60);

    let err = PiecewiseCurve::new(vec![
        ControlPoint {
            input: 50,
            output: 10,
        },
        ControlPoint {
            input: 50,
            output: 20,
        },
    ]);
    assert_eq!(err, Err(AftertouchCurveError::ControlPointsNotMonotonic));
    Ok(())
}

#[test]
fn filter_bank_hysteresis_and_suppression() -> TestResult {
    let profile = CurveProfile {
        shape: CurveShape::Linear,
        dead_zone: DeadZoneConfig {
            lower: 10,
            upper: 120,
            hysteresis: 6,
        },
        output_range: OutputRange::full_range(),
        sensitivity: 1.0,
        invert: false,
        clamp_below_lower_to_zero: true,
    };
    let filter = FilterConfig {
        smoothing_alpha: 1.0,
        min_emit_delta: 2,
        min_emit_interval_ticks: 10,
        enable_hysteresis: true,
    };
    let mut bank = PolyAftertouchFilterBank::new(profile, filter)?;
    let key = NoteKey::new(0, 60)?;

    let first = bank.process_sample(PolyAftertouchSample {
        tick: 0,
        channel: 0,
        note: 60,
        raw_pressure: 14,
    })?;
    assert!(first.is_some());
    assert_eq!(first.map(|e| e.mapped_pressure), Some(0));

    let suppressed_hyst = bank.process_sample(PolyAftertouchSample {
        tick: 20,
        channel: 0,
        note: 60,
        raw_pressure: 15,
    })?;
    assert!(suppressed_hyst.is_none());

    let exited = bank.process_sample(PolyAftertouchSample {
        tick: 40,
        channel: 0,
        note: 60,
        raw_pressure: 30,
    })?;
    assert!(exited.is_some());
    assert!(bank.active_notes().contains(&key));

    let interval_suppressed = bank.process_sample(PolyAftertouchSample {
        tick: 45,
        channel: 0,
        note: 60,
        raw_pressure: 90,
    })?;
    assert!(interval_suppressed.is_none());

    let released = bank.release_note(key, 60)?;
    assert!(released.is_some());
    assert_eq!(released.map(|e| e.mapped_pressure), Some(0));
    assert!(!bank.active_notes().contains(&key));
    assert!(bank.total_emitted() >= 3);
    assert!(bank.total_suppressed() >= 2);
    Ok(())
}

#[test]
fn diagnostics_reports_monotonicity_and_regions() -> TestResult {
    let profile = CurveProfile {
        shape: CurveShape::Linear,
        dead_zone: DeadZoneConfig {
            lower: 15,
            upper: 110,
            hysteresis: 0,
        },
        output_range: OutputRange::full_range(),
        sensitivity: 1.0,
        invert: false,
        clamp_below_lower_to_zero: true,
    };
    let diag = analyze_profile(&profile)?;
    assert!(diag.monotonic);
    assert_eq!(diag.min_output, 0);
    assert_eq!(diag.max_output, 127);
    assert_eq!(diag.zero_region_end, 15);
    assert_eq!(diag.saturation_start, 110);
    Ok(())
}

#[test]
fn per_note_profile_override_is_isolated() -> TestResult {
    let mut bank =
        PolyAftertouchFilterBank::new(CurveProfile::default_linear(), FilterConfig::transparent())?;
    let key_a = NoteKey::new(0, 60)?;
    let key_b = NoteKey::new(0, 64)?;
    let mut override_profile = CurveProfile::default_linear();
    override_profile.sensitivity = 2.0;
    bank.set_note_profile(key_a, override_profile)?;

    let ev_a = bank.process_sample(PolyAftertouchSample {
        tick: 1,
        channel: 0,
        note: 60,
        raw_pressure: 40,
    })?;
    let ev_b = bank.process_sample(PolyAftertouchSample {
        tick: 1,
        channel: 0,
        note: 64,
        raw_pressure: 40,
    })?;
    assert_eq!(ev_a.map(|e| e.mapped_pressure), Some(80));
    assert_eq!(ev_b.map(|e| e.mapped_pressure), Some(40));
    assert!(bank.voice_state(key_a).is_some());
    assert!(bank.voice_state(key_b).is_some());
    Ok(())
}
