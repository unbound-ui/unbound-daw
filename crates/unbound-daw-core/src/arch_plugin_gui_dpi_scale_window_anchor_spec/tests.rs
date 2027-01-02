use super::*;

fn sample_primary_monitor() -> MonitorDescriptor {
    MonitorDescriptor {
        id: 1,
        name: "主屏-4K".to_string(),
        is_primary: true,
        physical_bounds: PhysicalRect {
            x: 0,
            y: 0,
            width: 3840,
            height: 2160,
        },
        work_area: PhysicalRect {
            x: 0,
            y: 0,
            width: 3840,
            height: 2080,
        },
        dpi_scale: match DpiScale::uniform(2.0) {
            Ok(s) => s,
            Err(_) => DpiScale {
                scale_x: 1.0,
                scale_y: 1.0,
            },
        },
    }
}

fn sample_secondary_monitor() -> MonitorDescriptor {
    MonitorDescriptor {
        id: 2,
        name: "副屏-1080p".to_string(),
        is_primary: false,
        physical_bounds: PhysicalRect {
            x: 3840,
            y: 0,
            width: 1920,
            height: 1080,
        },
        work_area: PhysicalRect {
            x: 3840,
            y: 0,
            width: 1920,
            height: 1032,
        },
        dpi_scale: match DpiScale::uniform(1.0) {
            Ok(s) => s,
            Err(_) => DpiScale {
                scale_x: 1.0,
                scale_y: 1.0,
            },
        },
    }
}

fn sample_fractional_monitor() -> MonitorDescriptor {
    MonitorDescriptor {
        id: 3,
        name: "扩展屏-125%".to_string(),
        is_primary: false,
        physical_bounds: PhysicalRect {
            x: -2560,
            y: 0,
            width: 2560,
            height: 1440,
        },
        work_area: PhysicalRect {
            x: -2560,
            y: 40,
            width: 2560,
            height: 1360,
        },
        dpi_scale: match DpiScale::from_dpi(120, 120) {
            Ok(s) => s,
            Err(_) => DpiScale {
                scale_x: 1.0,
                scale_y: 1.0,
            },
        },
    }
}

#[test]
fn logical_physical_bidirectional_roundtrip_standard_and_fractional() {
    let scale_2x = DpiScale::uniform(2.0);
    assert!(scale_2x.is_ok());
    let Ok(s2) = scale_2x else { return };
    assert_eq!(s2.dpi_x(), 192);
    assert_eq!(s2.dpi_y(), 192);

    let logical = LogicalRect {
        x: 100.0,
        y: 50.0,
        width: 640.0,
        height: 360.0,
    };
    let phys_res = logical_rect_to_physical(logical, s2, RoundingMode::Nearest);
    assert!(phys_res.is_ok());
    let Ok(phys) = phys_res else { return };
    assert_eq!(phys.x, 200);
    assert_eq!(phys.y, 100);
    assert_eq!(phys.width, 1280);
    assert_eq!(phys.height, 720);

    let back_res = physical_rect_to_logical(phys, s2);
    assert!(back_res.is_ok());
    let Ok(back) = back_res else { return };
    assert_eq!(back, logical);

    let drift_2x = roundtrip_drift_logical(logical, s2, RoundingMode::Nearest);
    assert!(matches!(drift_2x, Ok(d) if d == 0.0));

    let scale_125 = DpiScale::from_dpi(120, 120);
    assert!(scale_125.is_ok());
    let Ok(s125) = scale_125 else { return };
    let drift_125 = roundtrip_drift_logical(
        LogicalRect {
            x: 33.3,
            y: 17.7,
            width: 500.0,
            height: 300.0,
        },
        s125,
        RoundingMode::Nearest,
    );
    assert!(matches!(drift_125, Ok(d) if d <= 0.5));
}

#[test]
fn invalid_scale_and_dimensions_return_chinese_errors() {
    let err_low = DpiScale::uniform(0.1);
    assert!(err_low.is_err());
    if let Err(e) = err_low {
        assert!(e.to_string().contains("缩放系数无效"));
    }

    let err_nan = DpiScale::new(f64::NAN, 1.0);
    assert!(err_nan.is_err());

    let scale = DpiScale::uniform(1.5);
    assert!(scale.is_ok());
    let Ok(s) = scale else { return };
    let bad_size = logical_size_to_physical(
        LogicalSize {
            width: -10.0,
            height: 200.0,
        },
        s,
        RoundingMode::Nearest,
    );
    assert!(bad_size.is_err());
    if let Err(e) = bad_size {
        assert!(e.to_string().contains("逻辑尺寸"));
    }

    let bad_anchor = WindowAnchor::Custom { rx: 1.5, ry: 0.5 }.normalized_ratio();
    assert!(bad_anchor.is_err());
    if let Err(e) = bad_anchor {
        assert!(e.to_string().contains("锚点比例"));
    }
}

