use std::collections::{BTreeMap, BTreeSet};

use super::*;

fn make_scale(v: f64) -> ScaleFactor {
    match ScaleFactor::new(v) {
        Ok(s) => s,
        Err(_) => unreachable_scale_fallback(),
    }
}

fn unreachable_scale_fallback() -> ScaleFactor {
    match ScaleFactor::from_percent(100) {
        Ok(s) => s,
        Err(_) => loop {},
    }
}

fn make_logical_size(w: f64, h: f64) -> LogicalSize {
    match LogicalSize::new(w, h) {
        Ok(s) => s,
        Err(_) => LogicalSize {
            width: 100.0,
            height: 100.0,
        },
    }
}

fn make_logical_rect(x: f64, y: f64, w: f64, h: f64) -> LogicalRect {
    match LogicalRect::new(x, y, w, h) {
        Ok(r) => r,
        Err(_) => LogicalRect {
            x: 0.0,
            y: 0.0,
            width: 100.0,
            height: 100.0,
        },
    }
}

fn make_physical_size(w: u32, h: u32) -> PhysicalSize {
    match PhysicalSize::new(w, h) {
        Ok(s) => s,
        Err(_) => PhysicalSize {
            width: 100,
            height: 100,
        },
    }
}

fn make_monitor_id(raw: &str) -> MonitorId {
    match MonitorId::new(raw) {
        Ok(id) => id,
        Err(_) => loop {},
    }
}

fn make_plugin_id(raw: &str) -> PluginInstanceId {
    match PluginInstanceId::new(raw) {
        Ok(id) => id,
        Err(_) => loop {},
    }
}

fn make_window_id(raw: &str) -> WindowId {
    match WindowId::new(raw) {
        Ok(id) => id,
        Err(_) => loop {},
    }
}

fn sample_dual_monitor_topology(platform: PlatformKind) -> DisplayTopology {
    let primary = MonitorSpec {
        id: make_monitor_id("mon-primary-4k"),
        display_name: "主屏 4K 工作室显示器".to_string(),
        is_primary: true,
        bounds_logical: make_logical_rect(0.0, 0.0, 1920.0, 1080.0),
        work_area_logical: make_logical_rect(0.0, 0.0, 1920.0, 1040.0),
        native_physical_size: make_physical_size(3840, 2160),
        scale_factor: make_scale(2.0),
        refresh_rate_hz: 60,
        orientation: MonitorOrientation::Landscape,
        os_dpi_virtualized: false,
    };
    let secondary = MonitorSpec {
        id: make_monitor_id("mon-side-fhd"),
        display_name: "副屏 1080p 混音台显示器".to_string(),
        is_primary: false,
        bounds_logical: make_logical_rect(1920.0, 0.0, 1280.0, 720.0),
        work_area_logical: make_logical_rect(1920.0, 0.0, 1280.0, 680.0),
        native_physical_size: make_physical_size(1920, 1080),
        scale_factor: make_scale(1.5),
        refresh_rate_hz: 120,
        orientation: MonitorOrientation::Landscape,
        os_dpi_virtualized: false,
    };
    match DisplayTopology::new(platform, vec![primary, secondary]) {
        Ok(t) => t,
        Err(_) => loop {},
    }
}

fn sample_vst3_discrete_caps() -> PluginUiCapabilities {
    let mut steps = BTreeSet::new();
    steps.insert(100);
    steps.insert(125);
    steps.insert(150);
    steps.insert(200);
    PluginUiCapabilities {
        plugin_id: make_plugin_id("vst3:eq-pro-1"),
        display_name: "专业参量均衡器".to_string(),
        format: PluginFormat::Vst3,
        scaling_mode: PluginScalingMode::DiscreteSteps,
        supports_vst3_content_scale: true,
        supports_clap_set_scale: false,
        supports_au_cocoa_backing_scale: false,
        min_content_scale: make_scale(1.0),
        max_content_scale: make_scale(2.0),
        discrete_scale_percents: steps,
        resize_hints: ResizeHints {
            can_resize: true,
            preserve_aspect_ratio: true,
            aspect_ratio_width: 16,
            aspect_ratio_height: 9,
            step_width_logical: 16.0,
            step_height_logical: 9.0,
            min_logical: make_logical_size(640.0, 360.0),
            max_logical: make_logical_size(1920.0, 1080.0),
            preferred_logical: make_logical_size(960.0, 540.0),
        },
    }
}

