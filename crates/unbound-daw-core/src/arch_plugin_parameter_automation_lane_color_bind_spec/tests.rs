use super::*;

fn sample_request(
    lane_id: &str,
    track_id: &str,
    plugin_id: &str,
    param_id: &str,
    category: ParameterCategory,
) -> LaneBindRequest {
    LaneBindRequest {
        lane_id: lane_id.to_string(),
        track_id: track_id.to_string(),
        plugin_id: plugin_id.to_string(),
        param_id: param_id.to_string(),
        category,
        track_color: None,
        plugin_suggested_color: None,
    }
}

#[test]
fn hex_roundtrip_and_invalid_rejected() {
    let parsed = RgbColor::parse_hex("#4CAFF0").ok();
    assert_eq!(parsed, Some(RgbColor::from_rgb(76, 175, 240)));
    assert_eq!(RgbColor::from_rgb(76, 175, 240).to_hex_string(), "#4CAFF0");
    assert!(matches!(
        RgbColor::parse_hex("12345"),
        Err(LaneColorBindError::InvalidHexFormat { .. })
    ));
    assert!(matches!(
        RgbColor::parse_hex("#ZZZZZZ"),
        Err(LaneColorBindError::InvalidHexFormat { .. })
    ));
}

#[test]
fn contrast_auto_shift_raises_dark_foreground_on_dark_bg() {
    let bg = ThemePolarity::Dark.default_background();
    let too_dark = RgbColor::from_rgb(36, 40, 48);
    assert!(too_dark.contrast_ratio_milli(bg) < 3000);
    let (shifted, changed) = too_dark.adjust_for_contrast(bg, 3000);
    assert!(changed);
    assert!(shifted.contrast_ratio_milli(bg) >= 3000);
}

#[test]
fn rule_specificity_and_locking() {
    let policy = ColorBindPolicy::default_for_polarity(ThemePolarity::Dark);
    let mut registry = match ColorBindRegistry::new(policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let global_rule = LaneColorBindRule {
        rule_id: "r_global".to_string(),
        scope: ColorBindScope::GlobalDefault,
        category: Some(ParameterCategory::Gain),
        preferred_color: RgbColor::from_rgb(100, 200, 240),
        source: BindingSource::CategoryDefault,
        locked: false,
        allow_contrast_auto_shift: true,
    };
    let param_rule = LaneColorBindRule {
        rule_id: "r_param".to_string(),
        scope: ColorBindScope::ParameterScoped {
            plugin_id: "eq_pro".to_string(),
            param_id: "band1_gain".to_string(),
        },
        category: Some(ParameterCategory::Gain),
        preferred_color: RgbColor::from_rgb(245, 160, 60),
        source: BindingSource::UserExplicit,
        locked: true,
        allow_contrast_auto_shift: true,
    };
    assert!(registry.register_rule(global_rule).is_ok());
    assert!(registry.register_rule(param_rule).is_ok());

    let req = sample_request(
        "lane_1",
        "trk_1",
        "eq_pro",
        "band1_gain",
        ParameterCategory::Gain,
    );
    let res = match registry.resolve_lane(&req) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(res.matched_rule_id.as_deref(), Some("r_param"));
    assert_eq!(res.source, BindingSource::UserExplicit);
    assert!(res.locked);

    let overwrite = registry.resolve_lane(&req);
    assert!(matches!(
        overwrite,
        Err(LaneColorBindError::LockedBindingOverwrite { .. })
    ));
}

#[test]
fn collision_resolution_and_accessibility_audit() {
    let policy = ColorBindPolicy::default_for_polarity(ThemePolarity::Dark);
    let mut registry = match ColorBindRegistry::new(policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };

    let req1 = sample_request(
        "lane_a",
        "trk_mix",
        "comp",
        "thresh",
        ParameterCategory::Dynamics,
    );
    let req2 = sample_request(
        "lane_b",
        "trk_mix",
        "comp",
        "ratio",
        ParameterCategory::Dynamics,
    );
    let req3 = sample_request(
        "lane_c",
        "trk_mix",
        "eq",
        "freq",
        ParameterCategory::FilterFrequency,
    );

    let report = match registry.resolve_batch(&[req1, req2, req3]) {
        Ok(rep) => rep,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(report.resolutions.len(), 3);
    assert!(report.collision_resolved_count >= 1);
    assert_ne!(
        report.resolutions[0].resolved_spec.base_color,
        report.resolutions[1].resolved_spec.base_color
    );
    assert!(report.accessibility_issues.is_empty());
    assert_ne!(report.digest, 0);
}

#[test]
fn policy_rebind_switches_theme_and_keeps_contrast() {
    let dark = ColorBindPolicy::default_for_polarity(ThemePolarity::Dark);
    let mut registry = match ColorBindRegistry::new(dark) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let reqs = [
        sample_request(
            "lane_1",
            "trk_1",
            "synth",
            "cutoff",
            ParameterCategory::FilterFrequency,
        ),
        sample_request(
            "lane_2",
            "trk_1",
            "synth",
            "res",
            ParameterCategory::FilterResonance,
        ),
    ];
    assert!(registry.resolve_batch(&reqs).is_ok());

    let light = ColorBindPolicy::default_for_polarity(ThemePolarity::HighContrastLight);
    let rebound = match registry.rebind_all_for_policy(light, &reqs) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    assert_eq!(rebound.resolutions.len(), 2);
    for item in rebound.resolutions {
        assert!(item.contrast_ratio_milli >= 3000);
    }
}

#[test]
fn insufficient_contrast_without_auto_shift_returns_chinese_error() {
    let policy = ColorBindPolicy::default_for_polarity(ThemePolarity::Dark);
    let mut registry = match ColorBindRegistry::new(policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let strict_rule = LaneColorBindRule {
        rule_id: "strict_dark".to_string(),
        scope: ColorBindScope::GlobalDefault,
        category: Some(ParameterCategory::Custom),
        preferred_color: RgbColor::from_rgb(30, 32, 36),
        source: BindingSource::UserExplicit,
        locked: false,
        allow_contrast_auto_shift: false,
    };
    assert!(registry.register_rule(strict_rule).is_ok());
    let req = sample_request("lane_x", "trk_x", "fx", "mode", ParameterCategory::Custom);
    let err = registry.resolve_lane(&req).err();
    match err {
        Some(e) => {
            assert!(e.to_string().contains("对比度不足"));
        }
        None => assert!(false, "预期返回对比度不足错误"),
    }
}

#[test]
fn deterministic_color_and_unbind_cleanup() {
    let policy = ColorBindPolicy::default_for_polarity(ThemePolarity::Dark);
    let c1 = deterministic_color_from_key("trk::plug::param", &policy.fallback_palette).ok();
    let c2 = deterministic_color_from_key("trk::plug::param", &policy.fallback_palette).ok();
    assert_eq!(c1, c2);

    let mut registry = match ColorBindRegistry::new(policy) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "{err}");
            return;
        }
    };
    let req = sample_request(
        "lane_u",
        "trk_u",
        "delay",
        "mix",
        ParameterCategory::TimeAndDelay,
    );
    let key = req.canonical_key();
    assert!(registry.resolve_lane(&req).is_ok());
    assert_eq!(registry.binding_count(), 1);
    assert!(registry.get_binding(&key).is_some());
    assert!(registry.unbind_lane(&key).is_ok());
    assert_eq!(registry.binding_count(), 0);
    assert!(matches!(
        registry.unbind_lane(&key),
        Err(LaneColorBindError::BindingNotFound { .. })
    ));
}
