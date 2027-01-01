use super::*;

#[test]
fn constant_step_tempo_round_trip() -> Result<(), TempoCurveMapError> {
    let map = TempoCurveMap::constant(960, 48_000, 120.0)?;
    assert_eq!(map.ppq(), 960);
    assert_eq!(map.sample_rate(), 48_000);
    assert_eq!(map.segment_count(), 1);
    assert!((map.bpm_at_tick(0)? - 120.0).abs() < 1e-12);
    assert!((map.bpm_at_tick(960 * 8)? - 120.0).abs() < 1e-12);

    let sec = map.tick_to_seconds(960 * 4)?;
    assert!((sec - 2.0).abs() < 1e-12);
    assert_eq!(map.seconds_to_tick(sec)?, 960 * 4);
    assert_eq!(map.seconds_to_sample(sec)?, 96_000);
    assert!((map.sample_to_seconds(96_000)? - 2.0).abs() < 1e-12);
    assert_eq!(map.tick_to_sample(960 * 4)?, 96_000);
    assert_eq!(map.sample_to_tick(96_000)?, 960 * 4);
    assert!((map.duration_seconds(0, 960 * 4)? - 2.0).abs() < 1e-12);
    assert_eq!(map.duration_samples(0, 960 * 4)?, 96_000);
    Ok(())
}

#[test]
fn step_segments_mapping() -> Result<(), TempoCurveMapError> {
    let nodes = [
        TempoNode::step(0, 120.0)?,
        TempoNode::step(960 * 4, 60.0)?,
        TempoNode::step(960 * 8, 240.0)?,
    ];
    let map = TempoCurveMap::new(960, 48_000, &nodes)?;
    assert_eq!(map.segment_count(), 3);
    assert!((map.tick_to_seconds(960 * 4)? - 2.0).abs() < 1e-12);
    assert!((map.tick_to_seconds(960 * 8)? - 6.0).abs() < 1e-12);
    assert!((map.tick_to_seconds(960 * 12)? - 7.0).abs() < 1e-12);
    assert_eq!(map.seconds_to_tick(4.0)?, 960 * 6);
    assert_eq!(map.seconds_to_tick(6.5)?, 960 * 10);
    assert_eq!(map.bpm_at_tick(960 * 10)?, 240.0);
    Ok(())
}

#[test]
fn linear_ramp_analytical_integral_and_inverse() -> Result<(), TempoCurveMapError> {
    let nodes = [
        TempoNode::linear(0, 60.0)?,
        TempoNode::step(960 * 4, 120.0)?,
    ];
    let map = TempoCurveMap::new(960, 48_000, &nodes)?;
    let expected = 4.0 * 2.0_f64.ln();
    let actual = map.tick_to_seconds(960 * 4)?;
    assert!((actual - expected).abs() < 1e-12);
    assert!((map.bpm_at_tick(960 * 2)? - 90.0).abs() < 1e-12);

    for tick in [0_u64, 480, 960, 1920, 2880, 3840, 4800] {
        let sec = map.tick_to_seconds(tick)?;
        let recovered = map.seconds_to_tick_f64(sec)?;
        assert!((recovered - tick as f64).abs() < 1e-9);
        let sample = map.tick_to_sample(tick)?;
        assert_eq!(map.sample_to_tick(sample)?, tick);
    }
    Ok(())
}

#[test]
fn exponential_ramp_analytical_integral_and_inverse() -> Result<(), TempoCurveMapError> {
    let nodes = [
        TempoNode::exponential(0, 60.0)?,
        TempoNode::step(960 * 4, 120.0)?,
    ];
    let map = TempoCurveMap::new(960, 48_000, &nodes)?;
    let expected = 2.0 / 2.0_f64.ln();
    let actual = map.tick_to_seconds(960 * 4)?;
    assert!((actual - expected).abs() < 1e-12);
    assert!((map.bpm_at_tick(960 * 2)? - (60.0_f64 * 120.0_f64).sqrt()).abs() < 1e-12);

    for tick in [0_u64, 480, 960, 1920, 2880, 3840, 4800] {
        let sec = map.tick_to_seconds(tick)?;
        let recovered = map.seconds_to_tick_f64(sec)?;
        assert!((recovered - tick as f64).abs() < 1e-9);
        let sample = map.tick_to_sample(tick)?;
        assert_eq!(map.sample_to_tick(sample)?, tick);
    }
    Ok(())
}

