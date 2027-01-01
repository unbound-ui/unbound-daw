use super::*;

#[test]
fn linear_curve_maps_endpoints_and_midpoint() {
    let cfg = CurveConfig::default();
    assert_eq!(cfg.map_u7(0), Ok(0));
    assert_eq!(cfg.map_u7(64), Ok(64));
    assert_eq!(cfg.map_u7(127), Ok(127));
}

#[test]
fn exponential_and_logarithmic_curves_behave_monotonically() {
    let exp_cfg = CurveConfig {
        curve: AftertouchCurve::Exponential { exponent: 2.0 },
        ..CurveConfig::default()
    };
    let log_cfg = CurveConfig {
        curve: AftertouchCurve::Logarithmic { base: 10.0 },
        ..CurveConfig::default()
    };
    let exp_mid = exp_cfg.map_normalized(0.5);
    let log_mid = log_cfg.map_normalized(0.5);
    assert!(matches!(exp_mid, Ok(v) if (v - 0.25).abs() < 1e-9));
    assert!(matches!(log_mid, Ok(v) if v > 0.7 && v < 0.8));
}

#[test]
fn s_curve_and_power_curve_preserve_boundaries() {
    let s_cfg = CurveConfig {
        curve: AftertouchCurve::SCurve { steepness: 8.0 },
        ..CurveConfig::default()
    };
    assert!(matches!(s_cfg.map_normalized(0.0), Ok(v) if v.abs() < 1e-9));
    assert!(matches!(s_cfg.map_normalized(0.5), Ok(v) if (v - 0.5).abs() < 1e-9));
    assert!(matches!(s_cfg.map_normalized(1.0), Ok(v) if (v - 1.0).abs() < 1e-9));

    let p_cfg = CurveConfig {
        curve: AftertouchCurve::Power { gamma: 0.5 },
        ..CurveConfig::default()
    };
    assert!(matches!(p_cfg.map_normalized(0.25), Ok(v) if (v - 0.5).abs() < 1e-9));
}

#[test]
fn threshold_gate_and_piecewise_linear_interpolation() {
    let gate_cfg = CurveConfig {
        curve: AftertouchCurve::ThresholdGate { threshold: 0.5 },
        ..CurveConfig::default()
    };
    assert!(matches!(gate_cfg.map_normalized(0.49), Ok(v) if v == 0.0));
    assert!(matches!(gate_cfg.map_normalized(0.75), Ok(v) if (v - 0.5).abs() < 1e-9));

    let piecewise_cfg = CurveConfig {
        curve: AftertouchCurve::PiecewiseLinear {
            points: vec![
                CurvePoint::new(0.0, 0.0),
                CurvePoint::new(0.5, 0.2),
                CurvePoint::new(1.0, 1.0),
            ],
        },
        ..CurveConfig::default()
    };
    assert!(matches!(piecewise_cfg.map_normalized(0.25), Ok(v) if (v - 0.1).abs() < 1e-9));
    assert!(matches!(piecewise_cfg.map_normalized(0.75), Ok(v) if (v - 0.6).abs() < 1e-9));
}

#[test]
fn deadzone_ceiling_invert_and_output_bounds_apply() {
    let cfg = CurveConfig {
        curve: AftertouchCurve::Linear,
        deadzone: 0.2,
        ceiling: 0.8,
        invert: true,
        output_min: 0.1,
        output_max: 0.9,
    };
    assert!(matches!(cfg.map_normalized(0.1), Ok(v) if (v - 0.9).abs() < 1e-9));
    assert!(matches!(cfg.map_normalized(0.5), Ok(v) if (v - 0.5).abs() < 1e-9));
    assert!(matches!(cfg.map_normalized(0.9), Ok(v) if (v - 0.1).abs() < 1e-9));
}

#[test]
fn status_bytes_roundtrip_and_validation() {
    let event = PolyAftertouchEvent::new(3, 60, 95);
    assert!(event.is_ok());
    if let Ok(ev) = event {
        let bytes = ev.to_status_bytes();
        assert_eq!(bytes, Ok([0xA3, 60, 95]));
        if let Ok(raw) = bytes {
            assert_eq!(PolyAftertouchEvent::from_status_bytes(raw), Ok(ev));
        }
    }
    assert_eq!(
        PolyAftertouchEvent::from_status_bytes([0x90, 60, 95]),
        Err(CurveError::InvalidStatusByte(0x90))
    );
    assert_eq!(
        PolyAftertouchEvent::from_status_bytes([0xA0, 128, 10]),
        Err(CurveError::InvalidDataByte(128))
    );
    assert_eq!(
        PolyAftertouchEvent::new(16, 60, 10),
        Err(CurveError::InvalidChannel(16))
    );
}

