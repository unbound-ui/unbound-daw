use super::*;

#[test]
fn test_dpi_scale_validation_and_chinese_errors() {
    assert!(DpiScale::new(499).is_err());
    assert!(DpiScale::new(4_001).is_err());
    assert_eq!(DpiScale::standard_1x().scale_milli(), 1_000);

    if let Err(err) = DpiScale::new(250) {
        let msg = err.to_string();
        assert!(msg.contains("非法高 DPI 缩放千分比"));
    } else {
        assert!(false, "应当拒绝过小的 DPI 缩放值");
    }

    if let Err(err) = PhysicalViewport::from_logical(0, 600, DpiScale::standard_1x()) {
        assert!(err.to_string().contains("非法插件窗口视口尺寸"));
    } else {
        assert!(false, "应当拒绝零宽度视口");
    }
}

#[test]
fn test_high_dpi_logical_to_physical_alignment_and_clipping() -> Result<(), String> {
    let dpi_150 = DpiScale::new(1_500).map_err(|e| e.to_string())?;
    let viewport = PhysicalViewport::from_logical(800, 600, dpi_150).map_err(|e| e.to_string())?;
    assert_eq!(
        viewport,
        PhysicalViewport {
            width: 1_200,
            height: 900
        }
    );

    let aligned =
        align_logical_rect_to_physical(LogicalRect::new(1, 1, 3, 3), dpi_150, viewport, 2);
    assert_eq!(aligned, Some(PhysicalRect::new(0, 0, 6, 6)));

    let clipped =
        align_logical_rect_to_physical(LogicalRect::new(-10, -10, 20, 20), dpi_150, viewport, 1);
    assert_eq!(clipped, Some(PhysicalRect::new(0, 0, 15, 15)));

    let outside =
        align_logical_rect_to_physical(LogicalRect::new(900, 700, 50, 50), dpi_150, viewport, 1);
    assert_eq!(outside, None);

    let empty =
        align_logical_rect_to_physical(LogicalRect::new(10, 10, 0, 20), dpi_150, viewport, 1);
    assert_eq!(empty, None);
    Ok(())
}

#[test]
fn test_dirty_rect_aabb_merge_and_exact_union_area() -> Result<(), String> {
    let viewport = PhysicalViewport {
        width: 1_000,
        height: 1_000,
    };
    let policy = DirtyRectPolicy::default_policy();

    let rects = [
        PhysicalRect::new(10, 10, 100, 100),
        PhysicalRect::new(115, 20, 80, 90),
        PhysicalRect::new(600, 600, 50, 50),
    ];
    let plan = merge_dirty_rects(&rects, viewport, &policy).map_err(|e| e.to_string())?;
    assert_eq!(
        plan,
        DirtyRegionPlan::Partial(vec![
            PhysicalRect::new(10, 10, 185, 100),
            PhysicalRect::new(600, 600, 50, 50),
        ])
    );

    let overlapping = [
        PhysicalRect::new(0, 0, 100, 100),
        PhysicalRect::new(50, 50, 100, 100),
    ];
    assert_eq!(compute_union_area_px(&overlapping), 17_500);
    assert_eq!(compute_union_area_px(&[]), 0);
    Ok(())
}

