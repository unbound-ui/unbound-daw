use std::collections::BTreeMap;

use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::diff::{EntityChange, compute_detailed_project_diff};
use unbound_daw_core::id::{BusId, IdAllocator, PatchNodeId, ProjectRevision, SendId, TrackId};
use unbound_daw_core::model::{
    BusKind, BusSend, BusTarget, GainDb, MidiNote, MidiPitch, MidiVelocity, ModelError, Pan,
    Project, SendTap,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamSpec, ParamValue, PatchGraph, PatchNode,
    PortDirection, PortKind, PortName, PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, Tick, TickDuration, TickRange, TimeSignature, Timebase,
};

fn build_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("gain_db").unwrap(),
        ParamSpec::Float {
            min: FiniteF64::new(-96.0).unwrap(),
            max: FiniteF64::new(12.0).unwrap(),
            required: false,
        },
    );
    registry.register(unbound_daw_core::patch::NodeSpec {
        kind: NodeKindId::new("output").unwrap(),
        ports: vec![PortSpec {
            name: PortName::new("audio_in").unwrap(),
            kind: PortKind::Audio,
            direction: PortDirection::Input,
        }],
        params,
    });
    registry
}

fn build_output_patch(node_id: PatchNodeId) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new("output").unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn new_bus() -> (TransactionBus, StaticNodeRegistry) {
    let registry = build_registry();
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("Wave0 Project").unwrap(), timebase);
    let bus = TransactionBus::new(project, HistoryConfig::new(32).unwrap(), &registry).unwrap();
    (bus, registry)
}

#[test]
fn schema_v1_legacy_json_deserializes_and_preserves_unknown_fields() {
    let registry = build_registry();
    let legacy_json = r#"{
        "schema_version": 1,
        "project": {
            "name": "Epoch 1 Legacy",
            "revision": 3,
            "timebase": {
                "bpm_milli": 120000,
                "time_signature": { "numerator": 4, "beat_unit": "quarter" }
            },
            "id_allocator": { "next_id": 10 },
            "tracks": {
                "1": {
                    "id": 1,
                    "name": "Lead",
                    "mute": false,
                    "solo": false,
                    "gain_db": 0.0,
                    "pan": 0.0,
                    "patch": {
                        "output_node": 2,
                        "nodes": {
                            "2": { "id": 2, "kind": "output", "bypass": false, "params": {} }
                        },
                        "edges": {}
                    },
                    "clips": {},
                    "legacy_track_tag": "keep-me"
                }
            },
            "legacy_project_flag": 42
        }
    }"#;

    let outcome = decode_json(legacy_json, &registry).unwrap();
    let project = outcome.project;
    assert!(!project.loop_enabled);
    assert_eq!(project.loop_region, None);
    assert!(project.buses.is_empty());
    assert!(project.master_fx.is_none());
    assert_eq!(
        project.extra_fields.get("legacy_project_flag"),
        Some(&serde_json::json!(42))
    );

    let track = project.tracks.get(&TrackId::new(1)).unwrap();
    assert_eq!(track.color_index, 0);
    assert_eq!(track.output_target, BusTarget::Master);
    assert!(track.sends.is_empty());
    assert_eq!(
        track.extra_fields.get("legacy_track_tag"),
        Some(&serde_json::json!("keep-me"))
    );

    let encoded = encode_json(&project).unwrap();
    let roundtrip = decode_json(&encoded, &registry).unwrap();
    assert_eq!(roundtrip.project, project);
}

