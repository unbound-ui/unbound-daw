use super::*;

fn sample_buckets(count: usize) -> Vec<WaveformPeakBucket> {
    let mut out = Vec::with_capacity(count);
    for idx in 0..count {
        let amp = ((idx % 10) as f32 + 1.0) * 0.05;
        let bucket = match WaveformPeakBucket::new(-amp, amp, amp * 0.7) {
            Ok(b) => b,
            Err(_) => WaveformPeakBucket::silence(),
        };
        out.push(bucket);
    }
    out
}

#[test]
fn test_pyramid_config_and_mip_level_selection() {
    let cfg = WaveformPyramidConfig::default();
    assert_eq!(cfg.validate(), Ok(()));
    assert_eq!(cfg.samples_per_bucket(0), Ok(64));
    assert_eq!(cfg.samples_per_bucket(1), Ok(128));
    assert_eq!(cfg.samples_per_bucket(4), Ok(1024));
    assert_eq!(cfg.samples_per_tile(0), Ok(16_384));
    assert_eq!(cfg.tile_byte_size(2), Ok(8_192));

    assert_eq!(cfg.select_mip_level(10.0, 0.0), Ok(0));
    assert_eq!(cfg.select_mip_level(64.0, 0.0), Ok(0));
    assert_eq!(cfg.select_mip_level(127.9, 0.0), Ok(0));
    assert_eq!(cfg.select_mip_level(128.0, 0.0), Ok(1));
    assert_eq!(cfg.select_mip_level(256.0, 0.0), Ok(2));
    assert_eq!(cfg.select_mip_level(1_000_000.0, 0.0), Ok(12));

    assert_eq!(cfg.select_mip_level(128.0, 1.0), Ok(2));
    assert_eq!(cfg.select_mip_level(128.0, -1.0), Ok(0));

    assert!(matches!(
        cfg.samples_per_bucket(13),
        Err(WaveformMipCacheError::InvalidMipLevel {
            level: 13,
            max_level: 12
        })
    ));
}

#[test]
fn test_mip_selection_hysteresis_prevents_boundary_thrashing() {
    let cfg = WaveformPyramidConfig::default();
    let lvl = cfg.select_mip_level_with_hysteresis(120.0, 0.0, Some(1), 1.25);
    assert_eq!(lvl, Ok(1));

    let lvl_finer = cfg.select_mip_level_with_hysteresis(90.0, 0.0, Some(1), 1.25);
    assert_eq!(lvl_finer, Ok(0));

    let lvl_coarser = cfg.select_mip_level_with_hysteresis(330.0, 0.0, Some(1), 1.25);
    assert_eq!(lvl_coarser, Ok(2));

    assert!(matches!(
        cfg.select_mip_level_with_hysteresis(128.0, 0.0, None, 0.9),
        Err(WaveformMipCacheError::InvalidViewport { .. })
    ));
}

#[test]
fn test_peak_bucket_validation_and_pyramid_downsampling() {
    let b0 = match WaveformPeakBucket::new(-0.4, 0.6, 0.3) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "创建有效峰谷桶失败：{}", err);
            return;
        }
    };
    let b1 = match WaveformPeakBucket::new(-0.8, 0.2, 0.5) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "创建有效峰谷桶失败：{}", err);
            return;
        }
    };
    let b2 = WaveformPeakBucket::silence();

    let cfg = WaveformPyramidConfig::default();
    let reduced = match cfg.downsample_buckets(&[b0, b1, b2]) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "降采样失败：{}", err);
            return;
        }
    };
    assert_eq!(reduced.len(), 2);
    assert!((reduced[0].min_sample - (-0.8)).abs() < 1e-6);
    assert!((reduced[0].max_sample - 0.6).abs() < 1e-6);
    let target_rms = ((0.3_f64 * 0.3 + 0.5 * 0.5) * 0.5).sqrt() as f32;
    assert!((reduced[0].rms - target_rms).abs() < 1e-5);
    assert_eq!(reduced[1], WaveformPeakBucket::silence());

    assert!(matches!(
        WaveformPeakBucket::new(0.5, -0.5, 0.1),
        Err(WaveformMipCacheError::InvalidTilePayload { .. })
    ));
    assert!(matches!(
        WaveformPeakBucket::new(-0.5, 0.5, -0.1),
        Err(WaveformMipCacheError::InvalidTilePayload { .. })
    ));
    assert!(matches!(
        WaveformPeakBucket::new(f32::NAN, 0.5, 0.1),
        Err(WaveformMipCacheError::InvalidTilePayload { .. })
    ));
    assert!(matches!(
        WaveformPeakBucket::merge_slice(&[]),
        Err(WaveformMipCacheError::InvalidTilePayload { .. })
    ));
}

