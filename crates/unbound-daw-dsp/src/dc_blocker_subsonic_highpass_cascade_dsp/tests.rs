use super::{
    CascadeConfig, CascadeError, DcBlockerSubsonicCascade, HighpassSlope,
    StereoDcBlockerSubsonicCascade, abs_f64, sin_cos_f64,
};

fn build_default(slope: HighpassSlope) -> DcBlockerSubsonicCascade {
    let config = CascadeConfig {
        subsonic_slope: slope,
        ..CascadeConfig::default()
    };
    match DcBlockerSubsonicCascade::new(config) {
        Ok(cascade) => cascade,
        Err(err) => assert_unreachable_err(err),
    }
}

fn assert_unreachable_err(err: CascadeError) -> ! {
    assert!(false, "初始化失败: {}", err);
    loop {}
}

fn measure_steady_rms(
    cascade: &mut DcBlockerSubsonicCascade,
    sample_rate_hz: f64,
    freq_hz: f64,
    amplitude: f64,
    warmup_samples: usize,
    measure_samples: usize,
) -> f64 {
    let omega = 2.0 * core::f64::consts::PI * freq_hz / sample_rate_hz;
    let mut sum_sq = 0.0;
    let total = warmup_samples + measure_samples;
    for i in 0..total {
        let (s, _) = sin_cos_f64(omega * (i as f64));
        let y = cascade.process_sample_f64(amplitude * s);
        if i >= warmup_samples {
            sum_sq += y * y;
        }
    }
    let mean_sq = sum_sq / (measure_samples as f64);
    mean_sq.sqrt()
}

#[test]
fn validation_rejects_out_of_range_and_non_finite_configs() {
    let mut cfg = CascadeConfig::default();
    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(
        DcBlockerSubsonicCascade::new(cfg).err(),
        Some(CascadeError::InvalidSampleRate)
    );

    let mut cfg = CascadeConfig::default();
    cfg.dc_cutoff_hz = 0.5;
    assert_eq!(
        DcBlockerSubsonicCascade::new(cfg).err(),
        Some(CascadeError::InvalidDcCutoff)
    );

    let mut cfg = CascadeConfig::default();
    cfg.subsonic_cutoff_hz = 80.0;
    assert_eq!(
        DcBlockerSubsonicCascade::new(cfg).err(),
        Some(CascadeError::InvalidSubsonicCutoff)
    );

    let mut cfg = CascadeConfig::default();
    cfg.smoothing_ms = -1.0;
    assert_eq!(
        DcBlockerSubsonicCascade::new(cfg).err(),
        Some(CascadeError::InvalidSmoothingTime)
    );

    let mut cfg = CascadeConfig::default();
    cfg.meter_time_constant_ms = 2.0;
    assert_eq!(
        DcBlockerSubsonicCascade::new(cfg).err(),
        Some(CascadeError::InvalidMeterTimeConstant)
    );

    let mut cfg = CascadeConfig::default();
    cfg.subsonic_cutoff_hz = f64::NAN;
    assert_eq!(
        DcBlockerSubsonicCascade::new(cfg).err(),
        Some(CascadeError::NonFiniteParameter)
    );

    assert!(CascadeError::InvalidSampleRate.message().contains("采样率"));
    assert!(CascadeError::InvalidDcCutoff.message().contains("直流"));
    assert!(
        CascadeError::InvalidSubsonicCutoff
            .message()
            .contains("次声波")
    );
}

#[test]
fn dc_blocker_eliminates_constant_offset_and_meters_rejection() {
    let mut cascade = build_default(HighpassSlope::Bypass);
    let dc_input = 0.25;
    let mut last_out = dc_input;
    for _ in 0..48_000 {
        last_out = cascade.process_sample_f64(dc_input);
    }
    assert!(abs_f64(last_out) < 1.0e-5, "直流输出残差过大: {last_out}");
    let meter = cascade.meter_snapshot();
    assert!(abs_f64(meter.input_dc_linear - dc_input) < 1.0e-3);
    assert!(abs_f64(meter.output_dc_linear) < 1.0e-3);
    assert!(meter.dc_rejection_db > 40.0);
}

#[test]
fn highpass_slopes_match_expected_subsonic_attenuation() {
    let sr = 48_000.0;
    let fc = 30.0;
    let test_freq = 15.0;
    let in_rms = 1.0 / core::f64::consts::SQRT_2;

    let mut hp12 = match DcBlockerSubsonicCascade::new(CascadeConfig {
        sample_rate_hz: sr,
        dc_blocker_enabled: false,
        subsonic_slope: HighpassSlope::Slope12DbPerOct,
        subsonic_cutoff_hz: fc,
        ..CascadeConfig::default()
    }) {
        Ok(c) => c,
        Err(err) => assert_unreachable_err(err),
    };
    let rms12 = measure_steady_rms(&mut hp12, sr, test_freq, 1.0, 24_000, 12_000);
    let db12 = 20.0 * (rms12 / in_rms).log10();
    assert!(
        abs_f64(db12 - (-12.3)) < 1.0,
        "二阶 12 dB/oct 衰减异常: {db12} dB"
    );

    let mut hp24 = match DcBlockerSubsonicCascade::new(CascadeConfig {
        sample_rate_hz: sr,
        dc_blocker_enabled: false,
        subsonic_slope: HighpassSlope::Slope24DbPerOct,
        subsonic_cutoff_hz: fc,
        ..CascadeConfig::default()
    }) {
        Ok(c) => c,
        Err(err) => assert_unreachable_err(err),
    };
    let rms24 = measure_steady_rms(&mut hp24, sr, test_freq, 1.0, 24_000, 12_000);
    let db24 = 20.0 * (rms24 / in_rms).log10();
    assert!(
        abs_f64(db24 - (-24.1)) < 1.2,
        "四阶 24 dB/oct 衰减异常: {db24} dB"
    );
}

