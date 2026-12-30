use unbound_daw_core::NonEmptyString;
use unbound_daw_core::acoustic_drum_model::{
    ACDRUM_EXTRA_FIELD_KEY, AbSlot, AcousticDrumModelError, AcousticDrumStudioState, DrumPieceId,
    RoomProfileKind, ShellMaterialKind,
};
use unbound_daw_core::acoustic_drum_planner::{
    ACDRUM_PRESET_COUNT, ACDRUM_SPECTRUM_POINTS, commercial_acdrum_presets,
};
use unbound_daw_core::acoustic_drum_studio_bridge::{
    DEFAULT_PLANNER_SAMPLE_RATE_HZ, active_preset_index, apply_preset_by_id, apply_preset_by_index,
    evaluate_piece_modal_spectrum, gm_midi_note_to_drum_piece, load_project_acoustic_drum_studio,
    load_project_acoustic_drum_studio_or_default, plan_studio_propagation,
    showcase_acoustic_drum_studio_state, store_project_acoustic_drum_studio,
};
use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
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
    let name = NonEmptyString::new("AcousticDrumW2Bridge").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("valid bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("valid time signature"),
    );
    Project::new(name, tb)
}

#[test]
fn acoustic_drum_project_persistence_roundtrip_and_corruption_fallback() {
    let mut project = make_test_project();
    assert!(
        load_project_acoustic_drum_studio(&project)
            .expect("load empty project")
            .is_none()
    );

    let mut state = showcase_acoustic_drum_studio_state();
    state.selected_piece = DrumPieceId::Kick;
    state
        .active_engine_mut()
        .piece_mut(DrumPieceId::Kick)
        .tuning_hz = 52.0;
    state.active_engine_mut().geometry.room_profile = RoomProfileKind::ConcertHall;

    store_project_acoustic_drum_studio(&mut project, &state).expect("store studio state");
    assert!(project.extra_fields.contains_key(ACDRUM_EXTRA_FIELD_KEY));

    let loaded = load_project_acoustic_drum_studio(&project)
        .expect("load stored studio state")
        .expect("studio state present");
    assert_eq!(loaded, state);

    if let Some(serde_json::Value::Object(map)) =
        project.extra_fields.get_mut(ACDRUM_EXTRA_FIELD_KEY)
    {
        map.insert("checksum_fnv1a".to_string(), serde_json::json!(12345u64));
    }
    let err = load_project_acoustic_drum_studio(&project).expect_err("corrupted checksum");
    assert!(matches!(
        err,
        AcousticDrumModelError::ChecksumMismatch { .. }
    ));

    let fallback = load_project_acoustic_drum_studio_or_default(&project);
    assert_eq!(fallback, AcousticDrumStudioState::default_studio());
}

