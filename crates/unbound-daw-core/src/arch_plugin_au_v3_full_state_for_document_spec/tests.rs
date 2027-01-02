use std::collections::{BTreeMap, BTreeSet};

use super::{
    AuV3AssetResolutionContext, AuV3AssetResolutionStatus, AuV3ComponentIdentity,
    AuV3ComponentType, AuV3DocumentPayloadKind, AuV3DocumentState, AuV3DocumentStateError,
    AuV3ExternalAssetKind, AuV3ExternalAssetPolicy, AuV3ExternalAssetRef, AuV3MigrationRegistry,
    AuV3MigrationStep, AuV3ParameterSnapshot, AuV3SchemaVersion, AuV3SerializationLimits,
    AuV3SerializationScope, AuV3StateValue, build_portable_asset_manifest, decode_canonical_text,
    encode_canonical_text, fnv1a_64, migrate_document_state, normalize_relative_asset_path,
    resolve_document_assets, seal_document_digest, validate_document_state, verify_document_digest,
};

fn sample_state() -> AuV3DocumentState {
    let mut parameters = BTreeMap::new();
    let p0 = match AuV3ParameterSnapshot::from_f32(101, 0.75, 64, true) {
        Ok(v) => v,
        Err(e) => {
            assert!(e.to_string().is_empty());
            AuV3ParameterSnapshot {
                address: 101,
                value_bits: 0,
                ramp_frames: 0,
                normalized: true,
            }
        }
    };
    parameters.insert(101, p0);

    let mut custom_keys = BTreeMap::new();
    custom_keys.insert("mode".to_string(), AuV3StateValue::Text("warm".to_string()));
    custom_keys.insert("oversample".to_string(), AuV3StateValue::Int(4));
    custom_keys.insert("bypass".to_string(), AuV3StateValue::Bool(false));

    let payload = b"ir-sample-data".to_vec();
    let mut assets = BTreeMap::new();
    assets.insert(
        "ir_main".to_string(),
        AuV3ExternalAssetRef {
            asset_id: "ir_main".to_string(),
            kind: AuV3ExternalAssetKind::ImpulseResponse,
            relative_path: "assets/ir/hall.wav".to_string(),
            byte_size: payload.len() as u64,
            fnv1a_64: fnv1a_64(&payload),
            embedded_payload: Some(payload),
            bookmark_token: None,
            bookmark_epoch_sec: None,
            policy: AuV3ExternalAssetPolicy::EmbeddedCopy,
        },
    );

    let mut state = AuV3DocumentState {
        schema_version: AuV3SchemaVersion::new(1, 0, 0),
        identity: AuV3ComponentIdentity {
            component_type: AuV3ComponentType::Effect,
            subtype: "rvb1".to_string(),
            manufacturer: "UBND".to_string(),
            version_packed: 0x0001_0203,
        },
        document_id: "doc-alpha".to_string(),
        instance_id: "inst-01".to_string(),
        payload_kind: AuV3DocumentPayloadKind::FullStateForDocument,
        scope: AuV3SerializationScope::PortableBundle,
        preset_name: Some("大厅混响".to_string()),
        parameters,
        custom_keys,
        assets,
        sandbox_epoch_sec: 1_700_000_100,
        content_digest: 0,
    };
    seal_document_digest(&mut state);
    state
}

#[test]
fn roundtrip_encode_decode_preserves_state_and_digest() {
    let state = sample_state();
    let limits = AuV3SerializationLimits::default();
    let encoded = encode_canonical_text(&state, &limits);
    assert!(encoded.is_ok());
    let text = match encoded {
        Ok(t) => t,
        Err(_) => return,
    };
    let decoded = decode_canonical_text(&text, &limits);
    assert_eq!(decoded, Ok(state));
}

#[test]
fn digest_detects_tampering() {
    let mut state = sample_state();
    assert!(verify_document_digest(&state).is_ok());
    state.sandbox_epoch_sec += 1;
    let err = verify_document_digest(&state);
    assert!(matches!(
        err,
        Err(AuV3DocumentStateError::DocumentDigestMismatch { .. })
    ));
}

