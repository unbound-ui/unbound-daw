use super::{
    AspectPolicy, CacheBudgetConfig, CacheKey, CacheTier, ClipId, ClipPlacement, CodecDecodeTier,
    DecodePriority, DecodeScheduler, EvictionPolicy, FallbackResolution, FilmstripController,
    FilmstripError, FrameIndex, FrameRate, MediaId, PlaybackSpeed, SamplingMode, SamplingPlanner,
    SchedulerConfig, ThumbnailFrameCache, ThumbnailSize, TimeRangeUs, TrackId, VideoPixelFormat,
    VideoStreamDescriptor, ZoomLevelConfig,
};
use std::collections::BTreeSet;

fn make_keyframes(step: u64, total: u64) -> BTreeSet<u64> {
    let mut set = BTreeSet::new();
    let mut i = 0u64;
    while i < total {
        set.insert(i);
        i = i.saturating_add(step);
    }
    set
}

fn make_demo_stream(
    media_id: u64,
    total_frames: u64,
    gop: u64,
) -> Result<VideoStreamDescriptor, FilmstripError> {
    VideoStreamDescriptor::new(
        MediaId(media_id),
        FrameRate::fps_24(),
        total_frames,
        1920,
        1080,
        CodecDecodeTier::StandardGop,
        make_keyframes(gop, total_frames),
        FrameIndex(0),
        String::from("演示视频素材"),
    )
}

fn make_demo_zoom(pps_milli: u64) -> ZoomLevelConfig {
    ZoomLevelConfig {
        pixels_per_second_milli: pps_milli,
        track_height_px: 54,
        min_tile_width_px: 48,
        max_tile_width_px: 192,
        aspect_policy: AspectPolicy::FitContain,
        pixel_format: VideoPixelFormat::Rgba8,
        overscan_px: 160,
        gop_snap_window_frames: 6,
        max_slots_per_clip: 64,
        hysteresis_bps: 500,
    }
}

#[test]
fn frame_rate_and_time_range_roundtrip() -> Result<(), FilmstripError> {
    assert_eq!(
        FrameRate::new(0, 1, false),
        Err(FilmstripError::InvalidFrameRate { num: 0, den: 1 })
    );
    let fps = FrameRate::fps_24();
    let us_12 = fps.frame_to_us(FrameIndex(12));
    assert_eq!(us_12, 500_000);
    assert_eq!(fps.us_to_frame_floor(us_12), FrameIndex(12));
    assert_eq!(fps.us_to_frame_round(us_12 + 1000), FrameIndex(12));

    let range_a = TimeRangeUs::new(1_000_000, 5_000_000)?;
    let range_b = TimeRangeUs::new(3_000_000, 8_000_000)?;
    let overlap = range_a.intersection(range_b);
    assert_eq!(overlap, Some(TimeRangeUs::new(3_000_000, 5_000_000)?));
    assert_eq!(range_a.duration_us(), 4_000_000);
    assert!(range_a.contains(1_000_000));
    assert!(!range_a.contains(5_000_000));
    assert!(TimeRangeUs::new(500, 500).is_err());
    Ok(())
}

#[test]
fn pixel_format_and_tile_size_calculation() -> Result<(), FilmstripError> {
    let stream = make_demo_stream(1, 240, 24)?;
    let tile = stream.compute_tile_size(54, 48, 192, AspectPolicy::FitContain)?;
    assert_eq!(tile.width, 96);
    assert_eq!(tile.height, 54);
    assert_eq!(tile.byte_size(VideoPixelFormat::Rgba8), 96 * 54 * 4);
    assert_eq!(tile.byte_size(VideoPixelFormat::Rgb565), 96 * 54 * 2);
    assert_eq!(tile.byte_size(VideoPixelFormat::Yuv420p), 96 * 54 * 12 / 8);
    assert_eq!(
        VideoPixelFormat::from_code(1),
        Some(VideoPixelFormat::Rgba8)
    );
    assert_eq!(VideoPixelFormat::from_code(99), None);
    assert!(ThumbnailSize::new(0, 64).is_err());
    assert!(ThumbnailSize::new(5000, 64).is_err());
    Ok(())
}

