use super::*;

fn dual_monitor_topology() -> MonitorTopology {
    let primary = MonitorProfile {
        id: "mon-primary".to_string(),
        display_name: "主屏 4K".to_string(),
        edid_fingerprint: "EDID-AAA-111".to_string(),
        is_primary: true,
        bounds_px: PhysicalRect {
            x: 0,
            y: 0,
            width: 3840,
            height: 2160,
        },
        work_area_px: PhysicalRect {
            x: 0,
            y: 0,
            width: 3840,
            height: 2080,
        },
        scale_bps: 20_000,
        orientation: MonitorOrientation::Landscape,
    };
    let secondary = MonitorProfile {
        id: "mon-secondary".to_string(),
        display_name: "副屏 1440p".to_string(),
        edid_fingerprint: "EDID-BBB-222".to_string(),
        is_primary: false,
        bounds_px: PhysicalRect {
            x: 3840,
            y: 0,
            width: 2560,
            height: 1440,
        },
        work_area_px: PhysicalRect {
            x: 3840,
            y: 0,
            width: 2560,
            height: 1392,
        },
        scale_bps: 12_500,
        orientation: MonitorOrientation::Landscape,
    };
    match MonitorTopology::new("mon-primary".to_string(), vec![primary, secondary]) {
        Ok(topo) => topo,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            MonitorTopology {
                primary_id: String::new(),
                monitors: BTreeMap::new(),
            }
        }
    }
}

fn sample_snapshot() -> DockLayoutSnapshot {
    let mut docked_panels = BTreeMap::new();
    docked_panels.insert(
        "mixer".to_string(),
        DockedPanelState {
            panel_id: "mixer".to_string(),
            zone: DockZone::Bottom,
            tab_group_id: "bottom-tabs".to_string(),
            tab_order: 2,
            preferred_logical_size: (800, 260),
            min_logical_size: (400, 180),
            max_logical_size: Some((1600, 500)),
            collapsed: false,
            visible: true,
        },
    );
    docked_panels.insert(
        "inspector".to_string(),
        DockedPanelState {
            panel_id: "inspector".to_string(),
            zone: DockZone::Right,
            tab_group_id: "right-tabs".to_string(),
            tab_order: 0,
            preferred_logical_size: (320, 600),
            min_logical_size: (240, 300),
            max_logical_size: None,
            collapsed: false,
            visible: true,
        },
    );

    let mut floating_windows = BTreeMap::new();
    floating_windows.insert(
        "analyzer".to_string(),
        FloatingWindowState {
            panel_id: "analyzer".to_string(),
            saved_monitor_id: "mon-secondary".to_string(),
            saved_edid_fingerprint: "EDID-BBB-222".to_string(),
            saved_scale_bps: 10_000,
            logical_rect: LogicalRect {
                x: 3200,
                y: 80,
                width: 640,
                height: 420,
            },
            min_logical_size: (320, 200),
            max_logical_size: Some((1200, 900)),
            z_order: 3,
            always_on_top: false,
            is_minimized: false,
            is_maximized: false,
        },
    );

    let mut splits = BTreeMap::new();
    splits.insert(
        "main-split".to_string(),
        SplitRatioSpec {
            split_id: "main-split".to_string(),
            axis: SplitAxis::Horizontal,
            ratio_bps: 7_500,
            first_min_logical: 600,
            second_min_logical: 300,
        },
    );

    DockLayoutSnapshot {
        schema_version: 1,
        profile_name: "双屏混音布局".to_string(),
        saved_topology_fingerprint: "baseline".to_string(),
        primary_scale_bps: 20_000,
        docked_panels,
        floating_windows,
        splits,
    }
}

#[test]
fn restore_dual_monitor_with_dpi_rescale() {
    let topology = dual_monitor_topology();
    let snapshot = sample_snapshot();
    let policy = RestorePolicy::default();
    let res = RestoreEngine::restore(&snapshot, &topology, &policy);
    assert!(res.is_ok());
    if let Ok(result) = res {
        assert_eq!(result.rebound_count, 0);
        assert_eq!(result.rescaled_count, 1);
        let analyzer = result.floating_windows.get("analyzer");
        assert!(analyzer.is_some());
        if let Some(win) = analyzer {
            assert_eq!(win.target_monitor_id, "mon-secondary");
            assert_eq!(win.target_scale_bps, 12_500);
            assert!(win.was_rescaled);
            assert!(win.physical_rect.x >= 3840);
            assert!(win.physical_rect.right() <= 6400);
        }
    }
}

#[test]
fn rebind_missing_monitor_by_edid_fingerprint() {
    let mut topology = dual_monitor_topology();
    let secondary = topology.monitors.remove("mon-secondary");
    if let Some(mut mon) = secondary {
        mon.id = "mon-renamed".to_string();
        topology.monitors.insert(mon.id.clone(), mon);
    }
    let snapshot = sample_snapshot();
    let policy = RestorePolicy::default();
    let res = RestoreEngine::restore(&snapshot, &topology, &policy);
    assert!(res.is_ok());
    if let Ok(result) = res {
        assert_eq!(result.rebound_count, 1);
        if let Some(win) = result.floating_windows.get("analyzer") {
            assert_eq!(win.target_monitor_id, "mon-renamed");
            assert!(win.was_rebound);
        }
        let has_edid_diag = result
            .diagnostics
            .iter()
            .any(|d| d.code == RestoreDiagnosticCode::MonitorReboundByEdid);
        assert!(has_edid_diag);
    }
}

