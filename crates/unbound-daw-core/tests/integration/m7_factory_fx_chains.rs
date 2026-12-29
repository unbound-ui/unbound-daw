use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use unbound_daw_core::preset_library::factory_fx_chains::{
    FACTORY_FX_AUTHOR, FACTORY_FX_SOURCE, build_factory_fx_chain_presets,
};
use unbound_daw_core::preset_library::{
    ImportConflictPolicy, PRESET_SCHEMA_VERSION_V1, PresetCatalog, PresetKind, PresetPayload,
    PresetQuery, PresetSortOrder, PresetTag, TagMatchMode, export_bundle_json, export_preset_json,
    import_bundle_json, import_preset_json, validate_preset_envelope,
};
use unbound_daw_core::sampler_mastering::MACRO_SLOT_COUNT;

const SLOT_TARGET_TAGS: [&str; 4] = ["track_insert", "group_bus", "return_bus", "master_bus"];

#[test]
fn factory_fx_chains_pack_meets_count_category_and_metadata_contracts() {
    let presets = build_factory_fx_chain_presets().expect("factory fx chains must build cleanly");
    assert!(
        presets.len() >= 40,
        "expected >= 40 factory fx/mastering presets, got {}",
        presets.len()
    );
    assert_eq!(presets.len(), 46);

    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut category_counts: BTreeMap<String, usize> = BTreeMap::new();

    for preset in &presets {
        validate_preset_envelope(preset).expect("preset must satisfy PresetEnvelopeV1 validation");
        assert_eq!(preset.metadata.schema_version, PRESET_SCHEMA_VERSION_V1);
        assert!(preset.metadata.builtin_readonly);
        assert_eq!(preset.metadata.author.as_str(), FACTORY_FX_AUTHOR);
        assert_eq!(preset.metadata.source.as_str(), FACTORY_FX_SOURCE);
        assert!(
            preset
                .metadata
                .description
                .as_deref()
                .is_some_and(|d| !d.trim().is_empty()),
            "preset {} missing description",
            preset.metadata.id.as_str()
        );
        assert!(
            ids.insert(preset.metadata.id.as_str().to_string()),
            "duplicate preset id: {}",
            preset.metadata.id.as_str()
        );
        assert!(
            names.insert(preset.metadata.name.as_str().to_string()),
            "duplicate preset name: {}",
            preset.metadata.name.as_str()
        );

        let tag_strs: BTreeSet<&str> = preset.metadata.tags.iter().map(|t| t.as_str()).collect();
        assert!(
            SLOT_TARGET_TAGS.iter().any(|slot| tag_strs.contains(slot)),
            "preset {} missing slot target tag",
            preset.metadata.id.as_str()
        );
        assert!(
            tag_strs.len() >= 4,
            "preset {} must declare slot target + style tags",
            preset.metadata.id.as_str()
        );

        *category_counts
            .entry(preset.metadata.category.as_str().to_string())
            .or_insert(0) += 1;

        match (&preset.metadata.kind, &preset.payload) {
            (PresetKind::SynthPatch, PresetPayload::SynthPatch(payload)) => {
                assert!(
                    payload.patch.nodes.len() >= 2,
                    "fx chain {} must contain at least 1 fx node plus output",
                    preset.metadata.id.as_str()
                );
                let macro_bank = payload
                    .macro_bank
                    .as_ref()
                    .expect("fx chain preset must provide 8-slot macro bank");
                assert_eq!(macro_bank.slots.len(), MACRO_SLOT_COUNT);
                for slot in &macro_bank.slots {
                    assert!(
                        !slot.bindings.is_empty(),
                        "preset {} macro slot {} must have bindings",
                        preset.metadata.id.as_str(),
                        slot.index
                    );
                }
            }
            (PresetKind::MasteringChain, PresetPayload::MasteringChain(payload)) => {
                assert!(
                    tag_strs.contains("master_bus"),
                    "mastering preset {} must include master_bus tag",
                    preset.metadata.id.as_str()
                );
                assert!(
                    payload.chain.limiter.true_peak_ceiling_dbtp
                        <= MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
                    "mastering preset {} ceiling {:.2} dBTP exceeds {:.2} dBTP",
                    preset.metadata.id.as_str(),
                    payload.chain.limiter.true_peak_ceiling_dbtp,
                    MAX_MASTERING_TRUE_PEAK_CEILING_DBTP
                );
                assert!(
                    !payload.chain.dynamic_eq_bands.is_empty(),
                    "mastering preset {} must include dynamic eq bands",
                    preset.metadata.id.as_str()
                );
                let macro_bank = payload
                    .macro_bank
                    .as_ref()
                    .expect("mastering preset must provide 8-slot macro bank");
                assert_eq!(macro_bank.slots.len(), MACRO_SLOT_COUNT);
            }
            _ => panic!(
                "unexpected preset kind/payload pair for {}",
                preset.metadata.id.as_str()
            ),
        }
    }

    assert!(category_counts.get("fx/drums_glue").copied().unwrap_or(0) >= 8);
    assert!(category_counts.get("fx/vocal_lead").copied().unwrap_or(0) >= 8);
    assert!(
        category_counts
            .get("mastering/warm_tape")
            .copied()
            .unwrap_or(0)
            >= 7
    );
    assert!(category_counts.get("fx/lofi_vinyl").copied().unwrap_or(0) >= 7);
    assert!(
        category_counts
            .get("fx/spatial_ambient")
            .copied()
            .unwrap_or(0)
            >= 7
    );
    assert!(
        category_counts
            .get("mastering/edm_loudness")
            .copied()
            .unwrap_or(0)
            >= 7
    );
    assert_eq!(category_counts.len(), 6);
}

