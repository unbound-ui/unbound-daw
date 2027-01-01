use super::{
    DpiRoundingPolicy, DpiScaleSpecError, HostResizeMode, LogicalPoint, LogicalRect, LogicalSize,
    MonitorDescriptor, MonitorTopology, PhysicalPoint, PhysicalSize, PluginWindowConstraints,
    ScaleFactor, base_dpi, clamp_logical_size, clamp_window_rect, compute_plugin_window_layout,
    default_min_plugin_height, default_min_plugin_width, logical_size_to_physical,
    max_supported_scale, min_supported_scale, physical_size_to_logical, standard_scale_presets,
};

fn build_dual_monitor_topology() -> Result<MonitorTopology, DpiScaleSpecError> {
    let primary = MonitorDescriptor {
        id: "primary-4k".to_string(),
        is_primary: true,
        logical_bounds: LogicalRect::new(
            LogicalPoint::new(0.0, 0.0)?,
            LogicalSize::new(1920.0, 1080.0)?,
        )?,
        work_area: LogicalRect::new(
            LogicalPoint::new(0.0, 0.0)?,
            LogicalSize::new(1920.0, 1040.0)?,
        )?,
        scale_factor: ScaleFactor::new(2.0)?,
        physical_origin: PhysicalPoint { x: 0, y: 0 },
    };
    let secondary = MonitorDescriptor {
        id: "side-1080p".to_string(),
        is_primary: false,
        logical_bounds: LogicalRect::new(
            LogicalPoint::new(1920.0, 0.0)?,
            LogicalSize::new(1920.0, 1080.0)?,
        )?,
        work_area: LogicalRect::new(
            LogicalPoint::new(1920.0, 0.0)?,
            LogicalSize::new(1920.0, 1040.0)?,
        )?,
        scale_factor: ScaleFactor::new(1.25)?,
        physical_origin: PhysicalPoint { x: 3840, y: 0 },
    };
    MonitorTopology::new(vec![primary, secondary])
}

#[test]
fn spec_constants_functions_return_expected_defaults() {
    assert!((base_dpi() - 96.0).abs() < 1e-6);
    assert!((min_supported_scale() - 0.5).abs() < 1e-6);
    assert!((max_supported_scale() - 4.0).abs() < 1e-6);
    assert_eq!(standard_scale_presets().len(), 8);
    assert!((default_min_plugin_width() - 320.0).abs() < 1e-6);
    assert!((default_min_plugin_height() - 200.0).abs() < 1e-6);
}

#[test]
fn scale_factor_validation_and_snapping() -> Result<(), DpiScaleSpecError> {
    assert!(ScaleFactor::new(0.49).is_err());
    assert!(ScaleFactor::new(4.01).is_err());
    assert!(ScaleFactor::new(f64::NAN).is_err());
    assert!(ScaleFactor::new(f64::INFINITY).is_err());
    assert!(ScaleFactor::from_dpi(0.0).is_err());

    let s = ScaleFactor::from_dpi(144.0)?;
    assert!((s.value() - 1.5).abs() < 1e-6);
    assert!((s.to_dpi() - 144.0).abs() < 1e-6);

    let snapped = ScaleFactor::new(1.37)?.snap_to_step(0.25)?;
    assert!((snapped.value() - 1.25).abs() < 1e-6);

    let preset = ScaleFactor::new(1.88)?.nearest_preset();
    assert!((preset.value() - 2.0).abs() < 1e-6);

    assert!(ScaleFactor::new(1.0)?.snap_to_step(0.0).is_err());
    Ok(())
}

