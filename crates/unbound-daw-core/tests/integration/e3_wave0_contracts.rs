use std::collections::BTreeMap;

use unbound_daw_core::acoustic::{
    AcousticGatePolicy, AcousticGateProfile, AcousticReport, BandAssertion, BandAssertions,
    BandEnergies, DetailedAcousticReport, EnvelopeProfile, ExtendedAcousticFeatures,
    GateVerdictStatus, PitchEstimate, SILENCE_DBFS, SpectralBandProfile, compute_acoustic_delta,
};
use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget, LfoWaveform,
    ModSourceSpec, ModulationRoute, Modulator,
};
use unbound_daw_core::bus::{
    Actor, BusError, Command, ConflictEntityRef, HistoryConfig, Transaction, TransactionBus,
    collect_affected_entities,
};
use unbound_daw_core::diff::{
    EntityChange, GhostChangeKind, build_diff_overlay_snapshot, compute_detailed_project_diff,
};
use unbound_daw_core::id::{
    AutomationLaneId, AutomationPointId, ClipId, ModulationRouteId, ModulatorId, NoteId,
    PatchNodeId, PreviewSessionId, ProjectRevision, TrackId, TransactionId,
};
use unbound_daw_core::model::{
    GainDb, MidiNote, MidiPitch, MidiVelocity, ModelError, Pan, Project,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NodeSpec, NonEmptyString, ParamKey, ParamSpec, ParamValue, PatchGraph,
    PatchNode, PortDirection, PortKind, PortName, PortSpec, StaticNodeRegistry,
};
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::preview::PreviewSlot;
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase,
};

fn build_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("cutoff_hz").unwrap(),
        ParamSpec::Float {
            min: FiniteF64::new(20.0).unwrap(),
            max: FiniteF64::new(20_000.0).unwrap(),
            required: false,
        },
    );
    params.insert(
        ParamKey::new("drive").unwrap(),
        ParamSpec::Float {
            min: FiniteF64::new(0.0).unwrap(),
            max: FiniteF64::new(1.0).unwrap(),
            required: false,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("synth.poly").unwrap(),
        ports: vec![PortSpec {
            name: PortName::new("audio_out").unwrap(),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params,
    });
    registry
}

fn build_synth_patch(node_id: PatchNodeId) -> PatchGraph {
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("cutoff_hz").unwrap(),
        ParamValue::Float(FiniteF64::new(1200.0).unwrap()),
    );
    PatchGraph::new(PatchNode {
        id: node_id,
        kind: NodeKindId::new("synth.poly").unwrap(),
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    })
}

fn sample_clean_report() -> DetailedAcousticReport {
    DetailedAcousticReport {
        core: AcousticReport {
            frame_count: 48_000,
            peak_abs: 0.7,
            peak_dbfs: -3.1,
            rms_abs: 0.18,
            rms_dbfs: -14.9,
            dc_offset_l: 0.001,
            dc_offset_r: -0.001,
            clip_sample_count: 0,
            nan_inf_count: 0,
            band_energies: BandEnergies {
                low_dbfs: -18.0,
                mid_dbfs: -15.0,
                high_dbfs: -22.0,
            },
            approx_lufs: -14.5,
            max_step_delta: 0.12,
        },
        sample_rate_hz: 48_000,
        integrated_lufs: -14.2,
        lufs_gated: true,
        true_peak_abs: 0.72,
        true_peak_dbtp: -2.85,
        clip_ratio: 0.0,
        spectral_bands: SpectralBandProfile {
            sub_bass_dbfs: -24.0,
            bass_dbfs: -17.0,
            low_mid_dbfs: -15.0,
            high_mid_dbfs: -16.5,
            presence_dbfs: -21.0,
            brilliance_dbfs: -28.0,
        },
        acoustic_features: Some(ExtendedAcousticFeatures {
            spectral_centroid_hz: 1_450.0,
            spectral_rolloff_85_hz: 3_800.0,
            spectral_rolloff_95_hz: 6_200.0,
            spectral_flatness: 0.18,
            envelope_profile: EnvelopeProfile {
                attack_time_ms: 12.0,
                decay_time_ms: 180.0,
                crest_factor_db: 11.8,
                envelope_rms_curve: [-24.0; 16],
            },
            pitch_estimate: PitchEstimate {
                fundamental_hz: Some(220.0),
                confidence: 0.94,
                voiced_ratio: 0.88,
            },
        }),
    }
}