#[test]
fn test_scale_factor_and_pixel_conversions() {
    let dpi144 = match ScaleFactor::from_dpi_96(144.0) {
        Ok(s) => s,
        Err(_) => return assert!(false),
    };
    assert!((dpi144.as_f64() - 1.5).abs() < 1e-9);
    assert!((dpi144.to_dpi_96() - 144.0).abs() < 1e-9);
    assert_eq!(dpi144.to_percent_rounded(), 150);
    assert!(dpi144.is_fractional());
    assert!(!dpi144.is_integer());

    let scale2 = make_scale(2.0);
    assert!(scale2.is_integer());
    assert!((scale2.relative_ratio_to(dpi144) - (2.0 / 1.5)).abs() < 1e-9);

    let logical = make_logical_size(801.0, 601.0);
    let metrics_even =
        match convert_logical_to_physical(logical, dpi144, PixelRoundingPolicy::EvenNearest) {
            Ok(m) => m,
            Err(_) => return assert!(false),
        };
    assert_eq!(metrics_even.physical.width % 2, 0);
    assert_eq!(metrics_even.physical.height % 2, 0);
    assert!(!metrics_even.pixel_perfect);
    assert!(metrics_even.max_drift_logical < 1.0);

    let metrics_floor = match convert_logical_to_physical(
        make_logical_size(100.3, 200.7),
        dpi144,
        PixelRoundingPolicy::Floor,
    ) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    assert_eq!(metrics_floor.physical.width, 150);
    assert_eq!(metrics_floor.physical.height, 301);

    let metrics_ceil = match convert_logical_to_physical(
        make_logical_size(100.3, 200.7),
        dpi144,
        PixelRoundingPolicy::Ceil,
    ) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    assert_eq!(metrics_ceil.physical.width, 151);
    assert_eq!(metrics_ceil.physical.height, 302);

    let back_logical = match convert_physical_to_logical(metrics_even.physical, dpi144) {
        Ok(l) => l,
        Err(_) => return assert!(false),
    };
    assert!((back_logical.width - metrics_even.roundtrip_logical.width).abs() < 1e-9);

    let rect = make_logical_rect(-12.5, 24.5, 320.0, 180.0);
    let phys_rect =
        match convert_rect_logical_to_physical(rect, scale2, PixelRoundingPolicy::Nearest) {
            Ok(r) => r,
            Err(_) => return assert!(false),
        };
    assert_eq!(phys_rect.x, -25);
    assert_eq!(phys_rect.y, 49);
    assert_eq!(phys_rect.width, 640);
    assert_eq!(phys_rect.height, 360);

    let rt_rect = match convert_rect_physical_to_logical(phys_rect, scale2) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!((rt_rect.x - rect.x).abs() < 1e-6);
    assert!((rt_rect.height - rect.height).abs() < 1e-6);

    let pt = PhysicalPoint {
        x: phys_rect.x,
        y: phys_rect.y,
    };
    assert_eq!(pt.x, -25);
}

#[test]
fn test_identifier_and_chinese_error_messages() {
    let err_empty = MonitorId::new("   ");
    assert!(err_empty.is_err());
    if let Err(e) = err_empty {
        assert!(e.to_string().contains("不能为空"));
    }

    let err_char = PluginInstanceId::new("bad/plugin*name");
    assert!(err_char.is_err());
    if let Err(e) = err_char {
        assert!(e.to_string().contains("仅允许使用"));
    }

    let err_scale = ScaleFactor::new(12.0);
    assert!(err_scale.is_err());
    if let Err(e) = err_scale {
        assert!(e.to_string().contains("超出允许范围"));
    }

    let err_dpi = ScaleFactor::from_dpi_96(-96.0);
    assert!(err_dpi.is_err());

    let err_dim = LogicalSize::new(4.0, 4.0);
    assert!(err_dim.is_err());
    if let Err(e) = err_dim {
        assert!(e.to_string().contains("尺寸字段"));
    }

    let err_phys = PhysicalSize::new(0, 100);
    assert!(err_phys.is_err());

    let err_inset = SafeAreaInsets::new(-1.0, 0.0, 0.0, 0.0);
    assert!(err_inset.is_err());
    if let Err(e) = err_inset {
        assert!(e.to_string().contains("安全边距"));
    }
}

