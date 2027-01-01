use super::{
    CancelQueuePolicy, CancelReason, LaunchTimingKind, LegatoMode, QuantizeGrid, SceneLaunchConfig,
    SceneLaunchQueue, SceneQuantizeError, align_launch_tick, align_with_config, compute_bar_ticks,
    compute_legato_offset, effective_grid, grid_interval_ticks,
};

#[test]
fn effective_grid_prefers_scene_override() {
    assert_eq!(
        effective_grid(QuantizeGrid::OneBar, None),
        QuantizeGrid::OneBar
    );
    assert_eq!(
        effective_grid(QuantizeGrid::OneBar, Some(QuantizeGrid::QuarterNote)),
        QuantizeGrid::QuarterNote
    );
    assert_eq!(
        effective_grid(QuantizeGrid::FourBars, Some(QuantizeGrid::Immediate)),
        QuantizeGrid::Immediate
    );
}

#[test]
fn bar_and_grid_intervals_for_standard_meters() {
    assert_eq!(compute_bar_ticks(960, 4, 4), Ok(3840));
    assert_eq!(compute_bar_ticks(960, 3, 4), Ok(2880));
    assert_eq!(compute_bar_ticks(960, 6, 8), Ok(2880));
    assert_eq!(
        grid_interval_ticks(QuantizeGrid::EighthNote, 960, 4, 4),
        Ok(480)
    );
    assert_eq!(
        grid_interval_ticks(QuantizeGrid::QuarterNote, 960, 4, 4),
        Ok(960)
    );
    assert_eq!(
        grid_interval_ticks(QuantizeGrid::HalfNote, 960, 4, 4),
        Ok(1920)
    );
    assert_eq!(
        grid_interval_ticks(QuantizeGrid::TwoBars, 960, 4, 4),
        Ok(7680)
    );
    assert_eq!(
        grid_interval_ticks(QuantizeGrid::FourBars, 960, 4, 4),
        Ok(15360)
    );
    assert_eq!(
        grid_interval_ticks(QuantizeGrid::EightBars, 960, 4, 4),
        Ok(30720)
    );
    assert_eq!(
        grid_interval_ticks(QuantizeGrid::CustomTicks(1200), 960, 4, 4),
        Ok(1200)
    );
}

#[test]
fn grace_window_handles_exact_late_early_and_wait() {
    let exact = align_launch_tick(3840, QuantizeGrid::OneBar, 3840, 120);
    assert_eq!(
        exact,
        Ok(super::LaunchAlignment {
            requested_tick: 3840,
            launch_tick: 3840,
            interval_ticks: 3840,
            wait_ticks: 0,
            late_catchup_ticks: 0,
            within_grace_window: false,
            timing_kind: LaunchTimingKind::ExactGrid,
            grid: QuantizeGrid::OneBar,
        })
    );

    let late = align_launch_tick(3920, QuantizeGrid::OneBar, 3840, 120);
    assert!(late.is_ok());
    if let Ok(plan) = late {
        assert_eq!(plan.timing_kind, LaunchTimingKind::LateGraceCatchup);
        assert_eq!(plan.launch_tick, 3920);
        assert_eq!(plan.wait_ticks, 0);
        assert_eq!(plan.late_catchup_ticks, 80);
        assert!(plan.within_grace_window);
    }

    let early = align_launch_tick(3760, QuantizeGrid::OneBar, 3840, 120);
    assert!(early.is_ok());
    if let Ok(plan) = early {
        assert_eq!(plan.timing_kind, LaunchTimingKind::EarlyGraceSnap);
        assert_eq!(plan.launch_tick, 3840);
        assert_eq!(plan.wait_ticks, 80);
        assert_eq!(plan.late_catchup_ticks, 0);
        assert!(plan.within_grace_window);
    }

    let wait = align_launch_tick(1000, QuantizeGrid::OneBar, 3840, 120);
    assert!(wait.is_ok());
    if let Ok(plan) = wait {
        assert_eq!(plan.timing_kind, LaunchTimingKind::NextGridWait);
        assert_eq!(plan.launch_tick, 3840);
        assert_eq!(plan.wait_ticks, 2840);
        assert!(!plan.within_grace_window);
    }
}