#[test]
fn acoustic_gate_policy_evaluation_validation_and_unknown_field_rejection() {
    let report = sample_clean_report();
    let policy = AcousticGatePolicy::clean_mix();
    policy.validate().unwrap();
    let verdict = policy.evaluate(&report);
    assert_eq!(verdict.status, GateVerdictStatus::Pass);
    assert!(verdict.passed());
    assert!(verdict.findings.is_empty());

    let mut step_policy = AcousticGatePolicy::clean_mix();
    step_policy.max_step_delta = Some(0.05);
    step_policy.band_assertions = Some(BandAssertions {
        low: Some(BandAssertion {
            min_dbfs: Some(-12.0),
            max_dbfs: None,
        }),
        mid: None,
        high: None,
    });
    let fail_verdict = step_policy.evaluate(&report);
    assert_eq!(fail_verdict.status, GateVerdictStatus::Fail);
    assert!(!fail_verdict.passed());
    assert!(
        fail_verdict
            .findings
            .iter()
            .any(|f| f.code == "step_delta_exceeded")
    );
    assert!(
        fail_verdict
            .findings
            .iter()
            .any(|f| f.code == "band_energy_below_min")
    );

    let mut sat_report = report;
    sat_report.core.clip_sample_count = 4;
    sat_report.clip_ratio = 0.001;
    sat_report.true_peak_dbtp = -0.4;
    sat_report.integrated_lufs = -5.0;
    let sat_verdict = AcousticGatePolicy::saturated_sound_design().evaluate(&sat_report);
    assert_eq!(sat_verdict.status, GateVerdictStatus::Warning);
    assert!(sat_verdict.passed());

    let delta = compute_acoustic_delta(&report, &sat_report);
    assert!((delta.delta_integrated_lufs - 9.2).abs() < 1e-9);
    assert_eq!(delta.delta_clip_sample_count, 4);

    let bad_json = r#"{"profile":"clean_mix","unexpected_field":123}"#;
    let err = serde_json::from_str::<AcousticGatePolicy>(bad_json).unwrap_err();
    assert!(err.to_string().contains("unknown field"));

    let mut invalid = AcousticGatePolicy {
        profile: AcousticGateProfile::Custom,
        min_integrated_lufs: Some(-8.0),
        max_integrated_lufs: Some(-14.0),
        ..AcousticGatePolicy::default()
    };
    assert!(invalid.validate().is_err());
    invalid.min_integrated_lufs = Some(-20.0);
    invalid.max_clip_ratio = Some(1.5);
    assert!(invalid.validate().is_err());

    let silence = SpectralBandProfile::silence();
    assert_eq!(silence.sub_bass_dbfs, SILENCE_DBFS);
    assert_eq!(silence.brilliance_dbfs, SILENCE_DBFS);
}

