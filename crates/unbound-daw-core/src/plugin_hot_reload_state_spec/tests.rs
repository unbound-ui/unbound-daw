use super::*;

fn sample_snapshot() -> HotReloadStateSnapshot {
    let mut params = BTreeMap::new();
    let p1 = CapturedParam::new(
        1,
        "drive".to_string(),
        ParamValue::Normalized(0.75),
        true,
        false,
    )
    .ok();
    let p2 = CapturedParam::new(
        2,
        "legacy_tone".to_string(),
        ParamValue::Normalized(0.40),
        true,
        true,
    )
    .ok();
    let p3 = CapturedParam::new(
        3,
        "mode".to_string(),
        ParamValue::ChoiceIndex(2),
        false,
        false,
    )
    .ok();
    let p4 = CapturedParam::new(
        4,
        "oversample".to_string(),
        ParamValue::Toggle(true),
        false,
        true,
    )
    .ok();
    let p5 = CapturedParam::new(5, "seed".to_string(), ParamValue::Integer(42), false, false).ok();
    for p in [p1, p2, p3, p4, p5].into_iter().flatten() {
        params.insert(p.stable_key.clone(), p);
    }
    match HotReloadStateSnapshot::seal(
        "unbound.fx.saturator".to_string(),
        7,
        ReloadSchemaVersion::new(1, 0, 0),
        48_000,
        false,
        0.8,
        params,
        vec![0x10, 0x20, 0xab, 0xff],
        128,
    ) {
        Ok(s) => s,
        Err(_) => unreachable_free_default(),
    }
}

fn unreachable_free_default() -> HotReloadStateSnapshot {
    HotReloadStateSnapshot {
        plugin_id: String::new(),
        instance_id: 0,
        from_version: ReloadSchemaVersion::new(0, 0, 0),
        sample_rate_hz: 0,
        bypassed: false,
        wet_mix: 0.0,
        params: BTreeMap::new(),
        opaque_chunk: Vec::new(),
        captured_at_block: 0,
        checksum_fnv64: 0,
    }
}

fn sample_target() -> HotReloadTargetSpec {
    let mut params = BTreeMap::new();
    params.insert(
        "drive".to_string(),
        TargetParamSpec {
            param_id: 1,
            stable_key: "drive".to_string(),
            default_value: ParamValue::Normalized(0.5),
            automatable: true,
            bypass_sensitive: false,
            deprecated: false,
        },
    );
    params.insert(
        "tone".to_string(),
        TargetParamSpec {
            param_id: 2,
            stable_key: "tone".to_string(),
            default_value: ParamValue::Normalized(0.5),
            automatable: true,
            bypass_sensitive: true,
            deprecated: false,
        },
    );
    params.insert(
        "mode".to_string(),
        TargetParamSpec {
            param_id: 3,
            stable_key: "mode".to_string(),
            default_value: ParamValue::ChoiceIndex(0),
            automatable: false,
            bypass_sensitive: false,
            deprecated: false,
        },
    );
    params.insert(
        "oversample".to_string(),
        TargetParamSpec {
            param_id: 4,
            stable_key: "oversample".to_string(),
            default_value: ParamValue::Toggle(false),
            automatable: false,
            bypass_sensitive: true,
            deprecated: false,
        },
    );
    params.insert(
        "seed".to_string(),
        TargetParamSpec {
            param_id: 5,
            stable_key: "seed".to_string(),
            default_value: ParamValue::Integer(0),
            automatable: false,
            bypass_sensitive: false,
            deprecated: false,
        },
    );
    params.insert(
        "output_trim".to_string(),
        TargetParamSpec {
            param_id: 6,
            stable_key: "output_trim".to_string(),
            default_value: ParamValue::Normalized(0.5),
            automatable: true,
            bypass_sensitive: false,
            deprecated: false,
        },
    );

    HotReloadTargetSpec {
        plugin_id: "unbound.fx.saturator".to_string(),
        target_version: ReloadSchemaVersion::new(1, 2, 0),
        params,
        rules: vec![
            ParamMigrationRule::RenameKey {
                old_key: "legacy_tone".to_string(),
                new_key: "tone".to_string(),
            },
            ParamMigrationRule::LinearRescale {
                key: "drive".to_string(),
                scale: 1.5,
                offset: 0.0,
            },
            ParamMigrationRule::ClampNormalized {
                key: "tone".to_string(),
                min: 0.1,
                max: 0.9,
            },
            ParamMigrationRule::DropLegacy {
                key: "obsolete".to_string(),
            },
        ],
        accepts_opaque_chunk: true,
        max_opaque_chunk_bytes: 1024,
        preserve_bypass_on_reload: true,
    }
}

