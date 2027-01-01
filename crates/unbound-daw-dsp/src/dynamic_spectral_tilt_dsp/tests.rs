use super::{
    DynamicSpectralTiltDsp, DynamicTiltConfig, DynamicTiltError, TiltMode,
    compute_sample_rate_safe_pivot, db_to_linear, energy_to_db, exp_f32, linear_to_db, ln_f32,
    log10_f32, pow10_f32, sin_cos_f32, sqrt_f32, verify_zero_sample_delta,
};

fn build_sine(sample_rate_hz: f32, freq_hz: f32, amp: f32, count: usize) -> [f32; 2048] {
    let mut out = [0.0; 2048];
    let len = if count < out.len() { count } else { out.len() };
    let omega = core::f32::consts::TAU * freq_hz / sample_rate_hz;
    for (idx, slot) in out.iter_mut().take(len).enumerate() {
        let (s, _) = sin_cos_f32(omega * (idx as f32));
        *slot = amp * s;
    }
    out
}

fn rms_energy(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0;
    for &sample in buf {
        acc += sample * sample;
    }
    sqrt_f32(acc / (buf.len() as f32))
}

#[test]
fn core_math_accuracy_and_bounds() {
    let s = sqrt_f32(2.0);
    assert!((s - core::f32::consts::SQRT_2).abs() < 1.0e-5);
    assert_eq!(sqrt_f32(-1.0), 0.0);
    assert_eq!(sqrt_f32(f32::NAN), 0.0);

    let e = exp_f32(1.0);
    assert!((e - core::f32::consts::E).abs() < 1.0e-4);
    assert!((ln_f32(e) - 1.0).abs() < 1.0e-4);
    assert!((log10_f32(100.0) - 2.0).abs() < 1.0e-4);
    assert!((pow10_f32(1.5) - 31.622_776).abs() < 5.0e-2);
    assert!((linear_to_db(db_to_linear(-12.0)) + 12.0).abs() < 1.0e-2);
    assert!(energy_to_db(0.0) <= -119.0);
}

#[test]
fn config_validation_returns_chinese_errors() {
    let mut cfg = DynamicTiltConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(DynamicTiltError::InvalidSampleRate));
    assert!(
        cfg.validate()
            .err()
            .is_some_and(|e| e.message_zh().contains("采样率"))
    );

    cfg = DynamicTiltConfig::default();
    cfg.pivot_freq_hz = 25_000.0;
    assert_eq!(cfg.validate(), Err(DynamicTiltError::InvalidPivotFreq));

    cfg = DynamicTiltConfig::default();
    cfg.base_tilt_db = 22.0;
    assert_eq!(cfg.validate(), Err(DynamicTiltError::InvalidBaseTiltDb));

    cfg = DynamicTiltConfig::default();
    cfg.max_dynamic_tilt_db = -1.0;
    assert_eq!(cfg.validate(), Err(DynamicTiltError::InvalidTiltRange));

    cfg = DynamicTiltConfig::default();
    cfg.target_tilt_db = -20.0;
    assert_eq!(cfg.validate(), Err(DynamicTiltError::InvalidTargetTiltDb));

    cfg = DynamicTiltConfig::default();
    cfg.threshold_db = 3.0;
    assert_eq!(cfg.validate(), Err(DynamicTiltError::InvalidThresholdDb));

    cfg = DynamicTiltConfig::default();
    cfg.slope_ratio = 5.0;
    assert_eq!(cfg.validate(), Err(DynamicTiltError::InvalidSlopeRatio));

    cfg = DynamicTiltConfig::default();
    cfg.attack_ms = 0.0;
    assert_eq!(cfg.validate(), Err(DynamicTiltError::InvalidTimeConstant));

    cfg = DynamicTiltConfig::default();
    cfg.mix_ratio = 1.5;
    assert_eq!(cfg.validate(), Err(DynamicTiltError::InvalidMixRatio));

    cfg = DynamicTiltConfig::default();
    cfg.output_trim_db = -30.0;
    assert_eq!(cfg.validate(), Err(DynamicTiltError::InvalidOutputTrimDb));

    cfg = DynamicTiltConfig::default();
    cfg.stereo_link = -0.1;
    assert_eq!(cfg.validate(), Err(DynamicTiltError::InvalidStereoLink));
}