#[test]
fn zoom_adaptive_sampling_modes_and_gop_snapping() -> Result<(), FilmstripError> {
    let stream = make_demo_stream(10, 2400, 24)?;
    let clip = ClipPlacement {
        clip_id: ClipId(100),
        track_id: TrackId(1),
        media_id: MediaId(10),
        timeline_range: TimeRangeUs::new(0, 20_000_000)?,
        media_in_us: 0,
        speed: PlaybackSpeed::normal(),
        hidden: false,
        selected: true,
    };
    let viewport = TimeRangeUs::new(0, 20_000_000)?;

    let zoom_tiny = make_demo_zoom(2_000);
    let plan_poster = SamplingPlanner::plan_clip(&clip, &stream, &zoom_tiny, viewport, None)?;
    assert_eq!(plan_poster.mode, SamplingMode::SinglePosterFrame);
    assert_eq!(plan_poster.slots.len(), 1);

    let zoom_far = make_demo_zoom(20_000);
    let plan_kf = SamplingPlanner::plan_clip(&clip, &stream, &zoom_far, viewport, None)?;
    assert_eq!(plan_kf.mode, SamplingMode::KeyframeOnly);
    assert!(plan_kf.slots.iter().all(|s| s.is_keyframe));

    let zoom_mid = make_demo_zoom(120_000);
    let plan_hybrid =
        SamplingPlanner::plan_clip(&clip, &stream, &zoom_mid, viewport, Some(2_000_000))?;
    assert_eq!(plan_hybrid.mode, SamplingMode::HybridGopSnapped);
    assert!(
        plan_hybrid
            .slots
            .iter()
            .any(|s| s.priority == DecodePriority::CriticalPlayhead)
    );

    let zoom_close = make_demo_zoom(4_000_000);
    let plan_dense = SamplingPlanner::plan_clip(
        &clip,
        &stream,
        &zoom_close,
        TimeRangeUs::new(0, 1_000_000)?,
        None,
    )?;
    assert_eq!(plan_dense.mode, SamplingMode::DenseFrameAccurate);
    assert_eq!(plan_dense.effective_stride_frames, 1);

    assert!(!SamplingPlanner::should_resample_zoom(
        100_000, 104_000, 500
    ));
    assert!(SamplingPlanner::should_resample_zoom(100_000, 110_000, 500));
    Ok(())
}

#[test]
fn hidden_clip_and_reverse_speed_mapping() -> Result<(), FilmstripError> {
    let stream = make_demo_stream(2, 480, 24)?;
    let hidden_clip = ClipPlacement {
        clip_id: ClipId(200),
        track_id: TrackId(1),
        media_id: MediaId(2),
        timeline_range: TimeRangeUs::new(0, 5_000_000)?,
        media_in_us: 0,
        speed: PlaybackSpeed::normal(),
        hidden: true,
        selected: false,
    };
    let zoom = make_demo_zoom(100_000);
    let plan = SamplingPlanner::plan_clip(
        &hidden_clip,
        &stream,
        &zoom,
        TimeRangeUs::new(0, 5_000_000)?,
        None,
    )?;
    assert!(plan.slots.is_empty());
    assert_eq!(plan.estimated_memory_bytes, 0);

    let reverse = PlaybackSpeed::new(-2, 1)?;
    assert!(reverse.is_reverse());
    let rev_clip = ClipPlacement {
        clip_id: ClipId(201),
        track_id: TrackId(1),
        media_id: MediaId(2),
        timeline_range: TimeRangeUs::new(1_000_000, 4_000_000)?,
        media_in_us: 10_000_000,
        speed: reverse,
        hidden: false,
        selected: false,
    };
    let mapped = rev_clip.timeline_to_media_us(2_000_000, stream.duration_us());
    assert_eq!(mapped, 8_000_000);
    assert!(PlaybackSpeed::new(0, 1).is_err());
    Ok(())
}

