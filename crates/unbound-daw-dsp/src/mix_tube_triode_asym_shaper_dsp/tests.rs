use super::{MixTubeTriodeAsymShaperDsp, TubeShaperError, TubeTriodeConfig};

fn approx_sin(phase: f64) -> f64 {
    let tau = core::f64::consts::TAU;
    let mut x = phase % tau;
    if x > core::f64::consts::PI {
        x -= tau;
    } else if x < -core::f64::consts::PI {
        x += tau;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 9 {
        term *= -x2 / ((2 * n) as f64 * (2 * n + 1) as f64);
        sum += term;
        n += 1;
    }
    sum
}

#[test]
fn config_validation_rejects_out_of_range_values() {
    let base = match TubeTriodeConfig::default_warm_triode(48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut bad_sr = base;
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(TubeShaperError::InvalidSampleRate));

    let mut bad_drive = base;
    bad_drive.drive_db = 48.0;
    assert_eq!(bad_drive.validate(), Err(TubeShaperError::InvalidDriveDb));

    let mut bad_bias = base;
    bad_bias.bias_point = 1.5;
    assert_eq!(bad_bias.validate(), Err(TubeShaperError::InvalidBias));

    let mut bad_asym = base;
    bad_asym.asymmetry = -0.1;
    assert_eq!(bad_asym.validate(), Err(TubeShaperError::InvalidAsymmetry));

    let mut bad_even = base;
    bad_even.even_harmonic_amount = 1.2;
    assert_eq!(
        bad_even.validate(),
        Err(TubeShaperError::InvalidEvenHarmonicAmount)
    );

    let mut bad_dc = base;
    bad_dc.dc_block_hz = 24_000.0;
    assert_eq!(bad_dc.validate(), Err(TubeShaperError::InvalidDcBlockHz));

    let mut bad_mix = base;
    bad_mix.mix = f64::NAN;
    assert_eq!(bad_mix.validate(), Err(TubeShaperError::InvalidMix));

    let mut bad_trim = base;
    bad_trim.output_trim_db = -30.0;
    assert_eq!(
        bad_trim.validate(),
        Err(TubeShaperError::InvalidOutputTrimDb)
    );
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        TubeShaperError::InvalidSampleRate,
        TubeShaperError::InvalidDriveDb,
        TubeShaperError::InvalidBias,
        TubeShaperError::InvalidAsymmetry,
        TubeShaperError::InvalidEvenHarmonicAmount,
        TubeShaperError::InvalidDcBlockHz,
        TubeShaperError::InvalidMix,
        TubeShaperError::InvalidOutputTrimDb,
        TubeShaperError::NonFiniteSample,
        TubeShaperError::ChannelMismatch,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}

#[test]
fn zero_input_stays_zero_even_with_bias_and_even_harmonics() {
    let cfg = match TubeTriodeConfig::default_hot_triode(48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut dsp = match MixTubeTriodeAsymShaperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(dsp.evaluate_transfer(0.0).abs() < 1e-12);
    for _ in 0..256 {
        let y = dsp.process_sample(0.0);
        assert!(y.abs() < 1e-12);
    }
}

#[test]
fn asymmetric_shaping_produces_even_harmonic_energy() {
    let cfg = TubeTriodeConfig {
        sample_rate_hz: 48_000.0,
        drive_db: 12.0,
        bias_point: 0.25,
        asymmetry: 0.7,
        even_harmonic_amount: 0.6,
        dc_block_hz: 20.0,
        mix: 1.0,
        output_trim_db: 0.0,
        bypass: false,
    };
    let mut dsp = match MixTubeTriodeAsymShaperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let n = 4800_usize;
    let f0 = 100.0_f64;
    let fs = 48_000.0_f64;
    let warmup = 4800_usize;
    for i in 0..warmup {
        let x = 0.5 * approx_sin(core::f64::consts::TAU * f0 * (i as f64) / fs);
        let _ = dsp.process_sample(x);
    }

    let mut h2_re = 0.0_f64;
    let mut h2_im = 0.0_f64;
    let mut h1_re = 0.0_f64;
    let mut h1_im = 0.0_f64;
    for i in 0..n {
        let phase = core::f64::consts::TAU * f0 * (i as f64) / fs;
        let x = 0.5 * approx_sin(phase);
        let y = dsp.process_sample(x);
        h1_re += y * approx_sin(phase + core::f64::consts::FRAC_PI_2);
        h1_im -= y * approx_sin(phase);
        h2_re += y * approx_sin(2.0 * phase + core::f64::consts::FRAC_PI_2);
        h2_im -= y * approx_sin(2.0 * phase);
    }
    let h1_mag = (h1_re * h1_re + h1_im * h1_im).sqrt();
    let h2_mag = (h2_re * h2_re + h2_im * h2_im).sqrt();
    assert!(h1_mag > 1.0);
    assert!(h2_mag / h1_mag > 0.02);
}

#[test]
fn dc_blocker_removes_sustained_offset_after_settling() {
    let cfg = TubeTriodeConfig {
        sample_rate_hz: 48_000.0,
        drive_db: 18.0,
        bias_point: 0.4,
        asymmetry: 0.85,
        even_harmonic_amount: 0.8,
        dc_block_hz: 30.0,
        mix: 1.0,
        output_trim_db: 0.0,
        bypass: false,
    };
    let mut dsp = match MixTubeTriodeAsymShaperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut last = 0.0_f64;
    for _ in 0..16_000 {
        last = dsp.process_sample(0.35);
    }
    assert!(last.abs() < 1e-4);
}

#[test]
fn bypass_returns_original_signal_and_stereo_checks_length() {
    let mut cfg = match TubeTriodeConfig::default_warm_triode(48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    cfg.bypass = true;
    let mut dsp = match MixTubeTriodeAsymShaperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut buf = [0.1, -0.25, 0.5, -0.8];
    assert_eq!(dsp.process_mono_in_place(&mut buf), Ok(()));
    assert_eq!(buf, [0.1, -0.25, 0.5, -0.8]);

    let mut left = [0.1, 0.2];
    let mut right = [0.1];
    assert_eq!(
        dsp.process_stereo_in_place(&mut left, &mut right),
        Err(TubeShaperError::ChannelMismatch)
    );
}

#[test]
fn non_finite_buffer_rejected_and_reset_clears_telemetry() {
    let cfg = match TubeTriodeConfig::default_warm_triode(48_000.0) {
        Ok(c) => c,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut dsp = match MixTubeTriodeAsymShaperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut bad = [0.1, f64::INFINITY, 0.2];
    assert_eq!(
        dsp.process_mono_in_place(&mut bad),
        Err(TubeShaperError::NonFiniteSample)
    );

    let _ = dsp.process_sample(0.6);
    assert!(dsp.telemetry().processed_samples == 1);
    dsp.reset();
    assert_eq!(dsp.telemetry().processed_samples, 0);
    assert_eq!(dsp.telemetry().peak_input_abs, 0.0);
    assert_eq!(dsp.telemetry().peak_output_abs, 0.0);
}

#[test]
fn symmetric_zero_bias_has_odd_symmetry() {
    let cfg = TubeTriodeConfig {
        sample_rate_hz: 48_000.0,
        drive_db: 10.0,
        bias_point: 0.0,
        asymmetry: 0.0,
        even_harmonic_amount: 0.0,
        dc_block_hz: 20.0,
        mix: 1.0,
        output_trim_db: 0.0,
        bypass: false,
    };
    let dsp = match MixTubeTriodeAsymShaperDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let pos = dsp.evaluate_transfer(0.42);
    let neg = dsp.evaluate_transfer(-0.42);
    assert!((pos + neg).abs() < 1e-12);
}
