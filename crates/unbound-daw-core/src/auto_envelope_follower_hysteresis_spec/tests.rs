use super::{
    AutomationPoint, ChannelLinkMode, DetectorConfig, EnvelopeFollowerProcessor,
    EnvelopeHysteresisError, FollowerSpec, HybridDetector, HysteresisConfig, HysteresisGate,
    HysteresisState, OutputCurveConfig, SmoothingCoefficients, apply_slew_limit, decimate_points,
    link_channels, smooth_and_decimate, time_constant_to_coeff,
};

fn base_spec(sample_rate_hz: f64) -> FollowerSpec {
    FollowerSpec {
        detector: DetectorConfig {
            peak_weight: 0.5,
            rms_window_ms: 10.0,
            sample_rate_hz,
        },
        hysteresis: HysteresisConfig {
            open_threshold: 0.6,
            close_threshold: 0.3,
            hold_ms: 2.0,
            sample_rate_hz,
        },
        attack_ms: 5.0,
        release_ms: 50.0,
        output: OutputCurveConfig {
            decimation_epsilon: 0.01,
            max_slew_per_second: 100.0,
            sample_rate_hz,
        },
        link_mode: ChannelLinkMode::MaxPeak,
        channel_count: 2,
    }
}

#[test]
fn coeff_conversion_handles_zero_and_monotonic_times() {
    let sr = 48_000.0;
    assert_eq!(time_constant_to_coeff(0.0, sr), Ok(0.0));
    let fast = time_constant_to_coeff(5.0, sr);
    let slow = time_constant_to_coeff(50.0, sr);
    assert!(fast.is_ok());
    assert!(slow.is_ok());
    if let (Ok(f), Ok(s)) = (fast, slow) {
        assert!(f > 0.0 && f < 1.0);
        assert!(s > f && s < 1.0);
    }
    let coeffs = SmoothingCoefficients::from_ms(5.0, 50.0, sr);
    assert!(coeffs.is_ok());
    if let Ok(c) = coeffs {
        assert!((c.sample_rate_hz - sr).abs() < 1e-9);
        let rising = c.step(0.0, 1.0);
        let falling = c.step(1.0, 0.0);
        assert!(rising > 0.0 && rising < 1.0);
        assert!(falling > 0.0 && falling < 1.0);
        assert!(rising > (1.0 - falling));
    }
}

#[test]
fn coeff_conversion_rejects_invalid_inputs_with_chinese_messages() {
    let err_sr = time_constant_to_coeff(10.0, 0.0);
    assert!(matches!(
        err_sr,
        Err(EnvelopeHysteresisError::InvalidSampleRate { .. })
    ));
    if let Err(e) = err_sr {
        assert!(e.to_string().contains("采样率"));
    }
    let err_t = time_constant_to_coeff(-1.0, 48_000.0);
    assert!(matches!(
        err_t,
        Err(EnvelopeHysteresisError::InvalidTimeMs { .. })
    ));
    if let Err(e) = err_t {
        assert!(e.to_string().contains("时间"));
    }
    let err_atk = SmoothingCoefficients::from_ms(f64::NAN, 10.0, 48_000.0);
    assert!(err_atk.is_err());
    let err_rel = SmoothingCoefficients::from_ms(10.0, -5.0, 48_000.0);
    assert!(err_rel.is_err());
}

#[test]
fn hybrid_detector_validates_and_tracks_peak_rms() {
    let bad_mix = DetectorConfig {
        peak_weight: 1.2,
        rms_window_ms: 10.0,
        sample_rate_hz: 1_000.0,
    };
    assert!(matches!(
        bad_mix.validate(),
        Err(EnvelopeHysteresisError::InvalidDetectorMix { .. })
    ));
    let bad_win = DetectorConfig {
        peak_weight: 0.5,
        rms_window_ms: 0.0,
        sample_rate_hz: 1_000.0,
    };
    assert!(matches!(
        bad_win.validate(),
        Err(EnvelopeHysteresisError::InvalidRmsWindow { .. })
    ));
    let peak_only = HybridDetector::new(DetectorConfig {
        peak_weight: 1.0,
        rms_window_ms: 5.0,
        sample_rate_hz: 1_000.0,
    });
    assert!(peak_only.is_ok());
    if let Ok(mut det) = peak_only {
        assert_eq!(det.process_sample(-0.75), Ok(0.75));
        assert!(matches!(
            det.process_sample(f64::INFINITY),
            Err(EnvelopeHysteresisError::NonFiniteSample { .. })
        ));
        det.reset();
        assert_eq!(det.process_sample(0.0), Ok(0.0));
    }
}

