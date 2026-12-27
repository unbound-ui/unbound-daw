use std::collections::BTreeMap;

use unbound_daw_core::acoustic::{
    AcousticGateProfile, AcousticGateVerdict, AcousticReport, BandEnergies, DetailedAcousticReport,
    GateVerdictStatus, SpectralBandProfile,
};
use unbound_daw_core::audio_clip::{
    AudioAssetRef, AudioClip, AudioFadeCurve, WAVEFORM_PYRAMID_BUCKET_SIZES, WaveformPeakBucket,
    WaveformPeakLevel, WaveformPeaks,
};
use unbound_daw_core::audio_to_patch::AudioToPatchCandidateView;
use unbound_daw_core::automix::{
    AutoMixAdjustmentScope, AutoMixCandidateView, AutoMixConfigError, AutoMixMaskingFinding,
    AutoMixProgress, AutoMixSessionSnapshot, AutoMixStage, AutoMixTarget, AutoMixTrackAdjustment,
    AutoMixTrackRole, AutoMixTrackStemSummary, SpectralBandKind,
};
use unbound_daw_core::bus::{
    Actor, BusError, Command, HistoryConfig, Transaction, TransactionBus, collect_affected_entities,
};
use unbound_daw_core::diff::{GhostChangeKind, build_diff_overlay_snapshot};
use unbound_daw_core::id::{
    AudioAssetId, AudioClipId, AutoMixSessionId, BusId, ClipId, IdAllocator, NoteId, PatchNodeId,
    PreviewSessionId, ProjectRevision, SendId, TrackId, TransactionId,
};
use unbound_daw_core::midi_record::{
    CountInBars, MidiInputDeviceSelection, MidiPortDescriptor, MidiQuantizeGrid, MidiRecordError,
    MidiRecordMode, MidiRecordSessionState, MidiRecordingSnapshot, RecordedMidiNote,
    TrackRecordArm, quantize_recorded_notes,
};
use unbound_daw_core::model::{
    BusKind, BusSend, BusTarget, GainDb, MidiPitch, MidiVelocity, ModelError, Pan, Project, SendTap,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NodeSpec, NonEmptyString, ParamKey, ParamSpec, ParamValue, PatchEdge,
    PatchGraph, PatchNode, PortDirection, PortKind, PortName, PortRef, PortSpec,
    StaticNodeRegistry,
};
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TickRange, TimeSignature, Timebase,
};

fn test_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();

    let mut eq_params = BTreeMap::new();
    eq_params.insert(
        ParamKey::new("low_gain_db").unwrap(),
        ParamSpec::Float {
            min: FiniteF64::new(-18.0).unwrap(),
            max: FiniteF64::new(18.0).unwrap(),
            required: false,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("fx.parametric_eq").unwrap(),
        ports: vec![
            PortSpec {
                name: PortName::new("in").unwrap(),
                direction: PortDirection::Input,
                kind: PortKind::Audio,
            },
            PortSpec {
                name: PortName::new("out").unwrap(),
                direction: PortDirection::Output,
                kind: PortKind::Audio,
            },
        ],
        params: eq_params,
    });

    let mut lim_params = BTreeMap::new();
    lim_params.insert(
        ParamKey::new("threshold_db").unwrap(),
        ParamSpec::Float {
            min: FiniteF64::new(-24.0).unwrap(),
            max: FiniteF64::new(0.0).unwrap(),
            required: false,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("fx.soft_limiter").unwrap(),
        ports: vec![
            PortSpec {
                name: PortName::new("in").unwrap(),
                direction: PortDirection::Input,
                kind: PortKind::Audio,
            },
            PortSpec {
                name: PortName::new("out").unwrap(),
                direction: PortDirection::Output,
                kind: PortKind::Audio,
            },
        ],
        params: lim_params,
    });

    registry.register(NodeSpec {
        kind: NodeKindId::new("io.audio_out").unwrap(),
        ports: vec![PortSpec {
            name: PortName::new("in").unwrap(),
            direction: PortDirection::Input,
            kind: PortKind::Audio,
        }],
        params: BTreeMap::new(),
    });

    registry
}

