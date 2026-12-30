#[path = "../src/realtime_stretch_dsp/mod.rs"]
mod realtime_stretch_dsp;

use realtime_stretch_dsp::{
    DEFAULT_OVERLAP_DIVISOR, DEFAULT_SAFETY_CEILING, DEFAULT_SMOOTHING_MS, DEFAULT_WINDOW_SIZE,
    DENORMAL_FLUSH_THRESHOLD, FixedRingBuffer, MAX_PITCH_SEMITONES, MAX_SAMPLE_RATE_HZ,
    MAX_STRETCH_RATIO, MAX_WINDOW_SIZE, MAX_WSOLA_SEARCH_RADIUS, MIN_PITCH_SEMITONES,
    MIN_SAMPLE_RATE_HZ, MIN_STRETCH_RATIO, MIN_WINDOW_SIZE, OnePoleSmoother, RING_CAPACITY,
    RealtimeStretchDsp, StretchConfig, StretchError, StretchParams, StretchSynthesisMode,
    StretchTelemetry, apply_formant_tilt_correction, compute_hann_window, compute_smoothing_coeff,
    find_best_wsola_offset, sanitize_sample, semitones_to_pitch_ratio,
};

fn generate_sine(sample_rate: u32, freq_hz: f32, frames: usize, amp: f32) -> Vec<f32> {
    let tau = core::f32::consts::TAU;
    (0..frames)
        .map(|i| amp * (tau * freq_hz * (i as f32) / (sample_rate as f32)).sin())
        .collect()
}

fn generate_complex_tone(sample_rate: u32, frames: usize, amp: f32) -> Vec<f32> {
    let tau = core::f32::consts::TAU;
    let sr = sample_rate as f32;
    (0..frames)
        .map(|i| {
            let t = (i as f32) / sr;
            let s1 = (tau * 220.0 * t).sin() * 0.55;
            let s2 = (tau * 440.0 * t + 0.35).sin() * 0.30;
            let s3 = (tau * 880.0 * t + 0.90).sin() * 0.15;
            amp * (s1 + s2 + s3)
        })
        .collect()
}

fn build_dsp(config: StretchConfig) -> Result<RealtimeStretchDsp, String> {
    RealtimeStretchDsp::new(config).map_err(|err| format!("failed to build dsp: {err}"))
}

fn assert_bits_equal(a: &[f32], b: &[f32], context: &str) -> Result<(), String> {
    if a.len() != b.len() {
        return Err(format!(
            "{context}: length mismatch ({} vs {})",
            a.len(),
            b.len()
        ));
    }
    for (idx, (lhs, rhs)) in a.iter().zip(b.iter()).enumerate() {
        if lhs.to_bits() != rhs.to_bits() {
            return Err(format!(
                "{context}: bit mismatch at index {idx} ({lhs} [0x{:08x}] vs {rhs} [0x{:08x}])",
                lhs.to_bits(),
                rhs.to_bits()
            ));
        }
    }
    Ok(())
}

#[test]
fn stretch_half_and_double_ratios_in_ola_and_wsola_modes() -> Result<(), String> {
    let input = generate_complex_tone(48_000, 4096, 0.5);
    for mode in [StretchSynthesisMode::Ola, StretchSynthesisMode::Wsola] {
        let cfg = StretchConfig::new(48_000, mode);
        let mut dsp = build_dsp(cfg)?;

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
        let half_energy: f32 = out_half[..n_half].iter().map(|s| s * s).sum();
        assert!(half_energy > 1.0);
        assert_eq!(dsp.telemetry().frames_processed, n_half as u64);
        assert!(dsp.telemetry().grains_synthesized > 0);

        let mut out_double = vec![0.0_f32; 10_000];
        let n_double = dsp.synthesize_stretched(
            &input,
            &mut out_double,
            StretchParams {
                time_stretch_ratio: 2.0,
                pitch_semitones: 0.0,
                preserve_formants: false,
                wet_mix: 1.0,
            },
        );
        assert_eq!(n_double, 8192);
        assert!(
            out_double[..n_double]
                .iter()
                .all(|s| s.is_finite() && s.abs() <= cfg.safety_ceiling)
        );
        let double_energy: f32 = out_double[..n_double].iter().map(|s| s * s).sum();
        assert!(double_energy > half_energy);
        assert_eq!(dsp.telemetry().frames_processed, n_double as u64);
        assert!(dsp.telemetry().grains_synthesized > 0);
    }
    Ok(())
}

