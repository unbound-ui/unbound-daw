#[path = "../src/podcast_denoise_trim_rt_dsp/mod.rs"]
mod podcast_denoise_trim_rt_dsp;

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use core::f32::consts::PI;

use podcast_denoise_trim_rt_dsp::{
    DEFAULT_BAND_CROSSOVER_HZ, KWeightingBiquad, LoudnessGuard, PODCAST_RT_DEFAULT_CEILING_DBTP,
    PODCAST_RT_DENORMAL_FLOOR, PODCAST_RT_EPSILON_LINEAR, PODCAST_RT_MAX_BANDS, PODCAST_RT_MAX_DB,
    PODCAST_RT_MAX_TRACKS, PODCAST_RT_MIN_DB, PodcastDenoiseTrimProcessor, RtDenoiseBandParam,
    RtTrackRuntimeParam, RtTrimEnvelopeParam, TruePeakLimiter, coeff_from_ms, db_to_linear_safe,
    flush_denormal, linear_to_db_safe, sanitize_podcast_sample, sanitize_sample_rate,
};

#[global_allocator]
static ALLOC: AllocDisabler = AllocDisabler;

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

fn calc_rms(buf: &[f32]) -> f32 {
    if buf.is_empty() {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    for &sample in buf {
        sum += (sample as f64) * (sample as f64);
    }
    (sum / (buf.len() as f64)).sqrt() as f32
}

fn max_adjacent_delta(buf: &[f32]) -> f32 {
    let mut max_delta = 0.0_f32;
    for idx in 1..buf.len() {
        let delta = (buf[idx] - buf[idx - 1]).abs();
        if delta > max_delta {
            max_delta = delta;
        }
    }
    max_delta
}

#[test]
fn rt_zero_alloc_across_100_blocks_of_512() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [0.0_f32; 512];
    let mut all_finite = true;

    for block_idx in 0..100_usize {
        fill_sine(&mut buffer, 320.0, 0.35, 48_000.0, block_idx * 512);
        let param = RtTrackRuntimeParam {
            denoise_enabled: true,
            denoise_strength: 0.8,
            trim_env: RtTrimEnvelopeParam {
                active: block_idx % 4 == 1,
                target_gain_linear: 0.2,
                crossfade_samples: 48,
            },
            loudness_gain_db: 3.0,
            true_peak_ceiling_dbtp: -1.0,
        };
        let tel = assert_no_alloc(|| proc.process_block_in_place(&mut buffer, param));
        if !tel.output_peak_linear.is_finite()
            || !tel.input_peak_linear.is_finite()
            || !tel.applied_reduction_db.is_finite()
            || !tel.k_weighted_energy.is_finite()
        {
            all_finite = false;
        }
        for &sample in &buffer {
            if !sample.is_finite() {
                all_finite = false;
            }
        }
    }

    assert!(all_finite);
}

#[test]
fn sanitizes_nan_inf_and_denormals_with_exact_count() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [
        0.1,
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        PODCAST_RT_DENORMAL_FLOOR * 0.01,
        -PODCAST_RT_DENORMAL_FLOOR * 0.01,
        0.0,
        0.25,
    ];
    let param = default_param();
    let tel = assert_no_alloc(|| proc.process_block_in_place(&mut buffer, param));

    assert_eq!(tel.sanitized_samples, 5);
    assert!(tel.input_peak_linear <= 0.25 + 1.0e-6);
    assert!(tel.output_peak_linear.is_finite());
    for &sample in &buffer {
        assert!(sample.is_finite());
        assert!(sample == 0.0 || sample.abs() >= PODCAST_RT_DENORMAL_FLOOR);
    }
}

