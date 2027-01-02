use super::{
    MipmapFactor, PeakBucket, PeakCacheError, PeakCacheManager, PeakPyramid, PyramidConfig,
    ViewportQuery, decode_header, decode_pyramid, encode_pyramid,
};

fn build_ramp_samples(len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let phase = ((i % 16) as f32) / 8.0 - 1.0;
            phase * 0.75
        })
        .collect()
}

fn default_config(factor: MipmapFactor, channel_count: usize) -> PyramidConfig {
    PyramidConfig {
        base_block_samples: 4,
        factor,
        max_levels: 4,
        channel_count,
    }
}

#[test]
fn build_pyramid_factor_two_reduction_matches_ground_truth() -> Result<(), PeakCacheError> {
    let samples = vec![
        -0.5, 0.25, -0.1, 0.75, 0.1, -0.9, 0.4, 0.2, 0.0, 0.0, 0.0, 0.0, -0.25, 0.5, -0.75, 1.0,
    ];
    let pyramid = PeakPyramid::build(
        "clip-factor-2".to_string(),
        48_000,
        default_config(MipmapFactor::Two, 1),
        vec![samples.clone()],
    )?;
    assert_eq!(pyramid.level_count(), 4);
    let levels = pyramid.levels_for_channel(0)?;
    assert_eq!(levels[0].samples_per_bucket, 4);
    assert_eq!(levels[0].buckets.len(), 4);
    assert_eq!(levels[1].samples_per_bucket, 8);
    assert_eq!(levels[1].buckets.len(), 2);
    assert_eq!(levels[2].samples_per_bucket, 16);
    assert_eq!(levels[2].buckets.len(), 1);

    let full_bucket = PeakBucket::from_samples(&samples, 0, 0)?;
    let root = levels[2].buckets[0];
    assert!((root.min - full_bucket.min).abs() < 1e-6);
    assert!((root.max - full_bucket.max).abs() < 1e-6);
    assert!((root.rms_sq - full_bucket.rms_sq).abs() < 1e-9);
    assert!((root.rms() - full_bucket.rms()).abs() < 1e-9);
    assert_eq!(root.sample_count, 16);
    Ok(())
}

#[test]
fn build_pyramid_factor_four_reduction_handles_partial_tail() -> Result<(), PeakCacheError> {
    let samples = build_ramp_samples(50);
    let pyramid = PeakPyramid::build(
        "clip-factor-4".to_string(),
        44_100,
        default_config(MipmapFactor::Four, 1),
        vec![samples.clone()],
    )?;
    let levels = pyramid.levels_for_channel(0)?;
    assert_eq!(levels[0].samples_per_bucket, 4);
    assert_eq!(levels[0].buckets.len(), 13);
    assert_eq!(levels[1].samples_per_bucket, 16);
    assert_eq!(levels[1].buckets.len(), 4);
    assert_eq!(levels[2].samples_per_bucket, 64);
    assert_eq!(levels[2].buckets.len(), 1);

    let full = PeakBucket::from_samples(&samples, 0, 0)?;
    let top = levels[2].buckets[0];
    assert!((top.min - full.min).abs() < 1e-6);
    assert!((top.max - full.max).abs() < 1e-6);
    assert!((top.rms_sq - full.rms_sq).abs() < 1e-9);
    assert_eq!(top.sample_count, 50);
    Ok(())
}

