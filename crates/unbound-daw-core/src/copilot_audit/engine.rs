use crate::copilot_audit::diff::{DryRunDiffReport, compute_dry_run_diff};
use crate::copilot_audit::ledger::{CopilotAuditLedger, LedgerVerificationReport};
use crate::copilot_audit::policy::{CopilotGuardrailPolicy, PolicyEvaluationContext, QuotaTracker};
use crate::copilot_audit::rollback::{
    RollbackCheckpoint, RollbackCheckpointRegistry, RollbackExecutionReport,
};
use crate::copilot_audit::types::{
    AuditError, CopilotActionEnvelope, PolicyDecision, ProjectStateSnapshot,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvaluatedActionOutcome {
    pub decision: PolicyDecision,
    pub diff_report: DryRunDiffReport,
    pub checkpoint: Option<RollbackCheckpoint>,
    pub ledger_sequence: u64,
    pub ledger_entry_hash: String,
}

#[derive(Debug, Clone)]
pub struct CopilotAuditEngine {
    policy: CopilotGuardrailPolicy,
    quota_tracker: QuotaTracker,
    ledger: CopilotAuditLedger,
    checkpoints: RollbackCheckpointRegistry,
    default_checkpoint_ttl_ms: u64,
    default_max_revision_span: u64,
}

impl CopilotAuditEngine {
    #[must_use]
    pub fn new(
        policy: CopilotGuardrailPolicy,
        default_checkpoint_ttl_ms: u64,
        default_max_revision_span: u64,
    ) -> Self {
        Self {
            policy,
            quota_tracker: QuotaTracker::new(),
            ledger: CopilotAuditLedger::new(),
            checkpoints: RollbackCheckpointRegistry::new(),
            default_checkpoint_ttl_ms,
            default_max_revision_span,
        }
    }

    #[must_use]
    pub const fn policy(&self) -> &CopilotGuardrailPolicy {
        &self.policy
    }

    #[must_use]
    pub const fn ledger(&self) -> &CopilotAuditLedger {
        &self.ledger
    }

    #[must_use]
    pub const fn checkpoints(&self) -> &RollbackCheckpointRegistry {
        &self.checkpoints
    }

    #[must_use]
    pub const fn quota_tracker(&self) -> &QuotaTracker {
        &self.quota_tracker
    }

    pub fn evaluate_and_record(
        &mut self,
        snapshot: &ProjectStateSnapshot,
        envelope: &CopilotActionEnvelope,
    ) -> Result<EvaluatedActionOutcome, AuditError> {
        let diff_report =
            compute_dry_run_diff(snapshot, envelope, &self.policy.protected_entities)?;

        let decision = self.policy.evaluate_action(
            envelope,
            PolicyEvaluationContext {
                current_revision: snapshot.revision,
                dry_run_report: Some(&diff_report),
                quota_tracker: &self.quota_tracker,
            },
        )?;

        let mut checkpoint = None;
        if decision.is_allowed() && !envelope.dry_run && decision.effective_risk_tier.is_mutating()
        {
            let checkpoint_id = format!("chk-{}", envelope.action_id);
            let expires_at_ms = envelope
                .timestamp_ms
                .saturating_add(self.default_checkpoint_ttl_ms);
            let created = self.checkpoints.create_checkpoint(
                checkpoint_id,
                envelope.session_id.clone(),
                snapshot,
                vec![envelope.action_id.clone()],
                envelope.timestamp_ms,
                expires_at_ms,
                self.default_max_revision_span,
            )?;
            checkpoint = Some(created);
        }

        if decision.is_allowed() {
            self.quota_tracker.record_action(
                &envelope.session_id,
                decision.effective_risk_tier,
                envelope.timestamp_ms,
            );
        }

        let entry = self.ledger.append(
            envelope,
            decision.effective_risk_tier,
            decision.kind,
            Some(diff_report.diff_digest.clone()),
            checkpoint.as_ref().map(|item| item.checkpoint_id.clone()),
        )?;

        Ok(EvaluatedActionOutcome {
            decision,
            diff_report,
            checkpoint,
            ledger_sequence: entry.sequence,
            ledger_entry_hash: entry.entry_hash.clone(),
        })
    }

    pub fn execute_rollback(
        &mut self,
        token: &RollbackCheckpoint,
        session_id: &str,
        current_revision: u64,
        now_ms: u64,
    ) -> Result<RollbackExecutionReport, AuditError> {
        self.checkpoints
            .execute_rollback(token, session_id, current_revision, now_ms)
    }

    pub fn verify_ledger(&self) -> Result<LedgerVerificationReport, AuditError> {
        self.ledger.verify_chain()
    }
}
