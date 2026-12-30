use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::bundle::sha256_hex;
use crate::copilot_audit::types::{
    ActionMutation, AuditError, CopilotActionEnvelope, ProjectStateSnapshot, RiskTier,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiffChangeKind {
    EntityCreated,
    EntityDeleted,
    AttributeAdded,
    AttributeModified,
    AttributeRemoved,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffEntry {
    pub entity_id: String,
    pub entity_kind: String,
    pub track_id: Option<String>,
    pub change_kind: DiffChangeKind,
    pub attribute_key: Option<String>,
    pub before_value: Option<String>,
    pub after_value: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DryRunDiffReport {
    pub action_id: String,
    pub base_revision: u64,
    pub projected_revision: u64,
    pub entries: Vec<DiffEntry>,
    pub affected_entities: BTreeSet<String>,
    pub affected_tracks: BTreeSet<String>,
    pub created_entity_count: usize,
    pub deleted_entity_count: usize,
    pub attribute_change_count: usize,
    pub effective_risk_tier: RiskTier,
    pub base_snapshot_hash: String,
    pub projected_snapshot_hash: String,
    pub diff_digest: String,
    pub projected_snapshot: ProjectStateSnapshot,
}

impl DryRunDiffReport {
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub const fn has_destructive_changes(&self) -> bool {
        self.deleted_entity_count > 0
    }
}

pub fn compute_snapshot_hash(snapshot: &ProjectStateSnapshot) -> Result<String, AuditError> {
    let encoded = serde_json::to_vec(snapshot)
        .map_err(|err| AuditError::SerializationFailed(err.to_string()))?;
    Ok(sha256_hex(&encoded))
}

pub fn compute_dry_run_diff(
    base_snapshot: &ProjectStateSnapshot,
    envelope: &CopilotActionEnvelope,
    protected_entities: &BTreeSet<String>,
) -> Result<DryRunDiffReport, AuditError> {
    envelope.validate_fields()?;

    let base_snapshot_hash = compute_snapshot_hash(base_snapshot)?;
    let mut working = base_snapshot.clone();
    let mut entries = Vec::new();
    let mut affected_entities = BTreeSet::new();
    let mut affected_tracks = BTreeSet::new();
    let mut created_entity_count: usize = 0;
    let mut deleted_entity_count: usize = 0;
    let mut attribute_change_count: usize = 0;

    for mutation in &envelope.mutations {
        match mutation {
            ActionMutation::CreateEntity { entity_id, state } => {
                if working.entities.contains_key(entity_id) {
                    return Err(AuditError::EntityAlreadyExists {
                        entity_id: entity_id.clone(),
                    });
                }
                affected_entities.insert(entity_id.clone());
                if let Some(track_id) = &state.track_id {
                    affected_tracks.insert(track_id.clone());
                }
                entries.push(DiffEntry {
                    entity_id: entity_id.clone(),
                    entity_kind: state.entity_kind.clone(),
                    track_id: state.track_id.clone(),
                    change_kind: DiffChangeKind::EntityCreated,
                    attribute_key: None,
                    before_value: None,
                    after_value: Some(state.entity_kind.clone()),
                });
                working.entities.insert(entity_id.clone(), state.clone());
                created_entity_count += 1;
            }
            ActionMutation::UpdateAttribute {
                entity_id,
                key,
                new_value,
            } => {
                let entity = working.entities.get_mut(entity_id).ok_or_else(|| {
                    AuditError::EntityNotFound {
                        entity_id: entity_id.clone(),
                    }
                })?;
                let previous = entity.attributes.insert(key.clone(), new_value.clone());
                if previous.as_deref() != Some(new_value.as_str()) {
                    affected_entities.insert(entity_id.clone());
                    if let Some(track_id) = &entity.track_id {
                        affected_tracks.insert(track_id.clone());
                    }
                    let change_kind = if previous.is_some() {
                        DiffChangeKind::AttributeModified
                    } else {
                        DiffChangeKind::AttributeAdded
                    };
                    entries.push(DiffEntry {
                        entity_id: entity_id.clone(),
                        entity_kind: entity.entity_kind.clone(),
                        track_id: entity.track_id.clone(),
                        change_kind,
                        attribute_key: Some(key.clone()),
                        before_value: previous,
                        after_value: Some(new_value.clone()),
                    });
                    attribute_change_count += 1;
                }
            }
            ActionMutation::RemoveAttribute { entity_id, key } => {
                let entity = working.entities.get_mut(entity_id).ok_or_else(|| {
                    AuditError::EntityNotFound {
                        entity_id: entity_id.clone(),
                    }
                })?;
                let removed =
                    entity
                        .attributes
                        .remove(key)
                        .ok_or_else(|| AuditError::AttributeNotFound {
                            entity_id: entity_id.clone(),
                            key: key.clone(),
                        })?;
                affected_entities.insert(entity_id.clone());
                if let Some(track_id) = &entity.track_id {
                    affected_tracks.insert(track_id.clone());
                }
                entries.push(DiffEntry {
                    entity_id: entity_id.clone(),
                    entity_kind: entity.entity_kind.clone(),
                    track_id: entity.track_id.clone(),
                    change_kind: DiffChangeKind::AttributeRemoved,
                    attribute_key: Some(key.clone()),
                    before_value: Some(removed),
                    after_value: None,
                });
                attribute_change_count += 1;
            }
            ActionMutation::DeleteEntity { entity_id } => {
                let removed = working.entities.remove(entity_id).ok_or_else(|| {
                    AuditError::EntityNotFound {
                        entity_id: entity_id.clone(),
                    }
                })?;
                affected_entities.insert(entity_id.clone());
                if let Some(track_id) = &removed.track_id {
                    affected_tracks.insert(track_id.clone());
                }
                entries.push(DiffEntry {
                    entity_id: entity_id.clone(),
                    entity_kind: removed.entity_kind.clone(),
                    track_id: removed.track_id,
                    change_kind: DiffChangeKind::EntityDeleted,
                    attribute_key: None,
                    before_value: Some(removed.entity_kind),
                    after_value: None,
                });
                deleted_entity_count += 1;
            }
        }
    }

    if !entries.is_empty() {
        working.revision = base_snapshot.revision.saturating_add(1);
    }

    let touches_protected = affected_entities
        .iter()
        .any(|id| protected_entities.contains(id));

    let inferred_tier = if deleted_entity_count > 0 || touches_protected {
        RiskTier::Destructive
    } else if !entries.is_empty() {
        RiskTier::ReversibleEdit
    } else {
        RiskTier::ReadOnly
    };
    let effective_risk_tier = envelope.declared_risk_tier.max(inferred_tier);

    let projected_snapshot_hash = compute_snapshot_hash(&working)?;

    #[derive(Serialize)]
    struct DiffDigestPayload<'a> {
        action_id: &'a str,
        base_revision: u64,
        projected_revision: u64,
        base_snapshot_hash: &'a str,
        projected_snapshot_hash: &'a str,
        effective_risk_tier: RiskTier,
        entries: &'a [DiffEntry],
    }

    let digest_payload = DiffDigestPayload {
        action_id: &envelope.action_id,
        base_revision: base_snapshot.revision,
        projected_revision: working.revision,
        base_snapshot_hash: &base_snapshot_hash,
        projected_snapshot_hash: &projected_snapshot_hash,
        effective_risk_tier,
        entries: &entries,
    };
    let encoded_digest = serde_json::to_vec(&digest_payload)
        .map_err(|err| AuditError::SerializationFailed(err.to_string()))?;
    let diff_digest = sha256_hex(&encoded_digest);

    Ok(DryRunDiffReport {
        action_id: envelope.action_id.clone(),
        base_revision: base_snapshot.revision,
        projected_revision: working.revision,
        entries,
        affected_entities,
        affected_tracks,
        created_entity_count,
        deleted_entity_count,
        attribute_change_count,
        effective_risk_tier,
        base_snapshot_hash,
        projected_snapshot_hash,
        diff_digest,
        projected_snapshot: working,
    })
}
