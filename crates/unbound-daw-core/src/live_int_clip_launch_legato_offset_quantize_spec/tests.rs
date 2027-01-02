use super::{
    ClipLaunchError, ClipLaunchMode, ClipLaunchScheduler, ClipPlayState, ClipSpec, LaunchEventKind,
    LaunchQuantization, LegatoAnchorMode, MusicalGrid, QueueOverflowPolicy, SchedulerConfig,
};

fn default_grid() -> MusicalGrid {
    match MusicalGrid::new(960, 4, 4) {
        Ok(grid) => grid,
        Err(err) => core::hint::black_box({
            assert!(false, "初始化默认节拍网格失败：{err}");
            MusicalGrid {
                ppq: 960,
                beats_per_bar: 4,
                beat_unit: 4,
            }
        }),
    }
}

fn default_config() -> SchedulerConfig {
    SchedulerConfig {
        grid: default_grid(),
        global_quantization: LaunchQuantization::OneBar,
        default_anchor_mode: LegatoAnchorMode::FromTrackPlayhead,
        max_queue_entries: 16,
        overflow_policy: QueueOverflowPolicy::ReplaceSameTrack,
        preserve_legato_on_stop_cancel: true,
    }
}

fn make_clip(
    clip_id: u64,
    track_id: u64,
    length_ticks: u64,
    loop_enabled: bool,
    legato_enabled: bool,
) -> ClipSpec {
    ClipSpec {
        clip_id,
        track_id,
        length_ticks,
        start_marker_ticks: 0,
        loop_start_ticks: 0,
        loop_end_ticks: length_ticks,
        loop_enabled,
        launch_mode: ClipLaunchMode::Trigger,
        legato_enabled,
        quantization: None,
        crossfade_samples: 128,
    }
}

#[test]
fn grid_validation_and_quantization_boundaries() {
    let err_ppq = MusicalGrid::new(0, 4, 4);
    assert!(matches!(err_ppq, Err(ClipLaunchError::InvalidPpq(0))));
    if let Err(err) = err_ppq {
        assert!(err.to_string().contains("无效的每四分音符刻度数"));
    }

    let err_sig = MusicalGrid::new(960, 4, 3);
    assert!(matches!(
        err_sig,
        Err(ClipLaunchError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3
        })
    ));

    let grid = default_grid();
    assert_eq!(grid.ticks_per_beat(), Ok(960));
    assert_eq!(grid.ticks_per_bar(), Ok(3840));
    assert_eq!(
        grid.next_quantized_tick(0, LaunchQuantization::OneBar),
        Ok(0)
    );
    assert_eq!(
        grid.next_quantized_tick(1, LaunchQuantization::OneBar),
        Ok(3840)
    );
    assert_eq!(
        grid.next_quantized_tick(1000, LaunchQuantization::QuarterNote),
        Ok(1920)
    );
    assert_eq!(
        grid.next_quantized_tick(1000, LaunchQuantization::None),
        Ok(1000)
    );
    assert_eq!(LaunchQuantization::OneBar.label_zh(), "一小节");
}

#[test]
fn clip_spec_validation_and_loop_wrap() {
    let mut bad_loop = make_clip(1, 10, 3840, true, true);
    bad_loop.loop_start_ticks = 2000;
    bad_loop.loop_end_ticks = 1000;
    assert!(matches!(
        bad_loop.validate(),
        Err(ClipLaunchError::InvalidLoopBounds { clip_id: 1, .. })
    ));

    let mut bad_start = make_clip(2, 10, 3840, true, true);
    bad_start.start_marker_ticks = 3840;
    assert!(matches!(
        bad_start.validate(),
        Err(ClipLaunchError::InvalidStartMarker { clip_id: 2, .. })
    ));

    let mut clip = make_clip(3, 10, 7680, true, true);
    clip.loop_start_ticks = 1920;
    clip.loop_end_ticks = 5760;
    assert_eq!(clip.loop_length_ticks(), 3840);
    assert_eq!(clip.wrap_position(1000), Some((1000, false)));
    assert_eq!(clip.wrap_position(5760), Some((1920, true)));
    assert_eq!(clip.wrap_position(6760), Some((2920, true)));

    let oneshot = make_clip(4, 10, 1920, false, false);
    assert_eq!(oneshot.wrap_position(1919), Some((1919, false)));
    assert_eq!(oneshot.wrap_position(1920), None);
}

