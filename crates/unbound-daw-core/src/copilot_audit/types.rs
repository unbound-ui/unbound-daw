use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RiskTier {
    ReadOnly = 0,
    ReversibleEdit = 1,
    Destructive = 2,
}

impl RiskTier {
    #[must_use]
    pub const fn severity_rank(self) -> u8 {
        match self {
            Self::ReadOnly => 0,
            Self::ReversibleEdit => 1,
            Self::Destructive => 2,
        }
    }

    #[must_use]
    pub const fn is_mutating(self) -> bool {
        !matches!(self, Self::ReadOnly)
    }

    #[must_use]
    pub const fn is_destructive(self) -> bool {
        matches!(self, Self::Destructive)
    }

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::ReadOnly => "read_only",
            Self::ReversibleEdit => "reversible_edit",
            Self::Destructive => "destructive",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntityState {
    pub entity_kind: String,
    pub track_id: Option<String>,
    pub attributes: BTreeMap<String, String>,
}

impl EntityState {
    #[must_use]
    pub fn new(entity_kind: impl Into<String>, track_id: Option<String>) -> Self {
        Self {
            entity_kind: entity_kind.into(),
            track_id,
            attributes: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn with_attribute(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.attributes.insert(key.into(), value.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectStateSnapshot {
    pub revision: u64,
    pub entities: BTreeMap<String, EntityState>,
    pub metadata: BTreeMap<String, String>,
}

impl ProjectStateSnapshot {
    #[must_use]
    pub fn new(revision: u64) -> Self {
        Self {
            revision,
            entities: BTreeMap::new(),
            metadata: BTreeMap::new(),
        }
    }

    #[must_use]
    pub fn with_entity(mut self, entity_id: impl Into<String>, state: EntityState) -> Self {
        self.entities.insert(entity_id.into(), state);
        self
    }

    #[must_use]
    pub fn with_metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.metadata.insert(key.into(), value.into());
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum ActionMutation {
    CreateEntity {
        entity_id: String,
        state: EntityState,
    },
    UpdateAttribute {
        entity_id: String,
        key: String,
        new_value: String,
    },
    RemoveAttribute {
        entity_id: String,
        key: String,
    },
    DeleteEntity {
        entity_id: String,
    },
}

impl ActionMutation {
    #[must_use]
    pub fn entity_id(&self) -> &str {
        match self {
            Self::CreateEntity { entity_id, .. }
            | Self::UpdateAttribute { entity_id, .. }
            | Self::RemoveAttribute { entity_id, .. }
            | Self::DeleteEntity { entity_id } => entity_id,
        }
    }

    #[must_use]
    pub const fn is_destructive_op(&self) -> bool {
        matches!(self, Self::DeleteEntity { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CopilotActionEnvelope {
    pub action_id: String,
    pub session_id: String,
    pub actor_id: String,
    pub tool_name: String,
    pub declared_risk_tier: RiskTier,
    pub timestamp_ms: u64,
    pub expected_revision: u64,
    pub idempotency_key: String,
    pub dry_run: bool,
    pub explicit_confirmation_token: Option<String>,
    pub mutations: Vec<ActionMutation>,
    pub parameters: BTreeMap<String, String>,
}

impl CopilotActionEnvelope {
    #[must_use]
    pub fn affected_entity_ids(&self) -> BTreeSet<String> {
        let mut ids = BTreeSet::new();
        for mutation in &self.mutations {
            ids.insert(mutation.entity_id().to_owned());
        }
        ids
    }

    pub fn validate_fields(&self) -> Result<(), AuditError> {
        if self.action_id.trim().is_empty() {
            return Err(AuditError::EmptyField("action_id"));
        }
        if self.session_id.trim().is_empty() {
            return Err(AuditError::EmptyField("session_id"));
        }
        if self.actor_id.trim().is_empty() {
            return Err(AuditError::EmptyField("actor_id"));
        }
        if self.tool_name.trim().is_empty() {
            return Err(AuditError::EmptyField("tool_name"));
        }
        if self.idempotency_key.trim().is_empty() {
            return Err(AuditError::EmptyField("idempotency_key"));
        }
        if self.declared_risk_tier == RiskTier::ReadOnly && !self.mutations.is_empty() {
            return Err(AuditError::ReadOnlyContainsMutations {
                action_id: self.action_id.clone(),
                mutation_count: self.mutations.len(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PolicyDecisionKind {
    Allowed,
    RequiresConfirmation,
    Denied,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GuardrailViolation {
    RiskTierBlocked {
        effective_tier: RiskTier,
    },
    ToolDenied {
        tool_name: String,
    },
    ToolNotInAllowlist {
        tool_name: String,
    },
    ProtectedEntityTargeted {
        entity_id: String,
    },
    AffectedEntityLimitExceeded {
        affected: usize,
        limit: usize,
    },
    MutationCountLimitExceeded {
        count: usize,
        limit: usize,
    },
    MissingDryRunForHighRisk {
        effective_tier: RiskTier,
    },
    MissingExplicitConfirmation {
        effective_tier: RiskTier,
    },
    SessionActionQuotaExceeded {
        used: usize,
        limit: usize,
    },
    SessionDestructiveQuotaExceeded {
        used: usize,
        limit: usize,
    },
    RateLimitExceeded {
        actions_in_window: usize,
        limit: usize,
        window_ms: u64,
    },
    RevisionMismatch {
        expected: u64,
        actual: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PolicyDecision {
    pub kind: PolicyDecisionKind,
    pub effective_risk_tier: RiskTier,
    pub escalated_from: Option<RiskTier>,
    pub violations: Vec<GuardrailViolation>,
}

impl PolicyDecision {
    #[must_use]
    pub const fn is_allowed(&self) -> bool {
        matches!(self.kind, PolicyDecisionKind::Allowed)
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AuditError {
    #[error("required field '{0}' must not be empty")]
    EmptyField(&'static str),
    #[error("read-only action '{action_id}' must not carry {mutation_count} mutations")]
    ReadOnlyContainsMutations {
        action_id: String,
        mutation_count: usize,
    },
    #[error("entity '{entity_id}' already exists")]
    EntityAlreadyExists { entity_id: String },
    #[error("entity '{entity_id}' not found")]
    EntityNotFound { entity_id: String },
    #[error("attribute '{key}' not found on entity '{entity_id}'")]
    AttributeNotFound { entity_id: String, key: String },
    #[error("sequence discontinuity at index {index}: expected {expected}, actual {actual}")]
    SequenceDiscontinuity {
        index: usize,
        expected: u64,
        actual: u64,
    },
    #[error("hash chain broken at seq {sequence}: expected prev '{expected}', actual '{actual}'")]
    ChainBroken {
        sequence: u64,
        expected: String,
        actual: String,
    },
    #[error("entry hash mismatch at seq {sequence}: expected '{expected}', actual '{actual}'")]
    EntryHashMismatch {
        sequence: u64,
        expected: String,
        actual: String,
    },
    #[error("duplicate checkpoint id '{checkpoint_id}'")]
    DuplicateCheckpointId { checkpoint_id: String },
    #[error("checkpoint '{checkpoint_id}' not found")]
    CheckpointNotFound { checkpoint_id: String },
    #[error("checkpoint '{checkpoint_id}' has expired at {expires_at_ms} (now: {now_ms})")]
    CheckpointExpired {
        checkpoint_id: String,
        expires_at_ms: u64,
        now_ms: u64,
    },
    #[error("checkpoint '{checkpoint_id}' was already consumed")]
    CheckpointAlreadyConsumed { checkpoint_id: String },
    #[error("checkpoint '{checkpoint_id}' was revoked")]
    CheckpointRevoked { checkpoint_id: String },
    #[error("checkpoint '{checkpoint_id}' token signature mismatch")]
    CheckpointTampered { checkpoint_id: String },
    #[error(
        "checkpoint '{checkpoint_id}' session mismatch: expected '{expected}', actual '{actual}'"
    )]
    CheckpointSessionMismatch {
        checkpoint_id: String,
        expected: String,
        actual: String,
    },
    #[error(
        "checkpoint '{checkpoint_id}' revision drift: base {base_revision}, max allowed {max_revision}, current {current_revision}"
    )]
    CheckpointRevisionDrift {
        checkpoint_id: String,
        base_revision: u64,
        max_revision: u64,
        current_revision: u64,
    },
    #[error("checkpoint '{checkpoint_id}' snapshot integrity mismatch")]
    CheckpointSnapshotCorrupted { checkpoint_id: String },
    #[error("canonical serialization failed: {0}")]
    SerializationFailed(String),
    #[error("duplicate action id '{action_id}' in ledger")]
    DuplicateActionId { action_id: String },
    #[error("rollback expiry must be greater than or equal to creation timestamp")]
    InvalidCheckpointExpiry {
        created_at_ms: u64,
        expires_at_ms: u64,
    },
}
