use std::collections::{BTreeMap, BTreeSet};

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    FORMANT_PRESERVE_MAX, FORMANT_PRESERVE_MIN, FORMANT_SCALE_MAX, FORMANT_SCALE_MIN,
    FORMANT_SHIFT_MAX_SEMITONES, FORMANT_SHIFT_MIN_SEMITONES, GRAIN_DENSITY_MAX_HZ,
    GRAIN_DENSITY_MIN_HZ, GRAIN_ENERGY_NORM_MAX, GRAIN_ENERGY_NORM_MIN, GRAIN_PAN_SPREAD_MAX,
    GRAIN_PAN_SPREAD_MIN, GRAIN_PITCH_MAX_SEMITONES, GRAIN_PITCH_MIN_SEMITONES,
    GRAIN_PITCH_SPRAY_MAX_CENTS, GRAIN_PITCH_SPRAY_MIN_CENTS, GRAIN_POSITION_MAX,
    GRAIN_POSITION_MIN, GRAIN_POSITION_SPRAY_MAX, GRAIN_POSITION_SPRAY_MIN, GRAIN_REVERSE_PROB_MAX,
    GRAIN_REVERSE_PROB_MIN, GRAIN_SIZE_MAX_MS, GRAIN_SIZE_MIN_MS, GRAIN_WINDOW_SHAPE_MAX,
    GRAIN_WINDOW_SHAPE_MIN, GRANMORPH_EXTENSION_KEY, GRANMORPH_MACRO_COUNT, GRANMORPH_MAX_GRAINS,
    GRANMORPH_MAX_MOD_SLOTS, GRANMORPH_SCHEMA_VERSION, GRANMORPH_WAVETABLE_FRAMES,
    GranMorphModelError, GranularMorphPatch, HARMONIC_TILT_MAX, HARMONIC_TILT_MIN, MACRO_VALUE_MAX,
    MACRO_VALUE_MIN, MOD_DEPTH_MAX, MOD_DEPTH_MIN, MacroKnob, ModSlot, ModSource, ModTarget,
    ODD_EVEN_BALANCE_MAX, ODD_EVEN_BALANCE_MIN, WARP_AMOUNT_MAX, WARP_AMOUNT_MIN,
    WAVETABLE_MORPH_POS_MAX, WAVETABLE_MORPH_POS_MIN, factory_presets, load_project_granular_morph,
    store_project_granular_morph,
};

#[test]
fn core_constants_match_contract() {
    assert_eq!(GRANMORPH_EXTENSION_KEY, "granular_morph_v1");
    assert_eq!(GRANMORPH_SCHEMA_VERSION, 1);
    assert_eq!(GRANMORPH_WAVETABLE_FRAMES, 256);
    assert_eq!(GRANMORPH_MAX_GRAINS, 64);
    assert_eq!(GRANMORPH_MAX_MOD_SLOTS, 16);
    assert_eq!(GRANMORPH_MACRO_COUNT, 8);
}

