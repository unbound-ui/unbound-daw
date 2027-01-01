use super::*;

fn sine_sample(freq_hz: f64, sample_rate_hz: f64, index: usize, amplitude: f64) -> f64 {
    let angle = TAU * freq_hz * (index as f64) / sample_rate_hz;
    let (s, _) = sin_cos_f64(angle);
    s * amplitude
}

fn rms(samples: &[f64]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0;
    let mut i = 0;
    while i < samples.len() {
        sum += samples[i] * samples[i];
        i += 1;
    }
    sqrt_f64(sum / (samples.len() as f64))
}

#[test]
fn default_and_presets_construct_cleanly() {
    let presets = [
        DeesserPreset::VocalGentle,
        DeesserPreset::VocalCrisp,
        DeesserPreset::BroadcastSpeech,
        DeesserPreset::DrumOverhead,
        DeesserPreset::MasterAirControl,
    ];
    let mut idx = 0;
    while idx < presets.len() {
        let cfg = DeesserConfig::from_preset(presets[idx], 48_000.0);
        assert!(cfg.validate().is_ok());
        assert!(SplitBandDeesser::new(cfg).is_ok());
        assert!(!presets[idx].label_zh().is_empty());
        idx += 1;
    }
    let default_cfg = DeesserConfig::default();
    assert!(default_cfg.validate().is_ok());
    assert!(!ProcessMode::SplitBand.label_zh().is_empty());
    assert!(!ProcessMode::Wideband.label_zh().is_empty());
    assert!(!MonitorMode::Delta.label_zh().is_empty());
    assert!(!StereoLinkMode::LinkedRms.label_zh().is_empty());
    assert!(!DetectorFilterKind::BandPass.label_zh().is_empty());
}

#[test]
fn invalid_parameters_return_zh_errors() {
    let mut cfg = DeesserConfig::default();
    cfg.sample_rate_hz = 1_000.0;
    let err = cfg.validate();
    assert_eq!(err, Err(DeesserSplitError::InvalidSampleRate));
    if let Err(e) = err {
        assert!(e.message_zh().contains("采样率"));
    }

    let mut cfg = DeesserConfig::default();
    cfg.crossover_freq_hz = 25_000.0;
    assert_eq!(cfg.validate(), Err(DeesserSplitError::InvalidCrossoverFreq));

    let mut cfg = DeesserConfig::default();
    cfg.detector_q = 0.1;
    assert_eq!(cfg.validate(), Err(DeesserSplitError::InvalidDetectorQ));

    let mut cfg = DeesserConfig::default();
    cfg.ratio = 0.5;
    assert_eq!(cfg.validate(), Err(DeesserSplitError::InvalidRatio));

    let mut cfg = DeesserConfig::default();
    cfg.lookahead_ms = 20.0;
    assert_eq!(cfg.validate(), Err(DeesserSplitError::InvalidLookaheadMs));

    let mut cfg = DeesserConfig::default();
    cfg.adaptive_strength = 1.5;
    assert_eq!(
        cfg.validate(),
        Err(DeesserSplitError::InvalidAdaptiveStrength)
    );

    let mut cfg = DeesserConfig::default();
    cfg.mix = f64::NAN;
    assert_eq!(cfg.validate(), Err(DeesserSplitError::InvalidMix));

    let mut deesser = match SplitBandDeesser::new(DeesserConfig::default()) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut left = [0.0; 4];
    let mut right = [0.0; 3];
    assert_eq!(
        deesser.process_block(&mut left, &mut right),
        Err(DeesserSplitError::InvalidBufferSize)
    );
}

#[test]
fn lr4_crossover_sums_cleanly_when_uncompressed() {
    let sr = 48_000.0;
    let cfg = DeesserConfig {
        sample_rate_hz: sr,
        threshold_db: 0.0,
        ratio: 1.0,
        max_reduction_db: 0.0,
        lookahead_ms: 0.0,
        adaptive_strength: 0.0,
        ..DeesserConfig::default()
    };
    let mut deesser = match SplitBandDeesser::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut out_buf = [0.0; 512];
    let mut in_buf = [0.0; 512];
    let mut i = 0;
    while i < 1_024 {
        let s = sine_sample(cfg.crossover_freq_hz, sr, i, 0.5);
        let (out_l, _) = deesser.process_frame(s, s);
        if i >= 512 {
            in_buf[i - 512] = s;
            out_buf[i - 512] = out_l;
        }
        i += 1;
    }
    let ratio = rms(&out_buf) / rms(&in_buf);
    assert!(ratio > 0.96 && ratio < 1.04);
}

