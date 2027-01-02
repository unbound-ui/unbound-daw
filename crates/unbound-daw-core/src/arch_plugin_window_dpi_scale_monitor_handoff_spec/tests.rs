use super::{
    AnchorMode, DpiHandoffCoordinator, DpiHandoffError, HandoffPhase, HandoffReason,
    HandoffRequest, LogicalPoint, LogicalRect, LogicalSize, MonitorDescriptor, MonitorOrientation,
    MonitorTopology, PhysicalPoint, PhysicalRect, PhysicalSize, PluginGuiFormat,
    PluginScaleConstraints, PluginScaleMode, RoundingMode, ScaleFactor, WindowHandoffPolicy,
    convert_rect_between_monitors, logical_to_physical_rect, physical_to_logical_point,
    physical_to_logical_rect,
};

fn build_dual_topology() -> Result<MonitorTopology, DpiHandoffError> {
    let m1 = MonitorDescriptor {
        monitor_id: "mon-primary-1080p".to_string(),
        display_name: "主显示器 1080p".to_string(),
        physical_bounds: PhysicalRect::new(0, 0, 1920, 1080)?,
        work_area: PhysicalRect::new(0, 0, 1920, 1032)?,
        scale_factor: ScaleFactor::from_dpi(96)?,
        dpi_x: 96,
        dpi_y: 96,
        refresh_rate_mhz: 60000,
        is_primary: true,
        orientation: MonitorOrientation::Landscape,
    };
    let m2 = MonitorDescriptor {
        monitor_id: "mon-secondary-4k".to_string(),
        display_name: "副显示器 4K".to_string(),
        physical_bounds: PhysicalRect::new(1920, 0, 3840, 2160)?,
        work_area: PhysicalRect::new(1920, 0, 3840, 2088)?,
        scale_factor: ScaleFactor::from_dpi(192)?,
        dpi_x: 192,
        dpi_y: 192,
        refresh_rate_mhz: 120000,
        is_primary: false,
        orientation: MonitorOrientation::Landscape,
    };
    MonitorTopology::new(vec![m1, m2])
}

fn default_constraints() -> Result<PluginScaleConstraints, DpiHandoffError> {
    Ok(PluginScaleConstraints {
        min_scale: ScaleFactor::new(0.75)?,
        max_scale: ScaleFactor::new(3.0)?,
        discrete_steps: Vec::new(),
        allow_non_integer: true,
        preserve_aspect_ratio: false,
        logical_min_size: LogicalSize::new(320.0, 240.0)?,
        logical_max_size: LogicalSize::new(2400.0, 1600.0)?,
    })
}

#[test]
fn coordinate_and_scale_conversions_round_trip() -> Result<(), DpiHandoffError> {
    let s150 = ScaleFactor::from_dpi(144)?;
    assert_eq!(s150.percent_u32(), 150);
    assert_eq!(s150.dpi_rounded(), 144);

    let lrect = LogicalRect::new(100.0, 50.0, 800.0, 600.0)?;
    let prect = logical_to_physical_rect(lrect, s150, RoundingMode::RoundHalfAwayFromZero)?;
    assert_eq!(prect, PhysicalRect::new(150, 75, 1200, 900)?);

    let back = physical_to_logical_rect(prect, s150);
    assert!((back.x - 100.0).abs() < 1e-9);
    assert!((back.y - 50.0).abs() < 1e-9);
    assert!((back.width - 800.0).abs() < 1e-9);
    assert!((back.height - 600.0).abs() < 1e-9);

    let pt = physical_to_logical_point(PhysicalPoint::new(300, 150), s150);
    assert!((pt.x - 200.0).abs() < 1e-9);
    assert!((pt.y - 100.0).abs() < 1e-9);

    let moved = convert_rect_between_monitors(
        PhysicalRect::new(100, 200, 800, 600)?,
        PhysicalPoint::new(0, 0),
        PhysicalPoint::new(1920, 0),
        ScaleFactor::new(1.0)?,
        ScaleFactor::new(2.0)?,
        RoundingMode::RoundNearest,
    )?;
    assert_eq!(moved, PhysicalRect::new(2120, 400, 1600, 1200)?);
    assert!(ScaleFactor::new(f64::NAN).is_err());
    assert!(ScaleFactor::from_dpi(30).is_err());
    assert!(LogicalPoint { x: 0.0, y: 0.0 }.x.is_finite());
    Ok(())
}