#[test]
fn test_viewport_culling_prefetch_direction_and_coarse_fallback() {
    let cfg = WaveformPyramidConfig::default();
    let viewport = ViewportClipWindow {
        clip_id: 7,
        channel_group: 0,
        channel_count: 2,
        source_epoch: 3,
        clip_total_samples: 163_840,
        visible_start_sample: 32_768,
        visible_end_sample: 65_536,
        samples_per_pixel: 64.0,
        lod_bias: 0.0,
        prefetch_tiles_before: 1,
        prefetch_tiles_after: 2,
        scroll_velocity_samples_per_sec: 48_000.0,
    };

    let plan = match plan_viewport_tiles(&cfg, &viewport, None, 1.0, true) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "视口瓦片规划失败：{}", err);
            return;
        }
    };

    assert_eq!(plan.selected_mip_level, 0);
    assert_eq!(plan.visible_tile_range, Some((2, 3)));
    assert_eq!(plan.prefetch_tile_range, Some((1, 5)));

    let visible_indices: Vec<u64> = plan
        .requests
        .iter()
        .filter(|r| r.priority == TileFetchPriority::Visible)
        .map(|r| r.key.tile_index)
        .collect();
    assert_eq!(visible_indices, vec![2, 3]);

    let leading_indices: Vec<u64> = plan
        .requests
        .iter()
        .filter(|r| r.priority == TileFetchPriority::PrefetchLeading)
        .map(|r| r.key.tile_index)
        .collect();
    assert_eq!(leading_indices, vec![4, 5]);

    let trailing_indices: Vec<u64> = plan
        .requests
        .iter()
        .filter(|r| r.priority == TileFetchPriority::PrefetchTrailing)
        .map(|r| r.key.tile_index)
        .collect();
    assert_eq!(trailing_indices, vec![1]);

    let fallback_keys: Vec<(u8, u64)> = plan
        .requests
        .iter()
        .filter(|r| r.priority == TileFetchPriority::CoarseFallback)
        .map(|r| (r.key.mip_level, r.key.tile_index))
        .collect();
    assert_eq!(fallback_keys, vec![(1, 1)]);

    assert_eq!(plan.requests[0].priority, TileFetchPriority::Visible);
    assert_eq!(
        plan.requests[2].priority,
        TileFetchPriority::PrefetchLeading
    );
    assert_eq!(plan.requests[4].priority, TileFetchPriority::CoarseFallback);
    assert_eq!(
        plan.requests[5].priority,
        TileFetchPriority::PrefetchTrailing
    );

    let reverse_vp = ViewportClipWindow {
        scroll_velocity_samples_per_sec: -24_000.0,
        ..viewport
    };
    let rev_plan = match plan_viewport_tiles(&cfg, &reverse_vp, None, 1.0, false) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "反向滚动视口规划失败：{}", err);
            return;
        }
    };
    let rev_leading: Vec<u64> = rev_plan
        .requests
        .iter()
        .filter(|r| r.priority == TileFetchPriority::PrefetchLeading)
        .map(|r| r.key.tile_index)
        .collect();
    assert_eq!(rev_leading, vec![1]);
}

#[test]
fn test_viewport_empty_and_out_of_bounds_culling() {
    let cfg = WaveformPyramidConfig::default();
    let empty_vp = ViewportClipWindow {
        clip_id: 1,
        channel_group: 0,
        channel_count: 1,
        source_epoch: 1,
        clip_total_samples: 10_000,
        visible_start_sample: 20_000,
        visible_end_sample: 30_000,
        samples_per_pixel: 64.0,
        lod_bias: 0.0,
        prefetch_tiles_before: 2,
        prefetch_tiles_after: 2,
        scroll_velocity_samples_per_sec: 0.0,
    };
    let plan = match plan_viewport_tiles(&cfg, &empty_vp, None, 1.0, true) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "越界视口裁剪失败：{}", err);
            return;
        }
    };
    assert_eq!(plan.visible_tile_range, None);
    assert_eq!(plan.prefetch_tile_range, None);
    assert!(plan.requests.is_empty());

    let bad_vp = ViewportClipWindow {
        visible_start_sample: 5_000,
        visible_end_sample: 1_000,
        ..empty_vp
    };
    assert!(matches!(
        plan_viewport_tiles(&cfg, &bad_vp, None, 1.0, false),
        Err(WaveformMipCacheError::InvalidSampleRange { .. })
    ));
}

