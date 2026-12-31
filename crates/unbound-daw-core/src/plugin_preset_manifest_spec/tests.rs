use std::collections::{BTreeMap, BTreeSet};

use super::{
    AbiVersion, ChannelLayout, CompatMatrixRule, CompatibilityStatus, HostEnvironment,
    HostPlatform, MAX_NORMALIZED_MILLIS, PRESET_MANIFEST_SCHEMA_VERSION, PresetCategory,
    PresetEntry, PresetManifestError, PresetPackManifest, PresetParamValue,
    audit_manifest_compatibility, build_matrix_summary_lines, compute_manifest_fingerprint_fnv1a64,
    compute_manifest_fingerprint_hex, decode_canonical_text, diff_manifests, encode_canonical_text,
    evaluate_rule_compatibility, filter_presets_by_category, filter_presets_by_tag,
    validate_manifest,
};

fn sample_rule() -> CompatMatrixRule {
    let mut supported_sample_rates_hz = BTreeSet::new();
    supported_sample_rates_hz.insert(44_100);
    supported_sample_rates_hz.insert(48_000);
    supported_sample_rates_hz.insert(96_000);

    let mut supported_layouts = BTreeSet::new();
    supported_layouts.insert(ChannelLayout::Mono);
    supported_layouts.insert(ChannelLayout::Stereo);

    let mut supported_platforms = BTreeSet::new();
    supported_platforms.insert(HostPlatform::Windows);
    supported_platforms.insert(HostPlatform::MacOs);
    supported_platforms.insert(HostPlatform::Linux);

    CompatMatrixRule {
        rule_id: "rule.eq.core".to_string(),
        extension_id: "unbound.eq.precision".to_string(),
        min_host_major: 2,
        min_host_minor: 4,
        supported_abi_major: 1,
        min_abi_minor: 2,
        supported_sample_rates_hz,
        supported_layouts,
        supported_platforms,
        max_block_frames: 2_048,
        deterministic_verified: true,
    }
}

fn sample_preset() -> PresetEntry {
    let mut params = BTreeMap::new();
    params.insert(
        1,
        PresetParamValue {
            param_id: 1,
            normalized_millis: 500,
            locked: false,
        },
    );
    params.insert(
        2,
        PresetParamValue {
            param_id: 2,
            normalized_millis: 750,
            locked: true,
        },
    );

    let mut tags = BTreeSet::new();
    tags.insert("人声".to_string());
    tags.insert("母带".to_string());

    PresetEntry {
        preset_id: "preset.vocal.clear".to_string(),
        display_name_zh: "人声清透均衡".to_string(),
        author: "核心声学团队".to_string(),
        category: PresetCategory::Equalizer,
        target_extension_id: "unbound.eq.precision".to_string(),
        min_extension_abi: AbiVersion::new(1, 2, 0),
        params,
        tags,
        requires_offline_render: false,
    }
}

fn sample_manifest() -> PresetPackManifest {
    let mut compat_matrix = BTreeMap::new();
    let rule = sample_rule();
    compat_matrix.insert(rule.rule_id.clone(), rule);

    let mut presets = BTreeMap::new();
    let preset = sample_preset();
    presets.insert(preset.preset_id.clone(), preset);

    let mut extra_metadata = BTreeMap::new();
    extra_metadata.insert("channel".to_string(), "stable|v1".to_string());

    PresetPackManifest {
        schema_version: PRESET_MANIFEST_SCHEMA_VERSION,
        pack_id: "pack.core.eq.v1".to_string(),
        pack_title_zh: "精密均衡器出厂预设包".to_string(),
        publisher: "无界音频工坊".to_string(),
        pack_semver: AbiVersion::new(1, 0, 0),
        created_at_unix_s: 1_798_700_000,
        presets,
        compat_matrix,
        extra_metadata,
    }
}

fn sample_env() -> HostEnvironment {
    HostEnvironment {
        host_major: 2,
        host_minor: 5,
        extension_abi: AbiVersion::new(1, 2, 3),
        sample_rate_hz: 48_000,
        channel_layout: ChannelLayout::Stereo,
        platform: HostPlatform::Linux,
        block_frames: 512,
    }
}

