use super::{
    GoniometerPoint, PhaseCancellationRisk, StereoPhaseMeterConfig, StereoPhaseMeterDsp,
    StereoPhaseMeterError, cos_sin_f64, default_low_band_crossover_hz, goniometer_ring_capacity,
};

fn build_meter(config: StereoPhaseMeterConfig) -> StereoPhaseMeterDsp {
    match StereoPhaseMeterDsp::new(config) {
        Ok(meter) => meter,
        Err(err) => {
            assert!(false, "初始化测试表头失败: {err}");
            loop {}
        }
    }
}

fn feed_sine_pair(
    meter: &mut StereoPhaseMeterDsp,
    freq_hz: f64,
    sample_rate_hz: f64,
    amp_left: f64,
    amp_right: f64,
    phase_offset_rad: f64,
    frames: usize,
) {
    let omega = 2.0 * core::f64::consts::PI * freq_hz / sample_rate_hz;
    let mut i = 0;
    while i < frames {
        let phase = omega * (i as f64);
        let (_, sin_l) = cos_sin_f64(phase);
        let (_, sin_r) = cos_sin_f64(phase + phase_offset_rad);
        meter.process_frame((amp_left * sin_l) as f32, (amp_right * sin_r) as f32);
        i += 1;
    }
}

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_messages() {
    let bad_sr = StereoPhaseMeterConfig {
        sample_rate_hz: 1_000.0,
        ..StereoPhaseMeterConfig::default()
    };
    assert!(matches!(
        StereoPhaseMeterDsp::new(bad_sr),
        Err(StereoPhaseMeterError::InvalidSampleRate { .. })
    ));

    let bad_win = StereoPhaseMeterConfig {
        correlation_window_ms: 1.0,
        ..StereoPhaseMeterConfig::default()
    };
    assert!(matches!(
        StereoPhaseMeterDsp::new(bad_win),
        Err(StereoPhaseMeterError::InvalidCorrelationWindow { .. })
    ));

    let bad_xover = StereoPhaseMeterConfig {
        low_band_crossover_hz: 600.0,
        ..StereoPhaseMeterConfig::default()
    };
    assert!(matches!(
        StereoPhaseMeterDsp::new(bad_xover),
        Err(StereoPhaseMeterError::InvalidLowBandCrossover { .. })
    ));

    let bad_floor = StereoPhaseMeterConfig {
        silence_floor_dbfs: -5.0,
        ..StereoPhaseMeterConfig::default()
    };
    assert!(matches!(
        StereoPhaseMeterDsp::new(bad_floor),
        Err(StereoPhaseMeterError::InvalidSilenceFloor { .. })
    ));

    let bad_thresh = StereoPhaseMeterConfig {
        low_phase_warn_threshold: 0.1,
        low_phase_critical_threshold: 0.2,
        ..StereoPhaseMeterConfig::default()
    };
    assert!(matches!(
        StereoPhaseMeterDsp::new(bad_thresh),
        Err(StereoPhaseMeterError::InvalidCancellationThresholds { .. })
    ));

    let bad_hold = StereoPhaseMeterConfig {
        cancellation_hold_ms: 0.2,
        ..StereoPhaseMeterConfig::default()
    };
    assert!(matches!(
        StereoPhaseMeterDsp::new(bad_hold),
        Err(StereoPhaseMeterError::InvalidCancellationHold { .. })
    ));

    let bad_decim = StereoPhaseMeterConfig {
        goniometer_decimation: 0,
        ..StereoPhaseMeterConfig::default()
    };
    assert!(matches!(
        StereoPhaseMeterDsp::new(bad_decim),
        Err(StereoPhaseMeterError::InvalidGoniometerDecimation { .. })
    ));

    assert_eq!(default_low_band_crossover_hz(), 150.0);
    assert_eq!(
        StereoPhaseMeterError::InvalidSampleRate {
            sample_rate_hz: 0.0
        }
        .diagnostic_code(),
        "无效采样率"
    );
}

