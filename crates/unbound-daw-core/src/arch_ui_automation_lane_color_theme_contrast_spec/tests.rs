use super::{
    AutomationParameterKind, ColorVisionMode, ContrastLevel, ContrastSpecError, ContrastTargetRole,
    LaneVisualState, Srgb8, ThemeKind, ThemeRegistry, remediate_color,
};

#[test]
fn srgb_hex_roundtrip_and_invalid_input() {
    let parsed = Srgb8::from_hex("#3a7bd5");
    assert_eq!(parsed, Ok(Srgb8::new(0x3A, 0x7B, 0xD5)));
    assert_eq!(Srgb8::new(0x3A, 0x7B, 0xD5).to_hex(), "#3A7BD5");

    let no_hash = Srgb8::from_hex("00FF10");
    assert_eq!(no_hash, Ok(Srgb8::new(0x00, 0xFF, 0x10)));

    let err = Srgb8::from_hex("#12345");
    assert!(matches!(
        err,
        Err(ContrastSpecError::InvalidHexFormat { .. })
    ));
    if let Err(msg) = err {
        assert!(msg.to_string().contains("无效的十六进制颜色格式"));
    }

    let bad_digit = Srgb8::from_hex("#ZZZZZZ");
    assert!(matches!(
        bad_digit,
        Err(ContrastSpecError::InvalidHexFormat { .. })
    ));
}

#[test]
fn contrast_ratio_and_wcag_levels() {
    let white = Srgb8::new(255, 255, 255);
    let black = Srgb8::new(0, 0, 0);
    let ratio = white.contrast_ratio(black);
    assert!((ratio - 21.0).abs() < 0.01);
    assert_eq!(ContrastLevel::classify(ratio), ContrastLevel::AaaNormal);
    assert_eq!(ContrastLevel::classify(5.0), ContrastLevel::AaNormal);
    assert_eq!(ContrastLevel::classify(3.5), ContrastLevel::AaLarge);
    assert_eq!(ContrastLevel::classify(2.0), ContrastLevel::Fail);
    assert!((white.contrast_ratio(white) - 1.0).abs() < 0.001);
}

#[test]
fn blend_and_adjust_validate_bounds() {
    let fg = Srgb8::new(255, 0, 0);
    let bg = Srgb8::new(0, 0, 0);
    assert!(matches!(
        fg.blend_over(bg, -0.1),
        Err(ContrastSpecError::InvalidAlpha { .. })
    ));
    assert!(matches!(
        fg.blend_over(bg, 1.5),
        Err(ContrastSpecError::InvalidAlpha { .. })
    ));
    assert!(matches!(
        fg.adjust_toward(bg, f64::NAN),
        Err(ContrastSpecError::InvalidBlendRatio { .. })
    ));
    let blended = fg.blend_over(bg, 0.5);
    assert!(blended.is_ok());
    let adjusted = fg.adjust_toward(bg, 1.0);
    assert_eq!(adjusted, Ok(bg));
}

#[test]
fn builtin_themes_pass_wcag_aa_and_high_contrast_aaa() {
    let registry = ThemeRegistry::with_builtin_themes();
    assert_eq!(registry.default_theme(), ThemeKind::DarkStudio);

    let reports = registry.validate_all_defaults();
    assert!(reports.is_ok());
    if let Ok(list) = reports {
        assert_eq!(list.len(), 4);
        for report in list {
            assert!(
                report.is_compliant(),
                "主题 {:?} 存在未达标项: {:?}",
                report.theme,
                report.issues
            );
            assert_eq!(report.checked_pairs, report.passed_pairs);
            assert!(report.min_ratio >= 1.2);
        }
    }

    let all_map = registry.audit_all(false);
    assert_eq!(all_map.len(), 4);
    for (theme, report) in &all_map {
        assert!(report.is_compliant(), "audit_all 失败: {:?}", theme);
    }

    let hc_dark = registry.audit_theme(ThemeKind::HighContrastDark, true);
    assert!(hc_dark.is_ok());
    if let Ok(report) = hc_dark {
        assert!(
            report.is_compliant(),
            "高对比度暗色 AAA 失败: {:?}",
            report.issues
        );
    }

    let hc_light = registry.audit_theme(ThemeKind::HighContrastLight, true);
    assert!(hc_light.is_ok());
    if let Ok(report) = hc_light {
        assert!(
            report.is_compliant(),
            "高对比度亮色 AAA 失败: {:?}",
            report.issues
        );
    }
}