#[test]
fn test_dirty_rect_full_frame_fallback_by_area_and_count() -> Result<(), String> {
    let viewport = PhysicalViewport {
        width: 100,
        height: 100,
    };
    let policy = DirtyRectPolicy {
        max_dirty_rects: 2,
        merge_gap_px: 2,
        merge_waste_ratio_permille: 100,
        full_frame_area_threshold_permille: 600,
        pixel_align_quantum: 1,
    };

    let large = [PhysicalRect::new(0, 0, 80, 80)];
    let area_plan = merge_dirty_rects(&large, viewport, &policy).map_err(|e| e.to_string())?;
    match area_plan {
        DirtyRegionPlan::FullFrame { bounds, reason } => {
            assert_eq!(bounds, viewport.full_rect());
            assert_eq!(
                reason,
                FullFrameFallbackReason::AreaThresholdExceeded {
                    dirty_area_px: 6_400,
                    viewport_area_px: 10_000,
                    ratio_permille: 640,
                }
            );
            assert!(reason.description_zh().contains("回退全帧重绘"));
        }
        other => return Err(format!("未按面积阈值回退全帧：{:?}", other)),
    }

    let scattered = [
        PhysicalRect::new(0, 0, 5, 5),
        PhysicalRect::new(45, 45, 5, 5),
        PhysicalRect::new(90, 90, 5, 5),
    ];
    let count_plan = merge_dirty_rects(&scattered, viewport, &policy).map_err(|e| e.to_string())?;
    match count_plan {
        DirtyRegionPlan::FullFrame { bounds, reason } => {
            assert_eq!(bounds, viewport.full_rect());
            assert_eq!(
                reason,
                FullFrameFallbackReason::RectCountOverflow {
                    rect_count: 3,
                    limit: 2,
                }
            );
            assert!(reason.description_zh().contains("脏矩形数量超过上限"));
        }
        other => return Err(format!("未按数量上限回退全帧：{:?}", other)),
    }

    let clean = merge_dirty_rects(&[], viewport, &policy).map_err(|e| e.to_string())?;
    assert_eq!(clean, DirtyRegionPlan::Clean);
    Ok(())
}

#[test]
fn test_adaptive_pacing_downclock_60_30_15_and_hysteresis_recovery() -> Result<(), String> {
    let policy = AdaptivePacingPolicy {
        base_vsync_hz: 60,
        frame_budget_us: 6_000,
        drop_threshold_consecutive: 2,
        recover_threshold_consecutive: 3,
        recover_headroom_permille: 750,
    };
    let mut state = AdaptivePacingState::new(policy).map_err(|e| e.to_string())?;
    assert_eq!(state.current_tier(), RefreshTier::Hz60);

    assert_eq!(
        state.record_frame_telemetry(7_200, false),
        PacingTransition::Unchanged {
            tier: RefreshTier::Hz60
        }
    );
    assert_eq!(state.consecutive_dropped_frames(), 1);

    match state.record_frame_telemetry(6_500, true) {
        PacingTransition::Downgraded {
            from,
            to,
            reason_zh,
        } => {
            assert_eq!(from, RefreshTier::Hz60);
            assert_eq!(to, RefreshTier::Hz30);
            assert!(reason_zh.contains("60Hz"));
            assert!(reason_zh.contains("30Hz"));
        }
        other => return Err(format!("应当降频至 30Hz，实际为：{:?}", other)),
    }

    state.record_frame_telemetry(8_000, true);
    match state.record_frame_telemetry(8_100, true) {
        PacingTransition::Downgraded { from, to, .. } => {
            assert_eq!(from, RefreshTier::Hz30);
            assert_eq!(to, RefreshTier::Hz15);
        }
        other => return Err(format!("应当降频至 15Hz，实际为：{:?}", other)),
    }
    assert_eq!(state.total_tier_downgrades(), 2);

    assert_eq!(
        state.record_frame_telemetry(5_000, false),
        PacingTransition::Unchanged {
            tier: RefreshTier::Hz15
        }
    );
    assert_eq!(state.consecutive_healthy_frames(), 0);

    state.record_frame_telemetry(3_500, false);
    state.record_frame_telemetry(3_800, false);
    match state.record_frame_telemetry(4_000, false) {
        PacingTransition::Upgraded {
            from,
            to,
            reason_zh,
        } => {
            assert_eq!(from, RefreshTier::Hz15);
            assert_eq!(to, RefreshTier::Hz30);
            assert!(reason_zh.contains("恢复至 30Hz"));
        }
        other => return Err(format!("应当升频至 30Hz，实际为：{:?}", other)),
    }

    state.record_frame_telemetry(2_500, false);
    state.record_frame_telemetry(2_600, false);
    match state.record_frame_telemetry(2_700, false) {
        PacingTransition::Upgraded { from, to, .. } => {
            assert_eq!(from, RefreshTier::Hz30);
            assert_eq!(to, RefreshTier::Hz60);
        }
        other => return Err(format!("应当升频至 60Hz，实际为：{:?}", other)),
    }
    assert_eq!(state.total_tier_upgrades(), 2);
    assert_eq!(state.total_dropped_frames(), 4);
    Ok(())
}

