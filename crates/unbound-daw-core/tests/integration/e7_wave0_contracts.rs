use std::collections::BTreeMap;

use unbound_daw_core::{
    AcousticDelta, Actor, ArrangementAction, ArrangementError, ArrangementProposalDiff,
    ArrangementTrackSuggestion, AudioAssetId, AudioAssetRef, AudioClip, AudioClipId,
    AudioFadeCurve, AudioStretchMode, AutoMixTrackRole, BandEnergies, BandEnergyDeltas, BeatUnit,
    BpmMilli, BusError, Command, ExportAcousticSummary, FiniteF64, GainDb, GateFinding,
    GateFindingSeverity, GateVerdictStatus, HistoryConfig, MAX_BPM_MILLI,
    MAX_MASTERING_TRUE_PEAK_CEILING_DBTP, MasteringParamChange, MasteringProposalDiff,
    MasteringStageProposal, NodeKindId, NodeSpec, NonEmptyString, PPQ, Pan, ParamValue, PatchGraph,
    PatchNode, PatchNodeId, PortDirection, PortKind, PortName, PortSpec, Project, ProjectRevision,
    ProposalAbPreviewMetrics, ProposalId, ProposalKind, ProposalStatus, ReferenceAcousticProfile,
    ReferenceSectionEnvelope, SpectralBandKind, SpectralBandProfile, StaticNodeRegistry,
    StretchRatioMilli, TEMPO_WRITE_MAX_BPM_MILLI, TEMPO_WRITE_MIN_BPM_MILLI,
    TIME_SIGNATURE_ALLOWED_DENOMINATORS, TIME_SIGNATURE_MAX_NUMERATOR,
    TIME_SIGNATURE_MIN_NUMERATOR, TempoCurve, TempoMap, TempoMapWriteDiff, TempoMapWriteSummary,
    TempoPoint, TempoWriteError, TempoWriteOp, Tick, TickDuration, TimeSignature,
    TimeSignaturePoint, TimeSignatureWriteOp, Timebase, TrackId, Transaction, TransactionBus,
    TransactionId, apply_tempo_ops_to_project, apply_tempo_write_batch, apply_tempo_write_op,
    apply_time_signature_write_op, collect_affected_entities, validate_write_bpm,
    validate_write_time_signature,
};

fn bpm(milli: u32) -> BpmMilli {
    BpmMilli::new(milli).unwrap()
}

fn ts(num: u8, unit: BeatUnit) -> TimeSignature {
    TimeSignature::new(num, unit).unwrap()
}

fn ne(s: &str) -> NonEmptyString {
    NonEmptyString::new(s).unwrap()
}

fn base_project() -> Project {
    Project::new(
        ne("E7 Wave 0 Test"),
        Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter)),
    )
}