#[test]
fn channel_link_modes_compute_linked_levels() {
    assert_eq!(
        link_channels(&[-0.4, 0.8], ChannelLinkMode::Independent),
        Ok(0.4)
    );
    assert_eq!(
        link_channels(&[-0.9, 0.3], ChannelLinkMode::MaxPeak),
        Ok(0.9)
    );
    let mean_res = link_channels(&[0.6, 0.8], ChannelLinkMode::MeanEnergy);
    assert!(mean_res.is_ok());
    if let Ok(v) = mean_res {
        let target = ((0.36_f64 + 0.64_f64) * 0.5).sqrt();
        assert!((v - target).abs() < 1e-12);
    }
    let ms_res = link_channels(
        &[1.0, -1.0],
        ChannelLinkMode::MidSideWeighted { mid_weight: 0.25 },
    );
    assert!(ms_res.is_ok());
    if let Ok(v) = ms_res {
        assert!((v - 0.75).abs() < 1e-12);
    }
    assert!(matches!(
        link_channels(&[], ChannelLinkMode::MaxPeak),
        Err(EnvelopeHysteresisError::InvalidChannelCount { count: 0 })
    ));
    assert!(matches!(
        link_channels(
            &[0.1],
            ChannelLinkMode::MidSideWeighted { mid_weight: -0.2 }
        ),
        Err(EnvelopeHysteresisError::InvalidMidWeight { .. })
    ));
}

#[test]
fn hysteresis_state_machine_debounces_with_hold_time() {
    let cfg = HysteresisConfig {
        open_threshold: 0.7,
        close_threshold: 0.3,
        hold_ms: 3.0,
        sample_rate_hz: 1_000.0,
    };
    let gate_res = HysteresisGate::new(cfg);
    assert!(gate_res.is_ok());
    if let Ok(mut gate) = gate_res {
        assert_eq!(gate.state(), HysteresisState::Closed);
        assert!(!gate.is_active());
        assert_eq!(gate.step(0.5), Ok(HysteresisState::Closed));
        assert_eq!(gate.step(0.75), Ok(HysteresisState::Open));
        assert!(gate.is_active());
        assert_eq!(gate.step(0.4), Ok(HysteresisState::Open));
        assert_eq!(
            gate.step(0.2),
            Ok(HysteresisState::Holding {
                remaining_samples: 3
            })
        );
        assert_eq!(
            gate.step(0.2),
            Ok(HysteresisState::Holding {
                remaining_samples: 2
            })
        );
        assert_eq!(gate.step(0.8), Ok(HysteresisState::Open));
        assert_eq!(
            gate.step(0.1),
            Ok(HysteresisState::Holding {
                remaining_samples: 3
            })
        );
        assert_eq!(
            gate.step(0.1),
            Ok(HysteresisState::Holding {
                remaining_samples: 2
            })
        );
        assert_eq!(
            gate.step(0.1),
            Ok(HysteresisState::Holding {
                remaining_samples: 1
            })
        );
        assert_eq!(gate.step(0.1), Ok(HysteresisState::Closed));
        assert!(!gate.is_active());
        gate.reset();
        assert_eq!(gate.state(), HysteresisState::Closed);
    }

    let bad_order = HysteresisConfig {
        open_threshold: 0.3,
        close_threshold: 0.3,
        hold_ms: 1.0,
        sample_rate_hz: 1_000.0,
    };
    assert!(matches!(
        bad_order.validate(),
        Err(EnvelopeHysteresisError::InvalidThresholdOrder { .. })
    ));
}

