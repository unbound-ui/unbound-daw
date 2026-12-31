use super::{TapeEchoError, TapeEchoMultiheadDsp, TapeEchoParams, TapeHeadMode};

#[test]
fn head_selector_mapping_roundtrip() {
    for selector in 1..=12 {
        let parsed = TapeHeadMode::from_selector(selector);
        assert!(parsed.is_ok());
        if let Ok(mode) = parsed {
            assert_eq!(mode.selector_number(), selector);
            assert!(!mode.label_zh().is_empty());
        }
    }
    assert_eq!(
        TapeHeadMode::from_selector(0),
        Err(TapeEchoError::InvalidHeadSelector)
    );
    assert_eq!(
        TapeHeadMode::from_selector(13),
        Err(TapeEchoError::InvalidHeadSelector)
    );
}

#[test]
fn param_validation_rejects_invalid_ranges() {
    let base = TapeEchoParams::default();
    assert_eq!(
        TapeEchoMultiheadDsp::new(4_000.0, base).err(),
        Some(TapeEchoError::InvalidSampleRate)
    );
    let mut bad_speed = base;
    bad_speed.repeat_rate_ratio = 8.0;
    assert_eq!(
        bad_speed.validate(48_000.0),
        Err(TapeEchoError::InvalidSpeedRatio)
    );
    let mut bad_fb = base;
    bad_fb.intensity = 1.5;
    assert_eq!(
        bad_fb.validate(48_000.0),
        Err(TapeEchoError::InvalidFeedback)
    );
    let mut bad_mix = base;
    bad_mix.echo_volume = -0.1;
    assert_eq!(bad_mix.validate(48_000.0), Err(TapeEchoError::InvalidMix));
    let mut bad_tone = base;
    bad_tone.bandpass_low_hz = 5_000.0;
    bad_tone.bandpass_high_hz = 3_000.0;
    assert_eq!(bad_tone.validate(48_000.0), Err(TapeEchoError::InvalidTone));
}

#[test]
fn clamped_params_are_always_valid() {
    let dirty = TapeEchoParams {
        mode: TapeHeadMode::AllAndReverb,
        repeat_rate_ratio: f32::NAN,
        intensity: 99.0,
        echo_volume: -2.0,
        dry_mix: f32::INFINITY,
        reverb_volume: 2.0,
        wow_depth: -1.0,
        flutter_depth: 5.0,
        bandpass_low_hz: 20_000.0,
        bandpass_high_hz: 10.0,
        drive: 3.0,
        stereo_spread: -0.5,
        bypass: false,
    };
    let clean = dirty.clamped(48_000.0);
    assert!(clean.validate(48_000.0).is_ok());
}

#[test]
fn impulse_produces_delayed_head_echo() {
    let params = TapeEchoParams {
        mode: TapeHeadMode::Head1,
        repeat_rate_ratio: 1.0,
        intensity: 0.45,
        echo_volume: 0.9,
        dry_mix: 0.0,
        reverb_volume: 0.0,
        wow_depth: 0.0,
        flutter_depth: 0.0,
        bandpass_low_hz: 120.0,
        bandpass_high_hz: 4_500.0,
        drive: 0.25,
        stereo_spread: 0.0,
        bypass: false,
    };
    let dsp_res = TapeEchoMultiheadDsp::new(48_000.0, params);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let mut early_energy = 0.0_f32;
        let mut echo_peak = 0.0_f32;
        for i in 0..10_000 {
            let x = if i == 0 { 1.0 } else { 0.0 };
            let (l, r) = dsp.process_mono_frame(x);
            let mag = l.abs().max(r.abs());
            if i < 4_000 {
                early_energy += mag;
            } else if mag > echo_peak {
                echo_peak = mag;
            }
        }
        assert!(early_energy < 0.01);
        assert!(echo_peak > 0.05);
        assert_eq!(dsp.telemetry().frames_processed, 10_000);
    }
}

#[test]
fn reverb_only_mode_outputs_spring_tail() {
    let params = TapeEchoParams {
        mode: TapeHeadMode::ReverbOnly,
        dry_mix: 0.0,
        echo_volume: 0.0,
        reverb_volume: 0.85,
        ..TapeEchoParams::default()
    };
    let dsp_res = TapeEchoMultiheadDsp::new(48_000.0, params);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let mut tail_energy = 0.0_f32;
        for i in 0..4_000 {
            let x = if i == 0 { 1.0 } else { 0.0 };
            let (l, r) = dsp.process_mono_frame(x);
            if i > 1_000 {
                tail_energy += l.abs() + r.abs();
            }
        }
        assert!(tail_energy > 0.1);
    }
}

#[test]
fn high_intensity_self_oscillation_stays_bounded() {
    let params = TapeEchoParams {
        mode: TapeHeadMode::Head1And2,
        repeat_rate_ratio: 2.0,
        intensity: 1.18,
        echo_volume: 0.8,
        dry_mix: 0.2,
        drive: 0.65,
        ..TapeEchoParams::default()
    };
    let dsp_res = TapeEchoMultiheadDsp::new(48_000.0, params);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        for i in 0..16_000 {
            let x = if i == 0 { 0.8 } else { 0.0 };
            let (l, r) = dsp.process_mono_frame(x);
            assert!(l.is_finite() && r.is_finite());
            assert!(l.abs() <= 2.0 && r.abs() <= 2.0);
        }
        let tele = dsp.telemetry();
        assert!(tele.saturation_peak <= 1.0);
        assert!(tele.feedback_energy > 0.0);
    }
}

#[test]
fn non_finite_inputs_are_sanitized() {
    let dsp_res = TapeEchoMultiheadDsp::new(48_000.0, TapeEchoParams::default());
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let (l1, r1) = dsp.process_stereo_frame(f32::NAN, f32::INFINITY);
        let (l2, r2) = dsp.process_stereo_frame(f32::NEG_INFINITY, 0.25);
        assert!(l1.is_finite() && r1.is_finite());
        assert!(l2.is_finite() && r2.is_finite());
    }
}

#[test]
fn bypass_and_block_processing_behave() {
    let mut params = TapeEchoParams::default();
    params.bypass = true;
    let dsp_res = TapeEchoMultiheadDsp::new(48_000.0, params);
    assert!(dsp_res.is_ok());
    if let Ok(mut dsp) = dsp_res {
        let in_l = [0.25_f32, -0.5, 0.75, -0.125];
        let in_r = [-0.25_f32, 0.5, -0.75, 0.125];
        let mut out_l = [0.0_f32; 4];
        let mut out_r = [0.0_f32; 4];
        assert_eq!(
            dsp.process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r),
            Ok(())
        );
        assert_eq!(out_l, in_l);
        assert_eq!(out_r, in_r);

        let mut short_out = [0.0_f32; 2];
        assert_eq!(
            dsp.process_stereo_block(&in_l, &in_r, &mut short_out, &mut out_r),
            Err(TapeEchoError::InvalidBuffer)
        );
    }
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        TapeEchoError::InvalidSampleRate,
        TapeEchoError::InvalidSpeedRatio,
        TapeEchoError::InvalidHeadSelector,
        TapeEchoError::InvalidParameter,
        TapeEchoError::InvalidFeedback,
        TapeEchoError::InvalidMix,
        TapeEchoError::InvalidTone,
        TapeEchoError::InvalidBuffer,
    ];
    for err in errors {
        let msg = err.message_zh();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
    }
}
