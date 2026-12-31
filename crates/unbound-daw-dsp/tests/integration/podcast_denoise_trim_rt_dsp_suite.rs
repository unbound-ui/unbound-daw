use assert_no_alloc::assert_no_alloc;
use core::f32::consts::PI;

#[rustfmt::skip]
#[allow(dead_code)]
#[path = "../../src/podcast_denoise_trim_rt_dsp/mod.rs"]
mod podcast_denoise_trim_rt_dsp;

use podcast_denoise_trim_rt_dsp::{
    DEFAULT_BAND_CROSSOVER_HZ, KWeightingBiquad, LoudnessGuard, PODCAST_RT_DEFAULT_CEILING_DBTP,
    PODCAST_RT_DENORMAL_FLOOR, PODCAST_RT_EPSILON_LINEAR, PODCAST_RT_MAX_BANDS, PODCAST_RT_MAX_DB,
    PODCAST_RT_MAX_TRACKS, PODCAST_RT_MIN_DB, PodcastDenoiseTrimProcessor, RtDenoiseBandParam,
    RtTelemetryFrame, RtTrackRuntimeParam, RtTrimEnvelopeParam, TruePeakLimiter, coeff_from_ms,
    db_to_linear_safe, flush_denormal, linear_to_db_safe, sanitize_podcast_sample,
    sanitize_sample_rate,
};

fn default_param() -> RtTrackRuntimeParam {
    RtTrackRuntimeParam {
        denoise_enabled: true,
        denoise_strength: 0.75,
        trim_env: RtTrimEnvelopeParam {
            active: false,
            target_gain_linear: 1.0,
            crossfade_samples: 64,
        },
        loudness_gain_db: 0.0,
        true_peak_ceiling_dbtp: PODCAST_RT_DEFAULT_CEILING_DBTP,
    }
}

fn fill_sine(buf: &mut [f32], freq_hz: f32, amp: f32, sr: f32, offset: usize) {
    for (idx, sample) in buf.iter_mut().enumerate() {
        let phase = 2.0 * PI * freq_hz * ((offset + idx) as f32) / sr;
        *sample = amp * phase.sin();
    }
}

fn rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &sample in buf {
        sum += (sample as f64) * (sample as f64);
    }
    (sum / (buf.len() as f64)).sqrt() as f32
}

#[test]
fn rt_zero_alloc_across_100_blocks_of_512() {
    let mut processor = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [0.0_f32; 512];
    let mut all_finite = true;
    let mut all_bounded = true;
    let ceil_linear = db_to_linear_safe(-1.0);

    for block_idx in 0..100_usize {
        fill_sine(&mut buffer, 320.0, 0.35, 48_000.0, block_idx * 512);
        let param = RtTrackRuntimeParam {
            denoise_enabled: block_idx % 5 != 0,
            denoise_strength: 0.8,
            trim_env: RtTrimEnvelopeParam {
                active: block_idx % 4 == 1,
                target_gain_linear: 0.2,
                crossfade_samples: 48,
            },
            loudness_gain_db: 3.0,
            true_peak_ceiling_dbtp: -1.0,
        };
        let tel = assert_no_alloc(|| processor.process_block_in_place(&mut buffer, param));
        if !tel.input_peak_linear.is_finite()
            || !tel.output_peak_linear.is_finite()
            || !tel.applied_reduction_db.is_finite()
            || !tel.k_weighted_energy.is_finite()
        {
            all_finite = false;
        }
        if tel.output_peak_linear > ceil_linear + 1.0e-4 {
            all_bounded = false;
        }
        for &sample in &buffer {
            if !sample.is_finite() {
                all_finite = false;
            }
            if sample.abs() > ceil_linear + 1.0e-4 {
                all_bounded = false;
            }
        }
    }

    assert!(all_finite);
    assert!(all_bounded);
}

