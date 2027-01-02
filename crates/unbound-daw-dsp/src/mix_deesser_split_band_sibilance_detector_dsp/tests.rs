use super::*;

fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0f64;
    for &s in buf {
        let v = s as f64;
        sum += v * v;
    }
    sqrt_f64(sum / (buf.len() as f64)) as f32
}

fn fill_sine(buf: &mut [f32], sample_rate_hz: f32, freq_hz: f32, amp: f32) {
    let omega = 2.0 * core::f64::consts::PI * (freq_hz as f64) / (sample_rate_hz as f64);
    for (idx, sample) in buf.iter_mut().enumerate() {
        let (s, _) = sin_cos_f64(omega * (idx as f64));
        *sample = (s as f32) * amp;
    }
}

#[test]
fn test_config_validation_and_chinese_errors() {
    let ok = DeEsserConfig::default();
    assert!(ok.validate().is_ok());

    let bad_sr = DeEsserConfig {
        sample_rate_hz: 1_000.0,
        ..ok
    };
    assert_eq!(bad_sr.validate(), Err(DeEsserError::InvalidSampleRate));
    assert!(
        DeEsserError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let bad_freq = DeEsserConfig {
        frequency_hz: 1_000.0,
        ..ok
    };
    assert_eq!(bad_freq.validate(), Err(DeEsserError::InvalidFrequency));

    let bad_freq_hi = DeEsserConfig {
        frequency_hz: 15_000.0,
        ..ok
    };
    assert_eq!(bad_freq_hi.validate(), Err(DeEsserError::InvalidFrequency));

    let bad_q = DeEsserConfig { q: 0.1, ..ok };
    assert_eq!(bad_q.validate(), Err(DeEsserError::InvalidQ));

    let bad_range = DeEsserConfig {
        range_db: 40.0,
        ..ok
    };
    assert_eq!(bad_range.validate(), Err(DeEsserError::InvalidRange));

    let bad_nan = DeEsserConfig {
        threshold_db: f32::NAN,
        ..ok
    };
    assert_eq!(bad_nan.validate(), Err(DeEsserError::NonFiniteParameter));
}

#[test]
fn test_split_band_attenuates_sibilance_more_than_wideband_preserves_lows() {
    let sr = 48_000.0;
    let mut cfg = DeEsserConfig {
        sample_rate_hz: sr,
        frequency_hz: 7_000.0,
        q: 1.5,
        sidechain_mode: SidechainFilterMode::Bandpass,
        threshold_mode: ThresholdMode::Absolute,
        process_mode: ProcessMode::SplitBand,
        threshold_db: -24.0,
        range_db: 18.0,
        ratio: 10.0,
        attack_ms: 0.2,
        release_ms: 30.0,
        ..DeEsserConfig::default()
    };

    let mut split = match SplitBandDeEsser::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    cfg.process_mode = ProcessMode::Wideband;
    let mut wide = match SplitBandDeEsser::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };

    let len = 2_048;
    let mut low = vec![0.0f32; len];
    let mut high = vec![0.0f32; len];
    fill_sine(&mut low, sr, 250.0, 0.25);
    fill_sine(&mut high, sr, 7_000.0, 0.45);

    let mut buf_split = vec![0.0f32; len];
    let mut buf_wide = vec![0.0f32; len];
    for idx in 0..len {
        let mix = low[idx] + high[idx];
        buf_split[idx] = mix;
        buf_wide[idx] = mix;
    }

    split.process_block_mono(&mut buf_split);
    wide.process_block_mono(&mut buf_wide);

    assert!(split.telemetry().active_sibilance);
    assert!(split.telemetry().gain_reduction_db > 3.0);
    assert!(split.telemetry().gain_reduction_db <= cfg.range_db + 0.01);

    let tail_in = rms(&buf_split[len / 2..]);
    let mut dry_mix = vec![0.0f32; len];
    for idx in 0..len {
        dry_mix[idx] = low[idx] + high[idx];
    }
    let dry_rms = rms(&dry_mix[len / 2..]);
    let wide_rms = rms(&buf_wide[len / 2..]);

    assert!(tail_in < dry_rms);
    assert!(wide_rms < tail_in);
}

