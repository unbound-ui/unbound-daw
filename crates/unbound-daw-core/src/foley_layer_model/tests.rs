use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use crate::id::AudioAssetId;
use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::*;

fn sample_doc() -> FoleyStudioDocument {
    builtin_foley_presets()
        .into_iter()
        .next()
        .unwrap_or_else(|| FoleyStudioDocument {
            schema_version: FOLEY_STUDIO_SCHEMA_VERSION,
            patch_name_zh: "fallback".to_string(),
            master_seed: 1,
            min_variation_distance: 0.05,
            layers: [
                FoleyLayerSpec::new_default(FoleyLayerRole::Onset, 150.0),
                FoleyLayerSpec::new_default(FoleyLayerRole::Body, 350.0),
                FoleyLayerSpec::new_default(FoleyLayerRole::Tail, 800.0),
                FoleyLayerSpec::new_default(FoleyLayerRole::SubImpact, 260.0),
            ],
            sub_start_hz: 150.0,
            sub_end_hz: 38.0,
            sub_pitch_decay_ms: 45.0,
            sub_amp_decay_ms: 200.0,
            sub_harmonic_drive: 0.5,
            ucs_category_id: "WEAP".to_string(),
            fx_name_slug: "Sample".to_string(),
            creator_id: "UBDW".to_string(),
            source_id: "FOLEY".to_string(),
            custom_tags: BTreeSet::new(),
        })
}

fn empty_project() -> Result<Project, Box<dyn std::error::Error>> {
    let name = NonEmptyString::new("FoleyTestProject")?;
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    Ok(Project::new(name, timebase))
}

#[test]
fn builtin_presets_count_and_validity() {
    let presets = builtin_foley_presets();
    assert_eq!(presets.len(), 6);
    let mut names = BTreeSet::new();
    let mut hashes = BTreeSet::new();
    for preset in &presets {
        assert_eq!(preset.validate(), Ok(()));
        assert!(names.insert(preset.patch_name_zh.clone()));
        let hash = preset.content_sha256();
        assert!(hash.is_ok());
        if let Ok(h) = hash {
            assert_eq!(h.len(), 64);
            assert!(hashes.insert(h));
        }
    }
    assert_eq!(names.len(), 6);
    assert_eq!(hashes.len(), 6);
}

#[test]
fn layer_role_order_and_indices() {
    let order = layer_role_order();
    assert_eq!(
        order,
        [
            FoleyLayerRole::Onset,
            FoleyLayerRole::Body,
            FoleyLayerRole::Tail,
            FoleyLayerRole::SubImpact
        ]
    );
    for (idx, role) in order.iter().enumerate() {
        assert_eq!(role.as_index(), idx);
        assert!(!role.as_str().is_empty());
        assert!(!role.default_label_zh().is_empty());
    }
}

#[test]
fn validate_rejects_wrong_schema_version() {
    let mut doc = sample_doc();
    doc.schema_version = 99;
    assert_eq!(
        doc.validate(),
        Err(FoleyModelError::UnsupportedSchemaVersion { version: 99 })
    );
}

#[test]
fn validate_rejects_empty_patch_name() {
    let mut doc = sample_doc();
    doc.patch_name_zh = "   ".to_string();
    assert_eq!(doc.validate(), Err(FoleyModelError::EmptyPatchName));
}

#[test]
fn validate_rejects_empty_and_non_ascii_metadata() {
    let mut doc = sample_doc();
    doc.ucs_category_id = "".to_string();
    assert!(matches!(
        doc.validate(),
        Err(FoleyModelError::EmptyMetadataField {
            field: "ucs_category_id"
        })
    ));

    let mut doc2 = sample_doc();
    doc2.fx_name_slug = "拟音".to_string();
    assert!(matches!(
        doc2.validate(),
        Err(FoleyModelError::NonAsciiMetadataField {
            field: "fx_name_slug"
        })
    ));
}

#[test]
fn validate_rejects_role_mismatch() {
    let mut doc = sample_doc();
    doc.layers[0].role = FoleyLayerRole::Body;
    assert!(matches!(
        doc.validate(),
        Err(FoleyModelError::LayerRoleMismatch { index: 0, .. })
    ));
}

