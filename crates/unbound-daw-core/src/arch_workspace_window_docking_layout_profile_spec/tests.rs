use super::*;

fn must_ok<T, E: fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "预期成功但返回错误: {e}");
            loop {}
        }
    }
}

fn make_monitor(
    id: u64,
    name: &str,
    primary: bool,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    taskbar: u32,
    scale: f64,
) -> MonitorProfile {
    MonitorProfile {
        id: MonitorId(id),
        name: name.to_string(),
        is_primary: primary,
        connected: true,
        physical_bounds: must_ok(PhysicalRect::new(x, y, w, h)),
        work_area: must_ok(PhysicalRect::new(x, y, w, h.saturating_sub(taskbar))),
        scale: must_ok(MonitorScale::new(scale)),
        refresh_hz: 60,
        orientation: MonitorOrientation::Landscape,
        color_depth_bits: 8,
    }
}

fn make_window(
    id: u64,
    title: &str,
    monitor_id: u64,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) -> WindowPlacement {
    WindowPlacement {
        id: WindowId(id),
        title: title.to_string(),
        kind: WindowKind::FloatingPanel,
        state: WindowState::Normal,
        bounds: must_ok(LogicalRect::new(x, y, w, h)),
        physical_bounds: must_ok(PhysicalRect::new(x as i32, y as i32, w as u32, h as u32)),
        monitor_id: MonitorId(monitor_id),
        pre_evacuation_monitor: None,
        pre_evacuation_bounds: None,
        constraint: SizeConstraint::default_window(),
        resizable: true,
        pinned_on_top: false,
        hosted_panels: Vec::new(),
        z_order: id as u32,
    }
}

#[test]
fn test_logical_geometry_and_intersection() {
    let a = must_ok(LogicalRect::new(10.0, 20.0, 100.0, 80.0));
    let b = must_ok(LogicalRect::new(60.0, 50.0, 100.0, 80.0));
    assert!((a.right() - 110.0).abs() < 1e-6);
    assert!((a.bottom() - 100.0).abs() < 1e-6);
    assert!(a.contains_point(must_ok(LogicalPoint::new(50.0, 50.0))));
    let inter = a.intersection(b);
    assert!(inter.is_some());
    if let Some(r) = inter {
        assert!((r.width - 50.0).abs() < 1e-6);
        assert!((r.height - 50.0).abs() < 1e-6);
        assert!((r.area() - 2500.0).abs() < 1e-6);
    }
    let bad = LogicalRect::new(0.0, 0.0, -5.0, 10.0);
    assert!(bad.is_err());
    let nan_pt = LogicalPoint::new(f64::NAN, 0.0);
    assert!(nan_pt.is_err());
    let neg_size = LogicalSize::new(10.0, -1.0);
    assert!(neg_size.is_err());
}

#[test]
fn test_dpi_scale_round_trip_and_validation() {
    let scale_2x = must_ok(MonitorScale::new(2.0));
    let origin = must_ok(PhysicalRect::new(3840, 0, 3840, 2160));
    let logical = must_ok(LogicalRect::new(100.0, 50.0, 800.0, 600.0));
    let phys = scale_2x.logical_to_physical(logical, origin);
    assert_eq!(phys.x, 4040);
    assert_eq!(phys.y, 100);
    assert_eq!(phys.width, 1600);
    assert_eq!(phys.height, 1200);
    let back = scale_2x.physical_to_logical(phys, origin);
    assert!((back.x - 100.0).abs() < 1e-6);
    assert!((back.y - 50.0).abs() < 1e-6);
    assert!((back.width - 800.0).abs() < 1e-6);
    assert!((back.height - 600.0).abs() < 1e-6);
    assert!(MonitorScale::new(0.1).is_err());
    assert!(MonitorScale::new(6.0).is_err());
    assert!(MonitorScale::from_dpi(-96.0, 96.0).is_err());
}

