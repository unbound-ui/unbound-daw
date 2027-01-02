use std::collections::{BTreeMap, BTreeSet};

use super::{
    DiscoveryError, EntryFingerprint, FileTypeSpec, IndexedPreset, InvalidationReason,
    LocationFingerprint, LocationFlag, LocationKind, LocationScanAction, PluginTarget,
    PresetDiscoveryIndex, PresetKey, PresetLocation, PresetMetadata, PresetQuery,
    ProviderDescriptor, ScanPolicy, SoundpackDescriptor, compute_fnv1a64,
    compute_index_invalidation_plan, diff_location_state, normalize_extension, normalize_file_path,
};

fn sample_provider(id: &str, version: &str) -> ProviderDescriptor {
    let mut file_types = BTreeSet::new();
    if let Ok(spec) = FileTypeSpec::new("CLAP 预设", "通用预设文件", ".clap-preset") {
        file_types.insert(spec);
    }
    ProviderDescriptor {
        provider_id: id.to_string(),
        name: "示例提供方".to_string(),
        vendor: "Unbound".to_string(),
        version: version.to_string(),
        declared_file_types: file_types,
        enabled: true,
    }
}

fn sample_soundpack(id: &str) -> SoundpackDescriptor {
    let mut flags = BTreeSet::new();
    flags.insert(LocationFlag::IsFactoryContent);
    SoundpackDescriptor {
        soundpack_id: id.to_string(),
        name: "工厂音色包".to_string(),
        description: "内置合成器预设".to_string(),
        vendor: "Unbound".to_string(),
        version: "1.0.0".to_string(),
        flags,
        release_timestamp_secs: 1_700_000_000,
    }
}

fn sample_location(
    location_id: &str,
    provider_id: &str,
    key: &str,
    pack_id: Option<&str>,
    digest: u64,
    entry_count: u64,
    scanned_at_secs: u64,
    provider_version: &str,
) -> PresetLocation {
    let mut flags = BTreeSet::new();
    flags.insert(LocationFlag::IsUserContent);
    let mut file_types = BTreeSet::new();
    if let Ok(spec) = FileTypeSpec::new("CLAP 预设", "通用预设文件", "clap-preset") {
        file_types.insert(spec);
    }
    PresetLocation {
        location_id: location_id.to_string(),
        provider_id: provider_id.to_string(),
        name: "用户预设目录".to_string(),
        kind: LocationKind::File,
        location_key: key.to_string(),
        flags,
        file_types,
        soundpack_id: pack_id.map(str::to_string),
        fingerprint: LocationFingerprint {
            entry_count,
            aggregate_digest: digest,
            scanned_at_secs,
            provider_version: provider_version.to_string(),
        },
    }
}

fn sample_preset(
    location_id: &str,
    load_key: &str,
    provider_id: &str,
    name: &str,
    tags: &[&str],
    features: &[&str],
    plugin_id: &str,
    pack_id: Option<&str>,
    is_favorite: bool,
) -> IndexedPreset {
    let mut tag_set = BTreeSet::new();
    for tag in tags {
        tag_set.insert((*tag).to_string());
    }
    let mut feature_set = BTreeSet::new();
    for feat in features {
        feature_set.insert((*feat).to_string());
    }
    let mut target_set = BTreeSet::new();
    if let Ok(target) = PluginTarget::new("clap", plugin_id) {
        target_set.insert(target);
    }
    IndexedPreset {
        key: PresetKey {
            location_id: location_id.to_string(),
            load_key: load_key.to_string(),
        },
        provider_id: provider_id.to_string(),
        file_extension: Some("clap-preset".to_string()),
        file_fingerprint: Some(EntryFingerprint {
            size_bytes: 512,
            modified_at_secs: 1_700_000_123,
            content_digest: compute_fnv1a64(load_key.as_bytes()),
        }),
        metadata: PresetMetadata {
            name: name.to_string(),
            creators: vec!["测试作者".to_string()],
            description: "用于校验索引的预设".to_string(),
            features: feature_set,
            tags: tag_set,
            plugin_targets: target_set,
            soundpack_id: pack_id.map(str::to_string),
            created_at_secs: 1_700_000_000,
            modified_at_secs: 1_700_000_123,
            is_favorite,
            extra_properties: BTreeMap::new(),
        },
        revision: 0,
    }
}

