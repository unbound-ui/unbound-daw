use std::collections::BTreeMap;

use unbound_daw_core::{
    Actor, BeatUnit, BpmMilli, BusError, ClipId, Command, EntityChange, FiniteF64, GainDb,
    HistoryConfig, MidiNote, MidiPitch, MidiVelocity, ModelError, NodeKindId, NodeSpec,
    NonEmptyString, NoteId, Pan, ParamKey, ParamSpec, ParamValue, PatchGraph, PatchNode,
    PatchNodeId, PortDirection, PortKind, PortName, PortSpec, PreviewSlot, Project,
    ProjectRevision, StaticNodeRegistry, Tick, TickDuration, TimeSignature, Timebase, TrackId,
    Transaction, TransactionBus, TransactionId,
};

fn build_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("cutoff").expect("key"),
        ParamSpec::Float {
            min: FiniteF64::new(20.0).expect("min"),
            max: FiniteF64::new(20_000.0).expect("max"),
            required: true,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("synth.basic").expect("kind"),
        ports: vec![PortSpec {
            name: PortName::new("out").expect("port"),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params,
    });
    registry
}

fn build_patch(node_id: PatchNodeId, cutoff: f64) -> PatchGraph {
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("cutoff").expect("key"),
        ParamValue::Float(FiniteF64::new(cutoff).expect("cutoff")),
    );
    PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new("synth.basic").expect("kind"),
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    })
}

fn new_bus(registry: &StaticNodeRegistry, history_depth: usize) -> TransactionBus {
    let tb = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("sig"),
    );
    let project = Project::new(NonEmptyString::new("Song").expect("name"), tb);
    TransactionBus::new(
        project,
        HistoryConfig::new(history_depth).expect("history"),
        registry,
    )
    .expect("bus")
}

#[test]
fn bus_rejects_empty_transaction_and_unknown_fields_in_json() {
    let registry = build_registry();
    let mut bus = new_bus(&registry, 16);

    let empty_tx = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Agent,
        label: NonEmptyString::new("Empty").expect("label"),
        commands: Vec::new(),
    };
    assert_eq!(
        bus.dispatch(empty_tx, &registry),
        Err(BusError::EmptyTransaction)
    );
    assert_eq!(bus.revision(), ProjectRevision::INITIAL);

    let unknown_tx_json = r#"{"id":1,"actor":"agent","label":"Bad","commands":[],"extra":true}"#;
    assert!(serde_json::from_str::<Transaction>(unknown_tx_json).is_err());

    let unknown_cmd_json = r#"{"type":"rename_project","name":"Ok","unexpected_field":123}"#;
    assert!(serde_json::from_str::<Command>(unknown_cmd_json).is_err());
}

#[test]
fn bus_rolls_back_atomically_on_mid_transaction_failure() {
    let registry = build_registry();
    let mut bus = new_bus(&registry, 16);
    let initial_snapshot = bus.snapshot();
    let initial_next_id = initial_snapshot.id_allocator.peek_next();

    let failing_tx = Transaction {
        id: TransactionId::new(10),
        actor: Actor::Agent,
        label: NonEmptyString::new("Add track and invalid note").expect("label"),
        commands: vec![
            Command::AddTrack {
                track_id: TrackId::new(1),
                name: NonEmptyString::new("Bass").expect("name"),
                gain_db: GainDb::new(0.0).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                patch: build_patch(PatchNodeId::new(2), 800.0),
            },
            Command::AddMidiClip {
                track_id: TrackId::new(1),
                clip_id: ClipId::new(3),
                name: NonEmptyString::new("Intro").expect("name"),
                start: Tick::new(0),
                duration: TickDuration::new(960).expect("dur"),
            },
            Command::AddMidiNote {
                track_id: TrackId::new(1),
                clip_id: ClipId::new(3),
                note: MidiNote {
                    id: NoteId::new(4),
                    start_offset: Tick::new(500),
                    duration: TickDuration::new(600).expect("dur"),
                    pitch: MidiPitch::new(48).expect("pitch"),
                    velocity: MidiVelocity::new(100).expect("vel"),
                    extra_fields: BTreeMap::new(),
                },
            },
        ],
    };

    let err = bus
        .dispatch(failing_tx, &registry)
        .expect_err("must fail on out-of-bounds note");
    assert_eq!(
        err,
        BusError::Model(ModelError::NoteOutOfClipBounds {
            clip_id: ClipId::new(3),
            note_id: NoteId::new(4),
        })
    );
    assert_eq!(bus.revision(), ProjectRevision::INITIAL);
    assert_eq!(bus.snapshot(), initial_snapshot);
    assert_eq!(bus.snapshot().id_allocator.peek_next(), initial_next_id);
    assert!(!bus.can_undo());
}

