use super::*;

#[test]
fn validation_rejects_out_of_range_midi_fields() {
    assert!(matches!(
        validate_channel(16),
        Err(PressureMapError::ChannelOutOfRange { channel: 16 })
    ));
    assert!(matches!(
        validate_note(128),
        Err(PressureMapError::NoteOutOfRange { note: 128 })
    ));
    assert!(matches!(
        validate_value(200),
        Err(PressureMapError::ValueOutOfRange { value: 200 })
    ));
    assert!(matches!(
        validate_normalized(-0.1),
        Err(PressureMapError::NormalizedOutOfRange { .. })
    ));
    assert!(matches!(
        validate_normalized(f64::NAN),
        Err(PressureMapError::NormalizedOutOfRange { .. })
    ));
}

#[test]
fn pressure_7bit_roundtrip_is_exact() -> Result<(), PressureMapError> {
    for v in 0..=127_u8 {
        let norm = pressure_7bit_to_norm(v)?;
        let back = norm_to_pressure_7bit(norm)?;
        assert_eq!(v, back);
    }
    Ok(())
}

#[test]
fn legacy_ppq_normalization_matches_960_basis() -> Result<(), PressureMapError> {
    assert_eq!(normalize_tick_to_960(480, 480)?, 960);
    assert_eq!(normalize_tick_to_960(240, 480)?, 480);
    assert_eq!(normalize_tick_to_960(-240, 480)?, -480);
    assert_eq!(normalize_tick_to_960(960, 960)?, 960);
    assert!(matches!(
        normalize_tick_to_960(100, 0),
        Err(PressureMapError::InvalidPpq { ppq: 0 })
    ));
    Ok(())
}

#[test]
fn curve_evaluation_and_inversion_roundtrip() -> Result<(), PressureMapError> {
    let curves = [
        PressureCurveKind::Linear,
        PressureCurveKind::Power { gamma: 2.2 },
        PressureCurveKind::SCurve { steepness: 6.0 },
        PressureCurveKind::ThresholdRamp {
            floor: 0.1,
            ceiling: 0.9,
        },
        PressureCurveKind::PiecewiseLinear {
            points: vec![
                CurveBreakpoint { x: 0.0, y: 0.0 },
                CurveBreakpoint { x: 0.4, y: 0.2 },
                CurveBreakpoint { x: 0.8, y: 0.9 },
                CurveBreakpoint { x: 1.0, y: 1.0 },
            ],
        },
    ];
    for curve in &curves {
        assert!((evaluate_curve(curve, 0.0)? - 0.0).abs() < 1e-6);
        assert!((evaluate_curve(curve, 1.0)? - 1.0).abs() < 1e-6);
        for sample in [0.15_f64, 0.35, 0.5, 0.72, 0.88] {
            let y = evaluate_curve(curve, sample)?;
            let x_back = invert_curve(curve, y)?;
            assert!((x_back - sample).abs() < 1e-4);
        }
    }
    Ok(())
}

#[test]
fn invalid_curves_are_rejected_with_chinese_errors() {
    let bad_order = PressureCurveKind::PiecewiseLinear {
        points: vec![
            CurveBreakpoint { x: 0.0, y: 0.0 },
            CurveBreakpoint { x: 0.7, y: 0.5 },
            CurveBreakpoint { x: 0.5, y: 0.8 },
            CurveBreakpoint { x: 1.0, y: 1.0 },
        ],
    };
    let err = validate_curve(&bad_order);
    assert!(matches!(err, Err(PressureMapError::InvalidBreakpointOrder)));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("严格递增"));
    }

    let too_few = PressureCurveKind::PiecewiseLinear {
        points: vec![CurveBreakpoint { x: 0.0, y: 0.0 }],
    };
    assert!(matches!(
        validate_curve(&too_few),
        Err(PressureMapError::TooFewBreakpoints { count: 1 })
    ));

    let bad_endpoints = PressureCurveKind::PiecewiseLinear {
        points: vec![
            CurveBreakpoint { x: 0.1, y: 0.0 },
            CurveBreakpoint { x: 1.0, y: 1.0 },
        ],
    };
    assert!(matches!(
        validate_curve(&bad_endpoints),
        Err(PressureMapError::InvalidEndpointValue)
    ));
}

