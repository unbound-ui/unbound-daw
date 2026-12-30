use std::collections::BTreeMap;

use unbound_daw_core::ai_session_journal::canonical_project_hash;
use unbound_daw_core::id::BusId;
use unbound_daw_core::model::{BusTarget, Project};
use unbound_daw_core::sandbox::PlanSandboxManager;

use super::types::{BusOutlineNode, ProjectOutline, SandboxSlotBadge, TieredQueryError};

pub fn query_project_outline(
    project: &Project,
    sandbox: Option<&PlanSandboxManager>,
) -> Result<ProjectOutline, TieredQueryError> {
    let state_hash = canonical_project_hash(project)
        .map_err(|err| TieredQueryError::Serialization(err.to_string()))?;

    let mut frozen_tracks = 0usize;
    let mut muted_tracks = 0usize;
    let mut solo_tracks = 0usize;
    let mut total_midi_clips = 0usize;
    let mut total_audio_clips = 0usize;
    let mut total_notes = 0usize;
    let mut project_end_tick = 0u64;
    let mut routed_counts: BTreeMap<BusId, usize> = BTreeMap::new();

    for track in project.tracks.values() {
        if track.freeze_state.is_frozen() {
            frozen_tracks += 1;
        }
        if track.mute {
            muted_tracks += 1;
        }
        if track.solo {
            solo_tracks += 1;
        }
        if let BusTarget::Bus(bus_id) = track.output_target {
            *routed_counts.entry(bus_id).or_insert(0) += 1;
        }
        total_midi_clips += track.clips.len();
        total_audio_clips += track.audio_clips.len();
        for clip in track.clips.values() {
            total_notes += clip.notes.len();
            let end_tick = clip.start.get().saturating_add(clip.duration.get());
            if end_tick > project_end_tick {
                project_end_tick = end_tick;
            }
        }
        for clip in track.audio_clips.values() {
            let end_tick = clip.start.get().saturating_add(clip.duration.get());
            if end_tick > project_end_tick {
                project_end_tick = end_tick;
            }
        }
    }

    let bus_topology = project
        .buses
        .values()
        .map(|bus| BusOutlineNode {
            bus_id: bus.id,
            name: bus.name.as_str().to_string(),
            kind: bus.kind,
            output_target: bus.output_target,
            mute: bus.mute,
            solo: bus.solo,
            routed_track_count: routed_counts.get(&bus.id).copied().unwrap_or(0),
        })
        .collect();

    let active_sandbox_slots = match sandbox {
        Some(mgr) => mgr
            .compare_slots()
            .proposals
            .into_iter()
            .map(|entry| SandboxSlotBadge {
                slot: entry.slot,
                title: entry.title.as_str().to_string(),
                step_count: entry.step_count,
                hunk_count: entry.hunk_count,
            })
            .collect(),
        None => Vec::new(),
    };

    let ts = project.timebase.time_signature();

    Ok(ProjectOutline {
        revision: project.revision,
        state_hash,
        name: project.name.as_str().to_string(),
        bpm_milli: project.timebase.bpm_milli().get(),
        time_signature_numerator: ts.numerator(),
        time_signature_denominator: ts.beat_unit().denominator(),
        total_tracks: project.tracks.len(),
        frozen_tracks,
        muted_tracks,
        solo_tracks,
        bus_count: project.buses.len(),
        total_midi_clips,
        total_audio_clips,
        total_notes,
        total_automation_lanes: project.automation_lanes.len(),
        bus_topology,
        active_sandbox_slots,
        project_end_tick,
    })
}