#[test]
fn bus_undo_redo_symmetry_revision_monotonicity_and_history_pruning() {
    let registry = build_registry();
    let mut bus = new_bus(&registry, 2);

    let outcome1 = bus
        .dispatch(
            Transaction {
                id: TransactionId::new(1),
                actor: Actor::Human,
                label: NonEmptyString::new("Add track").expect("label"),
                commands: vec![Command::AddTrack {
                    track_id: TrackId::new(2),
                    name: NonEmptyString::new("Lead").expect("name"),
                    gain_db: GainDb::new(-2.0).expect("gain"),
                    pan: Pan::new(0.0).expect("pan"),
                    patch: build_patch(PatchNodeId::new(3), 1500.0),
                }],
            },
            &registry,
        )
        .expect("tx1");
    assert_eq!(outcome1.revision, ProjectRevision::new(1));
    assert_eq!(
        outcome1.diff.changes,
        vec![EntityChange::TrackAdded {
            track_id: TrackId::new(2),
        }]
    );

    let outcome2 = bus
        .dispatch(
            Transaction {
                id: TransactionId::new(4),
                actor: Actor::Agent,
                label: NonEmptyString::new("Rename project").expect("label"),
                commands: vec![Command::RenameProject {
                    name: NonEmptyString::new("Song v2").expect("name"),
                }],
            },
            &registry,
        )
        .expect("tx2");
    assert_eq!(outcome2.revision, ProjectRevision::new(2));
    assert_eq!(
        outcome2.diff.changes,
        vec![EntityChange::ProjectMetadataUpdated]
    );

    let outcome3 = bus
        .dispatch(
            Transaction {
                id: TransactionId::new(5),
                actor: Actor::Human,
                label: NonEmptyString::new("Adjust cutoff").expect("label"),
                commands: vec![Command::SetPatchNodeParam {
                    track_id: TrackId::new(2),
                    node_id: PatchNodeId::new(3),
                    key: ParamKey::new("cutoff").expect("key"),
                    value: ParamValue::Float(FiniteF64::new(3200.0).expect("v")),
                }],
            },
            &registry,
        )
        .expect("tx3");
    assert_eq!(outcome3.revision, ProjectRevision::new(3));
    assert_eq!(bus.undo_depth(), 2);

    let state_after_tx3 = bus.snapshot();
    let undo_out = bus.undo().expect("undo");
    assert_eq!(undo_out.revision, ProjectRevision::new(4));
    assert!(bus.can_redo());

    let redo_out = bus.redo().expect("redo");
    assert_eq!(redo_out.revision, ProjectRevision::new(5));
    assert_eq!(bus.snapshot().tracks, state_after_tx3.tracks);
    assert_eq!(bus.snapshot().name, state_after_tx3.name);

    let _ = bus.undo().expect("undo again");
    assert!(bus.can_redo());
    let _ = bus
        .dispatch(
            Transaction {
                id: TransactionId::new(6),
                actor: Actor::Human,
                label: NonEmptyString::new("Branch new history").expect("label"),
                commands: vec![Command::RenameProject {
                    name: NonEmptyString::new("Song v3").expect("name"),
                }],
            },
            &registry,
        )
        .expect("branch");
    assert!(!bus.can_redo());
}