#[test]
fn automation_and_modulation_transactions_undo_redo_and_schema_v1_compat() {
    let registry = build_registry();
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("AutoMod").unwrap(), timebase);
    let mut bus =
        TransactionBus::new(project, HistoryConfig::new(16).unwrap(), &registry).unwrap();

    let track_id = TrackId::new(1);
    let node_id = PatchNodeId::new(2);
    let lane_id = AutomationLaneId::new(3);
    let point_a = AutomationPointId::new(4);
    let point_b = AutomationPointId::new(5);
    let mod_id = ModulatorId::new(6);
    let route_id = ModulationRouteId::new(7);

    bus.dispatch(
        Transaction {
            id: TransactionId::new(10),
            actor: Actor::Human,
            label: NonEmptyString::new("Add Track").unwrap(),
            commands: vec![Command::AddTrack {
                track_id,
                name: NonEmptyString::new("Lead").unwrap(),
                gain_db: GainDb::new(0.0).unwrap(),
                pan: Pan::new(0.0).unwrap(),
                patch: build_synth_patch(node_id),
            }],
        },
        &registry,
    )
    .unwrap();

    let target = AutomationTarget::TrackNodeParam {
        track_id,
        node_id,
        param_key: ParamKey::new("cutoff_hz").unwrap(),
    };

    let mut lane_extra = BTreeMap::new();
    lane_extra.insert("ui_color".to_string(), serde_json::json!("amber"));
    let lane = AutomationLane {
        id: lane_id,
        target: target.clone(),
        enabled: true,
        points: BTreeMap::new(),
        extra_fields: lane_extra,
    };

    let mut mod_extra = BTreeMap::new();
    mod_extra.insert("author".to_string(), serde_json::json!("wave0"));
    let modulator = Modulator {
        id: mod_id,
        name: NonEmptyString::new("LFO 1").unwrap(),
        source: ModSourceSpec::Lfo {
            waveform: LfoWaveform::Sine,
            rate_hz: FiniteF64::new(2.5).unwrap(),
            phase_offset: FiniteF64::new(0.25).unwrap(),
            sync_bpm: false,
            sync_beats: None,
            bipolar: true,
        },
        enabled: true,
        extra_fields: mod_extra,
    };

    let route = ModulationRoute {
        id: route_id,
        source_id: mod_id,
        target,
        depth: FiniteF64::new(0.5).unwrap(),
        enabled: true,
        extra_fields: BTreeMap::new(),
    };

    let before_auto = bus.snapshot();
    let commit = bus
        .dispatch(
            Transaction {
                id: TransactionId::new(11),
                actor: Actor::Agent,
                label: NonEmptyString::new("Add Automation and Modulation").unwrap(),
                commands: vec![
                    Command::UpsertAutomationLane { lane },
                    Command::UpsertAutomationPoint {
                        lane_id,
                        point: AutomationPoint {
                            id: point_a,
                            tick: Tick::new(0),
                            value: FiniteF64::new(400.0).unwrap(),
                            curve: AutomationCurve::Linear,
                            extra_fields: BTreeMap::new(),
                        },
                    },
                    Command::UpsertAutomationPoint {
                        lane_id,
                        point: AutomationPoint {
                            id: point_b,
                            tick: Tick::new(1920),
                            value: FiniteF64::new(4800.0).unwrap(),
                            curve: AutomationCurve::Exponential {
                                tension: FiniteF64::new(0.4).unwrap(),
                            },
                            extra_fields: BTreeMap::new(),
                        },
                    },
                    Command::UpsertModulator { modulator },
                    Command::UpsertModulationRoute { route },
                ],
            },
            &registry,
        )
        .unwrap();

    assert!(
        commit
            .diff
            .changes
            .contains(&EntityChange::AutomationLaneAdded { lane_id })
    );
    assert!(
        commit
            .diff
            .changes
            .contains(&EntityChange::ModulatorAdded {
                modulator_id: mod_id
            })
    );
    assert!(
        commit
            .diff
            .changes
            .contains(&EntityChange::ModulationRouteAdded { route_id })
    );

    let after_auto = bus.snapshot();
    let detailed = compute_detailed_project_diff(&before_auto, &after_auto);
    assert_eq!(detailed.summary.automation_lanes_added, 1);
    assert_eq!(detailed.summary.modulators_added, 1);
    assert_eq!(detailed.summary.modulation_routes_added, 1);

    let encoded = encode_json(&after_auto).unwrap();
    let decoded = decode_json(&encoded, &registry).unwrap();
    assert_eq!(
        decoded
            .project
            .automation_lanes
            .get(&lane_id)
            .unwrap()
            .extra_fields
            .get("ui_color"),
        Some(&serde_json::json!("amber"))
    );
    assert_eq!(
        decoded
            .project
            .modulators
            .get(&mod_id)
            .unwrap()
            .extra_fields
            .get("author"),
        Some(&serde_json::json!("wave0"))
    );

    let bad_remove_mod = bus.dispatch(
        Transaction {
            id: TransactionId::new(12),
            actor: Actor::Human,
            label: NonEmptyString::new("Remove In-Use Modulator").unwrap(),
            commands: vec![Command::RemoveModulator {
                modulator_id: mod_id,
            }],
        },
        &registry,
    );
    assert_eq!(bad_remove_mod, Err(BusError::ModulatorInUse(mod_id)));

    let dup_lane = AutomationLane {
        id: AutomationLaneId::new(20),
        target: AutomationTarget::TrackNodeParam {
            track_id,
            node_id,
            param_key: ParamKey::new("cutoff_hz").unwrap(),
        },
        enabled: true,
        points: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    let dup_err = bus.dispatch(
        Transaction {
            id: TransactionId::new(21),
            actor: Actor::Human,
            label: NonEmptyString::new("Duplicate Enabled Lane").unwrap(),
            commands: vec![Command::UpsertAutomationLane { lane: dup_lane }],
        },
        &registry,
    );
    assert!(matches!(
        dup_err,
        Err(BusError::Model(
            ModelError::DuplicateEnabledAutomationTarget { .. }
        ))
    ));

    bus.undo().unwrap();
    assert!(bus.snapshot().automation_lanes.is_empty());
    assert!(bus.snapshot().modulators.is_empty());
    assert!(bus.snapshot().modulation_routes.is_empty());

    bus.redo().unwrap();
    assert_eq!(bus.snapshot().automation_lanes.len(), 1);
    assert_eq!(
        bus.snapshot()
            .automation_lanes
            .get(&lane_id)
            .unwrap()
            .points
            .len(),
        2
    );
}

