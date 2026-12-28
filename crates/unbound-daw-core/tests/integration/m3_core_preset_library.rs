use std::collections::BTreeMap;

use unbound_daw_core::{
    AudioAssetId, DrumSamplerPresetPayload, FiniteF64, ImportAction, ImportConflictPolicy,
    MasteringChainPresetPayload, MasteringPresetKind, NodeKindId, NonEmptyString,
    PRESET_SCHEMA_VERSION_V1, ParamKey, ParamValue, PatchGraph, PatchNode, PatchNodeId,
    PresetCatalog, PresetCategory, PresetEnvelopeV1, PresetId, PresetKind, PresetLibraryError,
    PresetMetadata, PresetPayload, PresetQuery, PresetSortOrder, PresetTag, SamplerFilterAdsr,
    SamplerFilterKind, SamplerKeyRange, SamplerMatrixSpec, SamplerVelocityRange, SamplerZoneId,
    SamplerZoneSpec, SynthPatchPresetPayload, TagMatchMode, TrackId, build_empty_macro_bank,
    build_mastering_preset, export_bundle_json, export_preset_json, import_preset_json,
    normalize_tag_set, validate_preset_envelope,
};

fn make_synth_preset(
    id: &str,
    name: &str,
    category: &str,
    tags: &[&str],
    builtin_readonly: bool,
) -> PresetEnvelopeV1 {
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("cutoff_hz").unwrap(),
        ParamValue::Float(FiniteF64::new(420.0).unwrap()),
    );
    let node = PatchNode {
        id: PatchNodeId::new(1),
        kind: NodeKindId::new("synth.saw_osc").unwrap(),
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    };
    let mut default_params = BTreeMap::new();
    default_params.insert(ParamKey::new("cutoff_hz").unwrap(), 420.0);
    default_params.insert(ParamKey::new("detune_cents").unwrap(), -0.0);

    PresetEnvelopeV1::new(
        PresetMetadata {
            id: PresetId::new(id).unwrap(),
            name: NonEmptyString::new(name).unwrap(),
            kind: PresetKind::SynthPatch,
            category: PresetCategory::new(category).unwrap(),
            tags: normalize_tag_set(tags).unwrap(),
            author: NonEmptyString::new("Studio Engineer").unwrap(),
            source: NonEmptyString::new("user-library").unwrap(),
            schema_version: PRESET_SCHEMA_VERSION_V1,
            builtin_readonly,
            description: Some("White-box saw lead preset".to_string()),
        },
        PresetPayload::SynthPatch(Box::new(SynthPatchPresetPayload {
            patch: PatchGraph::new(node),
            macro_bank: Some(build_empty_macro_bank().unwrap()),
            default_params,
        })),
    )
}

fn make_drum_preset(id: &str, name: &str, category: &str, tags: &[&str]) -> PresetEnvelopeV1 {
    let zone = SamplerZoneSpec {
        zone_id: SamplerZoneId::new(1).unwrap(),
        name: NonEmptyString::new("Snare Hit").unwrap(),
        asset_id: AudioAssetId::new(501),
        key_range: SamplerKeyRange::new(38, 38).unwrap(),
        root_key: 38,
        velocity_range: SamplerVelocityRange::new(1, 127).unwrap(),
        start_frame: 0,
        end_frame: 12_000,
        loop_range: None,
        pitch_semitones: 0,
        pitch_cents: 0.0,
        gain_db: -1.5,
        pan: 0.0,
        filter_adsr: SamplerFilterAdsr {
            filter_kind: SamplerFilterKind::LowPass,
            cutoff_hz: 12_000.0,
            resonance: 0.2,
            attack_ms: 1.0,
            decay_ms: 120.0,
            sustain: 0.5,
            release_ms: 60.0,
            envelope_amount: 0.1,
        },
        round_robin_group: None,
        round_robin_order: 0,
        choke_group: None,
    };
    let matrix = SamplerMatrixSpec {
        track_id: TrackId::new(2),
        name: NonEmptyString::new(name).unwrap(),
        max_polyphony: 8,
        choke_fade_ms: 4.0,
        zones: vec![zone],
    };
    PresetEnvelopeV1::new(
        PresetMetadata {
            id: PresetId::new(id).unwrap(),
            name: NonEmptyString::new(name).unwrap(),
            kind: PresetKind::DrumSamplerKit,
            category: PresetCategory::new(category).unwrap(),
            tags: normalize_tag_set(tags).unwrap(),
            author: NonEmptyString::new("Beat Lab").unwrap(),
            source: NonEmptyString::new("user-library").unwrap(),
            schema_version: PRESET_SCHEMA_VERSION_V1,
            builtin_readonly: false,
            description: Some("Crisp acoustic snare kit".to_string()),
        },
        PresetPayload::DrumSamplerKit(Box::new(DrumSamplerPresetPayload {
            matrix,
            macro_bank: None,
        })),
    )
}

