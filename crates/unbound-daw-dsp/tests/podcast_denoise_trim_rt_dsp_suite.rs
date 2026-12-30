#[allow(dead_code)]
#[path = "../src/podcast_denoise_trim_rt_dsp/mod.rs"]
mod podcast_denoise_trim_rt_dsp;

use assert_no_alloc::assert_no_alloc;
use core::f32::consts::PI;

use podcast_denoise_trim_rt_dsp::{
    LoudnessGuard, PODCAST_RT_DEFAULT_CEILING_DBTP, PODCAST_RT_DENORMAL_FLOOR,
    PODCAST_RT_MAX_BANDS, PODCAST_RT_MAX_DB, PODCAST_RT_MIN_DB, PodcastDenoiseTrimProcessor,
    RtDenoiseBandParam, RtTrackRuntimeParam, RtTrimEnvelopeParam, TruePeakLimiter, coeff_from_ms,
    db_to_linear_safe, flush_denormal, linear_to_db_safe, sanitize_podcast_sample,
    sanitize_sample_rate,
};

fn default_runtime_param() -> RtTrackRuntimeParam {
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
fn integration_rt_zero_alloc_multi_block_stress() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [0.0_f32; 512];
    let ceiling_dbtp = -1.0_f32;
    let ceil_linear = db_to_linear_safe(ceiling_dbtp);
    let mut all_valid = true;

    for block_idx in 0..128_usize {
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
            true_peak_ceiling_dbtp: ceiling_dbtp,
        };
        let tel = assert_no_alloc(|| proc.process_block_in_place(&mut buffer, param));
        if !tel.output_peak_linear.is_finite()
            || !tel.k_weighted_energy.is_finite()
            || !tel.applied_reduction_db.is_finite()
            || tel.output_peak_linear > ceil_linear + 1.0e-4
        {
            all_valid = false;
        }
        for &sample in &buffer {
            if !sample.is_finite()
                || (sample != 0.0 && sample.abs() < PODCAST_RT_DENORMAL_FLOOR)
            {
                all_valid = false;
            }
        }
    }

    assert!(all_valid);
}

#[test]
fn integration_sanitizes_abnormal_floats_and_counts_accurately() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [
        0.2_f32,
        f32::NAN,
        -0.15_f32,
        f32::INFINITY,
        f32::NEG_INFINITY,
        5.0e-31_f32,
        -2.5e-24_f32,
        1.0e-21_f32,
        0.0_f32,
        0.1_f32,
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

    let tel = proc.process_block_in_place(&mut buffer, param);
    assert_eq!(tel.sanitized_samples, 6);
    for &sample in &buffer {
        assert!(sample.is_finite());
        assert!(sample == 0.0 || sample.abs() >= PODCAST_RT_DENORMAL_FLOOR);
    }

    assert_eq!(
        sanitize_podcast_sample(PODCAST_RT_DENORMAL_FLOOR),
        (PODCAST_RT_DENORMAL_FLOOR, false)
    );
    assert_eq!(sanitize_podcast_sample(f32::NAN), (0.0, true));
    assert_eq!(sanitize_podcast_sample(f32::INFINITY), (0.0, true));
    assert_eq!(sanitize_podcast_sample(f32::NEG_INFINITY), (0.0, true));
    assert_eq!(sanitize_podcast_sample(1.0e-30), (0.0, true));
}

#[test]
fn integration_trim_seam_crossfade_jump_within_limit() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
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
    let _ = proc.process_block_in_place(&mut warmup, param_open);
    let last_warmup = warmup[warmup.len() - 1];

    let param_trim = RtTrackRuntimeParam {
        trim_env: RtTrimEnvelopeParam {
            active: true,
            target_gain_linear: 0.1,
            crossfade_samples: 64,
        },
        ..param_open
    };
    let mut seam_down = [0.5_f32; 128];
    let _ = proc.process_block_in_place(&mut seam_down, param_trim);

    assert!((seam_down[0] - last_warmup).abs() <= 0.05);
    for pair in seam_down.windows(2) {
        assert!((pair[1] - pair[0]).abs() <= 0.05);
    }
    let last_down = seam_down[seam_down.len() - 1];
    assert!((last_down - 0.05).abs() < 0.01);

    let mut seam_up = [0.5_f32; 128];
    let _ = proc.process_block_in_place(&mut seam_up, param_open);

    assert!((seam_up[0] - last_down).abs() <= 0.05);
    for pair in seam_up.windows(2) {
        assert!((pair[1] - pair[0]).abs() <= 0.05);
    }
    let last_up = seam_up[seam_up.len() - 1];
    assert!((last_up - 0.5).abs() < 0.01);
}