#[test]
fn factory_fx_chains_support_catalog_query_and_deterministic_json_roundtrip() {
    let presets = build_factory_fx_chain_presets().unwrap();
    let mut catalog = PresetCatalog::new();
    for preset in &presets {
        catalog
            .insert(preset.clone(), ImportConflictPolicy::Reject)
            .unwrap();
    }
    assert_eq!(catalog.len(), presets.len());

    let mut master_tags = BTreeSet::new();
    master_tags.insert(PresetTag::new("master_bus").unwrap());
    let master_query = PresetQuery {
        kind: Some(PresetKind::MasteringChain),
        category_prefix: None,
        tags: master_tags,
        tag_match: TagMatchMode::All,
        keyword: None,
        include_builtin: true,
        include_user: false,
        sort_order: PresetSortOrder::default(),
    };
    let mastering_hits = catalog.search(&master_query);
    assert_eq!(mastering_hits.len(), 15);

    let mut drums_tags = BTreeSet::new();
    drums_tags.insert(PresetTag::new("drums").unwrap());
    let drums_query = PresetQuery {
        kind: Some(PresetKind::SynthPatch),
        category_prefix: Some("fx/drums_glue".to_string()),
        tags: drums_tags,
        tag_match: TagMatchMode::All,
        keyword: None,
        include_builtin: true,
        include_user: false,
        sort_order: PresetSortOrder::default(),
    };
    let drums_hits = catalog.search(&drums_query);
    assert!(drums_hits.len() >= 8);

    let first_json_a = export_preset_json(&presets[0]).unwrap();
    let first_json_b = export_preset_json(&presets[0]).unwrap();
    assert_eq!(first_json_a, first_json_b);
    let decoded = import_preset_json(&first_json_a).unwrap();
    assert_eq!(decoded, presets[0]);

    let bundle_json = export_bundle_json(&presets).unwrap();
    let imported = import_bundle_json(&bundle_json).unwrap();
    assert_eq!(imported.presets.len(), presets.len());

    let mut user_catalog = PresetCatalog::new();
    let outcome = user_catalog
        .insert_batch(imported.presets, ImportConflictPolicy::Reject)
        .unwrap();
    assert_eq!(outcome.records.len(), presets.len());
    assert_eq!(user_catalog.len(), presets.len());
}