#[test]
fn in_phase_mono_signal_reports_plus_one_correlation_and_zero_width() {
    let config = StereoPhaseMeterConfig {
        sample_rate_hz: 48_000.0,
        correlation_window_ms: 50.0,
        ..StereoPhaseMeterConfig::default()
    };
    let mut meter = build_meter(config);
    feed_sine_pair(&mut meter, 440.0, 48_000.0, 0.5, 0.5, 0.0, 12_000);

    let snap = meter.snapshot();
    assert!(!snap.is_silence_gated);
    assert!(snap.full_band_correlation > 0.99);
    assert!(snap.lr_balance.abs() < 0.01);
    assert!(snap.lr_balance_db.abs() < 0.1);
    assert!(snap.ms_width_ratio < 0.01);
    assert_eq!(snap.low_band_risk, PhaseCancellationRisk::Safe);
    assert_eq!(snap.processed_frames, 12_000);
    assert!(snap.diagnostic_summary().contains("正常"));
}

#[test]
fn anti_phase_full_band_signal_reports_minus_one_correlation_and_max_width() {
    let config = StereoPhaseMeterConfig {
        sample_rate_hz: 48_000.0,
        correlation_window_ms: 50.0,
        ..StereoPhaseMeterConfig::default()
    };
    let mut meter = build_meter(config);
    feed_sine_pair(
        &mut meter,
        1_000.0,
        48_000.0,
        0.5,
        0.5,
        core::f64::consts::PI,
        12_000,
    );

    let snap = meter.snapshot();
    assert!(!snap.is_silence_gated);
    assert!(snap.full_band_correlation < -0.99);
    assert!(snap.high_band_correlation < -0.98);
    assert!(snap.ms_width_ratio > 0.99);
    assert!(snap.min_full_band_correlation < -0.99);
    assert!(snap.diagnostic_summary().contains("负值"));
}

#[test]
fn quadrature_signal_reports_near_zero_correlation_and_half_width() {
    let config = StereoPhaseMeterConfig {
        sample_rate_hz: 48_000.0,
        correlation_window_ms: 50.0,
        ..StereoPhaseMeterConfig::default()
    };
    let mut meter = build_meter(config);
    feed_sine_pair(
        &mut meter,
        500.0,
        48_000.0,
        0.5,
        0.5,
        core::f64::consts::FRAC_PI_2,
        16_000,
    );

    let snap = meter.snapshot();
    assert!(!snap.is_silence_gated);
    assert!(snap.full_band_correlation.abs() < 0.05);
    assert!((snap.ms_width_ratio - 0.5).abs() < 0.05);
}

#[test]
fn low_band_cancellation_triggers_critical_risk_even_with_in_phase_highs() {
    let config = StereoPhaseMeterConfig {
        sample_rate_hz: 48_000.0,
        correlation_window_ms: 60.0,
        low_band_crossover_hz: 150.0,
        cancellation_hold_ms: 30.0,
        ..StereoPhaseMeterConfig::default()
    };
    let mut meter = build_meter(config);

    let sr = 48_000.0;
    let w_low = 2.0 * core::f64::consts::PI * 60.0 / sr;
    let w_high = 2.0 * core::f64::consts::PI * 2_000.0 / sr;
    let mut i = 0;
    while i < 24_000 {
        let (_, bass) = cos_sin_f64(w_low * (i as f64));
        let (_, treble) = cos_sin_f64(w_high * (i as f64));
        let left = (0.35 * bass + 0.5 * treble) as f32;
        let right = (-0.35 * bass + 0.5 * treble) as f32;
        meter.process_frame(left, right);
        i += 1;
    }

    let snap = meter.snapshot();
    assert!(!snap.is_low_band_silence_gated);
    assert!(snap.low_band_correlation < -0.95);
    assert!(snap.high_band_correlation > 0.95);
    assert!(snap.low_band_mono_loss_db > 15.0);
    assert_eq!(snap.low_band_risk, PhaseCancellationRisk::Critical);
    assert!(snap.low_band_cancellation_events >= 1);
    assert!(snap.diagnostic_summary().contains("严重告警"));
    assert!(snap.low_band_risk.diagnostic_label().contains("严重"));
}

