use assert_no_alloc::assert_no_alloc;

use super::{
    Deterministic128TrackKernel, REPLAY_CERT_CEILING_LINEAR, REPLAY_CERT_DEFAULT_BLOCK,
    REPLAY_CERT_MAX_ABS_DIFF, REPLAY_CERT_STANDARD_BLOCK_SIZES, REPLAY_CERT_TRACKS,
    ReplayCertConfig, ReplayCertError, StreamingGoldenChecksum, compare_stereo_paths,
    compute_stereo_golden_checksum, quantize_sample_for_checksum, run_dual_path_certification,
    run_dual_path_certification_detailed, verify_numeric_hazard_immunity,
};
use crate::numeric_stability::is_subnormal_f32;

#[test]
fn rt_zero_alloc_128_tracks_200_blocks_under_assert_no_alloc() -> Result<(), ReplayCertError> {
    let config = ReplayCertConfig {
        sample_rate_hz: 48_000,
        total_frames: REPLAY_CERT_DEFAULT_BLOCK * 200,
        active_tracks: REPLAY_CERT_TRACKS,
        seed: 0xC3A7_0001,
        enable_automation_sweep: true,
        inject_denormal_stress: false,
    };
    let mut kernel = Deterministic128TrackKernel::new(config)?;
    let mut out_l = [0.0_f32; REPLAY_CERT_DEFAULT_BLOCK];
    let mut out_r = [0.0_f32; REPLAY_CERT_DEFAULT_BLOCK];
    let mut checksum = StreamingGoldenChecksum::new();

    assert_no_alloc(|| {
        for _ in 0..200 {
            kernel.process_block_rt(&mut out_l, &mut out_r);
            checksum.update_stereo_block(&out_l, &out_r);
        }
    });

    assert_eq!(
        kernel.sample_cursor(),
        (REPLAY_CERT_DEFAULT_BLOCK * 200) as u64
    );
    assert_eq!(
        checksum.frames_hashed(),
        (REPLAY_CERT_DEFAULT_BLOCK * 200) as u64
    );
    assert_ne!(checksum.finish(), 0);
    Ok(())
}

#[test]
fn rt_zero_alloc_128_tracks_with_denormal_and_hazard_injection() -> Result<(), ReplayCertError> {
    let config = ReplayCertConfig {
        sample_rate_hz: 48_000,
        total_frames: REPLAY_CERT_DEFAULT_BLOCK * 64,
        active_tracks: REPLAY_CERT_TRACKS,
        seed: 0xC3A7_0002,
        enable_automation_sweep: true,
        inject_denormal_stress: true,
    };
    let mut kernel = Deterministic128TrackKernel::new(config)?;
    let mut out_l = [0.0_f32; REPLAY_CERT_DEFAULT_BLOCK];
    let mut out_r = [0.0_f32; REPLAY_CERT_DEFAULT_BLOCK];
    let mut hazard_l = [0.0_f32; REPLAY_CERT_DEFAULT_BLOCK];
    let mut hazard_r = [0.0_f32; REPLAY_CERT_DEFAULT_BLOCK];
    hazard_l[0] = f32::NAN;
    hazard_r[0] = f32::INFINITY;
    hazard_l[1] = f32::NEG_INFINITY;
    hazard_r[1] = f32::from_bits(1);
    hazard_l[2] = f32::from_bits(0x8000_0001);
    hazard_r[2] = 1.0e12_f32;

    assert_no_alloc(|| {
        for _ in 0..64 {
            kernel.process_block_rt_with_hazards(&mut out_l, &mut out_r, &hazard_l, &hazard_r);
        }
    });

    for &s in out_l.iter().chain(out_r.iter()) {
        assert!(s.is_finite());
        assert!(!is_subnormal_f32(s));
        assert!(s.abs() <= REPLAY_CERT_CEILING_LINEAR);
    }
    Ok(())
}

