use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::bundle::sha256_hex;
use crate::copilot_audit::types::{
    AuditError, CopilotActionEnvelope, PolicyDecisionKind, RiskTier,
};

pub const GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditLedgerEntry {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub action_id: String,
    pub session_id: String,
    pub actor_id: String,
    pub tool_name: String,
    pub idempotency_key: String,
    pub declared_risk_tier: RiskTier,
    pub effective_risk_tier: RiskTier,
    pub decision_kind: PolicyDecisionKind,
    pub dry_run: bool,
    pub diff_digest: Option<String>,
    pub checkpoint_id: Option<String>,
    pub prev_hash: String,
    pub entry_hash: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerVerificationReport {
    pub entry_count: usize,
    pub head_hash: String,
    pub verified: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopilotAuditLedger {
    entries: Vec<AuditLedgerEntry>,
}

impl CopilotAuditLedger {
    #[must_use]
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    #[must_use]
    pub fn entries(&self) -> &[AuditLedgerEntry] {
        &self.entries
    }

    #[must_use]
    pub fn entries_mut(&mut self) -> &mut [AuditLedgerEntry] {
        &mut self.entries
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub fn head_hash(&self) -> &str {
        self.entries
            .last()
            .map_or(GENESIS_HASH, |entry| entry.entry_hash.as_str())
    }

    pub fn append(
        &mut self,
        envelope: &CopilotActionEnvelope,
        effective_risk_tier: RiskTier,
        decision_kind: PolicyDecisionKind,
        diff_digest: Option<String>,
        checkpoint_id: Option<String>,
    ) -> Result<&AuditLedgerEntry, AuditError> {
        envelope.validate_fields()?;

        if self
            .entries
            .iter()
            .any(|existing| existing.action_id == envelope.action_id)
        {
            return Err(AuditError::DuplicateActionId {
                action_id: envelope.action_id.clone(),
            });
        }

        let sequence = u64::try_from(self.entries.len())
            .unwrap_or(u64::MAX)
            .saturating_add(1);
        let prev_hash = self.head_hash().to_owned();

        let entry_hash = compute_entry_hash(
            sequence,
            envelope.timestamp_ms,
            &envelope.action_id,
            &envelope.session_id,
            &envelope.actor_id,
            &envelope.tool_name,
            &envelope.idempotency_key,
            envelope.declared_risk_tier,
            effective_risk_tier,
            decision_kind,
            envelope.dry_run,
            diff_digest.as_deref(),
            checkpoint_id.as_deref(),
            &prev_hash,
        )?;

        self.entries.push(AuditLedgerEntry {
            sequence,
            timestamp_ms: envelope.timestamp_ms,
            action_id: envelope.action_id.clone(),
            session_id: envelope.session_id.clone(),
            actor_id: envelope.actor_id.clone(),
            tool_name: envelope.tool_name.clone(),
            idempotency_key: envelope.idempotency_key.clone(),
            declared_risk_tier: envelope.declared_risk_tier,
            effective_risk_tier,
            decision_kind,
            dry_run: envelope.dry_run,
            diff_digest,
            checkpoint_id,
            prev_hash,
            entry_hash,
        });

        self.entries
            .last()
            .ok_or_else(|| AuditError::SerializationFailed("ledger append failed".to_owned()))
    }

    pub fn verify_chain(&self) -> Result<LedgerVerificationReport, AuditError> {
        let mut expected_prev = GENESIS_HASH.to_owned();
        let mut seen_action_ids = BTreeSet::new();

        for (index, entry) in self.entries.iter().enumerate() {
            let expected_seq = u64::try_from(index).unwrap_or(u64::MAX).saturating_add(1);
            if entry.sequence != expected_seq {
                return Err(AuditError::SequenceDiscontinuity {
                    index,
                    expected: expected_seq,
                    actual: entry.sequence,
                });
            }
            if !seen_action_ids.insert(entry.action_id.as_str()) {
                return Err(AuditError::DuplicateActionId {
                    action_id: entry.action_id.clone(),
                });
            }
            if entry.prev_hash != expected_prev {
                return Err(AuditError::ChainBroken {
                    sequence: entry.sequence,
                    expected: expected_prev,
                    actual: entry.prev_hash.clone(),
                });
            }
            let recomputed = compute_entry_hash(
                entry.sequence,
                entry.timestamp_ms,
                &entry.action_id,
                &entry.session_id,
                &entry.actor_id,
                &entry.tool_name,
                &entry.idempotency_key,
                entry.declared_risk_tier,
                entry.effective_risk_tier,
                entry.decision_kind,
                entry.dry_run,
                entry.diff_digest.as_deref(),
                entry.checkpoint_id.as_deref(),
                &entry.prev_hash,
            )?;
            if entry.entry_hash != recomputed {
                return Err(AuditError::EntryHashMismatch {
                    sequence: entry.sequence,
                    expected: recomputed,
                    actual: entry.entry_hash.clone(),
                });
            }
            expected_prev.clone_from(&entry.entry_hash);
        }

        Ok(LedgerVerificationReport {
            entry_count: self.entries.len(),
            head_hash: expected_prev,
            verified: true,
        })
    }

    #[must_use]
    pub fn entries_for_session(&self, session_id: &str) -> Vec<&AuditLedgerEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.session_id == session_id)
            .collect()
    }

    #[must_use]
    pub fn entries_by_risk_tier(&self, tier: RiskTier) -> Vec<&AuditLedgerEntry> {
        self.entries
            .iter()
            .filter(|entry| entry.effective_risk_tier == tier)
            .collect()
    }

    pub fn export_canonical_json(&self) -> Result<String, AuditError> {
        serde_json::to_string(self).map_err(|err| AuditError::SerializationFailed(err.to_string()))
    }

    pub fn import_and_verify_json(raw: &str) -> Result<Self, AuditError> {
        let ledger: Self = serde_json::from_str(raw)
            .map_err(|err| AuditError::SerializationFailed(err.to_string()))?;
        let _ = ledger.verify_chain()?;
        Ok(ledger)
    }
}

#[expect(clippy::too_many_arguments)]
fn compute_entry_hash(
    sequence: u64,
    timestamp_ms: u64,
    action_id: &str,
    session_id: &str,
    actor_id: &str,
    tool_name: &str,
    idempotency_key: &str,
    declared_risk_tier: RiskTier,
    effective_risk_tier: RiskTier,
    decision_kind: PolicyDecisionKind,
    dry_run: bool,
    diff_digest: Option<&str>,
    checkpoint_id: Option<&str>,
    prev_hash: &str,
) -> Result<String, AuditError> {
    #[derive(Serialize)]
    struct CanonicalEntryHashPayload<'a> {
        sequence: u64,
        timestamp_ms: u64,
        action_id: &'a str,
        session_id: &'a str,
        actor_id: &'a str,
        tool_name: &'a str,
        idempotency_key: &'a str,
        declared_risk_tier: RiskTier,
        effective_risk_tier: RiskTier,
        decision_kind: PolicyDecisionKind,
        dry_run: bool,
        diff_digest: Option<&'a str>,
        checkpoint_id: Option<&'a str>,
        prev_hash: &'a str,
    }

    let payload = CanonicalEntryHashPayload {
        sequence,
        timestamp_ms,
        action_id,
        session_id,
        actor_id,
        tool_name,
        idempotency_key,
        declared_risk_tier,
        effective_risk_tier,
        decision_kind,
        dry_run,
        diff_digest,
        checkpoint_id,
        prev_hash,
    };

    let encoded = serde_json::to_vec(&payload)
        .map_err(|err| AuditError::SerializationFailed(err.to_string()))?;
    Ok(sha256_hex(&encoded))
}
