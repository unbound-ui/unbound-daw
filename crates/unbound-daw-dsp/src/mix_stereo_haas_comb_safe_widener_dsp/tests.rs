use super::{CombSafeHaasWidener, CombSafeMode, HaasDelayedSide, WidenerConfig, WidenerError};

const TEST_TWO_PI: f64 = 6.283_185_307_179_586;

#[test]
fn config_validation_rejects_invalid_ranges() {
    let mut cfg = WidenerConfig::default_48k();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4_000.0;
    assert_eq!(cfg.validate(), Err(WidenerError::InvalidSampleRate));

    cfg = WidenerConfig::default_48k();
    cfg.sample_rate_hz = f64::NAN;
    assert_eq!(cfg.validate(), Err(WidenerError::InvalidSampleRate));

    cfg = WidenerConfig::default_48k();
    cfg.mono_low_crossover_hz = 10.0;
    assert_eq!(cfg.validate(), Err(WidenerError::InvalidCrossoverHz));

    cfg = WidenerConfig::default_48k();
    cfg.haas_delay_ms = 55.0;
    assert_eq!(cfg.validate(), Err(WidenerError::InvalidHaasDelayMs));

    cfg = WidenerConfig::default_48k();
    cfg.width = 3.0;
    assert_eq!(cfg.validate(), Err(WidenerError::InvalidWidth));

    cfg = WidenerConfig::default_48k();
    cfg.output_trim_db = -30.0;
    assert_eq!(cfg.validate(), Err(WidenerError::InvalidTrimDb));

    cfg = WidenerConfig::default_48k();
    cfg.correlation_guard_threshold = 1.5;
    assert_eq!(
        cfg.validate(),
        Err(WidenerError::InvalidCorrelationThreshold)
    );

    cfg = WidenerConfig::default_48k();
    cfg.decorrelation_amount = -0.1;
    assert_eq!(
        cfg.validate(),
        Err(WidenerError::InvalidDecorrelationAmount)
    );

    cfg = WidenerConfig::default_48k();
    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(WidenerError::InvalidMix));
}

