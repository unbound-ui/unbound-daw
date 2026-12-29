use std::collections::BTreeMap;

use unbound_daw_core::freeze::{FreezeAssetMeta, TrackFreezeState};
use unbound_daw_core::id::{AudioAssetId, TrackId};
use unbound_daw_core::midi_fx::{
    ArpMode, ArpeggiatorParams, ChordPreset, ChordTriggerParams, MAX_MIDI_FX_SLOTS,
    MIDI_FX_RACK_EXTENSION_KEY, MidiFxCommand, MidiFxError, MidiFxHistory, MidiFxKind,
    MidiFxParams, MidiFxSlot, MidiFxSlotId, NoteRepeatParams, PitchClass, ScaleQuantizerParams,
    ScaleSnapMode, ScaleType, StrumDirection, SyncRate, VelocityCurveMode, VelocityCurveParams,
    apply_midi_fx_command, load_project_midi_fx, redo_midi_fx_record, store_project_midi_fx,
    track_midi_fx_rack, undo_midi_fx_record, validate_project_midi_fx,
};
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, PortDirection, PortKind, PortName,
    PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn registry() -> StaticNodeRegistry {
    let mut reg = StaticNodeRegistry::new();
    reg.register(NodeSpec {
        kind: NodeKindId::new("audio.pass").unwrap(),
        ports: vec![PortSpec {
            name: PortName::new("out").unwrap(),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });
    reg
}

fn non_empty(text: &str) -> NonEmptyString {
    NonEmptyString::new(text.to_string()).unwrap()
}

fn build_fixture_project() -> (Project, TrackId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(non_empty("MidiFxTest"), timebase);
    let track_id = project.id_allocator.allocate_track().unwrap();
    let node_id = project.id_allocator.allocate_patch_node().unwrap();
    let patch = PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new("audio.pass").unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: non_empty("主合成器"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            color_index: 0,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch,
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        },
    );
    (project, track_id)
}

#[test]
fn midi_fx_validation_rejects_nan_inf_out_of_range_and_bad_chord_tables_atomically() {
    let (mut project, track_id) = build_fixture_project();
    let snapshot = project.clone();

    let invalid_params = vec![
        MidiFxParams::Arpeggiator(ArpeggiatorParams {
            gate: f64::NAN,
            ..ArpeggiatorParams::default()
        }),
        MidiFxParams::Arpeggiator(ArpeggiatorParams {
            swing: f64::INFINITY,
            ..ArpeggiatorParams::default()
        }),
        MidiFxParams::Arpeggiator(ArpeggiatorParams {
            octaves: 0,
            ..ArpeggiatorParams::default()
        }),
        MidiFxParams::Arpeggiator(ArpeggiatorParams {
            octaves: 5,
            ..ArpeggiatorParams::default()
        }),
        MidiFxParams::ChordTrigger(ChordTriggerParams {
            preset: ChordPreset::Custom,
            custom_offsets: vec![],
            ..ChordTriggerParams::default()
        }),
        MidiFxParams::ChordTrigger(ChordTriggerParams {
            preset: ChordPreset::Custom,
            custom_offsets: vec![0, 4, 4],
            ..ChordTriggerParams::default()
        }),
        MidiFxParams::ChordTrigger(ChordTriggerParams {
            preset: ChordPreset::Custom,
            custom_offsets: vec![0, 40],
            ..ChordTriggerParams::default()
        }),
        MidiFxParams::ChordTrigger(ChordTriggerParams {
            inversion: 4,
            ..ChordTriggerParams::default()
        }),
        MidiFxParams::ChordTrigger(ChordTriggerParams {
            velocity_decay: 0.9,
            ..ChordTriggerParams::default()
        }),
        MidiFxParams::NoteRepeat(NoteRepeatParams {
            velocity_slope: -1.5,
            ..NoteRepeatParams::default()
        }),
        MidiFxParams::NoteRepeat(NoteRepeatParams {
            max_repeats: 65,
            ..NoteRepeatParams::default()
        }),
        MidiFxParams::VelocityCurve(VelocityCurveParams {
            in_min: 100,
            in_max: 50,
            ..VelocityCurveParams::default()
        }),
        MidiFxParams::VelocityCurve(VelocityCurveParams {
            fixed_velocity: 0,
            ..VelocityCurveParams::default()
        }),
        MidiFxParams::VelocityCurve(VelocityCurveParams {
            randomize_amount: f64::NEG_INFINITY,
            ..VelocityCurveParams::default()
        }),
    ];

    for (idx, params) in invalid_params.into_iter().enumerate() {
        let cmd = MidiFxCommand::AddSlot {
            track_id,
            slot: MidiFxSlot::new(MidiFxSlotId::new(idx as u64 + 1), params),
            index: None,
        };
        assert!(apply_midi_fx_command(&mut project, &cmd).is_err());
        assert_eq!(project, snapshot);
    }
}

#[test]
fn midi_fx_slot_capacity_duplicate_id_and_index_bounds() {
    let (mut project, track_id) = build_fixture_project();
    for idx in 0..MAX_MIDI_FX_SLOTS {
        let slot = MidiFxSlot::new(
            MidiFxSlotId::new(idx as u64 + 1),
            MidiFxParams::default_for(MidiFxKind::ALL[idx % MidiFxKind::ALL.len()]),
        );
        apply_midi_fx_command(
            &mut project,
            &MidiFxCommand::AddSlot {
                track_id,
                slot,
                index: None,
            },
        )
        .unwrap();
    }

    let overflow = MidiFxCommand::AddSlot {
        track_id,
        slot: MidiFxSlot::new(
            MidiFxSlotId::new(99),
            MidiFxParams::default_for(MidiFxKind::VelocityCurve),
        ),
        index: None,
    };
    assert!(matches!(
        apply_midi_fx_command(&mut project, &overflow),
        Err(MidiFxError::RackCapacityExceeded { .. })
    ));

    apply_midi_fx_command(
        &mut project,
        &MidiFxCommand::RemoveSlot {
            track_id,
            slot_id: MidiFxSlotId::new(8),
        },
    )
    .unwrap();

    let dup = MidiFxCommand::AddSlot {
        track_id,
        slot: MidiFxSlot::new(
            MidiFxSlotId::new(1),
            MidiFxParams::default_for(MidiFxKind::ScaleQuantizer),
        ),
        index: None,
    };
    assert!(matches!(
        apply_midi_fx_command(&mut project, &dup),
        Err(MidiFxError::DuplicateSlotId { .. })
    ));

    let bad_reorder = MidiFxCommand::ReorderSlot {
        track_id,
        slot_id: MidiFxSlotId::new(1),
        new_index: 99,
    };
    assert!(matches!(
        apply_midi_fx_command(&mut project, &bad_reorder),
        Err(MidiFxError::IndexOutOfBounds { .. })
    ));
}

#[test]
fn midi_fx_commands_undo_redo_and_json_roundtrip() {
    let reg = registry();
    let (mut project, track_id) = build_fixture_project();
    let mut history = MidiFxHistory::new();
    let mut snapshots = vec![project.clone()];

    let s1 = MidiFxSlotId::new(101);
    let s2 = MidiFxSlotId::new(102);
    let s3 = MidiFxSlotId::new(103);

    let commands = vec![
        MidiFxCommand::AddSlot {
            track_id,
            slot: MidiFxSlot::new(
                s1,
                MidiFxParams::Arpeggiator(ArpeggiatorParams {
                    mode: ArpMode::UpDown,
                    octaves: 2,
                    rate: SyncRate::Sixteenth,
                    gate: 0.7,
                    hold: true,
                    swing: 0.15,
                }),
            ),
            index: None,
        },
        MidiFxCommand::AddSlot {
            track_id,
            slot: MidiFxSlot::new(
                s2,
                MidiFxParams::ChordTrigger(ChordTriggerParams {
                    preset: ChordPreset::MajorSeventh,
                    custom_offsets: vec![0, 4, 7, 11],
                    inversion: 1,
                    strum_frames: 240,
                    strum_direction: StrumDirection::Alternate,
                    velocity_decay: 0.15,
                }),
            ),
            index: None,
        },
        MidiFxCommand::AddSlot {
            track_id,
            slot: MidiFxSlot::new(
                s3,
                MidiFxParams::ScaleQuantizer(ScaleQuantizerParams {
                    root: PitchClass::D,
                    scale: ScaleType::Dorian,
                    snap_mode: ScaleSnapMode::Nearest,
                }),
            ),
            index: None,
        },
        MidiFxCommand::ReorderSlot {
            track_id,
            slot_id: s3,
            new_index: 0,
        },
        MidiFxCommand::SetSlotBypass {
            track_id,
            slot_id: s2,
            bypass: true,
        },
        MidiFxCommand::UpdateParams {
            track_id,
            slot_id: s1,
            params: MidiFxParams::VelocityCurve(VelocityCurveParams {
                mode: VelocityCurveMode::SCurve,
                curve_amount: 0.35,
                fixed_velocity: 96,
                in_min: 10,
                in_max: 120,
                out_min: 20,
                out_max: 115,
                randomize_amount: 0.1,
            }),
        },
        MidiFxCommand::SetRackBypass {
            track_id,
            bypass: true,
        },
    ];

    for cmd in &commands {
        history.apply(&mut project, cmd).unwrap();
        snapshots.push(project.clone());
    }

    let rack = track_midi_fx_rack(&project, track_id).unwrap();
    assert!(rack.bypass);
    assert_eq!(rack.slots.len(), 3);
    assert_eq!(rack.slots[0].id, s3);
    assert!(rack.slots[2].bypass);

    let encoded = encode_json(&project).unwrap();
    let decoded = decode_json(&encoded, &reg).unwrap();
    assert_eq!(decoded.project, project);
    let loaded_state = load_project_midi_fx(&decoded.project).unwrap();
    validate_project_midi_fx(&decoded.project, &loaded_state).unwrap();

    for step in (0..commands.len()).rev() {
        history.undo(&mut project).unwrap().unwrap();
        assert_eq!(project, snapshots[step]);
    }
    assert!(!history.can_undo());
    assert_eq!(history.redo_len(), commands.len());

    for expected in snapshots.iter().skip(1) {
        history.redo(&mut project).unwrap().unwrap();
        assert_eq!(project, *expected);
    }
    assert!(!history.can_redo());

    store_project_midi_fx(&mut project, &Default::default()).unwrap();
    assert!(
        !project
            .extra_fields
            .contains_key(MIDI_FX_RACK_EXTENSION_KEY)
    );
}

#[test]
fn frozen_track_rejects_midi_fx_writes_and_undo_redo() {
    let (mut project, track_id) = build_fixture_project();
    let record = apply_midi_fx_command(
        &mut project,
        &MidiFxCommand::AddSlot {
            track_id,
            slot: MidiFxSlot::new(
                MidiFxSlotId::new(1),
                MidiFxParams::default_for(MidiFxKind::Arpeggiator),
            ),
            index: None,
        },
    )
    .unwrap();

    project.tracks.get_mut(&track_id).unwrap().freeze_state =
        TrackFreezeState::Frozen(FreezeAssetMeta {
            asset_id: AudioAssetId::new(77),
            sha256_hex: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                .to_string(),
            sample_rate: 48_000,
            channels: 2,
            frame_count: 96_000,
            tail_frames: 0,
            source_revision: project.revision.get(),
        });

    let frozen_snapshot = project.clone();
    assert_eq!(
        apply_midi_fx_command(
            &mut project,
            &MidiFxCommand::SetRackBypass {
                track_id,
                bypass: true,
            },
        )
        .unwrap_err(),
        MidiFxError::TrackFrozenWriteProtected { track_id }
    );
    assert_eq!(
        undo_midi_fx_record(&mut project, &record).unwrap_err(),
        MidiFxError::TrackFrozenWriteProtected { track_id }
    );
    assert_eq!(
        redo_midi_fx_record(&mut project, &record).unwrap_err(),
        MidiFxError::TrackFrozenWriteProtected { track_id }
    );
    assert_eq!(project, frozen_snapshot);
}
