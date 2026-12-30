mod manager;
mod partial_commit;
mod rebase;
mod step;
mod types;

pub use manager::PlanSandboxManager;
pub use step::{PlanStep, PlanStepSummary, ProposalSandbox};
pub use types::{
    CommitSelection, HunkId, MissingHunkDependency, ProposalSlot, RebaseConflictReport,
    SandboxCommitOutcome, SandboxCommitRequest, SandboxConflict, SandboxConflictKind, SandboxError,
    SandboxHunk, SandboxRegionBounds, SandboxSlot, SlotComparisonEntry, SlotComparisonReport,
    StageStepOutcome, StageStepRequest, StepId,
};
