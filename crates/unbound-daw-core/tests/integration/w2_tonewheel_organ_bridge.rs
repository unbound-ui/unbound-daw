use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::organ_rotary_planner::{
    COMMERCIAL_ORGAN_PRESET_COUNT, PLANNER_DRAWBAR_COUNT, PLANNER_TONEWHEEL_COUNT,
    commercial_organ_presets,
};
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};
use unbound_daw_core::tonewheel_organ_model::{
    AbSlot, ORGAN_EXTRA_FIELD_KEY, ORGAN_SCHEMA_VERSION, OrganManualKind, OrganStudioState,
    RotarySpeedMode, ScannerVibratoMode, TonewheelModelKind,
};
use unbound_daw_core::tonewheel_organ_studio_bridge::{
    apply_commercial_preset_to_studio, evaluate_studio_key_drawbar_wheels,
    evaluate_studio_tonewheel_table, evaluate_studio_tube_crossover_curves, find_commercial_preset,
    load_project_organ_studio_state, load_project_organ_studio_state_optional,
    organ_studio_health_check, predict_studio_rotary_kinematics, project_organ_studio_fingerprint,
    save_project_organ_studio_state, showcase_organ_studio_state,
    store_project_organ_studio_optional,
};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("TonewheelOrganW2Bridge").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(112_000).expect("valid bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature"),
    );
    Project::new(name, tb)
}

#[test]
fn persistence_fnv1a_integrity_and_tamper_detection() {
    let mut project = make_test_project();
    assert!(
        load_project_organ_studio_state_optional(&project)
            .expect("optional load on fresh project")
            .is_none()
    );

    let state = showcase_organ_studio_state();
    let fp = save_project_organ_studio_state(&mut project, &state).expect("save organ state");
    assert_ne!(fp, 0);
    assert!(project.extra_fields.contains_key(ORGAN_EXTRA_FIELD_KEY));

    let reloaded = load_project_organ_studio_state(&project).expect("reload organ state");
    assert_eq!(reloaded, state);
    assert_eq!(
        project_organ_studio_fingerprint(&project).expect("fingerprint"),
        fp
    );

    let health = organ_studio_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.schema_version, ORGAN_SCHEMA_VERSION);
    assert_eq!(health.fingerprint_fnv1a64, fp);

    if let Some(raw) = project.extra_fields.get_mut(ORGAN_EXTRA_FIELD_KEY)
        && let Some(obj) = raw.as_object_mut()
    {
        obj.insert(
            "fnv1a_checksum".to_owned(),
            serde_json::Value::from(fp.wrapping_add(1)),
        );
    }
    let tampered_health = organ_studio_health_check(&project);
    assert!(!tampered_health.valid);
    assert!(tampered_health.error_message.is_some());
    assert!(load_project_organ_studio_state(&project).is_err());

    store_project_organ_studio_optional(&mut project, None).expect("clear organ state");
    assert!(!project.extra_fields.contains_key(ORGAN_EXTRA_FIELD_KEY));
}