#[test]
fn test_topology_ownership_policies() {
    let topo = sample_dual_monitor_topology(PlatformKind::Windows);
    assert!((topo.max_scale_span_ratio() - (2.0 / 1.5)).abs() < 1e-6);

    let spanning = make_logical_rect(1700.0, 100.0, 600.0, 400.0);
    let owner_area =
        match topo.resolve_owner_monitor(spanning, MonitorOwnershipPolicy::MaxOverlapArea, 32.0) {
            Ok(m) => m,
            Err(_) => return assert!(false),
        };
    assert_eq!(owner_area.id.as_str(), "mon-side-fhd");

    let owner_topleft =
        match topo.resolve_owner_monitor(spanning, MonitorOwnershipPolicy::TopLeftCorner, 32.0) {
            Ok(m) => m,
            Err(_) => return assert!(false),
        };
    assert_eq!(owner_topleft.id.as_str(), "mon-primary-4k");

    let owner_center =
        match topo.resolve_owner_monitor(spanning, MonitorOwnershipPolicy::WindowCenter, 32.0) {
            Ok(m) => m,
            Err(_) => return assert!(false),
        };
    assert_eq!(owner_center.id.as_str(), "mon-side-fhd");

    let owner_titlebar =
        match topo.resolve_owner_monitor(spanning, MonitorOwnershipPolicy::TitleBarAnchor, 32.0) {
            Ok(m) => m,
            Err(_) => return assert!(false),
        };
    assert_eq!(owner_titlebar.id.as_str(), "mon-side-fhd");

    let far_off = make_logical_rect(5000.0, 200.0, 400.0, 300.0);
    let nearest =
        match topo.resolve_owner_monitor(far_off, MonitorOwnershipPolicy::MaxOverlapArea, 32.0) {
            Ok(m) => m,
            Err(_) => return assert!(false),
        };
    assert_eq!(nearest.id.as_str(), "mon-side-fhd");
}