#[test]
fn topology_validation_rejects_empty_and_duplicates() -> Result<(), DpiScaleSpecError> {
    assert_eq!(
        MonitorTopology::new(Vec::new()),
        Err(DpiScaleSpecError::EmptyMonitorList)
    );

    let m = MonitorDescriptor {
        id: "  ".to_string(),
        is_primary: true,
        logical_bounds: LogicalRect::new(
            LogicalPoint::new(0.0, 0.0)?,
            LogicalSize::new(1280.0, 720.0)?,
        )?,
        work_area: LogicalRect::new(
            LogicalPoint::new(0.0, 0.0)?,
            LogicalSize::new(1280.0, 700.0)?,
        )?,
        scale_factor: ScaleFactor::new(1.0)?,
        physical_origin: PhysicalPoint { x: 0, y: 0 },
    };
    assert_eq!(
        MonitorTopology::new(vec![m]),
        Err(DpiScaleSpecError::MonitorIdEmpty)
    );

    let m1 = MonitorDescriptor {
        id: "dup".to_string(),
        is_primary: true,
        logical_bounds: LogicalRect::new(
            LogicalPoint::new(0.0, 0.0)?,
            LogicalSize::new(1280.0, 720.0)?,
        )?,
        work_area: LogicalRect::new(
            LogicalPoint::new(0.0, 0.0)?,
            LogicalSize::new(1280.0, 700.0)?,
        )?,
        scale_factor: ScaleFactor::new(1.0)?,
        physical_origin: PhysicalPoint { x: 0, y: 0 },
    };
    let m2 = m1.clone();
    assert_eq!(
        MonitorTopology::new(vec![m1, m2]),
        Err(DpiScaleSpecError::DuplicateMonitorId {
            id: "dup".to_string()
        })
    );
    Ok(())
}

#[test]
fn multi_monitor_coordinate_roundtrip() -> Result<(), DpiScaleSpecError> {
    let topology = build_dual_monitor_topology()?;
    let pt = LogicalPoint::new(2020.0, 120.0)?;
    let phys = topology.logical_to_physical_point("side-1080p", pt, DpiRoundingPolicy::Nearest)?;
    assert_eq!(phys, PhysicalPoint { x: 3965, y: 150 });

    let back = topology.physical_to_logical_point("side-1080p", phys)?;
    assert!((back.x - pt.x).abs() < 1e-6);
    assert!((back.y - pt.y).abs() < 1e-6);

    let converted = topology.convert_physical_between_monitors(
        "primary-4k",
        "side-1080p",
        PhysicalPoint { x: 3840, y: 200 },
        DpiRoundingPolicy::Nearest,
    )?;
    assert_eq!(converted, PhysicalPoint { x: 3840, y: 125 });

    let rect = LogicalRect::new(
        LogicalPoint::new(100.0, 80.0)?,
        LogicalSize::new(640.0, 480.0)?,
    )?;
    let (moved_rect, new_scale) =
        topology.convert_rect_between_monitors("primary-4k", "side-1080p", rect)?;
    assert!((moved_rect.origin.x - 2020.0).abs() < 1e-6);
    assert!((moved_rect.origin.y - 80.0).abs() < 1e-6);
    assert!((new_scale.value() - 1.25).abs() < 1e-6);
    Ok(())
}

#[test]
fn size_conversion_and_rounding_policies() -> Result<(), DpiScaleSpecError> {
    let logical = LogicalSize::new(101.0, 50.2)?;
    let scale = ScaleFactor::new(1.5)?;
    assert_eq!(
        logical_size_to_physical(logical, scale, DpiRoundingPolicy::Nearest)?,
        PhysicalSize {
            width: 152,
            height: 75
        }
    );
    assert_eq!(
        logical_size_to_physical(logical, scale, DpiRoundingPolicy::Floor)?,
        PhysicalSize {
            width: 151,
            height: 75
        }
    );
    assert_eq!(
        logical_size_to_physical(logical, scale, DpiRoundingPolicy::Ceil)?,
        PhysicalSize {
            width: 152,
            height: 76
        }
    );

    let back = physical_size_to_logical(
        PhysicalSize {
            width: 300,
            height: 150,
        },
        scale,
    )?;
    assert!((back.width - 200.0).abs() < 1e-6);
    assert!((back.height - 100.0).abs() < 1e-6);
    Ok(())
}

