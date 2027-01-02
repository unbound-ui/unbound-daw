use super::{
    AutoLabelColorRule, AutoLabelRuleSet, BusColorNode, BusNodeKind, ColorHierarchyError,
    ColorInheritancePolicy, ColorSourceKind, HierarchyConfig, LabelMatchMode, RgbColor,
    StemBusColorHierarchyEngine, StemCategory, build_standard_category_defaults,
    build_standard_daw_rule_set,
};

#[test]
fn hex_parse_and_format_roundtrip() {
    let parsed = RgbColor::parse_hex("#1a2b3c");
    assert_eq!(parsed, Ok(RgbColor::new(0x1A, 0x2B, 0x3C)));
    assert_eq!(RgbColor::new(0x1A, 0x2B, 0x3C).to_hex_string(), "#1A2B3C");
    assert_eq!(
        RgbColor::parse_hex("ff00aa"),
        Ok(RgbColor::new(0xFF, 0x00, 0xAA))
    );
    assert!(matches!(
        RgbColor::parse_hex("#12345"),
        Err(ColorHierarchyError::InvalidHexColor(_))
    ));
    assert!(matches!(
        RgbColor::parse_hex("#ZZZZZZ"),
        Err(ColorHierarchyError::InvalidHexColor(_))
    ));
}

#[test]
fn contrast_and_foreground_selection() {
    let dark = RgbColor::new(15, 20, 28);
    let light = RgbColor::new(245, 245, 240);
    assert_eq!(
        dark.pick_readable_foreground(),
        RgbColor::new(255, 255, 255)
    );
    assert_eq!(light.pick_readable_foreground(), RgbColor::new(0, 0, 0));
    assert!(dark.contrast_ratio(RgbColor::new(255, 255, 255)) > 15.0);
    assert!(light.contrast_ratio(RgbColor::new(0, 0, 0)) > 15.0);
}

#[test]
fn blend_brightness_and_depth_tint_behave_deterministically() {
    let base = RgbColor::new(100, 100, 100);
    assert_eq!(
        base.blend_with(RgbColor::new(200, 200, 200), 0.5),
        RgbColor::new(150, 150, 150)
    );
    assert_eq!(base.adjust_brightness(20), RgbColor::new(120, 120, 120));
    assert_eq!(base.adjust_brightness(-50), RgbColor::new(50, 50, 50));
    assert_eq!(base.with_hierarchy_depth_tint(0, 10), base);
    assert_ne!(base.with_hierarchy_depth_tint(2, 8), base);
}

#[test]
fn detects_missing_parent_duplicate_empty_and_cycle() {
    let mut engine = StemBusColorHierarchyEngine::with_default_spec();
    assert_eq!(
        engine.register_node(BusColorNode::new("   ", "空编号", BusNodeKind::Track)),
        Err(ColorHierarchyError::EmptyNodeId)
    );
    assert!(
        engine
            .register_node(BusColorNode::new(
                "master",
                "总输出",
                BusNodeKind::MasterBus
            ))
            .is_ok()
    );
    assert_eq!(
        engine.register_node(BusColorNode::new("master", "重复", BusNodeKind::MasterBus)),
        Err(ColorHierarchyError::DuplicateNodeId("master".to_string()))
    );
    assert!(
        engine
            .register_node(
                BusColorNode::new("orphan", "孤立轨道", BusNodeKind::Track)
                    .with_parent("missing_bus")
            )
            .is_ok()
    );
    assert!(matches!(
        engine.resolve_all(),
        Err(ColorHierarchyError::MissingParent { .. })
    ));

    let mut cycle_engine = StemBusColorHierarchyEngine::with_default_spec();
    assert!(
        cycle_engine
            .register_node(BusColorNode::new("a", "甲", BusNodeKind::StemGroupBus).with_parent("c"))
            .is_ok()
    );
    assert!(
        cycle_engine
            .register_node(BusColorNode::new("b", "乙", BusNodeKind::SubBus).with_parent("a"))
            .is_ok()
    );
    assert!(
        cycle_engine
            .register_node(BusColorNode::new("c", "丙", BusNodeKind::SubBus).with_parent("b"))
            .is_ok()
    );
    assert!(matches!(
        cycle_engine.resolve_all(),
        Err(ColorHierarchyError::CycleDetected(_))
    ));
}

