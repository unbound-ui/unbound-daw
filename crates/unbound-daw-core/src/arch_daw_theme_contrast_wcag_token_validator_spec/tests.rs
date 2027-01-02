use super::{
    ColorToken, ContrastPairRule, RgbaColor, ThemeContrastValidator, ThemePaletteSpec,
    ThemePolarity, TokenUsageKind, ValidatorError, WcagLevel, WcagTargetLevel,
};

fn build_sample_dark_theme() -> ThemePaletteSpec {
    let mut spec = ThemePaletteSpec::new(
        "unbound-studio-dark",
        "暗黑母带工作台",
        ThemePolarity::Dark,
        RgbaColor::from_rgb(18, 20, 24),
    );
    let _ = spec.insert_token(ColorToken {
        token_id: "surface.panel".to_string(),
        role: "面板主背景".to_string(),
        color: RgbaColor::from_rgb(24, 27, 33),
        allow_alpha: false,
    });
    let _ = spec.insert_token(ColorToken {
        token_id: "text.primary".to_string(),
        role: "主文本".to_string(),
        color: RgbaColor::from_rgb(235, 238, 245),
        allow_alpha: false,
    });
    let _ = spec.insert_token(ColorToken {
        token_id: "text.muted".to_string(),
        role: "辅助说明文本".to_string(),
        color: RgbaColor::from_rgb(160, 170, 185),
        allow_alpha: false,
    });
    let _ = spec.insert_token(ColorToken {
        token_id: "meter.clip".to_string(),
        role: "电平表削波告警".to_string(),
        color: RgbaColor::from_rgb(255, 102, 102),
        allow_alpha: false,
    });
    let _ = spec.insert_token(ColorToken {
        token_id: "focus.ring".to_string(),
        role: "键盘焦点环".to_string(),
        color: RgbaColor::from_rgb(80, 180, 255),
        allow_alpha: false,
    });
    let _ = spec.insert_token(ColorToken {
        token_id: "border.divider".to_string(),
        role: "装饰分隔线".to_string(),
        color: RgbaColor::from_rgb(42, 46, 54),
        allow_alpha: false,
    });

    let _ = spec.insert_rule(ContrastPairRule {
        rule_id: "rule.text.primary".to_string(),
        foreground_token: "text.primary".to_string(),
        background_token: "surface.panel".to_string(),
        usage: TokenUsageKind::NormalText,
        target_level: WcagTargetLevel::Aaa,
    });
    let _ = spec.insert_rule(ContrastPairRule {
        rule_id: "rule.text.muted".to_string(),
        foreground_token: "text.muted".to_string(),
        background_token: "surface.panel".to_string(),
        usage: TokenUsageKind::NormalText,
        target_level: WcagTargetLevel::Aa,
    });
    let _ = spec.insert_rule(ContrastPairRule {
        rule_id: "rule.meter.clip".to_string(),
        foreground_token: "meter.clip".to_string(),
        background_token: "surface.panel".to_string(),
        usage: TokenUsageKind::MeterCritical,
        target_level: WcagTargetLevel::Aaa,
    });
    let _ = spec.insert_rule(ContrastPairRule {
        rule_id: "rule.focus.ring".to_string(),
        foreground_token: "focus.ring".to_string(),
        background_token: "surface.panel".to_string(),
        usage: TokenUsageKind::FocusIndicator,
        target_level: WcagTargetLevel::Aa,
    });
    let _ = spec.insert_rule(ContrastPairRule {
        rule_id: "rule.border.divider".to_string(),
        foreground_token: "border.divider".to_string(),
        background_token: "surface.panel".to_string(),
        usage: TokenUsageKind::Decorative,
        target_level: WcagTargetLevel::Aa,
    });
    spec
}

