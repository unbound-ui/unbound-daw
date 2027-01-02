use super::*;

fn sample_spec(
    asset_id: u64,
    total_blocks: u32,
    block_bytes: u64,
    head_pin_blocks: u32,
) -> AssetStreamSpec {
    AssetStreamSpec {
        asset_id: AssetId(asset_id),
        total_blocks,
        block_bytes,
        tail_block_bytes: block_bytes,
        head_pin_blocks,
        sample_rate_hz: 48_000,
        channel_count: 2,
        frames_per_block: 1024,
    }
}

fn small_config(total_budget_bytes: u64, max_pinned_bytes: u64) -> CacheBudgetConfig {
    CacheBudgetConfig {
        total_budget_bytes,
        max_pinned_bytes,
        soft_watermark_pct: 75,
        hard_watermark_pct: 90,
        max_prefetch_queue_len: 16,
        max_inflight_prefetches: 4,
        eviction_policy: EvictionPolicy::StrictLru,
        disk_bandwidth_blocks_per_sec: 100,
    }
}

#[test]
fn head_blocks_stay_pinned_and_survive_lru_eviction() -> Result<(), Box<dyn std::error::Error>> {
    let mut cache = SampleCacheEngine::new(small_config(400, 200))?;
    let loaded = cache.register_asset(sample_spec(1, 10, 100, 2), true)?;
    assert_eq!(loaded.len(), 2);
    assert_eq!(cache.resident_bytes(), 200);
    assert_eq!(cache.pinned_bytes(), 200);

    let b2 = BlockKey::new(AssetId(1), 2);
    let b3 = BlockKey::new(AssetId(1), 3);
    let b4 = BlockKey::new(AssetId(1), 4);
    cache.insert_block(b2, 0x22, false)?;
    cache.insert_block(b3, 0x33, false)?;
    assert_eq!(cache.resident_bytes(), 400);

    let evicted = cache.insert_block(b4, 0x44, false)?;
    assert_eq!(evicted.len(), 1);
    assert_eq!(evicted[0].key, b2);
    assert!(cache.is_resident(BlockKey::new(AssetId(1), 0)));
    assert!(cache.is_resident(BlockKey::new(AssetId(1), 1)));
    assert!(!cache.is_resident(b2));
    assert!(cache.is_resident(b3));
    assert!(cache.is_resident(b4));
    assert_eq!(cache.resident_bytes(), 400);
    Ok(())
}

#[test]
fn strict_budget_rejects_when_pinned_blocks_fill_cache() -> Result<(), Box<dyn std::error::Error>> {
    let mut cache = SampleCacheEngine::new(small_config(200, 200))?;
    cache.register_asset(sample_spec(10, 6, 100, 2), true)?;
    let res = cache.insert_block(BlockKey::new(AssetId(10), 2), 0xaa, false);
    match res {
        Err(err) => {
            let msg = err.message_zh();
            assert!(msg.contains("预算不足"));
            assert!(matches!(err, CacheError::BudgetExhausted { .. }));
        }
        Ok(_) => return Err("预期触发预算不足拒绝".into()),
    }
    assert_eq!(cache.telemetry().budget_rejections, 1);
    Ok(())
}

#[test]
fn playhead_prefetch_window_respects_loop_and_completes() -> Result<(), Box<dyn std::error::Error>>
{
    let mut cache = SampleCacheEngine::new(CacheBudgetConfig {
        total_budget_bytes: 800,
        max_pinned_bytes: 200,
        soft_watermark_pct: 75,
        hard_watermark_pct: 95,
        max_prefetch_queue_len: 16,
        max_inflight_prefetches: 2,
        eviction_policy: EvictionPolicy::WindowProtectedLru,
        disk_bandwidth_blocks_per_sec: 120,
    })?;
    cache.register_asset(sample_spec(7, 8, 100, 1), true)?;
    cache.upsert_playhead(PlayheadState {
        stream_id: StreamId(1),
        asset_id: AssetId(7),
        current_block: 6,
        direction: PlaybackDirection::Forward,
        speed_milli: 1000,
        lookahead_blocks: 3,
        lookbehind_blocks: 1,
        loop_range: Some((4, 7)),
    })?;

    let planned = cache.plan_prefetch(StreamId(1))?;
    let planned_indices: Vec<u32> = planned.iter().map(|r| r.key.block_index).collect();
    assert_eq!(planned_indices, vec![6, 7, 4, 5]);

    let dispatched = cache.dispatch_inflight_prefetches();
    assert_eq!(dispatched.len(), 2);
    assert_eq!(dispatched[0], BlockKey::new(AssetId(7), 6));
    assert_eq!(dispatched[1], BlockKey::new(AssetId(7), 7));

    cache.complete_prefetch_load(dispatched[0], 0x600)?;
    cache.complete_prefetch_load(dispatched[1], 0x700)?;

    let read = cache.read_block(BlockKey::new(AssetId(7), 6), true)?;
    assert!(read.hit);
    assert!(read.prefetched);
    assert!(!read.underrun);
    assert_eq!(cache.telemetry().prefetch_hits, 1);
    assert_eq!(cache.telemetry().prefetch_completed, 2);
    Ok(())
}