#[test]
fn enforces_max_depth_limit() {
    let config = HierarchyConfig {
        max_depth: 2,
        ..HierarchyConfig::default()
    };
    let mut engine = StemBusColorHierarchyEngine::new(config).ok();
    assert!(engine.is_some());
    if let Some(ref mut eng) = engine {
        assert!(
            eng.register_node(BusColorNode::new("n0", "根", BusNodeKind::MasterBus))
                .is_ok()
        );
        assert!(
            eng.register_node(
                BusColorNode::new("n1", "一级", BusNodeKind::StemGroupBus).with_parent("n0")
            )
            .is_ok()
        );
        assert!(
            eng.register_node(
                BusColorNode::new("n2", "二级", BusNodeKind::SubBus).with_parent("n1")
            )
            .is_ok()
        );
        assert!(
            eng.register_node(
                BusColorNode::new("n3", "三级", BusNodeKind::Track).with_parent("n2")
            )
            .is_ok()
        );
        assert!(matches!(
            eng.resolve_all(),
            Err(ColorHierarchyError::MaxDepthExceeded { .. })
        ));
    }
}

#[test]
fn explicit_override_and_inheritance_policies_work() {
    let mut engine = StemBusColorHierarchyEngine::with_default_spec();
    let parent_color = RgbColor::new(40, 120, 200);
    let override_color = RgbColor::new(250, 80, 30);

    assert!(
        engine
            .register_node(
                BusColorNode::new("stem_drums", "Drum Stem", BusNodeKind::StemGroupBus)
                    .with_explicit_color(parent_color)
                    .with_category(StemCategory::Drums)
            )
            .is_ok()
    );
    assert!(
        engine
            .register_node(
                BusColorNode::new("trk_strict", "Room Mic", BusNodeKind::Track)
                    .with_parent("stem_drums")
                    .with_policy(ColorInheritancePolicy::StrictInherit)
            )
            .is_ok()
    );
    assert!(
        engine
            .register_node(
                BusColorNode::new("trk_tint", "Overhead", BusNodeKind::Track)
                    .with_parent("stem_drums")
                    .with_policy(ColorInheritancePolicy::InheritWithDepthTint)
            )
            .is_ok()
    );
    assert!(
        engine
            .register_node(
                BusColorNode::new("trk_auto", "Kick In", BusNodeKind::Track)
                    .with_parent("stem_drums")
                    .with_policy(ColorInheritancePolicy::PreferAutoLabelRule)
            )
            .is_ok()
    );
    assert!(
        engine
            .register_node(
                BusColorNode::new("trk_explicit", "Snare Top", BusNodeKind::Track)
                    .with_parent("stem_drums")
                    .with_explicit_color(override_color)
            )
            .is_ok()
    );

    let report = engine.resolve_all();
    assert!(report.is_ok());
    if let Ok(rep) = report {
        let strict = rep.resolved.get("trk_strict");
        assert_eq!(strict.map(|s| s.effective_color), Some(parent_color));
        assert_eq!(
            strict.map(|s| s.source),
            Some(ColorSourceKind::InheritedFromParent)
        );

        let tint = rep.resolved.get("trk_tint");
        assert_ne!(tint.map(|s| s.effective_color), Some(parent_color));
        assert_eq!(
            tint.map(|s| s.source),
            Some(ColorSourceKind::InheritedFromParent)
        );

        let auto_node = rep.resolved.get("trk_auto");
        assert_eq!(
            auto_node.map(|s| s.source),
            Some(ColorSourceKind::AutoLabelRule)
        );
        assert_eq!(
            auto_node.and_then(|s| s.matched_rule_id.as_deref()),
            Some("rule_drum_kick_en")
        );

        let explicit = rep.resolved.get("trk_explicit");
        assert_eq!(explicit.map(|s| s.effective_color), Some(override_color));
        assert_eq!(
            explicit.map(|s| s.source),
            Some(ColorSourceKind::ExplicitOverride)
        );
        assert_eq!(rep.max_observed_depth, 1);
    }
}