#[test]
fn sanitize_and_validate_extreme_values() {
    let mut bad = GranularMorphPatch {
        schema_version: 99,
        name: "   ".to_owned(),
        category: String::new(),
        ..GranularMorphPatch::default()
    };
    bad.wavetable.morph_position = f64::NAN;
    bad.wavetable.warp_amount = f64::INFINITY;
    bad.wavetable.harmonic_tilt = f64::NEG_INFINITY;
    bad.wavetable.odd_even_balance = 9.5;
    bad.grain_cloud.density_hz = 9999.0;
    bad.grain_cloud.grain_size_ms = -50.0;
    bad.grain_cloud.position_norm = f64::NAN;
    bad.grain_cloud.position_spray = 4.2;
    bad.grain_cloud.pitch_semitones = -120.0;
    bad.grain_cloud.pitch_spray_cents = f64::INFINITY;
    bad.grain_cloud.pan_spread = -3.0;
    bad.grain_cloud.reverse_prob = 2.5;
    bad.grain_cloud.window_shape = f64::NEG_INFINITY;
    bad.grain_cloud.energy_norm = -0.0;
    bad.formant.shift_semitones = 80.0;
    bad.formant.scale = f64::NAN;
    bad.formant.preserve_strength = -5.0;
    bad.mod_slots.push(ModSlot::active(
        42,
        ModSource::Macro(99),
        ModTarget::GrainDensity,
        f64::INFINITY,
        true,
    ));
    bad.mod_slots[0].slot_index = 77;
    bad.mod_slots[0].source = ModSource::Macro(15);
    bad.mod_slots[0].depth = 5.0;
    bad.macro_knobs.truncate(3);
    bad.macro_knobs[0].index = 12;
    bad.macro_knobs[0].name = "  ".to_owned();
    bad.macro_knobs[0].value = f64::NAN;
    bad.extra_params.insert(String::new(), 1.0);
    bad.extra_params.insert("bad_nan".to_owned(), f64::NAN);
    bad.extra_params
        .insert("bad_inf".to_owned(), f64::NEG_INFINITY);
    bad.extra_params.insert("  trimmed_key  ".to_owned(), -0.0);

    assert!(bad.validate().is_err());

    let clean = bad.sanitized();
    assert_eq!(clean.validate(), Ok(()));
    assert_eq!(clean.schema_version, GRANMORPH_SCHEMA_VERSION);
    assert!(!clean.name.trim().is_empty());
    assert!(!clean.category.trim().is_empty());

    assert!(
        (WAVETABLE_MORPH_POS_MIN..=WAVETABLE_MORPH_POS_MAX)
            .contains(&clean.wavetable.morph_position)
    );
    assert!((WARP_AMOUNT_MIN..=WARP_AMOUNT_MAX).contains(&clean.wavetable.warp_amount));
    assert!((HARMONIC_TILT_MIN..=HARMONIC_TILT_MAX).contains(&clean.wavetable.harmonic_tilt));
    assert!(
        (ODD_EVEN_BALANCE_MIN..=ODD_EVEN_BALANCE_MAX).contains(&clean.wavetable.odd_even_balance)
    );
    assert!((GRAIN_DENSITY_MIN_HZ..=GRAIN_DENSITY_MAX_HZ).contains(&clean.grain_cloud.density_hz));
    assert!((GRAIN_SIZE_MIN_MS..=GRAIN_SIZE_MAX_MS).contains(&clean.grain_cloud.grain_size_ms));
    assert!((GRAIN_POSITION_MIN..=GRAIN_POSITION_MAX).contains(&clean.grain_cloud.position_norm));
    assert!(
        (GRAIN_POSITION_SPRAY_MIN..=GRAIN_POSITION_SPRAY_MAX)
            .contains(&clean.grain_cloud.position_spray)
    );
    assert!(
        (GRAIN_PITCH_MIN_SEMITONES..=GRAIN_PITCH_MAX_SEMITONES)
            .contains(&clean.grain_cloud.pitch_semitones)
    );
    assert!(
        (GRAIN_PITCH_SPRAY_MIN_CENTS..=GRAIN_PITCH_SPRAY_MAX_CENTS)
            .contains(&clean.grain_cloud.pitch_spray_cents)
    );
    assert!((GRAIN_PAN_SPREAD_MIN..=GRAIN_PAN_SPREAD_MAX).contains(&clean.grain_cloud.pan_spread));
    assert!(
        (GRAIN_REVERSE_PROB_MIN..=GRAIN_REVERSE_PROB_MAX).contains(&clean.grain_cloud.reverse_prob)
    );
    assert!(
        (GRAIN_WINDOW_SHAPE_MIN..=GRAIN_WINDOW_SHAPE_MAX).contains(&clean.grain_cloud.window_shape)
    );
    assert!(
        (GRAIN_ENERGY_NORM_MIN..=GRAIN_ENERGY_NORM_MAX).contains(&clean.grain_cloud.energy_norm)
    );
    assert!(
        (FORMANT_SHIFT_MIN_SEMITONES..=FORMANT_SHIFT_MAX_SEMITONES)
            .contains(&clean.formant.shift_semitones)
    );
    assert!((FORMANT_SCALE_MIN..=FORMANT_SCALE_MAX).contains(&clean.formant.scale));
    assert!(
        (FORMANT_PRESERVE_MIN..=FORMANT_PRESERVE_MAX).contains(&clean.formant.preserve_strength)
    );
    assert_eq!(clean.mod_slots.len(), GRANMORPH_MAX_MOD_SLOTS);
    assert_eq!(clean.macro_knobs.len(), GRANMORPH_MACRO_COUNT);
    assert!(!clean.extra_params.contains_key(""));
    assert_eq!(clean.extra_params.get("bad_nan"), Some(&0.0));
    assert_eq!(clean.extra_params.get("bad_inf"), Some(&0.0));
    assert_eq!(clean.extra_params.get("trimmed_key"), Some(&0.0));
}

