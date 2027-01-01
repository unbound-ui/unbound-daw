use super::{
    AuditionMode, BassEnhancerConfig, BassEnhancerError, CrossoverSlope, HarmonicBassEnhancer,
    HarmonicMode, db_to_linear, linear_to_db, soft_tanh,
};

fn sine_wave(buf: &mut [f32], freq_hz: f32, sample_rate: f32, amp: f32) {
    let mut i = 0;
    while i < buf.len() {
        let phase =
            2.0 * core::f64::consts::PI * (freq_hz as f64) * (i as f64) / (sample_rate as f64);
        buf[i] = (amp as f64 * phase.sin()) as f32;
        i += 1;
    }
}

fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    let mut i = 0;
    while i < buf.len() {
        let v = buf[i] as f64;
        sum += v * v;
        i += 1;
    }
    (sum / (buf.len() as f64)).sqrt() as f32
}

#[test]
fn validates_config_boundaries_and_chinese_errors() {
    let mut cfg = BassEnhancerConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate = 1_000.0;
    assert_eq!(cfg.validate(), Err(BassEnhancerError::InvalidSampleRate));
    assert!(
        BassEnhancerError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = BassEnhancerConfig::default();
    cfg.crossover_hz = 600.0;
    assert_eq!(cfg.validate(), Err(BassEnhancerError::InvalidCrossoverFreq));

    cfg = BassEnhancerConfig::default();
    cfg.subsonic_hp_hz = cfg.crossover_hz;
    assert_eq!(cfg.validate(), Err(BassEnhancerError::InvalidSubsonicFreq));

    cfg = BassEnhancerConfig::default();
    cfg.harmonic_lp_hz = 90.0;
    assert_eq!(cfg.validate(), Err(BassEnhancerError::InvalidProtectFreq));

    cfg = BassEnhancerConfig::default();
    cfg.drive = 1.5;
    assert_eq!(cfg.validate(), Err(BassEnhancerError::InvalidDrive));

    cfg = BassEnhancerConfig::default();
    cfg.mix = -0.1;
    assert_eq!(cfg.validate(), Err(BassEnhancerError::InvalidBalance));

    cfg = BassEnhancerConfig::default();
    cfg.output_trim_db = 30.0;
    assert_eq!(cfg.validate(), Err(BassEnhancerError::InvalidOutputTrim));

    cfg = BassEnhancerConfig::default();
    cfg.smoothing_ms = 500.0;
    assert_eq!(cfg.validate(), Err(BassEnhancerError::InvalidSmoothingMs));
}

#[test]
fn db_and_tanh_helpers_behave_accurately() {
    assert!((db_to_linear(0.0) - 1.0).abs() < 1.0e-5);
    assert!((db_to_linear(6.0206) - 2.0).abs() < 1.0e-3);
    assert!((linear_to_db(1.0)).abs() < 1.0e-4);
    assert!((linear_to_db(0.0) + 120.0).abs() < 1.0e-4);
    assert!(soft_tanh(10.0) <= 1.0 && soft_tanh(10.0) > 0.99);
    assert!(soft_tanh(-10.0) >= -1.0 && soft_tanh(-10.0) < -0.99);
    assert!((soft_tanh(0.0)).abs() < 1.0e-6);
}

#[test]
fn harmonic_modes_and_labels_work() {
    assert!(!HarmonicMode::WarmEven.label_zh().is_empty());
    assert!(!HarmonicMode::TightOdd.label_zh().is_empty());
    assert!(!HarmonicMode::HybridPunch.label_zh().is_empty());
    assert!(!HarmonicMode::SubOctaveBlend.label_zh().is_empty());

    let modes = [
        HarmonicMode::WarmEven,
        HarmonicMode::TightOdd,
        HarmonicMode::HybridPunch,
        HarmonicMode::SubOctaveBlend,
    ];
    for mode in modes {
        let cfg = BassEnhancerConfig {
            mode,
            audition: AuditionMode::HarmonicsOnly,
            drive: 0.7,
            mix: 1.0,
            smoothing_ms: 0.0,
            ..BassEnhancerConfig::default()
        };
        let mut enh = HarmonicBassEnhancer::new(cfg).ok();
        assert!(enh.is_some());
        if let Some(ref mut proc_unit) = enh {
            let mut l = [0.0_f32; 512];
            let mut r = [0.0_f32; 512];
            sine_wave(&mut l, 55.0, 48_000.0, 0.5);
            r.copy_from_slice(&l);
            assert!(proc_unit.process_stereo_block(&mut l, &mut r).is_ok());
            assert!(rms(&l) > 0.02);
        }
    }
}

#[test]
fn bypass_passes_signal_without_harmonics() {
    let cfg = BassEnhancerConfig {
        enabled: false,
        output_trim_db: 0.0,
        smoothing_ms: 0.0,
        ..BassEnhancerConfig::default()
    };
    let mut enh = match HarmonicBassEnhancer::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let (l, r) = enh.process_stereo_frame(0.25, -0.5);
    assert!((l - 0.25).abs() < 1.0e-5);
    assert!((r + 0.5).abs() < 1.0e-5);
    assert_eq!(enh.telemetry().harmonic_rms, 0.0);
}

#[test]
fn subsonic_highpass_attenuates_dc_and_ultra_lows() {
    let cfg = BassEnhancerConfig {
        audition: AuditionMode::SubBandOnly,
        subsonic_hp_hz: 40.0,
        crossover_hz: 150.0,
        smoothing_ms: 0.0,
        ..BassEnhancerConfig::default()
    };
    let mut enh = match HarmonicBassEnhancer::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut dc = [0.5_f32; 2048];
    enh.process_mono_block(&mut dc);
    let tail = rms(&dc[1536..]);
    assert!(tail < 0.02);
}

#[test]
fn channel_length_mismatch_returns_error() {
    let mut enh = match HarmonicBassEnhancer::new(BassEnhancerConfig::default()) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut l = [0.0_f32; 16];
    let mut r = [0.0_f32; 15];
    assert_eq!(
        enh.process_stereo_block(&mut l, &mut r),
        Err(BassEnhancerError::ChannelLengthMismatch)
    );
}

#[test]
fn output_protection_clamps_excessive_level_and_counts() {
    let cfg = BassEnhancerConfig {
        output_trim_db: 24.0,
        drive: 1.0,
        mix: 1.0,
        smoothing_ms: 0.0,
        ..BassEnhancerConfig::default()
    };
    let mut enh = match HarmonicBassEnhancer::new(cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut l = [0.0_f32; 256];
    let mut r = [0.0_f32; 256];
    sine_wave(&mut l, 60.0, 48_000.0, 0.9);
    r.copy_from_slice(&l);
    assert!(enh.process_stereo_block(&mut l, &mut r).is_ok());
    for s in l.iter() {
        assert!(*s >= -1.0 && *s <= 1.0);
    }
    assert!(enh.telemetry().protected_clamp_count > 0);
}

#[test]
fn reset_clears_telemetry_and_state() {
    let mut enh = match HarmonicBassEnhancer::new(BassEnhancerConfig::default()) {
        Ok(v) => v,
        Err(_) => return,
    };
    let _ = enh.process_stereo_frame(0.8, 0.8);
    assert!(enh.telemetry().input_peak > 0.0);
    enh.reset();
    assert_eq!(enh.telemetry().input_peak, 0.0);
    assert_eq!(enh.telemetry().output_peak, 0.0);
    assert_eq!(enh.telemetry().protected_clamp_count, 0);
}

#[test]
fn crossover_slopes_and_high_band_audition_separate_bands() {
    assert!(!CrossoverSlope::Lr12.label_zh().is_empty());
    assert!(!CrossoverSlope::Lr24.label_zh().is_empty());
    assert!(!AuditionMode::HighBandOnly.label_zh().is_empty());

    let cfg_lr12 = BassEnhancerConfig {
        crossover_hz: 120.0,
        slope: CrossoverSlope::Lr12,
        audition: AuditionMode::HighBandOnly,
        smoothing_ms: 0.0,
        ..BassEnhancerConfig::default()
    };
    let cfg_lr24 = BassEnhancerConfig {
        slope: CrossoverSlope::Lr24,
        ..cfg_lr12
    };

    let mut e12 = match HarmonicBassEnhancer::new(cfg_lr12) {
        Ok(v) => v,
        Err(_) => return,
    };
    let mut e24 = match HarmonicBassEnhancer::new(cfg_lr24) {
        Ok(v) => v,
        Err(_) => return,
    };

    let mut low12 = [0.0_f32; 1024];
    let mut low24 = [0.0_f32; 1024];
    let mut hi24 = [0.0_f32; 1024];
    sine_wave(&mut low12, 40.0, 48_000.0, 0.5);
    low24.copy_from_slice(&low12);
    sine_wave(&mut hi24, 1_000.0, 48_000.0, 0.5);

    e12.process_mono_block(&mut low12);
    e24.process_mono_block(&mut low24);
    e24.reset();
    e24.process_mono_block(&mut hi24);

    let r12 = rms(&low12[512..]);
    let r24 = rms(&low24[512..]);
    let r_hi = rms(&hi24[512..]);
    assert!(r24 < r12);
    assert!(r_hi > 0.25);

    let next_cfg = BassEnhancerConfig {
        drive: 0.6,
        ..*e24.config()
    };
    assert!(e24.update_config(next_cfg).is_ok());
    assert!(e24.preview_harmonic_sample(0.25).is_finite());
}
