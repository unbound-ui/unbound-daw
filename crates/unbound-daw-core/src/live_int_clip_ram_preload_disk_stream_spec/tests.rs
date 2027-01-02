use super::{
    ArbitrationThresholds, ClipArbitrationPolicy, ClipEvictionTier, ClipLoadMode, ClipPreloadSpec,
    ClipRamDiskArbiter, ClipRamDiskError, RingBufferHealth,
};

fn build_spec(
    clip_id: &str,
    track_id: &str,
    frame_count: u64,
    policy: ClipArbitrationPolicy,
    tier: ClipEvictionTier,
) -> ClipPreloadSpec {
    ClipPreloadSpec {
        clip_id: String::from(clip_id),
        track_id: String::from(track_id),
        sample_rate_hz: 48_000,
        channel_count: 2,
        bytes_per_sample: 4,
        frame_count,
        policy,
        tier,
        loop_enabled: true,
    }
}

#[test]
fn auto_threshold_selects_ram_for_short_clip_and_disk_for_long_clip() -> Result<(), ClipRamDiskError>
{
    let mut arbiter = ClipRamDiskArbiter::new(ArbitrationThresholds::default_live_stage())?;
    let short_clip = build_spec(
        "kick-loop",
        "drums",
        48_000 * 4,
        ClipArbitrationPolicy::AutoThreshold,
        ClipEvictionTier::ActivePlaying,
    );
    let long_clip = build_spec(
        "backing-stem",
        "backing",
        48_000 * 120,
        ClipArbitrationPolicy::AutoThreshold,
        ClipEvictionTier::StandbyScene,
    );

    let short_decision = arbiter.register_and_arbitrate(short_clip)?;
    let long_decision = arbiter.register_and_arbitrate(long_clip)?;

    assert_eq!(short_decision.mode, ClipLoadMode::RamFullPreload);
    assert!(short_decision.ring_buffer.is_none());
    assert_eq!(long_decision.mode, ClipLoadMode::DiskStreamRingBuffer);
    assert!(long_decision.ring_buffer.is_some());

    let summary = arbiter.summary();
    assert_eq!(summary.total_clips, 2);
    assert_eq!(summary.ram_clip_count, 1);
    assert_eq!(summary.disk_stream_clip_count, 1);
    Ok(())
}

#[test]
fn higher_tier_clip_evicts_standby_ram_clip_to_disk_stream() -> Result<(), ClipRamDiskError> {
    let mut thresholds = ArbitrationThresholds::default_live_stage();
    thresholds.global_ram_budget_bytes = 12 * 1024 * 1024;
    thresholds.per_track_ram_budget_bytes = 12 * 1024 * 1024;
    thresholds.reserve_ram_headroom_permille = 0;
    thresholds.ram_auto_max_bytes = 8 * 1024 * 1024;
    thresholds.ram_auto_max_duration_ms = 60_000;

    let mut arbiter = ClipRamDiskArbiter::new(thresholds)?;
    let standby = build_spec(
        "pad-standby",
        "synth",
        48_000 * 18,
        ClipArbitrationPolicy::AutoThreshold,
        ClipEvictionTier::StandbyScene,
    );
    let pinned = build_spec(
        "vocal-cue",
        "vox",
        48_000 * 18,
        ClipArbitrationPolicy::ForceRam,
        ClipEvictionTier::PinnedStage,
    );

    let d1 = arbiter.register_and_arbitrate(standby)?;
    assert_eq!(d1.mode, ClipLoadMode::RamFullPreload);

    let d2 = arbiter.register_and_arbitrate(pinned)?;
    assert_eq!(d2.mode, ClipLoadMode::RamFullPreload);
    assert_eq!(d2.evicted_clips, vec![String::from("pad-standby")]);

    let updated_standby = arbiter.get_decision("pad-standby");
    assert!(matches!(
        updated_standby,
        Some(d) if d.mode == ClipLoadMode::DiskStreamRingBuffer && d.demoted_from_ram
    ));
    let summary = arbiter.summary();
    assert!(summary.demoted_clip_ids.contains("pad-standby"));
    assert!(summary.pinned_clip_ids.contains("vocal-cue"));
    Ok(())
}

#[test]
fn ring_buffer_health_transitions_follow_watermarks() -> Result<(), ClipRamDiskError> {
    let mut arbiter = ClipRamDiskArbiter::new(ArbitrationThresholds::default_live_stage())?;
    let stem = build_spec(
        "ambience-long",
        "fx",
        48_000 * 90,
        ClipArbitrationPolicy::ForceDiskStream,
        ClipEvictionTier::ActivePlaying,
    );
    let decision = arbiter.register_and_arbitrate(stem)?;
    let rb = match decision.ring_buffer {
        Some(plan) => plan,
        None => {
            return Err(ClipRamDiskError::InvalidRingBufferConfig {
                reason: "预期应存在环形缓冲计划",
            });
        }
    };

    assert_eq!(
        arbiter.evaluate_stream_health("ambience-long", 0)?,
        RingBufferHealth::Underrun
    );
    assert_eq!(
        arbiter.evaluate_stream_health(
            "ambience-long",
            rb.underrun_threshold_bytes.saturating_sub(1)
        )?,
        RingBufferHealth::UnderrunRisk
    );
    assert_eq!(
        arbiter.evaluate_stream_health("ambience-long", rb.underrun_threshold_bytes)?,
        RingBufferHealth::LowPrefill
    );
    assert_eq!(
        arbiter.evaluate_stream_health("ambience-long", rb.prefill_target_bytes)?,
        RingBufferHealth::Healthy
    );
    Ok(())
}