#[test]
fn policy_validation_rejects_invalid_bounds() {
    let default_policy = ScanPolicy::default();
    assert!(default_policy.validate().is_ok());

    let mut bad_loc = default_policy.clone();
    bad_loc.max_locations = 0;
    assert!(matches!(
        bad_loc.validate(),
        Err(DiscoveryError::InvalidPolicy(_))
    ));

    let mut bad_total = default_policy.clone();
    bad_total.max_presets_per_location = 200;
    bad_total.max_total_presets = 100;
    assert!(matches!(
        bad_total.validate(),
        Err(DiscoveryError::InvalidPolicy(_))
    ));

    let mut bad_ttl = default_policy;
    bad_ttl.stale_ttl_secs = 0;
    assert!(matches!(
        bad_ttl.validate(),
        Err(DiscoveryError::InvalidPolicy(_))
    ));
}

#[test]
fn path_and_extension_normalization() {
    assert_eq!(
        normalize_file_path("c:\\Audio\\\\Presets\\.\\Bass").ok(),
        Some("C:/Audio/Presets/Bass".to_string())
    );
    assert_eq!(
        normalize_file_path("/opt/clap/presets/../leads").ok(),
        Some("/opt/clap/leads".to_string())
    );
    assert!(normalize_file_path("../../etc/passwd").is_err());
    assert!(normalize_file_path("   ").is_err());
    assert!(normalize_file_path("bad\0path").is_err());

    assert_eq!(
        normalize_extension(".CLAP-Preset").ok(),
        Some("clap-preset".to_string())
    );
    assert!(normalize_extension("...").is_err());
    assert!(normalize_extension("bad ext").is_err());
}