#[test]
fn test_hidden_window_suspension_and_mandatory_resume_first_frame() -> Result<(), String> {
    let mut scheduler = PluginUiFrameScheduler::new(
        FrameBudgetConfig::default_config(),
        DirtyRectPolicy::default_policy(),
        AdaptivePacingPolicy::default_60hz(),
    )
    .map_err(|e| e.to_string())?;

    let win = PluginWindowId(1);
    scheduler
        .register_window(WindowRegistration {
            id: win,
            logical_width: 400,
            logical_height: 300,
            dpi_scale: DpiScale::standard_1x(),
            priority: WindowPriority::VisibleStandard,
            visibility: WindowVisibility::Visible,
            estimated_render_cost_us: 1_000,
        })
        .map_err(|e| e.to_string())?;

    scheduler
        .set_window_visibility(win, WindowVisibility::Minimized)
        .map_err(|e| e.to_string())?;
    let submit = scheduler
        .mark_dirty_logical(win, LogicalRect::new(10, 10, 40, 40))
        .map_err(|e| e.to_string())?;
    assert_eq!(submit, DirtySubmitOutcome::SuppressedWhileSuspended);

    let full_submit = scheduler.mark_full_dirty(win).map_err(|e| e.to_string())?;
    assert_eq!(full_submit, DirtySubmitOutcome::SuppressedWhileSuspended);

    let sched_suspended = scheduler.plan_vsync_frame(1).map_err(|e| e.to_string())?;
    assert!(sched_suspended.dispatches.is_empty());
    assert!(sched_suspended.suspended_windows.contains(&win));

    scheduler
        .set_window_visibility(win, WindowVisibility::Visible)
        .map_err(|e| e.to_string())?;
    let sched_resumed = scheduler.plan_vsync_frame(2).map_err(|e| e.to_string())?;
    assert_eq!(sched_resumed.dispatches.len(), 1);
    let dispatch = &sched_resumed.dispatches[0];
    assert_eq!(dispatch.window_id, win);
    assert!(dispatch.forced_by_resume);
    assert_eq!(
        dispatch.dirty_plan,
        DirtyRegionPlan::FullFrame {
            bounds: PhysicalRect::new(0, 0, 400, 300),
            reason: FullFrameFallbackReason::ResumeFromSuspension,
        }
    );
    assert!(
        FullFrameFallbackReason::ResumeFromSuspension
            .description_zh()
            .contains("首帧强制全帧刷新")
    );

    let sched_idle = scheduler.plan_vsync_frame(3).map_err(|e| e.to_string())?;
    assert!(sched_idle.dispatches.is_empty());
    Ok(())
}

