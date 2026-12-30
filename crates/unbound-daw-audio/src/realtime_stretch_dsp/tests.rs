use super::*;

fn generate_sine(sample_rate: u32, freq_hz: f32, frames: usize, amp: f32) -> Vec<f32> {
    let tau = core::f32::consts::TAU;
    (0..frames)
        .map(|i| amp * (tau * freq_hz * (i as f32) / (sample_rate as f32)).sin())
        .collect()
}

#[test]
fn config_validation_accepts_valid_and_rejects_invalid() {
    let ok = StretchConfig::new(48_000, StretchSynthesisMode::Wsola);
    assert!(ok.validate().is_ok());
    assert_eq!(
        ok.synthesis_hop(),
        DEFAULT_WINDOW_SIZE / DEFAULT_OVERLAP_DIVISOR
    );

    let bad_sr = StretchConfig {
        sample_rate_hz: 4_000,
        ..ok
    };
    assert_eq!(
        bad_sr.validate(),
        Err(StretchError::InvalidSampleRate(4_000))
    );

    let bad_win = StretchConfig {
        window_size: 300,
        ..ok
    };
    assert_eq!(
        bad_win.validate(),
        Err(StretchError::InvalidWindowSize(300))
    );

    let bad_div = StretchConfig {
        overlap_divisor: 3,
        ..ok
    };
    assert_eq!(
        bad_div.validate(),
        Err(StretchError::InvalidOverlapDivisor(3))
    );

    let bad_rad = StretchConfig {
        search_radius: MAX_WSOLA_SEARCH_RADIUS + 1,
        ..ok
    };
    assert_eq!(
        bad_rad.validate(),
        Err(StretchError::InvalidSearchRadius(
            MAX_WSOLA_SEARCH_RADIUS + 1
        ))
    );

    let bad_ceil = StretchConfig {
        safety_ceiling: f32::NAN,
        ..ok
    };
    assert_eq!(bad_ceil.validate(), Err(StretchError::InvalidSafetyCeiling));

    let bad_smooth = StretchConfig {
        smoothing_ms: -1.0,
        ..ok
    };
    assert_eq!(bad_smooth.validate(), Err(StretchError::InvalidSmoothingMs));
}

#[test]
fn ring_buffer_wraparound_and_sanitization() {
    let mut ring: FixedRingBuffer<8> = FixedRingBuffer::new();
    assert!(ring.is_empty());
    assert_eq!(ring.capacity(), 8);

    for i in 1..=10 {
        ring.push(i as f32);
    }
    assert!(ring.is_full());
    assert_eq!(ring.len(), 8);
    assert!((ring.read_back(0) - 10.0).abs() < 1.0e-6);
    assert!((ring.read_back(7) - 3.0).abs() < 1.0e-6);
    assert!((ring.read_back(8) - 0.0).abs() < 1.0e-6);

    let mid = ring.read_interpolated_back(1.5);
    assert!((mid - 8.5).abs() < 1.0e-5);

    ring.push(f32::NAN);
    ring.push(f32::INFINITY);
    ring.push(1.0e-28);
    assert_eq!(ring.read_back(0), 0.0);
    assert_eq!(ring.read_back(1), 0.0);
    assert_eq!(ring.read_back(2), 0.0);

    ring.clear();
    assert!(ring.is_empty());
}

#[test]
fn parameter_smoother_transitions_smoothly_and_ignores_non_finite() {
    let mut smoother = OnePoleSmoother::new(1.0, 48_000, 10.0);
    smoother.set_target(2.0);
    smoother.set_target(f32::NAN);
    smoother.set_target(f32::INFINITY);
    assert!((smoother.target() - 2.0).abs() < 1.0e-6);

    let first = smoother.next_sample();
    assert!(first > 1.0 && first < 2.0);

    let mid = smoother.advance_samples(480);
    assert!(mid > first && mid < 2.0);

    let later = smoother.advance_samples(10_000);
    assert!((later - 2.0).abs() < 1.0e-4);

    smoother.reset(0.5);
    assert!((smoother.current() - 0.5).abs() < 1.0e-6);
    assert!((smoother.target() - 0.5).abs() < 1.0e-6);
}

