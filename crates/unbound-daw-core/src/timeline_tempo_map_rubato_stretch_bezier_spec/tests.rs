use super::{
    CubicBezierHandle, RubatoAnchor, RubatoEnvelope, TempoCurveKind, TempoMap, TempoMapConfig,
    TempoMapError, TempoNode,
};

#[test]
fn step_tempo_exact_roundtrip() -> Result<(), TempoMapError> {
    let config = TempoMapConfig::default();
    let nodes = vec![
        TempoNode::new(0, 120.0, TempoCurveKind::Step),
        TempoNode::new(960 * 4, 60.0, TempoCurveKind::Step),
        TempoNode::new(960 * 8, 240.0, TempoCurveKind::Step),
    ];
    let map = TempoMap::from_nodes(config, nodes)?;

    let s1 = map.tick_to_seconds(960 * 4)?;
    let s2 = map.tick_to_seconds(960 * 8)?;
    let s3 = map.tick_to_seconds(960 * 12)?;
    assert!((s1 - 2.0).abs() < 1e-12);
    assert!((s2 - 6.0).abs() < 1e-12);
    assert!((s3 - 7.0).abs() < 1e-12);

    assert_eq!(map.seconds_to_tick_round(2.0)?, 960 * 4);
    assert_eq!(map.seconds_to_tick_round(6.0)?, 960 * 8);
    assert_eq!(map.seconds_to_tick_round(7.0)?, 960 * 12);

    let audit = map.audit_monotonicity()?;
    assert!(audit.ticks_strictly_increasing);
    assert!(audit.seconds_strictly_increasing);
    assert_eq!(audit.segment_count, 3);
    Ok(())
}

#[test]
fn linear_tempo_simpson_matches_analytic_logarithm() -> Result<(), TempoMapError> {
    let config = TempoMapConfig {
        simpson_subdivisions: 128,
        ..TempoMapConfig::default()
    };
    let b0 = 60.0_f64;
    let b1 = 180.0_f64;
    let beats = 8.0_f64;
    let end_tick = (beats * (config.ppq as f64)) as u64;
    let nodes = vec![
        TempoNode::new(0, b0, TempoCurveKind::Linear),
        TempoNode::new(end_tick, b1, TempoCurveKind::Step),
    ];
    let map = TempoMap::from_nodes(config, nodes)?;

    let analytic_sec = 60.0 * beats * (b1 / b0).ln() / (b1 - b0);
    let numerical_sec = map.tick_to_seconds(end_tick)?;
    assert!((numerical_sec - analytic_sec).abs() < 1e-7);

    for tick in [0_u64, 960, 2400, 4800, 6720, end_tick] {
        let sec = map.tick_to_seconds(tick)?;
        let inv = map.seconds_to_tick_f64(sec)?;
        assert!((inv - (tick as f64)).abs() < 1e-4);
    }
    Ok(())
}

#[test]
fn cubic_bezier_tempo_monotonic_and_invertible() -> Result<(), TempoMapError> {
    let handle = CubicBezierHandle::ease_in_out();
    assert!(handle.is_x_monotonic(64));

    let config = TempoMapConfig::default();
    let nodes = vec![
        TempoNode::new(0, 90.0, TempoCurveKind::CubicBezier(handle)),
        TempoNode::new(960 * 16, 150.0, TempoCurveKind::Step),
    ];
    let map = TempoMap::from_nodes(config, nodes)?;

    let mut prev_sec = -1.0_f64;
    let mut prev_bpm = 0.0_f64;
    for step in 0..=16 {
        let tick = step * 960;
        let sec = map.tick_to_seconds(tick)?;
        let bpm = map.bpm_at_tick_f64(tick as f64)?;
        assert!(sec > prev_sec);
        assert!(bpm + 1e-9 >= prev_bpm);
        let back_tick = map.seconds_to_tick_f64(sec)?;
        assert!((back_tick - (tick as f64)).abs() < 1e-3);
        prev_sec = sec;
        prev_bpm = bpm;
    }
    Ok(())
}

