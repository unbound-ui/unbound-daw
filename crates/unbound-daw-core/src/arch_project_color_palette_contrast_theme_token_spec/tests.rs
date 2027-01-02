use super::*;

#[test]
fn hex_parse_and_format_round_trip() {
    let rgb = ColorRgba::parse_hex("#1A2b3C");
    assert_eq!(rgb, Ok(ColorRgba::rgb(0x1A, 0x2B, 0x3C)));
    assert_eq!(rgb.map(ColorRgba::to_hex_rgb), Ok("#1A2B3C".to_string()));

    let rgba = ColorRgba::parse_hex("0f80ff80");
    assert_eq!(rgba, Ok(ColorRgba::rgba(0x0F, 0x80, 0xFF, 0x80)));
    assert_eq!(
        rgba.map(ColorRgba::to_hex_rgba),
        Ok("#0F80FF80".to_string())
    );

    let err = ColorRgba::parse_hex("#12345");
    assert!(err.is_err());
    assert!(
        err.err()
            .is_some_and(|e| e.to_string().contains("十六进制颜色格式无效"))
    );
}

#[test]
fn contrast_ratio_extremes_and_alpha_compositing() {
    let black = ColorRgba::rgb(0, 0, 0);
    let white = ColorRgba::rgb(255, 255, 255);
    let max_ratio = contrast_ratio(white, black);
    assert!(max_ratio.is_ok_and(|r| (r - 21.0).abs() < 1e-6));

    let same_ratio = contrast_ratio(black, black);
    assert!(same_ratio.is_ok_and(|r| (r - 1.0).abs() < 1e-6));

    let translucent = ColorRgba::rgba(255, 255, 255, 128);
    let blended = contrast_ratio(translucent, black);
    assert!(blended.is_ok_and(|r| r > 4.5 && r < 21.0));

    let bad_bg = contrast_ratio(white, translucent);
    assert!(
        bad_bg
            .err()
            .is_some_and(|e| e.to_string().contains("必须为完全不透明"))
    );
}

#[test]
fn wcag_level_classification_thresholds() {
    assert_eq!(WcagLevel::from_ratio(2.99), WcagLevel::Fail);
    assert_eq!(WcagLevel::from_ratio(3.0), WcagLevel::AaLarge);
    assert_eq!(WcagLevel::from_ratio(4.49), WcagLevel::AaLarge);
    assert_eq!(WcagLevel::from_ratio(4.5), WcagLevel::AaNormal);
    assert_eq!(WcagLevel::from_ratio(6.99), WcagLevel::AaNormal);
    assert_eq!(WcagLevel::from_ratio(7.0), WcagLevel::AaaNormal);
    assert_eq!(WcagLevel::AaaNormal.label_zh(), "AAA 正文");
}

#[test]
fn builtin_palettes_are_complete_and_compliant() {
    let matrix = default_daw_contrast_matrix();
    for variant in [
        ThemeVariant::Dark,
        ThemeVariant::Light,
        ThemeVariant::HighContrastDark,
        ThemeVariant::HighContrastLight,
    ] {
        let palette = builtin_palette(variant);
        assert!(palette.missing_roles().is_empty());
        let report = palette.audit_matrix(&matrix);
        assert!(
            report.is_ok_and(|r| r.is_compliant()),
            "主题 {} 应当全部通过默认对比度矩阵",
            variant.as_key()
        );
    }
}

#[test]
fn fallback_policy_switches_on_preference_or_failure() {
    let matrix = default_daw_contrast_matrix();
    let dark = default_dark_palette();

    let preferred_policy = HighContrastFallbackPolicy {
        prefer_high_contrast: true,
        auto_fallback_on_failure: true,
    };
    let preferred = preferred_policy.resolve_with_fallback(&dark, &matrix);
    assert!(preferred.is_ok_and(|res| {
        res.used_fallback
            && res.reason == FallbackReason::UserPreferredHighContrast
            && res.active_palette.variant == ThemeVariant::HighContrastDark
    }));

    let mut degraded = default_dark_palette();
    degraded.set(SemanticTokenRole::TextPrimary, ColorRgba::rgb(35, 38, 44));
    let auto_policy = HighContrastFallbackPolicy::default();
    let fallback = auto_policy.resolve_with_fallback(&degraded, &matrix);
    assert!(fallback.is_ok_and(|res| {
        res.used_fallback
            && res.reason == FallbackReason::ContrastAuditFailed
            && res.active_palette.variant == ThemeVariant::HighContrastDark
            && res.active_report.is_compliant()
    }));
}

#[test]
fn fallback_policy_detects_missing_token_and_chinese_error() {
    let mut light = default_light_palette();
    light.tokens.remove(&SemanticTokenRole::FocusRing);
    let err = light.get(SemanticTokenRole::FocusRing);
    assert!(
        err.err()
            .is_some_and(|e| e.to_string().contains("调色板缺少必需语义令牌"))
    );

    let matrix = default_daw_contrast_matrix();
    let bad_req = ContrastRequirement::new(
        SemanticTokenRole::TextPrimary,
        SemanticTokenRole::PanelSurface,
        TokenTargetKind::NormalText,
        25.0,
    );
    assert!(
        bad_req
            .err()
            .is_some_and(|e| e.to_string().contains("对比度阈值非法"))
    );

    let dark = default_dark_palette();
    let mut missing = dark;
    missing.tokens.remove(&SemanticTokenRole::Playhead);
    let report = missing.audit_matrix(&matrix);
    assert!(report.is_err());
}

#[test]
fn repair_foreground_lifts_and_darkens_to_target_ratio() {
    let dark_bg = ColorRgba::rgb(24, 24, 28);
    let low_fg_dark = ColorRgba::rgb(64, 64, 70);
    let repaired_light = repair_foreground_for_contrast(low_fg_dark, dark_bg, 4.5);
    assert!(
        repaired_light
            .and_then(|fg| contrast_ratio(fg, dark_bg))
            .is_ok_and(|r| r >= 4.5)
    );

    let light_bg = ColorRgba::rgb(248, 248, 250);
    let low_fg_light = ColorRgba::rgb(200, 200, 206);
    let repaired_dark = repair_foreground_for_contrast(low_fg_light, light_bg, 7.0);
    assert!(
        repaired_dark
            .and_then(|fg| contrast_ratio(fg, light_bg))
            .is_ok_and(|r| r >= 7.0)
    );
}

#[test]
fn palette_fingerprint_is_deterministic_and_sensitive() {
    let a = default_dark_palette();
    let b = default_dark_palette();
    assert_eq!(a.fingerprint(), b.fingerprint());

    let mut c = default_dark_palette();
    c.set(SemanticTokenRole::Playhead, ColorRgba::rgb(255, 180, 90));
    assert_ne!(a.fingerprint(), c.fingerprint());
}
