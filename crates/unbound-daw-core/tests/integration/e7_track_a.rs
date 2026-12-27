use std::collections::BTreeMap;

use unbound_daw_core::{
    Actor, AudioAssetId, AudioAssetRef, AudioClip, AudioClipId, AudioFadeCurve, AudioStretchMode,
    BeatUnit, BpmMilli, BusError, Command, GainDb, HistoryConfig, NodeKindId, NodeSpec,
    NonEmptyString, PPQ, Pan, PatchGraph, PatchNode, PatchNodeId, PortDirection, PortKind,
    PortName, PortSpec, Project, StaticNodeRegistry, StretchRatioMilli, TEMPO_WRITE_MAX_BPM_MILLI,
    TEMPO_WRITE_MIN_BPM_MILLI, TempoCurve, TempoMap, TempoMapWriteDiff, TempoPoint,
    TempoWriteError, TempoWriteOp, Tick, TickDuration, TimeSignature, TimeSignaturePoint,
    TimeSignatureWriteOp, Timebase, TrackId, Transaction, TransactionBus, TransactionId,
    apply_tempo_ops_to_project, apply_tempo_write_batch, apply_tempo_write_op,
    apply_time_signature_write_op, validate_write_bpm,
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

fn make_registry_and_patch(node_id: PatchNodeId) -> (StaticNodeRegistry, PatchGraph) {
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

#[test]
fn tempo_write_ops_full_lifecycle_boundaries_and_smooth_range() {
    assert!(validate_write_bpm(bpm(TEMPO_WRITE_MIN_BPM_MILLI)).is_ok());
    assert!(validate_write_bpm(bpm(TEMPO_WRITE_MAX_BPM_MILLI)).is_ok());
    assert_eq!(
        validate_write_bpm(bpm(TEMPO_WRITE_MAX_BPM_MILLI + 1)),
        Err(TempoWriteError::BpmOutOfRange {
            bpm_milli: 300_001,
            min_bpm_milli: 20_000,
            max_bpm_milli: 300_000,
        })
    );

    let initial = TempoMap::constant(Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter)));
    let (m1, d1) = apply_tempo_write_op(
        &initial,
        &TempoWriteOp::UpsertPoint {
            tick: Tick::new(PPQ * 2),
            bpm_milli: bpm(130_000),
            curve: TempoCurve::Step,
        },
    )
    .unwrap();
    assert_eq!(d1.tempo_points_added.len(), 1);
    assert!(d1.tempo_points_removed.is_empty());
    assert!(d1.tempo_points_modified.is_empty());

    let (m2, d2) = apply_tempo_write_op(
        &m1,
        &TempoWriteOp::UpsertPoint {
            tick: Tick::new(PPQ * 4),
            bpm_milli: bpm(150_000),
            curve: TempoCurve::Linear,
        },
    )
    .unwrap();
    assert_eq!(d2.tempo_points_added.len(), 1);

    let (m3, d3) = apply_tempo_write_op(
        &m2,
        &TempoWriteOp::SmoothRange {
            start_tick: Tick::ZERO,
            end_tick: Tick::new(PPQ * 4),
            start_bpm_milli: bpm(110_000),
            end_bpm_milli: bpm(160_000),
        },
    )
    .unwrap();
    assert_eq!(m3.tempo_points.len(), 2);
    assert_eq!(m3.tempo_points[0].bpm_milli, bpm(110_000));
    assert_eq!(m3.tempo_points[0].curve, TempoCurve::Linear);
    assert_eq!(m3.tempo_points[1].tick, Tick::new(PPQ * 4));
    assert_eq!(m3.tempo_points[1].bpm_milli, bpm(160_000));
    assert_eq!(m3.tempo_points[1].curve, TempoCurve::Linear);
    assert_eq!(d3.tempo_points_removed.len(), 1);
    assert_eq!(d3.tempo_points_removed[0].tick, Tick::new(PPQ * 2));
    assert_eq!(d3.tempo_points_modified.len(), 2);

    assert_eq!(
        apply_tempo_write_op(
            &m3,
            &TempoWriteOp::RemovePoint {
                tick: Tick::new(PPQ * 8),
            },
        ),
        Err(TempoWriteError::PointNotFound(Tick::new(PPQ * 8)))
    );
    assert_eq!(
        apply_tempo_write_op(
            &m3,
            &TempoWriteOp::SetCurve {
                tick: Tick::new(PPQ * 8),
                curve: TempoCurve::Step,
            },
        ),
        Err(TempoWriteError::PointNotFound(Tick::new(PPQ * 8)))
    );
    assert_eq!(
        apply_tempo_write_op(&m3, &TempoWriteOp::RemovePoint { tick: Tick::ZERO }),
        Err(TempoWriteError::CannotRemoveInitialPoint)
    );

    let (m4, d4) = apply_tempo_write_op(
        &m3,
        &TempoWriteOp::RemovePoint {
            tick: Tick::new(PPQ * 4),
        },
    )
    .unwrap();
    assert_eq!(m4.tempo_points.len(), 1);
    assert_eq!(d4.tempo_points_removed.len(), 1);

    let inv = d3.inverse();
    assert_eq!(inv.before, d3.after);
    assert_eq!(inv.after, d3.before);
    assert_eq!(inv.tempo_points_added, d3.tempo_points_removed);
    assert_eq!(inv.tempo_points_removed, d3.tempo_points_added);
    assert_eq!(
        inv.tempo_points_modified.len(),
        d3.tempo_points_modified.len()
    );
}