#[test]
fn test_vst3_clap_au_and_legacy_scaling_negotiation() {
    let topo_win = sample_dual_monitor_topology(PlatformKind::Windows);
    let primary = match topo_win.primary_monitor() {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    let policy = HostScalingPolicy::standard();

    let vst3_caps = sample_vst3_discrete_caps();
    let vst3_res =
        match negotiate_plugin_scaling(PlatformKind::Windows, primary, &vst3_caps, &policy) {
            Ok(r) => r,
            Err(_) => return assert!(false),
        };
    assert_eq!(vst3_res.action, NegotiationAction::ApplyDiscreteStepScale);
    assert_eq!(vst3_res.effective_plugin_scale.to_percent_rounded(), 200);
    assert_eq!(vst3_res.sharpness_grade, SharpnessGrade::NativeCrisp);
    assert!(vst3_res.protocol_calls.iter().any(|c| c.contains("VST3:")));

    let clap_caps = PluginUiCapabilities {
        plugin_id: make_plugin_id("clap:synth-wave"),
        display_name: "波表合成器".to_string(),
        format: PluginFormat::Clap,
        scaling_mode: PluginScalingMode::PhysicalPixelsDirect,
        supports_vst3_content_scale: false,
        supports_clap_set_scale: true,
        supports_au_cocoa_backing_scale: false,
        min_content_scale: make_scale(0.5),
        max_content_scale: make_scale(4.0),
        discrete_scale_percents: BTreeSet::new(),
        resize_hints: vst3_caps.resize_hints.clone(),
    };
    let side_id = make_monitor_id("mon-side-fhd");
    let side_mon = match topo_win.get_monitor(&side_id) {
        Ok(m) => m,
        Err(_) => return assert!(false),
    };
    let clap_res =
        match negotiate_plugin_scaling(PlatformKind::Windows, side_mon, &clap_caps, &policy) {
            Ok(r) => r,
            Err(_) => return assert!(false),
        };
    assert_eq!(clap_res.action, NegotiationAction::UseClapPhysicalViewport);
    assert_eq!(clap_res.sharpness_grade, SharpnessGrade::FractionalSubpixel);
    assert!(clap_res.protocol_calls.iter().any(|c| c.contains("CLAP:")));

    let au_caps = PluginUiCapabilities {
        plugin_id: make_plugin_id("au:reverb-hall"),
        display_name: "音乐厅混响".to_string(),
        format: PluginFormat::AudioUnitV3,
        scaling_mode: PluginScalingMode::HostLogicalPoints,
        supports_vst3_content_scale: false,
        supports_clap_set_scale: false,
        supports_au_cocoa_backing_scale: true,
        min_content_scale: make_scale(0.5),
        max_content_scale: make_scale(3.0),
        discrete_scale_percents: BTreeSet::new(),
        resize_hints: vst3_caps.resize_hints.clone(),
    };
    let au_res = match negotiate_plugin_scaling(PlatformKind::MacOs, primary, &au_caps, &policy) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert_eq!(
        au_res.action,
        NegotiationAction::DelegateToCocoaBackingScale
    );
    assert_eq!(au_res.backing_store_scale.to_percent_rounded(), 200);
    assert_eq!(au_res.sharpness_grade, SharpnessGrade::IntegerCrisp);
    assert!(au_res.protocol_calls.iter().any(|c| c.contains("AU:")));

    let legacy_caps = PluginUiCapabilities {
        plugin_id: make_plugin_id("vst3:legacy-comp"),
        display_name: "经典位图压缩器".to_string(),
        format: PluginFormat::Vst3,
        scaling_mode: PluginScalingMode::FixedBitmapLegacy,
        supports_vst3_content_scale: false,
        supports_clap_set_scale: false,
        supports_au_cocoa_backing_scale: false,
        min_content_scale: make_scale(1.0),
        max_content_scale: make_scale(1.0),
        discrete_scale_percents: BTreeSet::new(),
        resize_hints: ResizeHints {
            can_resize: false,
            preserve_aspect_ratio: false,
            aspect_ratio_width: 0,
            aspect_ratio_height: 0,
            step_width_logical: 0.0,
            step_height_logical: 0.0,
            min_logical: make_logical_size(500.0, 300.0),
            max_logical: make_logical_size(500.0, 300.0),
            preferred_logical: make_logical_size(500.0, 300.0),
        },
    };
    let legacy_upscaled =
        match negotiate_plugin_scaling(PlatformKind::Windows, primary, &legacy_caps, &policy) {
            Ok(r) => r,
            Err(_) => return assert!(false),
        };
    assert_eq!(
        legacy_upscaled.action,
        NegotiationAction::EnableOsDpiVirtualization
    );
    assert_eq!(
        legacy_upscaled.sharpness_grade,
        SharpnessGrade::BitmapUpscaled
    );

    let mut no_upscale_policy = policy.clone();
    no_upscale_policy.allow_os_bitmap_upscale = false;
    let legacy_native = match negotiate_plugin_scaling(
        PlatformKind::Windows,
        primary,
        &legacy_caps,
        &no_upscale_policy,
    ) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert_eq!(
        legacy_native.action,
        NegotiationAction::FallbackUnscaledNative
    );
    assert_eq!(
        legacy_native.sharpness_grade,
        SharpnessGrade::BitmapDownscaled
    );
}

#[test]
fn test_viewport_constraints_and_anti_clipping_fallbacks() {
    let small_mon = MonitorSpec {
        id: make_monitor_id("mon-small-laptop"),
        display_name: "便携笔记本屏".to_string(),
        is_primary: true,
        bounds_logical: make_logical_rect(0.0, 0.0, 1024.0, 600.0),
        work_area_logical: make_logical_rect(0.0, 0.0, 1024.0, 560.0),
        native_physical_size: make_physical_size(2048, 1200),
        scale_factor: make_scale(2.0),
        refresh_rate_hz: 60,
        orientation: MonitorOrientation::Landscape,
        os_dpi_virtualized: false,
    };
    let topo_single = match DisplayTopology::new(PlatformKind::Windows, vec![small_mon]) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };
    let chrome = WindowChromeMetrics::standard();
    let vp_policy = match ViewportConstraintPolicy::standard() {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };

    let resizable_caps = sample_vst3_discrete_caps();
    let res_shrink = match resolve_viewport_constraints(
        &topo_single,
        &make_monitor_id("mon-small-laptop"),
        LogicalPoint { x: 900.0, y: 500.0 },
        make_logical_size(1600.0, 900.0),
        make_scale(2.0),
        &resizable_caps,
        &chrome,
        &vp_policy,
    ) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(res_shrink.clipping_prevented);
    assert!(res_shrink.repositioned_for_visibility);
    assert!(
        res_shrink
            .applied_fallbacks
            .contains(&AntiClippingStrategy::ScaleDownKeepAspect)
    );
    assert!(res_shrink.outer_window_rect_logical.right() <= 1024.0);
    assert!(res_shrink.outer_window_rect_logical.bottom() <= 560.0);

    let giant_fixed_caps = PluginUiCapabilities {
        plugin_id: make_plugin_id("vst3:giant-rack"),
        display_name: "大型机架效果器".to_string(),
        format: PluginFormat::Vst3,
        scaling_mode: PluginScalingMode::FixedBitmapLegacy,
        supports_vst3_content_scale: false,
        supports_clap_set_scale: false,
        supports_au_cocoa_backing_scale: false,
        min_content_scale: make_scale(1.0),
        max_content_scale: make_scale(1.0),
        discrete_scale_percents: BTreeSet::new(),
        resize_hints: ResizeHints {
            can_resize: false,
            preserve_aspect_ratio: false,
            aspect_ratio_width: 0,
            aspect_ratio_height: 0,
            step_width_logical: 0.0,
            step_height_logical: 0.0,
            min_logical: make_logical_size(1200.0, 700.0),
            max_logical: make_logical_size(1200.0, 700.0),
            preferred_logical: make_logical_size(1200.0, 700.0),
        },
    };
    let res_scroll = match resolve_viewport_constraints(
        &topo_single,
        &make_monitor_id("mon-small-laptop"),
        LogicalPoint {
            x: -200.0,
            y: -100.0,
        },
        make_logical_size(1200.0, 700.0),
        make_scale(1.0),
        &giant_fixed_caps,
        &chrome,
        &vp_policy,
    ) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(res_scroll.clipping_prevented);
    assert!(res_scroll.compact_chrome_active);
    assert!(res_scroll.scroll_x_enabled);
    assert!(res_scroll.scroll_y_enabled);
    assert!(
        res_scroll
            .applied_fallbacks
            .contains(&AntiClippingStrategy::EnableScrollbars)
    );
    assert!(res_scroll.outer_window_rect_logical.x >= 8.0);
    assert!(res_scroll.outer_window_rect_logical.y >= 8.0);
}