#[test]
fn integration_burst_limiter_enforces_peak_ceiling() {
    let ceilings = [-1.0_f32, -6.0_f32];
    for ceiling_dbtp in ceilings {
        let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
        let mut buffer = [0.0_f32; 512];
        for (idx, sample) in buffer.iter_mut().enumerate() {
            *sample = if idx % 13 == 0 { 6.0 } else { -4.5 };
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

        let tel = proc.process_block_in_place(&mut buffer, param);
        assert!(tel.limiter_active);
        assert!(tel.output_peak_linear <= ceil_linear + 1.0e-4);
        for &sample in &buffer {
            assert!(sample.is_finite());
            assert!(sample.abs() <= ceil_linear + 1.0e-4);
        }
    }
}

#[test]
fn integration_silence_input_rms_below_floor() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [0.0_f32; 1024];
    let tel = proc.process_block_in_place(&mut buffer, default_runtime_param());

    assert!(rms(&buffer) <= 1.0e-7);
    assert_eq!(tel.input_peak_linear, 0.0);
    assert_eq!(tel.output_peak_linear, 0.0);
    assert!(tel.k_weighted_energy <= 1.0e-12);
    assert_eq!(tel.sanitized_samples, 0);
    assert!(!tel.limiter_active);
}

#[test]
fn integration_sanitize_utilities_and_sample_rate_bounds() {
    assert_eq!(sanitize_sample_rate(f32::NAN), 48_000.0);
    assert_eq!(sanitize_sample_rate(1_000.0), 48_000.0);
    assert_eq!(sanitize_sample_rate(96_000.0), 96_000.0);
    assert_eq!(sanitize_sample_rate(1_000_000.0), 384_000.0);

    assert_eq!(flush_denormal(f32::NAN), 0.0);
    assert_eq!(flush_denormal(1.0e-30), 0.0);
    assert_eq!(flush_denormal(0.25), 0.25);

    let c_valid = coeff_from_ms(10.0, 48_000.0);
    let c_invalid = coeff_from_ms(f32::NAN, f32::INFINITY);
    assert!(c_valid.is_finite() && c_valid > 0.0 && c_valid <= 1.0);
    assert!(c_invalid.is_finite() && c_invalid > 0.0 && c_invalid <= 1.0);

    assert_eq!(db_to_linear_safe(PODCAST_RT_MIN_DB), 0.0);
    assert!(db_to_linear_safe(PODCAST_RT_MAX_DB) > 10.0);
    assert_eq!(linear_to_db_safe(-1.0), PODCAST_RT_MIN_DB);
    assert!((linear_to_db_safe(1.0) - 0.0).abs() < 1.0e-4);
}

#[test]
fn integration_true_peak_limiter_and_loudness_guard_standalone() {
    let mut lim = TruePeakLimiter::new(48_000.0);
    let ceil = db_to_linear_safe(-3.0);
    let (out, active) = lim.process(2.0, ceil);
    assert!(active);
    assert!(out.abs() <= ceil + 1.0e-4);

    lim.reset();
    let (quiet, quiet_active) = lim.process(0.1, ceil);
    assert!(!quiet_active);
    assert!((quiet - 0.1).abs() < 1.0e-5);

    let mut guard = LoudnessGuard::new(48_000.0);
    let (zero_out, zero_energy, zero_active) = guard.process_sample(0.0, 0.0, -1.0);
    assert_eq!(zero_out, 0.0);
    assert_eq!(zero_energy, 0.0);
    assert!(!zero_active);

    let guard_ceil = db_to_linear_safe(-1.0);
    let (limited, energy, lim_on) = guard.process_sample(3.0, 6.0, -1.0);
    assert!(lim_on);
    assert!(limited.abs() <= guard_ceil + 1.0e-4);
    assert!(energy.is_finite() && energy >= 0.0);
}