#[test]
fn compiled_lut_matches_reference_curve() -> Result<(), PressureMapError> {
    let curve = PressureCurveKind::SCurve { steepness: 5.0 };
    let lut = compile_curve_lut(&curve)?;
    for i in 0..=20 {
        let x = (i as f64) / 20.0;
        let expected = evaluate_curve(&curve, x)? as f32;
        let actual = lut.sample_normalized(x as f32);
        assert!((actual - expected).abs() < 0.01);
    }
    assert!((lut.sample_normalized(f32::NAN) - 0.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn fold_policies_compute_expected_values() -> Result<(), PressureMapError> {
    let base_events = [
        PolyAftertouchEvent {
            tick: 10,
            channel: 0,
            note: 60,
            pressure: 32,
        },
        PolyAftertouchEvent {
            tick: 20,
            channel: 0,
            note: 64,
            pressure: 96,
        },
    ];

    let mut max_mapper = BidirectionalPressureMapper::new(PressureMapConfig {
        fold_policy: FoldPolicy::Max,
        ..PressureMapConfig::default()
    })?;
    let max_out = max_mapper.fold_batch(&base_events)?;
    assert_eq!(max_out.len(), 2);
    assert_eq!(max_out[1].pressure, 96);

    let mut mean_mapper = BidirectionalPressureMapper::new(PressureMapConfig {
        fold_policy: FoldPolicy::Mean,
        ..PressureMapConfig::default()
    })?;
    let mean_out = mean_mapper.fold_batch(&base_events)?;
    assert_eq!(mean_out[1].pressure, 64);

    let mut low_mapper = BidirectionalPressureMapper::new(PressureMapConfig {
        fold_policy: FoldPolicy::LowestNote,
        ..PressureMapConfig::default()
    })?;
    let low_out = low_mapper.fold_batch(&base_events)?;
    assert_eq!(low_out[1].pressure, 32);

    let mut high_mapper = BidirectionalPressureMapper::new(PressureMapConfig {
        fold_policy: FoldPolicy::HighestNote,
        ..PressureMapConfig::default()
    })?;
    let high_out = high_mapper.fold_batch(&base_events)?;
    assert_eq!(high_out[1].pressure, 96);

    let mut recent_mapper = BidirectionalPressureMapper::new(PressureMapConfig {
        fold_policy: FoldPolicy::MostRecent,
        ..PressureMapConfig::default()
    })?;
    let recent_out = recent_mapper.fold_batch(&base_events)?;
    assert_eq!(recent_out[1].pressure, 96);

    Ok(())
}

#[test]
fn expand_policies_and_empty_channel_guard() -> Result<(), PressureMapError> {
    let mut mapper = BidirectionalPressureMapper::new(PressureMapConfig {
        expand_policy: ExpandPolicy::BroadcastAll,
        ..PressureMapConfig::default()
    })?;
    assert!(matches!(
        mapper.expand_channel_event(ChannelPressureEvent {
            tick: 0,
            channel: 1,
            pressure: 80,
        }),
        Err(PressureMapError::EmptyActiveSet)
    ));

    mapper.note_on(1, 60, 100, 0)?;
    mapper.note_on(1, 67, 80, 0)?;
    let expanded = mapper.expand_channel_event(ChannelPressureEvent {
        tick: 10,
        channel: 1,
        pressure: 90,
    })?;
    assert_eq!(expanded.len(), 2);
    assert_eq!(expanded[0].pressure, 90);
    assert_eq!(expanded[1].pressure, 90);

    let released = mapper.note_off(1, 60, 20)?;
    assert!(released.is_some());
    let released_last = mapper.note_off(1, 67, 30)?;
    assert_eq!(
        released_last,
        Some(ChannelPressureEvent {
            tick: 30,
            channel: 1,
            pressure: 0,
        })
    );
    assert!(mapper.active_notes(1).is_empty());
    Ok(())
}

#[test]
fn deadband_and_slew_rate_suppress_jitter() -> Result<(), PressureMapError> {
    let mut mapper = BidirectionalPressureMapper::new(PressureMapConfig {
        deadband: 0.1,
        max_step_per_tick: Some(0.05),
        ..PressureMapConfig::default()
    })?;
    let first = mapper.fold_poly_event(PolyAftertouchEvent {
        tick: 0,
        channel: 0,
        note: 60,
        pressure: 64,
    })?;
    assert!(first.is_some());

    let tiny_jitter = mapper.fold_poly_event(PolyAftertouchEvent {
        tick: 1,
        channel: 0,
        note: 60,
        pressure: 66,
    })?;
    assert!(tiny_jitter.is_none());

    let large_jump = mapper.fold_poly_event(PolyAftertouchEvent {
        tick: 3,
        channel: 0,
        note: 60,
        pressure: 127,
    })?;
    if let Some(ev) = large_jump {
        assert!(ev.pressure < 100);
    } else {
        return Err(PressureMapError::EmptyActiveSet);
    }
    Ok(())
}

#[test]
fn single_note_roundtrip_error_is_bounded() -> Result<(), PressureMapError> {
    let events: Vec<PolyAftertouchEvent> = (0..=127_u8)
        .step_by(8)
        .enumerate()
        .map(|(i, p)| PolyAftertouchEvent {
            tick: (i as u64) * 10,
            channel: 2,
            note: 60,
            pressure: p,
        })
        .collect();
    let report = measure_roundtrip_error(&events, PressureMapConfig::default())?;
    assert!(report.samples_evaluated > 0);
    assert!(report.max_abs_error <= 1e-6);
    assert!(report.mean_abs_error <= 1e-6);
    Ok(())
}
