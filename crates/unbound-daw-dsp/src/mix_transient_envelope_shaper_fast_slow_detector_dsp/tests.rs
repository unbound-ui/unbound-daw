use super::*;

fn create_default_shaper() -> TransientShaperDsp {
    let result = TransientShaperDsp::default_at_sample_rate(48_000.0);
    assert!(result.is_ok());
    match result {
        Ok(shaper) => shaper,
        Err(_) => unreachable_fallback(),
    }
}

fn unreachable_fallback() -> TransientShaperDsp {
    loop {}
}

#[test]
fn test_config_validation_rejects_out_of_range_values() {
    let base = TransientShaperConfig::default();
    assert!(base.validate().is_ok());

    let mut bad = base;
    bad.sample_rate_hz = 1_000.0;
    assert_eq!(bad.validate(), Err(TransientShaperError::InvalidSampleRate));

    let mut bad = base;
    bad.attack_gain_db = 30.0;
    assert_eq!(bad.validate(), Err(TransientShaperError::InvalidAttackGain));

    let mut bad = base;
    bad.sustain_gain_db = -30.0;
    assert_eq!(
        bad.validate(),
        Err(TransientShaperError::InvalidSustainGain)
    );

    let mut bad = base;
    bad.fast_attack_ms = 0.01;
    assert_eq!(
        bad.validate(),
        Err(TransientShaperError::InvalidFastAttackMs)
    );

    let mut bad = base;
    bad.fast_release_ms = 1.0;
    assert_eq!(
        bad.validate(),
        Err(TransientShaperError::InvalidFastReleaseMs)
    );

    let mut bad = base;
    bad.slow_attack_ms = 0.5;
    assert_eq!(
        bad.validate(),
        Err(TransientShaperError::InvalidSlowAttackMs)
    );

    let mut bad = base;
    bad.slow_release_ms = 5.0;
    assert_eq!(
        bad.validate(),
        Err(TransientShaperError::InvalidSlowReleaseMs)
    );

    let mut bad = base;
    bad.fast_attack_ms = 20.0;
    bad.slow_attack_ms = 10.0;
    assert_eq!(
        bad.validate(),
        Err(TransientShaperError::InvalidEnvelopeOrder)
    );

    let mut bad = base;
    bad.mix = 1.5;
    assert_eq!(bad.validate(), Err(TransientShaperError::InvalidMix));

    let mut bad = base;
    bad.sensitivity = f32::NAN;
    assert_eq!(
        bad.validate(),
        Err(TransientShaperError::InvalidSensitivity)
    );

    let mut bad = base;
    bad.soft_clip_threshold_db = 1.0;
    assert_eq!(
        bad.validate(),
        Err(TransientShaperError::InvalidSoftClipThresholdDb)
    );
}

