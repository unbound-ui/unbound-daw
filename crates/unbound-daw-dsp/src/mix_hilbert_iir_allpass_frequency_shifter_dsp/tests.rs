use super::*;

#[test]
fn config_validation_rejects_invalid_values_with_chinese_messages() {
    let mut cfg = HilbertShifterConfig::default();
    cfg.sample_rate = 1_000.0;
    let err = HilbertFrequencyShifterDsp::new(cfg).err();
    assert_eq!(err, Some(HilbertShifterError::InvalidSampleRate));
    if let Some(e) = err {
        assert!(e.message_zh().contains("采样率"));
    }

    let mut cfg = HilbertShifterConfig::default();
    cfg.shift_hz = 30_000.0;
    let err = HilbertFrequencyShifterDsp::new(cfg).err();
    assert_eq!(err, Some(HilbertShifterError::InvalidShiftHz));
    if let Some(e) = err {
        assert!(e.message_zh().contains("频移量"));
    }

    let mut cfg = HilbertShifterConfig::default();
    cfg.stereo_offset_hz = 5_000.0;
    let err = HilbertFrequencyShifterDsp::new(cfg).err();
    assert_eq!(err, Some(HilbertShifterError::InvalidStereoOffsetHz));
    if let Some(e) = err {
        assert!(e.message_zh().contains("立体声"));
    }

    let mut cfg = HilbertShifterConfig::default();
    cfg.feedback = 0.995;
    let err = HilbertFrequencyShifterDsp::new(cfg).err();
    assert_eq!(err, Some(HilbertShifterError::InvalidFeedback));
    if let Some(e) = err {
        assert!(e.message_zh().contains("反馈"));
    }

    let mut cfg = HilbertShifterConfig::default();
    cfg.feedback_delay_samples = 0;
    let err = HilbertFrequencyShifterDsp::new(cfg).err();
    assert_eq!(err, Some(HilbertShifterError::InvalidFeedbackDelay));

    let mut cfg = HilbertShifterConfig::default();
    cfg.mix = 1.5;
    let err = HilbertFrequencyShifterDsp::new(cfg).err();
    assert_eq!(err, Some(HilbertShifterError::InvalidMix));
    if let Some(e) = err {
        assert!(e.message_zh().contains("干湿比"));
    }

    let mut cfg = HilbertShifterConfig::default();
    cfg.output_gain = -0.1;
    let err = HilbertFrequencyShifterDsp::new(cfg).err();
    assert_eq!(err, Some(HilbertShifterError::InvalidOutputGain));

    let mut cfg = HilbertShifterConfig::default();
    cfg.smoothing_ms = -5.0;
    let err = HilbertFrequencyShifterDsp::new(cfg).err();
    assert_eq!(err, Some(HilbertShifterError::InvalidSmoothingMs));

    let mut cfg = HilbertShifterConfig::default();
    cfg.sideband_blend = 2.0;
    let err = HilbertFrequencyShifterDsp::new(cfg).err();
    assert_eq!(err, Some(HilbertShifterError::InvalidSidebandBlend));
}

#[test]
fn niemitalo_hilbert_network_has_unit_magnitude_and_quadrature_phase() {
    let sample_rate = 48_000.0;
    let test_freqs = [
        30.0, 60.0, 120.0, 440.0, 1_000.0, 4_000.0, 10_000.0, 18_000.0,
    ];
    for &freq in &test_freqs {
        let (hb, ha) = HilbertAllpassNetwork::frequency_response_pair(freq, sample_rate);
        let mag_b = sqrt_f64(hb.0 * hb.0 + hb.1 * hb.1);
        let mag_a = sqrt_f64(ha.0 * ha.0 + ha.1 * ha.1);
        assert!(fabs_f64(mag_b - 1.0) < 1.0e-9);
        assert!(fabs_f64(mag_a - 1.0) < 1.0e-9);

        let err_deg = HilbertAllpassNetwork::phase_error_radians(freq, sample_rate) * 180.0 / PI;
        assert!(err_deg < 0.75);

        let rej_db = HilbertAllpassNetwork::sideband_rejection_db(freq, sample_rate);
        assert!(rej_db > 43.0);
    }
}

