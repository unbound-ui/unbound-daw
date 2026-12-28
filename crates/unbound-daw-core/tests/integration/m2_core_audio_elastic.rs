use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::audio_elastic::{
    AUDIO_ELASTIC_EXTENSION_KEY, AudioElasticCommand, AudioElasticError, AudioElasticHistory,
    ClipFadeEnvelope, CrossfadeOverlap, FadeCurvature, M2_AUDIO_ELASTIC_BASELINE_SCENARIO_ID,
    MAX_ELASTIC_STRETCH_RATIO, MIN_ELASTIC_STRETCH_RATIO, TransientMarker, WarpMarker,
    WarpMarkerId, apply_audio_elastic_command, build_m2_audio_elastic_baseline, clip_elastic_state,
    load_project_audio_elastic, redo_audio_elastic_record, store_project_audio_elastic,
    undo_audio_elastic_record, validate_project_audio_elastic, validate_transients,
};
use unbound_daw_core::freeze::{FreezeAssetMeta, TrackFreezeState};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, PatchNodeId, TrackId};
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{
    NodeKindId, NodeSpec, NonEmptyString, PatchGraph, PatchNode, PortDirection, PortKind, PortName,
    PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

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

fn pass_patch(node_id: u64) -> PatchGraph {
    PatchGraph::new(PatchNode {
        id: PatchNodeId::new(node_id),
        kind: NodeKindId::new("audio.pass").unwrap(),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    })
}

fn build_fixture_project() -> (Project, TrackId, AudioClipId, AudioClipId, AudioAssetId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(non_empty("ElasticTest"), timebase);
    project.id_allocator.ensure_above(500).unwrap();

    let asset_id = AudioAssetId::new(10);
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: non_empty("loop.wav"),
            relative_path: "assets/loop.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 192_000,
            content_fnv1a_64: 0x1234_5678_9abc_def0,
            extra_fields: BTreeMap::new(),
        },
    );

    let track_id = TrackId::new(1);
    let clip_a = AudioClipId::new(101);
    let clip_b = AudioClipId::new(102);

    let mut audio_clips = BTreeMap::new();
    audio_clips.insert(
        clip_a,
        AudioClip {
            id: clip_a,
            asset_id,
            name: non_empty("Clip A"),
            start: Tick::new(0),
            duration: TickDuration::new(3_840).unwrap(),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).unwrap(),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: AudioStretchMode::Wsola,
            stretch_ratio_milli: StretchRatioMilli::UNITY,
            source_bpm_milli: Some(BpmMilli::new(120_000).unwrap()),
            extra_fields: BTreeMap::new(),
        },
    );
    audio_clips.insert(
        clip_b,
        AudioClip {
            id: clip_b,
            asset_id,
            name: non_empty("Clip B"),
            start: Tick::new(3_840),
            duration: TickDuration::new(3_840).unwrap(),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).unwrap(),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: AudioStretchMode::Wsola,
            stretch_ratio_milli: StretchRatioMilli::UNITY,
            source_bpm_milli: Some(BpmMilli::new(120_000).unwrap()),
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: non_empty("Audio 1"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            color_index: 0,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: pass_patch(50),
            clips: BTreeMap::new(),
            audio_clips,
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        },
    );

    (project, track_id, clip_a, clip_b, asset_id)
}

