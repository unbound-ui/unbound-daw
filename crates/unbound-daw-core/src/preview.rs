use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::bus::{Actor, BusError, Transaction, apply_transaction_to_snapshot};
use crate::diff::{ProjectDiff, compute_project_diff};
use crate::id::{ProjectRevision, TransactionId};
use crate::model::Project;
use crate::patch::{NodeRegistry, NonEmptyString};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewSlot {
    BaselineA,
    CandidateB,
}

#[derive(Debug, Clone)]
pub struct PreviewSession {
    base_revision: ProjectRevision,
    baseline: Arc<Project>,
    candidate: Arc<Project>,
    active_slot: PreviewSlot,
    last_transaction_id: TransactionId,
    actor: Actor,
    label: NonEmptyString,
    diff: ProjectDiff,
}

impl PreviewSession {
    pub(crate) fn from_transaction(
        baseline: Arc<Project>,
        tx: Transaction,
        registry: &dyn NodeRegistry,
    ) -> Result<Self, BusError> {
        let base_revision = baseline.revision;
        let (candidate, diff) = apply_transaction_to_snapshot(&baseline, &tx, registry)?;
        Ok(Self {
            base_revision,
            baseline,
            candidate: Arc::new(candidate),
            active_slot: PreviewSlot::CandidateB,
            last_transaction_id: tx.id,
            actor: tx.actor,
            label: tx.label,
            diff,
        })
    }

    pub const fn base_revision(&self) -> ProjectRevision {
        self.base_revision
    }

    pub const fn active_slot(&self) -> PreviewSlot {
        self.active_slot
    }

    pub fn select_slot(&mut self, slot: PreviewSlot) {
        self.active_slot = slot;
    }

    pub fn active_snapshot(&self) -> Arc<Project> {
        match self.active_slot {
            PreviewSlot::BaselineA => Arc::clone(&self.baseline),
            PreviewSlot::CandidateB => Arc::clone(&self.candidate),
        }
    }

    pub fn baseline_snapshot(&self) -> Arc<Project> {
        Arc::clone(&self.baseline)
    }

    pub fn candidate_snapshot(&self) -> Arc<Project> {
        Arc::clone(&self.candidate)
    }

    pub fn diff(&self) -> &ProjectDiff {
        &self.diff
    }

    pub fn apply_preview_transaction(
        &mut self,
        tx: Transaction,
        registry: &dyn NodeRegistry,
    ) -> Result<(), BusError> {
        let (next_candidate, _) = apply_transaction_to_snapshot(&self.candidate, &tx, registry)?;
        let diff = compute_project_diff(&self.baseline, &next_candidate);
        self.candidate = Arc::new(next_candidate);
        self.last_transaction_id = tx.id;
        self.actor = tx.actor;
        self.label = tx.label;
        self.diff = diff;
        Ok(())
    }

    pub(crate) fn into_commit_parts(self) -> (Arc<Project>, TransactionId, Actor, NonEmptyString) {
        (
            self.candidate,
            self.last_transaction_id,
            self.actor,
            self.label,
        )
    }
}