#[test]
fn limits_and_version_helpers_work() {
    assert_eq!(max_snapshot_params(), 256);
    assert_eq!(max_opaque_chunk_bytes(), 1_048_576);
    assert_eq!(max_migration_rules(), 256);

    let v10 = ReloadSchemaVersion::new(1, 0, 0);
    let v12 = ReloadSchemaVersion::new(1, 2, 0);
    let v20 = ReloadSchemaVersion::new(2, 0, 0);
    assert!(v10.is_compatible_with(v12));
    assert!(v10.is_upgrade_to(v12));
    assert!(!v12.is_upgrade_to(v10));
    assert!(!v10.is_compatible_with(v20));
    assert_eq!(v12.format_label(), "1.2.0");
}

#[test]
fn canonical_roundtrip_and_tamper_detection() {
    let snap = sample_snapshot();
    assert!(snap.verify_checksum().is_ok());

    let encoded = snap.encode_canonical();
    assert!(encoded.is_ok());
    let text = encoded.unwrap_or_default();
    let decoded = HotReloadStateSnapshot::decode_canonical(&text);
    assert_eq!(decoded, Ok(snap.clone()));

    let mut tampered = snap;
    tampered.wet_mix = 0.25;
    assert_eq!(
        tampered.verify_checksum(),
        Err(HotReloadStateError::ChecksumMismatch)
    );
}

#[test]
fn session_lifecycle_commit_and_rollback() {
    let snap = sample_snapshot();
    let target = sample_target();
    let mut session = HotReloadSession::default();
    assert_eq!(session.state(), HotReloadTransactionState::Idle);
    assert!(session.checkpoint().is_none());
    assert!(session.last_report().is_none());

    assert_eq!(
        session.commit_reload(),
        Err(HotReloadStateError::InvalidTransactionState)
    );
    assert!(session.begin_capture(snap.clone()).is_ok());
    assert_eq!(session.state(), HotReloadTransactionState::Captured);
    assert_eq!(session.checkpoint(), Some(&snap));

    let plan = session.plan_reload(&target, ReloadPolicy::SafeBypassOnWarning);
    assert!(plan.is_ok());
    assert_eq!(session.state(), HotReloadTransactionState::Validated);
    if let Ok(p) = plan {
        assert_eq!(p.preserved_count, 3);
        assert_eq!(p.migrated_count, 1);
        assert_eq!(p.clamped_count, 1);
        assert_eq!(p.defaulted_count, 1);
        assert_eq!(p.dropped_count, 0);
        assert!(p.result_bypassed);
        assert_eq!(p.warning_count, 2);
        assert!(!p.items.is_empty());
        assert_eq!(p.restored_opaque_chunk, vec![0x10, 0x20, 0xab, 0xff]);
    }

    let report = session.commit_reload();
    assert!(report.is_ok());
    assert_eq!(session.state(), HotReloadTransactionState::Applied);
    assert!(session.last_report().is_some());
    if let Ok(r) = report {
        assert_eq!(r.plugin_id, "unbound.fx.saturator");
        assert_eq!(r.opaque_chunk_bytes, 4);
        assert_eq!(r.checksum_fnv64, snap.checksum_fnv64);
    }

    let rolled = session.rollback();
    assert_eq!(rolled, Ok(snap));
    assert_eq!(session.state(), HotReloadTransactionState::RolledBack);
}