#[test]
fn sanitizes_nan_inf_and_subnormals_with_exact_count() {
    let mut processor = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [
        0.1,
        f32::NAN,
        0.2,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-30,
        -1.0e-25,
        f32::MIN_POSITIVE * 0.5,
        -f32::MIN_POSITIVE * 0.25,
        0.05,
    ];
    let param = RtTrackRuntimeParam {
        denoise_enabled: false,
        denoise_strength: 0.0,
        trim_env: RtTrimEnvelopeParam {
            active: false,
            target_gain_linear: 1.0,
            crossfade_samples: 16,
        },
        loudness_gain_db: 0.0,
        true_peak_ceiling_dbtp: -1.0,
    };

    let tel = processor.process_block_in_place(&mut buffer, param);
    assert_eq!(tel.sanitized_samples, 7);
    assert!(tel.input_peak_linear.is_finite());
    assert!(tel.output_peak_linear.is_finite());
    for &sample in &buffer {
        assert!(sample.is_finite());
        assert!(sample == 0.0 || sample.abs() >= PODCAST_RT_DENORMAL_FLOOR);
    }
}

#[test]
fn trim_seam_attenuation_jump_stays_within_limit() {
    let mut processor = PodcastDenoiseTrimProcessor::new(48_000.0);
    let param_open = RtTrackRuntimeParam {
        denoise_enabled: false,
        denoise_strength: 0.0,
        trim_env: RtTrimEnvelopeParam {
            active: false,
            target_gain_linear: 1.0,
            crossfade_samples: 64,
        },
        loudness_gain_db: 0.0,
        true_peak_ceiling_dbtp: 0.0,
    };

    let mut warmup = [0.5_f32; 128];
    let _ = processor.process_block_in_place(&mut warmup, param_open);
    let tail_before_down = warmup[warmup.len() - 1];

    let mut seam_down = [0.5_f32; 128];
    let param_trim = RtTrackRuntimeParam {
        trim_env: RtTrimEnvelopeParam {
            active: true,
            target_gain_linear: 0.1,
            crossfade_samples: 64,
        },
        ..param_open
    };
    let _ = processor.process_block_in_place(&mut seam_down, param_trim);
    assert!((seam_down[0] - tail_before_down).abs() <= 0.05);
    for pair in seam_down.windows(2) {
        assert!((pair[1] - pair[0]).abs() <= 0.05);
    }

    let tail_before_up = seam_down[seam_down.len() - 1];
    let mut seam_up = [0.5_f32; 128];
    let _ = processor.process_block_in_place(&mut seam_up, param_open);
    assert!((seam_up[0] - tail_before_up).abs() <= 0.05);
    for pair in seam_up.windows(2) {
        assert!((pair[1] - pair[0]).abs() <= 0.05);
    }
}

#[test]
fn true_peak_limiter_enforces_ceiling_constraints() {
    for ceiling_dbtp in [-1.0_f32, -3.0_f32, -6.0_f32] {
        let mut processor = PodcastDenoiseTrimProcessor::new(48_000.0);
        let mut buffer = [0.0_f32; 512];
        for (idx, sample) in buffer.iter_mut().enumerate() {
            *sample = if idx % 17 == 0 { 5.0 } else { -3.5 };
        }
        let ceil_linear = db_to_linear_safe(ceiling_dbtp);
        let param = RtTrackRuntimeParam {
            denoise_enabled: false,
            denoise_strength: 0.0,
            trim_env: RtTrimEnvelopeParam {
                active: false,
                target_gain_linear: 1.0,
                crossfade_samples: 16,
            },
            loudness_gain_db: 12.0,
            true_peak_ceiling_dbtp: ceiling_dbtp,
        };

        let tel = processor.process_block_in_place(&mut buffer, param);
        assert!(tel.limiter_active);
        assert!(tel.output_peak_linear <= ceil_linear + 1.0e-4);
        for &sample in &buffer {
            assert!(sample.is_finite());
            assert!(sample.abs() <= ceil_linear + 1.0e-4);
        }
    }
}

#[test]
fn silence_input_produces_rms_below_threshold() {
    let mut processor = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [0.0_f32; 512];
    let tel = processor.process_block_in_place(&mut buffer, default_param());

    assert!(rms(&buffer) <= 1.0e-7);
    assert!(tel.k_weighted_energy <= 1.0e-12);
    assert_eq!(tel.input_peak_linear, 0.0);
    assert_eq!(tel.output_peak_linear, 0.0);
    assert_eq!(tel.sanitized_samples, 0);
}

