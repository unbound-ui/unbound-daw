use super::*;

fn make_sine_wave(frames: usize, freq_ratio: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames);
    let tau = std::f32::consts::TAU;
    for i in 0..frames {
        out.push((tau * freq_ratio * i as f32).sin());
    }
    out
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = PeakCacheConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.base_block_frames = 30;
    assert!(matches!(
        cfg.validate(),
        Err(PeakCacheError::InvalidBlockSize(30))
    ));

    cfg.base_block_frames = 64;
    cfg.decimation_factor = 3;
    assert!(matches!(
        cfg.validate(),
        Err(PeakCacheError::InvalidConfig(_))
    ));

    cfg.decimation_factor = 4;
    cfg.max_mip_levels = 0;
    assert!(matches!(
        cfg.validate(),
        Err(PeakCacheError::InvalidConfig(_))
    ));

    cfg.max_mip_levels = 4;
    cfg.max_cache_bytes = 0;
    assert!(matches!(
        cfg.validate(),
        Err(PeakCacheError::InvalidConfig(_))
    ));
}

#[test]
fn samples_per_block_scales_exponentially() {
    let cfg = PeakCacheConfig {
        base_block_frames: 64,
        decimation_factor: 4,
        max_mip_levels: 5,
        max_cache_bytes: 1024 * 1024,
    };
    assert_eq!(cfg.samples_per_block(0), Ok(64));
    assert_eq!(cfg.samples_per_block(1), Ok(256));
    assert_eq!(cfg.samples_per_block(2), Ok(1024));
    assert_eq!(cfg.samples_per_block(3), Ok(4096));
    assert_eq!(cfg.samples_per_block(4), Ok(16384));
    assert!(matches!(
        cfg.samples_per_block(5),
        Err(PeakCacheError::MipLevelOutOfRange {
            level: 5,
            level_count: 5
        })
    ));
}

#[test]
fn peak_bucket_computes_min_max_rms_and_crest() {
    let samples = [-0.5_f32, 0.5, -1.0, 1.0];
    let bucket = match PeakBucket::from_samples(&samples) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "意外错误：{err}");
            return;
        }
    };
    assert_eq!(bucket.min, -1.0);
    assert_eq!(bucket.max, 1.0);
    assert_eq!(bucket.sample_count, 4);
    assert!((bucket.peak_abs() - 1.0).abs() < 1e-6);
    let expected_rms = (2.5_f64 / 4.0).sqrt() as f32;
    assert!((bucket.rms() - expected_rms).abs() < 1e-6);
    assert!((bucket.crest_factor() - (1.0 / expected_rms)).abs() < 1e-5);
}

#[test]
fn peak_bucket_rejects_non_finite_samples() {
    assert_eq!(
        PeakBucket::from_samples(&[0.0, f32::NAN]),
        Err(PeakCacheError::InvalidSampleValue)
    );
    assert_eq!(
        PeakBucket::from_samples(&[f32::INFINITY]),
        Err(PeakCacheError::InvalidSampleValue)
    );
}

#[test]
fn peak_bucket_merge_matches_flat_samples() {
    let left = [-0.8_f32, 0.2, 0.4];
    let right = [-0.1_f32, 0.9, -0.3];
    let mut combined = Vec::new();
    combined.extend_from_slice(&left);
    combined.extend_from_slice(&right);

    let b_left = PeakBucket::from_samples(&left);
    let b_right = PeakBucket::from_samples(&right);
    let b_flat = PeakBucket::from_samples(&combined);
    let (Ok(bl), Ok(br), Ok(bf)) = (b_left, b_right, b_flat) else {
        assert!(false, "构造测试桶失败");
        return;
    };
    let merged = PeakBucket::merge(&[bl, br]);
    let Ok(bm) = merged else {
        assert!(false, "合并测试桶失败");
        return;
    };

    assert_eq!(bm.min, bf.min);
    assert_eq!(bm.max, bf.max);
    assert_eq!(bm.sample_count, bf.sample_count);
    assert!((bm.rms() - bf.rms()).abs() < 1e-6);
}

#[test]
fn build_pyramid_creates_expected_levels_and_preserves_extrema() {
    let cfg = PeakCacheConfig {
        base_block_frames: 16,
        decimation_factor: 4,
        max_mip_levels: 6,
        max_cache_bytes: 1024 * 1024,
    };
    let mut cache = match PeakPyramidCache::new(cfg, 48_000, 2) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let ch0 = make_sine_wave(1024, 0.03);
    let ch1 = make_sine_wave(1024, 0.07);
    let channels = vec![ch0, ch1];
    let sig = compute_planar_signature(&channels);

    assert!(cache.build_from_planar(&channels, sig).is_ok());
    assert_eq!(cache.total_frames(), 1024);
    assert_eq!(cache.level_count(), 4);
    assert_eq!(cache.dirty_block_count(), 0);
    assert_eq!(cache.revision(), 1);
    assert!(cache.is_within_budget());

    let (Ok(l0), Ok(l1), Ok(l2), Ok(l3)) = (
        cache.level_info(0),
        cache.level_info(1),
        cache.level_info(2),
        cache.level_info(3),
    ) else {
        assert!(false, "读取 MIP 层级失败");
        return;
    };
    assert_eq!(l0.block_count(), 64);
    assert_eq!(l1.block_count(), 16);
    assert_eq!(l2.block_count(), 4);
    assert_eq!(l3.block_count(), 1);

    let top = match l3.bucket(0, 0) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "读取顶层块失败：{err}");
            return;
        }
    };
    assert!(top.max > 0.99);
    assert!(top.min < -0.99);
}

