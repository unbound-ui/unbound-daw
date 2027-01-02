use super::{
    DockZone, DpiScalePermille, LayoutError, MonitorDescriptor, MonitorOrientation,
    MonitorTopology, PanelKind, RecoveryActionKind, RecoveryPolicy, RectPx, SizeConstraints,
    WindowState, WorkspaceLayoutRegistry, WorkspacePanelSpec, WorkspaceWindowLayout,
    diff_snapshots,
};

fn build_dual_heterogeneous_topology() -> MonitorTopology {
    let mut topology = MonitorTopology::new();
    let primary = MonitorDescriptor::new(
        "mon-primary",
        "主显示器 4K",
        true,
        RectPx::new(0, 0, 3840, 2160).ok().unwrap_or(RectPx {
            x: 0,
            y: 0,
            width: 3840,
            height: 2160,
        }),
        RectPx::new(0, 0, 3840, 2080).ok().unwrap_or(RectPx {
            x: 0,
            y: 0,
            width: 3840,
            height: 2080,
        }),
        DpiScalePermille::new(2000)
            .ok()
            .unwrap_or(DpiScalePermille::standard_100()),
        60_000,
        MonitorOrientation::Landscape,
        true,
    );
    if let Ok(m) = primary {
        let _ = topology.register_monitor(m);
    }

    let secondary = MonitorDescriptor::new(
        "mon-side",
        "副显示器 1080P",
        false,
        RectPx::new(3840, 0, 1920, 1080).ok().unwrap_or(RectPx {
            x: 3840,
            y: 0,
            width: 1920,
            height: 1080,
        }),
        RectPx::new(3840, 0, 1920, 1040).ok().unwrap_or(RectPx {
            x: 3840,
            y: 0,
            width: 1920,
            height: 1040,
        }),
        DpiScalePermille::new(1250)
            .ok()
            .unwrap_or(DpiScalePermille::standard_100()),
        144_000,
        MonitorOrientation::Landscape,
        false,
    );
    if let Ok(m) = secondary {
        let _ = topology.register_monitor(m);
    }
    topology
}

fn default_constraints() -> SizeConstraints {
    SizeConstraints {
        min_width_dip: 200,
        min_height_dip: 160,
        max_width_dip: Some(2400),
        max_height_dip: Some(1600),
        allow_float: true,
        allow_cross_monitor: true,
    }
}

#[test]
fn dpi_scale_round_trip_and_validation() {
    assert!(DpiScalePermille::new(400).is_err());
    assert!(DpiScalePermille::new(4500).is_err());

    let scale_150 = DpiScalePermille::new(1500);
    assert!(scale_150.is_ok());
    if let Ok(s) = scale_150 {
        assert!(s.is_fractional());
        assert_eq!(s.effective_dpi(), 144);
        assert_eq!(s.percent_label(), "150%");
        assert_eq!(s.logical_to_physical(100), Ok(150));
        assert_eq!(s.physical_to_logical(150), Ok(100));
    }

    let scale_125 = DpiScalePermille::new(1250);
    let scale_200 = DpiScalePermille::new(2000);
    if let (Ok(s125), Ok(s200)) = (scale_125, scale_200) {
        assert_eq!(DpiScalePermille::convert_value(1000, s125, s200), Ok(1600));
        assert_eq!(DpiScalePermille::convert_value(1600, s200, s125), Ok(1000));
    }
}

#[test]
fn topology_detects_heterogeneous_dpi_and_rejects_overlap() {
    let mut topology = build_dual_heterogeneous_topology();
    assert_eq!(topology.connected_count(), 2);
    assert!(topology.has_heterogeneous_dpi());
    assert_eq!(topology.distinct_scale_count(), 2);

    let overlap_mon = MonitorDescriptor::new(
        "mon-overlap",
        "重叠测试显示器",
        false,
        RectPx {
            x: 1000,
            y: 0,
            width: 1920,
            height: 1080,
        },
        RectPx {
            x: 1000,
            y: 0,
            width: 1920,
            height: 1040,
        },
        DpiScalePermille::standard_100(),
        60_000,
        MonitorOrientation::Landscape,
        false,
    );
    if let Ok(m) = overlap_mon {
        let err = topology.register_monitor(m);
        assert!(matches!(err, Err(LayoutError::OverlappingMonitors { .. })));
    }
}

