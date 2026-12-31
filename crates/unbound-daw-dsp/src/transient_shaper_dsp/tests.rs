use super::*;

#[test]
fn default_config_is_valid_and_unity_passthrough() {
    let config = TransientShaperConfig::default();
    let shaper_res = TransientShaper::new(config);
    assert!(shaper_res.is_ok());
    let Ok(mut shaper) = shaper_res else {
        return;
    };

    for i in 0..512 {
        let phase = (i as f32) * 0.05;
        let sample = 0.25 * (phase - 0.5).clamp(-1.0, 1.0);
        let (out_l, out_r) = shaper.process_stereo_frame(sample, -sample);
        assert!((out_l - sample).abs() < 1.0e-5);
        assert!((out_r + sample).abs() < 1.0e-5);
    }
    assert_eq!(shaper.telemetry().clipped_guard_hits, 0);
    assert_eq!(shaper.telemetry().non_finite_sanitized, 0);
}

#[test]
fn invalid_configs_return_chinese_error_messages() {
    let bad_sr = TransientShaperConfig {
        sample_rate_hz: f32::NAN,
        ..TransientShaperConfig::default()
    };
    assert_eq!(
        TransientShaper::new(bad_sr).err(),
        Some(TransientShaperError::InvalidSampleRate)
    );
    assert!(
        TransientShaperError::InvalidSampleRate
            .message()
            .contains("采样率")
    );

    let bad_order = TransientShaperConfig {
        fast_attack_ms: 10.0,
        slow_attack_ms: 5.0,
        ..TransientShaperConfig::default()
    };
    assert_eq!(
        TransientShaper::new(bad_order).err(),
        Some(TransientShaperError::InvalidEnvelopeOrdering)
    );
    assert!(
        TransientShaperError::InvalidEnvelopeOrdering
            .message()
            .contains("包络")
    );

    let bad_attack = TransientShaperConfig {
        attack_gain_db: 36.0,
        ..TransientShaperConfig::default()
    };
    assert_eq!(
        TransientShaper::new(bad_attack).err(),
        Some(TransientShaperError::InvalidAttackGain)
    );

    let bad_sustain = TransientShaperConfig {
        sustain_gain_db: -40.0,
        ..TransientShaperConfig::default()
    };
    assert_eq!(
        TransientShaper::new(bad_sustain).err(),
        Some(TransientShaperError::InvalidSustainGain)
    );

    let bad_link = TransientShaperConfig {
        stereo_link: 1.5,
        ..TransientShaperConfig::default()
    };
    assert_eq!(
        TransientShaper::new(bad_link).err(),
        Some(TransientShaperError::InvalidStereoLink)
    );

    let bad_ceiling = TransientShaperConfig {
        soft_limit_ceiling: 0.0,
        ..TransientShaperConfig::default()
    };
    assert_eq!(
        TransientShaper::new(bad_ceiling).err(),
        Some(TransientShaperError::InvalidSoftLimitCeiling)
    );
}

#[test]
fn positive_attack_boosts_onset_transient() {
    let config = TransientShaperConfig {
        attack_gain_db: 12.0,
        sustain_gain_db: 0.0,
        sensitivity: 1.5,
        soft_limit_enabled: false,
        ..TransientShaperConfig::default()
    };
    let Ok(mut shaper) = TransientShaper::new(config) else {
        assert!(false);
        return;
    };

    for _ in 0..100 {
        let _ = shaper.process_mono_sample(0.01);
    }
    let mut peak = 0.0_f32;
    for _ in 0..64 {
        let out = shaper.process_mono_sample(0.3).abs();
        if out > peak {
            peak = out;
        }
    }
    assert!(peak > 0.35);
    assert!(shaper.telemetry().last_transient_diff >= 0.0);
}

#[test]
fn negative_sustain_attenuates_decay_tail() {
    let config = TransientShaperConfig {
        attack_gain_db: 0.0,
        sustain_gain_db: -18.0,
        sensitivity: 2.0,
        soft_limit_enabled: false,
        ..TransientShaperConfig::default()
    };
    let Ok(mut shaper) = TransientShaper::new(config) else {
        assert!(false);
        return;
    };

    for _ in 0..2400 {
        let _ = shaper.process_mono_sample(0.6);
    }
    let mut tail_out = 0.0_f32;
    for _ in 0..1600 {
        tail_out = shaper.process_mono_sample(0.08).abs();
    }
    assert!(tail_out < 0.04);
    assert!(shaper.telemetry().last_transient_diff < 0.0);
}

