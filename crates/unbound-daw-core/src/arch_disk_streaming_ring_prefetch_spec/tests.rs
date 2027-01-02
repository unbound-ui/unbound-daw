use super::{
    DiskStreamError, DiskStreamingRingScheduler, PrefetchReason, RingPrefetchConfig, SlotState,
    TrackStreamSpec,
};

fn default_config() -> RingPrefetchConfig {
    RingPrefetchConfig {
        sample_rate_hz: 48_000,
        frames_per_block: 4_800,
        ring_slot_count: 8,
        low_watermark_ms: 200,
        target_watermark_ms: 400,
        io_bandwidth_bytes_per_sec: 10_000_000,
        scheduler_tick_ms: 10,
        loop_preload_blocks: 2,
        underrun_fade_out_frames: 64,
    }
}

fn stereo_f32_track(track_id: u64, total_frames: u64, priority_weight: u8) -> TrackStreamSpec {
    TrackStreamSpec {
        track_id,
        channels: 2,
        bytes_per_sample: 4,
        total_frames,
        priority_weight,
        muted: false,
    }
}

#[test]
fn test_config_and_track_validation_errors_in_chinese() {
    let mut bad_cfg = default_config();
    bad_cfg.sample_rate_hz = 0;
    let err = DiskStreamingRingScheduler::new(bad_cfg);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("采样率"));
    }

    let mut bad_slots = default_config();
    bad_slots.ring_slot_count = 1;
    assert!(DiskStreamingRingScheduler::new(bad_slots).is_err());

    let mut bad_water = default_config();
    bad_water.target_watermark_ms = 100;
    bad_water.low_watermark_ms = 200;
    assert!(DiskStreamingRingScheduler::new(bad_water).is_err());

    let mut bad_bw = default_config();
    bad_bw.io_bandwidth_bytes_per_sec = 0;
    let bw_err = DiskStreamingRingScheduler::new(bad_bw);
    assert!(matches!(bw_err, Err(DiskStreamError::IoBudgetInvalid(0))));
    if let Err(e) = bw_err {
        assert!(e.to_string().contains("带宽预算"));
    }

    let mut bad_loop_preload = default_config();
    bad_loop_preload.loop_preload_blocks = 12;
    assert!(DiskStreamingRingScheduler::new(bad_loop_preload).is_err());

    let scheduler_res = DiskStreamingRingScheduler::new(default_config());
    assert!(scheduler_res.is_ok());
    if let Ok(mut scheduler) = scheduler_res {
        assert_eq!(scheduler.config().block_duration_ms(), 100);
        assert_eq!(scheduler.config().tick_byte_budget(), 100_000);

        let mut bad_track = stereo_f32_track(1, 48_000, 10);
        bad_track.channels = 0;
        assert!(scheduler.register_track(bad_track).is_err());

        assert!(
            scheduler
                .register_track(stereo_f32_track(1, 48_000, 10))
                .is_ok()
        );
        let dup = scheduler.register_track(stereo_f32_track(1, 48_000, 10));
        assert!(matches!(dup, Err(DiskStreamError::TrackAlreadyExists(1))));
        if let Err(e) = dup {
            assert!(e.to_string().contains("重复"));
        }

        assert!(scheduler.unregister_track(1).is_ok());
        let missing = scheduler.unregister_track(99);
        assert!(matches!(missing, Err(DiskStreamError::TrackNotFound(99))));
        if let Err(e) = missing {
            assert!(e.to_string().contains("未找到音轨"));
        }
    }
}