#[test]
fn dual_path_determinism_all_standard_block_sizes_128_tracks() -> Result<(), ReplayCertError> {
    let config = ReplayCertConfig {
        sample_rate_hz: 48_000,
        total_frames: 4_096,
        active_tracks: REPLAY_CERT_TRACKS,
        seed: 0xC3A7_1280_ABCD_0001,
        enable_automation_sweep: true,
        inject_denormal_stress: false,
    };

    let report = run_dual_path_certification_detailed(config, &REPLAY_CERT_STANDARD_BLOCK_SIZES)?;

    assert!(report.summary.passed_determinism_gate);
    assert!(report.summary.max_abs_diff <= REPLAY_CERT_MAX_ABS_DIFF);
    assert_eq!(report.summary.nan_inf_count, 0);
    assert_eq!(report.summary.denormal_escaped_count, 0);
    assert!(report.summary.peak_abs_output > 0.01);
    assert!(report.summary.peak_abs_output <= REPLAY_CERT_CEILING_LINEAR);
    assert_eq!(
        report.summary.rt_checksum_u64,
        report.summary.offline_checksum_u64
    );
    assert_eq!(
        report.per_block_results.len(),
        REPLAY_CERT_STANDARD_BLOCK_SIZES.len()
    );
    for item in &report.per_block_results {
        assert!(item.passed);
        assert!(item.max_abs_diff <= REPLAY_CERT_MAX_ABS_DIFF);
        assert_eq!(item.rt_checksum_u64, report.summary.offline_checksum_u64);
        assert_eq!(item.nan_inf_count, 0);
        assert_eq!(item.denormal_escaped_count, 0);
    }
    Ok(())
}

#[test]
fn dual_path_determinism_non_power_of_two_and_tail_frames() -> Result<(), ReplayCertError> {
    let config = ReplayCertConfig {
        sample_rate_hz: 44_100,
        total_frames: 2_503,
        active_tracks: REPLAY_CERT_TRACKS,
        seed: 0xDEAD_BEEF_1234_5678,
        enable_automation_sweep: true,
        inject_denormal_stress: true,
    };

    let result = run_dual_path_certification(config, &[17, 32, 63, 64, 128, 256, 512, 777])?;
    assert!(result.passed_determinism_gate);
    assert!(result.max_abs_diff <= REPLAY_CERT_MAX_ABS_DIFF);
    assert_eq!(result.rt_checksum_u64, result.offline_checksum_u64);
    assert_eq!(result.nan_inf_count, 0);
    assert_eq!(result.denormal_escaped_count, 0);
    assert!(result.peak_abs_output <= REPLAY_CERT_CEILING_LINEAR);
    Ok(())
}

#[test]
fn dual_path_determinism_96khz_and_static_automation_mode() -> Result<(), ReplayCertError> {
    let config = ReplayCertConfig {
        sample_rate_hz: 96_000,
        total_frames: 2_048,
        active_tracks: 64,
        seed: 0x0009_6000_0000_0042,
        enable_automation_sweep: false,
        inject_denormal_stress: false,
    };

    let result = run_dual_path_certification(config, &REPLAY_CERT_STANDARD_BLOCK_SIZES)?;
    assert!(result.passed_determinism_gate);
    assert!(result.max_abs_diff <= REPLAY_CERT_MAX_ABS_DIFF);
    assert_eq!(result.rt_checksum_u64, result.offline_checksum_u64);
    assert!(result.peak_abs_output > 0.01);
    assert!(result.peak_abs_output <= REPLAY_CERT_CEILING_LINEAR);
    Ok(())
}

#[test]
fn repeated_runs_with_same_seed_produce_identical_golden_checksum() -> Result<(), ReplayCertError> {
    let config = ReplayCertConfig {
        sample_rate_hz: 48_000,
        total_frames: 1_024,
        active_tracks: REPLAY_CERT_TRACKS,
        seed: 0x1122_3344_5566_7788,
        enable_automation_sweep: true,
        inject_denormal_stress: true,
    };

    let run_a = run_dual_path_certification(config, &[32, 128, 512])?;
    let run_b = run_dual_path_certification(config, &[64, 256])?;

    assert_eq!(run_a.offline_checksum_u64, run_b.offline_checksum_u64);
    assert_eq!(run_a.rt_checksum_u64, run_b.rt_checksum_u64);

    let mut diff_seed = config;
    diff_seed.seed = 0x8877_6655_4433_2211;
    let run_c = run_dual_path_certification(diff_seed, &[128])?;
    assert_ne!(run_a.offline_checksum_u64, run_c.offline_checksum_u64);
    Ok(())
}