#[test]
fn valid_manifest_passes_validation_and_roundtrips() {
    let manifest = sample_manifest();
    assert!(validate_manifest(&manifest).is_ok());

    let encoded = match encode_canonical_text(&manifest) {
        Ok(text) => text,
        Err(err) => {
            assert!(false, "编码失败: {err}");
            return;
        }
    };
    let decoded = match decode_canonical_text(&encoded) {
        Ok(item) => item,
        Err(err) => {
            assert!(false, "解码失败: {err}");
            return;
        }
    };
    assert_eq!(decoded, manifest);
}

#[test]
fn fingerprint_is_deterministic_and_sensitive() {
    let manifest_a = sample_manifest();
    let mut manifest_b = sample_manifest();

    let h1 = compute_manifest_fingerprint_fnv1a64(&manifest_a);
    let h2 = compute_manifest_fingerprint_fnv1a64(&manifest_b);
    assert_eq!(h1, h2);

    let hex = match compute_manifest_fingerprint_hex(&manifest_a) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "指纹计算失败: {err}");
            return;
        }
    };
    assert_eq!(hex.len(), 16);

    manifest_b.pack_title_zh = "精密均衡器出厂预设包修订".to_string();
    let h3 = compute_manifest_fingerprint_fnv1a64(&manifest_b);
    assert_ne!(h1, h3);
}

#[test]
fn validation_rejects_schema_and_bounds_violations() {
    let mut bad_schema = sample_manifest();
    bad_schema.schema_version = 99;
    assert_eq!(
        validate_manifest(&bad_schema),
        Err(PresetManifestError::UnsupportedSchema { found: 99 })
    );

    let mut bad_id = sample_manifest();
    bad_id.pack_id = "bad..id".to_string();
    assert!(matches!(
        validate_manifest(&bad_id),
        Err(PresetManifestError::InvalidIdentifier { .. })
    ));

    let mut bad_param = sample_manifest();
    if let Some(preset) = bad_param.presets.get_mut("preset.vocal.clear") {
        preset.params.insert(
            9,
            PresetParamValue {
                param_id: 9,
                normalized_millis: MAX_NORMALIZED_MILLIS + 1,
                locked: false,
            },
        );
    }
    assert!(matches!(
        validate_manifest(&bad_param),
        Err(PresetManifestError::ParamValueOutOfRange { .. })
    ));

    let mut missing_rule = sample_manifest();
    missing_rule.compat_matrix.clear();
    assert!(matches!(
        validate_manifest(&missing_rule),
        Err(PresetManifestError::MissingMatrixRule { .. })
    ));
}

#[test]
fn compatibility_matrix_covers_all_failure_modes() {
    let rule = sample_rule();
    let base_env = sample_env();
    assert_eq!(
        evaluate_rule_compatibility(&rule, &base_env),
        CompatibilityStatus::Compatible
    );
    assert!(CompatibilityStatus::Compatible.is_loadable());

    let mut env = base_env;
    env.host_minor = 1;
    assert_eq!(
        evaluate_rule_compatibility(&rule, &env),
        CompatibilityStatus::HostVersionTooOld
    );

    env = base_env;
    env.extension_abi = AbiVersion::new(2, 0, 0);
    assert_eq!(
        evaluate_rule_compatibility(&rule, &env),
        CompatibilityStatus::AbiIncompatible
    );

    env = base_env;
    env.extension_abi = AbiVersion::new(1, 1, 0);
    assert_eq!(
        evaluate_rule_compatibility(&rule, &env),
        CompatibilityStatus::MinorUpgradeRequired
    );
    assert!(CompatibilityStatus::MinorUpgradeRequired.is_loadable());

    env = base_env;
    env.sample_rate_hz = 192_000;
    assert_eq!(
        evaluate_rule_compatibility(&rule, &env),
        CompatibilityStatus::SampleRateUnsupported
    );

    env = base_env;
    env.channel_layout = ChannelLayout::Atmos714;
    assert_eq!(
        evaluate_rule_compatibility(&rule, &env),
        CompatibilityStatus::ChannelLayoutUnsupported
    );

    env = base_env;
    env.block_frames = 4_096;
    assert_eq!(
        evaluate_rule_compatibility(&rule, &env),
        CompatibilityStatus::BlockFramesExceeded
    );

    let mut no_linux = rule;
    no_linux.supported_platforms.remove(&HostPlatform::Linux);
    assert_eq!(
        evaluate_rule_compatibility(&no_linux, &base_env),
        CompatibilityStatus::PlatformUnsupported
    );
}