fn make_mastering_preset(id: &str, name: &str, category: &str, tags: &[&str]) -> PresetEnvelopeV1 {
    let chain = build_mastering_preset(MasteringPresetKind::WarmTape, None).unwrap();
    PresetEnvelopeV1::new(
        PresetMetadata {
            id: PresetId::new(id).unwrap(),
            name: NonEmptyString::new(name).unwrap(),
            kind: PresetKind::MasteringChain,
            category: PresetCategory::new(category).unwrap(),
            tags: normalize_tag_set(tags).unwrap(),
            author: NonEmptyString::new("Mastering House").unwrap(),
            source: NonEmptyString::new("user-library").unwrap(),
            schema_version: PRESET_SCHEMA_VERSION_V1,
            builtin_readonly: false,
            description: Some("Analog tape mastering polish".to_string()),
        },
        PresetPayload::MasteringChain(Box::new(MasteringChainPresetPayload {
            chain,
            macro_bank: Some(build_empty_macro_bank().unwrap()),
        })),
    )
}

#[test]
fn builtins_are_valid_and_readonly_protected() {
    let mut catalog = PresetCatalog::with_builtins().unwrap();
    assert_eq!(catalog.len(), 3);

    let builtin_id = PresetId::new("builtin.synth.warm_sub_bass").unwrap();
    let existing = catalog.get(&builtin_id).unwrap().clone();
    assert!(existing.metadata.builtin_readonly);

    let remove_err = catalog.remove(&builtin_id).unwrap_err();
    assert!(matches!(
        remove_err,
        PresetLibraryError::ReadonlyBuiltinPreset { .. }
    ));

    let overwrite_err = catalog
        .insert(existing.clone(), ImportConflictPolicy::Overwrite)
        .unwrap_err();
    assert!(matches!(
        overwrite_err,
        PresetLibraryError::ReadonlyBuiltinPreset { .. }
    ));

    let renamed = catalog
        .insert(existing, ImportConflictPolicy::RenameCopy)
        .unwrap();
    assert_eq!(
        renamed.final_id.as_str(),
        "builtin.synth.warm_sub_bass_copy_1"
    );
    assert!(
        !catalog
            .get(&renamed.final_id)
            .unwrap()
            .metadata
            .builtin_readonly
    );
    assert_eq!(catalog.len(), 4);
}

