use super::{CombFilterConfig, CombFilterDsp, CombFilterError, StereoCombFilterDsp};

fn approx_eq(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() <= tol
}

#[test]
fn test_default_config_valid() {
    let cfg = CombFilterConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    assert!(approx_eq(cfg.delay_samples(), 480.0, 1.0e-3));
}

#[test]
fn test_config_validation_errors_zh() {
    let mut cfg = CombFilterConfig::default();
    cfg.sample_rate_hz = 1000.0;
    assert_eq!(cfg.validate(), Err(CombFilterError::InvalidSampleRate));
    assert!(
        CombFilterError::InvalidSampleRate
            .label_zh()
            .contains("采样率")
    );

    cfg = CombFilterConfig::default();
    cfg.delay_ms = 0.0;
    assert_eq!(cfg.validate(), Err(CombFilterError::InvalidDelayMs));
    assert!(
        CombFilterError::InvalidDelayMs
            .label_zh()
            .contains("延迟时间")
    );

    cfg = CombFilterConfig::default();
    cfg.delay_ms = 500.0;
    assert_eq!(cfg.validate(), Err(CombFilterError::InvalidDelayMs));

    cfg = CombFilterConfig::default();
    cfg.feedback_gain = 1.0;
    assert_eq!(cfg.validate(), Err(CombFilterError::InvalidFeedbackGain));
    assert!(
        CombFilterError::InvalidFeedbackGain
            .label_zh()
            .contains("反馈增益")
    );

    cfg = CombFilterConfig::default();
    cfg.damping = 1.0;
    assert_eq!(cfg.validate(), Err(CombFilterError::InvalidDamping));
    assert!(
        CombFilterError::InvalidDamping
            .label_zh()
            .contains("阻尼系数")
    );

    cfg = CombFilterConfig::default();
    cfg.mix = 1.2;
    assert_eq!(cfg.validate(), Err(CombFilterError::InvalidMix));
    assert!(CombFilterError::InvalidMix.label_zh().contains("干湿比"));
}

#[test]
fn test_impulse_response_exact_integer_delay() {
    let cfg = CombFilterConfig {
        sample_rate_hz: 10000.0,
        delay_ms: 0.4,
        feedback_gain: 0.5,
        damping: 0.0,
        mix: 1.0,
        polarity_invert: false,
        bypassed: false,
    };
    let mut dsp = match CombFilterDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut out = [0.0f32; 16];
    let mut inp = [0.0f32; 16];
    inp[0] = 1.0;

    assert_eq!(dsp.process_block(&inp, &mut out), Ok(()));
    assert!(approx_eq(out[0], 0.0, 1.0e-6));
    assert!(approx_eq(out[4], 1.0, 1.0e-6));
    assert!(approx_eq(out[8], 0.5, 1.0e-6));
    assert!(approx_eq(out[12], 0.25, 1.0e-6));
}

#[test]
fn test_damping_reduces_high_frequency_energy() {
    let base_cfg = CombFilterConfig {
        sample_rate_hz: 48000.0,
        delay_ms: 0.25,
        feedback_gain: 0.85,
        damping: 0.0,
        mix: 1.0,
        polarity_invert: false,
        bypassed: false,
    };
    let damp_cfg = CombFilterConfig {
        damping: 0.75,
        ..base_cfg
    };

    let mut dry_comb = match CombFilterDsp::new(base_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut damp_comb = match CombFilterDsp::new(damp_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut dry_energy = 0.0f32;
    let mut damp_energy = 0.0f32;
    for i in 0..256 {
        let x = if i % 2 == 0 { 0.5 } else { -0.5 };
        let y_dry = dry_comb.process_sample(x);
        let y_damp = damp_comb.process_sample(x);
        if i >= 64 {
            dry_energy += y_dry * y_dry;
            damp_energy += y_damp * y_damp;
        }
    }

    assert!(damp_energy < dry_energy);
}

#[test]
fn test_polarity_invert_flips_echo_sign() {
    let cfg = CombFilterConfig {
        sample_rate_hz: 10000.0,
        delay_ms: 0.3,
        feedback_gain: 0.6,
        damping: 0.0,
        mix: 1.0,
        polarity_invert: true,
        bypassed: false,
    };
    let mut dsp = match CombFilterDsp::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let mut out = [0.0f32; 10];
    let mut inp = [0.0f32; 10];
    inp[0] = 1.0;

    assert_eq!(dsp.process_block(&inp, &mut out), Ok(()));
    assert!(approx_eq(out[3], 1.0, 1.0e-6));
    assert!(approx_eq(out[6], -0.6, 1.0e-6));
    assert!(approx_eq(out[9], 0.36, 1.0e-6));
    let tel = dsp.telemetry();
    assert!(approx_eq(tel.effective_feedback, -0.6, 1.0e-6));
}

#[test]
fn test_non_finite_sanitization_and_bypass() {
    let mut dsp = CombFilterDsp::with_defaults();
    let y_nan = dsp.process_sample(f32::NAN);
    let y_inf = dsp.process_sample(f32::INFINITY);
    assert!(y_nan.is_finite());
    assert!(y_inf.is_finite());
    assert_eq!(dsp.telemetry().non_finite_input_count, 2);

    let mut cfg = dsp.config();
    cfg.bypassed = true;
    assert_eq!(dsp.set_config(cfg), Ok(()));
    let y_bp = dsp.process_sample(0.42);
    assert!(approx_eq(y_bp, 0.42, 1.0e-6));
}

#[test]
fn test_block_length_mismatch_and_in_place() {
    let mut dsp = CombFilterDsp::with_defaults();
    let inp = [0.1f32; 4];
    let mut out = [0.0f32; 3];
    assert_eq!(
        dsp.process_block(&inp, &mut out),
        Err(CombFilterError::InvalidBufferLength)
    );

    let mut buf = [0.5f32, 0.25, -0.25, 0.0];
    dsp.process_in_place(&mut buf);
    assert!(approx_eq(buf[0], 0.25, 1.0e-6));
}

#[test]
fn test_stereo_comb_filter_processing() {
    let left_cfg = CombFilterConfig {
        sample_rate_hz: 10000.0,
        delay_ms: 0.2,
        feedback_gain: 0.5,
        damping: 0.1,
        mix: 1.0,
        polarity_invert: false,
        bypassed: false,
    };
    let right_cfg = CombFilterConfig {
        delay_ms: 0.4,
        ..left_cfg
    };

    let mut stereo = match StereoCombFilterDsp::new(left_cfg, right_cfg) {
        Ok(s) => s,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let l_in = [1.0f32, 0.0, 0.0, 0.0, 0.0];
    let r_in = [1.0f32, 0.0, 0.0, 0.0, 0.0];
    let mut l_out = [0.0f32; 5];
    let mut r_out = [0.0f32; 5];
    assert_eq!(
        stereo.process_blocks(&l_in, &r_in, &mut l_out, &mut r_out),
        Ok(())
    );
    assert!(approx_eq(l_out[2], 1.0, 1.0e-6));
    assert!(approx_eq(r_out[2], 0.0, 1.0e-6));
    assert!(approx_eq(r_out[4], 1.0, 1.0e-6));

    stereo.reset();
    let (tl, tr) = stereo.telemetry();
    assert_eq!(tl.processed_samples, 0);
    assert_eq!(tr.processed_samples, 0);
}
