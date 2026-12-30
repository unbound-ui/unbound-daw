use core::f32::consts::TAU;
use unbound_daw_core::peak_pyramid::{PEAK_LOD_LEVELS, PeakContentFingerprint};

use super::*;

#[test]
fn chunked_incremental_matches_offline_reference_within_1e6() {
    let total_frames = 50_000usize;
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    for idx in 0..total_frames {
        let t = idx as f32 / 48_000.0;
        left.push((TAU * 220.0 * t).sin() * 0.8);
        right.push((TAU * 330.0 * t).cos() * 0.6);
    }

    let cfg = PeakBuilderConfig::new(
        PeakContentFingerprint {
            content_hash_fnv1a: 42,
            source_file_bytes: (total_frames * 8) as u64,
            source_mtime_secs: 100,
        },
        48_000,
        2,
        total_frames as u64,
    );

    let offline = build_peak_pyramid_offline(cfg, &left, &right).unwrap();

    for chunk_size in [1usize, 37, 128, 1023, 4096, 17_777] {
        let mut inc = IncrementalPeakBuilder::new(cfg).unwrap();
        let mut offset = 0usize;
        let mut prev_ratio = 0.0_f32;
        while offset < total_frames {
            let end = (offset + chunk_size).min(total_frames);
            let progress = inc
                .push_stereo_chunk(&left[offset..end], &right[offset..end])
                .unwrap();
            assert!(progress.ratio >= prev_ratio);
            prev_ratio = progress.ratio;
            offset = end;
        }
        let built = inc.finish().unwrap();
        assert_eq!(built.total_frames, offline.total_frames);
        for level in 0..PEAK_LOD_LEVELS {
            assert_eq!(
                built.levels[level].buckets.len(),
                offline.levels[level].buckets.len()
            );
            for (a, b) in built.levels[level]
                .buckets
                .iter()
                .zip(offline.levels[level].buckets.iter())
            {
                assert!((a.min_l - b.min_l).abs() <= 1e-6);
                assert!((a.max_l - b.max_l).abs() <= 1e-6);
                assert!((a.rms_l - b.rms_l).abs() <= 1e-6);
                assert!((a.min_r - b.min_r).abs() <= 1e-6);
                assert!((a.max_r - b.max_r).abs() <= 1e-6);
                assert!((a.rms_r - b.rms_r).abs() <= 1e-6);
            }
        }
    }
}

#[test]
fn nan_inf_and_denormal_samples_are_sanitized_cleanly() {
    let mut left = vec![0.5_f32; 256];
    let mut right = vec![-0.25_f32; 256];
    left[3] = f32::NAN;
    left[17] = f32::INFINITY;
    left[63] = f32::NEG_INFINITY;
    left[100] = 1e-38_f32;
    right[5] = f32::NAN;
    right[70] = -1e-40_f32;

    let cfg = PeakBuilderConfig::new(PeakContentFingerprint::default(), 48_000, 2, 256);
    let pyramid = build_peak_pyramid_offline(cfg, &left, &right).unwrap();

    for level in &pyramid.levels {
        assert!(!level.buckets.is_empty());
        for bucket in &level.buckets {
            assert!(bucket.is_valid());
        }
    }
}

#[test]
fn sine_wave_rms_matches_analytical_value() {
    let frames = 48_000usize;
    let amp = 0.8_f32;
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for idx in 0..frames {
        let phase = TAU * 100.0 * (idx as f32 / 48_000.0);
        left.push(phase.sin() * amp);
        right.push(phase.sin() * amp * 0.5);
    }

    let cfg = PeakBuilderConfig::new(PeakContentFingerprint::default(), 48_000, 2, frames as u64);
    let pyramid = build_peak_pyramid_offline(cfg, &left, &right).unwrap();
    let coarse = pyramid.levels[4].buckets[0];
    let expected_l = amp / 2.0_f32.sqrt();
    let expected_r = (amp * 0.5) / 2.0_f32.sqrt();
    assert!((coarse.rms_l - expected_l).abs() < 0.01);
    assert!((coarse.rms_r - expected_r).abs() < 0.01);
}