#[test]
fn test_deterministic_lru_eviction_and_hard_budget_enforcement() {
    let pyramid = WaveformPyramidConfig::default();
    let budget = VramBudgetConfig {
        hard_budget_bytes: 3_000,
        soft_target_bytes: 2_000,
        max_resident_tiles: 4,
    };
    let mut cache = match GpuWaveformMipCache::new(pyramid, budget) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化缓存失败：{}", err);
            return;
        }
    };
    assert_eq!(cache.pyramid_config(), pyramid);
    assert_eq!(cache.budget_config(), budget);

    let k0 = WaveformTileKey::new(1, 0, 0, 0, 1);
    let k1 = WaveformTileKey::new(1, 0, 0, 1, 1);
    let k2 = WaveformTileKey::new(1, 0, 0, 2, 1);
    let k3 = WaveformTileKey::new(1, 0, 0, 3, 1);

    assert!(cache.insert_or_update(k0, 1_000, sample_buckets(4)).is_ok());
    assert!(cache.insert_or_update(k1, 1_000, sample_buckets(4)).is_ok());
    assert!(cache.insert_or_update(k2, 1_000, sample_buckets(4)).is_ok());

    assert!(cache.get(&k0).is_some());
    assert!(cache.get(&k3).is_none());

    let out = match cache.insert_or_update(k3, 1_000, sample_buckets(4)) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "插入瓦片失败：{}", err);
            return;
        }
    };
    assert!(!out.replaced_existing);
    assert_eq!(out.evicted.len(), 1);
    assert_eq!(out.evicted[0].key, k1);
    assert_eq!(out.resident_bytes_after, 3_000);
    assert_eq!(out.resident_tiles_after, 3);
    assert!(cache.peek(&k1).is_none());
    assert!(cache.peek(&k0).is_some());
    assert_eq!(cache.verify_invariants(), Ok(()));

    let trimmed = cache.trim_to_soft_budget();
    assert_eq!(trimmed.len(), 1);
    assert_eq!(trimmed[0].key, k2);
    let stats = cache.telemetry();
    assert_eq!(stats.resident_bytes, 2_000);
    assert_eq!(stats.cache_hits, 1);
    assert_eq!(stats.cache_misses, 1);
    assert_eq!(stats.total_evictions, 2);
    assert_eq!(cache.verify_invariants(), Ok(()));
}

#[test]
fn test_pin_protection_and_budget_exhaustion_rollback() {
    let pyramid = WaveformPyramidConfig::default();
    let budget = VramBudgetConfig {
        hard_budget_bytes: 2_000,
        soft_target_bytes: 1_500,
        max_resident_tiles: 3,
    };
    let mut cache = match GpuWaveformMipCache::new(pyramid, budget) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化缓存失败：{}", err);
            return;
        }
    };

    let k0 = WaveformTileKey::new(2, 0, 0, 0, 1);
    let k1 = WaveformTileKey::new(2, 0, 0, 1, 1);
    let k2 = WaveformTileKey::new(2, 0, 0, 2, 1);

    assert!(cache.insert_or_update(k0, 1_000, sample_buckets(4)).is_ok());
    assert!(cache.insert_or_update(k1, 1_000, sample_buckets(4)).is_ok());
    assert_eq!(cache.pin_resident_keys(&[k0, k2]), Ok(1));
    assert_eq!(cache.pin(&k0), Ok(2));

    let out = match cache.insert_or_update(k2, 1_000, sample_buckets(4)) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "淘汰未锁定瓦片插入失败：{}", err);
            return;
        }
    };
    assert_eq!(out.evicted.len(), 1);
    assert_eq!(out.evicted[0].key, k1);
    assert!(cache.peek(&k0).is_some());

    assert_eq!(cache.pin(&k2), Ok(1));
    let k3 = WaveformTileKey::new(2, 0, 0, 3, 1);
    let err = cache.insert_or_update(k3, 500, sample_buckets(4));
    assert!(matches!(
        err,
        Err(WaveformMipCacheError::BudgetExhaustedByPinned {
            required_bytes: 500,
            pinned_bytes: 2_000,
            hard_budget_bytes: 2_000,
        })
    ));
    assert_eq!(cache.telemetry().resident_tiles, 2);
    assert_eq!(cache.verify_invariants(), Ok(()));

    assert_eq!(cache.unpin(&k0), Ok(1));
    assert_eq!(cache.unpin(&k0), Ok(0));
    assert!(matches!(
        cache.unpin(&k0),
        Err(WaveformMipCacheError::PinCountUnderflow { .. })
    ));

    let out_after_unpin = match cache.insert_or_update(k3, 1_000, sample_buckets(4)) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "解锁后插入失败：{}", err);
            return;
        }
    };
    assert_eq!(out_after_unpin.evicted.len(), 1);
    assert_eq!(out_after_unpin.evicted[0].key, k0);
    assert_eq!(cache.verify_invariants(), Ok(()));
}

