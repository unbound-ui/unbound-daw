use unbound_daw_core::acoustic_drum_model::{
    ACDRUM_EXTRA_FIELD_KEY, ACDRUM_PIECE_COUNT, ACDRUM_SCHEMA_VERSION, AbSlot,
    AcousticDrumStudioState, DrumPieceId, RoomProfileKind, ShellMaterialKind,
};
use unbound_daw_core::acoustic_drum_planner::{
    ACDRUM_PRESET_COUNT, ACDRUM_SPECTRUM_POINTS, commercial_acdrum_presets,
};
use unbound_daw_core::acoustic_drum_studio_bridge::{
    acoustic_drum_health_check, apply_commercial_preset_by_index_to_studio,
    apply_commercial_preset_to_studio, evaluate_selected_piece_modal_spectrum,
    gm_midi_note_to_drum_piece, load_or_default_acoustic_drum_project,
    project_has_acoustic_drum_extension, save_and_verify_acoustic_drum_project,
    solve_propagation_for_studio,
};
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NonEmptyString, StaticNodeRegistry};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project() -> Project {
    let name = NonEmptyString::new("AcousticDrumW2BridgeTest").expect("project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn w2_acoustic_drum_persistence_and_coexistence_roundtrip() {
    let mut project = make_test_project();
    project.extra_fields.insert(
        "other_extension_v1".to_owned(),
        serde_json::json!({"ok": 1}),
    );

    let mut studio = AcousticDrumStudioState::default();
    let preset = apply_commercial_preset_by_index_to_studio(&mut studio, 7);
    assert_eq!(studio.active_preset_id, preset.id);
    studio.copy_active_to_other_slot();
    studio.switch_slot(AbSlot::SlotB);
    studio
        .active_engine_mut()
        .piece_mut(DrumPieceId::Snare)
        .shell_material = ShellMaterialKind::Brass;

    let checksum = save_and_verify_acoustic_drum_project(&mut project, &studio)
        .expect("save and verify acoustic drum project");
    assert_ne!(checksum, 0);
    assert!(project_has_acoustic_drum_extension(&project));

    let health = acoustic_drum_health_check(&project);
    assert!(health.present);
    assert!(health.checksum_valid);
    assert_eq!(health.extension_key, ACDRUM_EXTRA_FIELD_KEY);
    assert_eq!(health.schema_version, ACDRUM_SCHEMA_VERSION);
    assert_eq!(health.checksum_fnv1a, checksum);
    assert_eq!(health.coexisting_other_keys, vec!["other_extension_v1"]);

    let reloaded = load_or_default_acoustic_drum_project(&project).expect("reload");
    assert_eq!(reloaded, studio.sanitized());

    project.extra_fields.insert(
        ACDRUM_EXTRA_FIELD_KEY.to_owned(),
        serde_json::json!({
            "schema_version": 1,
            "checksum_fnv1a": 12345,
            "payload_json": "{}"
        }),
    );
    let broken_health = acoustic_drum_health_check(&project);
    assert!(broken_health.present);
    assert!(!broken_health.checksum_valid);
    assert!(broken_health.diagnostic.is_some());
}

#[test]
fn w2_acoustic_drum_all_24_presets_and_planner_bridge() {
    let bank = commercial_acdrum_presets();
    assert_eq!(bank.len(), ACDRUM_PRESET_COUNT);

    for preset in bank {
        let mut studio = AcousticDrumStudioState::default();
        let applied =
            apply_commercial_preset_to_studio(&mut studio, preset.id).expect("apply preset");
        assert_eq!(applied.id, preset.id);

        let prop = solve_propagation_for_studio(&studio, 48_000.0);
        for piece_idx in 0..ACDRUM_PIECE_COUNT {
            for bus_idx in 0..ACDRUM_PIECE_COUNT {
                let link = prop.links[piece_idx][bus_idx];
                assert!(link.distance_m.is_finite() && link.distance_m > 0.0);
                assert!(link.delay_ms.is_finite() && link.delay_ms >= 0.0);
                assert!(link.attenuation_linear.is_finite() && link.attenuation_linear > 0.0);
                assert!(prop.normalized_bleed_matrix[piece_idx][bus_idx].is_finite());
            }
        }

        let spectrum = evaluate_selected_piece_modal_spectrum(&studio);
        assert_eq!(spectrum.len(), ACDRUM_SPECTRUM_POINTS);
        assert!(
            spectrum
                .iter()
                .all(|p| p.freq_hz.is_finite() && p.magnitude_db.is_finite())
        );
    }

    assert_eq!(
        gm_midi_note_to_drum_piece(36).map(|m| m.piece),
        Some(DrumPieceId::Kick)
    );
    assert_eq!(
        gm_midi_note_to_drum_piece(38).map(|m| m.piece),
        Some(DrumPieceId::Snare)
    );
    let closed_hh = gm_midi_note_to_drum_piece(42).expect("closed hihat");
    assert_eq!(closed_hh.piece, DrumPieceId::HiHat);
    assert!(closed_hh.choke_hihat);
    let open_hh = gm_midi_note_to_drum_piece(46).expect("open hihat");
    assert_eq!(open_hh.piece, DrumPieceId::HiHat);
    assert!(!open_hh.choke_hihat);
}

#[test]
fn w2_acoustic_drum_transaction_bus_undo_redo() {
    let registry = StaticNodeRegistry::new();
    let history = HistoryConfig::new(64).expect("history config");
    let mut bus = TransactionBus::new(make_test_project(), history, &registry)
        .expect("create transaction bus");

    let mut state_v1 = AcousticDrumStudioState::default();
    state_v1.active_engine_mut().geometry.room_profile = RoomProfileKind::StoneLiveRoom;
    state_v1.active_engine_mut().global_bleed_scale = 0.85;

    let tx1 = Transaction {
        id: TransactionId::new(1001),
        actor: Actor::Human,
        label: NonEmptyString::new("设置原声鼓棚配置".to_owned()).expect("label"),
        commands: vec![Command::SetAcousticDrumStudioState {
            state: Some(Box::new(state_v1.clone())),
        }],
    };
    bus.dispatch(tx1, &registry).expect("commit v1");
    let loaded1 = load_or_default_acoustic_drum_project(&bus.snapshot()).expect("load v1");
    assert_eq!(
        loaded1.active_engine().geometry.room_profile,
        RoomProfileKind::StoneLiveRoom
    );

    let mut state_v2 = state_v1.clone();
    let _ = apply_commercial_preset_by_index_to_studio(&mut state_v2, 12);
    let tx2 = Transaction {
        id: TransactionId::new(1002),
        actor: Actor::Human,
        label: NonEmptyString::new("切换原声鼓组预设".to_owned()).expect("label"),
        commands: vec![Command::SetAcousticDrumStudioState {
            state: Some(Box::new(state_v2.clone())),
        }],
    };
    bus.dispatch(tx2, &registry).expect("commit v2");
    let loaded2 = load_or_default_acoustic_drum_project(&bus.snapshot()).expect("load v2");
    assert_eq!(loaded2.active_preset_id, state_v2.active_preset_id);

    bus.undo().expect("undo to v1");
    let after_undo =
        load_or_default_acoustic_drum_project(&bus.snapshot()).expect("load after undo");
    assert_eq!(after_undo.active_preset_id, state_v1.active_preset_id);

    bus.redo().expect("redo to v2");
    let after_redo =
        load_or_default_acoustic_drum_project(&bus.snapshot()).expect("load after redo");
    assert_eq!(after_redo.active_preset_id, state_v2.active_preset_id);
}
