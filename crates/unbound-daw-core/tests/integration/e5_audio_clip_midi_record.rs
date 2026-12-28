use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::bus::{Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, ClipId, NoteId, TrackId, TransactionId};
use unbound_daw_core::midi_record::{
    CountInBars, MidiInputDeviceSelection, MidiQuantizeGrid, MidiRecordMode, RecordedMidiNote,
    TrackRecordArm, quantize_recorded_notes,
};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, ModelError, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, StaticNodeRegistry,
};
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::smf::{
    SmfExportOptions, SmfFormat, SmfImportOptions, export_smf_bytes, import_smf_bytes,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TickRange, TimeSignature, Timebase,
};

fn test_registry() -> StaticNodeRegistry {
    let mut reg = StaticNodeRegistry::new();
    reg.register(NodeSpec {
        kind: NodeKindId::new("synth.poly").unwrap(),
        ports: Vec::new(),
        params: BTreeMap::new(),
    });
    reg
}

fn base_project() -> (Project, TrackId) {
    let mut project = Project::new(
        NonEmptyString::new("E5 Core Test").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let track_id = project.id_allocator.allocate_track().unwrap();
    let node_id = project.id_allocator.allocate_patch_node().unwrap();
    let track = Track {
        freeze_state: Default::default(),
        id: track_id,
        name: NonEmptyString::new("Track 1").unwrap(),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        color_index: 0,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch: PatchGraph::new(PatchNode {
            id: node_id,
            kind: NodeKindId::new("synth.poly").unwrap(),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        }),
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(track_id, track);
    (project, track_id)
}

fn make_tx(id: u64, label: &str, commands: Vec<Command>) -> Transaction {
    Transaction {
        id: TransactionId::new(id),
        actor: Actor::Agent,
        label: NonEmptyString::new(label).unwrap(),
        commands,
    }
}

#[test]
fn audio_clip_validation_persistence_and_transaction_undo_redo() {
    let reg = test_registry();
    let (project, track_id) = base_project();
    let mut bus = TransactionBus::new(project, HistoryConfig::new(32).unwrap(), &reg).unwrap();

    let mut asset_extra = BTreeMap::new();
    asset_extra.insert(
        "custom_asset_tag".to_owned(),
        serde_json::Value::String("studio_take".to_owned()),
    );
    let asset = AudioAssetRef {
        id: AudioAssetId::new(100),
        name: NonEmptyString::new("Guitar Stem").unwrap(),
        relative_path: "audio/guitar.wav".to_owned(),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: 96_000,
        content_fnv1a_64: 0xDEAD_BEEF_CAFE_BABE,
        extra_fields: asset_extra,
    };

    bus.dispatch(
        make_tx(
            1,
            "register asset",
            vec![Command::RegisterAudioAsset {
                asset: asset.clone(),
            }],
        ),
        &reg,
    )
    .unwrap();

    let mut clip_extra = BTreeMap::new();
    clip_extra.insert("take_index".to_owned(), serde_json::json!(2));
    let clip1 = AudioClip {
        id: AudioClipId::new(200),
        asset_id: asset.id,
        name: NonEmptyString::new("Intro").unwrap(),
        start: Tick::new(0),
        duration: TickDuration::new(PPQ * 4).unwrap(),
        source_offset_frames: 128,
        gain_db: GainDb::new(-3.0).unwrap(),
        fade_in_ticks: 240,
        fade_out_ticks: 480,
        fade_curve: AudioFadeCurve::EqualPower,
        muted: false,
        stretch_mode: Default::default(),
        stretch_ratio_milli: Default::default(),
        source_bpm_milli: None,
        extra_fields: clip_extra,
    };

    bus.dispatch(
        make_tx(
            2,
            "add audio clip",
            vec![Command::AddAudioClip {
                track_id,
                clip: clip1.clone(),
            }],
        ),
        &reg,
    )
    .unwrap();

    let json = encode_json(&bus.snapshot()).unwrap();
    let loaded = decode_json(&json, &reg).unwrap();
    assert_eq!(loaded.project.audio_assets.len(), 1);
    assert_eq!(
        loaded.project.audio_assets[&asset.id]
            .extra_fields
            .get("custom_asset_tag"),
        Some(&serde_json::Value::String("studio_take".to_owned()))
    );
    assert_eq!(
        loaded.project.tracks[&track_id].audio_clips[&clip1.id]
            .extra_fields
            .get("take_index"),
        Some(&serde_json::json!(2))
    );
    assert!(!loaded.warnings.is_empty());

    let err_in_use = bus
        .dispatch(
            make_tx(
                3,
                "remove in-use asset",
                vec![Command::RemoveAudioAsset { asset_id: asset.id }],
            ),
            &reg,
        )
        .unwrap_err();
    assert!(matches!(err_in_use, BusError::AudioAssetInUse(id) if id == asset.id));

    let overlapping = AudioClip {
        id: AudioClipId::new(201),
        start: Tick::new(PPQ * 2),
        ..clip1.clone()
    };
    let err_overlap = bus
        .dispatch(
            make_tx(
                4,
                "add overlapping clip",
                vec![Command::AddAudioClip {
                    track_id,
                    clip: overlapping,
                }],
            ),
            &reg,
        )
        .unwrap_err();
    assert!(matches!(
        err_overlap,
        BusError::Model(ModelError::OverlappingAudioClips { .. })
    ));

    let bad_fade = AudioClip {
        id: AudioClipId::new(202),
        start: Tick::new(PPQ * 4),
        fade_in_ticks: PPQ * 3,
        fade_out_ticks: PPQ * 2,
        ..clip1.clone()
    };
    let err_fade = bus
        .dispatch(
            make_tx(
                5,
                "add bad fade clip",
                vec![Command::AddAudioClip {
                    track_id,
                    clip: bad_fade,
                }],
            ),
            &reg,
        )
        .unwrap_err();
    assert!(matches!(
        err_fade,
        BusError::Model(ModelError::InvalidAudioClipFades { .. })
    ));

    let dangling = AudioClip {
        id: AudioClipId::new(203),
        asset_id: AudioAssetId::new(999),
        start: Tick::new(PPQ * 8),
        ..clip1.clone()
    };
    let err_dangling = bus
        .dispatch(
            make_tx(
                6,
                "add dangling clip",
                vec![Command::AddAudioClip {
                    track_id,
                    clip: dangling,
                }],
            ),
            &reg,
        )
        .unwrap_err();
    assert!(matches!(
        err_dangling,
        BusError::Model(ModelError::DanglingAudioAsset { .. })
    ));

    let before_update = bus.snapshot();
    let updated = AudioClip {
        fade_curve: AudioFadeCurve::Exponential,
        muted: true,
        ..clip1.clone()
    };
    bus.dispatch(
        make_tx(
            7,
            "update audio clip",
            vec![Command::UpdateAudioClip {
                track_id,
                clip: updated.clone(),
            }],
        ),
        &reg,
    )
    .unwrap();
    assert!(bus.snapshot().tracks[&track_id].audio_clips[&clip1.id].muted);

    bus.undo().unwrap();
    assert_eq!(
        bus.snapshot().tracks[&track_id].audio_clips,
        before_update.tracks[&track_id].audio_clips
    );
    bus.redo().unwrap();
    assert_eq!(
        bus.snapshot().tracks[&track_id].audio_clips[&clip1.id].fade_curve,
        AudioFadeCurve::Exponential
    );
}

#[test]
fn midi_quantize_overdub_replace_and_undo_redo_symmetry() {
    let reg = test_registry();
    let (mut project, track_id) = base_project();

    let existing_clip_id = project.id_allocator.allocate_clip().unwrap();
    let existing_note_id = project.id_allocator.allocate_note().unwrap();
    let mut existing_notes = BTreeMap::new();
    existing_notes.insert(
        existing_note_id,
        MidiNote {
            id: existing_note_id,
            start_offset: Tick::new(0),
            duration: TickDuration::new(PPQ * 2).unwrap(),
            pitch: MidiPitch::new(60).unwrap(),
            velocity: MidiVelocity::new(90).unwrap(),
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.get_mut(&track_id).unwrap().clips.insert(
        existing_clip_id,
        MidiClip {
            id: existing_clip_id,
            name: NonEmptyString::new("Original").unwrap(),
            start: Tick::new(0),
            duration: TickDuration::new(PPQ * 4).unwrap(),
            notes: existing_notes,
            extra_fields: BTreeMap::new(),
        },
    );

    let take_range = TickRange::new(Tick::new(PPQ), Tick::new(PPQ * 5)).unwrap();
    let raw_notes = vec![
        RecordedMidiNote {
            abs_start_tick: Tick::new(PPQ + 110),
            duration: TickDuration::new(200).unwrap(),
            pitch: MidiPitch::new(64).unwrap(),
            velocity: MidiVelocity::new(110).unwrap(),
        },
        RecordedMidiNote {
            abs_start_tick: Tick::new(PPQ * 2 + 165),
            duration: TickDuration::new(300).unwrap(),
            pitch: MidiPitch::new(67).unwrap(),
            velocity: MidiVelocity::new(105).unwrap(),
        },
    ];

    let q16 = quantize_recorded_notes(&raw_notes, MidiQuantizeGrid::Sixteenth, take_range);
    assert_eq!(q16[0].abs_start_tick.get(), PPQ);
    assert_eq!(q16[1].abs_start_tick.get(), PPQ * 2 + 240);

    let q_trip = quantize_recorded_notes(&raw_notes, MidiQuantizeGrid::TripletEighth, take_range);
    assert_eq!(q_trip[0].abs_start_tick.get(), PPQ);
    assert_eq!(q_trip[1].abs_start_tick.get(), PPQ * 2 + 320);

    let mut bus = TransactionBus::new(project, HistoryConfig::new(32).unwrap(), &reg).unwrap();
    let arm = TrackRecordArm {
        armed: true,
        monitor_input: true,
        input_channel: Some(0),
        input_device: MidiInputDeviceSelection::VirtualLoopback,
    };
    bus.dispatch(
        make_tx(
            10,
            "arm track",
            vec![Command::SetTrackRecordArm {
                track_id,
                record_arm: arm.clone(),
            }],
        ),
        &reg,
    )
    .unwrap();
    assert_eq!(bus.snapshot().tracks[&track_id].record_arm, arm);
    assert_eq!(CountInBars::new(1).unwrap().get(), 1);
    assert!(CountInBars::new(5).is_err());

    let before_overdub = bus.snapshot();
    bus.dispatch(
        make_tx(
            11,
            "overdub take",
            vec![Command::CommitRecordedMidiTake {
                track_id,
                mode: MidiRecordMode::Overdub,
                quantize: MidiQuantizeGrid::Sixteenth,
                take_range,
                notes: raw_notes.clone(),
                new_clip_id: ClipId::new(500),
                clip_name: NonEmptyString::new("Take 1").unwrap(),
                allocated_note_ids: vec![NoteId::new(501), NoteId::new(502)],
            }],
        ),
        &reg,
    )
    .unwrap();
    let overdub_snap = bus.snapshot();
    let overdub_track = &overdub_snap.tracks[&track_id];
    assert_eq!(overdub_track.clips.len(), 1);
    let merged_clip = overdub_track.clips.values().next().unwrap();
    assert_eq!(merged_clip.start.get(), 0);
    assert_eq!(merged_clip.duration.get(), PPQ * 5);
    assert_eq!(merged_clip.notes.len(), 3);

    bus.undo().unwrap();
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips,
        before_overdub.tracks[&track_id].clips
    );

    let replace_range = TickRange::new(Tick::new(PPQ), Tick::new(PPQ * 3)).unwrap();
    bus.dispatch(
        make_tx(
            12,
            "replace take",
            vec![Command::CommitRecordedMidiTake {
                track_id,
                mode: MidiRecordMode::Replace,
                quantize: MidiQuantizeGrid::Quarter,
                take_range: replace_range,
                notes: vec![RecordedMidiNote {
                    abs_start_tick: Tick::new(PPQ + 10),
                    duration: TickDuration::new(PPQ).unwrap(),
                    pitch: MidiPitch::new(72).unwrap(),
                    velocity: MidiVelocity::new(120).unwrap(),
                }],
                new_clip_id: ClipId::new(600),
                clip_name: NonEmptyString::new("Replace Take").unwrap(),
                allocated_note_ids: vec![NoteId::new(601)],
            }],
        ),
        &reg,
    )
    .unwrap();
    let after_replace = bus.snapshot();
    let replaced_track = &after_replace.tracks[&track_id];
    assert_eq!(replaced_track.clips.len(), 2);
    let trimmed_old = &replaced_track.clips[&existing_clip_id];
    assert_eq!(trimmed_old.duration.get(), PPQ);
    assert_eq!(trimmed_old.notes[&existing_note_id].duration.get(), PPQ);

    bus.undo().unwrap();
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips,
        before_overdub.tracks[&track_id].clips
    );
    bus.redo().unwrap();
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips,
        after_replace.tracks[&track_id].clips
    );

    let smf_bytes = export_smf_bytes(
        &bus.snapshot(),
        &SmfExportOptions {
            format: SmfFormat::Format1,
            ..SmfExportOptions::default()
        },
    )
    .unwrap();
    let imported = import_smf_bytes(&smf_bytes, &SmfImportOptions::default(), &reg).unwrap();
    assert_eq!(imported.report.imported_note_count, 2);
}
