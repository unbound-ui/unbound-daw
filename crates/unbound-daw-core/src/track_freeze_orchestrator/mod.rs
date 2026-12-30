pub mod fingerprint;
pub mod ledger;
pub mod persistence;
pub mod planner;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{PatchNodeId, TrackId};
use crate::model::Project;

pub use fingerprint::{
    FNV1A_OFFSET_BASIS, FNV1A_PRIME, compute_track_freeze_fingerprint, fnv1a_64_bytes,
    fnv1a_64_update,
};
pub use ledger::{TrackFreezeLedger, TrackFreezeLedgerEntry};
pub use persistence::{
    TRACK_FREEZE_BUS_EXTENSION_KEY, TRACK_FREEZE_BUS_SCHEMA_VERSION, decode_freeze_bus_value,
    encode_freeze_bus_value, load_project_freeze_ledger, store_project_freeze_ledger,
};
pub use planner::{
    FreezePlanReport, FreezeTargetSpec, TrackFreezeOrchestrator, TrackFreezePlanEntry,
    UnfreezeRestorePlan, partition_nodes_for_scope,
};

pub const MIN_FREEZE_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_FREEZE_SAMPLE_RATE_HZ: u32 = 384_000;
pub const DEFAULT_FREEZE_TAIL_FRAMES: u64 = 48_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum FreezeScopeMode {
    FullTrackPreFader,
    UpToInsertSlot { last_frozen_slot: u16 },
    InstrumentOnly,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreezeDependencyFingerprint {
    pub track_id: u64,
    pub clips_fnv1a: u64,
    pub dsp_chain_fnv1a: u64,
    pub automation_fnv1a: u64,
    pub pdc_samples: u32,
    pub sample_rate_hz: u32,
    pub combined_fnv1a: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FreezeInvalidationReason {
    UpToDate,
    ClipEdited,
    DspParamChanged,
    AutomationEdited,
    SampleRateMismatch,
    AssetMissingOrCorrupt,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FreezeOrchestratorError {
    #[error("track {} not found in project", .0.get())]
    TrackNotFound(TrackId),
    #[error("control room offline_bypass must be true before issuing freeze plan")]
    ControlRoomOfflineBypassRequired,
    #[error("freeze target list must not be empty")]
    EmptyTargets,
    #[error("invalid sample rate {0} Hz for freeze orchestrator")]
    InvalidSampleRate(u32),
    #[error("track {} has no freeze ledger record", .0.get())]
    TrackNotFrozenInLedger(TrackId),
    #[error("freeze ledger checksum mismatch for track {}: expected {expected:#018x}, actual {actual:#018x}", track_id.get())]
    LedgerCorrupted {
        track_id: TrackId,
        expected: u64,
        actual: u64,
    },
    #[error("freeze ledger serialization failed: {0}")]
    SerializationError(String),
}

pub trait TrackFreezeOrchestratorPort {
    fn compute_fingerprint(
        &self,
        project: &Project,
        track_id: TrackId,
        scope: FreezeScopeMode,
    ) -> Result<FreezeDependencyFingerprint, FreezeOrchestratorError>;

    fn evaluate_invalidation(
        &self,
        project: &Project,
        track_id: TrackId,
    ) -> FreezeInvalidationReason;

    fn build_freeze_plan(
        &self,
        project: &Project,
        targets: &[FreezeTargetSpec],
    ) -> Result<FreezePlanReport, FreezeOrchestratorError>;

    fn build_unfreeze_restore_plan(
        &self,
        project: &Project,
        track_id: TrackId,
    ) -> Result<UnfreezeRestorePlan, FreezeOrchestratorError>;
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), FreezeOrchestratorError> {
    if !(MIN_FREEZE_SAMPLE_RATE_HZ..=MAX_FREEZE_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(FreezeOrchestratorError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

pub fn is_instrument_node_kind(kind: &str) -> bool {
    kind.starts_with("synth.")
        || kind.contains("instrument")
        || kind.contains("drum_kit")
        || kind.contains("drum_designer")
}

pub fn collect_sorted_non_output_nodes(
    node_ids: impl IntoIterator<Item = PatchNodeId>,
    output_node: PatchNodeId,
) -> Vec<PatchNodeId> {
    let mut ids: Vec<PatchNodeId> = node_ids
        .into_iter()
        .filter(|id| *id != output_node)
        .collect();
    ids.sort_unstable();
    ids
}