#[test]
fn error_messages_are_chinese() {
    let errors = [
        WidenerError::InvalidSampleRate,
        WidenerError::InvalidCrossoverHz,
        WidenerError::InvalidHaasDelayMs,
        WidenerError::InvalidWidth,
        WidenerError::InvalidTrimDb,
        WidenerError::InvalidCorrelationThreshold,
        WidenerError::InvalidDecorrelationAmount,
        WidenerError::InvalidMix,
        WidenerError::ChannelLengthMismatch,
    ];
    for err in errors {
        let text = format!("{err}");
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn channel_length_mismatch_returns_error() {
    let mut dsp = match CombSafeHaasWidener::new(WidenerConfig::default_48k()) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut left = [0.1, 0.2, 0.3];
    let mut right = [0.1, 0.2];
    let res = dsp.process_block(&mut left, &mut right);
    assert_eq!(res, Err(WidenerError::ChannelLengthMismatch));
}

#[test]
fn mono_low_preserve_keeps_sub_bass_centered() {
    let mut cfg = WidenerConfig::default_48k();
    cfg.comb_safe_mode = CombSafeMode::MonoLowPreserve;
    cfg.mono_low_crossover_hz = 180.0;
    cfg.haas_delay_ms = 14.0;
    cfg.width = 1.6;

    let mut dsp = match CombSafeHaasWidener::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };

    let freq = 55.0;
    let sr = cfg.sample_rate_hz;
    let total = 4800usize;
    let mut side_acc = 0.0;
    let mut mid_acc = 0.0;
    let mut i = 0usize;
    while i < total {
        let x = 0.4 * (TEST_TWO_PI * freq * i as f64 / sr).sin();
        let (ol, or) = dsp.process_frame(x, x);
        if i >= 2400 {
            let m = 0.5 * (ol + or);
            let s = 0.5 * (ol - or);
            mid_acc += m * m;
            side_acc += s * s;
        }
        i += 1;
    }
    assert!(mid_acc > 1.0);
    assert!(side_acc / mid_acc < 0.02);
}

#[test]
fn non_finite_inputs_are_sanitized_cleanly() {
    let mut dsp = match CombSafeHaasWidener::new(WidenerConfig::default_48k()) {
        Ok(d) => d,
        Err(_) => return,
    };
    let (ol, or) = dsp.process_frame(f64::NAN, f64::INFINITY);
    assert!(ol.is_finite());
    assert!(or.is_finite());
    assert_eq!(dsp.telemetry().non_finite_sanitized_count, 2);
}

#[test]
fn full_safe_reduces_comb_cancellation_on_out_of_phase_material() {
    let sr = 48_000.0;
    let mut cfg_off = WidenerConfig::default_48k();
    cfg_off.comb_safe_mode = CombSafeMode::Off;
    cfg_off.haas_delay_ms = 2.0;
    cfg_off.width = 2.0;
    cfg_off.delayed_side = HaasDelayedSide::Right;

    let mut cfg_safe = cfg_off;
    cfg_safe.comb_safe_mode = CombSafeMode::FullSafe;
    cfg_safe.correlation_guard_threshold = 0.2;
    cfg_safe.decorrelation_amount = 0.65;

    let mut dsp_off = match CombSafeHaasWidener::new(cfg_off) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut dsp_safe = match CombSafeHaasWidener::new(cfg_safe) {
        Ok(d) => d,
        Err(_) => return,
    };

    let freq = 500.0;
    let mut i = 0usize;
    while i < 7200 {
        let x = 0.5 * (TEST_TWO_PI * freq * i as f64 / sr).sin();
        let _ = dsp_off.process_frame(x, -x);
        let _ = dsp_safe.process_frame(x, -x);
        i += 1;
    }

    let t_off = dsp_off.telemetry();
    let t_safe = dsp_safe.telemetry();
    assert!(t_safe.guard_active);
    assert!(t_safe.effective_haas_mix < 0.99);
    assert!(t_safe.effective_width < cfg_off.width);
    assert!(t_safe.comb_risk_index <= t_off.comb_risk_index + 0.05);
}

#[test]
fn analytical_mono_cancellation_detects_notch() {
    let notch = CombSafeHaasWidener::estimate_mono_cancellation_db(1.0, 500.0);
    assert!(notch > 40.0);
    let peak = CombSafeHaasWidener::estimate_mono_cancellation_db(1.0, 1000.0);
    assert!(peak < 0.1);
}

#[test]
fn dry_mix_passes_input_unchanged() {
    let mut cfg = WidenerConfig::default_48k();
    cfg.mix = 0.0;
    let mut dsp = match CombSafeHaasWidener::new(cfg) {
        Ok(d) => d,
        Err(_) => return,
    };
    let (ol, or) = dsp.process_frame(0.32, -0.48);
    assert!((ol - 0.32).abs() < 1.0e-12);
    assert!((or + 0.48).abs() < 1.0e-12);
}

#[test]
fn reset_clears_telemetry_and_delay_state() {
    let mut dsp = match CombSafeHaasWidener::new(WidenerConfig::default_48k()) {
        Ok(d) => d,
        Err(_) => return,
    };
    let mut left = [0.25; 256];
    let mut right = [-0.15; 256];
    assert!(dsp.process_block(&mut left, &mut right).is_ok());
    assert_eq!(dsp.telemetry().processed_frames, 256);

    dsp.reset();
    assert_eq!(dsp.telemetry().processed_frames, 0);
    assert_eq!(dsp.telemetry().non_finite_sanitized_count, 0);
    let (ol, or) = dsp.process_frame(0.0, 0.0);
    assert!(ol.abs() < 1.0e-12);
    assert!(or.abs() < 1.0e-12);
}