#[test]
fn transaction_bus_set_tonewheel_organ_state_undo_redo_roundtrip() {
    let project = make_test_project();
    let reg = EmptyRegistry;
    let history = HistoryConfig::new(64).expect("history config");
    let mut bus = TransactionBus::new(project, history, &reg).expect("transaction bus");

    let mut state_a = showcase_organ_studio_state();
    state_a.active_engine_mut().upper_drawbars = [8, 8, 8, 0, 0, 0, 0, 0, 8];
    state_a.active_engine_mut().tube_drive_db = 14.0;
    state_a.active_engine_mut().rotary.speed_mode = RotarySpeedMode::TremoloFast;

    let mut state_b = state_a.clone();
    state_b.switch_slot(AbSlot::SlotB);
    state_b.active_engine_mut().tonewheel_model = TonewheelModelKind::Clean1965A100;
    state_b.active_engine_mut().scanner_mode = ScannerVibratoMode::Chorus3;
    state_b.active_engine_mut().rotary.speed_mode = RotarySpeedMode::ChoraleSlow;

    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("设置音轮风琴初始状态").expect("label"),
        commands: vec![Command::SetTonewheelOrganState {
            state: Some(Box::new(state_a.clone())),
        }],
    };
    let _ = bus.dispatch(tx1, &reg).expect("commit state A");
    let loaded_a = load_project_organ_studio_state(&bus.snapshot()).expect("load A");
    assert_eq!(loaded_a, state_a);

    let tx2 = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("切换音轮风琴 B 槽位与慢速合唱").expect("label"),
        commands: vec![Command::SetTonewheelOrganState {
            state: Some(Box::new(state_b.clone())),
        }],
    };
    let _ = bus.dispatch(tx2, &reg).expect("commit state B");
    let loaded_b = load_project_organ_studio_state(&bus.snapshot()).expect("load B");
    assert_eq!(loaded_b, state_b);

    let _ = bus.undo().expect("undo to state A");
    let after_undo_1 = load_project_organ_studio_state(&bus.snapshot()).expect("load after undo 1");
    assert_eq!(after_undo_1, state_a);

    let _ = bus.undo().expect("undo to empty");
    assert!(
        load_project_organ_studio_state_optional(&bus.snapshot())
            .expect("optional load after undo 2")
            .is_none()
    );

    let _ = bus.redo().expect("redo to state A");
    let after_redo_1 = load_project_organ_studio_state(&bus.snapshot()).expect("load after redo 1");
    assert_eq!(after_redo_1, state_a);

    let _ = bus.redo().expect("redo to state B");
    let after_redo_2 = load_project_organ_studio_state(&bus.snapshot()).expect("load after redo 2");
    assert_eq!(after_redo_2, state_b);

    let mut invalid_state = showcase_organ_studio_state();
    invalid_state.active_engine_mut().upper_drawbars[0] = 99;
    let bad_tx = Transaction {
        id: TransactionId::new(3),
        actor: Actor::Human,
        label: NonEmptyString::new("非法音轮风琴状态").expect("label"),
        commands: vec![Command::SetTonewheelOrganState {
            state: Some(Box::new(invalid_state)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &reg)
        .expect_err("must reject invalid drawbar step");
    assert!(matches!(err, BusError::InvalidTonewheelOrganState(_)));
}

#[test]
fn planner_bridge_24_commercial_presets_and_physics_curves() {
    let presets = commercial_organ_presets();
    assert_eq!(presets.len(), COMMERCIAL_ORGAN_PRESET_COUNT);

    let mut studio = OrganStudioState::default();
    for id in 0..(COMMERCIAL_ORGAN_PRESET_COUNT as u16) {
        let preset = find_commercial_preset(id).expect("preset exists");
        assert!(!preset.name_zh.is_empty());
        let applied = apply_commercial_preset_to_studio(&mut studio, id).expect("apply preset");
        assert_eq!(applied.id, id);
        assert!(studio.validate().is_ok());

        let wheels = evaluate_studio_tonewheel_table(studio.active_engine());
        assert_eq!(wheels.len(), PLANNER_TONEWHEEL_COUNT);
        assert!(wheels[0].frequency_hz > 30.0 && wheels[90].frequency_hz > wheels[0].frequency_hz);

        let mapping =
            evaluate_studio_key_drawbar_wheels(studio.active_engine(), OrganManualKind::Upper, 60);
        assert_eq!(mapping.len(), PLANNER_DRAWBAR_COUNT);

        let curves = evaluate_studio_tube_crossover_curves(studio.active_engine());
        assert!(curves.transfer_out.iter().all(|v| v.is_finite()));
        assert!(curves.horn_hp_db.iter().all(|v| v.is_finite()));
        assert!(curves.drum_lp_db.iter().all(|v| v.is_finite()));
    }

    let mut fast_studio = showcase_organ_studio_state();
    fast_studio.active_engine_mut().rotary.speed_mode = RotarySpeedMode::TremoloFast;
    let kin = predict_studio_rotary_kinematics(fast_studio.active_engine(), 48.0, 40.0, 3.0);
    assert!(kin.horn_max_doppler_cents.is_finite() && kin.horn_max_doppler_cents > 0.0);
    assert!(kin.drum_max_doppler_cents.is_finite() && kin.drum_max_doppler_cents > 0.0);
    assert!(!kin.points.is_empty());
}