#[test]
fn test_viewport_relocate_to_larger_monitor_and_scale_step_down() {
    let topo = sample_dual_monitor_topology(PlatformKind::Windows);
    let chrome = WindowChromeMetrics::standard();
    let vp_policy = match ViewportConstraintPolicy::standard() {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };

    let fixed_large_caps = PluginUiCapabilities {
        plugin_id: make_plugin_id("vst3:console-strip"),
        display_name: "模拟控台通道条".to_string(),
        format: PluginFormat::Vst3,
        scaling_mode: PluginScalingMode::FixedBitmapLegacy,
        supports_vst3_content_scale: false,
        supports_clap_set_scale: false,
        supports_au_cocoa_backing_scale: false,
        min_content_scale: make_scale(1.0),
        max_content_scale: make_scale(1.0),
        discrete_scale_percents: BTreeSet::new(),
        resize_hints: ResizeHints {
            can_resize: false,
            preserve_aspect_ratio: false,
            aspect_ratio_width: 0,
            aspect_ratio_height: 0,
            step_width_logical: 0.0,
            step_height_logical: 0.0,
            min_logical: make_logical_size(1400.0, 820.0),
            max_logical: make_logical_size(1400.0, 820.0),
            preferred_logical: make_logical_size(1400.0, 820.0),
        },
    };
    let res = match resolve_viewport_constraints(
        &topo,
        &make_monitor_id("mon-side-fhd"),
        LogicalPoint { x: 1940.0, y: 20.0 },
        make_logical_size(1400.0, 820.0),
        make_scale(1.0),
        &fixed_large_caps,
        &chrome,
        &vp_policy,
    ) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert_eq!(res.monitor_id.as_str(), "mon-primary-4k");
    assert!(
        res.applied_fallbacks
            .contains(&AntiClippingStrategy::RelocateToLargerMonitor)
    );
    assert!(!res.scroll_x_enabled);
    assert!(!res.scroll_y_enabled);
}

