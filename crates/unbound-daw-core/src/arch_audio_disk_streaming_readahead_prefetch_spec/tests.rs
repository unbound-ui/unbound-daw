use super::*;

fn sample_config() -> PrefetchConfig {
    PrefetchConfig {
        sample_rate_hz: 48_000,
        block_frames: 4096,
        max_pool_bytes: 1024 * 1024,
        max_inflight_reads: 8,
        low_watermark_permille: 300,
        high_watermark_permille: 850,
        disk_tier: DiskTier::Nvme,
        loop_enabled: false,
        loop_start_frame: 0,
        loop_end_frame: 0,
        playback_rate_permille: 1000,
        bytes_per_sample: 4,
    }
}

fn sample_track(track_id: u64, priority: TrackPriority) -> TrackStreamSpec {
    TrackStreamSpec {
        track_id,
        channels: 2,
        priority,
        muted: false,
        soloed: false,
        clip_start_frame: 0,
        clip_end_frame: 4096 * 64,
    }
}

#[test]
fn config_validation_rejects_invalid_values() {
    let mut cfg = sample_config();
    cfg.sample_rate_hz = 0;
    assert!(matches!(
        ReadaheadPrefetchScheduler::new(cfg),
        Err(PrefetchError::InvalidConfig(_))
    ));

    let mut cfg = sample_config();
    cfg.block_frames = 300;
    assert!(matches!(
        ReadaheadPrefetchScheduler::new(cfg),
        Err(PrefetchError::InvalidConfig(_))
    ));

    let mut cfg = sample_config();
    cfg.bytes_per_sample = 5;
    assert!(matches!(
        ReadaheadPrefetchScheduler::new(cfg),
        Err(PrefetchError::InvalidConfig(_))
    ));

    let mut cfg = sample_config();
    cfg.high_watermark_permille = 200;
    assert!(matches!(
        ReadaheadPrefetchScheduler::new(cfg),
        Err(PrefetchError::InvalidConfig(_))
    ));

    let mut cfg = sample_config();
    cfg.loop_enabled = true;
    cfg.loop_start_frame = 8192;
    cfg.loop_end_frame = 4096;
    assert!(matches!(
        ReadaheadPrefetchScheduler::new(cfg),
        Err(PrefetchError::InvalidWindow { .. })
    ));

    let mut cfg = sample_config();
    cfg.playback_rate_permille = 9000;
    assert!(matches!(
        ReadaheadPrefetchScheduler::new(cfg),
        Err(PrefetchError::InvalidPlaybackRate(9000))
    ));

    let cfg = sample_config();
    assert!(cfg.low_watermark_bytes() > 0);
    assert!(cfg.block_bytes(0).is_err());
    assert!(DiskTier::Ssd.recommended_max_inflight() > DiskTier::Hdd.recommended_max_inflight());
    assert!(DiskTier::NetworkShare.seek_penalty_weight() > DiskTier::Nvme.seek_penalty_weight());
    assert_eq!(
        sample_config().lookahead_blocks_for(TrackPriority::Normal, StreamDirection::Paused),
        1
    );
}

#[test]
fn error_display_messages_are_chinese() {
    let errors = [
        PrefetchError::InvalidConfig("测试".to_string()),
        PrefetchError::TrackNotFound(7),
        PrefetchError::DuplicateTrack(9),
        PrefetchError::InvalidWindow {
            start_frame: 100,
            end_frame: 50,
        },
        PrefetchError::BufferPoolExhausted {
            required_bytes: 2048,
            available_bytes: 512,
        },
        PrefetchError::InvalidPlaybackRate(-9999),
        PrefetchError::SlotNotFound {
            track_id: 1,
            block_index: 2,
        },
        PrefetchError::ArithmeticOverflow,
    ];
    for err in errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn prioritizes_critical_and_near_playhead_reads() {
    let mut scheduler = match ReadaheadPrefetchScheduler::new(sample_config()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        scheduler
            .register_track(sample_track(1, TrackPriority::Background))
            .is_ok()
    );
    assert!(
        scheduler
            .register_track(sample_track(2, TrackPriority::Critical))
            .is_ok()
    );
    assert!(matches!(
        scheduler.register_track(sample_track(2, TrackPriority::Normal)),
        Err(PrefetchError::DuplicateTrack(2))
    ));

    let report = match scheduler.schedule_tick() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.tick, 1);
    assert_eq!(report.issued_reads, 8);
    assert!(report.has_critical_risk());
    assert!(report.utilization_permille() > 0);
    let first_issue = report
        .actions
        .iter()
        .find(|a| a.kind == PrefetchActionKind::IssueRead);
    assert_eq!(
        first_issue.map(|a| (a.track_id, a.block_index)),
        Some((2, 0))
    );
    assert_eq!(scheduler.slot_state(2, 0), Some(BlockState::Queued));
    assert_eq!(scheduler.current_tick(), 1);
    assert!(scheduler.snapshot_pool_bytes() > 0);
}

