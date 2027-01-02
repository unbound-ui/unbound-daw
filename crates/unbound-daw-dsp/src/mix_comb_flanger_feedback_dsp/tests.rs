use super::{
    CombFlangerConfig, CombFlangerCore, CombFlangerError, FeedbackPolarity, InterpolationMode,
    StereoCombFlanger,
};

fn build_static_config(
    sample_rate_hz: f32,
    base_delay_ms: f32,
    feedback: f32,
    polarity: FeedbackPolarity,
    mix: f32,
    interpolation: InterpolationMode,
) -> CombFlangerConfig {
    CombFlangerConfig {
        sample_rate_hz,
        base_delay_ms,
        depth_ms: 0.0,
        lfo_rate_hz: 0.0,
        feedback,
        polarity,
        mix,
        lfo_phase_offset: 0.25,
        interpolation,
    }
}

#[test]
fn default_config_is_valid() {
    let cfg = CombFlangerConfig::new_default(48_000.0);
    assert!(cfg.is_ok());
    if let Ok(c) = cfg {
        assert_eq!(c.sample_rate_hz, 48_000.0);
        assert!(c.validate().is_ok());
    }
}

#[test]
fn invalid_configs_return_chinese_errors() {
    let mut bad_sr = match CombFlangerConfig::new_default(48_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    bad_sr.sample_rate_hz = 1_000.0;
    assert_eq!(bad_sr.validate(), Err(CombFlangerError::InvalidSampleRate));
    assert!(
        CombFlangerError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let mut bad_delay = match CombFlangerConfig::new_default(48_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    bad_delay.base_delay_ms = 0.01;
    assert_eq!(bad_delay.validate(), Err(CombFlangerError::InvalidDelayMs));

    let mut bad_fb = match CombFlangerConfig::new_default(48_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    bad_fb.feedback = 1.05;
    assert_eq!(bad_fb.validate(), Err(CombFlangerError::InvalidFeedback));

    let mut bad_mix = match CombFlangerConfig::new_default(48_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    bad_mix.mix = -0.1;
    assert_eq!(bad_mix.validate(), Err(CombFlangerError::InvalidMix));

    let mut bad_depth = match CombFlangerConfig::new_default(48_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    bad_depth.depth_ms = f32::NAN;
    assert_eq!(bad_depth.validate(), Err(CombFlangerError::InvalidDepthMs));

    let mut bad_rate = match CombFlangerConfig::new_default(48_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    bad_rate.lfo_rate_hz = 99.0;
    assert_eq!(bad_rate.validate(), Err(CombFlangerError::InvalidLfoRateHz));

    let mut bad_phase = match CombFlangerConfig::new_default(48_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    bad_phase.lfo_phase_offset = 1.5;
    assert_eq!(
        bad_phase.validate(),
        Err(CombFlangerError::InvalidPhaseOffset)
    );

    let mut overflow = match CombFlangerConfig::new_default(192_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    overflow.base_delay_ms = 12.0;
    overflow.depth_ms = 12.0;
    assert_eq!(
        overflow.validate(),
        Err(CombFlangerError::DelayExceedsBuffer)
    );
}

#[test]
fn pure_dry_mix_passes_input_unchanged() {
    let cfg = build_static_config(
        48_000.0,
        2.0,
        0.6,
        FeedbackPolarity::Positive,
        0.0,
        InterpolationMode::Linear,
    );
    let mut core = match CombFlangerCore::new(cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let inputs = [0.25_f32, -0.5, 0.75, 0.0, -0.125];
    let mut outputs = [0.0_f32; 5];
    assert!(core.process_block(&inputs, &mut outputs).is_ok());
    let mut i = 0;
    while i < inputs.len() {
        assert!((outputs[i] - inputs[i]).abs() < 1.0e-6);
        i += 1;
    }
}

#[test]
fn positive_and_negative_feedback_produce_opposite_comb_echo_signs() {
    let pos_cfg = build_static_config(
        48_000.0,
        1.0,
        0.5,
        FeedbackPolarity::Positive,
        1.0,
        InterpolationMode::Linear,
    );
    let neg_cfg = build_static_config(
        48_000.0,
        1.0,
        0.5,
        FeedbackPolarity::Negative,
        1.0,
        InterpolationMode::Linear,
    );
    let mut pos = match CombFlangerCore::new(pos_cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut neg = match CombFlangerCore::new(neg_cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };

    let delay_len = 48usize;
    let mut pos_out = [0.0_f32; 160];
    let mut neg_out = [0.0_f32; 160];
    let mut i = 0;
    while i < 160 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        pos_out[i] = pos.process_sample(x);
        neg_out[i] = neg.process_sample(x);
        i += 1;
    }

    assert!((pos_out[delay_len] - 1.0).abs() < 1.0e-5);
    assert!((neg_out[delay_len] - 1.0).abs() < 1.0e-5);
    assert!((pos_out[delay_len * 2] - 0.5).abs() < 1.0e-5);
    assert!((neg_out[delay_len * 2] - (-0.5)).abs() < 1.0e-5);
    assert!((pos_out[delay_len * 3] - 0.25).abs() < 1.0e-5);
    assert!((neg_out[delay_len * 3] - 0.25).abs() < 1.0e-5);
}

#[test]
fn cubic_hermite_fractional_delay_stays_bounded_and_smooth() {
    let cfg = build_static_config(
        48_000.0,
        1.01,
        0.7,
        FeedbackPolarity::Positive,
        0.5,
        InterpolationMode::CubicHermite,
    );
    let mut core = match CombFlangerCore::new(cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut max_abs = 0.0_f32;
    let mut i = 0;
    while i < 1024 {
        let x = if i == 0 { 1.0 } else { 0.0 };
        let y = core.process_sample(x);
        assert!(y.is_finite());
        if y.abs() > max_abs {
            max_abs = y.abs();
        }
        i += 1;
    }
    assert!(max_abs > 0.4);
    assert!(max_abs < 2.0);
}

#[test]
fn lfo_modulation_varies_delay_and_wraps_phase() {
    let mut cfg = match CombFlangerConfig::new_default(48_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    cfg.base_delay_ms = 1.0;
    cfg.depth_ms = 3.0;
    cfg.lfo_rate_hz = 10.0;
    let mut core = match CombFlangerCore::new(cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut min_delay = f32::MAX;
    let mut max_delay = 0.0_f32;
    let mut i = 0;
    while i < 9600 {
        let d = core.current_delay_samples();
        if d < min_delay {
            min_delay = d;
        }
        if d > max_delay {
            max_delay = d;
        }
        let _ = core.process_sample(0.0);
        let p = core.current_lfo_phase();
        assert!(p >= 0.0 && p < 1.0);
        i += 1;
    }
    assert!(min_delay >= 47.0 && min_delay <= 50.0);
    assert!(max_delay >= 190.0 && max_delay <= 193.0);
}

#[test]
fn non_finite_input_is_rejected_by_checked_api_and_sanitized_in_rt_api() {
    let cfg = match CombFlangerConfig::new_default(48_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut core = match CombFlangerCore::new(cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    assert_eq!(
        core.process_sample_checked(f32::NAN),
        Err(CombFlangerError::NonFiniteInput)
    );
    assert_eq!(
        core.process_sample_checked(f32::INFINITY),
        Err(CombFlangerError::NonFiniteInput)
    );
    let y = core.process_sample(f32::NAN);
    assert!(y.is_finite());
    assert_eq!(y, 0.0);
}

#[test]
fn block_api_checks_buffer_length_and_stereo_checks_even_length() {
    let cfg = match CombFlangerConfig::new_default(48_000.0) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut core = match CombFlangerCore::new(cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let input = [0.1_f32, 0.2, 0.3];
    let mut short_out = [0.0_f32; 2];
    assert_eq!(
        core.process_block(&input, &mut short_out),
        Err(CombFlangerError::BufferTooSmall)
    );

    let mut stereo = match StereoCombFlanger::new(cfg) {
        Ok(s) => s,
        Err(_) => return assert!(false),
    };
    let mut odd = [0.1_f32, 0.2, 0.3];
    assert_eq!(
        stereo.process_interleaved(&mut odd),
        Err(CombFlangerError::OddStereoLength)
    );
    let mut even = [0.1_f32, -0.1, 0.2, -0.2];
    assert!(stereo.process_interleaved(&mut even).is_ok());
    let diff = (stereo.left_delay_samples() - stereo.right_delay_samples()).abs();
    assert!(diff > 1.0);
}

#[test]
fn static_comb_magnitude_response_matches_peak_and_notch() {
    let cfg = build_static_config(
        48_000.0,
        1.0,
        0.5,
        FeedbackPolarity::Positive,
        0.5,
        InterpolationMode::Linear,
    );
    let core = match CombFlangerCore::new(cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let peak_mag = core.static_magnitude_response(1_000.0, 48.0);
    let notch_mag = core.static_magnitude_response(500.0, 48.0);
    assert!(peak_mag > 1.4);
    assert!(notch_mag < 0.2);
}

#[test]
fn reset_clears_state_and_restores_initial_output() {
    let cfg = build_static_config(
        48_000.0,
        1.0,
        0.6,
        FeedbackPolarity::Positive,
        0.5,
        InterpolationMode::Linear,
    );
    let mut core = match CombFlangerCore::new(cfg) {
        Ok(c) => c,
        Err(_) => return assert!(false),
    };
    let mut first_run = [0.0_f32; 64];
    let mut second_run = [0.0_f32; 64];
    let mut i = 0;
    while i < 64 {
        first_run[i] = core.process_sample(if i == 0 { 1.0 } else { 0.0 });
        i += 1;
    }
    core.reset();
    let mut j = 0;
    while j < 64 {
        second_run[j] = core.process_sample(if j == 0 { 1.0 } else { 0.0 });
        j += 1;
    }
    let mut k = 0;
    while k < 64 {
        assert_eq!(first_run[k].to_bits(), second_run[k].to_bits());
        k += 1;
    }
}