#[test]
fn legato_handoff_from_track_playhead_wraps_correctly() {
    let mut sched = match ClipLaunchScheduler::new(default_config()) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建调度器失败：{err}");
            return;
        }
    };

    let clip_a = make_clip(101, 1, 7680, true, true);
    let mut clip_b = make_clip(102, 1, 3840, true, true);
    clip_b.loop_start_ticks = 0;
    clip_b.loop_end_ticks = 3840;
    clip_b.quantization = Some(LaunchQuantization::QuarterNote);

    assert_eq!(sched.register_clip(clip_a), Ok(()));
    assert_eq!(sched.register_clip(clip_b), Ok(()));

    let req_a = sched.request_launch(101, None);
    assert!(req_a.is_ok());
    let events_start = sched.advance_to(0);
    assert!(events_start.is_ok());

    let _ = sched.advance_to(5000);
    let track_before = sched.track_state(1);
    assert_eq!(track_before.map(|t| t.clip_playhead_ticks), Some(5000));

    let req_b = sched.request_launch(102, Some(LegatoAnchorMode::FromTrackPlayhead));
    assert!(req_b.is_ok());
    if let Ok(entry) = req_b {
        assert_eq!(entry.scheduled_tick, 5760);
    }

    let events_handoff = sched.advance_to(5760);
    assert!(events_handoff.is_ok());
    if let Ok(events) = events_handoff {
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].kind, LaunchEventKind::LegatoHandoff);
        assert_eq!(events[0].resolved_offset_ticks, Some(1920));
    }

    let track_after = sched.track_state(1);
    assert_eq!(track_after.map(|t| t.active_clip_id), Some(Some(102)));
    assert_eq!(track_after.map(|t| t.clip_playhead_ticks), Some(1920));
    assert_eq!(track_after.map(|t| t.state), Some(ClipPlayState::Playing));
    assert_eq!(sched.verify_invariants(), Ok(()));
}

#[test]
fn global_transport_and_bar_phase_anchors() {
    let mut sched = match ClipLaunchScheduler::new(default_config()) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建调度器失败：{err}");
            return;
        }
    };

    let mut clip = make_clip(201, 2, 3840, true, true);
    clip.quantization = Some(LaunchQuantization::QuarterNote);
    assert_eq!(sched.register_clip(clip.clone()), Ok(()));

    let _ = sched.advance_to(4800);
    let plan_global =
        sched.resolve_legato_offset(&clip, LegatoAnchorMode::FromGlobalTransport, 5760);
    assert!(plan_global.is_ok());
    if let Ok(plan) = plan_global {
        assert_eq!(plan.resolved_start_offset_ticks, 1920);
        assert!(plan.wrapped_into_loop);
    }

    let plan_phase =
        sched.resolve_legato_offset(&clip, LegatoAnchorMode::FromRelativeBarPhase, 8640);
    assert!(plan_phase.is_ok());
    if let Ok(plan) = plan_phase {
        assert_eq!(plan.resolved_start_offset_ticks, 960);
        assert!(!plan.wrapped_into_loop);
    }
}

