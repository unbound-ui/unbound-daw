use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::electric_piano_model::{
    AbSlot, EPNO_EXTRA_FIELD_KEY, EPNO_SCHEMA_VERSION, ElectricPianoModelKind,
    ElectricPianoStudioState, PickupSwitchMode, TremoloMode,
};
use unbound_daw_core::electric_piano_planner::EPNO_COMMERCIAL_PRESET_COUNT;
use unbound_daw_core::electric_piano_studio_bridge::{
    apply_commercial_preset_to_state, build_state_modal_table, commercial_preset_bank,
    default_commercial_studio_state, electric_piano_health_check, evaluate_state_pickup_profile,
    evaluate_state_velocity_curve, load_or_default_electric_piano_state,
    load_project_electric_piano_state, save_project_electric_piano_state,
};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NonEmptyString, StaticNodeRegistry};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_empty_project() -> Project {
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(
        NonEmptyString::new("EPNO测试工程").expect("project title"),
        tb,
    )
}

#[test]
fn commercial_preset_bank_and_modal_pickup_bridge_are_consistent() {
    let bank = commercial_preset_bank();
    assert_eq!(bank.len(), EPNO_COMMERCIAL_PRESET_COUNT);
    assert_eq!(bank.len(), 24);

    let mut state = default_commercial_studio_state();
    assert!(state.validate().is_ok());

    for preset in bank {
        let applied = apply_commercial_preset_to_state(&mut state, preset.id)
            .expect("preset id must resolve");
        assert_eq!(applied.id, preset.id);
        assert_eq!(state.active_engine().active_preset_id, preset.id);
        assert!(state.validate().is_ok());

        let modal_table = build_state_modal_table(state.active_engine());
        assert_eq!(modal_table.len(), 88);
        assert!(modal_table[0].fundamental_hz < modal_table[87].fundamental_hz);

        let profile = evaluate_state_pickup_profile(state.active_engine());
        assert!(profile.curve_64.iter().all(|v| v.is_finite()));
        assert!(profile.harmonic_amplitudes_8.iter().all(|v| v.is_finite()));

        let vel_curve = evaluate_state_velocity_curve(state.active_engine());
        assert_eq!(vel_curve.len(), 32);
        assert!(vel_curve.iter().all(|v| v.is_finite()));
    }
}

#[test]
fn transaction_bus_persists_undo_redo_and_rejects_invalid_state() {
    let project = make_empty_project();
    let reg = StaticNodeRegistry::new();
    let mut bus =
        TransactionBus::new(project, HistoryConfig::new(32).expect("history"), &reg).expect("bus");

    let mut studio = default_commercial_studio_state();
    studio.active_slot = AbSlot::SlotB;
    studio.slot_b.model = ElectricPianoModelKind::MarkI1978Bark;
    studio.slot_b.pickup.horizontal_offset = 0.65;
    studio.slot_b.pickup.vertical_distance = 0.25;
    studio.slot_b.pickup.switch_mode = PickupSwitchMode::BrightBoost;
    studio.slot_b.preamp.tremolo_mode = TremoloMode::HarmonicTremolo;
    studio.slot_b.preamp.drive_db = 14.0;
    studio.selected_preview_note = 64;

    let tx = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("更新经典机电电钢工作室状态").expect("label"),
        commands: vec![Command::SetElectricPianoState {
            state: Some(Box::new(studio.clone())),
        }],
    };
    let _ = bus.dispatch(tx, &reg).expect("dispatch must succeed");

    let snap = bus.snapshot();
    let loaded = load_project_electric_piano_state(&snap)
        .expect("load must succeed")
        .expect("state must exist");
    assert_eq!(loaded, studio);
    assert!(snap.extra_fields.contains_key(EPNO_EXTRA_FIELD_KEY));

    let health = electric_piano_health_check(&snap);
    assert!(health.present_in_project);
    assert!(health.valid);
    assert_eq!(health.schema_version, EPNO_SCHEMA_VERSION);
    assert_ne!(health.checksum_fnv1a64, 0);
    assert_eq!(health.active_slot, AbSlot::SlotB);

    let _ = bus.undo().expect("undo must succeed");
    assert!(
        load_project_electric_piano_state(&bus.snapshot())
            .expect("load after undo")
            .is_none()
    );

    let _ = bus.redo().expect("redo must succeed");
    let after_redo = load_project_electric_piano_state(&bus.snapshot())
        .expect("load after redo")
        .expect("state after redo");
    assert_eq!(after_redo, studio);

    let mut invalid = ElectricPianoStudioState::default();
    invalid.slot_a.preamp.drive_db = 999.0;
    let bad_tx = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("非法电钢状态").expect("label"),
        commands: vec![Command::SetElectricPianoState {
            state: Some(Box::new(invalid)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &reg)
        .expect_err("must reject invalid drive_db");
    assert!(matches!(err, BusError::InvalidElectricPianoState(_)));
}

#[test]
fn corrupted_fnv1a_payload_fails_strict_load_and_falls_back_safely() {
    let mut project = make_empty_project();
    let studio = default_commercial_studio_state();
    let checksum = save_project_electric_piano_state(&mut project, &studio).expect("save");
    assert_ne!(checksum, 0);

    if let Some(val) = project.extra_fields.get_mut(EPNO_EXTRA_FIELD_KEY)
        && let Some(obj) = val.as_object_mut()
    {
        obj.insert("fnv1a_checksum".to_owned(), serde_json::json!(12345_u64));
    }

    assert!(load_project_electric_piano_state(&project).is_err());
    let health = electric_piano_health_check(&project);
    assert!(health.present_in_project);
    assert!(!health.valid);

    let fallback = load_or_default_electric_piano_state(&project);
    assert!(fallback.validate().is_ok());
    assert_eq!(fallback.active_slot, AbSlot::SlotA);
}