#[test]
fn integration_reset_restores_clean_state_after_burst() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut burst = [0.0_f32; 512];
    fill_sine(&mut burst, 700.0, 1.5, 48_000.0, 0);
    burst[5] = f32::NAN;
    burst[19] = f32::INFINITY;
    let active_param = RtTrackRuntimeParam {
        trim_env: RtTrimEnvelopeParam {
            active: true,
            target_gain_linear: 0.25,
            crossfade_samples: 32,
        },
        loudness_gain_db: 6.0,
        ..default_runtime_param()
    };
    let burst_tel = proc.process_block_in_place(&mut burst, active_param);
    assert_eq!(burst_tel.sanitized_samples, 2);

    proc.reset();

    let mut silence = [0.0_f32; 256];
    let tel = proc.process_block_in_place(&mut silence, default_runtime_param());
    assert!(rms(&silence) <= 1.0e-7);
    assert_eq!(tel.input_peak_linear, 0.0);
    assert_eq!(tel.output_peak_linear, 0.0);
    assert_eq!(tel.sanitized_samples, 0);
}

#[test]
fn integration_set_bands_clamps_invalid_values_safely() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let bad_bands = [RtDenoiseBandParam {
        threshold_db: f32::NAN,
        max_reduction_db: f32::INFINITY,
        attack_coeff: f32::NEG_INFINITY,
        release_coeff: f32::NAN,
    }; PODCAST_RT_MAX_BANDS];
    proc.set_bands(&bad_bands);

    let mut buffer = [0.0_f32; 256];
    fill_sine(&mut buffer, 500.0, 0.25, 48_000.0, 0);
    let tel = proc.process_block_in_place(&mut buffer, default_runtime_param());
    assert!(tel.output_peak_linear.is_finite());
    assert!(tel.applied_reduction_db.is_finite());
    for &sample in &buffer {
        assert!(sample.is_finite());
    }
}

#[test]
fn integration_denoise_reduces_low_level_and_preserves_speech() {
    let mut dry_proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut wet_proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut dry_noise = [0.0_f32; 1024];
    let mut wet_noise = [0.0_f32; 1024];
    fill_sine(&mut dry_noise, 180.0, 0.002, 48_000.0, 0);
    wet_noise.copy_from_slice(&dry_noise);

    let dry_param = RtTrackRuntimeParam {
        denoise_enabled: false,
        denoise_strength: 0.0,
        ..default_runtime_param()
    };
    let wet_param = RtTrackRuntimeParam {
        denoise_enabled: true,
        denoise_strength: 1.0,
        ..default_runtime_param()
    };

    let _ = dry_proc.process_block_in_place(&mut dry_noise, dry_param);
    let noise_tel = wet_proc.process_block_in_place(&mut wet_noise, wet_param);
    assert!(noise_tel.applied_reduction_db > 0.0);
    assert!(rms(&wet_noise) < rms(&dry_noise));

    let mut speech_proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut speech = [0.0_f32; 1024];
    fill_sine(&mut speech, 440.0, 0.35, 48_000.0, 0);
    let in_rms = rms(&speech);
    let speech_tel = speech_proc.process_block_in_place(&mut speech, default_runtime_param());
    assert!(speech_tel.output_peak_linear > 0.2);
    assert!(rms(&speech) > in_rms * 0.5);
}

#[test]
fn integration_empty_buffer_produces_zero_telemetry() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut empty: [f32; 0] = [];
    let tel = proc.process_block_in_place(&mut empty, default_runtime_param());
    assert_eq!(tel.input_peak_linear, 0.0);
    assert_eq!(tel.output_peak_linear, 0.0);
    assert_eq!(tel.applied_reduction_db, 0.0);
    assert_eq!(tel.k_weighted_energy, 0.0);
    assert!(!tel.limiter_active);
    assert_eq!(tel.sanitized_samples, 0);
}
