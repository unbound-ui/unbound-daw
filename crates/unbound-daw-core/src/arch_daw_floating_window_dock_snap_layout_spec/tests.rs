use super::*;

fn make_primary_monitor() -> Result<MonitorInfo, DockLayoutError> {
    Ok(MonitorInfo {
        id: MonitorId(1),
        label: "主显示器 1080p".to_string(),
        work_area: Rect::new(0, 0, 1920, 1080)?,
        scale_permille: 1000,
        is_primary: true,
    })
}

fn make_workspace() -> Result<DockSnapLayoutWorkspace, DockLayoutError> {
    DockSnapLayoutWorkspace::new(SnapPolicy::default(), make_primary_monitor()?)
}

#[test]
fn test_dock_split_and_resolve_layout() -> Result<(), DockLayoutError> {
    let mut ws = make_workspace()?;
    let playlist = PanelDescriptor::new(PanelId(1), "播放列表", PanelKind::Playlist)?;
    let mixer = PanelDescriptor::new(PanelId(2), "混音台", PanelKind::Mixer)?;
    let browser = PanelDescriptor::new(PanelId(3), "素材浏览器", PanelKind::Browser)?;
    ws.register_panel(playlist)?;
    ws.register_panel(mixer)?;
    ws.register_panel(browser)?;

    let root_leaf = ws.dock_panel_to_root(PanelId(1))?;
    let mixer_leaf = ws.dock_panel(PanelId(2), root_leaf, DockZone::Bottom)?;
    let browser_leaf = ws.dock_panel(PanelId(3), root_leaf, DockZone::Left)?;

    let area = Rect::new(0, 0, 1280, 720)?;
    let (rects, dividers) = ws.resolve_layout(area)?;
    assert_eq!(rects.len(), 3);
    assert_eq!(dividers.len(), 2);
    assert!(rects.contains_key(&root_leaf));
    assert!(rects.contains_key(&mixer_leaf));
    assert!(rects.contains_key(&browser_leaf));

    let report = ws.audit(area)?;
    assert!(report.is_valid);
    assert_eq!(report.docked_panels, 3);
    assert_eq!(report.floating_panels, 0);
    assert_eq!(report.leaf_count, 3);
    assert_eq!(report.split_count, 2);
    Ok(())
}

#[test]
fn test_tab_merge_and_active_tab_switch() -> Result<(), DockLayoutError> {
    let mut ws = make_workspace()?;
    let p1 = PanelDescriptor::new(PanelId(10), "钢琴卷帘", PanelKind::PianoRoll)?;
    let p2 = PanelDescriptor::new(PanelId(11), "自动化编辑器", PanelKind::AutomationEditor)?;
    ws.register_panel(p1)?;
    ws.register_panel(p2)?;

    let leaf = ws.dock_panel_to_root(PanelId(10))?;
    let merged_leaf = ws.dock_panel(PanelId(11), leaf, DockZone::Tab)?;
    assert_eq!(leaf, merged_leaf);

    let area = Rect::new(0, 0, 1000, 600)?;
    let (rects, _) = ws.resolve_layout(area)?;
    let resolved = rects
        .get(&leaf)
        .ok_or_else(|| DockLayoutError::NodeNotFound(leaf))?;
    assert_eq!(resolved.tabs.len(), 2);
    assert_eq!(resolved.active_panel, Some(PanelId(11)));

    ws.set_active_tab(leaf, PanelId(10))?;
    let (rects2, _) = ws.resolve_layout(area)?;
    let resolved2 = rects2
        .get(&leaf)
        .ok_or_else(|| DockLayoutError::NodeNotFound(leaf))?;
    assert_eq!(resolved2.active_panel, Some(PanelId(10)));
    Ok(())
}

