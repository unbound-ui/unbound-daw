use super::*;

fn small_pyramid() -> MipPyramidConfig {
    MipPyramidConfig {
        base_samples_per_bin: 4,
        downsample_factor: 2,
        bins_per_tile: 8,
        max_level: 4,
        max_channels: 4,
    }
}

fn make_ramp_samples(count: usize, start: f32, step: f32) -> Vec<f32> {
    (0..count).map(|i| start + (i as f32) * step).collect()
}

#[test]
fn config_validation_and_mip_level_selection() {
    let cfg = small_pyramid();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.samples_per_bin_at(MipLevel(0)).ok(), Some(4));
    assert_eq!(cfg.samples_per_bin_at(MipLevel(2)).ok(), Some(16));
    assert_eq!(cfg.samples_per_tile_at(MipLevel(0)).ok(), Some(32));
    assert_eq!(cfg.samples_per_tile_at(MipLevel(1)).ok(), Some(64));

    assert_eq!(cfg.select_mip_level(1.0, 1.0), MipLevel(0));
    assert_eq!(cfg.select_mip_level(8.0, 1.0), MipLevel(1));
    assert_eq!(cfg.select_mip_level(16.0, 2.0), MipLevel(1));
    assert_eq!(cfg.select_mip_level(500.0, 1.0), MipLevel(4));

    let bad_cfg = MipPyramidConfig {
        bins_per_tile: 7,
        ..cfg
    };
    let err = bad_cfg.validate().err();
    assert!(matches!(err, Some(PeakCacheError::InvalidConfig(_))));
    if let Some(e) = err {
        assert!(e.to_string().contains("整除"));
    }

    let range_err = cfg.tile_indices_for_range(MipLevel(0), 64, 64).err();
    assert!(matches!(
        range_err,
        Some(PeakCacheError::InvalidSampleRange { .. })
    ));
}

#[test]
fn base_tile_build_and_hierarchical_downsample() {
    let cfg = small_pyramid();
    let src = WaveformSourceId(42);
    let ch = ChannelIndex(0);

    let s0 = make_ramp_samples(32, -0.5, 0.03);
    let s1 = make_ramp_samples(32, 0.1, 0.02);
    let t0 = build_base_tile_from_samples(&cfg, src, ch, TileIndex(0), 1, &s0);
    let t1 = build_base_tile_from_samples(&cfg, src, ch, TileIndex(1), 1, &s1);
    assert!(t0.is_ok() && t1.is_ok());

    let (Ok(tile0), Ok(tile1)) = (t0, t1) else {
        return;
    };
    assert!(tile0.verify_checksum());
    assert!(tile1.verify_checksum());
    assert_eq!(tile0.bins.len(), 8);
    assert!((tile0.bins[0].min - (-0.5)).abs() < 1e-6);

    let parent_res = downsample_parent_tile(&cfg, &[&tile0, &tile1]);
    assert!(parent_res.is_ok());
    let Ok(parent) = parent_res else {
        return;
    };
    assert_eq!(parent.key.level, MipLevel(1));
    assert_eq!(parent.key.tile_index, TileIndex(0));
    assert_eq!(parent.samples_per_bin, 8);
    assert_eq!(parent.sample_count, 64);
    assert!(parent.verify_checksum());

    let expected_min = tile0.bins[0].min.min(tile0.bins[1].min);
    let expected_max = tile0.bins[0].max.max(tile0.bins[1].max);
    assert!((parent.bins[0].min - expected_min).abs() < 1e-6);
    assert!((parent.bins[0].max - expected_max).abs() < 1e-6);
    assert!(parent.bins[0].rms() > 0.0);

    let sliced = parent.slice_bins_for_samples(0, 16);
    assert_eq!(sliced.len(), 2);
}

#[test]
fn non_finite_and_checksum_errors_use_chinese() {
    let cfg = small_pyramid();
    let bad_samples = vec![0.0f32, f32::NAN, 0.2];
    let err = build_base_tile_from_samples(
        &cfg,
        WaveformSourceId(1),
        ChannelIndex(0),
        TileIndex(0),
        1,
        &bad_samples,
    )
    .err();
    assert!(matches!(
        err,
        Some(PeakCacheError::InvalidSampleValue { index: 1 })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("非有限值"));
    }

    let ok_tile = build_base_tile_from_samples(
        &cfg,
        WaveformSourceId(1),
        ChannelIndex(0),
        TileIndex(0),
        1,
        &[0.1; 8],
    );
    let Ok(mut tampered) = ok_tile else {
        return;
    };
    tampered.bins[0].max = 0.99;
    assert!(!tampered.verify_checksum());

    let cache_res = WaveformPeakTileCache::new(cfg, CacheConfig::default());
    let Ok(mut cache) = cache_res else {
        return;
    };
    let ins_err = cache.insert_tile(tampered).err();
    assert!(matches!(
        ins_err,
        Some(PeakCacheError::ChecksumMismatch { .. })
    ));
    if let Some(e) = ins_err {
        assert!(e.to_string().contains("校验和"));
    }
}

