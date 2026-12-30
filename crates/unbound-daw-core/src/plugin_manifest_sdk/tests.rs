use super::{
    MAX_MANIFEST_NAME_BYTES, MAX_MANIFEST_PARAMS, ManifestSdkError, PLUGIN_MANIFEST_EXTRA_KEY,
    PLUGIN_MANIFEST_SCHEMA_VERSION, ParamValueUnit, PluginAbiVersion, PluginCapability,
    PluginManifest, PluginManifestRegistry, PluginParamDescriptor, check_abi_compatible,
    compute_manifest_fingerprint, decode_manifest_registry_json, encode_manifest_registry_json,
    validate_manifest,
};
use std::collections::{BTreeMap, BTreeSet};

fn sample_param(param_id: u32, stable_key: &str) -> PluginParamDescriptor {
    PluginParamDescriptor {
        param_id,
        stable_key: stable_key.to_string(),
        display_name_zh: "增益".to_string(),
        unit: ParamValueUnit::Decibels,
        default_norm: 0.5,
        min_physical: -24.0,
        max_physical: 24.0,
        steps: 0,
        automatable: true,
        bypass_sensitive: false,
    }
}

fn sample_manifest() -> PluginManifest {
    let mut capabilities = BTreeSet::new();
    capabilities.insert(PluginCapability::AudioStereoInOut);
    capabilities.insert(PluginCapability::DeterministicPresetState);

    let mut tags = BTreeSet::new();
    tags.insert("动态".to_string());
    tags.insert("沙箱".to_string());

    let mut metadata = BTreeMap::new();
    metadata.insert("category".to_string(), "eq".to_string());

    PluginManifest {
        schema_version: PLUGIN_MANIFEST_SCHEMA_VERSION,
        plugin_id: "unbound.eq.parametric_v1".to_string(),
        display_name_zh: "参量均衡器".to_string(),
        vendor: "Unbound Audio".to_string(),
        abi_version: PluginAbiVersion {
            major: 1,
            minor: 2,
            patch: 0,
        },
        capabilities,
        params: vec![sample_param(1, "gain_db"), sample_param(2, "freq_hz")],
        max_block_samples: 2048,
        reported_latency_samples: 32,
        tags,
        metadata,
    }
}

#[test]
fn valid_manifest_passes_validation() {
    let manifest = sample_manifest();
    assert_eq!(PLUGIN_MANIFEST_EXTRA_KEY, "plugin_manifest_sdk_v1");
    assert_eq!(validate_manifest(&manifest), Ok(()));
}

#[test]
fn unsupported_schema_rejected() {
    let mut manifest = sample_manifest();
    manifest.schema_version = 99;
    assert_eq!(
        validate_manifest(&manifest),
        Err(ManifestSdkError::UnsupportedSchema { found: 99 })
    );
}

#[test]
fn invalid_plugin_id_rejected() {
    let bad_ids = ["", "bad id", ".leading", "trailing.", "a..b", "中文插件"];
    for bad_id in bad_ids {
        let mut manifest = sample_manifest();
        manifest.plugin_id = bad_id.to_string();
        assert_eq!(
            validate_manifest(&manifest),
            Err(ManifestSdkError::InvalidPluginId {
                plugin_id: bad_id.to_string(),
            })
        );
    }
}

#[test]
fn too_many_params_rejected() {
    let mut manifest = sample_manifest();
    manifest.params = (0..=MAX_MANIFEST_PARAMS)
        .map(|i| sample_param(i as u32, &format!("p_{i}")))
        .collect();
    assert_eq!(
        validate_manifest(&manifest),
        Err(ManifestSdkError::TooManyParams {
            count: MAX_MANIFEST_PARAMS + 1,
            limit: MAX_MANIFEST_PARAMS,
        })
    );
}

#[test]
fn max_manifest_params_boundary_accepted() {
    let mut manifest = sample_manifest();
    manifest.params = (0..MAX_MANIFEST_PARAMS)
        .map(|i| sample_param(i as u32, &format!("p_{i}")))
        .collect();
    assert_eq!(validate_manifest(&manifest), Ok(()));
}

#[test]
fn duplicate_param_id_rejected() {
    let mut manifest = sample_manifest();
    manifest.params.push(sample_param(1, "dup_gain"));
    assert_eq!(
        validate_manifest(&manifest),
        Err(ManifestSdkError::DuplicateParamId { param_id: 1 })
    );
}

#[test]
fn invalid_default_norm_rejected() {
    for bad in [-0.01_f32, 1.01, f32::NAN, f32::INFINITY] {
        let mut manifest = sample_manifest();
        manifest.params[0].default_norm = bad;
        assert_eq!(
            validate_manifest(&manifest),
            Err(ManifestSdkError::InvalidDefaultNorm { param_id: 1 })
        );
    }
}

#[test]
fn invalid_physical_range_rejected() {
    let cases = [(10.0_f32, 5.0_f32), (f32::NAN, 1.0), (0.0, f32::INFINITY)];
    for (min_p, max_p) in cases {
        let mut manifest = sample_manifest();
        manifest.params[0].min_physical = min_p;
        manifest.params[0].max_physical = max_p;
        assert_eq!(
            validate_manifest(&manifest),
            Err(ManifestSdkError::InvalidPhysicalRange { param_id: 1 })
        );
    }
}

