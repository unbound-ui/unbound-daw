use std::collections::BTreeMap;

use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::audio_slicing::{
    AUDIO_SLICING_EXTENSION_KEY, AudioSlicePlan, AudioSlicingCommand, AudioSlicingError,
    AudioSlicingHistory, AutoCrossfadeConfig, AutoCrossfadeCurve, BeatGridDivision,
    DEFAULT_DRUM_PAD_BASE_MIDI_KEY, MAX_DRUM_PAD_SLICES, ProjectAudioSlicingState, SliceMarker,
    SliceMarkerId, SliceMode, SliceToDrumPadSpec, SlicedAudioRegion, StripSilenceConfig,
    apply_audio_slicing_command, clip_slice_plan, load_project_audio_slicing,
    redo_audio_slicing_record, store_project_audio_slicing, undo_audio_slicing_record,
    validate_auto_crossfade_config, validate_project_audio_slicing, validate_slice_markers,
    validate_slice_mode, validate_slice_to_drum_pad_spec, validate_sliced_audio_regions,
    validate_strip_silence_config,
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
use unbound_daw_core::sampler_mastering::ChokeGroupId;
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

fn build_fixture_project() -> (Project, TrackId, AudioClipId, AudioAssetId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(non_empty("SlicingTest"), timebase);
    project.id_allocator.ensure_above(500).unwrap();

    let asset_id = AudioAssetId::new(10);
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: non_empty("drum_loop.wav"),
            relative_path: "assets/drum_loop.wav".to_string(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 96_000,
            content_fnv1a_64: 0x0102_0304_0506_0708,
            extra_fields: BTreeMap::new(),
        },
    );

    let track_id = TrackId::new(1);
    let clip_id = AudioClipId::new(101);
    let mut audio_clips = BTreeMap::new();
    audio_clips.insert(
        clip_id,
        AudioClip {
            id: clip_id,
            asset_id,
            name: non_empty("Drum Loop"),
            start: Tick::new(0),
            duration: TickDuration::new(3_840).unwrap(),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).unwrap(),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::EqualPower,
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
            name: non_empty("Drums"),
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

    (project, track_id, clip_id, asset_id)
}

fn sample_plan(clip_id: AudioClipId, asset_id: AudioAssetId) -> AudioSlicePlan {
    AudioSlicePlan {
        clip_id,
        asset_id,
        mode: SliceMode::BeatGrid {
            division: BeatGridDivision::Eighth,
        },
        crossfade: AutoCrossfadeConfig::default(),
        markers: vec![
            SliceMarker {
                id: SliceMarkerId::new(1).unwrap(),
                start_frame: 0,
                end_frame: 24_000,
                strength: 1.0,
                snapped_zero_crossing: true,
            },
            SliceMarker {
                id: SliceMarkerId::new(2).unwrap(),
                start_frame: 24_000,
                end_frame: 48_000,
                strength: 0.9,
                snapped_zero_crossing: true,
            },
            SliceMarker {
                id: SliceMarkerId::new(3).unwrap(),
                start_frame: 48_000,
                end_frame: 96_000,
                strength: 0.85,
                snapped_zero_crossing: true,
            },
        ],
    }
}

#[test]
fn slice_mode_and_crossfade_validation_rejects_invalid_inputs() {
    assert!(matches!(
        validate_slice_mode(&SliceMode::EqualDivisions { divisions: 1 }),
        Err(AudioSlicingError::InvalidEqualDivisions { divisions: 1 })
    ));
    assert!(matches!(
        validate_slice_mode(&SliceMode::EqualDivisions { divisions: 65 }),
        Err(AudioSlicingError::InvalidEqualDivisions { divisions: 65 })
    ));
    validate_slice_mode(&SliceMode::EqualDivisions { divisions: 2 }).unwrap();
    validate_slice_mode(&SliceMode::EqualDivisions { divisions: 64 }).unwrap();

    assert!(matches!(
        validate_slice_mode(&SliceMode::Transient {
            sensitivity: f64::NAN,
            min_gap_ms: 30.0,
            max_slices: 32,
        }),
        Err(AudioSlicingError::NonFiniteFloat { .. })
    ));
    assert!(matches!(
        validate_slice_mode(&SliceMode::Transient {
            sensitivity: 2.0,
            min_gap_ms: 30.0,
            max_slices: 0,
        }),
        Err(AudioSlicingError::InvalidMaxSlices { max_slices: 0 })
    ));

    let bad_xfade = AutoCrossfadeConfig {
        overlap_ms: -1.0,
        curve: AutoCrossfadeCurve::EqualPower,
        snap_to_zero_crossing_frames: 64,
    };
    assert!(matches!(
        validate_auto_crossfade_config(&bad_xfade),
        Err(AudioSlicingError::FloatOutOfRange { .. })
    ));

    let bad_snap = AutoCrossfadeConfig {
        overlap_ms: 5.0,
        curve: AutoCrossfadeCurve::Logarithmic,
        snap_to_zero_crossing_frames: 10_000,
    };
    assert!(matches!(
        validate_auto_crossfade_config(&bad_snap),
        Err(AudioSlicingError::InvalidSnapFrames { frames: 10_000 })
    ));
}

#[test]
fn strip_silence_config_rejects_inverted_hysteresis_thresholds() {
    let inverted = StripSilenceConfig {
        open_threshold_db: -42.0,
        close_threshold_db: -36.0,
        ..StripSilenceConfig::default()
    };
    assert!(matches!(
        validate_strip_silence_config(&inverted),
        Err(AudioSlicingError::InvertedStripThresholds {
            open_threshold_db,
            close_threshold_db,
        }) if (open_threshold_db + 42.0).abs() < 1e-12 && (close_threshold_db + 36.0).abs() < 1e-12
    ));

    let equal = StripSilenceConfig {
        open_threshold_db: -40.0,
        close_threshold_db: -40.0,
        ..StripSilenceConfig::default()
    };
    validate_strip_silence_config(&equal).unwrap();
}

#[test]
fn slice_markers_and_drum_pad_spec_validation_enforce_invariants() {
    let clip_id = AudioClipId::new(101);
    assert!(matches!(
        validate_slice_markers(clip_id, &[], 96_000),
        Err(AudioSlicingError::EmptySliceMarkers)
    ));

    let overlapping = vec![
        SliceMarker {
            id: SliceMarkerId::new(1).unwrap(),
            start_frame: 0,
            end_frame: 30_000,
            strength: 1.0,
            snapped_zero_crossing: true,
        },
        SliceMarker {
            id: SliceMarkerId::new(2).unwrap(),
            start_frame: 25_000,
            end_frame: 60_000,
            strength: 0.8,
            snapped_zero_crossing: true,
        },
    ];
    assert!(matches!(
        validate_slice_markers(clip_id, &overlapping, 96_000),
        Err(AudioSlicingError::SliceMarkersNotMonotonic { .. })
    ));

    let oob = vec![SliceMarker {
        id: SliceMarkerId::new(1).unwrap(),
        start_frame: 0,
        end_frame: 96_001,
        strength: 1.0,
        snapped_zero_crossing: true,
    }];
    assert!(matches!(
        validate_slice_markers(clip_id, &oob, 96_000),
        Err(AudioSlicingError::SliceMarkerExceedsAsset { .. })
    ));

    let mut spec = SliceToDrumPadSpec::with_defaults(TrackId::new(2), non_empty("Sliced Kit"));
    spec.choke_group = Some(ChokeGroupId::new(1).unwrap());
    assert_eq!(spec.base_midi_key, DEFAULT_DRUM_PAD_BASE_MIDI_KEY);
    assert_eq!(usize::from(spec.max_pads), MAX_DRUM_PAD_SLICES);
    validate_slice_to_drum_pad_spec(&spec).unwrap();

    spec.base_midi_key = 100;
    spec.max_pads = 32;
    assert!(matches!(
        validate_slice_to_drum_pad_spec(&spec),
        Err(AudioSlicingError::InvalidDrumPadBaseKey { .. })
    ));

    let regions = vec![
        SlicedAudioRegion {
            start_frame: 0,
            end_frame: 10_000,
            fade_in_frames: 64,
            fade_out_frames: 64,
            peak_db: -3.0,
        },
        SlicedAudioRegion {
            start_frame: 20_000,
            end_frame: 40_000,
            fade_in_frames: 64,
            fade_out_frames: 64,
            peak_db: -1.5,
        },
    ];
    validate_sliced_audio_regions(&regions, 96_000).unwrap();
}

#[test]
fn commands_undo_redo_frozen_protection_and_persistence_roundtrip() {
    let reg = registry();
    let (mut project, track_id, clip_id, asset_id) = build_fixture_project();
    let mut history = AudioSlicingHistory::new();
    let mut snapshots = vec![project.clone()];

    let plan = sample_plan(clip_id, asset_id);
    let strip_cfg = StripSilenceConfig {
        open_threshold_db: -30.0,
        close_threshold_db: -45.0,
        ..StripSilenceConfig::default()
    };

    let commands = vec![
        AudioSlicingCommand::UpsertSlicePlan {
            track_id,
            plan: plan.clone(),
        },
        AudioSlicingCommand::SetStripSilenceConfig {
            track_id,
            clip_id,
            config: strip_cfg,
        },
        AudioSlicingCommand::ClearStripSilenceConfig { track_id, clip_id },
        AudioSlicingCommand::RemoveSlicePlan { track_id, clip_id },
    ];

    for cmd in &commands {
        history.apply(&mut project, cmd).unwrap();
        snapshots.push(project.clone());
    }

    assert!(clip_slice_plan(&project, clip_id).unwrap().is_none());
    assert!(
        !project
            .extra_fields
            .contains_key(AUDIO_SLICING_EXTENSION_KEY)
    );

    for step in (0..commands.len()).rev() {
        history.undo(&mut project).unwrap().unwrap();
        assert_eq!(project, snapshots[step]);
    }
    assert!(!history.can_undo());

    for expected in snapshots.iter().skip(1) {
        history.redo(&mut project).unwrap().unwrap();
        assert_eq!(project, *expected);
    }

    let record = apply_audio_slicing_command(
        &mut project,
        &AudioSlicingCommand::UpsertSlicePlan { track_id, plan },
    )
    .unwrap();
    let encoded = encode_json(&project).unwrap();
    let decoded = decode_json(&encoded, &reg).unwrap();
    assert_eq!(decoded.project, project);
    let loaded = load_project_audio_slicing(&decoded.project).unwrap();
    validate_project_audio_slicing(&decoded.project, &loaded).unwrap();
    assert_eq!(loaded.plans.len(), 1);

    project.tracks.get_mut(&track_id).unwrap().freeze_state =
        TrackFreezeState::Frozen(FreezeAssetMeta {
            asset_id,
            sha256_hex: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
                .to_string(),
            sample_rate: 48_000,
            channels: 2,
            frame_count: 96_000,
            tail_frames: 0,
            source_revision: project.revision.get(),
        });
    assert!(matches!(
        undo_audio_slicing_record(&mut project, &record),
        Err(AudioSlicingError::TrackFrozenWriteProtected(id)) if id == track_id
    ));
    assert!(matches!(
        redo_audio_slicing_record(&mut project, &record),
        Err(AudioSlicingError::TrackFrozenWriteProtected(id)) if id == track_id
    ));

    project.tracks.get_mut(&track_id).unwrap().freeze_state = TrackFreezeState::Unfrozen;
    store_project_audio_slicing(&mut project, &ProjectAudioSlicingState::default()).unwrap();
    assert!(
        !project
            .extra_fields
            .contains_key(AUDIO_SLICING_EXTENSION_KEY)
    );
}