#[test]
fn register_and_index_integrity_lifecycle() {
    let policy = ScanPolicy::default();
    let mut index = match PresetDiscoveryIndex::new(policy) {
        Ok(idx) => idx,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    assert!(
        index
            .register_provider(sample_provider("org.unbound.p1", "1.0.0"))
            .is_ok()
    );
    assert!(matches!(
        index.register_provider(sample_provider("org.unbound.p1", "1.0.0")),
        Err(DiscoveryError::DuplicateProvider(_))
    ));
    assert!(
        index
            .register_soundpack(sample_soundpack("pack.core"))
            .is_ok()
    );

    let loc = sample_location(
        "loc.user",
        "org.unbound.p1",
        "/presets/user",
        Some("pack.core"),
        111,
        2,
        1_700_000_000,
        "1.0.0",
    );
    assert!(index.register_location(loc).is_ok());

    let p1 = sample_preset(
        "loc.user",
        "bass/deep.clap-preset",
        "org.unbound.p1",
        "Deep Bass",
        &["bass", "analog"],
        &["instrument", "synthesizer"],
        "org.unbound.synth",
        Some("pack.core"),
        true,
    );
    assert_eq!(index.upsert_preset(p1).ok(), Some(true));

    let p1_updated = sample_preset(
        "loc.user",
        "bass/deep.clap-preset",
        "org.unbound.p1",
        "Deep Bass V2",
        &["sub"],
        &["instrument"],
        "org.unbound.synth",
        Some("pack.core"),
        false,
    );
    assert_eq!(index.upsert_preset(p1_updated).ok(), Some(false));

    let mut old_tag_query = PresetQuery::default();
    old_tag_query.required_tags.insert("analog".to_string());
    assert!(index.query(&old_tag_query).is_empty());

    let mut new_tag_query = PresetQuery::default();
    new_tag_query.required_tags.insert("sub".to_string());
    assert_eq!(index.query(&new_tag_query).len(), 1);

    let stats = index.verify_integrity();
    assert!(stats.is_ok());
    if let Ok(s) = stats {
        assert_eq!(s.preset_count, 1);
        assert_eq!(s.tag_buckets, 1);
        assert_eq!(s.feature_buckets, 1);
    }

    let purged = index.purge_location("loc.user");
    assert_eq!(purged, 1);
    assert!(index.verify_integrity().is_ok());
    assert_eq!(index.stats().location_count, 0);
}

#[test]
fn limit_enforcement_for_locations_and_presets() {
    let mut policy = ScanPolicy::default();
    policy.max_locations = 1;
    policy.max_presets_per_location = 1;
    policy.max_total_presets = 1;

    let mut index = match PresetDiscoveryIndex::new(policy) {
        Ok(idx) => idx,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(
        index
            .register_provider(sample_provider("p1", "1.0"))
            .is_ok()
    );
    assert!(
        index
            .register_location(sample_location("l1", "p1", "/a", None, 1, 1, 10, "1.0"))
            .is_ok()
    );
    assert!(matches!(
        index.register_location(sample_location("l2", "p1", "/b", None, 2, 1, 10, "1.0")),
        Err(DiscoveryError::LimitExceeded { .. })
    ));

    let first = sample_preset(
        "l1",
        "k1",
        "p1",
        "A",
        &["t1"],
        &["f1"],
        "plug.a",
        None,
        false,
    );
    let second = sample_preset(
        "l1",
        "k2",
        "p1",
        "B",
        &["t2"],
        &["f2"],
        "plug.a",
        None,
        false,
    );
    assert!(index.upsert_preset(first).is_ok());
    assert!(matches!(
        index.upsert_preset(second),
        Err(DiscoveryError::LimitExceeded { .. })
    ));
}

#[test]
fn incremental_invalidation_detects_all_reasons() {
    let policy = ScanPolicy::default();
    let base = sample_location("l1", "p1", "/a", None, 100, 5, 1_000, "1.0.0");

    let unchanged = diff_location_state(Some(&base), Some(&base), 1_500, &policy, false);
    assert_eq!(unchanged.action, LocationScanAction::Skip);
    assert!(unchanged.reasons.is_empty());

    let mut changed = base.clone();
    changed.fingerprint.provider_version = "2.0.0".to_string();
    changed.fingerprint.aggregate_digest = 200;
    changed.fingerprint.entry_count = 8;
    changed.flags.insert(LocationFlag::IsFavorite);
    if let Ok(extra_type) = FileTypeSpec::new("扩展预设", "附加格式", "fxp") {
        changed.file_types.insert(extra_type);
    }

    let decision = diff_location_state(
        Some(&base),
        Some(&changed),
        1_000 + policy.stale_ttl_secs,
        &policy,
        true,
    );
    assert_eq!(decision.action, LocationScanAction::Rescan);
    assert!(decision.reasons.contains(&InvalidationReason::ManualForce));
    assert!(
        decision
            .reasons
            .contains(&InvalidationReason::ProviderVersionChanged)
    );
    assert!(
        decision
            .reasons
            .contains(&InvalidationReason::DirectoryDigestChanged)
    );
    assert!(
        decision
            .reasons
            .contains(&InvalidationReason::EntryCountChanged)
    );
    assert!(
        decision
            .reasons
            .contains(&InvalidationReason::LocationFlagsChanged)
    );
    assert!(
        decision
            .reasons
            .contains(&InvalidationReason::FileTypesChanged)
    );
    assert!(decision.reasons.contains(&InvalidationReason::TtlExpired));
}

#[test]
fn invalidation_plan_applies_rescan_and_purge() {
    let policy = ScanPolicy::default();
    let mut index = match PresetDiscoveryIndex::new(policy.clone()) {
        Ok(idx) => idx,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(
        index
            .register_provider(sample_provider("p1", "1.0"))
            .is_ok()
    );

    let loc_keep = sample_location("l_keep", "p1", "/keep", None, 10, 1, 1_000, "1.0");
    let loc_rescan = sample_location("l_rescan", "p1", "/rescan", None, 20, 1, 1_000, "1.0");
    let loc_purge = sample_location("l_purge", "p1", "/purge", None, 30, 1, 1_000, "1.0");
    assert!(index.register_location(loc_keep.clone()).is_ok());
    assert!(index.register_location(loc_rescan.clone()).is_ok());
    assert!(index.register_location(loc_purge).is_ok());

    assert!(
        index
            .upsert_preset(sample_preset(
                "l_keep",
                "k1",
                "p1",
                "Keep",
                &[],
                &[],
                "plug",
                None,
                false
            ))
            .is_ok()
    );
    assert!(
        index
            .upsert_preset(sample_preset(
                "l_rescan",
                "k2",
                "p1",
                "Rescan",
                &[],
                &[],
                "plug",
                None,
                false
            ))
            .is_ok()
    );
    assert!(
        index
            .upsert_preset(sample_preset(
                "l_purge",
                "k3",
                "p1",
                "Purge",
                &[],
                &[],
                "plug",
                None,
                false
            ))
            .is_ok()
    );

    let mut current = BTreeMap::new();
    current.insert("l_keep".to_string(), loc_keep);
    let mut rescan_updated = loc_rescan;
    rescan_updated.fingerprint.aggregate_digest = 999;
    current.insert("l_rescan".to_string(), rescan_updated);
    let loc_new = sample_location("l_new", "p1", "/new", None, 40, 0, 1_200, "1.0");
    current.insert("l_new".to_string(), loc_new);

    let report = compute_index_invalidation_plan(
        index.locations(),
        &current,
        1_200,
        &policy,
        &BTreeSet::new(),
    );
    assert_eq!(report.skip_count, 1);
    assert_eq!(report.rescan_count, 2);
    assert_eq!(report.purge_count, 1);

    let affected = index.apply_invalidation_plan(&report);
    assert_eq!(affected, 2);
    assert_eq!(index.stats().preset_count, 1);
    assert_eq!(index.stats().location_count, 2);
    assert!(index.verify_integrity().is_ok());
}

#[test]
fn query_filters_and_deterministic_order() {
    let policy = ScanPolicy::default();
    let mut index = match PresetDiscoveryIndex::new(policy) {
        Ok(idx) => idx,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(
        index
            .register_provider(sample_provider("p1", "1.0"))
            .is_ok()
    );
    assert!(
        index
            .register_location(sample_location(
                "l1", "p1", "/presets", None, 1, 3, 100, "1.0"
            ))
            .is_ok()
    );

    assert!(
        index
            .upsert_preset(sample_preset(
                "l1",
                "z",
                "p1",
                "Warm Pad",
                &["pad", "ambient"],
                &["instrument"],
                "plug.synth",
                None,
                true
            ))
            .is_ok()
    );
    assert!(
        index
            .upsert_preset(sample_preset(
                "l1",
                "a",
                "p1",
                "Acid Lead",
                &["lead"],
                &["instrument"],
                "plug.synth",
                None,
                true
            ))
            .is_ok()
    );
    assert!(
        index
            .upsert_preset(sample_preset(
                "l1",
                "b",
                "p1",
                "Bright Pad",
                &["pad"],
                &["instrument"],
                "plug.other",
                None,
                false
            ))
            .is_ok()
    );

    let mut q = PresetQuery::default();
    q.only_favorites = true;
    q.plugin_target = PluginTarget::new("clap", "plug.synth").ok();
    let results = index.query(&q);
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].metadata.name, "Acid Lead");
    assert_eq!(results[1].metadata.name, "Warm Pad");

    q.text_filter = Some("warm".to_string());
    let filtered = index.query(&q);
    assert_eq!(filtered.len(), 1);
    assert_eq!(filtered[0].key.load_key, "z");
}

#[test]
fn error_messages_use_simplified_chinese_and_fnv1a_is_stable() {
    let err = DiscoveryError::MissingLocation("loc.missing".to_string());
    let rendered = err.to_string();
    assert!(rendered.contains("未找到预设位置"));
    assert!(rendered.contains("loc.missing"));

    assert_eq!(compute_fnv1a64(b"clap"), compute_fnv1a64(b"clap"));
    assert_ne!(compute_fnv1a64(b"clap"), compute_fnv1a64(b"vst3"));
}
