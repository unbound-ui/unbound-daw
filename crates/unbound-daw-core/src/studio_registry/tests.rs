use std::collections::BTreeSet;

use super::{
    BUILTIN_STUDIO_COUNT, MIN_COMMERCIAL_CATALOG_CAPACITY, StudioCategory, StudioId,
    StudioMetadata, StudioQuery, StudioRegistry, StudioRegistryError, StudioThemeCompatibility,
    StudioThemeVariant, ViewportContract,
};

#[test]
fn builtin_catalog_has_at_least_64_unique_studios_and_supports_all_four_themes() {
    let registry = match StudioRegistry::with_builtin_catalog() {
        Ok(reg) => reg,
        Err(err) => panic!("builtin catalog failed: {err}"),
    };
    assert!(registry.len() >= MIN_COMMERCIAL_CATALOG_CAPACITY);
    assert_eq!(registry.len(), BUILTIN_STUDIO_COUNT);
    assert!(registry.validate_all().is_ok());

    for variant in StudioThemeVariant::ALL {
        let missing = registry.missing_theme_support(variant);
        assert!(
            missing.is_empty(),
            "theme {:?} missing in studios: {:?}",
            variant,
            missing
        );
    }

    assert!(registry.contains("spatial_reverb_studio"));
    assert!(registry.contains("modular_studio"));
    assert!(registry.contains("control_surface_studio"));
    let spatial = match registry.get("spatial_reverb_studio") {
        Some(m) => m,
        None => panic!("spatial_reverb_studio missing"),
    };
    assert!(
        spatial
            .theme_support
            .supports(StudioThemeVariant::WarmAnalog)
    );
    assert!(spatial.viewport.fits_viewport(1280, 720));
}

#[test]
fn duplicate_id_registration_is_rejected() {
    let mut registry = match StudioRegistry::with_builtin_catalog() {
        Ok(reg) => reg,
        Err(err) => panic!("builtin catalog failed: {err}"),
    };
    let dup_id = match StudioId::new("modular_studio") {
        Ok(id) => id,
        Err(err) => panic!("id failed: {err}"),
    };
    let meta = StudioMetadata {
        id: dup_id,
        display_name_zh: "重复模块化".to_owned(),
        short_name_zh: "重复".to_owned(),
        subtitle_zh: "重复测试".to_owned(),
        category: StudioCategory::Synthesis,
        tags: BTreeSet::new(),
        viewport: ViewportContract::standard(640, 480, 1280, 720),
        theme_support: StudioThemeCompatibility::all_four(),
        dsp_node_kind: None,
        priority_rank: 999,
        builtin: false,
    };
    let err = registry.register(meta);
    assert!(matches!(
        err,
        Err(StudioRegistryError::DuplicateStudioId { .. })
    ));
}

#[test]
fn invalid_id_and_viewport_contracts_fail_fast() {
    assert!(StudioId::new("").is_err());
    assert!(StudioId::new("Upper_Case").is_err());
    assert!(StudioId::new("has space").is_err());
    assert!(StudioId::new("a".repeat(65)).is_err());

    let bad_vp = ViewportContract::standard(200, 480, 1280, 720);
    assert!(bad_vp.validate("bad_w").is_err());

    let inverted_vp = ViewportContract::standard(1280, 720, 960, 720);
    assert!(inverted_vp.validate("bad_rec").is_err());
}

#[test]
fn search_category_tag_and_viewport_filtering() {
    let registry = match StudioRegistry::with_builtin_catalog() {
        Ok(reg) => reg,
        Err(err) => panic!("builtin catalog failed: {err}"),
    };

    let synth_items = registry.by_category(StudioCategory::Synthesis);
    assert!(synth_items.len() >= 8);

    let reverb_hits = registry.search(&StudioQuery {
        keyword: Some("混响".to_owned()),
        required_theme: Some(StudioThemeVariant::WarmAnalog),
        max_min_width_px: Some(1280),
        max_min_height_px: Some(720),
        ..StudioQuery::default()
    });
    assert!(!reverb_hits.is_empty());
    assert!(
        reverb_hits
            .iter()
            .any(|m| m.id.as_str() == "spatial_reverb_studio")
    );

    let tag_hits = registry.by_tag("MODULAR");
    assert_eq!(tag_hits.len(), 1);
    assert_eq!(tag_hits[0].id.as_str(), "modular_studio");

    let counts = registry.category_counts();
    let total_counted: usize = counts.values().sum();
    assert_eq!(total_counted, registry.len());
}

#[test]
fn register_and_unregister_custom_studio_maintains_indices() {
    let mut registry = StudioRegistry::new();
    let id = match StudioId::new("custom_test_studio_01") {
        Ok(id) => id,
        Err(err) => panic!("id failed: {err}"),
    };
    let mut tags = BTreeSet::new();
    tags.insert("自定义".to_owned());
    let meta = StudioMetadata {
        id: id.clone(),
        display_name_zh: "自定义测试工作室".to_owned(),
        short_name_zh: "自定义".to_owned(),
        subtitle_zh: "用于验证索引一致性".to_owned(),
        category: StudioCategory::WorkflowAndUtility,
        tags,
        viewport: ViewportContract::standard(640, 480, 1280, 720),
        theme_support: StudioThemeCompatibility::all_four(),
        dsp_node_kind: None,
        priority_rank: 1,
        builtin: false,
    };
    assert!(registry.register(meta).is_ok());
    assert_eq!(registry.len(), 1);
    assert_eq!(registry.by_tag("自定义").len(), 1);

    let removed = registry.unregister(&id);
    assert!(removed.is_ok());
    assert!(registry.is_empty());
    assert!(registry.by_tag("自定义").is_empty());
    assert!(
        registry
            .by_category(StudioCategory::WorkflowAndUtility)
            .is_empty()
    );
}
