use serde_json::json;
use unbound_daw_core::NonEmptyString;
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::drum_groove_extractor::{
    DrumGroovePipelineConfig, DrumPieceKind as ExtractorPieceKind, TransientHitEvent,
    extract_drum_midi_and_groove,
};
use unbound_daw_core::drum_trigger_model::{
    DrumTriggerCommand, EXTRA_FIELD_KEY, SCHEMA_VERSION, compute_state_fingerprint_fnv1a64,
    load_drum_trigger_state,
};
use unbound_daw_core::drum_trigger_studio_bridge::{
    build_midi_clip_from_extracted_drum_track, drum_trigger_project_health_check,
    load_or_default_drum_trigger_project, project_has_drum_trigger_extension,
    register_extracted_drum_groove_in_project, save_and_verify_drum_trigger_project,
};
use unbound_daw_core::groove_pool::load_project_groove_pool;
use unbound_daw_core::id::TransactionId;
use unbound_daw_core::model::Project;
use unbound_daw_core::patch::{NodeKindId, NodeRegistry, NodeSpec};
use unbound_daw_core::tempo_map::TempoMap;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

struct EmptyRegistry;

impl NodeRegistry for EmptyRegistry {
    fn lookup(&self, _kind: &NodeKindId) -> Option<&NodeSpec> {
        None
    }
}

fn make_test_project() -> Project {
    let name = NonEmptyString::new("DrumTrigW2Bridge").expect("valid project name");
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    Project::new(name, tb)
}

#[test]
fn w2_drum_trigger_command_bus_undo_redo_and_project_persistence() {
    let mut project = make_test_project();
    project
        .extra_fields
        .insert("existing_studio_v1".to_owned(), json!({"keep": true}));

    let history_cfg = HistoryConfig::new(64).expect("history config");
    let registry = EmptyRegistry;
    let mut bus = TransactionBus::new(project, history_cfg, &registry).expect("bus");
    assert!(!project_has_drum_trigger_extension(bus.snapshot().as_ref()));

    let tx1 = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("Toggle Slot Polarity").expect("label"),
        commands: vec![Command::DrumTriggerStudio {
            command: Box::new(DrumTriggerCommand::SetSlotPolarity {
                channel_id: 2,
                slot_index: 0,
                polarity_inverted: true,
            }),
        }],
    };
    let _ = bus.dispatch(tx1, &registry).expect("commit polarity");
    assert!(project_has_drum_trigger_extension(bus.snapshot().as_ref()));

    let after_tx1 =
        load_or_default_drum_trigger_project(bus.snapshot().as_ref()).expect("load after tx1");
    let fp1 = compute_state_fingerprint_fnv1a64(&after_tx1);
    assert!(after_tx1.channels[&2].slots[0].polarity_inverted);

    let tx2 = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Human,
        label: NonEmptyString::new("Set Retrigger Guard").expect("label"),
        commands: vec![Command::DrumTriggerStudio {
            command: Box::new(DrumTriggerCommand::SetRetriggerGuard {
                channel_id: 2,
                retrigger_holdoff_ms: 28.0,
                retrigger_mask_slope_db_per_ms: 0.65,
            }),
        }],
    };
    let _ = bus.dispatch(tx2, &registry).expect("commit retrigger");
    let after_tx2 =
        load_or_default_drum_trigger_project(bus.snapshot().as_ref()).expect("load after tx2");
    let fp2 = compute_state_fingerprint_fnv1a64(&after_tx2);
    assert_ne!(fp2, fp1);

    let _ = bus.undo().expect("undo tx2");
    let after_undo =
        load_or_default_drum_trigger_project(bus.snapshot().as_ref()).expect("load after undo");
    assert_eq!(compute_state_fingerprint_fnv1a64(&after_undo), fp1);

    let _ = bus.redo().expect("redo tx2");
    let after_redo =
        load_or_default_drum_trigger_project(bus.snapshot().as_ref()).expect("load after redo");
    assert_eq!(compute_state_fingerprint_fnv1a64(&after_redo), fp2);

    assert_eq!(
        bus.snapshot().extra_fields.get("existing_studio_v1"),
        Some(&json!({"keep": true}))
    );

    let health = drum_trigger_project_health_check(bus.snapshot().as_ref());
    assert!(health.valid);
    assert_eq!(health.extension_key, EXTRA_FIELD_KEY);
    assert_eq!(health.schema_version, SCHEMA_VERSION);
    assert!(health.channel_count >= 4);
}

#[test]
fn w2_drum_trigger_midi_export_groove_pool_bridge_and_json_roundtrip() {
    let mut project = make_test_project();
    let state = load_or_default_drum_trigger_project(&project).expect("default state");
    let fp = save_and_verify_drum_trigger_project(&mut project, &state).expect("save verify");
    assert_ne!(fp, 0);

    let tempo_map = TempoMap::constant(project.timebase);
    let sr = 48_000_u32;
    let events = vec![
        TransientHitEvent::new(0, -3.0, ExtractorPieceKind::Kick, 1),
        TransientHitEvent::new(24_000, -4.5, ExtractorPieceKind::Snare, 2),
        TransientHitEvent::new(48_000, -3.5, ExtractorPieceKind::Kick, 1),
        TransientHitEvent::new(72_000, -4.0, ExtractorPieceKind::Snare, 2),
    ];
    let cfg = DrumGroovePipelineConfig {
        sample_rate_hz: sr,
        ..DrumGroovePipelineConfig::default()
    };
    let extracted = extract_drum_midi_and_groove(&events, &tempo_map, &cfg).expect("extract");
    assert_eq!(extracted.midi_track.notes.len(), 4);

    let (track_id, clip_id) = build_midi_clip_from_extracted_drum_track(
        &mut project,
        "鼓组触发导出轨",
        &extracted.midi_track,
    )
    .expect("build midi clip");
    let track = project.tracks.get(&track_id).expect("track exists");
    let clip = track.clips.get(&clip_id).expect("clip exists");
    assert_eq!(clip.notes.len(), 4);

    let groove_id =
        register_extracted_drum_groove_in_project(&mut project, &extracted.groove_template)
            .expect("register groove");
    let pool = load_project_groove_pool(&project).expect("load groove pool");
    assert!(pool.templates.contains_key(&groove_id));

    let raw_json = serde_json::to_string(&project).expect("serialize project");
    let restored: Project = serde_json::from_str(&raw_json).expect("deserialize project");
    let reloaded = load_drum_trigger_state(&restored).expect("load reloaded");
    assert_eq!(compute_state_fingerprint_fnv1a64(&reloaded), fp);
}
