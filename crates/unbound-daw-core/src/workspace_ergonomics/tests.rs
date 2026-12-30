use crate::timebase::{BeatUnit, PPQ, Tick, TimeSignature};
use crate::workspace_ergonomics::{
    AdaptiveDensityPreset, AdaptiveGridConfig, CanvasSurface, DEFAULT_MIN_GRID_SPACING_PX,
    DockSlotKind, GestureBus, GestureIntent, GridDivision, GridLineKind, GridMode,
    MAX_PIXELS_PER_TICK, MAX_ZOOM_HISTORY_CAPACITY, MIN_PIXELS_PER_TICK, ModifierState,
    MouseTrigger, PrimaryWorkspaceMode, SnapMode, ViewportSnapshot, WorkflowDockRegistry,
    WorkflowIslandView, ZoomHistoryStack, compute_adaptive_grid, evaluate_snap,
    generate_visible_grid_lines,
};

fn ts_4_4() -> TimeSignature {
    TimeSignature::new(4, BeatUnit::Quarter).expect("4/4")
}

#[test]
fn adaptive_grid_is_monotonic_and_respects_min_spacing_across_full_zoom_range() {
    let ts = ts_4_4();
    for preset in AdaptiveDensityPreset::ALL {
        let cfg = AdaptiveGridConfig {
            mode: GridMode::Adaptive(preset),
            snap_mode: SnapMode::Absolute,
            triplet: false,
            min_readable_px: DEFAULT_MIN_GRID_SPACING_PX,
        };
        let mut prev_step = u64::MAX;
        let samples = 240usize;
        for i in 0..=samples {
            let t = (i as f64) / (samples as f64);
            let ppt = MIN_PIXELS_PER_TICK * (MAX_PIXELS_PER_TICK / MIN_PIXELS_PER_TICK).powf(t);
            let resolved = compute_adaptive_grid(ppt, ts, &cfg);
            assert!(
                resolved.step_ticks <= prev_step,
                "preset {preset:?} non-monotonic at ppt={ppt}: {} > {prev_step}",
                resolved.step_ticks
            );
            prev_step = resolved.step_ticks;
            let bar2_spacing = (GridDivision::Bars2.ticks(ts, false) as f64) * ppt;
            if bar2_spacing >= cfg.effective_min_spacing_px() {
                assert!(
                    resolved.spacing_px >= DEFAULT_MIN_GRID_SPACING_PX - 1e-9,
                    "spacing {} < 14.0 at ppt={ppt}",
                    resolved.spacing_px
                );
            }
        }
        let finest = compute_adaptive_grid(MAX_PIXELS_PER_TICK, ts, &cfg);
        assert_eq!(finest.division, GridDivision::SixtyFourth);
        let coarsest = compute_adaptive_grid(MIN_PIXELS_PER_TICK, ts, &cfg);
        assert_eq!(coarsest.division, GridDivision::Bars2);
    }
}

#[test]
fn triplet_divisions_produce_exact_integer_ticks_down_to_sixty_fourth() {
    let ts = ts_4_4();
    assert_eq!(GridDivision::Quarter.ticks(ts, false), PPQ);
    assert_eq!(GridDivision::Quarter.ticks(ts, true), 640);
    assert_eq!(GridDivision::Eighth.ticks(ts, true), 320);
    assert_eq!(GridDivision::Sixteenth.ticks(ts, true), 160);
    assert_eq!(GridDivision::ThirtySecond.ticks(ts, true), 80);
    assert_eq!(GridDivision::SixtyFourth.ticks(ts, false), 60);
    assert_eq!(GridDivision::SixtyFourth.ticks(ts, true), 40);
}

