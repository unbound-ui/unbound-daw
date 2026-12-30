use std::collections::BTreeMap;

use crate::bus::{Actor, Command};
use crate::id::{ClipId, IdAllocator, NoteId, PatchNodeId, TrackId};
use crate::model::{GainDb, MidiNote, MidiPitch, MidiVelocity, Pan};
use crate::patch::{NodeKindId, NodeRegistry, NonEmptyString, PatchGraph, PatchNode};
use crate::sandbox::{PlanSandboxManager, ProposalSlot, StageStepOutcome, StageStepRequest};
use crate::timebase::{Tick, TickDuration};

use super::types::{AccompanimentEnsemble, SymbolicAccompError, TrackEventStream};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SandboxEmitConfig {
    pub actor: Actor,
    pub tool_name: NonEmptyString,
    pub clip_start_tick: Tick,
    pub drum_node_kind: NodeKindId,
    pub bass_node_kind: NodeKindId,
    pub harmony_node_kind: NodeKindId,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StagedVariantSummary {
    pub slot: ProposalSlot,
    pub drum_track_id: TrackId,
    pub bass_track_id: TrackId,
    pub harmony_track_id: TrackId,
    pub step_outcomes: Vec<StageStepOutcome>,
}

pub fn build_ensemble_stage_requests(
    ensemble: &AccompanimentEnsemble,
    allocator: &mut IdAllocator,
    config: &SandboxEmitConfig,
) -> Result<(Vec<StageStepRequest>, TrackId, TrackId, TrackId), SymbolicAccompError> {
    let total_duration = TickDuration::new(ensemble.quality.total_ticks.max(1))?;

    let drum_track_id = allocator
        .allocate_track()
        .map_err(|_| SymbolicAccompError::TickOverflow)?;
    let bass_track_id = allocator
        .allocate_track()
        .map_err(|_| SymbolicAccompError::TickOverflow)?;
    let harmony_track_id = allocator
        .allocate_track()
        .map_err(|_| SymbolicAccompError::TickOverflow)?;

    let drum_step = build_track_step(
        "Accompaniment Drums",
        drum_track_id,
        &ensemble.drums,
        total_duration,
        &config.drum_node_kind,
        allocator,
        config,
    )?;

    let bass_step = build_track_step(
        "Accompaniment Bass",
        bass_track_id,
        &ensemble.bass,
        total_duration,
        &config.bass_node_kind,
        allocator,
        config,
    )?;

    let mut combined_harmony = ensemble.harmony.clone();
    if let Some(arp) = &ensemble.arpeggio {
        combined_harmony.events.extend(arp.events.iter().cloned());
        combined_harmony
            .events
            .sort_by_key(|ev| (ev.start_tick, ev.pitch, ev.duration_ticks));
    }

    let harmony_step = build_track_step(
        "Accompaniment Harmony",
        harmony_track_id,
        &combined_harmony,
        total_duration,
        &config.harmony_node_kind,
        allocator,
        config,
    )?;

    Ok((
        vec![drum_step, bass_step, harmony_step],
        drum_track_id,
        bass_track_id,
        harmony_track_id,
    ))
}

pub fn emit_variants_to_sandbox(
    manager: &mut PlanSandboxManager,
    variants: &[AccompanimentEnsemble],
    config: &SandboxEmitConfig,
    registry: &dyn NodeRegistry,
) -> Result<Vec<StagedVariantSummary>, SymbolicAccompError> {
    if variants.is_empty() || variants.len() > ProposalSlot::ALL.len() {
        return Err(SymbolicAccompError::InvalidVariantCount(variants.len()));
    }

    let baseline_alloc = manager.baseline_snapshot().id_allocator.clone();
    let mut results = Vec::with_capacity(variants.len());

    for (idx, variant) in variants.iter().enumerate() {
        let slot = ProposalSlot::ALL[idx];
        let mut slot_alloc = baseline_alloc.clone();
        let title_str = format!("Symbolic Accompaniment Variant {}", idx + 1);
        let title = NonEmptyString::new(title_str)?;
        manager.open_proposal(slot, title, None)?;

        let (steps, drum_track_id, bass_track_id, harmony_track_id) =
            build_ensemble_stage_requests(variant, &mut slot_alloc, config)?;

        let mut step_outcomes = Vec::with_capacity(steps.len());
        for step_req in steps {
            let outcome = manager.stage_step(slot, step_req, registry)?;
            step_outcomes.push(outcome);
        }

        results.push(StagedVariantSummary {
            slot,
            drum_track_id,
            bass_track_id,
            harmony_track_id,
            step_outcomes,
        });
    }

    Ok(results)
}

fn build_track_step(
    step_title: &str,
    track_id: TrackId,
    stream: &TrackEventStream,
    clip_duration: TickDuration,
    node_kind: &NodeKindId,
    allocator: &mut IdAllocator,
    config: &SandboxEmitConfig,
) -> Result<StageStepRequest, SymbolicAccompError> {
    let node_id: PatchNodeId = allocator
        .allocate_patch_node()
        .map_err(|_| SymbolicAccompError::TickOverflow)?;
    let clip_id: ClipId = allocator
        .allocate_clip()
        .map_err(|_| SymbolicAccompError::TickOverflow)?;

    let patch = PatchGraph::new(PatchNode {
        id: node_id,
        kind: node_kind.clone(),
        params: BTreeMap::new(),
        bypass: false,
        extra_fields: BTreeMap::new(),
    });

    let mut commands = Vec::with_capacity(stream.events.len() + 2);
    commands.push(Command::AddTrack {
        track_id,
        name: NonEmptyString::new(stream.track_label.clone())?,
        gain_db: GainDb::new(-3.0)?,
        pan: Pan::new(0.0)?,
        patch,
    });
    commands.push(Command::AddMidiClip {
        track_id,
        clip_id,
        name: NonEmptyString::new(format!("{} Clip", stream.track_label))?,
        start: config.clip_start_tick,
        duration: clip_duration,
    });

    for ev in &stream.events {
        let note_id: NoteId = allocator
            .allocate_note()
            .map_err(|_| SymbolicAccompError::TickOverflow)?;
        let pitch = MidiPitch::new(ev.pitch)
            .map_err(|_| SymbolicAccompError::InvalidMidiPitch(ev.pitch))?;
        let velocity = MidiVelocity::new(ev.velocity)
            .map_err(|_| SymbolicAccompError::InvalidMidiVelocity(ev.velocity))?;
        let duration = TickDuration::new(ev.duration_ticks.max(1))?;
        commands.push(Command::AddMidiNote {
            track_id,
            clip_id,
            note: MidiNote {
                id: note_id,
                start_offset: Tick::new(ev.start_tick),
                duration,
                pitch,
                velocity,
                extra_fields: BTreeMap::new(),
            },
        });
    }

    Ok(StageStepRequest {
        title: NonEmptyString::new(step_title)?,
        tool_name: config.tool_name.clone(),
        actor: config.actor,
        commands,
        from_checkpoint: None,
        acoustic_delta: None,
        gate_verdict: None,
    })
}