#[test]
fn test_multi_window_budget_quota_starvation_and_downclock_cadence() -> Result<(), String> {
    let budget = FrameBudgetConfig {
        total_ui_budget_us: 3_000,
        min_window_quota_us: 1_000,
        max_windows_per_vsync: 2,
        starvation_age_ticks: 2,
    };
    let pacing = AdaptivePacingPolicy {
        base_vsync_hz: 60,
        frame_budget_us: 3_000,
        drop_threshold_consecutive: 1,
        recover_threshold_consecutive: 4,
        recover_headroom_permille: 700,
    };
    let mut scheduler =
        PluginUiFrameScheduler::new(budget, DirtyRectPolicy::default_policy(), pacing)
            .map_err(|e| e.to_string())?;

    let w_focus = PluginWindowId(10);
    let w_pinned = PluginWindowId(20);
    let w_bg = PluginWindowId(30);

    for (id, prio) in [
        (w_focus, WindowPriority::Focused),
        (w_pinned, WindowPriority::Pinned),
        (w_bg, WindowPriority::BackgroundVisible),
    ] {
        scheduler
            .register_window(WindowRegistration {
                id,
                logical_width: 500,
                logical_height: 400,
                dpi_scale: DpiScale::standard_1x(),
                priority: prio,
                visibility: WindowVisibility::Visible,
                estimated_render_cost_us: 1_200,
            })
            .map_err(|e| e.to_string())?;
        scheduler
            .mark_dirty_logical(id, LogicalRect::new(0, 0, 50, 50))
            .map_err(|e| e.to_string())?;
    }

    let f1 = scheduler.plan_vsync_frame(1).map_err(|e| e.to_string())?;
    assert_eq!(f1.dispatches.len(), 2);
    assert_eq!(f1.dispatches[0].window_id, w_focus);
    assert_eq!(f1.dispatches[1].window_id, w_pinned);
    assert!(f1.dispatches[0].allocated_quota_us >= f1.dispatches[1].allocated_quota_us);
    assert_eq!(f1.allocated_budget_us, 3_000);
    assert!(f1.deferred_over_budget.contains(&w_bg));

    scheduler
        .mark_dirty_logical(w_focus, LogicalRect::new(10, 10, 40, 40))
        .map_err(|e| e.to_string())?;
    scheduler
        .mark_dirty_logical(w_pinned, LogicalRect::new(10, 10, 40, 40))
        .map_err(|e| e.to_string())?;

    let f2 = scheduler.plan_vsync_frame(2).map_err(|e| e.to_string())?;
    assert_eq!(f2.dispatches[0].window_id, w_bg);
    assert!(f2.dispatches[0].forced_by_starvation);

    let transition = scheduler.commit_frame_telemetry(4_500, true);
    assert!(matches!(
        transition,
        PacingTransition::Downgraded {
            from: RefreshTier::Hz60,
            to: RefreshTier::Hz30,
            ..
        }
    ));
    assert_eq!(scheduler.active_tier(), RefreshTier::Hz30);

    scheduler
        .mark_dirty_logical(w_bg, LogicalRect::new(0, 0, 20, 20))
        .map_err(|e| e.to_string())?;
    let f3 = scheduler.plan_vsync_frame(3).map_err(|e| e.to_string())?;
    assert!(f3.throttled_windows.contains(&w_bg));

    let f4 = scheduler.plan_vsync_frame(4).map_err(|e| e.to_string())?;
    assert!(f4.dispatches.iter().any(|d| d.window_id == w_bg));
    Ok(())
}

#[test]
fn test_metrics_update_diagnostics_and_error_guards() -> Result<(), String> {
    let mut scheduler = PluginUiFrameScheduler::new(
        FrameBudgetConfig::default_config(),
        DirtyRectPolicy::default_policy(),
        AdaptivePacingPolicy::default_60hz(),
    )
    .map_err(|e| e.to_string())?;

    let win = PluginWindowId(99);
    scheduler
        .register_window(WindowRegistration {
            id: win,
            logical_width: 600,
            logical_height: 400,
            dpi_scale: DpiScale::standard_1x(),
            priority: WindowPriority::VisibleStandard,
            visibility: WindowVisibility::PartiallyOccluded,
            estimated_render_cost_us: 800,
        })
        .map_err(|e| e.to_string())?;

    assert!(matches!(
        scheduler.register_window(WindowRegistration {
            id: win,
            logical_width: 600,
            logical_height: 400,
            dpi_scale: DpiScale::standard_1x(),
            priority: WindowPriority::VisibleStandard,
            visibility: WindowVisibility::Visible,
            estimated_render_cost_us: 800,
        }),
        Err(SpecError::DuplicateWindowId { .. })
    ));

    scheduler
        .set_window_priority(win, WindowPriority::Focused)
        .map_err(|e| e.to_string())?;
    let dpi_2x = DpiScale::new(2_000).map_err(|e| e.to_string())?;
    scheduler
        .update_window_metrics(win, 600, 400, dpi_2x, 1_100)
        .map_err(|e| e.to_string())?;

    let sched = scheduler.plan_vsync_frame(10).map_err(|e| e.to_string())?;
    assert_eq!(sched.dispatches.len(), 1);
    assert_eq!(
        sched.dispatches[0].dirty_plan,
        DirtyRegionPlan::FullFrame {
            bounds: PhysicalRect::new(0, 0, 1_200, 800),
            reason: FullFrameFallbackReason::DpiOrViewportChanged,
        }
    );

    assert!(matches!(
        scheduler.plan_vsync_frame(10),
        Err(SpecError::NonMonotonicVsyncTick {
            previous_tick: 10,
            received_tick: 10,
        })
    ));

    let diag = scheduler.diagnostics();
    assert_eq!(diag.current_vsync_tick, Some(10));
    assert!(diag.summary_zh.contains("已注册插件窗口 1 个"));
    assert!(diag.windows.contains_key(&win));

    scheduler
        .unregister_window(win)
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        scheduler.unregister_window(win),
        Err(SpecError::WindowNotFound { .. })
    ));
    Ok(())
}

