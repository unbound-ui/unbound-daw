use super::*;

fn default_test_config() -> BbdDelayConfig {
    BbdDelayConfig {
        sample_rate_hz: 48_000.0,
        delay_time_ms_l: 10.0,
        delay_time_ms_r: 20.0,
        feedback: 0.4,
        cross_feed: 0.0,
        wet_mix: 1.0,
        mod_rate_hz: 0.0,
        mod_depth_ms: 0.0,
        tone_cutoff_hz: 6_000.0,
        compander_amount: 0.0,
        clock_noise_level: 0.0,
        drive: 1.0,
        mode: BbdDelayMode::Stereo,
        chip: BbdChipPreset::Mn3207Bright,
    }
}

#[test]
fn rejects_invalid_parameters_with_chinese_messages() {
    let bad_rate = BbdDelayConfig {
        sample_rate_hz: 1_000.0,
        ..BbdDelayConfig::default()
    };
    assert_eq!(
        BbdAnalogDelay::new(bad_rate).err(),
        Some(BbdDelayError::InvalidSampleRate)
    );
    assert!(
        BbdDelayError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let bad_fb = BbdDelayConfig {
        feedback: f32::NAN,
        ..BbdDelayConfig::default()
    };
    assert_eq!(
        BbdAnalogDelay::new(bad_fb).err(),
        Some(BbdDelayError::InvalidFeedback)
    );
    assert!(
        BbdDelayError::InvalidFeedback
            .message_zh()
            .contains("反馈量")
    );

    let bad_delay = BbdDelayConfig {
        delay_time_ms_r: 2_500.0,
        ..BbdDelayConfig::default()
    };
    assert_eq!(
        BbdAnalogDelay::new(bad_delay).err(),
        Some(BbdDelayError::InvalidDelayTimeRight)
    );
    assert!(
        BbdDelayError::InvalidDelayTimeRight
            .message_zh()
            .contains("右声道")
    );

    let bad_noise = BbdDelayConfig {
        clock_noise_level: 0.2,
        ..BbdDelayConfig::default()
    };
    assert_eq!(
        BbdAnalogDelay::new(bad_noise).err(),
        Some(BbdDelayError::InvalidClockNoiseLevel)
    );
    assert!(
        BbdDelayError::InvalidClockNoiseLevel
            .message_zh()
            .contains("底噪")
    );
}

#[test]
fn impulse_response_hits_expected_delay_window() -> Result<(), BbdDelayError> {
    let cfg = default_test_config();
    let mut delay = BbdAnalogDelay::new(cfg)?;

    let mut max_l = 0.0f32;
    let mut max_idx_l = 0usize;
    let mut max_r = 0.0f32;
    let mut max_idx_r = 0usize;

    for i in 0..1_500 {
        let input = if i == 0 { 0.8 } else { 0.0 };
        let (out_l, out_r) = delay.process_sample(input, input);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        if abs_f32(out_l) > max_l {
            max_l = abs_f32(out_l);
            max_idx_l = i;
        }
        if abs_f32(out_r) > max_r {
            max_r = abs_f32(out_r);
            max_idx_r = i;
        }
    }

    assert!(max_l > 0.1);
    assert!(max_r > 0.1);
    assert!((470..=505).contains(&max_idx_l));
    assert!((950..=985).contains(&max_idx_r));
    Ok(())
}

#[test]
fn ping_pong_alternates_energy_between_channels() -> Result<(), BbdDelayError> {
    let cfg = BbdDelayConfig {
        delay_time_ms_l: 5.0,
        delay_time_ms_r: 5.0,
        feedback: 0.65,
        mode: BbdDelayMode::PingPong,
        ..default_test_config()
    };
    let mut delay = BbdAnalogDelay::new(cfg)?;

    let mut first_l = 0.0f32;
    let mut first_r = 0.0f32;
    let mut second_l = 0.0f32;
    let mut second_r = 0.0f32;

    for i in 0..700 {
        let inp = if i == 0 { 0.9 } else { 0.0 };
        let (out_l, out_r) = delay.process_sample(inp, 0.0);
        if (220..=270).contains(&i) {
            first_l = max_f32(first_l, abs_f32(out_l));
            first_r = max_f32(first_r, abs_f32(out_r));
        }
        if (460..=530).contains(&i) {
            second_l = max_f32(second_l, abs_f32(out_l));
            second_r = max_f32(second_r, abs_f32(out_r));
        }
    }

    assert!(first_l > 0.1);
    assert!(first_l > first_r * 3.0);
    assert!(second_r > 0.01);
    assert!(second_r > second_l * 3.0);
    Ok(())
}

#[test]
fn long_delay_uses_bbd_clock_decimation_and_stays_finite() -> Result<(), BbdDelayError> {
    let cfg = BbdDelayConfig {
        delay_time_ms_l: 900.0,
        delay_time_ms_r: 1_100.0,
        feedback: 1.12,
        compander_amount: 0.7,
        clock_noise_level: 0.002,
        drive: 2.2,
        chip: BbdChipPreset::Sad1024Gritty,
        ..BbdDelayConfig::default()
    };
    let mut delay = BbdAnalogDelay::new(cfg)?;

    for i in 0..2_000 {
        let sig = sin_turns((i as f32) * 0.01) * 0.9;
        let (out_l, out_r) = delay.process_sample(sig, -sig);
        assert!(out_l.is_finite());
        assert!(out_r.is_finite());
        assert!(abs_f32(out_l) <= 1.0);
        assert!(abs_f32(out_r) <= 1.0);
    }

    let tel = delay.telemetry();
    assert!(tel.effective_clock_hz_l < 48_000.0);
    assert!(tel.effective_clock_hz_r < tel.effective_clock_hz_l);
    assert!(tel.clipped_samples > 0);
    Ok(())
}

#[test]
fn nan_and_inf_inputs_are_sanitized_and_reset_clears_state() -> Result<(), BbdDelayError> {
    let mut delay = BbdAnalogDelay::new(default_test_config())?;
    let (out_l, out_r) = delay.process_sample(f32::NAN, f32::INFINITY);
    assert!(out_l.is_finite());
    assert!(out_r.is_finite());

    for _ in 0..32 {
        let (l, r) = delay.process_sample(0.5, -0.5);
        assert!(l.is_finite());
        assert!(r.is_finite());
    }

    delay.reset();
    let (zl, zr) = delay.process_sample(0.0, 0.0);
    assert_eq!(zl, 0.0);
    assert_eq!(zr, 0.0);
    assert_eq!(delay.telemetry().clipped_samples, 0);
    Ok(())
}

#[test]
fn buffer_apis_validate_lengths_and_process_equivalently() -> Result<(), BbdDelayError> {
    let mut a = BbdAnalogDelay::new(default_test_config())?;
    let mut b = BbdAnalogDelay::new(default_test_config())?;

    let mut l_buf = [0.5, 0.25, 0.0, -0.25];
    let mut r_buf = [0.5, 0.25, 0.0, -0.25];
    let mut short_r = [0.5, 0.25];

    assert_eq!(
        a.process_buffer(&mut l_buf, &mut short_r),
        Err(BbdDelayError::BufferLengthMismatch)
    );

    let mut odd = [0.1, 0.2, 0.3];
    assert_eq!(
        a.process_interleaved(&mut odd),
        Err(BbdDelayError::InterleavedBufferOddLength)
    );

    let mut interleaved = [0.5, 0.5, 0.25, 0.25, 0.0, 0.0, -0.25, -0.25];
    a.process_buffer(&mut l_buf, &mut r_buf)?;
    b.process_interleaved(&mut interleaved)?;

    for i in 0..4 {
        assert_eq!(l_buf[i], interleaved[i * 2]);
        assert_eq!(r_buf[i], interleaved[i * 2 + 1]);
    }
    Ok(())
}

#[test]
fn set_config_updates_state_and_rejects_invalid_updates() -> Result<(), BbdDelayError> {
    let mut delay = BbdAnalogDelay::new(default_test_config())?;
    let updated = BbdDelayConfig {
        wet_mix: 0.5,
        mode: BbdDelayMode::CrossFeedback,
        chip: BbdChipPreset::Mn3005Warm,
        ..default_test_config()
    };
    delay.set_config(updated)?;
    assert_eq!(delay.config().mode, BbdDelayMode::CrossFeedback);
    assert_eq!(delay.config().chip, BbdChipPreset::Mn3005Warm);

    let invalid = BbdDelayConfig {
        wet_mix: 1.5,
        ..updated
    };
    assert_eq!(delay.set_config(invalid), Err(BbdDelayError::InvalidWetMix));
    assert_eq!(delay.config().wet_mix, 0.5);
    Ok(())
}