#[test]
fn test_dirty_range_invalidation_across_mip_levels_and_rebuild() {
    let pyramid = WaveformPyramidConfig::default();
    let budget = VramBudgetConfig {
        hard_budget_bytes: 16_000,
        soft_target_bytes: 12_000,
        max_resident_tiles: 16,
    };
    let mut cache = match GpuWaveformMipCache::new(pyramid, budget) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化缓存失败：{}", err);
            return;
        }
    };

    let l0_t0 = WaveformTileKey::new(9, 0, 0, 0, 1);
    let l0_t1 = WaveformTileKey::new(9, 0, 0, 1, 1);
    let l0_t2 = WaveformTileKey::new(9, 0, 0, 2, 1);
    let l1_t0 = WaveformTileKey::new(9, 0, 1, 0, 1);
    let other_clip = WaveformTileKey::new(10, 0, 0, 0, 1);

    for k in [l0_t0, l0_t1, l0_t2, l1_t0, other_clip] {
        assert!(cache.insert_or_update(k, 1_000, sample_buckets(4)).is_ok());
    }
    assert_eq!(cache.pin(&l0_t1), Ok(1));

    let report = match cache.invalidate_sample_range(9, Some(0), 20_000, 25_000, true) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "局部失效失败：{}", err);
            return;
        }
    };

    assert_eq!(report.pinned_dirty_retained, vec![l0_t1]);
    assert_eq!(report.marked_dirty, vec![l0_t1]);
    assert_eq!(report.evicted_unpinned_dirty.len(), 1);
    assert_eq!(report.evicted_unpinned_dirty[0].key, l1_t0);
    assert!(cache.peek(&l0_t0).is_some());
    assert!(cache.peek(&l0_t2).is_some());
    assert!(cache.peek(&other_clip).is_some());
    assert_eq!(cache.collect_dirty_tiles(Some(9)), vec![l0_t1]);
    assert_eq!(cache.telemetry().dirty_tiles, 1);
    assert_eq!(cache.telemetry().dirty_bytes, 1_000);
    assert_eq!(cache.verify_invariants(), Ok(()));

    let rebuild = match cache.insert_or_update(l0_t1, 1_200, sample_buckets(4)) {
        Ok(o) => o,
        Err(err) => {
            assert!(false, "脏瓦片重绘更新失败：{}", err);
            return;
        }
    };
    assert!(rebuild.replaced_existing);
    assert!(cache.collect_dirty_tiles(None).is_empty());
    let entry = match cache.peek(&l0_t1) {
        Some(e) => e,
        None => {
            assert!(false, "重绘后瓦片缺失");
            return;
        }
    };
    assert_eq!(entry.state, TileResidencyState::Clean);
    assert_eq!(entry.pin_count, 1);
    assert_eq!(entry.byte_size, 1_200);
    assert_eq!(cache.telemetry().pinned_bytes, 1_200);
    assert_eq!(cache.verify_invariants(), Ok(()));
}