#[test]
fn smoothing_attack_release_and_slew_limit() {
    let smoothing = SmoothingConfig {
        attack_alpha: 0.5,
        release_alpha: 0.25,
        hysteresis_band: 0.0,
        max_slew_per_step: Some(0.2),
    };
    let proc_res = PolyAftertouchProcessor::new(CurveConfig::default(), smoothing);
    assert!(proc_res.is_ok());
    let Ok(mut proc_state) = proc_res else {
        return;
    };

    assert_eq!(proc_state.curve_config(), &CurveConfig::default());
    assert_eq!(proc_state.smoothing_config(), &smoothing);

    let s1 = proc_state.process_event(PolyAftertouchEvent {
        channel: 0,
        note: 60,
        pressure: 0,
    });
    assert!(matches!(s1, Ok(ref s) if s.emitted && s.output_u7 == 0));

    let s2 = proc_state.process_event(PolyAftertouchEvent {
        channel: 0,
        note: 60,
        pressure: 127,
    });
    assert!(matches!(s2, Ok(ref s) if (s.smoothed - 0.2).abs() < 1e-9));

    let s3 = proc_state.process_event(PolyAftertouchEvent {
        channel: 0,
        note: 60,
        pressure: 0,
    });
    assert!(matches!(s3, Ok(ref s) if (s.smoothed - 0.15).abs() < 1e-9));
    assert!(matches!(
        proc_state.note_state(0, 60),
        Ok(Some(st)) if st.update_count == 3
    ));
}

#[test]
fn hysteresis_suppresses_small_jitter_and_emits_large_delta() {
    let smoothing = SmoothingConfig {
        attack_alpha: 1.0,
        release_alpha: 1.0,
        hysteresis_band: 0.1,
        max_slew_per_step: None,
    };
    let Ok(mut proc_state) = PolyAftertouchProcessor::new(CurveConfig::default(), smoothing) else {
        return;
    };

    let first = proc_state.process_event(PolyAftertouchEvent {
        channel: 1,
        note: 64,
        pressure: 64,
    });
    assert!(matches!(first, Ok(ref s) if s.emitted && s.output_u7 == 64));

    let jitter = proc_state.process_event(PolyAftertouchEvent {
        channel: 1,
        note: 64,
        pressure: 68,
    });
    assert!(matches!(jitter, Ok(ref s) if !s.emitted && s.output_u7 == 64));

    let jump = proc_state.process_event(PolyAftertouchEvent {
        channel: 1,
        note: 64,
        pressure: 90,
    });
    assert!(matches!(jump, Ok(ref s) if s.emitted && s.output_u7 == 90));
}

#[test]
fn per_note_isolation_reset_and_deterministic_digest() {
    let Ok(mut a) =
        PolyAftertouchProcessor::new(CurveConfig::default(), SmoothingConfig::default())
    else {
        return;
    };
    let Ok(mut b) =
        PolyAftertouchProcessor::new(CurveConfig::default(), SmoothingConfig::default())
    else {
        return;
    };

    let batch_a = [
        PolyAftertouchEvent {
            channel: 0,
            note: 60,
            pressure: 50,
        },
        PolyAftertouchEvent {
            channel: 0,
            note: 64,
            pressure: 80,
        },
    ];
    let batch_b = [batch_a[1], batch_a[0]];
    assert!(a.process_batch(&batch_a).is_ok());
    assert!(b.process_batch(&batch_b).is_ok());
    assert_eq!(a.active_note_count(), 2);
    assert_eq!(a.snapshot_digest(), b.snapshot_digest());

    assert_eq!(a.reset_note(0, 60), Ok(true));
    assert_eq!(a.active_note_count(), 1);
    assert_eq!(a.reset_channel(0), Ok(1));
    assert_eq!(a.active_note_count(), 0);

    b.reset_all();
    assert_eq!(b.active_note_count(), 0);
}

#[test]
fn invalid_configs_return_simplified_chinese_errors() {
    let cases = vec![
        CurveError::InvalidChannel(16),
        CurveError::InvalidNote(200),
        CurveError::InvalidPressure(130),
        CurveError::InvalidWindowOrder {
            deadzone: 0.7,
            ceiling: 0.5,
        },
        CurveError::InvalidAlpha {
            field: "attack_alpha",
            value: 0.0,
        },
        CurveError::InvalidHysteresisBand(1.0),
        CurveError::InvalidSlewRate(0.0),
        CurveError::InsufficientCurvePoints(1),
        CurveError::NonMonotonicCurvePoints {
            index: 1,
            prev: 0.5,
            curr: 0.5,
        },
    ];
    for err in cases {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
