use std::collections::{BTreeMap, BTreeSet};

use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::*;

fn sample_project() -> Project {
    let name = NonEmptyString::new("physmod-test").unwrap();
    let bpm = BpmMilli::new(120_000).unwrap();
    let sig = TimeSignature::new(4, BeatUnit::Quarter).unwrap();
    Project::new(name, Timebase::new(bpm, sig))
}

#[test]
fn factory_presets_completeness_and_topology() {
    let presets = factory_physical_presets();
    assert_eq!(presets.len(), FACTORY_PRESET_COUNT);
    assert_eq!(FACTORY_PRESET_COUNT, 12);

    let expected = [
        (
            "guzheng_pluck",
            "古筝拨弦",
            ExciterKind::Pluck,
            ResonatorKind::WaveguideString,
            AcousticBodyKind::SpruceSoundboard,
        ),
        (
            "erhu_bow",
            "二胡弓弦",
            ExciterKind::Bow,
            ResonatorKind::WaveguideString,
            AcousticBodyKind::WoodChamber,
        ),
        (
            "marimba_wood",
            "马林巴木琴",
            ExciterKind::Mallet,
            ResonatorKind::ModalBar,
            AcousticBodyKind::WoodChamber,
        ),
        (
            "vibraphone_steel",
            "颤音琴钢片",
            ExciterKind::Mallet,
            ResonatorKind::ModalBar,
            AcousticBodyKind::BronzeShell,
        ),
        (
            "timpani_membrane",
            "定音鼓膜",
            ExciterKind::Mallet,
            ResonatorKind::CircularMembrane,
            AcousticBodyKind::KettleCavity,
        ),
        (
            "xiao_flute_tube",
            "箫笛气柱",
            ExciterKind::BlownReed,
            ResonatorKind::CylindricalTube,
            AcousticBodyKind::BambooBore,
        ),
        (
            "steel_acoustic_guitar",
            "钢弦吉他",
            ExciterKind::Pluck,
            ResonatorKind::WaveguideString,
            AcousticBodyKind::SpruceSoundboard,
        ),
        (
            "glass_harp",
            "玻璃竖琴",
            ExciterKind::Bow,
            ResonatorKind::ModalBar,
            AcousticBodyKind::GlassVessel,
        ),
        (
            "pipa_tremolo",
            "琵琶轮指",
            ExciterKind::Pluck,
            ResonatorKind::WaveguideString,
            AcousticBodyKind::WoodChamber,
        ),
        (
            "cello_legato",
            "大提琴连弓",
            ExciterKind::Bow,
            ResonatorKind::WaveguideString,
            AcousticBodyKind::SpruceSoundboard,
        ),
        (
            "tubular_bells",
            "管钟青铜",
            ExciterKind::Mallet,
            ResonatorKind::CylindricalTube,
            AcousticBodyKind::BronzeShell,
        ),
        (
            "kalimba_tine",
            "非洲卡林巴",
            ExciterKind::Pluck,
            ResonatorKind::ModalBar,
            AcousticBodyKind::WoodChamber,
        ),
    ];

    let mut seen_ids = BTreeSet::new();
    for (preset, (id, name_zh, exciter, resonator, body)) in presets.iter().zip(expected.iter()) {
        assert_eq!(preset.id, *id);
        assert_eq!(preset.name_zh, *name_zh);
        assert_eq!(preset.exciter.kind, *exciter);
        assert_eq!(preset.resonator.kind, *resonator);
        assert_eq!(preset.body.kind, *body);
        assert!(seen_ids.insert(preset.id.clone()));
        assert!(preset.validate().is_ok());
        assert_eq!(preset.sanitized(), *preset);
        assert_eq!(factory_physical_preset_by_id(id).as_ref(), Some(preset));
    }
    assert_eq!(seen_ids.len(), FACTORY_PRESET_COUNT);
    assert!(factory_physical_preset_by_id("nonexistent_preset").is_none());
}

