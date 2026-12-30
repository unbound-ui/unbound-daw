pub mod diff;
pub mod engine;
pub mod ledger;
pub mod policy;
pub mod rollback;
pub mod types;

#[cfg(test)]
mod tests;

pub use diff::{
    DiffChangeKind, DiffEntry, DryRunDiffReport, compute_dry_run_diff, compute_snapshot_hash,
};
pub use engine::{CopilotAuditEngine, EvaluatedActionOutcome};
pub use ledger::{AuditLedgerEntry, CopilotAuditLedger, GENESIS_HASH, LedgerVerificationReport};
pub use policy::{CopilotGuardrailPolicy, PolicyEvaluationContext, QuotaPolicy, QuotaTracker};
pub use rollback::{
    RollbackCheckpoint, RollbackCheckpointRegistry, RollbackExecutionReport, RollbackTokenStatus,
};
pub use types::{
    ActionMutation, AuditError, CopilotActionEnvelope, EntityState, GuardrailViolation,
    PolicyDecision, PolicyDecisionKind, ProjectStateSnapshot, RiskTier,
};
