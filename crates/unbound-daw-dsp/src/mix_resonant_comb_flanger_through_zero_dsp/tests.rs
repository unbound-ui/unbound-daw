use super::*;

#[test]
fn config_validation_rejects_invalid_values_with_chinese_messages() {
    let mut cfg = ResonantCombFlangerConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 4000.0;
    assert_eq!(
        cfg.validate(),
        Err(ResonantCombFlangerError::InvalidSampleRate)
    );
    assert!(
        ResonantCombFlangerError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    cfg = ResonantCombFlangerConfig::default();
    cfg.base_delay_ms = 0.05;
    assert_eq!(
        cfg.validate(),
        Err(ResonantCombFlangerError::InvalidBaseDelayMs)
    );

    cfg = ResonantCombFlangerConfig::default();
    cfg.feedback = 0.999;
    assert_eq!(
        cfg.validate(),
        Err(ResonantCombFlangerError::InvalidFeedback)
    );

    cfg = ResonantCombFlangerConfig::default();
    cfg.resonance_q = 20.0;
    assert_eq!(
        cfg.validate(),
        Err(ResonantCombFlangerError::InvalidResonanceQ)
    );

    cfg = ResonantCombFlangerConfig::default();
    cfg.sample_rate_hz = 384_000.0;
    cfg.base_delay_ms = 12.0;
    cfg.depth_ms = 12.0;
    assert_eq!(
        cfg.validate(),
        Err(ResonantCombFlangerError::DelayCapacityExceeded)
    );
}

#[test]
fn through_zero_inverted_polarity_cancels_at_zero_crossing() {
    let cfg = ResonantCombFlangerConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 4.0,
        depth_ms: 0.0,
        lfo_rate_hz: 0.5,
        feedback: 0.0,
        resonance_hz: 1500.0,
        resonance_q: 2.0,
        stereo_phase_deg: 0.0,
        invert_wet_polarity: true,
        mix: 0.5,
        output_gain_db: 0.0,
        lfo_shape: LfoShape::Sine,
    };
    let processor_result = ResonantCombFlangerProcessor::new(cfg);
    assert!(processor_result.is_ok());
    let mut processor = match processor_result {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut max_abs_after_delay = 0.0f32;
    for i in 0..400 {
        let input = if i < 300 { 0.5 } else { -0.25 };
        let out = processor.process_mono_frame(input);
        if i >= 220 && out.abs() > max_abs_after_delay {
            max_abs_after_delay = out.abs();
        }
    }
    assert!(max_abs_after_delay < 1e-4);
}

#[test]
fn through_zero_sweep_records_zero_crossings_and_stays_finite() {
    let cfg = ResonantCombFlangerConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 3.0,
        depth_ms: 2.5,
        lfo_rate_hz: 5.0,
        feedback: 0.72,
        resonance_hz: 2400.0,
        resonance_q: 3.5,
        stereo_phase_deg: 90.0,
        invert_wet_polarity: false,
        mix: 0.65,
        output_gain_db: 0.0,
        lfo_shape: LfoShape::Triangle,
    };
    let mut processor = match ResonantCombFlangerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let frames = 24_000;
    for i in 0..frames {
        let t = i as f32 / cfg.sample_rate_hz;
        let left = sin_approx(TWO_PI * 220.0 * t) * 0.4;
        let right = sin_approx(TWO_PI * 330.0 * t) * 0.4;
        let (out_l, out_r) = processor.process_stereo_frame(left, right);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        assert!(out_l.abs() <= 8.0);
        assert!(out_r.abs() <= 8.0);
    }

    let stats = processor.stats();
    assert!(stats.zero_crossings_left >= 2);
    assert!(stats.zero_crossings_right >= 2);
    assert!(stats.peak_output > 0.1);
}

#[test]
fn stereo_buffer_handles_length_mismatch_and_empty_input() {
    let cfg = ResonantCombFlangerConfig::default();
    let mut processor = match ResonantCombFlangerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let mut left = [0.0f32; 4];
    let mut right = [0.0f32; 3];
    assert_eq!(
        processor.process_stereo_buffer(&mut left, &mut right),
        Err(ResonantCombFlangerError::ChannelLengthMismatch)
    );

    let mut empty: [f32; 0] = [];
    assert_eq!(
        processor.process_mono_buffer(&mut empty),
        Err(ResonantCombFlangerError::InvalidFrameCount)
    );
}

#[test]
fn reset_and_non_finite_input_remain_stable() {
    let cfg = ResonantCombFlangerConfig::default();
    let mut processor = match ResonantCombFlangerProcessor::new(cfg) {
        Ok(p) => p,
        Err(_) => return,
    };

    let out_nan = processor.process_mono_frame(f32::NAN);
    let out_inf = processor.process_mono_frame(f32::INFINITY);
    assert!(out_nan.is_finite());
    assert!(out_inf.is_finite());

    processor.reset();
    let stats = processor.stats();
    assert_eq!(stats.zero_crossings_left, 0);
    assert_eq!(stats.zero_crossings_right, 0);
    assert_eq!(stats.peak_output, 0.0);
}