#[test]
fn align_with_config_applies_scene_override_and_validates_grace() {
    let config = SceneLaunchConfig {
        global_grid: QuantizeGrid::FourBars,
        scene_override: Some(QuantizeGrid::QuarterNote),
        ticks_per_quarter: 960,
        beats_per_bar: 4,
        beat_unit: 4,
        grace_window_ticks: 100,
        max_queue_len: 4,
        switch_policy: CancelQueuePolicy::ReplacePending,
    };
    let result = align_with_config(1000, &config);
    assert!(result.is_ok());
    if let Ok(plan) = result {
        assert_eq!(plan.grid, QuantizeGrid::QuarterNote);
        assert_eq!(plan.timing_kind, LaunchTimingKind::LateGraceCatchup);
        assert_eq!(plan.late_catchup_ticks, 40);
    }

    let bad_config = SceneLaunchConfig {
        grace_window_ticks: 500,
        ..config
    };
    assert_eq!(
        align_with_config(1000, &bad_config),
        Err(SceneQuantizeError::GraceWindowTooLarge)
    );
}

#[test]
fn legato_offset_modes_compute_expected_phase() {
    let restart = compute_legato_offset(0, 7680, 3840, 3840, 5000, 40, LegatoMode::Restart);
    assert!(restart.is_ok());
    if let Ok(plan) = restart {
        assert_eq!(plan.target_start_offset_ticks, 0);
        assert_eq!(plan.remaining_loop_ticks, 3840);
    }

    let cont = compute_legato_offset(0, 7680, 3840, 3840, 5000, 40, LegatoMode::ContinuePhase);
    assert!(cont.is_ok());
    if let Ok(plan) = cont {
        assert_eq!(plan.elapsed_ticks, 5000);
        assert_eq!(plan.active_phase_ticks, 5000);
        assert_eq!(plan.target_start_offset_ticks, 1160);
        assert_eq!(plan.remaining_loop_ticks, 2680);
    }

    let catchup = compute_legato_offset(0, 7680, 3840, 3840, 5000, 40, LegatoMode::CatchupLate);
    assert!(catchup.is_ok());
    if let Ok(plan) = catchup {
        assert_eq!(plan.target_start_offset_ticks, 1200);
        assert_eq!(plan.remaining_loop_ticks, 2640);
    }

    let rel_bar = compute_legato_offset(960, 7680, 1920, 3840, 5760, 0, LegatoMode::RelativeBar);
    assert!(rel_bar.is_ok());
    if let Ok(plan) = rel_bar {
        assert_eq!(plan.elapsed_ticks, 4800);
        assert_eq!(plan.target_start_offset_ticks, 960);
        assert_eq!(plan.remaining_loop_ticks, 960);
    }
}

#[test]
fn queue_replace_pending_cancels_previous_entry() {
    let queue_res = SceneLaunchQueue::new(4, CancelQueuePolicy::ReplacePending);
    assert!(queue_res.is_ok());
    let Ok(mut queue) = queue_res else {
        return;
    };
    let Ok(a1) = align_launch_tick(1000, QuantizeGrid::OneBar, 3840, 100) else {
        return;
    };
    let Ok(a2) = align_launch_tick(1200, QuantizeGrid::OneBar, 3840, 100) else {
        return;
    };

    let Ok(out1) = queue.enqueue(1, a1, 0) else {
        return;
    };
    assert!(out1.queued.is_some());
    assert!(out1.cancelled.is_empty());

    let Ok(out2) = queue.enqueue(2, a2, 120) else {
        return;
    };
    assert_eq!(out2.cancelled.len(), 1);
    assert_eq!(out2.cancelled[0].reason, CancelReason::ReplacedByNewTrigger);
    assert_eq!(out2.cancelled[0].launch.scene_id, 1);
    assert_eq!(queue.pending_count(), 1);
    assert_eq!(queue.pending()[0].scene_id, 2);
}

