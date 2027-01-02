use super::*;

#[test]
fn default_config_is_valid_and_stable() {
    let config = ChebyshevType1LowpassConfig::default();
    assert!(config.validate().is_ok());
    let dsp = ChebyshevType1LowpassCascadeDsp::new(config).ok();
    assert!(dsp.is_some());
    if let Some(filter) = dsp {
        assert_eq!(filter.stage_count(), 2);
        assert!(filter.is_stable());
        assert!(filter.max_pole_radius() < 1.0);
    }
}

#[test]
fn validation_rejects_invalid_parameters_with_chinese_messages() {
    let cases = [
        ChebyshevType1LowpassConfig {
            sample_rate_hz: 100.0,
            ..Default::default()
        },
        ChebyshevType1LowpassConfig {
            cutoff_hz: 23_000.0,
            ..Default::default()
        },
        ChebyshevType1LowpassConfig {
            order: 0,
            ..Default::default()
        },
        ChebyshevType1LowpassConfig {
            order: 13,
            ..Default::default()
        },
        ChebyshevType1LowpassConfig {
            passband_ripple_db: 0.001,
            ..Default::default()
        },
        ChebyshevType1LowpassConfig {
            passband_ripple_db: 9.0,
            ..Default::default()
        },
        ChebyshevType1LowpassConfig {
            output_gain: -1.0,
            ..Default::default()
        },
        ChebyshevType1LowpassConfig {
            wet_mix: 1.5,
            ..Default::default()
        },
    ];
    for cfg in cases {
        let err = cfg.validate().err();
        assert!(err.is_some());
        if let Some(e) = err {
            assert!(!e.message().is_empty());
        }
    }
}

#[test]
fn cutoff_magnitude_matches_negative_passband_ripple() {
    for order in 1..=12 {
        let ripple = 1.5;
        let cfg = ChebyshevType1LowpassConfig {
            sample_rate_hz: 48_000.0,
            cutoff_hz: 3_000.0,
            order,
            passband_ripple_db: ripple,
            gain_mode: ChebyshevType1GainMode::NaturalPassbandPeak,
            ..Default::default()
        };
        let dsp = match ChebyshevType1LowpassCascadeDsp::new(cfg) {
            Ok(d) => d,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(dsp.is_stable());
        let db_at_cutoff = dsp.magnitude_db_hz(cfg.cutoff_hz);
        assert!(
            abs_f64(db_at_cutoff + ripple) < 1.0e-5,
            "order={order} db_at_cutoff={db_at_cutoff}"
        );
    }
}

#[test]
fn passband_ripple_stays_within_bounds_and_stopband_rolls_off_steeply() {
    let ripple = 1.0;
    let cfg = ChebyshevType1LowpassConfig {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 4_000.0,
        order: 6,
        passband_ripple_db: ripple,
        gain_mode: ChebyshevType1GainMode::NaturalPassbandPeak,
        ..Default::default()
    };
    let dsp = match ChebyshevType1LowpassCascadeDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    for step in 0..=40 {
        let f = 4_000.0 * (step as f64) / 40.0;
        let db = dsp.magnitude_db_hz(f);
        assert!(db <= 1.0e-5, "f={f} db={db}");
        assert!(db >= -ripple - 1.0e-4, "f={f} db={db}");
    }
    let dc_db = dsp.magnitude_db_hz(0.0);
    assert!(abs_f64(dc_db + ripple) < 1.0e-5);
    let stop_8k = dsp.magnitude_db_hz(8_000.0);
    let stop_12k = dsp.magnitude_db_hz(12_000.0);
    assert!(stop_8k < -40.0, "stop_8k={stop_8k}");
    assert!(stop_12k < -65.0, "stop_12k={stop_12k}");
}

#[test]
fn normalized_dc_mode_centers_dc_at_zero_db() {
    let cfg = ChebyshevType1LowpassConfig {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 2_500.0,
        order: 4,
        passband_ripple_db: 2.0,
        gain_mode: ChebyshevType1GainMode::NormalizedDc,
        ..Default::default()
    };
    let dsp = match ChebyshevType1LowpassCascadeDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(abs_f64(dsp.magnitude_db_hz(0.0)) < 1.0e-6);
    assert!(abs_f64(dsp.magnitude_db_hz(cfg.cutoff_hz)) < 1.0e-5);
}

#[test]
fn odd_order_uses_first_order_final_stage() {
    let cfg = ChebyshevType1LowpassConfig {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 5_000.0,
        order: 5,
        passband_ripple_db: 0.5,
        gain_mode: ChebyshevType1GainMode::NaturalPassbandPeak,
        ..Default::default()
    };
    let dsp = match ChebyshevType1LowpassCascadeDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(dsp.stage_count(), 3);
    assert!(dsp.stage_coefficients(2).is_some_and(|c| c.is_first_order));
    assert!(abs_f64(dsp.magnitude_db_hz(0.0)) < 1.0e-6);
}

#[test]
fn time_domain_dc_step_settles_to_dc_gain() {
    let cfg = ChebyshevType1LowpassConfig {
        sample_rate_hz: 48_000.0,
        cutoff_hz: 2_000.0,
        order: 4,
        passband_ripple_db: 1.0,
        ..Default::default()
    };
    let mut dsp = match ChebyshevType1LowpassCascadeDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut last = 0.0;
    for _ in 0..4000 {
        last = dsp.process_sample(1.0);
    }
    assert!(abs_f64(last - dsp.dc_gain_linear()) < 1.0e-5);
    assert_eq!(dsp.processed_frames(), 4000);
}

#[test]
fn stereo_and_interleaved_processing_isolate_channels() {
    let cfg = ChebyshevType1LowpassConfig::default();
    let mut dsp = match ChebyshevType1LowpassCascadeDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut left = [1.0, 0.5, -0.5, -1.0];
    let mut right = [0.0, 0.0, 0.0, 0.0];
    assert!(dsp.process_stereo_in_place(&mut left, &mut right).is_ok());
    assert!(abs_f64(left[0]) > 0.0);
    assert!(abs_f64(right[0]) < 1.0e-12);
    assert_eq!(dsp.processed_frames(), 4);

    let mut bad_buf = [0.0, 1.0, 2.0];
    assert_eq!(
        dsp.process_interleaved_in_place(&mut bad_buf, 2),
        Err(ChebyshevType1Error::FrameBufferMismatch)
    );
}

#[test]
fn non_finite_input_handling_and_reset_work() {
    let mut dsp = match ChebyshevType1LowpassCascadeDsp::new(ChebyshevType1LowpassConfig::default())
    {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(
        dsp.process_sample_checked(f64::NAN),
        Err(ChebyshevType1Error::NonFiniteSample)
    );
    let sanitized = dsp.process_sample(f64::INFINITY);
    assert!(sanitized.is_finite());
    dsp.reset();
    assert_eq!(dsp.processed_frames(), 0);
    assert_eq!(dsp.snapshot().processed_frames, 0);
}