#[test]
fn catalog_search_filters_and_deterministic_sorting() {
    let mut catalog_a = PresetCatalog::new();
    let mut catalog_b = PresetCatalog::new();

    let p1 = make_synth_preset(
        "user.synth.lead_alpha",
        "Alpha Lead",
        "Synth/Lead/Analog",
        &["Lead", "analog", "ANALOG", "bright"],
        false,
    );
    let p2 = make_synth_preset(
        "user.synth.pad_beta",
        "Beta Pad",
        "synth/pad",
        &["pad", "warm", "analog"],
        false,
    );
    let p3 = make_drum_preset(
        "user.drums.acoustic_kit",
        "Acoustic Kit",
        "drums/acoustic",
        &["drums", "acoustic", "punchy"],
    );
    let p4 = make_drum_preset(
        "user.drumsticks.fx",
        "Drumstick Click",
        "drumsticks/foley",
        &["foley", "click"],
    );
    let p5 = make_mastering_preset(
        "user.master.warm_tape",
        "Warm Tape Master",
        "mastering/tape",
        &["mastering", "warm", "tape"],
    );

    for p in [&p1, &p2, &p3, &p4, &p5] {
        catalog_a
            .insert(p.clone(), ImportConflictPolicy::Reject)
            .unwrap();
    }
    for p in [&p5, &p3, &p1, &p4, &p2] {
        catalog_b
            .insert(p.clone(), ImportConflictPolicy::Reject)
            .unwrap();
    }

    assert_eq!(catalog_a.list_all(), catalog_b.list_all());

    let synth_only = catalog_a.search(&PresetQuery::default().with_kind(PresetKind::SynthPatch));
    assert_eq!(synth_only.len(), 2);
    assert_eq!(synth_only[0].id.as_str(), "user.synth.lead_alpha");
    assert_eq!(synth_only[1].id.as_str(), "user.synth.pad_beta");

    let drums_prefix = catalog_a.search(&PresetQuery::default().with_category_prefix("drums"));
    assert_eq!(drums_prefix.len(), 1);
    assert_eq!(drums_prefix[0].id.as_str(), "user.drums.acoustic_kit");

    let tags_and = catalog_a.search(
        &PresetQuery::default()
            .with_tags(["analog", "warm"])
            .unwrap()
            .with_tag_match(TagMatchMode::All),
    );
    assert_eq!(tags_and.len(), 1);
    assert_eq!(tags_and[0].id.as_str(), "user.synth.pad_beta");

    let tags_or = catalog_a.search(
        &PresetQuery::default()
            .with_tags(["bright", "tape"])
            .unwrap()
            .with_tag_match(TagMatchMode::Any)
            .with_sort_order(PresetSortOrder::IdAsc),
    );
    assert_eq!(tags_or.len(), 2);
    assert_eq!(tags_or[0].id.as_str(), "user.master.warm_tape");
    assert_eq!(tags_or[1].id.as_str(), "user.synth.lead_alpha");

    let keyword_res = catalog_a.search(&PresetQuery::default().with_keyword("TAPE"));
    assert_eq!(keyword_res.len(), 1);
    assert_eq!(keyword_res[0].id.as_str(), "user.master.warm_tape");

    let kind_sorted = catalog_a.search(
        &PresetQuery::default().with_sort_order(PresetSortOrder::KindAscCategoryAscNameAsc),
    );
    let kinds: Vec<PresetKind> = kind_sorted.iter().map(|s| s.kind).collect();
    assert_eq!(
        kinds,
        vec![
            PresetKind::SynthPatch,
            PresetKind::SynthPatch,
            PresetKind::DrumSamplerKit,
            PresetKind::DrumSamplerKit,
            PresetKind::MasteringChain,
        ]
    );
}

#[test]
fn deterministic_export_and_lossless_round_trip() {
    let p_synth = make_synth_preset(
        "user.synth.sub",
        "Sub Saw",
        "synth/bass",
        &["sub", "bass"],
        false,
    );
    let p_drum = make_drum_preset(
        "user.drums.snare",
        "Snare Kit",
        "drums/snare",
        &["drums", "snare"],
    );
    let p_master = make_mastering_preset(
        "user.master.tape",
        "Tape Polish",
        "mastering/tape",
        &["mastering", "tape"],
    );

    let single_json = export_preset_json(&p_synth).unwrap();
    let decoded = import_preset_json(&single_json).unwrap();
    assert_eq!(decoded.metadata, p_synth.metadata);
    assert_eq!(export_preset_json(&decoded).unwrap(), single_json);

    let bundle_a =
        export_bundle_json(&[p_synth.clone(), p_drum.clone(), p_master.clone()]).unwrap();
    let bundle_b = export_bundle_json(&[p_master, p_synth, p_drum]).unwrap();
    assert_eq!(bundle_a, bundle_b);

    let mut catalog = PresetCatalog::new();
    let outcome = catalog
        .import_bundle_json(&bundle_a, ImportConflictPolicy::Reject)
        .unwrap();
    assert_eq!(outcome.records.len(), 3);
    assert_eq!(catalog.export_all_json().unwrap(), bundle_a);
}

#[test]
fn conflict_policies_reject_overwrite_and_rename() {
    let mut catalog = PresetCatalog::new();
    let original = make_synth_preset(
        "user.synth.dup",
        "Original Lead",
        "synth/lead",
        &["lead"],
        false,
    );
    catalog
        .insert(original.clone(), ImportConflictPolicy::Reject)
        .unwrap();

    let updated = make_synth_preset(
        "user.synth.dup",
        "Updated Lead",
        "synth/lead",
        &["lead", "updated"],
        false,
    );

    let reject_err = catalog
        .insert(updated.clone(), ImportConflictPolicy::Reject)
        .unwrap_err();
    assert!(matches!(
        reject_err,
        PresetLibraryError::DuplicatePresetId { .. }
    ));
    assert_eq!(
        catalog
            .get(&PresetId::new("user.synth.dup").unwrap())
            .unwrap()
            .metadata
            .name
            .as_str(),
        "Original Lead"
    );

    let overwrite_rec = catalog
        .insert(updated.clone(), ImportConflictPolicy::Overwrite)
        .unwrap();
    assert_eq!(overwrite_rec.action, ImportAction::Overwritten);
    assert_eq!(
        catalog
            .get(&PresetId::new("user.synth.dup").unwrap())
            .unwrap()
            .metadata
            .name
            .as_str(),
        "Updated Lead"
    );

    let rename_1 = catalog
        .insert(original.clone(), ImportConflictPolicy::RenameCopy)
        .unwrap();
    let rename_2 = catalog
        .insert(original, ImportConflictPolicy::RenameCopy)
        .unwrap();
    assert_eq!(rename_1.final_id.as_str(), "user.synth.dup_copy_1");
    assert_eq!(rename_2.final_id.as_str(), "user.synth.dup_copy_2");
    assert_eq!(catalog.len(), 3);
}