#[test]
fn rubato_duration_conservation_compensation() -> Result<(), TempoMapError> {
    let config = TempoMapConfig {
        simpson_subdivisions: 64,
        ..TempoMapConfig::default()
    };
    let nodes = vec![
        TempoNode::new(0, 120.0, TempoCurveKind::Step),
        TempoNode::new(960 * 16, 120.0, TempoCurveKind::Step),
    ];
    let map = TempoMap::from_nodes(config, nodes)?;

    let envelope = RubatoEnvelope::new(
        960 * 4,
        960 * 12,
        vec![
            RubatoAnchor::new(
                0.0,
                0.8,
                TempoCurveKind::CubicBezier(CubicBezierHandle::ease_in_out()),
            )?,
            RubatoAnchor::new(
                0.5,
                1.35,
                TempoCurveKind::CubicBezier(CubicBezierHandle::ease_in_out()),
            )?,
            RubatoAnchor::new(1.0, 0.85, TempoCurveKind::Step)?,
        ],
    )?;

    let (rubato_map, report) = map.apply_rubato_envelope(&envelope, 33)?;
    assert!(report.residual_error_sec < 1e-7);
    assert!((report.reference_duration_sec - 4.0).abs() < 1e-9);
    assert!((report.compensated_duration_sec - report.reference_duration_sec).abs() < 1e-7);

    let orig_end = map.tick_to_seconds(960 * 16)?;
    let new_end = rubato_map.tick_to_seconds(960 * 16)?;
    assert!((orig_end - new_end).abs() < 0.02);

    let idx = rubato_map.build_tick_index();
    assert!(idx.contains_key(&0));
    assert!(idx.contains_key(&(960 * 4)));
    assert!(!rubato_map.unique_bpm_bands().is_empty());
    assert!(
        rubato_map
            .summary_fingerprint()
            .starts_with("tm-rubato-v1:")
    );
    Ok(())
}

#[test]
fn extreme_bpm_and_validation_guards() {
    let config = TempoMapConfig::default();

    let nan_err = TempoMap::from_nodes(
        config.clone(),
        vec![TempoNode::new(0, f64::NAN, TempoCurveKind::Step)],
    );
    assert!(nan_err.is_err());
    if let Err(err) = nan_err {
        assert!(err.to_string().contains("不是有限数值"));
    }

    let low_err = TempoMap::from_nodes(
        config.clone(),
        vec![TempoNode::new(0, 0.1, TempoCurveKind::Step)],
    );
    assert!(low_err.is_err());

    let high_err = TempoMap::from_nodes(
        config.clone(),
        vec![TempoNode::new(0, 5000.0, TempoCurveKind::Step)],
    );
    assert!(high_err.is_err());

    let dup_err = TempoMap::from_nodes(
        config.clone(),
        vec![
            TempoNode::new(0, 120.0, TempoCurveKind::Step),
            TempoNode::new(0, 140.0, TempoCurveKind::Step),
        ],
    );
    assert!(dup_err.is_err());

    let missing_zero = TempoMap::from_nodes(
        config.clone(),
        vec![TempoNode::new(960, 120.0, TempoCurveKind::Step)],
    );
    assert!(missing_zero.is_err());

    let bad_bezier = CubicBezierHandle::new(-0.1, 0.5, 0.8, 0.5);
    assert!(bad_bezier.is_err());

    let odd_steps = TempoMapConfig {
        simpson_subdivisions: 15,
        ..TempoMapConfig::default()
    };
    assert!(odd_steps.validate().is_err());
}

#[test]
fn deterministic_clamp_and_negative_input_guards() -> Result<(), TempoMapError> {
    let config = TempoMapConfig {
        min_bpm: 20.0,
        max_bpm: 300.0,
        ..TempoMapConfig::default()
    };
    assert_eq!(config.clamp_bpm(10.0), (20.0, true));
    assert_eq!(config.clamp_bpm(500.0), (300.0, true));
    assert_eq!(config.clamp_bpm(f64::INFINITY), (20.0, true));
    assert_eq!(config.clamp_bpm(128.0), (128.0, false));

    let map = TempoMap::from_nodes(config, vec![TempoNode::new(0, 120.0, TempoCurveKind::Step)])?;
    assert!(map.tick_to_seconds_f64(-1.0).is_err());
    assert!(map.seconds_to_tick_f64(-0.5).is_err());
    assert!(map.bpm_at_tick_f64(f64::NAN).is_err());
    Ok(())
}