#[test]
fn test_undock_floating_collapse_and_reconcile_monitors() -> Result<(), DockLayoutError> {
    let mut ws = make_workspace()?;
    ws.add_monitor(MonitorInfo {
        id: MonitorId(2),
        label: "副显示器".to_string(),
        work_area: Rect::new(1920, 0, 1920, 1080)?,
        scale_permille: 1000,
        is_primary: false,
    })?;
    let p1 = PanelDescriptor::new(PanelId(20), "主面板", PanelKind::Playlist)?;
    let p2 = PanelDescriptor::new(PanelId(21), "检查器", PanelKind::Inspector)?;
    ws.register_panel(p1)?;
    ws.register_panel(p2)?;

    let root_leaf = ws.dock_panel_to_root(PanelId(20))?;
    ws.dock_panel(PanelId(21), root_leaf, DockZone::Right)?;
    let docked_bounds = ws.undock_to_floating(PanelId(21), Rect::new(2200, 100, 320, 400)?)?;
    assert_eq!(docked_bounds.x, 2200);
    assert_eq!(ws.floating_windows().len(), 1);
    assert_eq!(ws.root().map(|r| r.leaf_count()), Some(1));

    ws.remove_monitor(MonitorId(2))?;
    let win = ws
        .floating_windows()
        .get(&PanelId(21))
        .ok_or(DockLayoutError::PanelNotFound(PanelId(21)))?;
    assert_eq!(win.monitor_id, MonitorId(1));
    assert!(win.bounds.x < 1920);
    Ok(())
}

#[test]
fn test_magnetic_snap_to_edges_and_floating_window() -> Result<(), DockLayoutError> {
    let mut ws = make_workspace()?;
    let p1 = PanelDescriptor::new(PanelId(30), "插件A", PanelKind::PluginWindow)?;
    let p2 = PanelDescriptor::new(PanelId(31), "插件B", PanelKind::PluginWindow)?;
    ws.register_panel(p1)?;
    ws.register_panel(p2)?;

    ws.undock_to_floating(PanelId(30), Rect::new(100, 100, 300, 200)?)?;
    ws.undock_to_floating(PanelId(31), Rect::new(500, 100, 300, 200)?)?;

    let area = Rect::new(0, 0, 1920, 1080)?;
    let snap_edge = ws.compute_snap(PanelId(31), Rect::new(8, 6, 300, 200)?, area)?;
    assert_eq!(snap_edge.snapped_bounds.x, 0);
    assert_eq!(snap_edge.snapped_bounds.y, 0);
    assert_eq!(snap_edge.guides.len(), 2);

    let snap_win = ws.compute_snap(PanelId(31), Rect::new(405, 104, 300, 200)?, area)?;
    assert_eq!(snap_win.snapped_bounds.x, 400);
    assert_eq!(snap_win.snapped_bounds.y, 100);
    assert!(!snap_win.guides.is_empty());
    Ok(())
}

#[test]
fn test_resize_split_and_bounds_validation() -> Result<(), DockLayoutError> {
    let mut ws = make_workspace()?;
    ws.register_panel(PanelDescriptor::new(PanelId(40), "A", PanelKind::Playlist)?)?;
    ws.register_panel(PanelDescriptor::new(PanelId(41), "B", PanelKind::Mixer)?)?;
    let leaf = ws.dock_panel_to_root(PanelId(40))?;
    ws.dock_panel(PanelId(41), leaf, DockZone::Right)?;
    let split_id = ws
        .root()
        .map(|r| r.node_id())
        .ok_or_else(|| DockLayoutError::InvalidState("根节点不应为空".to_string()))?;

    assert!(ws.resize_split(split_id, 500).is_err());
    assert!(ws.resize_split(split_id, 9500).is_err());
    ws.resize_split(split_id, 3000)?;
    let (_, dividers) = ws.resolve_layout(Rect::new(0, 0, 1000, 500)?)?;
    assert_eq!(dividers.first().map(|d| d.ratio_bps), Some(3000));
    Ok(())
}

