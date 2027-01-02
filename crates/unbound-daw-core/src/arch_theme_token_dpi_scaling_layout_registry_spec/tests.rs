use super::*;

#[test]
fn studio_defaults_resolve_and_pass_contrast_audit() {
    let reg = match ThemeDpiLayoutRegistry::with_studio_defaults() {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "初始化工作室默认注册表失败: {}", e);
            return;
        }
    };
    for theme_id in ["studio.dark", "studio.light", "studio.high_contrast"] {
        let snap = match reg.resolve_theme(theme_id) {
            Ok(s) => s,
            Err(e) => {
                assert!(false, "解析主题 {} 失败: {}", theme_id, e);
                return;
            }
        };
        assert!(snap.contrast_report.all_passed());
        assert!(snap.resolved_tokens.contains_key("color.meter.active"));
        assert_eq!(
            snap.resolved_tokens.get("color.meter.active"),
            snap.resolved_tokens.get("color.accent.primary")
        );
        assert_ne!(snap.fingerprint_fnv1a64, 0);
    }
}

#[test]
fn rgba8_hex_roundtrip_blending_and_wcag_contrast() {
    let fg = match Rgba8::from_hex("#FFFFFF") {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "解析白色失败: {}", e);
            return;
        }
    };
    let bg = match Rgba8::from_hex("#000000") {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "解析黑色失败: {}", e);
            return;
        }
    };
    assert_eq!(fg.to_hex(), "#FFFFFF");
    let ratio = fg.contrast_ratio_against(bg);
    assert!((ratio - 21.0).abs() < 0.01);

    let translucent = match Rgba8::from_hex("#FFFFFF80") {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "解析半透明白色失败: {}", e);
            return;
        }
    };
    let blended = translucent.blend_over(bg);
    assert_eq!(blended.a, 255);
    assert!(blended.r >= 127 && blended.r <= 129);

    let bad = Rgba8::from_hex("#12345");
    assert!(matches!(bad, Err(RegistryError::InvalidHexColor { .. })));
}

#[test]
fn theme_inheritance_cycle_is_detected_with_zh_error() {
    let mut reg = ThemeDpiLayoutRegistry::new();
    let a = match ThemeLayer::new(
        "theme.a",
        "主题甲",
        ThemePolarity::Dark,
        Some("theme.b".to_string()),
    ) {
        Ok(t) => t,
        Err(_) => return,
    };
    let b = match ThemeLayer::new(
        "theme.b",
        "主题乙",
        ThemePolarity::Dark,
        Some("theme.a".to_string()),
    ) {
        Ok(t) => t,
        Err(_) => return,
    };
    assert!(reg.register_theme(a).is_ok());
    assert!(reg.register_theme(b).is_ok());

    let res = reg.resolve_theme("theme.a");
    assert!(matches!(
        res,
        Err(RegistryError::ThemeInheritanceCycle { .. })
    ));
    if let Err(err) = res {
        assert!(err.to_string().contains("主题继承循环引用"));
    }
}

#[test]
fn token_alias_cycle_and_category_mismatch_are_rejected() {
    let mut reg = ThemeDpiLayoutRegistry::new();
    let mut layer = match ThemeLayer::new("theme.cycle", "循环测试主题", ThemePolarity::Dark, None)
    {
        Ok(t) => t,
        Err(_) => return,
    };
    let tok_a = match ThemeTokenSpec::new(
        "color.a",
        TokenCategory::Color,
        TokenValue::Alias("color.b".to_string()),
        "循环别名甲",
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    let tok_b = match ThemeTokenSpec::new(
        "color.b",
        TokenCategory::Color,
        TokenValue::Alias("color.a".to_string()),
        "循环别名乙",
    ) {
        Ok(s) => s,
        Err(_) => return,
    };
    layer.insert_token(tok_a);
    layer.insert_token(tok_b);
    assert!(reg.register_theme(layer).is_ok());

    let res = reg.resolve_theme("theme.cycle");
    assert!(matches!(res, Err(RegistryError::TokenAliasCycle { .. })));
    if let Err(err) = res {
        assert!(err.to_string().contains("令牌别名循环引用"));
    }

    let mismatch = ThemeTokenSpec::new(
        "spacing.bad",
        TokenCategory::Spacing,
        TokenValue::DurationMs(120),
        "错误类别令牌",
    );
    assert!(matches!(
        mismatch,
        Err(RegistryError::TokenCategoryMismatch { .. })
    ));
}

#[test]
fn monitor_dpi_transforms_icon_tiers_and_hairline_snapping() {
    let hidpi = match MonitorDescriptor::new(
        "mon.4k",
        "27英寸 4K 混音主屏",
        PhysicalRectPx::new(0, 0, 3840, 2160),
        1500,
        120_000,
        597,
        336,
        true,
        ScaleSnappingPolicy::HairlineMinimumOnePx,
        true,
    ) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "创建显示器失败: {}", e);
            return;
        }
    };
    let logical = hidpi.logical_bounds();
    assert_eq!(logical.width, 2560);
    assert_eq!(logical.height, 1440);
    assert_eq!(hidpi.icon_tier(), IconRasterTier::Scale150);
    assert_eq!(hidpi.snap_stroke_physical_px(500), 1);
    assert_eq!(
        hidpi.logical_milli_px_to_physical_px(10_000, ScaleSnappingPolicy::RoundToNearestPixel),
        15
    );
    assert_eq!(hidpi.physical_px_to_logical_milli_px(15), 10_000);
    assert!(hidpi.physical_dpi_x() > 160.0);
    assert!(hidpi.effective_ppmm() > 6.0);

    assert_eq!(
        IconRasterTier::from_scale_milli(1000),
        IconRasterTier::Scale100
    );
    assert_eq!(
        IconRasterTier::from_scale_milli(1250),
        IconRasterTier::Scale125
    );
    assert_eq!(
        IconRasterTier::from_scale_milli(2000),
        IconRasterTier::Scale200
    );
    assert_eq!(
        IconRasterTier::from_scale_milli(3000),
        IconRasterTier::Scale300
    );
}