#[test]
fn stretch_ratio_clamps_to_supported_bounds_and_handles_empty_buffers() -> Result<(), String> {
    let input = generate_sine(48_000, 440.0, 1024, 0.4);
    let cfg = StretchConfig::new(48_000, StretchSynthesisMode::Wsola);
    let mut dsp = build_dsp(cfg)?;

    let mut out_min = vec![0.0_f32; 2048];
    let n_min = dsp.synthesize_stretched(
        &input,
        &mut out_min,
        StretchParams {
            time_stretch_ratio: 0.01,
            pitch_semitones: 0.0,
            preserve_formants: false,
            wet_mix: 1.0,
        },
    );
    assert_eq!(
        n_min,
        ((input.len() as f32) * MIN_STRETCH_RATIO).round() as usize
    );

    let mut out_max = vec![0.0_f32; 8192];
    let n_max = dsp.synthesize_stretched(
        &input,
        &mut out_max,
        StretchParams {
            time_stretch_ratio: 99.0,
            pitch_semitones: 0.0,
            preserve_formants: false,
            wet_mix: 1.0,
        },
    );
    assert_eq!(
        n_max,
        ((input.len() as f32) * MAX_STRETCH_RATIO).round() as usize
    );

    let mut out_truncated = vec![0.0_f32; 500];
    let n_truncated = dsp.synthesize_stretched(
        &input,
        &mut out_truncated,
        StretchParams {
            time_stretch_ratio: 2.0,
            pitch_semitones: 0.0,
            preserve_formants: false,
            wet_mix: 1.0,
        },
    );
    assert_eq!(n_truncated, 500);

    let mut empty_out = vec![0.0_f32; 128];
    assert_eq!(
        dsp.synthesize_stretched(&[], &mut empty_out, StretchParams::identity()),
        0
    );
    let mut zero_len_out: Vec<f32> = Vec::new();
    assert_eq!(
        dsp.synthesize_stretched(&input, &mut zero_len_out, StretchParams::identity()),
        0
    );

    let sanitized_nan = StretchParams {
        time_stretch_ratio: f32::NAN,
        pitch_semitones: f32::INFINITY,
        preserve_formants: true,
        wet_mix: f32::NEG_INFINITY,
    }
    .sanitized();
    assert!((sanitized_nan.time_stretch_ratio - 1.0).abs() < 1.0e-6);
    assert!((sanitized_nan.pitch_semitones - 0.0).abs() < 1.0e-6);
    assert!(sanitized_nan.preserve_formants);
    assert!((sanitized_nan.wet_mix - 1.0).abs() < 1.0e-6);
    Ok(())
}