#[test]
fn hex_parsing_and_formatting_round_trip() {
    let short = RgbaColor::from_hex("#f0a");
    assert_eq!(short, Ok(RgbaColor::from_rgb(255, 0, 170)));
    let full = RgbaColor::from_hex("#123456");
    assert_eq!(full, Ok(RgbaColor::from_rgb(18, 52, 86)));
    let with_alpha = RgbaColor::from_hex("#12345680");
    assert_eq!(with_alpha, Ok(RgbaColor::from_rgba(18, 52, 86, 128)));
    if let Ok(color) = with_alpha {
        assert_eq!(color.to_hex_rgb(), "#123456");
        assert_eq!(color.to_hex_rgba(), "#12345680");
    }
    let invalid = RgbaColor::from_hex("123456");
    assert!(matches!(invalid, Err(ValidatorError::InvalidHexColor(_))));
    if let Err(err) = invalid {
        assert!(err.to_string().contains("无效的十六进制颜色值"));
    }
    let bad_len = RgbaColor::from_hex("#1234");
    assert!(matches!(bad_len, Err(ValidatorError::InvalidHexColor(_))));
}

#[test]
fn luminance_and_contrast_ratio_match_wcag_reference() {
    let black = RgbaColor::from_rgb(0, 0, 0);
    let white = RgbaColor::from_rgb(255, 255, 255);
    assert!(black.relative_luminance().abs() < 1e-6);
    assert!((white.relative_luminance() - 1.0).abs() < 1e-6);
    let max_ratio = black.contrast_ratio_against(white);
    assert!((max_ratio - 21.0).abs() < 1e-4);
    let same_ratio = white.contrast_ratio_against(white);
    assert!((same_ratio - 1.0).abs() < 1e-4);
}

#[test]
fn dark_theme_passes_wcag_validation() {
    let spec = build_sample_dark_theme();
    let validator = ThemeContrastValidator::default();
    let report = validator.validate(&spec);
    assert!(report.is_ok());
    if let Ok(report) = report {
        assert!(report.is_compliant());
        assert_eq!(report.total_rules, 5);
        assert_eq!(report.passed_rules, 5);
        assert_eq!(report.failed_rules, 0);
        assert_eq!(report.decorative_rules, 1);
        assert!(report.minimum_ratio >= 4.5);
        assert!(report.failures.is_empty());
        assert_eq!(report.polarity, ThemePolarity::Dark);
        assert_eq!(report.theme_id, "unbound-studio-dark");
    }
}

#[test]
fn failing_rule_reports_chinese_diagnostic_and_suggestion() {
    let mut spec = ThemePaletteSpec::new(
        "low-contrast",
        "低对比度测试主题",
        ThemePolarity::Dark,
        RgbaColor::from_rgb(16, 16, 16),
    );
    let _ = spec.insert_token(ColorToken {
        token_id: "bg".to_string(),
        role: "背景".to_string(),
        color: RgbaColor::from_rgb(32, 32, 32),
        allow_alpha: false,
    });
    let _ = spec.insert_token(ColorToken {
        token_id: "fg".to_string(),
        role: "前景".to_string(),
        color: RgbaColor::from_rgb(60, 60, 60),
        allow_alpha: false,
    });
    let _ = spec.insert_rule(ContrastPairRule {
        rule_id: "r1".to_string(),
        foreground_token: "fg".to_string(),
        background_token: "bg".to_string(),
        usage: TokenUsageKind::NormalText,
        target_level: WcagTargetLevel::Aa,
    });
    let validator = ThemeContrastValidator::new().with_minimum_rules(1);
    let report = validator.validate(&spec);
    assert!(report.is_ok());
    if let Ok(report) = report {
        assert!(!report.is_compliant());
        assert_eq!(report.failed_rules, 1);
        assert_eq!(report.failures.len(), 1);
        assert!(report.failures[0].contains("未通过对比度校验"));
        if let Some(outcome) = report.outcomes.get("r1") {
            assert_eq!(outcome.achieved_level, WcagLevel::Fail);
            assert!(outcome.suggested_foreground.is_some());
            if let Some(suggested) = outcome.suggested_foreground {
                assert!(suggested.contrast_ratio_against(outcome.effective_background) >= 4.5);
            }
        }
    }
}