#[test]
fn strict_and_best_effort_policies_handle_drift() {
    let snap = sample_snapshot();
    let mut target = sample_target();
    assert_eq!(
        build_hot_reload_plan(&snap, &target, ReloadPolicy::Strict),
        Err(HotReloadStateError::StrictMissingRequiredParam)
    );

    target.params.remove("output_trim");
    let best = build_hot_reload_plan(&snap, &target, ReloadPolicy::PreserveBestEffort);
    assert!(best.is_ok());
    if let Ok(plan) = best {
        assert!(!plan.result_bypassed);
    }

    target.params.insert(
        "mode".to_string(),
        TargetParamSpec {
            param_id: 3,
            stable_key: "mode".to_string(),
            default_value: ParamValue::Toggle(false),
            automatable: false,
            bypass_sensitive: false,
            deprecated: false,
        },
    );
    assert_eq!(
        build_hot_reload_plan(&snap, &target, ReloadPolicy::Strict),
        Err(HotReloadStateError::StrictTypeMismatch)
    );

    let mut drop_target = sample_target();
    drop_target.params.remove("seed");
    drop_target.params.remove("output_trim");
    assert_eq!(
        build_hot_reload_plan(&snap, &drop_target, ReloadPolicy::Strict),
        Err(HotReloadStateError::StrictDroppedLegacyParam)
    );
}

#[test]
fn rejects_invalid_inputs_and_chinese_error_messages() {
    let snap = sample_snapshot();
    let mut bad_target = sample_target();
    bad_target.plugin_id = "other.plugin".to_string();
    assert_eq!(
        build_hot_reload_plan(&snap, &bad_target, ReloadPolicy::PreserveBestEffort),
        Err(HotReloadStateError::PluginIdMismatch)
    );

    let mut incompatible = sample_target();
    incompatible.target_version = ReloadSchemaVersion::new(2, 0, 0);
    assert_eq!(
        build_hot_reload_plan(&snap, &incompatible, ReloadPolicy::PreserveBestEffort),
        Err(HotReloadStateError::IncompatibleSchemaVersion)
    );

    let mut no_opaque = sample_target();
    no_opaque.accepts_opaque_chunk = false;
    assert_eq!(
        build_hot_reload_plan(&snap, &no_opaque, ReloadPolicy::PreserveBestEffort),
        Err(HotReloadStateError::OpaqueChunkRejected)
    );

    let mut small_opaque = sample_target();
    small_opaque.max_opaque_chunk_bytes = 2;
    assert_eq!(
        build_hot_reload_plan(&snap, &small_opaque, ReloadPolicy::PreserveBestEffort),
        Err(HotReloadStateError::OpaqueChunkTooLarge)
    );

    let mut bad_rule = sample_target();
    bad_rule.rules.push(ParamMigrationRule::ClampNormalized {
        key: "drive".to_string(),
        min: 0.8,
        max: 0.2,
    });
    assert_eq!(
        bad_rule.validate(),
        Err(HotReloadStateError::InvalidMigrationRule)
    );

    assert_eq!(
        HotReloadStateSnapshot::decode_canonical("BAD_HEADER"),
        Err(HotReloadStateError::InvalidSerializedFormat)
    );
    assert_eq!(
        hex_decode("abc"),
        Err(HotReloadStateError::InvalidHexEncoding)
    );

    let all_errors = [
        HotReloadStateError::EmptyPluginId,
        HotReloadStateError::PluginIdTooLong,
        HotReloadStateError::EmptyParamKey,
        HotReloadStateError::ParamKeyTooLong,
        HotReloadStateError::TooManyParams,
        HotReloadStateError::TooManyRules,
        HotReloadStateError::InvalidSampleRate,
        HotReloadStateError::InvalidWetMix,
        HotReloadStateError::NonFiniteValue,
        HotReloadStateError::NormalizedOutOfRange,
        HotReloadStateError::OpaqueChunkTooLarge,
        HotReloadStateError::OpaqueChunkRejected,
        HotReloadStateError::DuplicateParamId,
        HotReloadStateError::ParamKeyMismatch,
        HotReloadStateError::IncompatibleSchemaVersion,
        HotReloadStateError::PluginIdMismatch,
        HotReloadStateError::ChecksumMismatch,
        HotReloadStateError::StrictMissingRequiredParam,
        HotReloadStateError::StrictDroppedLegacyParam,
        HotReloadStateError::StrictTypeMismatch,
        HotReloadStateError::InvalidMigrationRule,
        HotReloadStateError::InvalidTransactionState,
        HotReloadStateError::InvalidSerializedFormat,
        HotReloadStateError::InvalidHexEncoding,
    ];
    for err in all_errors {
        let text = err.to_string();
        assert!(!text.is_empty());
        assert!(text.chars().all(|c| !c.is_ascii_alphabetic()));
    }
}