#[test]
fn field_too_long_rejected() {
    let long_text = "a".repeat(MAX_MANIFEST_NAME_BYTES + 1);

    let mut manifest = sample_manifest();
    manifest.display_name_zh = long_text.clone();
    assert_eq!(
        validate_manifest(&manifest),
        Err(ManifestSdkError::FieldTooLong {
            field: "display_name_zh",
        })
    );

    let mut manifest = sample_manifest();
    manifest.vendor = long_text.clone();
    assert_eq!(
        validate_manifest(&manifest),
        Err(ManifestSdkError::FieldTooLong { field: "vendor" })
    );

    let mut manifest = sample_manifest();
    manifest.params[0].stable_key = long_text.clone();
    assert_eq!(
        validate_manifest(&manifest),
        Err(ManifestSdkError::FieldTooLong {
            field: "param.stable_key",
        })
    );

    let mut manifest = sample_manifest();
    manifest.tags.insert(long_text.clone());
    assert_eq!(
        validate_manifest(&manifest),
        Err(ManifestSdkError::FieldTooLong { field: "tags" })
    );

    let mut manifest = sample_manifest();
    manifest.metadata.insert("k".to_string(), long_text);
    assert_eq!(
        validate_manifest(&manifest),
        Err(ManifestSdkError::FieldTooLong {
            field: "metadata.value",
        })
    );
}

#[test]
fn missing_io_capability_rejected() {
    let mut manifest = sample_manifest();
    manifest.capabilities.clear();
    manifest
        .capabilities
        .insert(PluginCapability::TempoSyncRead);
    assert_eq!(
        validate_manifest(&manifest),
        Err(ManifestSdkError::MissingIoCapability)
    );
}

#[test]
fn fingerprint_idempotent_and_sensitive_to_changes() -> Result<(), ManifestSdkError> {
    let base = sample_manifest();
    let fp1 = compute_manifest_fingerprint(&base)?;
    let fp2 = compute_manifest_fingerprint(&base)?;
    assert_eq!(fp1, fp2);

    let mut changed_name = base.clone();
    changed_name.display_name_zh = "动态均衡器".to_string();
    assert_ne!(fp1, compute_manifest_fingerprint(&changed_name)?);

    let mut changed_latency = base.clone();
    changed_latency.reported_latency_samples = 64;
    assert_ne!(fp1, compute_manifest_fingerprint(&changed_latency)?);

    let mut changed_param = base.clone();
    changed_param.params[0].default_norm = 0.75;
    assert_ne!(fp1, compute_manifest_fingerprint(&changed_param)?);

    let mut changed_meta = base;
    changed_meta
        .metadata
        .insert("tier".to_string(), "pro".to_string());
    assert_ne!(fp1, compute_manifest_fingerprint(&changed_meta)?);

    Ok(())
}

#[test]
fn abi_compatibility_matrix() {
    let host = PluginAbiVersion {
        major: 2,
        minor: 3,
        patch: 1,
    };
    assert!(check_abi_compatible(
        host,
        PluginAbiVersion {
            major: 2,
            minor: 3,
            patch: 9,
        }
    ));
    assert!(check_abi_compatible(
        host,
        PluginAbiVersion {
            major: 2,
            minor: 0,
            patch: 0,
        }
    ));
    assert!(!check_abi_compatible(
        host,
        PluginAbiVersion {
            major: 2,
            minor: 4,
            patch: 0,
        }
    ));
    assert!(!check_abi_compatible(
        host,
        PluginAbiVersion {
            major: 1,
            minor: 3,
            patch: 0,
        }
    ));
}

#[test]
fn registry_json_roundtrip_exact() -> Result<(), ManifestSdkError> {
    let manifest = sample_manifest();
    let mut entries = BTreeMap::new();
    entries.insert(manifest.plugin_id.clone(), manifest);

    let registry = PluginManifestRegistry {
        schema_version: PLUGIN_MANIFEST_SCHEMA_VERSION,
        entries,
    };

    let encoded = encode_manifest_registry_json(&registry)?;
    let decoded = decode_manifest_registry_json(&encoded)?;
    assert_eq!(registry, decoded);
    Ok(())
}

#[test]
fn registry_decode_rejects_bad_schema_and_mismatched_key() {
    let bad_schema = r#"{"schema_version":2,"entries":{}}"#;
    assert_eq!(
        decode_manifest_registry_json(bad_schema),
        Err(ManifestSdkError::UnsupportedSchema { found: 2 })
    );

    let manifest = sample_manifest();
    let mut entries = BTreeMap::new();
    entries.insert("wrong.key".to_string(), manifest);
    let mismatched = PluginManifestRegistry {
        schema_version: PLUGIN_MANIFEST_SCHEMA_VERSION,
        entries,
    };
    assert_eq!(
        encode_manifest_registry_json(&mismatched),
        Err(ManifestSdkError::InvalidPluginId {
            plugin_id: "wrong.key".to_string(),
        })
    );
}

#[test]
fn registry_decode_rejects_malformed_json() {
    let err = decode_manifest_registry_json("{not-valid-json");
    assert!(matches!(err, Err(ManifestSdkError::CodecError { .. })));
}

#[test]
fn error_messages_are_simplified_chinese() {
    let errors = [
        ManifestSdkError::UnsupportedSchema { found: 2 },
        ManifestSdkError::InvalidPluginId {
            plugin_id: "bad".to_string(),
        },
        ManifestSdkError::TooManyParams {
            count: 257,
            limit: 256,
        },
        ManifestSdkError::DuplicateParamId { param_id: 1 },
        ManifestSdkError::InvalidDefaultNorm { param_id: 1 },
        ManifestSdkError::InvalidPhysicalRange { param_id: 1 },
        ManifestSdkError::FieldTooLong { field: "vendor" },
        ManifestSdkError::MissingIoCapability,
        ManifestSdkError::CodecError {
            message: "格式错误".to_string(),
        },
    ];
    for error in errors {
        let msg = error.to_string();
        assert!(!msg.is_empty());
        assert!(msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}