#[test]
fn auto_label_rule_match_modes_priority_and_kind_filter() {
    let mut set = AutoLabelRuleSet::new();
    let r_exact = AutoLabelColorRule::new(
        "a_exact",
        10,
        LabelMatchMode::ExactIgnoreCase,
        "Piano",
        RgbColor::new(10, 20, 30),
    );
    let r_prefix = AutoLabelColorRule::new(
        "b_prefix",
        50,
        LabelMatchMode::PrefixIgnoreCase,
        "VOX",
        RgbColor::new(200, 10, 50),
    )
    .with_kind(BusNodeKind::Track);
    let r_suffix = AutoLabelColorRule::new(
        "c_suffix",
        30,
        LabelMatchMode::SuffixIgnoreCase,
        "BUS",
        RgbColor::new(50, 100, 150),
    );
    let r_tag = AutoLabelColorRule::new(
        "d_tag",
        90,
        LabelMatchMode::ExactTag,
        "soloist",
        RgbColor::new(255, 215, 0),
    );
    let r_tie = AutoLabelColorRule::new(
        "a_tie",
        90,
        LabelMatchMode::ExactTag,
        "soloist",
        RgbColor::new(255, 200, 0),
    );

    assert!(set.upsert_rule(r_exact).is_ok());
    assert!(set.upsert_rule(r_prefix).is_ok());
    assert!(set.upsert_rule(r_suffix).is_ok());
    assert!(set.upsert_rule(r_tag).is_ok());
    assert!(set.upsert_rule(r_tie).is_ok());

    let piano = BusColorNode::new("n1", "piano", BusNodeKind::Track);
    assert_eq!(
        set.match_node(&piano).map(|r| r.rule_id.as_str()),
        Some("a_exact")
    );

    let vox_bus = BusColorNode::new("n2", "VOX BUS", BusNodeKind::StemGroupBus);
    assert_eq!(
        set.match_node(&vox_bus).map(|r| r.rule_id.as_str()),
        Some("c_suffix")
    );

    let vox_track = BusColorNode::new("n3", "VOX Lead", BusNodeKind::Track);
    assert_eq!(
        set.match_node(&vox_track).map(|r| r.rule_id.as_str()),
        Some("b_prefix")
    );

    let tagged = BusColorNode::new("n4", "Cello", BusNodeKind::Track).with_tag("Soloist");
    assert_eq!(
        set.match_node(&tagged).map(|r| r.rule_id.as_str()),
        Some("a_tie")
    );

    assert!(set.set_rule_enabled("a_tie", false).is_ok());
    assert_eq!(
        set.match_node(&tagged).map(|r| r.rule_id.as_str()),
        Some("d_tag")
    );
}

#[test]
fn category_defaults_and_fallback_color() {
    let mut engine = StemBusColorHierarchyEngine::with_default_spec();
    assert!(
        engine
            .register_node(
                BusColorNode::new("cat_only", "未匹配分类轨道", BusNodeKind::Track)
                    .with_category(StemCategory::Strings)
            )
            .is_ok()
    );
    assert!(
        engine
            .register_node(BusColorNode::new("plain", "神秘轨道", BusNodeKind::Track))
            .is_ok()
    );

    let defaults = build_standard_category_defaults();
    let report = engine.resolve_all();
    assert!(report.is_ok());
    if let Ok(rep) = report {
        let cat_node = rep.resolved.get("cat_only");
        assert_eq!(
            cat_node.map(|n| n.source),
            Some(ColorSourceKind::InheritedFromCategoryDefault)
        );
        assert_eq!(
            cat_node.map(|n| n.effective_color),
            defaults.get(&StemCategory::Strings).copied()
        );

        let plain_node = rep.resolved.get("plain");
        assert_eq!(
            plain_node.map(|n| n.source),
            Some(ColorSourceKind::FallbackMasterDefault)
        );
        assert_eq!(
            plain_node.map(|n| n.effective_color),
            Some(engine.config().fallback_color)
        );
    }
}

