use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::sandbox::{
    CommitSelection, HunkId, PlanSandboxManager, ProposalSlot, SandboxCommitRequest,
    SandboxConflictKind, SandboxError, SandboxRegionBounds, SandboxSlot, StageStepRequest,
};
use unbound_daw_core::{
    AcousticDelta, AcousticGateProfile, AcousticGateVerdict, Actor, BandEnergyDeltas, BeatUnit,
    BpmMilli, ClipId, Command, FiniteF64, FreezeAssetMeta, GainDb, GateFinding,
    GateFindingSeverity, GateVerdictStatus, HistoryConfig, MidiNote, MidiPitch, MidiVelocity,
    NodeKindId, NodeSpec, NonEmptyString, NoteId, Pan, ParamKey, ParamSpec, ParamValue, PatchEdge,
    PatchEdgeId, PatchGraph, PatchNode, PatchNodeId, PortDirection, PortKind, PortName, PortRef,
    PortSpec, Project, StaticNodeRegistry, Tick, TickDuration, TickRange, TimeSignature, Timebase,
    Track, TrackFreezeState, TrackId, TrackRecordArm, Transaction, TransactionBus, TransactionId,
    encode_json,
};

struct SandboxFixture {
    bus: TransactionBus,
    registry: StaticNodeRegistry,
    track_a: TrackId,
    track_b: TrackId,
    node_a1: PatchNodeId,
    node_a2: PatchNodeId,
}

