use super::*;

fn sine_wave(index: usize, freq_hz: f64, sample_rate_hz: f64, amplitude: f64) -> f64 {
    let phase = TAU * freq_hz * (index as f64) / sample_rate_hz;
    let (s, _) = sin_cos_f64(phase);
    s * amplitude
}

fn rms(samples: &[f64]) -> f64 {
    let mut sum_sq = 0.0;
    for s in samples {
        sum_sq += s * s;
    }
    sqrt_f64(sum_sq / (samples.len() as f64))
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = DeEsserConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidSampleRate));
    assert!(!DeEsserError::InvalidSampleRate.message().is_empty());

    cfg = DeEsserConfig::default();
    cfg.crossover_freq_hz = 300.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidFrequency));

    cfg = DeEsserConfig::default();
    cfg.detect_freq_hz = 25_000.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidFrequency));

    cfg = DeEsserConfig::default();
    cfg.detect_q = 0.1;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidQ));

    cfg = DeEsserConfig::default();
    cfg.threshold_db = 3.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidThreshold));

    cfg = DeEsserConfig::default();
    cfg.ratio = 0.5;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidRatio));

    cfg = DeEsserConfig::default();
    cfg.knee_db = 30.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidKnee));

    cfg = DeEsserConfig::default();
    cfg.max_reduction_db = 40.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidMaxReduction));

    cfg = DeEsserConfig::default();
    cfg.attack_ms = 0.01;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidTimeMs));

    cfg = DeEsserConfig::default();
    cfg.hf_emphasis_db = 20.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidHfEmphasis));

    cfg = DeEsserConfig::default();
    cfg.mix = 1.5;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidMix));

    cfg = DeEsserConfig::default();
    cfg.output_trim_db = 18.0;
    assert_eq!(cfg.validate(), Err(DeEsserError::InvalidOutputTrim));
}

#[test]
fn non_finite_sample_and_length_mismatch_return_chinese_errors() {
    let cfg = DeEsserConfig::default();
    let mut deesser = match SplitBandDeEsser::new(cfg) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "{}", e.message());
            return;
        }
    };

    let err = deesser.process_sample_stereo(f64::NAN, 0.0);
    assert_eq!(err, Err(DeEsserError::NonFiniteSample));
    assert!(DeEsserError::NonFiniteSample.message().contains("NaN"));

    let mut out_l = [0.0; 4];
    let mut out_r = [0.0; 3];
    let blk_err = deesser.process_block_stereo(&[0.0; 4], &[0.0; 4], &mut out_l, &mut out_r);
    assert_eq!(blk_err, Err(DeEsserError::BufferLengthMismatch));
    assert!(
        DeEsserError::BufferLengthMismatch
            .message()
            .contains("长度")
    );
}

#[test]
fn split_band_attenuates_high_frequency_sibilance_more_than_low_body() {
    let fs = 48_000.0;
    let n = 4096;
    let cfg = DeEsserConfig {
        sample_rate_hz: fs,
        crossover_freq_hz: 4_000.0,
        detect_freq_hz: 7_000.0,
        detect_q: 1.5,
        threshold_db: -30.0,
        ratio: 8.0,
        knee_db: 4.0,
        max_reduction_db: 18.0,
        attack_ms: 0.8,
        release_ms: 35.0,
        hold_ms: 5.0,
        ..DeEsserConfig::default()
    };

    let mut ds_low = match SplitBandDeEsser::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut low_in = [0.0; 4096];
    let mut low_out = [0.0; 4096];
    for i in 0..n {
        low_in[i] = sine_wave(i, 300.0, fs, 0.5);
    }
    let gr_low = ds_low.process_block_mono(&low_in, &mut low_out);
    assert!(gr_low.is_ok());

    let mut ds_high = match SplitBandDeEsser::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut high_in = [0.0; 4096];
    let mut high_out = [0.0; 4096];
    for i in 0..n {
        high_in[i] = sine_wave(i, 7_000.0, fs, 0.5);
    }
    let gr_high = ds_high.process_block_mono(&high_in, &mut high_out);
    assert!(gr_high.is_ok());

    let low_ratio = rms(&low_out[2048..]) / rms(&low_in[2048..]);
    let high_ratio = rms(&high_out[2048..]) / rms(&high_in[2048..]);

    assert!(low_ratio > 0.90);
    assert!(high_ratio < 0.65);
    assert!(ds_high.telemetry().peak_reduction_db > ds_low.telemetry().peak_reduction_db + 3.0);
    assert!(ds_high.telemetry().sibilant_frames > 0);
}

