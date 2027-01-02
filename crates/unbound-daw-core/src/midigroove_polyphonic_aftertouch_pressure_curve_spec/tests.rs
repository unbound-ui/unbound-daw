use super::{
    ChannelPressureFallbackMode, DeadzoneConfig, HysteresisConfig, PolyAftertouchInput,
    PolyAftertouchProcessor, PolyAftertouchSpec, PressureCurveKind, PressureCurveSpecError,
    SuppressionReason, ThrottleConfig,
};

#[test]
fn deadzone_clamps_and_rescales_linear_range() {
    let spec = PolyAftertouchSpec {
        deadzone: DeadzoneConfig {
            low_threshold: 10,
            high_ceiling: 110,
            clamp_to_zero: true,
            rescale_active_range: true,
        },
        curve: PressureCurveKind::Linear,
        ..PolyAftertouchSpec::default()
    };
    assert_eq!(spec.shape_pressure(0), Ok(0));
    assert_eq!(spec.shape_pressure(10), Ok(0));
    assert_eq!(spec.shape_pressure(60), Ok(64));
    assert_eq!(spec.shape_pressure(110), Ok(127));
    assert_eq!(spec.shape_pressure(127), Ok(127));
}

#[test]
fn curve_kinds_produce_expected_shaping_order() {
    let linear = PolyAftertouchSpec {
        curve: PressureCurveKind::Linear,
        ..PolyAftertouchSpec::default()
    };
    let power_hard = PolyAftertouchSpec {
        curve: PressureCurveKind::Power { gamma: 2.0 },
        ..PolyAftertouchSpec::default()
    };
    let log_soft = PolyAftertouchSpec {
        curve: PressureCurveKind::LogarithmicSoft { curvature: 4.0 },
        ..PolyAftertouchSpec::default()
    };
    let s_curve = PolyAftertouchSpec {
        curve: PressureCurveKind::SCurve { steepness: 1.0 },
        ..PolyAftertouchSpec::default()
    };
    let stepped = PolyAftertouchSpec {
        curve: PressureCurveKind::Stepped { steps: 5 },
        ..PolyAftertouchSpec::default()
    };

    let l = linear.shape_pressure(40).ok().unwrap_or(0);
    let h = power_hard.shape_pressure(40).ok().unwrap_or(0);
    let s = log_soft.shape_pressure(40).ok().unwrap_or(0);
    let sc = s_curve.shape_pressure(40).ok().unwrap_or(0);
    let st = stepped.shape_pressure(40).ok().unwrap_or(0);

    assert!(h < l);
    assert!(s > l);
    assert!(sc < l);
    assert!(st == 32 || st == 64);
}

#[test]
fn hysteresis_and_debounce_filter_jitter_and_bypass_full_scale() {
    let spec = PolyAftertouchSpec {
        hysteresis: HysteresisConfig {
            delta_threshold: 5,
            debounce_ms: 20,
            bypass_on_zero_release: true,
            bypass_on_full_scale: true,
        },
        ..PolyAftertouchSpec::default()
    };
    let mut proc = match PolyAftertouchProcessor::new(spec) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    let first = proc.process_event(PolyAftertouchInput {
        timestamp_ms: 100,
        channel: 0,
        note: 60,
        raw_pressure: 50,
    });
    assert!(matches!(first, Ok(out) if out.poly_event.is_some()));

    let unchanged = proc.process_event(PolyAftertouchInput {
        timestamp_ms: 110,
        channel: 0,
        note: 60,
        raw_pressure: 50,
    });
    assert!(matches!(
        unchanged,
        Ok(out) if out.suppression_reason == Some(SuppressionReason::UnchangedShapedValue)
    ));

    let debounced = proc.process_event(PolyAftertouchInput {
        timestamp_ms: 115,
        channel: 0,
        note: 60,
        raw_pressure: 70,
    });
    assert!(matches!(
        debounced,
        Ok(out) if out.suppression_reason == Some(SuppressionReason::DebounceWindow)
    ));

    let bypass_peak = proc.process_event(PolyAftertouchInput {
        timestamp_ms: 118,
        channel: 0,
        note: 60,
        raw_pressure: 127,
    });
    assert!(matches!(
        bypass_peak,
        Ok(out) if out.poly_event.map(|e| e.shaped_pressure) == Some(127)
    ));

    let small_delta = proc.process_event(PolyAftertouchInput {
        timestamp_ms: 145,
        channel: 0,
        note: 60,
        raw_pressure: 124,
    });
    assert!(matches!(
        small_delta,
        Ok(out) if out.suppression_reason == Some(SuppressionReason::HysteresisDelta)
    ));
}

