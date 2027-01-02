use super::{
    JumpReason, LinkToggleError, LinkToggleMode, SelectionRange, SkipPlaybackMode,
    SnapBoundaryConfig, SnapRoundingPolicy, SnapUnit, TimelineLinkController, jump_reason_label_zh,
    mode_label_zh, skip_mode_label_zh, snap_unit_label_zh,
};

#[test]
fn linked_mode_syncs_selection_and_loop_brace() {
    let mut ctrl = match TimelineLinkController::new(100_000, 32) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let r1 = SelectionRange::new(1920, 7680).ok();
    assert!(ctrl.set_time_selection(r1, false).is_ok());
    assert_eq!(ctrl.snapshot().time_selection, r1);
    assert_eq!(ctrl.snapshot().loop_brace, r1);
    assert!(ctrl.is_synchronized());

    let r2 = SelectionRange::new(3840, 11520).ok();
    assert!(ctrl.set_loop_brace(r2, false).is_ok());
    assert_eq!(ctrl.snapshot().time_selection, r2);
    assert_eq!(ctrl.snapshot().loop_brace, r2);
    assert!(ctrl.is_synchronized());
}

#[test]
fn unlinked_mode_decouples_and_relink_syncs() {
    let mut ctrl = match TimelineLinkController::new(100_000, 32) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let r_init = SelectionRange::new(0, 3840).ok();
    assert!(ctrl.set_time_selection(r_init, false).is_ok());
    assert_eq!(ctrl.toggle_link_mode(), Ok(LinkToggleMode::Unlinked));

    let r_sel = SelectionRange::new(960, 2880).ok();
    let r_loop = SelectionRange::new(3840, 7680).ok();
    assert!(ctrl.set_time_selection(r_sel, false).is_ok());
    assert!(ctrl.set_loop_brace(r_loop, false).is_ok());
    assert!(!ctrl.is_synchronized());
    assert_eq!(
        ctrl.sync_loop_from_selection(),
        Err(LinkToggleError::UnlinkedSyncDisallowed)
    );

    assert_eq!(ctrl.toggle_link_mode(), Ok(LinkToggleMode::Linked));
    assert_eq!(ctrl.snapshot().time_selection, r_sel);
    assert_eq!(ctrl.snapshot().loop_brace, r_sel);
    assert!(ctrl.is_synchronized());
}

#[test]
fn locks_prevent_mutation_and_cross_sync() {
    let mut ctrl = match TimelineLinkController::new(50_000, 16) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let r_initial = SelectionRange::new(1000, 5000).ok();
    assert!(ctrl.set_loop_brace(r_initial, false).is_ok());
    ctrl.set_locks(false, true);

    let r_new = SelectionRange::new(2000, 6000).ok();
    assert_eq!(
        ctrl.set_loop_brace(r_new, false),
        Err(LinkToggleError::LoopBraceLocked)
    );
    assert!(ctrl.set_time_selection(r_new, false).is_ok());
    assert_eq!(ctrl.snapshot().time_selection, r_new);
    assert_eq!(ctrl.snapshot().loop_brace, r_initial);
    assert_eq!(
        ctrl.sync_loop_from_selection(),
        Err(LinkToggleError::LoopBraceLocked)
    );
}

#[test]
fn snap_boundary_grid_and_relative_offset() {
    let mut ctrl = match TimelineLinkController::new(40_000, 16) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let cfg = SnapBoundaryConfig {
        enabled: true,
        unit: SnapUnit::Beat {
            ticks_per_beat: 480,
        },
        rounding: SnapRoundingPolicy::Nearest,
        magnet_radius_ticks: 240,
        relative_offset_ticks: 120,
        clamp_min_tick: 0,
        clamp_max_tick: 40_000,
    };
    assert!(ctrl.set_snap_config(cfg).is_ok());
    assert_eq!(ctrl.snap_tick(620), Ok(600));
    assert_eq!(ctrl.snap_tick(1050), Ok(1080));

    let invalid_cfg = SnapBoundaryConfig {
        unit: SnapUnit::Subdivision { division_ticks: 0 },
        ..cfg
    };
    assert_eq!(
        ctrl.set_snap_config(invalid_cfg),
        Err(LinkToggleError::InvalidSnapStep)
    );
}