#[test]
fn validation_handles_alpha_and_strict_mode() {
    let mut spec = ThemePaletteSpec::new(
        "alpha-theme",
        "透明通道测试主题",
        ThemePolarity::Light,
        RgbaColor::from_rgb(255, 255, 255),
    );
    let _ = spec.insert_token(ColorToken {
        token_id: "bg".to_string(),
        role: "亮色背景".to_string(),
        color: RgbaColor::from_rgb(245, 245, 245),
        allow_alpha: false,
    });
    let _ = spec.insert_token(ColorToken {
        token_id: "fg".to_string(),
        role: "半透明文本".to_string(),
        color: RgbaColor::from_rgba(0, 0, 0, 200),
        allow_alpha: true,
    });
    let _ = spec.insert_rule(ContrastPairRule {
        rule_id: "alpha.text".to_string(),
        foreground_token: "fg".to_string(),
        background_token: "bg".to_string(),
        usage: TokenUsageKind::LargeText,
        target_level: WcagTargetLevel::Aa,
    });

    let lenient = ThemeContrastValidator::new();
    let lenient_report = lenient.validate(&spec);
    assert!(lenient_report.is_ok());

    let strict = ThemeContrastValidator::new().with_strict_alpha(true);
    let strict_report = strict.validate(&spec);
    assert!(matches!(
        strict_report,
        Err(ValidatorError::DisallowedAlphaToken { .. })
    ));
    if let Err(err) = strict_report {
        assert!(err.to_string().contains("半透明通道"));
    }
}

#[test]
fn error_variants_emit_simplified_chinese_messages() {
    let errors = [
        ValidatorError::EmptyThemeId,
        ValidatorError::EmptyDisplayName,
        ValidatorError::InvalidHexColor("#xyz".to_string()),
        ValidatorError::EmptyTokenId,
        ValidatorError::DuplicateTokenId("tok".to_string()),
        ValidatorError::EmptyRuleId,
        ValidatorError::DuplicateRuleId("r".to_string()),
        ValidatorError::MissingForegroundToken {
            rule_id: "r1".to_string(),
            token_id: "fg".to_string(),
        },
        ValidatorError::MissingBackgroundToken {
            rule_id: "r1".to_string(),
            token_id: "bg".to_string(),
        },
        ValidatorError::TransparentBackdropNotAllowed,
        ValidatorError::InsufficientRuleCount {
            actual: 0,
            minimum: 1,
        },
        ValidatorError::DisallowedAlphaToken {
            token_id: "fg".to_string(),
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|ch| ch > '\u{4e00}' && ch < '\u{9fff}'));
    }
}

#[test]
fn polarity_and_unused_tokens_and_thresholds() {
    let mut spec = build_sample_dark_theme();
    let _ = spec.insert_token(ColorToken {
        token_id: "unused.badge".to_string(),
        role: "未使用令牌".to_string(),
        color: RgbaColor::from_rgb(100, 120, 140),
        allow_alpha: false,
    });
    let unused = ThemeContrastValidator::collect_unused_tokens(&spec);
    assert!(unused.contains("unused.badge"));
    assert!(!unused.contains("text.primary"));

    let consistent = ThemeContrastValidator::compute_polarity_consistency(&spec, "surface.panel");
    assert_eq!(consistent, Ok(true));

    assert!(
        (ThemeContrastValidator::required_ratio(TokenUsageKind::UiComponent, WcagTargetLevel::Aa)
            - 3.0)
            .abs()
            < 1e-6
    );
    assert!(
        (ThemeContrastValidator::required_ratio(TokenUsageKind::NormalText, WcagTargetLevel::Aaa)
            - 7.0)
            .abs()
            < 1e-6
    );
    assert_eq!(
        ThemeContrastValidator::classify_level(3.5, TokenUsageKind::NormalText),
        WcagLevel::AaLarge
    );
    assert_eq!(
        ThemeContrastValidator::classify_level(4.8, TokenUsageKind::UiComponent),
        WcagLevel::Aa
    );
    assert_eq!(
        ThemeContrastValidator::classify_level(1.2, TokenUsageKind::Decorative),
        WcagLevel::Aaa
    );
}