#[test]
fn trim_envelope_seam_jump_within_0_05() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut block_a = [0.0_f32; 256];
    let mut block_b = [0.0_f32; 256];
    let mut block_c = [0.0_f32; 256];

    fill_sine(&mut block_a, 440.0, 0.4, 48_000.0, 0);
    fill_sine(&mut block_b, 440.0, 0.4, 48_000.0, 256);
    fill_sine(&mut block_c, 440.0, 0.4, 48_000.0, 512);

    let param_open = RtTrackRuntimeParam {
        denoise_enabled: false,
        denoise_strength: 0.0,
        trim_env: RtTrimEnvelopeParam {
            active: false,
            target_gain_linear: 1.0,
            crossfade_samples: 128,
        },
        loudness_gain_db: 0.0,
        true_peak_ceiling_dbtp: -1.0,
    };
    let param_trimmed = RtTrackRuntimeParam {
        denoise_enabled: false,
        denoise_strength: 0.0,
        trim_env: RtTrimEnvelopeParam {
            active: true,
            target_gain_linear: 0.05,
            crossfade_samples: 128,
        },
        loudness_gain_db: 0.0,
        true_peak_ceiling_dbtp: -1.0,
    };

    assert_no_alloc(|| {
        proc.process_block_in_place(&mut block_a, param_open);
        proc.process_block_in_place(&mut block_b, param_trimmed);
        proc.process_block_in_place(&mut block_c, param_open);
    });

    let seam_ab = (block_b[0] - block_a[block_a.len() - 1]).abs();
    let seam_bc = (block_c[0] - block_b[block_b.len() - 1]).abs();
    let max_a = max_adjacent_delta(&block_a);
    let max_b = max_adjacent_delta(&block_b);
    let max_c = max_adjacent_delta(&block_c);

    assert!(seam_ab <= 0.05);
    assert!(seam_bc <= 0.05);
    assert!(max_a <= 0.05);
    assert!(max_b <= 0.05);
    assert!(max_c <= 0.05);
    assert!(block_b[block_b.len() - 1].abs() < 0.05);
}

#[test]
fn burst_limiter_peak_bounded_by_ceiling() {
    let ceilings_db = [-1.0_f32, -3.0_f32, -6.0_f32];

    for ceiling_db in ceilings_db {
        let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
        let ceiling_linear = db_to_linear_safe(ceiling_db);
        let mut buffer = [0.0_f32; 512];
        fill_sine(&mut buffer, 1_000.0, 6.0, 48_000.0, 0);

        let param = RtTrackRuntimeParam {
            denoise_enabled: false,
            denoise_strength: 0.0,
            trim_env: RtTrimEnvelopeParam {
                active: false,
                target_gain_linear: 1.0,
                crossfade_samples: 64,
            },
            loudness_gain_db: 6.0,
            true_peak_ceiling_dbtp: ceiling_db,
        };

        let tel = assert_no_alloc(|| proc.process_block_in_place(&mut buffer, param));
        assert!(tel.limiter_active);
        assert!(tel.output_peak_linear <= ceiling_linear + 1.0e-4);
        for &sample in &buffer {
            assert!(sample.is_finite());
            assert!(sample.abs() <= ceiling_linear + 1.0e-4);
        }
    }
}

#[test]
fn silence_input_rms_within_1e7() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [0.0_f32; 512];
    let param = RtTrackRuntimeParam {
        denoise_enabled: true,
        denoise_strength: 1.0,
        trim_env: RtTrimEnvelopeParam {
            active: false,
            target_gain_linear: 1.0,
            crossfade_samples: 64,
        },
        loudness_gain_db: 6.0,
        true_peak_ceiling_dbtp: -1.0,
    };

    for _ in 0..8_usize {
        buffer.fill(0.0);
        let tel = assert_no_alloc(|| proc.process_block_in_place(&mut buffer, param));
        let rms = calc_rms(&buffer);
        assert!(rms <= 1.0e-7);
        assert!(tel.output_peak_linear <= 1.0e-7);
        assert_eq!(tel.input_peak_linear, 0.0);
        assert_eq!(tel.sanitized_samples, 0);
    }
}

#[test]
fn empty_buffer_returns_zero_telemetry_without_alloc() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut empty: [f32; 0] = [];
    let tel = assert_no_alloc(|| proc.process_block_in_place(&mut empty, default_param()));

    assert_eq!(tel.input_peak_linear, 0.0);
    assert_eq!(tel.output_peak_linear, 0.0);
    assert_eq!(tel.applied_reduction_db, 0.0);
    assert_eq!(tel.k_weighted_energy, 0.0);
    assert!(!tel.limiter_active);
    assert_eq!(tel.sanitized_samples, 0);
}