#[test]
fn stereo_link_matches_channel_gains_on_asymmetric_impulse() {
    let linked_cfg = TransientShaperConfig {
        attack_gain_db: 12.0,
        stereo_link: 1.0,
        soft_limit_enabled: false,
        ..TransientShaperConfig::default()
    };
    let Ok(mut linked) = TransientShaper::new(linked_cfg) else {
        assert!(false);
        return;
    };
    for _ in 0..2400 {
        let _ = linked.process_stereo_frame(0.01, 0.1);
    }
    let mut last_l = 0.0_f32;
    let mut last_r = 0.0_f32;
    for _ in 0..128 {
        let (out_l, out_r) = linked.process_stereo_frame(0.5, 0.1);
        last_l = out_l;
        last_r = out_r;
    }
    let ratio = last_l / last_r;
    assert!((ratio - 5.0).abs() < 1.0e-3);

    let unlinked_cfg = TransientShaperConfig {
        attack_gain_db: 12.0,
        stereo_link: 0.0,
        soft_limit_enabled: false,
        ..TransientShaperConfig::default()
    };
    let Ok(mut unlinked) = TransientShaper::new(unlinked_cfg) else {
        assert!(false);
        return;
    };
    for _ in 0..2400 {
        let _ = unlinked.process_stereo_frame(0.01, 0.1);
    }
    for _ in 0..128 {
        let (out_l, out_r) = unlinked.process_stereo_frame(0.5, 0.1);
        last_l = out_l;
        last_r = out_r;
    }
    let unlinked_ratio = last_l / last_r;
    assert!(unlinked_ratio > 8.0);
}

#[test]
fn soft_limiter_prevents_clipping_and_counts_guard_hits() {
    let config = TransientShaperConfig {
        attack_gain_db: 18.0,
        output_trim_db: 12.0,
        soft_limit_enabled: true,
        soft_limit_ceiling: 0.95,
        ..TransientShaperConfig::default()
    };
    let Ok(mut shaper) = TransientShaper::new(config) else {
        assert!(false);
        return;
    };

    let (out_l, out_r) = shaper.process_stereo_frame(1.5, -1.5);
    assert!(out_l.abs() < 0.95);
    assert!(out_r.abs() < 0.95);
    assert!(shaper.telemetry().clipped_guard_hits >= 1);
}

#[test]
fn non_finite_and_denormal_inputs_are_sanitized() {
    let Ok(mut shaper) = TransientShaper::new(TransientShaperConfig::default()) else {
        assert!(false);
        return;
    };

    let (out_l, out_r) = shaper.process_stereo_frame(f32::NAN, f32::INFINITY);
    assert_eq!(out_l, 0.0);
    assert_eq!(out_r, 0.0);
    assert_eq!(shaper.telemetry().non_finite_sanitized, 2);

    let (out_neg_inf, out_denorm) = shaper.process_stereo_frame(f32::NEG_INFINITY, 1.0e-30);
    assert_eq!(out_neg_inf, 0.0);
    assert_eq!(out_denorm, 0.0);
    assert!(shaper.telemetry().non_finite_sanitized >= 3);
}

#[test]
fn buffer_methods_validate_lengths_and_process_interleaved() {
    let Ok(mut shaper) = TransientShaper::new(TransientShaperConfig::default()) else {
        assert!(false);
        return;
    };

    let mut left = [0.1_f32, 0.2_f32];
    let mut right = [0.1_f32];
    assert_eq!(
        shaper.process_stereo_in_place(&mut left, &mut right),
        Err(TransientShaperError::BufferLengthMismatch)
    );

    let mut odd = [0.1_f32, 0.2_f32, 0.3_f32];
    assert_eq!(
        shaper.process_interleaved_stereo(&mut odd),
        Err(TransientShaperError::BufferLengthMismatch)
    );

    let mut interleaved = [0.2_f32, -0.2_f32, 0.4_f32, -0.4_f32];
    assert!(shaper.process_interleaved_stereo(&mut interleaved).is_ok());
    assert!((interleaved[0] - 0.2).abs() < 1.0e-5);
    assert!((interleaved[1] + 0.2).abs() < 1.0e-5);

    shaper.reset();
    assert_eq!(shaper.telemetry(), TransientShaperTelemetry::default());
}