#[test]
fn silence_gate_prevents_jumps_when_signal_drops_below_noise_floor() {
    let config = StereoPhaseMeterConfig {
        sample_rate_hz: 48_000.0,
        correlation_window_ms: 30.0,
        silence_floor_dbfs: -50.0,
        ..StereoPhaseMeterConfig::default()
    };
    let mut meter = build_meter(config);
    feed_sine_pair(&mut meter, 440.0, 48_000.0, 0.5, 0.5, 0.0, 8_000);
    let active_snap = meter.snapshot();
    assert!(!active_snap.is_silence_gated);
    assert!(active_snap.full_band_correlation > 0.99);

    feed_sine_pair(
        &mut meter,
        440.0,
        48_000.0,
        1.0e-5,
        1.0e-5,
        core::f64::consts::PI,
        24_000,
    );
    let silent_snap = meter.snapshot();
    assert!(silent_snap.is_silence_gated);
    assert!(silent_snap.full_band_correlation > 0.90);
    assert!(silent_snap.diagnostic_summary().contains("静音门限保护"));
}

#[test]
fn lr_balance_detects_left_and_right_energy_skew() {
    let config = StereoPhaseMeterConfig {
        sample_rate_hz: 48_000.0,
        correlation_window_ms: 40.0,
        ..StereoPhaseMeterConfig::default()
    };
    let mut meter = build_meter(config);
    feed_sine_pair(&mut meter, 440.0, 48_000.0, 0.6, 0.0, 0.0, 10_000);
    let left_snap = meter.snapshot();
    assert!(left_snap.lr_balance < -0.99);
    assert!(left_snap.lr_balance_db <= -59.0);
    assert!(left_snap.full_band_correlation.abs() < 0.01);

    meter.reset();
    feed_sine_pair(&mut meter, 440.0, 48_000.0, 0.0, 0.6, 0.0, 10_000);
    let right_snap = meter.snapshot();
    assert!(right_snap.lr_balance > 0.99);
    assert!(right_snap.lr_balance_db >= 59.0);
}

#[test]
fn block_apis_handle_valid_and_invalid_inputs_and_goniometer_ring() {
    let config = StereoPhaseMeterConfig {
        goniometer_decimation: 2,
        ..StereoPhaseMeterConfig::default()
    };
    let mut meter = build_meter(config);

    let mismatch = meter.process_stereo_block(&[0.1, 0.2], &[0.1]);
    assert!(matches!(
        mismatch,
        Err(StereoPhaseMeterError::ChannelLengthMismatch {
            left_len: 2,
            right_len: 1
        })
    ));

    let odd_interleaved = meter.process_interleaved_block(&[0.1, 0.2, 0.3]);
    assert!(matches!(
        odd_interleaved,
        Err(StereoPhaseMeterError::InterleavedLengthNotEven { len: 3 })
    ));

    let mut interleaved = [0.0_f32; 600];
    let mut i = 0;
    while i < 300 {
        interleaved[i * 2] = 0.5;
        interleaved[i * 2 + 1] = -0.5;
        i += 1;
    }
    let block_result = meter.process_interleaved_block(&interleaved);
    assert!(block_result.is_ok());

    let mut points = [GoniometerPoint::default(); 128];
    let copied = meter.copy_goniometer_points(&mut points);
    assert_eq!(copied, goniometer_ring_capacity());
    assert!(points[copied - 1].side_x > 0.7);
    assert!(points[copied - 1].mid_y.abs() < 0.01);
}

#[test]
fn nan_and_inf_samples_are_sanitized_without_corrupting_state() {
    let mut meter = build_meter(StereoPhaseMeterConfig::default());
    meter.process_frame(f32::NAN, f32::INFINITY);
    meter.process_frame(f32::NEG_INFINITY, f32::NAN);
    feed_sine_pair(&mut meter, 440.0, 48_000.0, 0.4, 0.4, 0.0, 12_000);

    let snap = meter.snapshot();
    assert!(snap.full_band_correlation.is_finite());
    assert!(snap.low_band_correlation.is_finite());
    assert!(snap.lr_balance.is_finite());
    assert!(snap.ms_width_ratio.is_finite());
    assert!(snap.full_band_correlation > 0.98);

    meter.reset_peak_holds();
    let after_peak_reset = meter.snapshot();
    assert!(after_peak_reset.min_full_band_correlation > 0.98);
}
