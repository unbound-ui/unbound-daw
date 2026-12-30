use std::collections::{BTreeMap, BTreeSet};

use crate::project_template_foundry::{
    FactoryTemplateCatalog, MAX_CUSTOM_TEMPLATES, MAX_TEMPLATE_BUSES, MAX_TEMPLATE_TRACKS,
    ProjectTemplateCatalog, ProjectTemplateSpec, TEMPLATE_FOUNDRY_EXT_KEY,
    TEMPLATE_FOUNDRY_SCHEMA_V1, TemplateBusBlueprint, TemplateCategory, TemplateFoundryError,
    TemplateFoundryMetadata, TemplateTrackBlueprint, build_factory_templates,
    encode_template_metadata_canonical, instantiate_template_blueprint, load_template_metadata,
    save_template_metadata, validate_template_metadata, validate_template_spec,
};

fn make_minimal_custom_spec(id: &str, title_zh: &str) -> ProjectTemplateSpec {
    ProjectTemplateSpec {
        template_id: id.to_string(),
        title_zh: title_zh.to_string(),
        subtitle_zh: "用户自定义编曲与混音起步模板".to_string(),
        category: TemplateCategory::PopSongwriting,
        bpm_milli: 120_000,
        time_sig_num: 4,
        time_sig_den: 4,
        key_signature_zh: "C 大调".to_string(),
        estimated_bars: 32,
        tracks: vec![TemplateTrackBlueprint {
            track_index: 0,
            title_zh: "主轨道".to_string(),
            role_tag_zh: "乐器".to_string(),
            color_slot: 0,
            default_gain_db: -3.0,
            pan_norm: 0.0,
            bus_target_index: Some(0),
            insert_chain_ids: vec!["eq_clean".to_string()],
            armed_for_record: false,
        }],
        buses: vec![TemplateBusBlueprint {
            bus_index: 0,
            title_zh: "主总线".to_string(),
            role_tag_zh: "输出".to_string(),
            default_gain_db: 0.0,
            insert_chain_ids: vec!["limiter_soft".to_string()],
        }],
        recommended_studio_tab: "arrangement".to_string(),
    }
}

#[test]
fn factory_catalog_contains_exactly_ten_templates() {
    let templates = build_factory_templates();
    assert_eq!(templates.len(), 10);
}

#[test]
fn all_factory_templates_have_unique_ids() {
    let templates = build_factory_templates();
    let mut ids = BTreeSet::new();
    for t in &templates {
        assert!(
            ids.insert(t.template_id.clone()),
            "duplicate id: {}",
            t.template_id
        );
    }
}

#[test]
fn all_factory_templates_pass_validation() {
    for t in build_factory_templates() {
        let res = validate_template_spec(&t);
        assert!(res.is_ok(), "template {} failed: {:?}", t.template_id, res);
    }
}

#[test]
fn factory_templates_match_expected_titles() {
    let expected = [
        "空白极简工程",
        "现代流行编曲 8 轨",
        "电子舞曲脉冲 12 轨",
        "人声录混标准棚 10 轨",
        "播客与对白精修 6 轨",
        "摇滚乐队分轨混音 14 轨",
        "母带润色与响度交付 4 轨",
        "影视配乐管弦与氛围 16 轨",
        "现场片段发射演出台 8 轨",
        "空间环绕声全景编排 10 轨",
    ];
    let actual: Vec<String> = build_factory_templates()
        .into_iter()
        .map(|t| t.title_zh)
        .collect();
    let expected_vec: Vec<String> = expected.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(actual, expected_vec);
}

#[test]
fn catalog_trait_find_template_hits_and_misses() {
    let catalog = FactoryTemplateCatalog::new();
    assert!(catalog.find_template("edm-pulse-12").is_some());
    assert!(catalog.find_template("non-existent-id").is_none());
}

#[test]
fn catalog_trait_filter_by_category_covers_all_categories() {
    let catalog = FactoryTemplateCatalog::new();
    let mut total = 0;
    for cat in TemplateCategory::all() {
        let filtered = catalog.filter_by_category(cat);
        assert!(!filtered.is_empty(), "empty category: {:?}", cat);
        assert!(!cat.label_zh().is_empty());
        total += filtered.len();
    }
    assert_eq!(total, 10);
}

#[test]
fn validator_rejects_empty_or_bad_template_id() {
    let mut spec = make_minimal_custom_spec("", "测试模板");
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::InvalidTemplateId(_))
    ));
    spec.template_id = "bad id with spaces".to_string();
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::InvalidTemplateId(_))
    ));
}

#[test]
fn validator_rejects_non_chinese_title() {
    let spec = make_minimal_custom_spec("english-only", "English Title");
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::NonChineseName(_))
    ));
}

