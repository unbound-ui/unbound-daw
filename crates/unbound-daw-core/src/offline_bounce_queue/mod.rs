pub mod loader_stage;
pub mod parity_guard;
pub mod queue;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::disk_stream_cache::WatermarkLevel;
use crate::id::TrackId;

pub use loader_stage::{
    FAST_LOAD_L0_BUDGET_MS, FAST_LOAD_L1_BUDGET_MS, FastLoadBatchItem, FastLoadStageMetrics,
    FastLoadTrackDescriptor, ProjectFastLoadScheduler,
};
pub use parity_guard::{
    MAX_RT_OFFLINE_ABS_DIFF, compute_rt_offline_max_abs_diff, verify_bounce_determinism_proof,
};
pub use queue::{BounceJobRecord, BounceJobStatus, OfflineBounceQueue};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BounceJobPriority {
    FreezeUrgent,
    StemBounce,
    MixdownBatch,
}

impl BounceJobPriority {
    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::FreezeUrgent => 0,
            Self::StemBounce => 1,
            Self::MixdownBatch => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectLoadStage {
    L0SkeletonMetadata,
    L1ViewportPeakPyramids,
    L2BackgroundStreamPrefetch,
    ReadyInteractive,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BounceDeterminismProof {
    pub job_id: u64,
    pub control_room_bypass_verified: bool,
    pub output_sha256_hex: String,
    pub rt_offline_max_abs_diff: f32,
    pub peak_pyramid_registered: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BounceJobSpec {
    pub job_id: u64,
    pub track_id: TrackId,
    pub priority: BounceJobPriority,
    pub label_zh: String,
    pub estimated_frames: u64,
    pub estimated_memory_bytes: usize,
    pub control_room_offline_bypass: bool,
    pub register_peak_pyramid: bool,
    pub register_stream_cache: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct BounceQueueMetrics {
    pub queued_count: usize,
    pub running_count: usize,
    pub completed_count: usize,
    pub failed_count: usize,
    pub cancelled_count: usize,
    pub throttled_low_priority_count: u64,
    pub last_watermark: WatermarkLevel,
    pub stream_cache_registered_count: usize,
    pub peak_pyramid_registered_count: usize,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum BounceQueueError {
    #[error("control room offline_bypass must be verified before bounce execution")]
    ControlRoomBypassNotVerified,
    #[error("invalid bounce job specification: {0}")]
    InvalidSpec(String),
    #[error("bounce job {0} not found")]
    JobNotFound(u64),
    #[error("bounce job {job_id} is in invalid state {status:?} for operation")]
    InvalidJobState {
        job_id: u64,
        status: BounceJobStatus,
    },
    #[error("rt/offline determinism diff {max_abs_diff} exceeds limit {limit}")]
    DeterminismParityExceeded { max_abs_diff: f32, limit: f32 },
    #[error("determinism proof sha256 must be 64 lowercase hex characters")]
    InvalidSha256Hex,
    #[error("determinism proof contains non-finite sample diff")]
    NonFiniteParityValue,
    #[error("determinism proof job_id {proof_job_id} does not match target job {expected_job_id}")]
    ProofJobIdMismatch {
        expected_job_id: u64,
        proof_job_id: u64,
    },
}

pub trait OfflineBounceQueuePort {
    fn enqueue(&mut self, spec: BounceJobSpec) -> Result<u64, BounceQueueError>;
    fn cancel(&mut self, job_id: u64) -> bool;
    fn next_runnable(&mut self, watermark: WatermarkLevel) -> Option<BounceJobSpec>;
    fn complete_job(
        &mut self,
        job_id: u64,
        proof: BounceDeterminismProof,
    ) -> Result<(), BounceQueueError>;
    fn metrics(&self) -> BounceQueueMetrics;
}
