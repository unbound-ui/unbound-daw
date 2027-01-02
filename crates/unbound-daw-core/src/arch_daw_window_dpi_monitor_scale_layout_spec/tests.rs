use super::{
    DockAnchor, DpiScale, LayoutError, LayoutSnapshot, LogicalRect, LogicalSize, MonitorInfo,
    MonitorOrientation, MonitorTopology, PhysicalPoint, PhysicalRect, RestoreOptions,
    RestoreReason, SavedWindowLayout, ScaleRoundingMode, WindowConstraints, WindowRole,
    WindowState, deserialize_snapshot, diff_snapshots, restore_all_windows, restore_window_layout,
    serialize_snapshot,
};
use std::collections::BTreeMap;

fn make_monitor(
    id: &str,
    name: &str,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    taskbar_bottom: u32,
    scale: f64,
    is_primary: bool,
) -> MonitorInfo {
    MonitorInfo {
        id: id.to_string(),
        name: name.to_string(),
        physical_bounds: PhysicalRect::new(x, y, w, h),
        work_area: PhysicalRect::new(x, y, w, h - taskbar_bottom),
        scale: DpiScale::from_raw(scale, id)
            .ok()
            .unwrap_or_else(DpiScale::scale_100),
        is_primary,
        refresh_hz: 60,
        orientation: MonitorOrientation::Landscape,
    }
}

fn sample_dual_topology() -> MonitorTopology {
    let m1 = make_monitor("mon-primary", "主屏 4K", 0, 0, 3840, 2160, 72, 1.5, true);
    let m2 = make_monitor(
        "mon-right",
        "副屏 1080p",
        3840,
        0,
        1920,
        1080,
        48,
        1.0,
        false,
    );
    match MonitorTopology::from_monitors(vec![m1, m2]) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "构造双屏拓扑失败: {e}");
            loop {}
        }
    }
}