#[test]
fn time_signature_alignment_conflicts_and_project_timebase_sync() {
    let mut project = Project::new(
        ne("E7 Track A Tempo Sync"),
        Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter)),
    );

    let diff = apply_tempo_ops_to_project(
        &mut project,
        &[TempoWriteOp::UpsertPoint {
            tick: Tick::ZERO,
            bpm_milli: bpm(96_000),
            curve: TempoCurve::Step,
        }],
        &[
            TimeSignatureWriteOp::UpsertPoint {
                tick: Tick::ZERO,
                time_signature: ts(3, BeatUnit::Quarter),
            },
            TimeSignatureWriteOp::UpsertAtBar {
                bar: 3,
                time_signature: ts(6, BeatUnit::Eighth),
            },
        ],
    )
    .unwrap();

    assert!(!diff.is_empty());
    assert_eq!(project.timebase.bpm_milli(), bpm(96_000));
    assert_eq!(project.timebase.time_signature(), ts(3, BeatUnit::Quarter));
    let map = project.effective_tempo_map();
    assert_eq!(map.time_signature_points.len(), 2);
    assert_eq!(map.time_signature_points[1].tick, Tick::new(PPQ * 6));

    let conflict_err = apply_time_signature_write_op(
        &map,
        &TimeSignatureWriteOp::UpsertPoint {
            tick: Tick::ZERO,
            time_signature: ts(4, BeatUnit::Quarter),
        },
    )
    .unwrap_err();
    assert_eq!(
        conflict_err,
        TempoWriteError::DownstreamBarAlignmentConflict {
            conflict_tick: Tick::new(PPQ * 6),
        }
    );

    let unaligned_err = apply_time_signature_write_op(
        &map,
        &TimeSignatureWriteOp::UpsertPoint {
            tick: Tick::new(PPQ * 2),
            time_signature: ts(5, BeatUnit::Quarter),
        },
    )
    .unwrap_err();
    assert_eq!(
        unaligned_err,
        TempoWriteError::UnalignedBarBoundary {
            tick: Tick::new(PPQ * 2),
            expected_bar_ticks: PPQ * 3,
        }
    );

    let (after_remove, rem_diff) = apply_time_signature_write_op(
        &map,
        &TimeSignatureWriteOp::RemovePoint {
            tick: Tick::new(PPQ * 6),
        },
    )
    .unwrap();
    assert_eq!(after_remove.time_signature_points.len(), 1);
    assert_eq!(rem_diff.time_signatures_removed.len(), 1);

    let (replaced, rep_diff) = apply_tempo_write_batch(
        &after_remove,
        &[TempoWriteOp::ReplaceAll {
            points: vec![
                TempoPoint {
                    tick: Tick::ZERO,
                    bpm_milli: bpm(108_000),
                    curve: TempoCurve::Linear,
                },
                TempoPoint {
                    tick: Tick::new(PPQ * 8),
                    bpm_milli: bpm(132_000),
                    curve: TempoCurve::Step,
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
                    tick: Tick::new(PPQ * 8),
                    time_signature: ts(7, BeatUnit::Eighth),
                },
            ],
        }],
    )
    .unwrap();
    assert!(!rep_diff.is_empty());
    assert!(TempoMapWriteDiff::compute(replaced.clone(), replaced.clone()).is_empty());
}

#[test]
fn transaction_bus_rollback_preserves_state_on_tempo_write_failure() {
    let (registry, patch) = make_registry_and_patch(PatchNodeId::new(1));
    let project = Project::new(
        ne("E7 Rollback Test"),
        Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter)),
    );
    let mut bus = TransactionBus::new(project, HistoryConfig::new(16).unwrap(), &registry).unwrap();

    let track_id = TrackId::new(10);
    let asset_id = AudioAssetId::new(11);
    let clip_id = AudioClipId::new(12);
    bus.dispatch(
        Transaction {
            id: TransactionId::new(1),
            actor: Actor::Human,
            label: ne("init clip"),
            commands: vec![
                Command::AddTrack {
                    track_id,
                    name: ne("Drums"),
                    gain_db: GainDb::new(0.0).unwrap(),
                    pan: Pan::new(0.0).unwrap(),
                    patch,
                },
                Command::RegisterAudioAsset {
                    asset: AudioAssetRef {
                        id: asset_id,
                        name: ne("drums.wav"),
                        relative_path: "assets/drums.wav".to_string(),
                        sample_rate_hz: 48_000,
                        channels: 2,
                        frame_count: 48_000,
                        content_fnv1a_64: 0xAA55,
                        extra_fields: BTreeMap::new(),
                    },
                },
                Command::AddAudioClip {
                    track_id,
                    clip: AudioClip {
                        id: clip_id,
                        asset_id,
                        name: ne("Drum Loop"),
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
                    },
                },
            ],
        },
        &registry,
    )
    .unwrap();

    let snapshot_before = bus.snapshot();
    let failed_tx = Transaction {
        id: TransactionId::new(2),
        actor: Actor::Agent,
        label: ne("atomic rollback"),
        commands: vec![
            Command::SetAudioClipStretchMode {
                track_id,
                clip_id,
                stretch_mode: AudioStretchMode::TransientPhaseVocoder,
                stretch_ratio_milli: Some(StretchRatioMilli::new(1_500).unwrap()),
                source_bpm_milli: Some(bpm(120_000)),
            },
            Command::ApplyTimeSignatureWriteOp {
                op: TimeSignatureWriteOp::UpsertPoint {
                    tick: Tick::new(PPQ),
                    time_signature: ts(3, BeatUnit::Quarter),
                },
            },
        ],
    };
    assert!(matches!(
        bus.dispatch(failed_tx, &registry),
        Err(BusError::TempoWrite(
            TempoWriteError::UnalignedBarBoundary { .. }
        ))
    ));
    assert_eq!(bus.snapshot(), snapshot_before);
}