#[test]
fn test_low_watermark_priority_sorted_by_remaining_playable_ms() {
    let mut cfg = default_config();
    cfg.io_bandwidth_bytes_per_sec = 4_000_000;
    cfg.scheduler_tick_ms = 10;

    let scheduler_res = DiskStreamingRingScheduler::new(cfg);
    assert!(scheduler_res.is_ok());
    if let Ok(mut scheduler) = scheduler_res {
        assert!(
            scheduler
                .register_track(stereo_f32_track(10, 480_000, 5))
                .is_ok()
        );
        assert!(
            scheduler
                .register_track(stereo_f32_track(20, 480_000, 5))
                .is_ok()
        );
        assert!(
            scheduler
                .register_track(stereo_f32_track(30, 480_000, 9))
                .is_ok()
        );

        assert!(scheduler.complete_prefetch(10, 0, 1, false).is_ok());
        assert!(scheduler.complete_prefetch(10, 1, 1, false).is_ok());
        assert!(scheduler.complete_prefetch(20, 0, 1, false).is_ok());

        let snap10 = scheduler.track_snapshot(10);
        let snap20 = scheduler.track_snapshot(20);
        let snap30 = scheduler.track_snapshot(30);
        if let (Ok(s10), Ok(s20), Ok(s30)) = (snap10, snap20, snap30) {
            assert_eq!(s10.remaining_playable_ms, 200);
            assert_eq!(s20.remaining_playable_ms, 100);
            assert_eq!(s30.remaining_playable_ms, 0);
        } else {
            assert!(false, "音轨快照查询失败");
        }

        let batch = scheduler.plan_prefetch_tick();
        assert_eq!(batch.tick_budget_bytes, 40_000);
        assert!(batch.throttled);
        assert_eq!(batch.dispatched.len(), 1);
        assert_eq!(batch.dispatched[0].track_id, 30);
        assert_eq!(batch.dispatched[0].remaining_playable_ms, 0);
        assert_eq!(batch.dispatched[0].reason, PrefetchReason::Warmup);
        assert!(batch.deferred_requests > 0);

        let metrics = scheduler.scheduler_metrics();
        assert_eq!(metrics.total_throttled_ticks, 1);
        assert_eq!(metrics.total_bytes_scheduled, 38_400);
    }
}

#[test]
fn test_io_bandwidth_budget_throttling_across_ticks() {
    let mut cfg = default_config();
    cfg.io_bandwidth_bytes_per_sec = 8_000_000;
    cfg.scheduler_tick_ms = 10;

    let scheduler_res = DiskStreamingRingScheduler::new(cfg);
    assert!(scheduler_res.is_ok());
    if let Ok(mut scheduler) = scheduler_res {
        assert!(
            scheduler
                .register_track(stereo_f32_track(1, 240_000, 10))
                .is_ok()
        );
        assert!(
            scheduler
                .register_track(stereo_f32_track(2, 240_000, 5))
                .is_ok()
        );

        let batch1 = scheduler.plan_prefetch_tick();
        assert_eq!(batch1.tick_budget_bytes, 80_000);
        assert_eq!(batch1.dispatched.len(), 2);
        assert_eq!(batch1.allocated_bytes, 76_800);
        assert!(batch1.throttled);
        assert_eq!(batch1.dispatched[0].track_id, 1);
        assert_eq!(batch1.dispatched[0].block_index, 0);
        assert_eq!(batch1.dispatched[1].track_id, 1);
        assert_eq!(batch1.dispatched[1].block_index, 1);

        for req in &batch1.dispatched {
            assert!(
                scheduler
                    .complete_prefetch(req.track_id, req.block_index, req.epoch, req.is_loop_mirror)
                    .is_ok()
            );
        }

        let batch2 = scheduler.plan_prefetch_tick();
        assert_eq!(batch2.dispatched.len(), 2);
        assert_eq!(batch2.dispatched[0].track_id, 2);
        assert_eq!(batch2.dispatched[0].block_index, 0);
        assert_eq!(batch2.dispatched[1].track_id, 2);
        assert_eq!(batch2.dispatched[1].block_index, 1);
    }
}