#[test]
fn test_snapshot_checksum_undo_redo_and_summary() -> Result<(), DockLayoutError> {
    let mut ws = make_workspace()?;
    ws.register_panel(PanelDescriptor::new(
        PanelId(50),
        "主表",
        PanelKind::MasterMeter,
    )?)?;
    let before = ws.snapshot();
    ws.dock_panel_to_root(PanelId(50))?;
    assert_eq!(ws.root().map(|r| r.leaf_count()), Some(1));

    let rev_undo = ws.undo()?;
    assert_eq!(rev_undo, before.revision);
    assert!(ws.root().is_none());

    ws.redo()?;
    assert_eq!(ws.root().map(|r| r.leaf_count()), Some(1));

    let mut tampered = ws.snapshot();
    tampered.checksum ^= 0x55;
    assert!(matches!(
        ws.restore_snapshot(&tampered),
        Err(DockLayoutError::SnapshotChecksumMismatch { .. })
    ));

    let summary = ws.render_summary_zh(Rect::new(0, 0, 1920, 1080)?)?;
    assert!(summary.contains("有效=是"));
    Ok(())
}

#[test]
fn test_policy_and_panel_permission_guards() -> Result<(), DockLayoutError> {
    let mut policy = SnapPolicy::default();
    policy.max_dock_depth = 2;
    policy.max_tabs_per_leaf = 1;
    let mut ws = DockSnapLayoutWorkspace::new(policy, make_primary_monitor()?)?;

    let mut locked = PanelDescriptor::new(PanelId(60), "固定走带", PanelKind::Transport)?;
    locked.allow_float = false;
    locked.allow_close = false;
    locked.allow_tab = false;
    ws.register_panel(locked)?;
    let root_leaf = ws.dock_panel_to_root(PanelId(60))?;
    assert!(matches!(
        ws.undock_to_floating(PanelId(60), Rect::new(10, 10, 200, 100)?),
        Err(DockLayoutError::FloatDisallowed(PanelId(60)))
    ));
    assert!(matches!(
        ws.close_panel(PanelId(60)),
        Err(DockLayoutError::CloseDisallowed(PanelId(60)))
    ));

    ws.register_panel(PanelDescriptor::new(
        PanelId(61),
        "扩展A",
        PanelKind::Console,
    )?)?;
    assert!(matches!(
        ws.dock_panel(PanelId(61), root_leaf, DockZone::Tab),
        Err(DockLayoutError::MaxTabsExceeded { .. })
    ));
    ws.dock_panel(PanelId(61), root_leaf, DockZone::Right)?;
    ws.register_panel(PanelDescriptor::new(
        PanelId(62),
        "扩展B",
        PanelKind::Browser,
    )?)?;
    assert!(matches!(
        ws.dock_panel(PanelId(62), root_leaf, DockZone::Bottom),
        Err(DockLayoutError::MaxDepthExceeded { .. })
    ));
    Ok(())
}

#[test]
fn test_hit_test_and_maximize_toggle() -> Result<(), DockLayoutError> {
    let mut ws = make_workspace()?;
    ws.register_panel(PanelDescriptor::new(
        PanelId(70),
        "轨道区",
        PanelKind::Playlist,
    )?)?;
    ws.register_panel(PanelDescriptor::new(
        PanelId(71),
        "独立EQ",
        PanelKind::PluginWindow,
    )?)?;
    let leaf = ws.dock_panel_to_root(PanelId(70))?;
    let area = Rect::new(0, 0, 1000, 800)?;

    let left = ws.hit_test_drop_target(area, 50, 400)?;
    assert_eq!(
        left.map(|t| (t.target_leaf, t.zone)),
        Some((leaf, DockZone::Left))
    );
    let center = ws.hit_test_drop_target(area, 500, 400)?;
    assert_eq!(
        center.map(|t| (t.target_leaf, t.zone)),
        Some((leaf, DockZone::Tab))
    );
    let bottom = ws.hit_test_drop_target(area, 500, 760)?;
    assert_eq!(
        bottom.map(|t| (t.target_leaf, t.zone)),
        Some((leaf, DockZone::Bottom))
    );

    let orig = Rect::new(100, 120, 400, 300)?;
    ws.undock_to_floating(PanelId(71), orig)?;
    let maxed = ws.toggle_maximize(PanelId(71))?;
    assert_eq!(maxed, Rect::new(0, 0, 1920, 1080)?);
    let restored = ws.toggle_maximize(PanelId(71))?;
    assert_eq!(restored, orig);
    Ok(())
}