#[test]
fn test_highpass_and_bandpass_sidechain_modes() {
    let sr = 48_000.0;
    let mut bp_cfg = DeEsserConfig {
        sample_rate_hz: sr,
        frequency_hz: 6_000.0,
        q: 2.0,
        sidechain_mode: SidechainFilterMode::Bandpass,
        listen: true,
        ..DeEsserConfig::default()
    };
    let mut bp = match SplitBandDeEsser::new(bp_cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    bp_cfg.sidechain_mode = SidechainFilterMode::Highpass;
    let mut hp = match SplitBandDeEsser::new(bp_cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };

    let len = 1_024;
    let mut high_tone = vec![0.0f32; len];
    let mut low_tone = vec![0.0f32; len];
    fill_sine(&mut high_tone, sr, 11_000.0, 0.5);
    fill_sine(&mut low_tone, sr, 200.0, 0.5);

    let mut bp_high = high_tone.clone();
    let mut hp_high = high_tone.clone();
    let mut bp_low = low_tone.clone();
    let mut hp_low = low_tone.clone();

    bp.process_block_mono(&mut bp_high);
    hp.process_block_mono(&mut hp_high);
    bp.reset();
    hp.reset();
    bp.process_block_mono(&mut bp_low);
    hp.process_block_mono(&mut hp_low);

    assert!(rms(&hp_high[512..]) > rms(&bp_high[512..]));
    assert!(rms(&bp_low[512..]) < 0.05);
    assert!(rms(&hp_low[512..]) < 0.05);
}

#[test]
fn test_relative_threshold_mode_ignores_low_heavy_signal() {
    let sr = 48_000.0;
    let cfg = DeEsserConfig {
        sample_rate_hz: sr,
        frequency_hz: 6_500.0,
        threshold_mode: ThresholdMode::Relative,
        relative_threshold_db: -4.0,
        threshold_db: -40.0,
        range_db: 18.0,
        ratio: 10.0,
        attack_ms: 0.2,
        release_ms: 25.0,
        ..DeEsserConfig::default()
    };

    let mut deesser = match SplitBandDeEsser::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };

    let len = 2_048;
    let mut low_only = vec![0.0f32; len];
    fill_sine(&mut low_only, sr, 300.0, 0.8);
    deesser.process_block_mono(&mut low_only);
    assert!(deesser.telemetry().gain_reduction_db < 0.5);

    deesser.reset();
    let mut sib_only = vec![0.0f32; len];
    fill_sine(&mut sib_only, sr, 6_500.0, 0.25);
    deesser.process_block_mono(&mut sib_only);
    assert!(deesser.telemetry().gain_reduction_db > 1.0);
}

#[test]
fn test_range_clamps_max_reduction_depth() {
    let sr = 48_000.0;
    let max_range = 6.0;
    let cfg = DeEsserConfig {
        sample_rate_hz: sr,
        frequency_hz: 7_500.0,
        threshold_db: -48.0,
        range_db: max_range,
        ratio: 20.0,
        attack_ms: 0.05,
        release_ms: 20.0,
        ..DeEsserConfig::default()
    };
    let mut deesser = match SplitBandDeEsser::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };

    let mut buf = vec![0.0f32; 2_048];
    fill_sine(&mut buf, sr, 7_500.0, 0.9);
    deesser.process_block_mono(&mut buf);

    let tel = deesser.telemetry();
    assert!(tel.gain_reduction_db <= max_range + 1.0e-4);
    assert!(tel.peak_reduction_db <= max_range + 1.0e-4);
    assert!(tel.gain_reduction_db > max_range - 0.5);
}

#[test]
fn test_stereo_processing_and_mismatch_error() {
    let cfg = DeEsserConfig::default();
    let mut deesser = match SplitBandDeEsser::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let mut left = vec![0.0f32; 512];
    let mut right = vec![0.0f32; 256];
    let res = deesser.process_block_stereo(&mut left, &mut right);
    assert_eq!(res, Err(DeEsserError::BufferLengthMismatch));

    let mut right_ok = vec![0.0f32; 512];
    fill_sine(&mut left, cfg.sample_rate_hz, 6_500.0, 0.5);
    fill_sine(&mut right_ok, cfg.sample_rate_hz, 250.0, 0.1);
    assert!(
        deesser
            .process_block_stereo(&mut left, &mut right_ok)
            .is_ok()
    );
    assert!(deesser.telemetry().processed_samples == 512);
    assert!(deesser.telemetry().active_sibilance);
}

#[test]
fn test_bypass_and_denormal_sanitization() {
    let mut cfg = DeEsserConfig {
        bypass: true,
        ..DeEsserConfig::default()
    };
    let mut deesser = match SplitBandDeEsser::new(cfg) {
        Ok(d) => d,
        Err(_) => return assert!(false),
    };
    let y = deesser.process_sample_mono(0.42);
    assert!((y - 0.42).abs() < 1.0e-6);

    cfg.bypass = false;
    assert!(deesser.update_config(cfg).is_ok());
    assert_eq!(deesser.process_sample_mono(f32::NAN), 0.0);
    assert_eq!(deesser.process_sample_mono(f32::INFINITY), 0.0);
    assert_eq!(deesser.process_sample_mono(1.0e-30), 0.0);

    for _ in 0..1024 {
        let out = deesser.process_sample_mono(0.0);
        assert!(out.is_finite());
        assert_eq!(out, 0.0);
    }
}

#[test]
fn test_core_math_helpers_accuracy() {
    let s = sqrt_f64(2.0);
    assert!((s - core::f64::consts::SQRT_2).abs() < 1.0e-12);
    let e = exp_f64(1.0);
    assert!((e - core::f64::consts::E).abs() < 1.0e-7);
    let l = ln_f64(10.0);
    assert!((l - core::f64::consts::LN_10).abs() < 1.0e-7);
    let (sn, cs) = sin_cos_f64(core::f64::consts::PI / 6.0);
    assert!((sn - 0.5).abs() < 1.0e-7);
    assert!((cs - sqrt_f64(3.0) * 0.5).abs() < 1.0e-7);
}