#[test]
fn heterogeneous_dpi_transition_preserves_anchor_without_jump() {
    let primary = sample_primary_monitor();
    let secondary = sample_secondary_monitor();
    let policy = AnchorPolicy::default();

    let state_res = WindowPlacementState::new(
        "plugin.eq.pro",
        secondary.id,
        WindowAnchor::Center,
        LogicalSize {
            width: 600.0,
            height: 400.0,
        },
        PhysicalRect {
            x: 4200,
            y: 300,
            width: 600,
            height: 400,
        },
        secondary.dpi_scale,
    );
    assert!(state_res.is_ok());
    let Ok(state) = state_res else { return };

    let outcome_res = rescale_for_monitor_transition(&state, &primary, &policy);
    assert!(outcome_res.is_ok());
    let Ok(outcome) = outcome_res else { return };

    assert_eq!(outcome.state.monitor_id, primary.id);
    assert_eq!(outcome.state.physical_rect.width, 1200);
    assert_eq!(outcome.state.physical_rect.height, 800);
    assert!(outcome.anchor_drift_px <= 1.0);
    assert!(
        outcome
            .state
            .physical_rect
            .intersection_area(primary.work_area)
            == u64::from(outcome.state.physical_rect.width)
                * u64::from(outcome.state.physical_rect.height)
    );
}

#[test]
fn in_place_dpi_change_keeps_top_left_anchor_fixed() {
    let mon_1x = MonitorDescriptor {
        id: 1,
        name: "主屏".to_string(),
        is_primary: true,
        physical_bounds: PhysicalRect {
            x: 0,
            y: 0,
            width: 3840,
            height: 2160,
        },
        work_area: PhysicalRect {
            x: 0,
            y: 0,
            width: 3840,
            height: 2100,
        },
        dpi_scale: match DpiScale::uniform(1.0) {
            Ok(s) => s,
            Err(_) => DpiScale {
                scale_x: 1.0,
                scale_y: 1.0,
            },
        },
    };
    let mut mon_15x = mon_1x.clone();
    let Ok(s15) = DpiScale::uniform(1.5) else {
        return;
    };
    mon_15x.dpi_scale = s15;

    let state_res = WindowPlacementState::new(
        "plugin.comp",
        1,
        WindowAnchor::TopLeft,
        LogicalSize {
            width: 400.0,
            height: 300.0,
        },
        PhysicalRect {
            x: 200,
            y: 150,
            width: 400,
            height: 300,
        },
        mon_1x.dpi_scale,
    );
    assert!(state_res.is_ok());
    let Ok(state) = state_res else { return };

    let outcome_res = rescale_for_monitor_transition(&state, &mon_15x, &AnchorPolicy::default());
    assert!(outcome_res.is_ok());
    let Ok(outcome) = outcome_res else { return };
    assert_eq!(outcome.reason, TransitionReason::DpiRescaled);
    assert_eq!(outcome.state.physical_rect.x, 200);
    assert_eq!(outcome.state.physical_rect.y, 150);
    assert_eq!(outcome.state.physical_rect.width, 600);
    assert_eq!(outcome.state.physical_rect.height, 450);
    assert_eq!(outcome.anchor_drift_px, 0.0);
}

#[test]
fn monitor_disconnect_reclaims_window_into_safe_primary_work_area() {
    let primary = sample_primary_monitor();
    let secondary = sample_secondary_monitor();
    let fractional = sample_fractional_monitor();
    let topo_res = MonitorTopology::from_list(vec![primary.clone(), secondary.clone(), fractional]);
    assert!(topo_res.is_ok());
    let Ok(mut topo) = topo_res else { return };

    let state_res = WindowPlacementState::new(
        "plugin.reverb",
        secondary.id,
        WindowAnchor::TopRight,
        LogicalSize {
            width: 500.0,
            height: 350.0,
        },
        PhysicalRect {
            x: 5000,
            y: 100,
            width: 500,
            height: 350,
        },
        secondary.dpi_scale,
    );
    assert!(state_res.is_ok());
    let Ok(state) = state_res else { return };

    assert!(topo.disconnect_monitor(secondary.id).is_ok());
    assert!(!topo.active_ids().contains(&secondary.id));

    let reclaimed_res = reclaim_into_safe_work_area(&state, &topo, &AnchorPolicy::default());
    assert!(reclaimed_res.is_ok());
    let Ok(outcome) = reclaimed_res else { return };

    assert_eq!(
        outcome.reason,
        TransitionReason::MonitorDisconnectedReclaimed
    );
    assert_eq!(outcome.reclaimed_from_monitor, Some(secondary.id));
    assert_eq!(outcome.state.monitor_id, primary.id);
    assert_eq!(outcome.state.physical_rect.width, 1000);
    assert_eq!(outcome.state.physical_rect.height, 700);
    assert!(outcome.state.physical_rect.x >= primary.work_area.x);
    assert!(outcome.state.physical_rect.y >= primary.work_area.y);
    assert!(outcome.state.physical_rect.right() <= primary.work_area.right());
    assert!(outcome.state.physical_rect.bottom() <= primary.work_area.bottom());
}