#[test]
fn cache_eviction_keyframe_retain_and_pinning() -> Result<(), FilmstripError> {
    let size = ThumbnailSize::new(64, 36)?;
    let entry_bytes = size.byte_size(VideoPixelFormat::Rgba8);
    let budget = CacheBudgetConfig {
        max_memory_bytes: entry_bytes * 3,
        soft_watermark_bps: 7_000,
        max_entries: 10,
        pinned_cap_bps: 5_000,
    };
    let mut cache = ThumbnailFrameCache::new(budget, EvictionPolicy::KeyframeRetainFirst)?;

    let k_kf = CacheKey::new(MediaId(1), FrameIndex(0), size, VideoPixelFormat::Rgba8);
    let k_p1 = CacheKey::new(MediaId(1), FrameIndex(1), size, VideoPixelFormat::Rgba8);
    let k_p2 = CacheKey::new(MediaId(1), FrameIndex(2), size, VideoPixelFormat::Rgba8);
    let k_p3 = CacheKey::new(MediaId(1), FrameIndex(3), size, VideoPixelFormat::Rgba8);

    cache.insert_ready(k_kf, CacheTier::HotViewport, 1000, true, 11)?;
    cache.pin(&k_kf)?;
    cache.insert_ready(k_p1, CacheTier::WarmOverscan, 1500, false, 12)?;
    cache.insert_ready(k_p2, CacheTier::WarmOverscan, 1500, false, 13)?;
    let report = cache.insert_ready(k_p3, CacheTier::HotViewport, 1500, false, 14)?;

    assert!(report.evicted_count >= 1);
    assert!(cache.all_entries().contains_key(&k_kf));
    assert!(!cache.all_entries().contains_key(&k_p1));

    let k_over = CacheKey::new(MediaId(1), FrameIndex(10), size, VideoPixelFormat::Rgba8);
    cache.insert_ready(k_over, CacheTier::HotViewport, 1000, false, 15)?;
    let pin_err = cache.pin(&k_over);
    assert!(pin_err.is_err());

    cache.unpin(&k_kf);
    assert_eq!(cache.stats().pinned_bytes, 0);
    let before_invalidate = cache.entry_count();
    assert!(before_invalidate >= 2);
    assert_eq!(cache.invalidate_media(MediaId(1)), before_invalidate);
    assert_eq!(cache.entry_count(), 0);
    assert_eq!(cache.current_bytes(), 0);
    Ok(())
}

#[test]
fn cache_fallback_resolution_hierarchy() -> Result<(), FilmstripError> {
    let stream = make_demo_stream(5, 240, 24)?;
    let size = ThumbnailSize::new(64, 36)?;
    let budget = CacheBudgetConfig {
        max_memory_bytes: 1024 * 1024,
        soft_watermark_bps: 8_000,
        max_entries: 64,
        pinned_cap_bps: 5_000,
    };
    let mut cache = ThumbnailFrameCache::new(budget, EvictionPolicy::TieredBudget)?;

    let k_poster = CacheKey::new(MediaId(5), FrameIndex(0), size, VideoPixelFormat::Rgba8);
    let k_kf24 = CacheKey::new(MediaId(5), FrameIndex(24), size, VideoPixelFormat::Rgba8);
    let k_target = CacheKey::new(MediaId(5), FrameIndex(30), size, VideoPixelFormat::Rgba8);

    assert_eq!(
        cache.lookup_with_fallback(k_target, &stream, 12),
        FallbackResolution::PlaceholderPending
    );

    cache.insert_ready(k_poster, CacheTier::ColdKeyframeIndex, 800, true, 100)?;
    assert_eq!(
        cache.lookup_with_fallback(k_target, &stream, 12),
        FallbackResolution::PosterFrame { key: k_poster }
    );

    cache.insert_ready(k_kf24, CacheTier::HotViewport, 900, true, 200)?;
    assert_eq!(
        cache.lookup_with_fallback(k_target, &stream, 12),
        FallbackResolution::SameGopKeyframe {
            key: k_kf24,
            distance_frames: 6
        }
    );

    cache.insert_ready(k_target, CacheTier::HotViewport, 1200, false, 300)?;
    assert_eq!(
        cache.lookup_with_fallback(k_target, &stream, 12),
        FallbackResolution::ExactHit { key: k_target }
    );
    Ok(())
}