#[test]
fn validator_rejects_bpm_out_of_range() {
    let mut spec = make_minimal_custom_spec("bpm-low", "低速测试模板");
    spec.bpm_milli = 10_000;
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::InvalidBpm(10_000))
    ));
    spec.bpm_milli = 500_000;
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::InvalidBpm(500_000))
    ));
}

#[test]
fn validator_rejects_invalid_time_signature() {
    let mut spec = make_minimal_custom_spec("bad-sig", "拍号测试模板");
    spec.time_sig_num = 0;
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::InvalidTimeSignature(0, 4))
    ));
    spec.time_sig_num = 4;
    spec.time_sig_den = 3;
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::InvalidTimeSignature(4, 3))
    ));
}

#[test]
fn validator_rejects_invalid_estimated_bars() {
    let mut spec = make_minimal_custom_spec("bad-bars", "小节测试模板");
    spec.estimated_bars = 0;
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::InvalidEstimatedBars(0))
    ));
    spec.estimated_bars = 5000;
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::InvalidEstimatedBars(5000))
    ));
}

#[test]
fn validator_rejects_dangling_bus_target() {
    let mut spec = make_minimal_custom_spec("dangling-bus", "悬空总线模板");
    spec.tracks[0].bus_target_index = Some(3);
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::DanglingBusTarget {
            track_index: 0,
            bus_index: 3
        })
    ));
}

#[test]
fn validator_rejects_duplicate_track_index() {
    let mut spec = make_minimal_custom_spec("dup-track", "重复轨道模板");
    let dup = spec.tracks[0].clone();
    spec.tracks.push(dup);
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::DuplicateTrackIndex(0))
    ));
}

#[test]
fn validator_rejects_duplicate_bus_index() {
    let mut spec = make_minimal_custom_spec("dup-bus", "重复总线模板");
    let dup = spec.buses[0].clone();
    spec.buses.push(dup);
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::DuplicateBusIndex(0))
    ));
}

#[test]
fn validator_rejects_too_many_tracks() {
    let mut spec = make_minimal_custom_spec("many-tracks", "超限轨道模板");
    spec.tracks.clear();
    for i in 0..=MAX_TEMPLATE_TRACKS {
        spec.tracks.push(TemplateTrackBlueprint {
            track_index: i as u16,
            title_zh: format!("轨道 {}", i + 1),
            role_tag_zh: "乐器".to_string(),
            color_slot: 0,
            default_gain_db: 0.0,
            pan_norm: 0.0,
            bus_target_index: None,
            insert_chain_ids: Vec::new(),
            armed_for_record: false,
        });
    }
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::TooManyTracks { .. })
    ));
}

#[test]
fn validator_rejects_too_many_buses() {
    let mut spec = make_minimal_custom_spec("many-buses", "超限总线模板");
    spec.buses.clear();
    for i in 0..=MAX_TEMPLATE_BUSES {
        spec.buses.push(TemplateBusBlueprint {
            bus_index: i as u8,
            title_zh: format!("总线 {}", i + 1),
            role_tag_zh: "输出".to_string(),
            default_gain_db: 0.0,
            insert_chain_ids: Vec::new(),
        });
    }
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::TooManyBuses { .. })
    ));
}

#[test]
fn validator_rejects_non_finite_gain_and_pan() {
    let mut spec = make_minimal_custom_spec("bad-gain", "异常增益模板");
    spec.tracks[0].default_gain_db = f32::NAN;
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::InvalidGainDb { .. })
    ));
    spec.tracks[0].default_gain_db = 0.0;
    spec.tracks[0].pan_norm = 1.5;
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::InvalidPan { .. })
    ));
}

#[test]
fn validator_rejects_empty_insert_id() {
    let mut spec = make_minimal_custom_spec("empty-insert", "空效果器模板");
    spec.tracks[0].insert_chain_ids.push("   ".to_string());
    assert!(matches!(
        validate_template_spec(&spec),
        Err(TemplateFoundryError::EmptyInsertId(_))
    ));
}

#[test]
fn instantiate_template_blueprint_builds_sorted_plan_and_edges() {
    let catalog = FactoryTemplateCatalog::new();
    let spec = catalog.find_template("edm-pulse-12").expect("factory edm");
    let plan = instantiate_template_blueprint(&spec, "午夜合成器新曲").expect("instantiate");
    assert_eq!(plan.template_id, "edm-pulse-12");
    assert_eq!(plan.project_title_zh, "午夜合成器新曲");
    assert_eq!(plan.tracks.len(), 12);
    assert_eq!(plan.buses.len(), 4);
    assert_eq!(plan.routing_edges.len(), 12);
    assert_eq!(plan.metadata.origin_template_id, "edm-pulse-12");
    assert_eq!(plan.metadata.schema_version, TEMPLATE_FOUNDRY_SCHEMA_V1);
}

#[test]
fn instantiate_template_blueprint_rejects_blank_project_title() {
    let spec = make_minimal_custom_spec("blank-proj", "有效模板");
    assert!(matches!(
        instantiate_template_blueprint(&spec, "   "),
        Err(TemplateFoundryError::EmptyField(_))
    ));
}