#[test]
fn test_stale_epoch_invalidation_and_dynamic_budget_update() {
    let pyramid = WaveformPyramidConfig::default();
    let budget = VramBudgetConfig {
        hard_budget_bytes: 4_000,
        soft_target_bytes: 3_000,
        max_resident_tiles: 4,
    };
    let mut cache = match GpuWaveformMipCache::new(pyramid, budget) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "初始化缓存失败：{}", err);
            return;
        }
    };

    let old_pinned = WaveformTileKey::new(5, 0, 0, 0, 1);
    let old_unpinned = WaveformTileKey::new(5, 0, 0, 1, 1);
    let fresh_tile = WaveformTileKey::new(5, 0, 0, 2, 2);

    assert!(
        cache
            .insert_or_update(old_pinned, 1_000, sample_buckets(4))
            .is_ok()
    );
    assert!(
        cache
            .insert_or_update(old_unpinned, 1_000, sample_buckets(4))
            .is_ok()
    );
    assert!(
        cache
            .insert_or_update(fresh_tile, 1_000, sample_buckets(4))
            .is_ok()
    );
    assert_eq!(cache.pin(&old_pinned), Ok(1));

    let stale_rep = cache.invalidate_stale_epochs(5, 2);
    assert_eq!(stale_rep.evicted_unpinned_dirty.len(), 1);
    assert_eq!(stale_rep.evicted_unpinned_dirty[0].key, old_unpinned);
    assert_eq!(stale_rep.pinned_dirty_retained, vec![old_pinned]);
    assert_eq!(cache.verify_invariants(), Ok(()));

    let tighter = VramBudgetConfig {
        hard_budget_bytes: 1_000,
        soft_target_bytes: 1_000,
        max_resident_tiles: 1,
    };
    let evicted = match cache.update_budget(tighter) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "动态收紧显存预算失败：{}", err);
            return;
        }
    };
    assert_eq!(evicted.len(), 1);
    assert_eq!(evicted[0].key, fresh_tile);
    assert_eq!(cache.telemetry().resident_bytes, 1_000);
    assert_eq!(cache.verify_invariants(), Ok(()));

    let impossible = VramBudgetConfig {
        hard_budget_bytes: 500,
        soft_target_bytes: 500,
        max_resident_tiles: 1,
    };
    assert!(matches!(
        cache.update_budget(impossible),
        Err(WaveformMipCacheError::BudgetExhaustedByPinned { .. })
    ));
}

#[test]
fn test_error_messages_are_chinese_and_configs_validated() {
    let bad_pyramid = WaveformPyramidConfig {
        downsample_factor: 1,
        ..WaveformPyramidConfig::default()
    };
    let err_p = match bad_pyramid.validate() {
        Ok(()) => {
            assert!(false, "非法降采样倍率应当报错");
            return;
        }
        Err(e) => e,
    };
    assert!(err_p.to_string().contains("波形金字塔配置无效"));

    let bad_budget = VramBudgetConfig {
        hard_budget_bytes: 1_000,
        soft_target_bytes: 2_000,
        max_resident_tiles: 2,
    };
    let err_b = match bad_budget.validate() {
        Ok(()) => {
            assert!(false, "软水位高于硬上限应当报错");
            return;
        }
        Err(e) => e,
    };
    assert!(err_b.to_string().contains("显存预算配置无效"));

    let err_display_samples = [
        WaveformMipCacheError::InvalidViewport {
            detail: String::from("测试"),
        }
        .to_string(),
        WaveformMipCacheError::InvalidSampleRange {
            start_sample: 10,
            end_sample: 5,
        }
        .to_string(),
        WaveformMipCacheError::InvalidMipLevel {
            level: 9,
            max_level: 8,
        }
        .to_string(),
        WaveformMipCacheError::InvalidTilePayload {
            detail: String::from("测试"),
        }
        .to_string(),
        WaveformMipCacheError::ArithmeticOverflow {
            detail: String::from("测试"),
        }
        .to_string(),
        WaveformMipCacheError::TileExceedsBudget {
            required_bytes: 20,
            hard_budget_bytes: 10,
        }
        .to_string(),
        WaveformMipCacheError::BudgetExhaustedByPinned {
            required_bytes: 5,
            pinned_bytes: 10,
            hard_budget_bytes: 10,
        }
        .to_string(),
        WaveformMipCacheError::TileSlotLimitExhaustedByPinned {
            pinned_tiles: 2,
            max_resident_tiles: 2,
        }
        .to_string(),
        WaveformMipCacheError::TileNotFound {
            key: WaveformTileKey::new(1, 0, 0, 0, 1),
        }
        .to_string(),
        WaveformMipCacheError::PinCountUnderflow {
            key: WaveformTileKey::new(1, 0, 0, 0, 1),
        }
        .to_string(),
        WaveformMipCacheError::PinCountOverflow {
            key: WaveformTileKey::new(1, 0, 0, 0, 1),
        }
        .to_string(),
        WaveformMipCacheError::InvariantViolation {
            detail: String::from("测试"),
        }
        .to_string(),
    ];
    for msg in err_display_samples {
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| c as u32 >= 0x4E00));
    }
}
