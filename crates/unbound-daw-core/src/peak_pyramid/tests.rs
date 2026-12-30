use super::*;

fn synthetic_pyramid(total_frames: u64) -> PeakPyramid {
    let mut levels_vec = Vec::with_capacity(PEAK_LOD_LEVELS);
    for &bucket_frames in &PEAK_LOD_BUCKET_SIZES {
        let count = total_frames.div_ceil(u64::from(bucket_frames)) as usize;
        let mut buckets = Vec::with_capacity(count);
        for idx in 0..count {
            let phase = (idx % 16) as f32 / 16.0;
            let amp = 0.2 + phase * 0.7;
            buckets.push(PeakLodBucket {
                min_l: -amp,
                max_l: amp,
                rms_l: amp * 0.707,
                min_r: -amp * 0.9,
                max_r: amp * 0.9,
                rms_r: amp * 0.636,
            });
        }
        levels_vec.push(PeakLodLevel {
            bucket_frames,
            buckets,
        });
    }
    let levels: [PeakLodLevel; PEAK_LOD_LEVELS] = levels_vec.try_into().unwrap();
    PeakPyramid::new(
        PeakContentFingerprint {
            content_hash_fnv1a: 0x1234_5678_9ABC_DEF0,
            source_file_bytes: total_frames * 8,
            source_mtime_secs: 1_798_600_000,
        },
        48_000,
        2,
        total_frames,
        levels,
    )
    .unwrap()
}

#[test]
fn lod_level_selection_matches_five_tier_thresholds() {
    assert_eq!(select_lod_level(1.0), 0);
    assert_eq!(select_lod_level(64.0), 0);
    assert_eq!(select_lod_level(256.0), 1);
    assert_eq!(select_lod_level(1024.0), 2);
    assert_eq!(select_lod_level(4096.0), 3);
    assert_eq!(select_lod_level(16384.0), 4);
    assert_eq!(select_lod_level(200_000.0), 4);
}

#[test]
fn query_work_is_linearly_bounded_by_viewport_pixels() {
    let total_frames = 60_u64 * 60 * 48_000;
    let pyramid = synthetic_pyramid(total_frames / 16);
    let mut reusable = Vec::with_capacity(1920);
    let initial_cap = reusable.capacity();

    let stats = query_peak_columns_into(&pyramid, 0, pyramid.total_frames, 1920, &mut reusable);
    assert_eq!(stats.columns_written, 1920);
    assert_eq!(reusable.len(), 1920);
    assert_eq!(reusable.capacity(), initial_cap);
    assert!(stats.buckets_visited <= 1920 * 10);
    assert!(reusable.iter().all(PeakLodBucket::is_valid));
}

#[test]
fn udpeak_v1_roundtrip_and_tamper_detection() {
    let pyramid = synthetic_pyramid(48_000 * 10);
    let encoded = encode_udpeak_v1(&pyramid).unwrap();
    let decoded = decode_udpeak_v1(&encoded, DEFAULT_MAX_UDPEAK_BYTES).unwrap();
    assert_eq!(decoded, pyramid);

    let mut tampered = encoded.clone();
    tampered[20] ^= 0x5A;
    assert!(matches!(
        decode_udpeak_v1(&tampered, DEFAULT_MAX_UDPEAK_BYTES),
        Err(PeakPyramidError::ChecksumMismatch { .. })
    ));

    let truncated = &encoded[..encoded.len() - 10];
    assert!(matches!(
        decode_udpeak_v1(truncated, DEFAULT_MAX_UDPEAK_BYTES),
        Err(PeakPyramidError::ChecksumMismatch { .. } | PeakPyramidError::TruncatedPayload)
    ));

    assert!(matches!(
        decode_udpeak_v1(&encoded, 32),
        Err(PeakPyramidError::PayloadTooLarge { .. })
    ));
}