#[test]
fn fade_envelope_and_curvature_validation_rejects_invalid_atomically() {
    assert!(matches!(
        FadeCurvature::new(f64::NAN),
        Err(AudioElasticError::InvalidCurvature { .. })
    ));
    assert!(matches!(
        FadeCurvature::new(1.01),
        Err(AudioElasticError::InvalidCurvature { .. })
    ));
    assert!(matches!(
        FadeCurvature::new(-1.01),
        Err(AudioElasticError::InvalidCurvature { .. })
    ));

    let (mut project, track_id, clip_a, _, _) = build_fixture_project();
    let before = project.clone();

    let bad_fade = AudioElasticCommand::SetClipFade {
        track_id,
        clip_id: clip_a,
        envelope: ClipFadeEnvelope::new(
            2_000,
            2_000,
            AudioFadeCurve::EqualPower,
            AudioFadeCurve::Exponential,
            FadeCurvature::new(0.25).unwrap(),
            FadeCurvature::new(-0.25).unwrap(),
        ),
    };
    let err = apply_audio_elastic_command(&mut project, &bad_fade).unwrap_err();
    assert!(matches!(
        err,
        AudioElasticError::FadeExceedsClipDuration {
            clip_id,
            fade_in_ticks: 2_000,
            fade_out_ticks: 2_000,
            clip_duration_ticks: 3_840,
        } if clip_id == clip_a
    ));
    assert_eq!(project, before);

    let overflow_fade = AudioElasticCommand::SetClipFade {
        track_id,
        clip_id: clip_a,
        envelope: ClipFadeEnvelope::new(
            u64::MAX,
            1,
            AudioFadeCurve::Linear,
            AudioFadeCurve::Linear,
            FadeCurvature::new(0.0).unwrap(),
            FadeCurvature::new(0.0).unwrap(),
        ),
    };
    assert!(matches!(
        apply_audio_elastic_command(&mut project, &overflow_fade),
        Err(AudioElasticError::FadeExceedsClipDuration { .. })
    ));
    assert_eq!(project, before);
}

#[test]
fn crossfade_validation_rejects_same_clip_wrong_order_and_out_of_bounds() {
    let (mut project, track_id, clip_a, clip_b, _) = build_fixture_project();
    let before = project.clone();

    let same_clip = AudioElasticCommand::SetCrossfade {
        track_id,
        crossfade: CrossfadeOverlap::new(
            clip_a,
            clip_a,
            Tick::new(3_360),
            TickDuration::new(960).unwrap(),
            AudioFadeCurve::EqualPower,
            FadeCurvature::new(0.0).unwrap(),
        ),
    };
    assert!(matches!(
        apply_audio_elastic_command(&mut project, &same_clip),
        Err(AudioElasticError::InvalidCrossfadeSameClip { clip_id }) if clip_id == clip_a
    ));
    assert_eq!(project, before);

    let wrong_order = AudioElasticCommand::SetCrossfade {
        track_id,
        crossfade: CrossfadeOverlap::new(
            clip_b,
            clip_a,
            Tick::new(3_360),
            TickDuration::new(960).unwrap(),
            AudioFadeCurve::EqualPower,
            FadeCurvature::new(0.0).unwrap(),
        ),
    };
    assert!(matches!(
        apply_audio_elastic_command(&mut project, &wrong_order),
        Err(AudioElasticError::InvalidCrossfadeOrder { .. })
    ));
    assert_eq!(project, before);

    let not_crossing_seam = AudioElasticCommand::SetCrossfade {
        track_id,
        crossfade: CrossfadeOverlap::new(
            clip_a,
            clip_b,
            Tick::new(2_400),
            TickDuration::new(960).unwrap(),
            AudioFadeCurve::EqualPower,
            FadeCurvature::new(0.1).unwrap(),
        ),
    };
    assert!(matches!(
        apply_audio_elastic_command(&mut project, &not_crossing_seam),
        Err(AudioElasticError::CrossfadeOutOfOverlapBounds {
            valid_start: 0,
            valid_end: 7_680,
            ..
        })
    ));
    assert_eq!(project, before);

    let valid = AudioElasticCommand::SetCrossfade {
        track_id,
        crossfade: CrossfadeOverlap::new(
            clip_a,
            clip_b,
            Tick::new(3_360),
            TickDuration::new(960).unwrap(),
            AudioFadeCurve::EqualPower,
            FadeCurvature::new(0.2).unwrap(),
        ),
    };
    apply_audio_elastic_command(&mut project, &valid).unwrap();
    let state = load_project_audio_elastic(&project).unwrap();
    assert_eq!(state.crossfades.len(), 1);
    assert_eq!(state.crossfades[0].overlap_duration.get(), 960);
}