#[test]
fn test_clamp_rect_strict_and_loose() {
    let work = must_ok(LogicalRect::new(0.0, 0.0, 1280.0, 720.0));
    let min_s = must_ok(LogicalSize::new(240.0, 160.0));
    let off_screen = must_ok(LogicalRect::new(-500.0, -100.0, 1600.0, 900.0));
    let strict = clamp_rect_to_work_area(off_screen, work, min_s, ClampPolicy::strict_desktop());
    assert!((strict.x - 0.0).abs() < 1e-6);
    assert!((strict.y - 0.0).abs() < 1e-6);
    assert!((strict.width - 1280.0).abs() < 1e-6);
    assert!((strict.height - 720.0).abs() < 1e-6);

    let tiny = must_ok(LogicalRect::new(1200.0, 680.0, 100.0, 80.0));
    let strict_tiny = clamp_rect_to_work_area(tiny, work, min_s, ClampPolicy::strict_desktop());
    assert!(strict_tiny.width >= 240.0);
    assert!(strict_tiny.height >= 160.0);
    assert!(strict_tiny.right() <= work.right() + 1e-6);
    assert!(strict_tiny.bottom() <= work.bottom() + 1e-6);

    let loose = clamp_rect_to_work_area(
        must_ok(LogicalRect::new(-700.0, 10.0, 800.0, 400.0)),
        work,
        min_s,
        ClampPolicy::loose_multi_monitor(),
    );
    assert!(loose.right() >= 120.0 - 1e-6);
    assert!(loose.y >= 0.0);
}

#[test]
fn test_snap_edge_detection_and_application() {
    let work = must_ok(LogicalRect::new(0.0, 0.0, 1920.0, 1040.0));
    let left = must_ok(LogicalRect::new(4.0, 2.0, 960.0, 1036.0));
    assert_eq!(detect_snap_edge(left, work, 12.0), SnapEdge::LeftHalf);
    let snapped_left = apply_snap_edge(work, SnapEdge::LeftHalf, left);
    assert!((snapped_left.width - 960.0).abs() < 1e-6);

    let right = must_ok(LogicalRect::new(960.0, 0.0, 958.0, 1039.0));
    assert_eq!(detect_snap_edge(right, work, 12.0), SnapEdge::RightHalf);

    let top = must_ok(LogicalRect::new(0.0, 0.0, 1920.0, 500.0));
    assert_eq!(detect_snap_edge(top, work, 12.0), SnapEdge::TopHalf);
    let bottom = must_ok(LogicalRect::new(0.0, 540.0, 1920.0, 500.0));
    assert_eq!(detect_snap_edge(bottom, work, 12.0), SnapEdge::BottomHalf);
    assert_eq!(detect_snap_edge(work, work, 12.0), SnapEdge::Maximize);

    let middle = must_ok(LogicalRect::new(200.0, 200.0, 600.0, 400.0));
    assert_eq!(detect_snap_edge(middle, work, 12.0), SnapEdge::None);
    assert_eq!(apply_snap_edge(work, SnapEdge::None, middle), middle);
}

#[test]
fn test_size_constraint_aspect_ratio_and_validation() {
    let c = SizeConstraint {
        min_size: must_ok(LogicalSize::new(200.0, 150.0)),
        max_size: Some(must_ok(LogicalSize::new(1000.0, 600.0))),
        aspect_ratio_range: Some((1.0, 2.0)),
        enforce_integer_logical: true,
    };
    assert!(c.validate().is_ok());
    let applied = c.apply(must_ok(LogicalSize::new(100.0, 400.0)));
    assert!(applied.width >= 200.0);
    assert!(applied.height >= 150.0);
    assert!(applied.width / applied.height >= 1.0 - 1e-6);

    let bad_c = SizeConstraint {
        min_size: must_ok(LogicalSize::new(500.0, 300.0)),
        max_size: Some(must_ok(LogicalSize::new(200.0, 300.0))),
        aspect_ratio_range: None,
        enforce_integer_logical: false,
    };
    assert!(bad_c.validate().is_err());

    let bad_ar = SizeConstraint {
        min_size: must_ok(LogicalSize::new(100.0, 100.0)),
        max_size: None,
        aspect_ratio_range: Some((2.5, 1.5)),
        enforce_integer_logical: false,
    };
    assert!(bad_ar.validate().is_err());
}