#[test]
fn empty_buffer_returns_zero_telemetry() {
    let mut processor = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut empty: [f32; 0] = [];
    let tel: RtTelemetryFrame = processor.process_block_in_place(&mut empty, default_param());

    assert_eq!(tel.input_peak_linear, 0.0);
    assert_eq!(tel.output_peak_linear, 0.0);
    assert_eq!(tel.applied_reduction_db, 0.0);
    assert_eq!(tel.k_weighted_energy, 0.0);
    assert!(!tel.limiter_active);
    assert_eq!(tel.sanitized_samples, 0);
}

#[test]
fn reset_restores_deterministic_processing_state() {
    let mut fresh = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut reused = PodcastDenoiseTrimProcessor::new(48_000.0);

    let mut dirt = [0.0_f32; 512];
    fill_sine(&mut dirt, 600.0, 0.85, 48_000.0, 0);
    let _ = reused.process_block_in_place(
        &mut dirt,
        RtTrackRuntimeParam {
            denoise_enabled: true,
            denoise_strength: 1.0,
            trim_env: RtTrimEnvelopeParam {
                active: true,
                target_gain_linear: 0.25,
                crossfade_samples: 32,
            },
            loudness_gain_db: 9.0,
            true_peak_ceiling_dbtp: -1.5,
        },
    );

    reused.reset();

    let mut buf_fresh = [0.0_f32; 512];
    let mut buf_reused = [0.0_f32; 512];
    fill_sine(&mut buf_fresh, 440.0, 0.3, 48_000.0, 0);
    buf_reused.copy_from_slice(&buf_fresh);

    let param = default_param();
    let tel_fresh = fresh.process_block_in_place(&mut buf_fresh, param);
    let tel_reused = reused.process_block_in_place(&mut buf_reused, param);

    assert_eq!(tel_fresh, tel_reused);
    for (&a, &b) in buf_fresh.iter().zip(buf_reused.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }

    reused.reset();
    let mut silence = [0.0_f32; 256];
    let tel_silence = reused.process_block_in_place(&mut silence, param);
    assert!(rms(&silence) <= 1.0e-7);
    assert_eq!(tel_silence.output_peak_linear, 0.0);
}

#[test]
fn denoise_attenuates_low_level_noise_floor_and_preserves_speech() {
    let mut dry_proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut wet_proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut dry_buf = [0.0_f32; 1024];
    let mut wet_buf = [0.0_f32; 1024];
    fill_sine(&mut dry_buf, 180.0, 0.002, 48_000.0, 0);
    wet_buf.copy_from_slice(&dry_buf);

    let dry_param = RtTrackRuntimeParam {
        denoise_enabled: false,
        denoise_strength: 0.0,
        ..default_param()
    };
    let wet_param = RtTrackRuntimeParam {
        denoise_enabled: true,
        denoise_strength: 1.0,
        ..default_param()
    };

    let _ = dry_proc.process_block_in_place(&mut dry_buf, dry_param);
    let tel_wet = wet_proc.process_block_in_place(&mut wet_buf, wet_param);
    assert!(tel_wet.applied_reduction_db > 0.0);
    assert!(rms(&wet_buf) < rms(&dry_buf));

    let mut speech_proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut speech = [0.0_f32; 1024];
    fill_sine(&mut speech, 440.0, 0.35, 48_000.0, 0);
    let input_rms = rms(&speech);
    let tel_speech = speech_proc.process_block_in_place(&mut speech, default_param());
    assert!(tel_speech.output_peak_linear > 0.2);
    assert!(rms(&speech) > input_rms * 0.5);
}