#[test]
fn acoustic_drum_transaction_bus_undo_redo_lifecycle() {
    let reg = EmptyRegistry;
    let mut bus = TransactionBus::new(
        make_test_project(),
        HistoryConfig::new(64).expect("history config"),
        &reg,
    )
    .expect("create transaction bus");

    let mut first = AcousticDrumStudioState::default_studio();
    assert!(apply_preset_by_index(&mut first, 3));
    first
        .active_engine_mut()
        .piece_mut(DrumPieceId::Snare)
        .shell_material = ShellMaterialKind::Brass;

    let mut second = first.clone();
    second.switch_slot(AbSlot::SlotB);
    assert!(apply_preset_by_index(&mut second, 12));
    second.copy_active_to_other_slot();

    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("设置原声鼓组初始预设").expect("label"),
        commands: vec![Command::SetAcousticDrumStudioState {
            state: Some(Box::new(first.clone())),
        }],
    };
    let _ = bus.dispatch(tx1, &reg).expect("commit first state");
    assert_eq!(
        load_project_acoustic_drum_studio(&bus.snapshot())
            .expect("load first")
            .expect("first present"),
        first
    );

    let tx2 = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("切换原声鼓组槽位与预设").expect("label"),
        commands: vec![Command::SetAcousticDrumStudioState {
            state: Some(Box::new(second.clone())),
        }],
    };
    let _ = bus.dispatch(tx2, &reg).expect("commit second state");
    assert_eq!(
        load_project_acoustic_drum_studio(&bus.snapshot())
            .expect("load second")
            .expect("second present"),
        second
    );

    let _ = bus.undo().expect("undo to first");
    assert_eq!(
        load_project_acoustic_drum_studio(&bus.snapshot())
            .expect("load after undo")
            .expect("first restored"),
        first
    );

    let _ = bus.undo().expect("undo to empty");
    assert!(
        load_project_acoustic_drum_studio(&bus.snapshot())
            .expect("load empty after second undo")
            .is_none()
    );

    let _ = bus.redo().expect("redo to first");
    let _ = bus.redo().expect("redo to second");
    assert_eq!(
        load_project_acoustic_drum_studio(&bus.snapshot())
            .expect("load after redo")
            .expect("second restored"),
        second
    );

    let mut invalid = showcase_acoustic_drum_studio_state();
    invalid.schema_version = 999;
    let bad_tx = Transaction {
        id: TransactionId::new(3),
        actor: Actor::Human,
        label: NonEmptyString::new("非法原声鼓组版本").expect("label"),
        commands: vec![Command::SetAcousticDrumStudioState {
            state: Some(Box::new(invalid)),
        }],
    };
    let err = bus
        .dispatch(bad_tx, &reg)
        .expect_err("must reject invalid schema version");
    assert!(matches!(err, BusError::InvalidAcousticDrumState(_)));
}

#[test]
fn acoustic_drum_planner_presets_spectrum_and_gm_mapping() {
    let presets = commercial_acdrum_presets();
    assert_eq!(presets.len(), ACDRUM_PRESET_COUNT);

    let mut state = AcousticDrumStudioState::default_studio();
    for (idx, preset) in presets.iter().enumerate() {
        assert!(apply_preset_by_id(&mut state, preset.id));
        assert_eq!(active_preset_index(&state), idx);

        let plan = plan_studio_propagation(state.active_engine(), DEFAULT_PLANNER_SAMPLE_RATE_HZ);
        assert!((plan.sample_rate_hz - DEFAULT_PLANNER_SAMPLE_RATE_HZ).abs() < 1e-3);
        for row in &plan.normalized_bleed_matrix {
            for &val in row {
                assert!(val.is_finite());
                assert!((0.0..=1.0).contains(&val));
            }
        }

        let spec = evaluate_piece_modal_spectrum(state.active_engine(), DrumPieceId::Snare);
        assert_eq!(spec.len(), ACDRUM_SPECTRUM_POINTS);
        assert!(
            spec.iter()
                .all(|p| p.freq_hz.is_finite() && p.magnitude_db.is_finite())
        );
    }

    assert_eq!(
        gm_midi_note_to_drum_piece(36),
        Some((DrumPieceId::Kick, None))
    );
    assert_eq!(
        gm_midi_note_to_drum_piece(38),
        Some((DrumPieceId::Snare, None))
    );
    assert_eq!(
        gm_midi_note_to_drum_piece(42),
        Some((DrumPieceId::HiHat, Some(0.08)))
    );
    assert_eq!(
        gm_midi_note_to_drum_piece(46),
        Some((DrumPieceId::HiHat, Some(0.90)))
    );
    assert_eq!(
        gm_midi_note_to_drum_piece(48),
        Some((DrumPieceId::HighTom, None))
    );
    assert_eq!(
        gm_midi_note_to_drum_piece(45),
        Some((DrumPieceId::MidTom, None))
    );
    assert_eq!(
        gm_midi_note_to_drum_piece(41),
        Some((DrumPieceId::FloorTom, None))
    );
    assert_eq!(
        gm_midi_note_to_drum_piece(49),
        Some((DrumPieceId::Crash, None))
    );
    assert_eq!(
        gm_midi_note_to_drum_piece(51),
        Some((DrumPieceId::Ride, None))
    );
    assert_eq!(gm_midi_note_to_drum_piece(127), None);
}
