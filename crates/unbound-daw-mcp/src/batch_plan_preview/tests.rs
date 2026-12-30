use std::collections::{BTreeMap, BTreeSet};

use unbound_app::CommandRisk;
use unbound_daw_core::bus::{Actor, Command, HistoryConfig, Transaction, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, PatchNodeId, ProjectRevision, TrackId, TransactionId};
use unbound_daw_core::model::{GainDb, MidiNote, MidiPitch, MidiVelocity, Pan, Project};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::sandbox::CommitSelection;
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};
use unbound_daw_dsp::{DspNodeRegistry, NODE_KIND_SYNTH_PLUCK};

use crate::schema_diagnostics::audit_schema_strictness;

use super::{
    BatchPlanApproveRequest, BatchPlanError, BatchPlanGateway, HARD_MAX_PREVIEW_WINDOW_SECS,
    MAX_PLAN_STEPS, MacroPlanPhase, MacroPlanStep, MacroPlanSubmission, PreviewWindowPolicy,
    batch_plan_tool_descriptors,
};

fn build_synth_project_bus() -> (TransactionBus, DspNodeRegistry) {
    let registry = DspNodeRegistry::default_registry();
    let timebase = Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    );
    let project = Project::new(
        NonEmptyString::new("BatchPreviewDemo").expect("name"),
        timebase,
    );
    let mut bus = TransactionBus::new(project, HistoryConfig::new(64).expect("history"), &registry)
        .expect("bus");

    let synth_node = PatchNode {
        id: PatchNodeId::new(1),
        kind: NodeKindId::new(NODE_KIND_SYNTH_PLUCK).expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    let patch = PatchGraph::new(synth_node);

    let note = MidiNote {
        id: NoteId::new(1),
        pitch: MidiPitch::new(69).expect("pitch"),
        velocity: MidiVelocity::new(127).expect("vel"),
        start_offset: Tick::new(0),
        duration: TickDuration::new(1920).expect("dur"),
        extra_fields: BTreeMap::new(),
    };

    let init_tx = Transaction {
        id: TransactionId::new(1),
        actor: Actor::Human,
        label: NonEmptyString::new("Init").expect("label"),
        commands: vec![
            Command::AddTrack {
                track_id: TrackId::new(1),
                name: NonEmptyString::new("Lead").expect("name"),
                gain_db: GainDb::new(0.0).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                patch,
            },
            Command::AddMidiClip {
                track_id: TrackId::new(1),
                clip_id: ClipId::new(1),
                name: NonEmptyString::new("LeadClip").expect("name"),
                start: Tick::new(0),
                duration: TickDuration::new(1920).expect("dur"),
            },
            Command::AddMidiNote {
                track_id: TrackId::new(1),
                clip_id: ClipId::new(1),
                note,
            },
            Command::AddMidiNote {
                track_id: TrackId::new(1),
                clip_id: ClipId::new(1),
                note: MidiNote {
                    id: NoteId::new(2),
                    pitch: MidiPitch::new(73).expect("pitch"),
                    velocity: MidiVelocity::new(127).expect("vel"),
                    start_offset: Tick::new(0),
                    duration: TickDuration::new(1920).expect("dur"),
                    extra_fields: BTreeMap::new(),
                },
            },
            Command::AddMidiNote {
                track_id: TrackId::new(1),
                clip_id: ClipId::new(1),
                note: MidiNote {
                    id: NoteId::new(3),
                    pitch: MidiPitch::new(76).expect("pitch"),
                    velocity: MidiVelocity::new(127).expect("vel"),
                    start_offset: Tick::new(0),
                    duration: TickDuration::new(1920).expect("dur"),
                    extra_fields: BTreeMap::new(),
                },
            },
        ],
    };
    bus.dispatch(init_tx, &registry).expect("init dispatch");
    (bus, registry)
}