#[test]
fn force_ram_returns_budget_error_and_auto_demotes_when_full() -> Result<(), ClipRamDiskError> {
    let mut thresholds = ArbitrationThresholds::default_live_stage();
    thresholds.global_ram_budget_bytes = 4 * 1024 * 1024;
    thresholds.per_track_ram_budget_bytes = 2 * 1024 * 1024;
    thresholds.reserve_ram_headroom_permille = 0;

    let mut arbiter = ClipRamDiskArbiter::new(thresholds)?;
    let force_clip = build_spec(
        "huge-force",
        "drums",
        48_000 * 10,
        ClipArbitrationPolicy::ForceRam,
        ClipEvictionTier::PinnedStage,
    );
    let err = arbiter.register_and_arbitrate(force_clip);
    assert!(matches!(
        err,
        Err(ClipRamDiskError::TrackBudgetExceeded { .. })
    ));

    let auto_clip = build_spec(
        "huge-auto",
        "drums",
        48_000 * 10,
        ClipArbitrationPolicy::AutoThreshold,
        ClipEvictionTier::StandbyScene,
    );
    let decision = arbiter.register_and_arbitrate(auto_clip)?;
    assert_eq!(decision.mode, ClipLoadMode::DiskStreamRingBuffer);
    assert!(decision.demoted_from_ram);
    Ok(())
}

#[test]
fn storage_throughput_limit_rejects_excess_streaming() -> Result<(), ClipRamDiskError> {
    let mut thresholds = ArbitrationThresholds::default_live_stage();
    thresholds.disk_bandwidth_budget_bps = 400_000;

    let mut arbiter = ClipRamDiskArbiter::new(thresholds)?;
    let first = build_spec(
        "stream-1",
        "track-a",
        48_000 * 60,
        ClipArbitrationPolicy::ForceDiskStream,
        ClipEvictionTier::ActivePlaying,
    );
    let second = build_spec(
        "stream-2",
        "track-b",
        48_000 * 60,
        ClipArbitrationPolicy::ForceDiskStream,
        ClipEvictionTier::ActivePlaying,
    );

    let ok_decision = arbiter.register_and_arbitrate(first)?;
    assert_eq!(ok_decision.mode, ClipLoadMode::DiskStreamRingBuffer);

    let err = arbiter.register_and_arbitrate(second);
    assert!(matches!(
        err,
        Err(ClipRamDiskError::StorageThroughputInsufficient { .. })
    ));
    Ok(())
}

#[test]
fn remove_clip_releases_ram_and_bandwidth_accounting() -> Result<(), ClipRamDiskError> {
    let mut arbiter = ClipRamDiskArbiter::new(ArbitrationThresholds::default_live_stage())?;
    let ram_clip = build_spec(
        "snare-one-shot",
        "drums",
        48_000 * 2,
        ClipArbitrationPolicy::AutoThreshold,
        ClipEvictionTier::ActivePlaying,
    );
    let disk_clip = build_spec(
        "crowd-bed",
        "fx",
        48_000 * 60,
        ClipArbitrationPolicy::ForceDiskStream,
        ClipEvictionTier::StandbyScene,
    );

    arbiter.register_and_arbitrate(ram_clip)?;
    arbiter.register_and_arbitrate(disk_clip)?;
    assert_eq!(arbiter.summary().total_clips, 2);

    arbiter.remove_clip("snare-one-shot")?;
    arbiter.remove_clip("crowd-bed")?;

    let summary = arbiter.summary();
    assert_eq!(summary.total_clips, 0);
    assert_eq!(summary.total_ram_reserved_bytes, 0);
    assert_eq!(summary.total_stream_bandwidth_bps, 0);
    assert!(summary.track_ram_usage.is_empty());
    Ok(())
}

#[test]
fn validation_rejects_invalid_thresholds_and_audio_formats() {
    let mut bad_thresholds = ArbitrationThresholds::default_live_stage();
    bad_thresholds.underrun_watermark_permille = bad_thresholds.prefill_watermark_permille;
    let err = ClipRamDiskArbiter::new(bad_thresholds);
    assert!(matches!(
        err,
        Err(ClipRamDiskError::InvalidRingBufferConfig { .. })
    ));

    let mut bad_spec = build_spec(
        "zero-rate",
        "drums",
        100,
        ClipArbitrationPolicy::AutoThreshold,
        ClipEvictionTier::StandbyScene,
    );
    bad_spec.sample_rate_hz = 0;
    assert!(matches!(
        bad_spec.validate(),
        Err(ClipRamDiskError::InvalidAudioFormat { .. })
    ));
}