#[test]
fn asset_path_normalization_blocks_traversal_and_absolute() {
    assert_eq!(
        normalize_relative_asset_path("a", "assets/./ir/hall.wav"),
        Ok("assets/ir/hall.wav".to_string())
    );
    assert!(matches!(
        normalize_relative_asset_path("a", "../secret.wav"),
        Err(AuV3DocumentStateError::InvalidAssetPath { .. })
    ));
    assert!(matches!(
        normalize_relative_asset_path("a", "/etc/passwd"),
        Err(AuV3DocumentStateError::InvalidAssetPath { .. })
    ));
    assert!(matches!(
        normalize_relative_asset_path("a", "file:sample.wav"),
        Err(AuV3DocumentStateError::InvalidAssetPath { .. })
    ));
}

#[test]
fn migration_pipeline_renames_defaults_removes_and_remaps() {
    let state = sample_state();
    let mut registry = AuV3MigrationRegistry::new();
    let mut renames = BTreeMap::new();
    renames.insert("mode".to_string(), "voicing_mode".to_string());
    let mut removed = BTreeSet::new();
    removed.insert("bypass".to_string());
    let mut defaults = BTreeMap::new();
    defaults.insert("tail_mode".to_string(), AuV3StateValue::Int(1));
    let mut param_map = BTreeMap::new();
    param_map.insert(101, 201);

    let reg1 = registry.register(AuV3MigrationStep {
        from_version: AuV3SchemaVersion::new(1, 0, 0),
        to_version: AuV3SchemaVersion::new(1, 1, 0),
        description: "重命名 mode 并迁移参数地址".to_string(),
        key_renames: renames,
        default_values: defaults,
        removed_keys: removed,
        param_address_map: param_map,
    });
    assert!(reg1.is_ok());

    let mut defaults_v2 = BTreeMap::new();
    defaults_v2.insert(
        "engine_tag".to_string(),
        AuV3StateValue::Text("v2".to_string()),
    );
    let reg2 = registry.register(AuV3MigrationStep {
        from_version: AuV3SchemaVersion::new(1, 1, 0),
        to_version: AuV3SchemaVersion::new(2, 0, 0),
        description: "补齐 engine_tag".to_string(),
        key_renames: BTreeMap::new(),
        default_values: defaults_v2,
        removed_keys: BTreeSet::new(),
        param_address_map: BTreeMap::new(),
    });
    assert!(reg2.is_ok());

    let migrated = migrate_document_state(&state, AuV3SchemaVersion::new(2, 0, 0), &registry);
    let (next, report) = match migrated {
        Ok(pair) => pair,
        Err(_) => {
            assert!(migrated.is_ok());
            return;
        }
    };
    assert_eq!(next.schema_version, AuV3SchemaVersion::new(2, 0, 0));
    assert!(next.custom_keys.contains_key("voicing_mode"));
    assert!(!next.custom_keys.contains_key("mode"));
    assert!(!next.custom_keys.contains_key("bypass"));
    assert!(next.custom_keys.contains_key("tail_mode"));
    assert!(next.custom_keys.contains_key("engine_tag"));
    assert!(next.parameters.contains_key(&201));
    assert!(!next.parameters.contains_key(&101));
    assert_eq!(report.renamed_keys, 1);
    assert_eq!(report.removed_keys, 1);
    assert_eq!(report.inserted_defaults, 2);
    assert_eq!(report.remapped_parameters, 1);
    assert!(verify_document_digest(&next).is_ok());

    let downgrade = migrate_document_state(&next, AuV3SchemaVersion::new(1, 0, 0), &registry);
    assert!(matches!(
        downgrade,
        Err(AuV3DocumentStateError::MigrationDowngrade { .. })
    ));
}