#[test]
fn static_tilt_boosts_highs_and_cuts_lows() {
    let cfg = DynamicTiltConfig {
        base_tilt_db: 6.0,
        max_dynamic_tilt_db: 0.0,
        tilt_smooth_ms: 0.5,
        ..DynamicTiltConfig::default()
    };
    let dsp = DynamicSpectralTiltDsp::with_mode(cfg, TiltMode::StaticOnly);
    assert!(dsp.is_ok());
    let Ok(dsp) = dsp else {
        return;
    };
    let low_resp = dsp.estimate_tilt_response_db(100.0);
    let pivot_resp = dsp.estimate_tilt_response_db(1_000.0);
    let high_resp = dsp.estimate_tilt_response_db(10_000.0);

    assert!(low_resp < -1.5);
    assert!(pivot_resp.abs() < 0.35);
    assert!(high_resp > 1.5);
}

#[test]
fn loudness_driven_mode_tracks_input_level() {
    let cfg = DynamicTiltConfig {
        base_tilt_db: 0.0,
        max_dynamic_tilt_db: 8.0,
        threshold_db: -24.0,
        slope_ratio: 0.6,
        attack_ms: 2.0,
        release_ms: 30.0,
        tilt_smooth_ms: 5.0,
        ..DynamicTiltConfig::default()
    };
    let Ok(mut dsp) = DynamicSpectralTiltDsp::with_mode(cfg, TiltMode::LoudnessDriven) else {
        return;
    };
    let mut loud = build_sine(48_000.0, 1_000.0, 0.8, 2048);
    let loud_tel = dsp.process_block_mono(&mut loud);
    assert!(loud_tel.is_ok());
    let Ok(loud_tel) = loud_tel else {
        return;
    };
    assert!(loud_tel.dynamic_tilt_db > 1.0);
    assert!(loud_tel.loudness_db > -10.0);

    dsp.reset();
    let mut quiet = build_sine(48_000.0, 1_000.0, 0.005, 2048);
    let Ok(quiet_tel) = dsp.process_block_mono(&mut quiet) else {
        return;
    };
    assert!(quiet_tel.dynamic_tilt_db < 0.0);
    assert!(quiet_tel.loudness_db < -35.0);
}

#[test]
fn spectral_balance_mode_corrects_bright_and_dark_signals() {
    let cfg = DynamicTiltConfig {
        target_tilt_db: 0.0,
        max_dynamic_tilt_db: 9.0,
        slope_ratio: 0.8,
        attack_ms: 2.0,
        release_ms: 20.0,
        tilt_smooth_ms: 5.0,
        ..DynamicTiltConfig::default()
    };
    let Ok(mut dsp) = DynamicSpectralTiltDsp::with_mode(cfg, TiltMode::SpectralBalance) else {
        return;
    };
    let mut bright = build_sine(48_000.0, 8_000.0, 0.4, 2048);
    let Ok(bright_tel) = dsp.process_block_mono(&mut bright) else {
        return;
    };
    assert!(bright_tel.measured_tilt_db > 0.0);
    assert!(bright_tel.dynamic_tilt_db < 0.0);

    dsp.reset();
    let mut dark = build_sine(48_000.0, 120.0, 0.4, 2048);
    let Ok(dark_tel) = dsp.process_block_mono(&mut dark) else {
        return;
    };
    assert!(dark_tel.measured_tilt_db < 0.0);
    assert!(dark_tel.dynamic_tilt_db > 0.0);
}

