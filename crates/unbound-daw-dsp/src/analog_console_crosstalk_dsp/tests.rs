use super::*;

#[test]
fn test_config_validation_and_chinese_errors() {
    let cfg = CrosstalkConfig::default_with_rate(48000.0);
    assert!(cfg.is_ok());

    let bad_rate = CrosstalkConfig::default_with_rate(1000.0);
    assert_eq!(bad_rate, Err(CrosstalkError::InvalidSampleRate));
    assert!(
        CrosstalkError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut bad_iso = cfg.clone().ok().unwrap_or(CrosstalkConfig {
        sample_rate_hz: 48000.0,
        isolation_db: 60.0,
        left_to_right_trim_db: 0.0,
        right_to_left_trim_db: 0.0,
        topology: CrosstalkTopology::CapacitiveHighFreq,
        corner_freq_hz: 1800.0,
        flux_coupling: 0.15,
        flux_saturation: 0.35,
        invert_bleed_polarity: false,
        smoothing_ms: 15.0,
        mix: 1.0,
        bypassed: false,
    });
    bad_iso.isolation_db = 5.0;
    assert_eq!(bad_iso.validate(), Err(CrosstalkError::InvalidIsolationDb));
}

#[test]
fn test_symmetric_isolation_crosstalk() {
    let mut cfg = CrosstalkConfig {
        sample_rate_hz: 48000.0,
        isolation_db: 40.0,
        left_to_right_trim_db: 0.0,
        right_to_left_trim_db: 0.0,
        topology: CrosstalkTopology::FlatBusLeak,
        corner_freq_hz: 1000.0,
        flux_coupling: 0.0,
        flux_saturation: 0.0,
        invert_bleed_polarity: false,
        smoothing_ms: 0.0,
        mix: 1.0,
        bypassed: false,
    };
    let mut dsp_lr = match AnalogConsoleCrosstalkDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let (_ol, or) = dsp_lr.process_frame(1.0, 0.0);
    cfg.isolation_db = 40.0;
    let mut dsp_rl = match AnalogConsoleCrosstalkDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let (ol2, _or2) = dsp_rl.process_frame(0.0, 1.0);
    assert!((or - ol2).abs() < 1.0e-6);
    assert!(or > 0.008 && or < 0.012);
}

#[test]
fn test_bypass_and_sanitize_non_finite() {
    let mut cfg = match CrosstalkConfig::default_with_rate(48000.0) {
        Ok(c) => c,
        Err(_) => return,
    };
    cfg.bypassed = true;
    let mut dsp = match AnalogConsoleCrosstalkDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let (l, r) = dsp.process_frame(f32::NAN, f32::INFINITY);
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.0);
    assert_eq!(dsp.telemetry().sanitized_samples, 2);
}

#[test]
fn test_flux_coupling_and_block_processing() {
    let cfg = CrosstalkConfig {
        sample_rate_hz: 48000.0,
        isolation_db: 60.0,
        left_to_right_trim_db: 0.0,
        right_to_left_trim_db: 0.0,
        topology: CrosstalkTopology::InductiveMidHigh,
        corner_freq_hz: 2000.0,
        flux_coupling: 0.8,
        flux_saturation: 1.5,
        invert_bleed_polarity: false,
        smoothing_ms: 0.0,
        mix: 1.0,
        bypassed: false,
    };
    let mut dsp = match AnalogConsoleCrosstalkDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut left = [0.8_f32; 64];
    let mut right = [0.0_f32; 64];
    dsp.process_block(&mut left, &mut right);
    assert!(dsp.telemetry().frames_processed == 64);
    assert!(dsp.telemetry().peak_bleed_right > 0.0);
}

#[test]
fn test_high_freq_gain_factor_monotonic() {
    let g_low = estimate_high_freq_gain_factor(48000.0, 2000.0, 200.0);
    let g_high = estimate_high_freq_gain_factor(48000.0, 2000.0, 12000.0);
    assert!(g_high > g_low);
}
