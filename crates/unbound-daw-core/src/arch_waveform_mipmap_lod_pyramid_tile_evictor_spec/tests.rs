use std::collections::BTreeSet;

use super::{
    AssetId, ChannelIndex, EvictionPolicy, EvictionReason, LodLevel, LookupResultKind, PeakBin,
    PyramidBuilder, PyramidSpec, SampleRange, TileIndex, TileKey, TilePayload, TilePriority,
    ViewportBudget, ViewportQuery, WaveformAssetMeta, WaveformLodError, WaveformTileCache,
};

fn sample_spec() -> PyramidSpec {
    PyramidSpec {
        base_samples_per_bin: 4,
        downsample_factor: 2,
        bins_per_tile: 4,
        max_level: 4,
        bytes_per_bin: 24,
        tile_header_bytes: 32,
    }
}

fn sample_budget(soft: usize, hard: usize, pinned_quota: usize) -> ViewportBudget {
    ViewportBudget {
        max_visible_tiles: 8,
        max_prefetch_tiles: 4,
        max_request_bytes: 4096,
        soft_watermark_bytes: soft,
        hard_watermark_bytes: hard,
        pinned_quota_bytes: pinned_quota,
        bias_factor: 1.0,
        hysteresis_ratio: 1.25,
    }
}

fn make_base_tile(
    spec: &PyramidSpec,
    asset: &WaveformAssetMeta,
    channel: u16,
    tile_index: u64,
    value: f32,
) -> TilePayload {
    let samples = vec![value; spec.base_samples_per_bin as usize * spec.bins_per_tile];
    match PyramidBuilder::build_base_tile(
        spec,
        asset,
        ChannelIndex(channel),
        TileIndex(tile_index),
        &samples,
    ) {
        Ok(tile) => tile,
        Err(err) => {
            assert!(false, "构造测试瓦片失败：{err}");
            unreachable_tile_fallback(spec)
        }
    }
}

fn unreachable_tile_fallback(spec: &PyramidSpec) -> TilePayload {
    let key = TileKey::new(0, 0, 0, 0);
    TilePayload {
        key,
        start_frame: 0,
        samples_per_bin: spec.base_samples_per_bin,
        bins: Vec::new(),
        revision: 0,
        estimated_bytes: 0,
    }
}

#[test]
fn spec_validation_and_chinese_errors() {
    let mut bad = sample_spec();
    bad.downsample_factor = 1;
    let err = bad.validate().err();
    assert!(matches!(
        err,
        Some(WaveformLodError::InvalidDownsampleFactor { value: 1 })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("降采样倍率非法"));
    }

    let bad_budget = sample_budget(600, 400, 100);
    let err = bad_budget.validate().err();
    assert!(matches!(
        err,
        Some(WaveformLodError::InvalidWatermarkOrder {
            soft: 600,
            hard: 400
        })
    ));
    if let Some(e) = err {
        assert!(e.to_string().contains("软水位"));
    }
}

#[test]
fn lod_selection_and_hysteresis() {
    let spec = sample_spec();
    assert_eq!(spec.samples_per_bin(LodLevel(0)), Ok(4));
    assert_eq!(spec.samples_per_bin(LodLevel(1)), Ok(8));
    assert_eq!(spec.samples_per_bin(LodLevel(2)), Ok(16));
    assert_eq!(spec.frames_per_tile(LodLevel(0)), Ok(16));
    assert_eq!(spec.tile_count_for_frames(33, LodLevel(0)), Ok(3));

    assert_eq!(spec.select_lod_level(4.0, 1.0), Ok(LodLevel(0)));
    assert_eq!(spec.select_lod_level(10.0, 1.0), Ok(LodLevel(1)));
    assert_eq!(spec.select_lod_level(35.0, 1.0), Ok(LodLevel(3)));

    let held = spec.select_lod_with_hysteresis(Some(LodLevel(1)), 17.0, 1.0, 1.25);
    assert_eq!(held, Ok(LodLevel(1)));
    let promoted = spec.select_lod_with_hysteresis(Some(LodLevel(1)), 22.0, 1.0, 1.25);
    assert_eq!(promoted, Ok(LodLevel(2)));
    let demoted = spec.select_lod_with_hysteresis(Some(LodLevel(2)), 10.0, 1.0, 1.25);
    assert_eq!(demoted, Ok(LodLevel(1)));
}

