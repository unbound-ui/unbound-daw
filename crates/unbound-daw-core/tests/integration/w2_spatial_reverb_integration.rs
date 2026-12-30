use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec, NonEmptyString};
use unbound_daw_core::spatial_reverb_model::{
    SPATIAL_REVERB_EXTENSION_KEY, SPATIAL_REVERB_ISOLATED_SIBLING_KEYS, SpatialReverbProjectState,
    WallFace, WallMaterialPreset, WallMaterialSpec, load_project_spatial_reverb_optional,
    spatial_reverb_extension_descriptor, spatial_reverb_health_check,
    synthesize_spatial_reverb_ir_package,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn default_timebase() -> Timebase {
    Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("time sig"),
    )
}

#[test]
fn w2_spatial_reverb_persistence_undo_redo_and_checksum_guard() {
    let project = Project::new(
        NonEmptyString::new("空间混响总装持久化测试").expect("name"),
        default_timebase(),
    );
    let history = HistoryConfig::new(32).expect("history");
    let registry = EmptyRegistry;
    let mut bus = TransactionBus::new(project, history, &registry).expect("bus");

    let mut state = SpatialReverbProjectState::default_concert_hall();
    state.room.length_m = 36.5;
    state.room.wall_materials[WallFace::Front.index()] =
        WallMaterialSpec::from_preset(WallMaterialPreset::MarbleStone);
    state.tail.rt60_mid_s = 2.65;
    state.tail.dry_wet_pct = 48.0;

    let tx = Transaction {
        id: TransactionId::new(7881),
        actor: Actor::Human,
        label: NonEmptyString::new("写入空间混响配置").expect("label"),
        commands: vec![Command::SetSpatialReverbState {
            state: Some(Box::new(state.clone())),
        }],
    };
    bus.dispatch(tx, &registry)
        .expect("commit spatial reverb state");

    let snap = bus.snapshot();
    assert!(snap.extra_fields.contains_key(SPATIAL_REVERB_EXTENSION_KEY));
    let loaded = load_project_spatial_reverb_optional(&snap)
        .expect("load spatial reverb")
        .expect("state must exist");
    assert!((loaded.room.length_m - 36.5).abs() < 1e-6);
    assert!((loaded.tail.rt60_mid_s - 2.65).abs() < 1e-6);
    assert_eq!(
        loaded.room.wall_materials[WallFace::Front.index()].preset,
        WallMaterialPreset::MarbleStone
    );

    let mut tampered = snap.as_ref().clone();
    if let Some(obj) = tampered
        .extra_fields
        .get_mut(SPATIAL_REVERB_EXTENSION_KEY)
        .and_then(|v| v.as_object_mut())
    {
        obj.insert(
            "checksum_fnv1a".to_string(),
            serde_json::json!(loaded.checksum_fnv1a ^ 0xDEAD_BEEF),
        );
    }
    assert!(load_project_spatial_reverb_optional(&tampered).is_err());

    bus.undo().expect("undo spatial reverb");
    assert!(
        load_project_spatial_reverb_optional(&bus.snapshot())
            .expect("load after undo")
            .is_none()
    );

    bus.redo().expect("redo spatial reverb");
    let reloaded = load_project_spatial_reverb_optional(&bus.snapshot())
        .expect("load after redo")
        .expect("state restored after redo");
    assert_eq!(reloaded.checksum_fnv1a, loaded.checksum_fnv1a);
}

#[test]
fn w2_spatial_reverb_rejects_invalid_state_and_preserves_siblings() {
    let mut project = Project::new(
        NonEmptyString::new("空间混响扩展槽隔离测试").expect("name"),
        default_timebase(),
    );
    for sibling in SPATIAL_REVERB_ISOLATED_SIBLING_KEYS {
        project
            .extra_fields
            .insert((*sibling).to_string(), serde_json::json!({ "ok": true }));
    }

    let desc = spatial_reverb_extension_descriptor();
    assert_eq!(desc.extension_key, SPATIAL_REVERB_EXTENSION_KEY);

    let health_empty = spatial_reverb_health_check(&project);
    assert!(!health_empty.present);
    assert!(health_empty.checksum_valid);
    assert!(health_empty.ir_synth_valid);
    assert_eq!(
        health_empty.coexisting_other_keys.len(),
        SPATIAL_REVERB_ISOLATED_SIBLING_KEYS.len()
    );

    let history = HistoryConfig::new(16).expect("history");
    let registry = EmptyRegistry;
    let mut bus = TransactionBus::new(project, history, &registry).expect("bus");

    let mut invalid_state = SpatialReverbProjectState::default_concert_hall();
    invalid_state.room.length_m = f64::NAN;
    let bad_tx = Transaction {
        id: TransactionId::new(7882),
        actor: Actor::Human,
        label: NonEmptyString::new("非法声学房间参数").expect("label"),
        commands: vec![Command::SetSpatialReverbState {
            state: Some(Box::new(invalid_state)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &registry)
        .expect_err("NaN room dimension must fail");
    assert!(matches!(err, BusError::InvalidSpatialReverbState(_)));

    let good_state = SpatialReverbProjectState::default_concert_hall();
    let good_tx = Transaction {
        id: TransactionId::new(7883),
        actor: Actor::Human,
        label: NonEmptyString::new("写入合法声学房间").expect("label"),
        commands: vec![Command::SetSpatialReverbState {
            state: Some(Box::new(good_state.clone())),
        }],
    };
    bus.dispatch(good_tx, &registry)
        .expect("commit valid state");

    let health = spatial_reverb_health_check(&bus.snapshot());
    assert!(health.present);
    assert!(health.checksum_valid);
    assert!(health.ir_synth_valid);
    assert!(health.ray_count > 0);
    assert!(health.partition_count > 0);
    assert!(health.diagnostic.is_none());
    assert_eq!(
        health.coexisting_other_keys.len(),
        SPATIAL_REVERB_ISOLATED_SIBLING_KEYS.len()
    );

    let pkg_a =
        synthesize_spatial_reverb_ir_package(&good_state, 48_000, 16).expect("first ir package");
    let pkg_b =
        synthesize_spatial_reverb_ir_package(&good_state, 48_000, 16).expect("second ir package");
    assert_eq!(pkg_a.ir.left, pkg_b.ir.left);
    assert_eq!(pkg_a.ir.right, pkg_b.ir.right);
    assert_eq!(
        pkg_a.partitions.partition_count,
        pkg_b.partitions.partition_count
    );
    assert_eq!(pkg_a.decay_slices.len(), 16);
}