#[test]
fn preview_session_supports_ab_switch_discard_and_optimistic_lock_conflict() {
    let registry = build_registry();
    let mut bus = new_bus(&registry, 8);
    let _ = bus
        .dispatch(
            Transaction {
                id: TransactionId::new(1),
                actor: Actor::Human,
                label: NonEmptyString::new("Init track").expect("label"),
                commands: vec![Command::AddTrack {
                    track_id: TrackId::new(2),
                    name: NonEmptyString::new("Pad").expect("name"),
                    gain_db: GainDb::new(0.0).expect("gain"),
                    pan: Pan::new(0.0).expect("pan"),
                    patch: build_patch(PatchNodeId::new(3), 900.0),
                }],
            },
            &registry,
        )
        .expect("init");

    let mut session = bus
        .begin_preview(
            Transaction {
                id: TransactionId::new(4),
                actor: Actor::Agent,
                label: NonEmptyString::new("Brighten pad").expect("label"),
                commands: vec![Command::SetPatchNodeParam {
                    track_id: TrackId::new(2),
                    node_id: PatchNodeId::new(3),
                    key: ParamKey::new("cutoff").expect("key"),
                    value: ParamValue::Float(FiniteF64::new(4500.0).expect("v")),
                }],
            },
            &registry,
        )
        .expect("begin preview");

    assert_eq!(session.active_slot(), PreviewSlot::CandidateB);
    assert_eq!(
        session.diff().changes,
        vec![EntityChange::PatchUpdated {
            track_id: TrackId::new(2),
        }]
    );

    session.select_slot(PreviewSlot::BaselineA);
    assert_eq!(session.active_snapshot().tracks, bus.snapshot().tracks);
    session.select_slot(PreviewSlot::CandidateB);
    assert_ne!(session.active_snapshot().tracks, bus.snapshot().tracks);

    let rev_before_discard = bus.revision();
    let depth_before_discard = bus.undo_depth();
    bus.discard_preview(session);
    assert_eq!(bus.revision(), rev_before_discard);
    assert_eq!(bus.undo_depth(), depth_before_discard);

    let stale_session = bus
        .begin_preview(
            Transaction {
                id: TransactionId::new(5),
                actor: Actor::Agent,
                label: NonEmptyString::new("Candidate A").expect("label"),
                commands: vec![Command::RenameProject {
                    name: NonEmptyString::new("Preview Name").expect("name"),
                }],
            },
            &registry,
        )
        .expect("stale preview");

    let _ = bus
        .dispatch(
            Transaction {
                id: TransactionId::new(6),
                actor: Actor::Human,
                label: NonEmptyString::new("Concurrent human edit").expect("label"),
                commands: vec![Command::RenameProject {
                    name: NonEmptyString::new("Human Name").expect("name"),
                }],
            },
            &registry,
        )
        .expect("human edit");

    let conflict = bus
        .commit_preview(stale_session, &registry)
        .expect_err("must detect base revision conflict");
    assert_eq!(
        conflict,
        BusError::BaseRevisionConflict {
            expected: ProjectRevision::new(1),
            actual: ProjectRevision::new(2),
        }
    );

    let fresh_session = bus
        .begin_preview(
            Transaction {
                id: TransactionId::new(7),
                actor: Actor::Agent,
                label: NonEmptyString::new("Fresh preview").expect("label"),
                commands: vec![Command::RenameProject {
                    name: NonEmptyString::new("Accepted Preview").expect("name"),
                }],
            },
            &registry,
        )
        .expect("fresh preview");
    let committed = bus
        .commit_preview(fresh_session, &registry)
        .expect("commit fresh preview");
    assert_eq!(committed.revision, ProjectRevision::new(3));
    assert_eq!(bus.snapshot().name.as_str(), "Accepted Preview");
}
