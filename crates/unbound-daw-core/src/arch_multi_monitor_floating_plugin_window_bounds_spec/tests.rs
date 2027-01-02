use super::{
    BoundsError, ClampAdjustmentReason, ClampPolicy, DpiScale, EdgeInsets, FloatingWindowState,
    HotplugEvent, MonitorDescriptor, MonitorId, MonitorOrientation, MonitorTopology, PluginSlotId,
    PointPx, RectPx, ResizeCapability, SizePx, WindowBoundsManager, WindowCategory,
    WindowConstraints, WindowId, WindowPinMode, apply_magnetic_snap, clamp_rect_to_work_area,
    scale_rect_for_dpi,
};

fn must_rect(x: i32, y: i32, w: u32, h: u32) -> RectPx {
    match RectPx::new(x, y, w, h) {
        Ok(r) => r,
        Err(err) => fallback_unit_rect(err),
    }
}

fn fallback_unit_rect(_err: BoundsError) -> RectPx {
    RectPx {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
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
    taskbar_bottom: u32,
    scale_milli: u32,
) -> MonitorDescriptor {
    let scale = match DpiScale::from_milli(scale_milli) {
        Ok(s) => s,
        Err(_) => DpiScale::standard(),
    };
    MonitorDescriptor {
        id: MonitorId(id),
        name: name.to_string(),
        is_primary: primary,
        bounds: must_rect(x, y, w, h),
        work_area: must_rect(x, y, w, h.saturating_sub(taskbar_bottom)),
        scale,
        refresh_hz: 60,
        orientation: MonitorOrientation::Landscape,
        connected: true,
    }
}

fn make_window(
    id: u64,
    title: &str,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    mon: u64,
    z: u32,
) -> FloatingWindowState {
    let min_size = match SizePx::new(200, 120) {
        Ok(s) => s,
        Err(_) => SizePx {
            width: 200,
            height: 120,
        },
    };
    FloatingWindowState {
        id: WindowId(id),
        plugin_slot: PluginSlotId(id * 10),
        title: title.to_string(),
        category: WindowCategory::Effect,
        rect: must_rect(x, y, w, h),
        constraints: WindowConstraints {
            min_size,
            max_size: Some(SizePx {
                width: 2400,
                height: 1600,
            }),
            aspect_num: 16,
            aspect_den: 10,
            resize_cap: ResizeCapability::Free,
            title_bar_height: 32,
            min_visible_width: 80,
            min_visible_height: 24,
        },
        preferred_monitor: Some(MonitorId(mon)),
        last_monitor: MonitorId(mon),
        pin_mode: WindowPinMode::Floating,
        visible: true,
        z_order: z,
        dpi_scale: DpiScale::standard(),
        is_minimized: false,
    }
}

#[test]
fn geometry_and_dpi_scale_invariants() {
    assert!(SizePx::new(0, 100).is_err());
    assert!(RectPx::new(0, 0, 0, 50).is_err());
    assert!(DpiScale::from_milli(100).is_err());
    assert!(DpiScale::from_milli(5000).is_err());

    let p1 = PointPx::new(-100, 20);
    let p2 = PointPx::new(50, -30);
    assert_eq!(p1.manhattan_distance(p2), 200);

    let r = must_rect(100, 100, 400, 300);
    assert_eq!(r.center(), PointPx::new(300, 250));
    assert!(r.contains_point(PointPx::new(150, 150)));
    assert!(!r.contains_point(PointPx::new(500, 150)));
    assert_eq!(r.inset_by(EdgeInsets::zero()).ok(), Some(r));
    assert!(r.inset_by(EdgeInsets::uniform(200)).is_err());

    let r2 = must_rect(300, 200, 400, 300);
    assert_eq!(r.intersection_area(r2), 40_000);
    assert!(r.overlap_ratio_bps(r2) > 3000);
    assert_eq!(r.union(r2), must_rect(100, 100, 600, 400));
    assert_eq!(r.distance_to_point(PointPx::new(100, 100)), 0);
    assert_eq!(r.distance_to_point(PointPx::new(80, 100)), 20);
    assert_eq!(r.area(), 120_000);
    assert_eq!(
        SizePx {
            width: 10,
            height: 20
        }
        .area(),
        200
    );

    let s1 = DpiScale::standard();
    let s2 = match DpiScale::from_milli(1500) {
        Ok(s) => s,
        Err(_) => s1,
    };
    let constraints = make_window(1, "均衡器", 0, 0, 400, 300, 1, 1).constraints;
    let scaled = scale_rect_for_dpi(r, s1, s2, constraints);
    assert_eq!(scaled.width, 600);
    assert_eq!(scaled.height, 450);
    assert_eq!(scale_rect_for_dpi(r, s1, s1, constraints), r);
}

#[test]
fn clamp_offscreen_and_oversized_window_with_snap() {
    let policy = ClampPolicy::recommended();
    let work_area = must_rect(0, 0, 1920, 1040);
    let mut win = make_window(1, "压缩器", -500, -120, 2500, 1400, 1, 1);
    win.constraints.max_size = None;
    win.constraints.resize_cap = ResizeCapability::AspectLocked;

    let (clamped, reasons) = clamp_rect_to_work_area(win.rect, work_area, win.constraints, &policy);
    assert!(clamped.x >= 0);
    assert!(clamped.y >= 0);
    assert!(clamped.right() <= work_area.right());
    assert!(clamped.bottom() <= work_area.bottom());
    assert!(reasons.contains(&ClampAdjustmentReason::ShrunkToFitMonitor));
    assert!(reasons.contains(&ClampAdjustmentReason::TitleBarRecovered));
    assert!(reasons.contains(&ClampAdjustmentReason::AspectRatioEnforced));

    let near = must_rect(10, 5, 400, 300);
    let (snapped, did_snap) = apply_magnetic_snap(near, work_area, 12);
    assert!(did_snap);
    assert_eq!(snapped.x, 0);
    assert_eq!(snapped.y, 0);
}

#[test]
fn hotplug_disconnect_evacuates_and_reconnect_restores() {
    let m1 = make_monitor(1, "主屏", true, 0, 0, 1920, 1080, 40, 1000);
    let m2 = make_monitor(2, "副屏", false, 1920, 0, 2560, 1440, 40, 1500);
    let topo = MonitorTopology::from_monitors(vec![m1, m2.clone()]);
    assert!(topo.is_ok());
    let topo = match topo {
        Ok(t) => t,
        Err(_) => return,
    };
    let mut mgr = match WindowBoundsManager::new(topo, ClampPolicy::recommended()) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(mgr.topology().virtual_bounding_box().is_ok());
    assert!(
        mgr.topology()
            .find_monitor_by_point(PointPx::new(2000, 200))
            .is_some()
    );
    assert!(mgr.topology().primary_monitor().is_ok());
    assert!(mgr.policy().max_windows > 0);

    let mut w = make_window(7, "混响器", 2200, 180, 600, 400, 2, 1);
    w.dpi_scale = match DpiScale::from_milli(1500) {
        Ok(s) => s,
        Err(_) => DpiScale::standard(),
    };
    let reg = mgr.register_window(w);
    assert!(reg.is_ok());
    assert_eq!(
        mgr.windows().get(&WindowId(7)).map(|x| x.last_monitor),
        Some(MonitorId(2))
    );

    let plan_off = mgr.apply_hotplug_event(HotplugEvent::MonitorDisconnected(MonitorId(2)));
    assert!(plan_off.is_ok());
    let plan_off = match plan_off {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan_off.evacuated_count, 1);
    assert_eq!(plan_off.dpi_migrated_count, 1);
    assert_eq!(
        mgr.windows().get(&WindowId(7)).map(|x| x.last_monitor),
        Some(MonitorId(1))
    );
    assert_eq!(
        mgr.windows().get(&WindowId(7)).map(|x| x.dpi_scale.milli()),
        Some(1000)
    );
    assert_eq!(plan_off.moved_count, 1);

    let plan_on = mgr.apply_hotplug_event(HotplugEvent::MonitorConnected(m2));
    assert!(plan_on.is_ok());
    let plan_on = match plan_on {
        Ok(p) => p,
        Err(_) => return,
    };
    assert_eq!(plan_on.restored_count, 1);
    assert_eq!(
        mgr.windows().get(&WindowId(7)).map(|x| x.last_monitor),
        Some(MonitorId(2))
    );
    assert_eq!(
        mgr.windows().get(&WindowId(7)).map(|x| x.dpi_scale.milli()),
        Some(1500)
    );
    assert!(!mgr.audit_log().is_empty());
}

#[test]
fn hotplug_work_area_scale_primary_and_bounds_events() {
    let m1 = make_monitor(1, "主屏", true, 0, 0, 1920, 1080, 40, 1000);
    let m2 = make_monitor(2, "左侧副屏", false, -1920, 0, 1920, 1080, 40, 1000);
    let topo = match MonitorTopology::from_monitors(vec![m1, m2]) {
        Ok(t) => t,
        Err(_) => return,
    };
    let mut mgr = match WindowBoundsManager::new(topo, ClampPolicy::recommended()) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(
        mgr.register_window(make_window(1, "限幅器", 100, 100, 500, 350, 1, 1))
            .is_ok()
    );
    assert!(
        mgr.register_window(make_window(2, "分析仪", 120, 110, 500, 350, 1, 2))
            .is_ok()
    );

    let p1 = mgr.apply_hotplug_event(HotplugEvent::WorkAreaChanged {
        id: MonitorId(1),
        work_area: must_rect(0, 0, 1920, 900),
    });
    assert!(p1.is_ok());

    let p2 = mgr.apply_hotplug_event(HotplugEvent::ScaleChanged {
        id: MonitorId(1),
        scale: match DpiScale::from_milli(1250) {
            Ok(s) => s,
            Err(_) => DpiScale::standard(),
        },
    });
    assert!(p2.is_ok());
    assert_eq!(
        mgr.windows().get(&WindowId(1)).map(|w| w.dpi_scale.milli()),
        Some(1250)
    );

    let p3 = mgr.apply_hotplug_event(HotplugEvent::PrimaryChanged(MonitorId(2)));
    assert!(p3.is_ok());
    assert_eq!(
        mgr.topology().primary_monitor().ok().map(|m| m.id),
        Some(MonitorId(2))
    );

    let p4 = mgr.apply_hotplug_event(HotplugEvent::BoundsChanged {
        id: MonitorId(2),
        bounds: must_rect(-1280, 0, 1280, 720),
        work_area: must_rect(-1280, 0, 1280, 680),
    });
    assert!(p4.is_ok());

    let move_res = mgr.move_window(WindowId(1), must_rect(9000, 9000, 400, 300));
    assert!(move_res.is_ok());
    let audit_before = mgr.run_health_audit();
    assert!(!audit_before.summary.is_empty());

    let cascade_res = mgr.cascade_windows_on_monitor(MonitorId(1));
    assert!(cascade_res.is_ok());
    let audit_after = mgr.run_health_audit();
    assert!(audit_after.is_healthy());
    assert!(mgr.unregister_window(WindowId(2)).is_ok());
    assert!(mgr.unregister_window(WindowId(99)).is_err());
}

#[test]
fn manifest_roundtrip_and_tamper_detection() {
    let m1 = make_monitor(1, "主屏", true, 0, 0, 1920, 1080, 40, 1000);
    let topo = match MonitorTopology::from_monitors(vec![m1]) {
        Ok(t) => t,
        Err(_) => return,
    };
    let mut mgr = match WindowBoundsManager::new(topo, ClampPolicy::recommended()) {
        Ok(m) => m,
        Err(_) => return,
    };
    let mut w1 = make_window(11, "采样器", 100, 120, 640, 420, 1, 1);
    w1.category = WindowCategory::Instrument;
    w1.pin_mode = WindowPinMode::AlwaysOnTop;
    assert!(mgr.register_window(w1).is_ok());
    let mut w2 = make_window(12, "频谱仪", 200, 220, 480, 320, 1, 2);
    w2.category = WindowCategory::Analyzer;
    w2.pin_mode = WindowPinMode::DockedFallback;
    assert!(mgr.register_window(w2).is_ok());

    let checksum = mgr.layout_checksum();
    assert_ne!(checksum, 0);
    let encoded = mgr.encode_windows_manifest();
    let decoded = WindowBoundsManager::decode_windows_manifest(&encoded);
    assert!(decoded.is_ok());
    let list = match decoded {
        Ok(v) => v,
        Err(_) => Vec::new(),
    };
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].title, "采样器");
    assert_eq!(list[1].category, WindowCategory::Analyzer);

    let tampered = encoded.replace("采样器", "篡改器");
    let err = WindowBoundsManager::decode_windows_manifest(&tampered);
    assert!(matches!(err, Err(BoundsError::ChecksumMismatch { .. })));
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errs = vec![
        BoundsError::InvalidGeometry("测试".to_string()),
        BoundsError::InvalidScale("测试".to_string()),
        BoundsError::EmptyMonitorSet,
        BoundsError::DuplicateMonitorId(1),
        BoundsError::DuplicateWindowId(2),
        BoundsError::MonitorNotFound(3),
        BoundsError::WindowNotFound(4),
        BoundsError::PolicyInvalid("测试".to_string()),
        BoundsError::SnapshotNotFound(5),
        BoundsError::SnapshotCorrupted("测试".to_string()),
        BoundsError::ChecksumMismatch {
            actual: 1,
            stored: 2,
        },
        BoundsError::LimitExceeded("测试".to_string()),
    ];
    for e in errs {
        let msg = e.to_string();
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
    assert!(
        ClampAdjustmentReason::MovedIntoWorkArea
            .label_zh()
            .contains("工作区")
    );
    assert!(
        ClampAdjustmentReason::FallbackToPrimary
            .label_zh()
            .contains("主显示器")
    );
    assert!(
        ClampAdjustmentReason::RestoredFromSnapshot
            .label_zh()
            .contains("快照")
    );
}