#[test]
fn test_dpi_migration_controller_hysteresis_and_disconnect() {
    let topo = sample_dual_monitor_topology(PlatformKind::Windows);
    let caps = sample_vst3_discrete_caps();
    let host_policy = HostScalingPolicy::standard();
    let chrome = WindowChromeMetrics::standard();
    let vp_policy = match ViewportConstraintPolicy::standard() {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };

    let mut ctrl = DpiMigrationController::new(
        MigrationHysteresisConfig::standard(),
        MonitorOwnershipPolicy::MaxOverlapArea,
    );
    let wid = make_window_id("win-eq-01");
    ctrl.register_window(PluginWindowState {
        window_id: wid.clone(),
        plugin_id: caps.plugin_id.clone(),
        monitor_id: make_monitor_id("mon-primary-4k"),
        outer_rect_logical: make_logical_rect(100.0, 100.0, 964.0, 614.0),
        plugin_surface_logical: make_logical_size(960.0, 540.0),
        effective_scale: make_scale(2.0),
        last_migration_ms: 1000,
        migration_count_in_minute: 0,
        minute_window_start_ms: 1000,
        scroll_x_enabled: false,
        scroll_y_enabled: false,
        compact_chrome_active: false,
    });

    let before_snap = ctrl.windows.clone();

    let suppressed = match ctrl.plan_and_apply_migration(
        &wid,
        &topo,
        make_logical_rect(2000.0, 80.0, 964.0, 614.0),
        MigrationTrigger::UserDragAcrossMonitors,
        AnchorPreservationMode::CursorRelative,
        Some(LogicalPoint { x: 2100.0, y: 96.0 }),
        1050,
        &caps,
        &host_policy,
        &chrome,
        &vp_policy,
    ) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    assert!(!suppressed.accepted);
    assert!(suppressed.suppressed_reason.is_some());

    let accepted = match ctrl.plan_and_apply_migration(
        &wid,
        &topo,
        make_logical_rect(2000.0, 80.0, 964.0, 614.0),
        MigrationTrigger::UserDragAcrossMonitors,
        AnchorPreservationMode::WorkAreaProportional,
        None,
        1500,
        &caps,
        &host_policy,
        &chrome,
        &vp_policy,
    ) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    assert!(accepted.accepted);
    assert_eq!(accepted.source_monitor_id.as_str(), "mon-primary-4k");
    assert_eq!(accepted.target_monitor_id.as_str(), "mon-side-fhd");
    assert_eq!(accepted.new_scale.to_percent_rounded(), 150);
    assert!(accepted.requires_backing_recreate);

    let diffs = diff_window_states(&before_snap, &ctrl.windows);
    assert_eq!(diffs.len(), 1);
    assert!(diffs[0].monitor_changed);
    assert!((diffs[0].scale_delta - (-0.5)).abs() < 1e-6);

    let primary_only = match topo.primary_monitor() {
        Ok(m) => m.clone(),
        Err(_) => return assert!(false),
    };
    let reduced_topo = match DisplayTopology::new(PlatformKind::Windows, vec![primary_only]) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };
    let mut caps_map = BTreeMap::new();
    caps_map.insert(caps.plugin_id.clone(), caps.clone());

    let plans = match ctrl.handle_monitor_disconnect(
        &make_monitor_id("mon-side-fhd"),
        &reduced_topo,
        1520,
        &caps_map,
        &host_policy,
        &chrome,
        &vp_policy,
    ) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    assert_eq!(plans.len(), 1);
    assert!(plans[0].accepted);
    assert_eq!(plans[0].target_monitor_id.as_str(), "mon-primary-4k");
}

