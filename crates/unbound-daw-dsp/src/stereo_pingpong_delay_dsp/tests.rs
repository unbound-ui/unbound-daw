use super::{
    DelayMode, DelayTapConfig, PingPongDelayConfig, PingPongDelayError, StereoPingPongDelay,
    tempo_sync_delay_ms,
};

fn build_basic_delay() -> Result<StereoPingPongDelay<4096>, PingPongDelayError> {
    let cfg = PingPongDelayConfig::default_with_time(20.0)?;
    StereoPingPongDelay::<4096>::new(16_000.0, cfg)
}

#[test]
fn ping_pong_alternates_left_and_right_on_impulse() -> Result<(), PingPongDelayError> {
    let mut cfg = PingPongDelayConfig::default_with_time(10.0)?;
    cfg.mode = DelayMode::PingPong;
    cfg.feedback = 0.7;
    cfg.cross_feed = 1.0;
    cfg.mix = 1.0;
    cfg.stereo_width = 1.0;
    cfg.low_pass_hz = 7_500.0;
    cfg.high_pass_hz = 20.0;
    cfg.mono_input_sum = true;

    let mut dsp = StereoPingPongDelay::<2048>::new(16_000.0, cfg)?;

    let delay_len = 160_usize;
    let mut out_l = [0.0_f32; 420];
    let mut out_r = [0.0_f32; 420];
    let mut in_l = [0.0_f32; 420];
    let mut in_r = [0.0_f32; 420];
    in_l[0] = 0.8;
    in_r[0] = 0.8;

    dsp.process_block(&in_l, &in_r, &mut out_l, &mut out_r)?;

    let mut echo1_l = 0.0_f32;
    let mut echo1_r = 0.0_f32;
    for i in (delay_len - 4)..=(delay_len + 4) {
        echo1_l = echo1_l.max(out_l[i].abs());
        echo1_r = echo1_r.max(out_r[i].abs());
    }
    assert!(echo1_l > 0.2);
    assert!(echo1_l > echo1_r * 5.0);

    let mut echo2_l = 0.0_f32;
    let mut echo2_r = 0.0_f32;
    for i in (2 * delay_len - 6)..=(2 * delay_len + 6) {
        echo2_l = echo2_l.max(out_l[i].abs());
        echo2_r = echo2_r.max(out_r[i].abs());
    }
    assert!(echo2_r > 0.1);
    assert!(echo2_r > echo2_l * 3.0);
    Ok(())
}

#[test]
fn stereo_parallel_keeps_channels_isolated() -> Result<(), PingPongDelayError> {
    let mut cfg = PingPongDelayConfig::default_with_time(8.0)?;
    cfg.mode = DelayMode::StereoParallel;
    cfg.feedback = 0.5;
    cfg.mix = 1.0;
    cfg.mono_input_sum = false;
    cfg.low_pass_hz = 7_000.0;
    cfg.high_pass_hz = 30.0;

    let mut dsp = StereoPingPongDelay::<2048>::new(16_000.0, cfg)?;

    let mut in_l = [0.0_f32; 300];
    let in_r = [0.0_f32; 300];
    let mut out_l = [0.0_f32; 300];
    let mut out_r = [0.0_f32; 300];
    in_l[0] = 0.9;

    dsp.process_block(&in_l, &in_r, &mut out_l, &mut out_r)?;

    let mut max_l = 0.0_f32;
    let mut max_r = 0.0_f32;
    for i in 0..300 {
        max_l = max_l.max(out_l[i].abs());
        max_r = max_r.max(out_r[i].abs());
    }
    assert!(max_l > 0.3);
    assert!(max_r < 1.0e-6);
    Ok(())
}

#[test]
fn multi_tap_produces_multiple_distinct_echoes() -> Result<(), PingPongDelayError> {
    let mut cfg = PingPongDelayConfig::default_with_time(5.0)?;
    cfg.feedback = 0.0;
    cfg.mix = 1.0;
    cfg.mono_input_sum = false;
    cfg.taps[0] = DelayTapConfig::new(5.0, 0.8, -0.8)?;
    cfg.taps[1] = DelayTapConfig::new(15.0, 0.6, 0.8)?;

    let mut dsp = StereoPingPongDelay::<2048>::new(16_000.0, cfg)?;

    let mut in_l = [0.0_f32; 300];
    let mut in_r = [0.0_f32; 300];
    let mut out_l = [0.0_f32; 300];
    let mut out_r = [0.0_f32; 300];
    in_l[0] = 1.0;
    in_r[0] = 1.0;

    let telemetry = dsp.process_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    assert_eq!(telemetry.active_taps, 2);

    let mut tap1_energy = 0.0_f32;
    for i in 76..=84 {
        tap1_energy += out_l[i] * out_l[i] + out_r[i] * out_r[i];
    }
    let mut tap2_energy = 0.0_f32;
    for i in 236..=244 {
        tap2_energy += out_l[i] * out_l[i] + out_r[i] * out_r[i];
    }
    assert!(tap1_energy > 0.1);
    assert!(tap2_energy > 0.05);
    Ok(())
}