#[test]
fn canonical_json_roundtrip_and_fnv1a_determinism() {
    let presets = factory_presets();
    let base = presets[0].clone();
    let json_a = base.to_canonical_json().expect("serialize base");
    let json_b = base.to_canonical_json().expect("serialize base repeat");
    assert_eq!(json_a, json_b);

    let decoded = GranularMorphPatch::from_json(&json_a).expect("decode base");
    assert_eq!(decoded, base.sanitized());
    let json_c = decoded.to_canonical_json().expect("serialize roundtrip");
    assert_eq!(json_a, json_c);

    let hash_a = base.content_hash_fnv1a64();
    let hash_b = decoded.content_hash_fnv1a64();
    assert_eq!(hash_a, hash_b);

    let mut mutated = base.clone();
    mutated.grain_cloud.density_hz += 1.0;
    assert_ne!(hash_a, mutated.content_hash_fnv1a64());

    let mut mutated_formant = base.clone();
    mutated_formant.formant.shift_semitones -= 0.5;
    assert_ne!(hash_a, mutated_formant.content_hash_fnv1a64());

    let mut mutated_extra = base.clone();
    mutated_extra
        .extra_params
        .insert("extra_probe".to_owned(), 0.25);
    assert_ne!(hash_a, mutated_extra.content_hash_fnv1a64());

    let corrupted = "{not-valid-json";
    assert!(matches!(
        GranularMorphPatch::from_json(corrupted),
        Err(GranMorphModelError::Deserialization(_))
    ));

    let tampered = json_a.replace("\"schema_version\":1", "\"schema_version\":7");
    assert!(matches!(
        GranularMorphPatch::from_json(&tampered),
        Err(GranMorphModelError::UnsupportedSchemaVersion {
            found: 7,
            expected: 1
        })
    ));

    let out_of_range = json_a.replace("\"density_hz\":28.0", "\"density_hz\":5000.0");
    assert!(matches!(
        GranularMorphPatch::from_json(&out_of_range),
        Err(GranMorphModelError::OutOfRange { .. })
    ));
}

#[test]
fn mod_slots_and_macro_knobs_bounds() {
    let mut patch = GranularMorphPatch::default();
    for (idx, slot) in patch.mod_slots.iter_mut().enumerate() {
        slot.enabled = true;
        slot.source = ModSource::Macro((idx % GRANMORPH_MACRO_COUNT) as u8);
        slot.target = ModTarget::WavetablePosition;
        slot.depth = if idx % 2 == 0 { 2.5 } else { -3.5 };
        slot.inverted = idx % 3 == 0;
    }
    for (idx, knob) in patch.macro_knobs.iter_mut().enumerate() {
        knob.value = if idx % 2 == 0 { 1.8 } else { -0.4 };
    }
    assert!(patch.validate().is_err());

    let clean = patch.sanitized();
    assert_eq!(clean.validate(), Ok(()));
    assert_eq!(clean.mod_slots.len(), GRANMORPH_MAX_MOD_SLOTS);
    for (idx, slot) in clean.mod_slots.iter().enumerate() {
        assert_eq!(slot.slot_index, idx);
        assert!((MOD_DEPTH_MIN..=MOD_DEPTH_MAX).contains(&slot.depth));
        let expected_raw = if idx % 2 == 0 { 1.0 } else { -1.0 };
        assert_eq!(slot.depth, expected_raw);
        let expected_eff = if slot.inverted {
            -expected_raw
        } else {
            expected_raw
        };
        assert_eq!(slot.effective_depth(), expected_eff);
    }

    assert_eq!(clean.macro_knobs.len(), GRANMORPH_MACRO_COUNT);
    for (idx, knob) in clean.macro_knobs.iter().enumerate() {
        assert_eq!(knob.index, idx);
        assert!((MACRO_VALUE_MIN..=MACRO_VALUE_MAX).contains(&knob.value));
        let expected_val = if idx % 2 == 0 { 1.0 } else { 0.0 };
        assert_eq!(knob.value, expected_val);
    }

    let mut map_a = BTreeMap::new();
    map_a.insert("z_param".to_owned(), 0.25);
    map_a.insert("a_param".to_owned(), 0.75);
    map_a.insert("m_param".to_owned(), 0.50);

    let mut map_b = BTreeMap::new();
    map_b.insert("a_param".to_owned(), 0.75);
    map_b.insert("m_param".to_owned(), 0.50);
    map_b.insert("z_param".to_owned(), 0.25);

    let patch_a = GranularMorphPatch {
        extra_params: map_a,
        ..GranularMorphPatch::default()
    };
    let patch_b = GranularMorphPatch {
        extra_params: map_b,
        ..GranularMorphPatch::default()
    };

    assert_eq!(
        patch_a.to_canonical_json().expect("json a"),
        patch_b.to_canonical_json().expect("json b")
    );
    assert_eq!(
        patch_a.content_hash_fnv1a64(),
        patch_b.content_hash_fnv1a64()
    );

    let mut invalid_macro = GranularMorphPatch::default();
    invalid_macro
        .macro_knobs
        .push(MacroKnob::new(8, "冗余宏控", 0.5));
    assert!(matches!(
        invalid_macro.validate(),
        Err(GranMorphModelError::InvalidMacroCount {
            found: 9,
            expected: 8
        })
    ));
}