#[test]
fn test_dock_tree_split_tab_move_and_layout() {
    let mut tree = must_ok(DockTree::with_single_leaf(
        NodeId(1),
        vec![PanelId(1)],
        must_ok(LogicalSize::new(400.0, 240.0)),
    ));
    let (left_id, right_id) = must_ok(tree.split_leaf(
        NodeId(1),
        SplitDirection::Right,
        0.7,
        vec![PanelId(2)],
        must_ok(LogicalSize::new(200.0, 200.0)),
    ));
    assert_eq!(tree.leaf_count(), 2);
    assert_eq!(tree.split_count(), 1);
    assert!(tree.validate_integrity().is_ok());

    must_ok(tree.add_tab_to_leaf(right_id, PanelId(3), true));
    assert_eq!(tree.find_panel_node(PanelId(3)), Some(right_id));
    must_ok(tree.reorder_tab(right_id, 1, 0));
    must_ok(tree.set_active_tab(right_id, 1));
    assert!(tree.set_active_tab(right_id, 99).is_err());
    assert!(tree.add_tab_to_leaf(left_id, PanelId(1), false).is_err());

    let root_bounds = must_ok(LogicalRect::new(0.0, 0.0, 1004.0, 600.0));
    let (node_rects, panel_rects) = must_ok(tree.compute_layout_rects(root_bounds));
    assert_eq!(node_rects.len(), 3);
    assert_eq!(panel_rects.len(), 3);
    if let (Some(lr), Some(rr)) = (node_rects.get(&left_id), node_rects.get(&right_id)) {
        assert!((lr.width - 700.0).abs() < 1e-6);
        assert!((rr.width - 300.0).abs() < 1e-6);
        assert!((rr.x - 704.0).abs() < 1e-6);
    } else {
        assert!(false, "布局结果缺少左右叶子节点矩形");
    }

    must_ok(tree.move_panel_to_leaf(PanelId(3), left_id, true));
    assert_eq!(tree.find_panel_node(PanelId(3)), Some(left_id));
    must_ok(tree.remove_panel(PanelId(2)));
    assert_eq!(tree.leaf_count(), 1);
    assert_eq!(tree.split_count(), 0);
    assert!(tree.validate_integrity().is_ok());
}

#[test]
fn test_dock_tree_min_size_propagation_ratio_clamp_and_lock() {
    let mut tree = must_ok(DockTree::with_single_leaf(
        NodeId(1),
        vec![PanelId(10)],
        must_ok(LogicalSize::new(300.0, 200.0)),
    ));
    let (_top_id, bottom_id) = must_ok(tree.split_leaf(
        NodeId(1),
        SplitDirection::Bottom,
        0.5,
        vec![PanelId(20)],
        must_ok(LogicalSize::new(320.0, 180.0)),
    ));
    let min_total = must_ok(tree.compute_subtree_min_size(NodeId(1)));
    assert!((min_total.width - 320.0).abs() < 1e-6);
    assert!((min_total.height - 384.0).abs() < 1e-6);

    let clamped = must_ok(tree.resize_split_ratio(NodeId(1), 0.1, 1004.0));
    assert!((clamped - 0.2).abs() < 1e-6);

    let collapsed = must_ok(tree.toggle_collapse_leaf(bottom_id));
    assert!(collapsed);
    let min_after_collapse = must_ok(tree.compute_subtree_min_size(NodeId(1)));
    assert!(min_after_collapse.height < min_total.height);
    assert!(!must_ok(tree.toggle_collapse_leaf(bottom_id)));

    must_ok(tree.set_split_locked(NodeId(1), true));
    assert!(tree.resize_split_ratio(NodeId(1), 0.6, 1004.0).is_err());
    must_ok(tree.set_split_locked(NodeId(1), false));
    assert!(tree.resize_split_ratio(NodeId(1), 0.6, 1004.0).is_ok());
}

#[test]
fn test_monitor_topology_disconnect_primary_promotion_and_reconnect() {
    let mut topo = MonitorTopology::new();
    must_ok(topo.add_monitor(make_monitor(1, "主屏", true, 0, 0, 1920, 1080, 40, 1.0)));
    must_ok(topo.add_monitor(make_monitor(
        2, "副屏", false, 1920, 0, 2560, 1440, 40, 1.25,
    )));
    assert_eq!(topo.connected_count(), 2);
    assert_eq!(must_ok(topo.primary_id()), MonitorId(1));

    let promoted = must_ok(topo.mark_disconnected(MonitorId(1)));
    assert_eq!(promoted, Some(MonitorId(2)));
    assert_eq!(must_ok(topo.primary_id()), MonitorId(2));
    assert!(topo.mark_disconnected(MonitorId(2)).is_err());

    must_ok(topo.mark_connected(MonitorId(1)));
    assert_eq!(topo.connected_count(), 2);
    must_ok(topo.set_primary(MonitorId(1)));
    assert_eq!(must_ok(topo.primary_id()), MonitorId(1));
}

