use super::*;

#[test]
fn hard_watermark_never_exceeded_under_128_track_pressure() {
    let policy = MemoryWatermarkPolicy::new(64 * 1024 * 1024, 96 * 1024 * 1024).unwrap();
    let mut cache = BoundedBlockCache::new(policy).unwrap();

    for track in 0..128_u64 {
        for block in 0..64_u64 {
            let key = StreamBlockKey::new(track + 1, block);
            let outcome = cache
                .insert(
                    key,
                    STREAM_BLOCK_FRAMES as u32,
                    STREAM_BLOCK_BYTES_STEREO_F32,
                    false,
                    track ^ block,
                )
                .unwrap();
            assert!(
                cache.watermark().resident_bytes() <= policy.hard_watermark_bytes,
                "resident bytes exceeded hard watermark"
            );
            assert_ne!(outcome.watermark_level, WatermarkLevel::HardLimitReached);
        }
    }

    assert!(cache.watermark().peak_resident_bytes() <= policy.hard_watermark_bytes);
    assert!(cache.metrics().evictions > 0);
}

#[test]
fn lru_eviction_preserves_recently_touched_and_pinned_blocks() {
    let block_bytes = STREAM_BLOCK_BYTES_STEREO_F32;
    let policy = MemoryWatermarkPolicy::with_eviction_target(
        block_bytes * 3,
        block_bytes * 3,
        block_bytes * 3,
    )
    .unwrap();
    let mut cache = BoundedBlockCache::new(policy).unwrap();

    let k0 = StreamBlockKey::new(1, 0);
    let k1 = StreamBlockKey::new(1, 1);
    let k2 = StreamBlockKey::new(1, 2);
    let k3 = StreamBlockKey::new(1, 3);

    cache.insert(k0, 4096, block_bytes, true, 10).unwrap();
    cache.insert(k1, 4096, block_bytes, false, 11).unwrap();
    cache.insert(k2, 4096, block_bytes, false, 12).unwrap();

    let lookup = cache.lookup(k1);
    assert!(matches!(lookup, CacheLookupOutcome::Hit { key, .. } if key == k1));

    let outcome = cache.insert(k3, 4096, block_bytes, false, 13).unwrap();
    assert_eq!(outcome.evicted_blocks, 1);
    assert!(cache.contains(k0));
    assert!(cache.contains(k1));
    assert!(!cache.contains(k2));
    assert!(cache.contains(k3));
}

#[test]
fn hard_limit_exhaustion_returns_error_when_all_blocks_pinned() {
    let block_bytes = STREAM_BLOCK_BYTES_STEREO_F32;
    let policy = MemoryWatermarkPolicy::new(block_bytes * 2, block_bytes * 2).unwrap();
    let mut cache = BoundedBlockCache::new(policy).unwrap();

    cache
        .insert(StreamBlockKey::new(1, 0), 4096, block_bytes, true, 1)
        .unwrap();
    cache
        .insert(StreamBlockKey::new(1, 1), 4096, block_bytes, true, 2)
        .unwrap();

    let err = cache
        .insert(StreamBlockKey::new(1, 2), 4096, block_bytes, false, 3)
        .unwrap_err();
    assert!(matches!(
        err,
        DiskStreamCacheError::HardWatermarkExhausted { .. }
    ));
    assert_eq!(cache.metrics().rejected_hard_limit, 1);
    assert_eq!(cache.watermark().resident_bytes(), block_bytes * 2);
}

#[test]
fn scheduler_handles_128_tracks_60_min_project_with_priority_order() {
    let frames_60_min = 60_u64 * 60 * 48_000;
    let policy = PrefetchWindowPolicy {
        block_frames: STREAM_BLOCK_FRAMES as u64,
        lookahead_blocks: 4,
        preroll_blocks: 2,
        max_requests_per_tick: 64,
    };
    let mut scheduler = PrefetchWindowScheduler::new(policy).unwrap();
    let cache = BoundedBlockCache::new(MemoryWatermarkPolicy::default()).unwrap();

    for track_idx in 0..128_u32 {
        let mut cursor = TrackStreamCursor::new(
            track_idx,
            u64::from(track_idx) + 100,
            u64::from(track_idx) * 4096,
            frames_60_min,
        );
        cursor.set_loop_range(48_000 * 10, 48_000 * 20).unwrap();
        if track_idx < 4 {
            cursor.marker_frames.push(48_000 * 60);
        }
        scheduler.upsert_track(cursor).unwrap();
    }

    let overflow = scheduler.upsert_track(TrackStreamCursor::new(999, 999, 0, frames_60_min));
    assert!(matches!(
        overflow,
        Err(DiskStreamCacheError::TrackCapacityExceeded { .. })
    ));

    let plan = scheduler.plan_prefetch(&cache);
    assert_eq!(plan.len(), 64);
    assert_eq!(plan[0].priority, PrefetchPriority::PrerollSeek);
    assert!(plan[0].pin_hot_block);
    for pair in plan.windows(2) {
        assert!(pair[0].priority <= pair[1].priority);
    }

    scheduler.advance_all(48_000 * 25);
    assert_eq!(scheduler.track_count(), 128);
}

#[test]
fn watermark_policy_rejects_invalid_bounds() {
    assert!(matches!(
        MemoryWatermarkPolicy::new(1024, 1024),
        Err(DiskStreamCacheError::InvalidHardWatermark { .. })
    ));
    assert!(matches!(
        MemoryWatermarkPolicy::new(
            DEFAULT_HARD_WATERMARK_BYTES + 1,
            DEFAULT_HARD_WATERMARK_BYTES
        ),
        Err(DiskStreamCacheError::SoftExceedsHard { .. })
    ));
}