#[test]
fn loop_region_track_color_and_clip_split_duplicate_are_atomic_and_undoable() {
    let (mut bus, registry) = new_bus();
    let mut alloc = IdAllocator::new();
    let track_id = alloc.allocate_track().unwrap();
    let node_id = alloc.allocate_patch_node().unwrap();
    let clip_id = alloc.allocate_clip().unwrap();
    let note_before = alloc.allocate_note().unwrap();
    let note_crossing = alloc.allocate_note().unwrap();
    let note_after = alloc.allocate_note().unwrap();

    let tx1 = Transaction {
        id: alloc.allocate_transaction().unwrap(),
        actor: Actor::Human,
        label: NonEmptyString::new("Setup track and clip").unwrap(),
        commands: vec![
            Command::AddTrack {
                track_id,
                name: NonEmptyString::new("Keys").unwrap(),
                gain_db: GainDb::new(0.0).unwrap(),
                pan: Pan::new(0.0).unwrap(),
                patch: build_output_patch(node_id),
            },
            Command::SetTrackColor {
                track_id,
                color_index: 5,
            },
            Command::SetLoopRegion {
                enabled: true,
                range: Some(TickRange::new(Tick::new(960), Tick::new(3840)).unwrap()),
            },
            Command::AddMidiClip {
                track_id,
                clip_id,
                name: NonEmptyString::new("Verse").unwrap(),
                start: Tick::new(0),
                duration: TickDuration::new(3840).unwrap(),
            },
            Command::AddMidiNote {
                track_id,
                clip_id,
                note: MidiNote {
                    id: note_before,
                    start_offset: Tick::new(0),
                    duration: TickDuration::new(960).unwrap(),
                    pitch: MidiPitch::new(60).unwrap(),
                    velocity: MidiVelocity::new(100).unwrap(),
                    extra_fields: BTreeMap::new(),
                },
            },
            Command::AddMidiNote {
                track_id,
                clip_id,
                note: MidiNote {
                    id: note_crossing,
                    start_offset: Tick::new(1440),
                    duration: TickDuration::new(960).unwrap(),
                    pitch: MidiPitch::new(64).unwrap(),
                    velocity: MidiVelocity::new(110).unwrap(),
                    extra_fields: BTreeMap::new(),
                },
            },
            Command::AddMidiNote {
                track_id,
                clip_id,
                note: MidiNote {
                    id: note_after,
                    start_offset: Tick::new(2880),
                    duration: TickDuration::new(480).unwrap(),
                    pitch: MidiPitch::new(67).unwrap(),
                    velocity: MidiVelocity::new(90).unwrap(),
                    extra_fields: BTreeMap::new(),
                },
            },
        ],
    };
    bus.dispatch(tx1, &registry).unwrap();

    let snap = bus.snapshot();
    assert!(snap.loop_enabled);
    assert_eq!(snap.tracks.get(&track_id).unwrap().color_index, 5);

    let invalid_color = Transaction {
        id: alloc.allocate_transaction().unwrap(),
        actor: Actor::Human,
        label: NonEmptyString::new("Invalid color").unwrap(),
        commands: vec![Command::SetTrackColor {
            track_id,
            color_index: 12,
        }],
    };
    assert_eq!(
        bus.dispatch(invalid_color, &registry),
        Err(BusError::Model(ModelError::InvalidTrackColorIndex(12)))
    );

    let right_clip_id = alloc.allocate_clip().unwrap();
    let split_note_right = alloc.allocate_note().unwrap();
    let mut split_note_ids = BTreeMap::new();
    split_note_ids.insert(note_crossing, split_note_right);

    let split_tx = Transaction {
        id: alloc.allocate_transaction().unwrap(),
        actor: Actor::Human,
        label: NonEmptyString::new("Split clip and rename").unwrap(),
        commands: vec![
            Command::RenameMidiClip {
                track_id,
                clip_id,
                name: NonEmptyString::new("Verse A").unwrap(),
            },
            Command::SplitMidiClip {
                track_id,
                clip_id,
                split_tick: Tick::new(1920),
                right_clip_id,
                split_note_ids,
            },
        ],
    };
    bus.dispatch(split_tx, &registry).unwrap();

    let snap = bus.snapshot();
    let track = snap.tracks.get(&track_id).unwrap();
    let left_clip = track.clips.get(&clip_id).unwrap();
    let right_clip = track.clips.get(&right_clip_id).unwrap();
    assert_eq!(left_clip.name.as_str(), "Verse A");
    assert_eq!(left_clip.duration.get(), 1920);
    assert_eq!(left_clip.notes.len(), 2);
    assert_eq!(
        left_clip.notes.get(&note_crossing).unwrap().duration.get(),
        480
    );
    assert_eq!(right_clip.start.get(), 1920);
    assert_eq!(right_clip.duration.get(), 1920);
    assert_eq!(right_clip.notes.len(), 2);
    assert_eq!(
        right_clip
            .notes
            .get(&split_note_right)
            .unwrap()
            .start_offset
            .get(),
        0
    );
    assert_eq!(
        right_clip
            .notes
            .get(&split_note_right)
            .unwrap()
            .duration
            .get(),
        480
    );
    assert_eq!(
        right_clip
            .notes
            .get(&note_after)
            .unwrap()
            .start_offset
            .get(),
        960
    );

    let dup_clip_id = alloc.allocate_clip().unwrap();
    let mut note_id_map = BTreeMap::new();
    note_id_map.insert(split_note_right, alloc.allocate_note().unwrap());
    note_id_map.insert(note_after, alloc.allocate_note().unwrap());

    let dup_tx = Transaction {
        id: alloc.allocate_transaction().unwrap(),
        actor: Actor::Human,
        label: NonEmptyString::new("Duplicate right clip").unwrap(),
        commands: vec![Command::DuplicateMidiClip {
            track_id,
            source_clip_id: right_clip_id,
            new_clip_id: dup_clip_id,
            target_start: Tick::new(3840),
            note_id_map,
        }],
    };
    bus.dispatch(dup_tx, &registry).unwrap();
    assert_eq!(bus.snapshot().tracks.get(&track_id).unwrap().clips.len(), 3);

    bus.undo().unwrap();
    assert_eq!(bus.snapshot().tracks.get(&track_id).unwrap().clips.len(), 2);
    bus.redo().unwrap();
    assert_eq!(bus.snapshot().tracks.get(&track_id).unwrap().clips.len(), 3);
}