#[test]
fn passband_1khz_gain_is_transparent_near_unity() {
    let sr = 48_000.0;
    let mut cascade = build_default(HighpassSlope::Slope24DbPerOct);
    let in_rms = 1.0 / core::f64::consts::SQRT_2;
    let out_rms = measure_steady_rms(&mut cascade, sr, 1_000.0, 1.0, 4_800, 4_800);
    let db = 20.0 * (out_rms / in_rms).log10();
    assert!(abs_f64(db) < 0.05, "1 kHz 通带增益偏移过大: {db} dB");
}

#[test]
fn high_sample_rate_5hz_pole_remains_stable_without_drift() {
    let sr = 192_000.0;
    let mut cascade = match DcBlockerSubsonicCascade::new(CascadeConfig {
        sample_rate_hz: sr,
        dc_blocker_enabled: true,
        dc_cutoff_hz: 5.0,
        subsonic_slope: HighpassSlope::Bypass,
        ..CascadeConfig::default()
    }) {
        Ok(c) => c,
        Err(err) => assert_unreachable_err(err),
    };
    let pole = cascade.dc_blocker_pole();
    assert!(pole > 0.999 && pole < 1.0);
    for _ in 0..96_000 {
        let y = cascade.process_sample_f64(0.1);
        assert!(y.is_finite());
    }
    for _ in 0..96_000 {
        let y = cascade.process_sample_f64(0.0);
        assert!(y.is_finite());
    }
    let final_y = cascade.process_sample_f64(0.0);
    assert!(abs_f64(final_y) < 1.0e-2);
}

#[test]
fn smoothed_cutoff_switch_is_click_free() {
    let sr = 48_000.0;
    let mut cascade = build_default(HighpassSlope::Slope24DbPerOct);
    let omega = 2.0 * core::f64::consts::PI * 80.0 / sr;
    let mut prev = 0.0;
    let mut max_step = 0.0;

    for i in 0..8_000 {
        if i == 2_000 {
            assert!(cascade.set_subsonic_cutoff_hz(55.0).is_ok());
        }
        let (s, _) = sin_cos_f64(omega * (i as f64));
        let y = cascade.process_sample_f64(0.5 * s);
        if i > 1_000 {
            let step = abs_f64(y - prev);
            if step > max_step {
                max_step = step;
            }
        }
        prev = y;
    }
    assert!(max_step < 0.05, "频率平滑切换出现过大瞬态跳变: {max_step}");
    let meter = cascade.meter_snapshot();
    assert!(abs_f64(meter.active_subsonic_cutoff_hz - 55.0) < 0.5);
}

#[test]
fn non_finite_input_is_sanitized_and_counted() {
    let mut cascade = build_default(HighpassSlope::Slope24DbPerOct);
    let _ = cascade.process_sample_f64(0.2);
    let y_nan = cascade.process_sample_f64(f64::NAN);
    let y_inf = cascade.process_sample_f64(f64::INFINITY);
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert_eq!(cascade.meter_snapshot().non_finite_samples, 2);
}

#[test]
fn stereo_processor_tracks_independent_channels_and_slope_labels() {
    let mut stereo = match StereoDcBlockerSubsonicCascade::new(CascadeConfig::default()) {
        Ok(s) => s,
        Err(err) => assert_unreachable_err(err),
    };
    for _ in 0..24_000 {
        let (l, r) = stereo.process_frame_f64(0.4, -0.2);
        assert!(l.is_finite() && r.is_finite());
    }
    assert!(stereo.left_meter().input_dc_linear > 0.35);
    assert!(stereo.right_meter().input_dc_linear < -0.15);
    assert!(abs_f64(stereo.left_meter().output_dc_linear) < 1.0e-2);
    assert!(abs_f64(stereo.right_meter().output_dc_linear) < 1.0e-2);
    assert_eq!(HighpassSlope::Bypass.stage_count(), 0);
    assert_eq!(HighpassSlope::Slope12DbPerOct.stage_count(), 1);
    assert_eq!(HighpassSlope::Slope24DbPerOct.stage_count(), 2);
    assert!(HighpassSlope::Slope24DbPerOct.label().contains("四阶"));
}