#[test]
fn disconnect_secondary_monitor_migrates_and_rescales_window_safely() {
    let topology = build_dual_heterogeneous_topology();
    let policy = RecoveryPolicy::default();
    let registry_res = WorkspaceLayoutRegistry::new(topology, policy);
    assert!(registry_res.is_ok());
    let Ok(mut registry) = registry_res else {
        return;
    };

    let side_scale = DpiScalePermille::new(1250);
    let win_res = side_scale.and_then(|s| {
        WorkspaceWindowLayout::new(
            "win-mixer",
            "独立调音台",
            "mon-side",
            RectPx {
                x: 100,
                y: 80,
                width: 800,
                height: 600,
            },
            RectPx {
                x: 3965,
                y: 100,
                width: 1000,
                height: 750,
            },
            s,
            WindowState::Normal,
            2,
            false,
            false,
        )
    });
    assert!(win_res.is_ok());
    if let Ok(win) = win_res {
        assert!(registry.upsert_window(win).is_ok());
    }

    let report_res = registry.handle_monitor_disconnect("mon-side");
    assert!(report_res.is_ok());
    if let Ok(report) = report_res {
        assert_eq!(report.migrated_count, 1);
        assert_eq!(report.rescaled_count, 1);
        assert_eq!(report.entries.len(), 1);
        let entry = &report.entries[0];
        assert_eq!(entry.target_monitor_id, "mon-primary");
        assert!(entry.actions.contains(&RecoveryActionKind::MovedToPrimary));
        assert!(entry.actions.contains(&RecoveryActionKind::RescaledForDpi));
        assert_eq!(entry.new_physical_rect.width, 1600);
        assert_eq!(entry.new_physical_rect.height, 1200);
    }

    let audit = registry.audit();
    assert_eq!(audit.offscreen_window_count, 0);
    assert_eq!(audit.stale_scale_window_count, 0);
    assert_eq!(audit.health_score_bps, 10_000);
}

#[test]
fn locked_window_is_preserved_during_recompute_and_cannot_be_removed() {
    let topology = build_dual_heterogeneous_topology();
    let Ok(mut registry) = WorkspaceLayoutRegistry::new(topology, RecoveryPolicy::default()) else {
        return;
    };
    let Ok(scale) = DpiScalePermille::new(2000) else {
        return;
    };
    let Ok(win) = WorkspaceWindowLayout::new(
        "win-main",
        "主工作区",
        "mon-primary",
        RectPx {
            x: 0,
            y: 0,
            width: 1400,
            height: 900,
        },
        RectPx {
            x: 0,
            y: 0,
            width: 2800,
            height: 1800,
        },
        scale,
        WindowState::Normal,
        1,
        true,
        false,
    ) else {
        return;
    };
    assert!(registry.upsert_window(win).is_ok());

    let remove_err = registry.remove_window("win-main");
    assert!(matches!(remove_err, Err(LayoutError::WindowLocked { .. })));

    let mut next_topology = registry.topology().clone();
    assert!(
        next_topology
            .set_scale("mon-primary", DpiScalePermille::standard_100())
            .is_ok()
    );
    let report_res = registry.recompute_for_topology(next_topology);
    assert!(report_res.is_ok());
    if let Ok(report) = report_res {
        assert_eq!(report.unchanged_count, 1);
        assert_eq!(report.warnings_zh.len(), 1);
        assert_eq!(
            report.entries[0].actions,
            vec![RecoveryActionKind::Unchanged]
        );
    }
}