#[test]
fn queue_overflow_policies_and_cancel() {
    let mut cfg = default_config();
    cfg.max_queue_entries = 2;
    cfg.overflow_policy = QueueOverflowPolicy::RejectNew;
    let mut sched = match ClipLaunchScheduler::new(cfg) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建调度器失败：{err}");
            return;
        }
    };

    assert_eq!(
        sched.register_clip(make_clip(1, 1, 3840, true, true)),
        Ok(())
    );
    assert_eq!(
        sched.register_clip(make_clip(2, 1, 3840, true, true)),
        Ok(())
    );
    assert_eq!(
        sched.register_clip(make_clip(3, 2, 3840, true, true)),
        Ok(())
    );
    assert_eq!(
        sched.register_clip(make_clip(4, 3, 3840, true, true)),
        Ok(())
    );

    assert!(sched.request_launch(1, None).is_ok());
    let dup = sched.request_launch(2, None);
    assert!(matches!(
        dup,
        Err(ClipLaunchError::TrackAlreadyQueued {
            track_id: 1,
            existing_clip_id: 1
        })
    ));

    assert!(sched.request_launch(3, None).is_ok());
    let full = sched.request_launch(4, None);
    assert!(matches!(
        full,
        Err(ClipLaunchError::QueueFull { capacity: 2 })
    ));
    assert_eq!(sched.summary().queued_entries, 2);

    assert!(sched.cancel_track_queue(1).is_some());
    assert_eq!(sched.summary().queued_entries, 1);
    assert_eq!(sched.cancel_all_queued(), 1);
    assert_eq!(sched.summary().queued_entries, 0);
    assert_eq!(sched.verify_invariants(), Ok(()));
}

#[test]
fn replace_oldest_evicts_first_entry() {
    let mut cfg = default_config();
    cfg.max_queue_entries = 2;
    cfg.overflow_policy = QueueOverflowPolicy::ReplaceOldest;
    let mut sched = match ClipLaunchScheduler::new(cfg) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建调度器失败：{err}");
            return;
        }
    };

    assert_eq!(
        sched.register_clip(make_clip(10, 1, 3840, true, true)),
        Ok(())
    );
    assert_eq!(
        sched.register_clip(make_clip(20, 2, 3840, true, true)),
        Ok(())
    );
    assert_eq!(
        sched.register_clip(make_clip(30, 3, 3840, true, true)),
        Ok(())
    );

    assert!(sched.request_launch(10, None).is_ok());
    assert!(sched.request_launch(20, None).is_ok());
    assert!(sched.request_launch(30, None).is_ok());

    assert!(sched.queued_for_track(1).is_none());
    assert!(sched.queued_for_track(2).is_some());
    assert!(sched.queued_for_track(3).is_some());
    assert_eq!(sched.verify_invariants(), Ok(()));
}

#[test]
fn stop_request_and_non_looping_auto_stop() {
    let mut sched = match ClipLaunchScheduler::new(default_config()) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "创建调度器失败：{err}");
            return;
        }
    };

    let oneshot = make_clip(301, 5, 1920, false, false);
    assert_eq!(sched.register_clip(oneshot), Ok(()));
    assert!(sched.request_launch(301, None).is_ok());
    let _ = sched.advance_to(0);
    assert_eq!(
        sched.track_state(5).map(|t| t.state),
        Some(ClipPlayState::Playing)
    );
    let _ = sched.advance_to(2000);
    assert_eq!(
        sched.track_state(5).map(|t| t.state),
        Some(ClipPlayState::Stopped)
    );

    let looped = make_clip(302, 6, 3840, true, true);
    assert_eq!(sched.register_clip(looped), Ok(()));
    let _ = sched.request_launch(302, None);
    let _ = sched.advance_to(3840);
    assert_eq!(
        sched.track_state(6).map(|t| t.state),
        Some(ClipPlayState::Playing)
    );

    let stop_req = sched.request_track_stop(6, Some(LaunchQuantization::QuarterNote));
    assert!(stop_req.is_ok());
    assert_eq!(
        sched.track_state(6).map(|t| t.state),
        Some(ClipPlayState::Stopping)
    );
    let _ = sched.advance_to(4800);
    assert_eq!(
        sched.track_state(6).map(|t| t.state),
        Some(ClipPlayState::Stopped)
    );

    let reg = sched.advance_to(4000);
    assert!(matches!(
        reg,
        Err(ClipLaunchError::TransportRegression {
            previous_tick: 4800,
            current_tick: 4000
        })
    ));
}