#[test]
fn near_flat_linear_and_exponential_stability() -> Result<(), TempoCurveMapError> {
    let b0 = 120.0;
    let b1 = 120.0 + 1e-11;
    let lin = TempoCurveMap::new(
        960,
        44_100,
        &[TempoNode::linear(0, b0)?, TempoNode::step(3840, b1)?],
    )?;
    let exp = TempoCurveMap::new(
        960,
        44_100,
        &[TempoNode::exponential(0, b0)?, TempoNode::step(3840, b1)?],
    )?;
    let step = TempoCurveMap::constant(960, 44_100, b0)?;

    for tick in [0_u64, 240, 960, 1920, 3840] {
        let t_step = step.tick_to_seconds(tick)?;
        assert!((lin.tick_to_seconds(tick)? - t_step).abs() < 1e-9);
        assert!((exp.tick_to_seconds(tick)? - t_step).abs() < 1e-9);
        let back_lin = lin.seconds_to_tick_f64(t_step)?;
        let back_exp = exp.seconds_to_tick_f64(t_step)?;
        assert!((back_lin - tick as f64).abs() < 1e-6);
        assert!((back_exp - tick as f64).abs() < 1e-6);
    }
    Ok(())
}

#[test]
fn mixed_segments_monotonicity_and_stability_report() -> Result<(), TempoCurveMapError> {
    let nodes = [
        TempoNode::step(0, 100.0)?,
        TempoNode::linear(960 * 2, 100.0)?,
        TempoNode::exponential(960 * 6, 150.0)?,
        TempoNode::linear(960 * 10, 75.0)?,
        TempoNode::step(960 * 14, 140.0)?,
    ];
    let map = TempoCurveMap::new(960, 96_000, &nodes)?;
    map.validate_monotonicity()?;

    let report = map.verify_stability(0, 960 * 16, 129)?;
    assert_eq!(report.probe_count(), 129);
    assert!(report.strictly_monotonic());
    assert!(report.max_tick_error() < 1e-7);
    assert!(report.max_seconds_error() < 1e-10);
    assert!(report.max_sample_error() < 1e-5);

    let map_same = TempoCurveMap::new(960, 96_000, &nodes)?;
    assert_eq!(map.digest_fnv1a64(), map_same.digest_fnv1a64());

    let segs = map.segments();
    assert_eq!(segs[0].shape(), RampShape::Step);
    assert_eq!(segs[1].shape(), RampShape::Linear);
    assert_eq!(segs[2].shape(), RampShape::Exponential);
    assert_eq!(segs[0].end_seconds(), Some(segs[1].start_seconds()));
    assert_eq!(segs[1].end_seconds(), Some(segs[2].start_seconds()));
    assert_eq!(segs[2].end_seconds(), Some(segs[3].start_seconds()));
    assert_eq!(segs[3].end_seconds(), Some(segs[4].start_seconds()));
    assert!(segs[4].end_seconds().is_none());
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let errors = [
        TempoCurveMap::constant(0, 48_000, 120.0),
        TempoCurveMap::constant(960, 1_000, 120.0),
        TempoCurveMap::constant(960, 48_000, 1.0),
        TempoCurveMap::constant(960, 48_000, f64::NAN),
        TempoCurveMap::new(960, 48_000, &[]),
    ];
    for result in errors {
        let err = match result {
            Ok(_) => continue,
            Err(e) => e,
        };
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert_eq!(msg, err.message_zh());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }

    let first_nonzero =
        TempoNode::step(48, 120.0).and_then(|node| TempoCurveMap::new(960, 48_000, &[node]));
    assert_eq!(first_nonzero, Err(TempoCurveMapError::FirstNodeNotZero(48)));

    let order_err = TempoNode::step(0, 120.0).and_then(|a| {
        TempoNode::step(0, 130.0).and_then(|b| TempoCurveMap::new(960, 48_000, &[a, b]))
    });
    assert_eq!(
        order_err,
        Err(TempoCurveMapError::NonIncreasingTick {
            previous: 0,
            current: 0,
        })
    );

    if let Ok(map) = TempoCurveMap::constant(960, 48_000, 120.0) {
        assert_eq!(
            map.duration_seconds(960, 480),
            Err(TempoCurveMapError::InvalidRange {
                start: 960,
                end: 480,
            })
        );
        assert_eq!(
            map.duration_samples(960, 480),
            Err(TempoCurveMapError::InvalidRange {
                start: 960,
                end: 480,
            })
        );
        assert_eq!(
            map.verify_stability(0, 960, 0),
            Err(TempoCurveMapError::InvalidSampleCount(0))
        );
        assert_eq!(
            map.tick_f64_to_seconds(-1.0),
            Err(TempoCurveMapError::InvalidTimeValue(-1.0))
        );
    }
}