#[test]
fn sanitize_sample_flushes_denormals_and_clamps_peaks() {
    assert_eq!(sanitize_sample(f32::NAN, 0.999), (0.0, true, false));
    assert_eq!(sanitize_sample(f32::INFINITY, 0.999), (0.0, true, false));
    assert_eq!(
        sanitize_sample(f32::NEG_INFINITY, 0.999),
        (0.0, true, false)
    );
    assert_eq!(sanitize_sample(1.0e-28, 0.999), (0.0, false, false));
    assert_eq!(sanitize_sample(2.5, 0.999), (0.999, false, true));
    assert_eq!(sanitize_sample(-2.5, 0.999), (-0.999, false, true));
    assert_eq!(sanitize_sample(0.25, 0.999), (0.25, false, false));
}

#[test]
fn semitones_to_pitch_ratio_clamps_to_octave_range() {
    assert!((semitones_to_pitch_ratio(0.0) - 1.0).abs() < 1.0e-6);
    assert!((semitones_to_pitch_ratio(12.0) - 2.0).abs() < 1.0e-5);
    assert!((semitones_to_pitch_ratio(-12.0) - 0.5).abs() < 1.0e-5);
    assert!((semitones_to_pitch_ratio(24.0) - 2.0).abs() < 1.0e-5);
    assert!((semitones_to_pitch_ratio(-24.0) - 0.5).abs() < 1.0e-5);
    assert!((semitones_to_pitch_ratio(f32::NAN) - 1.0).abs() < 1.0e-6);
}

#[test]
fn ola_and_wsola_realtime_process_block_are_finite_and_bounded() {
    let input = generate_sine(48_000, 440.0, 4096, 0.6);
    for mode in [StretchSynthesisMode::Ola, StretchSynthesisMode::Wsola] {
        let cfg = StretchConfig::new(48_000, mode);
        let mut dsp = match RealtimeStretchDsp::new(cfg) {
            Ok(d) => d,
            Err(err) => panic!("unexpected error: {err}"),
        };
        dsp.set_params(StretchParams {
            time_stretch_ratio: 1.5,
            pitch_semitones: 5.0,
            preserve_formants: true,
            wet_mix: 1.0,
        });
        let mut output = vec![0.0_f32; input.len()];
        let produced = dsp.process_block(&input, &mut output);
        assert_eq!(produced, input.len());
        assert!(
            output
                .iter()
                .all(|s| s.is_finite() && s.abs() <= cfg.safety_ceiling)
        );
        let tel = dsp.telemetry();
        assert_eq!(tel.frames_processed, input.len() as u64);
        assert!(tel.grains_synthesized > 0);
        assert!(tel.peak_abs_output <= cfg.safety_ceiling);
    }
}

#[test]
fn nan_and_inf_injection_produces_clean_output_and_counts_events() {
    let cfg = StretchConfig::new(48_000, StretchSynthesisMode::Wsola);
    let mut dsp = match RealtimeStretchDsp::new(cfg) {
        Ok(d) => d,
        Err(err) => panic!("unexpected error: {err}"),
    };
    let mut buf = generate_sine(48_000, 220.0, 1024, 0.5);
    buf[10] = f32::NAN;
    buf[20] = f32::INFINITY;
    buf[30] = f32::NEG_INFINITY;
    buf[40] = 5.0;
    buf[50] = 1.0e-30;

    dsp.process_inplace(&mut buf);
    assert!(
        buf.iter()
            .all(|s| s.is_finite() && s.abs() <= cfg.safety_ceiling)
    );
    assert!(dsp.telemetry().sanitized_non_finite_count >= 3);
}