#[test]
fn validation_rejects_bad_schema_tags_non_finite_and_keeps_catalog_unpolluted() {
    let mut catalog = PresetCatalog::with_builtins().unwrap();
    let snapshot_before = catalog.export_all_json().unwrap();

    let bad_version_json = r#"{"schema_version":2,"metadata":{},"payload":{}}"#;
    let err = catalog
        .import_preset_json(bad_version_json, ImportConflictPolicy::Reject)
        .unwrap_err();
    assert!(matches!(
        err,
        PresetLibraryError::UnsupportedSchemaVersion {
            found: 2,
            expected: 1
        }
    ));

    let missing_version_json = r#"{"metadata":{},"payload":{}}"#;
    let err = catalog
        .import_preset_json(missing_version_json, ImportConflictPolicy::Reject)
        .unwrap_err();
    assert!(matches!(err, PresetLibraryError::MissingSchemaVersion));

    assert!(PresetTag::new("invalid tag!").is_err());
    assert!(PresetId::new("bad id with spaces").is_err());
    assert!(PresetCategory::new(["drums", "", "empty"].join("/")).is_err());

    let mut nan_preset =
        make_synth_preset("user.synth.nan", "NaN Synth", "synth/bad", &["bad"], false);
    if let PresetPayload::SynthPatch(ref mut payload) = nan_preset.payload {
        payload
            .default_params
            .insert(ParamKey::new("cutoff_hz").unwrap(), f64::NAN);
    }
    let nan_err = validate_preset_envelope(&nan_preset).unwrap_err();
    assert!(matches!(nan_err, PresetLibraryError::NonFiniteFloat { .. }));

    let mut inf_master =
        make_mastering_preset("user.master.inf", "Inf Master", "mastering/bad", &["bad"]);
    if let PresetPayload::MasteringChain(ref mut payload) = inf_master.payload {
        payload.chain.stereo_width = f64::INFINITY;
    }
    assert!(matches!(
        validate_preset_envelope(&inf_master),
        Err(PresetLibraryError::InvalidMasteringChain { .. })
    ));

    let mut empty_drum =
        make_drum_preset("user.drums.empty", "Empty Kit", "drums/empty", &["empty"]);
    if let PresetPayload::DrumSamplerKit(ref mut payload) = empty_drum.payload {
        payload.matrix.zones.clear();
    }
    assert!(matches!(
        validate_preset_envelope(&empty_drum),
        Err(PresetLibraryError::EmptyPayload { .. })
    ));

    let mut mismatched = make_synth_preset(
        "user.synth.mismatch",
        "Mismatch",
        "synth/bad",
        &["bad"],
        false,
    );
    mismatched.metadata.kind = PresetKind::MasteringChain;
    assert!(matches!(
        validate_preset_envelope(&mismatched),
        Err(PresetLibraryError::KindPayloadMismatch { .. })
    ));

    let good_user_preset = make_synth_preset(
        "user.synth.atomic_first",
        "Atomic First",
        "synth/lead",
        &["atomic"],
        false,
    );
    let batch_err = catalog
        .insert_batch(
            vec![good_user_preset.clone(), nan_preset],
            ImportConflictPolicy::Reject,
        )
        .unwrap_err();
    assert!(matches!(
        batch_err,
        PresetLibraryError::NonFiniteFloat { .. }
    ));
    assert!(!catalog.contains(&PresetId::new("user.synth.atomic_first").unwrap()));
    assert_eq!(catalog.export_all_json().unwrap(), snapshot_before);

    let dup_batch_err = catalog
        .insert_batch(
            vec![good_user_preset.clone(), good_user_preset],
            ImportConflictPolicy::Overwrite,
        )
        .unwrap_err();
    assert!(matches!(
        dup_batch_err,
        PresetLibraryError::DuplicateIdInBatch { .. }
    ));
    assert_eq!(catalog.export_all_json().unwrap(), snapshot_before);
}