#[test]
fn upper_and_lower_sideband_shift_sine_wave_accurately() {
    let sample_rate = 48_000.0;
    let input_freq = 1_000.0;
    let shift_hz = 350.0;
    let settle_samples = 4_096usize;
    let measure_samples = 4_096usize;

    let mut cfg_up = HilbertShifterConfig {
        sample_rate,
        shift_hz,
        sideband_mode: SidebandMode::Upper,
        mix: 1.0,
        smoothing_ms: 0.0,
        enable_dc_blocker: false,
        ..HilbertShifterConfig::default()
    };
    let shifter_res = HilbertFrequencyShifterDsp::new(cfg_up);
    assert!(shifter_res.is_ok());
    if let Ok(mut shifter) = shifter_res {
        let mut wanted_re = 0.0;
        let mut wanted_im = 0.0;
        let mut image_re = 0.0;
        let mut image_im = 0.0;

        for n in 0..(settle_samples + measure_samples) {
            let t = (n as f64) / sample_rate;
            let x = sin_f64(TAU * input_freq * t);
            let y = shifter.process_sample_mono(x);
            if n >= settle_samples {
                let target_phase = TAU * (input_freq + shift_hz) * t;
                let image_phase = TAU * (input_freq - shift_hz) * t;
                wanted_re += y * cos_f64(target_phase);
                wanted_im += y * sin_f64(target_phase);
                image_re += y * cos_f64(image_phase);
                image_im += y * sin_f64(image_phase);
            }
        }
        let wanted_mag = sqrt_f64(wanted_re * wanted_re + wanted_im * wanted_im);
        let image_mag = sqrt_f64(image_re * image_re + image_im * image_im);
        assert!(wanted_mag > 1_500.0);
        let rej_db = 20.0 * log10_f64(wanted_mag / (image_mag + 1.0e-12));
        assert!(rej_db > 40.0);
    }

    cfg_up.sideband_mode = SidebandMode::Lower;
    let shifter_down_res = HilbertFrequencyShifterDsp::new(cfg_up);
    assert!(shifter_down_res.is_ok());
    if let Ok(mut shifter) = shifter_down_res {
        let mut wanted_re = 0.0;
        let mut wanted_im = 0.0;
        let mut image_re = 0.0;
        let mut image_im = 0.0;

        for n in 0..(settle_samples + measure_samples) {
            let t = (n as f64) / sample_rate;
            let x = sin_f64(TAU * input_freq * t);
            let y = shifter.process_sample_mono(x);
            if n >= settle_samples {
                let target_phase = TAU * (input_freq - shift_hz) * t;
                let image_phase = TAU * (input_freq + shift_hz) * t;
                wanted_re += y * cos_f64(target_phase);
                wanted_im += y * sin_f64(target_phase);
                image_re += y * cos_f64(image_phase);
                image_im += y * sin_f64(image_phase);
            }
        }
        let wanted_mag = sqrt_f64(wanted_re * wanted_re + wanted_im * wanted_im);
        let image_mag = sqrt_f64(image_re * image_re + image_im * image_im);
        assert!(wanted_mag > 1_500.0);
        let rej_db = 20.0 * log10_f64(wanted_mag / (image_mag + 1.0e-12));
        assert!(rej_db > 40.0);
    }
}

#[test]
fn analytic_envelope_stays_constant_for_pure_sine() {
    let sample_rate = 48_000.0;
    let freq = 1_000.0;
    let res = HilbertFrequencyShifterDsp::from_sample_rate(sample_rate);
    assert!(res.is_ok());
    if let Ok(mut dsp) = res {
        let mut min_env = 10.0;
        let mut max_env = 0.0;
        for n in 0..4_000usize {
            let x = sin_f64(TAU * freq * (n as f64) / sample_rate);
            let a = dsp.process_analytic_mono(x);
            if n >= 1_500 {
                let e = a.envelope();
                if e < min_env {
                    min_env = e;
                }
                if e > max_env {
                    max_env = e;
                }
            }
        }
        assert!(min_env > 0.98);
        assert!(max_env < 1.02);
    }
}