#[test]
fn dispatch_checked_optimistic_concurrency_and_diff_overlay_snapshot() {
    let registry = build_registry();
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let project = Project::new(NonEmptyString::new("Overlay").unwrap(), timebase);
    let mut bus =
        TransactionBus::new(project, HistoryConfig::new(16).unwrap(), &registry).unwrap();

    let track_id = TrackId::new(1);
    let node_id = PatchNodeId::new(2);
    let clip_id = ClipId::new(3);
    let note_1 = NoteId::new(4);
    let note_2 = NoteId::new(5);

    bus.dispatch_checked(
        Transaction {
            id: TransactionId::new(10),
            actor: Actor::Human,
            label: NonEmptyString::new("Setup Track").unwrap(),
            commands: vec![
                Command::AddTrack {
                    track_id,
                    name: NonEmptyString::new("Synth").unwrap(),
                    gain_db: GainDb::new(0.0).unwrap(),
                    pan: Pan::new(0.0).unwrap(),
                    patch: build_synth_patch(node_id),
                },
                Command::AddMidiClip {
                    track_id,
                    clip_id,
                    name: NonEmptyString::new("Intro").unwrap(),
                    start: Tick::new(0),
                    duration: TickDuration::new(1920).unwrap(),
                },
                Command::AddMidiNote {
                    track_id,
                    clip_id,
                    note: MidiNote {
                        id: note_1,
                        start_offset: Tick::new(0),
                        duration: TickDuration::new(480).unwrap(),
                        pitch: MidiPitch::new(60).unwrap(),
                        velocity: MidiVelocity::new(100).unwrap(),
                        extra_fields: BTreeMap::new(),
                    },
                },
            ],
        },
        Some(ProjectRevision::INITIAL),
        &registry,
    )
    .unwrap();

    let baseline = bus.snapshot();
    let stale_tx = Transaction {
        id: TransactionId::new(11),
        actor: Actor::Agent,
        label: NonEmptyString::new("Stale Update").unwrap(),
        commands: vec![Command::SetPatchNodeParam {
            track_id,
            node_id,
            key: ParamKey::new("cutoff_hz").unwrap(),
            value: ParamValue::Float(FiniteF64::new(3200.0).unwrap()),
        }],
    };
    let conflict_err = bus
        .dispatch_checked(stale_tx.clone(), Some(ProjectRevision::INITIAL), &registry)
        .unwrap_err();
    match conflict_err {
        BusError::RevisionConflict(conflict) => {
            assert_eq!(conflict.expected_revision, ProjectRevision::INITIAL);
            assert_eq!(conflict.actual_revision, ProjectRevision::new(1));
            assert_eq!(conflict.latest_actor, Some(Actor::Human));
            assert_eq!(conflict.latest_label.as_deref(), Some("Setup Track"));
            assert_eq!(
                conflict.affected_entities,
                vec![ConflictEntityRef {
                    entity_kind: "patch".to_string(),
                    entity_id: "1".to_string(),
                    path: Some("nodes.2.params.cutoff_hz".to_string()),
                }]
            );
        }
        other => panic!("expected RevisionConflict, got {other:?}"),
    }

    let entities = collect_affected_entities(&stale_tx.commands);
    assert_eq!(entities.len(), 1);

    bus.dispatch_checked(
        Transaction {
            id: TransactionId::new(12),
            actor: Actor::Agent,
            label: NonEmptyString::new("Candidate Changes").unwrap(),
            commands: vec![
                Command::SetTimebase {
                    timebase: Timebase::new(
                        BpmMilli::new(124_000).unwrap(),
                        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
                    ),
                },
                Command::SetPatchNodeParam {
                    track_id,
                    node_id,
                    key: ParamKey::new("cutoff_hz").unwrap(),
                    value: ParamValue::Float(FiniteF64::new(3600.0).unwrap()),
                },
                Command::MoveMidiClip {
                    track_id,
                    clip_id,
                    start: Tick::new(480),
                    duration: TickDuration::new(1920).unwrap(),
                },
                Command::AddMidiNote {
                    track_id,
                    clip_id,
                    note: MidiNote {
                        id: note_2,
                        start_offset: Tick::new(480),
                        duration: TickDuration::new(480).unwrap(),
                        pitch: MidiPitch::new(67).unwrap(),
                        velocity: MidiVelocity::new(110).unwrap(),
                        extra_fields: BTreeMap::new(),
                    },
                },
            ],
        },
        Some(ProjectRevision::new(1)),
        &registry,
    )
    .unwrap();

    let candidate = bus.snapshot();
    let overlay = build_diff_overlay_snapshot(
        &baseline,
        &candidate,
        Some(PreviewSessionId::new(99)),
        Some(PreviewSlot::CandidateB),
    );
    assert_eq!(overlay.session_id, Some(PreviewSessionId::new(99)));
    assert_eq!(overlay.active_slot, Some(PreviewSlot::CandidateB));
    assert_eq!(overlay.bpm_change, Some((120_000, 124_000)));
    assert_eq!(overlay.clip_overlays.len(), 1);
    assert_eq!(overlay.clip_overlays[0].change, GhostChangeKind::Modified);
    assert_eq!(overlay.note_overlays.len(), 1);
    assert_eq!(overlay.note_overlays[0].note_id, note_2);
    assert_eq!(overlay.note_overlays[0].change, GhostChangeKind::Added);
    assert!(overlay.param_overlays.iter().any(|p| {
        p.scope == "track_patch"
            && p.node_id == Some(node_id)
            && p.path == "cutoff_hz"
            && p.change == GhostChangeKind::Modified
    }));
}