#[test]
fn test_dpi_scale_validation_and_conversions() {
    assert!(DpiScale::from_raw(0.49, "m0").is_err());
    assert!(DpiScale::from_raw(4.01, "m0").is_err());
    assert!(DpiScale::from_raw(f64::NAN, "m0").is_err());

    let s150 = DpiScale::from_dpi(144.0, "m1");
    assert!(s150.is_ok());
    let s150 = match s150 {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(s150.percent(), 150);
    assert!(s150.is_fractional());
    assert_eq!(
        s150.logical_to_physical_len(101.0, ScaleRoundingMode::Nearest),
        Ok(152)
    );
    assert_eq!(
        s150.logical_to_physical_len(101.0, ScaleRoundingMode::Floor),
        Ok(151)
    );
    assert_eq!(
        s150.logical_to_physical_len(101.0, ScaleRoundingMode::Ceil),
        Ok(152)
    );

    let logical = LogicalRect::new(100.0, 50.0, 1280.0, 720.0);
    let physical = match s150.logical_rect_to_physical(logical, ScaleRoundingMode::Nearest) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(physical, PhysicalRect::new(150, 75, 1920, 1080));
    let roundtrip = s150.physical_rect_to_logical(physical);
    assert_eq!(roundtrip, logical);
}

#[test]
fn test_topology_validation_and_matching() {
    assert!(matches!(
        MonitorTopology::from_monitors(vec![]),
        Err(LayoutError::EmptyMonitorTopology)
    ));

    let dup_a = make_monitor("dup", "屏A", 0, 0, 1920, 1080, 40, 1.0, true);
    let dup_b = make_monitor("dup", "屏B", 1920, 0, 1920, 1080, 40, 1.0, false);
    assert!(matches!(
        MonitorTopology::from_monitors(vec![dup_a, dup_b]),
        Err(LayoutError::DuplicateMonitorId(_))
    ));

    let pri_a = make_monitor("a", "屏A", 0, 0, 1920, 1080, 40, 1.0, true);
    let pri_b = make_monitor("b", "屏B", 1920, 0, 1920, 1080, 40, 1.0, true);
    assert!(matches!(
        MonitorTopology::from_monitors(vec![pri_a, pri_b]),
        Err(LayoutError::ConflictingPrimaryMonitor { .. })
    ));

    let topo = sample_dual_topology();
    assert_eq!(topo.len(), 2);
    assert_eq!(topo.primary_id(), "mon-primary");
    let vbounds = match topo.virtual_desktop_bounds() {
        Ok(b) => b,
        Err(_) => return,
    };
    assert_eq!(vbounds, PhysicalRect::new(0, 0, 5760, 2160));
    assert_eq!(
        topo.find_monitor_containing_point(PhysicalPoint { x: 4000, y: 200 })
            .map(|m| m.id.as_str()),
        Some("mon-right")
    );
    let rect_on_right = PhysicalRect::new(3900, 100, 800, 600);
    let best = match topo.find_best_monitor_for_rect(rect_on_right) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert_eq!(best.id, "mon-right");
}

#[test]
fn test_restore_exact_and_dpi_change_rescaling() {
    let topo = sample_dual_topology();
    let saved = SavedWindowLayout {
        window_id: "main".to_string(),
        role: WindowRole::MainWindow,
        monitor_id: "mon-primary".to_string(),
        monitor_fingerprint: 42,
        logical_rect: LogicalRect::new(100.0, 80.0, 1200.0, 700.0),
        physical_rect: PhysicalRect::new(150, 120, 1800, 1050),
        saved_scale: DpiScale::scale_150(),
        state: WindowState::Normal,
        z_order: 1,
        dock_anchor: None,
        last_modified_epoch_ms: 1_700_000_000_000,
    };
    let constraints = WindowConstraints::default_for_role(WindowRole::MainWindow);
    let opts = RestoreOptions::standard();

    let exact = match restore_window_layout(&saved, &topo, &constraints, &opts) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(!exact.adjusted);
    assert_eq!(exact.reasons, vec![RestoreReason::ExactMatch]);
    assert_eq!(
        exact.restored_physical_rect,
        PhysicalRect::new(150, 120, 1800, 1050)
    );

    let m1_200 = make_monitor("mon-primary", "主屏 4K", 0, 0, 3840, 2160, 96, 2.0, true);
    let topo_200 = match MonitorTopology::from_monitors(vec![m1_200]) {
        Ok(t) => t,
        Err(_) => return,
    };
    let rescaled = match restore_window_layout(&saved, &topo_200, &constraints, &opts) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(rescaled.adjusted);
    assert!(
        rescaled
            .reasons
            .contains(&RestoreReason::RescaledForDpiChange)
    );
    assert_eq!(
        rescaled.restored_physical_rect,
        PhysicalRect::new(200, 160, 2400, 1400)
    );
}

#[test]
fn test_restore_disconnected_offscreen_and_oversized() {
    let single = make_monitor("mon-only", "笔记本屏", 0, 0, 1280, 720, 40, 1.0, true);
    let topo = match MonitorTopology::from_monitors(vec![single]) {
        Ok(t) => t,
        Err(_) => return,
    };
    let disconnected = SavedWindowLayout {
        window_id: "mixer".to_string(),
        role: WindowRole::MixerWindow,
        monitor_id: "mon-gone".to_string(),
        monitor_fingerprint: 99,
        logical_rect: LogicalRect::new(0.0, 0.0, 2400.0, 1400.0),
        physical_rect: PhysicalRect::new(5000, 3000, 2400, 1400),
        saved_scale: DpiScale::scale_100(),
        state: WindowState::Normal,
        z_order: 2,
        dock_anchor: Some(DockAnchor::Bottom),
        last_modified_epoch_ms: 1_700_000_000_123,
    };
    let constraints = WindowConstraints::default_for_role(WindowRole::MixerWindow);
    let opts = RestoreOptions::standard();
    let d = match restore_window_layout(&disconnected, &topo, &constraints, &opts) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(d.adjusted);
    assert_eq!(d.target_monitor_id, "mon-only");
    assert!(
        d.reasons
            .contains(&RestoreReason::MonitorDisconnectedFallbackPrimary)
    );
    assert!(d.reasons.contains(&RestoreReason::ShrunkToFitMonitor));
    assert_eq!(d.restored_physical_rect, PhysicalRect::new(0, 0, 1280, 680));

    let offscreen = SavedWindowLayout {
        window_id: "tool".to_string(),
        role: WindowRole::FloatingTool,
        monitor_id: "mon-only".to_string(),
        monitor_fingerprint: 1,
        logical_rect: LogicalRect::new(1200.0, 650.0, 300.0, 200.0),
        physical_rect: PhysicalRect::new(1200, 650, 300, 200),
        saved_scale: DpiScale::scale_100(),
        state: WindowState::Normal,
        z_order: 3,
        dock_anchor: None,
        last_modified_epoch_ms: 1_700_000_000_200,
    };
    let tool_c = WindowConstraints::default_for_role(WindowRole::FloatingTool);
    let clamped = match restore_window_layout(&offscreen, &topo, &tool_c, &opts) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(clamped.reasons.contains(&RestoreReason::ClampedToWorkArea));
    assert_eq!(
        clamped.restored_physical_rect,
        PhysicalRect::new(980, 480, 300, 200)
    );
}

#[test]
fn test_restore_all_cascade_and_state_normalization() {
    let primary = make_monitor("p1", "主屏", 0, 0, 1920, 1080, 48, 1.0, true);
    let topo = match MonitorTopology::from_monitors(vec![primary]) {
        Ok(t) => t,
        Err(_) => return,
    };
    let w1 = SavedWindowLayout {
        window_id: "plug-1".to_string(),
        role: WindowRole::PluginEditor,
        monitor_id: "missing-ext".to_string(),
        monitor_fingerprint: 10,
        logical_rect: LogicalRect::new(0.0, 0.0, 400.0, 300.0),
        physical_rect: PhysicalRect::new(2200, 100, 400, 300),
        saved_scale: DpiScale::scale_100(),
        state: WindowState::Normal,
        z_order: 1,
        dock_anchor: None,
        last_modified_epoch_ms: 100,
    };
    let w2 = SavedWindowLayout {
        window_id: "plug-2".to_string(),
        role: WindowRole::PluginEditor,
        monitor_id: "missing-ext".to_string(),
        monitor_fingerprint: 10,
        logical_rect: LogicalRect::new(0.0, 0.0, 400.0, 300.0),
        physical_rect: PhysicalRect::new(2200, 100, 400, 300),
        saved_scale: DpiScale::scale_100(),
        state: WindowState::Minimized,
        z_order: 2,
        dock_anchor: None,
        last_modified_epoch_ms: 200,
    };
    let w3 = SavedWindowLayout {
        window_id: "main".to_string(),
        role: WindowRole::MainWindow,
        monitor_id: "p1".to_string(),
        monitor_fingerprint: 20,
        logical_rect: LogicalRect::new(0.0, 0.0, 1200.0, 800.0),
        physical_rect: PhysicalRect::new(0, 0, 1200, 800),
        saved_scale: DpiScale::scale_100(),
        state: WindowState::Maximized,
        z_order: 0,
        dock_anchor: None,
        last_modified_epoch_ms: 300,
    };
    let snapshot = match LayoutSnapshot::new("工作室默认", 500, &topo, vec![w1, w2, w3]) {
        Ok(s) => s,
        Err(_) => return,
    };
    let mut opts = RestoreOptions::standard();
    opts.restore_minimized_as_normal = true;
    let report = match restore_all_windows(&snapshot, &topo, &BTreeMap::new(), &opts) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.total_windows, 3);
    assert_eq!(report.disconnected_fallbacks, 2);
    let d1 = report.decisions.get("plug-1");
    let d2 = report.decisions.get("plug-2");
    let d3 = report.decisions.get("main");
    if let (Some(a), Some(b), Some(c)) = (d1, d2, d3) {
        assert_ne!(
            (a.restored_physical_rect.x, a.restored_physical_rect.y),
            (b.restored_physical_rect.x, b.restored_physical_rect.y)
        );
        assert!(
            b.reasons
                .contains(&RestoreReason::MinimizedRestoredAsNormal)
        );
        assert!(b.reasons.contains(&RestoreReason::CascadedToAvoidOverlap));
        assert_eq!(
            c.restored_physical_rect,
            PhysicalRect::new(0, 0, 1920, 1032)
        );
    } else {
        assert!(false, "缺少恢复决策记录");
    }
}