#[test]
fn solo_and_mute_control_active_tracks() {
    let mut scheduler = match ReadaheadPrefetchScheduler::new(sample_config()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        scheduler
            .register_track(sample_track(10, TrackPriority::Normal))
            .is_ok()
    );
    assert!(
        scheduler
            .register_track(sample_track(20, TrackPriority::Normal))
            .is_ok()
    );
    assert!(scheduler.set_track_mute(10, true).is_ok());
    assert!(scheduler.set_track_solo(20, true).is_ok());
    assert!(
        scheduler
            .set_track_priority(20, TrackPriority::High)
            .is_ok()
    );
    assert!(matches!(
        scheduler.set_track_mute(999, true),
        Err(PrefetchError::TrackNotFound(999))
    ));

    let active = scheduler.active_track_ids();
    assert!(!active.contains(&10));
    assert!(active.contains(&20));

    let report = match scheduler.schedule_tick() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.skipped_muted_tracks, 1);
    assert!(
        report
            .actions
            .iter()
            .any(|a| a.kind == PrefetchActionKind::SkipMuted && a.track_id == 10)
    );
    assert!(scheduler.remove_track(10).is_ok());
    assert!(matches!(
        scheduler.remove_track(10),
        Err(PrefetchError::TrackNotFound(10))
    ));
}

#[test]
fn ready_hold_promote_and_pin_lifecycle() {
    let mut scheduler = match ReadaheadPrefetchScheduler::new(sample_config()) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        scheduler
            .register_track(sample_track(1, TrackPriority::High))
            .is_ok()
    );
    assert!(scheduler.schedule_tick().is_ok());
    assert!(scheduler.mark_block_ready(1, 0).is_ok());
    assert_eq!(scheduler.slot_state(1, 0), Some(BlockState::Ready));
    assert!(scheduler.pin_slot(1, 0).is_ok());
    assert_eq!(scheduler.slot_state(1, 0), Some(BlockState::Pinned));

    let report = match scheduler.schedule_tick() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        report
            .actions
            .iter()
            .any(|a| a.kind == PrefetchActionKind::HoldReady && a.block_index == 0)
    );
    assert!(
        report
            .actions
            .iter()
            .any(|a| a.kind == PrefetchActionKind::PromoteUrgent && a.block_index == 1)
    );

    assert!(scheduler.unpin_slot(1, 0).is_ok());
    assert_eq!(scheduler.slot_state(1, 0), Some(BlockState::Ready));
    assert!(matches!(
        scheduler.pin_slot(1, 999),
        Err(PrefetchError::SlotNotFound {
            track_id: 1,
            block_index: 999
        })
    ));
}

#[test]
fn seek_cancels_stale_inflight_and_evicts_cold_blocks() {
    let mut cfg = sample_config();
    cfg.block_frames = 4096;
    cfg.max_pool_bytes = 4096 * 2 * 4 * 3;
    cfg.high_watermark_permille = 1000;
    cfg.max_inflight_reads = 8;

    let mut scheduler = match ReadaheadPrefetchScheduler::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        scheduler
            .register_track(sample_track(1, TrackPriority::Normal))
            .is_ok()
    );

    let first = match scheduler.schedule_tick() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(first.issued_reads, 3);
    assert!(scheduler.mark_block_ready(1, 0).is_ok());
    assert!(scheduler.mark_block_ready(1, 1).is_ok());

    let prev_rev = scheduler.current_revision();
    scheduler.seek(4096 * 20);
    assert_eq!(scheduler.current_revision(), prev_rev + 1);

    let second = match scheduler.schedule_tick() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(second.cancelled_stale, 1);
    assert!(second.evicted_blocks >= 1);
    assert!(
        second
            .actions
            .iter()
            .any(|a| a.kind == PrefetchActionKind::CancelStale)
    );
    assert!(
        second
            .actions
            .iter()
            .any(|a| a.kind == PrefetchActionKind::EvictCold)
    );
    assert_eq!(scheduler.slot_state(1, 20), Some(BlockState::Queued));
}

#[test]
fn reverse_and_loop_wrap_targets_are_computed() {
    let mut cfg = sample_config();
    cfg.loop_enabled = true;
    cfg.loop_start_frame = 4096 * 2;
    cfg.loop_end_frame = 4096 * 5;
    cfg.disk_tier = DiskTier::Nvme;

    let mut scheduler = match ReadaheadPrefetchScheduler::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let track = sample_track(1, TrackPriority::Normal);
    assert!(scheduler.register_track(track.clone()).is_ok());

    scheduler.seek(4096 * 4);
    let forward_targets = scheduler.compute_target_blocks(&track, false);
    assert!(forward_targets.iter().any(|(b, _)| *b == 4));
    assert!(forward_targets.iter().any(|(b, _)| *b == 2));

    scheduler.set_direction(StreamDirection::Reverse);
    scheduler.seek(4096 * 2);
    let reverse_targets = scheduler.compute_target_blocks(&track, false);
    assert!(reverse_targets.iter().any(|(b, _)| *b == 2));
    assert!(reverse_targets.iter().any(|(b, _)| *b == 4));
}

#[test]
fn pinned_full_pool_reports_exhausted_for_block_zero() {
    let mut cfg = sample_config();
    cfg.block_frames = 4096;
    cfg.max_pool_bytes = 4096 * 2 * 4;
    cfg.high_watermark_permille = 1000;

    let mut scheduler = match ReadaheadPrefetchScheduler::new(cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(
        scheduler
            .register_track(sample_track(1, TrackPriority::Normal))
            .is_ok()
    );
    assert!(scheduler.schedule_tick().is_ok());
    assert!(scheduler.mark_block_ready(1, 0).is_ok());
    assert!(scheduler.pin_slot(1, 0).is_ok());

    scheduler.seek(4096 * 10);
    let res = scheduler.schedule_tick();
    assert!(matches!(
        res,
        Err(PrefetchError::BufferPoolExhausted { .. })
    ));
}
