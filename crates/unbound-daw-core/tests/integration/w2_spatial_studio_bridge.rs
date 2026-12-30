use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NonEmptyString, StaticNodeRegistry};
use unbound_daw_core::spatial_bed_model::{
    BedLayoutKind, SPATIAL_STUDIO_EXTENSION_KEY, SpatialStudioProjectState,
    evaluate_object_pose_at_tick,
};
use unbound_daw_core::spatial_studio_bridge::{
    build_showcase_spatial_studio_state, canonical_spatial_studio_fnv1a_64,
    load_project_spatial_studio_optional, spatial_studio_health_check,
    store_project_spatial_studio_optional,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("全景声空间工作台测试工程".to_string()).expect("project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn spatial_studio_persistence_fnv1a_coexistence_and_health_check() {
    let mut project = make_test_project();
    project.extra_fields.insert(
        "control_room_v1".to_string(),
        serde_json::json!({ "schema_version": 1 }),
    );
    project.extra_fields.insert(
        "spatial_audio_v1".to_string(),
        serde_json::json!({ "schema_version": 1 }),
    );

    let absent = spatial_studio_health_check(&project);
    assert!(!absent.present);
    assert!(absent.checksum_valid);
    assert_eq!(absent.extension_key, SPATIAL_STUDIO_EXTENSION_KEY);
    assert_eq!(absent.coexisting_other_keys.len(), 2);

    let state = build_showcase_spatial_studio_state(BedLayoutKind::Atmos714);
    let cs_direct = canonical_spatial_studio_fnv1a_64(&state).expect("fnv1a");
    let cs_stored = store_project_spatial_studio_optional(&mut project, Some(&state))
        .expect("store spatial studio state");
    assert_ne!(cs_direct, 0);
    assert_eq!(cs_direct, cs_stored);

    let health = spatial_studio_health_check(&project);
    assert!(health.present);
    assert!(health.checksum_valid);
    assert_eq!(health.master_bed_layout, BedLayoutKind::Atmos714);
    assert_eq!(health.checksum_fnv1a, cs_direct);
    assert!(health.dynamic_object_count >= 1);
    assert_eq!(health.coexisting_other_keys.len(), 2);

    let loaded = load_project_spatial_studio_optional(&project)
        .expect("load spatial studio state")
        .expect("state present");
    assert_eq!(loaded, state);

    let dyn_obj = loaded
        .objects
        .get("AO_1001")
        .expect("showcase dynamic object");
    let pose = evaluate_object_pose_at_tick(dyn_obj, Tick::new(960)).expect("evaluate pose");
    assert!(pose.position.azimuth_deg.is_finite());
    assert!(pose.position.elevation_deg.is_finite());

    let cleared_cs = store_project_spatial_studio_optional(&mut project, None)
        .expect("remove spatial studio state");
    assert_eq!(cleared_cs, 0);
    assert!(
        load_project_spatial_studio_optional(&project)
            .expect("load after remove")
            .is_none()
    );
    assert!(project.extra_fields.contains_key("control_room_v1"));
    assert!(project.extra_fields.contains_key("spatial_audio_v1"));
}

#[test]
fn transaction_bus_spatial_studio_commit_undo_redo_and_validation() {
    let registry = StaticNodeRegistry::new();
    let history = HistoryConfig::new(64).expect("history config");
    let mut bus = TransactionBus::new(make_test_project(), history, &registry).expect("create bus");
    let state = build_showcase_spatial_studio_state(BedLayoutKind::Atmos714);

    let tx = Transaction {
        id: TransactionId::new(2001),
        actor: Actor::Human,
        label: NonEmptyString::new("写入全景声工作台配置".to_string()).expect("label"),
        commands: vec![Command::SetSpatialStudioState {
            state: Some(Box::new(state.clone())),
        }],
    };
    bus.dispatch(tx, &registry).expect("commit spatial state");
    let snap_commit = bus.snapshot();
    assert_eq!(
        load_project_spatial_studio_optional(&snap_commit).expect("load"),
        Some(state.clone())
    );

    bus.undo().expect("undo spatial state");
    let snap_undo = bus.snapshot();
    assert!(
        load_project_spatial_studio_optional(&snap_undo)
            .expect("load after undo")
            .is_none()
    );

    bus.redo().expect("redo spatial state");
    let snap_redo = bus.snapshot();
    assert_eq!(
        load_project_spatial_studio_optional(&snap_redo).expect("load after redo"),
        Some(state)
    );

    let mut invalid = SpatialStudioProjectState::new(BedLayoutKind::Surround51);
    invalid.schema_version = 999;
    let bad_tx = Transaction {
        id: TransactionId::new(2002),
        actor: Actor::Human,
        label: NonEmptyString::new("非法空间版本校验".to_string()).expect("label"),
        commands: vec![Command::SetSpatialStudioState {
            state: Some(Box::new(invalid)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &registry)
        .expect_err("must reject invalid schema version");
    assert!(matches!(err, BusError::InvalidSpatialStudioState(_)));
}