#[test]
fn external_sidechain_drives_reduction_on_main_signal() {
    let fs = 48_000.0;
    let cfg = DeEsserConfig {
        sample_rate_hz: fs,
        crossover_freq_hz: 3_500.0,
        detect_freq_hz: 6_500.0,
        threshold_db: -28.0,
        ratio: 6.0,
        max_reduction_db: 15.0,
        mode: DeEsserMode::WideBand,
        ..DeEsserConfig::default()
    };
    let mut ds = match SplitBandDeEsser::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut main_l = [0.0; 2048];
    let mut main_r = [0.0; 2048];
    let mut sc_l = [0.0; 2048];
    let mut sc_r = [0.0; 2048];
    let mut out_l = [0.0; 2048];
    let mut out_r = [0.0; 2048];

    for i in 0..2048 {
        main_l[i] = sine_wave(i, 500.0, fs, 0.25);
        main_r[i] = sine_wave(i, 500.0, fs, 0.25);
        sc_l[i] = sine_wave(i, 6_500.0, fs, 0.6);
        sc_r[i] = sine_wave(i, 6_500.0, fs, 0.6);
    }

    let peak_gr = ds.process_block_stereo_with_sidechain(
        &main_l, &main_r, &sc_l, &sc_r, &mut out_l, &mut out_r,
    );
    assert!(peak_gr.is_ok());
    let peak = match peak_gr {
        Ok(v) => v,
        Err(_) => 0.0,
    };
    assert!(peak > 3.0);
    assert!(rms(&out_l[1024..]) < rms(&main_l[1024..]) * 0.8);
}

#[test]
fn sidechain_listen_and_reset_and_update_config_work() {
    let mut cfg = DeEsserConfig {
        listen_sidechain: true,
        detect_mode: DetectionFilterMode::HighPass,
        detect_freq_hz: 6_000.0,
        ..DeEsserConfig::default()
    };
    let mut ds = match SplitBandDeEsser::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut out_hi = [0.0; 1024];
    for i in 0..1024 {
        let s = sine_wave(i, 8_000.0, cfg.sample_rate_hz, 0.4);
        if let Ok((v, _)) = ds.process_sample_mono(s) {
            out_hi[i] = v;
        }
    }
    assert!(rms(&out_hi[256..]) > 0.15);
    assert!(ds.telemetry().processed_frames == 1024);

    ds.reset();
    assert_eq!(ds.telemetry().processed_frames, 0);
    assert_eq!(ds.telemetry().sibilant_frames, 0);

    cfg.listen_sidechain = false;
    cfg.detect_mode = DetectionFilterMode::HighShelf;
    cfg.adaptive_ratio = true;
    cfg.hf_emphasis_db = 4.0;
    assert!(ds.update_config(cfg).is_ok());
    assert_eq!(ds.config().detect_mode, DetectionFilterMode::HighShelf);
    assert!(ds.config().adaptive_ratio);
}

#[test]
fn math_helpers_are_accurate() {
    let (s0, c0) = sin_cos_f64(0.0);
    assert!(abs_f64(s0) < 1.0e-12);
    assert!(abs_f64(c0 - 1.0) < 1.0e-12);

    let (sh, ch) = sin_cos_f64(HALF_PI);
    assert!(abs_f64(sh - 1.0) < 1.0e-9);
    assert!(abs_f64(ch) < 1.0e-9);

    assert!(abs_f64(sqrt_f64(2.0) - 1.41421356237) < 1.0e-9);
    assert!(abs_f64(db_to_linear(0.0) - 1.0) < 1.0e-9);
    assert!(abs_f64(linear_to_db(0.5) - (-6.0205999)) < 1.0e-4);
    assert!(abs_f64(db_to_linear(-20.0) - 0.1) < 1.0e-7);
}
