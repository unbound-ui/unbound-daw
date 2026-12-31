use std::collections::{BTreeMap, BTreeSet};

use super::{
    MAX_PRESET_PARAMS, MAX_PRESET_TAGS, PRESET_BANK_SCHEMA_VERSION, PresetBankError,
    PresetBankIndex, PresetBankManifest, PresetEntry, PresetFilterQuery, detect_duplicate_ids,
};

fn make_entry(
    preset_id: &str,
    name: &str,
    category: &str,
    tags: &[&str],
    favorite: bool,
    params: &[(&str, f64)],
) -> PresetEntry {
    PresetEntry {
        preset_id: preset_id.to_owned(),
        name: name.to_owned(),
        plugin_id: "unbound.synth.lead".to_owned(),
        category: category.to_owned(),
        author: "工厂音色组".to_owned(),
        tags: tags.iter().map(|t| (*t).to_owned()).collect(),
        favorite,
        params: params.iter().map(|(k, v)| ((*k).to_owned(), *v)).collect(),
    }
}

fn make_manifest(presets: Vec<PresetEntry>) -> PresetBankManifest {
    PresetBankManifest {
        schema_version: PRESET_BANK_SCHEMA_VERSION,
        bank_id: "bank.factory.lead".to_owned(),
        name: "主音合成器预设库".to_owned(),
        plugin_id: "unbound.synth.lead".to_owned(),
        presets,
    }
}

#[test]
fn build_index_and_canonical_json_roundtrip() -> Result<(), String> {
    let manifest = make_manifest(vec![
        make_entry(
            "preset.zeta",
            "暖色铺底",
            "铺底",
            &["温暖", "宽广"],
            false,
            &[("cutoff", 0.42), ("resonance", 0.15)],
        ),
        make_entry(
            "preset.alpha",
            "明亮主音",
            "主音",
            &["明亮", "电子", "温暖"],
            true,
            &[("drive", 0.8), ("cutoff", -0.0)],
        ),
    ]);

    let index = PresetBankIndex::from_manifest(manifest).map_err(|e| e.to_string())?;
    assert_eq!(index.len(), 2);
    assert!(!index.is_empty());
    assert_eq!(index.categories(), vec!["主音", "铺底"]);
    assert_eq!(index.tags(), vec!["宽广", "明亮", "温暖", "电子"]);
    assert_eq!(index.content_sha256().len(), 64);
    index.verify_integrity().map_err(|e| e.to_string())?;

    let json_a = index.to_canonical_json();
    let decoded = PresetBankIndex::from_canonical_json(&json_a).map_err(|e| e.to_string())?;
    let json_b = decoded.to_canonical_json();
    assert_eq!(json_a, json_b);
    assert_eq!(index, decoded);

    let alpha = decoded
        .get("preset.alpha")
        .ok_or_else(|| "缺少预设".to_owned())?;
    let cutoff = alpha
        .params
        .get("cutoff")
        .copied()
        .ok_or_else(|| "缺少参数".to_owned())?;
    assert_eq!(cutoff.to_bits(), 0.0_f64.to_bits());
    Ok(())
}

#[test]
fn canonical_json_independent_of_input_order() -> Result<(), String> {
    let a = make_entry(
        "p.01",
        "一号",
        "贝斯",
        &["低频", "模拟"],
        false,
        &[("gain", 1.0)],
    );
    let b = make_entry(
        "p.02",
        "二号",
        "鼓组",
        &["打击", "清脆"],
        true,
        &[("tone", 0.5)],
    );

    let idx_ab = PresetBankIndex::from_manifest(make_manifest(vec![a.clone(), b.clone()]))
        .map_err(|e| e.to_string())?;
    let idx_ba =
        PresetBankIndex::from_manifest(make_manifest(vec![b, a])).map_err(|e| e.to_string())?;

    assert_eq!(idx_ab.content_sha256(), idx_ba.content_sha256());
    assert_eq!(idx_ab.to_canonical_json(), idx_ba.to_canonical_json());
    Ok(())
}