#[test]
fn factory_presets_valid_and_distinct() {
    let presets = factory_presets();
    assert!(presets.len() >= 6);

    let mut seen_hashes = BTreeSet::new();
    let mut seen_names = BTreeSet::new();
    let mut seen_windows = BTreeSet::new();

    for preset in &presets {
        assert_eq!(preset.validate(), Ok(()));
        assert!(seen_names.insert(preset.name.clone()));
        assert!(seen_hashes.insert(preset.content_hash_fnv1a64()));
        seen_windows.insert(preset.grain_cloud.window_kind);

        assert!(
            preset
                .name
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "preset name must contain simplified Chinese: {}",
            preset.name
        );
        assert!(
            preset
                .category
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "preset category must contain simplified Chinese: {}",
            preset.category
        );
        for knob in &preset.macro_knobs {
            assert!(
                knob.name
                    .chars()
                    .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
                "macro knob name must contain simplified Chinese: {}",
                knob.name
            );
        }
    }

    assert_eq!(seen_windows.len(), 4);
}

#[test]
fn project_extra_fields_roundtrip() {
    let mut project = Project::new(
        NonEmptyString::new("GranMorph Test").expect("name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("time signature"),
        ),
    );
    assert_eq!(load_project_granular_morph(&project), Ok(None));

    let preset = factory_presets()[2].clone();
    store_project_granular_morph(&mut project, &preset).expect("store patch");
    assert!(project.extra_fields.contains_key(GRANMORPH_EXTENSION_KEY));

    let loaded = load_project_granular_morph(&project)
        .expect("load patch")
        .expect("patch present");
    assert_eq!(loaded, preset);
    assert_eq!(loaded.content_hash_fnv1a64(), preset.content_hash_fnv1a64());
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("granular_wavetable_model");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let kw_u = concat!("un", "safe");
    let kw_e = concat!("ex", "tern");
    let kw_hm = concat!("Hash", "Map");
    let kw_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let macro_p = concat!("pa", "nic!");
    let macro_t = concat!("to", "do!");
    let macro_ui = concat!("unimple", "mented!");

    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let is_tests = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let Ok(content) = std::fs::read_to_string(&path) else {
            continue;
        };
        assert!(!content.contains(slash_slash), "line comment in {:?}", path);
        assert!(!content.contains(slash_star), "block comment in {:?}", path);
        assert!(!content.contains(kw_u), "forbidden kw_u in {:?}", path);
        assert!(!content.contains(kw_e), "forbidden kw_e in {:?}", path);
        assert!(!content.contains(kw_hm), "forbidden kw_hm in {:?}", path);
        assert!(!content.contains(kw_hs), "forbidden kw_hs in {:?}", path);
        if !is_tests {
            assert!(
                !content.contains(call_uw),
                "forbidden call_uw in {:?}",
                path
            );
            assert!(
                !content.contains(call_ex),
                "forbidden call_ex in {:?}",
                path
            );
            assert!(
                !content.contains(macro_p),
                "forbidden macro_p in {:?}",
                path
            );
            assert!(
                !content.contains(macro_t),
                "forbidden macro_t in {:?}",
                path
            );
            assert!(
                !content.contains(macro_ui),
                "forbidden macro_ui in {:?}",
                path
            );
        }
    }
    assert!(checked_files >= 7);
}