#[test]
fn peak_bin_conservation_and_parent_build() {
    let spec = sample_spec();
    let asset = WaveformAssetMeta::new(1, 48_000, 2, 1024, 1);
    assert!(asset.is_ok());
    let Ok(asset) = asset else { return };

    let mut pcm0 = Vec::new();
    for i in 0..16_i32 {
        pcm0.push((i as f32 - 8.0) / 10.0);
    }
    let child0 =
        PyramidBuilder::build_base_tile(&spec, &asset, ChannelIndex(0), TileIndex(0), &pcm0);
    assert!(child0.is_ok());
    let Ok(child0) = child0 else { return };

    let pcm1 = vec![0.5_f32; 16];
    let child1 =
        PyramidBuilder::build_base_tile(&spec, &asset, ChannelIndex(0), TileIndex(1), &pcm1);
    assert!(child1.is_ok());
    let Ok(child1) = child1 else { return };

    let parent = PyramidBuilder::build_parent_tile(
        &spec,
        &asset,
        ChannelIndex(0),
        LodLevel(1),
        TileIndex(0),
        &[&child0, &child1],
    );
    assert!(parent.is_ok());
    let Ok(parent) = parent else { return };

    assert_eq!(parent.bins.len(), 4);
    assert_eq!(parent.samples_per_bin, 8);
    let child_total_samples: u32 = child0
        .bins
        .iter()
        .chain(child1.bins.iter())
        .map(|b| b.sample_count)
        .sum();
    let parent_total_samples: u32 = parent.bins.iter().map(|b| b.sample_count).sum();
    assert_eq!(child_total_samples, parent_total_samples);

    let merged_all = PeakBin::merge_slice(&parent.bins);
    assert!(merged_all.min_peak <= -0.8 + 1e-6);
    assert!(merged_all.max_peak >= 0.7 - 1e-6);
    assert!(merged_all.rms() > 0.0);

    let bad_pcm = [0.1_f32, f32::NAN, 0.2_f32];
    let err = PeakBin::from_samples(&bad_pcm, 10).err();
    assert!(matches!(
        err,
        Some(WaveformLodError::NonFiniteSample { frame_index: 11 })
    ));
}

#[test]
fn viewport_plan_prioritizes_playhead_and_fallbacks() {
    let spec = sample_spec();
    let tile_bytes = spec.estimate_tile_bytes(spec.bins_per_tile);
    assert!(tile_bytes.is_ok());
    let Ok(tile_bytes) = tile_bytes else { return };

    let budget = sample_budget(tile_bytes * 6, tile_bytes * 8, tile_bytes * 2);
    let cache = WaveformTileCache::new(spec.clone(), budget, EvictionPolicy::StrictLru);
    assert!(cache.is_ok());
    let Ok(mut cache) = cache else { return };

    let asset = WaveformAssetMeta::new(7, 48_000, 1, 256, 3);
    assert!(asset.is_ok());
    let Ok(asset) = asset else { return };
    assert!(cache.register_asset(asset.clone()).is_ok());

    let c0 = make_base_tile(&spec, &asset, 0, 0, 0.2);
    let c1 = make_base_tile(&spec, &asset, 0, 1, 0.4);
    let p0 = PyramidBuilder::build_parent_tile(
        &spec,
        &asset,
        ChannelIndex(0),
        LodLevel(1),
        TileIndex(0),
        &[&c0, &c1],
    );
    assert!(p0.is_ok());
    let Ok(p0) = p0 else { return };
    assert!(cache.insert_tile(p0.clone()).is_ok());

    let range = SampleRange::new(0, 48);
    assert!(range.is_ok());
    let Ok(range) = range else { return };

    let query = ViewportQuery {
        asset_id: AssetId(7),
        channel: ChannelIndex(0),
        visible_range: range,
        samples_per_pixel: 4.0,
        overscan_tiles: 2,
        playhead_frame: Some(20),
        current_lod: None,
    };
    let plan = cache.plan_viewport(&query);
    assert!(plan.is_ok());
    let Ok(plan) = plan else { return };

    assert_eq!(plan.selected_lod, LodLevel(0));
    assert_eq!(plan.visible_count, 3);
    assert_eq!(plan.prefetch_count, 2);
    assert_eq!(plan.items[0].priority, TilePriority::VisiblePlayhead);
    assert_eq!(plan.items[0].key, TileKey::new(7, 0, 0, 1));
    assert_eq!(plan.fallback_keys, vec![p0.key]);
}

