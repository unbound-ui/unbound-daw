use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::copilot_audit::diff::DryRunDiffReport;
use crate::copilot_audit::types::{
    AuditError, CopilotActionEnvelope, GuardrailViolation, PolicyDecision, PolicyDecisionKind,
    RiskTier,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaPolicy {
    pub max_actions_per_session: usize,
    pub max_destructive_per_session: usize,
    pub rate_limit_window_ms: u64,
    pub max_actions_per_window: usize,
}

impl Default for QuotaPolicy {
    fn default() -> Self {
        Self {
            max_actions_per_session: 120,
            max_destructive_per_session: 5,
            rate_limit_window_ms: 10_000,
            max_actions_per_window: 20,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionUsage {
    pub total_actions: usize,
    pub destructive_actions: usize,
    pub recent_timestamps_ms: Vec<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuotaTracker {
    sessions: BTreeMap<String, SessionUsage>,
}

impl QuotaTracker {
    #[must_use]
    pub fn new() -> Self {
        Self {
            sessions: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn session_usage(&self, session_id: &str) -> Option<&SessionUsage> {
        self.sessions.get(session_id)
    }

    #[must_use]
    pub fn actions_in_window(&self, session_id: &str, now_ms: u64, window_ms: u64) -> usize {
        let Some(usage) = self.sessions.get(session_id) else {
            return 0;
        };
        let window_start = now_ms.saturating_sub(window_ms);
        usage
            .recent_timestamps_ms
            .iter()
            .filter(|&&ts| ts >= window_start && ts <= now_ms)
            .count()
    }

    pub fn record_action(&mut self, session_id: &str, risk_tier: RiskTier, timestamp_ms: u64) {
        let usage = self.sessions.entry(session_id.to_owned()).or_default();
        usage.total_actions = usage.total_actions.saturating_add(1);
        if risk_tier.is_destructive() {
            usage.destructive_actions = usage.destructive_actions.saturating_add(1);
        }
        usage.recent_timestamps_ms.push(timestamp_ms);
    }

    pub fn prune_window(&mut self, session_id: &str, now_ms: u64, window_ms: u64) {
        if let Some(usage) = self.sessions.get_mut(session_id) {
            let window_start = now_ms.saturating_sub(window_ms);
            usage.recent_timestamps_ms.retain(|&ts| ts >= window_start);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopilotGuardrailPolicy {
    pub blocked_tiers: BTreeSet<RiskTier>,
    pub allowed_tools: Option<BTreeSet<String>>,
    pub denied_tools: BTreeSet<String>,
    pub protected_entities: BTreeSet<String>,
    pub max_affected_entities: usize,
    pub max_mutations_per_action: usize,
    pub require_dry_run_for_destructive: bool,
    pub require_explicit_confirmation_for_destructive: bool,
    pub quota: QuotaPolicy,
}

impl Default for CopilotGuardrailPolicy {
    fn default() -> Self {
        Self {
            blocked_tiers: BTreeSet::new(),
            allowed_tools: None,
            denied_tools: BTreeSet::new(),
            protected_entities: BTreeSet::new(),
            max_affected_entities: 32,
            max_mutations_per_action: 128,
            require_dry_run_for_destructive: true,
            require_explicit_confirmation_for_destructive: true,
            quota: QuotaPolicy::default(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PolicyEvaluationContext<'a> {
    pub current_revision: u64,
    pub dry_run_report: Option<&'a DryRunDiffReport>,
    pub quota_tracker: &'a QuotaTracker,
}

impl CopilotGuardrailPolicy {
    pub fn evaluate_action(
        &self,
        envelope: &CopilotActionEnvelope,
        ctx: PolicyEvaluationContext<'_>,
    ) -> Result<PolicyDecision, AuditError> {
        envelope.validate_fields()?;

        let mut hard_violations = Vec::new();
        let mut confirmation_violations = Vec::new();

        let affected_entities = match ctx.dry_run_report {
            Some(report) => report.affected_entities.clone(),
            None => envelope.affected_entity_ids(),
        };

        let inferred_from_mutations = if envelope
            .mutations
            .iter()
            .any(crate::copilot_audit::types::ActionMutation::is_destructive_op)
        {
            RiskTier::Destructive
        } else if !envelope.mutations.is_empty() {
            RiskTier::ReversibleEdit
        } else {
            RiskTier::ReadOnly
        };

        let report_tier = ctx
            .dry_run_report
            .map_or(RiskTier::ReadOnly, |report| report.effective_risk_tier);

        let effective_risk_tier = envelope
            .declared_risk_tier
            .max(inferred_from_mutations)
            .max(report_tier);

        let escalated_from = if effective_risk_tier > envelope.declared_risk_tier {
            Some(envelope.declared_risk_tier)
        } else {
            None
        };

        if effective_risk_tier.is_mutating() && envelope.expected_revision != ctx.current_revision {
            hard_violations.push(GuardrailViolation::RevisionMismatch {
                expected: envelope.expected_revision,
                actual: ctx.current_revision,
            });
        }

        if self.denied_tools.contains(&envelope.tool_name) {
            hard_violations.push(GuardrailViolation::ToolDenied {
                tool_name: envelope.tool_name.clone(),
            });
        }

        if let Some(allowlist) = &self.allowed_tools
            && !allowlist.contains(&envelope.tool_name)
        {
            hard_violations.push(GuardrailViolation::ToolNotInAllowlist {
                tool_name: envelope.tool_name.clone(),
            });
        }

        if self.blocked_tiers.contains(&effective_risk_tier) {
            hard_violations.push(GuardrailViolation::RiskTierBlocked {
                effective_tier: effective_risk_tier,
            });
        }

        for entity_id in &affected_entities {
            if self.protected_entities.contains(entity_id) {
                hard_violations.push(GuardrailViolation::ProtectedEntityTargeted {
                    entity_id: entity_id.clone(),
                });
            }
        }

        if affected_entities.len() > self.max_affected_entities {
            hard_violations.push(GuardrailViolation::AffectedEntityLimitExceeded {
                affected: affected_entities.len(),
                limit: self.max_affected_entities,
            });
        }

        if envelope.mutations.len() > self.max_mutations_per_action {
            hard_violations.push(GuardrailViolation::MutationCountLimitExceeded {
                count: envelope.mutations.len(),
                limit: self.max_mutations_per_action,
            });
        }

        if let Some(usage) = ctx.quota_tracker.session_usage(&envelope.session_id) {
            if usage.total_actions >= self.quota.max_actions_per_session {
                hard_violations.push(GuardrailViolation::SessionActionQuotaExceeded {
                    used: usage.total_actions,
                    limit: self.quota.max_actions_per_session,
                });
            }
            if effective_risk_tier.is_destructive()
                && !envelope.dry_run
                && usage.destructive_actions >= self.quota.max_destructive_per_session
            {
                hard_violations.push(GuardrailViolation::SessionDestructiveQuotaExceeded {
                    used: usage.destructive_actions,
                    limit: self.quota.max_destructive_per_session,
                });
            }
        }

        let in_window = ctx.quota_tracker.actions_in_window(
            &envelope.session_id,
            envelope.timestamp_ms,
            self.quota.rate_limit_window_ms,
        );
        if in_window >= self.quota.max_actions_per_window {
            hard_violations.push(GuardrailViolation::RateLimitExceeded {
                actions_in_window: in_window,
                limit: self.quota.max_actions_per_window,
                window_ms: self.quota.rate_limit_window_ms,
            });
        }

        if effective_risk_tier.is_destructive() && !envelope.dry_run {
            if self.require_dry_run_for_destructive && ctx.dry_run_report.is_none() {
                hard_violations.push(GuardrailViolation::MissingDryRunForHighRisk {
                    effective_tier: effective_risk_tier,
                });
            }
            let has_valid_confirmation = envelope
                .explicit_confirmation_token
                .as_deref()
                .is_some_and(|token| !token.trim().is_empty());
            if self.require_explicit_confirmation_for_destructive && !has_valid_confirmation {
                confirmation_violations.push(GuardrailViolation::MissingExplicitConfirmation {
                    effective_tier: effective_risk_tier,
                });
            }
        }

        if !hard_violations.is_empty() {
            hard_violations.extend(confirmation_violations);
            return Ok(PolicyDecision {
                kind: PolicyDecisionKind::Denied,
                effective_risk_tier,
                escalated_from,
                violations: hard_violations,
            });
        }

        if !confirmation_violations.is_empty() {
            return Ok(PolicyDecision {
                kind: PolicyDecisionKind::RequiresConfirmation,
                effective_risk_tier,
                escalated_from,
                violations: confirmation_violations,
            });
        }

        Ok(PolicyDecision {
            kind: PolicyDecisionKind::Allowed,
            effective_risk_tier,
            escalated_from,
            violations: Vec::new(),
        })
    }
}