#[test]
fn resolve_assets_handles_embedded_relative_relocated_bookmark_and_placeholder() {
    let mut state = sample_state();
    let sample_digest = fnv1a_64(b"kick-bytes");
    state.assets.insert(
        "kick".to_string(),
        AuV3ExternalAssetRef {
            asset_id: "kick".to_string(),
            kind: AuV3ExternalAssetKind::AudioSample,
            relative_path: "samples/old/kick.wav".to_string(),
            byte_size: 10,
            fnv1a_64: sample_digest,
            embedded_payload: None,
            bookmark_token: None,
            bookmark_epoch_sec: None,
            policy: AuV3ExternalAssetPolicy::RelativeOnly,
        },
    );
    state.assets.insert(
        "user_wt".to_string(),
        AuV3ExternalAssetRef {
            asset_id: "user_wt".to_string(),
            kind: AuV3ExternalAssetKind::Wavetable,
            relative_path: "wt/custom.wt".to_string(),
            byte_size: 128,
            fnv1a_64: 0x1234,
            embedded_payload: None,
            bookmark_token: Some("bm-ok".to_string()),
            bookmark_epoch_sec: Some(1_700_000_000),
            policy: AuV3ExternalAssetPolicy::SecurityScopedBookmark,
        },
    );
    state.assets.insert(
        "opt_ir".to_string(),
        AuV3ExternalAssetRef {
            asset_id: "opt_ir".to_string(),
            kind: AuV3ExternalAssetKind::ImpulseResponse,
            relative_path: "ir/missing.wav".to_string(),
            byte_size: 64,
            fnv1a_64: 0x5678,
            embedded_payload: None,
            bookmark_token: None,
            bookmark_epoch_sec: None,
            policy: AuV3ExternalAssetPolicy::AllowMissingPlaceholder,
        },
    );
    seal_document_digest(&mut state);

    let mut available_relative = BTreeMap::new();
    available_relative.insert("samples/new/kick.wav".to_string(), (10, sample_digest));
    let mut relocation_table = BTreeMap::new();
    relocation_table.insert(
        "samples/old/kick.wav".to_string(),
        "samples/new/kick.wav".to_string(),
    );
    let mut valid_bookmark_tokens = BTreeSet::new();
    valid_bookmark_tokens.insert("bm-ok".to_string());

    let ctx = AuV3AssetResolutionContext {
        available_relative,
        relocation_table,
        valid_bookmark_tokens,
        now_epoch_sec: 1_700_000_500,
        bookmark_ttl_sec: 3600,
    };
    let report = resolve_document_assets(&state, &ctx);
    let ok = match report {
        Ok(r) => r,
        Err(_) => {
            assert!(report.is_ok());
            return;
        }
    };
    assert_eq!(ok.relocated_count, 1);
    assert_eq!(ok.placeholder_count, 1);
    assert_eq!(
        ok.statuses.get("ir_main"),
        Some(&AuV3AssetResolutionStatus::ResolvedEmbedded)
    );
    assert_eq!(
        ok.statuses.get("kick"),
        Some(&AuV3AssetResolutionStatus::Relocated {
            new_relative_path: "samples/new/kick.wav".to_string()
        })
    );
    assert_eq!(
        ok.statuses.get("user_wt"),
        Some(&AuV3AssetResolutionStatus::ResolvedBookmark)
    );
    assert_eq!(
        ok.statuses.get("opt_ir"),
        Some(&AuV3AssetResolutionStatus::MissingPlaceholder)
    );

    let manifest = build_portable_asset_manifest(&state);
    assert_eq!(manifest.len(), 4);
    assert!(
        manifest
            .iter()
            .any(|e| e.asset_id == "kick" && e.requires_embedding)
    );
    assert!(
        manifest
            .iter()
            .any(|e| e.asset_id == "ir_main" && !e.requires_embedding)
    );
}

#[test]
fn validate_rejects_expired_bookmark_and_non_finite_float() {
    let mut state = sample_state();
    state.custom_keys.insert(
        "bad_float".to_string(),
        AuV3StateValue::FloatBits(f64::NAN.to_bits()),
    );
    let limits = AuV3SerializationLimits::default();
    assert!(matches!(
        validate_document_state(&state, &limits),
        Err(AuV3DocumentStateError::InvalidFloatValue { .. })
    ));

    let mut state2 = sample_state();
    state2.sandbox_epoch_sec = 1_700_050_000;
    state2.assets.insert(
        "bm".to_string(),
        AuV3ExternalAssetRef {
            asset_id: "bm".to_string(),
            kind: AuV3ExternalAssetKind::UserAsset,
            relative_path: "user/a.bin".to_string(),
            byte_size: 4,
            fnv1a_64: 1,
            embedded_payload: None,
            bookmark_token: Some("tok".to_string()),
            bookmark_epoch_sec: Some(1_700_000_000),
            policy: AuV3ExternalAssetPolicy::SecurityScopedBookmark,
        },
    );
    let tight = AuV3SerializationLimits {
        bookmark_ttl_sec: 100,
        ..AuV3SerializationLimits::default()
    };
    assert!(matches!(
        validate_document_state(&state2, &tight),
        Err(AuV3DocumentStateError::ExpiredBookmark { .. })
    ));
}