#[test]
fn lru_eviction_and_pin_protection() {
    let cfg = small_pyramid();
    let src = WaveformSourceId(7);
    let ch = ChannelIndex(0);
    let cache_cfg = CacheConfig {
        max_bytes: 1024 * 1024,
        max_tiles: 2,
        high_watermark_bps: 9000,
        low_watermark_bps: 5000,
        max_evictions_per_cycle: 4,
        coarse_level_bonus_levels: 0,
        coarse_level_score_bonus: 0,
        eviction_policy: EvictionPolicy::Lru,
    };
    let Ok(mut cache) = WaveformPeakTileCache::new(cfg, cache_cfg) else {
        return;
    };

    let t0 = build_base_tile_from_samples(&cfg, src, ch, TileIndex(0), 1, &[0.1; 32]);
    let t1 = build_base_tile_from_samples(&cfg, src, ch, TileIndex(1), 1, &[0.2; 32]);
    let t2 = build_base_tile_from_samples(&cfg, src, ch, TileIndex(2), 1, &[0.3; 32]);
    let (Ok(tile0), Ok(tile1), Ok(tile2)) = (t0, t1, t2) else {
        return;
    };
    let k0 = tile0.key;
    let k1 = tile1.key;
    let k2 = tile2.key;

    assert!(cache.insert_tile(tile0).is_ok());
    assert!(cache.insert_tile(tile1).is_ok());
    assert_eq!(cache.pin(&k0).ok(), Some(1));
    assert!(cache.get_tile(&k1).is_some());

    let out = cache.insert_tile(tile2);
    assert!(out.is_ok());
    if let Ok(o) = out {
        assert_eq!(o.evicted_keys, vec![k1]);
    }
    assert!(cache.peek_tile(&k0).is_some());
    assert!(cache.peek_tile(&k1).is_none());
    assert!(cache.peek_tile(&k2).is_some());

    assert_eq!(cache.pin(&k2).ok(), Some(1));
    let t3 = build_base_tile_from_samples(&cfg, src, ch, TileIndex(3), 1, &[0.4; 32]);
    if let Ok(tile3) = t3 {
        let sat = cache.insert_tile(tile3).err();
        assert!(matches!(
            sat,
            Some(PeakCacheError::CacheSaturatedByPinned { .. })
        ));
    }

    assert_eq!(cache.unpin(&k0).ok(), Some(0));
    assert_eq!(cache.pin_count(&k0), Some(0));
    assert!(matches!(
        cache.unpin(&k0).err(),
        Some(PeakCacheError::UnpinnedTile(_))
    ));
}

#[test]
fn mip_priority_eviction_and_watermark_audit() {
    let cfg = small_pyramid();
    let src = WaveformSourceId(9);
    let ch = ChannelIndex(0);
    let t0 = build_base_tile_from_samples(&cfg, src, ch, TileIndex(0), 1, &[0.2; 32]);
    let t1 = build_base_tile_from_samples(&cfg, src, ch, TileIndex(1), 1, &[0.3; 32]);
    let (Ok(tile0), Ok(tile1)) = (t0, t1) else {
        return;
    };
    let Ok(parent) = downsample_parent_tile(&cfg, &[&tile0, &tile1]) else {
        return;
    };
    let parent_key = parent.key;
    let k0 = tile0.key;
    let tile_bytes = tile0.estimated_bytes();

    let cache_cfg = CacheConfig {
        max_bytes: tile_bytes * 3,
        max_tiles: 3,
        high_watermark_bps: 9000,
        low_watermark_bps: 4000,
        max_evictions_per_cycle: 8,
        coarse_level_bonus_levels: 3,
        coarse_level_score_bonus: 100,
        eviction_policy: EvictionPolicy::LruWithMipPriority,
    };
    let Ok(mut cache) = WaveformPeakTileCache::new(cfg, cache_cfg) else {
        return;
    };

    assert!(cache.insert_tile(parent).is_ok());
    assert!(cache.insert_tile(tile0).is_ok());
    assert!(cache.insert_tile(tile1).is_ok());
    let report = cache.evict_to_low_watermark();
    assert!(!report.evicted_keys.is_empty());
    assert!(report.evicted_keys.contains(&k0));
    assert!(cache.peek_tile(&parent_key).is_some());

    let audit = cache.audit();
    assert!(audit.is_healthy());
    assert!(audit.render_summary_zh().contains("正常"));
}

#[test]
fn viewport_resolution_fallback_prefetch_and_invalidation() {
    let cfg = small_pyramid();
    let src = WaveformSourceId(11);
    let ch = ChannelIndex(0);
    let Ok(tile0) = build_base_tile_from_samples(&cfg, src, ch, TileIndex(0), 2, &[0.5; 32]) else {
        return;
    };
    let Ok(tile1) = build_base_tile_from_samples(&cfg, src, ch, TileIndex(1), 2, &[0.5; 32]) else {
        return;
    };
    let Ok(parent) = downsample_parent_tile(&cfg, &[&tile0, &tile1]) else {
        return;
    };
    let parent_key = parent.key;
    let k0 = tile0.key;

    let Ok(mut cache) = WaveformPeakTileCache::new(cfg, CacheConfig::default()) else {
        return;
    };
    assert!(cache.insert_tile(parent).is_ok());

    let req = ViewportRequest {
        source_id: src,
        channels: vec![ch],
        visible_start: 0,
        visible_end: 32,
        viewport_width_px: 32.0,
        oversample_ratio: 1.0,
        prefetch_margin_tiles: 1,
        max_fallback_levels: 2,
    };
    let res = cache.resolve_viewport(&req);
    assert!(res.is_ok());
    if let Ok(view) = res {
        assert_eq!(view.selected_level, MipLevel(0));
        assert!(view.hit_keys.is_empty());
        assert_eq!(view.missing_keys, vec![k0]);
        assert_eq!(view.fallback_map.get(&k0), Some(&parent_key));
        assert!(
            view.prefetch_keys
                .contains(&TileKey::new(src, ch, MipLevel(0), TileIndex(1)))
        );
    }

    assert!(cache.insert_tile(tile0).is_ok());
    let removed = cache.invalidate_range(src, Some(ch), 10, 20);
    assert_eq!(removed, 2);
    assert_eq!(cache.stats().current_tiles, 0);

    let ok_expired = cache.evict_expired(0);
    assert_eq!(ok_expired.evicted_keys.len(), 0);
}