#[test]
fn material_presets_and_2d_interpolation_continuity_and_bounds() {
    for preset in PhysicalMaterialPreset::all() {
        let coords = MaterialMorphCoords::from_preset(preset);
        assert!(coords.validate().is_ok());
        assert!(!preset.label_zh().is_empty());
    }

    let steps = 20usize;
    for yi in 0..=steps {
        let y = yi as f32 / steps as f32;
        let mut prev: Option<MaterialMorphCoords> = None;
        for xi in 0..=steps {
            let x = xi as f32 / steps as f32;
            let curr = MaterialMorphCoords::interpolate_2d(x, y);
            assert!(curr.validate().is_ok());
            if let Some(p) = prev {
                assert!((curr.stiffness_x - p.stiffness_x).abs() <= 0.06);
                assert!((curr.damping_y - p.damping_y).abs() <= 1e-6);
                assert!((curr.inharmonicity - p.inharmonicity).abs() <= 0.05);
                assert!((curr.density - p.density).abs() <= 0.05);
            }
            prev = Some(curr);
        }
    }

    let edge_inputs = [
        (-5.0_f32, -2.0_f32),
        (2.5_f32, 9.0_f32),
        (f32::NAN, 0.5_f32),
        (0.5_f32, f32::NAN),
        (f32::INFINITY, f32::NEG_INFINITY),
        (f32::NEG_INFINITY, f32::INFINITY),
        (-0.0_f32, -0.0_f32),
    ];
    for (x, y) in edge_inputs {
        let coords = MaterialMorphCoords::interpolate_2d(x, y);
        assert!(coords.validate().is_ok());
        assert!(coords.stiffness_x.is_finite());
        assert!(coords.damping_y.is_finite());
        assert!(coords.inharmonicity.is_finite());
        assert!(coords.density.is_finite());
    }
}

#[test]
fn patch_sanitization_and_validation_handle_abnormal_inputs() {
    let mut dirty = PhysicalModelPatch {
        id: "   ".to_owned(),
        name_zh: "".to_owned(),
        category_zh: "\t".to_owned(),
        master_gain_db: f32::NAN,
        polyphony_limit: 0,
        pitch_bend_range_semitones: 200,
        tuning_cents_offset: f32::INFINITY,
        ..PhysicalModelPatch::default()
    };
    dirty.exciter.excitation_position = -1.0;
    dirty.exciter.mallet_hardness = f32::NEG_INFINITY;
    dirty.resonator.decay_seconds = 999.0;
    dirty.resonator.active_modes = 0;
    dirty.resonator.material.density = f32::NAN;
    dirty.body.low_cut_hz = 1.0;
    dirty.body.resonance_q = 100.0;

    assert!(dirty.validate().is_err());

    let clean = dirty.sanitized();
    assert!(clean.validate().is_ok());
    assert_eq!(clean.exciter.excitation_position, MIN_EXCITATION_POSITION);
    assert_eq!(clean.exciter.mallet_hardness, 0.0);
    assert_eq!(clean.resonator.decay_seconds, MAX_DECAY_SECONDS);
    assert_eq!(clean.resonator.active_modes, MIN_ACTIVE_MODES);
    assert_eq!(clean.body.low_cut_hz, MIN_LOW_CUT_HZ);
    assert_eq!(clean.body.resonance_q, MAX_RESONANCE_Q);
    assert_eq!(clean.polyphony_limit, MIN_POLYPHONY_LIMIT);
    assert_eq!(clean.pitch_bend_range_semitones, MAX_PITCH_BEND_SEMITONES);
    assert_eq!(clean.tuning_cents_offset, MAX_TUNING_CENTS);
}

#[test]
fn deterministic_canonical_hash_hex() {
    let presets = factory_physical_presets();
    let p0 = &presets[0];
    let hash_a = p0.canonical_hash_hex();
    let hash_b = p0.canonical_hash_hex();
    assert_eq!(hash_a, hash_b);
    assert_eq!(hash_a.len(), 64);
    assert!(
        hash_a
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    );

    let mut neg_zero = p0.clone();
    neg_zero.tuning_cents_offset = -0.0;
    assert_eq!(neg_zero.canonical_hash_hex(), hash_a);

    let mut modified = p0.clone();
    modified.resonator.decay_seconds += 0.25;
    assert_ne!(modified.canonical_hash_hex(), hash_a);

    let mut state_a = PhysicalModelingProjectState::default();
    state_a
        .track_patches
        .insert("track_b".to_owned(), presets[1].clone());
    state_a
        .track_patches
        .insert("track_a".to_owned(), presets[0].clone());

    let mut state_b = PhysicalModelingProjectState::default();
    state_b
        .track_patches
        .insert("track_a".to_owned(), presets[0].clone());
    state_b
        .track_patches
        .insert("track_b".to_owned(), presets[1].clone());

    assert_eq!(state_a.canonical_hash_hex(), state_b.canonical_hash_hex());
}

