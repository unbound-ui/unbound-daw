use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec, NonEmptyString};
use unbound_daw_core::spatial_bed_model::{
    BedLayoutKind, SPATIAL_STUDIO_EXTENSION_KEY, SpatialStudioProjectState,
};
use unbound_daw_core::spatial_studio_bridge::{
    compute_spatial_studio_checksum, load_project_spatial_studio_state,
    load_project_spatial_studio_state_with_fallback, project_spatial_studio_checksum,
    save_project_spatial_studio_state, showcase_spatial_studio_state, spatial_studio_health_check,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("SpatialStudioW2CoreTest").expect("valid name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn spatial_studio_fnv1a_persistence_and_health_check_roundtrip() {
    let mut project = make_test_project();
    let empty_health = spatial_studio_health_check(&project);
    assert!(empty_health.valid);
    assert!(!empty_health.present_in_project);
    assert_eq!(empty_health.fnv1a_checksum, 0);

    let state = showcase_spatial_studio_state();
    let cs0 = save_project_spatial_studio_state(&mut project, &state).expect("save spatial state");
    let cs_direct = compute_spatial_studio_checksum(&state).expect("compute checksum");
    assert_ne!(cs0, 0);
    assert_eq!(cs0, cs_direct);
    assert!(
        project
            .extra_fields
            .contains_key(SPATIAL_STUDIO_EXTENSION_KEY)
    );

    let reloaded = load_project_spatial_studio_state(&project)
        .expect("load spatial state")
        .expect("state present");
    assert_eq!(reloaded, state);
    assert_eq!(
        project_spatial_studio_checksum(&project).expect("checksum"),
        Some(cs0)
    );

    let health = spatial_studio_health_check(&project);
    assert!(health.valid);
    assert!(health.present_in_project);
    assert_eq!(health.fnv1a_checksum, cs0);
    assert_eq!(health.layout_code, "atmos_714");
    assert_eq!(health.object_count, 2);
    assert_eq!(health.lfe_cutoff_hz, 80);

    project.extra_fields.insert(
        SPATIAL_STUDIO_EXTENSION_KEY.to_owned(),
        serde_json::json!({ "invalid": true }),
    );
    let (fallback, err) = load_project_spatial_studio_state_with_fallback(&project);
    assert!(err.is_some());
    assert_eq!(fallback.master_bed_layout, BedLayoutKind::Atmos714);
    let bad_health = spatial_studio_health_check(&project);
    assert!(!bad_health.valid);
    assert!(bad_health.error_message.is_some());
}

#[test]
fn transaction_bus_set_spatial_studio_state_undo_redo_and_validation() {
    let project = make_test_project();
    let reg = EmptyRegistry;
    let history = HistoryConfig::new(16).expect("history config");
    let mut bus = TransactionBus::new(project, history, &reg).expect("bus");

    let state_a = showcase_spatial_studio_state();
    let mut state_b = state_a.clone();
    state_b.master_bed_layout = BedLayoutKind::Surround51;
    state_b.programme.reference_layout = BedLayoutKind::Surround51;
    state_b.lfe_management.cutoff_hz = 100;

    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("设置全景声初始状态").expect("label"),
        commands: vec![Command::SetSpatialStudioState {
            state: Some(Box::new(state_a.clone())),
        }],
    };
    let _ = bus.dispatch(tx1, &reg).expect("commit state_a");
    assert_eq!(
        load_project_spatial_studio_state(&bus.snapshot()).expect("load a"),
        Some(state_a.clone())
    );

    let tx2 = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("切换环绕声布局与低频分频点").expect("label"),
        commands: vec![Command::SetSpatialStudioState {
            state: Some(Box::new(state_b.clone())),
        }],
    };
    let _ = bus.dispatch(tx2, &reg).expect("commit state_b");
    assert_eq!(
        load_project_spatial_studio_state(&bus.snapshot()).expect("load b"),
        Some(state_b)
    );

    let _ = bus.undo().expect("undo to state_a");
    assert_eq!(
        load_project_spatial_studio_state(&bus.snapshot()).expect("after undo 1"),
        Some(state_a.clone())
    );

    let _ = bus.undo().expect("undo to empty");
    assert_eq!(
        load_project_spatial_studio_state(&bus.snapshot()).expect("after undo 2"),
        None
    );

    let _ = bus.redo().expect("redo to state_a");
    assert_eq!(
        load_project_spatial_studio_state(&bus.snapshot()).expect("after redo 1"),
        Some(state_a)
    );

    let mut invalid = SpatialStudioProjectState::new(BedLayoutKind::Atmos714);
    invalid.lfe_management.cutoff_hz = 45;
    let bad_tx = Transaction {
        id: TransactionId::new(3),
        actor: Actor::Human,
        label: NonEmptyString::new("拒绝非法低频分频点").expect("label"),
        commands: vec![Command::SetSpatialStudioState {
            state: Some(Box::new(invalid)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &reg)
        .expect_err("invalid lfe cutoff must fail");
    assert!(matches!(err, BusError::InvalidSpatialStudioState(_)));
}
