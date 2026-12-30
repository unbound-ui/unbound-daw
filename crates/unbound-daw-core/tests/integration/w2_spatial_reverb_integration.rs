use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::convolution_reverb_studio::{
    CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY, ConvolutionReverbProjectState,
    store_project_convolution_reverb,
};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec, NonEmptyString};
use unbound_daw_core::spatial_reverb_model::{
    SPATIAL_REVERB_EXTENSION_KEY, SPATIAL_REVERB_ISOLATED_SIBLING_KEYS, SpatialReverbProjectState,
    WallFace, WallMaterialPreset, WallMaterialSpec, analyze_spatial_reverb_iso3382,
    load_project_spatial_or_conv_reverb, load_project_spatial_reverb_optional,
    spatial_reverb_extension_descriptor, spatial_reverb_health_check,
    store_project_spatial_and_conv_reverb, sync_room_geometry_to_conv_spec,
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
    assert!(health.iso3382_metrics.is_some());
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

#[test]
fn w2_spatial_reverb_dual_key_compat_room_sync_and_iso3382() {
    let mut spatial = SpatialReverbProjectState::default_concert_hall();
    spatial.room.length_m = 32.0;
    spatial.room.width_m = 18.5;
    spatial.room.height_m = 13.0;
    spatial.room.wall_materials[WallFace::Back.index()] =
        WallMaterialSpec::from_preset(WallMaterialPreset::HeavyVelvet);

    let conv_room = sync_room_geometry_to_conv_spec(&spatial);
    assert!((conv_room.length_m - 32.0).abs() < 1e-6);
    assert!((conv_room.width_m - 18.5).abs() < 1e-6);
    assert!((conv_room.height_m - 13.0).abs() < 1e-6);
    assert!(conv_room.walls[WallFace::Back.index()].alpha[3] > 0.5);

    let iso = analyze_spatial_reverb_iso3382(&spatial, 48_000).expect("iso3382 metrics");
    assert!(iso.rt60_t30_s.is_finite() && iso.rt60_t30_s > 0.1);
    assert!(iso.edt_s.is_finite() && iso.edt_s > 0.0);
    assert!(iso.definition_d50_pct.is_finite());

    let mut legacy_conv_project = Project::new(
        NonEmptyString::new("仅卷积键旧工程兼容").expect("name"),
        default_timebase(),
    );
    let mut conv_state = ConvolutionReverbProjectState::default_concert_hall();
    conv_state.room.length_m = 29.0;
    store_project_convolution_reverb(&mut legacy_conv_project, &conv_state)
        .expect("store conv only");

    let dual_from_conv = load_project_spatial_or_conv_reverb(&legacy_conv_project)
        .expect("load dual from conv")
        .expect("dual present");
    assert!(dual_from_conv.primary_conv_mode);
    assert!((dual_from_conv.conv.room.length_m - 29.0).abs() < 1e-6);
    assert!((dual_from_conv.spatial.room.length_m - 29.0).abs() < 1e-6);

    let mut dual_project = Project::new(
        NonEmptyString::new("双键同步持久化测试").expect("name"),
        default_timebase(),
    );
    store_project_spatial_and_conv_reverb(&mut dual_project, Some(&spatial), Some(&conv_state))
        .expect("store dual");
    assert!(
        dual_project
            .extra_fields
            .contains_key(SPATIAL_REVERB_EXTENSION_KEY)
    );
    assert!(
        dual_project
            .extra_fields
            .contains_key(CONVOLUTION_REVERB_STUDIO_EXTENSION_KEY)
    );
    let health = spatial_reverb_health_check(&dual_project);
    assert!(health.present);
    assert!(health.conv_reverb_present);
    assert!(health.iso3382_metrics.is_some());
}