fn build_registry_and_patch(node_id: PatchNodeId) -> (StaticNodeRegistry, PatchGraph) {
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

fn roundtrip<T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug>(
    val: &T,
) {
    let encoded = serde_json::to_string(val).unwrap();
    let decoded: T = serde_json::from_str(&encoded).unwrap();
    assert_eq!(&decoded, val);
}

fn sample_audio_clip(asset_id: AudioAssetId, clip_id: AudioClipId) -> AudioClip {
    AudioClip {
        id: clip_id,
        asset_id,
        name: ne("Loop Clip"),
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
fn stretch_mode_constants_and_beat_unit_denominators() {
    assert_eq!(TEMPO_WRITE_MIN_BPM_MILLI, 20_000);
    assert_eq!(TEMPO_WRITE_MAX_BPM_MILLI, 300_000);
    assert_eq!(MAX_BPM_MILLI, 400_000);
    assert_eq!(TIME_SIGNATURE_MIN_NUMERATOR, 1);
    assert_eq!(TIME_SIGNATURE_MAX_NUMERATOR, 32);
    assert_eq!(TIME_SIGNATURE_ALLOWED_DENOMINATORS, [1, 2, 4, 8, 16, 32]);

    let pv_json = serde_json::to_string(&AudioStretchMode::TransientPhaseVocoder).unwrap();
    assert_eq!(pv_json, "\"transient_phase_vocoder\"");
    roundtrip(&AudioStretchMode::Off);
    roundtrip(&AudioStretchMode::Wsola);
    roundtrip(&AudioStretchMode::TransientPhaseVocoder);

    for denom in TIME_SIGNATURE_ALLOWED_DENOMINATORS {
        let unit = BeatUnit::from_denominator(denom).unwrap();
        assert_eq!(unit.denominator(), denom);
        assert!(unit.ticks_per_beat() > 0);
    }
    assert!(BeatUnit::from_denominator(3).is_none());
    assert!(BeatUnit::from_denominator(64).is_none());
}

#[test]
fn tempo_write_ops_validation_diff_and_atomic_batch() {
    assert!(validate_write_bpm(bpm(20_000)).is_ok());
    assert!(validate_write_bpm(bpm(300_000)).is_ok());
    assert!(matches!(
        validate_write_bpm(bpm(300_001)),
        Err(TempoWriteError::BpmOutOfRange {
            bpm_milli: 300_001,
            ..
        })
    ));
    assert!(validate_write_time_signature(ts(1, BeatUnit::Whole)).is_ok());
    assert!(validate_write_time_signature(ts(32, BeatUnit::ThirtySecond)).is_ok());
    assert!(matches!(
        validate_write_time_signature(ts(33, BeatUnit::Quarter)),
        Err(TempoWriteError::TimeSignatureNumeratorOutOfRange { numerator: 33, .. })
    ));

    let initial = TempoMap::constant(Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter)));
    let op_upsert = TempoWriteOp::UpsertPoint {
        tick: Tick::new(PPQ * 4),
        bpm_milli: bpm(140_000),
        curve: TempoCurve::Linear,
    };
    let roundtrip: TempoWriteOp =
        serde_json::from_str(&serde_json::to_string(&op_upsert).unwrap()).unwrap();
    assert_eq!(roundtrip, op_upsert);

    let (after_upsert, diff) = apply_tempo_write_op(&initial, &op_upsert).unwrap();
    assert!(!diff.is_empty());
    assert_eq!(diff.tempo_points_added.len(), 1);
    let inv = diff.inverse();
    assert_eq!(inv.before, after_upsert);
    assert_eq!(inv.after, initial);
    assert_eq!(
        apply_tempo_write_op(
            &after_upsert,
            &TempoWriteOp::RemovePoint { tick: Tick::ZERO }
        ),
        Err(TempoWriteError::CannotRemoveInitialPoint)
    );

    let (after_curve, _) = apply_tempo_write_op(
        &after_upsert,
        &TempoWriteOp::SetCurve {
            tick: Tick::ZERO,
            curve: TempoCurve::Linear,
        },
    )
    .unwrap();
    assert_eq!(after_curve.tempo_points[0].curve, TempoCurve::Linear);

    let (after_smooth, _) = apply_tempo_write_op(
        &after_curve,
        &TempoWriteOp::SmoothRange {
            start_tick: Tick::ZERO,
            end_tick: Tick::new(PPQ * 8),
            start_bpm_milli: bpm(100_000),
            end_bpm_milli: bpm(160_000),
        },
    )
    .unwrap();
    assert_eq!(after_smooth.tempo_points.len(), 2);
    assert_eq!(after_smooth.tempo_points[1].tick, Tick::new(PPQ * 8));

    let bad_range = TempoWriteOp::SmoothRange {
        start_tick: Tick::new(PPQ * 4),
        end_tick: Tick::new(PPQ * 4),
        start_bpm_milli: bpm(100_000),
        end_bpm_milli: bpm(120_000),
    };
    assert!(matches!(
        apply_tempo_write_op(&after_smooth, &bad_range),
        Err(TempoWriteError::InvalidTickRange { .. })
    ));

    let mut project = base_project();
    let before = project.clone();
    let bad_batch = apply_tempo_ops_to_project(
        &mut project,
        &[
            TempoWriteOp::UpsertPoint {
                tick: Tick::new(PPQ * 4),
                bpm_milli: bpm(135_000),
                curve: TempoCurve::Step,
            },
            TempoWriteOp::RemovePoint { tick: Tick::ZERO },
        ],
        &[],
    );
    assert_eq!(bad_batch, Err(TempoWriteError::CannotRemoveInitialPoint));
    assert_eq!(project, before);
}

#[test]
fn time_signature_write_ops_bar_alignment_and_summary() {
    let initial = TempoMap::constant(Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter)));
    let (after_bar2, diff) = apply_time_signature_write_op(
        &initial,
        &TimeSignatureWriteOp::UpsertAtBar {
            bar: 2,
            time_signature: ts(3, BeatUnit::Quarter),
        },
    )
    .unwrap();
    assert_eq!(diff.time_signatures_added.len(), 1);
    assert_eq!(after_bar2.time_signature_points[1].tick, Tick::new(PPQ * 4));

    assert_eq!(
        apply_time_signature_write_op(
            &after_bar2,
            &TimeSignatureWriteOp::UpsertAtBar {
                bar: 0,
                time_signature: ts(3, BeatUnit::Quarter),
            },
        ),
        Err(TempoWriteError::InvalidBarNumber(0))
    );
    assert_eq!(
        apply_time_signature_write_op(
            &after_bar2,
            &TimeSignatureWriteOp::RemovePoint { tick: Tick::ZERO },
        ),
        Err(TempoWriteError::CannotRemoveInitialPoint)
    );
    assert!(matches!(
        apply_time_signature_write_op(
            &after_bar2,
            &TimeSignatureWriteOp::UpsertPoint {
                tick: Tick::new(PPQ),
                time_signature: ts(6, BeatUnit::Eighth),
            },
        ),
        Err(TempoWriteError::UnalignedBarBoundary { .. })
    ));

    let (with_bar3, _) = apply_time_signature_write_op(
        &after_bar2,
        &TimeSignatureWriteOp::UpsertAtBar {
            bar: 3,
            time_signature: ts(5, BeatUnit::Eighth),
        },
    )
    .unwrap();
    assert!(matches!(
        apply_time_signature_write_op(
            &with_bar3,
            &TimeSignatureWriteOp::RemovePoint {
                tick: Tick::new(PPQ * 4),
            },
        ),
        Err(TempoWriteError::DownstreamBarAlignmentConflict { .. })
    ));

    let (replaced, rep_diff) = apply_tempo_write_batch(
        &initial,
        &[TempoWriteOp::ReplaceAll {
            points: vec![
                TempoPoint {
                    tick: Tick::ZERO,
                    bpm_milli: bpm(95_000),
                    curve: TempoCurve::Step,
                },
                TempoPoint {
                    tick: Tick::new(PPQ * 4),
                    bpm_milli: bpm(150_000),
                    curve: TempoCurve::Linear,
                },
            ],
        }],
        &[TimeSignatureWriteOp::ReplaceAll {
            points: vec![
                TimeSignaturePoint {
                    tick: Tick::ZERO,
                    time_signature: ts(4, BeatUnit::Quarter),
                },
                TimeSignaturePoint {
                    tick: Tick::new(PPQ * 4),
                    time_signature: ts(7, BeatUnit::ThirtySecond),
                },
            ],
        }],
    )
    .unwrap();
    assert!(!rep_diff.is_empty());
    assert_eq!(replaced.tempo_points.len(), 2);
    assert_eq!(replaced.time_signature_points.len(), 2);

    let mut project = base_project();
    apply_tempo_ops_to_project(
        &mut project,
        &[TempoWriteOp::UpsertPoint {
            tick: Tick::new(PPQ * 4),
            bpm_milli: bpm(145_000),
            curve: TempoCurve::Step,
        }],
        &[TimeSignatureWriteOp::UpsertAtBar {
            bar: 2,
            time_signature: ts(3, BeatUnit::Quarter),
        }],
    )
    .unwrap();
    let summary = TempoMapWriteSummary::from_project(&project);
    assert_eq!(summary.tempo_point_count, 2);
    assert_eq!(summary.time_signature_count, 2);
    assert_eq!(
        (summary.min_bpm_milli, summary.max_bpm_milli),
        (120_000, 145_000)
    );
    assert_eq!(summary.affected_audio_clip_count, 0);
}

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

