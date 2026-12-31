use super::*;

fn linear_point(tick: u64, value: u16) -> CcPoint {
    CcPoint {
        tick,
        value,
        shape: CcCurveShape::Linear,
    }
}

fn step_point(tick: u64, value: u16) -> CcPoint {
    CcPoint {
        tick,
        value,
        shape: CcCurveShape::Step,
    }
}

fn smooth_point(tick: u64, value: u16) -> CcPoint {
    CcPoint {
        tick,
        value,
        shape: CcCurveShape::Smooth,
    }
}

#[test]
fn canonical_ppq_normalization_scales_legacy_480_losslessly() -> Result<(), String> {
    let lane = CcLane::new(
        0,
        1,
        CcResolution::SevenBit,
        480,
        vec![
            linear_point(0, 0),
            linear_point(240, 64),
            linear_point(480, 127),
        ],
    )
    .map_err(|e| e.to_string())?;
    let normalized = lane
        .normalize_to_canonical_ppq()
        .map_err(|e| e.to_string())?;
    assert_eq!(normalized.ppq, CANONICAL_PPQ);
    assert_eq!(normalized.points[0].tick, 0);
    assert_eq!(normalized.points[1].tick, 480);
    assert_eq!(normalized.points[2].tick, 960);
    Ok(())
}

