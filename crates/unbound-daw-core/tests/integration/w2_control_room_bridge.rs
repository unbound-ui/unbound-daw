use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::control_room::{
    CONTROL_ROOM_EXTENSION_KEY, KScaleMode, MonitorControllerState, MonitorSlotId,
};
use unbound_daw_core::control_room_studio_bridge::{
    compute_control_room_checksum, control_room_health_check, load_project_control_room_state,
    project_control_room_checksum, save_project_control_room_state, showcase_control_room_state,
};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec, NonEmptyString};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("ControlRoomW2CoreTest").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn control_room_state_roundtrip_fnv1a_and_health_check() {
    let mut project = make_test_project();
    let empty_health = control_room_health_check(&project);
    assert!(empty_health.valid);
    assert!(!empty_health.present_in_project);

    let state = showcase_control_room_state();
    let cs1 = save_project_control_room_state(&mut project, &state).expect("save state");
    let cs2 = compute_control_room_checksum(&state).expect("compute checksum");
    assert_ne!(cs1, 0);
    assert_eq!(cs1, cs2);
    assert!(
        project
            .extra_fields
            .contains_key(CONTROL_ROOM_EXTENSION_KEY)
    );

    let loaded = load_project_control_room_state(&project)
        .expect("load state")
        .expect("state present");
    assert_eq!(loaded, state);

    let stored_cs = project_control_room_checksum(&project)
        .expect("checksum query")
        .expect("checksum present");
    assert_eq!(stored_cs, cs1);

    let health = control_room_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.fnv1a_checksum, cs1);
    assert_eq!(health.k_scale_code, "k14");

    project.extra_fields.insert(
        CONTROL_ROOM_EXTENSION_KEY.to_owned(),
        serde_json::json!({ "schema_version": 999 }),
    );
    let corrupted_health = control_room_health_check(&project);
    assert!(!corrupted_health.valid);
    assert!(corrupted_health.error_message.is_some());
}

#[test]
fn transaction_bus_set_control_room_undo_redo_and_validation() {
    let project = make_test_project();
    let reg = EmptyRegistry;
    let history = HistoryConfig::new(16).expect("history config");
    let mut bus = TransactionBus::new(project, history, &reg).expect("bus");

    let state_a = showcase_control_room_state();
    let mut state_b = state_a.clone();
    state_b.active_slot = MonitorSlotId::Headphones;
    state_b.k_scale = KScaleMode::K20;
    state_b.dim_active = true;

    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("设置控制室初始状态").expect("label"),
        commands: vec![Command::SetControlRoomState {
            state: Some(Box::new(state_a.clone())),
        }],
    };
    let _ = bus.dispatch(tx1, &reg).expect("commit state_a");
    assert_eq!(
        load_project_control_room_state(&bus.snapshot()).expect("load a"),
        Some(state_a.clone())
    );

    let tx2 = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("切换耳机监听并开启压低").expect("label"),
        commands: vec![Command::SetControlRoomState {
            state: Some(Box::new(state_b.clone())),
        }],
    };
    let _ = bus.dispatch(tx2, &reg).expect("commit state_b");
    assert_eq!(
        load_project_control_room_state(&bus.snapshot()).expect("load b"),
        Some(state_b)
    );

    let _ = bus.undo().expect("undo to state_a");
    assert_eq!(
        load_project_control_room_state(&bus.snapshot()).expect("after undo 1"),
        Some(state_a.clone())
    );

    let _ = bus.undo().expect("undo to empty");
    assert_eq!(
        load_project_control_room_state(&bus.snapshot()).expect("after undo 2"),
        None
    );

    let _ = bus.redo().expect("redo to state_a");
    assert_eq!(
        load_project_control_room_state(&bus.snapshot()).expect("after redo 1"),
        Some(state_a)
    );

    let invalid = MonitorControllerState {
        master_level_db: 999.0,
        ..MonitorControllerState::default()
    };
    let bad_tx = Transaction {
        id: TransactionId::new(3),
        actor: Actor::Human,
        label: NonEmptyString::new("拒绝超限主监听音量").expect("label"),
        commands: vec![Command::SetControlRoomState {
            state: Some(Box::new(invalid)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &reg)
        .expect_err("invalid master level must fail");
    assert!(matches!(err, BusError::InvalidControlRoomState(_)));
}