#[test]
fn clamp_logical_size_respects_min_max_and_aspect_lock() -> Result<(), DpiScaleSpecError> {
    let mut constraints = PluginWindowConstraints {
        min_logical: LogicalSize::new(400.0, 300.0)?,
        max_logical: Some(LogicalSize::new(1200.0, 900.0)?),
        default_logical: LogicalSize::new(800.0, 600.0)?,
        resize_mode: HostResizeMode::Free,
        aspect_ratio: None,
        respect_work_area: true,
        min_visible_margin: 32.0,
    };

    let too_small = clamp_logical_size(
        LogicalSize::new(120.0, 90.0)?,
        &constraints,
        Some(LogicalSize::new(1000.0, 700.0)?),
    )?;
    assert_eq!(too_small, LogicalSize::new(400.0, 300.0)?);

    let too_large = clamp_logical_size(
        LogicalSize::new(1600.0, 1200.0)?,
        &constraints,
        Some(LogicalSize::new(1000.0, 700.0)?),
    )?;
    assert_eq!(too_large, LogicalSize::new(1000.0, 700.0)?);

    constraints.resize_mode = HostResizeMode::Fixed;
    let fixed = clamp_logical_size(LogicalSize::new(500.0, 500.0)?, &constraints, None)?;
    assert_eq!(fixed, LogicalSize::new(800.0, 600.0)?);

    constraints.resize_mode = HostResizeMode::AspectLocked;
    constraints.aspect_ratio = Some(16.0 / 9.0);
    let locked = clamp_logical_size(
        LogicalSize::new(800.0, 200.0)?,
        &constraints,
        Some(LogicalSize::new(1200.0, 900.0)?),
    )?;
    assert!((locked.width / locked.height - 16.0 / 9.0).abs() < 1e-4);
    assert!(locked.width >= 400.0 && locked.height >= 300.0);
    Ok(())
}

#[test]
fn compute_layout_clamps_and_repositions_on_target_monitor() -> Result<(), DpiScaleSpecError> {
    let topology = build_dual_monitor_topology()?;
    let constraints = PluginWindowConstraints::default();
    let requested = LogicalRect::new(
        LogicalPoint::new(3700.0, 900.0)?,
        LogicalSize::new(100.0, 120.0)?,
    )?;

    let layout = compute_plugin_window_layout(
        &topology,
        None,
        requested,
        &constraints,
        DpiRoundingPolicy::Nearest,
    )?;
    assert_eq!(layout.monitor_id, "side-1080p");
    assert!((layout.scale_factor.value() - 1.25).abs() < 1e-6);
    assert!(layout.was_clamped);
    assert!(layout.was_repositioned);
    assert_eq!(layout.logical_rect.size, LogicalSize::new(320.0, 200.0)?);
    assert!(layout.logical_rect.right() <= 3840.0 + 1e-6);
    assert!(layout.logical_rect.bottom() <= 1040.0 + 1e-6);
    assert_eq!(
        layout.physical_rect.size,
        PhysicalSize {
            width: 400,
            height: 250
        }
    );

    let (clamped, was_clamped, was_repositioned) = clamp_window_rect(
        LogicalRect::new(
            LogicalPoint::new(10.0, 10.0)?,
            LogicalSize::new(600.0, 400.0)?,
        )?,
        &constraints,
        LogicalRect::new(
            LogicalPoint::new(0.0, 0.0)?,
            LogicalSize::new(1920.0, 1040.0)?,
        )?,
    )?;
    assert!(!was_clamped);
    assert!(!was_repositioned);
    assert_eq!(clamped.origin, LogicalPoint::new(10.0, 10.0)?);
    Ok(())
}

#[test]
fn error_messages_are_chinese() {
    let err = DpiScaleSpecError::InvalidScaleFactor { value: 9.0 };
    assert!(err.to_string().contains("非法缩放倍率"));
    let err = DpiScaleSpecError::MonitorNotFound {
        id: "m9".to_string(),
    };
    assert!(err.to_string().contains("未找到编号为"));
    let err = DpiScaleSpecError::EmptyMonitorList;
    assert!(err.to_string().contains("不能为空"));
}