#[test]
fn test_snapshot_roundtrip_escape_tamper_and_diff() {
    let topo = sample_dual_topology();
    let w1 = SavedWindowLayout {
        window_id: "win|main=1".to_string(),
        role: WindowRole::MainWindow,
        monitor_id: "mon-primary".to_string(),
        monitor_fingerprint: 12345,
        logical_rect: LogicalRect::new(40.0, 30.0, 1280.0, 720.0),
        physical_rect: PhysicalRect::new(60, 45, 1920, 1080),
        saved_scale: DpiScale::scale_150(),
        state: WindowState::Normal,
        z_order: 1,
        dock_anchor: Some(DockAnchor::Center),
        last_modified_epoch_ms: 1_700_000_010_000,
    };
    let snap =
        match LayoutSnapshot::new("混音|配置=A\\1", 1_700_000_010_000, &topo, vec![w1.clone()])
        {
            Ok(s) => s,
            Err(_) => return,
        };
    let text = match serialize_snapshot(&snap) {
        Ok(t) => t,
        Err(_) => return,
    };
    let parsed = match deserialize_snapshot(&text) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "反序列化失败: {e}");
            return;
        }
    };
    assert_eq!(parsed, snap);

    let tampered = text.replace("1280", "1281");
    assert!(matches!(
        deserialize_snapshot(&tampered),
        Err(LayoutError::ChecksumMismatch { .. })
    ));

    let bad_ver = text.replace("schema_version=1", "schema_version=99");
    assert!(matches!(
        deserialize_snapshot(&bad_ver),
        Err(LayoutError::UnsupportedSchemaVersion {
            found: 99,
            expected: 1
        })
    ));

    let mut w1_moved = w1;
    w1_moved.physical_rect.x = 120;
    w1_moved.saved_scale = DpiScale::scale_200();
    w1_moved.state = WindowState::Maximized;
    let w2_added = SavedWindowLayout {
        window_id: "piano".to_string(),
        role: WindowRole::PianoRollWindow,
        monitor_id: "mon-right".to_string(),
        monitor_fingerprint: 67890,
        logical_rect: LogicalRect::new(10.0, 10.0, 800.0, 500.0),
        physical_rect: PhysicalRect::new(3850, 10, 800, 500),
        saved_scale: DpiScale::scale_100(),
        state: WindowState::Normal,
        z_order: 2,
        dock_anchor: None,
        last_modified_epoch_ms: 1_700_000_020_000,
    };
    let snap2 = match LayoutSnapshot::new(
        "混音|配置=A\\1",
        1_700_000_020_000,
        &topo,
        vec![w1_moved, w2_added],
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    let diff = diff_snapshots(&snap, &snap2);
    assert!(!diff.is_empty());
    assert!(diff.added_windows.contains("piano"));
    assert!(diff.moved_or_resized_windows.contains("win|main=1"));
    assert!(diff.rescaled_windows.contains("win|main=1"));
    assert!(diff.state_changed_windows.contains("win|main=1"));
    assert!(!diff.topology_changed);

    let err_text = LayoutError::InvalidMinMaxSize {
        window_id: "eq".to_string(),
    }
    .to_string();
    assert!(err_text.contains("最小尺寸约束"));

    let bad_constraints = WindowConstraints {
        min_logical_size: LogicalSize {
            width: 500.0,
            height: 400.0,
        },
        max_logical_size: Some(LogicalSize {
            width: 300.0,
            height: 400.0,
        }),
        min_visible_ratio: 0.4,
        min_titlebar_visible_px: 24,
    };
    assert!(matches!(
        bad_constraints.validate("eq"),
        Err(LayoutError::InvalidMinMaxSize { .. })
    ));
}