#[test]
fn test_hot_unplug_evacuates_windows_and_reconnect_restores() {
    let mut profile = must_ok(build_default_dual_monitor_profile());
    let ext_win_before = match profile.windows.get(&WindowId(200)) {
        Some(w) => (w.monitor_id, w.bounds),
        None => {
            assert!(false, "缺少副屏窗口 200");
            return;
        }
    };
    assert_eq!(ext_win_before.0, MonitorId(2));

    let records = must_ok(profile.disconnect_monitor(MonitorId(2)));
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].window_id, WindowId(200));
    assert_eq!(records[0].from_monitor, MonitorId(2));
    assert_eq!(records[0].to_monitor, MonitorId(1));
    assert_eq!(records[0].reason, EvacuationReason::MonitorDisconnected);
    assert_eq!(profile.evacuation_history.len(), 1);

    if let Some(w) = profile.windows.get(&WindowId(200)) {
        assert_eq!(w.monitor_id, MonitorId(1));
        assert_eq!(w.state, WindowState::Evacuated);
        assert_eq!(w.pre_evacuation_monitor, Some(MonitorId(2)));
    } else {
        assert!(false, "窗口 200 丢失");
    }

    let restored = must_ok(profile.reconnect_monitor(MonitorId(2)));
    assert_eq!(restored, vec![WindowId(200)]);
    if let Some(w) = profile.windows.get(&WindowId(200)) {
        assert_eq!(w.monitor_id, MonitorId(2));
        assert_eq!(w.state, WindowState::Normal);
        assert_eq!(w.pre_evacuation_monitor, None);
    }
}

#[test]
fn test_work_area_and_scale_change_clamp_windows() {
    let mut profile = must_ok(build_default_single_monitor_profile());
    let shrunk = must_ok(PhysicalRect::new(0, 0, 1600, 900));
    let recs = must_ok(profile.apply_monitor_work_area_change(MonitorId(1), shrunk));
    assert_eq!(recs.len(), 1);
    assert_eq!(recs[0].reason, EvacuationReason::WorkAreaShrunk);
    if let Some(w) = profile.windows.get(&WindowId(100)) {
        assert!(w.bounds.width <= 1600.0 + 1e-6);
        assert!(w.bounds.height <= 900.0 + 1e-6);
    }

    let recs_scale =
        must_ok(profile.apply_monitor_scale_change(MonitorId(1), must_ok(MonitorScale::new(2.0))));
    assert!(!recs_scale.is_empty());
    assert_eq!(recs_scale[0].reason, EvacuationReason::ScaleChanged);
    if let Some(w) = profile.windows.get(&WindowId(100)) {
        assert!(w.bounds.width <= 960.0 + 1e-6);
        assert!(w.bounds.height <= 540.0 + 1e-6);
    }
}

#[test]
fn test_screenset_capture_hotkey_conflict_switch_undo_redo_and_diff() {
    let mut profile = must_ok(build_default_single_monitor_profile());
    let s1 = must_ok(ScreensetSlot::new(1));
    let s2 = must_ok(ScreensetSlot::new(2));
    let hk1 = must_ok(HotkeyBinding::new(HotkeyModifiers::alt_only(), "1"));
    let hk2 = must_ok(HotkeyBinding::new(HotkeyModifiers::ctrl_shift(), "f2"));
    assert_eq!(hk2.format_chord(), "Ctrl+Shift+F2");

    let conflict = profile.capture_screenset(s2, "冲突集", "测试热键冲突", Some(hk1.clone()));
    assert!(conflict.is_err());

    must_ok(profile.add_window(make_window(301, "浮动插件", 1, 200.0, 150.0, 480.0, 320.0)));
    let arranger_leaf = must_ok(
        profile
            .dock_tree
            .find_panel_node(PanelId(10))
            .ok_or("未找到编曲主视图叶子节点"),
    );
    let _ = must_ok(profile.dock_tree.split_leaf(
        arranger_leaf,
        SplitDirection::Right,
        0.5,
        vec![PanelId(99)],
        must_ok(LogicalSize::new(200.0, 200.0)),
    ));
    must_ok(profile.capture_screenset(s2, "编辑视图", "增加浮动插件与面板", Some(hk2.clone())));
    must_ok(profile.set_screenset_locked(s2, true));
    assert!(profile.delete_screenset(s2).is_err());
    assert!(
        profile
            .capture_screenset(s2, "覆盖", "应失败", None)
            .is_err()
    );

    let diff = must_ok(profile.diff_screensets(s1, s2));
    assert_eq!(diff.added_panels, vec![PanelId(99)]);
    assert_eq!(diff.added_windows, vec![WindowId(301)]);
    assert!(diff.node_count_delta > 0);

    let switched = must_ok(profile.dispatch_hotkey(&hk1));
    assert_eq!(switched, Some(s1));
    assert_eq!(profile.active_screenset, Some(s1));
    assert!(!profile.windows.contains_key(&WindowId(301)));

    let undone = must_ok(profile.undo_screenset_switch());
    assert_eq!(undone, s2);
    assert!(profile.windows.contains_key(&WindowId(301)));

    let redone = must_ok(profile.redo_screenset_switch());
    assert_eq!(redone, s1);
    assert!(profile.redo_screenset_switch().is_err());

    let cycled = must_ok(profile.cycle_screenset(true));
    assert_eq!(cycled, Some(s2));

    must_ok(profile.set_screenset_locked(s2, false));
    must_ok(profile.bind_screenset_hotkey(s2, None));
    must_ok(profile.delete_screenset(s2));
    assert!(profile.screensets.get(&s2).is_none());
}