fn build_fixture() -> SandboxFixture {
    let mut registry = StaticNodeRegistry::new();
    let mut params = BTreeMap::new();
    params.insert(
        ParamKey::new("cutoff").expect("key"),
        ParamSpec::Float {
            min: FiniteF64::new(20.0).expect("min"),
            max: FiniteF64::new(20_000.0).expect("max"),
            required: false,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("audio.filter").expect("kind"),
        ports: vec![
            PortSpec {
                name: PortName::new("in").expect("port"),
                kind: PortKind::Audio,
                direction: PortDirection::Input,
            },
            PortSpec {
                name: PortName::new("out").expect("port"),
                kind: PortKind::Audio,
                direction: PortDirection::Output,
            },
        ],
        params,
    });

    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    let mut project = Project::new(
        NonEmptyString::new("SandboxTestProject").expect("name"),
        timebase,
    );

    let track_a = TrackId::new(1);
    let track_b = TrackId::new(2);
    let node_a1 = PatchNodeId::new(10);
    let node_a2 = PatchNodeId::new(11);
    let node_b1 = PatchNodeId::new(20);

    let mut patch_a = PatchGraph::new(PatchNode {
        id: node_a2,
        kind: NodeKindId::new("audio.filter").expect("kind"),
        params: BTreeMap::new(),
        bypass: false,
        extra_fields: BTreeMap::new(),
    });
    patch_a.nodes.insert(
        node_a1,
        PatchNode {
            id: node_a1,
            kind: NodeKindId::new("audio.filter").expect("kind"),
            params: BTreeMap::new(),
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    patch_a.edges.insert(
        PatchEdgeId::new(1),
        PatchEdge {
            id: PatchEdgeId::new(1),
            from: PortRef {
                node_id: node_a1,
                port: PortName::new("out").expect("port"),
            },
            to: PortRef {
                node_id: node_a2,
                port: PortName::new("in").expect("port"),
            },
            extra_fields: BTreeMap::new(),
        },
    );

    let patch_b = PatchGraph::new(PatchNode {
        id: node_b1,
        kind: NodeKindId::new("audio.filter").expect("kind"),
        params: BTreeMap::new(),
        bypass: false,
        extra_fields: BTreeMap::new(),
    });

    project.tracks.insert(
        track_a,
        Track {
            id: track_a,
            name: NonEmptyString::new("Lead").expect("name"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 0,
            output_target: unbound_daw_core::BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: patch_a,
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(
        track_b,
        Track {
            id: track_b,
            name: NonEmptyString::new("Bass").expect("name"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain"),
            pan: Pan::new(0.0).expect("pan"),
            color_index: 1,
            output_target: unbound_daw_core::BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: TrackRecordArm::default(),
            patch: patch_b,
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        },
    );
    project.id_allocator.ensure_above(100).expect("alloc");

    let bus = TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("bus");

    SandboxFixture {
        bus,
        registry,
        track_a,
        track_b,
        node_a1,
        node_a2,
    }
}

fn make_note(id: u64, start_offset: u64, duration: u64, pitch: u8) -> MidiNote {
    MidiNote {
        id: NoteId::new(id),
        start_offset: Tick::new(start_offset),
        duration: TickDuration::new(duration).expect("dur"),
        pitch: MidiPitch::new(pitch).expect("pitch"),
        velocity: MidiVelocity::new(100).expect("vel"),
        extra_fields: BTreeMap::new(),
    }
}

fn make_stage_req(
    title: &str,
    commands: Vec<Command>,
    verdict: Option<AcousticGateVerdict>,
) -> StageStepRequest {
    StageStepRequest {
        title: NonEmptyString::new(title).expect("title"),
        tool_name: NonEmptyString::new("daw_sandbox_stage_step").expect("tool"),
        actor: Actor::Agent,
        commands,
        from_checkpoint: None,
        acoustic_delta: Some(AcousticDelta {
            delta_integrated_lufs: -0.5,
            delta_true_peak_dbtp: -0.2,
            delta_rms_dbfs: -0.4,
            delta_clip_sample_count: 0,
            delta_band_energies: BandEnergyDeltas {
                low_dbfs: 0.1,
                mid_dbfs: 0.2,
                high_dbfs: -0.1,
            },
        }),
        gate_verdict: verdict,
    }
}

fn canonical_project_json_without_revision(project: &Project) -> String {
    let mut normalized = project.clone();
    normalized.revision = unbound_daw_core::ProjectRevision::INITIAL;
    encode_json(&normalized).expect("encode")
}

#[test]
fn four_slot_concurrent_staging_isolates_transaction_bus_and_supports_comparison() {
    let fixture = build_fixture();
    let baseline_json = canonical_project_json_without_revision(&fixture.bus.snapshot());
    let mut manager = PlanSandboxManager::from_bus(&fixture.bus);

    manager
        .open_proposal(
            ProposalSlot::ProposalA,
            NonEmptyString::new("Bright Pop").expect("title"),
            None,
        )
        .expect("open A");
    manager
        .open_proposal(
            ProposalSlot::ProposalB,
            NonEmptyString::new("Wide Cinematic").expect("title"),
            None,
        )
        .expect("open B");
    manager
        .open_proposal(
            ProposalSlot::ProposalC,
            NonEmptyString::new("Minimal Acoustic").expect("title"),
            Some(SandboxRegionBounds {
                range: TickRange::new(Tick::new(0), Tick::new(3840)).expect("range"),
                track_ids: BTreeSet::from([fixture.track_a]),
            }),
        )
        .expect("open C");

    assert_eq!(
        manager.open_slots(),
        vec![
            ProposalSlot::ProposalA,
            ProposalSlot::ProposalB,
            ProposalSlot::ProposalC,
        ]
    );

    manager
        .stage_step(
            ProposalSlot::ProposalA,
            make_stage_req(
                "Boost Lead",
                vec![Command::SetTrackParams {
                    track_id: fixture.track_a,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(GainDb::new(3.0).expect("gain")),
                    pan: None,
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("stage A");

    manager
        .stage_step(
            ProposalSlot::ProposalB,
            make_stage_req(
                "Pan Bass Wide",
                vec![Command::SetTrackParams {
                    track_id: fixture.track_b,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(GainDb::new(-2.0).expect("gain")),
                    pan: Some(Pan::new(0.5).expect("pan")),
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("stage B");

    manager
        .stage_step(
            ProposalSlot::ProposalC,
            make_stage_req(
                "Add Lead Clip",
                vec![Command::AddMidiClip {
                    track_id: fixture.track_a,
                    clip_id: ClipId::new(201),
                    name: NonEmptyString::new("Intro").expect("name"),
                    start: Tick::new(0),
                    duration: TickDuration::new(1920).expect("dur"),
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("stage C");

    assert_eq!(fixture.bus.revision(), manager.base_revision());
    assert_eq!(fixture.bus.undo_depth(), 0);
    assert_eq!(
        canonical_project_json_without_revision(&fixture.bus.snapshot()),
        baseline_json
    );

    manager
        .select_active_slot(SandboxSlot::Baseline)
        .expect("select baseline");
    assert_eq!(
        manager.active_snapshot().tracks[&fixture.track_a].gain_db,
        GainDb::new(0.0).expect("gain")
    );

    manager
        .select_active_slot(SandboxSlot::ProposalA)
        .expect("select A");
    assert_eq!(
        manager.active_snapshot().tracks[&fixture.track_a].gain_db,
        GainDb::new(3.0).expect("gain")
    );

    manager
        .select_active_slot(SandboxSlot::ProposalB)
        .expect("select B");
    assert_eq!(
        manager.active_snapshot().tracks[&fixture.track_b].gain_db,
        GainDb::new(-2.0).expect("gain")
    );

    manager
        .select_active_slot(SandboxSlot::ProposalC)
        .expect("select C");
    assert!(
        manager.active_snapshot().tracks[&fixture.track_a]
            .clips
            .contains_key(&ClipId::new(201))
    );

    let comparison = manager.compare_slots();
    assert_eq!(comparison.proposals.len(), 3);
    assert_eq!(comparison.active_slot, SandboxSlot::ProposalC);
    assert_eq!(
        comparison.proposals[0].affected_tracks,
        vec![fixture.track_a]
    );
    assert_eq!(
        comparison.proposals[1].affected_tracks,
        vec![fixture.track_b]
    );
    assert_eq!(comparison.proposals[2].diff_summary.clips_added, 1);
}

#[test]
fn checkpoints_support_rollback_fork_and_step_replacement() {
    let fixture = build_fixture();
    let mut manager = PlanSandboxManager::from_bus(&fixture.bus);
    let clip_id = ClipId::new(301);

    manager
        .open_proposal(
            ProposalSlot::ProposalA,
            NonEmptyString::new("Multi-Step Plan").expect("title"),
            None,
        )
        .expect("open A");

    let step1 = manager
        .stage_step(
            ProposalSlot::ProposalA,
            make_stage_req(
                "Step 1 Add Clip",
                vec![Command::AddMidiClip {
                    track_id: fixture.track_a,
                    clip_id,
                    name: NonEmptyString::new("Verse").expect("name"),
                    start: Tick::new(0),
                    duration: TickDuration::new(3840).expect("dur"),
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("step 1");

    let step2 = manager
        .stage_step(
            ProposalSlot::ProposalA,
            make_stage_req(
                "Step 2 Add Note",
                vec![Command::AddMidiNote {
                    track_id: fixture.track_a,
                    clip_id,
                    note: make_note(401, 0, 480, 60),
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("step 2");

    let _step3 = manager
        .stage_step(
            ProposalSlot::ProposalA,
            make_stage_req(
                "Step 3 Gain Up",
                vec![Command::SetTrackParams {
                    track_id: fixture.track_a,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(GainDb::new(2.5).expect("gain")),
                    pan: None,
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("step 3");

    manager
        .fork_from_checkpoint(
            ProposalSlot::ProposalA,
            Some(step2.step_id),
            ProposalSlot::ProposalB,
            NonEmptyString::new("Forked Alt Mix").expect("title"),
        )
        .expect("fork to B");

    manager
        .stage_step(
            ProposalSlot::ProposalB,
            make_stage_req(
                "Alt Step 3 Gain Down",
                vec![Command::SetTrackParams {
                    track_id: fixture.track_a,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(GainDb::new(-3.0).expect("gain")),
                    pan: None,
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("alt step 3");

    manager
        .rollback_to_checkpoint(ProposalSlot::ProposalA, Some(step1.step_id))
        .expect("rollback A to step 1");

    let snap_a = manager
        .snapshot_for_slot(SandboxSlot::ProposalA)
        .expect("snap A");
    assert!(
        snap_a.tracks[&fixture.track_a].clips[&clip_id]
            .notes
            .is_empty()
    );
    assert_eq!(
        snap_a.tracks[&fixture.track_a].gain_db,
        GainDb::new(0.0).expect("gain")
    );

    let snap_b = manager
        .snapshot_for_slot(SandboxSlot::ProposalB)
        .expect("snap B");
    assert_eq!(
        snap_b.tracks[&fixture.track_a].clips[&clip_id].notes.len(),
        1
    );
    assert_eq!(
        snap_b.tracks[&fixture.track_a].gain_db,
        GainDb::new(-3.0).expect("gain")
    );

    manager
        .replace_step(
            ProposalSlot::ProposalB,
            step1.step_id,
            make_stage_req(
                "Step 1 Replaced Clip Name",
                vec![Command::AddMidiClip {
                    track_id: fixture.track_a,
                    clip_id,
                    name: NonEmptyString::new("Chorus").expect("name"),
                    start: Tick::new(0),
                    duration: TickDuration::new(3840).expect("dur"),
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("replace step 1");

    let snap_b_after = manager
        .snapshot_for_slot(SandboxSlot::ProposalB)
        .expect("snap B after");
    assert_eq!(
        snap_b_after.tracks[&fixture.track_a].clips[&clip_id]
            .name
            .as_str(),
        "Chorus"
    );
    assert_eq!(
        snap_b_after.tracks[&fixture.track_a].clips[&clip_id]
            .notes
            .len(),
        1
    );
    assert_eq!(
        snap_b_after.tracks[&fixture.track_a].gain_db,
        GainDb::new(-3.0).expect("gain")
    );
}

#[test]
fn rebase_succeeds_for_disjoint_tracks_and_disjoint_regions_and_rejects_overlaps() {
    let mut fixture = build_fixture();
    let mut manager = PlanSandboxManager::from_bus(&fixture.bus);

    manager
        .open_proposal(
            ProposalSlot::ProposalA,
            NonEmptyString::new("Track A Bar 3").expect("title"),
            None,
        )
        .expect("open A");
    manager
        .stage_step(
            ProposalSlot::ProposalA,
            make_stage_req(
                "Add Track A Clip Bar 3",
                vec![Command::AddMidiClip {
                    track_id: fixture.track_a,
                    clip_id: ClipId::new(501),
                    name: NonEmptyString::new("AgentBar3").expect("name"),
                    start: Tick::new(3840),
                    duration: TickDuration::new(1920).expect("dur"),
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("stage A");

    manager
        .open_proposal(
            ProposalSlot::ProposalB,
            NonEmptyString::new("Conflicting Bar 1").expect("title"),
            None,
        )
        .expect("open B");
    manager
        .stage_step(
            ProposalSlot::ProposalB,
            make_stage_req(
                "Add Track A Clip Overlapping Bar 1",
                vec![Command::AddMidiClip {
                    track_id: fixture.track_a,
                    clip_id: ClipId::new(502),
                    name: NonEmptyString::new("AgentOverlap").expect("name"),
                    start: Tick::new(960),
                    duration: TickDuration::new(1920).expect("dur"),
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("stage B");

    fixture
        .bus
        .dispatch(
            Transaction {
                id: TransactionId::new(101),
                actor: Actor::Human,
                label: NonEmptyString::new("Human edits Track B and Track A Bar 1").expect("lbl"),
                commands: vec![
                    Command::SetTrackParams {
                        track_id: fixture.track_b,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: Some(GainDb::new(-4.0).expect("gain")),
                        pan: None,
                    },
                    Command::AddMidiClip {
                        track_id: fixture.track_a,
                        clip_id: ClipId::new(500),
                        name: NonEmptyString::new("HumanBar1").expect("name"),
                        start: Tick::new(0),
                        duration: TickDuration::new(1920).expect("dur"),
                    },
                ],
            },
            &fixture.registry,
        )
        .expect("human edit");

    let pre_commit_json = canonical_project_json_without_revision(&fixture.bus.snapshot());

    let conflict_err = manager
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalB,
                transaction_id: TransactionId::new(102),
                actor: Actor::Agent,
                label: NonEmptyString::new("Commit B").expect("lbl"),
                selection: CommitSelection::All,
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect_err("overlapping region must conflict");

    match conflict_err {
        SandboxError::RebaseConflict(report) => {
            assert_eq!(report.base_revision, manager.base_revision());
            assert_eq!(report.current_revision, fixture.bus.revision());
            assert!(report.conflicts.iter().any(|c| {
                c.kind == SandboxConflictKind::TrackRegionOverlap
                    && c.track_id == Some(fixture.track_a)
                    && c.tick_range
                        == Some(TickRange::new(Tick::new(960), Tick::new(1920)).expect("range"))
            }));
        }
        other => panic!("expected RebaseConflict, got {other:?}"),
    }

    let outcome = manager
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalA,
                transaction_id: TransactionId::new(103),
                actor: Actor::Agent,
                label: NonEmptyString::new("Commit A Rebased").expect("lbl"),
                selection: CommitSelection::All,
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect("non-overlapping region should rebase cleanly");

    assert!(outcome.rebased);
    assert!(!outcome.partial);
    let committed = fixture.bus.snapshot();
    assert_eq!(
        committed.tracks[&fixture.track_b].gain_db,
        GainDb::new(-4.0).expect("gain")
    );
    assert!(
        committed.tracks[&fixture.track_a]
            .clips
            .contains_key(&ClipId::new(500))
    );
    assert!(
        committed.tracks[&fixture.track_a]
            .clips
            .contains_key(&ClipId::new(501))
    );

    fixture.bus.undo().expect("single step undo");
    assert_eq!(
        canonical_project_json_without_revision(&fixture.bus.snapshot()),
        pre_commit_json
    );
}

#[test]
fn rebase_distinguishes_patch_nodes_and_blocks_frozen_track_and_id_collisions() {
    let mut fixture = build_fixture();
    let mut manager = PlanSandboxManager::from_bus(&fixture.bus);

    manager
        .open_proposal(
            ProposalSlot::ProposalA,
            NonEmptyString::new("Node A2 Cutoff").expect("title"),
            None,
        )
        .expect("open A");
    manager
        .stage_step(
            ProposalSlot::ProposalA,
            make_stage_req(
                "Edit Node A2",
                vec![Command::SetPatchNodeParam {
                    track_id: fixture.track_a,
                    node_id: fixture.node_a2,
                    key: ParamKey::new("cutoff").expect("key"),
                    value: ParamValue::Float(FiniteF64::new(4_000.0).expect("val")),
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("stage A");

    fixture
        .bus
        .dispatch(
            Transaction {
                id: TransactionId::new(110),
                actor: Actor::Human,
                label: NonEmptyString::new("Human edits Node A1").expect("lbl"),
                commands: vec![Command::SetPatchNodeParam {
                    track_id: fixture.track_a,
                    node_id: fixture.node_a1,
                    key: ParamKey::new("cutoff").expect("key"),
                    value: ParamValue::Float(FiniteF64::new(500.0).expect("val")),
                }],
            },
            &fixture.registry,
        )
        .expect("human node A1");

    let rebased_patch = manager
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalA,
                transaction_id: TransactionId::new(111),
                actor: Actor::Agent,
                label: NonEmptyString::new("Commit Node A2").expect("lbl"),
                selection: CommitSelection::All,
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect("different patch nodes should rebase");
    assert!(rebased_patch.rebased);

    let mut manager2 = PlanSandboxManager::from_bus(&fixture.bus);
    manager2
        .open_proposal(
            ProposalSlot::ProposalA,
            NonEmptyString::new("Edit Track A After Freeze").expect("title"),
            None,
        )
        .expect("open A2");
    manager2
        .stage_step(
            ProposalSlot::ProposalA,
            make_stage_req(
                "Add Clip Track A",
                vec![Command::AddMidiClip {
                    track_id: fixture.track_a,
                    clip_id: ClipId::new(600),
                    name: NonEmptyString::new("Clip").expect("name"),
                    start: Tick::new(0),
                    duration: TickDuration::new(960).expect("dur"),
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("stage A2");

    let asset_id = unbound_daw_core::AudioAssetId::new(700);
    fixture
        .bus
        .dispatch(
            Transaction {
                id: TransactionId::new(112),
                actor: Actor::Human,
                label: NonEmptyString::new("Freeze Track A").expect("lbl"),
                commands: vec![
                    Command::RegisterAudioAsset {
                        asset: unbound_daw_core::AudioAssetRef {
                            id: asset_id,
                            name: NonEmptyString::new("frozen.wav").expect("name"),
                            relative_path: "assets/frozen.wav".to_string(),
                            sample_rate_hz: 48_000,
                            channels: 2,
                            frame_count: 48_000,
                            content_fnv1a_64: 123_456_789,
                            extra_fields: BTreeMap::new(),
                        },
                    },
                    Command::FreezeTrack {
                        track_id: fixture.track_a,
                        asset_meta: FreezeAssetMeta {
                            asset_id,
                            sha256_hex: "0".repeat(64),
                            sample_rate: 48_000,
                            channels: 2,
                            frame_count: 48_000,
                            tail_frames: 24_000,
                            source_revision: fixture.bus.revision().get(),
                        },
                    },
                ],
            },
            &fixture.registry,
        )
        .expect("freeze track A");

    let freeze_conflict = manager2
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalA,
                transaction_id: TransactionId::new(113),
                actor: Actor::Agent,
                label: NonEmptyString::new("Commit Frozen").expect("lbl"),
                selection: CommitSelection::All,
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect_err("frozen track must conflict");
    match freeze_conflict {
        SandboxError::RebaseConflict(report) => {
            assert!(
                report
                    .conflicts
                    .iter()
                    .any(|c| c.kind == SandboxConflictKind::TrackLifecycle)
            );
        }
        other => panic!("expected TrackLifecycle conflict, got {other:?}"),
    }

    let mut manager3 = PlanSandboxManager::from_bus(&fixture.bus);
    let shared_clip_id = ClipId::new(650);
    manager3
        .open_proposal(
            ProposalSlot::ProposalA,
            NonEmptyString::new("Disjoint Region Same ClipId").expect("title"),
            None,
        )
        .expect("open A3");
    manager3
        .stage_step(
            ProposalSlot::ProposalA,
            make_stage_req(
                "Add Clip Bar 5",
                vec![Command::AddMidiClip {
                    track_id: fixture.track_b,
                    clip_id: shared_clip_id,
                    name: NonEmptyString::new("AgentClip").expect("name"),
                    start: Tick::new(7680),
                    duration: TickDuration::new(1920).expect("dur"),
                }],
                None,
            ),
            &fixture.registry,
        )
        .expect("stage A3");

    fixture
        .bus
        .dispatch(
            Transaction {
                id: TransactionId::new(114),
                actor: Actor::Human,
                label: NonEmptyString::new("Human allocates same ClipId Bar 1").expect("lbl"),
                commands: vec![Command::AddMidiClip {
                    track_id: fixture.track_b,
                    clip_id: shared_clip_id,
                    name: NonEmptyString::new("HumanClip").expect("name"),
                    start: Tick::new(0),
                    duration: TickDuration::new(1920).expect("dur"),
                }],
            },
            &fixture.registry,
        )
        .expect("human same clip id");

    let id_collision = manager3
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalA,
                transaction_id: TransactionId::new(115),
                actor: Actor::Agent,
                label: NonEmptyString::new("Commit Collision").expect("lbl"),
                selection: CommitSelection::All,
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect_err("identical allocated clip id must conflict");
    match id_collision {
        SandboxError::RebaseConflict(report) => {
            assert!(
                report
                    .conflicts
                    .iter()
                    .any(|c| c.kind == SandboxConflictKind::EntityIdCollision)
            );
        }
        other => panic!("expected EntityIdCollision conflict, got {other:?}"),
    }
}

#[test]
fn partial_commit_validates_dependencies_and_guarantees_single_step_undo() {
    let mut fixture = build_fixture();
    let mut manager = PlanSandboxManager::from_bus(&fixture.bus);
    let clip_id = ClipId::new(801);

    manager
        .open_proposal(
            ProposalSlot::ProposalA,
            NonEmptyString::new("Two Track Proposal").expect("title"),
            None,
        )
        .expect("open A");

    let step1 = manager
        .stage_step(
            ProposalSlot::ProposalA,
            make_stage_req(
                "Track A Clip + Note + Track B Gain",
                vec![
                    Command::AddMidiClip {
                        track_id: fixture.track_a,
                        clip_id,
                        name: NonEmptyString::new("Melody").expect("name"),
                        start: Tick::new(0),
                        duration: TickDuration::new(1920).expect("dur"),
                    },
                    Command::AddMidiNote {
                        track_id: fixture.track_a,
                        clip_id,
                        note: make_note(802, 0, 480, 64),
                    },
                    Command::SetTrackParams {
                        track_id: fixture.track_b,
                        name: None,
                        mute: None,
                        solo: None,
                        gain_db: Some(GainDb::new(-1.5).expect("gain")),
                        pan: None,
                    },
                ],
                None,
            ),
            &fixture.registry,
        )
        .expect("stage");

    let clip_hunk = step1.hunk_ids[0].clone();
    let note_hunk = step1.hunk_ids[1].clone();

    let dep_err = manager
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalA,
                transaction_id: TransactionId::new(201),
                actor: Actor::Agent,
                label: NonEmptyString::new("Missing Dep").expect("lbl"),
                selection: CommitSelection::Partial {
                    selected_hunk_ids: BTreeSet::from([note_hunk.clone()]),
                    selected_track_ids: BTreeSet::new(),
                },
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect_err("note without parent clip must fail dependency check");

    match dep_err {
        SandboxError::MissingDependencies(missing) => {
            assert_eq!(missing.len(), 1);
            assert_eq!(missing[0].hunk_id, note_hunk);
            assert_eq!(missing[0].missing_dependency_id, clip_hunk);
        }
        other => panic!("expected MissingDependencies, got {other:?}"),
    }

    let expanded = manager
        .resolve_partial_dependencies(
            ProposalSlot::ProposalA,
            &BTreeSet::from([note_hunk.clone()]),
            &BTreeSet::new(),
        )
        .expect("expand deps");
    assert_eq!(expanded, vec![clip_hunk, note_hunk]);

    let before_partial_json = canonical_project_json_without_revision(&fixture.bus.snapshot());
    let undo_depth_before = fixture.bus.undo_depth();

    let outcome = manager
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalA,
                transaction_id: TransactionId::new(202),
                actor: Actor::Agent,
                label: NonEmptyString::new("Accept Track A Only").expect("lbl"),
                selection: CommitSelection::Partial {
                    selected_hunk_ids: expanded.into_iter().collect(),
                    selected_track_ids: BTreeSet::new(),
                },
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect("partial commit should succeed");

    assert!(outcome.partial);
    assert_eq!(outcome.applied_hunk_ids.len(), 2);
    assert_eq!(outcome.total_hunk_count, 3);
    assert_eq!(fixture.bus.undo_depth(), undo_depth_before + 1);

    let after_partial = fixture.bus.snapshot();
    assert!(
        after_partial.tracks[&fixture.track_a]
            .clips
            .contains_key(&clip_id)
    );
    assert_eq!(
        after_partial.tracks[&fixture.track_b].gain_db,
        GainDb::new(0.0).expect("unchanged track B")
    );

    fixture.bus.undo().expect("single step undo");
    assert_eq!(
        canonical_project_json_without_revision(&fixture.bus.snapshot()),
        before_partial_json
    );
}

#[test]
fn acoustic_gate_enforces_hard_fail_block_and_allow_gate_warning_semantics() {
    let mut fixture = build_fixture();
    let mut manager = PlanSandboxManager::from_bus(&fixture.bus);

    let hard_fail_verdict = AcousticGateVerdict {
        status: GateVerdictStatus::Fail,
        profile: AcousticGateProfile::CleanMix,
        findings: vec![GateFinding {
            code: "true_peak_exceeded".to_string(),
            severity: GateFindingSeverity::Fail,
            metric: "true_peak_dbtp".to_string(),
            actual: 4.2,
            limit: 3.0,
            message: "true peak exceeds physical safety ceiling".to_string(),
        }],
    };
    let warning_verdict = AcousticGateVerdict {
        status: GateVerdictStatus::Warning,
        profile: AcousticGateProfile::CleanMix,
        findings: vec![GateFinding {
            code: "loudness_slightly_hot".to_string(),
            severity: GateFindingSeverity::Warning,
            metric: "integrated_lufs".to_string(),
            actual: -7.5,
            limit: -8.0,
            message: "integrated loudness slightly above target".to_string(),
        }],
    };

    manager
        .open_proposal(
            ProposalSlot::ProposalA,
            NonEmptyString::new("Hard Fail Proposal").expect("title"),
            None,
        )
        .expect("open A");
    manager
        .stage_step(
            ProposalSlot::ProposalA,
            make_stage_req(
                "Hot Gain",
                vec![Command::SetTrackParams {
                    track_id: fixture.track_a,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(GainDb::new(6.0).expect("gain")),
                    pan: None,
                }],
                Some(hard_fail_verdict),
            ),
            &fixture.registry,
        )
        .expect("stage A");

    let hard_err = manager
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalA,
                transaction_id: TransactionId::new(301),
                actor: Actor::Agent,
                label: NonEmptyString::new("Force Commit Hard Fail").expect("lbl"),
                selection: CommitSelection::All,
                allow_gate_warning: true,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect_err("hard fail must never be bypassed by allow_gate_warning");
    assert!(matches!(hard_err, SandboxError::HardGateBlocked { .. }));

    manager
        .open_proposal(
            ProposalSlot::ProposalB,
            NonEmptyString::new("Soft Warning Proposal").expect("title"),
            None,
        )
        .expect("open B");
    manager
        .stage_step(
            ProposalSlot::ProposalB,
            make_stage_req(
                "Warm Gain",
                vec![Command::SetTrackParams {
                    track_id: fixture.track_b,
                    name: None,
                    mute: None,
                    solo: None,
                    gain_db: Some(GainDb::new(1.5).expect("gain")),
                    pan: None,
                }],
                Some(warning_verdict),
            ),
            &fixture.registry,
        )
        .expect("stage B");

    let warn_blocked = manager
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalB,
                transaction_id: TransactionId::new(302),
                actor: Actor::Agent,
                label: NonEmptyString::new("Commit Without Ack").expect("lbl"),
                selection: CommitSelection::All,
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect_err("warning without allow_gate_warning must block");
    assert!(matches!(
        warn_blocked,
        SandboxError::GateWarningRequiresConfirmation { .. }
    ));

    let warn_ok = manager
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalB,
                transaction_id: TransactionId::new(303),
                actor: Actor::Agent,
                label: NonEmptyString::new("Commit With Ack").expect("lbl"),
                selection: CommitSelection::All,
                allow_gate_warning: true,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect("warning with allow_gate_warning=true must succeed");
    assert!(warn_ok.gate_warning_acknowledged);
    assert_eq!(
        fixture.bus.snapshot().tracks[&fixture.track_b].gain_db,
        GainDb::new(1.5).expect("gain")
    );
}

#[test]
fn partial_commit_by_track_id_and_discard_error_paths() {
    let mut fixture = build_fixture();
    let mut manager = PlanSandboxManager::from_bus(&fixture.bus);

    manager
        .open_proposal(
            ProposalSlot::ProposalA,
            NonEmptyString::new("Track Selection Test").expect("title"),
            None,
        )
        .expect("open A");
    manager
        .stage_step(
            ProposalSlot::ProposalA,
            make_stage_req(
                "Edit Both Tracks",
                vec![
                    Command::SetTrackParams {
                        track_id: fixture.track_a,
                        name: None,
                        mute: Some(true),
                        solo: None,
                        gain_db: None,
                        pan: None,
                    },
                    Command::SetTrackParams {
                        track_id: fixture.track_b,
                        name: None,
                        mute: None,
                        solo: Some(true),
                        gain_db: None,
                        pan: None,
                    },
                ],
                None,
            ),
            &fixture.registry,
        )
        .expect("stage");

    let empty_err = manager
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalA,
                transaction_id: TransactionId::new(401),
                actor: Actor::Agent,
                label: NonEmptyString::new("Empty").expect("lbl"),
                selection: CommitSelection::Partial {
                    selected_hunk_ids: BTreeSet::new(),
                    selected_track_ids: BTreeSet::new(),
                },
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect_err("empty selection must error");
    assert!(matches!(empty_err, SandboxError::EmptySelection));

    let unknown_hunk_err = manager
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalA,
                transaction_id: TransactionId::new(402),
                actor: Actor::Agent,
                label: NonEmptyString::new("Unknown").expect("lbl"),
                selection: CommitSelection::Partial {
                    selected_hunk_ids: BTreeSet::from([HunkId::new("step-999-cmd-0").expect("id")]),
                    selected_track_ids: BTreeSet::new(),
                },
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect_err("unknown hunk must error");
    assert!(matches!(
        unknown_hunk_err,
        SandboxError::UnknownHunkId { .. }
    ));

    let track_only = manager
        .commit_proposal(
            &mut fixture.bus,
            SandboxCommitRequest {
                slot: ProposalSlot::ProposalA,
                transaction_id: TransactionId::new(403),
                actor: Actor::Agent,
                label: NonEmptyString::new("Accept Track B Only").expect("lbl"),
                selection: CommitSelection::Partial {
                    selected_hunk_ids: BTreeSet::new(),
                    selected_track_ids: BTreeSet::from([fixture.track_b]),
                },
                allow_gate_warning: false,
                gate_verdict_override: None,
            },
            &fixture.registry,
        )
        .expect("selected_track_ids commit");

    assert!(track_only.partial);
    assert!(!fixture.bus.snapshot().tracks[&fixture.track_a].mute);
    assert!(fixture.bus.snapshot().tracks[&fixture.track_b].solo);

    manager
        .open_proposal(
            ProposalSlot::ProposalC,
            NonEmptyString::new("Disposable").expect("title"),
            None,
        )
        .expect("open C");
    assert_eq!(manager.active_slot(), SandboxSlot::ProposalC);
    manager
        .discard_proposal(ProposalSlot::ProposalC)
        .expect("discard C");
    assert_eq!(manager.active_slot(), SandboxSlot::Baseline);
    assert!(matches!(
        manager.proposal(ProposalSlot::ProposalC),
        Err(SandboxError::SlotNotOpen(ProposalSlot::ProposalC))
    ));
}