#[test]
fn bypass_and_dry_mix_preserve_signal() {
    let mut cfg = DynamicTiltConfig {
        base_tilt_db: 8.0,
        bypassed: true,
        ..DynamicTiltConfig::default()
    };
    let Ok(mut dsp) = DynamicSpectralTiltDsp::new(cfg) else {
        return;
    };
    let src = build_sine(48_000.0, 2_000.0, 0.25, 256);
    let mut out = src;
    let Ok(_) = dsp.process_block_mono(&mut out[..256]) else {
        return;
    };
    assert!(verify_zero_sample_delta(&src[..256], &out[..256], 1.0e-6));

    cfg.bypassed = false;
    cfg.mix_ratio = 0.0;
    cfg.output_trim_db = 0.0;
    assert!(dsp.set_config(cfg).is_ok());
    let mut dry_out = src;
    let Ok(_) = dsp.process_block_mono(&mut dry_out[..256]) else {
        return;
    };
    assert!(verify_zero_sample_delta(
        &src[..256],
        &dry_out[..256],
        1.0e-6
    ));
}

#[test]
fn stereo_processing_matches_mono_when_identical() {
    let cfg = DynamicTiltConfig {
        base_tilt_db: 3.0,
        max_dynamic_tilt_db: 4.0,
        stereo_link: 1.0,
        ..DynamicTiltConfig::default()
    };
    let Ok(mut mono_dsp) = DynamicSpectralTiltDsp::new(cfg) else {
        return;
    };
    let Ok(mut stereo_dsp) = DynamicSpectralTiltDsp::new(cfg) else {
        return;
    };
    let mut mono = build_sine(48_000.0, 1_500.0, 0.35, 512);
    let mut left = mono;
    let mut right = mono;
    assert!(mono_dsp.process_block_mono(&mut mono[..512]).is_ok());
    assert!(
        stereo_dsp
            .process_block_stereo(&mut left[..512], &mut right[..512])
            .is_ok()
    );
    assert!(verify_zero_sample_delta(&mono[..512], &left[..512], 1.0e-5));
    assert!(verify_zero_sample_delta(
        &left[..512],
        &right[..512],
        1.0e-6
    ));
    assert!(rms_energy(&left[..512]) > 0.1);
}

#[test]
fn mismatched_stereo_length_and_nan_input_are_safe() {
    let Ok(mut dsp) = DynamicSpectralTiltDsp::new(DynamicTiltConfig::default()) else {
        return;
    };
    let mut left = [0.1; 16];
    let mut right = [0.1; 12];
    assert_eq!(
        dsp.process_block_stereo(&mut left, &mut right),
        Err(DynamicTiltError::InvalidChannelLayout)
    );

    let y_nan = dsp.process_sample_mono(f32::NAN);
    let y_inf = dsp.process_sample_mono(f32::INFINITY);
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert_eq!(y_nan, 0.0);
}

#[test]
fn safe_pivot_and_mode_labels_work() {
    assert_eq!(compute_sample_rate_safe_pivot(48_000.0, 30_000.0), 21_600.0);
    assert_eq!(compute_sample_rate_safe_pivot(48_000.0, 10.0), 40.0);
    assert_eq!(compute_sample_rate_safe_pivot(0.0, 500.0), 1_000.0);
    assert_eq!(TiltMode::StaticOnly.label_zh(), "静态倾斜");
    assert_eq!(TiltMode::LoudnessDriven.label_zh(), "响度驱动");
    assert_eq!(TiltMode::SpectralBalance.label_zh(), "频谱平衡");
    assert_eq!(TiltMode::Hybrid.label_zh(), "混合跟随");
    assert!(
        DynamicSpectralTiltDsp::new(DynamicTiltConfig::default()).is_ok_and(|d| {
            d.low_shelf_coeffs()[0].is_finite() && d.high_shelf_coeffs()[0].is_finite()
        })
    );
}