#[test]
fn arrangement_and_mastering_proposal_contracts_and_ceiling_invariant() {
    assert_eq!(ProposalId::new(0), Err(ArrangementError::ZeroProposalId));
    let proposal_id = ProposalId::new(42).unwrap();
    assert_eq!(ProposalStatus::default(), ProposalStatus::Draft);
    assert_eq!(
        serde_json::to_string(&ProposalKind::Mastering).unwrap(),
        "\"mastering\""
    );

    let profile = ReferenceAcousticProfile {
        source_hash: "sha256:abcdef0123456789".to_string(),
        sample_rate_hz: 48_000,
        duration_secs: 180.5,
        integrated_lufs: -12.4,
        true_peak_dbtp: -1.2,
        lra_lu: 6.5,
        spectral_profile: SpectralBandProfile::silence(),
        sections: vec![ReferenceSectionEnvelope {
            start_bar: 1,
            end_bar: 9,
            rms_lufs: -14.0,
            crest_db: 9.5,
            band_energies: BandEnergies {
                low_dbfs: -18.0,
                mid_dbfs: -16.0,
                high_dbfs: -22.0,
            },
            density_score_milli: 640,
        }],
        estimated_bpm_milli: Some(124_000),
    };
    roundtrip(&profile);

    let arrangement = ArrangementProposalDiff {
        proposal_id,
        base_revision: ProjectRevision::new(3),
        reference_hash: profile.source_hash.clone(),
        suggestions: vec![ArrangementTrackSuggestion {
            track_id: TrackId::new(1),
            role: AutoMixTrackRole::Pad,
            actions: vec![
                ArrangementAction::AdjustTrackGainDb { delta_db: -2.0 },
                ArrangementAction::CarveSpectralBand {
                    band: SpectralBandKind::LowMid,
                    gain_delta_db: -1.5,
                },
            ],
            rationale: "clear low-mid space".to_string(),
        }],
        commands: Vec::new(),
        expected_band_deltas: BandEnergyDeltas {
            low_dbfs: -0.5,
            mid_dbfs: -1.2,
            high_dbfs: 0.2,
        },
        safety_findings: Vec::new(),
    };
    roundtrip(&arrangement);

    let mut mastering = MasteringProposalDiff {
        proposal_id,
        base_revision: ProjectRevision::new(3),
        reference_hash: profile.source_hash.clone(),
        stages: vec![MasteringStageProposal {
            stage_name: "Limiter".to_string(),
            node_kind: "fx.soft_limiter".to_string(),
            changes: vec![MasteringParamChange {
                param_key: "ceiling_db".to_string(),
                before: ParamValue::Float(FiniteF64::new(-0.3).unwrap()),
                after: ParamValue::Float(FiniteF64::new(-1.0).unwrap()),
            }],
            rationale: "enforce true peak ceiling".to_string(),
        }],
        commands: Vec::new(),
        target_lufs: -14.0,
        true_peak_ceiling_dbtp: MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
        safety_findings: vec![GateFinding {
            code: "TP_OK".to_string(),
            severity: GateFindingSeverity::Warning,
            metric: "true_peak_dbtp".to_string(),
            actual: -1.0,
            limit: -1.0,
            message: "within ceiling".to_string(),
        }],
    };
    assert!(mastering.validate().is_ok());
    mastering.true_peak_ceiling_dbtp = -0.9;
    assert!(matches!(
        mastering.validate(),
        Err(ArrangementError::InvalidTruePeakCeilingDbtp(_))
    ));
    mastering.true_peak_ceiling_dbtp = f64::NAN;
    assert!(matches!(
        mastering.validate(),
        Err(ArrangementError::InvalidTruePeakCeilingDbtp(_))
    ));

    let summary = ExportAcousticSummary {
        sample_rate_hz: 48_000,
        frame_count: 96_000,
        integrated_lufs: -14.0,
        lufs_gated: true,
        true_peak_dbtp: -1.1,
        sample_peak_dbfs: -1.2,
        rms_dbfs: -16.0,
        clip_sample_count: 0,
        nan_inf_count: 0,
        gate_status: GateVerdictStatus::Pass,
    };
    let preview = ProposalAbPreviewMetrics {
        proposal_id,
        baseline: summary,
        candidate: summary,
        delta: AcousticDelta {
            delta_integrated_lufs: 0.0,
            delta_true_peak_dbtp: 0.0,
            delta_rms_dbfs: 0.0,
            delta_clip_sample_count: 0,
            delta_band_energies: BandEnergyDeltas {
                low_dbfs: 0.0,
                mid_dbfs: 0.0,
                high_dbfs: 0.0,
            },
        },
        gate_passed: true,
        findings: Vec::new(),
    };
    roundtrip(&preview);
    let map = TempoMap::constant(Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter)));
    assert!(TempoMapWriteDiff::compute(map.clone(), map).is_empty());
}