#[test]
fn warp_marker_monotonicity_and_ratio_bounds_enforced_atomically() {
    let (mut project, track_id, clip_a, _, _) = build_fixture_project();

    apply_audio_elastic_command(
        &mut project,
        &AudioElasticCommand::UpsertWarpMarker {
            track_id,
            clip_id: clip_a,
            marker: WarpMarker::new(WarpMarkerId::new(1), 0, Tick::new(0), 0),
        },
    )
    .unwrap();
    apply_audio_elastic_command(
        &mut project,
        &AudioElasticCommand::UpsertWarpMarker {
            track_id,
            clip_id: clip_a,
            marker: WarpMarker::new(WarpMarkerId::new(2), 48_000, Tick::new(960), 48_000),
        },
    )
    .unwrap();

    let snapshot = project.clone();

    let dup_source = AudioElasticCommand::UpsertWarpMarker {
        track_id,
        clip_id: clip_a,
        marker: WarpMarker::new(WarpMarkerId::new(3), 48_000, Tick::new(1_200), 60_000),
    };
    assert!(matches!(
        apply_audio_elastic_command(&mut project, &dup_source),
        Err(AudioElasticError::NonMonotonicWarpSource { .. })
    ));
    assert_eq!(project, snapshot);

    let crossed_target_tick = AudioElasticCommand::UpsertWarpMarker {
        track_id,
        clip_id: clip_a,
        marker: WarpMarker::new(WarpMarkerId::new(3), 24_000, Tick::new(1_000), 24_000),
    };
    assert!(matches!(
        apply_audio_elastic_command(&mut project, &crossed_target_tick),
        Err(AudioElasticError::NonMonotonicWarpTargetTick { .. })
    ));
    assert_eq!(project, snapshot);

    let crossed_target_frame = AudioElasticCommand::UpsertWarpMarker {
        track_id,
        clip_id: clip_a,
        marker: WarpMarker::new(WarpMarkerId::new(3), 24_000, Tick::new(480), 48_000),
    };
    assert!(matches!(
        apply_audio_elastic_command(&mut project, &crossed_target_frame),
        Err(AudioElasticError::NonMonotonicWarpTargetFrame { .. })
    ));
    assert_eq!(project, snapshot);

    let ratio_too_low = AudioElasticCommand::UpsertWarpMarker {
        track_id,
        clip_id: clip_a,
        marker: WarpMarker::new(WarpMarkerId::new(3), 96_000, Tick::new(1_200), 59_000),
    };
    assert!(matches!(
        apply_audio_elastic_command(&mut project, &ratio_too_low),
        Err(AudioElasticError::StretchRatioOutOfRange {
            min_ratio,
            max_ratio,
            ..
        }) if (min_ratio - MIN_ELASTIC_STRETCH_RATIO).abs() < 1e-12
            && (max_ratio - MAX_ELASTIC_STRETCH_RATIO).abs() < 1e-12
    ));
    assert_eq!(project, snapshot);

    let ratio_too_high = AudioElasticCommand::UpsertWarpMarker {
        track_id,
        clip_id: clip_a,
        marker: WarpMarker::new(WarpMarkerId::new(3), 58_000, Tick::new(1_920), 90_000),
    };
    assert!(matches!(
        apply_audio_elastic_command(&mut project, &ratio_too_high),
        Err(AudioElasticError::StretchRatioOutOfRange { .. })
    ));
    assert_eq!(project, snapshot);

    let src_oob = AudioElasticCommand::UpsertWarpMarker {
        track_id,
        clip_id: clip_a,
        marker: WarpMarker::new(WarpMarkerId::new(3), 192_001, Tick::new(3_840), 192_001),
    };
    assert!(matches!(
        apply_audio_elastic_command(&mut project, &src_oob),
        Err(AudioElasticError::WarpMarkerSourceOutOfBounds { .. })
    ));
    assert_eq!(project, snapshot);

    let tick_oob = AudioElasticCommand::UpsertWarpMarker {
        track_id,
        clip_id: clip_a,
        marker: WarpMarker::new(WarpMarkerId::new(3), 96_000, Tick::new(3_841), 96_000),
    };
    assert!(matches!(
        apply_audio_elastic_command(&mut project, &tick_oob),
        Err(AudioElasticError::WarpMarkerTargetOutOfBounds { .. })
    ));
    assert_eq!(project, snapshot);

    let min_boundary = AudioElasticCommand::UpsertWarpMarker {
        track_id,
        clip_id: clip_a,
        marker: WarpMarker::new(WarpMarkerId::new(3), 96_000, Tick::new(1_200), 60_000),
    };
    apply_audio_elastic_command(&mut project, &min_boundary).unwrap();

    let max_boundary = AudioElasticCommand::UpsertWarpMarker {
        track_id,
        clip_id: clip_a,
        marker: WarpMarker::new(WarpMarkerId::new(4), 108_000, Tick::new(2_160), 108_000),
    };
    apply_audio_elastic_command(&mut project, &max_boundary).unwrap();

    let markers = clip_elastic_state(&project, clip_a)
        .unwrap()
        .unwrap()
        .warp_markers;
    assert_eq!(markers.len(), 4);
}

