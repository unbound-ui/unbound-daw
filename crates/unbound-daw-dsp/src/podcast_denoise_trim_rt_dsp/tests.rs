use assert_no_alloc::assert_no_alloc;
use core::f32::consts::PI;

use super::{
    PODCAST_RT_DEFAULT_CEILING_DBTP, PODCAST_RT_DENORMAL_FLOOR, PODCAST_RT_MAX_BANDS,
    PodcastDenoiseTrimProcessor, RtDenoiseBandParam, RtTrackRuntimeParam, RtTrimEnvelopeParam,
    db_to_linear_safe, linear_to_db_safe, sanitize_podcast_sample,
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
    for &s in buf {
        sum += (s as f64) * (s as f64);
    }
    (sum / (buf.len() as f64)).sqrt() as f32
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
        if !tel.output_peak_linear.is_finite() || !tel.k_weighted_energy.is_finite() {
            all_finite = false;
        }
        for &s in &buffer {
            if !s.is_finite() {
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
        0.2,
        f32::INFINITY,
        f32::NEG_INFINITY,
        1.0e-30,
        -1.0e-25,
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

    let tel = proc.process_block_in_place(&mut buffer, param);
    assert_eq!(tel.sanitized_samples, 5);
    for &s in &buffer {
        assert!(s.is_finite());
        assert!(s == 0.0 || s.abs() >= PODCAST_RT_DENORMAL_FLOOR);
    }
}

#[test]
fn sanitize_helper_flags_bad_values_accurately() {
    assert_eq!(sanitize_podcast_sample(f32::NAN), (0.0, true));
    assert_eq!(sanitize_podcast_sample(f32::INFINITY), (0.0, true));
    assert_eq!(sanitize_podcast_sample(f32::NEG_INFINITY), (0.0, true));
    assert_eq!(sanitize_podcast_sample(1.0e-30), (0.0, true));
    assert_eq!(sanitize_podcast_sample(-1.0e-24), (0.0, true));
    assert_eq!(sanitize_podcast_sample(0.0), (0.0, false));
    assert_eq!(sanitize_podcast_sample(0.25), (0.25, false));
}

#[test]
fn trim_seam_crossfade_keeps_adjacent_jump_below_threshold() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut warmup = [0.5_f32; 128];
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
    let _ = proc.process_block_in_place(&mut warmup, param_open);

    let mut seam_down = [0.5_f32; 128];
    let param_trim = RtTrackRuntimeParam {
        trim_env: RtTrimEnvelopeParam {
            active: true,
            target_gain_linear: 0.1,
            crossfade_samples: 64,
        },
        ..param_open
    };
    let _ = proc.process_block_in_place(&mut seam_down, param_trim);

    for pair in seam_down.windows(2) {
        let jump = (pair[1] - pair[0]).abs();
        assert!(jump <= 0.05);
    }

    let mut seam_up = [0.5_f32; 128];
    let _ = proc.process_block_in_place(&mut seam_up, param_open);
    for pair in seam_up.windows(2) {
        let jump = (pair[1] - pair[0]).abs();
        assert!(jump <= 0.05);
    }
}

#[test]
fn true_peak_limiter_caps_high_amplitude_burst() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [0.0_f32; 512];
    for (idx, sample) in buffer.iter_mut().enumerate() {
        *sample = if idx % 17 == 0 { 5.0 } else { -3.5 };
    }
    let ceiling_dbtp = -1.0;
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
    for &s in &buffer {
        assert!(s.abs() <= ceil_linear + 1.0e-4);
    }
}

#[test]
fn silence_input_outputs_near_zero_rms() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [0.0_f32; 512];
    let param = default_param();

    let tel = proc.process_block_in_place(&mut buffer, param);
    assert!(rms(&buffer) <= 1.0e-7);
    assert!(tel.k_weighted_energy <= 1.0e-12);
    assert_eq!(tel.sanitized_samples, 0);
}

#[test]
fn denoise_attenuates_low_level_noise_floor() {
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
    let tel = wet_proc.process_block_in_place(&mut wet_buf, wet_param);

    assert!(tel.applied_reduction_db > 0.0);
    assert!(rms(&wet_buf) < rms(&dry_buf));
}

