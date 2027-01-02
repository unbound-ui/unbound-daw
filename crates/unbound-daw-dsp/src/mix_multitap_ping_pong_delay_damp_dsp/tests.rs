use super::{
    DelaySyncMode, MultitapPingPongDelay, NoteDivision, PingPongChannelMode, PingPongDelayConfig,
    PingPongDelayError, TapSpec, clamp_feedback_safe, compute_tempo_delay_samples,
    soft_clamp_sample,
};

const TEST_BUF: usize = 4096;

#[test]
fn validation_rejects_bad_parameters_with_chinese_messages() {
    let mut cfg = PingPongDelayConfig::default_with_sample_rate(4_000.0);
    let err = cfg.validate().err();
    assert_eq!(err, Some(PingPongDelayError::InvalidSampleRate));
    if let Some(e) = err {
        let msg = format!("{e}");
        assert!(msg.contains("采样率"));
    }

    cfg = PingPongDelayConfig::default_with_sample_rate(48_000.0);
    cfg.damping_cutoff_hz = 50.0;
    assert_eq!(
        cfg.validate().err(),
        Some(PingPongDelayError::InvalidDampingCutoff)
    );

    cfg = PingPongDelayConfig::default_with_sample_rate(48_000.0);
    cfg.feedback = f32::NAN;
    assert_eq!(
        cfg.validate().err(),
        Some(PingPongDelayError::InvalidFeedback)
    );

    cfg = PingPongDelayConfig::default_with_sample_rate(48_000.0);
    cfg.cross_feed = 1.5;
    assert_eq!(
        cfg.validate().err(),
        Some(PingPongDelayError::InvalidCrossFeed)
    );

    cfg = PingPongDelayConfig::default_with_sample_rate(48_000.0);
    cfg.tap_count = 0;
    assert_eq!(
        cfg.validate().err(),
        Some(PingPongDelayError::InvalidTapCount)
    );
}

#[test]
fn feedback_safety_clamp_bounds_extreme_values() {
    let res_pos = clamp_feedback_safe(1.5);
    assert!(matches!(res_pos, Ok((v, true)) if (v - 0.96).abs() < 1.0e-6));

    let res_neg = clamp_feedback_safe(-1.8);
    assert!(matches!(res_neg, Ok((v, true)) if (v + 0.96).abs() < 1.0e-6));

    let res_ok = clamp_feedback_safe(0.55);
    assert!(matches!(res_ok, Ok((v, false)) if (v - 0.55).abs() < 1.0e-6));

    assert_eq!(
        clamp_feedback_safe(f32::INFINITY).err(),
        Some(PingPongDelayError::InvalidFeedback)
    );
}

#[test]
fn soft_clamp_sample_preserves_linear_region_and_bounds_peaks() {
    let (lin, did_clamp_lin) = soft_clamp_sample(0.4, 1.0);
    assert!(!did_clamp_lin);
    assert!((lin - 0.4).abs() < 1.0e-6);

    let (sat_pos, did_clamp_pos) = soft_clamp_sample(10.0, 1.0);
    assert!(did_clamp_pos);
    assert!(sat_pos > 0.75 && sat_pos < 1.0);

    let (sat_neg, did_clamp_neg) = soft_clamp_sample(-10.0, 1.0);
    assert!(did_clamp_neg);
    assert!(sat_neg < -0.75 && sat_neg > -1.0);

    let (nan_out, did_clamp_nan) = soft_clamp_sample(f32::NAN, 1.0);
    assert!(did_clamp_nan);
    assert_eq!(nan_out, 0.0);
}

#[test]
fn tempo_sync_stepping_changes_target_delays() {
    let sr = 8_000.0;
    let bpm = 120.0;
    let quarter_samples = compute_tempo_delay_samples(bpm, NoteDivision::Quarter, sr);
    assert!(matches!(quarter_samples, Ok(v) if (v - 4_000.0).abs() < 1.0));

    let cfg = PingPongDelayConfig {
        sample_rate_hz: sr,
        sync_mode: DelaySyncMode::TempoSync {
            bpm,
            left: NoteDivision::Eighth,
            right: NoteDivision::Sixteenth,
        },
        ..PingPongDelayConfig::default_with_sample_rate(sr)
    };
    let mut dsp = match MultitapPingPongDelay::<TEST_BUF>::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let (before_l, before_r) = dsp.target_delays_samples();
    assert!(before_l > before_r);

    let stepped_up = dsp.step_division_longer();
    assert_eq!(
        stepped_up,
        Ok((NoteDivision::DottedEighth, NoteDivision::TripletEighth))
    );
    let (after_l, after_r) = dsp.target_delays_samples();
    assert!(after_l > before_l);
    assert!(after_r > before_r);

    let stepped_down = dsp.step_division_shorter();
    assert_eq!(
        stepped_down,
        Ok((NoteDivision::Eighth, NoteDivision::Sixteenth))
    );
}