#[test]
fn lru_eviction_pin_and_visible_protection() {
    let spec = sample_spec();
    let tile_bytes = spec.estimate_tile_bytes(spec.bins_per_tile);
    assert!(tile_bytes.is_ok());
    let Ok(tile_bytes) = tile_bytes else { return };

    let budget = sample_budget(tile_bytes * 3, tile_bytes * 3, tile_bytes);
    let cache = WaveformTileCache::new(spec.clone(), budget, EvictionPolicy::LruProtectVisible);
    assert!(cache.is_ok());
    let Ok(mut cache) = cache else { return };

    let asset = WaveformAssetMeta::new(11, 44_100, 1, 512, 1);
    assert!(asset.is_ok());
    let Ok(asset) = asset else { return };
    assert!(cache.register_asset(asset.clone()).is_ok());

    let t0 = make_base_tile(&spec, &asset, 0, 0, 0.1);
    let t1 = make_base_tile(&spec, &asset, 0, 1, 0.2);
    let t2 = make_base_tile(&spec, &asset, 0, 2, 0.3);
    let t3 = make_base_tile(&spec, &asset, 0, 3, 0.4);

    assert!(cache.insert_tile(t0.clone()).is_ok());
    assert!(cache.insert_tile(t1.clone()).is_ok());
    assert!(cache.insert_tile(t2.clone()).is_ok());

    assert_eq!(cache.pin_tile(t0.key), Ok(1));
    let mut visible = BTreeSet::new();
    visible.insert(t1.key);
    cache.mark_visible_set(visible);

    let report = cache.insert_tile(t3.clone());
    assert!(report.is_ok());
    let Ok(report) = report else { return };

    assert!(cache.contains_key(&t0.key));
    assert!(cache.contains_key(&t1.key));
    assert!(!cache.contains_key(&t2.key));
    assert_eq!(report.blocked_by_pin, 1);
    assert_eq!(report.blocked_by_visible, 1);
    assert_eq!(report.evicted.len(), 1);
    assert_eq!(
        report.evicted[0].reason,
        EvictionReason::HardWatermarkExceeded
    );

    let pin_err = cache.pin_tile(t1.key).err();
    assert!(matches!(
        pin_err,
        Some(WaveformLodError::PinnedQuotaExceeded { .. })
    ));

    let audit = cache.audit_invariants();
    assert!(audit.healthy, "审计发现异常：{:?}", audit.findings);
}

#[test]
fn lookup_fallback_invalidation_and_manifest_roundtrip() {
    let spec = sample_spec();
    let tile_bytes = spec.estimate_tile_bytes(spec.bins_per_tile);
    assert!(tile_bytes.is_ok());
    let Ok(tile_bytes) = tile_bytes else { return };

    let budget = sample_budget(tile_bytes * 6, tile_bytes * 8, tile_bytes * 2);
    let cache = WaveformTileCache::new(spec.clone(), budget, EvictionPolicy::StrictLru);
    assert!(cache.is_ok());
    let Ok(mut cache) = cache else { return };

    let asset = WaveformAssetMeta::new(99, 48_000, 1, 256, 2);
    assert!(asset.is_ok());
    let Ok(asset) = asset else { return };
    assert!(cache.register_asset(asset.clone()).is_ok());

    let c0 = make_base_tile(&spec, &asset, 0, 0, 0.3);
    let c1 = make_base_tile(&spec, &asset, 0, 1, 0.5);
    let p0 = PyramidBuilder::build_parent_tile(
        &spec,
        &asset,
        ChannelIndex(0),
        LodLevel(1),
        TileIndex(0),
        &[&c0, &c1],
    );
    assert!(p0.is_ok());
    let Ok(p0) = p0 else { return };
    assert!(cache.insert_tile(p0.clone()).is_ok());
    assert!(cache.pin_tile(p0.key).is_ok());

    let outcome = cache.lookup_with_fallback(TileKey::new(99, 0, 0, 1));
    assert_eq!(outcome.kind, LookupResultKind::FallbackParentHit);
    assert_eq!(outcome.resolved_key, Some(p0.key));
    assert_eq!(outcome.levels_climbed, 1);

    let manifest = cache.encode_manifest();
    let summary = WaveformTileCache::decode_manifest_summary(&manifest);
    assert!(summary.is_ok());
    let Ok(summary) = summary else { return };
    assert_eq!(summary.entry_count, 1);
    assert_eq!(summary.pinned_count, 1);
    assert_eq!(summary.total_bytes, p0.estimated_bytes);

    let tampered = manifest.replace("TILE|99|", "TILE|88|");
    let err = WaveformTileCache::decode_manifest_summary(&tampered).err();
    assert!(matches!(
        err,
        Some(WaveformLodError::ManifestChecksumMismatch { .. })
    ));

    let inv_range = SampleRange::new(0, 10);
    assert!(inv_range.is_ok());
    let Ok(inv_range) = inv_range else { return };
    let inv = cache.invalidate_range(AssetId(99), ChannelIndex(0), inv_range);
    assert!(inv.is_ok());
    let Ok(inv) = inv else { return };
    assert_eq!(inv.evicted.len(), 1);
    assert!(cache.is_empty());

    let audit = cache.audit_invariants();
    assert!(audit.healthy, "审计发现异常：{:?}", audit.findings);
    assert!(cache.format_chinese_summary().contains("波形 LOD 瓦片缓存"));
}