#[test]
fn test_audit_and_topology_text_codec_roundtrip() {
    let mut topo = sample_dual_monitor_topology(PlatformKind::LinuxX11);
    let side_id = make_monitor_id("mon-side-fhd");
    if let Some(m) = topo.monitors.get_mut(&side_id) {
        m.os_dpi_virtualized = true;
    }

    let mut windows = BTreeMap::new();
    let wid = make_window_id("win-orphan");
    windows.insert(
        wid.clone(),
        PluginWindowState {
            window_id: wid,
            plugin_id: make_plugin_id("vst3:eq-pro-1"),
            monitor_id: make_monitor_id("mon-missing"),
            outer_rect_logical: make_logical_rect(0.0, 0.0, 800.0, 600.0),
            plugin_surface_logical: make_logical_size(796.0, 526.0),
            effective_scale: make_scale(2.0),
            last_migration_ms: 0,
            migration_count_in_minute: 0,
            minute_window_start_ms: 0,
            scroll_x_enabled: false,
            scroll_y_enabled: false,
            compact_chrome_active: false,
        },
    );

    let report = match audit_topology_and_windows(&topo, &windows, 1024 * 1024) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(!report.passed);
    assert_eq!(report.fingerprint_hex.len(), 16);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "ORPHAN_WINDOW_MONITOR")
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "OS_DPI_VIRTUALIZED")
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "X11_FRACTIONAL_DPI")
    );

    let encoded = match encode_topology_text(&topo) {
        Ok(s) => s,
        Err(_) => return assert!(false),
    };
    let decoded = match decode_topology_text(&encoded) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };
    assert_eq!(decoded.platform, topo.platform);
    assert_eq!(decoded.monitors.len(), topo.monitors.len());
    assert_eq!(
        compute_topology_fingerprint(&decoded),
        compute_topology_fingerprint(&topo)
    );

    let tampered = encoded.replace("60|landscape", "75|landscape");
    let tamper_err = decode_topology_text(&tampered);
    assert!(matches!(
        tamper_err,
        Err(HidpiSpecError::ChecksumMismatch { .. })
    ));
}

#[test]
fn test_scale_step_down_and_rate_limit_hysteresis() {
    let small_mon = MonitorSpec {
        id: make_monitor_id("mon-compact-4k"),
        display_name: "紧凑高分屏".to_string(),
        is_primary: true,
        bounds_logical: make_logical_rect(0.0, 0.0, 900.0, 560.0),
        work_area_logical: make_logical_rect(0.0, 0.0, 900.0, 520.0),
        native_physical_size: make_physical_size(1800, 1120),
        scale_factor: make_scale(2.0),
        refresh_rate_hz: 60,
        orientation: MonitorOrientation::Landscape,
        os_dpi_virtualized: false,
    };
    let topo = match DisplayTopology::new(PlatformKind::Windows, vec![small_mon]) {
        Ok(t) => t,
        Err(_) => return assert!(false),
    };
    let mut caps = sample_vst3_discrete_caps();
    caps.resize_hints.can_resize = false;
    caps.resize_hints.preferred_logical = make_logical_size(1000.0, 500.0);
    caps.resize_hints.min_logical = make_logical_size(1000.0, 500.0);
    caps.resize_hints.max_logical = make_logical_size(1000.0, 500.0);

    let chrome = WindowChromeMetrics::standard();
    let vp_policy = match ViewportConstraintPolicy::standard() {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };

    let res = match resolve_viewport_constraints(
        &topo,
        &make_monitor_id("mon-compact-4k"),
        LogicalPoint { x: 20.0, y: 20.0 },
        make_logical_size(1000.0, 500.0),
        make_scale(2.0),
        &caps,
        &chrome,
        &vp_policy,
    ) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(res.clipping_prevented);
    assert!(
        res.applied_fallbacks
            .contains(&AntiClippingStrategy::ReducePluginScale)
    );
    assert!(res.effective_scale.as_f64() < 2.0);
    assert!(!res.scroll_x_enabled);

    let mut ctrl = DpiMigrationController::new(
        MigrationHysteresisConfig {
            min_dwell_ms: 10,
            max_migrations_per_minute: 1,
        },
        MonitorOwnershipPolicy::WindowCenter,
    );
    let dual = sample_dual_monitor_topology(PlatformKind::Windows);
    let wid = make_window_id("win-rate-limit");
    let resizable = sample_vst3_discrete_caps();
    let host_policy = HostScalingPolicy::standard();
    ctrl.register_window(PluginWindowState {
        window_id: wid.clone(),
        plugin_id: resizable.plugin_id.clone(),
        monitor_id: make_monitor_id("mon-primary-4k"),
        outer_rect_logical: make_logical_rect(50.0, 50.0, 964.0, 614.0),
        plugin_surface_logical: make_logical_size(960.0, 540.0),
        effective_scale: make_scale(2.0),
        last_migration_ms: 100,
        migration_count_in_minute: 1,
        minute_window_start_ms: 100,
        scroll_x_enabled: false,
        scroll_y_enabled: false,
        compact_chrome_active: false,
    });
    let throttled = match ctrl.plan_and_apply_migration(
        &wid,
        &dual,
        make_logical_rect(2000.0, 40.0, 964.0, 614.0),
        MigrationTrigger::UserDragAcrossMonitors,
        AnchorPreservationMode::Center,
        None,
        500,
        &resizable,
        &host_policy,
        &chrome,
        &vp_policy,
    ) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    assert!(!throttled.accepted);
    assert!(
        throttled
            .suppressed_reason
            .as_deref()
            .is_some_and(|s| s.contains("限流"))
    );

    let forced_dpi = match ctrl.plan_and_apply_migration(
        &wid,
        &dual,
        make_logical_rect(2000.0, 40.0, 964.0, 614.0),
        MigrationTrigger::MonitorDpiChanged,
        AnchorPreservationMode::Center,
        None,
        520,
        &resizable,
        &host_policy,
        &chrome,
        &vp_policy,
    ) {
        Ok(p) => p,
        Err(_) => return assert!(false),
    };
    assert!(forced_dpi.accepted);
}