#[test]
fn denoise_preserves_loud_speech_signal() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [0.0_f32; 1024];
    fill_sine(&mut buffer, 440.0, 0.35, 48_000.0, 0);
    let input_rms = rms(&buffer);

    let tel = proc.process_block_in_place(&mut buffer, default_param());
    let output_rms = rms(&buffer);
    assert!(tel.output_peak_linear > 0.2);
    assert!(output_rms > input_rms * 0.5);
}

#[test]
fn db_and_linear_safe_conversions_handle_edges() {
    let linear = db_to_linear_safe(-6.0);
    assert!((linear - 0.501_187_2).abs() < 1.0e-3);
    assert!((linear_to_db_safe(linear) + 6.0).abs() < 0.05);
    assert_eq!(db_to_linear_safe(f32::NAN), 0.0);
    assert_eq!(db_to_linear_safe(f32::NEG_INFINITY), 0.0);
    assert_eq!(linear_to_db_safe(0.0), -120.0);
    assert_eq!(linear_to_db_safe(f32::NAN), -120.0);
}

#[test]
fn k_weighted_energy_emphasizes_speech_presence_band() {
    let mut low_proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut high_proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut low_buf = [0.0_f32; 1024];
    let mut high_buf = [0.0_f32; 1024];
    fill_sine(&mut low_buf, 60.0, 0.2, 48_000.0, 0);
    fill_sine(&mut high_buf, 3_000.0, 0.2, 48_000.0, 0);

    let param = RtTrackRuntimeParam {
        denoise_enabled: false,
        denoise_strength: 0.0,
        ..default_param()
    };

    let low_tel = low_proc.process_block_in_place(&mut low_buf, param);
    let high_tel = high_proc.process_block_in_place(&mut high_buf, param);

    assert!(low_tel.k_weighted_energy > 0.0);
    assert!(high_tel.k_weighted_energy > low_tel.k_weighted_energy);
}

#[test]
fn loudness_gain_boosts_quiet_signal() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut buffer = [0.0_f32; 2048];
    fill_sine(&mut buffer, 500.0, 0.05, 48_000.0, 0);
    let input_rms = rms(&buffer);

    let param = RtTrackRuntimeParam {
        denoise_enabled: false,
        denoise_strength: 0.0,
        loudness_gain_db: 6.0,
        true_peak_ceiling_dbtp: -1.0,
        ..default_param()
    };
    let _ = proc.process_block_in_place(&mut buffer, param);
    let output_rms = rms(&buffer);

    assert!(output_rms > input_rms * 1.6);
}

#[test]
fn reset_clears_filter_and_envelope_state() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut loud = [0.0_f32; 512];
    fill_sine(&mut loud, 600.0, 0.8, 48_000.0, 0);
    let _ = proc.process_block_in_place(&mut loud, default_param());

    proc.reset();

    let mut silence = [0.0_f32; 256];
    let tel = proc.process_block_in_place(&mut silence, default_param());
    assert!(rms(&silence) <= 1.0e-7);
    assert_eq!(tel.input_peak_linear, 0.0);
    assert_eq!(tel.output_peak_linear, 0.0);
    assert_eq!(tel.sanitized_samples, 0);
}

#[test]
fn handles_invalid_runtime_parameters_without_nan() {
    let mut proc = PodcastDenoiseTrimProcessor::new(f32::NAN);
    let mut buffer = [0.25_f32; 128];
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

    let tel = proc.process_block_in_place(&mut buffer, bad_param);
    assert!(tel.output_peak_linear.is_finite());
    assert!(tel.k_weighted_energy.is_finite());
    for &s in &buffer {
        assert!(s.is_finite());
    }
}

#[test]
fn set_bands_changes_noise_reduction_depth() {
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
}

#[test]
fn empty_buffer_returns_zeroed_telemetry() {
    let mut proc = PodcastDenoiseTrimProcessor::new(48_000.0);
    let mut empty: [f32; 0] = [];
    let tel = proc.process_block_in_place(&mut empty, default_param());
    assert_eq!(tel.input_peak_linear, 0.0);
    assert_eq!(tel.output_peak_linear, 0.0);
    assert_eq!(tel.applied_reduction_db, 0.0);
    assert_eq!(tel.k_weighted_energy, 0.0);
    assert!(!tel.limiter_active);
    assert_eq!(tel.sanitized_samples, 0);
}
