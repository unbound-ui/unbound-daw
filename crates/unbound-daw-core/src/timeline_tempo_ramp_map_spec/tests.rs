use super::*;

#[test]
fn constant_tempo_round_trip() -> Result<(), TempoRampError> {
    let map = TempoRampMap::constant(960, 48_000, 120.0)?;
    assert_eq!(map.ppq(), 960);
    assert_eq!(map.sample_rate(), 48_000);
    assert_eq!(map.segment_count(), 1);
    assert!((map.bpm_at_tick(0)? - 120.0).abs() < 1e-12);
    assert!((map.bpm_at_tick(960 * 16)? - 120.0).abs() < 1e-12);

    let sec = map.tick_to_seconds(960 * 4)?;
    assert!((sec - 2.0).abs() < 1e-9);
    assert_eq!(map.seconds_to_tick(sec)?, 960 * 4);
    assert_eq!(map.tick_to_sample(960 * 4)?, 96_000);
    assert_eq!(map.sample_to_tick(96_000)?, 960 * 4);
    assert!((map.duration_between_ticks_seconds(0, 960 * 4)? - 2.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn step_tempo_change_mapping() -> Result<(), TempoRampError> {
    let first = TempoPoint::step(0, 120.0)?;
    assert_eq!(first.tick(), 0);
    assert!((first.bpm() - 120.0).abs() < 1e-12);
    assert_eq!(first.curve_to_next(), TempoCurveKind::Step);

    let points = [first, TempoPoint::step(960 * 4, 60.0)?];
    let map = TempoRampMap::new(960, 48_000, &points)?;
    assert_eq!(map.segment_count(), 2);
    assert!((map.tick_to_seconds(960 * 4)? - 2.0).abs() < 1e-9);
    assert!((map.tick_to_seconds(960 * 8)? - 6.0).abs() < 1e-9);
    assert_eq!(map.seconds_to_tick(4.0)?, 960 * 6);
    assert_eq!(
        map.duration_between_ticks_samples(960 * 4, 960 * 8)?,
        192_000
    );
    Ok(())
}

#[test]
fn linear_tempo_ramp_analytical_accuracy() -> Result<(), TempoRampError> {
    let points = [
        TempoPoint::linear(0, 60.0)?,
        TempoPoint::step(960 * 4, 120.0)?,
    ];
    let map = TempoRampMap::new(960, 48_000, &points)?;
    let expected_sec = 4.0 * 2.0_f64.ln();
    let actual_sec = map.tick_to_seconds(960 * 4)?;
    assert!((actual_sec - expected_sec).abs() < 1e-9);

    assert!((map.bpm_at_tick(960 * 2)? - 90.0).abs() < 1e-9);

    for probe in [0_u64, 480, 960, 1920, 2880, 3840, 4800] {
        let sec = map.tick_to_seconds(probe)?;
        let back_tick = map.seconds_to_tick_f64(sec)?;
        assert!((back_tick - probe as f64).abs() < 1e-6);
        let sample = map.tick_to_sample(probe)?;
        assert_eq!(map.sample_to_tick(sample)?, probe);
    }
    Ok(())
}

#[test]
fn linear_flat_ramp_matches_step() -> Result<(), TempoRampError> {
    let linear = TempoRampMap::new(
        960,
        44_100,
        &[
            TempoPoint::linear(0, 100.0)?,
            TempoPoint::step(1920, 100.0)?,
        ],
    )?;
    let step = TempoRampMap::constant(960, 44_100, 100.0)?;
    for tick in [0_u64, 300, 960, 1500, 1920, 3840] {
        let a = linear.tick_to_seconds(tick)?;
        let b = step.tick_to_seconds(tick)?;
        assert!((a - b).abs() < 1e-9);
    }
    Ok(())
}

#[test]
fn bezier_linear_equivalent_matches_linear_ramp() -> Result<(), TempoRampError> {
    let handles = BezierHandles::new(1.0 / 3.0, 80.0, 2.0 / 3.0, 100.0)?;
    assert!((handles.t1() - 1.0 / 3.0).abs() < 1e-12);
    assert!((handles.bpm1() - 80.0).abs() < 1e-12);
    assert!((handles.t2() - 2.0 / 3.0).abs() < 1e-12);
    assert!((handles.bpm2() - 100.0).abs() < 1e-12);

    let bezier_map = TempoRampMap::new(
        960,
        48_000,
        &[
            TempoPoint::bezier(0, 60.0, handles)?,
            TempoPoint::step(960 * 4, 120.0)?,
        ],
    )?;
    let linear_map = TempoRampMap::new(
        960,
        48_000,
        &[
            TempoPoint::linear(0, 60.0)?,
            TempoPoint::step(960 * 4, 120.0)?,
        ],
    )?;
    for tick in [0_u64, 480, 960, 1920, 2880, 3840] {
        let b_bpm = bezier_map.bpm_at_tick(tick)?;
        let l_bpm = linear_map.bpm_at_tick(tick)?;
        assert!((b_bpm - l_bpm).abs() < 1e-6);

        let b_sec = bezier_map.tick_to_seconds(tick)?;
        let l_sec = linear_map.tick_to_seconds(tick)?;
        assert!((b_sec - l_sec).abs() < 1e-6);
    }
    Ok(())
}

#[test]
fn bezier_s_curve_monotonic_and_invertible() -> Result<(), TempoRampError> {
    let handles = BezierHandles::new(0.42, 60.0, 0.58, 180.0)?;
    let map = TempoRampMap::new(
        960,
        48_000,
        &[
            TempoPoint::bezier(0, 60.0, handles)?,
            TempoPoint::step(960 * 8, 180.0)?,
        ],
    )?;
    let curve = map.sample_curve_bpm(0, 960 * 8, 32)?;
    assert_eq!(curve.len(), 33);
    for pair in curve.windows(2) {
        assert!(pair[1].1 + 1e-9 >= pair[0].1);
        assert!(pair[0].1 >= 60.0 - 1e-9 && pair[0].1 <= 180.0 + 1e-9);
    }

    let mut prev_sec = -1.0_f64;
    for step in 0..=16_u64 {
        let tick = step * 480;
        let sec = map.tick_to_seconds(tick)?;
        assert!(sec > prev_sec);
        prev_sec = sec;

        let recovered = map.seconds_to_tick_f64(sec)?;
        assert!((recovered - tick as f64).abs() < 1e-4);
    }
    Ok(())
}

#[test]
fn multi_segment_mixed_curves_continuity() -> Result<(), TempoRampError> {
    let handles = BezierHandles::new(0.25, 130.0, 0.75, 150.0)?;
    let points = [
        TempoPoint::step(0, 100.0)?,
        TempoPoint::linear(960 * 2, 100.0)?,
        TempoPoint::bezier(960 * 6, 120.0, handles)?,
        TempoPoint::step(960 * 10, 160.0)?,
    ];
    let map = TempoRampMap::new(960, 48_000, &points)?;
    assert_eq!(map.segment_count(), 4);

    let segs = map.segments();
    assert_eq!(segs[0].start_tick(), 0);
    assert_eq!(segs[0].end_tick(), Some(960 * 2));
    assert!((segs[0].start_bpm() - 100.0).abs() < 1e-12);
    assert!((segs[1].end_bpm() - 120.0).abs() < 1e-12);
    assert_eq!(segs[1].curve(), TempoCurveKind::Linear);
    assert_eq!(segs[2].curve(), TempoCurveKind::Bezier(handles));
    assert!((segs[0].start_seconds()).abs() < 1e-12);
    assert_eq!(segs[0].end_seconds(), Some(segs[1].start_seconds()));
    assert_eq!(segs[1].end_seconds(), Some(segs[2].start_seconds()));
    assert_eq!(segs[2].end_seconds(), Some(segs[3].start_seconds()));
    assert!(segs[3].end_seconds().is_none());

    for boundary in [960 * 2_u64, 960 * 6, 960 * 10] {
        let t_sec = map.tick_to_seconds(boundary)?;
        assert_eq!(map.seconds_to_tick(t_sec)?, boundary);
    }
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let cases = vec![
        TempoRampMap::constant(0, 48_000, 120.0),
        TempoRampMap::constant(960, 100, 120.0),
        TempoRampMap::constant(960, 48_000, 10.0),
        TempoRampMap::constant(960, 48_000, f64::NAN),
        TempoRampMap::new(960, 48_000, &[]),
    ];
    for result in cases {
        let err = match result {
            Ok(_) => continue,
            Err(e) => e,
        };
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }

    assert_eq!(
        BezierHandles::new(0.8, 120.0, 0.2, 120.0),
        Err(TempoRampError::NonMonotonicBezierTime)
    );
    assert_eq!(
        BezierHandles::new(-0.1, 120.0, 0.5, 120.0),
        Err(TempoRampError::InvalidBezierControlPoint)
    );

    let first_err = match (TempoPoint::step(96, 120.0), TempoPoint::step(192, 120.0)) {
        (Ok(a), Ok(b)) => TempoRampMap::new(960, 48_000, &[a, b]),
        _ => Err(TempoRampError::NumericOverflow),
    };
    assert_eq!(first_err, Err(TempoRampError::FirstPointNotZero(96)));

    let order_err = match (TempoPoint::step(0, 120.0), TempoPoint::step(0, 130.0)) {
        (Ok(a), Ok(b)) => TempoRampMap::new(960, 48_000, &[a, b]),
        _ => Err(TempoRampError::NumericOverflow),
    };
    assert_eq!(
        order_err,
        Err(TempoRampError::NonStrictlyIncreasingTick {
            previous: 0,
            current: 0,
        })
    );
}

#[test]
fn invalid_negative_and_odd_steps_rejected() -> Result<(), TempoRampError> {
    let map = TempoRampMap::constant(960, 48_000, 120.0)?;
    assert_eq!(
        map.tick_f64_to_seconds(-1.0),
        Err(TempoRampError::InvalidTimeValue(-1.0))
    );
    assert_eq!(
        map.seconds_to_tick_f64(f64::INFINITY),
        Err(TempoRampError::InvalidTimeValue(f64::INFINITY))
    );
    assert_eq!(
        map.sample_curve_bpm(0, 960, 3),
        Err(TempoRampError::InvalidQuadratureSteps(3))
    );
    assert_eq!(
        map.sample_curve_bpm(0, 960, 0),
        Err(TempoRampError::InvalidQuadratureSteps(0))
    );
    Ok(())
}