#[test]
fn split_band_attenuates_sibilance_and_preserves_low_band() {
    let sr = 48_000.0;
    let cfg = DeesserConfig {
        sample_rate_hz: sr,
        process_mode: ProcessMode::SplitBand,
        crossover_freq_hz: 4_000.0,
        detector_freq_hz: 6_500.0,
        detector_q: 2.0,
        threshold_db: -30.0,
        ratio: 10.0,
        knee_db: 2.0,
        max_reduction_db: 18.0,
        attack_ms: 0.5,
        release_ms: 30.0,
        lookahead_ms: 2.0,
        adaptive_strength: 0.0,
        ..DeesserConfig::default()
    };
    let mut deesser = match SplitBandDeesser::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut sib_in = [0.0; 512];
    let mut sib_out = [0.0; 512];
    let mut i = 0;
    while i < 1_536 {
        let s = sine_sample(6_500.0, sr, i, 0.6);
        let (y, _) = deesser.process_frame(s, s);
        if i >= 1_024 {
            sib_in[i - 1_024] = s;
            sib_out[i - 1_024] = y;
        }
        i += 1;
    }
    assert!(rms(&sib_out) < rms(&sib_in) * 0.45);
    assert!(deesser.telemetry().peak_reduction_db > 6.0);

    deesser.reset();
    let mut low_in = [0.0; 512];
    let mut low_out = [0.0; 512];
    let mut j = 0;
    while j < 1_536 {
        let s = sine_sample(400.0, sr, j, 0.6);
        let (y, _) = deesser.process_frame(s, s);
        if j >= 1_024 {
            low_in[j - 1_024] = s;
            low_out[j - 1_024] = y;
        }
        j += 1;
    }
    let low_ratio = rms(&low_out) / rms(&low_in);
    assert!(low_ratio > 0.96 && low_ratio < 1.04);
    assert!(deesser.telemetry().peak_reduction_db < 0.2);
}

#[test]
fn lookahead_delay_compensation_reports_exact_latency() {
    let sr = 48_000.0;
    let cfg = DeesserConfig {
        sample_rate_hz: sr,
        lookahead_ms: 2.5,
        threshold_db: 0.0,
        ratio: 1.0,
        max_reduction_db: 0.0,
        adaptive_strength: 0.0,
        monitor_mode: MonitorMode::Output,
        process_mode: ProcessMode::Wideband,
        ..DeesserConfig::default()
    };
    let mut deesser = match SplitBandDeesser::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(deesser.latency_samples(), 120);
    let mut peak_index = 0usize;
    let mut peak_val = 0.0f64;
    let mut i = 0usize;
    while i < 200 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let (y, _) = deesser.process_frame(x, x);
        if abs_f64(y) > peak_val {
            peak_val = abs_f64(y);
            peak_index = i;
        }
        i += 1;
    }
    assert_eq!(peak_index, 120);
    assert!(peak_val > 0.99);
}

#[test]
fn adaptive_threshold_tracks_program_level() {
    let sr = 48_000.0;
    let cfg = DeesserConfig {
        sample_rate_hz: sr,
        threshold_db: -24.0,
        adaptive_strength: 0.5,
        adaptive_release_ms: 100.0,
        ..DeesserConfig::default()
    };
    let mut deesser = match SplitBandDeesser::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut i = 0;
    while i < 4_800 {
        let s = sine_sample(500.0, sr, i, 0.8);
        let _ = deesser.process_frame(s, s);
        i += 1;
    }
    let loud_thresh = deesser.telemetry().adaptive_threshold_db;

    deesser.reset();
    let mut j = 0;
    while j < 4_800 {
        let s = sine_sample(500.0, sr, j, 0.02);
        let _ = deesser.process_frame(s, s);
        j += 1;
    }
    let quiet_thresh = deesser.telemetry().adaptive_threshold_db;
    assert!(loud_thresh > quiet_thresh + 6.0);
}

#[test]
fn monitor_delta_and_mix_behave_consistently() {
    let sr = 48_000.0;
    let base = DeesserConfig {
        sample_rate_hz: sr,
        threshold_db: -30.0,
        ratio: 10.0,
        max_reduction_db: 18.0,
        lookahead_ms: 1.0,
        adaptive_strength: 0.0,
        ..DeesserConfig::default()
    };
    let mut normal = match SplitBandDeesser::new(base) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut delta_cfg = base;
    delta_cfg.monitor_mode = MonitorMode::Delta;
    let mut delta = match SplitBandDeesser::new(delta_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut dry_cfg = base;
    dry_cfg.mix = 0.0;
    let mut dry = match SplitBandDeesser::new(dry_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut i = 0;
    let mut delta_energy = 0.0;
    while i < 1_024 {
        let s = sine_sample(6_500.0, sr, i, 0.6);
        let (y_norm, _) = normal.process_frame(s, s);
        let (y_delta, _) = delta.process_frame(s, s);
        let (y_dry, _) = dry.process_frame(s, s);
        if i >= 512 {
            assert!(abs_f64((y_norm + y_delta) - y_dry) < 1.0e-6);
            delta_energy += y_delta * y_delta;
        }
        i += 1;
    }
    assert!(delta_energy > 1.0);
}

#[test]
fn reset_is_deterministic_and_sanitizes_non_finite_inputs() {
    let cfg = DeesserConfig::default();
    let mut a = match SplitBandDeesser::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut i = 0;
    while i < 256 {
        let s = if i == 10 {
            f64::NAN
        } else if i == 20 {
            f64::INFINITY
        } else {
            sine_sample(6_000.0, cfg.sample_rate_hz, i, 0.5)
        };
        let (yl, yr) = a.process_frame(s, s);
        assert!(yl.is_finite());
        assert!(yr.is_finite());
        i += 1;
    }
    let digest_first = a.telemetry().state_digest;
    a.reset();
    let mut j = 0;
    while j < 256 {
        let s = if j == 10 {
            f64::NAN
        } else if j == 20 {
            f64::INFINITY
        } else {
            sine_sample(6_000.0, cfg.sample_rate_hz, j, 0.5)
        };
        let _ = a.process_frame(s, s);
        j += 1;
    }
    let digest_second = a.telemetry().state_digest;
    assert_eq!(digest_first, digest_second);
}