#[test]
fn preview_has_zero_side_effects_and_partial_approval_commits() {
    let (mut bus, registry) = build_synth_project_bus();
    let rev_before = bus.snapshot().revision;
    let mut gateway = BatchPlanGateway::new();

    let submission = MacroPlanSubmission {
        plan_id: String::from("plan-zero-side-effect"),
        expected_revision: Some(rev_before),
        steps: vec![
            MacroPlanStep {
                title: String::from("Rename project"),
                tool_name: String::from("daw_batch_plan_preview"),
                commands: vec![Command::RenameProject {
                    name: NonEmptyString::new("AfterPlan").expect("name"),
                }],
            },
            MacroPlanStep {
                title: String::from("Adjust track gain"),
                tool_name: String::from("daw_batch_plan_preview"),
                commands: vec![Command::SetTrackParams {
                    track_id: TrackId::new(1),
                    name: None,
                    gain_db: Some(GainDb::new(-3.0).expect("gain")),
                    pan: None,
                    mute: None,
                    solo: None,
                }],
            },
        ],
        preview_window: PreviewWindowPolicy::AutoAffectedWindow {
            max_duration_secs: 1.0,
        },
        sample_rate_hz: 48_000,
        render_seed: 7,
        gate_policy: None,
        skip_acoustic_preview: true,
    };

    let preview = gateway
        .preview(&bus, &submission, Actor::Agent, &registry)
        .expect("preview should succeed");

    assert_eq!(bus.snapshot().revision, rev_before);
    assert_eq!(bus.snapshot().name.as_str(), "BatchPreviewDemo");
    assert_eq!(preview.phase, MacroPlanPhase::AwaitingApproval);
    assert_eq!(preview.step_count, 2);
    assert_eq!(preview.total_command_count, 2);
    assert_eq!(preview.effective_risk, CommandRisk::Mutating);
    assert!(preview.approval_ready);

    let first_hunk = preview.hunks[0].hunk_id.clone();
    let mut selected = BTreeSet::new();
    selected.insert(first_hunk.clone());

    let approve_req = BatchPlanApproveRequest {
        plan_id: String::from("plan-zero-side-effect"),
        transaction_id: TransactionId::new(2),
        label: String::from("Approve rename only"),
        selection: CommitSelection::Partial {
            selected_hunk_ids: selected,
            selected_track_ids: BTreeSet::new(),
        },
        allow_gate_warning: false,
    };

    let approved = gateway
        .approve(&mut bus, &approve_req, Actor::Human, &registry)
        .expect("partial approve should succeed");

    assert_eq!(approved.phase, MacroPlanPhase::Committed);
    assert!(approved.partial);
    assert_eq!(approved.applied_hunk_ids, vec![first_hunk]);
    assert_eq!(bus.snapshot().name.as_str(), "AfterPlan");
    assert!((bus.snapshot().tracks[&TrackId::new(1)].gain_db.get() - 0.0).abs() < 1e-6);
}

#[test]
fn failed_step_rolls_back_atomically_with_zero_live_mutation() {
    let (bus, registry) = build_synth_project_bus();
    let rev_before = bus.snapshot().revision;
    let mut gateway = BatchPlanGateway::new();

    let submission = MacroPlanSubmission {
        plan_id: String::from("plan-atomic-rollback"),
        expected_revision: Some(rev_before),
        steps: vec![
            MacroPlanStep {
                title: String::from("Valid step 1"),
                tool_name: String::from("daw_batch_plan_preview"),
                commands: vec![Command::RenameProject {
                    name: NonEmptyString::new("ShouldNotPersist").expect("name"),
                }],
            },
            MacroPlanStep {
                title: String::from("Invalid step 2"),
                tool_name: String::from("daw_batch_plan_preview"),
                commands: vec![Command::RemoveTrack {
                    track_id: TrackId::new(999),
                }],
            },
        ],
        preview_window: PreviewWindowPolicy::default(),
        sample_rate_hz: 48_000,
        render_seed: 0,
        gate_policy: None,
        skip_acoustic_preview: true,
    };

    let err = gateway
        .preview(&bus, &submission, Actor::Agent, &registry)
        .expect_err("invalid step must fail and rollback");

    assert!(matches!(
        err,
        BatchPlanError::StepStagingRolledBack { step_index: 1, .. }
    ));
    assert_eq!(gateway.pending_count(), 0);
    assert_eq!(bus.snapshot().revision, rev_before);
    assert_eq!(bus.snapshot().name.as_str(), "BatchPreviewDemo");
}