#[test]
fn topology_validation_rejects_overlap_and_missing_primary() -> Result<(), DpiHandoffError> {
    assert!(matches!(
        MonitorTopology::new(Vec::new()),
        Err(DpiHandoffError::EmptyTopology)
    ));

    let no_primary = MonitorDescriptor {
        monitor_id: "m1".to_string(),
        display_name: "屏幕一".to_string(),
        physical_bounds: PhysicalRect::new(0, 0, 1920, 1080)?,
        work_area: PhysicalRect::new(0, 0, 1920, 1040)?,
        scale_factor: ScaleFactor::new(1.0)?,
        dpi_x: 96,
        dpi_y: 96,
        refresh_rate_mhz: 60000,
        is_primary: false,
        orientation: MonitorOrientation::Landscape,
    };
    assert!(matches!(
        MonitorTopology::new(vec![no_primary.clone()]),
        Err(DpiHandoffError::MissingPrimaryMonitor)
    ));

    let mut primary = no_primary.clone();
    primary.is_primary = true;
    let mut overlapping = no_primary;
    overlapping.monitor_id = "m2".to_string();
    overlapping.physical_bounds = PhysicalRect::new(1900, 0, 1920, 1080)?;
    overlapping.work_area = PhysicalRect::new(1900, 0, 1920, 1040)?;
    assert!(matches!(
        MonitorTopology::new(vec![primary, overlapping]),
        Err(DpiHandoffError::MonitorOverlap { .. })
    ));
    Ok(())
}

#[test]
fn cross_monitor_handoff_plan_and_commit_flow() -> Result<(), DpiHandoffError> {
    let topology = build_dual_topology()?;
    let mut coordinator = DpiHandoffCoordinator::new(topology, WindowHandoffPolicy::default())?;
    let win = coordinator.register_window(
        "win-eq-1".to_string(),
        "com.unbound.proeq".to_string(),
        PluginGuiFormat::Vst3,
        PluginScaleMode::DynamicPerMonitorV2,
        default_constraints()?,
        None,
        LogicalSize::new(800.0, 500.0)?,
        Some(PhysicalPoint::new(100, 120)),
        1000,
    )?;
    assert_eq!(win.current_monitor_id, "mon-primary-1080p");
    assert_eq!(win.applied_scale.percent_u32(), 100);
    assert_eq!(win.physical_rect.width, 800);
    assert_eq!(win.physical_rect.height, 500);

    let req = HandoffRequest {
        window_id: "win-eq-1".to_string(),
        target_physical_rect: PhysicalRect::new(2200, 100, 800, 500)?,
        suggested_scale: None,
        cursor_physical: None,
        timestamp_ms: 1500,
        reason: HandoffReason::UserDrag,
    };
    let plan = coordinator.plan_handoff(&req)?;
    assert_eq!(plan.from_monitor_id, "mon-primary-1080p");
    assert_eq!(plan.to_monitor_id, "mon-secondary-4k");
    assert_eq!(plan.target_scale.percent_u32(), 200);
    assert_eq!(
        plan.plugin_requested_physical_size,
        PhysicalSize::new(1600, 1000)?
    );
    assert!(plan.requires_surface_recreate);
    assert_eq!(plan.phase, HandoffPhase::AwaitingPluginResize);

    let committed =
        coordinator.commit_plugin_resize("win-eq-1", PhysicalSize::new(1600, 1000)?, 1520)?;
    assert_eq!(committed.phase, HandoffPhase::Committed);
    assert_eq!(committed.current_monitor_id, "mon-secondary-4k");
    assert_eq!(committed.handoff_count, 1);
    assert_eq!(committed.applied_scale.percent_u32(), 200);

    let summary = coordinator.render_summary_zh();
    assert!(summary.contains("多屏拓扑：2 台显示器"));
    assert!(summary.contains("状态指纹："));
    Ok(())
}

#[test]
fn hysteresis_suppresses_flicker_across_monitor_seam() -> Result<(), DpiHandoffError> {
    let topology = build_dual_topology()?;
    let policy = WindowHandoffPolicy {
        hysteresis_ratio: 0.20,
        ..WindowHandoffPolicy::default()
    };
    let mut coordinator = DpiHandoffCoordinator::new(topology, policy)?;
    coordinator.register_window(
        "win-comp-1".to_string(),
        "com.unbound.comp".to_string(),
        PluginGuiFormat::Clap,
        PluginScaleMode::DynamicPerMonitorV2,
        default_constraints()?,
        Some("mon-primary-1080p".to_string()),
        LogicalSize::new(800.0, 400.0)?,
        Some(PhysicalPoint::new(1500, 100)),
        100,
    )?;

    let straddle = HandoffRequest {
        window_id: "win-comp-1".to_string(),
        target_physical_rect: PhysicalRect::new(1550, 100, 800, 400)?,
        suggested_scale: None,
        cursor_physical: None,
        timestamp_ms: 400,
        reason: HandoffReason::UserDrag,
    };
    let plan = coordinator.plan_handoff(&straddle)?;
    assert_eq!(plan.phase, HandoffPhase::SuppressedHysteresis);
    assert_eq!(plan.to_monitor_id, "mon-primary-1080p");
    assert!(!plan.warnings.is_empty());
    Ok(())
}

