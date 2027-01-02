use super::*;

fn sine_sample(sample_index: usize, freq_hz: f32, sample_rate_hz: f32, amp: f32) -> f32 {
    let phase = TAU_F64 * (freq_hz as f64) * (sample_index as f64) / (sample_rate_hz as f64);
    let (s, _) = sin_cos_f64(phase);
    (s as f32) * amp
}

fn count_rising_zero_crossings(samples: &[f32]) -> usize {
    let mut count = 0usize;
    for pair in samples.windows(2) {
        if pair[0] <= 0.0 && pair[1] > 0.0 {
            count += 1;
        }
    }
    count
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let mut acc = 0.0_f64;
    for &s in samples {
        acc += (s as f64) * (s as f64);
    }
    let mean = acc / (samples.len() as f64);
    sqrt_approx(mean) as f32
}

fn sqrt_approx(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let mut est = if x >= 1.0 { x } else { 1.0 };
    for _ in 0..24 {
        est = 0.5 * (est + x / est);
    }
    est
}

#[test]
fn config_validation_and_chinese_errors() {
    let sr = 48_000.0;
    assert!(SubOctaveConfig::standard(sr).validate().is_ok());
    assert!(
        SubOctaveConfig::preset_bass_thickener(sr)
            .validate()
            .is_ok()
    );
    assert!(
        SubOctaveConfig::preset_synth_sub_drop(sr)
            .validate()
            .is_ok()
    );
    assert!(
        SubOctaveConfig::preset_guitar_octave_down(sr)
            .validate()
            .is_ok()
    );

    let mut bad = SubOctaveConfig::standard(sr);
    bad.sample_rate_hz = 1_000.0;
    let err = bad.validate();
    assert_eq!(err, Err(SubOctaveError::InvalidSampleRate));
    if let Err(e) = err {
        let text = format!("{e}");
        assert!(text.contains("采样率"));
    }

    let mut bad_filter = SubOctaveConfig::standard(sr);
    bad_filter.tracking_hpf_hz = 180.0;
    bad_filter.tracking_lpf_hz = 150.0;
    assert_eq!(
        bad_filter.validate(),
        Err(SubOctaveError::InvalidTrackingFilterRange)
    );

    let mut bad_schmitt = SubOctaveConfig::standard(sr);
    bad_schmitt.schmitt_threshold = 0.5;
    assert_eq!(
        bad_schmitt.validate(),
        Err(SubOctaveError::InvalidSchmittThreshold)
    );

    let mut bad_period = SubOctaveConfig::standard(sr);
    bad_period.min_trigger_period_samples = 2;
    assert_eq!(
        bad_period.validate(),
        Err(SubOctaveError::InvalidMinTriggerPeriod)
    );

    let mut bad_env = SubOctaveConfig::standard(sr);
    bad_env.env_attack_ms = 0.0;
    assert_eq!(
        bad_env.validate(),
        Err(SubOctaveError::InvalidEnvelopeTimes)
    );

    let mut bad_gate = SubOctaveConfig::standard(sr);
    bad_gate.env_gate_threshold = 0.5;
    assert_eq!(
        bad_gate.validate(),
        Err(SubOctaveError::InvalidGateThreshold)
    );

    let mut bad_lpf = SubOctaveConfig::standard(8_000.0);
    bad_lpf.sub_lpf_cutoff_hz = 4_500.0;
    assert_eq!(bad_lpf.validate(), Err(SubOctaveError::InvalidSubLpfConfig));

    let mut bad_gain = SubOctaveConfig::standard(sr);
    bad_gain.oct1_gain = 3.0;
    assert_eq!(bad_gain.validate(), Err(SubOctaveError::InvalidMixGain));

    let mut bad_limit = SubOctaveConfig::standard(sr);
    bad_limit.output_limit = 0.1;
    assert_eq!(
        bad_limit.validate(),
        Err(SubOctaveError::InvalidOutputLimit)
    );
}

#[test]
fn pure_math_helpers_accuracy() {
    let e = exp_f64(1.0);
    assert!((e - core::f64::consts::E).abs() < 1e-4);
    assert!((exp_f64(0.0) - 1.0).abs() < 1e-9);
    assert!(exp_f64(-800.0) == 0.0);

    let (s0, c0) = sin_cos_f64(0.0);
    assert!(s0.abs() < 1e-9);
    assert!((c0 - 1.0).abs() < 1e-9);

    let (sp, cp) = sin_cos_f64(PI_F64 * 0.5);
    assert!((sp - 1.0).abs() < 1e-9);
    assert!(cp.abs() < 1e-9);

    let (s3, c3) = sin_cos_f64(PI_F64 * 0.75);
    let inv_s2 = 1.0 / sqrt_approx(2.0);
    assert!((s3 - inv_s2).abs() < 1e-9);
    assert!((c3 + inv_s2).abs() < 1e-9);
}