#[test]
fn validate_rejects_non_finite_and_out_of_range_offset() {
    let mut doc = sample_doc();
    doc.layers[0].offset_ms = f64::NAN;
    assert!(matches!(
        doc.validate(),
        Err(FoleyModelError::NonFiniteValue {
            field: "offset_ms",
            ..
        })
    ));

    let mut doc2 = sample_doc();
    doc2.layers[1].offset_ms = f64::INFINITY;
    assert!(matches!(
        doc2.validate(),
        Err(FoleyModelError::NonFiniteValue {
            field: "offset_ms",
            ..
        })
    ));

    let mut doc3 = sample_doc();
    doc3.layers[2].offset_ms = -250.01;
    assert!(matches!(
        doc3.validate(),
        Err(FoleyModelError::ValueOutOfRange {
            field: "offset_ms",
            ..
        })
    ));

    let mut doc4 = sample_doc();
    doc4.layers[3].offset_ms = 500.01;
    assert!(matches!(
        doc4.validate(),
        Err(FoleyModelError::ValueOutOfRange {
            field: "offset_ms",
            ..
        })
    ));
}

#[test]
fn validate_rejects_invalid_trim_and_fade_sum() {
    let mut doc = sample_doc();
    doc.layers[0].trim_start_ms = 100.0;
    doc.layers[0].trim_end_ms = 100.0;
    assert!(matches!(
        doc.validate(),
        Err(FoleyModelError::InvalidTrimWindow { .. })
    ));

    let mut doc2 = sample_doc();
    doc2.layers[0].trim_start_ms = 0.0;
    doc2.layers[0].trim_end_ms = 50.0;
    doc2.layers[0].fade_in_ms = 30.0;
    doc2.layers[0].fade_out_ms = 25.0;
    assert!(matches!(
        doc2.validate(),
        Err(FoleyModelError::FadeExceedsDuration { .. })
    ));
}

#[test]
fn validate_rejects_inverted_jitter_ranges() {
    let mut doc = sample_doc();
    doc.layers[0].randomize.pitch_semitones = ParamJitterRange::uniform(2.0, -2.0);
    assert!(matches!(
        doc.validate(),
        Err(FoleyModelError::InvertedRange {
            field: "randomize.pitch_semitones",
            ..
        })
    ));
}

#[test]
fn validate_rejects_out_of_bounds_jitter_ranges() {
    let mut doc = sample_doc();
    doc.layers[0].randomize.pitch_semitones = ParamJitterRange::uniform(-25.0, 0.0);
    assert!(matches!(
        doc.validate(),
        Err(FoleyModelError::ValueOutOfRange {
            field: "randomize.pitch_semitones",
            ..
        })
    ));

    let mut doc2 = sample_doc();
    doc2.layers[0].randomize.gain_db = ParamJitterRange::uniform(-19.0, 0.0);
    assert!(matches!(
        doc2.validate(),
        Err(FoleyModelError::ValueOutOfRange {
            field: "randomize.gain_db",
            ..
        })
    ));

    let mut doc3 = sample_doc();
    doc3.layers[0].randomize.time_offset_ms = ParamJitterRange::uniform(0.0, 41.0);
    assert!(matches!(
        doc3.validate(),
        Err(FoleyModelError::ValueOutOfRange {
            field: "randomize.time_offset_ms",
            ..
        })
    ));

    let mut doc4 = sample_doc();
    doc4.layers[0].randomize.filter_cutoff_octaves = ParamJitterRange::uniform(-3.5, 0.0);
    assert!(matches!(
        doc4.validate(),
        Err(FoleyModelError::ValueOutOfRange {
            field: "randomize.filter_cutoff_octaves",
            ..
        })
    ));
}

#[test]
fn validate_rejects_pool_limit_and_active_index() {
    let mut doc = sample_doc();
    doc.layers[0].pool_assets = (1..=(MAX_POOL_ASSETS_PER_LAYER + 1) as u64)
        .map(AudioAssetId::new)
        .collect();
    assert!(matches!(
        doc.validate(),
        Err(FoleyModelError::PoolAssetLimitExceeded { .. })
    ));

    let mut doc2 = sample_doc();
    doc2.layers[0].pool_assets = vec![AudioAssetId::new(1), AudioAssetId::new(2)];
    doc2.layers[0].active_asset_index = 2;
    assert!(matches!(
        doc2.validate(),
        Err(FoleyModelError::ActiveAssetIndexOutOfBounds {
            index: 2,
            len: 2,
            ..
        })
    ));
}