#[test]
fn slew_limit_and_decimation_preserve_shape() {
    let limited = apply_slew_limit(0.0, 1.0, 10, 50.0, 1_000.0);
    assert_eq!(limited, Ok(0.5));
    let falling = apply_slew_limit(1.0, 0.0, 10, 50.0, 1_000.0);
    assert_eq!(falling, Ok(0.5));

    let points = vec![
        AutomationPoint {
            sample_index: 0,
            value: 0.0,
        },
        AutomationPoint {
            sample_index: 5,
            value: 0.5,
        },
        AutomationPoint {
            sample_index: 10,
            value: 1.0,
        },
        AutomationPoint {
            sample_index: 15,
            value: 0.2,
        },
        AutomationPoint {
            sample_index: 20,
            value: 0.0,
        },
    ];
    let decimated = decimate_points(&points, 0.01);
    assert!(decimated.is_ok());
    if let Ok(out) = decimated {
        assert_eq!(out.len(), 4);
        assert_eq!(out[0].sample_index, 0);
        assert_eq!(out[1].sample_index, 10);
        assert_eq!(out[2].sample_index, 15);
        assert_eq!(out[3].sample_index, 20);
    }

    let non_mono = vec![
        AutomationPoint {
            sample_index: 10,
            value: 0.0,
        },
        AutomationPoint {
            sample_index: 5,
            value: 0.5,
        },
    ];
    assert!(matches!(
        decimate_points(&non_mono, 0.01),
        Err(EnvelopeHysteresisError::NonMonotonicTime { .. })
    ));

    let curve_cfg = OutputCurveConfig {
        decimation_epsilon: 0.005,
        max_slew_per_second: 100.0,
        sample_rate_hz: 1_000.0,
    };
    let processed = smooth_and_decimate(&points, &curve_cfg);
    assert!(processed.is_ok());
    if let Ok(out) = processed {
        assert!(out.len() >= 2);
        assert!(out[0].value == 0.0);
    }
}

#[test]
fn deterministic_processor_step_and_block_run() {
    let spec = base_spec(1_000.0);
    let proc_a = EnvelopeFollowerProcessor::new(spec);
    let proc_b = EnvelopeFollowerProcessor::new(spec);
    assert!(proc_a.is_ok());
    assert!(proc_b.is_ok());
    if let (Ok(mut a), Ok(mut b)) = (proc_a, proc_b) {
        let frames: Vec<[f64; 2]> = vec![
            [0.0, 0.0],
            [0.9, -0.2],
            [0.9, 0.8],
            [0.9, 0.9],
            [0.1, 0.1],
            [0.0, 0.0],
        ];
        let refs: Vec<&[f64]> = frames.iter().map(|f| f.as_slice()).collect();
        let out_a = a.process_block(&refs);
        let out_b = b.process_block(&refs);
        assert_eq!(out_a, out_b);
        if let Ok(curve) = out_a {
            assert!(!curve.is_empty());
            assert_eq!(curve[0].sample_index, 0);
        }
        assert!(matches!(
            a.process_frame(&[0.5]),
            Err(EnvelopeHysteresisError::ChannelCountMismatch {
                configured: 2,
                actual: 1
            })
        ));
        a.reset();
        let step = a.process_frame(&[0.0, 0.0]);
        assert!(step.is_ok());
        if let Ok(s) = step {
            assert_eq!(s.sample_index, 0);
            assert_eq!(s.gate_state, HysteresisState::Closed);
        }
    }
}

#[test]
fn independent_mode_and_error_formatting_coverage() {
    let mut spec = base_spec(1_000.0);
    spec.link_mode = ChannelLinkMode::Independent;
    let proc_res = EnvelopeFollowerProcessor::new(spec);
    assert!(proc_res.is_ok());
    if let Ok(mut p) = proc_res {
        let step = p.process_frame(&[0.8, 0.2]);
        assert!(step.is_ok());
        if let Ok(s) = step {
            assert!(s.detected_level > 0.0);
        }
    }
    let errs = [
        EnvelopeHysteresisError::InvalidSampleRate { value: -1.0 },
        EnvelopeHysteresisError::InvalidTimeMs {
            label: "起音",
            value: -1.0,
        },
        EnvelopeHysteresisError::InvalidThresholdRange {
            label: "开启",
            value: 1.5,
        },
        EnvelopeHysteresisError::InvalidThresholdOrder {
            open: 0.2,
            close: 0.5,
        },
        EnvelopeHysteresisError::InvalidDetectorMix { value: 2.0 },
        EnvelopeHysteresisError::InvalidRmsWindow { value: 0.0 },
        EnvelopeHysteresisError::InvalidMidWeight { value: 1.5 },
        EnvelopeHysteresisError::InvalidDecimationEpsilon { value: -0.1 },
        EnvelopeHysteresisError::InvalidMaxSlewPerSecond { value: 0.0 },
        EnvelopeHysteresisError::InvalidChannelCount { count: 0 },
        EnvelopeHysteresisError::ChannelCountMismatch {
            configured: 2,
            actual: 1,
        },
        EnvelopeHysteresisError::NonFiniteSample { value: f64::NAN },
        EnvelopeHysteresisError::NonMonotonicTime {
            prev_sample: 10,
            next_sample: 2,
        },
    ];
    for e in errs {
        let msg = e.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}