#[test]
fn set_bands_clamps_invalid_values_and_scales_reduction_depth() {
    let mut gentle = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut aggressive = PodcastDenoiseTrimProcessor::new(48_000.0);

    let gentle_bands = [RtDenoiseBandParam {
        threshold_db: -48.0,
        max_reduction_db: 3.0,
        attack_coeff: 0.1,
        release_coeff: 0.05,
    }; PODCAST_RT_MAX_BANDS];
    let aggressive_bands = [RtDenoiseBandParam {
        threshold_db: -20.0,
        max_reduction_db: 30.0,
        attack_coeff: 0.1,
        release_coeff: 0.2,
    }; PODCAST_RT_MAX_BANDS];

    gentle.set_bands(&gentle_bands);
    aggressive.set_bands(&aggressive_bands);

    let mut b1 = [0.0_f32; 512];
    let mut b2 = [0.0_f32; 512];
    fill_sine(&mut b1, 400.0, 0.01, 48_000.0, 0);
    b2.copy_from_slice(&b1);

    let param = RtTrackRuntimeParam {
        denoise_enabled: true,
        denoise_strength: 1.0,
        ..default_param()
    };
    let t1 = gentle.process_block_in_place(&mut b1, param);
    let t2 = aggressive.process_block_in_place(&mut b2, param);
    assert!(t2.applied_reduction_db > t1.applied_reduction_db);

    let bad_bands = [RtDenoiseBandParam {
        threshold_db: f32::NAN,
        max_reduction_db: f32::INFINITY,
        attack_coeff: f32::NEG_INFINITY,
        release_coeff: f32::NAN,
    }; PODCAST_RT_MAX_BANDS];
    gentle.set_bands(&bad_bands);
    let mut b3 = [0.0_f32; 256];
    fill_sine(&mut b3, 250.0, 0.05, 48_000.0, 0);
    let t3 = gentle.process_block_in_place(&mut b3, param);
    assert!(t3.output_peak_linear.is_finite());
    assert!(t3.applied_reduction_db.is_finite());
    assert!(b3.iter().all(|s| s.is_finite()));
}

#[test]
fn defends_against_invalid_params_and_extreme_sample_rates() {
    let extreme_rates = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        -48_000.0,
        0.0,
        1_000.0,
        8_000.0,
        384_000.0,
        1_000_000.0,
    ];
    let bad_param = RtTrackRuntimeParam {
        denoise_enabled: true,
        denoise_strength: f32::INFINITY,
        trim_env: RtTrimEnvelopeParam {
            active: true,
            target_gain_linear: f32::NAN,
            crossfade_samples: 0,
        },
        loudness_gain_db: f32::NEG_INFINITY,
        true_peak_ceiling_dbtp: f32::NAN,
    };

    for &sr in &extreme_rates {
        let mut processor = PodcastDenoiseTrimProcessor::new(sr);
        let mut buffer = [0.25_f32; 128];
        let tel = processor.process_block_in_place(&mut buffer, bad_param);
        assert!(tel.input_peak_linear.is_finite());
        assert!(tel.output_peak_linear.is_finite());
        assert!(tel.applied_reduction_db.is_finite());
        assert!(tel.k_weighted_energy.is_finite());
        for &sample in &buffer {
            assert!(sample.is_finite());
            assert!(sample == 0.0 || sample.abs() >= PODCAST_RT_DENORMAL_FLOOR);
        }
    }
}