#[test]
fn validate_rejects_invalid_sub_synth_and_distance() {
    let mut doc = sample_doc();
    doc.sub_harmonic_drive = 1.5;
    assert!(matches!(
        doc.validate(),
        Err(FoleyModelError::ValueOutOfRange {
            field: "sub_harmonic_drive",
            ..
        })
    ));

    let mut doc2 = sample_doc();
    doc2.min_variation_distance = -0.1;
    assert!(matches!(
        doc2.validate(),
        Err(FoleyModelError::ValueOutOfRange {
            field: "min_variation_distance",
            ..
        })
    ));
}

#[test]
fn effective_layer_audible_respects_enabled_mute_and_solo() {
    let mut doc = sample_doc();
    for role in FoleyLayerRole::ALL {
        assert!(doc.effective_layer_audible(role));
    }

    doc.layers[1].muted = true;
    assert!(doc.effective_layer_audible(FoleyLayerRole::Onset));
    assert!(!doc.effective_layer_audible(FoleyLayerRole::Body));

    doc.layers[2].soloed = true;
    assert!(!doc.effective_layer_audible(FoleyLayerRole::Onset));
    assert!(!doc.effective_layer_audible(FoleyLayerRole::Body));
    assert!(doc.effective_layer_audible(FoleyLayerRole::Tail));
    assert!(!doc.effective_layer_audible(FoleyLayerRole::SubImpact));

    doc.layers[2].muted = true;
    assert!(doc.effective_layer_audible(FoleyLayerRole::Tail));

    doc.layers[2].enabled = false;
    assert!(doc.effective_layer_audible(FoleyLayerRole::Onset));
    assert!(!doc.effective_layer_audible(FoleyLayerRole::Body));
    assert!(!doc.effective_layer_audible(FoleyLayerRole::Tail));
    assert!(doc.effective_layer_audible(FoleyLayerRole::SubImpact));
}

#[test]
fn fade_curve_evaluation_properties() {
    for curve in [
        FoleyFadeCurve::Linear,
        FoleyFadeCurve::EqualPowerCosine,
        FoleyFadeCurve::Exponential,
        FoleyFadeCurve::SCurve,
    ] {
        assert!((curve.evaluate(0.0) - 0.0).abs() < 1e-12);
        assert!((curve.evaluate(1.0) - 1.0).abs() < 1e-12);
        assert!((curve.evaluate(-0.5) - 0.0).abs() < 1e-12);
        assert!((curve.evaluate(2.0) - 1.0).abs() < 1e-12);
        assert_eq!(curve.evaluate(f64::NAN), 0.0);
        assert!(curve.evaluate(0.25) <= curve.evaluate(0.5));
        assert!(curve.evaluate(0.5) <= curve.evaluate(0.75));
    }
    let eq = FoleyFadeCurve::EqualPowerCosine.evaluate(0.5);
    assert!((eq * eq - 0.5).abs() < 1e-12);
}

#[test]
fn transient_alignment_sub_millisecond_precision() -> Result<(), FoleyModelError> {
    let mut doc = sample_doc();
    for layer in &mut doc.layers {
        layer.randomize = FoleyLayerRandomizeSpec::default();
        layer.sync_anchor_ms = 0.0;
    }
    doc.layers[0].offset_ms = 0.01;
    doc.layers[1].offset_ms = -0.37;
    doc.layers[2].offset_ms = 12.48;
    doc.layers[3].offset_ms = 250.99;

    let resolved = doc.resolve_variation(0)?;
    assert!((resolved.layers[0].effective_offset_ms - 0.01).abs() < 1e-12);
    assert!((resolved.layers[1].effective_offset_ms - (-0.37)).abs() < 1e-12);
    assert!((resolved.layers[2].effective_offset_ms - 12.48).abs() < 1e-12);
    assert!((resolved.layers[3].effective_offset_ms - 250.99).abs() < 1e-12);
    Ok(())
}

#[test]
fn deterministic_matrix_of_32_variations_is_bit_exact() -> Result<(), FoleyModelError> {
    let doc = sample_doc();
    let m1 = doc.generate_variation_matrix(32)?;
    let m2 = doc.generate_variation_matrix(32)?;
    assert_eq!(m1.len(), 32);
    assert_eq!(m1, m2);

    let mut fingerprints = BTreeSet::new();
    for item in &m1 {
        assert!(fingerprints.insert(item.fingerprint_hex.clone()));
    }
    assert_eq!(fingerprints.len(), 32);
    Ok(())
}

