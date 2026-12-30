use serde_json::json;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::model::Project;
use unbound_daw_core::physical_model_patch::{
    FACTORY_PRESET_COUNT, PHYSICAL_MODELING_EXTRA_KEY, PHYSICAL_MODELING_SCHEMA_VERSION,
    factory_physical_presets,
};
use unbound_daw_core::physical_model_studio_bridge::{
    DEFAULT_PHYSICAL_TRACK_KEY, apply_factory_preset_to_track, load_project_physical_model_state,
    load_track_physical_patch, physical_modeling_health_check, save_track_physical_patch,
    save_user_physical_preset,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("PhysModW2Bridge").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn w2_physical_model_project_persistence_and_sibling_isolation() {
    let mut project = make_test_project();
    project
        .extra_fields
        .insert("tape_console_studio_v1".to_owned(), json!({"keep": true}));
    project
        .extra_fields
        .insert("modular_cv_v1".to_owned(), json!({"keep": 42}));

    let presets = factory_physical_presets();
    assert_eq!(presets.len(), FACTORY_PRESET_COUNT);

    for preset in &presets {
        let loaded =
            apply_factory_preset_to_track(&mut project, DEFAULT_PHYSICAL_TRACK_KEY, &preset.id)
                .expect("apply factory preset to track");
        assert_eq!(loaded.id, preset.id);
        assert_eq!(loaded.name_zh, preset.name_zh);

        let restored = load_track_physical_patch(&project, DEFAULT_PHYSICAL_TRACK_KEY)
            .expect("load track physical patch");
        assert_eq!(restored.canonical_hash_hex(), loaded.canonical_hash_hex());
    }

    assert!(
        project
            .extra_fields
            .contains_key(PHYSICAL_MODELING_EXTRA_KEY)
    );
    assert_eq!(
        project.extra_fields.get("tape_console_studio_v1"),
        Some(&json!({"keep": true}))
    );
    assert_eq!(
        project.extra_fields.get("modular_cv_v1"),
        Some(&json!({"keep": 42}))
    );

    let report = physical_modeling_health_check(&project);
    assert!(report.valid);
    assert_eq!(report.schema_version, PHYSICAL_MODELING_SCHEMA_VERSION);
    assert_eq!(report.track_count, 1);
    assert_eq!(report.factory_preset_count, FACTORY_PRESET_COUNT);
    assert_eq!(report.state_hash_hex.len(), 64);
}

#[test]
fn w2_physical_model_deterministic_json_roundtrip_and_user_presets() {
    let mut project = make_test_project();
    let mut custom = factory_physical_presets()[0].clone();
    custom.id = "custom_guzheng_bright".to_owned();
    custom.name_zh = "古筝清亮定制".to_owned();
    custom.resonator.material.stiffness_x = 0.78;
    custom.resonator.material.damping_y = 0.24;

    let h1 = save_track_physical_patch(&mut project, "track_lead", &custom)
        .expect("save track physical patch");
    let h2 = save_user_physical_preset(&mut project, &custom).expect("save user preset");
    assert_eq!(h1.len(), 64);
    assert_eq!(h2.len(), 64);

    let json_text = serde_json::to_string(&project).expect("serialize project");
    let restored_project: Project = serde_json::from_str(&json_text).expect("deserialize project");

    let state_a = load_project_physical_model_state(&project).expect("load state before roundtrip");
    let state_b =
        load_project_physical_model_state(&restored_project).expect("load state after roundtrip");
    assert_eq!(state_a.canonical_hash_hex(), state_b.canonical_hash_hex());
    assert!(state_b.user_presets.contains_key("custom_guzheng_bright"));
    assert!(state_b.track_patches.contains_key("track_lead"));
}