#[test]
fn ping_pong_cross_feedback_alternates_channels() {
    let sr = 8_000.0;
    let cfg = PingPongDelayConfig {
        sample_rate_hz: sr,
        sync_mode: DelaySyncMode::FreeMs {
            left_ms: 4.0,
            right_ms: 4.0,
        },
        channel_mode: PingPongChannelMode::LeftFirst,
        feedback: 0.7,
        cross_feed: 1.0,
        damping_cutoff_hz: 10_000.0,
        wet_mix: 1.0,
        dry_mix: 0.0,
        stereo_width: 1.0,
        soft_clip_threshold: 2.0,
        taps: [
            TapSpec {
                ratio: 1.0,
                gain: 1.0,
                pan: 0.0,
            },
            TapSpec::primary(),
            TapSpec::primary(),
            TapSpec::primary(),
        ],
        tap_count: 1,
    };
    let mut dsp = match MultitapPingPongDelay::<TEST_BUF>::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    dsp.snap_delay_to_target();

    let mut out_l = [0.0f32; 160];
    let mut out_r = [0.0f32; 160];
    let mut in_l = [0.0f32; 160];
    let in_r = [0.0f32; 160];
    in_l[0] = 1.0;

    assert_eq!(
        dsp.process_block(&in_l, &in_r, &mut out_l, &mut out_r),
        Ok(())
    );

    let energy_l_bounce1: f32 = out_l[25..45].iter().map(|v| v * v).sum();
    let energy_r_bounce1: f32 = out_r[25..45].iter().map(|v| v * v).sum();
    assert!(energy_l_bounce1 > energy_r_bounce1 * 0.25);

    let energy_r_bounce2: f32 = out_r[58..78].iter().map(|v| v * v).sum();
    assert!(energy_r_bounce2 > 1.0e-3);
}

#[test]
fn damping_lowpass_attenuates_high_frequency_feedback_faster() {
    let sr = 16_000.0;
    let base_cfg = PingPongDelayConfig {
        sample_rate_hz: sr,
        sync_mode: DelaySyncMode::FreeMs {
            left_ms: 2.0,
            right_ms: 2.0,
        },
        channel_mode: PingPongChannelMode::DualStereo,
        feedback: 0.75,
        cross_feed: 0.0,
        damping_cutoff_hz: 400.0,
        wet_mix: 1.0,
        dry_mix: 0.0,
        stereo_width: 1.0,
        soft_clip_threshold: 2.0,
        taps: [
            TapSpec::primary(),
            TapSpec::primary(),
            TapSpec::primary(),
            TapSpec::primary(),
        ],
        tap_count: 1,
    };
    let mut dark = match MultitapPingPongDelay::<TEST_BUF>::new(base_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut bright_cfg = base_cfg;
    bright_cfg.damping_cutoff_hz = 12_000.0;
    let mut bright = match MultitapPingPongDelay::<TEST_BUF>::new(bright_cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    dark.snap_delay_to_target();
    bright.snap_delay_to_target();

    let mut dark_energy = 0.0f32;
    let mut bright_energy = 0.0f32;
    let mut idx = 0usize;
    while idx < 256 {
        let sig = if idx < 32 {
            if idx % 2 == 0 { 0.8 } else { -0.8 }
        } else {
            0.0
        };
        let (dl, dr) = dark.process_frame(sig, sig);
        let (bl, br) = bright.process_frame(sig, sig);
        if idx >= 64 {
            dark_energy += dl * dl + dr * dr;
            bright_energy += bl * bl + br * br;
        }
        idx += 1;
    }
    assert!(bright_energy > dark_energy * 2.0);
}

#[test]
fn extreme_feedback_and_nan_input_stay_bounded_and_record_telemetry() {
    let sr = 8_000.0;
    let cfg = PingPongDelayConfig {
        sample_rate_hz: sr,
        sync_mode: DelaySyncMode::FreeMs {
            left_ms: 2.0,
            right_ms: 3.0,
        },
        channel_mode: PingPongChannelMode::DualStereo,
        feedback: 2.5,
        soft_clip_threshold: 0.8,
        wet_mix: 1.0,
        dry_mix: 0.5,
        ..PingPongDelayConfig::default_with_sample_rate(sr)
    };
    let mut dsp = match MultitapPingPongDelay::<TEST_BUF>::new(cfg) {
        Ok(d) => d,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!((dsp.effective_feedback() - 0.96).abs() < 1.0e-6);
    assert!(dsp.telemetry().feedback_clamped_flag);

    let mut idx = 0usize;
    while idx < 512 {
        let (xl, xr) = if idx == 0 {
            (5.0, -5.0)
        } else if idx == 10 {
            (f32::NAN, f32::INFINITY)
        } else {
            (0.25, -0.25)
        };
        let (ol, or) = dsp.process_frame(xl, xr);
        assert!(ol.is_finite() && or.is_finite());
        assert!(ol.abs() < 5.0 && or.abs() < 5.0);
        idx += 1;
    }
    let tel = dsp.telemetry();
    assert!(tel.clamp_events > 0);
    assert!(tel.peak_feedback <= 0.8 + 1.0e-4);
}