#[test]
fn audit_and_diff_and_filters_behave_deterministically() {
    let manifest = sample_manifest();
    let report = audit_manifest_compatibility(&manifest, &sample_env());
    assert_eq!(report.total_presets, 1);
    assert_eq!(report.compatible_count, 1);
    assert_eq!(report.incompatible_count, 0);
    assert!(report.blocking_reasons.is_empty());

    let mut updated = sample_manifest();
    let mut second = sample_preset();
    second.preset_id = "preset.bass.punch".to_string();
    second.category = PresetCategory::Dynamics;
    second.tags.clear();
    second.tags.insert("低频".to_string());
    updated.presets.insert(second.preset_id.clone(), second);

    let diff = diff_manifests(&manifest, &updated);
    assert!(!diff.is_empty());
    assert!(diff.added_presets.contains("preset.bass.punch"));
    assert!(diff.removed_presets.is_empty());
    assert!(diff.modified_presets.is_empty());

    let eq_items = filter_presets_by_category(&updated, PresetCategory::Equalizer);
    assert_eq!(eq_items.len(), 1);
    let dyn_items = filter_presets_by_category(&updated, PresetCategory::Dynamics);
    assert_eq!(dyn_items.len(), 1);
    let vocal_items = filter_presets_by_tag(&updated, "人声");
    assert_eq!(vocal_items.len(), 1);

    let summary = build_matrix_summary_lines(&updated);
    assert_eq!(summary.len(), 1);
    assert!(summary[0].contains("已认证"));
}

#[test]
fn decode_rejects_corrupt_header_and_unknown_tag() {
    assert!(matches!(
        decode_canonical_text("WRONG_HEADER\n"),
        Err(PresetManifestError::CanonicalParseError { line: 1, .. })
    ));
    let bad_tag = "UBDAW_PRESET_MANIFEST_V1\nUNKNOWN|1|2\n";
    assert!(matches!(
        decode_canonical_text(bad_tag),
        Err(PresetManifestError::CanonicalParseError { line: 2, .. })
    ));
}

#[test]
fn error_messages_are_simplified_chinese_without_ascii_words() {
    let err = PresetManifestError::UnsupportedSchema { found: 7 };
    let msg = err.to_string();
    assert!(msg.contains("预设清单结构版本不受支持"));
    assert!(msg.chars().all(|c| !c.is_ascii_alphabetic()));
}

#[test]
fn source_files_satisfy_zero_redline_policy() {
    let slash_pair = ["/", "/"].concat();
    let block_open = ["/", "*"].concat();
    let tok_a = ["un", "safe"].concat();
    let tok_b = ["ex", "tern"].concat();
    let tok_c = ["trans", "mute"].concat();
    let tok_d = ["Hash", "Map"].concat();
    let tok_e = ["Hash", "Set"].concat();
    let tok_f = [".un", "wrap("].concat();
    let tok_g = [".ex", "pect("].concat();
    let tok_h = ["pan", "ic!("].concat();
    let tok_i = ["to", "do!("].concat();
    let tok_j = ["unimple", "mented!("].concat();
    let tok_k = ["unreach", "able!("].concat();

    let forbidden = [
        slash_pair.as_str(),
        block_open.as_str(),
        tok_a.as_str(),
        tok_b.as_str(),
        tok_c.as_str(),
        tok_d.as_str(),
        tok_e.as_str(),
        tok_f.as_str(),
        tok_g.as_str(),
        tok_h.as_str(),
        tok_i.as_str(),
        tok_j.as_str(),
        tok_k.as_str(),
    ];

    for (name, content) in [
        ("mod.rs", include_str!("mod.rs")),
        ("tests.rs", include_str!("tests.rs")),
    ] {
        for token in forbidden {
            assert!(
                !content.contains(token),
                "文件 {name} 违反红线，包含禁用片段"
            );
        }
    }
}