#[test]
fn test_topology_validation_and_codec_error_paths() {
    let empty_topo = DisplayTopology::new(PlatformKind::MacOs, Vec::new());
    assert!(matches!(
        empty_topo,
        Err(HidpiSpecError::InvalidMonitorTopology { .. })
    ));

    let mon_a = MonitorSpec {
        id: make_monitor_id("dup-mon"),
        display_name: "显示器 A".to_string(),
        is_primary: true,
        bounds_logical: make_logical_rect(0.0, 0.0, 1920.0, 1080.0),
        work_area_logical: make_logical_rect(0.0, 0.0, 1920.0, 1040.0),
        native_physical_size: make_physical_size(1920, 1080),
        scale_factor: make_scale(1.0),
        refresh_rate_hz: 60,
        orientation: MonitorOrientation::Landscape,
        os_dpi_virtualized: false,
    };
    let dup_topo = DisplayTopology::new(PlatformKind::Windows, vec![mon_a.clone(), mon_a]);
    assert!(matches!(
        dup_topo,
        Err(HidpiSpecError::DuplicateMonitorId { .. })
    ));

    let bad_codec = decode_topology_text("BAD_HEADER\nPLATFORM=windows\n");
    assert!(matches!(
        bad_codec,
        Err(HidpiSpecError::CodecFormatError { .. })
    ));

    let topo = sample_dual_monitor_topology(PlatformKind::MacOs);
    let mut windows = BTreeMap::new();
    let wid = make_window_id("win-offscreen");
    windows.insert(
        wid.clone(),
        PluginWindowState {
            window_id: wid,
            plugin_id: make_plugin_id("au:reverb-hall"),
            monitor_id: make_monitor_id("mon-primary-4k"),
            outer_rect_logical: make_logical_rect(-3000.0, -3000.0, 600.0, 400.0),
            plugin_surface_logical: make_logical_size(596.0, 326.0),
            effective_scale: make_scale(2.0),
            last_migration_ms: 0,
            migration_count_in_minute: 0,
            minute_window_start_ms: 0,
            scroll_x_enabled: false,
            scroll_y_enabled: false,
            compact_chrome_active: false,
        },
    );
    let audit = match audit_topology_and_windows(&topo, &windows, 100) {
        Ok(r) => r,
        Err(_) => return assert!(false),
    };
    assert!(!audit.passed);
    assert!(audit.findings.iter().any(|f| f.code == "WINDOW_OFFSCREEN"));
    assert!(
        audit
            .findings
            .iter()
            .any(|f| f.code == "SURFACE_VRAM_BUDGET_EXCEEDED")
    );
}
