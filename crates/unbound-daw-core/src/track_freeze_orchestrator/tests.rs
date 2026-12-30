use std::collections::BTreeMap;

use crate::TrackRecordArm;
use crate::automation::{AutomationCurve, AutomationLane, AutomationPoint, AutomationTarget};
use crate::freeze::TrackFreezeState;
use crate::id::{PatchNodeId, TrackId};
use crate::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use crate::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchGraph, PatchNode,
};
use crate::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};

use super::{
    FreezeInvalidationReason, FreezeOrchestratorError, FreezeScopeMode, FreezeTargetSpec,
    TRACK_FREEZE_BUS_EXTENSION_KEY, TrackFreezeOrchestrator, TrackFreezeOrchestratorPort,
    load_project_freeze_ledger, partition_nodes_for_scope,
};

fn sample_sha256() -> String {
    "a".repeat(64)
}

fn build_sample_project() -> (Project, TrackId, PatchNodeId, PatchNodeId) {
    let mut project = Project::new(
        NonEmptyString::new("商业混音工程".to_string()).expect("project name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
        ),
    );
    let track_id = project.id_allocator.allocate_track().expect("track id");
    let out_id = project.id_allocator.allocate_patch_node().expect("out id");
    let synth_id = project
        .id_allocator
        .allocate_patch_node()
        .expect("synth id");
    let eq_id = project.id_allocator.allocate_patch_node().expect("eq id");

    let out_node = PatchNode {
        id: out_id,
        kind: NodeKindId::new("fx.output".to_string()).expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    let mut synth_node = PatchNode {
        id: synth_id,
        kind: NodeKindId::new("synth.poly".to_string()).expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    synth_node.params.insert(
        ParamKey::new("cutoff".to_string()).expect("key"),
        ParamValue::Float(FiniteF64::new(0.65).expect("f64")),
    );
    let mut eq_node = PatchNode {
        id: eq_id,
        kind: NodeKindId::new("fx.parametric_eq".to_string()).expect("kind"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    eq_node.params.insert(
        ParamKey::new("gain_db".to_string()).expect("key"),
        ParamValue::Float(FiniteF64::new(2.5).expect("f64")),
    );

    let mut patch = PatchGraph::new(out_node);
    patch.nodes.insert(synth_id, synth_node);
    patch.nodes.insert(eq_id, eq_node);

    let clip_id = project.id_allocator.allocate_clip().expect("clip id");
    let note_id = project.id_allocator.allocate_note().expect("note id");
    let mut notes = BTreeMap::new();
    notes.insert(
        note_id,
        MidiNote {
            id: note_id,
            start_offset: Tick::new(0),
            duration: TickDuration::new(480).expect("dur"),
            pitch: MidiPitch::new(60).expect("pitch"),
            velocity: MidiVelocity::new(100).expect("vel"),
            extra_fields: BTreeMap::new(),
        },
    );
    let mut clips = BTreeMap::new();
    clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("主旋律".to_string()).expect("clip name"),
            start: Tick::new(0),
            duration: TickDuration::new(1920).expect("dur"),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );

    let track = Track {
        id: track_id,
        name: NonEmptyString::new("合成器主轨".to_string()).expect("track name"),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).expect("gain"),
        pan: Pan::new(0.0).expect("pan"),
        color_index: 0,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch,
        clips,
        audio_clips: BTreeMap::new(),
        freeze_state: TrackFreezeState::Unfrozen,
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(track_id, track);

    let lane_id = project
        .id_allocator
        .allocate_automation_lane()
        .expect("lane id");
    let pt_id = project
        .id_allocator
        .allocate_automation_point()
        .expect("pt id");
    let mut points = BTreeMap::new();
    points.insert(
        pt_id,
        AutomationPoint {
            id: pt_id,
            tick: Tick::new(480),
            value: FiniteF64::new(0.5).expect("val"),
            curve: AutomationCurve::Linear,
            extra_fields: BTreeMap::new(),
        },
    );
    project.automation_lanes.insert(
        lane_id,
        AutomationLane {
            id: lane_id,
            target: AutomationTarget::TrackGainDb { track_id },
            enabled: true,
            points,
            extra_fields: BTreeMap::new(),
        },
    );

    (project, track_id, synth_id, eq_id)
}

#[test]
fn refuses_freeze_plan_when_control_room_offline_bypass_is_false() {
    let (project, track_id, _, _) = build_sample_project();
    let orchestrator = TrackFreezeOrchestrator::new(48_000, false).expect("orch");
    let err = orchestrator
        .build_freeze_plan(
            &project,
            &[FreezeTargetSpec {
                track_id,
                scope: FreezeScopeMode::FullTrackPreFader,
                sample_rate_hz: 48_000,
                pdc_samples: 64,
                control_room_offline_bypass: true,
            }],
        )
        .expect_err("must reject offline_bypass == false");
    assert_eq!(
        err,
        FreezeOrchestratorError::ControlRoomOfflineBypassRequired
    );

    let orchestrator_ok = TrackFreezeOrchestrator::new(48_000, true).expect("orch");
    let err_target = orchestrator_ok
        .build_freeze_plan(
            &project,
            &[FreezeTargetSpec {
                track_id,
                scope: FreezeScopeMode::FullTrackPreFader,
                sample_rate_hz: 48_000,
                pdc_samples: 64,
                control_room_offline_bypass: false,
            }],
        )
        .expect_err("must reject target offline_bypass == false");
    assert_eq!(
        err_target,
        FreezeOrchestratorError::ControlRoomOfflineBypassRequired
    );
}

#[test]
fn partial_chain_and_instrument_only_scope_partitioning() {
    let (project, track_id, synth_id, eq_id) = build_sample_project();
    let patch = &project.tracks.get(&track_id).expect("track").patch;

    let (full_frozen, full_preserved) =
        partition_nodes_for_scope(patch, FreezeScopeMode::FullTrackPreFader);
    assert_eq!(full_frozen, vec![synth_id, eq_id]);
    assert!(full_preserved.is_empty());

    let (slot0_frozen, slot0_preserved) = partition_nodes_for_scope(
        patch,
        FreezeScopeMode::UpToInsertSlot {
            last_frozen_slot: 0,
        },
    );
    assert_eq!(slot0_frozen, vec![synth_id]);
    assert_eq!(slot0_preserved, vec![eq_id]);

    let (inst_frozen, inst_preserved) =
        partition_nodes_for_scope(patch, FreezeScopeMode::InstrumentOnly);
    assert_eq!(inst_frozen, vec![synth_id]);
    assert_eq!(inst_preserved, vec![eq_id]);
}

#[test]
fn detects_clip_dsp_automation_and_sample_rate_invalidations_precisely() {
    let (mut project, track_id, synth_id, _) = build_sample_project();
    let mut orchestrator = TrackFreezeOrchestrator::new(48_000, true).expect("orch");
    orchestrator.set_track_pdc_samples(track_id, 128);

    let report = orchestrator
        .build_freeze_plan(
            &project,
            &[FreezeTargetSpec {
                track_id,
                scope: FreezeScopeMode::FullTrackPreFader,
                sample_rate_hz: 48_000,
                pdc_samples: 128,
                control_room_offline_bypass: true,
            }],
        )
        .expect("plan");
    assert_eq!(report.entries.len(), 1);
    orchestrator
        .commit_freeze_record(&mut project, &report.entries[0], sample_sha256())
        .expect("commit");
    assert_eq!(
        orchestrator.evaluate_invalidation(&project, track_id),
        FreezeInvalidationReason::UpToDate
    );

    let mut project_clip = project.clone();
    if let Some(track) = project_clip.tracks.get_mut(&track_id)
        && let Some(clip) = track.clips.values_mut().next()
    {
        clip.start = Tick::new(240);
    }
    assert_eq!(
        orchestrator.evaluate_invalidation(&project_clip, track_id),
        FreezeInvalidationReason::ClipEdited
    );

    let mut project_dsp = project.clone();
    if let Some(track) = project_dsp.tracks.get_mut(&track_id)
        && let Some(node) = track.patch.nodes.get_mut(&synth_id)
    {
        node.params.insert(
            ParamKey::new("cutoff".to_string()).expect("key"),
            ParamValue::Float(FiniteF64::new(0.85).expect("f64")),
        );
    }
    assert_eq!(
        orchestrator.evaluate_invalidation(&project_dsp, track_id),
        FreezeInvalidationReason::DspParamChanged
    );

    let mut project_auto = project.clone();
    if let Some(lane) = project_auto.automation_lanes.values_mut().next() {
        lane.enabled = false;
    }
    assert_eq!(
        orchestrator.evaluate_invalidation(&project_auto, track_id),
        FreezeInvalidationReason::AutomationEdited
    );

    let orch_96k = TrackFreezeOrchestrator::new(96_000, true).expect("96k");
    assert_eq!(
        orch_96k.evaluate_invalidation(&project, track_id),
        FreezeInvalidationReason::SampleRateMismatch
    );
}

#[test]
fn freeze_persist_reload_and_lossless_unfreeze_is_byte_equivalent() {
    let (mut project, track_id, synth_id, eq_id) = build_sample_project();
    let baseline_patch_json =
        serde_json::to_vec(&project.tracks.get(&track_id).expect("track").patch)
            .expect("baseline json");

    let orchestrator = TrackFreezeOrchestrator::new(48_000, true).expect("orch");
    let report = orchestrator
        .build_freeze_plan(
            &project,
            &[FreezeTargetSpec {
                track_id,
                scope: FreezeScopeMode::FullTrackPreFader,
                sample_rate_hz: 48_000,
                pdc_samples: 0,
                control_room_offline_bypass: true,
            }],
        )
        .expect("plan");
    orchestrator
        .commit_freeze_record(&mut project, &report.entries[0], sample_sha256())
        .expect("commit");
    assert!(
        project
            .extra_fields
            .contains_key(TRACK_FREEZE_BUS_EXTENSION_KEY)
    );

    let serialized_project = serde_json::to_vec(&project).expect("serialize project");
    let mut reloaded: Project =
        serde_json::from_slice(&serialized_project).expect("deserialize project");
    let ledger = load_project_freeze_ledger(&reloaded);
    assert!(ledger.is_checksum_valid());
    assert_eq!(
        orchestrator.evaluate_invalidation(&reloaded, track_id),
        FreezeInvalidationReason::UpToDate
    );

    let restore = orchestrator
        .apply_unfreeze_record(&mut reloaded, track_id)
        .expect("unfreeze");
    assert_eq!(restore.restore_node_ids, vec![synth_id, eq_id]);
    assert!(
        load_project_freeze_ledger(&reloaded)
            .get(track_id)
            .is_none()
    );

    let restored_patch_json =
        serde_json::to_vec(&reloaded.tracks.get(&track_id).expect("track").patch)
            .expect("restored json");
    assert_eq!(baseline_patch_json, restored_patch_json);
}
