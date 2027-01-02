use super::{HaasError, HaasPrecedenceConfig, HaasPrecedenceProcessor};

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    let diff = a - b;
    let abs_diff = if diff < 0.0 { -diff } else { diff };
    abs_diff <= tol
}

fn sin_wave(phase: f32) -> f32 {
    let two_pi = 6.283_185_5;
    let pi = 3.141_592_7;
    let mut p = phase;
    while p > pi {
        p -= two_pi;
    }
    while p < -pi {
        p += two_pi;
    }
    let p2 = p * p;
    let term = p - (p * p2) * 0.166_666_67 + (p * p2 * p2) * 0.008_333_334;
    if term > 1.0 {
        1.0
    } else if term < -1.0 {
        -1.0
    } else {
        term
    }
}

#[test]
fn config_validation_rejects_out_of_range_with_chinese_errors() {
    let mut cfg = HaasPrecedenceConfig::default();
    cfg.sample_rate_hz = 1000.0;
    assert_eq!(cfg.validate(), Err(HaasError::InvalidSampleRate));
    assert!(HaasError::InvalidSampleRate.message().contains("采样率"));

    cfg = HaasPrecedenceConfig::default();
    cfg.delay_ms = 35.1;
    assert_eq!(cfg.validate(), Err(HaasError::InvalidDelayMs));
    assert!(HaasError::InvalidDelayMs.message().contains("哈斯延迟"));

    cfg = HaasPrecedenceConfig::default();
    cfg.pan = -1.2;
    assert_eq!(cfg.validate(), Err(HaasError::InvalidPan));
    assert!(HaasError::InvalidPan.message().contains("声像"));

    cfg = HaasPrecedenceConfig::default();
    cfg.mono_comb_suppress = 1.5;
    assert_eq!(cfg.validate(), Err(HaasError::InvalidStrength));

    cfg = HaasPrecedenceConfig::default();
    cfg.low_end_mono_hz = 600.0;
    assert_eq!(cfg.validate(), Err(HaasError::InvalidCrossoverHz));

    cfg = HaasPrecedenceConfig::default();
    cfg.wet_mix = -0.1;
    assert_eq!(cfg.validate(), Err(HaasError::InvalidWetMix));

    cfg = HaasPrecedenceConfig::default();
    cfg.level_comp_db = 18.0;
    assert_eq!(cfg.validate(), Err(HaasError::InvalidGainDb));
}

#[test]
fn precedence_delay_pan_shifts_correct_channel() {
    let cfg_left = HaasPrecedenceConfig {
        sample_rate_hz: 48000.0,
        delay_ms: 10.0,
        pan: -1.0,
        polarity_protect: false,
        mono_comb_suppress: 0.0,
        low_end_mono_hz: 80.0,
        wet_mix: 1.0,
        level_comp_db: 0.0,
    };
    let mut proc = match HaasPrecedenceProcessor::new(cfg_left) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let diag = proc.diagnostics();
    assert_eq!(diag.leading_channel, -1);
    assert!(approx_eq(diag.effective_left_delay_ms, 0.0, 0.01));
    assert!(approx_eq(diag.effective_right_delay_ms, 10.0, 0.05));

    let mut left_peak_idx: usize = 0;
    let mut right_peak_idx: usize = 0;
    let mut left_peak = 0.0_f32;
    let mut right_peak = 0.0_f32;
    let mut n: usize = 0;
    while n < 700 {
        let inp = if n == 0 { 1.0 } else { 0.0 };
        let (l, r) = match proc.process_sample(inp, inp) {
            Ok(v) => v,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        let al = if l < 0.0 { -l } else { l };
        let ar = if r < 0.0 { -r } else { r };
        if al > left_peak {
            left_peak = al;
            left_peak_idx = n;
        }
        if ar > right_peak {
            right_peak = ar;
            right_peak_idx = n;
        }
        n += 1;
    }
    assert_eq!(left_peak_idx, 0);
    assert_eq!(right_peak_idx, 480);
}

#[test]
fn right_pan_delays_left_channel() {
    let cfg = HaasPrecedenceConfig {
        sample_rate_hz: 48000.0,
        delay_ms: 5.0,
        pan: 1.0,
        polarity_protect: false,
        mono_comb_suppress: 0.0,
        low_end_mono_hz: 80.0,
        wet_mix: 1.0,
        level_comp_db: 0.0,
    };
    let proc = match HaasPrecedenceProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let diag = proc.diagnostics();
    assert_eq!(diag.leading_channel, 1);
    assert!(approx_eq(diag.effective_left_delay_ms, 5.0, 0.05));
    assert!(approx_eq(diag.effective_right_delay_ms, 0.0, 0.01));
}

#[test]
fn polarity_protection_detects_and_corrects_inverted_input() {
    let cfg = HaasPrecedenceConfig {
        sample_rate_hz: 48000.0,
        delay_ms: 0.0,
        pan: -0.5,
        polarity_protect: true,
        mono_comb_suppress: 0.7,
        low_end_mono_hz: 120.0,
        wet_mix: 1.0,
        level_comp_db: 0.0,
    };
    let mut proc = match HaasPrecedenceProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut n: usize = 0;
    while n < 1200 {
        let phase = (n as f32) * 0.12;
        let s = sin_wave(phase);
        if proc.process_sample(s, -s).is_err() {
            assert!(false);
            return;
        }
        n += 1;
    }
    let diag = proc.diagnostics();
    assert!(diag.polarity_inverted_secondary);
    assert!(diag.correlation < -0.4);
}

#[test]
fn mono_comb_suppression_engages_under_phase_cancellation() {
    let cfg = HaasPrecedenceConfig {
        sample_rate_hz: 48000.0,
        delay_ms: 0.5,
        pan: -1.0,
        polarity_protect: false,
        mono_comb_suppress: 1.0,
        low_end_mono_hz: 120.0,
        wet_mix: 1.0,
        level_comp_db: 0.0,
    };
    let mut proc = match HaasPrecedenceProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut n: usize = 0;
    while n < 1200 {
        let phase = (n as f32) * 6.283_185_5 * 1000.0 / 48000.0;
        let s = sin_wave(phase);
        if proc.process_sample(s, s).is_err() {
            assert!(false);
            return;
        }
        n += 1;
    }
    let diag = proc.diagnostics();
    assert!(diag.comb_suppression_amount > 0.1);
}

#[test]
fn block_processing_checks_length_and_non_finite() {
    let mut proc = HaasPrecedenceProcessor::default_48k();
    let mut l = [0.2_f32; 4];
    let mut r = [0.2_f32; 3];
    assert_eq!(
        proc.process_block(&mut l, &mut r),
        Err(HaasError::FrameLengthMismatch)
    );

    let res = proc.process_sample(f32::NAN, 0.0);
    assert_eq!(res, Err(HaasError::NonFiniteInput));
}

#[test]
fn reset_restores_initial_state() {
    let mut proc = HaasPrecedenceProcessor::default_48k();
    let mut n: usize = 0;
    while n < 200 {
        let _ = proc.process_sample(0.5, -0.5);
        n += 1;
    }
    proc.reset();
    let diag = proc.diagnostics();
    assert!(approx_eq(diag.correlation, 1.0, 1.0e-5));
    assert!(approx_eq(diag.comb_suppression_amount, 0.0, 1.0e-5));
    assert!(!diag.polarity_inverted_secondary);
}