#[test]
fn kernel_reset_restores_exact_bit_identical_output() -> Result<(), ReplayCertError> {
    let config = ReplayCertConfig {
        sample_rate_hz: 48_000,
        total_frames: 1_024,
        active_tracks: REPLAY_CERT_TRACKS,
        seed: 0xAA55_AA55_1234_9876,
        enable_automation_sweep: true,
        inject_denormal_stress: true,
    };
    let mut kernel = Deterministic128TrackKernel::new(config)?;
    let mut first_l = vec![0.0_f32; 1_024];
    let mut first_r = vec![0.0_f32; 1_024];
    kernel.process_block_rt(&mut first_l, &mut first_r);

    kernel.reset();
    assert_eq!(kernel.sample_cursor(), 0);

    let mut second_l = vec![0.0_f32; 1_024];
    let mut second_r = vec![0.0_f32; 1_024];
    for chunk in 0..8 {
        let start = chunk * 128;
        let end = start + 128;
        kernel.process_block_rt(&mut second_l[start..end], &mut second_r[start..end]);
    }

    assert_eq!(first_l, second_l);
    assert_eq!(first_r, second_r);
    Ok(())
}

#[test]
fn numeric_hazard_immunity_nan_inf_denormal_and_recovery() -> Result<(), ReplayCertError> {
    let config = ReplayCertConfig {
        sample_rate_hz: 48_000,
        total_frames: 1_024,
        active_tracks: REPLAY_CERT_TRACKS,
        seed: 0xFEED_FACE_CAFE_0001,
        enable_automation_sweep: true,
        inject_denormal_stress: true,
    };

    let report = verify_numeric_hazard_immunity(config)?;
    assert!(report.injected_nan_count > 0);
    assert!(report.injected_inf_count > 0);
    assert!(report.injected_denormal_count > 0);
    assert_eq!(report.escaped_nan_inf_count, 0);
    assert_eq!(report.escaped_denormal_count, 0);
    assert!(report.peak_abs_output <= REPLAY_CERT_CEILING_LINEAR);
    assert!(report.recovered_clean_signal);
    assert!(report.passed_immunity_gate);
    Ok(())
}

#[test]
fn denormal_stress_128_tracks_zero_escaped_subnormals() -> Result<(), ReplayCertError> {
    let config = ReplayCertConfig {
        sample_rate_hz: 48_000,
        total_frames: 3_072,
        active_tracks: REPLAY_CERT_TRACKS,
        seed: 0x0000_DEAD_C0DE_0099,
        enable_automation_sweep: true,
        inject_denormal_stress: true,
    };

    let result = run_dual_path_certification(config, &REPLAY_CERT_STANDARD_BLOCK_SIZES)?;
    assert!(result.passed_determinism_gate);
    assert_eq!(result.nan_inf_count, 0);
    assert_eq!(result.denormal_escaped_count, 0);
    assert!(result.peak_abs_output <= REPLAY_CERT_CEILING_LINEAR);
    Ok(())
}

#[test]
fn streaming_checksum_matches_batch_checksum_across_arbitrary_splits() {
    let left: Vec<f32> = (0..512).map(|i| ((i as f32) * 0.037).sin() * 0.7).collect();
    let right: Vec<f32> = (0..512).map(|i| ((i as f32) * 0.053).cos() * 0.7).collect();

    let batch = compute_stereo_golden_checksum(&left, &right);
    let mut streaming = StreamingGoldenChecksum::new();
    let splits = [31_usize, 64, 17, 128, 256, 16];
    let mut offset = 0;
    for split in splits {
        streaming.update_stereo_block(
            &left[offset..offset + split],
            &right[offset..offset + split],
        );
        offset += split;
    }

    assert_eq!(offset, 512);
    assert_eq!(batch, streaming.finish());
}

#[test]
fn quantized_checksum_absorbs_sub_ulp_jitter_within_grid() {
    let q1 = quantize_sample_for_checksum(0.25);
    let q2 = quantize_sample_for_checksum(0.250_000_4);
    assert_eq!(q1, q2);

    let q_nan = quantize_sample_for_checksum(f32::NAN);
    let q_zero = quantize_sample_for_checksum(0.0);
    assert_eq!(q_nan, q_zero);
}