#[test]
fn window_protected_eviction_spares_active_playhead_window()
-> Result<(), Box<dyn std::error::Error>> {
    let mut cache = SampleCacheEngine::new(CacheBudgetConfig {
        total_budget_bytes: 300,
        max_pinned_bytes: 100,
        soft_watermark_pct: 70,
        hard_watermark_pct: 95,
        max_prefetch_queue_len: 8,
        max_inflight_prefetches: 2,
        eviction_policy: EvictionPolicy::WindowProtectedLru,
        disk_bandwidth_blocks_per_sec: 120,
    })?;
    cache.register_asset(sample_spec(2, 10, 100, 0), false)?;
    let k1 = BlockKey::new(AssetId(2), 1);
    let k2 = BlockKey::new(AssetId(2), 2);
    let k3 = BlockKey::new(AssetId(2), 3);
    let k4 = BlockKey::new(AssetId(2), 4);
    cache.insert_block(k1, 1, false)?;
    cache.insert_block(k2, 2, false)?;
    cache.insert_block(k3, 3, false)?;
    cache.upsert_playhead(PlayheadState {
        stream_id: StreamId(9),
        asset_id: AssetId(2),
        current_block: 1,
        direction: PlaybackDirection::Forward,
        speed_milli: 1000,
        lookahead_blocks: 1,
        lookbehind_blocks: 0,
        loop_range: None,
    })?;

    let evicted = cache.insert_block(k4, 4, false)?;
    assert_eq!(evicted.len(), 1);
    assert_eq!(evicted[0].key, k3);
    assert!(!evicted[0].was_in_window);
    assert!(cache.is_resident(k1));
    assert!(cache.is_resident(k2));
    assert!(cache.is_resident(k4));
    Ok(())
}

#[test]
fn pin_refcounting_and_reconfigure_budget_enforce_invariants()
-> Result<(), Box<dyn std::error::Error>> {
    let mut cache = SampleCacheEngine::new(small_config(500, 300))?;
    cache.register_asset(sample_spec(3, 8, 100, 1), true)?;
    let k2 = BlockKey::new(AssetId(3), 2);
    cache.insert_block(k2, 22, false)?;
    assert_eq!(cache.pin_block(k2, PinReason::PlaybackHold)?, 1);
    assert_eq!(cache.pin_block(k2, PinReason::LoopRegion)?, 2);
    assert_eq!(cache.pinned_bytes(), 200);

    let below_res = cache.reconfigure_budget(small_config(150, 150));
    assert!(matches!(
        below_res,
        Err(CacheError::BudgetBelowPinned { .. })
    ));

    assert_eq!(cache.unpin_block(k2, PinReason::PlaybackHold)?, 1);
    assert_eq!(cache.pinned_bytes(), 200);
    assert_eq!(cache.unpin_block(k2, PinReason::LoopRegion)?, 0);
    assert_eq!(cache.pinned_bytes(), 100);

    let evicted = cache.reconfigure_budget(small_config(150, 150))?;
    assert_eq!(evicted.len(), 1);
    assert_eq!(evicted[0].key, k2);
    assert_eq!(cache.resident_bytes(), 100);
    Ok(())
}

#[test]
fn telemetry_underrun_risk_and_snapshot_digest_are_deterministic()
-> Result<(), Box<dyn std::error::Error>> {
    let build = || -> Result<CacheSnapshot, CacheError> {
        let mut cache = SampleCacheEngine::new(small_config(400, 200))?;
        cache.register_asset(sample_spec(5, 8, 100, 1), true)?;
        cache.upsert_playhead(PlayheadState {
            stream_id: StreamId(3),
            asset_id: AssetId(5),
            current_block: 4,
            direction: PlaybackDirection::Forward,
            speed_milli: 1000,
            lookahead_blocks: 2,
            lookbehind_blocks: 0,
            loop_range: None,
        })?;
        let miss = cache.read_block(BlockKey::new(AssetId(5), 4), true)?;
        assert!(!miss.hit);
        assert!(miss.underrun);
        let hit = cache.read_block(BlockKey::new(AssetId(5), 0), true)?;
        assert!(hit.hit);
        assert!(hit.head_pinned);
        Ok(cache.snapshot())
    };
    let s1 = build()?;
    let s2 = build()?;
    assert_eq!(s1.state_digest, s2.state_digest);
    assert_eq!(s1.telemetry.hit_rate_bps(), 5_000);
    assert_eq!(s1.telemetry.miss_rate_bps(), 5_000);
    assert_eq!(s1.telemetry.head_pin_hits, 1);
    assert_eq!(s1.telemetry.underrun_events, 1);
    assert_eq!(s1.risk.missing_window_blocks, 3);
    assert_eq!(s1.risk.level, UnderrunRiskLevel::Critical);
    Ok(())
}

#[test]
fn error_messages_and_prefetch_cancellation_are_chinese_and_clean()
-> Result<(), Box<dyn std::error::Error>> {
    let mut cache = SampleCacheEngine::new(small_config(600, 200))?;
    cache.register_asset(sample_spec(11, 10, 100, 0), false)?;
    cache.upsert_playhead(PlayheadState {
        stream_id: StreamId(1),
        asset_id: AssetId(11),
        current_block: 2,
        direction: PlaybackDirection::Forward,
        speed_milli: 1000,
        lookahead_blocks: 2,
        lookbehind_blocks: 0,
        loop_range: None,
    })?;
    let _ = cache.plan_prefetch(StreamId(1))?;
    cache.upsert_playhead(PlayheadState {
        stream_id: StreamId(1),
        asset_id: AssetId(11),
        current_block: 8,
        direction: PlaybackDirection::Forward,
        speed_milli: 1000,
        lookahead_blocks: 1,
        lookbehind_blocks: 0,
        loop_range: None,
    })?;
    let canceled = cache.cancel_out_of_window_prefetches();
    assert_eq!(canceled, 3);
    assert_eq!(cache.telemetry().prefetch_canceled, 3);

    let err = cache.unregister_asset(AssetId(999));
    match err {
        Err(e) => {
            assert!(e.message_zh().contains("未找到"));
            assert!(!e.to_string().is_empty());
        }
        Ok(_) => return Err("预期返回未找到资产错误".into()),
    }
    Ok(())
}