#[test]
fn resolve_effective_token_handles_all_states_and_labels() {
    let registry = ThemeRegistry::with_builtin_themes();
    for theme in ThemeKind::all() {
        assert!(!theme.label_zh().is_empty());
        for param in AutomationParameterKind::all() {
            assert!(!param.label_zh().is_empty());
            for state in LaneVisualState::all() {
                assert!(!state.label_zh().is_empty());
                let resolved = registry.resolve_effective_token(theme, param, state);
                assert!(resolved.is_ok());
                if let Ok(style) = resolved {
                    assert_eq!(style.theme, theme);
                    assert_eq!(style.parameter, param);
                    assert_eq!(style.state, state);
                    assert!((0.0..=1.0).contains(&style.fill_alpha));
                    let _ = style.effective_fill;
                    let _ = style.node_fill;
                    let _ = style.node_border;
                    let _ = style.label_text;
                    let _ = style.value_badge_bg;
                    let _ = style.value_badge_text;
                    let _ = style.selection_outline;
                }
            }
        }
    }

    let idle = registry.resolve_effective_token(
        ThemeKind::DarkStudio,
        AutomationParameterKind::Volume,
        LaneVisualState::Idle,
    );
    let muted = registry.resolve_effective_token(
        ThemeKind::DarkStudio,
        AutomationParameterKind::Volume,
        LaneVisualState::Muted,
    );
    assert!(idle.is_ok() && muted.is_ok());
    if let (Ok(i), Ok(m)) = (idle, muted) {
        assert_ne!(i.curve, m.curve);
    }
}

#[test]
fn remediate_color_lifts_low_contrast_foreground() {
    let bg = Srgb8::new(20, 23, 29);
    let low_fg = Srgb8::new(40, 46, 56);
    assert!(low_fg.contrast_ratio(bg) < 4.5);

    let fixed = remediate_color(low_fg, bg, 4.5);
    assert!(fixed.is_ok());
    if let Ok(color) = fixed {
        assert!(color.contrast_ratio(bg) >= 4.5);
    }

    let already_ok = remediate_color(Srgb8::new(240, 240, 240), bg, 4.5);
    assert_eq!(already_ok, Ok(Srgb8::new(240, 240, 240)));

    let invalid = remediate_color(low_fg, bg, 30.0);
    assert!(matches!(
        invalid,
        Err(ContrastSpecError::InvalidThreshold { .. })
    ));
}

#[test]
fn duplicate_registration_and_missing_token_errors_are_chinese() {
    let mut registry = ThemeRegistry::with_builtin_themes();
    let dark = registry.get(ThemeKind::DarkStudio).cloned();
    assert!(dark.is_ok());
    if let Ok(mut palette) = dark {
        let dup = registry.register(palette.clone());
        assert!(matches!(
            dup,
            Err(ContrastSpecError::DuplicateThemeRegistration { .. })
        ));
        if let Err(err) = dup {
            assert!(err.to_string().contains("禁止重复注册"));
        }

        palette.tokens.remove(&AutomationParameterKind::Pan);
        let mut custom_registry = ThemeRegistry::with_builtin_themes();
        let _ = palette.theme;
        assert!(matches!(
            custom_registry.register(palette),
            Err(ContrastSpecError::DuplicateThemeRegistration { .. })
        ));
    }

    let missing_theme_err = ContrastSpecError::ThemeNotFound {
        theme: ThemeKind::DarkStudio,
    };
    assert!(
        missing_theme_err
            .to_string()
            .contains("未找到指定的配色主题")
    );

    let missing_token_err = ContrastSpecError::MissingParameterToken {
        theme: ThemeKind::DarkStudio,
        parameter: AutomationParameterKind::Pan,
    };
    assert!(missing_token_err.to_string().contains("缺少自动化参数"));

    let missing_state_err = ContrastSpecError::MissingStateBoost {
        theme: ThemeKind::DarkStudio,
        state: LaneVisualState::Hover,
    };
    assert!(missing_state_err.to_string().contains("缺少泳道状态"));

    let req = ContrastTargetRole::CurveStroke.required_ratio(false, false);
    assert!((req - 3.0).abs() < 0.001);
}

#[test]
fn color_vision_simulation_and_distinguishability_audit() {
    let registry = ThemeRegistry::with_builtin_themes();
    let sample = Srgb8::new(220, 80, 60);
    assert_eq!(
        sample.simulate_color_vision(ColorVisionMode::Normal),
        sample
    );
    let protan = sample.simulate_color_vision(ColorVisionMode::Protanopia);
    let deutan = sample.simulate_color_vision(ColorVisionMode::Deuteranopia);
    let tritan = sample.simulate_color_vision(ColorVisionMode::Tritanopia);
    assert_ne!(protan, sample);
    assert_ne!(deutan, sample);
    assert_ne!(tritan, sample);

    for mode in [
        ColorVisionMode::Normal,
        ColorVisionMode::Protanopia,
        ColorVisionMode::Deuteranopia,
        ColorVisionMode::Tritanopia,
    ] {
        assert!(!mode.label_zh().is_empty());
    }

    let strict_err = registry.audit_color_vision_distinguishability(
        ThemeKind::DarkStudio,
        ColorVisionMode::Deuteranopia,
        900.0,
    );
    assert!(matches!(
        strict_err,
        Err(ContrastSpecError::PairwiseDistinguishabilityFailed { .. })
    ));
    if let Err(err) = strict_err {
        assert!(err.to_string().contains("色差距离"));
    }

    let lenient_ok = registry.audit_color_vision_distinguishability(
        ThemeKind::DarkStudio,
        ColorVisionMode::Normal,
        10.0,
    );
    assert!(lenient_ok.is_ok());
}
