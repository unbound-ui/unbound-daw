use std::collections::BTreeMap;

use unbound_daw_core::{
    Actor, AudioAssetId, AudioAssetRef, AudioClipId, AudioStretchMode, BeatUnit, BusError, Command,
    GainDb, HistoryConfig, PPQ, Pan, PatchNodeId, StretchRatioMilli, TempoCurve,
    TempoMapWriteSummary, TempoWriteError, TempoWriteOp, Tick, TimeSignatureWriteOp, TrackId,
    Transaction, TransactionBus, TransactionId, collect_affected_entities,
};

use super::{base_project, bpm, build_registry_and_patch, ne, sample_audio_clip, ts};

#[test]
fn bus_single_transaction_undo_redo_for_tempo_ts_and_stretch_mode() {
    let (registry, patch) = build_registry_and_patch(PatchNodeId::new(100));
    let mut bus =
        TransactionBus::new(base_project(), HistoryConfig::new(32).unwrap(), &registry).unwrap();
    let (track_id, asset_id, clip_id) = (
        TrackId::new(10),
        AudioAssetId::new(11),
        AudioClipId::new(12),
    );

    bus.dispatch(
        Transaction {
            id: TransactionId::new(1),
            actor: Actor::Human,
            label: ne("setup track and audio clip"),
            commands: vec![
                Command::AddTrack {
                    track_id,
                    name: ne("Audio 1"),
                    gain_db: GainDb::new(0.0).unwrap(),
                    pan: Pan::new(0.0).unwrap(),
                    patch,
                },
                Command::RegisterAudioAsset {
                    asset: AudioAssetRef {
                        id: asset_id,
                        name: ne("Loop.wav"),
                        relative_path: "assets/loop.wav".to_string(),
                        sample_rate_hz: 48_000,
                        channels: 2,
                        frame_count: 48_000,
                        content_fnv1a_64: 0x1234_5678,
                        extra_fields: BTreeMap::new(),
                    },
                },
                Command::AddAudioClip {
                    track_id,
                    clip: sample_audio_clip(asset_id, clip_id),
                },
            ],
        },
        &registry,
    )
    .unwrap();

    let tempo_cmd = Command::ApplyTempoWriteOps {
        ops: vec![
            TempoWriteOp::UpsertPoint {
                tick: Tick::ZERO,
                bpm_milli: bpm(128_000),
                curve: TempoCurve::Linear,
            },
            TempoWriteOp::UpsertPoint {
                tick: Tick::new(PPQ * 4),
                bpm_milli: bpm(140_000),
                curve: TempoCurve::Step,
            },
        ],
    };
    let ts_cmd = Command::ApplyTimeSignatureWriteOp {
        op: TimeSignatureWriteOp::UpsertAtBar {
            bar: 2,
            time_signature: ts(3, BeatUnit::Quarter),
        },
    };
    let stretch_cmd = Command::SetAudioClipStretchMode {
        track_id,
        clip_id,
        stretch_mode: AudioStretchMode::TransientPhaseVocoder,
        stretch_ratio_milli: Some(StretchRatioMilli::new(1_250).unwrap()),
        source_bpm_milli: Some(bpm(120_000)),
    };

    let entities =
        collect_affected_entities(&[tempo_cmd.clone(), ts_cmd.clone(), stretch_cmd.clone()]);
    assert!(entities.iter().any(|e| e.entity_kind == "tempo_map"));
    assert!(entities.iter().any(|e| e.entity_kind == "audio_clip"));

    bus.dispatch(
        Transaction {
            id: TransactionId::new(2),
            actor: Actor::Agent,
            label: ne("update tempo ts and stretch"),
            commands: vec![tempo_cmd, ts_cmd, stretch_cmd],
        },
        &registry,
    )
    .unwrap();

    let snap = bus.snapshot();
    assert_eq!(snap.effective_tempo_map().tempo_points.len(), 2);
    assert_eq!(snap.effective_tempo_map().time_signature_points.len(), 2);
    let clip = &snap.tracks[&track_id].audio_clips[&clip_id];
    assert_eq!(clip.stretch_mode, AudioStretchMode::TransientPhaseVocoder);
    assert_eq!(clip.stretch_ratio_milli.get(), 1_250);
    assert_eq!(clip.source_bpm_milli, Some(bpm(120_000)));
    assert_eq!(
        TempoMapWriteSummary::from_project(&snap).affected_audio_clip_count,
        1
    );

    bus.undo().unwrap();
    let undone = bus.snapshot();
    assert_eq!(undone.effective_tempo_map().tempo_points.len(), 1);
    assert_eq!(
        undone.tracks[&track_id].audio_clips[&clip_id].stretch_mode,
        AudioStretchMode::Off
    );

    bus.redo().unwrap();
    assert_eq!(
        bus.snapshot().tracks[&track_id].audio_clips[&clip_id].stretch_mode,
        AudioStretchMode::TransientPhaseVocoder
    );

    let invalid_tx = Transaction {
        id: TransactionId::new(3),
        actor: Actor::Agent,
        label: ne("invalid remove tick 0"),
        commands: vec![Command::ApplyTempoWriteOp {
            op: TempoWriteOp::RemovePoint { tick: Tick::ZERO },
        }],
    };
    assert!(matches!(
        bus.dispatch(invalid_tx, &registry),
        Err(BusError::TempoWrite(
            TempoWriteError::CannotRemoveInitialPoint
        ))
    ));
}