#[test]
fn snap_marker_and_transient_magnet_radius() {
    let mut ctrl = match TimelineLinkController::new(20_000, 16) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert!(ctrl.add_marker(1000).is_ok());
    assert!(ctrl.add_marker(3000).is_ok());
    let cfg = SnapBoundaryConfig {
        enabled: true,
        unit: SnapUnit::Marker,
        rounding: SnapRoundingPolicy::Nearest,
        magnet_radius_ticks: 150,
        relative_offset_ticks: 0,
        clamp_min_tick: 0,
        clamp_max_tick: 20_000,
    };
    assert!(ctrl.set_snap_config(cfg).is_ok());
    assert_eq!(ctrl.snap_tick(1100), Ok(1000));
    assert_eq!(ctrl.snap_tick(1500), Ok(1500));
    assert!(ctrl.remove_marker(1000));
    assert_eq!(ctrl.snap_tick(2900), Ok(3000));
}

#[test]
fn playback_skip_and_loop_brace_wrap() {
    let mut ctrl = match TimelineLinkController::new(20_000, 16) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    assert!(ctrl.set_link_mode(LinkToggleMode::Unlinked).is_ok());
    let loop_r = SelectionRange::new(1000, 5000).ok();
    let skip_r = SelectionRange::new(2000, 3500).ok();
    assert!(ctrl.set_loop_brace(loop_r, false).is_ok());
    assert!(ctrl.set_time_selection(skip_r, false).is_ok());
    ctrl.set_skip_mode(SkipPlaybackMode::LoopBraceAndSkipSelection);

    let res = ctrl.resolve_playback_advance(1500, 2600);
    assert!(res.is_ok());
    if let Ok((end_pos, events)) = res {
        assert_eq!(end_pos, 1600);
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].reason, JumpReason::SkipSelectionBypass);
        assert_eq!(events[0].from_tick, 2000);
        assert_eq!(events[0].to_tick, 3500);
        assert_eq!(events[1].reason, JumpReason::LoopBraceWrap);
        assert_eq!(events[1].from_tick, 5000);
        assert_eq!(events[1].to_tick, 1000);
    }

    let report = ctrl.audit_report();
    assert!(report.loop_overlaps_selection);
    assert!(report.selection_fully_inside_loop);
    assert_eq!(
        report.jump_counts.get(&JumpReason::SkipSelectionBypass),
        Some(&1)
    );
    assert_eq!(report.jump_counts.get(&JumpReason::LoopBraceWrap), Some(&1));
}

#[test]
fn undo_redo_roundtrip_and_manual_jumps() {
    let mut ctrl = match TimelineLinkController::new(30_000, 4) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "初始化失败：{e}");
            return;
        }
    };
    let s1 = SelectionRange::new(480, 1920).ok();
    assert!(ctrl.set_time_selection(s1, false).is_ok());
    assert_eq!(
        ctrl.manual_jump(JumpReason::ManualJumpToSelectionStart, 5000),
        Ok(480)
    );
    assert_eq!(
        ctrl.manual_jump(JumpReason::ManualJumpToLoopEnd, 480),
        Ok(1920)
    );
    assert_eq!(ctrl.undo(), Ok(()));
    assert_eq!(ctrl.snapshot().time_selection, None);
    assert_eq!(ctrl.undo(), Err(LinkToggleError::NothingToUndo));
    assert_eq!(ctrl.redo(), Ok(()));
    assert_eq!(ctrl.snapshot().time_selection, s1);
    assert_eq!(ctrl.redo(), Err(LinkToggleError::NothingToRedo));
}

#[test]
fn labels_and_error_messages_are_chinese() {
    assert_eq!(mode_label_zh(LinkToggleMode::Linked), "联动模式");
    assert_eq!(mode_label_zh(LinkToggleMode::Unlinked), "解耦模式");
    assert_eq!(
        skip_mode_label_zh(SkipPlaybackMode::LoopBraceAndSkipSelection),
        "循环并跳过选区"
    );
    assert_eq!(
        jump_reason_label_zh(JumpReason::SkipSelectionBypass),
        "跳过时间选区"
    );
    assert_eq!(
        snap_unit_label_zh(SnapUnit::Bar {
            ticks_per_bar: 1920
        }),
        "按小节吸附"
    );
    assert!(
        LinkToggleError::EmptyLoopRange
            .to_string()
            .contains("循环区间")
    );
}