#[test]
fn decode_scheduler_coalescing_priority_and_starvation_aging() -> Result<(), FilmstripError> {
    let config = SchedulerConfig {
        max_concurrent_decodes: 2,
        max_cost_budget_per_tick_us: 10_000,
        starvation_age_ticks: 2,
        max_queue_depth: 16,
    };
    let mut scheduler = DecodeScheduler::new(config)?;
    let size = ThumbnailSize::new(64, 36)?;
    let k_bg = CacheKey::new(MediaId(1), FrameIndex(0), size, VideoPixelFormat::Rgba8);
    let k_vis = CacheKey::new(MediaId(1), FrameIndex(24), size, VideoPixelFormat::Rgba8);
    let k_play = CacheKey::new(MediaId(1), FrameIndex(48), size, VideoPixelFormat::Rgba8);

    let r1 = scheduler.enqueue(
        k_bg,
        ClipId(1),
        DecodePriority::BackgroundKeyframe,
        0,
        true,
        2000,
    );
    let r2 = scheduler.enqueue(
        k_bg,
        ClipId(1),
        DecodePriority::VisibleFallback,
        0,
        true,
        2000,
    );
    assert_eq!(r1, r2);
    assert_eq!(scheduler.coalesced_count(), 1);

    scheduler.enqueue(
        k_vis,
        ClipId(1),
        DecodePriority::VisibleViewport,
        1_000_000,
        false,
        3000,
    );
    scheduler.enqueue(
        k_play,
        ClipId(1),
        DecodePriority::CriticalPlayhead,
        2_000_000,
        true,
        2000,
    );

    let batch = scheduler.pop_next_batch();
    assert_eq!(batch.dispatched.len(), 2);
    assert_eq!(batch.dispatched[0].key, k_play);
    assert_eq!(batch.dispatched[1].key, k_vis);

    let batch2 = scheduler.pop_next_batch();
    assert_eq!(batch2.dispatched.len(), 1);
    assert_eq!(batch2.dispatched[0].key, k_bg);
    assert_eq!(scheduler.dispatched_count(), 3);
    Ok(())
}

#[test]
fn controller_sync_complete_audit_and_manifest_roundtrip() -> Result<(), FilmstripError> {
    let budget = CacheBudgetConfig {
        max_memory_bytes: 2 * 1024 * 1024,
        soft_watermark_bps: 8_500,
        max_entries: 128,
        pinned_cap_bps: 5_000,
    };
    let sched = SchedulerConfig {
        max_concurrent_decodes: 4,
        max_cost_budget_per_tick_us: 20_000,
        starvation_age_ticks: 4,
        max_queue_depth: 64,
    };
    let mut ctrl = FilmstripController::new(budget, EvictionPolicy::TieredBudget, sched)?;
    let stream = make_demo_stream(42, 720, 24)?;
    ctrl.register_media(stream)?;
    ctrl.place_clip(ClipPlacement {
        clip_id: ClipId(7),
        track_id: TrackId(1),
        media_id: MediaId(42),
        timeline_range: TimeRangeUs::new(0, 10_000_000)?,
        media_in_us: 0,
        speed: PlaybackSpeed::normal(),
        hidden: false,
        selected: true,
    })?;

    let zoom = make_demo_zoom(120_000);
    let viewport = TimeRangeUs::new(0, 5_000_000)?;
    let sync1 = ctrl.sync_viewport(&zoom, viewport, Some(1_000_000), 12)?;
    assert!(!sync1.render_states.is_empty());
    assert!(sync1.enqueued_decodes > 0);
    assert!(sync1.placeholders > 0);

    while ctrl.scheduler().pending_count() > 0 {
        let batch = ctrl.scheduler_mut().pop_next_batch();
        for req in &batch.dispatched {
            ctrl.complete_decode(req, req.key.hash_fingerprint())?;
        }
    }

    let sync2 = ctrl.sync_viewport(&zoom, viewport, Some(1_000_000), 12)?;
    assert_eq!(sync2.exact_hits, sync2.render_states.len());
    assert_eq!(sync2.placeholders, 0);

    let audit = ctrl.audit();
    assert!(audit.ok);
    assert!(audit.total_bytes > 0);
    assert!(audit.hit_rate_bps > 0);

    let manifest = ctrl.encode_manifest();
    let decoded = FilmstripController::decode_manifest_entries(&manifest)?;
    assert_eq!(decoded.len(), ctrl.cache().entry_count());

    let tampered = manifest.replace("ENTRY|42|", "ENTRY|43|");
    assert!(matches!(
        FilmstripController::decode_manifest_entries(&tampered),
        Err(FilmstripError::ChecksumMismatch { .. })
    ));

    let msg = FilmstripError::CacheBudgetExceeded {
        requested_bytes: 100,
        max_bytes: 50,
    }
    .to_string();
    assert!(msg.contains("缓存预算不足"));
    Ok(())
}
