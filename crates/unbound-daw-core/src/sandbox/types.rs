use std::collections::BTreeSet;
use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::acoustic::{AcousticDelta, AcousticGateVerdict};
use crate::bus::{Actor, BusError, Command, CommitOutcome, ConflictEntityRef};
use crate::diff::DiffSummary;
use crate::id::{BusId, ProjectRevision, TrackId, TransactionId};
use crate::patch::NonEmptyString;
use crate::timebase::TickRange;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SandboxSlot {
    #[default]
    Baseline,
    ProposalA,
    ProposalB,
    ProposalC,
}

impl SandboxSlot {
    pub const ALL: [Self; 4] = [
        Self::Baseline,
        Self::ProposalA,
        Self::ProposalB,
        Self::ProposalC,
    ];

    pub const fn as_proposal_slot(self) -> Option<ProposalSlot> {
        match self {
            Self::Baseline => None,
            Self::ProposalA => Some(ProposalSlot::ProposalA),
            Self::ProposalB => Some(ProposalSlot::ProposalB),
            Self::ProposalC => Some(ProposalSlot::ProposalC),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProposalSlot {
    ProposalA,
    ProposalB,
    ProposalC,
}

impl ProposalSlot {
    pub const ALL: [Self; 3] = [Self::ProposalA, Self::ProposalB, Self::ProposalC];

    pub const fn as_sandbox_slot(self) -> SandboxSlot {
        match self {
            Self::ProposalA => SandboxSlot::ProposalA,
            Self::ProposalB => SandboxSlot::ProposalB,
            Self::ProposalC => SandboxSlot::ProposalC,
        }
    }
}

impl From<ProposalSlot> for SandboxSlot {
    fn from(value: ProposalSlot) -> Self {
        value.as_sandbox_slot()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StepId(u64);

impl StepId {
    pub fn new(raw: u64) -> Result<Self, SandboxError> {
        if raw == 0 {
            return Err(SandboxError::ZeroStepId);
        }
        Ok(Self(raw))
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for StepId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "step-{}", self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct HunkId(String);

impl HunkId {
    pub fn new(raw: impl Into<String>) -> Result<Self, SandboxError> {
        let value = raw.into();
        if value.trim().is_empty() {
            return Err(SandboxError::EmptyHunkId);
        }
        Ok(Self(value))
    }

    pub fn from_step_and_index(step_id: StepId, command_index: usize) -> Self {
        Self(format!("step-{}-cmd-{}", step_id.get(), command_index))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for HunkId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SandboxRegionBounds {
    pub range: TickRange,
    pub track_ids: BTreeSet<TrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxHunk {
    pub hunk_id: HunkId,
    pub step_id: StepId,
    pub command_index: usize,
    pub track_id: Option<TrackId>,
    pub bus_id: Option<BusId>,
    pub tick_range: Option<TickRange>,
    pub affected_entities: Vec<ConflictEntityRef>,
    pub depends_on_hunks: Vec<HunkId>,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MissingHunkDependency {
    pub hunk_id: HunkId,
    pub missing_dependency_id: HunkId,
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SandboxConflictKind {
    ProjectMetadata,
    TrackLifecycle,
    TrackParams,
    TrackRegionOverlap,
    TrackPatch,
    TrackSend,
    BusLifecycle,
    BusParams,
    BusFx,
    MasterFx,
    AutomationLane,
    Modulator,
    ModulationRoute,
    AudioAsset,
    EntityIdCollision,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxConflict {
    pub kind: SandboxConflictKind,
    pub entity: ConflictEntityRef,
    pub track_id: Option<TrackId>,
    pub tick_range: Option<TickRange>,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RebaseConflictReport {
    pub base_revision: ProjectRevision,
    pub current_revision: ProjectRevision,
    pub conflicts: Vec<SandboxConflict>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StageStepRequest {
    pub title: NonEmptyString,
    pub tool_name: NonEmptyString,
    pub actor: Actor,
    pub commands: Vec<Command>,
    #[serde(default)]
    pub from_checkpoint: Option<StepId>,
    #[serde(default)]
    pub acoustic_delta: Option<AcousticDelta>,
    #[serde(default)]
    pub gate_verdict: Option<AcousticGateVerdict>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StageStepOutcome {
    pub slot: ProposalSlot,
    pub step_id: StepId,
    pub step_count: usize,
    pub hunk_ids: Vec<HunkId>,
    pub cumulative_summary: DiffSummary,
    pub gate_verdict: Option<AcousticGateVerdict>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case", deny_unknown_fields)]
pub enum CommitSelection {
    #[default]
    All,
    Partial {
        #[serde(default)]
        selected_hunk_ids: BTreeSet<HunkId>,
        #[serde(default)]
        selected_track_ids: BTreeSet<TrackId>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SandboxCommitRequest {
    pub slot: ProposalSlot,
    pub transaction_id: TransactionId,
    pub actor: Actor,
    pub label: NonEmptyString,
    #[serde(default)]
    pub selection: CommitSelection,
    #[serde(default)]
    pub allow_gate_warning: bool,
    #[serde(default)]
    pub gate_verdict_override: Option<AcousticGateVerdict>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SandboxCommitOutcome {
    pub slot: ProposalSlot,
    pub commit: CommitOutcome,
    pub rebased: bool,
    pub partial: bool,
    pub applied_hunk_ids: Vec<HunkId>,
    pub total_hunk_count: usize,
    pub gate_warning_acknowledged: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotComparisonEntry {
    pub slot: ProposalSlot,
    pub title: NonEmptyString,
    pub step_count: usize,
    pub hunk_count: usize,
    pub affected_tracks: Vec<TrackId>,
    pub diff_summary: DiffSummary,
    pub latest_acoustic_delta: Option<AcousticDelta>,
    pub gate_verdict: Option<AcousticGateVerdict>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SlotComparisonReport {
    pub base_revision: ProjectRevision,
    pub active_slot: SandboxSlot,
    pub proposals: Vec<SlotComparisonEntry>,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SandboxError {
    #[error("step id must be greater than zero")]
    ZeroStepId,
    #[error("hunk id must not be empty")]
    EmptyHunkId,
    #[error("proposal slot {0:?} is already open")]
    SlotAlreadyOpen(ProposalSlot),
    #[error("proposal slot {0:?} is not open")]
    SlotNotOpen(ProposalSlot),
    #[error("proposal slot {0:?} has no staged steps to commit")]
    EmptyProposal(ProposalSlot),
    #[error("checkpoint {step_id} not found in slot {slot:?}")]
    CheckpointNotFound { slot: ProposalSlot, step_id: StepId },
    #[error("fork target slot {0:?} must differ from source slot")]
    ForkSameSlot(ProposalSlot),
    #[error("partial commit selection must specify at least one hunk id or track id")]
    EmptySelection,
    #[error("unknown hunk id '{hunk_id}' in slot {slot:?}")]
    UnknownHunkId { slot: ProposalSlot, hunk_id: HunkId },
    #[error("selected track {} has no hunks in slot {slot:?}", track_id.get())]
    UnknownSelectedTrack {
        slot: ProposalSlot,
        track_id: TrackId,
    },
    #[error("partial commit selection is missing {} required dependency hunk(s)", .0.len())]
    MissingDependencies(Vec<MissingHunkDependency>),
    #[error("hard acoustic gate failure blocks commit for slot {slot:?}")]
    HardGateBlocked {
        slot: ProposalSlot,
        verdict: AcousticGateVerdict,
    },
    #[error("acoustic gate warning requires explicit allow_gate_warning=true for slot {slot:?}")]
    GateWarningRequiresConfirmation {
        slot: ProposalSlot,
        verdict: AcousticGateVerdict,
    },
    #[error("rebase conflict detected against revision {} ({} conflict(s))", .0.current_revision.get(), .0.conflicts.len())]
    RebaseConflict(RebaseConflictReport),
    #[error(transparent)]
    Bus(#[from] BusError),
}