#[test]
fn persistence_returns_none_when_key_missing() {
    let extra = BTreeMap::new();
    assert_eq!(load_template_metadata(&extra).expect("load"), None);
}

#[test]
fn persistence_round_trips_byte_identically() {
    let mut meta = TemplateFoundryMetadata::new("pop-songwriting-8");
    meta.created_from_demo = true;
    meta.save_custom_template(make_minimal_custom_spec("custom-b", "自定义模板乙"))
        .expect("save b");
    meta.save_custom_template(make_minimal_custom_spec("custom-a", "自定义模板甲"))
        .expect("save a");
    meta.pin_template("pop-songwriting-8").expect("pin pop");
    meta.pin_template("custom-a").expect("pin a");

    let mut extra = BTreeMap::new();
    save_template_metadata(&mut extra, &meta).expect("save");
    assert!(extra.contains_key(TEMPLATE_FOUNDRY_EXT_KEY));

    let loaded = load_template_metadata(&extra)
        .expect("load")
        .expect("present");
    assert_eq!(loaded, meta);

    let json_a = encode_template_metadata_canonical(&meta).expect("encode a");
    let json_b = encode_template_metadata_canonical(&loaded).expect("encode b");
    assert_eq!(json_a, json_b);
}

#[test]
fn persistence_rejects_invalid_schema_version() {
    let mut meta = TemplateFoundryMetadata::new("blank-minimal");
    meta.schema_version = 99;
    let mut extra = BTreeMap::new();
    let val = serde_json::to_value(&meta).expect("to_value");
    extra.insert(TEMPLATE_FOUNDRY_EXT_KEY.to_string(), val);
    assert!(matches!(
        load_template_metadata(&extra),
        Err(TemplateFoundryError::UnsupportedSchemaVersion(99))
    ));
}

#[test]
fn persistence_rejects_mismatched_custom_template_key() {
    let mut meta = TemplateFoundryMetadata::new("blank-minimal");
    meta.custom_templates.insert(
        "wrong-key".to_string(),
        make_minimal_custom_spec("real-id", "键名不一致模板"),
    );
    assert!(matches!(
        validate_template_metadata(&meta),
        Err(TemplateFoundryError::CustomTemplateKeyMismatch { .. })
    ));
}

#[test]
fn custom_templates_enforce_64_limit_and_allow_overwrite() {
    let mut meta = TemplateFoundryMetadata::default();
    for i in 0..MAX_CUSTOM_TEMPLATES {
        let id = format!("custom-{i:02}");
        let title = format!("自定义模板 {i}");
        meta.save_custom_template(make_minimal_custom_spec(&id, &title))
            .expect("within limit");
    }
    assert_eq!(meta.custom_templates.len(), MAX_CUSTOM_TEMPLATES);

    meta.save_custom_template(make_minimal_custom_spec("custom-00", "覆盖后的自定义模板"))
        .expect("overwrite existing allowed");

    let overflow = make_minimal_custom_spec("custom-overflow", "超限自定义模板");
    assert!(matches!(
        meta.save_custom_template(overflow),
        Err(TemplateFoundryError::CustomTemplateLimitExceeded { .. })
    ));
}

#[test]
fn pin_unpin_toggle_and_remove_custom_template_work() {
    let mut meta = TemplateFoundryMetadata::default();
    meta.save_custom_template(make_minimal_custom_spec("my-tpl", "收藏测试模板"))
        .expect("save");
    assert!(meta.pin_template("my-tpl").expect("pin"));
    assert!(!meta.pin_template("my-tpl").expect("idempotent pin"));
    assert!(meta.is_pinned("my-tpl"));

    assert!(!meta.toggle_pin("my-tpl").expect("toggle off"));
    assert!(!meta.is_pinned("my-tpl"));
    assert!(meta.toggle_pin("my-tpl").expect("toggle on"));
    assert!(meta.is_pinned("my-tpl"));

    let removed = meta.remove_custom_template("my-tpl");
    assert!(removed.is_some());
    assert!(!meta.is_pinned("my-tpl"));
    assert!(!meta.unpin_template("my-tpl"));
}

#[test]
fn merged_catalog_places_pinned_templates_first() {
    let catalog = FactoryTemplateCatalog::new();
    let mut meta = TemplateFoundryMetadata::default();
    meta.save_custom_template(make_minimal_custom_spec("zzz-custom", "置顶自定义模板"))
        .expect("save");
    meta.pin_template("zzz-custom").expect("pin");
    meta.pin_template("blank-minimal").expect("pin blank");

    let merged = catalog.merged_templates(&meta);
    assert_eq!(merged.len(), 11);
    assert_eq!(merged[0].template_id, "blank-minimal");
    assert_eq!(merged[1].template_id, "zzz-custom");
}