#[test]
fn transient_validation_enforces_confidence_bounds_and_monotonicity() {
    let (project, track_id, clip_a, _, asset_id) = build_fixture_project();
    let clip = &project.tracks[&track_id].audio_clips[&clip_a];
    let asset = &project.audio_assets[&asset_id];

    assert!(matches!(
        TransientMarker::new(100, -0.01, false),
        Err(AudioElasticError::InvalidTransientConfidence { .. })
    ));
    assert!(matches!(
        TransientMarker::new(100, 1.05, false),
        Err(AudioElasticError::InvalidTransientConfidence { .. })
    ));

    let oob = vec![TransientMarker::new(192_000, 0.9, true).unwrap()];
    assert!(matches!(
        validate_transients(clip, asset, &oob),
        Err(AudioElasticError::TransientOutOfBounds { .. })
    ));

    let non_mono = vec![
        TransientMarker::new(48_000, 0.9, true).unwrap(),
        TransientMarker::new(48_000, 0.8, false).unwrap(),
    ];
    assert!(matches!(
        validate_transients(clip, asset, &non_mono),
        Err(AudioElasticError::NonMonotonicTransients { .. })
    ));

    let valid = vec![
        TransientMarker::new(0, 0.95, true).unwrap(),
        TransientMarker::new(24_000, 0.8, false).unwrap(),
    ];
    validate_transients(clip, asset, &valid).unwrap();
}

#[test]
fn all_commands_support_symmetric_undo_redo_roundtrip() {
    let (mut project, track_id, clip_a, clip_b, _) = build_fixture_project();
    let mut history = AudioElasticHistory::new();
    let mut snapshots = vec![project.clone()];

    let commands = vec![
        AudioElasticCommand::SetClipFade {
            track_id,
            clip_id: clip_a,
            envelope: ClipFadeEnvelope::new(
                240,
                480,
                AudioFadeCurve::Exponential,
                AudioFadeCurve::EqualPower,
                FadeCurvature::new(-0.3).unwrap(),
                FadeCurvature::new(0.4).unwrap(),
            ),
        },
        AudioElasticCommand::SetCrossfade {
            track_id,
            crossfade: CrossfadeOverlap::new(
                clip_a,
                clip_b,
                Tick::new(3_360),
                TickDuration::new(960).unwrap(),
                AudioFadeCurve::EqualPower,
                FadeCurvature::new(0.25).unwrap(),
            ),
        },
        AudioElasticCommand::UpsertWarpMarker {
            track_id,
            clip_id: clip_a,
            marker: WarpMarker::new(WarpMarkerId::new(1), 0, Tick::new(0), 0),
        },
        AudioElasticCommand::UpsertWarpMarker {
            track_id,
            clip_id: clip_a,
            marker: WarpMarker::new(WarpMarkerId::new(2), 48_000, Tick::new(960), 60_000),
        },
        AudioElasticCommand::UpsertWarpMarker {
            track_id,
            clip_id: clip_a,
            marker: WarpMarker::new(WarpMarkerId::new(3), 96_000, Tick::new(1_920), 96_000),
        },
        AudioElasticCommand::RemoveWarpMarker {
            track_id,
            clip_id: clip_a,
            marker_id: WarpMarkerId::new(2),
        },
        AudioElasticCommand::ResetClipElastic {
            track_id,
            clip_id: clip_a,
        },
    ];

    for cmd in &commands {
        history.apply(&mut project, cmd).unwrap();
        snapshots.push(project.clone());
    }

    assert_eq!(history.undo_len(), commands.len());
    assert!(clip_elastic_state(&project, clip_a).unwrap().is_none());
    assert_eq!(
        project.tracks[&track_id].audio_clips[&clip_a].fade_in_ticks,
        0
    );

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
}