#[test]
fn discrete_steps_and_fixed_fallback_negotiation() -> Result<(), DpiHandoffError> {
    let constraints = PluginScaleConstraints {
        min_scale: ScaleFactor::new(1.0)?,
        max_scale: ScaleFactor::new(2.0)?,
        discrete_steps: vec![1.0, 1.25, 1.5, 2.0],
        allow_non_integer: false,
        preserve_aspect_ratio: true,
        logical_min_size: LogicalSize::new(400.0, 300.0)?,
        logical_max_size: LogicalSize::new(1200.0, 900.0)?,
    };
    constraints.validate("com.unbound.discrete")?;
    let snapped =
        constraints.negotiate_scale(ScaleFactor::new(1.4)?, PluginScaleMode::SystemDpiAware)?;
    assert_eq!(snapped.percent_u32(), 150);

    let fallback =
        constraints.negotiate_scale(ScaleFactor::new(2.0)?, PluginScaleMode::FixedPixelFallback)?;
    assert_eq!(fallback.percent_u32(), 100);
    Ok(())
}

#[test]
fn monitor_hot_unplug_triggers_primary_fallback_plan() -> Result<(), DpiHandoffError> {
    let dual = build_dual_topology()?;
    let mut coordinator = DpiHandoffCoordinator::new(dual, WindowHandoffPolicy::default())?;
    coordinator.register_window(
        "win-synth-1".to_string(),
        "com.unbound.synth".to_string(),
        PluginGuiFormat::AudioUnit,
        PluginScaleMode::DynamicPerMonitorV2,
        default_constraints()?,
        Some("mon-secondary-4k".to_string()),
        LogicalSize::new(900.0, 600.0)?,
        Some(PhysicalPoint::new(2100, 100)),
        100,
    )?;

    let single_primary = MonitorDescriptor {
        monitor_id: "mon-primary-1080p".to_string(),
        display_name: "主显示器 1080p".to_string(),
        physical_bounds: PhysicalRect::new(0, 0, 1920, 1080)?,
        work_area: PhysicalRect::new(0, 0, 1920, 1032)?,
        scale_factor: ScaleFactor::from_dpi(96)?,
        dpi_x: 96,
        dpi_y: 96,
        refresh_rate_mhz: 60000,
        is_primary: true,
        orientation: MonitorOrientation::Landscape,
    };
    let reduced_topology = MonitorTopology::new(vec![single_primary])?;
    let plans = coordinator.update_topology(reduced_topology, 2000)?;
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[0].to_monitor_id, "mon-primary-1080p");
    assert_eq!(plans[0].target_scale.percent_u32(), 100);
    assert_eq!(plans[0].phase, HandoffPhase::AwaitingPluginResize);

    let rolled =
        coordinator.rollback_handoff("win-synth-1", 2100, "插件创建新渲染表面失败".to_string())?;
    assert_eq!(rolled.phase, HandoffPhase::RolledBack);
    assert_eq!(rolled.rollback_count, 1);
    Ok(())
}

#[test]
fn cursor_relative_anchor_and_timestamp_regression() -> Result<(), DpiHandoffError> {
    let topology = build_dual_topology()?;
    let policy = WindowHandoffPolicy {
        anchor_mode: AnchorMode::CursorRelative,
        clamp_to_work_area: true,
        ..WindowHandoffPolicy::default()
    };
    let mut coordinator = DpiHandoffCoordinator::new(topology, policy)?;
    coordinator.register_window(
        "win-reverb-1".to_string(),
        "com.unbound.reverb".to_string(),
        PluginGuiFormat::Internal,
        PluginScaleMode::HostLogicalPassthrough,
        default_constraints()?,
        Some("mon-primary-1080p".to_string()),
        LogicalSize::new(600.0, 400.0)?,
        Some(PhysicalPoint::new(200, 100)),
        500,
    )?;

    let regressed = HandoffRequest {
        window_id: "win-reverb-1".to_string(),
        target_physical_rect: PhysicalRect::new(2400, 200, 600, 400)?,
        suggested_scale: None,
        cursor_physical: Some(PhysicalPoint::new(2700, 220)),
        timestamp_ms: 400,
        reason: HandoffReason::UserDrag,
    };
    let err = coordinator.plan_handoff(&regressed);
    assert!(matches!(
        err,
        Err(DpiHandoffError::TimestampRegression { .. })
    ));

    let valid = HandoffRequest {
        timestamp_ms: 600,
        ..regressed
    };
    let plan = coordinator.plan_handoff(&valid)?;
    assert_eq!(plan.to_monitor_id, "mon-secondary-4k");
    assert_eq!(
        plan.plugin_requested_physical_size,
        PhysicalSize::new(1200, 800)?
    );
    assert!(plan.clamped_physical_rect.x >= 1920);
    assert!(plan.clamped_physical_rect.y >= 0);

    let err_msg = format!(
        "{}",
        DpiHandoffError::WindowNotFound {
            window_id: "missing".to_string()
        }
    );
    assert!(err_msg.contains("未找到指定的插件窗口"));
    Ok(())
}