#[test]
fn cross_reverse_inverts_cross_feedback_polarity() -> Result<(), PingPongDelayError> {
    let mut cfg = PingPongDelayConfig::default_with_time(10.0)?;
    cfg.mode = DelayMode::CrossReverse;
    cfg.feedback = 0.7;
    cfg.cross_feed = 1.0;
    cfg.mix = 1.0;
    cfg.low_pass_hz = 7_500.0;
    cfg.high_pass_hz = 20.0;
    cfg.mono_input_sum = false;

    let mut dsp = StereoPingPongDelay::<2048>::new(16_000.0, cfg)?;
    let mut in_l = [0.0_f32; 400];
    let in_r = [0.0_f32; 400];
    let mut out_l = [0.0_f32; 400];
    let mut out_r = [0.0_f32; 400];
    in_l[0] = 0.8;

    dsp.process_block(&in_l, &in_r, &mut out_l, &mut out_r)?;

    let mut echo1_l = 0.0_f32;
    for i in 156..=164 {
        if out_l[i].abs() > echo1_l.abs() {
            echo1_l = out_l[i];
        }
    }
    let mut echo2_r = 0.0_f32;
    for i in 314..=326 {
        if out_r[i].abs() > echo2_r.abs() {
            echo2_r = out_r[i];
        }
    }
    assert!(echo1_l > 0.2);
    assert!(echo2_r < -0.1);
    Ok(())
}

#[test]
fn non_finite_inputs_are_clamped_and_counted() -> Result<(), PingPongDelayError> {
    let mut dsp = build_basic_delay()?;
    let in_l = [f32::NAN, f32::INFINITY, 0.2, 0.0];
    let in_r = [0.0, f32::NEG_INFINITY, 0.2, 0.0];
    let mut out_l = [0.0_f32; 4];
    let mut out_r = [0.0_f32; 4];

    let tel = dsp.process_block(&in_l, &in_r, &mut out_l, &mut out_r)?;
    assert_eq!(tel.non_finite_clamped, 3);
    for i in 0..4 {
        assert!(out_l[i].is_finite());
        assert!(out_r[i].is_finite());
    }
    Ok(())
}

#[test]
fn tempo_sync_computes_quarter_dotted_and_triplet() -> Result<(), PingPongDelayError> {
    let quarter = tempo_sync_delay_ms(120.0, 1, 4, false, false)?;
    assert!((quarter - 500.0).abs() < 0.01);

    let dotted_eighth = tempo_sync_delay_ms(120.0, 1, 8, true, false)?;
    assert!((dotted_eighth - 375.0).abs() < 0.01);

    let triplet_eighth = tempo_sync_delay_ms(120.0, 1, 8, false, true)?;
    assert!((triplet_eighth - 166.666_7).abs() < 0.1);

    assert_eq!(
        tempo_sync_delay_ms(0.0, 1, 4, false, false),
        Err(PingPongDelayError::InvalidTempoBpm)
    );
    assert_eq!(
        tempo_sync_delay_ms(120.0, 0, 4, false, false),
        Err(PingPongDelayError::InvalidBeatDivision)
    );
    Ok(())
}

#[test]
fn validation_rejects_invalid_configurations() -> Result<(), PingPongDelayError> {
    let mut cfg = PingPongDelayConfig::default_with_time(10.0)?;
    cfg.feedback = 1.2;
    assert_eq!(
        StereoPingPongDelay::<2048>::new(48_000.0, cfg).err(),
        Some(PingPongDelayError::InvalidFeedback)
    );

    let mut cfg2 = PingPongDelayConfig::default_with_time(10.0)?;
    cfg2.taps[0].enabled = false;
    assert_eq!(
        StereoPingPongDelay::<2048>::new(48_000.0, cfg2).err(),
        Some(PingPongDelayError::ZeroActiveTaps)
    );

    let cfg3 = PingPongDelayConfig::default_with_time(10.0)?;
    assert_eq!(
        StereoPingPongDelay::<2048>::new(1_000.0, cfg3).err(),
        Some(PingPongDelayError::InvalidSampleRate)
    );

    let mut dsp = build_basic_delay()?;
    let in_l = [0.0_f32; 4];
    let in_r = [0.0_f32; 3];
    let mut out_l = [0.0_f32; 4];
    let mut out_r = [0.0_f32; 4];
    assert_eq!(
        dsp.process_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Err(PingPongDelayError::InvalidInputLength)
    );
    Ok(())
}

#[test]
fn reset_and_modulation_stay_bounded() -> Result<(), PingPongDelayError> {
    let mut cfg = PingPongDelayConfig::default_with_time(12.0)?;
    cfg.mod_rate_hz = 2.0;
    cfg.mod_depth_ms = 1.5;
    cfg.feedback = 0.9;
    cfg.mix = 1.0;

    let mut dsp = StereoPingPongDelay::<4096>::new(16_000.0, cfg)?;

    for i in 0..2000 {
        let inp = if i == 0 { 1.0 } else { 0.0 };
        let (l, r) = dsp.process_sample(inp, inp);
        assert!(l.is_finite() && r.is_finite());
        assert!(l.abs() <= 2.0 && r.abs() <= 2.0);
    }

    dsp.reset();
    let (l, r) = dsp.process_sample(0.0, 0.0);
    assert_eq!(l, 0.0);
    assert_eq!(r, 0.0);
    Ok(())
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let errs = [
        PingPongDelayError::InvalidSampleRate,
        PingPongDelayError::InvalidDelayCapacity,
        PingPongDelayError::InvalidTapIndex,
        PingPongDelayError::InvalidTapTime,
        PingPongDelayError::InvalidTapGain,
        PingPongDelayError::InvalidTapPan,
        PingPongDelayError::InvalidFeedback,
        PingPongDelayError::InvalidCrossFeed,
        PingPongDelayError::InvalidFilterCutoff,
        PingPongDelayError::InvalidMix,
        PingPongDelayError::InvalidStereoWidth,
        PingPongDelayError::InvalidModulation,
        PingPongDelayError::InvalidInputLength,
        PingPongDelayError::InvalidTempoBpm,
        PingPongDelayError::InvalidBeatDivision,
        PingPongDelayError::ZeroActiveTaps,
    ];
    for err in errs {
        let s = err.as_str();
        assert!(!s.is_empty());
        assert!(s.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