#[test]
fn filter_by_category_tags_favorite_and_keyword() -> Result<(), String> {
    let manifest = make_manifest(vec![
        make_entry(
            "p.1",
            "模拟暖贝斯",
            "贝斯",
            &["模拟", "温暖", "低频"],
            true,
            &[],
        ),
        make_entry(
            "p.2",
            "数字冷贝斯",
            "贝斯",
            &["数字", "清冷", "低频"],
            false,
            &[],
        ),
        make_entry(
            "p.3",
            "模拟暖主音",
            "主音",
            &["模拟", "温暖", "明亮"],
            true,
            &[],
        ),
        make_entry("p.4", "大厅长混响", "混响", &["空间", "宽广"], false, &[]),
    ]);
    let index = PresetBankIndex::from_manifest(manifest).map_err(|e| e.to_string())?;

    let mut q_cat = PresetFilterQuery::all();
    q_cat.category = Some("贝斯".to_owned());
    let ids: Vec<&str> = index
        .filter(&q_cat)
        .iter()
        .map(|e| e.preset_id.as_str())
        .collect();
    assert_eq!(ids, vec!["p.1", "p.2"]);

    let mut q_req = PresetFilterQuery::all();
    q_req.required_tags = ["模拟", "温暖"].iter().map(|s| (*s).to_owned()).collect();
    let ids: Vec<&str> = index
        .filter(&q_req)
        .iter()
        .map(|e| e.preset_id.as_str())
        .collect();
    assert_eq!(ids, vec!["p.1", "p.3"]);

    let mut q_any = PresetFilterQuery::all();
    q_any.any_tags = ["空间", "清冷"].iter().map(|s| (*s).to_owned()).collect();
    let ids: Vec<&str> = index
        .filter(&q_any)
        .iter()
        .map(|e| e.preset_id.as_str())
        .collect();
    assert_eq!(ids, vec!["p.2", "p.4"]);

    let mut q_fav = PresetFilterQuery::all();
    q_fav.category = Some("主音".to_owned());
    q_fav.favorites_only = true;
    let ids: Vec<&str> = index
        .filter(&q_fav)
        .iter()
        .map(|e| e.preset_id.as_str())
        .collect();
    assert_eq!(ids, vec!["p.3"]);

    let mut q_kw = PresetFilterQuery::all();
    q_kw.keyword = Some("混响".to_owned());
    let ids: Vec<&str> = index
        .filter(&q_kw)
        .iter()
        .map(|e| e.preset_id.as_str())
        .collect();
    assert_eq!(ids, vec!["p.4"]);
    Ok(())
}

#[test]
fn detect_and_reject_duplicate_preset_ids() {
    let entries = vec![
        make_entry("dup.01", "甲", "主音", &["标签甲"], false, &[]),
        make_entry("uniq.01", "乙", "贝斯", &[], false, &[]),
        make_entry("dup.01", "丙", "主音", &["标签乙"], true, &[]),
    ];

    let report = detect_duplicate_ids(&entries);
    assert!(report.has_duplicates());
    assert_eq!(report.duplicate_ids.get("dup.01"), Some(&vec![0, 2]));
    assert!(!report.duplicate_ids.contains_key("uniq.01"));

    let err = PresetBankIndex::from_manifest(make_manifest(entries));
    assert_eq!(
        err,
        Err(PresetBankError::DuplicatePresetId {
            index: 2,
            preset_id: "dup.01".to_owned(),
        })
    );
}

#[test]
fn insert_and_remove_update_indexes_and_hash() -> Result<(), String> {
    let mut index =
        PresetBankIndex::from_manifest(make_manifest(Vec::new())).map_err(|e| e.to_string())?;
    let empty_hash = index.content_sha256().to_owned();

    let entry = make_entry(
        "p.new",
        "新建预设",
        "主音",
        &["明亮"],
        true,
        &[("mix", 0.75)],
    );
    index.insert(entry).map_err(|e| e.to_string())?;
    assert_eq!(index.len(), 1);
    assert_ne!(index.content_sha256(), empty_hash);
    assert_eq!(index.categories(), vec!["主音"]);
    assert_eq!(index.tags(), vec!["明亮"]);
    index.verify_integrity().map_err(|e| e.to_string())?;

    let dup_err = index.insert(make_entry("p.new", "冲突预设", "主音", &[], false, &[]));
    assert!(matches!(
        dup_err,
        Err(PresetBankError::DuplicatePresetId { .. })
    ));

    let removed = index.remove("p.new").map_err(|e| e.to_string())?;
    assert_eq!(removed.preset_id, "p.new");
    assert!(index.is_empty());
    assert!(index.categories().is_empty());
    assert!(index.tags().is_empty());
    assert_eq!(index.content_sha256(), empty_hash);

    let miss_err = index.remove("p.missing");
    assert!(matches!(
        miss_err,
        Err(PresetBankError::PresetNotFound { .. })
    ));
    Ok(())
}