#[test]
fn test_screenset_restore_evacuates_missing_monitor_window() {
    let mut profile = must_ok(build_default_dual_monitor_profile());
    let s1 = must_ok(ScreensetSlot::new(1));
    let _ = must_ok(profile.disconnect_monitor(MonitorId(2)));
    let evacuated = must_ok(profile.switch_screenset(s1, false));
    assert_eq!(evacuated.len(), 1);
    assert_eq!(
        evacuated[0].reason,
        EvacuationReason::ScreensetMonitorMissing
    );
    if let Some(w) = profile.windows.get(&WindowId(200)) {
        assert_eq!(w.monitor_id, MonitorId(1));
        assert_eq!(w.state, WindowState::Evacuated);
    }
}

#[test]
fn test_health_report_auto_repair_and_canonical_summary() {
    let mut profile = must_ok(build_default_dual_monitor_profile());
    let report = profile.validate_and_repair(false);
    assert_eq!(report.error_count, 0);
    assert_eq!(report.connected_monitors, 2);
    assert_eq!(report.total_windows, 2);
    assert!(report.fingerprint != 0);

    let summary = profile.export_canonical_summary();
    assert!(summary.contains("profile_id=daw-dual-hidpi"));
    assert!(summary.contains("monitors_connected=2"));
    assert!(summary.contains("active_screenset=1"));

    let _ = must_ok(profile.monitor_topology.mark_disconnected(MonitorId(2)));
    let bad_report = profile.validate_and_repair(false);
    assert_eq!(bad_report.error_count, 1);

    let repaired = profile.validate_and_repair(true);
    assert_eq!(repaired.evacuated_windows, 1);
    let clean = profile.validate_and_repair(false);
    assert_eq!(clean.error_count, 0);
}

#[test]
fn test_cross_monitor_remap_and_best_monitor_selection() {
    let mut profile = must_ok(build_default_dual_monitor_profile());
    let moved = must_ok(profile.move_window_to_monitor(WindowId(100), MonitorId(2), None));
    assert!(moved.x >= 0.0 && moved.y >= 0.0);
    let best = must_ok(profile.monitor_topology.find_best_monitor_for_logical_rect(
        must_ok(LogicalRect::new(50.0, 50.0, 400.0, 300.0)),
        MonitorId(1),
    ));
    assert_eq!(best, MonitorId(1));
    assert_eq!(PanelKind::Arranger.label_zh(), "编曲轨道视图");
    assert_eq!(
        EvacuationReason::MonitorDisconnected.label_zh(),
        "外接显示器已断开"
    );
    assert!(ScreensetSlot::new(99).is_err());
    assert!(HotkeyBinding::new(HotkeyModifiers::none(), "   ").is_err());
}

#[test]
fn test_error_display_messages_are_chinese() {
    let cases = vec![
        DockingProfileError::PrimaryMonitorMissing.to_string(),
        DockingProfileError::EmptyUndoStack.to_string(),
        DockingProfileError::EmptyRedoStack.to_string(),
        DockingProfileError::MonitorNotFound(MonitorId(7)).to_string(),
        DockingProfileError::ScreensetLocked(must_ok(ScreensetSlot::new(3))).to_string(),
    ];
    for msg in cases {
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
