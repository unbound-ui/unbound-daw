use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bundle::sha256_hex;
use crate::copilot_audit::diff::compute_snapshot_hash;
use crate::copilot_audit::types::{AuditError, ProjectStateSnapshot};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RollbackTokenStatus {
    Active,
    Consumed,
    Revoked,
    Expired,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackCheckpoint {
    pub checkpoint_id: String,
    pub session_id: String,
    pub base_revision: u64,
    pub max_applicable_revision: u64,
    pub created_at_ms: u64,
    pub expires_at_ms: u64,
    pub snapshot_hash: String,
    pub action_ids: Vec<String>,
    pub consumed: bool,
    pub revoked: bool,
    pub token_signature: String,
}

impl RollbackCheckpoint {
    #[must_use]
    pub fn status_at(&self, now_ms: u64) -> RollbackTokenStatus {
        if self.consumed {
            RollbackTokenStatus::Consumed
        } else if self.revoked {
            RollbackTokenStatus::Revoked
        } else if now_ms > self.expires_at_ms {
            RollbackTokenStatus::Expired
        } else {
            RollbackTokenStatus::Active
        }
    }

    pub fn verify_signature(&self) -> Result<(), AuditError> {
        let expected = compute_checkpoint_signature(
            &self.checkpoint_id,
            &self.session_id,
            self.base_revision,
            self.max_applicable_revision,
            self.created_at_ms,
            self.expires_at_ms,
            &self.snapshot_hash,
            &self.action_ids,
        )?;
        if expected != self.token_signature {
            return Err(AuditError::CheckpointTampered {
                checkpoint_id: self.checkpoint_id.clone(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackExecutionReport {
    pub checkpoint_id: String,
    pub restored_revision: u64,
    pub restored_snapshot_hash: String,
    pub rolled_back_action_ids: Vec<String>,
    pub restored_snapshot: ProjectStateSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct StoredCheckpoint {
    token: RollbackCheckpoint,
    snapshot: ProjectStateSnapshot,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackCheckpointRegistry {
    records: BTreeMap<String, StoredCheckpoint>,
}

impl RollbackCheckpointRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self {
            records: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.records.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    #[must_use]
    pub fn get_token(&self, checkpoint_id: &str) -> Option<&RollbackCheckpoint> {
        self.records.get(checkpoint_id).map(|entry| &entry.token)
    }

    #[expect(clippy::too_many_arguments)]
    pub fn create_checkpoint(
        &mut self,
        checkpoint_id: impl Into<String>,
        session_id: impl Into<String>,
        snapshot: &ProjectStateSnapshot,
        action_ids: Vec<String>,
        created_at_ms: u64,
        expires_at_ms: u64,
        max_revision_span: u64,
    ) -> Result<RollbackCheckpoint, AuditError> {
        let checkpoint_id = checkpoint_id.into();
        let session_id = session_id.into();

        if checkpoint_id.trim().is_empty() {
            return Err(AuditError::EmptyField("checkpoint_id"));
        }
        if session_id.trim().is_empty() {
            return Err(AuditError::EmptyField("session_id"));
        }
        if expires_at_ms < created_at_ms {
            return Err(AuditError::InvalidCheckpointExpiry {
                created_at_ms,
                expires_at_ms,
            });
        }
        if self.records.contains_key(&checkpoint_id) {
            return Err(AuditError::DuplicateCheckpointId { checkpoint_id });
        }

        let snapshot_hash = compute_snapshot_hash(snapshot)?;
        let max_applicable_revision = snapshot.revision.saturating_add(max_revision_span);
        let token_signature = compute_checkpoint_signature(
            &checkpoint_id,
            &session_id,
            snapshot.revision,
            max_applicable_revision,
            created_at_ms,
            expires_at_ms,
            &snapshot_hash,
            &action_ids,
        )?;

        let token = RollbackCheckpoint {
            checkpoint_id: checkpoint_id.clone(),
            session_id,
            base_revision: snapshot.revision,
            max_applicable_revision,
            created_at_ms,
            expires_at_ms,
            snapshot_hash,
            action_ids,
            consumed: false,
            revoked: false,
            token_signature,
        };

        self.records.insert(
            checkpoint_id,
            StoredCheckpoint {
                token: token.clone(),
                snapshot: snapshot.clone(),
            },
        );

        Ok(token)
    }

    pub fn revoke_checkpoint(&mut self, checkpoint_id: &str) -> Result<(), AuditError> {
        let record =
            self.records
                .get_mut(checkpoint_id)
                .ok_or_else(|| AuditError::CheckpointNotFound {
                    checkpoint_id: checkpoint_id.to_owned(),
                })?;
        record.token.revoked = true;
        Ok(())
    }

    pub fn execute_rollback(
        &mut self,
        presented_token: &RollbackCheckpoint,
        session_id: &str,
        current_revision: u64,
        now_ms: u64,
    ) -> Result<RollbackExecutionReport, AuditError> {
        presented_token.verify_signature()?;

        let record = self
            .records
            .get_mut(&presented_token.checkpoint_id)
            .ok_or_else(|| AuditError::CheckpointNotFound {
                checkpoint_id: presented_token.checkpoint_id.clone(),
            })?;

        if record.token.token_signature != presented_token.token_signature
            || record.token.snapshot_hash != presented_token.snapshot_hash
        {
            return Err(AuditError::CheckpointTampered {
                checkpoint_id: presented_token.checkpoint_id.clone(),
            });
        }

        if record.token.session_id != session_id {
            return Err(AuditError::CheckpointSessionMismatch {
                checkpoint_id: presented_token.checkpoint_id.clone(),
                expected: record.token.session_id.clone(),
                actual: session_id.to_owned(),
            });
        }

        if record.token.consumed {
            return Err(AuditError::CheckpointAlreadyConsumed {
                checkpoint_id: presented_token.checkpoint_id.clone(),
            });
        }

        if record.token.revoked {
            return Err(AuditError::CheckpointRevoked {
                checkpoint_id: presented_token.checkpoint_id.clone(),
            });
        }

        if now_ms > record.token.expires_at_ms {
            return Err(AuditError::CheckpointExpired {
                checkpoint_id: presented_token.checkpoint_id.clone(),
                expires_at_ms: record.token.expires_at_ms,
                now_ms,
            });
        }

        if current_revision < record.token.base_revision
            || current_revision > record.token.max_applicable_revision
        {
            return Err(AuditError::CheckpointRevisionDrift {
                checkpoint_id: presented_token.checkpoint_id.clone(),
                base_revision: record.token.base_revision,
                max_revision: record.token.max_applicable_revision,
                current_revision,
            });
        }

        let actual_snapshot_hash = compute_snapshot_hash(&record.snapshot)?;
        if actual_snapshot_hash != record.token.snapshot_hash {
            return Err(AuditError::CheckpointSnapshotCorrupted {
                checkpoint_id: presented_token.checkpoint_id.clone(),
            });
        }

        record.token.consumed = true;

        Ok(RollbackExecutionReport {
            checkpoint_id: record.token.checkpoint_id.clone(),
            restored_revision: record.snapshot.revision,
            restored_snapshot_hash: actual_snapshot_hash,
            rolled_back_action_ids: record.token.action_ids.clone(),
            restored_snapshot: record.snapshot.clone(),
        })
    }
}

#[expect(clippy::too_many_arguments)]
fn compute_checkpoint_signature(
    checkpoint_id: &str,
    session_id: &str,
    base_revision: u64,
    max_applicable_revision: u64,
    created_at_ms: u64,
    expires_at_ms: u64,
    snapshot_hash: &str,
    action_ids: &[String],
) -> Result<String, AuditError> {
    #[derive(Serialize)]
    struct SignaturePayload<'a> {
        checkpoint_id: &'a str,
        session_id: &'a str,
        base_revision: u64,
        max_applicable_revision: u64,
        created_at_ms: u64,
        expires_at_ms: u64,
        snapshot_hash: &'a str,
        action_ids: &'a [String],
    }

    let payload = SignaturePayload {
        checkpoint_id,
        session_id,
        base_revision,
        max_applicable_revision,
        created_at_ms,
        expires_at_ms,
        snapshot_hash,
        action_ids,
    };

    let encoded = serde_json::to_vec(&payload)
        .map_err(|err| AuditError::SerializationFailed(err.to_string()))?;
    Ok(sha256_hex(&encoded))
}