#[test]
fn bus_routing_sends_master_fx_and_cycle_or_dangling_rejection() {
    let (mut bus, registry) = new_bus();
    let mut alloc = IdAllocator::new();
    let track_id = alloc.allocate_track().unwrap();
    let track_node = alloc.allocate_patch_node().unwrap();
    let bus_a = alloc.allocate_bus().unwrap();
    let bus_a_node = alloc.allocate_patch_node().unwrap();
    let bus_b = alloc.allocate_bus().unwrap();
    let bus_b_node = alloc.allocate_patch_node().unwrap();
    let send_id = alloc.allocate_send().unwrap();
    let master_node = alloc.allocate_patch_node().unwrap();

    let setup_tx = Transaction {
        id: alloc.allocate_transaction().unwrap(),
        actor: Actor::Agent,
        label: NonEmptyString::new("Setup mixer routing").unwrap(),
        commands: vec![
            Command::AddBus {
                bus_id: bus_a,
                name: NonEmptyString::new("Drum Group").unwrap(),
                kind: BusKind::Group,
                gain_db: GainDb::new(-1.5).unwrap(),
                pan: Pan::new(0.0).unwrap(),
                output_target: BusTarget::Master,
                fx_chain: build_output_patch(bus_a_node),
            },
            Command::AddBus {
                bus_id: bus_b,
                name: NonEmptyString::new("Plate Return").unwrap(),
                kind: BusKind::Return,
                gain_db: GainDb::new(-6.0).unwrap(),
                pan: Pan::new(0.0).unwrap(),
                output_target: BusTarget::Bus(bus_a),
                fx_chain: build_output_patch(bus_b_node),
            },
            Command::AddTrack {
                track_id,
                name: NonEmptyString::new("Kick").unwrap(),
                gain_db: GainDb::new(0.0).unwrap(),
                pan: Pan::new(0.0).unwrap(),
                patch: build_output_patch(track_node),
            },
            Command::SetTrackOutput {
                track_id,
                output_target: BusTarget::Bus(bus_a),
            },
            Command::UpsertTrackSend {
                track_id,
                send: BusSend {
                    id: send_id,
                    target_bus: bus_b,
                    gain_db: GainDb::new(-12.0).unwrap(),
                    tap: SendTap::PostFader,
                    enabled: true,
                    extra_fields: BTreeMap::new(),
                },
            },
            Command::ReplaceMasterFx {
                master_fx: Some(build_output_patch(master_node)),
            },
            Command::SetMasterFxParam {
                node_id: master_node,
                key: ParamKey::new("gain_db").unwrap(),
                value: ParamValue::Float(FiniteF64::new(-1.0).unwrap()),
            },
            Command::SetBusFxBypass {
                bus_id: bus_a,
                node_id: bus_a_node,
                bypass: true,
            },
        ],
    };
    let outcome = bus.dispatch(setup_tx, &registry).unwrap();
    assert!(
        outcome
            .diff
            .changes
            .contains(&EntityChange::BusAdded { bus_id: bus_a })
    );
    assert!(
        outcome
            .diff
            .changes
            .contains(&EntityChange::MasterFxUpdated)
    );

    let cycle_tx = Transaction {
        id: alloc.allocate_transaction().unwrap(),
        actor: Actor::Agent,
        label: NonEmptyString::new("Create bus cycle").unwrap(),
        commands: vec![Command::SetBusParams {
            bus_id: bus_a,
            name: None,
            mute: None,
            solo: None,
            gain_db: None,
            pan: None,
            output_target: Some(BusTarget::Bus(bus_b)),
        }],
    };
    assert_eq!(
        bus.dispatch(cycle_tx, &registry),
        Err(BusError::Model(ModelError::BusRoutingCycle))
    );

    let remove_in_use_tx = Transaction {
        id: alloc.allocate_transaction().unwrap(),
        actor: Actor::Agent,
        label: NonEmptyString::new("Remove referenced bus").unwrap(),
        commands: vec![Command::RemoveBus { bus_id: bus_b }],
    };
    assert_eq!(
        bus.dispatch(remove_in_use_tx, &registry),
        Err(BusError::BusInUse(bus_b))
    );

    let dangling_tx = Transaction {
        id: alloc.allocate_transaction().unwrap(),
        actor: Actor::Agent,
        label: NonEmptyString::new("Dangling output target").unwrap(),
        commands: vec![Command::SetTrackOutput {
            track_id,
            output_target: BusTarget::Bus(BusId::new(999)),
        }],
    };
    assert_eq!(
        bus.dispatch(dangling_tx, &registry),
        Err(BusError::Model(ModelError::DanglingTrackOutputBus {
            track_id,
            bus_id: BusId::new(999),
        }))
    );

    let cleanup_tx = Transaction {
        id: alloc.allocate_transaction().unwrap(),
        actor: Actor::Agent,
        label: NonEmptyString::new("Disconnect and remove bus_b").unwrap(),
        commands: vec![
            Command::RemoveTrackSend { track_id, send_id },
            Command::RemoveBus { bus_id: bus_b },
        ],
    };
    bus.dispatch(cleanup_tx, &registry).unwrap();
    assert!(!bus.snapshot().buses.contains_key(&bus_b));
}