#[test]
fn variation_matrix_enforces_minimum_euclidean_distance() -> Result<(), FoleyModelError> {
    let mut doc = sample_doc();
    doc.min_variation_distance = 0.015;
    let matrix = doc.generate_variation_matrix(32)?;
    for i in 0..matrix.len() {
        for j in (i + 1)..matrix.len() {
            let d = variation_distance(&matrix[i], &matrix[j]);
            assert!(
                d >= doc.min_variation_distance,
                "pair ({i}, {j}) distance {d} < {}",
                doc.min_variation_distance
            );
        }
    }
    Ok(())
}

#[test]
fn variation_matrix_fails_when_distance_impossible() {
    let mut doc = sample_doc();
    for layer in &mut doc.layers {
        layer.randomize = FoleyLayerRandomizeSpec::default();
    }
    doc.min_variation_distance = 0.5;
    assert!(matches!(
        doc.generate_variation_matrix(4),
        Err(FoleyModelError::VariationDistanceUnsatisfied { count: 4, .. })
    ));
}

#[test]
fn variation_count_and_index_bounds() {
    let doc = sample_doc();
    assert!(matches!(
        doc.generate_variation_matrix(0),
        Err(FoleyModelError::InvalidVariationCount { count: 0, .. })
    ));
    assert!(matches!(
        doc.generate_variation_matrix((MAX_FOLEY_VARIATIONS + 1) as u16),
        Err(FoleyModelError::InvalidVariationCount { .. })
    ));
    assert!(matches!(
        doc.resolve_variation(MAX_FOLEY_VARIATIONS as u16),
        Err(FoleyModelError::InvalidVariationIndex { .. })
    ));
}

#[test]
fn locked_onset_layer_unchanged_after_reroll_while_unlocked_layers_change()
-> Result<(), FoleyModelError> {
    let mut doc = sample_doc();
    doc.layers[FoleyLayerRole::Onset.as_index()]
        .randomize
        .seed_locked = true;
    let before = doc.resolve_variation(5)?;
    let old_seed = doc.master_seed;
    let new_seed = doc.reroll_unlocked_seed();
    assert_ne!(old_seed, new_seed);
    let after = doc.resolve_variation(5)?;

    assert_eq!(before.layers[0], after.layers[0]);
    assert_ne!(before.layers[1], after.layers[1]);
    assert_ne!(before.layers[2], after.layers[2]);
    Ok(())
}

#[test]
fn truncated_gaussian_stays_in_bounds_and_centers_near_midpoint() -> Result<(), FoleyModelError> {
    let mut doc = sample_doc();
    doc.layers[0].randomize.pitch_semitones = ParamJitterRange::gaussian(-10.0, 10.0);
    doc.layers[0].randomize.gain_db = ParamJitterRange::disabled();
    doc.layers[0].randomize.time_offset_ms = ParamJitterRange::disabled();
    doc.layers[0].randomize.filter_cutoff_octaves = ParamJitterRange::disabled();

    let mut sum = 0.0;
    let n = 64u16;
    for idx in 0..n {
        let v = doc.resolve_variation(idx)?;
        let p = v.layers[0].effective_pitch_semitones;
        assert!((-10.0..=10.0).contains(&p));
        sum += p;
    }
    let mean = sum / f64::from(n);
    assert!(mean.abs() < 2.0, "gaussian mean {mean} drifted too far");
    Ok(())
}

#[test]
fn pool_asset_randomization_is_deterministic_and_bounded() -> Result<(), FoleyModelError> {
    let mut doc = sample_doc();
    doc.layers[0].pool_assets = (10..16).map(AudioAssetId::new).collect();
    doc.layers[0].active_asset_index = 2;
    doc.layers[0].randomize.randomize_pool_asset = true;

    let mut seen = BTreeSet::new();
    for idx in 0..32u16 {
        let v1 = doc.resolve_variation(idx)?;
        let v2 = doc.resolve_variation(idx)?;
        assert_eq!(
            v1.layers[0].selected_pool_index,
            v2.layers[0].selected_pool_index
        );
        assert!(v1.layers[0].selected_pool_index < doc.layers[0].pool_assets.len());
        seen.insert(v1.layers[0].selected_pool_index);
    }
    assert!(seen.len() >= 2);

    doc.layers[0].randomize.randomize_pool_asset = false;
    let fixed = doc.resolve_variation(7)?;
    assert_eq!(fixed.layers[0].selected_pool_index, 2);
    Ok(())
}