#[test]
fn synthesize_stretched_matches_target_length_for_double_and_half_ratios() {
    let input = generate_sine(48_000, 440.0, 4096, 0.5);
    let cfg = StretchConfig::new(48_000, StretchSynthesisMode::Wsola);
    let mut dsp = match RealtimeStretchDsp::new(cfg) {
        Ok(d) => d,
        Err(err) => panic!("unexpected error: {err}"),
    };

    let mut out_2x = vec![0.0_f32; 10_000];
    let n_2x = dsp.synthesize_stretched(
        &input,
        &mut out_2x,
        StretchParams {
            time_stretch_ratio: 2.0,
            pitch_semitones: 0.0,
            preserve_formants: false,
            wet_mix: 1.0,
        },
    );
    assert_eq!(n_2x, 8192);
    assert!(
        out_2x[..n_2x]
            .iter()
            .all(|s| s.is_finite() && s.abs() <= cfg.safety_ceiling)
    );

    let mut out_half = vec![0.0_f32; 4096];
    let n_half = dsp.synthesize_stretched(
        &input,
        &mut out_half,
        StretchParams {
            time_stretch_ratio: 0.5,
            pitch_semitones: 0.0,
            preserve_formants: false,
            wet_mix: 1.0,
        },
    );
    assert_eq!(n_half, 2048);
    assert!(
        out_half[..n_half]
            .iter()
            .all(|s| s.is_finite() && s.abs() <= cfg.safety_ceiling)
    );
}

#[test]
fn formant_preservation_keeps_grain_energy_bounded() {
    let mut grain = generate_sine(48_000, 880.0, 512, 0.5);
    let energy_before: f32 = grain.iter().map(|s| s * s).sum();
    apply_formant_tilt_correction(&mut grain, 1.5, 48_000);
    let energy_after: f32 = grain.iter().map(|s| s * s).sum();
    assert!(grain.iter().all(|s| s.is_finite()));
    let ratio = energy_after / energy_before.max(1.0e-9);
    assert!((0.2..=4.0).contains(&ratio));
}

#[test]
fn reset_restores_bit_exact_determinism() {
    let input = generate_sine(48_000, 330.0, 2048, 0.5);
    let cfg = StretchConfig::new(48_000, StretchSynthesisMode::Wsola);
    let mut dsp = match RealtimeStretchDsp::new(cfg) {
        Ok(d) => d,
        Err(err) => panic!("unexpected error: {err}"),
    };
    let params = StretchParams {
        time_stretch_ratio: 1.25,
        pitch_semitones: -4.0,
        preserve_formants: true,
        wet_mix: 0.85,
    };

    dsp.set_params_immediate(params);
    let mut first = vec![0.0_f32; input.len()];
    dsp.process_block(&input, &mut first);

    dsp.reset();
    dsp.set_params_immediate(params);
    let mut second = vec![0.0_f32; input.len()];
    dsp.process_block(&input, &mut second);

    assert_eq!(first.len(), second.len());
    for (a, b) in first.iter().zip(second.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
}

#[test]
fn hann_window_is_symmetric_and_normalized() {
    let mut w = [0.0_f32; 128];
    compute_hann_window(128, &mut w);
    assert!(w[0].abs() < 1.0e-6);
    assert!((w[64] - 1.0).abs() < 1.0e-5);
    assert!((w[1] - w[127]).abs() < 1.0e-5);
}

#[test]
fn realtime_path_preserves_nonzero_energy_for_sine_input() {
    let input = generate_sine(48_000, 440.0, 4096, 0.6);
    let cfg = StretchConfig::new(48_000, StretchSynthesisMode::Ola);
    let mut dsp = match RealtimeStretchDsp::new(cfg) {
        Ok(d) => d,
        Err(err) => panic!("unexpected error: {err}"),
    };
    dsp.set_params_immediate(StretchParams::identity());
    let mut output = vec![0.0_f32; input.len()];
    dsp.process_block(&input, &mut output);

    let energy_out: f32 = output[1024..].iter().map(|s| s * s).sum();
    assert!(energy_out > 10.0);
}

#[test]
fn dsp_exposes_config_and_latency_frames() {
    let cfg = StretchConfig::new(48_000, StretchSynthesisMode::Wsola);
    let dsp = match RealtimeStretchDsp::new(cfg) {
        Ok(d) => d,
        Err(err) => panic!("unexpected error: {err}"),
    };
    assert_eq!(dsp.config(), cfg);
    assert_eq!(dsp.latency_frames(), cfg.window_size);
}