#[test]
fn overload_gain_triggers_clipping_warning_and_blocks_approval_without_override() {
    let (mut bus, registry) = build_synth_project_bus();
    let mut gateway = BatchPlanGateway::new();

    let submission = MacroPlanSubmission {
        plan_id: String::from("plan-overload"),
        expected_revision: Some(bus.snapshot().revision),
        steps: vec![MacroPlanStep {
            title: String::from("Extreme gain boost and stacked loud tracks"),
            tool_name: String::from("daw_batch_plan_preview"),
            commands: vec![
                Command::SetTrackParams {
                    track_id: TrackId::new(1),
                    name: None,
                    gain_db: Some(GainDb::new(12.0).expect("gain")),
                    pan: None,
                    mute: None,
                    solo: None,
                },
                Command::AddTrack {
                    track_id: TrackId::new(2),
                    name: NonEmptyString::new("Boost2").expect("name"),
                    gain_db: GainDb::new(12.0).expect("gain"),
                    pan: Pan::new(0.0).expect("pan"),
                    patch: PatchGraph::new(PatchNode {
                        id: PatchNodeId::new(1),
                        kind: NodeKindId::new(NODE_KIND_SYNTH_PLUCK).expect("kind"),
                        bypass: false,
                        params: BTreeMap::new(),
                        extra_fields: BTreeMap::new(),
                    }),
                },
                Command::AddMidiClip {
                    track_id: TrackId::new(2),
                    clip_id: ClipId::new(2),
                    name: NonEmptyString::new("BoostClip2").expect("name"),
                    start: Tick::new(0),
                    duration: TickDuration::new(1920).expect("dur"),
                },
                Command::AddMidiNote {
                    track_id: TrackId::new(2),
                    clip_id: ClipId::new(2),
                    note: MidiNote {
                        id: NoteId::new(10),
                        pitch: MidiPitch::new(69).expect("pitch"),
                        velocity: MidiVelocity::new(127).expect("vel"),
                        start_offset: Tick::new(0),
                        duration: TickDuration::new(1920).expect("dur"),
                        extra_fields: BTreeMap::new(),
                    },
                },
                Command::AddMidiNote {
                    track_id: TrackId::new(2),
                    clip_id: ClipId::new(2),
                    note: MidiNote {
                        id: NoteId::new(11),
                        pitch: MidiPitch::new(73).expect("pitch"),
                        velocity: MidiVelocity::new(127).expect("vel"),
                        start_offset: Tick::new(0),
                        duration: TickDuration::new(1920).expect("dur"),
                        extra_fields: BTreeMap::new(),
                    },
                },
                Command::AddMidiNote {
                    track_id: TrackId::new(2),
                    clip_id: ClipId::new(2),
                    note: MidiNote {
                        id: NoteId::new(12),
                        pitch: MidiPitch::new(76).expect("pitch"),
                        velocity: MidiVelocity::new(127).expect("vel"),
                        start_offset: Tick::new(0),
                        duration: TickDuration::new(1920).expect("dur"),
                        extra_fields: BTreeMap::new(),
                    },
                },
            ],
        }],
        preview_window: PreviewWindowPolicy::AutoAffectedWindow {
            max_duration_secs: 0.5,
        },
        sample_rate_hz: 48_000,
        render_seed: 42,
        gate_policy: None,
        skip_acoustic_preview: false,
    };

    let preview = gateway
        .preview(&bus, &submission, Actor::Agent, &registry)
        .expect("preview should render");

    let window = preview.preview_window.expect("window");
    assert!(window.duration_secs <= 0.55);
    assert!(window.duration_secs <= HARD_MAX_PREVIEW_WINDOW_SECS);
    assert!(!preview.approval_ready);
    assert!(preview.clip_warning_zh.is_some());

    let blocked = gateway.approve(
        &mut bus,
        &BatchPlanApproveRequest {
            plan_id: String::from("plan-overload"),
            transaction_id: TransactionId::new(2),
            label: String::from("Try approve without override"),
            selection: CommitSelection::All,
            allow_gate_warning: false,
        },
        Actor::Human,
        &registry,
    );
    assert!(matches!(blocked, Err(BatchPlanError::GateBlocked { .. })));
}

