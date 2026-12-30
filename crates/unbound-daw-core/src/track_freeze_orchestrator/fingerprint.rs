use crate::automation::AutomationTarget;
use crate::id::TrackId;
use crate::model::Project;

use super::planner::partition_nodes_for_scope;
use super::{
    FreezeDependencyFingerprint, FreezeOrchestratorError, FreezeScopeMode, validate_sample_rate,
};

pub const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[must_use]
pub const fn fnv1a_64_update(mut hash: u64, bytes: &[u8]) -> u64 {
    let mut idx = 0;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
        idx += 1;
    }
    hash
}

#[must_use]
pub const fn fnv1a_64_bytes(bytes: &[u8]) -> u64 {
    fnv1a_64_update(FNV1A_OFFSET_BASIS, bytes)
}

fn hash_serializable<T: serde::Serialize>(
    mut hash: u64,
    value: &T,
) -> Result<u64, FreezeOrchestratorError> {
    let bytes = serde_json::to_vec(value)
        .map_err(|err| FreezeOrchestratorError::SerializationError(err.to_string()))?;
    hash = fnv1a_64_update(hash, &(bytes.len() as u64).to_le_bytes());
    hash = fnv1a_64_update(hash, &bytes);
    Ok(hash)
}

fn lane_targets_track(target: &AutomationTarget, track_id: TrackId) -> bool {
    match target {
        AutomationTarget::TrackGainDb { track_id: id }
        | AutomationTarget::TrackPan { track_id: id }
        | AutomationTarget::TrackSendGainDb { track_id: id, .. }
        | AutomationTarget::TrackNodeParam { track_id: id, .. } => *id == track_id,
        _ => false,
    }
}

pub fn compute_track_freeze_fingerprint(
    project: &Project,
    track_id: TrackId,
    scope: FreezeScopeMode,
    pdc_samples: u32,
    sample_rate_hz: u32,
) -> Result<FreezeDependencyFingerprint, FreezeOrchestratorError> {
    validate_sample_rate(sample_rate_hz)?;
    let track = project
        .tracks
        .get(&track_id)
        .ok_or(FreezeOrchestratorError::TrackNotFound(track_id))?;

    let mut clips_hash = fnv1a_64_bytes(b"clips_v1");
    for (clip_id, clip) in &track.clips {
        clips_hash = fnv1a_64_update(clips_hash, &clip_id.get().to_le_bytes());
        clips_hash = hash_serializable(clips_hash, clip)?;
    }
    clips_hash = fnv1a_64_update(clips_hash, b"|audio_clips|");
    for (audio_clip_id, audio_clip) in &track.audio_clips {
        clips_hash = fnv1a_64_update(clips_hash, &audio_clip_id.get().to_le_bytes());
        clips_hash = hash_serializable(clips_hash, audio_clip)?;
        if let Some(asset) = project.audio_assets.get(&audio_clip.asset_id) {
            clips_hash = hash_serializable(clips_hash, asset)?;
        }
    }

    let (frozen_nodes, _) = partition_nodes_for_scope(&track.patch, scope);
    let mut dsp_hash = fnv1a_64_bytes(b"dsp_chain_v1");
    dsp_hash = hash_serializable(dsp_hash, &scope)?;
    for node_id in &frozen_nodes {
        if let Some(node) = track.patch.nodes.get(node_id) {
            dsp_hash = fnv1a_64_update(dsp_hash, &node_id.get().to_le_bytes());
            dsp_hash = hash_serializable(dsp_hash, node)?;
        }
    }
    dsp_hash = fnv1a_64_update(dsp_hash, b"|edges|");
    for (edge_id, edge) in &track.patch.edges {
        if frozen_nodes.binary_search(&edge.from.node_id).is_ok()
            || frozen_nodes.binary_search(&edge.to.node_id).is_ok()
        {
            dsp_hash = fnv1a_64_update(dsp_hash, &edge_id.get().to_le_bytes());
            dsp_hash = hash_serializable(dsp_hash, edge)?;
        }
    }

    let mut automation_hash = fnv1a_64_bytes(b"automation_v1");
    for (lane_id, lane) in &project.automation_lanes {
        if lane_targets_track(&lane.target, track_id) {
            automation_hash = fnv1a_64_update(automation_hash, &lane_id.get().to_le_bytes());
            automation_hash = hash_serializable(automation_hash, lane)?;
        }
    }

    let mut combined = fnv1a_64_bytes(b"freeze_fp_v1");
    combined = fnv1a_64_update(combined, &track_id.get().to_le_bytes());
    combined = fnv1a_64_update(combined, &clips_hash.to_le_bytes());
    combined = fnv1a_64_update(combined, &dsp_hash.to_le_bytes());
    combined = fnv1a_64_update(combined, &automation_hash.to_le_bytes());
    combined = fnv1a_64_update(combined, &pdc_samples.to_le_bytes());
    combined = fnv1a_64_update(combined, &sample_rate_hz.to_le_bytes());

    Ok(FreezeDependencyFingerprint {
        track_id: track_id.get(),
        clips_fnv1a: clips_hash,
        dsp_chain_fnv1a: dsp_hash,
        automation_fnv1a: automation_hash,
        pdc_samples,
        sample_rate_hz,
        combined_fnv1a: combined,
    })
}