#[test]
fn project_extra_fields_roundtrip_and_missing_key() -> Result<(), Box<dyn std::error::Error>> {
    let mut project = empty_project()?;
    assert_eq!(load_foley_studio(&project)?, None);

    let mut doc = sample_doc();
    doc.layers[0].pool_assets = vec![AudioAssetId::new(101), AudioAssetId::new(102)];
    doc.layers[0].offset_ms = -12.34;
    doc.layers[1].polarity_invert = true;
    save_foley_studio(&mut project, &doc)?;
    assert!(
        project
            .extra_fields
            .contains_key(FOLEY_STUDIO_EXTENSION_KEY)
    );

    let json = serde_json::to_string(&project)?;
    let restored_project: Project = serde_json::from_str(&json)?;
    let loaded = load_foley_studio(&restored_project)?;
    assert_eq!(loaded, Some(doc.clone()));
    if let Some(loaded_doc) = loaded {
        assert_eq!(loaded_doc.content_sha256()?, doc.content_sha256()?);
    }
    Ok(())
}

#[test]
fn load_foley_studio_rejects_corrupt_or_invalid_payload() -> Result<(), Box<dyn std::error::Error>>
{
    let mut project = empty_project()?;
    project.extra_fields.insert(
        FOLEY_STUDIO_EXTENSION_KEY.to_string(),
        serde_json::json!({ "broken": true }),
    );
    assert!(matches!(
        load_foley_studio(&project),
        Err(FoleyModelError::SerializationFailed { .. })
    ));

    let mut bad_doc = sample_doc();
    bad_doc.schema_version = 42;
    let value = serde_json::to_value(&bad_doc)?;
    project
        .extra_fields
        .insert(FOLEY_STUDIO_EXTENSION_KEY.to_string(), value);
    assert_eq!(
        load_foley_studio(&project),
        Err(FoleyModelError::UnsupportedSchemaVersion { version: 42 })
    );
    Ok(())
}

#[test]
fn content_sha256_changes_on_mutation() -> Result<(), FoleyModelError> {
    let doc1 = sample_doc();
    let mut doc2 = sample_doc();
    doc2.master_seed = doc2.master_seed.wrapping_add(1);
    assert_ne!(doc1.content_sha256()?, doc2.content_sha256()?);
    Ok(())
}

#[test]
fn source_hygiene_zero_comments_and_forbidden_constructs() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/foley_layer_model");
    let slash_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let pat_u = concat!("un", "safe");
    let pat_e = concat!("ex", "tern");
    let pat_hm = concat!("Hash", "Map");
    let pat_hs = concat!("Hash", "Set");
    let call_uw = concat!(".un", "wrap(");
    let call_ex = concat!(".ex", "pect(");
    let call_pn = concat!("pa", "nic!(");
    let call_td = concat!("to", "do!(");
    let call_ui = concat!("unimple", "mented!(");

    for entry in fs::read_dir(&dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let content = fs::read_to_string(&path)?;
        assert!(
            !content.contains(slash_comment),
            "{file_name} contains line comment"
        );
        assert!(
            !content.contains(block_comment),
            "{file_name} contains block comment"
        );
        assert!(
            !content.contains(pat_u),
            "{file_name} violates memory-safety policy"
        );
        assert!(
            !content.contains(pat_e),
            "{file_name} violates pure-rust policy"
        );
        assert!(
            !content.contains(pat_hm),
            "{file_name} violates determinism map policy"
        );
        assert!(
            !content.contains(pat_hs),
            "{file_name} violates determinism set policy"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(call_uw),
                "{file_name} violates error handling policy (u)"
            );
            assert!(
                !content.contains(call_ex),
                "{file_name} violates error handling policy (e)"
            );
            assert!(
                !content.contains(call_pn),
                "{file_name} violates error handling policy (p)"
            );
            assert!(
                !content.contains(call_td),
                "{file_name} violates completeness policy (t)"
            );
            assert!(
                !content.contains(call_ui),
                "{file_name} violates completeness policy (i)"
            );
        }
    }
    Ok(())
}