#[test]
fn viewport_level_selection_and_column_query() -> Result<(), PeakCacheError> {
    let samples = build_ramp_samples(128);
    let pyramid = PeakPyramid::build(
        "clip-viewport".to_string(),
        48_000,
        default_config(MipmapFactor::Two, 1),
        vec![samples],
    )?;
    assert_eq!(pyramid.select_level_for_spp(1.5)?, 0);
    assert_eq!(pyramid.select_level_for_spp(4.0)?, 0);
    assert_eq!(pyramid.select_level_for_spp(8.0)?, 1);
    assert_eq!(pyramid.select_level_for_spp(20.0)?, 2);
    assert_eq!(pyramid.select_level_for_spp(128.0)?, 3);

    let res = pyramid.query_viewport(&ViewportQuery {
        channel: 0,
        start_frame: 16,
        samples_per_pixel: 8.0,
        pixel_width: 6,
    })?;
    assert_eq!(res.selected_level, 1);
    assert_eq!(res.samples_per_bucket, 8);
    assert_eq!(res.columns.len(), 6);
    assert_eq!(res.coverage_frames, 48);
    for col in &res.columns {
        assert!(col.bucket.sample_count > 0);
        assert!(col.bucket.min <= col.bucket.max);
    }

    let invalid = pyramid.select_level_for_spp(f64::NAN);
    assert!(matches!(
        invalid,
        Err(PeakCacheError::InvalidSamplesPerPixel { .. })
    ));
    Ok(())
}

#[test]
fn streaming_tail_append_updates_incrementally() -> Result<(), PeakCacheError> {
    let initial = build_ramp_samples(10);
    let tail = vec![0.9, -0.95, 0.2, 0.3, -0.4, 0.6];
    let mut combined = initial.clone();
    combined.extend_from_slice(&tail);

    let mut pyramid = PeakPyramid::build(
        "clip-stream".to_string(),
        48_000,
        default_config(MipmapFactor::Two, 1),
        vec![initial],
    )?;
    let stats = pyramid.append_samples(0, &tail)?;
    assert_eq!(stats.appended_frames, 6);
    assert_eq!(stats.new_total_frames, 16);
    assert_eq!(stats.updated_base_blocks, 2);
    assert!(stats.updated_upper_buckets >= 2);

    let rebuilt = PeakPyramid::build(
        "clip-stream".to_string(),
        48_000,
        default_config(MipmapFactor::Two, 1),
        vec![combined],
    )?;
    let inc_root = pyramid.levels_for_channel(0)?[2].buckets[0];
    let full_root = rebuilt.levels_for_channel(0)?[2].buckets[0];
    assert!((inc_root.min - full_root.min).abs() < 1e-6);
    assert!((inc_root.max - full_root.max).abs() < 1e-6);
    assert!((inc_root.rms_sq - full_root.rms_sq).abs() < 1e-9);
    assert_eq!(inc_root.sample_count, full_root.sample_count);
    Ok(())
}

#[test]
fn local_edit_dirty_tracking_and_partial_rebuild() -> Result<(), PeakCacheError> {
    let samples = build_ramp_samples(32);
    let mut pyramid = PeakPyramid::build(
        "clip-edit".to_string(),
        48_000,
        default_config(MipmapFactor::Two, 2),
        vec![samples.clone(), samples],
    )?;
    let dirty_blocks = pyramid.edit_sample_range(0, 9, &[0.99, -0.98, 0.5])?;
    assert_eq!(dirty_blocks, 1);
    assert_eq!(pyramid.dirty_block_count(0)?, 1);
    assert_eq!(pyramid.dirty_block_count(1)?, 0);

    let rebuild_stats = pyramid.rebuild_dirty_buckets();
    assert_eq!(rebuild_stats.dirty_channels, 1);
    assert_eq!(rebuild_stats.rebuilt_base_blocks, 1);
    assert!(rebuild_stats.rebuilt_upper_buckets >= 2);
    assert_eq!(pyramid.dirty_block_count(0)?, 0);

    let ch0_root = pyramid.levels_for_channel(0)?[3].buckets[0];
    assert!((ch0_root.max - 0.99).abs() < 1e-6);
    assert!((ch0_root.min + 0.98).abs() < 1e-6);

    let oob = pyramid.mark_dirty_range(0, 20, 40);
    assert!(matches!(oob, Err(PeakCacheError::EditOutOfRange { .. })));
    Ok(())
}

