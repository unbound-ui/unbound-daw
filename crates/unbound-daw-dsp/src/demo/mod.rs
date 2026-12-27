mod buses;
mod tracks_melodic;
mod tracks_rhythm;

use std::collections::BTreeMap;
use std::sync::Arc;

use unbound_daw_core::id::{BusId, ClipId, NoteId, PatchEdgeId, PatchNodeId, SendId, TrackId};
use unbound_daw_core::model::{MidiNote, MidiPitch, MidiVelocity, Project};
use unbound_daw_core::patch::{
    NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchNode, PortName, PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, Tick, TickDuration, TimeSignature, Timebase,
};

use crate::{DspError, DspNodeRegistry, PORT_AUDIO_IN, PORT_AUDIO_OUT};
use buses::{add_delay_return_bus, add_reverb_return_bus, add_synth_group_bus, build_master_fx};
use tracks_melodic::{add_pad_track, add_pluck_track};
use tracks_rhythm::{add_bass_track, add_drum_track, add_lead_track};

pub const DEMO_BARS: u64 = 4;
pub const DEMO_TOTAL_TICKS: u64 = PPQ * 4 * DEMO_BARS;

pub fn build_demo_project() -> Result<Arc<Project>, DspError> {
    let timebase = Timebase::new(
        BpmMilli::new(120_000)?,
        TimeSignature::new(4, BeatUnit::Quarter)?,
    );
    let mut project = Project::new(NonEmptyString::new("Unbound DAW Builtin Demo")?, timebase);

    let synth_group_id = add_synth_group_bus(&mut project)?;
    let reverb_return_id = add_reverb_return_bus(&mut project)?;
    let delay_return_id = add_delay_return_bus(&mut project)?;

    add_drum_track(&mut project, reverb_return_id)?;
    add_bass_track(&mut project)?;
    add_lead_track(
        &mut project,
        synth_group_id,
        delay_return_id,
        reverb_return_id,
    )?;
    add_pad_track(&mut project, synth_group_id, reverb_return_id)?;
    add_pluck_track(&mut project, synth_group_id, delay_return_id)?;

    project.master_fx = Some(build_master_fx(&mut project)?);

    let registry = DspNodeRegistry::new();
    project.validate(&registry)?;
    Ok(Arc::new(project))
}

pub(super) fn make_node(
    id: PatchNodeId,
    kind: &str,
    params: BTreeMap<ParamKey, ParamValue>,
) -> Result<PatchNode, DspError> {
    Ok(PatchNode {
        id,
        kind: NodeKindId::new(kind)?,
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    })
}

pub(super) fn make_audio_edge(
    id: PatchEdgeId,
    from_node: PatchNodeId,
    to_node: PatchNodeId,
) -> Result<PatchEdge, DspError> {
    Ok(PatchEdge {
        id,
        from: PortRef {
            node_id: from_node,
            port: PortName::new(PORT_AUDIO_OUT)?,
        },
        to: PortRef {
            node_id: to_node,
            port: PortName::new(PORT_AUDIO_IN)?,
        },
        extra_fields: BTreeMap::new(),
    })
}

pub(super) fn push_note(
    project: &mut Project,
    notes: &mut BTreeMap<NoteId, MidiNote>,
    start_offset: u64,
    duration: u64,
    pitch: u8,
    velocity: u8,
) -> Result<(), DspError> {
    let note_id = project
        .id_allocator
        .allocate_note()
        .map_err(|e| DspError::Wav(e.to_string()))?;
    notes.insert(
        note_id,
        MidiNote {
            id: note_id,
            start_offset: Tick::new(start_offset),
            duration: TickDuration::new(duration)?,
            pitch: MidiPitch::new(pitch)?,
            velocity: MidiVelocity::new(velocity)?,
            extra_fields: BTreeMap::new(),
        },
    );
    Ok(())
}

pub(super) fn allocate_track(project: &mut Project) -> Result<TrackId, DspError> {
    project
        .id_allocator
        .allocate_track()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub(super) fn allocate_bus(project: &mut Project) -> Result<BusId, DspError> {
    project
        .id_allocator
        .allocate_bus()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub(super) fn allocate_send(project: &mut Project) -> Result<SendId, DspError> {
    project
        .id_allocator
        .allocate_send()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub(super) fn allocate_node(project: &mut Project) -> Result<PatchNodeId, DspError> {
    project
        .id_allocator
        .allocate_patch_node()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub(super) fn allocate_edge(project: &mut Project) -> Result<PatchEdgeId, DspError> {
    project
        .id_allocator
        .allocate_patch_edge()
        .map_err(|e| DspError::Wav(e.to_string()))
}

pub(super) fn allocate_clip(project: &mut Project) -> Result<ClipId, DspError> {
    project
        .id_allocator
        .allocate_clip()
        .map_err(|e| DspError::Wav(e.to_string()))
}