#[test]
fn test_policy_validation_chinese_errors() {
    let bad_dirty = DirtyRectPolicy {
        max_dirty_rects: 0,
        ..DirtyRectPolicy::default_policy()
    };
    if let Err(err) = bad_dirty.validate() {
        assert!(err.to_string().contains("脏矩形最大保留数量"));
    } else {
        assert!(false, "应当拒绝零脏矩形上限");
    }

    let bad_budget = FrameBudgetConfig {
        min_window_quota_us: 9_000,
        total_ui_budget_us: 6_000,
        ..FrameBudgetConfig::default_config()
    };
    if let Err(err) = bad_budget.validate() {
        assert!(err.to_string().contains("单窗口最小配额"));
    } else {
        assert!(false, "应当拒绝最小配额超过总预算");
    }

    let bad_pacing = AdaptivePacingPolicy {
        recover_headroom_permille: 0,
        ..AdaptivePacingPolicy::default_60hz()
    };
    if let Err(err) = bad_pacing.validate() {
        assert!(err.to_string().contains("升频恢复余量千分比"));
    } else {
        assert!(false, "应当拒绝零恢复余量");
    }
}

#[test]
fn test_resume_from_fully_occluded_bypasses_15hz_throttling() -> Result<(), String> {
    let pacing = AdaptivePacingPolicy {
        base_vsync_hz: 60,
        frame_budget_us: 4_000,
        drop_threshold_consecutive: 1,
        recover_threshold_consecutive: 10,
        recover_headroom_permille: 700,
    };
    let mut scheduler = PluginUiFrameScheduler::new(
        FrameBudgetConfig::default_config(),
        DirtyRectPolicy::default_policy(),
        pacing,
    )
    .map_err(|e| e.to_string())?;

    let win = PluginWindowId(7);
    scheduler
        .register_window(WindowRegistration {
            id: win,
            logical_width: 320,
            logical_height: 240,
            dpi_scale: DpiScale::standard_1x(),
            priority: WindowPriority::VisibleStandard,
            visibility: WindowVisibility::Visible,
            estimated_render_cost_us: 1_000,
        })
        .map_err(|e| e.to_string())?;

    scheduler.commit_frame_telemetry(5_000, true);
    scheduler.commit_frame_telemetry(5_000, true);
    assert_eq!(scheduler.active_tier(), RefreshTier::Hz15);

    scheduler
        .mark_dirty_logical(win, LogicalRect::new(0, 0, 20, 20))
        .map_err(|e| e.to_string())?;
    let f1 = scheduler.plan_vsync_frame(1).map_err(|e| e.to_string())?;
    assert_eq!(f1.dispatches.len(), 1);

    scheduler
        .set_window_visibility(win, WindowVisibility::FullyOccluded)
        .map_err(|e| e.to_string())?;
    let _ = scheduler.plan_vsync_frame(2).map_err(|e| e.to_string())?;

    scheduler
        .set_window_visibility(win, WindowVisibility::Visible)
        .map_err(|e| e.to_string())?;
    let f3 = scheduler.plan_vsync_frame(3).map_err(|e| e.to_string())?;
    assert_eq!(f3.dispatches.len(), 1);
    assert!(f3.dispatches[0].forced_by_resume);
    assert_eq!(
        f3.dispatches[0].dirty_plan,
        DirtyRegionPlan::FullFrame {
            bounds: PhysicalRect::new(0, 0, 320, 240),
            reason: FullFrameFallbackReason::ResumeFromSuspension,
        }
    );
    Ok(())
}