#[test]
fn tampered_json_and_strict_parser_checks() -> Result<(), String> {
    let manifest = make_manifest(vec![make_entry(
        "p.sec",
        "原始预设",
        "主音",
        &["稳定"],
        false,
        &[("level", 0.5)],
    )]);
    let index = PresetBankIndex::from_manifest(manifest).map_err(|e| e.to_string())?;
    let json = index.to_canonical_json();

    let tampered = json.replace("原始预设", "篡改预设");
    assert!(matches!(
        PresetBankIndex::from_canonical_json(&tampered),
        Err(PresetBankError::HashMismatch { .. })
    ));

    let with_unknown = json.replace(
        "\"schema_version\":1}",
        "\"schema_version\":1,\"extra\":true}",
    );
    assert!(matches!(
        PresetBankIndex::from_canonical_json(&with_unknown),
        Err(PresetBankError::JsonUnknownField { .. })
    ));

    let with_dup = json.replace(
        "\"schema_version\":1}",
        "\"schema_version\":1,\"bank_id\":\"bank.factory.lead\"}",
    );
    assert!(matches!(
        PresetBankIndex::from_canonical_json(&with_dup),
        Err(PresetBankError::JsonDuplicateField { .. })
    ));

    let bad_trailing = format!("{json} trailing");
    assert!(matches!(
        PresetBankIndex::from_canonical_json(&bad_trailing),
        Err(PresetBankError::JsonSyntax { .. })
    ));

    let missing_field = "{\"schema_version\":1}".to_owned();
    assert!(matches!(
        PresetBankIndex::from_canonical_json(&missing_field),
        Err(PresetBankError::JsonMissingField { .. })
    ));
    Ok(())
}

#[test]
fn validation_limits_and_chinese_error_messages() {
    let mut bad_schema = make_manifest(Vec::new());
    bad_schema.schema_version = 99;
    let err_schema = PresetBankIndex::from_manifest(bad_schema);
    assert!(matches!(
        err_schema,
        Err(PresetBankError::InvalidSchemaVersion {
            expected: 1,
            actual: 99
        })
    ));

    let mut bad_param = make_entry("p.nan", "异常值", "主音", &[], false, &[]);
    bad_param.params.insert("cutoff".to_owned(), f64::NAN);
    assert!(matches!(
        PresetBankIndex::from_manifest(make_manifest(vec![bad_param])),
        Err(PresetBankError::InvalidParamValue { .. })
    ));

    let mut too_many_tags = make_entry("p.tags", "过多标签", "主音", &[], false, &[]);
    let mut tags = BTreeSet::new();
    for i in 0..=MAX_PRESET_TAGS {
        tags.insert(format!("标签{i}"));
    }
    too_many_tags.tags = tags;
    assert!(matches!(
        PresetBankIndex::from_manifest(make_manifest(vec![too_many_tags])),
        Err(PresetBankError::TooManyTags { .. })
    ));

    let mut too_many_params = make_entry("p.params", "过多参数", "主音", &[], false, &[]);
    let mut params = BTreeMap::new();
    for i in 0..=MAX_PRESET_PARAMS {
        params.insert(format!("p_{i}"), 0.0);
    }
    too_many_params.params = params;
    assert!(matches!(
        PresetBankIndex::from_manifest(make_manifest(vec![too_many_params])),
        Err(PresetBankError::TooManyParams { .. })
    ));

    let samples = [
        PresetBankError::EmptyBankId,
        PresetBankError::EmptyBankName,
        PresetBankError::EmptyPluginId,
        PresetBankError::EmptyPresetId,
        PresetBankError::EmptyPresetName,
        PresetBankError::EmptyCategory,
        PresetBankError::EmptyTag,
        PresetBankError::EmptyParamKey,
        PresetBankError::InvalidIdentifierChar,
        PresetBankError::InvalidSchemaVersion {
            expected: 1,
            actual: 2,
        },
        PresetBankError::TooManyPresets {
            max: 10,
            actual: 11,
        },
        PresetBankError::PluginIdMismatch,
        PresetBankError::JsonTooLarge {
            max: 100,
            actual: 101,
        },
        PresetBankError::JsonTooDeep { max: 32 },
        PresetBankError::JsonSyntax { offset: 3 },
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.bytes().any(|b| b.is_ascii_alphabetic()));
    }
}

#[test]
fn unicode_escape_roundtrip_and_non_empty_manifest_check() -> Result<(), String> {
    let manifest = make_manifest(vec![make_entry(
        "p.esc",
        "引号\"反斜杠\\换行\n制表\t表情🎛",
        "特殊字符",
        &["引号\"标签", "音色\t设计"],
        true,
        &[("offset", -12.345)],
    )]);
    let index = PresetBankIndex::from_manifest(manifest).map_err(|e| e.to_string())?;
    let json = index.to_canonical_json();
    let decoded = PresetBankIndex::from_canonical_json(&json).map_err(|e| e.to_string())?;
    assert_eq!(decoded.to_manifest(), index.to_manifest());
    Ok(())
}