#[test]
fn exact_mode_fails_when_monitor_missing() {
    let mut topology = dual_monitor_topology();
    topology.monitors.remove("mon-secondary");
    let snapshot = sample_snapshot();
    let mut policy = RestorePolicy::default();
    policy.mode = RestoreMode::Exact;
    let res = RestoreEngine::restore(&snapshot, &topology, &policy);
    assert!(matches!(res, Err(RestoreError::ExactMonitorUnavailable(_))));
}

#[test]
fn compact_mode_collapses_side_panels_and_supports_override() {
    let topology = dual_monitor_topology();
    let snapshot = sample_snapshot();
    let mut policy = RestorePolicy::default();
    policy.mode = RestoreMode::SingleMonitorCompact;
    let res = RestoreEngine::restore(&snapshot, &topology, &policy);
    assert!(res.is_ok());
    if let Ok(result) = res {
        if let Some(inspector) = result.docked_panels.get("inspector") {
            assert!(inspector.collapsed);
        }
    }

    policy
        .panel_overrides
        .insert("inspector".to_string(), PanelRestorePolicy::ForceVisible);
    let res_override = RestoreEngine::restore(&snapshot, &topology, &policy);
    assert!(res_override.is_ok());
    if let Ok(result) = res_override {
        if let Some(inspector) = result.docked_panels.get("inspector") {
            assert!(!inspector.collapsed);
            assert!(inspector.visible);
        }
    }
}

#[test]
fn offscreen_titlebar_is_recovered_to_work_area() {
    let topology = dual_monitor_topology();
    let mut snapshot = sample_snapshot();
    if let Some(win) = snapshot.floating_windows.get_mut("analyzer") {
        win.saved_monitor_id = "mon-primary".to_string();
        win.saved_scale_bps = 20_000;
        win.logical_rect = LogicalRect {
            x: -1000,
            y: -500,
            width: 500,
            height: 300,
        };
    }
    let res = RestoreEngine::restore(&snapshot, &topology, &RestorePolicy::default());
    assert!(res.is_ok());
    if let Ok(result) = res {
        assert_eq!(result.clamped_count, 1);
        if let Some(win) = result.floating_windows.get("analyzer") {
            assert!(win.physical_rect.x >= 0);
            assert!(win.physical_rect.y >= 0);
        }
        let recovered = result
            .diagnostics
            .iter()
            .any(|d| d.code == RestoreDiagnosticCode::TitleBarRecovered);
        assert!(recovered);
    }
}

#[test]
fn duplicate_tab_orders_are_normalized_and_splits_clamped() {
    let topology = dual_monitor_topology();
    let mut snapshot = sample_snapshot();
    snapshot.docked_panels.insert(
        "browser".to_string(),
        DockedPanelState {
            panel_id: "browser".to_string(),
            zone: DockZone::Bottom,
            tab_group_id: "bottom-tabs".to_string(),
            tab_order: 2,
            preferred_logical_size: (400, 220),
            min_logical_size: (200, 120),
            max_logical_size: None,
            collapsed: false,
            visible: true,
        },
    );
    if let Some(split) = snapshot.splits.get_mut("main-split") {
        split.ratio_bps = 9_800;
    }
    let res = RestoreEngine::restore(&snapshot, &topology, &RestorePolicy::default());
    assert!(res.is_ok());
    if let Ok(result) = res {
        let a = result.docked_panels.get("browser").map(|p| p.tab_order);
        let b = result.docked_panels.get("mixer").map(|p| p.tab_order);
        assert_eq!(a, Some(0));
        assert_eq!(b, Some(1));
        if let Some(split) = result.splits.get("main-split") {
            assert!(split.clamped);
            assert!(split.ratio_bps < 9_800);
        }
    }
}

#[test]
fn compare_results_detects_mode_differences() {
    let topology = dual_monitor_topology();
    let snapshot = sample_snapshot();
    let before = RestoreEngine::restore(&snapshot, &topology, &RestorePolicy::default());
    let mut safe_policy = RestorePolicy::default();
    safe_policy.mode = RestoreMode::SafePrimaryOnly;
    let after = RestoreEngine::restore(&snapshot, &topology, &safe_policy);
    assert!(before.is_ok() && after.is_ok());
    if let (Ok(b), Ok(a)) = (before, after) {
        let diff = RestoreEngine::compare_results(&b, &a);
        assert!(diff.moved_floating_panels.contains("analyzer"));
    }
}

#[test]
fn validation_rejects_bad_schema_and_empty_topology() {
    let topology = dual_monitor_topology();
    let mut snapshot = sample_snapshot();
    snapshot.schema_version = 99;
    let res = RestoreEngine::restore(&snapshot, &topology, &RestorePolicy::default());
    assert!(matches!(
        res,
        Err(RestoreError::UnsupportedSchemaVersion(99))
    ));

    let empty = MonitorTopology::new("missing".to_string(), Vec::new());
    assert!(matches!(empty, Err(RestoreError::InvalidTopology(_))));
}
