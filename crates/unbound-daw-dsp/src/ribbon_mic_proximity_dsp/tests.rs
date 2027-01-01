use super::*;

fn measure_sine_rms(
    processor: &mut RibbonMicProximityProcessor,
    sample_rate_hz: f32,
    freq_hz: f32,
    total_frames: usize,
    skip_frames: usize,
) -> f32 {
    let mut sum_sq = 0.0f64;
    let mut count = 0usize;
    let mut i = 0usize;
    while i < total_frames {
        let phase = 2.0 * PI_F64 * (freq_hz as f64) * (i as f64) / (sample_rate_hz as f64);
        let input = (0.25 * sin_f64(phase)) as f32;
        let out = processor.process_sample(input) as f64;
        if i >= skip_frames {
            sum_sq += out * out;
            count += 1;
        }
        i += 1;
    }
    if count == 0 {
        0.0
    } else {
        sqrt_f64(sum_sq / (count as f64)) as f32
    }
}

#[test]
fn validates_config_boundaries_and_chinese_errors() {
    let mut cfg = RibbonMicConfig::vocal_close_compensate(48_000.0);
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    let err = cfg.validate();
    assert_eq!(err, Err(RibbonMicError::InvalidSampleRate));
    assert!(
        RibbonMicError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = RibbonMicConfig::vocal_close_compensate(48_000.0);
    cfg.distance_m = 0.001;
    assert_eq!(cfg.validate(), Err(RibbonMicError::InvalidDistance));
    assert!(
        RibbonMicError::InvalidDistance
            .message_zh()
            .contains("距离")
    );

    cfg = RibbonMicConfig::vocal_close_compensate(48_000.0);
    cfg.mix = 1.5;
    assert_eq!(cfg.validate(), Err(RibbonMicError::InvalidMix));
    assert!(RibbonMicError::InvalidMix.message_zh().contains("混合"));

    cfg = RibbonMicConfig::vocal_close_compensate(48_000.0);
    cfg.transformer_drive_db = -1.0;
    assert_eq!(cfg.validate(), Err(RibbonMicError::InvalidDriveDb));

    cfg = RibbonMicConfig::vocal_close_compensate(48_000.0);
    cfg.smoothing_ms = 500.0;
    assert_eq!(cfg.validate(), Err(RibbonMicError::InvalidSmoothingMs));

    cfg = RibbonMicConfig::vocal_close_compensate(48_000.0);
    cfg.high_tilt_db = 30.0;
    assert_eq!(cfg.validate(), Err(RibbonMicError::InvalidGainDb));

    cfg = RibbonMicConfig::vocal_close_compensate(48_000.0);
    cfg.air_hz = 19_000.0;
    assert_eq!(cfg.validate(), Err(RibbonMicError::InvalidFrequencyRange));
}

#[test]
fn proximity_boost_scales_with_distance_and_pattern() {
    let close_fig8 = theoretical_proximity_boost_db(0.08, 0.80, 100.0, PolarPattern::Figure8);
    let far_fig8 = theoretical_proximity_boost_db(0.40, 0.80, 100.0, PolarPattern::Figure8);
    let close_cardioid = theoretical_proximity_boost_db(0.08, 0.80, 100.0, PolarPattern::Cardioid);
    assert!(close_fig8 > far_fig8);
    assert!(close_fig8 > close_cardioid);
    assert!(far_fig8 > 0.0);
}

#[test]
fn compensate_attenuates_low_and_restores_high() {
    let sr = 48_000.0;
    let cfg = RibbonMicConfig::vocal_close_compensate(sr);
    let mut low_proc = match RibbonMicProximityProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut high_proc = match RibbonMicProximityProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut ref_low = cfg;
    ref_low.bypassed = true;
    let mut bypass_low = match RibbonMicProximityProcessor::new(ref_low) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };

    let low_rms = measure_sine_rms(&mut low_proc, sr, 90.0, 6_000, 2_000);
    let bypass_low_rms = measure_sine_rms(&mut bypass_low, sr, 90.0, 6_000, 2_000);
    let high_rms = measure_sine_rms(&mut high_proc, sr, 9_500.0, 6_000, 2_000);
    let bypass_high_rms = measure_sine_rms(&mut bypass_low, sr, 9_500.0, 6_000, 2_000);

    assert!(low_rms < bypass_low_rms);
    assert!(high_rms > bypass_high_rms);
}

#[test]
fn simulate_boosts_low_and_attenuates_high() {
    let sr = 48_000.0;
    let cfg = RibbonMicConfig::vintage_ribbon_simulate(sr);
    let mut low_proc = match RibbonMicProximityProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut high_proc = match RibbonMicProximityProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut bypass_cfg = cfg;
    bypass_cfg.bypassed = true;
    let mut bypass_proc = match RibbonMicProximityProcessor::new(bypass_cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };

    let low_rms = measure_sine_rms(&mut low_proc, sr, 100.0, 6_000, 2_000);
    let bypass_low_rms = measure_sine_rms(&mut bypass_proc, sr, 100.0, 6_000, 2_000);
    let high_rms = measure_sine_rms(&mut high_proc, sr, 10_000.0, 6_000, 2_000);
    let bypass_high_rms = measure_sine_rms(&mut bypass_proc, sr, 10_000.0, 6_000, 2_000);

    assert!(low_rms > bypass_low_rms);
    assert!(high_rms < bypass_high_rms);
}

#[test]
fn sanitizes_non_finite_and_tracks_bypass() {
    let cfg = RibbonMicConfig::vocal_close_compensate(48_000.0);
    let mut proc = match RibbonMicProximityProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let y_nan = proc.process_sample(f32::NAN);
    let y_inf = proc.process_sample(f32::INFINITY);
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert!(proc.telemetry().sanitized_non_finite >= 2);

    proc.set_bypassed(true);
    let out = proc.process_sample(0.25);
    assert!((out - 0.25).abs() < 1.0e-6);
    assert_eq!(proc.telemetry().bypass_frames, 1);
}

#[test]
fn stereo_processing_checks_length_and_matched_blend() {
    let mut cfg = RibbonMicConfig::vocal_close_compensate(48_000.0);
    cfg.mode = ProximityMode::MatchedBlend;
    let mut proc = match RibbonMicProximityProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let mut left = [0.1f32, -0.1, 0.2, -0.2];
    let mut short_right = [0.1f32, -0.1];
    assert_eq!(
        proc.process_stereo_in_place(&mut left, &mut short_right),
        Err(RibbonMicError::StereoLengthMismatch)
    );

    let mut right = [0.1f32, -0.1, 0.2, -0.2];
    assert!(proc.process_stereo_in_place(&mut left, &mut right).is_ok());
    assert_eq!(proc.telemetry().processed_frames, 4);
    assert!(proc.telemetry().effective_proximity_db > 0.0);
    assert!((left[0] - right[0]).abs() < 1.0e-6);
}

#[test]
fn distance_update_changes_effective_proximity_gain() {
    let cfg = RibbonMicConfig::vocal_close_compensate(48_000.0);
    let mut proc = match RibbonMicProximityProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    let initial_db = proc.telemetry().effective_proximity_db;
    assert!(proc.set_distance_m(0.45).is_ok());
    let updated_db = proc.telemetry().effective_proximity_db;
    assert!(abs_f32(updated_db) < abs_f32(initial_db));
    assert_eq!(
        proc.set_distance_m(10.0),
        Err(RibbonMicError::InvalidDistance)
    );
}