#[test]
fn relative_snap_preserves_exact_sub_grid_offset_and_ctrl_bypass_works() {
    let step = PPQ;
    let origin = Tick::new(PPQ * 2 + 37);
    let dragged_near_next_beat = Tick::new(PPQ * 3 + 52);

    let rel = evaluate_snap(
        origin,
        dragged_near_next_beat,
        step,
        SnapMode::Relative,
        false,
    );
    assert!(!rel.bypassed);
    assert_eq!(rel.snapped_tick, Tick::new(PPQ * 3 + 37));
    assert_eq!(rel.delta_ticks, PPQ as i64);
    assert_eq!(rel.preserved_offset_ticks, 37);

    let abs = evaluate_snap(
        origin,
        dragged_near_next_beat,
        step,
        SnapMode::Absolute,
        false,
    );
    assert!(!abs.bypassed);
    assert_eq!(abs.snapped_tick, Tick::new(PPQ * 3));
    assert_eq!(abs.preserved_offset_ticks, 0);

    let bypassed = evaluate_snap(
        origin,
        dragged_near_next_beat,
        step,
        SnapMode::Absolute,
        true,
    );
    assert!(bypassed.bypassed);
    assert_eq!(bypassed.snapped_tick, dragged_near_next_beat);
}

#[test]
fn visible_grid_lines_classify_bar_beat_and_subdivision() {
    let ts = ts_4_4();
    let cfg = AdaptiveGridConfig {
        mode: GridMode::Fixed(GridDivision::Eighth),
        snap_mode: SnapMode::Absolute,
        triplet: false,
        min_readable_px: DEFAULT_MIN_GRID_SPACING_PX,
    };
    let resolved = compute_adaptive_grid(0.1, ts, &cfg);
    let lines = generate_visible_grid_lines(0.0, 600.0, 0.1, ts, &resolved);
    assert!(!lines.is_empty());
    assert_eq!(lines[0].kind, GridLineKind::Bar);
    assert_eq!(lines[0].bar_number, 1);
    assert!(lines.iter().any(|l| l.kind == GridLineKind::Beat));
    assert!(lines.iter().any(|l| l.kind == GridLineKind::Subdivision));
}

#[test]
fn zoom_history_supports_64_bounded_steps_undo_redo_selection_and_full_fit() {
    let mut stack = ZoomHistoryStack::default();
    assert_eq!(stack.capacity(), MAX_ZOOM_HISTORY_CAPACITY);
    assert!(!stack.can_undo());
    assert!(!stack.can_redo());

    for step in 1..=80u32 {
        let ppt = 0.02 + (step as f64) * 0.01;
        stack.push(ViewportSnapshot::new(
            (step as f64) * 120.0,
            0.0,
            ppt,
            72.0,
            format!("步骤 {step}"),
        ));
    }
    assert_eq!(stack.len(), 64);
    assert_eq!(stack.cursor_index(), 63);
    assert!(stack.can_undo());
    assert!(!stack.can_redo());

    for _ in 0..63 {
        assert!(stack.undo().is_some());
    }
    assert_eq!(stack.cursor_index(), 0);
    assert!(!stack.can_undo());
    assert!(stack.undo().is_none());

    for _ in 0..16 {
        assert!(stack.redo().is_some());
    }
    assert_eq!(stack.cursor_index(), 16);

    let sel = stack
        .zoom_to_selection(Tick::new(PPQ * 4), Tick::new(PPQ * 8), 800.0, 0.1)
        .expect("selection zoom");
    assert_eq!(sel.label, "缩放到选区");
    assert!(!stack.can_redo());

    let fit = stack.fit_full_project(Tick::new(PPQ * 64), 800.0);
    assert_eq!(fit.label, "全工程适配");
    assert!((fit.scroll_x_ticks - 0.0).abs() < 1e-6);

    let cursor_x = 320.0;
    let before = stack.current().clone();
    let anchor_tick_before = before.scroll_x_ticks + cursor_x / before.pixels_per_tick;
    let after = stack.zoom_anchored_at_cursor(cursor_x, 2.0, "光标放大");
    let anchor_tick_after = after.scroll_x_ticks + cursor_x / after.pixels_per_tick;
    assert!((anchor_tick_before - anchor_tick_after).abs() < 1e-3);

    let vh = stack.zoom_vertical_track_height(24.0);
    assert!((vh.track_height_px - (after.track_height_px + 24.0)).abs() < 1e-6);
}