#[test]
fn test_instant_seek_invalidates_stale_slots_and_drops_late_completions() {
    let scheduler_res = DiskStreamingRingScheduler::new(default_config());
    assert!(scheduler_res.is_ok());
    if let Ok(mut scheduler) = scheduler_res {
        assert!(
            scheduler
                .register_track(stereo_f32_track(7, 480_000, 8))
                .is_ok()
        );

        let batch = scheduler.plan_prefetch_tick();
        assert!(!batch.dispatched.is_empty());
        let first_req = batch.dispatched[0].clone();
        assert!(
            scheduler
                .complete_prefetch(
                    first_req.track_id,
                    first_req.block_index,
                    first_req.epoch,
                    false
                )
                .is_ok()
        );

        let seek_err = scheduler.seek_playhead(999_999);
        assert!(matches!(
            seek_err,
            Err(DiskStreamError::InvalidSeekTarget { .. })
        ));
        if let Err(e) = seek_err {
            assert!(e.to_string().contains("跳转目标"));
        }

        let seek_plan_res = scheduler.seek_playhead(96_000);
        assert!(seek_plan_res.is_ok());
        if let Ok(plan) = seek_plan_res {
            assert_eq!(plan.new_epoch, 2);
            assert_eq!(plan.target_frame, 96_000);
            assert!(plan.invalidated_slots >= 1);
            assert_eq!(plan.urgent_requests.len(), 2);
            assert_eq!(plan.urgent_requests[0].block_index, 20);
            assert_eq!(plan.urgent_requests[1].block_index, 21);
            assert_eq!(plan.urgent_requests[0].reason, PrefetchReason::InstantSeek);
        }

        let stale_res = scheduler.complete_prefetch(7, 1, 1, false);
        assert_eq!(stale_res, Ok(false));
        assert_eq!(
            scheduler
                .scheduler_metrics()
                .total_stale_completions_dropped,
            1
        );

        let fresh_res = scheduler.complete_prefetch(7, 20, 2, false);
        assert_eq!(fresh_res, Ok(true));
        if let Ok(snap) = scheduler.track_snapshot(7) {
            assert_eq!(snap.epoch, 2);
            assert_eq!(snap.playhead_frame, 96_000);
            assert_eq!(snap.ready_block_count, 1);
            assert_eq!(snap.remaining_playable_ms, 100);
        } else {
            assert!(false, "跳转后音轨快照不可用");
        }
    }
}

#[test]
fn test_loop_wrap_double_buffer_preload_zero_underrun() {
    let scheduler_res = DiskStreamingRingScheduler::new(default_config());
    assert!(scheduler_res.is_ok());
    if let Ok(mut scheduler) = scheduler_res {
        assert!(
            scheduler
                .register_track(stereo_f32_track(3, 480_000, 6))
                .is_ok()
        );

        let bad_loop = scheduler.set_loop_region(24_000, 24_000, true);
        assert!(matches!(
            bad_loop,
            Err(DiskStreamError::InvalidLoopRange { .. })
        ));

        let preload_res = scheduler.set_loop_region(4_800, 14_400, true);
        assert!(preload_res.is_ok());
        if let Ok(plan) = preload_res {
            assert_eq!(plan.loop_start_block, 1);
            assert!(plan.staged_tracks.contains(&3));
            assert_eq!(plan.requests.len(), 2);
            for req in plan.requests {
                assert_eq!(req.reason, PrefetchReason::LoopWrapDoubleBuffer);
                assert!(req.is_loop_mirror);
                assert_eq!(
                    scheduler.complete_prefetch(req.track_id, req.block_index, req.epoch, true),
                    Ok(true)
                );
            }
        }
        assert!(scheduler.loop_region().is_some());

        let seek_res = scheduler.seek_playhead(9_600);
        assert!(seek_res.is_ok());
        assert_eq!(scheduler.complete_prefetch(3, 2, 2, false), Ok(true));

        let step_res = scheduler.advance_playback(7_200);
        assert!(step_res.is_ok());
        if let Ok(report) = step_res {
            assert!(report.loop_wrapped);
            assert_eq!(report.promoted_loop_blocks, 2);
            assert!(report.tracks_underrun.is_empty());
            assert_eq!(report.silent_frames_emitted, 0);
        }

        if let Ok(snap) = scheduler.track_snapshot(3) {
            assert_eq!(snap.playhead_frame, 7_200);
            assert!(!snap.in_silence_degradation);
            assert_eq!(snap.underrun_events, 0);
            assert_eq!(snap.loop_preload_count, 2);
        } else {
            assert!(false, "循环回绕后音轨快照不可用");
        }

        scheduler.clear_loop_region();
        assert!(scheduler.loop_region().is_none());
    }
}

