use super::{DelayInterpMode, VinylWarmthConfig, VinylWarmthError, VinylWarmthProcessor};

#[test]
fn config_validation_reports_chinese_errors() {
    let mut cfg = VinylWarmthConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.sample_rate_hz = 1_000.0;
    assert_eq!(cfg.validate(), Err(VinylWarmthError::InvalidSampleRate));
    assert!(
        VinylWarmthError::InvalidSampleRate
            .message_zh()
            .contains("采样率")
    );

    let mut cfg2 = VinylWarmthConfig::default();
    cfg2.wow_depth_ms = 20.0;
    assert_eq!(cfg2.validate(), Err(VinylWarmthError::InvalidWowDepthMs));

    let mut cfg3 = VinylWarmthConfig::default();
    cfg3.flutter_rate_hz = 1.0;
    assert_eq!(cfg3.validate(), Err(VinylWarmthError::InvalidFlutterRateHz));

    let mut cfg4 = VinylWarmthConfig::default();
    cfg4.hf_rolloff_hz = 30_000.0;
    assert_eq!(cfg4.validate(), Err(VinylWarmthError::InvalidRolloffHz));

    let mut cfg5 = VinylWarmthConfig::default();
    cfg5.mix = 1.5;
    assert_eq!(cfg5.validate(), Err(VinylWarmthError::InvalidMix));
}

#[test]
fn bypass_returns_clean_passthrough() {
    let cfg = VinylWarmthConfig {
        bypass: true,
        ..VinylWarmthConfig::default()
    };
    let mut proc = match VinylWarmthProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let (l, r) = proc.process_frame(0.25, -0.5);
    assert!((l - 0.25).abs() < 1.0e-6);
    assert!((r + 0.5).abs() < 1.0e-6);
    assert_eq!(proc.telemetry().processed_frames, 1);
}

#[test]
fn wow_and_flutter_modulate_delay_within_bounds() {
    let cfg = VinylWarmthConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 8.0,
        wow_rate_hz: 1.0,
        wow_depth_ms: 1.5,
        flutter_rate_hz: 8.0,
        flutter_depth_ms: 0.4,
        drift_amount: 0.2,
        stereo_phase_deg: 90.0,
        interp_mode: DelayInterpMode::Cubic,
        ..VinylWarmthConfig::default()
    };
    let mut proc = match VinylWarmthProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };

    let mut min_l = f32::MAX;
    let mut max_l = f32::MIN;
    let mut stereo_diff_seen = false;
    for _ in 0..48_000 {
        let _ = proc.process_frame(0.0, 0.0);
        let t = proc.telemetry();
        min_l = min_l.min(t.last_delay_samples_left);
        max_l = max_l.max(t.last_delay_samples_left);
        if (t.last_delay_samples_left - t.last_delay_samples_right).abs() > 1.0 {
            stereo_diff_seen = true;
        }
    }
    assert!(max_l - min_l > 120.0);
    assert!(stereo_diff_seen);
}

#[test]
fn linear_and_cubic_modes_produce_finite_audio() {
    for mode in [DelayInterpMode::Linear, DelayInterpMode::Cubic] {
        let cfg = VinylWarmthConfig {
            interp_mode: mode,
            warmth_drive: 0.4,
            even_harmonic: 0.25,
            odd_harmonic: 0.25,
            ..VinylWarmthConfig::default()
        };
        let mut proc = match VinylWarmthProcessor::new(cfg) {
            Ok(p) => p,
            Err(e) => {
                assert!(e.message_zh().is_empty());
                return;
            }
        };
        let mut left = [0.0_f32; 512];
        let mut right = [0.0_f32; 512];
        for i in 0..left.len() {
            let s = ((i as f32) * 0.05).sin() * 0.5;
            left[i] = s;
            right[i] = -s;
        }
        assert!(proc.process_block(&mut left, &mut right).is_ok());
        for i in 0..left.len() {
            assert!(left[i].is_finite());
            assert!(right[i].is_finite());
        }
    }
}

#[test]
fn hf_rolloff_attenuates_high_frequencies_more_than_low() {
    let cfg = VinylWarmthConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 2.0,
        wow_depth_ms: 0.0,
        flutter_depth_ms: 0.0,
        drift_amount: 0.0,
        warmth_drive: 0.0,
        even_harmonic: 0.0,
        odd_harmonic: 0.0,
        hf_rolloff_hz: 2_000.0,
        mix: 1.0,
        output_trim_db: 0.0,
        ..VinylWarmthConfig::default()
    };

    let measure_rms = |freq_hz: f32| -> f32 {
        let mut proc = match VinylWarmthProcessor::new(cfg) {
            Ok(p) => p,
            Err(_) => return 0.0,
        };
        let mut energy = 0.0_f32;
        let mut count = 0_u32;
        for i in 0..2_048 {
            let phase = (i as f32) * freq_hz * core::f32::consts::TAU / 48_000.0;
            let s = phase.sin() * 0.5;
            let (out_l, _) = proc.process_frame(s, s);
            if i >= 512 {
                energy += out_l * out_l;
                count += 1;
            }
        }
        (energy / count as f32).sqrt()
    };

    let low_rms = measure_rms(200.0);
    let high_rms = measure_rms(14_000.0);
    assert!(low_rms > high_rms * 5.0);
}

#[test]
fn saturation_adds_warm_harmonics_without_large_dc() {
    let cfg = VinylWarmthConfig {
        sample_rate_hz: 48_000.0,
        base_delay_ms: 2.0,
        wow_depth_ms: 0.0,
        flutter_depth_ms: 0.0,
        drift_amount: 0.0,
        warmth_drive: 0.85,
        even_harmonic: 0.7,
        odd_harmonic: 0.6,
        hf_rolloff_hz: 18_000.0,
        mix: 1.0,
        output_trim_db: 0.0,
        ..VinylWarmthConfig::default()
    };
    let mut proc = match VinylWarmthProcessor::new(cfg) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let mut dc_sum = 0.0_f32;
    let mut count = 0_u32;
    for i in 0..4_800 {
        let phase = (i as f32) * 440.0 * core::f32::consts::TAU / 48_000.0;
        let s = phase.sin() * 0.6;
        let (out_l, _) = proc.process_frame(s, s);
        if i >= 2_400 {
            dc_sum += out_l;
            count += 1;
        }
    }
    let dc_avg = (dc_sum / count as f32).abs();
    assert!(dc_avg < 0.02);
    assert!(proc.telemetry().peak_output > 0.2);
}

#[test]
fn denormal_and_non_finite_inputs_are_sanitized() {
    let mut proc = match VinylWarmthProcessor::new(VinylWarmthConfig::default()) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let (l1, r1) = proc.process_frame(1.0e-30, f32::NAN);
    let (l2, r2) = proc.process_frame(f32::INFINITY, f32::NEG_INFINITY);
    assert!(l1.is_finite() && r1.is_finite());
    assert!(l2.is_finite() && r2.is_finite());
    let t = proc.telemetry();
    assert!(t.flushed_denormals >= 1);
    assert!(t.sanitized_non_finite >= 3);
}

#[test]
fn channel_length_mismatch_returns_error() {
    let mut proc = match VinylWarmthProcessor::new(VinylWarmthConfig::default()) {
        Ok(p) => p,
        Err(e) => {
            assert!(e.message_zh().is_empty());
            return;
        }
    };
    let mut left = [0.0_f32; 8];
    let mut right = [0.0_f32; 4];
    assert_eq!(
        proc.process_block(&mut left, &mut right),
        Err(VinylWarmthError::ChannelLengthMismatch)
    );
}