#[test]
fn gesture_bus_has_zero_conflicts_and_full_alt_coverage_across_all_surfaces() {
    let bus = GestureBus::new();
    assert!(bus.validate_zero_conflicts().is_ok());
    assert!((bus.alt_coverage_ratio() - 1.0).abs() < 1e-9);

    let tl_alt_drag = bus.resolve(
        CanvasSurface::Timeline,
        ModifierState::ALT,
        MouseTrigger::Drag,
    );
    assert_eq!(tl_alt_drag.intent, GestureIntent::CloneInPlace);

    let tl_slip = bus.resolve(
        CanvasSurface::Timeline,
        ModifierState::ALT_SHIFT,
        MouseTrigger::Drag,
    );
    assert_eq!(tl_slip.intent, GestureIntent::SlipEditContent);

    let tl_ctrl_drag = bus.resolve(
        CanvasSurface::Timeline,
        ModifierState::CTRL,
        MouseTrigger::Drag,
    );
    assert_eq!(tl_ctrl_drag.intent, GestureIntent::TemporarySnapBypass);
    assert!(tl_ctrl_drag.bypass_snap);

    let mixer_shift_drag = bus.resolve(
        CanvasSurface::Mixer,
        ModifierState::SHIFT,
        MouseTrigger::Drag,
    );
    assert_eq!(mixer_shift_drag.intent, GestureIntent::FineTuneAdjust);
    assert!((mixer_shift_drag.precision_multiplier - 0.1).abs() < 1e-9);

    let mixer_alt_click = bus.resolve(
        CanvasSurface::Mixer,
        ModifierState::ALT,
        MouseTrigger::Click,
    );
    assert_eq!(mixer_alt_click.intent, GestureIntent::ResetToDefault);

    for surface in CanvasSurface::ALL {
        for mods in [
            ModifierState::ALT,
            ModifierState::SHIFT,
            ModifierState::CTRL,
        ] {
            let hints = bus.active_modifier_hints(surface, mods);
            assert!(
                !hints.is_empty(),
                "expected non-empty modifier hints for {surface:?} {mods:?}"
            );
        }
    }
}

#[test]
fn workflow_dock_registry_handles_all_five_islands_exclusivity_tab_and_compact_collapse() {
    let mut reg = WorkflowDockRegistry::default();
    assert_eq!(reg.states().len(), 5);
    assert_eq!(reg.primary_mode, PrimaryWorkspaceMode::Arrangement);
    assert!(reg.is_open(WorkflowIslandView::ArrangerTrack));
    assert!(reg.is_open(WorkflowIslandView::FolderVca));
    assert!(!reg.is_open(WorkflowIslandView::SessionView));

    reg.set_view_open(WorkflowIslandView::Comping, true);
    assert_eq!(
        reg.active_bottom_drawer_view(),
        Some(WorkflowIslandView::Comping)
    );
    reg.set_view_open(WorkflowIslandView::StepSequencer, true);
    assert_eq!(
        reg.active_bottom_drawer_view(),
        Some(WorkflowIslandView::StepSequencer)
    );
    assert!(!reg.is_open(WorkflowIslandView::Comping));

    assert_eq!(reg.toggle_primary_mode(), PrimaryWorkspaceMode::Session);
    assert!(reg.is_open(WorkflowIslandView::SessionView));
    assert_eq!(reg.toggle_primary_mode(), PrimaryWorkspaceMode::Arrangement);
    assert!(!reg.is_open(WorkflowIslandView::SessionView));

    reg.apply_viewport_width(1024.0);
    assert!(reg.is_compact());
    assert!(!reg.is_open(WorkflowIslandView::FolderVca));
    assert_eq!(
        WorkflowIslandView::FolderVca.default_slot(),
        DockSlotKind::LeftSidebar
    );
    reg.apply_viewport_width(1280.0);
    assert!(!reg.is_compact());
    assert!(reg.is_open(WorkflowIslandView::FolderVca));
}