#[test]
fn config_and_verifier_validation_rejects_invalid_inputs() {
    let bad_sr = ReplayCertConfig {
        sample_rate_hz: 0,
        ..ReplayCertConfig::default()
    };
    assert_eq!(
        Deterministic128TrackKernel::new(bad_sr).err(),
        Some(ReplayCertError::InvalidSampleRate(0))
    );

    let bad_tracks_zero = ReplayCertConfig {
        active_tracks: 0,
        ..ReplayCertConfig::default()
    };
    assert_eq!(
        Deterministic128TrackKernel::new(bad_tracks_zero).err(),
        Some(ReplayCertError::InvalidActiveTracks {
            requested: 0,
            max: REPLAY_CERT_TRACKS,
        })
    );

    let bad_tracks_over = ReplayCertConfig {
        active_tracks: REPLAY_CERT_TRACKS + 1,
        ..ReplayCertConfig::default()
    };
    assert_eq!(
        Deterministic128TrackKernel::new(bad_tracks_over).err(),
        Some(ReplayCertError::InvalidActiveTracks {
            requested: REPLAY_CERT_TRACKS + 1,
            max: REPLAY_CERT_TRACKS,
        })
    );

    let bad_frames = ReplayCertConfig {
        total_frames: 0,
        ..ReplayCertConfig::default()
    };
    assert_eq!(
        run_dual_path_certification(bad_frames, &[128]).err(),
        Some(ReplayCertError::InvalidTotalFrames(0))
    );

    let valid = ReplayCertConfig::default();
    assert_eq!(
        run_dual_path_certification(valid, &[]).err(),
        Some(ReplayCertError::EmptyBlockSizes)
    );
    assert_eq!(
        run_dual_path_certification(valid, &[64, 0, 128]).err(),
        Some(ReplayCertError::InvalidBlockSize(0))
    );
    assert_eq!(
        compare_stereo_paths(&[0.0; 4], &[0.0; 3], &[0.0; 4], &[0.0; 4]).err(),
        Some(ReplayCertError::BufferLengthMismatch { left: 4, right: 3 })
    );
}

#[test]
fn extreme_amplitude_spike_does_not_latch_master_limiter() -> Result<(), ReplayCertError> {
    let config = ReplayCertConfig {
        sample_rate_hz: 48_000,
        total_frames: 256,
        active_tracks: REPLAY_CERT_TRACKS,
        seed: 0x511E_0001,
        enable_automation_sweep: true,
        inject_denormal_stress: false,
    };
    let mut kernel = Deterministic128TrackKernel::new(config)?;
    let mut out_l = [0.0_f32; 128];
    let mut out_r = [0.0_f32; 128];
    let mut spike_l = [0.0_f32; 128];
    let mut spike_r = [0.0_f32; 128];
    spike_l[0] = 1.0e30_f32;
    spike_r[0] = -1.0e30_f32;

    kernel.process_block_rt_with_hazards(&mut out_l, &mut out_r, &spike_l, &spike_r);
    for &s in out_l.iter().chain(out_r.iter()) {
        assert!(s.is_finite());
        assert!(s.abs() <= REPLAY_CERT_CEILING_LINEAR);
    }

    kernel.process_block_rt(&mut out_l, &mut out_r);
    let peak = out_l
        .iter()
        .chain(out_r.iter())
        .fold(0.0_f32, |acc, &v| acc.max(v.abs()));
    assert!(peak > 0.01);
    assert!(peak <= REPLAY_CERT_CEILING_LINEAR);
    Ok(())
}

#[test]
fn per_block_size_rt_zero_alloc_for_32_64_128_256_512() -> Result<(), ReplayCertError> {
    let config = ReplayCertConfig {
        sample_rate_hz: 48_000,
        total_frames: 1_024,
        active_tracks: REPLAY_CERT_TRACKS,
        seed: 0xB10C_0512,
        enable_automation_sweep: true,
        inject_denormal_stress: true,
    };
    let mut kernel = Deterministic128TrackKernel::new(config)?;
    let mut buf_l = [0.0_f32; 512];
    let mut buf_r = [0.0_f32; 512];

    for &block_size in &REPLAY_CERT_STANDARD_BLOCK_SIZES {
        kernel.reset();
        assert_no_alloc(|| {
            let mut processed = 0_usize;
            while processed < 1_024 {
                let len = block_size.min(1_024 - processed);
                kernel.process_block_rt(&mut buf_l[..len], &mut buf_r[..len]);
                processed += len;
            }
        });
        assert_eq!(kernel.sample_cursor(), 1_024);
    }
    Ok(())
}

#[test]
fn compare_stereo_paths_detects_drift_above_threshold() -> Result<(), ReplayCertError> {
    let offline_l = [0.25_f32; 64];
    let offline_r = [-0.25_f32; 64];
    let mut rt_l = offline_l;
    let rt_r = offline_r;
    rt_l[17] += 2.5e-6_f32;

    let (max_diff, rms_db) = compare_stereo_paths(&rt_l, &rt_r, &offline_l, &offline_r)?;
    assert!(max_diff > REPLAY_CERT_MAX_ABS_DIFF);
    assert!(rms_db.is_finite());
    assert!(rms_db > -200.0);
    Ok(())
}