#[test]
fn persistence_roundtrip_and_fault_tolerance() {
    let mut project = sample_project();
    let empty_loaded = load_physical_modeling_state(&project);
    assert_eq!(empty_loaded, PhysicalModelingProjectState::default());

    let presets = factory_physical_presets();
    let mut state = PhysicalModelingProjectState {
        schema_version: PHYSICAL_MODELING_SCHEMA_VERSION,
        track_patches: BTreeMap::new(),
        user_presets: BTreeMap::new(),
    };
    state
        .track_patches
        .insert("trk-1".to_owned(), presets[0].clone());
    state
        .track_patches
        .insert("trk-2".to_owned(), presets[5].clone());
    state
        .user_presets
        .insert("custom_guzheng".to_owned(), presets[0].clone());

    save_physical_modeling_state(&mut project, &state);
    assert!(
        project
            .extra_fields
            .contains_key(PHYSICAL_MODELING_EXTRA_KEY)
    );

    let reloaded = load_physical_modeling_state(&project);
    assert_eq!(reloaded, state);
    assert_eq!(reloaded.canonical_hash_hex(), state.canonical_hash_hex());

    let strict_reloaded = try_load_physical_modeling_state(&project);
    assert_eq!(strict_reloaded, Ok(state.clone()));

    project.extra_fields.insert(
        PHYSICAL_MODELING_EXTRA_KEY.to_owned(),
        serde_json::json!({
            "schema_version": 999,
            "track_patches": {},
            "user_presets": {}
        }),
    );
    assert!(matches!(
        try_load_physical_modeling_state(&project),
        Err(PhysicalModelError::UnsupportedSchemaVersion {
            found: 999,
            expected: 1
        })
    ));
    assert_eq!(
        load_physical_modeling_state(&project),
        PhysicalModelingProjectState::default()
    );

    project.extra_fields.insert(
        PHYSICAL_MODELING_EXTRA_KEY.to_owned(),
        serde_json::json!("corrupted_payload"),
    );
    assert!(matches!(
        try_load_physical_modeling_state(&project),
        Err(PhysicalModelError::InvalidStatePayload { .. })
    ));
    assert_eq!(
        load_physical_modeling_state(&project),
        PhysicalModelingProjectState::default()
    );

    let mut dirty_state = PhysicalModelingProjectState {
        schema_version: 42,
        track_patches: BTreeMap::new(),
        user_presets: BTreeMap::new(),
    };
    let mut dirty_patch = presets[2].clone();
    dirty_patch.master_gain_db = f32::NAN;
    dirty_state
        .track_patches
        .insert("trk-dirty".to_owned(), dirty_patch);
    assert!(matches!(
        try_save_physical_modeling_state(&mut project, &dirty_state),
        Err(PhysicalModelError::UnsupportedSchemaVersion {
            found: 42,
            expected: 1
        })
    ));
    save_physical_modeling_state(&mut project, &dirty_state);
    let sanitized_loaded = load_physical_modeling_state(&project);
    assert_eq!(
        sanitized_loaded.schema_version,
        PHYSICAL_MODELING_SCHEMA_VERSION
    );
    assert!(sanitized_loaded.validate().is_ok());
}

#[test]
fn source_hygiene_guard() {
    let module_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("physical_model_patch");
    let entries = std::fs::read_dir(&module_dir);
    assert!(entries.is_ok());
    let Ok(entries) = entries else { return };

    let slash_slash = concat!("/", "/");
    let slash_star = concat!("/", "*");
    let star_slash = concat!("*", "/");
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
        assert!(
            !content.contains(star_slash),
            "block comment end in {:?}",
            path
        );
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
    assert!(checked_files >= 6);
}
