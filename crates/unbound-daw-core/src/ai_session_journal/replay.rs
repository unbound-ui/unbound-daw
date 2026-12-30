use serde_json::json;

use crate::bus::{Actor, HistoryConfig, Transaction, TransactionBus};
use crate::id::{ProjectRevision, TransactionId};
use crate::model::Project;
use crate::patch::NodeRegistry;
use crate::patch::NonEmptyString;

use super::hash::canonical_project_hash;
use super::journal::{AiSessionJournal, verify_entries_chain};
use super::types::{
    AiJournalEntry, CheckpointTarget, JournalEntryInput, JournalError, ReplayMismatch,
    ReplayVerificationReport, RollbackReport,
};

pub const ROLLBACK_TOOL_NAME: &str = "ai_journal_rollback";

pub fn replay_and_verify(
    initial_project: &Project,
    entries: &[AiJournalEntry],
    registry: &dyn NodeRegistry,
) -> Result<ReplayVerificationReport, JournalError> {
    verify_entries_chain(entries)?;

    let history_cap = entries.len().saturating_add(16).max(64);
    let history_config = HistoryConfig::new(history_cap)?;
    let mut bus = TransactionBus::new(initial_project.clone(), history_config, registry)?;
    let mut verified_entries = 0usize;

    for entry in entries {
        let pre_hash = canonical_project_hash(&bus.snapshot())?;
        if pre_hash != entry.pre_snapshot_hash {
            return Ok(ReplayVerificationReport {
                verified_entries,
                first_mismatch: Some(ReplayMismatch {
                    seq: entry.seq,
                    expected_hash: entry.pre_snapshot_hash.clone(),
                    actual_hash: pre_hash.clone(),
                    reason: "pre_snapshot_hash mismatch before replay step".to_string(),
                }),
                final_snapshot_hash: pre_hash,
            });
        }

        if entry.tool_name == ROLLBACK_TOOL_NAME && entry.committed_commands.is_empty() {
            let parsed_params: serde_json::Value =
                serde_json::from_str(&entry.canonical_params_json)
                    .map_err(|err| JournalError::Serialization(err.to_string()))?;
            let target_rev_raw = parsed_params
                .get("target_revision")
                .and_then(serde_json::Value::as_u64)
                .ok_or_else(|| {
                    JournalError::Serialization(
                        "rollback entry missing target_revision".to_string(),
                    )
                })?;
            let target_rev = ProjectRevision::new(target_rev_raw);
            let label = NonEmptyString::new(format!("replay rollback seq {}", entry.seq))
                .map_err(|err| JournalError::Serialization(err.to_string()))?;
            bus.rollback_to_revision(target_rev, entry.actor, label)?;
        } else if !entry.committed_commands.is_empty() {
            let label =
                NonEmptyString::new(format!("replay seq {}: {}", entry.seq, entry.tool_name))
                    .map_err(|err| JournalError::Serialization(err.to_string()))?;
            let tx = Transaction {
                id: TransactionId::new(entry.seq),
                actor: entry.actor,
                label,
                commands: entry.committed_commands.clone(),
            };
            bus.dispatch(tx, registry)?;
        }

        let post_hash = canonical_project_hash(&bus.snapshot())?;
        if post_hash != entry.post_snapshot_hash {
            return Ok(ReplayVerificationReport {
                verified_entries,
                first_mismatch: Some(ReplayMismatch {
                    seq: entry.seq,
                    expected_hash: entry.post_snapshot_hash.clone(),
                    actual_hash: post_hash.clone(),
                    reason: "post_snapshot_hash mismatch after replay step".to_string(),
                }),
                final_snapshot_hash: post_hash,
            });
        }
        verified_entries += 1;
    }

    let final_snapshot_hash = canonical_project_hash(&bus.snapshot())?;
    Ok(ReplayVerificationReport {
        verified_entries,
        first_mismatch: None,
        final_snapshot_hash,
    })
}

pub fn rollback_to_checkpoint(
    bus: &mut TransactionBus,
    journal: &mut AiSessionJournal,
    target: CheckpointTarget,
    label: impl Into<String>,
) -> Result<RollbackReport, JournalError> {
    let target_entry = journal.resolve_target(&target)?.clone();
    let base_revision = bus.revision();
    let pre_snapshot_hash = canonical_project_hash(&bus.snapshot())?;

    let label_str = label.into();
    let non_empty_label = NonEmptyString::new(if label_str.trim().is_empty() {
        format!("rollback to seq {}", target_entry.seq)
    } else {
        label_str
    })
    .map_err(|err| JournalError::Serialization(err.to_string()))?;

    let outcome =
        bus.rollback_to_revision(target_entry.post_revision, Actor::Agent, non_empty_label)?;

    let post_snapshot_hash = canonical_project_hash(&bus.snapshot())?;
    if post_snapshot_hash != target_entry.post_snapshot_hash {
        return Err(JournalError::RollbackHashMismatch {
            expected_hash: target_entry.post_snapshot_hash,
            actual_hash: post_snapshot_hash,
        });
    }

    let audit_entry = journal.record_entry(JournalEntryInput {
        checkpoint_id: None,
        actor: Actor::Agent,
        tool_name: ROLLBACK_TOOL_NAME.to_string(),
        params: json!({
            "target_seq": target_entry.seq,
            "target_checkpoint_id": target_entry.checkpoint_id,
            "target_revision": target_entry.post_revision.get(),
        }),
        base_revision,
        post_revision: outcome.revision,
        pre_snapshot_hash,
        post_snapshot_hash: post_snapshot_hash.clone(),
        committed_commands: Vec::new(),
        hunk_decisions: Vec::new(),
        acoustic_delta: None,
    })?;

    Ok(RollbackReport {
        target_seq: target_entry.seq,
        target_revision: target_entry.post_revision,
        restored_revision: outcome.revision,
        restored_snapshot_hash: post_snapshot_hash,
        audit_entry_seq: audit_entry.seq,
    })
}
