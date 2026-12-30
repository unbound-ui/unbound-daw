use serde_json::json;
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::harmonic_exciter_planner::{
    COMMERCIAL_PRESET_COUNT, HARMONIC_ORDER_COUNT, TRANSFER_CURVE_POINTS,
};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::multiband_saturator_bridge::{
    DEFAULT_SATURATOR_INPUT_AMP, apply_commercial_preset_to_studio,
    load_or_default_saturator_project, predict_band_thd_report, predict_selected_band_thd_report,
    project_has_saturator_extension, saturator_health_check, save_and_verify_saturator_project,
    topology_core_to_planner, topology_planner_to_core,
};
use unbound_daw_core::multiband_saturator_model::{
    AbSlot, SATURATOR_EXTRA_FIELD_KEY, SATURATOR_SCHEMA_VERSION, SaturationTopology,
    SaturatorStudioState,
};
use unbound_daw_core::patch::{NonEmptyString, StaticNodeRegistry};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("SaturatorW2BridgeTest").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(124_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn all_commercial_presets_apply_and_validate() {
    let mut studio = SaturatorStudioState::default();
    for preset_id in 1..=(COMMERCIAL_PRESET_COUNT as u16) {
        let preset = apply_commercial_preset_to_studio(&mut studio, preset_id)
            .expect("commercial preset should apply");
        assert_eq!(preset.id, preset_id);
        assert_eq!(studio.active_engine().active_preset_id, preset_id);
        studio.validate().expect("applied preset must validate");
    }
}

#[test]
fn thd_prediction_and_topology_roundtrip_are_finite() {
    let all_topologies = [
        SaturationTopology::Triode,
        SaturationTopology::Pentode,
        SaturationTopology::Jfet,
        SaturationTopology::Transformer,
        SaturationTopology::Wavefolder,
        SaturationTopology::Bitcrusher,
    ];
    for topo in all_topologies {
        assert_eq!(
            topology_planner_to_core(topology_core_to_planner(topo)),
            topo
        );
        let mut studio = SaturatorStudioState::default();
        studio.active_engine_mut().bands[0].topology = topo;
        studio.active_engine_mut().bands[0].drive_db = 14.0;
        studio.active_engine_mut().bands[0].bias_dc = 0.25;
        let report = predict_band_thd_report(&studio, 0, DEFAULT_SATURATOR_INPUT_AMP);
        assert!(report.total_thd_pct.is_finite() && report.total_thd_pct >= 0.0);
        assert_eq!(report.harmonic_db.len(), HARMONIC_ORDER_COUNT);
        assert_eq!(report.transfer_curve_y.len(), TRANSFER_CURVE_POINTS);
        assert!(report.harmonic_db.iter().all(|v| v.is_finite()));
        assert!(report.transfer_curve_y.iter().all(|v| v.is_finite()));
    }
    let default_report =
        predict_selected_band_thd_report(&SaturatorStudioState::default(), f32::NAN);
    assert!(default_report.total_thd_pct.is_finite());
}

#[test]
fn persistence_verify_and_health_check_coexist_with_other_extensions() {
    let mut project = make_test_project();
    project
        .extra_fields
        .insert("other_studio_ext".to_owned(), json!({"version": 1}));
    assert!(!project_has_saturator_extension(&project));

    let mut studio = SaturatorStudioState::default();
    apply_commercial_preset_to_studio(&mut studio, 7).expect("preset 7");
    studio.switch_slot(AbSlot::SlotB);
    apply_commercial_preset_to_studio(&mut studio, 15).expect("preset 15");

    let checksum = save_and_verify_saturator_project(&mut project, &studio)
        .expect("save and verify must succeed");
    assert_ne!(checksum, 0);
    assert!(project_has_saturator_extension(&project));
    assert!(project.extra_fields.contains_key("other_studio_ext"));

    let reloaded = load_or_default_saturator_project(&project).expect("reload");
    assert_eq!(reloaded, studio);

    let health = saturator_health_check(&project);
    assert!(health.present);
    assert!(health.checksum_valid);
    assert_eq!(health.schema_version, SATURATOR_SCHEMA_VERSION);
    assert_eq!(health.extension_key, SATURATOR_EXTRA_FIELD_KEY);
    assert_eq!(health.active_preset_id, 15);
    assert_eq!(health.checksum_fnv1a, checksum);
    assert_eq!(
        health.coexisting_other_keys,
        vec!["other_studio_ext".to_owned()]
    );
    assert!(health.diagnostic.is_none());
}

#[test]
fn transaction_bus_undo_redo_multiband_saturator_state() {
    let history = HistoryConfig::new(32).expect("history config");
    let registry = StaticNodeRegistry::new();
    let mut bus = TransactionBus::new(make_test_project(), history, &registry)
        .expect("create transaction bus");

    let mut state_a = SaturatorStudioState::default();
    apply_commercial_preset_to_studio(&mut state_a, 3).expect("preset 3");
    let tx_a = Transaction {
        id: TransactionId::new(101),
        actor: Actor::Human,
        label: NonEmptyString::new("设置多段饱和预设3").expect("label"),
        commands: vec![Command::SetMultibandSaturatorState {
            state: Some(Box::new(state_a.clone())),
        }],
    };
    bus.dispatch(tx_a, &registry).expect("commit state_a");
    let snap_a = bus.snapshot();
    assert_eq!(
        load_or_default_saturator_project(&snap_a).expect("load a"),
        state_a
    );

    let mut state_b = state_a.clone();
    apply_commercial_preset_to_studio(&mut state_b, 19).expect("preset 19");
    let tx_b = Transaction {
        id: TransactionId::new(102),
        actor: Actor::Human,
        label: NonEmptyString::new("设置多段饱和预设19").expect("label"),
        commands: vec![Command::SetMultibandSaturatorState {
            state: Some(Box::new(state_b.clone())),
        }],
    };
    bus.dispatch(tx_b, &registry).expect("commit state_b");
    assert_eq!(
        load_or_default_saturator_project(&bus.snapshot()).expect("load b"),
        state_b
    );

    bus.undo().expect("undo to a");
    assert_eq!(
        load_or_default_saturator_project(&bus.snapshot()).expect("load after undo"),
        state_a
    );

    bus.redo().expect("redo to b");
    assert_eq!(
        load_or_default_saturator_project(&bus.snapshot()).expect("load after redo"),
        state_b
    );

    bus.undo().expect("undo to a again");
    bus.undo().expect("undo to empty");
    assert!(!project_has_saturator_extension(&bus.snapshot()));
}