#[test]
fn detailed_diff_preview_session_metadata_and_rollback_to_revision() {
    let (mut bus, registry) = new_bus();
    let mut alloc = IdAllocator::new();
    let track_id = alloc.allocate_track().unwrap();
    let node_id = alloc.allocate_patch_node().unwrap();

    let rev0_snapshot = bus.snapshot();

    let tx1 = Transaction {
        id: alloc.allocate_transaction().unwrap(),
        actor: Actor::Human,
        label: NonEmptyString::new("Add track").unwrap(),
        commands: vec![Command::AddTrack {
            track_id,
            name: NonEmptyString::new("Synth").unwrap(),
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            patch: build_output_patch(node_id),
        }],
    };
    let out1 = bus.dispatch(tx1, &registry).unwrap();
    let rev1_snapshot = bus.snapshot();
    assert_eq!(out1.revision, ProjectRevision::new(1));

    let preview_tx1_id = alloc.allocate_transaction().unwrap();
    let preview_tx1 = Transaction {
        id: preview_tx1_id,
        actor: Actor::Agent,
        label: NonEmptyString::new("Preview color").unwrap(),
        commands: vec![Command::SetTrackColor {
            track_id,
            color_index: 7,
        }],
    };
    let mut session = bus.begin_preview(preview_tx1, &registry).unwrap();
    assert!(session.id().get() >= 1);
    assert_eq!(session.actor(), Actor::Agent);
    assert_eq!(session.label().as_str(), "Preview color");
    assert_eq!(session.last_transaction_id(), preview_tx1_id);
    assert_eq!(session.step_count(), 1);
    assert_eq!(session.detailed_diff().summary.tracks_updated, 1);
    assert!(
        session
            .detailed_diff()
            .field_changes
            .iter()
            .any(|fc| fc.path == format!("tracks.{}.color_index", track_id.get()))
    );

    let preview_tx2_id = alloc.allocate_transaction().unwrap();
    let preview_tx2 = Transaction {
        id: preview_tx2_id,
        actor: Actor::Agent,
        label: NonEmptyString::new("Preview gain").unwrap(),
        commands: vec![Command::SetTrackParams {
            track_id,
            name: None,
            mute: None,
            solo: None,
            gain_db: Some(GainDb::new(-3.0).unwrap()),
            pan: None,
        }],
    };
    session
        .apply_preview_transaction(preview_tx2, &registry)
        .unwrap();
    assert_eq!(session.step_count(), 2);
    assert_eq!(session.last_transaction_id(), preview_tx2_id);
    assert_eq!(session.label().as_str(), "Preview gain");
    assert_eq!(session.detailed_diff().field_changes.len(), 2);

    let out2 = bus.commit_preview(session, &registry).unwrap();
    assert_eq!(out2.revision, ProjectRevision::new(2));

    let detailed = compute_detailed_project_diff(&rev1_snapshot, &bus.snapshot());
    assert_eq!(detailed.before_revision, ProjectRevision::new(1));
    assert_eq!(detailed.after_revision, ProjectRevision::new(2));
    assert_eq!(detailed.field_changes.len(), 2);

    let entries = bus.history_entries();
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].revision, ProjectRevision::new(0));
    assert_eq!(entries[1].revision, ProjectRevision::new(1));

    assert_eq!(
        bus.rollback_to_revision(
            ProjectRevision::new(99),
            Actor::Human,
            NonEmptyString::new("Missing").unwrap(),
        ),
        Err(BusError::RevisionNotFound(ProjectRevision::new(99)))
    );

    let rb = bus
        .rollback_to_revision(
            ProjectRevision::new(0),
            Actor::Human,
            NonEmptyString::new("Rollback to initial").unwrap(),
        )
        .unwrap();
    assert_eq!(rb.revision, ProjectRevision::new(3));

    let mut expected_rev0 = (*rev0_snapshot).clone();
    expected_rev0.revision = ProjectRevision::new(3);
    assert_eq!(
        serde_json::to_string(&*bus.snapshot()).unwrap(),
        serde_json::to_string(&expected_rev0).unwrap()
    );

    let _ = bus.undo().unwrap();
    assert_eq!(bus.snapshot().tracks.get(&track_id).unwrap().color_index, 7);
    let _ = SendId::new(1);
}
