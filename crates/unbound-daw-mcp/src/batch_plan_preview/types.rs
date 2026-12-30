use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_app::CommandRisk;
use unbound_daw_core::acoustic::{AcousticGatePolicy, GateVerdictStatus};
use unbound_daw_core::bus::Command;
use unbound_daw_core::id::{ProjectRevision, TrackId, TransactionId};
use unbound_daw_core::sandbox::{
    CommitSelection, HunkId, ProposalSlot, SandboxError, SandboxHunk, StepId,
};

use super::acoustic_preview::AcousticPreviewSnapshot;

pub const MAX_PLAN_STEPS: usize = 32;
pub const MAX_PLAN_COMMANDS: usize = 256;
pub const DEFAULT_PREVIEW_WINDOW_SECS: f64 = 8.0;
pub const HARD_MAX_PREVIEW_WINDOW_SECS: f64 = 15.0;
pub const DEFAULT_PREVIEW_SAMPLE_RATE_HZ: u32 = 48_000;
pub const MIN_PREVIEW_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_PREVIEW_SAMPLE_RATE_HZ: u32 = 192_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroPlanPhase {
    Submitted,
    Validated,
    Staged,
    Previewed,
    AwaitingApproval,
    Committed,
    RolledBack,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum PreviewWindowPolicy {
    AutoAffectedWindow {
        #[serde(default = "default_preview_window_secs")]
        max_duration_secs: f64,
    },
    ExplicitRange {
        start_tick: u64,
        end_tick: u64,
    },
}

impl Default for PreviewWindowPolicy {
    fn default() -> Self {
        Self::AutoAffectedWindow {
            max_duration_secs: DEFAULT_PREVIEW_WINDOW_SECS,
        }
    }
}

const fn default_preview_window_secs() -> f64 {
    DEFAULT_PREVIEW_WINDOW_SECS
}

const fn default_sample_rate_hz() -> u32 {
    DEFAULT_PREVIEW_SAMPLE_RATE_HZ
}

fn default_tool_name() -> String {
    String::from("daw_batch_plan_preview")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacroPlanStep {
    pub title: String,
    #[serde(default = "default_tool_name")]
    pub tool_name: String,
    pub commands: Vec<Command>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MacroPlanSubmission {
    pub plan_id: String,
    #[serde(default)]
    pub expected_revision: Option<ProjectRevision>,
    pub steps: Vec<MacroPlanStep>,
    #[serde(default)]
    pub preview_window: PreviewWindowPolicy,
    #[serde(default = "default_sample_rate_hz")]
    pub sample_rate_hz: u32,
    #[serde(default)]
    pub render_seed: u64,
    #[serde(default)]
    pub gate_policy: Option<AcousticGatePolicy>,
    #[serde(default)]
    pub skip_acoustic_preview: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PreviewWindowBounds {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub duration_secs: f64,
    pub clamped_to_hard_cap: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchPlanStepReport {
    pub step_index: usize,
    pub step_id: StepId,
    pub title: String,
    pub command_count: usize,
    pub hunk_ids: Vec<HunkId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BatchPlanPreviewResponse {
    pub plan_id: String,
    pub phase: MacroPlanPhase,
    pub base_revision: ProjectRevision,
    pub slot: ProposalSlot,
    pub effective_risk: CommandRisk,
    pub step_count: usize,
    pub total_command_count: usize,
    pub steps: Vec<BatchPlanStepReport>,
    pub hunks: Vec<SandboxHunk>,
    pub affected_tracks: Vec<TrackId>,
    pub preview_window: Option<PreviewWindowBounds>,
    pub acoustic_preview: Option<AcousticPreviewSnapshot>,
    pub gate_status: Option<GateVerdictStatus>,
    pub clip_warning_zh: Option<String>,
    pub approval_ready: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BatchPlanApproveRequest {
    pub plan_id: String,
    pub transaction_id: TransactionId,
    pub label: String,
    #[serde(default)]
    pub selection: CommitSelection,
    #[serde(default)]
    pub allow_gate_warning: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BatchPlanApproveResponse {
    pub plan_id: String,
    pub phase: MacroPlanPhase,
    pub committed_revision: ProjectRevision,
    pub partial: bool,
    pub applied_hunk_ids: Vec<HunkId>,
    pub total_hunk_count: usize,
    pub gate_warning_acknowledged: bool,
    pub affected_tracks: BTreeSet<TrackId>,
}

#[derive(Debug, Error)]
pub enum BatchPlanError {
    #[error("plan_id must not be empty")]
    EmptyPlanId,
    #[error("plan must contain at least one step")]
    EmptyPlanSteps,
    #[error("plan step count {actual} exceeds maximum {max}")]
    TooManySteps { actual: usize, max: usize },
    #[error("plan command count {actual} exceeds maximum {max}")]
    TooManyCommands { actual: usize, max: usize },
    #[error("step {step_index} has empty title")]
    EmptyStepTitle { step_index: usize },
    #[error("step {step_index} has empty tool_name")]
    EmptyStepToolName { step_index: usize },
    #[error("step {step_index} must contain at least one command")]
    EmptyStepCommands { step_index: usize },
    #[error("sample_rate_hz {actual} out of valid range {min}..={max}")]
    InvalidSampleRate { actual: u32, min: u32, max: u32 },
    #[error("invalid preview window: {reason}")]
    InvalidPreviewWindow { reason: String },
    #[error("base revision conflict: expected {}, actual {}", expected.get(), actual.get())]
    RevisionConflict {
        expected: ProjectRevision,
        actual: ProjectRevision,
    },
    #[error("plan {plan_id} not found in pending preview cache")]
    PlanNotFound { plan_id: String },
    #[error("plan {plan_id} approval blocked by acoustic gate failure")]
    GateBlocked { plan_id: String },
    #[error("step {step_index} staging failed and batch rolled back: {source}")]
    StepStagingRolledBack {
        step_index: usize,
        #[source]
        source: SandboxError,
    },
    #[error("sandbox error: {0}")]
    Sandbox(#[from] SandboxError),
    #[error("timebase conversion error: {0}")]
    Timebase(String),
    #[error("offline render error: {0}")]
    OfflineRender(String),
    #[error("invalid label: {0}")]
    InvalidLabel(String),
}
