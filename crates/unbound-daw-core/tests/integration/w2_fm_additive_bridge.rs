use std::collections::BTreeMap;

use serde_json::json;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::fm_additive_studio_bridge::{
    DEFAULT_FM_ADDITIVE_TRACK_ID, FM_ADDITIVE_FACTORY_PRESET_COUNT, apply_factory_preset_to_track,
    compile_model_patch, factory_fm_additive_presets, fm_additive_health_check,
    load_project_fm_additive_state, load_track_fm_additive_patch, model_patch_to_planner_patch,
    planner_patch_to_model_patch, save_track_fm_additive_patch,
};
use unbound_daw_core::fm_additive_synth_model::{
    FM_ADDITIVE_EXTRA_KEY, FM_ADDITIVE_SCHEMA_VERSION, FmAdditiveProjectState,
};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("FmAdditiveBridgeTest").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn thirty_two_factory_presets_roundtrip_and_compile_deterministically() {
    let presets = factory_fm_additive_presets();
    assert_eq!(presets.len(), FM_ADDITIVE_FACTORY_PRESET_COUNT);
    assert_eq!(presets.len(), 32);

    let mut project = make_test_project();
    project
        .extra_fields
        .insert("sibling_ext_v1".to_owned(), json!({"keep": true}));

    for (idx, preset) in presets.iter().enumerate() {
        let track_id = (idx + 1) as u64;
        let loaded = apply_factory_preset_to_track(&mut project, track_id, &preset.patch_id)
            .expect("apply factory preset to track");
        assert_eq!(loaded.patch_id, preset.patch_id);
        let reloaded = load_track_fm_additive_patch(&project, track_id).expect("reload patch");
        assert_eq!(reloaded, loaded);

        let plan_a = compile_model_patch(&loaded, 48_000);
        let plan_b = compile_model_patch(&reloaded, 48_000);
        assert_eq!(plan_a.plan_hash_fnv1a64, plan_b.plan_hash_fnv1a64);
        assert_ne!(plan_a.plan_hash_fnv1a64, 0);

        let planner = model_patch_to_planner_patch(&loaded);
        let back = planner_patch_to_model_patch(&planner);
        assert_eq!(back.patch_id, loaded.patch_id);
    }

    assert_eq!(
        project.extra_fields.get("sibling_ext_v1"),
        Some(&json!({"keep": true}))
    );
    let health = fm_additive_health_check(&project);
    assert!(health.valid);
    assert_eq!(health.extra_key, FM_ADDITIVE_EXTRA_KEY);
    assert_eq!(health.schema_version, FM_ADDITIVE_SCHEMA_VERSION);
    assert_eq!(health.track_count, 32);
    assert!(health.invalid_track_ids.is_empty());
}

#[test]
fn bus_set_fm_additive_state_undo_redo_and_validation() {
    let project = make_test_project();
    let registry = EmptyRegistry;
    let history = HistoryConfig::new(16).expect("history config");
    let mut bus = TransactionBus::new(project, history, &registry).expect("transaction bus");

    let mut patch = factory_fm_additive_presets()[4].clone();
    patch.matrix.mod_depths[1][0] = 2.25;
    patch.additive.amplitudes[3] = 0.82;
    let mut tracks = BTreeMap::new();
    tracks.insert(DEFAULT_FM_ADDITIVE_TRACK_ID, patch.clone());
    let state = FmAdditiveProjectState::new(tracks);

    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("更新通零调频合成器状态").expect("label"),
        commands: vec![Command::SetFmAdditiveState {
            state: Some(Box::new(state.clone())),
        }],
    };
    let _ = bus
        .dispatch(tx1, &registry)
        .expect("apply SetFmAdditiveState");
    let loaded = load_project_fm_additive_state(&bus.snapshot()).expect("load state");
    assert_eq!(loaded.checksum_fnv1a64, state.checksum_fnv1a64);
    assert_eq!(
        loaded.track_patches.get(&DEFAULT_FM_ADDITIVE_TRACK_ID),
        Some(&patch)
    );

    let _ = bus.undo().expect("undo SetFmAdditiveState");
    assert!(
        !bus.snapshot()
            .extra_fields
            .contains_key(FM_ADDITIVE_EXTRA_KEY)
    );

    let _ = bus.redo().expect("redo SetFmAdditiveState");
    let redone = load_project_fm_additive_state(&bus.snapshot()).expect("reload redone state");
    assert_eq!(redone.checksum_fnv1a64, state.checksum_fnv1a64);

    let mut bad_state = state;
    bad_state.schema_version = 999;
    let tx_bad = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("非法版本状态").expect("label"),
        commands: vec![Command::SetFmAdditiveState {
            state: Some(Box::new(bad_state)),
        }],
    };
    let err = bus
        .dispatch(tx_bad, &registry)
        .expect_err("reject bad schema");
    assert!(matches!(err, BusError::InvalidFmAdditiveState(_)));

    let mut p2 = make_test_project();
    let c1 = save_track_fm_additive_patch(&mut p2, DEFAULT_FM_ADDITIVE_TRACK_ID, &patch)
        .expect("save track patch");
    let c2 = save_track_fm_additive_patch(&mut p2, DEFAULT_FM_ADDITIVE_TRACK_ID, &patch)
        .expect("save track patch again");
    assert_eq!(c1, c2);
}