#[test]
fn serialization_round_trip_and_header_validation() -> Result<(), PeakCacheError> {
    let ch0 = build_ramp_samples(32);
    let ch1 = vec![0.1; 32];
    let pyramid = PeakPyramid::build(
        "clip-codec".to_string(),
        96_000,
        default_config(MipmapFactor::Four, 2),
        vec![ch0, ch1],
    )?;
    let encoded = encode_pyramid(&pyramid)?;
    let header = decode_header(&encoded)?;
    assert_eq!(header.version, 1);
    assert_eq!(header.sample_rate, 96_000);
    assert_eq!(header.channel_count, 2);
    assert_eq!(header.factor, 4);
    assert_eq!(header.total_frames, 32);

    let decoded = decode_pyramid(&encoded)?;
    assert_eq!(decoded.clip_id(), "clip-codec");
    assert_eq!(decoded.total_frames(), 32);
    assert_eq!(decoded.level_count(), pyramid.level_count());
    assert_eq!(
        decoded.levels_for_channel(0)?,
        pyramid.levels_for_channel(0)?
    );
    assert_eq!(
        decoded.levels_for_channel(1)?,
        pyramid.levels_for_channel(1)?
    );

    let mut bad_magic = encoded.clone();
    bad_magic[0] ^= 0xff;
    assert!(matches!(
        decode_pyramid(&bad_magic),
        Err(PeakCacheError::InvalidMagic)
    ));

    let mut bad_version = encoded.clone();
    bad_version[8] = 9;
    assert!(matches!(
        decode_pyramid(&bad_version),
        Err(PeakCacheError::UnsupportedVersion { .. })
    ));

    let mut bad_checksum = encoded;
    let last = bad_checksum.len() - 1;
    bad_checksum[last] ^= 0x01;
    assert!(matches!(
        decode_pyramid(&bad_checksum),
        Err(PeakCacheError::ChecksumMismatch { .. })
    ));
    Ok(())
}

#[test]
fn lru_cache_eviction_respects_budget_and_pins() -> Result<(), PeakCacheError> {
    let p1 = PeakPyramid::build(
        "c1".to_string(),
        48_000,
        default_config(MipmapFactor::Two, 1),
        vec![build_ramp_samples(32)],
    )?;
    let p2 = PeakPyramid::build(
        "c2".to_string(),
        48_000,
        default_config(MipmapFactor::Two, 1),
        vec![build_ramp_samples(32)],
    )?;
    let p3 = PeakPyramid::build(
        "c3".to_string(),
        48_000,
        default_config(MipmapFactor::Two, 1),
        vec![build_ramp_samples(32)],
    )?;
    let single_size = p1.estimated_bytes();
    let mut cache = PeakCacheManager::new(single_size * 2 + 16)?;

    assert!(cache.insert(p1)?.is_empty());
    assert!(cache.insert(p2)?.is_empty());
    assert!(cache.pin("c1"));
    assert!(cache.get("c1").is_some());

    let evicted = cache.insert(p3)?;
    assert_eq!(evicted, vec!["c2".to_string()]);
    assert!(cache.get("c2").is_none());
    assert!(cache.get("c1").is_some());
    assert!(cache.get("c3").is_some());

    assert!(cache.unpin("c1"));
    assert!(cache.remove("c1").is_some());
    let stats = cache.stats();
    assert_eq!(stats.entry_count, 1);
    assert_eq!(stats.evicted_count, 1);
    assert!(stats.hit_count >= 3);
    assert_eq!(stats.miss_count, 1);
    Ok(())
}

#[test]
fn config_and_sample_validation_errors_are_chinese() {
    let err = PeakPyramid::build(
        "bad".to_string(),
        48_000,
        PyramidConfig {
            base_block_samples: 3,
            factor: MipmapFactor::Two,
            max_levels: 4,
            channel_count: 1,
        },
        vec![vec![0.0; 4]],
    );
    assert!(err.is_err());
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("基础峰值块大小非法"));
    }

    let nan_err = PeakPyramid::build(
        "nan".to_string(),
        48_000,
        default_config(MipmapFactor::Two, 1),
        vec![vec![0.1, f32::NAN, 0.2, 0.3]],
    );
    assert!(nan_err.is_err());
    if let Err(e) = nan_err {
        let msg = e.to_string();
        assert!(msg.contains("非有限采样值"));
    }
}