#[test]
fn panel_docking_enforces_floating_and_cross_monitor_constraints() {
    let topology = build_dual_heterogeneous_topology();
    let Ok(mut registry) = WorkspaceLayoutRegistry::new(topology, RecoveryPolicy::default()) else {
        return;
    };
    let Ok(s200) = DpiScalePermille::new(2000) else {
        return;
    };
    let Ok(s125) = DpiScalePermille::new(1250) else {
        return;
    };
    let Ok(main_win) = WorkspaceWindowLayout::new(
        "win-main",
        "主窗口",
        "mon-primary",
        RectPx {
            x: 0,
            y: 0,
            width: 1600,
            height: 900,
        },
        RectPx {
            x: 0,
            y: 0,
            width: 3200,
            height: 1800,
        },
        s200,
        WindowState::Maximized,
        1,
        false,
        false,
    ) else {
        return;
    };
    let Ok(side_win) = WorkspaceWindowLayout::new(
        "win-side",
        "副窗口",
        "mon-side",
        RectPx {
            x: 0,
            y: 0,
            width: 1200,
            height: 700,
        },
        RectPx {
            x: 3840,
            y: 0,
            width: 1500,
            height: 875,
        },
        s125,
        WindowState::Normal,
        2,
        false,
        false,
    ) else {
        return;
    };
    assert!(registry.upsert_window(main_win).is_ok());
    assert!(registry.upsert_window(side_win).is_ok());

    let strict_constraints = SizeConstraints {
        allow_float: false,
        allow_cross_monitor: false,
        ..default_constraints()
    };
    let panel_res = WorkspacePanelSpec::new(
        "panel-arrange",
        "编曲视图",
        PanelKind::Arrange,
        DockZone::Center,
        0,
        "win-main",
        true,
        true,
        Some("main-tabs"),
        1200,
        700,
        strict_constraints,
    );
    assert!(panel_res.is_ok());
    if let Ok(panel) = panel_res {
        assert!(registry.upsert_panel(panel).is_ok());
    }

    let float_err = registry.dock_panel("panel-arrange", "win-main", DockZone::Floating, 1, None);
    assert!(matches!(
        float_err,
        Err(LayoutError::PanelFloatingDenied { .. })
    ));

    let cross_err = registry.dock_panel("panel-arrange", "win-side", DockZone::Center, 0, None);
    assert!(matches!(
        cross_err,
        Err(LayoutError::PanelCrossMonitorDenied { .. })
    ));

    let same_mon_ok = registry.dock_panel(
        "panel-arrange",
        "win-main",
        DockZone::TabGroup,
        2,
        Some("workspace-a"),
    );
    assert!(same_mon_ok.is_ok());
}

#[test]
fn snapshot_checksum_detects_tampering_and_diff_tracks_changes() {
    let topology = build_dual_heterogeneous_topology();
    let Ok(mut registry) = WorkspaceLayoutRegistry::new(topology, RecoveryPolicy::default()) else {
        return;
    };
    let Ok(s200) = DpiScalePermille::new(2000) else {
        return;
    };
    let Ok(win) = WorkspaceWindowLayout::new(
        "win-main",
        "主窗口",
        "mon-primary",
        RectPx {
            x: 10,
            y: 10,
            width: 1200,
            height: 800,
        },
        RectPx {
            x: 20,
            y: 20,
            width: 2400,
            height: 1600,
        },
        s200,
        WindowState::Normal,
        1,
        false,
        false,
    ) else {
        return;
    };
    assert!(registry.upsert_window(win).is_ok());

    let Ok(base_snap) = registry.create_snapshot("profile-base") else {
        return;
    };
    assert!(base_snap.verify().is_ok());

    let mut tampered = base_snap.clone();
    tampered.revision = tampered.revision.saturating_add(99);
    assert!(matches!(
        tampered.verify(),
        Err(LayoutError::SnapshotChecksumMismatch { .. })
    ));

    let Ok(moved_entry) = registry.move_window_to_monitor("win-main", "mon-side") else {
        return;
    };
    assert_eq!(moved_entry.target_monitor_id, "mon-side");

    let Ok(next_snap) = registry.create_snapshot("profile-next") else {
        return;
    };
    let diff = diff_snapshots(&base_snap, &next_snap);
    assert_eq!(diff.moved_windows, vec!["win-main".to_string()]);
    assert!(diff.summary_zh.contains("变动1"));

    let restored = registry.restore_snapshot(&base_snap);
    assert!(restored.is_ok());
    assert_eq!(
        registry
            .windows()
            .get("win-main")
            .map(|w| w.monitor_id.as_str()),
        Some("mon-primary")
    );
}
