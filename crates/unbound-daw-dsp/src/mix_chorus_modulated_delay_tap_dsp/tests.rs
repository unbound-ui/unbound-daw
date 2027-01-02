use super::*;

#[test]
fn config_validation_rejects_invalid_parameters_with_zh_messages() {
    let mut cfg = ChorusConfig::default_quad(48000.0);
    cfg.sample_rate_hz = 1000.0;
    let err = ChorusModulatedDelayTapDsp::new(cfg).err();
    assert_eq!(err, Some(ChorusTapError::InvalidSampleRate));
    assert!(
        ChorusTapError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    cfg = ChorusConfig::default_quad(48000.0);
    cfg.tap_count = 0;
    assert_eq!(
        ChorusModulatedDelayTapDsp::new(cfg).err(),
        Some(ChorusTapError::InvalidTapCount)
    );

    cfg = ChorusConfig::default_quad(48000.0);
    cfg.tap_count = 5;
    assert_eq!(
        ChorusModulatedDelayTapDsp::new(cfg).err(),
        Some(ChorusTapError::InvalidTapCount)
    );

    cfg = ChorusConfig::default_quad(48000.0);
    cfg.feedback = 0.99;
    assert_eq!(
        ChorusModulatedDelayTapDsp::new(cfg).err(),
        Some(ChorusTapError::InvalidFeedback)
    );

    cfg = ChorusConfig::default_quad(48000.0);
    cfg.mix = 1.5;
    assert_eq!(
        ChorusModulatedDelayTapDsp::new(cfg).err(),
        Some(ChorusTapError::InvalidMix)
    );

    cfg = ChorusConfig::default_quad(48000.0);
    cfg.depth_ms = 25.0;
    assert_eq!(
        ChorusModulatedDelayTapDsp::new(cfg).err(),
        Some(ChorusTapError::InvalidDepthMs)
    );

    cfg = ChorusConfig::default_quad(48000.0);
    cfg.tone_cutoff_hz = 100.0;
    assert_eq!(
        ChorusModulatedDelayTapDsp::new(cfg).err(),
        Some(ChorusTapError::InvalidToneCutoffHz)
    );

    cfg = ChorusConfig::default_quad(48000.0);
    cfg.high_pass_hz = 10.0;
    assert_eq!(
        ChorusModulatedDelayTapDsp::new(cfg).err(),
        Some(ChorusTapError::InvalidHighPassHz)
    );
}

#[test]
fn capacity_limit_blocks_overflow_at_high_sample_rate() {
    let mut cfg = ChorusConfig::default_quad(192000.0);
    cfg.base_delay_ms = 30.0;
    cfg.depth_ms = 5.0;
    let err = ChorusModulatedDelayTapDsp::new(cfg).err();
    assert_eq!(err, Some(ChorusTapError::DelayExceedsCapacity));
    assert!(
        ChorusTapError::DelayExceedsCapacity
            .message_zh()
            .contains("容量")
    );
}

#[test]
fn non_finite_input_and_length_mismatch_are_rejected() -> Result<(), ChorusTapError> {
    let mut dsp = ChorusModulatedDelayTapDsp::new(ChorusConfig::default_quad(48000.0))?;
    assert_eq!(
        dsp.process_frame(f32::NAN, 0.0).err(),
        Some(ChorusTapError::NonFiniteInput)
    );
    assert_eq!(
        dsp.process_frame(0.0, f32::INFINITY).err(),
        Some(ChorusTapError::NonFiniteInput)
    );

    let mut left = [0.0_f32; 8];
    let mut right = [0.0_f32; 4];
    assert_eq!(
        dsp.process_stereo_in_place(&mut left, &mut right).err(),
        Some(ChorusTapError::BufferLengthMismatch)
    );
    Ok(())
}

#[test]
fn impulse_produces_delayed_wet_stereo_taps() -> Result<(), ChorusTapError> {
    let mut cfg = ChorusConfig::default_dual(48000.0);
    cfg.base_delay_ms = 5.0;
    cfg.depth_ms = 0.0;
    cfg.mix = 1.0;
    cfg.feedback = 0.0;
    cfg.tone_cutoff_hz = 18000.0;
    cfg.high_pass_hz = 20.0;
    cfg.taps[0].delay_offset_ms = 0.0;
    cfg.taps[1].delay_offset_ms = 5.0;

    let mut dsp = ChorusModulatedDelayTapDsp::new(cfg)?;

    let mut left_energy_early = 0.0_f32;
    let mut left_energy_tap0 = 0.0_f32;
    let mut right_energy_tap1 = 0.0_f32;
    let mut n = 0usize;
    while n < 800 {
        let inp = if n == 0 { 0.8 } else { 0.0 };
        let (out_l, out_r) = dsp.process_frame(inp, inp)?;
        assert!(out_l.is_finite() && out_r.is_finite());
        if n < 200 {
            left_energy_early += abs_f32(out_l);
        } else if n < 280 {
            left_energy_tap0 += abs_f32(out_l);
        } else if n >= 440 && n < 520 {
            right_energy_tap1 += abs_f32(out_r);
        }
        n += 1;
    }

    assert!(left_energy_early < 1.0e-5);
    assert!(left_energy_tap0 > 0.05);
    assert!(right_energy_tap1 > 0.05);
    assert_eq!(dsp.telemetry().processed_frames, 800);
    Ok(())
}

#[test]
fn lfo_modulation_varies_tap_delay_continuously() -> Result<(), ChorusTapError> {
    let mut cfg = ChorusConfig::default_quad(48000.0);
    cfg.rate_hz = 2.0;
    cfg.depth_ms = 4.0;
    let mut dsp = ChorusModulatedDelayTapDsp::new(cfg)?;

    let mut min_delay = 100.0_f32;
    let mut max_delay = 0.0_f32;
    let mut i = 0;
    while i < 24000 {
        let phase = (i as f32) * 440.0 / 48000.0;
        let sample = sin_turns_f32(phase) * 0.25;
        let _ = dsp.process_frame(sample, sample)?;
        if let Some(d) = dsp.read_tap_delay_ms(0) {
            if d < min_delay {
                min_delay = d;
            }
            if d > max_delay {
                max_delay = d;
            }
        }
        i += 1;
    }

    assert!(max_delay - min_delay > 3.5);
    assert!(dsp.read_tap_delay_ms(4).is_none());
    Ok(())
}

#[test]
fn dry_only_mix_preserves_input_verbatim() -> Result<(), ChorusTapError> {
    let mut cfg = ChorusConfig::default_quad(48000.0);
    cfg.mix = 0.0;
    let mut dsp = ChorusModulatedDelayTapDsp::new(cfg)?;

    let mut left = [0.1, -0.35, 0.5, -0.2, 0.0, 0.72];
    let mut right = [-0.15, 0.4, -0.6, 0.25, 0.3, -0.5];
    let orig_l = left;
    let orig_r = right;
    dsp.process_stereo_in_place(&mut left, &mut right)?;
    assert_eq!(left, orig_l);
    assert_eq!(right, orig_r);
    Ok(())
}

#[test]
fn high_feedback_stays_bounded_and_records_soft_clip_events() -> Result<(), ChorusTapError> {
    let mut cfg = ChorusConfig::default_quad(48000.0);
    cfg.feedback = 0.85;
    cfg.mix = 0.8;
    let mut dsp = ChorusModulatedDelayTapDsp::new(cfg)?;

    let mut i = 0;
    while i < 8000 {
        let phase = (i as f32) * 220.0 / 48000.0;
        let sample = sin_turns_f32(phase) * 0.95;
        let (out_l, out_r) = dsp.process_frame(sample, -sample)?;
        assert!(out_l.is_finite() && out_r.is_finite());
        assert!(abs_f32(out_l) < 8.0 && abs_f32(out_r) < 8.0);
        i += 1;
    }
    assert!(dsp.telemetry().clipped_feedback_events > 0);
    Ok(())
}

#[test]
fn reset_and_peak_reset_restore_initial_state() -> Result<(), ChorusTapError> {
    let mut dsp = ChorusModulatedDelayTapDsp::new(ChorusConfig::default_quad(48000.0))?;
    let mut i = 0;
    while i < 1024 {
        let _ = dsp.process_frame(0.5, -0.5)?;
        i += 1;
    }
    assert!(dsp.telemetry().out_peak_left > 0.0);
    dsp.reset_peaks();
    assert_eq!(dsp.telemetry().out_peak_left, 0.0);
    assert_eq!(dsp.telemetry().wet_peak_right, 0.0);
    assert_eq!(dsp.telemetry().processed_frames, 1024);

    dsp.reset();
    assert_eq!(dsp.telemetry().processed_frames, 0);
    assert_eq!(dsp.telemetry().lfo_phase_turns, 0.0);
    assert_eq!(dsp.telemetry().clipped_feedback_events, 0);
    Ok(())
}

#[test]
fn all_lfo_waveforms_and_error_display_work() {
    let waveforms = [
        LfoWaveform::Sine,
        LfoWaveform::Triangle,
        LfoWaveform::WarmSine,
    ];
    for wf in waveforms {
        let mut p = 0.0_f32;
        while p < 1.0 {
            let v = lfo_wave_sample(p, wf);
            assert!(v.is_finite() && v >= -1.0 && v <= 1.0);
            p += 0.05;
        }
    }
    let msg = ChorusTapError::InvalidTapPan.message_zh();
    assert!(msg.contains("声像"));
    assert!(
        ChorusTapError::BufferLengthMismatch
            .message_zh()
            .contains("缓冲区长度")
    );
}
