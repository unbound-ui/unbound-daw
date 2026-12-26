use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};

use crate::bus::{Actor, BusError, Transaction, apply_transaction_to_snapshot};
use crate::diff::{
    DetailedProjectDiff, ProjectDiff, compute_detailed_project_diff, compute_project_diff,
};
use crate::id::{PreviewSessionId, ProjectRevision, TransactionId};
use crate::model::Project;
use crate::patch::{NodeRegistry, NonEmptyString};

static NEXT_PREVIEW_SESSION_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewSlot {
    BaselineA,
    CandidateB,
}

#[derive(Debug, Clone)]
pub struct PreviewSession {
    id: PreviewSessionId,
    base_revision: ProjectRevision,
    baseline: Arc<Project>,
    candidate: Arc<Project>,
    active_slot: PreviewSlot,
    last_transaction_id: TransactionId,
    actor: Actor,
    label: NonEmptyString,
    step_count: usize,
    diff: ProjectDiff,
    detailed_diff: DetailedProjectDiff,
}

impl PreviewSession {
    pub(crate) fn from_transaction(
        baseline: Arc<Project>,
        tx: Transaction,
        registry: &dyn NodeRegistry,
    ) -> Result<Self, BusError> {
        let base_revision = baseline.revision;
        let (candidate, diff) = apply_transaction_to_snapshot(&baseline, &tx, registry)?;
        let detailed_diff = compute_detailed_project_diff(&baseline, &candidate);
        let id = PreviewSessionId::new(NEXT_PREVIEW_SESSION_ID.fetch_add(1, Ordering::Relaxed));
        Ok(Self {
            id,
            base_revision,
            baseline,
            candidate: Arc::new(candidate),
            active_slot: PreviewSlot::CandidateB,
            last_transaction_id: tx.id,
            actor: tx.actor,
            label: tx.label,
            step_count: 1,
            diff,
            detailed_diff,
        })
    }

    pub const fn id(&self) -> PreviewSessionId {
        self.id
    }

    pub const fn actor(&self) -> Actor {
        self.actor
    }

    pub fn label(&self) -> &NonEmptyString {
        &self.label
    }

    pub const fn last_transaction_id(&self) -> TransactionId {
        self.last_transaction_id
    }

    pub const fn step_count(&self) -> usize {
        self.step_count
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

    pub fn detailed_diff(&self) -> &DetailedProjectDiff {
        &self.detailed_diff
    }

    pub fn apply_preview_transaction(
        &mut self,
        tx: Transaction,
        registry: &dyn NodeRegistry,
    ) -> Result<(), BusError> {
        let (next_candidate, _) = apply_transaction_to_snapshot(&self.candidate, &tx, registry)?;
        let diff = compute_project_diff(&self.baseline, &next_candidate);
        let detailed_diff = compute_detailed_project_diff(&self.baseline, &next_candidate);
        self.candidate = Arc::new(next_candidate);
        self.last_transaction_id = tx.id;
        self.actor = tx.actor;
        self.label = tx.label;
        self.step_count += 1;
        self.diff = diff;
        self.detailed_diff = detailed_diff;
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