#[test]
fn reset_restores_deterministic_output() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut first = [0.0_f32; 256];
    let mut second = [0.0_f32; 256];
    fill_sine(&mut first, 260.0, 0.5, 48_000.0, 0);
    fill_sine(&mut second, 260.0, 0.5, 48_000.0, 0);

    let param = RtTrackRuntimeParam {
        denoise_enabled: true,
        denoise_strength: 0.9,
        trim_env: RtTrimEnvelopeParam {
            active: true,
            target_gain_linear: 0.35,
            crossfade_samples: 64,
        },
        loudness_gain_db: 2.0,
        true_peak_ceiling_dbtp: -1.5,
    };

    let tel_first = proc.process_block_in_place(&mut first, param);
    proc.reset();
    let tel_second = proc.process_block_in_place(&mut second, param);

    assert_eq!(tel_first, tel_second);
    assert_eq!(first, second);
}

#[test]
fn denoise_attenuates_low_level_signal_energy() {
    let mut proc_bypass = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut proc_denoise = PodcastDenoiseTrimProcessor::new(48_000.0);

    let aggressive_band = RtDenoiseBandParam {
        threshold_db: -30.0,
        max_reduction_db: 24.0,
        attack_coeff: coeff_from_ms(2.0, 48_000.0),
        release_coeff: coeff_from_ms(2.0, 48_000.0),
    };
    proc_denoise.set_bands(&[aggressive_band; PODCAST_RT_MAX_BANDS]);

    let bypass_param = RtTrackRuntimeParam {
        denoise_enabled: false,
        denoise_strength: 0.0,
        trim_env: RtTrimEnvelopeParam {
            active: false,
            target_gain_linear: 1.0,
            crossfade_samples: 64,
        },
        loudness_gain_db: 0.0,
        true_peak_ceiling_dbtp: -1.0,
    };
    let denoise_param = RtTrackRuntimeParam {
        denoise_enabled: true,
        denoise_strength: 1.0,
        trim_env: RtTrimEnvelopeParam {
            active: false,
            target_gain_linear: 1.0,
            crossfade_samples: 64,
        },
        loudness_gain_db: 0.0,
        true_peak_ceiling_dbtp: -1.0,
    };

    let mut buf_bypass = [0.0_f32; 512];
    let mut buf_denoise = [0.0_f32; 512];
    let mut last_reduction = 0.0_f32;

    for block_idx in 0..4_usize {
        fill_sine(&mut buf_bypass, 500.0, 0.002, 48_000.0, block_idx * 512);
        fill_sine(&mut buf_denoise, 500.0, 0.002, 48_000.0, block_idx * 512);
        proc_bypass.process_block_in_place(&mut buf_bypass, bypass_param);
        let tel = proc_denoise.process_block_in_place(&mut buf_denoise, denoise_param);
        last_reduction = tel.applied_reduction_db;
    }

    assert!(last_reduction > 0.0);
    assert!(calc_rms(&buf_denoise) < calc_rms(&buf_bypass));
}

#[test]
fn handles_non_finite_parameters_and_extreme_sample_rates() {
    let sample_rates = [f32::NAN, f32::INFINITY, 100.0, 999_999.0];
    for sr in sample_rates {
        let mut proc = PodcastDenoiseTrimProcessor::new(sr);
        let bad_band = RtDenoiseBandParam {
            threshold_db: f32::NAN,
            max_reduction_db: f32::INFINITY,
            attack_coeff: f32::NEG_INFINITY,
            release_coeff: f32::NAN,
        };
        proc.set_bands(&[bad_band; PODCAST_RT_MAX_BANDS]);

        let mut buffer = [0.0_f32; 128];
        fill_sine(&mut buffer, 300.0, 0.6, 48_000.0, 0);
        let bad_param = RtTrackRuntimeParam {
            denoise_enabled: true,
            denoise_strength: f32::NAN,
            trim_env: RtTrimEnvelopeParam {
                active: true,
                target_gain_linear: f32::INFINITY,
                crossfade_samples: 0,
            },
            loudness_gain_db: f32::NAN,
            true_peak_ceiling_dbtp: f32::NEG_INFINITY,
        };

        let tel = assert_no_alloc(|| proc.process_block_in_place(&mut buffer, bad_param));
        assert!(tel.input_peak_linear.is_finite());
        assert!(tel.output_peak_linear.is_finite());
        assert!(tel.k_weighted_energy.is_finite());
        for &sample in &buffer {
            assert!(sample.is_finite());
        }
    }
}

