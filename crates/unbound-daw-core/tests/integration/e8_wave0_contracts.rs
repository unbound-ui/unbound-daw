use std::collections::BTreeMap;

use serde_json::json;
use unbound_daw_core::{
    Actor, AudioAssetId, AudioAssetRef, AudioClip, AudioClipId, AudioFadeCurve, AudioStretchMode,
    BeatUnit, BounceInPlaceOptions, BounceTargetMode, BpmMilli, BusError, BusEvent, BusTarget,
    Command, CommitOutcome, CoreError, FreezeAssetMeta, GainDb, HistoryConfig, NodeKindId,
    NodeSpec, NonEmptyString, PPQ, Pan, PatchGraph, PatchNode, PatchNodeId, PortDirection,
    PortKind, PortName, PortSpec, Project, StaticNodeRegistry, StemTelemetryReport,
    StretchRatioMilli, Tick, TickDuration, TimeSignature, Timebase, Track, TrackFreezeState,
    TrackId, TrackRecordArm, Transaction, TransactionBus, TransactionId,
};

fn ne(value: &str) -> NonEmptyString {
    NonEmptyString::new(value).unwrap()
}

fn registry_and_patch(node_id: PatchNodeId) -> (StaticNodeRegistry, PatchGraph) {
    let mut registry = StaticNodeRegistry::new();
    let kind = NodeKindId::new("synth.basic").unwrap();
    registry.register(NodeSpec {
        kind: kind.clone(),
        ports: vec![PortSpec {
            name: PortName::new("out").unwrap(),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });
    let patch = PatchGraph::new(PatchNode {
        id: node_id,
        kind,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    (registry, patch)
}

fn base_project() -> Project {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    Project::new(ne("E8 Wave 0"), timebase)
}

fn sample_meta(asset_id: AudioAssetId) -> FreezeAssetMeta {
    FreezeAssetMeta {
        asset_id,
        sha256_hex: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_string(),
        sample_rate: 48_000,
        channels: 2,
        frame_count: 96_000,
        tail_frames: 24_000,
        source_revision: 1,
    }
}

fn sample_asset(asset_id: AudioAssetId) -> AudioAssetRef {
    let mut extra_fields = BTreeMap::new();
    extra_fields.insert(
        "sha256_hex".to_string(),
        json!("abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"),
    );
    AudioAssetRef {
        id: asset_id,
        name: ne("Frozen Stem"),
        relative_path: "assets/frozen.wav".to_string(),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: 96_000,
        content_fnv1a_64: 0xdead_beef_cafe_babe,
        extra_fields,
    }
}

fn sample_audio_clip(clip_id: AudioClipId, asset_id: AudioAssetId) -> AudioClip {
    AudioClip {
        id: clip_id,
        name: ne("Bounced Clip"),
        asset_id,
        start: Tick::ZERO,
        duration: TickDuration::new(PPQ * 4).unwrap(),
        source_offset_frames: 0,
        gain_db: GainDb::new(0.0).unwrap(),
        fade_in_ticks: 0,
        fade_out_ticks: 0,
        fade_curve: AudioFadeCurve::Linear,
        muted: false,
        stretch_mode: AudioStretchMode::Off,
        stretch_ratio_milli: StretchRatioMilli::UNITY,
        source_bpm_milli: None,
        extra_fields: BTreeMap::new(),
    }
}

#[test]
fn legacy_track_json_deserializes_with_default_unfrozen_state() {
    let (_, patch) = registry_and_patch(PatchNodeId::new(1));
    let track_id = TrackId::new(1);
    let legacy_json = json!({
        "id": track_id,
        "name": "Legacy Lead",
        "mute": false,
        "solo": false,
        "gain_db": 0.0,
        "pan": 0.0,
        "color_index": 2,
        "output_target": { "type": "master" },
        "sends": {},
        "record_arm": { "armed": false, "monitor_input": false, "midi_channel": null },
        "patch": patch,
        "clips": {},
        "audio_clips": {}
    });

    let decoded: Track = serde_json::from_value(legacy_json).unwrap();
    assert_eq!(decoded.id, track_id);
    assert_eq!(decoded.freeze_state, TrackFreezeState::Unfrozen);

    let reencoded = serde_json::to_string(&decoded).unwrap();
    let roundtripped: Track = serde_json::from_str(&reencoded).unwrap();
    assert_eq!(roundtripped, decoded);
}

#[test]
fn bounce_in_place_options_normalizes_negative_zero_for_eq() {
    let track_id = TrackId::new(3);
    let lhs = BounceInPlaceOptions {
        track_id,
        range_ticks: Some((0, 1920)),
        tail_seconds: -0.0_f32,
        target_mode: BounceTargetMode::ReplaceClipsInPlace,
        normalize_peak_dbfs: Some(-0.0_f32),
    };
    let rhs = BounceInPlaceOptions {
        track_id,
        range_ticks: Some((0, 1920)),
        tail_seconds: 0.0_f32,
        target_mode: BounceTargetMode::ReplaceClipsInPlace,
        normalize_peak_dbfs: Some(0.0_f32),
    };
    assert_eq!(lhs, rhs);

    let different = BounceInPlaceOptions {
        target_mode: BounceTargetMode::NewAudioTrackMuteSource,
        ..rhs.clone()
    };
    assert_ne!(lhs, different);

    let telemetry = StemTelemetryReport {
        track_id,
        rms_dbfs: -16.5,
        lufs_integrated: -15.2,
        true_peak_dbtp: -1.4,
        active_dsp_nodes: 4,
        estimated_cpu_saving_ratio: 0.42,
        freeze_recommended: true,
    };
    let telemetry_json = serde_json::to_string(&telemetry).unwrap();
    let telemetry_back: StemTelemetryReport = serde_json::from_str(&telemetry_json).unwrap();
    assert_eq!(telemetry_back, telemetry);
}

#[test]
fn core_error_is_type_equivalent_to_bus_error() {
    let track_id = TrackId::new(7);
    let core_err: CoreError = CoreError::TrackFrozenWriteProtected { track_id };
    let bus_err: BusError = core_err.clone();
    assert_eq!(bus_err, BusError::TrackFrozenWriteProtected { track_id });
    assert_eq!(
        CoreError::TrackAlreadyFrozen(track_id),
        BusError::TrackAlreadyFrozen(track_id)
    );
    assert_eq!(
        CoreError::TrackNotFrozen(track_id),
        BusError::TrackNotFrozen(track_id)
    );
}

#[test]
fn bus_events_and_commit_outcome_roundtrip_and_dispatch() {
    let (registry, patch) = registry_and_patch(PatchNodeId::new(100));
    let (_, bounced_patch) = registry_and_patch(PatchNodeId::new(101));
    let mut bus =
        TransactionBus::new(base_project(), HistoryConfig::new(16).unwrap(), &registry).unwrap();

    let track_id = TrackId::new(10);
    let target_track_id = TrackId::new(11);
    let asset_id = AudioAssetId::new(20);
    let clip_id = AudioClipId::new(30);
    let meta = sample_meta(asset_id);

    bus.dispatch(
        Transaction {
            id: TransactionId::new(1),
            actor: Actor::Human,
            label: ne("Add track and asset"),
            commands: vec![
                Command::AddTrack {
                    track_id,
                    name: ne("Synth"),
                    gain_db: GainDb::new(0.0).unwrap(),
                    pan: Pan::new(0.0).unwrap(),
                    patch,
                },
                Command::RegisterAudioAsset {
                    asset: sample_asset(asset_id),
                },
            ],
        },
        &registry,
    )
    .unwrap();

    let freeze_outcome = bus
        .dispatch(
            Transaction {
                id: TransactionId::new(2),
                actor: Actor::Agent,
                label: ne("Freeze track"),
                commands: vec![Command::FreezeTrack {
                    track_id,
                    asset_meta: meta.clone(),
                }],
            },
            &registry,
        )
        .unwrap();
    assert_eq!(
        freeze_outcome.events,
        vec![BusEvent::TrackFrozen {
            track_id,
            asset_id,
            sha256_hex: meta.sha256_hex.clone(),
        }]
    );

    let outcome_json = serde_json::to_string(&freeze_outcome).unwrap();
    let outcome_back: CommitOutcome = serde_json::from_str(&outcome_json).unwrap();
    assert_eq!(outcome_back, freeze_outcome);

    let duplicate_freeze = bus.dispatch(
        Transaction {
            id: TransactionId::new(3),
            actor: Actor::Agent,
            label: ne("Duplicate freeze"),
            commands: vec![Command::FreezeTrack {
                track_id,
                asset_meta: meta,
            }],
        },
        &registry,
    );
    assert_eq!(
        duplicate_freeze,
        Err(CoreError::TrackAlreadyFrozen(track_id))
    );

    let unfreeze_outcome = bus
        .dispatch(
            Transaction {
                id: TransactionId::new(4),
                actor: Actor::Human,
                label: ne("Unfreeze track"),
                commands: vec![Command::UnfreezeTrack { track_id }],
            },
            &registry,
        )
        .unwrap();
    assert_eq!(
        unfreeze_outcome.events,
        vec![BusEvent::TrackUnfrozen { track_id }]
    );

    let bounced_track = Track {
        id: target_track_id,
        name: ne("Synth (Bounced)"),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        color_index: 1,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch: bounced_patch,
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::Unfrozen,
        extra_fields: BTreeMap::new(),
    };
    let bounce_outcome = bus
        .dispatch(
            Transaction {
                id: TransactionId::new(5),
                actor: Actor::Agent,
                label: ne("Bounce in place"),
                commands: vec![Command::BounceTrackInPlace {
                    options: BounceInPlaceOptions {
                        track_id,
                        range_ticks: Some((0, 960)),
                        tail_seconds: 2.0,
                        target_mode: BounceTargetMode::NewAudioTrackMuteSource,
                        normalize_peak_dbfs: None,
                    },
                    rendered_clip: sample_audio_clip(clip_id, asset_id),
                    created_track: Some(bounced_track),
                }],
            },
            &registry,
        )
        .unwrap();
    assert_eq!(
        bounce_outcome.events,
        vec![BusEvent::TrackBouncedInPlace {
            source_track_id: track_id,
            target_track_id,
            clip_id,
            sha256_hex: "abcdef0123456789abcdef0123456789abcdef0123456789abcdef0123456789"
                .to_string(),
        }]
    );

    let events_json = serde_json::to_string(&bounce_outcome.events).unwrap();
    let events_back: Vec<BusEvent> = serde_json::from_str(&events_json).unwrap();
    assert_eq!(events_back, bounce_outcome.events);
}