#[test]
fn partial_invalidation_and_rebuild_updates_only_dirty_blocks() {
    let cfg = PeakCacheConfig {
        base_block_frames: 16,
        decimation_factor: 4,
        max_mip_levels: 5,
        max_cache_bytes: 1024 * 1024,
    };
    let mut cache = match PeakPyramidCache::new(cfg, 44_100, 1) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let mut channels = vec![vec![0.1_f32; 256]];
    let sig1 = compute_planar_signature(&channels);
    assert!(cache.build_from_planar(&channels, sig1).is_ok());

    let affected = match cache.invalidate_range(32, 48, InvalidationReason::SourceEdited) {
        Ok(n) => n,
        Err(err) => {
            assert!(false, "失效区间失败：{err}");
            return;
        }
    };
    assert!(affected >= 3);
    assert!(cache.is_block_dirty(BlockIndexKey {
        channel: 0,
        level: 0,
        block: 2
    }));
    assert!(!cache.is_block_dirty(BlockIndexKey {
        channel: 0,
        level: 0,
        block: 0
    }));

    for sample in &mut channels[0][32..48] {
        *sample = 0.95;
    }
    let sig2 = compute_planar_signature(&channels);
    assert_ne!(sig1, sig2);

    let rebuilt = match cache.rebuild_dirty_from_planar(&channels, sig2) {
        Ok(n) => n,
        Err(err) => {
            assert!(false, "增量重建失败：{err}");
            return;
        }
    };
    assert_eq!(rebuilt, affected);
    assert_eq!(cache.dirty_block_count(), 0);
    assert_eq!(cache.source_signature(), sig2);

    let l0 = match cache.level_info(0) {
        Ok(l) => l,
        Err(err) => {
            assert!(false, "读取 L0 失败：{err}");
            return;
        }
    };
    let updated_bucket = match l0.bucket(0, 2) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "读取更新块失败：{err}");
            return;
        }
    };
    let untouched_bucket = match l0.bucket(0, 0) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "读取未修改块失败：{err}");
            return;
        }
    };
    assert!((updated_bucket.max - 0.95).abs() < 1e-6);
    assert!((untouched_bucket.max - 0.1).abs() < 1e-6);
    assert_eq!(cache.invalidation_log().len(), 1);
    assert_eq!(cache.invalidation_log()[0].reason.label(), "源音频被编辑");
}

#[test]
fn query_range_selects_appropriate_mip_level() {
    let cfg = PeakCacheConfig {
        base_block_frames: 16,
        decimation_factor: 4,
        max_mip_levels: 5,
        max_cache_bytes: 1024 * 1024,
    };
    let mut cache = match PeakPyramidCache::new(cfg, 48_000, 1) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let channels = vec![make_sine_wave(4096, 0.02)];
    let sig = compute_planar_signature(&channels);
    assert!(cache.build_from_planar(&channels, sig).is_ok());

    let zoomed_out = match cache.query_range(0, 0, 4096, 16) {
        Ok(q) => q,
        Err(err) => {
            assert!(false, "缩小视图查询失败：{err}");
            return;
        }
    };
    assert_eq!(zoomed_out.level, 2);
    assert_eq!(zoomed_out.columns.len(), 16);

    let zoomed_in = match cache.query_range(0, 0, 256, 32) {
        Ok(q) => q,
        Err(err) => {
            assert!(false, "放大视图查询失败：{err}");
            return;
        }
    };
    assert_eq!(zoomed_in.level, 0);
    assert_eq!(zoomed_in.columns.len(), 32);
}

#[test]
fn invalidate_all_and_telemetry_report_counts() {
    let cfg = PeakCacheConfig {
        base_block_frames: 16,
        decimation_factor: 4,
        max_mip_levels: 4,
        max_cache_bytes: 64 * 1024,
    };
    let mut cache = match PeakPyramidCache::new(cfg, 48_000, 2) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    let channels = vec![vec![0.25_f32; 128], vec![-0.25_f32; 128]];
    let sig = compute_planar_signature(&channels);
    assert!(cache.build_from_planar(&channels, sig).is_ok());

    let affected = cache.invalidate_all(InvalidationReason::SampleRateChanged);
    let tel = cache.telemetry();
    assert_eq!(tel.dirty_blocks, affected);
    assert_eq!(tel.total_blocks, affected);
    assert_eq!(tel.invalidation_events, 1);
    assert!(tel.estimated_bytes > 0);
    assert!(tel.estimated_bytes <= tel.budget_bytes);
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        PeakCacheError::InvalidSampleValue.to_string(),
        PeakCacheError::InvalidChannelCount(0).to_string(),
        PeakCacheError::InvalidSampleRate(0).to_string(),
        PeakCacheError::InvalidBlockSize(7).to_string(),
        PeakCacheError::EmptyBucketSlice.to_string(),
        PeakCacheError::ChannelIndexOutOfRange {
            channel: 2,
            channel_count: 2,
        }
        .to_string(),
    ];
    for msg in errors {
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