#[test]
fn fallback_modes_aggregate_poly_to_channel_pressure() {
    let modes = [
        (ChannelPressureFallbackMode::Max, 90, Some(64)),
        (ChannelPressureFallbackMode::Latest, 40, Some(67)),
        (ChannelPressureFallbackMode::HighestNote, 40, Some(67)),
        (ChannelPressureFallbackMode::Average, 63, Some(67)),
    ];

    for (mode, expected_pressure, expected_note) in modes {
        let spec = PolyAftertouchSpec {
            fallback_mode: mode,
            hysteresis: HysteresisConfig {
                delta_threshold: 1,
                debounce_ms: 0,
                bypass_on_zero_release: true,
                bypass_on_full_scale: true,
            },
            ..PolyAftertouchSpec::default()
        };
        let mut proc = match PolyAftertouchProcessor::new(spec) {
            Ok(p) => p,
            Err(err) => {
                assert!(false, "初始化失败：{}", err);
                return;
            }
        };
        let _ = proc.process_event(PolyAftertouchInput {
            timestamp_ms: 0,
            channel: 0,
            note: 60,
            raw_pressure: 60,
        });
        let _ = proc.process_event(PolyAftertouchInput {
            timestamp_ms: 10,
            channel: 0,
            note: 64,
            raw_pressure: 90,
        });
        let _ = proc.process_event(PolyAftertouchInput {
            timestamp_ms: 20,
            channel: 0,
            note: 67,
            raw_pressure: 40,
        });
        assert_eq!(
            proc.aggregate_channel_pressure(),
            (expected_pressure, expected_note)
        );
    }
}

#[test]
fn throttle_and_release_statistics_are_accurate() {
    let spec = PolyAftertouchSpec {
        hysteresis: HysteresisConfig {
            delta_threshold: 1,
            debounce_ms: 0,
            bypass_on_zero_release: true,
            bypass_on_full_scale: true,
        },
        throttle: ThrottleConfig {
            min_interval_ms: 50,
            emit_immediately_on_zero: true,
            emit_immediately_on_peak: true,
            max_events_per_second: 0,
        },
        ..PolyAftertouchSpec::default()
    };
    let mut proc = match PolyAftertouchProcessor::new(spec) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };

    let _ = proc.process_event(PolyAftertouchInput {
        timestamp_ms: 100,
        channel: 1,
        note: 60,
        raw_pressure: 80,
    });
    let e1 = proc.process_event(PolyAftertouchInput {
        timestamp_ms: 100,
        channel: 0,
        note: 60,
        raw_pressure: 40,
    });
    assert!(matches!(e1, Ok(out) if out.channel_pressure_event.is_some()));

    let e2 = proc.process_event(PolyAftertouchInput {
        timestamp_ms: 120,
        channel: 0,
        note: 60,
        raw_pressure: 80,
    });
    assert!(matches!(
        e2,
        Ok(out) if out.channel_pressure_event.is_none()
            && out.suppression_reason == Some(SuppressionReason::ThrottleWindow)
    ));

    let e3 = proc.process_event(PolyAftertouchInput {
        timestamp_ms: 160,
        channel: 0,
        note: 60,
        raw_pressure: 95,
    });
    assert!(matches!(
        e3,
        Ok(out) if out.channel_pressure_event.map(|c| c.pressure) == Some(95)
    ));

    let rel = proc.release_note(170, 0, 60);
    assert!(matches!(
        rel,
        Ok(out) if out.channel_pressure_event.map(|c| c.pressure) == Some(0)
            && out.active_note_count == 0
    ));

    let stats = proc.stats();
    assert_eq!(stats.total_received, 5);
    assert_eq!(stats.wrong_channel_ignored, 1);
    assert_eq!(stats.throttle_suppressed, 1);
    assert_eq!(stats.channel_pressure_events_emitted, 3);
    assert_eq!(stats.poly_events_emitted, 4);
    assert_eq!(stats.peak_raw_pressure, 95);
    assert_eq!(stats.peak_channel_pressure, 95);
    assert!(stats.suppression_ratio() > 0.0);
    assert!(stats.channel_reduction_ratio() > 0.0);
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let invalid_channel = PolyAftertouchSpec {
        channel: 16,
        ..PolyAftertouchSpec::default()
    };
    assert_eq!(
        invalid_channel.validate(),
        Err(PressureCurveSpecError::InvalidChannel { channel: 16 })
    );
    assert!(
        PressureCurveSpecError::InvalidChannel { channel: 16 }
            .to_string()
            .contains("通道编号")
    );

    let invalid_deadzone = DeadzoneConfig {
        low_threshold: 80,
        high_ceiling: 20,
        clamp_to_zero: true,
        rescale_active_range: true,
    };
    assert!(matches!(
        invalid_deadzone.validate(),
        Err(PressureCurveSpecError::InvalidDeadzoneRange { low: 80, high: 20 })
    ));

    let invalid_gamma = PressureCurveKind::Power { gamma: f64::NAN };
    assert!(matches!(
        invalid_gamma.validate(),
        Err(PressureCurveSpecError::InvalidCurveGamma { .. })
    ));

    let mut proc = match PolyAftertouchProcessor::new(PolyAftertouchSpec::default()) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };
    let _ = proc.process_event(PolyAftertouchInput {
        timestamp_ms: 50,
        channel: 0,
        note: 60,
        raw_pressure: 40,
    });
    let reg = proc.process_event(PolyAftertouchInput {
        timestamp_ms: 40,
        channel: 0,
        note: 60,
        raw_pressure: 50,
    });
    assert_eq!(
        reg,
        Err(PressureCurveSpecError::InvalidTimestampRegression {
            previous_ms: 50,
            current_ms: 40
        })
    );
    let table = proc.evaluate_curve_table();
    assert!(matches!(table, Ok(t) if t[0] == 0 && t[127] == 127));
}
