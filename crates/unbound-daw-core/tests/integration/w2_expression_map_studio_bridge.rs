use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::expression_map_compiler::{
    ArticulationSpanInput, LegatoConfig, TempoSegment, TimelineNoteInput,
};
use unbound_daw_core::expression_map_model::{
    EXPRESSION_MAPS_STUDIO_EXTENSION_KEY, ExpressionMapsStudioState, OrchestralSectionPreset,
};
use unbound_daw_core::expression_map_studio_bridge::{
    clamp_tick_to_film_cue_floor, compile_preset_timeline, export_preset_to_expressionmap_xml,
    expression_map_health_check, import_expressionmap_xml_blueprint, load_project_expression_maps,
    preset_by_section, store_project_expression_maps_optional,
};
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NonEmptyString, StaticNodeRegistry};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn make_test_project(title: &str) -> Project {
    let name = NonEmptyString::new(title).expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn persistence_roundtrip_health_and_extension_coexistence() {
    let mut project = make_test_project("管弦乐总谱工程");
    project.extra_fields.insert(
        "other_extension_v1".to_string(),
        serde_json::json!({ "keep": true }),
    );

    let initial_health = expression_map_health_check(&project);
    assert!(!initial_health.present);
    assert!(initial_health.valid_schema);
    assert!(initial_health.checksum_valid);

    let state = ExpressionMapsStudioState::default_with_builtin_presets();
    store_project_expression_maps_optional(&mut project, Some(&state))
        .expect("store expression map state");

    assert!(project.extra_fields.contains_key("other_extension_v1"));
    assert!(
        project
            .extra_fields
            .contains_key(EXPRESSION_MAPS_STUDIO_EXTENSION_KEY)
    );

    let health = expression_map_health_check(&project);
    assert!(health.present);
    assert!(health.valid_schema);
    assert!(health.checksum_valid);
    assert_eq!(health.preset_count, 5);

    let loaded = load_project_expression_maps(&project)
        .expect("load expression map state")
        .expect("state present");
    assert_eq!(loaded.presets.len(), 5);
    assert_eq!(
        loaded.checksum_fnv1a,
        loaded.compute_checksum().expect("checksum")
    );

    store_project_expression_maps_optional(&mut project, None).expect("clear state");
    assert!(
        !project
            .extra_fields
            .contains_key(EXPRESSION_MAPS_STUDIO_EXTENSION_KEY)
    );
    assert!(project.extra_fields.contains_key("other_extension_v1"));
}

#[test]
fn w1_presets_bridge_to_w2_compiler_xml_and_film_cue_floor() {
    let state = ExpressionMapsStudioState::default_with_builtin_presets();
    for section in OrchestralSectionPreset::ALL {
        let preset = preset_by_section(&state, section).expect("builtin section preset");
        let xml = export_preset_to_expressionmap_xml(preset, true).expect("export xml");
        let imported = import_expressionmap_xml_blueprint(&xml).expect("import xml");
        assert_eq!(imported.name, preset.name);
        assert_eq!(imported.slots.len(), preset.slots.len());
    }

    let strings = preset_by_section(&state, OrchestralSectionPreset::StringsSoloAndEnsemble)
        .expect("strings preset");
    let first_slot_id = *strings.slots.keys().next().expect("at least one slot");

    let output = compile_preset_timeline(
        strings,
        vec![
            TimelineNoteInput {
                note_id: 1,
                start_tick: 480,
                duration_ticks: 960,
                pitch: 60,
                velocity: 96,
                channel: 0,
                attribute_slot_ids: Vec::new(),
            },
            TimelineNoteInput {
                note_id: 2,
                start_tick: 1400,
                duration_ticks: 960,
                pitch: 64,
                velocity: 104,
                channel: 0,
                attribute_slot_ids: Vec::new(),
            },
        ],
        vec![ArticulationSpanInput {
            start_tick: 0,
            end_tick: Some(3840),
            slot_id: first_slot_id,
            channel: Some(0),
        }],
        vec![TempoSegment {
            start_tick: 0,
            start_bpm: 120.0,
            end_bpm: None,
            time_signature_num: 4,
            time_signature_den: 4,
        }],
        960,
        48_000,
        0,
        LegatoConfig {
            enabled: true,
            min_overlap_ticks: 15,
            max_legato_interval_semitones: 12,
            target_legato_slot_id: None,
            legato_trim_ticks: None,
        },
        true,
    )
    .expect("compile strings timeline");

    assert!(!output.events.is_empty());

    let (clamped_tick, was_clamped) = clamp_tick_to_film_cue_floor(200, 360, 120);
    assert_eq!(clamped_tick, 120);
    assert!(was_clamped);
}

#[test]
fn transaction_bus_expression_map_commit_undo_redo() {
    let project = make_test_project("交响乐工程");
    let registry = StaticNodeRegistry::new();
    let history = HistoryConfig::new(64).expect("history config");
    let mut bus = TransactionBus::new(project, history, &registry).expect("create bus");

    let mut state_a = ExpressionMapsStudioState::default_with_builtin_presets();
    state_a.global_lookahead_enabled = true;
    state_a.refresh_checksum().expect("refresh checksum a");

    let mut state_b = state_a.clone();
    state_b.global_lookahead_enabled = false;
    state_b.refresh_checksum().expect("refresh checksum b");

    bus.dispatch(
        Transaction {
            id: TransactionId::new(101),
            actor: Actor::Human,
            label: NonEmptyString::new("启用全局演奏法预读取").expect("label"),
            commands: vec![Command::SetExpressionMapStudioState {
                state: Some(Box::new(state_a.clone())),
            }],
        },
        &registry,
    )
    .expect("commit state_a");

    let snap_a = load_project_expression_maps(&bus.snapshot())
        .expect("load a")
        .expect("present a");
    assert!(snap_a.global_lookahead_enabled);

    bus.dispatch(
        Transaction {
            id: TransactionId::new(102),
            actor: Actor::Human,
            label: NonEmptyString::new("关闭全局演奏法预读取").expect("label"),
            commands: vec![Command::SetExpressionMapStudioState {
                state: Some(Box::new(state_b.clone())),
            }],
        },
        &registry,
    )
    .expect("commit state_b");

    let snap_b = load_project_expression_maps(&bus.snapshot())
        .expect("load b")
        .expect("present b");
    assert!(!snap_b.global_lookahead_enabled);

    bus.undo().expect("undo to a");
    let after_undo = load_project_expression_maps(&bus.snapshot())
        .expect("load undo")
        .expect("present undo");
    assert!(after_undo.global_lookahead_enabled);

    bus.redo().expect("redo to b");
    let after_redo = load_project_expression_maps(&bus.snapshot())
        .expect("load redo")
        .expect("present redo");
    assert!(!after_redo.global_lookahead_enabled);
}