fn minimal_output_patch(node_id: PatchNodeId) -> PatchGraph {
    let mut nodes = BTreeMap::new();
    nodes.insert(
        node_id,
        PatchNode {
            id: node_id,
            kind: NodeKindId::new("io.audio_out").unwrap(),
            params: BTreeMap::new(),
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    PatchGraph {
        nodes,
        edges: BTreeMap::new(),
        output_node: node_id,
        extra_fields: BTreeMap::new(),
    }
}

fn sample_detailed_report() -> DetailedAcousticReport {
    DetailedAcousticReport {
        core: AcousticReport {
            frame_count: 48_000,
            peak_abs: 0.5,
            peak_dbfs: -6.02,
            rms_abs: 0.14,
            rms_dbfs: -17.08,
            dc_offset_l: 0.0,
            dc_offset_r: 0.0,
            clip_sample_count: 0,
            nan_inf_count: 0,
            band_energies: BandEnergies {
                low_dbfs: -18.0,
                mid_dbfs: -16.0,
                high_dbfs: -20.0,
            },
            approx_lufs: -15.5,
            max_step_delta: 0.1,
        },
        sample_rate_hz: 48_000,
        integrated_lufs: -14.1,
        lufs_gated: true,
        true_peak_abs: 0.52,
        true_peak_dbtp: -5.68,
        clip_ratio: 0.0,
        spectral_bands: SpectralBandProfile {
            sub_bass_dbfs: -24.0,
            bass_dbfs: -18.0,
            low_mid_dbfs: -16.5,
            high_mid_dbfs: -17.5,
            presence_dbfs: -20.0,
            brilliance_dbfs: -25.0,
        },
        acoustic_features: None,
    }
}

#[test]
fn id_allocator_supports_e5_identifiers() {
    let mut alloc = IdAllocator::new();
    let asset_id: AudioAssetId = alloc.allocate_audio_asset().unwrap();
    let clip_id: AudioClipId = alloc.allocate_audio_clip().unwrap();
    let session_id: AutoMixSessionId = alloc.allocate_automix_session().unwrap();
    assert_eq!(asset_id.get(), 1);
    assert_eq!(clip_id.get(), 2);
    assert_eq!(session_id.get(), 3);
    assert_eq!(alloc.peek_next(), 4);
}

#[test]
fn midi_record_contracts_quantize_and_roundtrip() {
    assert_eq!(MidiQuantizeGrid::Off.step_ticks(), None);
    assert_eq!(MidiQuantizeGrid::Quarter.step_ticks(), Some(PPQ));
    assert_eq!(MidiQuantizeGrid::Eighth.step_ticks(), Some(480));
    assert_eq!(MidiQuantizeGrid::Sixteenth.step_ticks(), Some(240));
    assert_eq!(MidiQuantizeGrid::ThirtySecond.step_ticks(), Some(120));
    assert_eq!(MidiQuantizeGrid::TripletEighth.step_ticks(), Some(320));

    assert_eq!(CountInBars::default().get(), 1);
    assert_eq!(CountInBars::new(4).unwrap().get(), 4);
    assert_eq!(
        CountInBars::new(5).unwrap_err(),
        MidiRecordError::InvalidCountInBars(5)
    );
    assert!(serde_json::from_str::<CountInBars>("5").is_err());

    let port = MidiPortDescriptor {
        port_id: NonEmptyString::new("virtual:loopback-0").unwrap(),
        name: NonEmptyString::new("Virtual MIDI Loopback 1").unwrap(),
        is_virtual: true,
        connected: true,
    };
    assert_eq!(port.display_name(), "Virtual MIDI Loopback 1");
    assert!(port.is_virtual_loopback());

    let snapshot = MidiRecordingSnapshot {
        selected_device: MidiInputDeviceSelection::VirtualLoopback,
        active_port: Some(port.clone()),
        available_ports: vec![port],
        state: MidiRecordSessionState::Recording {
            start_tick: Tick::new(960),
            active_note_count: 1,
            recorded_note_count: 3,
        },
        mode: MidiRecordMode::Overdub,
        quantize: MidiQuantizeGrid::Sixteenth,
        count_in_bars: CountInBars::new(2).unwrap(),
        count_in_remaining_beats: 0,
        count_in_total_beats: 8,
        input_pulse_counter: 12,
        active_note_count: 1,
        recorded_note_count: 3,
    };
    assert!(snapshot.is_recording());
    assert!(!snapshot.is_counting_in());
    let json = serde_json::to_string(&snapshot).unwrap();
    let decoded: MidiRecordingSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, snapshot);

    let take_range = TickRange::new(Tick::new(0), Tick::new(960)).unwrap();
    let raw_notes = vec![RecordedMidiNote {
        abs_start_tick: Tick::new(230),
        duration: TickDuration::new(250).unwrap(),
        pitch: MidiPitch::new(60).unwrap(),
        velocity: MidiVelocity::new(100).unwrap(),
    }];
    let quantized = quantize_recorded_notes(&raw_notes, MidiQuantizeGrid::Sixteenth, take_range);
    assert_eq!(quantized.len(), 1);
    assert_eq!(quantized[0].abs_start_tick, Tick::new(240));
    assert_eq!(quantized[0].duration, TickDuration::new(250).unwrap());

    let invalid_arm = TrackRecordArm {
        armed: true,
        monitor_input: true,
        input_channel: Some(16),
        input_device: MidiInputDeviceSelection::None,
    };
    assert_eq!(
        invalid_arm.validate().unwrap_err(),
        ModelError::InvalidInputMidiChannel(16)
    );
}

#[test]
fn audio_clip_waveform_peaks_and_validation() {
    assert_eq!(WAVEFORM_PYRAMID_BUCKET_SIZES, [64, 256, 1024, 4096]);

    let asset = AudioAssetRef {
        id: AudioAssetId::new(10),
        name: NonEmptyString::new("vocal_take.wav").unwrap(),
        relative_path: "audio/vocal_take.wav".to_string(),
        sample_rate_hz: 48_000,
        channels: 2,
        frame_count: 96_000,
        content_fnv1a_64: 0x1234_5678,
        extra_fields: BTreeMap::new(),
    };
    assert!(asset.validate().is_ok());

    let mut bad_asset = asset.clone();
    bad_asset.frame_count = 0;
    assert!(matches!(
        bad_asset.validate(),
        Err(ModelError::InvalidAudioAssetMeta { .. })
    ));

    let clip = AudioClip {
        id: AudioClipId::new(11),
        asset_id: asset.id,
        name: NonEmptyString::new("Chorus Vocal").unwrap(),
        start: Tick::new(0),
        duration: TickDuration::new(1_920).unwrap(),
        source_offset_frames: 1_024,
        gain_db: GainDb::new(-3.0).unwrap(),
        fade_in_ticks: 240,
        fade_out_ticks: 480,
        fade_curve: AudioFadeCurve::EqualPower,
        muted: false,
        stretch_mode: Default::default(),
        stretch_ratio_milli: Default::default(),
        source_bpm_milli: None,
        extra_fields: BTreeMap::new(),
    };
    assert!(clip.validate(&asset).is_ok());

    let mut bad_fades = clip.clone();
    bad_fades.fade_in_ticks = 1_500;
    bad_fades.fade_out_ticks = 500;
    assert!(matches!(
        bad_fades.validate(&asset),
        Err(ModelError::InvalidAudioClipFades { .. })
    ));

    let mut bad_offset = clip.clone();
    bad_offset.source_offset_frames = 96_000;
    assert!(matches!(
        bad_offset.validate(&asset),
        Err(ModelError::AudioClipSourceOffsetOutOfBounds { .. })
    ));

    let bucket = WaveformPeakBucket {
        min_l: -0.4,
        max_l: 0.6,
        min_r: -0.8,
        max_r: 0.3,
    };
    assert_eq!(bucket.mono_min_max(), (-0.8, 0.6));

    let peaks = WaveformPeaks {
        source_sample_rate_hz: 48_000,
        source_frame_count: 128,
        channels: 2,
        levels: vec![WaveformPeakLevel {
            frames_per_bucket: 64,
            buckets: vec![bucket, bucket],
        }],
    };
    assert!(!peaks.is_empty());
}

#[test]
fn automix_contracts_validate_and_roundtrip() {
    let default_target = AutoMixTarget::default();
    assert!(default_target.validate().is_ok());

    let mut bad_lufs = default_target.clone();
    bad_lufs.target_integrated_lufs = f64::NAN;
    assert!(matches!(
        bad_lufs.validate(),
        Err(AutoMixConfigError::InvalidTargetIntegratedLufs(_))
    ));

    let mut bad_peak = default_target.clone();
    bad_peak.max_true_peak_dbtp = 0.0;
    assert!(matches!(
        bad_peak.validate(),
        Err(AutoMixConfigError::InvalidMaxTruePeakDbtp(_))
    ));

    let mut bad_weight = default_target.clone();
    bad_weight.masking_penalty_weight = -0.1;
    assert!(matches!(
        bad_weight.validate(),
        Err(AutoMixConfigError::InvalidWeight {
            field: "masking_penalty_weight",
            ..
        })
    ));

    let report = sample_detailed_report();
    let verdict = AcousticGateVerdict {
        profile: AcousticGateProfile::CleanMix,
        status: GateVerdictStatus::Pass,
        findings: Vec::new(),
    };
    let finding = AutoMixMaskingFinding {
        track_a: TrackId::new(1),
        track_b: TrackId::new(2),
        band: SpectralBandKind::LowMid,
        severity: 0.62,
        overlap_db: 1.5,
        track_a_energy_dbfs: -16.0,
        track_b_energy_dbfs: -17.5,
    };
    let adjustment = AutoMixTrackAdjustment {
        scope: AutoMixAdjustmentScope::TrackGain,
        track_id: Some(TrackId::new(1)),
        bus_id: None,
        send_id: None,
        node_id: None,
        param_key: "gain_db".to_string(),
        before: ParamValue::Float(FiniteF64::new(0.0).unwrap()),
        after: ParamValue::Float(FiniteF64::new(-2.5).unwrap()),
        reason_code: "loudness_balance".to_string(),
    };
    let candidate = AutoMixCandidateView {
        candidate_index: 0,
        iteration: 2,
        loss: 0.18,
        baseline_loss: 0.72,
        improvement_ratio: 0.75,
        confidence: 0.84,
        total_masking_score: 0.4,
        baseline_masking_score: 1.1,
        gate_status: GateVerdictStatus::Pass,
        feasible: true,
        adjustments: vec![adjustment],
        masking_findings: vec![finding.clone()],
        report,
        verdict,
    };
    let snapshot = AutoMixSessionSnapshot {
        session_id: AutoMixSessionId::new(9),
        base_revision: ProjectRevision::new(4),
        stage: AutoMixStage::ReadyForReview,
        target: default_target,
        active_slot: Some(PreviewSlot::CandidateB),
        preview_session_id: Some(PreviewSessionId::new(7)),
        progress: AutoMixProgress {
            completed_iterations: 4,
            max_iterations: 20,
            elapsed_render_secs: 1.25,
            max_total_render_secs: 90.0,
            current_loss: Some(0.18),
            best_loss: Some(0.18),
            best_confidence: Some(0.84),
        },
        baseline_report: Some(report),
        baseline_masking_findings: vec![finding],
        track_stems: vec![AutoMixTrackStemSummary {
            track_id: TrackId::new(1),
            role: AutoMixTrackRole::Lead,
            integrated_lufs: -15.0,
            spectral_bands: report.spectral_bands,
        }],
        best_candidate: Some(candidate.clone()),
        candidates: vec![candidate],
        diff_overlay: None,
        stop_reason: Some("converged".to_string()),
        error_code: None,
        error_message: None,
        applied_revision: None,
        rolled_back_to_revision: None,
    };

    let json = serde_json::to_string(&snapshot).unwrap();
    let decoded: AutoMixSessionSnapshot = serde_json::from_str(&json).unwrap();
    assert_eq!(decoded, snapshot);
}

#[test]
fn audio_to_patch_candidate_view_backward_compatible_json() {
    let report = sample_detailed_report();
    let verdict = AcousticGateVerdict {
        profile: AcousticGateProfile::CleanMix,
        status: GateVerdictStatus::Pass,
        findings: Vec::new(),
    };
    let legacy_json = serde_json::json!({
        "candidate_index": 0,
        "iteration": 1,
        "distance": 0.25,
        "baseline_distance": 0.80,
        "improvement_ratio": 0.6875,
        "confidence": 0.8,
        "gate_status": "pass",
        "feasible": true,
        "param_changes": [],
        "report": report,
        "verdict": verdict
    });
    let decoded: AudioToPatchCandidateView = serde_json::from_value(legacy_json).unwrap();
    assert!(decoded.reference_band_levels.is_empty());
    assert!(decoded.candidate_band_levels.is_empty());
    assert_eq!(decoded.pitch_match_pct, None);
    assert_eq!(decoded.brightness_match_pct, None);
    assert_eq!(decoded.loudness_match_pct, None);
}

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

#[test]
fn diff_overlay_snapshot_covers_multitrack_automix_changes() {
    let registry = test_registry();
    let project = Project::new(
        NonEmptyString::new("AutoMix Diff Test").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let mut bus = TransactionBus::new(project, HistoryConfig::new(16).unwrap(), &registry).unwrap();

    let bus_id = BusId::new(100);
    let bus_out = PatchNodeId::new(101);
    let track1 = TrackId::new(10);
    let eq_node = PatchNodeId::new(11);
    let track1_out = PatchNodeId::new(12);
    let send_id = SendId::new(13);
    let master_lim = PatchNodeId::new(200);
    let master_out = PatchNodeId::new(201);

    let mut eq_params = BTreeMap::new();
    eq_params.insert(
        ParamKey::new("low_gain_db").unwrap(),
        ParamValue::Float(FiniteF64::new(0.0).unwrap()),
    );
    let mut track1_nodes = BTreeMap::new();
    track1_nodes.insert(
        eq_node,
        PatchNode {
            id: eq_node,
            kind: NodeKindId::new("fx.parametric_eq").unwrap(),
            params: eq_params,
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    track1_nodes.insert(
        track1_out,
        PatchNode {
            id: track1_out,
            kind: NodeKindId::new("io.audio_out").unwrap(),
            params: BTreeMap::new(),
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    let mut track1_edges = BTreeMap::new();
    track1_edges.insert(
        unbound_daw_core::id::PatchEdgeId::new(14),
        PatchEdge {
            id: unbound_daw_core::id::PatchEdgeId::new(14),
            from: PortRef {
                node_id: eq_node,
                port: PortName::new("out").unwrap(),
            },
            to: PortRef {
                node_id: track1_out,
                port: PortName::new("in").unwrap(),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    let track1_patch = PatchGraph {
        nodes: track1_nodes,
        edges: track1_edges,
        output_node: track1_out,
        extra_fields: BTreeMap::new(),
    };

    let mut lim_params = BTreeMap::new();
    lim_params.insert(
        ParamKey::new("threshold_db").unwrap(),
        ParamValue::Float(FiniteF64::new(-1.0).unwrap()),
    );
    let mut master_nodes = BTreeMap::new();
    master_nodes.insert(
        master_lim,
        PatchNode {
            id: master_lim,
            kind: NodeKindId::new("fx.soft_limiter").unwrap(),
            params: lim_params,
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    master_nodes.insert(
        master_out,
        PatchNode {
            id: master_out,
            kind: NodeKindId::new("io.audio_out").unwrap(),
            params: BTreeMap::new(),
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    let mut master_edges = BTreeMap::new();
    master_edges.insert(
        unbound_daw_core::id::PatchEdgeId::new(202),
        PatchEdge {
            id: unbound_daw_core::id::PatchEdgeId::new(202),
            from: PortRef {
                node_id: master_lim,
                port: PortName::new("out").unwrap(),
            },
            to: PortRef {
                node_id: master_out,
                port: PortName::new("in").unwrap(),
            },
            extra_fields: BTreeMap::new(),
        },
    );
    let master_fx = PatchGraph {
        nodes: master_nodes,
        edges: master_edges,
        output_node: master_out,
        extra_fields: BTreeMap::new(),
    };

    bus.dispatch(
        Transaction {
            id: TransactionId::new(1),
            actor: Actor::Human,
            label: NonEmptyString::new("setup mix").unwrap(),
            commands: vec![
                Command::AddBus {
                    bus_id,
                    name: NonEmptyString::new("Reverb Return").unwrap(),
                    kind: BusKind::Return,
                    gain_db: GainDb::new(0.0).unwrap(),
                    pan: Pan::new(0.0).unwrap(),
                    output_target: BusTarget::Master,
                    fx_chain: minimal_output_patch(bus_out),
                },
                Command::AddTrack {
                    track_id: track1,
                    name: NonEmptyString::new("Lead").unwrap(),
                    gain_db: GainDb::new(0.0).unwrap(),
                    pan: Pan::new(0.0).unwrap(),
                    patch: track1_patch,
                },
                Command::UpsertTrackSend {
                    track_id: track1,
                    send: BusSend {
                        id: send_id,
                        target_bus: bus_id,
                        gain_db: GainDb::new(-6.0).unwrap(),
                        tap: SendTap::PostFader,
                        enabled: true,
                        extra_fields: BTreeMap::new(),
                    },
                },
                Command::ReplaceMasterFx {
                    master_fx: Some(master_fx),
                },
            ],
        },
        &registry,
    )
    .unwrap();

    let before = bus.snapshot();
    bus.dispatch(
        Transaction {
            id: TransactionId::new(2),
            actor: Actor::Agent,
            label: NonEmptyString::new("automix candidate").unwrap(),
            commands: vec![
                Command::SetTrackParams {
                    track_id: track1,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(GainDb::new(-2.5).unwrap()),
                    pan: None,
                },
                Command::SetPatchNodeParam {
                    track_id: track1,
                    node_id: eq_node,
                    key: ParamKey::new("low_gain_db").unwrap(),
                    value: ParamValue::Float(FiniteF64::new(-3.0).unwrap()),
                },
                Command::UpsertTrackSend {
                    track_id: track1,
                    send: BusSend {
                        id: send_id,
                        target_bus: bus_id,
                        gain_db: GainDb::new(-9.0).unwrap(),
                        tap: SendTap::PostFader,
                        enabled: true,
                        extra_fields: BTreeMap::new(),
                    },
                },
                Command::SetMasterFxParam {
                    node_id: master_lim,
                    key: ParamKey::new("threshold_db").unwrap(),
                    value: ParamValue::Float(FiniteF64::new(-2.0).unwrap()),
                },
            ],
        },
        &registry,
    )
    .unwrap();

    let after = bus.snapshot();
    let overlay = build_diff_overlay_snapshot(
        &before,
        &after,
        Some(PreviewSessionId::new(300)),
        Some(PreviewSlot::CandidateB),
    );
    assert!(overlay.param_overlays.iter().any(|p| {
        p.scope == "track" && p.path == "gain_db" && p.change == GhostChangeKind::Modified
    }));
    assert!(overlay.param_overlays.iter().any(|p| {
        p.scope == "track_patch"
            && p.node_id == Some(eq_node)
            && p.path == "low_gain_db"
            && p.change == GhostChangeKind::Modified
    }));
    assert!(overlay.param_overlays.iter().any(|p| {
        p.scope == "send" && p.path == "gain_db" && p.change == GhostChangeKind::Modified
    }));
    assert!(overlay.param_overlays.iter().any(|p| {
        p.scope == "master_fx"
            && p.node_id == Some(master_lim)
            && p.path == "threshold_db"
            && p.change == GhostChangeKind::Modified
    }));
}