#[test]
fn validator_enforces_quotas_revision_and_window_hard_cap() {
    let (bus, registry) = build_synth_project_bus();
    let mut gateway = BatchPlanGateway::new();

    let too_many_steps: Vec<MacroPlanStep> = (0..=MAX_PLAN_STEPS)
        .map(|idx| MacroPlanStep {
            title: format!("Step {idx}"),
            tool_name: String::from("daw_batch_plan_preview"),
            commands: vec![Command::RenameProject {
                name: NonEmptyString::new("X").expect("name"),
            }],
        })
        .collect();

    let err_steps = gateway.preview(
        &bus,
        &MacroPlanSubmission {
            plan_id: String::from("too-many"),
            expected_revision: None,
            steps: too_many_steps,
            preview_window: PreviewWindowPolicy::default(),
            sample_rate_hz: 48_000,
            render_seed: 0,
            gate_policy: None,
            skip_acoustic_preview: true,
        },
        Actor::Agent,
        &registry,
    );
    assert!(matches!(
        err_steps,
        Err(BatchPlanError::TooManySteps { .. })
    ));

    let err_rev = gateway.preview(
        &bus,
        &MacroPlanSubmission {
            plan_id: String::from("rev-conflict"),
            expected_revision: Some(ProjectRevision::new(999)),
            steps: vec![MacroPlanStep {
                title: String::from("Step"),
                tool_name: String::from("daw_batch_plan_preview"),
                commands: vec![Command::RenameProject {
                    name: NonEmptyString::new("X").expect("name"),
                }],
            }],
            preview_window: PreviewWindowPolicy::default(),
            sample_rate_hz: 48_000,
            render_seed: 0,
            gate_policy: None,
            skip_acoustic_preview: true,
        },
        Actor::Agent,
        &registry,
    );
    assert!(matches!(
        err_rev,
        Err(BatchPlanError::RevisionConflict { .. })
    ));

    let err_cap = gateway.preview(
        &bus,
        &MacroPlanSubmission {
            plan_id: String::from("cap-exceeded"),
            expected_revision: None,
            steps: vec![MacroPlanStep {
                title: String::from("Step"),
                tool_name: String::from("daw_batch_plan_preview"),
                commands: vec![Command::RenameProject {
                    name: NonEmptyString::new("X").expect("name"),
                }],
            }],
            preview_window: PreviewWindowPolicy::AutoAffectedWindow {
                max_duration_secs: 20.0,
            },
            sample_rate_hz: 48_000,
            render_seed: 0,
            gate_policy: None,
            skip_acoustic_preview: true,
        },
        Actor::Agent,
        &registry,
    );
    assert!(matches!(
        err_cap,
        Err(BatchPlanError::InvalidPreviewWindow { .. })
    ));
}

#[test]
fn batch_plan_tool_schemas_pass_strictness_audit() {
    let descriptors = batch_plan_tool_descriptors();
    assert_eq!(descriptors.len(), 2);
    for tool in &descriptors {
        let report = audit_schema_strictness(&tool.input_schema);
        assert!(
            report.violations.is_empty(),
            "tool {} had schema findings: {:?}",
            tool.name,
            report.violations
        );
    }
}
