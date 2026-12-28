use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unbound_daw_core::bus::HistoryEntrySummary;
use unbound_daw_core::diff::{DiffOverlaySnapshot, DiffSummary};
use unbound_daw_core::freeze::TrackFreezeState;
use unbound_daw_core::id::{
    AudioClipId, PreviewSessionId, ProjectRevision, TrackId, TransactionId,
};
use unbound_daw_core::model::{BusTarget, Project, Track};
use unbound_daw_core::patch::NodeSpec;
use unbound_daw_core::preview::{PreviewSession, PreviewSlot};
use unbound_daw_core::tempo_map::AudioStretchMode;
use unbound_daw_dsp::registry::DspNodeRegistry;

use crate::error::McpError;
use crate::protocol::schema::{
    RESOURCE_AUDIO_TO_PATCH_SESSION, RESOURCE_AUTOMIX_SESSION, RESOURCE_DSP_REGISTRY,
    RESOURCE_PREVIEW_DIFF_OVERLAY, RESOURCE_PREVIEW_STATUS, RESOURCE_PROJECT_HISTORY,
    RESOURCE_PROJECT_SNAPSHOT, RESOURCE_PROJECT_TRACKS, RESOURCE_TELEMETRY_LAST_REPORT,
};
use crate::service::McpSessionHost;
use crate::telemetry_gate::TelemetryRenderOutcome;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioClipStretchSummary {
    pub clip_id: AudioClipId,
    pub name: String,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub stretch_mode: AudioStretchMode,
    pub stretch_ratio_milli: u32,
    pub source_bpm_milli: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackSummary {
    pub track_id: TrackId,
    pub name: String,
    pub mute: bool,
    pub solo: bool,
    pub gain_db: f64,
    pub pan: f64,
    pub color_index: u8,
    pub output_target: BusTarget,
    pub send_count: usize,
    pub clip_count: usize,
    pub audio_clip_count: usize,
    pub stretched_audio_clip_count: usize,
    pub audio_clips: Vec<AudioClipStretchSummary>,
    pub note_count: usize,
    pub patch_node_count: usize,
    pub patch_node_kinds: Vec<String>,
    #[serde(default)]
    pub is_frozen: bool,
}

impl TrackSummary {
    pub fn from_track(track: &Track) -> Self {
        let note_count = track.clips.values().map(|clip| clip.notes.len()).sum();
        let patch_node_kinds = track
            .patch
            .nodes
            .values()
            .map(|node| node.kind.as_str().to_string())
            .collect();
        let audio_clips: Vec<AudioClipStretchSummary> = track
            .audio_clips
            .values()
            .map(|clip| AudioClipStretchSummary {
                clip_id: clip.id,
                name: clip.name.as_str().to_string(),
                start_tick: clip.start.get(),
                duration_ticks: clip.duration.get(),
                stretch_mode: clip.stretch_mode,
                stretch_ratio_milli: clip.stretch_ratio_milli.get(),
                source_bpm_milli: clip.source_bpm_milli.map(|bpm| bpm.get()),
            })
            .collect();
        let stretched_audio_clip_count = audio_clips
            .iter()
            .filter(|clip| clip.stretch_mode == AudioStretchMode::Wsola)
            .count();
        Self {
            track_id: track.id,
            name: track.name.as_str().to_string(),
            mute: track.mute,
            solo: track.solo,
            gain_db: track.gain_db.get(),
            pan: track.pan.get(),
            color_index: track.color_index,
            output_target: track.output_target,
            send_count: track.sends.len(),
            clip_count: track.clips.len(),
            audio_clip_count: audio_clips.len(),
            stretched_audio_clip_count,
            audio_clips,
            note_count,
            patch_node_count: track.patch.nodes.len(),
            patch_node_kinds,
            is_frozen: matches!(track.freeze_state, TrackFreezeState::Frozen(_)),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistorySnapshotView {
    pub current_revision: ProjectRevision,
    pub can_undo: bool,
    pub can_redo: bool,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub entries: Vec<HistoryEntrySummary>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PreviewStatusSummary {
    pub session_id: PreviewSessionId,
    pub base_revision: ProjectRevision,
    pub active_slot: PreviewSlot,
    pub actor: unbound_daw_core::bus::Actor,
    pub label: String,
    pub last_transaction_id: TransactionId,
    pub step_count: usize,
    pub diff_summary: DiffSummary,
}

impl PreviewStatusSummary {
    pub fn from_session(session: &PreviewSession) -> Self {
        Self {
            session_id: session.id(),
            base_revision: session.base_revision(),
            active_slot: session.active_slot(),
            actor: session.actor(),
            label: session.label().as_str().to_string(),
            last_transaction_id: session.last_transaction_id(),
            step_count: session.step_count(),
            diff_summary: session.detailed_diff().summary.clone(),
        }
    }
}

pub fn build_project_snapshot_value(project: &Project) -> Result<Value, McpError> {
    let effective_tempo_map = project.effective_tempo_map();
    Ok(json!({
        "revision": project.revision,
        "name": project.name,
        "has_custom_tempo_map": project.tempo_map.is_some(),
        "effective_tempo_map": effective_tempo_map,
        "project": project,
    }))
}

pub fn build_tracks_value(project: &Project) -> Result<Value, McpError> {
    let tracks: Vec<TrackSummary> = project
        .tracks
        .values()
        .map(TrackSummary::from_track)
        .collect();
    Ok(json!({
        "revision": project.revision,
        "track_count": tracks.len(),
        "tracks": tracks,
    }))
}

pub fn build_dsp_registry_value(registry: &DspNodeRegistry) -> Result<Value, McpError> {
    let mut specs: Vec<NodeSpec> = registry.iter_specs().cloned().collect();
    specs.sort_by(|a, b| a.kind.as_str().cmp(b.kind.as_str()));
    Ok(json!({
        "node_count": specs.len(),
        "nodes": specs,
    }))
}

pub fn build_history_value(host: &McpSessionHost) -> Result<Value, McpError> {
    let bus = host.bus();
    let view = HistorySnapshotView {
        current_revision: bus.revision(),
        can_undo: bus.can_undo(),
        can_redo: bus.can_redo(),
        undo_depth: bus.undo_depth(),
        redo_depth: bus.redo_depth(),
        entries: bus.history_entries(),
    };
    serde_json::to_value(view).map_err(McpError::Serde)
}

pub fn build_preview_status_value(session: Option<&PreviewSession>) -> Result<Value, McpError> {
    let summary = session.map(PreviewStatusSummary::from_session);
    Ok(json!({
        "active": summary.is_some(),
        "session": summary,
    }))
}

pub fn build_preview_diff_overlay_value(
    overlay: Option<DiffOverlaySnapshot>,
) -> Result<Value, McpError> {
    Ok(json!({
        "active": overlay.is_some(),
        "overlay": overlay,
    }))
}

pub fn build_last_telemetry_value(
    last_report: Option<&TelemetryRenderOutcome>,
) -> Result<Value, McpError> {
    Ok(json!({
        "available": last_report.is_some(),
        "last_report": last_report,
    }))
}

pub fn read_resource(host: &McpSessionHost, uri: &str) -> Result<Value, McpError> {
    match uri {
        RESOURCE_PROJECT_SNAPSHOT => {
            let snapshot = host.bus().snapshot();
            build_project_snapshot_value(&snapshot)
        }
        RESOURCE_PROJECT_TRACKS => {
            let snapshot = host.bus().snapshot();
            build_tracks_value(&snapshot)
        }
        RESOURCE_PROJECT_HISTORY => build_history_value(host),
        RESOURCE_DSP_REGISTRY => build_dsp_registry_value(host.registry()),
        RESOURCE_PREVIEW_STATUS => build_preview_status_value(host.active_preview()),
        RESOURCE_PREVIEW_DIFF_OVERLAY => {
            build_preview_diff_overlay_value(host.preview_diff_overlay())
        }
        RESOURCE_TELEMETRY_LAST_REPORT => build_last_telemetry_value(host.last_telemetry()),
        RESOURCE_AUDIO_TO_PATCH_SESSION => {
            let session = host.active_audio_to_patch_snapshot();
            Ok(json!({
                "available": session.is_some(),
                "session": session,
            }))
        }
        RESOURCE_AUTOMIX_SESSION => {
            let session = host.active_automix_snapshot();
            Ok(json!({
                "available": session.is_some(),
                "session": session,
            }))
        }
        _ => Err(McpError::ResourceNotFound(uri.to_string())),
    }
}