#[test]
fn sanitize_and_conversion_helpers_contract() {
    assert_eq!(sanitize_podcast_sample(f32::NAN), (0.0, true));
    assert_eq!(sanitize_podcast_sample(f32::INFINITY), (0.0, true));
    assert_eq!(sanitize_podcast_sample(f32::NEG_INFINITY), (0.0, true));
    assert_eq!(sanitize_podcast_sample(1.0e-25), (0.0, true));
    assert_eq!(sanitize_podcast_sample(-1.0e-25), (0.0, true));
    assert_eq!(sanitize_podcast_sample(0.0), (0.0, false));
    assert_eq!(sanitize_podcast_sample(0.5), (0.5, false));

    assert_eq!(flush_denormal(f32::NAN), 0.0);
    assert_eq!(flush_denormal(1.0e-24), 0.0);
    assert_eq!(flush_denormal(0.25), 0.25);

    assert_eq!(sanitize_sample_rate(f32::NAN), 48_000.0);
    assert_eq!(sanitize_sample_rate(1_000.0), 48_000.0);
    assert_eq!(sanitize_sample_rate(1_000_000.0), 384_000.0);

    assert_eq!(db_to_linear_safe(f32::NAN), 0.0);
    assert_eq!(db_to_linear_safe(PODCAST_RT_MIN_DB - 10.0), 0.0);
    assert!((db_to_linear_safe(0.0) - 1.0).abs() < 1.0e-6);
    assert!(db_to_linear_safe(PODCAST_RT_MAX_DB + 20.0) <= db_to_linear_safe(PODCAST_RT_MAX_DB) + 1.0e-5);

    assert_eq!(linear_to_db_safe(f32::NAN), PODCAST_RT_MIN_DB);
    assert_eq!(linear_to_db_safe(PODCAST_RT_EPSILON_LINEAR * 0.5), PODCAST_RT_MIN_DB);
    assert!((linear_to_db_safe(1.0)).abs() < 1.0e-5);

    let coeff = coeff_from_ms(10.0, 48_000.0);
    assert!(coeff.is_finite() && coeff > 0.0 && coeff <= 1.0);
    let fallback_coeff = coeff_from_ms(f32::NAN, f32::NAN);
    assert!(fallback_coeff.is_finite() && fallback_coeff > 0.0 && fallback_coeff <= 1.0);
}

#[test]
fn loudness_guard_components_and_constants_remain_valid() {
    assert_eq!(PODCAST_RT_MAX_BANDS, 8);
    assert_eq!(PODCAST_RT_MAX_TRACKS, 16);
    for idx in 1..DEFAULT_BAND_CROSSOVER_HZ.len() {
        assert!(DEFAULT_BAND_CROSSOVER_HZ[idx] > DEFAULT_BAND_CROSSOVER_HZ[idx - 1]);
    }

    let mut shelf = KWeightingBiquad::high_shelf(48_000.0);
    let mut hp = KWeightingBiquad::high_pass_rlb(48_000.0);
    let mut limiter = TruePeakLimiter::new(48_000.0);
    let mut guard = LoudnessGuard::new(48_000.0);

    for idx in 0..256_usize {
        let input = (2.0 * PI * 1_000.0 * (idx as f32) / 48_000.0).sin() * 1.8;
        let s = shelf.process(input);
        let h = hp.process(s);
        let (lim, _lim_on) = limiter.process(input, 0.8);
        let (guarded, energy, _active) = guard.process_sample(input, 0.0, -1.0);
        assert!(h.is_finite());
        assert!(lim.is_finite() && lim.abs() <= 0.8 + 1.0e-4);
        assert!(guarded.is_finite() && guarded.abs() <= db_to_linear_safe(-1.0) + 1.0e-4);
        assert!(energy.is_finite() && energy >= 0.0);
    }

    shelf.reset();
    hp.reset();
    limiter.reset();
    guard.reset();
}