#[test]
fn frozen_track_rejects_all_elastic_writes_and_undo_redo_atomically() {
    let (mut project, track_id, clip_a, clip_b, asset_id) = build_fixture_project();

    let record = apply_audio_elastic_command(
        &mut project,
        &AudioElasticCommand::UpsertWarpMarker {
            track_id,
            clip_id: clip_a,
            marker: WarpMarker::new(WarpMarkerId::new(1), 0, Tick::new(0), 0),
        },
    )
    .unwrap();

    project.tracks.get_mut(&track_id).unwrap().freeze_state =
        TrackFreezeState::Frozen(FreezeAssetMeta {
            asset_id,
            sha256_hex: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                .to_string(),
            sample_rate: 48_000,
            channels: 2,
            frame_count: 192_000,
            tail_frames: 0,
            source_revision: project.revision.get(),
        });

    let frozen_snapshot = project.clone();
    let blocked_commands = [
        AudioElasticCommand::SetClipFade {
            track_id,
            clip_id: clip_a,
            envelope: ClipFadeEnvelope::new(
                120,
                120,
                AudioFadeCurve::Linear,
                AudioFadeCurve::Linear,
                FadeCurvature::new(0.0).unwrap(),
                FadeCurvature::new(0.0).unwrap(),
            ),
        },
        AudioElasticCommand::SetCrossfade {
            track_id,
            crossfade: CrossfadeOverlap::new(
                clip_a,
                clip_b,
                Tick::new(3_360),
                TickDuration::new(960).unwrap(),
                AudioFadeCurve::EqualPower,
                FadeCurvature::new(0.0).unwrap(),
            ),
        },
        AudioElasticCommand::UpsertWarpMarker {
            track_id,
            clip_id: clip_a,
            marker: WarpMarker::new(WarpMarkerId::new(2), 48_000, Tick::new(960), 48_000),
        },
        AudioElasticCommand::RemoveWarpMarker {
            track_id,
            clip_id: clip_a,
            marker_id: WarpMarkerId::new(1),
        },
        AudioElasticCommand::ResetClipElastic {
            track_id,
            clip_id: clip_a,
        },
    ];

    for cmd in &blocked_commands {
        let err = apply_audio_elastic_command(&mut project, cmd).unwrap_err();
        assert_eq!(
            err,
            AudioElasticError::TrackFrozenWriteProtected { track_id }
        );
        assert_eq!(project, frozen_snapshot);
    }

    assert_eq!(
        undo_audio_elastic_record(&mut project, &record).unwrap_err(),
        AudioElasticError::TrackFrozenWriteProtected { track_id }
    );
    assert_eq!(
        redo_audio_elastic_record(&mut project, &record).unwrap_err(),
        AudioElasticError::TrackFrozenWriteProtected { track_id }
    );
    assert_eq!(project, frozen_snapshot);

    project.tracks.get_mut(&track_id).unwrap().freeze_state = TrackFreezeState::Unfrozen;
    undo_audio_elastic_record(&mut project, &record).unwrap();
    assert!(clip_elastic_state(&project, clip_a).unwrap().is_none());
}