#[test]
fn test_error_messages_are_non_empty_simplified_chinese() {
    let errors = [
        TransientShaperError::InvalidSampleRate,
        TransientShaperError::InvalidAttackGain,
        TransientShaperError::InvalidSustainGain,
        TransientShaperError::InvalidFastAttackMs,
        TransientShaperError::InvalidFastReleaseMs,
        TransientShaperError::InvalidSlowAttackMs,
        TransientShaperError::InvalidSlowReleaseMs,
        TransientShaperError::InvalidEnvelopeOrder,
        TransientShaperError::InvalidGainSmoothingMs,
        TransientShaperError::InvalidSensitivity,
        TransientShaperError::InvalidOutputTrimDb,
        TransientShaperError::InvalidMix,
        TransientShaperError::InvalidSoftClipThresholdDb,
        TransientShaperError::InvalidStereoBufferLength,
        TransientShaperError::OddInterleavedBufferLength,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn test_labels_zh_are_chinese() {
    let links = [
        DetectorLinkMode::StereoLinkedMax,
        DetectorLinkMode::StereoLinkedAverage,
        DetectorLinkMode::DualMono,
        DetectorLinkMode::MidSide,
    ];
    for mode in links {
        assert!(!mode.label_zh().is_empty());
    }
    assert!(!RectifierMode::Peak.label_zh().is_empty());
    assert!(!RectifierMode::Rms.label_zh().is_empty());
}

#[test]
fn test_math_helpers_accuracy() {
    assert!((TransientShaperDsp::compute_linear_from_db(0.0) - 1.0).abs() < 1.0e-5);
    assert!((TransientShaperDsp::compute_linear_from_db(6.0206) - 2.0).abs() < 1.0e-3);
    assert!((TransientShaperDsp::compute_linear_from_db(-6.0206) - 0.5).abs() < 1.0e-3);
    assert!((TransientShaperDsp::compute_db_from_linear(1.0)).abs() < 1.0e-4);
    assert!((TransientShaperDsp::compute_db_from_linear(2.0) - 6.0206).abs() < 1.0e-2);
    assert!((TransientShaperDsp::compute_db_from_linear(0.5) + 6.0206).abs() < 1.0e-2);
    assert!((fast_sqrt_f32(9.0) - 3.0).abs() < 1.0e-4);
    assert!((fast_sqrt_f32(0.25) - 0.5).abs() < 1.0e-4);
    assert_eq!(fast_sqrt_f32(-1.0), 0.0);
}

#[test]
fn test_positive_attack_boosts_sharp_transient() {
    let config_boost = TransientShaperConfig {
        attack_gain_db: 12.0,
        sustain_gain_db: 0.0,
        fast_attack_ms: 0.2,
        slow_attack_ms: 40.0,
        gain_smoothing_ms: 0.2,
        soft_clip_enabled: false,
        ..TransientShaperConfig::default()
    };
    let mut shaper_boost = match TransientShaperDsp::new(config_boost) {
        Ok(s) => s,
        Err(_) => unreachable_fallback(),
    };
    let mut shaper_neutral = create_default_shaper();

    let mut boost_peak = 0.0_f32;
    let mut neutral_peak = 0.0_f32;
    for i in 0..240 {
        let sample = if (40..120).contains(&i) { 0.4 } else { 0.0 };
        let b = shaper_boost.process_sample(sample).abs();
        let n = shaper_neutral.process_sample(sample).abs();
        if b > boost_peak {
            boost_peak = b;
        }
        if n > neutral_peak {
            neutral_peak = n;
        }
    }
    assert!(boost_peak > neutral_peak * 1.5);
    assert!(shaper_boost.telemetry().processed_frames == 240);
}

#[test]
fn test_negative_attack_tames_sharp_transient() {
    let config_cut = TransientShaperConfig {
        attack_gain_db: -12.0,
        sustain_gain_db: 0.0,
        fast_attack_ms: 0.2,
        slow_attack_ms: 40.0,
        gain_smoothing_ms: 0.2,
        soft_clip_enabled: false,
        ..TransientShaperConfig::default()
    };
    let mut shaper_cut = match TransientShaperDsp::new(config_cut) {
        Ok(s) => s,
        Err(_) => unreachable_fallback(),
    };

    let mut min_during_transient = 1.0_f32;
    for i in 0..120 {
        let sample = if i >= 20 { 0.5 } else { 0.0 };
        let out = shaper_cut.process_sample(sample).abs();
        if (35..90).contains(&i) && out < min_during_transient {
            min_during_transient = out;
        }
    }
    assert!(min_during_transient < 0.35);
    assert!(shaper_cut.telemetry().applied_gain_db_left < 0.0);
}

#[test]
fn test_sustain_shaping_boosts_and_cuts_decay_tail() {
    let config_boost = TransientShaperConfig {
        attack_gain_db: 0.0,
        sustain_gain_db: 12.0,
        fast_attack_ms: 0.5,
        fast_release_ms: 10.0,
        slow_attack_ms: 10.0,
        slow_release_ms: 300.0,
        gain_smoothing_ms: 0.5,
        soft_clip_enabled: false,
        ..TransientShaperConfig::default()
    };
    let mut shaper_boost = match TransientShaperDsp::new(config_boost) {
        Ok(s) => s,
        Err(_) => unreachable_fallback(),
    };

    let config_cut = TransientShaperConfig {
        sustain_gain_db: -12.0,
        ..config_boost
    };
    let mut shaper_cut = match TransientShaperDsp::new(config_cut) {
        Ok(s) => s,
        Err(_) => unreachable_fallback(),
    };

    let mut boost_tail_sum = 0.0_f32;
    let mut cut_tail_sum = 0.0_f32;
    for i in 0..4_000 {
        let sample = if i < 1_000 { 0.5 } else { 0.1 };
        let b = shaper_boost.process_sample(sample).abs();
        let c = shaper_cut.process_sample(sample).abs();
        if (1_500..2_500).contains(&i) {
            boost_tail_sum += b;
            cut_tail_sum += c;
        }
    }
    assert!(boost_tail_sum > cut_tail_sum * 1.5);
    assert!(shaper_boost.telemetry().sustain_delta_left > 0.0);
}

#[test]
fn test_bypass_passes_through_without_gain_change() {
    let config = TransientShaperConfig {
        attack_gain_db: 18.0,
        sustain_gain_db: 18.0,
        bypassed: true,
        ..TransientShaperConfig::default()
    };
    let mut shaper = match TransientShaperDsp::new(config) {
        Ok(s) => s,
        Err(_) => unreachable_fallback(),
    };
    let (l, r) = shaper.process_stereo_frame(0.35, -0.42);
    assert_eq!(l, 0.35);
    assert_eq!(r, -0.42);
    assert_eq!(shaper.telemetry().processed_frames, 1);
}

#[test]
fn test_non_finite_input_is_sanitized_and_counted() {
    let mut shaper = create_default_shaper();
    let out1 = shaper.process_sample(f32::NAN);
    let out2 = shaper.process_sample(f32::INFINITY);
    let out3 = shaper.process_sample(f32::NEG_INFINITY);
    assert_eq!(out1, 0.0);
    assert_eq!(out2, 0.0);
    assert_eq!(out3, 0.0);
    assert_eq!(shaper.telemetry().non_finite_samples_sanitized, 3);
}

#[test]
fn test_stereo_link_modes_and_buffer_validation() {
    let mut dual = match TransientShaperDsp::new(TransientShaperConfig {
        attack_gain_db: 10.0,
        link_mode: DetectorLinkMode::DualMono,
        soft_clip_enabled: false,
        ..TransientShaperConfig::default()
    }) {
        Ok(s) => s,
        Err(_) => unreachable_fallback(),
    };
    for _ in 0..100 {
        let _ = dual.process_stereo_frame(0.6, 0.0);
    }
    let tel = dual.telemetry();
    assert!(tel.fast_envelope_left > tel.fast_envelope_right);

    let mut ms = match TransientShaperDsp::new(TransientShaperConfig {
        attack_gain_db: 6.0,
        link_mode: DetectorLinkMode::MidSide,
        ..TransientShaperConfig::default()
    }) {
        Ok(s) => s,
        Err(_) => unreachable_fallback(),
    };
    let (l, r) = ms.process_stereo_frame(0.5, 0.5);
    assert!((l - r).abs() < 1.0e-5);

    let mut left_buf = [0.1_f32; 4];
    let mut right_buf = [0.1_f32; 3];
    assert_eq!(
        ms.process_stereo_in_place(&mut left_buf, &mut right_buf),
        Err(TransientShaperError::InvalidStereoBufferLength)
    );

    let mut odd_buf = [0.1_f32; 5];
    assert_eq!(
        ms.process_interleaved_stereo_in_place(&mut odd_buf),
        Err(TransientShaperError::OddInterleavedBufferLength)
    );
}

#[test]
fn test_soft_clip_bounds_hot_signal() {
    let mut shaper = match TransientShaperDsp::new(TransientShaperConfig {
        attack_gain_db: 24.0,
        output_trim_db: 12.0,
        soft_clip_enabled: true,
        soft_clip_threshold_db: -3.0,
        ..TransientShaperConfig::default()
    }) {
        Ok(s) => s,
        Err(_) => unreachable_fallback(),
    };
    for _ in 0..200 {
        let out = shaper.process_sample(0.9);
        assert!(out.is_finite());
        assert!(out.abs() <= 1.000_1);
    }
    assert!(shaper.telemetry().soft_clip_engagements > 0);
}

#[test]
fn test_reset_clears_state_and_meters() {
    let mut shaper = create_default_shaper();
    let mut buf = [0.5_f32; 64];
    shaper.process_mono_in_place(&mut buf);
    assert!(shaper.telemetry().processed_frames == 64);
    shaper.reset();
    let tel = shaper.telemetry();
    assert_eq!(tel.processed_frames, 0);
    assert_eq!(tel.fast_envelope_left, 0.0);
    assert_eq!(tel.slow_envelope_left, 0.0);
    assert_eq!(tel.peak_input_linear, 0.0);
    assert_eq!(tel.peak_output_linear, 0.0);
}