#[test]
fn sanitize_and_conversion_utilities_honor_contracts() {
    assert_eq!(sanitize_podcast_sample(f32::NAN), (0.0, true));
    assert_eq!(sanitize_podcast_sample(f32::INFINITY), (0.0, true));
    assert_eq!(sanitize_podcast_sample(f32::NEG_INFINITY), (0.0, true));
    assert_eq!(sanitize_podcast_sample(1.0e-30), (0.0, true));
    assert_eq!(sanitize_podcast_sample(-1.0e-24), (0.0, true));
    assert_eq!(sanitize_podcast_sample(0.0), (0.0, false));
    assert_eq!(sanitize_podcast_sample(0.25), (0.25, false));

    assert_eq!(flush_denormal(f32::NAN), 0.0);
    assert_eq!(flush_denormal(f32::INFINITY), 0.0);
    assert_eq!(flush_denormal(1.0e-25), 0.0);
    assert_eq!(flush_denormal(-0.125), -0.125);

    assert_eq!(sanitize_sample_rate(f32::NAN), 48_000.0);
    assert_eq!(sanitize_sample_rate(f32::INFINITY), 48_000.0);
    assert_eq!(sanitize_sample_rate(4_000.0), 48_000.0);
    assert_eq!(sanitize_sample_rate(44_100.0), 44_100.0);
    assert_eq!(sanitize_sample_rate(768_000.0), 384_000.0);

    assert!((db_to_linear_safe(0.0) - 1.0).abs() < 1.0e-6);
    assert!((db_to_linear_safe(-6.0) - 0.501_187_2).abs() < 1.0e-3);
    assert_eq!(db_to_linear_safe(PODCAST_RT_MIN_DB), 0.0);
    assert_eq!(db_to_linear_safe(f32::NAN), 0.0);
    assert_eq!(db_to_linear_safe(f32::NEG_INFINITY), 0.0);
    assert!(db_to_linear_safe(PODCAST_RT_MAX_DB + 12.0) <= db_to_linear_safe(PODCAST_RT_MAX_DB));

    assert!((linear_to_db_safe(1.0)).abs() < 1.0e-5);
    assert!((linear_to_db_safe(0.5) + 6.020_6).abs() < 0.05);
    assert_eq!(linear_to_db_safe(0.0), PODCAST_RT_MIN_DB);
    assert_eq!(
        linear_to_db_safe(PODCAST_RT_EPSILON_LINEAR * 0.5),
        PODCAST_RT_MIN_DB
    );
    assert_eq!(linear_to_db_safe(f32::NAN), PODCAST_RT_MIN_DB);
    assert_eq!(linear_to_db_safe(f32::INFINITY), PODCAST_RT_MIN_DB);
    assert_eq!(linear_to_db_safe(1_000.0), PODCAST_RT_MAX_DB);

    let c_normal = coeff_from_ms(10.0, 48_000.0);
    let c_bad_ms = coeff_from_ms(f32::NAN, 48_000.0);
    let c_zero_ms = coeff_from_ms(0.0, f32::NAN);
    assert!((1.0e-5..=1.0).contains(&c_normal));
    assert!((1.0e-5..=1.0).contains(&c_bad_ms));
    assert!((1.0e-5..=1.0).contains(&c_zero_ms));

    assert_eq!(PODCAST_RT_MAX_BANDS, 8);
    assert_eq!(PODCAST_RT_MAX_TRACKS, 16);
    for pair in DEFAULT_BAND_CROSSOVER_HZ.windows(2) {
        assert!(pair[1] > pair[0]);
    }
}

#[test]
fn loudness_guard_k_weighting_and_limiter_contracts() {
    let mut shelf = KWeightingBiquad::high_shelf(48_000.0);
    let mut hp = KWeightingBiquad::high_pass_rlb(48_000.0);
    let y1 = hp.process(shelf.process(0.5));
    shelf.reset();
    hp.reset();
    let y2 = hp.process(shelf.process(0.5));
    assert_eq!(y1.to_bits(), y2.to_bits());

    let mut low_guard = LoudnessGuard::new(48_000.0);
    let mut high_guard = LoudnessGuard::new(48_000.0);
    let mut low_energy = 0.0_f32;
    let mut high_energy = 0.0_f32;
    for idx in 0..1024_usize {
        let t = idx as f32 / 48_000.0;
        let low_in = 0.2 * (2.0 * PI * 60.0 * t).sin();
        let high_in = 0.2 * (2.0 * PI * 3_000.0 * t).sin();
        let (_, e_low, _) = low_guard.process_sample(low_in, 0.0, -1.0);
        let (_, e_high, _) = high_guard.process_sample(high_in, 0.0, -1.0);
        low_energy += e_low;
        high_energy += e_high;
    }
    assert!(low_energy > 0.0);
    assert!(high_energy > low_energy);

    let mut guard = LoudnessGuard::new(48_000.0);
    let (out_bad, energy_bad, _) = guard.process_sample(0.5, f32::NAN, f32::INFINITY);
    assert!(out_bad.is_finite());
    assert!(energy_bad.is_finite());
    assert!(energy_bad >= 0.0);

    let mut guard_a = LoudnessGuard::new(48_000.0);
    let mut guard_b = LoudnessGuard::new(48_000.0);
    let _ = guard_a.process_sample(2.0, 12.0, -1.0);
    guard_a.reset();
    assert_eq!(
        guard_a.process_sample(0.3, 0.0, -1.0),
        guard_b.process_sample(0.3, 0.0, -1.0)
    );

    let mut limiter = TruePeakLimiter::new(48_000.0);
    let (limited, active) = limiter.process(4.0, f32::NAN);
    assert!(active);
    assert!(limited.is_finite());
    assert!(limited.abs() <= db_to_linear_safe(-1.0) + 1.0e-4);
    limiter.reset();
    let (after_reset, active_after_reset) = limiter.process(0.1, 1.0);
    assert!(!active_after_reset);
    assert!((after_reset - 0.1).abs() < 1.0e-6);
}