#[test]
fn oversize_window_shrinks_and_clamps_to_work_area() {
    let small_mon = MonitorDescriptor {
        id: 7,
        name: "小屏".to_string(),
        is_primary: true,
        physical_bounds: PhysicalRect {
            x: 0,
            y: 0,
            width: 800,
            height: 600,
        },
        work_area: PhysicalRect {
            x: 0,
            y: 0,
            width: 800,
            height: 560,
        },
        dpi_scale: match DpiScale::uniform(1.0) {
            Ok(s) => s,
            Err(_) => DpiScale {
                scale_x: 1.0,
                scale_y: 1.0,
            },
        },
    };
    let state_res = WindowPlacementState::new(
        "plugin.sampler",
        7,
        WindowAnchor::Center,
        LogicalSize {
            width: 1400.0,
            height: 900.0,
        },
        PhysicalRect {
            x: -300,
            y: -100,
            width: 1400,
            height: 900,
        },
        small_mon.dpi_scale,
    );
    assert!(state_res.is_ok());
    let Ok(state) = state_res else { return };

    let policy = AnchorPolicy::default();
    let res = rescale_for_monitor_transition(&state, &small_mon, &policy);
    assert!(res.is_ok());
    let Ok(outcome) = res else { return };
    assert_eq!(outcome.reason, TransitionReason::ShrunkAndClamped);
    assert!(outcome.state.physical_rect.width <= 784);
    assert!(outcome.state.physical_rect.height <= 544);
    assert!(outcome.state.physical_rect.x >= 8);
    assert!(outcome.state.physical_rect.y >= 8);
}

#[test]
fn serialize_deserialize_and_restore_after_disconnect() {
    let primary = sample_primary_monitor();
    let secondary = sample_secondary_monitor();
    let state_res = WindowPlacementState::new(
        "plugin.limiter",
        secondary.id,
        WindowAnchor::Custom { rx: 0.25, ry: 0.75 },
        LogicalSize {
            width: 480.0,
            height: 320.0,
        },
        PhysicalRect {
            x: 4100,
            y: 200,
            width: 480,
            height: 320,
        },
        secondary.dpi_scale,
    );
    assert!(state_res.is_ok());
    let Ok(state) = state_res else { return };

    let raw_res = serialize_placement(&state);
    assert!(raw_res.is_ok());
    let Ok(raw) = raw_res else { return };

    let loaded_res = deserialize_placement(&raw);
    assert!(loaded_res.is_ok());
    let Ok(loaded) = loaded_res else { return };
    assert_eq!(loaded.plugin_id, "plugin.limiter");
    assert_eq!(loaded.monitor_id, secondary.id);
    assert_eq!(loaded.anchor, WindowAnchor::Custom { rx: 0.25, ry: 0.75 });

    let topo_only_primary = MonitorTopology::from_list(vec![primary.clone()]);
    assert!(topo_only_primary.is_ok());
    let Ok(topo) = topo_only_primary else { return };

    let restored_res = restore_placement_from_snapshot(&raw, &topo, &AnchorPolicy::default());
    assert!(restored_res.is_ok());
    let Ok(restored) = restored_res else { return };
    assert_eq!(
        restored.reason,
        TransitionReason::MonitorDisconnectedReclaimed
    );
    assert_eq!(restored.state.monitor_id, primary.id);
}

#[test]
fn deserialize_rejects_corrupted_or_mismatched_version_snapshots() {
    let empty_err = deserialize_placement("   ");
    assert!(empty_err.is_err());

    let wrong_ver = "schema_version=99\nplugin_id=p\nmonitor_id=1\nanchor=center\nlogical_w=100\nlogical_h=100\nphys_x=0\nphys_y=0\nphys_w=100\nphys_h=100\nscale_x=1\nscale_y=1";
    let ver_err = deserialize_placement(wrong_ver);
    assert!(matches!(
        ver_err,
        Err(DpiAnchorError::PersistVersionMismatch {
            required: 1,
            found: 99
        })
    ));

    let missing_err = deserialize_placement("schema_version=1\nmonitor_id=1");
    assert!(matches!(
        missing_err,
        Err(DpiAnchorError::PersistFieldMissing(_))
    ));
}

#[test]
fn topology_rejects_empty_duplicates_and_removing_last_monitor() {
    assert!(matches!(
        MonitorTopology::from_list(Vec::new()),
        Err(DpiAnchorError::EmptyMonitorTopology)
    ));

    let m = sample_primary_monitor();
    assert!(matches!(
        MonitorTopology::from_list(vec![m.clone(), m.clone()]),
        Err(DpiAnchorError::DuplicateMonitorId(1))
    ));

    let Ok(mut topo) = MonitorTopology::from_list(vec![m]) else {
        return;
    };
    assert!(matches!(
        topo.disconnect_monitor(1),
        Err(DpiAnchorError::EmptyMonitorTopology)
    ));
}