#[test]
fn subtree_propagate_and_clear_respect_locks() {
    let mut engine = StemBusColorHierarchyEngine::with_default_spec();
    assert!(
        engine
            .register_node(BusColorNode::new(
                "root",
                "根总线",
                BusNodeKind::StemGroupBus
            ))
            .is_ok()
    );
    assert!(
        engine
            .register_node(
                BusColorNode::new("child_free", "子轨道甲", BusNodeKind::Track).with_parent("root")
            )
            .is_ok()
    );
    assert!(
        engine
            .register_node(
                BusColorNode::new("child_locked", "子轨道乙", BusNodeKind::Track)
                    .with_parent("root")
                    .with_explicit_color(RgbColor::new(11, 22, 33))
                    .with_locked(true)
            )
            .is_ok()
    );

    let target = RgbColor::new(77, 88, 99);
    let updated = engine.propagate_override_to_descendants("root", target, true);
    assert_eq!(
        updated,
        Ok(vec!["root".to_string(), "child_free".to_string()])
    );
    assert_eq!(
        engine.update_node_explicit_color("child_locked", Some(target)),
        Err(ColorHierarchyError::LockedNodeOverride(
            "child_locked".to_string()
        ))
    );

    let cleared = engine.clear_explicit_colors_for_subtree("root", true);
    assert_eq!(
        cleared,
        Ok(vec!["root".to_string(), "child_free".to_string()])
    );
    assert_eq!(
        engine
            .resolve_node("child_locked")
            .map(|n| n.effective_color),
        Ok(RgbColor::new(11, 22, 33))
    );
}

#[test]
fn standard_daw_rule_set_matches_chinese_and_english_stems() {
    let set = build_standard_daw_rule_set();
    assert!(!set.is_empty());
    let cases = [
        ("底鼓 Bus", "rule_drum_zh"),
        ("贝斯合成器", "rule_bass_zh"),
        ("主唱干声", "rule_vocal_lead_zh"),
        ("FX Riser 01", "rule_fx_prefix"),
    ];
    for (label, expected_rule) in cases {
        let node = BusColorNode::new("tmp", label, BusNodeKind::Track);
        assert_eq!(
            set.match_node(&node).map(|r| r.rule_id.as_str()),
            Some(expected_rule)
        );
    }
}

#[test]
fn error_messages_are_simplified_chinese_and_preview_works() {
    let err = ColorHierarchyError::MissingParent {
        node_id: "t1".to_string(),
        parent_id: "b1".to_string(),
    };
    let text = err.to_string();
    assert!(text.contains("不存在"));

    let mut engine = StemBusColorHierarchyEngine::with_default_spec();
    assert!(
        engine
            .register_node(BusColorNode::new("v1", "主唱", BusNodeKind::Track))
            .is_ok()
    );
    let preview = engine.preview_auto_label_matches();
    assert_eq!(
        preview.get("v1").and_then(|x| x.as_deref()),
        Some("rule_vocal_lead_zh")
    );
}

#[test]
fn config_validation_and_contrast_audit() {
    let bad_cfg = HierarchyConfig {
        max_depth: 0,
        ..HierarchyConfig::default()
    };
    assert!(matches!(
        StemBusColorHierarchyEngine::new(bad_cfg),
        Err(ColorHierarchyError::InvalidConfig(_))
    ));

    let mut engine = StemBusColorHierarchyEngine::with_default_spec();
    assert!(
        engine
            .register_node(
                BusColorNode::new("mid_gray", "灰阶轨道", BusNodeKind::Track)
                    .with_explicit_color(RgbColor::new(128, 128, 128))
            )
            .is_ok()
    );
    let failures = engine.audit_contrast_failures();
    assert!(failures.is_ok());
}