#[test]
fn test_underrun_silence_degradation_and_recovery_statistics() {
    let scheduler_res = DiskStreamingRingScheduler::new(default_config());
    assert!(scheduler_res.is_ok());
    if let Ok(mut scheduler) = scheduler_res {
        assert!(
            scheduler
                .register_track(stereo_f32_track(1, 96_000, 10))
                .is_ok()
        );
        assert!(
            scheduler
                .register_track(stereo_f32_track(2, 96_000, 10))
                .is_ok()
        );
        assert!(scheduler.set_track_muted(2, true).is_ok());

        assert!(scheduler.advance_playback(0).is_err());

        let report1_res = scheduler.advance_playback(4_800);
        assert!(report1_res.is_ok());
        if let Ok(report1) = report1_res {
            assert_eq!(report1.tracks_played, 1);
            assert!(report1.tracks_underrun.contains(&1));
            assert!(!report1.tracks_underrun.contains(&2));
            assert_eq!(report1.silent_frames_emitted, 4_800);
            assert_eq!(report1.fade_out_frames_applied, 64);
        }

        let summary_degraded = scheduler.underrun_summary();
        assert_eq!(summary_degraded.total_underrun_events, 1);
        assert_eq!(summary_degraded.total_silent_frames, 4_800);
        assert!(summary_degraded.degraded_tracks.contains(&1));
        if let Some(stats) = summary_degraded.per_track.get(&1) {
            assert!(stats.in_silence_degradation);
            assert_eq!(stats.consecutive_underrun_blocks, 1);
            assert_eq!(stats.underrun_ratio_bps, 10_000);
        } else {
            assert!(false, "缺少音轨 1 的欠载统计");
        }

        assert_eq!(scheduler.complete_prefetch(1, 1, 1, false), Ok(true));
        let report2_res = scheduler.advance_playback(4_800);
        assert!(report2_res.is_ok());
        if let Ok(report2) = report2_res {
            assert!(report2.tracks_underrun.is_empty());
            assert_eq!(report2.silent_frames_emitted, 0);
        }

        let summary_recovered = scheduler.underrun_summary();
        assert!(summary_recovered.degraded_tracks.is_empty());
        if let Some(stats) = summary_recovered.per_track.get(&1) {
            assert!(!stats.in_silence_degradation);
            assert_eq!(stats.consecutive_underrun_blocks, 0);
            assert_eq!(stats.underrun_ratio_bps, 5_000);
        } else {
            assert!(false, "恢复后缺少音轨 1 的欠载统计");
        }
    }
}

#[test]
fn test_error_display_variants_and_slot_state_coverage() {
    let block_err = DiskStreamError::InvalidBlockRange {
        track_id: 4,
        block_index: 99,
        total_blocks: 10,
    };
    assert!(block_err.to_string().contains("总块数"));

    let cap_err = DiskStreamError::SlotCapacityExhausted {
        track_id: 4,
        ring_capacity: 8,
    };
    assert!(cap_err.to_string().contains("环形槽位容量"));

    let states = [
        SlotState::Empty,
        SlotState::Prefetching,
        SlotState::Ready,
        SlotState::Consumed,
        SlotState::Stale,
    ];
    assert_eq!(states.len(), 5);
    assert_ne!(states[0], states[2]);

    let scheduler_res = DiskStreamingRingScheduler::new(default_config());
    assert!(scheduler_res.is_ok());
    if let Ok(mut scheduler) = scheduler_res {
        assert!(
            scheduler
                .register_track(stereo_f32_track(4, 48_000, 5))
                .is_ok()
        );
        let oob = scheduler.complete_prefetch(4, 500, 1, false);
        assert!(matches!(
            oob,
            Err(DiskStreamError::InvalidBlockRange { .. })
        ));
    }
}
