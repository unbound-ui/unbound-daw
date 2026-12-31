use super::*;

#[test]
fn format_validation_covers_supported_rates_and_buffers() {
    for rate in SUPPORTED_SAMPLE_RATES_HZ {
        for frames in [
            MIN_BUFFER_FRAMES,
            64,
            128,
            256,
            512,
            1024,
            MAX_BUFFER_FRAMES,
        ] {
            let fmt = AudioStreamFormat::new(rate, frames, 2);
            assert!(fmt.is_ok());
        }
    }
    assert_eq!(
        AudioStreamFormat::new(22_050, 128, 2),
        Err(DeviceSwitchError::UnsupportedSampleRate(22_050))
    );
    assert_eq!(
        AudioStreamFormat::new(48_000, 16, 2),
        Err(DeviceSwitchError::InvalidBufferFrames(16))
    );
    assert_eq!(
        AudioStreamFormat::new(48_000, 4096, 2),
        Err(DeviceSwitchError::InvalidBufferFrames(4096))
    );
    assert_eq!(
        AudioStreamFormat::new(48_000, 128, 0),
        Err(DeviceSwitchError::InvalidChannelCount(0))
    );
    assert_eq!(
        AudioStreamFormat::new(48_000, 128, MAX_CHANNELS + 1),
        Err(DeviceSwitchError::InvalidChannelCount(MAX_CHANNELS + 1))
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        DeviceSwitchError::UnsupportedSampleRate(11_025),
        DeviceSwitchError::InvalidBufferFrames(8),
        DeviceSwitchError::InvalidChannelCount(0),
        DeviceSwitchError::InvalidFadeDuration,
        DeviceSwitchError::InvalidPeakCeiling,
        DeviceSwitchError::InvalidMaxSlew,
        DeviceSwitchError::BufferLengthMismatch {
            expected: 256,
            actual: 128,
        },
        DeviceSwitchError::EmptyDeviceToken,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = DeviceSwitchConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.fade_out_ms = f64::NAN;
    assert_eq!(cfg.validate(), Err(DeviceSwitchError::InvalidFadeDuration));

    cfg = DeviceSwitchConfig::default();
    cfg.max_peak = 1.5;
    assert_eq!(cfg.validate(), Err(DeviceSwitchError::InvalidPeakCeiling));

    cfg = DeviceSwitchConfig::default();
    cfg.max_slew_per_sample = 0.0;
    assert_eq!(cfg.validate(), Err(DeviceSwitchError::InvalidMaxSlew));
}

#[test]
fn hot_plug_disconnect_and_reconnect_fade_without_pops() {
    let fmt = AudioStreamFormat::new(48_000, 128, 2);
    let Ok(fmt) = fmt else {
        return;
    };
    let cfg = DeviceSwitchConfig {
        fade_out_ms: 2.0,
        hold_mute_ms: 1.0,
        fade_in_ms: 2.0,
        curve: FadeCurve::RaisedCosine,
        max_peak: 0.95,
        max_slew_per_sample: 0.25,
        enable_slew_limit: true,
    };
    let dsp = DeviceSwitchDsp::new(fmt, cfg, "usb-dac-01");
    assert!(dsp.is_ok());
    let Ok(mut dsp) = dsp else {
        return;
    };
    let initial_hash = dsp.device_id_hash();
    assert_ne!(initial_hash, 0);
    assert!(!dsp.is_transitioning());

    let input = [0.8_f64; 256];
    let mut output = [0.0_f64; 256];
    assert_eq!(dsp.process_interleaved_f64(&input, &mut output), Ok(128));
    assert!((output[255] - 0.8).abs() < 1.0e-12);

    assert!(dsp.trigger_hot_plug_disconnect("usb-dac-02").is_ok());
    assert_ne!(dsp.device_id_hash(), initial_hash);
    assert_eq!(dsp.phase(), SwitchPhase::FadingOut);
    assert!(dsp.is_transitioning());

    assert_eq!(dsp.process_interleaved_f64(&input, &mut output), Ok(128));
    assert_eq!(dsp.phase(), SwitchPhase::MutedHold);
    assert_eq!(dsp.current_gain(), 0.0);
    assert_eq!(output[255], 0.0);

    assert!(dsp.trigger_hot_plug_reconnect("usb-dac-02").is_ok());
    assert_eq!(dsp.phase(), SwitchPhase::FadingIn);
    assert_eq!(dsp.process_interleaved_f64(&input, &mut output), Ok(128));
    assert_eq!(dsp.phase(), SwitchPhase::Steady);
    assert!((output[255] - 0.8).abs() < 1.0e-12);

    let telemetry = dsp.telemetry();
    assert!(telemetry.observed_transition_peak <= 0.95);
    assert!(telemetry.observed_max_step_delta <= 0.25 + 1.0e-12);
    assert_eq!(
        telemetry.last_switch_reason,
        Some(SwitchReason::HotPlugReconnect)
    );
    assert!(telemetry.switch_count >= 2);
}

#[test]
fn reconfigure_sample_rate_and_buffer_size() {
    let start_fmt = AudioStreamFormat::new(44_100, 64, 2);
    let Ok(start_fmt) = start_fmt else {
        return;
    };
    let next_fmt = AudioStreamFormat::new(96_000, 1024, 2);
    let Ok(next_fmt) = next_fmt else {
        return;
    };
    let cfg = DeviceSwitchConfig {
        fade_out_ms: 1.0,
        hold_mute_ms: 0.5,
        fade_in_ms: 1.0,
        curve: FadeCurve::EqualPower,
        max_peak: 0.99,
        max_slew_per_sample: 0.5,
        enable_slew_limit: true,
    };
    let dsp = DeviceSwitchDsp::new(start_fmt, cfg, "built-in");
    let Ok(mut dsp) = dsp else {
        return;
    };

    assert!(dsp.request_reconfigure(next_fmt).is_ok());
    assert_eq!(dsp.phase(), SwitchPhase::FadingOut);
    let input = [0.4_f64; 128];
    let mut output = [0.0_f64; 128];
    assert_eq!(dsp.process_interleaved_f64(&input, &mut output), Ok(64));
    assert_eq!(dsp.format(), start_fmt);
    assert_eq!(dsp.process_interleaved_f64(&input, &mut output), Ok(64));
    assert_eq!(dsp.format(), next_fmt);
    assert_eq!(dsp.telemetry().reconfigure_count, 1);
    assert_eq!(
        dsp.telemetry().last_switch_reason,
        Some(SwitchReason::SampleRateChange)
    );

    let resize_fmt = AudioStreamFormat::new(96_000, 2048, 2);
    let Ok(resize_fmt) = resize_fmt else {
        return;
    };
    assert!(dsp.request_reconfigure(resize_fmt).is_ok());
    assert_eq!(
        dsp.telemetry().last_switch_reason,
        Some(SwitchReason::BufferResize)
    );
    assert!(dsp.apply_pending_reconfigure());
    assert!(!dsp.apply_pending_reconfigure());
    assert_eq!(dsp.format(), resize_fmt);
    assert_eq!(dsp.telemetry().reconfigure_count, 2);
}

#[test]
fn sanitizes_nan_inf_and_denormals_in_f64_and_f32() {
    let fmt = AudioStreamFormat::new(48_000, 32, 2);
    let Ok(fmt) = fmt else {
        return;
    };
    let dsp = DeviceSwitchDsp::new(fmt, DeviceSwitchConfig::default(), "studio-io");
    let Ok(mut dsp) = dsp else {
        return;
    };

    let input_f64 = [
        f64::NAN,
        f64::INFINITY,
        f64::NEG_INFINITY,
        1.0e-320_f64,
        -1.0e-35_f64,
        0.25_f64,
    ];
    let mut output_f64 = [0.0_f64; 6];
    assert_eq!(
        dsp.process_interleaved_f64(&input_f64, &mut output_f64),
        Ok(3)
    );
    for sample in output_f64 {
        assert!(sample.is_finite());
    }
    assert_eq!(output_f64[0], 0.0);
    assert_eq!(output_f64[1], 0.0);
    assert_eq!(output_f64[2], 0.0);
    assert_eq!(output_f64[3], 0.0);
    assert_eq!(output_f64[4], 0.0);
    assert!((output_f64[5] - 0.25).abs() < 1.0e-12);

    let input_f32 = [f32::NAN, f32::INFINITY, 1.0e-40_f32, -0.5_f32];
    let mut output_f32 = [0.0_f32; 4];
    assert_eq!(
        dsp.process_interleaved_f32(&input_f32, &mut output_f32),
        Ok(2)
    );
    for sample in output_f32 {
        assert!(sample.is_finite());
    }
    assert_eq!(output_f32[0], 0.0);
    assert_eq!(output_f32[1], 0.0);
    assert_eq!(output_f32[2], 0.0);
    assert!((output_f32[3] + 0.5).abs() < 1.0e-6);

    let tel = dsp.telemetry();
    assert!(tel.sanitized_non_finite_count >= 5);
    assert!(tel.flushed_denormal_count >= 3);
    dsp.reset_telemetry();
    assert_eq!(dsp.telemetry().sanitized_non_finite_count, 0);
}

#[test]
fn transition_peak_ceiling_and_slew_limit_hold() {
    let fmt = AudioStreamFormat::new(48_000, 64, 2);
    let Ok(fmt) = fmt else {
        return;
    };
    let cfg = DeviceSwitchConfig {
        fade_out_ms: 1.0,
        hold_mute_ms: 0.0,
        fade_in_ms: 1.0,
        curve: FadeCurve::Linear,
        max_peak: 0.8,
        max_slew_per_sample: 0.2,
        enable_slew_limit: true,
    };
    let dsp = DeviceSwitchDsp::new(fmt, cfg, "master-out");
    let Ok(mut dsp) = dsp else {
        return;
    };

    let outgoing = [2.5_f64; 128];
    let incoming = [-2.5_f64; 128];
    let mut output = [0.0_f64; 128];
    assert_eq!(
        dsp.process_crossfade_pair_f64(&outgoing, &incoming, &mut output),
        Ok(64)
    );
    for sample in output {
        assert!(sample.abs() <= 0.8 + 1.0e-12);
    }
    let tel = dsp.telemetry();
    assert!(tel.peak_clamped_count > 0 || tel.slew_limited_count > 0);
    assert!(tel.observed_transition_peak <= 0.8 + 1.0e-12);
    assert!(tel.observed_max_step_delta <= 0.2 + 1.0e-12);
}

#[test]
fn in_place_and_manual_mute_and_mismatch_errors() {
    let fmt = AudioStreamFormat::new(48_000, 32, 2);
    let Ok(fmt) = fmt else {
        return;
    };
    let dsp = DeviceSwitchDsp::new(fmt, DeviceSwitchConfig::default(), "phones");
    let Ok(mut dsp) = dsp else {
        return;
    };

    let mut odd_buf = [0.1_f64; 3];
    assert!(matches!(
        dsp.process_in_place_f64(&mut odd_buf),
        Err(DeviceSwitchError::BufferLengthMismatch { .. })
    ));

    let mut buf = [0.5_f64; 64];
    dsp.trigger_manual_mute(true);
    assert_eq!(dsp.process_in_place_f64(&mut buf), Ok(32));
    assert!(buf[63].abs() < 0.5);

    dsp.trigger_manual_mute(false);
    assert_eq!(dsp.phase(), SwitchPhase::FadingIn);

    assert_eq!(
        dsp.trigger_hot_plug_disconnect("   "),
        Err(DeviceSwitchError::EmptyDeviceToken)
    );
    assert_eq!(
        dsp.trigger_hot_plug_reconnect(""),
        Err(DeviceSwitchError::EmptyDeviceToken)
    );
}