#[test]
fn divide_by_two_tracks_sub_octave_frequency() -> Result<(), SubOctaveError> {
    let sr = 48_000.0;
    let freq = 220.0;
    let cfg = SubOctaveConfig {
        dry_gain: 0.0,
        oct1_gain: 1.0,
        oct2_gain: 0.0,
        waveform_mode: SubWaveformMode::Square,
        sub_lpf_cutoff_hz: 600.0,
        env_gate_threshold: 0.0,
        ..SubOctaveConfig::standard(sr)
    };
    let mut tracker = SubOctaveDividerTracker::new(cfg)?;
    let n = 24_000;
    let mut out = vec![0.0_f32; n];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = tracker.process_mono_sample(sine_sample(i, freq, sr, 0.5));
    }
    let settled = &out[4_800..];
    let crossings = count_rising_zero_crossings(settled);
    let measured_hz = (crossings as f32) * sr / (settled.len() as f32);
    assert!((measured_hz - 110.0).abs() < 6.0);
    let est = tracker.telemetry().estimated_input_hz;
    assert!((est - 220.0).abs() < 12.0);
    assert!(tracker.telemetry().tracking_confidence > 0.8);
    Ok(())
}

#[test]
fn divide_by_four_tracks_two_octaves_down() -> Result<(), SubOctaveError> {
    let sr = 48_000.0;
    let freq = 440.0;
    let cfg = SubOctaveConfig {
        dry_gain: 0.0,
        oct1_gain: 0.0,
        oct2_gain: 1.0,
        waveform_mode: SubWaveformMode::Square,
        sub_lpf_cutoff_hz: 600.0,
        env_gate_threshold: 0.0,
        ..SubOctaveConfig::standard(sr)
    };
    let mut tracker = SubOctaveDividerTracker::new(cfg)?;
    let n = 24_000;
    let mut out = vec![0.0_f32; n];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = tracker.process_mono_sample(sine_sample(i, freq, sr, 0.5));
    }
    let settled = &out[4_800..];
    let crossings = count_rising_zero_crossings(settled);
    let measured_hz = (crossings as f32) * sr / (settled.len() as f32);
    assert!((measured_hz - 110.0).abs() < 6.0);
    Ok(())
}

#[test]
fn silence_and_below_gate_noise_stay_muted() -> Result<(), SubOctaveError> {
    let sr = 48_000.0;
    let cfg = SubOctaveConfig {
        dry_gain: 0.0,
        oct1_gain: 1.0,
        oct2_gain: 1.0,
        env_gate_threshold: 0.01,
        ..SubOctaveConfig::standard(sr)
    };
    let mut tracker = SubOctaveDividerTracker::new(cfg)?;
    for i in 0..4_000 {
        let tiny = sine_sample(i, 180.0, sr, 0.001);
        let y = tracker.process_mono_sample(tiny);
        assert!(y.abs() < 1e-6);
    }
    assert!(!tracker.telemetry().gate_open);
    Ok(())
}

#[test]
fn envelope_follower_tracks_attack_and_release() -> Result<(), SubOctaveError> {
    let sr = 48_000.0;
    let cfg = SubOctaveConfig {
        env_attack_ms: 2.0,
        env_release_ms: 30.0,
        dry_gain: 0.0,
        oct1_gain: 1.0,
        oct2_gain: 0.0,
        ..SubOctaveConfig::standard(sr)
    };
    let mut tracker = SubOctaveDividerTracker::new(cfg)?;
    for i in 0..4_800 {
        let _ = tracker.process_mono_sample(sine_sample(i, 160.0, sr, 0.7));
    }
    let high_env = tracker.telemetry().current_envelope;
    assert!(high_env > 0.35);

    for _ in 0..9_600 {
        let _ = tracker.process_mono_sample(0.0);
    }
    let decayed_env = tracker.telemetry().current_envelope;
    assert!(decayed_env < high_env * 0.05);
    Ok(())
}