#[test]
fn stereo_offset_produces_divergent_channels_and_validates_block_lengths() {
    let cfg = HilbertShifterConfig {
        sample_rate: 48_000.0,
        shift_hz: 100.0,
        stereo_offset_hz: 12.0,
        smoothing_ms: 0.0,
        ..HilbertShifterConfig::default()
    };
    let res = HilbertFrequencyShifterDsp::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut dsp) = res {
        let telemetry = dsp.telemetry();
        assert!(fabs_f64(telemetry.current_shift_hz_left - 94.0) < 1.0e-9);
        assert!(fabs_f64(telemetry.current_shift_hz_right - 106.0) < 1.0e-9);

        let mut left = [0.0f32; 64];
        let mut right = [0.0f32; 32];
        let err = dsp.process_block_stereo(&mut left, &mut right).err();
        assert_eq!(err, Some(HilbertShifterError::InvalidBlockLength));

        let mut right_ok = [0.0f32; 64];
        for i in 0..64 {
            let s = sin_f64(TAU * 440.0 * (i as f64) / 48_000.0) as f32;
            left[i] = s;
            right_ok[i] = s;
        }
        let ok = dsp.process_block_stereo(&mut left, &mut right_ok);
        assert!(ok.is_ok());
        let mut diff_sum = 0.0f32;
        for i in 0..64 {
            let d = left[i] - right_ok[i];
            diff_sum += if d < 0.0 { -d } else { d };
        }
        assert!(diff_sum > 0.1);
    }
}

#[test]
fn cross_feedback_remains_bounded_and_sanitizes_non_finite_inputs() {
    let cfg = HilbertShifterConfig {
        sample_rate: 48_000.0,
        shift_hz: 200.0,
        feedback: 0.85,
        feedback_delay_samples: 64,
        feedback_routing: FeedbackRouting::CrossFeedback,
        soft_clip_feedback: true,
        smoothing_ms: 0.0,
        ..HilbertShifterConfig::default()
    };
    let res = HilbertFrequencyShifterDsp::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut dsp) = res {
        for n in 0..2_000usize {
            let inp = if n == 10 {
                f64::NAN
            } else if n == 20 {
                f64::INFINITY
            } else if n < 100 {
                1.0
            } else {
                0.0
            };
            let (out_l, out_r) = dsp.process_sample_stereo(inp, inp * 0.5);
            assert!(out_l.is_finite());
            assert!(out_r.is_finite());
            assert!(fabs_f64(out_l) < 8.0);
            assert!(fabs_f64(out_r) < 8.0);
        }
        let t = dsp.telemetry();
        assert_eq!(t.processed_frames, 2_000);
        assert!(t.sanitized_non_finite_count >= 4);
    }
}

#[test]
fn parameter_smoothing_and_reset_work_deterministically() {
    let cfg = HilbertShifterConfig {
        sample_rate: 48_000.0,
        shift_hz: 0.0,
        smoothing_ms: 20.0,
        ..HilbertShifterConfig::default()
    };
    let res = HilbertFrequencyShifterDsp::new(cfg);
    assert!(res.is_ok());
    if let Ok(mut dsp) = res {
        assert!(dsp.set_shift_hz(1_000.0).is_ok());
        assert!(fabs_f64(dsp.telemetry().current_shift_hz_left) < 1.0e-9);
        for _ in 0..480 {
            let _ = dsp.process_sample_mono(0.25);
        }
        let mid = dsp.telemetry().current_shift_hz_left;
        assert!(mid > 100.0 && mid < 900.0);

        dsp.reset();
        assert!(fabs_f64(dsp.telemetry().current_shift_hz_left - 1_000.0) < 1.0e-9);
        assert_eq!(dsp.telemetry().processed_frames, 0);
    }
}