#[test]
fn queue_cancel_matching_scene_toggles_off() {
    let Ok(mut queue) = SceneLaunchQueue::new(2, CancelQueuePolicy::CancelMatchingScene) else {
        return;
    };
    let Ok(a1) = align_launch_tick(1000, QuantizeGrid::OneBar, 3840, 100) else {
        return;
    };
    let Ok(a2) = align_launch_tick(1100, QuantizeGrid::OneBar, 3840, 100) else {
        return;
    };
    assert!(queue.enqueue(5, a1, 0).is_ok());
    let Ok(toggle) = queue.enqueue(5, a2, 0) else {
        return;
    };
    assert!(toggle.queued.is_none());
    assert_eq!(toggle.cancelled.len(), 1);
    assert_eq!(toggle.cancelled[0].reason, CancelReason::ToggledOff);
    assert_eq!(queue.pending_count(), 0);
}

#[test]
fn queue_keep_earliest_and_allow_ordered_and_poll_due() {
    let Ok(mut earliest_q) = SceneLaunchQueue::new(2, CancelQueuePolicy::KeepEarliest) else {
        return;
    };
    let Ok(late_align) = align_launch_tick(4000, QuantizeGrid::OneBar, 3840, 100) else {
        return;
    };
    let Ok(early_align) = align_launch_tick(1000, QuantizeGrid::OneBar, 3840, 100) else {
        return;
    };
    assert!(earliest_q.enqueue(1, late_align, 0).is_ok());
    assert_eq!(
        earliest_q.enqueue(2, late_align, 0),
        Err(SceneQuantizeError::EarlierLaunchLocked)
    );
    let Ok(replaced) = earliest_q.enqueue(3, early_align, 0) else {
        return;
    };
    assert_eq!(replaced.cancelled.len(), 1);
    assert_eq!(
        replaced.cancelled[0].reason,
        CancelReason::SupersededByEarlierLaunch
    );

    let Ok(mut ordered_q) = SceneLaunchQueue::new(2, CancelQueuePolicy::AllowOrdered) else {
        return;
    };
    let Ok(p1) = align_launch_tick(960, QuantizeGrid::QuarterNote, 960, 0) else {
        return;
    };
    let Ok(p2) = align_launch_tick(1920, QuantizeGrid::QuarterNote, 960, 0) else {
        return;
    };
    let Ok(p3) = align_launch_tick(2880, QuantizeGrid::QuarterNote, 960, 0) else {
        return;
    };
    assert!(ordered_q.enqueue(10, p2, 0).is_ok());
    assert!(ordered_q.enqueue(11, p1, 0).is_ok());
    let Ok(overflow) = ordered_q.enqueue(12, p3, 0) else {
        return;
    };
    assert_eq!(overflow.cancelled.len(), 1);
    assert_eq!(overflow.cancelled[0].reason, CancelReason::QueueOverflow);
    assert_eq!(overflow.cancelled[0].launch.scene_id, 11);

    let due = ordered_q.poll_due(2000);
    assert_eq!(due.len(), 1);
    assert_eq!(due[0].scene_id, 10);
    assert_eq!(ordered_q.pending_count(), 1);
    assert_ne!(ordered_q.digest(), 0);
}

#[test]
fn error_messages_are_chinese_and_non_empty() {
    let errors = [
        SceneQuantizeError::InvalidTicksPerQuarter,
        SceneQuantizeError::InvalidBeatsPerBar,
        SceneQuantizeError::InvalidBeatUnit,
        SceneQuantizeError::BarDurationNotExact,
        SceneQuantizeError::InvalidCustomGridTicks,
        SceneQuantizeError::ArithmeticOverflow,
        SceneQuantizeError::GraceWindowTooLarge,
        SceneQuantizeError::InvalidQueueCapacity,
        SceneQuantizeError::InvalidLoopLength,
        SceneQuantizeError::LaunchBeforeSceneStart,
        SceneQuantizeError::LaunchBeforeRequest,
        SceneQuantizeError::QueueFull,
        SceneQuantizeError::EarlierLaunchLocked,
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
    }
}