#[test]
fn window_migration_respects_hysteresis_and_triggers_scale_change() {
    let mut reg = match ThemeDpiLayoutRegistry::with_studio_defaults() {
        Ok(r) => r,
        Err(_) => return,
    };
    let left = match MonitorDescriptor::new(
        "mon.left",
        "左侧标准屏",
        PhysicalRectPx::new(0, 0, 1920, 1080),
        1000,
        60_000,
        527,
        296,
        true,
        ScaleSnappingPolicy::RoundToNearestPixel,
        true,
    ) {
        Ok(m) => m,
        Err(_) => return,
    };
    let right = match MonitorDescriptor::new(
        "mon.right",
        "右侧高分副屏",
        PhysicalRectPx::new(3840, 0, 3840, 2160),
        2000,
        120_000,
        597,
        336,
        false,
        ScaleSnappingPolicy::HairlineMinimumOnePx,
        true,
    ) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(reg.register_monitor(left).is_ok());
    assert!(reg.register_monitor(right).is_ok());

    assert!(
        reg.bind_window(
            "win.mixer",
            "mon.left",
            LogicalRectDip::new(100, 100, 800, 600),
            150,
            None,
        )
        .is_ok()
    );

    let stay = match reg
        .evaluate_window_migration("win.mixer", LogicalRectDip::new(1500, 100, 800, 600))
    {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(matches!(
        stay,
        MonitorMigrationDecision::Stay {
            scale_milli: 1000,
            ..
        }
    ));

    let migrate = match reg
        .evaluate_window_migration("win.mixer", LogicalRectDip::new(2000, 100, 800, 600))
    {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(matches!(
        migrate,
        MonitorMigrationDecision::Migrate {
            old_scale_milli: 1000,
            new_scale_milli: 2000,
            scale_changed: true,
            ..
        }
    ));

    let surface = match reg.resolve_window_surface("win.mixer") {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(surface.monitor_id, "mon.right");
    assert_eq!(surface.layout_metrics.effective_scale_milli, 2000);
    assert_eq!(surface.layout_metrics.icon_tier, IconRasterTier::Scale200);
    assert!(surface.layout_metrics.enforced_min_hit_target_physical_px >= 42);
}

#[test]
fn layout_density_enforces_physical_hit_target_floor_on_ultra_dpi() {
    let reg = match ThemeDpiLayoutRegistry::with_studio_defaults() {
        Ok(r) => r,
        Err(_) => return,
    };
    let ultra_dense = match MonitorDescriptor::new(
        "mon.tablet",
        "高像素密度触控屏",
        PhysicalRectPx::new(0, 0, 2880, 1800),
        2000,
        120_000,
        280,
        175,
        true,
        ScaleSnappingPolicy::RoundToNearestPixel,
        true,
    ) {
        Ok(m) => m,
        Err(_) => return,
    };
    let mut reg_touch = reg;
    assert!(reg_touch.register_monitor(ultra_dense).is_ok());
    assert!(reg_touch.set_active_density("density.touch").is_ok());
    assert!(
        reg_touch
            .bind_window(
                "win.main",
                "mon.tablet",
                LogicalRectDip::new(0, 0, 1440, 900),
                100,
                None,
            )
            .is_ok()
    );

    let surface = match reg_touch.resolve_window_surface("win.main") {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(surface.layout_metrics.enforced_min_hit_target_physical_px >= 93);
    assert!(surface.layout_metrics.enforced_min_hit_target_dip >= 47);
}

#[test]
fn registry_diff_and_audit_detect_changes_and_anomalies() {
    let base = match ThemeDpiLayoutRegistry::with_studio_defaults() {
        Ok(r) => r,
        Err(_) => return,
    };
    let mut modified = base.clone();
    assert!(modified.set_active_theme("studio.light").is_ok());
    assert!(modified.set_active_density("density.compact").is_ok());

    let diff = match base.diff_against(&modified) {
        Ok(d) => d,
        Err(_) => return,
    };
    assert!(diff.theme_changed);
    assert!(diff.density_changed);
    assert!(diff.modified_tokens.contains("color.surface.canvas"));
    assert!(!diff.is_empty());

    let m1 = match MonitorDescriptor::new(
        "mon.1",
        "重叠屏甲",
        PhysicalRectPx::new(0, 0, 1920, 1080),
        1000,
        60_000,
        527,
        296,
        true,
        ScaleSnappingPolicy::RoundToNearestPixel,
        true,
    ) {
        Ok(m) => m,
        Err(_) => return,
    };
    let m2 = match MonitorDescriptor::new(
        "mon.2",
        "重叠屏乙",
        PhysicalRectPx::new(960, 0, 1920, 1080),
        2000,
        60_000,
        527,
        296,
        true,
        ScaleSnappingPolicy::RoundToNearestPixel,
        true,
    ) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert!(modified.register_monitor(m1).is_ok());
    assert!(modified.register_monitor(m2).is_ok());

    let report = modified.audit();
    assert!(!report.is_clean());
    assert!(report.error_count >= 2);
    assert!(report.warning_count >= 1);
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "MONITOR_BOUNDS_OVERLAP")
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "MONITOR_MULTIPLE_PRIMARY")
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == "MONITOR_EXTREME_DPI_RATIO")
    );
}