#[test]
fn realtime_stretch_half_and_double_ratios_stay_bounded_and_energetic() -> Result<(), String> {
    let input = generate_sine(48_000, 440.0, 4096, 0.55);
    for ratio in [0.5_f32, 1.0_f32, 2.0_f32] {
        for mode in [StretchSynthesisMode::Ola, StretchSynthesisMode::Wsola] {
            let cfg = StretchConfig::new(48_000, mode);
            let mut dsp = build_dsp(cfg)?;
            dsp.set_params_immediate(StretchParams {
                time_stretch_ratio: ratio,
                pitch_semitones: 0.0,
                preserve_formants: false,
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
            let tail_energy: f32 = output[1024..].iter().map(|s| s * s).sum();
            assert!(tail_energy > 1.0);
            let tel = dsp.telemetry();
            assert!((tel.smoothed_stretch_ratio - ratio).abs() < 1.0e-5);
            assert!(tel.peak_abs_output <= cfg.safety_ceiling);
        }
    }
    Ok(())
}

#[test]
fn pitch_semitone_clamping_covers_exact_octave_and_out_of_range_values() -> Result<(), String> {
    assert!((semitones_to_pitch_ratio(0.0) - 1.0).abs() < 1.0e-6);
    assert!((semitones_to_pitch_ratio(MIN_PITCH_SEMITONES) - 0.5).abs() < 1.0e-5);
    assert!((semitones_to_pitch_ratio(MAX_PITCH_SEMITONES) - 2.0).abs() < 1.0e-5);
    assert!((semitones_to_pitch_ratio(12.5) - 2.0).abs() < 1.0e-5);
    assert!((semitones_to_pitch_ratio(-12.5) - 0.5).abs() < 1.0e-5);
    assert!((semitones_to_pitch_ratio(120.0) - 2.0).abs() < 1.0e-5);
    assert!((semitones_to_pitch_ratio(-120.0) - 0.5).abs() < 1.0e-5);
    assert!((semitones_to_pitch_ratio(f32::NAN) - 1.0).abs() < 1.0e-6);
    assert!((semitones_to_pitch_ratio(f32::INFINITY) - 1.0).abs() < 1.0e-6);
    assert!((semitones_to_pitch_ratio(f32::NEG_INFINITY) - 1.0).abs() < 1.0e-6);

    let cfg = StretchConfig::new(48_000, StretchSynthesisMode::Wsola);
    let mut dsp = build_dsp(cfg)?;
    let input = generate_sine(48_000, 330.0, 2048, 0.5);

    let mut out_pos_clamp = vec![0.0_f32; input.len()];
    dsp.set_params_immediate(StretchParams {
        time_stretch_ratio: 1.0,
        pitch_semitones: 36.0,
        preserve_formants: false,
        wet_mix: 1.0,
    });
    dsp.process_block(&input, &mut out_pos_clamp);
    assert!((dsp.telemetry().smoothed_pitch_ratio - 2.0).abs() < 1.0e-5);

    dsp.reset();
    let mut out_pos_exact = vec![0.0_f32; input.len()];
    dsp.set_params_immediate(StretchParams {
        time_stretch_ratio: 1.0,
        pitch_semitones: MAX_PITCH_SEMITONES,
        preserve_formants: false,
        wet_mix: 1.0,
    });
    dsp.process_block(&input, &mut out_pos_exact);
    assert_bits_equal(&out_pos_clamp, &out_pos_exact, "pitch +36 vs +12 clamp")?;

    dsp.reset();
    let mut out_neg_clamp = vec![0.0_f32; input.len()];
    dsp.set_params_immediate(StretchParams {
        time_stretch_ratio: 1.0,
        pitch_semitones: -48.0,
        preserve_formants: false,
        wet_mix: 1.0,
    });
    dsp.process_block(&input, &mut out_neg_clamp);
    assert!((dsp.telemetry().smoothed_pitch_ratio - 0.5).abs() < 1.0e-5);

    dsp.reset();
    let mut out_neg_exact = vec![0.0_f32; input.len()];
    dsp.set_params_immediate(StretchParams {
        time_stretch_ratio: 1.0,
        pitch_semitones: MIN_PITCH_SEMITONES,
        preserve_formants: false,
        wet_mix: 1.0,
    });
    dsp.process_block(&input, &mut out_neg_exact);
    assert_bits_equal(&out_neg_clamp, &out_neg_exact, "pitch -48 vs -12 clamp")?;

    let mut grain_up = generate_sine(48_000, 660.0, 512, 0.5);
    apply_formant_tilt_correction(&mut grain_up, 2.0, 48_000);
    assert!(grain_up.iter().all(|s| s.is_finite()));

    let mut grain_down = generate_sine(48_000, 660.0, 512, 0.5);
    apply_formant_tilt_correction(&mut grain_down, 0.5, 48_000);
    assert!(grain_down.iter().all(|s| s.is_finite()));

    let mut tiny_grain = [0.25_f32, -0.25_f32];
    apply_formant_tilt_correction(&mut tiny_grain, 1.5, 48_000);
    assert_eq!(tiny_grain[0].to_bits(), 0.25_f32.to_bits());
    assert_eq!(tiny_grain[1].to_bits(), (-0.25_f32).to_bits());

    let mut unchanged_grain = [0.3_f32, -0.1_f32, 0.2_f32, -0.4_f32];
    let snapshot = unchanged_grain;
    apply_formant_tilt_correction(&mut unchanged_grain, f32::NAN, 48_000);
    assert_bits_equal(&unchanged_grain, &snapshot, "formant NaN ratio")?;
    apply_formant_tilt_correction(&mut unchanged_grain, 1.5, 0);
    assert_bits_equal(&unchanged_grain, &snapshot, "formant zero sample rate")?;
    Ok(())
}

#[test]
fn nan_inf_denormal_and_peak_sanitization_in_all_processing_paths() -> Result<(), String> {
    assert_eq!(
        sanitize_sample(f32::NAN, DEFAULT_SAFETY_CEILING),
        (0.0, true, false)
    );
    assert_eq!(
        sanitize_sample(f32::INFINITY, DEFAULT_SAFETY_CEILING),
        (0.0, true, false)
    );
    assert_eq!(
        sanitize_sample(f32::NEG_INFINITY, DEFAULT_SAFETY_CEILING),
        (0.0, true, false)
    );
    assert_eq!(
        sanitize_sample(DENORMAL_FLUSH_THRESHOLD * 0.1, DEFAULT_SAFETY_CEILING),
        (0.0, false, false)
    );
    assert_eq!(
        sanitize_sample(-DENORMAL_FLUSH_THRESHOLD * 0.1, DEFAULT_SAFETY_CEILING),
        (0.0, false, false)
    );
    assert_eq!(
        sanitize_sample(5.0, DEFAULT_SAFETY_CEILING),
        (DEFAULT_SAFETY_CEILING, false, true)
    );
    assert_eq!(
        sanitize_sample(-5.0, DEFAULT_SAFETY_CEILING),
        (-DEFAULT_SAFETY_CEILING, false, true)
    );
    assert_eq!(
        sanitize_sample(1.5, 0.0),
        (DEFAULT_SAFETY_CEILING, false, true)
    );
    assert_eq!(
        sanitize_sample(1.5, f32::NAN),
        (DEFAULT_SAFETY_CEILING, false, true)
    );

    let cfg = StretchConfig {
        safety_ceiling: 0.75,
        ..StretchConfig::new(48_000, StretchSynthesisMode::Wsola)
    };
    let mut dsp = build_dsp(cfg)?;
    let mut buf = generate_sine(48_000, 440.0, 2048, 1.8);
    let injected_indices = [0_usize, 17, 63, 255, 512, 1024, 1500];
    for (k, &idx) in injected_indices.iter().enumerate() {
        buf[idx] = match k % 3 {
            0 => f32::NAN,
            1 => f32::INFINITY,
            _ => f32::NEG_INFINITY,
        };
    }
    buf[100] = 1.0e-30;
    buf[200] = -1.0e-30;

    dsp.process_inplace(&mut buf);
    assert!(
        buf.iter()
            .all(|s| s.is_finite() && s.abs() <= cfg.safety_ceiling)
    );
    let tel = dsp.telemetry();
    assert!(tel.sanitized_non_finite_count >= injected_indices.len() as u64);
    assert!(tel.peak_abs_output <= cfg.safety_ceiling);

    let mut dirty = generate_sine(48_000, 330.0, 1024, 2.0);
    dirty[5] = f32::NAN;
    dirty[25] = f32::INFINITY;
    dirty[45] = f32::NEG_INFINITY;
    dirty[65] = 1.0e-28;
    let mut out = vec![0.0_f32; 2048];
    let produced = dsp.synthesize_stretched(
        &dirty,
        &mut out,
        StretchParams {
            time_stretch_ratio: 2.0,
            pitch_semitones: 7.0,
            preserve_formants: true,
            wet_mix: 1.0,
        },
    );
    assert_eq!(produced, 2048);
    assert!(
        out[..produced]
            .iter()
            .all(|s| s.is_finite() && s.abs() <= cfg.safety_ceiling)
    );
    assert!(dsp.telemetry().sanitized_non_finite_count >= 3);
    assert!(dsp.telemetry().clamped_peak_count > 0);
    Ok(())
}

#[test]
fn one_pole_smoother_monotonicity_snap_and_non_finite_rejection() -> Result<(), String> {
    assert!((compute_smoothing_coeff(48_000, 0.0) - 1.0).abs() < 1.0e-6);
    assert!((compute_smoothing_coeff(48_000, -5.0) - 1.0).abs() < 1.0e-6);
    assert!((compute_smoothing_coeff(48_000, f32::NAN) - 1.0).abs() < 1.0e-6);
    assert!((compute_smoothing_coeff(0, 10.0) - 1.0).abs() < 1.0e-6);
    let coeff = compute_smoothing_coeff(48_000, DEFAULT_SMOOTHING_MS);
    assert!(coeff > 0.0 && coeff < 1.0);

    let mut smoother = OnePoleSmoother::new(1.0, 48_000, 12.0);
    smoother.set_target(2.0);
    smoother.set_target(f32::NAN);
    smoother.set_target(f32::INFINITY);
    smoother.set_target(f32::NEG_INFINITY);
    assert!((smoother.target() - 2.0).abs() < 1.0e-6);

    let mut prev = smoother.current();
    for _ in 0..256 {
        let cur = smoother.next_sample();
        assert!(cur >= prev && cur <= 2.0);
        prev = cur;
    }
    assert!(prev > 1.0 && prev < 2.0);

    let settled = smoother.advance_samples(12_000);
    assert!((settled - 2.0).abs() < 1.0e-4);

    smoother.set_target(0.5);
    smoother.snap_to_target();
    assert!((smoother.current() - 0.5).abs() < 1.0e-6);

    smoother.reset(f32::NAN);
    assert_eq!(smoother.current().to_bits(), 0.0_f32.to_bits());
    assert_eq!(smoother.target().to_bits(), 0.0_f32.to_bits());

    smoother.set_target(1.0e-28);
    let flushed = smoother.advance_samples(10_000);
    assert_eq!(flushed.to_bits(), 0.0_f32.to_bits());

    let cfg = StretchConfig {
        smoothing_ms: 20.0,
        ..StretchConfig::new(48_000, StretchSynthesisMode::Wsola)
    };
    let mut dsp = build_dsp(cfg)?;
    dsp.set_params(StretchParams {
        time_stretch_ratio: 2.0,
        pitch_semitones: 12.0,
        preserve_formants: false,
        wet_mix: 0.25,
    });
    let _ = dsp.process_sample(0.1);
    let early = dsp.telemetry();
    assert!(early.smoothed_stretch_ratio > 1.0 && early.smoothed_stretch_ratio < 2.0);
    assert!(early.smoothed_pitch_ratio > 1.0 && early.smoothed_pitch_ratio < 2.0);
    assert!(early.smoothed_wet_mix < 1.0 && early.smoothed_wet_mix > 0.25);

    for _ in 0..8_000 {
        let _ = dsp.process_sample(0.1);
    }
    let late = dsp.telemetry();
    assert!((late.smoothed_stretch_ratio - 2.0).abs() < 1.0e-3);
    assert!((late.smoothed_pitch_ratio - 2.0).abs() < 1.0e-3);
    assert!((late.smoothed_wet_mix - 0.25).abs() < 1.0e-3);
    Ok(())
}

#[test]
fn reset_restores_bit_exact_determinism_across_modes_and_dirty_history() -> Result<(), String> {
    let input = generate_complex_tone(48_000, 2048, 0.45);
    let params = StretchParams {
        time_stretch_ratio: 1.5,
        pitch_semitones: -5.0,
        preserve_formants: true,
        wet_mix: 0.75,
    };

    for mode in [StretchSynthesisMode::Ola, StretchSynthesisMode::Wsola] {
        let cfg = StretchConfig::new(48_000, mode);
        let mut dsp = build_dsp(cfg)?;

        dsp.set_params_immediate(params);
        let mut run_a = vec![0.0_f32; input.len()];
        dsp.process_block(&input, &mut run_a);
        let tel_a = dsp.telemetry();

        dsp.set_params(StretchParams {
            time_stretch_ratio: 0.5,
            pitch_semitones: 12.0,
            preserve_formants: false,
            wet_mix: 0.1,
        });
        for dirty in [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            9.0,
            -9.0,
            1.0e-30,
        ] {
            let _ = dsp.process_sample(dirty);
        }

        dsp.reset();
        let after_reset = dsp.telemetry();
        let expected_reset = StretchTelemetry {
            smoothed_stretch_ratio: 1.0,
            smoothed_pitch_ratio: 1.0,
            smoothed_wet_mix: 1.0,
            ..StretchTelemetry::default()
        };
        assert_eq!(after_reset, expected_reset);

        dsp.set_params_immediate(params);
        let mut run_b = vec![0.0_f32; input.len()];
        dsp.process_block(&input, &mut run_b);
        let tel_b = dsp.telemetry();

        assert_bits_equal(&run_a, &run_b, "reset bit-exact determinism")?;
        assert_eq!(tel_a.frames_processed, tel_b.frames_processed);
        assert_eq!(tel_a.grains_synthesized, tel_b.grains_synthesized);
        assert_eq!(tel_a.last_wsola_offset, tel_b.last_wsola_offset);
        assert_eq!(
            tel_a.sanitized_non_finite_count,
            tel_b.sanitized_non_finite_count
        );
        assert_eq!(tel_a.clamped_peak_count, tel_b.clamped_peak_count);
        assert_eq!(
            tel_a.peak_abs_output.to_bits(),
            tel_b.peak_abs_output.to_bits()
        );
    }
    Ok(())
}

#[test]
fn config_validation_wet_mix_ring_buffer_hann_and_wsola_offset_contracts() -> Result<(), String> {
    let base = StretchConfig::new(48_000, StretchSynthesisMode::Wsola);
    assert!(base.validate().is_ok());
    assert_eq!(base.window_size, DEFAULT_WINDOW_SIZE);
    assert_eq!(base.overlap_divisor, DEFAULT_OVERLAP_DIVISOR);
    assert_eq!(
        base.synthesis_hop(),
        DEFAULT_WINDOW_SIZE / DEFAULT_OVERLAP_DIVISOR
    );
    assert!(
        StretchConfig {
            sample_rate_hz: MIN_SAMPLE_RATE_HZ,
            window_size: MIN_WINDOW_SIZE,
            overlap_divisor: 2,
            search_radius: 0,
            safety_ceiling: 0.1,
            smoothing_ms: 0.0,
            ..base
        }
        .validate()
        .is_ok()
    );
    assert!(
        StretchConfig {
            sample_rate_hz: MAX_SAMPLE_RATE_HZ,
            window_size: MAX_WINDOW_SIZE,
            overlap_divisor: 8,
            search_radius: MAX_WSOLA_SEARCH_RADIUS,
            safety_ceiling: 1.0,
            smoothing_ms: 500.0,
            ..base
        }
        .validate()
        .is_ok()
    );
    let err_cases = [
        (
            StretchConfig {
                sample_rate_hz: MIN_SAMPLE_RATE_HZ - 1,
                ..base
            },
            StretchError::InvalidSampleRate(MIN_SAMPLE_RATE_HZ - 1),
        ),
        (
            StretchConfig {
                window_size: 384,
                ..base
            },
            StretchError::InvalidWindowSize(384),
        ),
        (
            StretchConfig {
                overlap_divisor: 6,
                ..base
            },
            StretchError::InvalidOverlapDivisor(6),
        ),
        (
            StretchConfig {
                search_radius: MAX_WSOLA_SEARCH_RADIUS + 1,
                ..base
            },
            StretchError::InvalidSearchRadius(MAX_WSOLA_SEARCH_RADIUS + 1),
        ),
        (
            StretchConfig {
                safety_ceiling: 1.5,
                ..base
            },
            StretchError::InvalidSafetyCeiling,
        ),
        (
            StretchConfig {
                smoothing_ms: 501.0,
                ..base
            },
            StretchError::InvalidSmoothingMs,
        ),
    ];
    for (cfg, expected) in err_cases {
        assert_eq!(cfg.validate(), Err(expected));
        assert!(!expected.to_string().is_empty());
    }

    let mut zero_ring: FixedRingBuffer<0> = FixedRingBuffer::new();
    zero_ring.push(1.0);
    assert!(zero_ring.is_empty());
    assert_eq!(zero_ring.read_back(0), 0.0);
    assert_eq!(zero_ring.read_interpolated_back(0.5), 0.0);

    let mut ring: FixedRingBuffer<RING_CAPACITY> = FixedRingBuffer::default();
    assert_eq!(ring.capacity(), RING_CAPACITY);
    let sine = generate_sine(48_000, 300.0, 2048, 0.5);
    for &s in &sine {
        ring.push(s);
    }
    let ref_len = 128;
    let reference: Vec<f32> = (0..ref_len)
        .map(|i| ring.read_back(512 + ref_len - 1 - i))
        .collect();
    let best = find_best_wsola_offset(&ring, 512, ref_len, &reference, 32);
    assert!(best.abs() <= 32);
    assert_eq!(best, 0);
    assert_eq!(
        find_best_wsola_offset(&ring, 512, ref_len, &reference, 0),
        0
    );
    assert_eq!(find_best_wsola_offset(&ring, 512, ref_len, &[], 16), 0);

    let mut single = [0.0_f32; 1];
    compute_hann_window(1, &mut single);
    assert!((single[0] - 1.0).abs() < 1.0e-6);
    let mut hann = [0.0_f32; 256];
    compute_hann_window(256, &mut hann);
    assert!(hann[0].abs() < 1.0e-6);
    assert!((hann[128] - 1.0).abs() < 1.0e-5);
    assert!((hann[10] - hann[246]).abs() < 1.0e-5);

    let mut dsp = build_dsp(base)?;
    assert_eq!(dsp.config(), base);
    assert_eq!(dsp.latency_frames(), base.window_size);
    dsp.set_params_immediate(StretchParams {
        time_stretch_ratio: 1.0,
        pitch_semitones: 0.0,
        preserve_formants: false,
        wet_mix: -2.0,
    });
    assert_eq!(
        dsp.telemetry().smoothed_wet_mix.to_bits(),
        0.0_f32.to_bits()
    );
    let short_in = [0.1_f32, 0.2, 0.3, 0.4];
    let mut long_out = vec![0.0_f32; 16];
    assert_eq!(dsp.process_block(&short_in, &mut long_out), 4);
    Ok(())
}
