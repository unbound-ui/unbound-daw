use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::bus::{
    Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus, collect_affected_entities,
};
use unbound_daw_core::id::{
    AudioAssetId, AudioClipId, ClipId, NoteId, PatchNodeId, TrackId, TransactionId,
};
use unbound_daw_core::midi_record::{
    MidiInputDeviceSelection, MidiQuantizeGrid, MidiRecordMode, RecordedMidiNote, TrackRecordArm,
};
use unbound_daw_core::model::{GainDb, MidiPitch, MidiVelocity, Pan, Project};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, Tick, TickDuration, TickRange, TimeSignature, Timebase,
};

use super::{minimal_output_patch, test_registry};

#[test]
fn e5_commands_undo_redo_schema_v1_compat_and_extra_fields() {
    let registry = test_registry();
    let project = Project::new(
        NonEmptyString::new("E5 Wave0 Test").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let mut bus = TransactionBus::new(project, HistoryConfig::new(16).unwrap(), &registry).unwrap();

    let track_id = TrackId::new(10);
    let out_node = PatchNodeId::new(11);
    bus.dispatch(
        Transaction {
            id: TransactionId::new(1),
            actor: Actor::Human,
            label: NonEmptyString::new("add track").unwrap(),
            commands: vec![Command::AddTrack {
                track_id,
                name: NonEmptyString::new("Audio+MIDI Track").unwrap(),
                gain_db: GainDb::new(0.0).unwrap(),
                pan: Pan::new(0.0).unwrap(),
                patch: minimal_output_patch(out_node),
            }],
        },
        &registry,
    )
    .unwrap();

    let legacy_json = encode_json(&bus.snapshot()).unwrap();
    let mut legacy_val: serde_json::Value = serde_json::from_str(&legacy_json).unwrap();
    legacy_val["project"]
        .as_object_mut()
        .unwrap()
        .remove("audio_assets");
    legacy_val["project"]["tracks"]["10"]
        .as_object_mut()
        .unwrap()
        .remove("record_arm");
    legacy_val["project"]["tracks"]["10"]
        .as_object_mut()
        .unwrap()
        .remove("audio_clips");
    let legacy_decoded =
        decode_json(&serde_json::to_string(&legacy_val).unwrap(), &registry).unwrap();
    assert!(legacy_decoded.project.audio_assets.is_empty());
    assert!(!legacy_decoded.project.tracks[&track_id].record_arm.armed);
    assert!(
        legacy_decoded.project.tracks[&track_id]
            .audio_clips
            .is_empty()
    );

    let arm = TrackRecordArm {
        armed: true,
        monitor_input: true,
        input_channel: Some(2),
        input_device: MidiInputDeviceSelection::VirtualLoopback,
    };
    let arm_cmd = Command::SetTrackRecordArm {
        track_id,
        record_arm: arm.clone(),
    };
    assert!(!collect_affected_entities(std::slice::from_ref(&arm_cmd)).is_empty());
    bus.dispatch(
        Transaction {
            id: TransactionId::new(2),
            actor: Actor::Human,
            label: NonEmptyString::new("arm track").unwrap(),
            commands: vec![arm_cmd],
        },
        &registry,
    )
    .unwrap();
    assert_eq!(bus.snapshot().tracks[&track_id].record_arm, arm);
    bus.undo().unwrap();
    assert!(!bus.snapshot().tracks[&track_id].record_arm.armed);
    bus.redo().unwrap();
    assert!(bus.snapshot().tracks[&track_id].record_arm.armed);

    let take_cmd = Command::CommitRecordedMidiTake {
        track_id,
        mode: MidiRecordMode::Overdub,
        quantize: MidiQuantizeGrid::Sixteenth,
        take_range: TickRange::new(Tick::new(0), Tick::new(1_920)).unwrap(),
        notes: vec![RecordedMidiNote {
            abs_start_tick: Tick::new(235),
            duration: TickDuration::new(480).unwrap(),
            pitch: MidiPitch::new(64).unwrap(),
            velocity: MidiVelocity::new(110).unwrap(),
        }],
        new_clip_id: ClipId::new(20),
        clip_name: NonEmptyString::new("Take 1").unwrap(),
        allocated_note_ids: vec![NoteId::new(21)],
    };
    assert_eq!(
        collect_affected_entities(std::slice::from_ref(&take_cmd)).len(),
        2
    );
    bus.dispatch(
        Transaction {
            id: TransactionId::new(3),
            actor: Actor::Human,
            label: NonEmptyString::new("commit take 1").unwrap(),
            commands: vec![take_cmd],
        },
        &registry,
    )
    .unwrap();
    let clip = &bus.snapshot().tracks[&track_id].clips[&ClipId::new(20)];
    assert_eq!(clip.notes[&NoteId::new(21)].start_offset, Tick::new(240));

    let replace_cmd = Command::CommitRecordedMidiTake {
        track_id,
        mode: MidiRecordMode::Replace,
        quantize: MidiQuantizeGrid::Off,
        take_range: TickRange::new(Tick::new(480), Tick::new(1_920)).unwrap(),
        notes: vec![RecordedMidiNote {
            abs_start_tick: Tick::new(960),
            duration: TickDuration::new(480).unwrap(),
            pitch: MidiPitch::new(67).unwrap(),
            velocity: MidiVelocity::new(100).unwrap(),
        }],
        new_clip_id: ClipId::new(22),
        clip_name: NonEmptyString::new("Take 2").unwrap(),
        allocated_note_ids: vec![NoteId::new(23)],
    };
    bus.dispatch(
        Transaction {
            id: TransactionId::new(4),
            actor: Actor::Human,
            label: NonEmptyString::new("commit replace").unwrap(),
            commands: vec![replace_cmd],
        },
        &registry,
    )
    .unwrap();
    assert_eq!(bus.snapshot().tracks[&track_id].clips.len(), 2);
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips[&ClipId::new(20)].duration,
        TickDuration::new(480).unwrap()
    );
    bus.undo().unwrap();
    assert_eq!(bus.snapshot().tracks[&track_id].clips.len(), 1);
    assert_eq!(
        bus.snapshot().tracks[&track_id].clips[&ClipId::new(20)].duration,
        TickDuration::new(1_920).unwrap()
    );

    let asset_id = AudioAssetId::new(30);
    let mut asset_extra = BTreeMap::new();
    asset_extra.insert("future_tag".to_string(), serde_json::json!("v2"));
    let asset = AudioAssetRef {
        id: asset_id,
        name: NonEmptyString::new("drum_loop.wav").unwrap(),
        relative_path: "audio/drum_loop.wav".to_string(),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: 96_000,
        content_fnv1a_64: 42,
        extra_fields: asset_extra,
    };
    let audio_clip_id = AudioClipId::new(31);
    let mut clip_extra = BTreeMap::new();
    clip_extra.insert("warp_mode".to_string(), serde_json::json!("off"));
    let audio_clip = AudioClip {
        id: audio_clip_id,
        asset_id,
        name: NonEmptyString::new("Drums 1").unwrap(),
        start: Tick::new(0),
        duration: TickDuration::new(3_840).unwrap(),
        source_offset_frames: 0,
        gain_db: GainDb::new(0.0).unwrap(),
        fade_in_ticks: 120,
        fade_out_ticks: 240,
        fade_curve: AudioFadeCurve::Linear,
        muted: false,
        stretch_mode: Default::default(),
        stretch_ratio_milli: Default::default(),
        source_bpm_milli: None,
        extra_fields: clip_extra,
    };
    bus.dispatch(
        Transaction {
            id: TransactionId::new(5),
            actor: Actor::Human,
            label: NonEmptyString::new("register asset and add clip").unwrap(),
            commands: vec![
                Command::RegisterAudioAsset {
                    asset: asset.clone(),
                },
                Command::AddAudioClip {
                    track_id,
                    clip: audio_clip.clone(),
                },
            ],
        },
        &registry,
    )
    .unwrap();

    let encoded = encode_json(&bus.snapshot()).unwrap();
    let decoded = decode_json(&encoded, &registry).unwrap();
    assert_eq!(decoded.warnings.len(), 2);
    assert_eq!(
        decoded.project.audio_assets[&asset_id].extra_fields["future_tag"],
        serde_json::json!("v2")
    );
    assert_eq!(
        decoded.project.tracks[&track_id].audio_clips[&audio_clip_id].extra_fields["warp_mode"],
        serde_json::json!("off")
    );

    let err = bus
        .dispatch(
            Transaction {
                id: TransactionId::new(6),
                actor: Actor::Human,
                label: NonEmptyString::new("remove in-use asset").unwrap(),
                commands: vec![Command::RemoveAudioAsset { asset_id }],
            },
            &registry,
        )
        .unwrap_err();
    assert_eq!(err, BusError::AudioAssetInUse(asset_id));

    let mut updated_clip = audio_clip.clone();
    updated_clip.fade_curve = AudioFadeCurve::Exponential;
    updated_clip.muted = true;
    bus.dispatch(
        Transaction {
            id: TransactionId::new(7),
            actor: Actor::Human,
            label: NonEmptyString::new("update audio clip").unwrap(),
            commands: vec![Command::UpdateAudioClip {
                track_id,
                clip: updated_clip,
            }],
        },
        &registry,
    )
    .unwrap();
    assert!(bus.snapshot().tracks[&track_id].audio_clips[&audio_clip_id].muted);

    bus.dispatch(
        Transaction {
            id: TransactionId::new(8),
            actor: Actor::Human,
            label: NonEmptyString::new("remove clip and asset").unwrap(),
            commands: vec![
                Command::RemoveAudioClip {
                    track_id,
                    clip_id: audio_clip_id,
                },
                Command::RemoveAudioAsset { asset_id },
            ],
        },
        &registry,
    )
    .unwrap();
    assert!(bus.snapshot().audio_assets.is_empty());
    assert!(bus.snapshot().tracks[&track_id].audio_clips.is_empty());

    bus.undo().unwrap();
    assert!(bus.snapshot().audio_assets.contains_key(&asset_id));
    assert!(
        bus.snapshot().tracks[&track_id]
            .audio_clips
            .contains_key(&audio_clip_id)
    );
}