#[test]
fn schema_v1_backward_compat_and_elastic_persistence_roundtrip() {
    let reg = registry();
    let (legacy_project, _, _, _, _) = build_fixture_project();
    assert!(
        !legacy_project
            .extra_fields
            .contains_key(AUDIO_ELASTIC_EXTENSION_KEY)
    );

    let legacy_json = encode_json(&legacy_project).unwrap();
    let legacy_loaded = decode_json(&legacy_json, &reg).unwrap();
    assert!(legacy_loaded.warnings.is_empty());
    assert_eq!(legacy_loaded.project, legacy_project);
    let legacy_state = load_project_audio_elastic(&legacy_loaded.project).unwrap();
    assert!(legacy_state.is_empty());

    let mut elastic_project = legacy_project;
    let track_id = TrackId::new(1);
    let clip_a = AudioClipId::new(101);
    let clip_b = AudioClipId::new(102);

    apply_audio_elastic_command(
        &mut elastic_project,
        &AudioElasticCommand::SetClipFade {
            track_id,
            clip_id: clip_a,
            envelope: ClipFadeEnvelope::new(
                240,
                360,
                AudioFadeCurve::EqualPower,
                AudioFadeCurve::Exponential,
                FadeCurvature::new(0.15).unwrap(),
                FadeCurvature::new(-0.2).unwrap(),
            ),
        },
    )
    .unwrap();
    apply_audio_elastic_command(
        &mut elastic_project,
        &AudioElasticCommand::SetCrossfade {
            track_id,
            crossfade: CrossfadeOverlap::new(
                clip_a,
                clip_b,
                Tick::new(3_360),
                TickDuration::new(960).unwrap(),
                AudioFadeCurve::EqualPower,
                FadeCurvature::new(0.1).unwrap(),
            ),
        },
    )
    .unwrap();
    apply_audio_elastic_command(
        &mut elastic_project,
        &AudioElasticCommand::UpsertWarpMarker {
            track_id,
            clip_id: clip_a,
            marker: WarpMarker::new(WarpMarkerId::new(1), 0, Tick::new(0), 0),
        },
    )
    .unwrap();
    apply_audio_elastic_command(
        &mut elastic_project,
        &AudioElasticCommand::UpsertWarpMarker {
            track_id,
            clip_id: clip_a,
            marker: WarpMarker::new(WarpMarkerId::new(2), 96_000, Tick::new(2_400), 144_000),
        },
    )
    .unwrap();

    let saved_json = encode_json(&elastic_project).unwrap();
    let reloaded = decode_json(&saved_json, &reg).unwrap();
    assert_eq!(reloaded.project, elastic_project);
    let state_before = load_project_audio_elastic(&elastic_project).unwrap();
    let state_after = load_project_audio_elastic(&reloaded.project).unwrap();
    assert_eq!(state_after, state_before);
    validate_project_audio_elastic(&reloaded.project, &state_after).unwrap();

    let mut corrupted = reloaded.project;
    corrupted.extra_fields.insert(
        AUDIO_ELASTIC_EXTENSION_KEY.to_string(),
        serde_json::json!({ "clip_states": "invalid" }),
    );
    assert!(matches!(
        load_project_audio_elastic(&corrupted),
        Err(AudioElasticError::InvalidExtensionPayload { .. })
    ));

    let mut clean_project = elastic_project;
    let empty_state = unbound_daw_core::audio_elastic::ProjectAudioElasticState::default();
    store_project_audio_elastic(&mut clean_project, &empty_state).unwrap();
    assert!(
        !clean_project
            .extra_fields
            .contains_key(AUDIO_ELASTIC_EXTENSION_KEY)
    );
}

#[test]
fn m2_visual_baseline_snapshot_is_deterministic_and_valid() {
    let reg = registry();
    let baseline_a = build_m2_audio_elastic_baseline().unwrap();
    let baseline_b = build_m2_audio_elastic_baseline().unwrap();

    assert_eq!(baseline_a, baseline_b);
    assert_eq!(
        baseline_a.scenario_id,
        M2_AUDIO_ELASTIC_BASELINE_SCENARIO_ID
    );
    assert_eq!(
        baseline_a.summary.canonical_json_fnv1a_64,
        baseline_b.summary.canonical_json_fnv1a_64
    );
    assert_eq!(baseline_a.summary.track_count, 2);
    assert_eq!(baseline_a.summary.audio_clip_count, 3);
    assert_eq!(baseline_a.summary.crossfade_count, 1);
    assert_eq!(baseline_a.summary.total_warp_markers, 7);
    assert_eq!(baseline_a.summary.total_transients, 6);
    assert!(baseline_a.summary.non_uniform_segment_count >= 4);
    assert!(baseline_a.summary.min_segment_ratio_milli >= 250);
    assert!(baseline_a.summary.max_segment_ratio_milli <= 4_000);
    assert!(
        baseline_a.summary.min_segment_ratio_milli < 1_000
            && baseline_a.summary.max_segment_ratio_milli > 1_000
    );

    baseline_a.project.validate(&reg).unwrap();
    validate_project_audio_elastic(&baseline_a.project, &baseline_a.elastic_state).unwrap();

    let encoded = encode_json(&baseline_a.project).unwrap();
    let decoded = decode_json(&encoded, &reg).unwrap();
    assert_eq!(decoded.project, baseline_a.project);
    assert_eq!(
        load_project_audio_elastic(&decoded.project).unwrap(),
        baseline_a.elastic_state
    );
}