#[test]
fn non_divisor_ppq_normalization_rounds_deterministically() -> Result<(), String> {
    let lane = CcLane::new(
        0,
        11,
        CcResolution::FourteenBit,
        300,
        vec![
            linear_point(0, 0),
            linear_point(150, 8192),
            linear_point(300, 16_383),
        ],
    )
    .map_err(|e| e.to_string())?;
    let normalized = lane
        .normalize_to_canonical_ppq()
        .map_err(|e| e.to_string())?;
    assert_eq!(normalized.points[1].tick, 480);
    assert_eq!(normalized.points[2].tick, 960);
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_with_chinese_errors() {
    let bad_ppq = CcLane::new(0, 1, CcResolution::SevenBit, 0, vec![linear_point(0, 0)]);
    assert!(matches!(
        bad_ppq,
        Err(CcThinningError::InvalidPpq { ppq: 0 })
    ));
    if let Err(err) = bad_ppq {
        assert!(err.to_string().contains("PPQ"));
    }

    let bad_ch = CcLane::new(16, 1, CcResolution::SevenBit, 960, vec![linear_point(0, 0)]);
    assert!(matches!(
        bad_ch,
        Err(CcThinningError::InvalidChannel { channel: 16 })
    ));

    let bad_cc = CcLane::new(
        0,
        128,
        CcResolution::SevenBit,
        960,
        vec![linear_point(0, 0)],
    );
    assert!(matches!(
        bad_cc,
        Err(CcThinningError::InvalidCcNumber { cc_number: 128 })
    ));

    let bad_val = CcLane::new(
        0,
        1,
        CcResolution::SevenBit,
        960,
        vec![linear_point(0, 200)],
    );
    assert!(matches!(
        bad_val,
        Err(CcThinningError::ValueOutOfRange {
            value: 200,
            max_value: 127
        })
    ));

    let bad_order = CcLane::new(
        0,
        1,
        CcResolution::SevenBit,
        960,
        vec![linear_point(100, 10), linear_point(50, 20)],
    );
    assert!(matches!(
        bad_order,
        Err(CcThinningError::NonMonotonicTick {
            previous_tick: 100,
            current_tick: 50
        })
    ));
}

#[test]
fn lossless_deduplication_removes_collinear_and_flat_points() -> Result<(), String> {
    let lane = CcLane::new(
        0,
        11,
        CcResolution::SevenBit,
        960,
        vec![
            linear_point(0, 0),
            linear_point(120, 16),
            linear_point(240, 32),
            linear_point(360, 48),
            linear_point(480, 64),
            linear_point(600, 64),
            linear_point(720, 64),
            linear_point(840, 64),
        ],
    )
    .map_err(|e| e.to_string())?;
    let policy = ThinningPolicy::lossless();
    let thinned = thin_cc_lane(&lane, &policy).map_err(|e| e.to_string())?;
    assert!(thinned.report.retained_points < lane.points.len());
    assert_eq!(thinned.report.max_abs_error, 0);
    let audit = verify_replay_contract(&lane, &thinned.lane, &policy).map_err(|e| e.to_string())?;
    assert!(audit.within_tolerance);
    assert!(audit.endpoints_matched);
    assert!(audit.switches_preserved);
    assert_eq!(audit.max_abs_error, 0);
    Ok(())
}

#[test]
fn rdp_thinning_preserves_extrema_and_respects_tolerance() -> Result<(), String> {
    let mut points = Vec::new();
    for i in 0..=32u64 {
        let tick = i * 30;
        let value = match i {
            0..=8 => (i * 15) as u16,
            9..=16 => (120 - (i - 8) * 14) as u16,
            17..=24 => (8 + (i - 16) * 12) as u16,
            _ => (104 - (i - 24) * 10) as u16,
        };
        points.push(linear_point(tick, value));
    }
    let lane =
        CcLane::new(0, 74, CcResolution::SevenBit, 960, points).map_err(|e| e.to_string())?;
    let policy = ThinningPolicy::balanced_display();
    let thinned = thin_cc_lane(&lane, &policy).map_err(|e| e.to_string())?;
    assert!(thinned.report.removed_points > 0);
    assert!(f64::from(thinned.report.max_abs_error) <= policy.max_value_error);
    let audit = verify_replay_contract(&lane, &thinned.lane, &policy).map_err(|e| e.to_string())?;
    assert!(audit.within_tolerance);
    assert!(audit.endpoints_matched);
    Ok(())
}

#[test]
fn discrete_switch_cc_is_never_thinned_or_corrupted() -> Result<(), String> {
    let lane = CcLane::new(
        0,
        64,
        CcResolution::SevenBit,
        960,
        vec![
            step_point(0, 0),
            step_point(120, 0),
            step_point(240, 127),
            step_point(480, 0),
            step_point(720, 127),
        ],
    )
    .map_err(|e| e.to_string())?;
    let policy = ThinningPolicy::balanced_display();
    let thinned = thin_cc_lane(&lane, &policy).map_err(|e| e.to_string())?;
    assert!(thinned.report.protected_bypassed);
    assert_eq!(thinned.lane.points, lane.points);

    let tampered = CcLane::new(
        0,
        64,
        CcResolution::SevenBit,
        960,
        vec![
            step_point(0, 0),
            step_point(240, 64),
            step_point(480, 0),
            step_point(720, 127),
        ],
    )
    .map_err(|e| e.to_string())?;
    let err = verify_replay_contract(&lane, &tampered, &policy);
    assert!(matches!(
        err,
        Err(CcThinningError::ProtectedCcModified {
            cc_number: 64,
            tick: 240
        })
    ));
    Ok(())
}

#[test]
fn bucket_strategy_enforces_error_bound_on_smooth_curve() -> Result<(), String> {
    let lane = CcLane::new(
        1,
        1,
        CcResolution::FourteenBit,
        960,
        vec![
            smooth_point(0, 0),
            smooth_point(240, 2_000),
            smooth_point(480, 8_000),
            smooth_point(720, 14_000),
            smooth_point(960, 16_383),
        ],
    )
    .map_err(|e| e.to_string())?;
    let policy = ThinningPolicy {
        strategy: ThinningStrategy::GridQuantizedBucket,
        max_value_error: 250.0,
        preserve_endpoints: true,
        preserve_extrema: true,
        preserve_step_transitions: true,
        protect_discrete_switches: true,
        min_tick_spacing: 480,
    };
    let thinned = thin_cc_lane(&lane, &policy).map_err(|e| e.to_string())?;
    assert!(f64::from(thinned.report.max_abs_error) <= policy.max_value_error);
    Ok(())
}

#[test]
fn compiled_cc_curve_samples_deterministically() -> Result<(), String> {
    let lane = CcLane::new(
        0,
        11,
        CcResolution::SevenBit,
        960,
        vec![linear_point(0, 0), linear_point(960, 127)],
    )
    .map_err(|e| e.to_string())?;
    let compiled = CompiledCcCurve::compile(&lane, 0, 960).map_err(|e| e.to_string())?;
    assert!(compiled.active);
    let start = compiled.sample_normalized(0.0);
    let mid = compiled.sample_normalized(0.5);
    let end = compiled.sample_normalized(1.0);
    assert!((start - 0.0).abs() < 1e-5);
    assert!((mid - 0.5).abs() < 0.02);
    assert!((end - 1.0).abs() < 1e-5);

    let bad_span = CompiledCcCurve::compile(&lane, 960, 960);
    assert!(matches!(
        bad_span,
        Err(CcThinningError::InvalidTimeSpan {
            start_tick: 960,
            end_tick: 960
        })
    ));
    Ok(())
}

#[test]
fn batch_thin_lanes_returns_sorted_btreemap_summary() -> Result<(), String> {
    let mod_lane = CcLane::new(
        0,
        1,
        CcResolution::SevenBit,
        960,
        vec![
            linear_point(0, 0),
            linear_point(120, 0),
            linear_point(240, 0),
        ],
    )
    .map_err(|e| e.to_string())?;
    let sustain_lane = CcLane::new(
        0,
        64,
        CcResolution::SevenBit,
        960,
        vec![step_point(0, 0), step_point(480, 127)],
    )
    .map_err(|e| e.to_string())?;
    let (results, summary) =
        batch_thin_lanes(&[sustain_lane, mod_lane], &ThinningPolicy::lossless())
            .map_err(|e| e.to_string())?;
    assert_eq!(results.len(), 2);
    let keys: Vec<u8> = summary.keys().copied().collect();
    assert_eq!(keys, vec![1, 64]);
    Ok(())
}

#[test]
fn invalid_tolerance_and_lossless_mismatch_are_reported() -> Result<(), String> {
    let neg = ThinningPolicy {
        max_value_error: -1.0,
        ..ThinningPolicy::lossless()
    };
    assert!(matches!(
        neg.validate(),
        Err(CcThinningError::InvalidTolerance { .. })
    ));

    let original = CcLane::new(
        0,
        11,
        CcResolution::SevenBit,
        960,
        vec![
            linear_point(0, 0),
            linear_point(480, 100),
            linear_point(960, 0),
        ],
    )
    .map_err(|e| e.to_string())?;
    let lossy = CcLane::new(
        0,
        11,
        CcResolution::SevenBit,
        960,
        vec![linear_point(0, 0), linear_point(960, 0)],
    )
    .map_err(|e| e.to_string())?;
    let err = verify_replay_contract(&original, &lossy, &ThinningPolicy::lossless());
    assert!(matches!(
        err,
        Err(CcThinningError::LosslessReplayMismatch {
            tick: 480,
            expected: 100,
            actual: 0
        })
    ));
    Ok(())
}
