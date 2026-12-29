use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::preset_library::factory_instruments::{
    FactoryInstrumentFamily, build_factory_instrument_specs, preview_notes_for_preset,
};
use unbound_daw_core::preset_library::{
    ImportConflictPolicy, PRESET_SCHEMA_VERSION_V1, PresetCatalog, PresetKind, PresetLibraryError,
    PresetPayload, PresetQuery, TagMatchMode, build_factory_instrument_presets, export_bundle_json,
    export_preset_json, import_bundle_json, import_preset_json, validate_preset_envelope,
};
use unbound_daw_core::sampler_mastering::{MACRO_SLOT_COUNT, validate_macro_bank};

fn is_han(c: char) -> bool {
    ('\u{4E00}'..='\u{9FFF}').contains(&c)
}

#[test]
fn factory_instrument_pack_meets_count_categories_chinese_names_macros_and_preview_notes() {
    let specs = build_factory_instrument_specs().unwrap();
    let presets = build_factory_instrument_presets().unwrap();
    assert_eq!(specs.len(), presets.len());
    assert!(
        specs.len() >= 100,
        "expected at least 100 factory presets, got {}",
        specs.len()
    );

    let mut seen_ids = BTreeSet::new();
    let mut seen_names = BTreeSet::new();
    let mut category_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut synth_count = 0usize;
    let mut drum_sampler_count = 0usize;

    for spec in &specs {
        let env = &spec.envelope;
        validate_preset_envelope(env).unwrap();

        assert_eq!(env.schema_version, PRESET_SCHEMA_VERSION_V1);
        assert_eq!(env.metadata.schema_version, PRESET_SCHEMA_VERSION_V1);
        assert!(env.metadata.builtin_readonly);
        assert_eq!(env.metadata.author.as_str(), "Unbound Factory");
        assert_eq!(env.metadata.source.as_str(), "factory-m7");
        assert!(
            seen_ids.insert(env.metadata.id.clone()),
            "duplicate preset id: {}",
            env.metadata.id
        );

        let name = env.metadata.name.as_str();
        assert!(
            seen_names.insert(name.to_string()),
            "duplicate preset display name: {name}"
        );
        assert!(
            name.chars().any(is_han),
            "display name must contain Chinese characters: {name}"
        );
        assert!(
            !name.chars().any(|c| c.is_ascii_alphabetic()),
            "display name must be pure Chinese without ASCII letters: {name}"
        );

        let cat = env.metadata.category.as_str();
        let segments: Vec<&str> = cat.split('/').collect();
        assert_eq!(
            segments.len(),
            2,
            "category must be a 2-level path, got '{cat}' for {}",
            env.metadata.id
        );
        *category_counts.entry(cat.to_string()).or_insert(0) += 1;

        assert!(
            (3..=6).contains(&env.metadata.tags.len()),
            "preset {} must have 3..=6 tags, got {}",
            env.metadata.id,
            env.metadata.tags.len()
        );
        assert!(
            env.metadata
                .description
                .as_deref()
                .is_some_and(|d| !d.trim().is_empty()),
            "preset {} must have non-empty description",
            env.metadata.id
        );

        assert!(
            !spec.preview_notes.is_empty(),
            "preset {} must have preview notes",
            env.metadata.id
        );
        for n in &spec.preview_notes {
            assert!(n.pitch <= 127);
            assert!((1..=127).contains(&n.velocity));
            assert!(n.duration_ticks > 0);
        }

        match &env.payload {
            PresetPayload::SynthPatch(payload) => {
                synth_count += 1;
                let bank = payload
                    .macro_bank
                    .as_ref()
                    .expect("synth preset must have 8-slot macro bank");
                validate_macro_bank(bank).unwrap();
                assert_eq!(bank.slots.len(), MACRO_SLOT_COUNT);
                assert!(bank.slots.iter().all(|s| !s.bindings.is_empty()));
            }
            PresetPayload::DrumSamplerKit(payload) => {
                drum_sampler_count += 1;
                assert!(payload.matrix.zones.len() >= 6);
                let bank = payload
                    .macro_bank
                    .as_ref()
                    .expect("drum sampler preset must have 8-slot macro bank");
                validate_macro_bank(bank).unwrap();
                assert_eq!(bank.slots.len(), MACRO_SLOT_COUNT);
                assert!(bank.slots.iter().all(|s| !s.bindings.is_empty()));
            }
            PresetPayload::MasteringChain(_) => {
                panic!("factory instruments pack must not contain mastering chain presets");
            }
        }
    }

    assert!(synth_count >= 100);
    assert!(drum_sampler_count >= 6);

    let required_minimums: &[(&str, usize)] = &[
        ("instruments/bass", 14),
        ("instruments/lead", 12),
        ("instruments/pad", 12),
        ("instruments/pluck", 10),
        ("instruments/keys", 10),
        ("drums/kits", 12),
        ("sfx/transitions", 10),
        ("instruments/physical", 10),
        ("instruments/wavetable", 10),
        ("instruments/fm", 10),
    ];
    for &(cat, min_count) in required_minimums {
        let actual = category_counts.get(cat).copied().unwrap_or(0);
        assert!(
            actual >= min_count,
            "category '{cat}' expected >= {min_count} presets, got {actual}"
        );
    }

    for family in FactoryInstrumentFamily::ALL {
        assert!(category_counts.contains_key(family.category_path()));
    }

    let first_id = &specs[0].envelope.metadata.id;
    let looked_up = preview_notes_for_preset(first_id).unwrap();
    assert_eq!(looked_up, specs[0].preview_notes);
}

#[test]
fn factory_instruments_catalog_loading_readonly_protection_and_json_roundtrip() {
    let presets = build_factory_instrument_presets().unwrap();
    let total = presets.len();

    let mut catalog = PresetCatalog::new();
    let batch = catalog
        .insert_batch(presets.clone(), ImportConflictPolicy::Reject)
        .unwrap();
    assert_eq!(batch.records.len(), total);
    assert_eq!(catalog.len(), total);

    let first = &presets[0];
    let remove_err = catalog.remove(&first.metadata.id).unwrap_err();
    assert!(matches!(
        remove_err,
        PresetLibraryError::ReadonlyBuiltinPreset { .. }
    ));

    let overwrite_err = catalog
        .insert(first.clone(), ImportConflictPolicy::Overwrite)
        .unwrap_err();
    assert!(matches!(
        overwrite_err,
        PresetLibraryError::ReadonlyBuiltinPreset { .. }
    ));

    let bass_hits =
        catalog.search(&PresetQuery::default().with_category_prefix("instruments/bass"));
    assert!(bass_hits.len() >= 14);

    let drum_kits = catalog.search(&PresetQuery::default().with_kind(PresetKind::DrumSamplerKit));
    assert!(drum_kits.len() >= 6);

    let warm_analog = catalog.search(
        &PresetQuery::default()
            .with_tags(["warm", "vintage"])
            .unwrap()
            .with_tag_match(TagMatchMode::All),
    );
    assert!(!warm_analog.is_empty());

    let single_json = export_preset_json(first).unwrap();
    let decoded_single = import_preset_json(&single_json).unwrap();
    assert_eq!(decoded_single.metadata, first.metadata);
    assert_eq!(export_preset_json(&decoded_single).unwrap(), single_json);

    let bundle_json = export_bundle_json(&presets).unwrap();
    let decoded_bundle = import_bundle_json(&bundle_json).unwrap();
    assert_eq!(decoded_bundle.presets.len(), total);
    assert_eq!(
        export_bundle_json(&decoded_bundle.presets).unwrap(),
        bundle_json
    );
}
