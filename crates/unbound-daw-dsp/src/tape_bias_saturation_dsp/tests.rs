use super::*;

fn sine_sample(phase: f64) -> f64 {
    let wrapped = phase - ((phase / TWO_PI) as i64 as f64) * TWO_PI;
    let t = if wrapped > 3.141_592_653_589_793 {
        wrapped - TWO_PI
    } else if wrapped < -3.141_592_653_589_793 {
        wrapped + TWO_PI
    } else {
        wrapped
    };
    let t2 = t * t;
    let t3 = t2 * t;
    let t5 = t3 * t2;
    let t7 = t5 * t2;
    let t9 = t7 * t2;
    t - t3 / 6.0 + t5 / 120.0 - t7 / 5_040.0 + t9 / 362_880.0
}

#[test]
fn config_validation_rejects_invalid_params_with_zh_messages() {
    let cases = [
        (
            TapeBiasConfig {
                sample_rate_hz: 4_000.0,
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidSampleRate,
        ),
        (
            TapeBiasConfig {
                input_drive_db: 30.0,
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidInputDriveDb,
        ),
        (
            TapeBiasConfig {
                bias_drive: 1.5,
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidBiasDrive,
        ),
        (
            TapeBiasConfig {
                asymmetry: -1.2,
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidAsymmetry,
        ),
        (
            TapeBiasConfig {
                even_harmonic: 1.1,
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidEvenHarmonic,
        ),
        (
            TapeBiasConfig {
                odd_harmonic: -0.1,
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidOddHarmonic,
        ),
        (
            TapeBiasConfig {
                hysteresis_depth: 2.0,
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidHysteresisDepth,
        ),
        (
            TapeBiasConfig {
                hf_rolloff_hz_override: Some(30_000.0),
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidRolloffHz,
        ),
        (
            TapeBiasConfig {
                mix: 1.2,
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidMix,
        ),
        (
            TapeBiasConfig {
                output_trim_db: -30.0,
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidOutputTrimDb,
        ),
        (
            TapeBiasConfig {
                smoothing_ms: -1.0,
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidSmoothingMs,
        ),
        (
            TapeBiasConfig {
                auto_gain_strength: 1.5,
                ..TapeBiasConfig::default()
            },
            TapeBiasError::InvalidAutoGainStrength,
        ),
    ];

    for (cfg, expected) in cases {
        let err = TapeBiasProcessor::new(cfg).err();
        assert_eq!(err, Some(expected));
        assert!(!expected.message_zh().is_empty());
    }
}

#[test]
fn silence_stays_zero_even_with_bias_drive() {
    let cfg = TapeBiasConfig {
        bias_drive: 0.75,
        asymmetry: 0.6,
        even_harmonic: 0.8,
        smoothing_ms: 0.0,
        ..TapeBiasConfig::default()
    };
    let mut proc = match TapeBiasProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    for _ in 0..256 {
        let out = proc.process_sample(0.0);
        assert!(abs_f64(out) < 1.0e-12);
    }
}

#[test]
fn saturation_compresses_peaks_and_introduces_asymmetry() {
    let cfg = TapeBiasConfig {
        input_drive_db: 18.0,
        bias_drive: 0.4,
        asymmetry: 0.8,
        even_harmonic: 0.9,
        odd_harmonic: 0.9,
        auto_gain_enabled: false,
        smoothing_ms: 0.0,
        ..TapeBiasConfig::default()
    };
    let mut proc = match TapeBiasProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut max_pos = 0.0;
    let mut min_neg = 0.0;
    for i in 0..1024 {
        let phase = TWO_PI * 220.0 * (i as f64) / 48_000.0;
        let out = proc.process_sample(0.8 * sine_sample(phase));
        assert!(out.is_finite());
        assert!(abs_f64(out) <= 1.05);
        if out > max_pos {
            max_pos = out;
        }
        if out < min_neg {
            min_neg = out;
        }
    }
    assert!(abs_f64(max_pos + min_neg) > 0.01);
}

#[test]
fn slower_tape_speed_rolls_off_high_frequencies_more() {
    let sr = 48_000.0;
    let test_freq = 12_000.0;
    let mut energy_slow = 0.0;
    let mut energy_fast = 0.0;

    let slow_cfg = TapeBiasConfig {
        sample_rate_hz: sr,
        tape_speed: TapeSpeed::Ips3_75,
        input_drive_db: 0.0,
        auto_gain_enabled: false,
        smoothing_ms: 0.0,
        ..TapeBiasConfig::default()
    };
    let fast_cfg = TapeBiasConfig {
        tape_speed: TapeSpeed::Ips30,
        ..slow_cfg
    };
    let mut slow_proc = match TapeBiasProcessor::new(slow_cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut fast_proc = match TapeBiasProcessor::new(fast_cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };

    for i in 0..1024 {
        let phase = TWO_PI * test_freq * (i as f64) / sr;
        let sample = 0.25 * sine_sample(phase);
        let ys = slow_proc.process_sample(sample);
        let yf = fast_proc.process_sample(sample);
        if i >= 256 {
            energy_slow += ys * ys;
            energy_fast += yf * yf;
        }
    }
    assert!(energy_slow < energy_fast);
}

#[test]
fn auto_gain_compensation_moves_gain_toward_unity_loudness() {
    let cfg = TapeBiasConfig {
        input_drive_db: 12.0,
        auto_gain_enabled: true,
        auto_gain_strength: 1.0,
        smoothing_ms: 0.0,
        ..TapeBiasConfig::default()
    };
    let mut proc = match TapeBiasProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    for i in 0..6000 {
        let phase = TWO_PI * 440.0 * (i as f64) / 48_000.0;
        let _ = proc.process_sample(0.2 * sine_sample(phase));
    }
    let telem = proc.telemetry();
    assert!(telem.current_auto_gain < 0.95);
    assert!(telem.current_auto_gain >= MIN_AUTO_GAIN);
}

#[test]
fn denormal_flush_and_nan_fuse_protect_processor() {
    let mut proc = match TapeBiasProcessor::new(TapeBiasConfig::default()) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let flushed = proc.process_sample(1.0e-30);
    assert_eq!(flushed, 0.0);
    assert!(proc.telemetry().denormals_flushed >= 1);

    let tripped_nan = proc.process_sample(f64::NAN);
    assert_eq!(tripped_nan, 0.0);
    let tripped_inf = proc.process_sample(f64::INFINITY);
    assert_eq!(tripped_inf, 0.0);
    assert_eq!(proc.telemetry().nan_fuse_trips, 2);
    assert_eq!(proc.telemetry().guard_state, GuardState::TrippedNonFinite);

    let recovered = proc.process_sample(0.1);
    assert!(recovered.is_finite());
}

#[test]
fn stereo_block_length_mismatch_returns_error() {
    let mut proc = match TapeBiasProcessor::new(TapeBiasConfig::default()) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut left = [0.1, 0.2, 0.3];
    let mut right = [0.1, 0.2];
    let err = proc.process_block_stereo(&mut left, &mut right).err();
    assert_eq!(err, Some(TapeBiasError::InvalidBlockLength));
}

#[test]
fn bypass_passes_input_through_untouched() {
    let cfg = TapeBiasConfig {
        bypass: true,
        input_drive_db: 20.0,
        ..TapeBiasConfig::default()
    };
    let mut proc = match TapeBiasProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let out = proc.process_sample(0.37);
    assert!((out - 0.37).abs() < 1.0e-12);
}