#[test]
fn lowpass_shaping_attenuates_high_cut_vs_low_cut() -> Result<(), SubOctaveError> {
    let sr = 48_000.0;
    let cfg_dark = SubOctaveConfig {
        dry_gain: 0.0,
        oct1_gain: 1.0,
        oct2_gain: 0.0,
        waveform_mode: SubWaveformMode::Square,
        sub_lpf_cutoff_hz: 110.0,
        ..SubOctaveConfig::standard(sr)
    };
    let cfg_bright = SubOctaveConfig {
        sub_lpf_cutoff_hz: 1_800.0,
        ..cfg_dark
    };
    let mut dark = SubOctaveDividerTracker::new(cfg_dark)?;
    let mut bright = SubOctaveDividerTracker::new(cfg_bright)?;
    let n = 12_000;
    let mut dark_out = vec![0.0_f32; n];
    let mut bright_out = vec![0.0_f32; n];
    for i in 0..n {
        let s = sine_sample(i, 330.0, sr, 0.6);
        dark_out[i] = dark.process_mono_sample(s);
        bright_out[i] = bright.process_mono_sample(s);
    }
    assert!(rms(&dark_out[2_400..]) < rms(&bright_out[2_400..]));
    Ok(())
}

#[test]
fn all_modes_and_polarities_are_finite_and_bounded() -> Result<(), SubOctaveError> {
    let sr = 48_000.0;
    let modes = [
        SubWaveformMode::Square,
        SubWaveformMode::BlendPulse,
        SubWaveformMode::SmoothTriangle,
    ];
    let polarities = [
        TrackerPolarityMode::RisingEdge,
        TrackerPolarityMode::FallingEdge,
    ];
    for &wf in &modes {
        for &pol in &polarities {
            let cfg = SubOctaveConfig {
                waveform_mode: wf,
                tracker_mode: pol,
                output_limit: 0.9,
                ..SubOctaveConfig::standard(sr)
            };
            let mut tracker = SubOctaveDividerTracker::new(cfg)?;
            for i in 0..3_000 {
                let y = tracker.process_mono_sample(sine_sample(i, 200.0, sr, 1.8));
                assert!(y.is_finite());
                assert!(y.abs() <= 0.9 + 1e-5);
            }
            assert!(tracker.telemetry().trigger_count > 0);
        }
    }
    Ok(())
}

#[test]
fn stereo_blocks_mismatch_and_nan_safety() -> Result<(), SubOctaveError> {
    let sr = 48_000.0;
    let cfg_linked = SubOctaveConfig {
        stereo_link: true,
        ..SubOctaveConfig::standard(sr)
    };
    let mut linked = SubOctaveDividerTracker::new(cfg_linked)?;
    let left_in = [0.2_f32; 64];
    let right_in = [0.1_f32; 64];
    let mut left_out = [0.0_f32; 64];
    let mut right_out = [0.0_f32; 32];
    assert_eq!(
        linked.process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_out),
        Err(SubOctaveError::BufferLengthMismatch)
    );

    let mut right_ok = [0.0_f32; 64];
    linked.process_stereo_block(&left_in, &right_in, &mut left_out, &mut right_ok)?;
    for &s in left_out.iter().chain(right_ok.iter()) {
        assert!(s.is_finite());
    }

    let mut unlinked = SubOctaveDividerTracker::new(SubOctaveConfig {
        stereo_link: false,
        ..cfg_linked
    })?;
    let (l, r) = unlinked.process_stereo_sample(f32::NAN, f32::INFINITY);
    assert!(l.is_finite());
    assert!(r.is_finite());

    let mut mono_buf = [0.0_f32; 32];
    let mut out_buf = [0.0_f32; 16];
    assert_eq!(
        unlinked.process_mono_block(&mono_buf, &mut out_buf),
        Err(SubOctaveError::BufferLengthMismatch)
    );
    unlinked.process_mono_in_place(&mut mono_buf);
    Ok(())
}

#[test]
fn reset_and_update_config_behavior() -> Result<(), SubOctaveError> {
    let sr = 48_000.0;
    let mut tracker = SubOctaveDividerTracker::new(SubOctaveConfig::standard(sr))?;
    for i in 0..2_000 {
        let _ = tracker.process_mono_sample(sine_sample(i, 150.0, sr, 0.5));
    }
    assert!(tracker.telemetry().trigger_count > 0);
    assert!(tracker.telemetry().input_peak > 0.0);

    let mut invalid = SubOctaveConfig::standard(sr);
    invalid.dry_gain = -0.1;
    assert_eq!(
        tracker.update_config(invalid),
        Err(SubOctaveError::InvalidMixGain)
    );
    assert!(tracker.config().dry_gain > 0.0);

    let updated = SubOctaveConfig::preset_bass_thickener(sr);
    tracker.update_config(updated)?;
    assert_eq!(
        tracker.config().waveform_mode,
        SubWaveformMode::SmoothTriangle
    );

    tracker.reset();
    let tel = tracker.telemetry();
    assert_eq!(tel.trigger_count, 0);
    assert_eq!(tel.input_peak, 0.0);
    assert_eq!(tel.output_peak, 0.0);
    assert_eq!(tel.current_envelope, 0.0);
    assert!(!tel.gate_open);
    Ok(())
}
