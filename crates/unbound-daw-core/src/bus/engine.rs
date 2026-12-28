use std::collections::VecDeque;
use std::sync::Arc;

use crate::diff::compute_project_diff;
use crate::id::{ProjectRevision, TransactionId};
use crate::model::Project;
use crate::patch::{NodeRegistry, NonEmptyString};
use crate::preview::PreviewSession;

use super::apply::apply_transaction_with_events;
use super::command::{
    Actor, Command, CommitOutcome, HistoryConfig, HistoryEntrySummary, RevisionConflict,
    Transaction,
};
use super::conflict::collect_affected_entities;
use super::error::BusError;
use super::freeze_guard::compute_freeze_transition_events;

#[derive(Debug, Clone)]
struct HistoryEntry {
    transaction_id: TransactionId,
    actor: Actor,
    label: NonEmptyString,
    snapshot: Arc<Project>,
}

#[derive(Debug, Clone)]
pub struct TransactionBus {
    current: Arc<Project>,
    undo_stack: VecDeque<HistoryEntry>,
    redo_stack: Vec<HistoryEntry>,
    history_config: HistoryConfig,
}

impl TransactionBus {
    pub fn new(
        initial: Project,
        history_config: HistoryConfig,
        registry: &dyn NodeRegistry,
    ) -> Result<Self, BusError> {
        initial.validate(registry)?;
        Ok(Self {
            current: Arc::new(initial),
            undo_stack: VecDeque::new(),
            redo_stack: Vec::new(),
            history_config,
        })
    }

    pub fn snapshot(&self) -> Arc<Project> {
        Arc::clone(&self.current)
    }

    pub fn revision(&self) -> ProjectRevision {
        self.current.revision
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn history_entries(&self) -> Vec<HistoryEntrySummary> {
        self.undo_stack
            .iter()
            .map(|entry| HistoryEntrySummary {
                revision: entry.snapshot.revision,
                transaction_id: entry.transaction_id,
                actor: entry.actor,
                label: entry.label.clone(),
            })
            .collect()
    }

    pub fn rollback_to_revision(
        &mut self,
        target_revision: ProjectRevision,
        actor: Actor,
        label: NonEmptyString,
    ) -> Result<CommitOutcome, BusError> {
        let entry = self
            .undo_stack
            .iter()
            .rev()
            .find(|entry| entry.snapshot.revision == target_revision)
            .cloned()
            .ok_or(BusError::RevisionNotFound(target_revision))?;

        let next_revision = self.current.revision.next()?;
        let mut restored = (*entry.snapshot).clone();
        restored.revision = next_revision;
        let diff = compute_project_diff(&self.current, &restored);
        let events = compute_freeze_transition_events(&self.current, &restored);

        self.push_undo(HistoryEntry {
            transaction_id: entry.transaction_id,
            actor,
            label: label.clone(),
            snapshot: Arc::clone(&self.current),
        });
        self.redo_stack.clear();
        self.current = Arc::new(restored);

        Ok(CommitOutcome {
            transaction_id: entry.transaction_id,
            actor,
            label,
            revision: next_revision,
            diff,
            events,
        })
    }

    pub fn build_revision_conflict(
        &self,
        expected: ProjectRevision,
        commands: &[Command],
    ) -> RevisionConflict {
        let latest = self.undo_stack.back();
        RevisionConflict {
            expected_revision: expected,
            actual_revision: self.current.revision,
            latest_actor: latest.map(|entry| entry.actor),
            latest_label: latest.map(|entry| entry.label.as_str().to_string()),
            affected_entities: collect_affected_entities(commands),
        }
    }

    pub fn dispatch_checked(
        &mut self,
        tx: Transaction,
        expected_revision: Option<ProjectRevision>,
        registry: &dyn NodeRegistry,
    ) -> Result<CommitOutcome, BusError> {
        if let Some(expected) = expected_revision
            && expected != self.current.revision
        {
            return Err(BusError::RevisionConflict(
                self.build_revision_conflict(expected, &tx.commands),
            ));
        }
        self.dispatch(tx, registry)
    }

    pub fn dispatch(
        &mut self,
        tx: Transaction,
        registry: &dyn NodeRegistry,
    ) -> Result<CommitOutcome, BusError> {
        let (mut working, _, events) = apply_transaction_with_events(&self.current, &tx, registry)?;
        let next_revision = self.current.revision.next()?;
        working.revision = next_revision;
        let diff = compute_project_diff(&self.current, &working);

        let previous = Arc::clone(&self.current);
        self.push_undo(HistoryEntry {
            transaction_id: tx.id,
            actor: tx.actor,
            label: tx.label.clone(),
            snapshot: previous,
        });
        self.redo_stack.clear();
        self.current = Arc::new(working);

        Ok(CommitOutcome {
            transaction_id: tx.id,
            actor: tx.actor,
            label: tx.label,
            revision: next_revision,
            diff,
            events,
        })
    }

    pub fn undo(&mut self) -> Result<CommitOutcome, BusError> {
        let entry = self.undo_stack.pop_back().ok_or(BusError::NothingToUndo)?;
        let next_revision = self.current.revision.next()?;
        let mut restored = (*entry.snapshot).clone();
        restored.revision = next_revision;
        let diff = compute_project_diff(&self.current, &restored);
        let events = compute_freeze_transition_events(&self.current, &restored);

        self.redo_stack.push(HistoryEntry {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label.clone(),
            snapshot: Arc::clone(&self.current),
        });
        self.current = Arc::new(restored);

        Ok(CommitOutcome {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label,
            revision: next_revision,
            diff,
            events,
        })
    }

    pub fn redo(&mut self) -> Result<CommitOutcome, BusError> {
        let entry = self.redo_stack.pop().ok_or(BusError::NothingToRedo)?;
        let next_revision = self.current.revision.next()?;
        let mut restored = (*entry.snapshot).clone();
        restored.revision = next_revision;
        let diff = compute_project_diff(&self.current, &restored);
        let events = compute_freeze_transition_events(&self.current, &restored);

        self.push_undo(HistoryEntry {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label.clone(),
            snapshot: Arc::clone(&self.current),
        });
        self.current = Arc::new(restored);

        Ok(CommitOutcome {
            transaction_id: entry.transaction_id,
            actor: entry.actor,
            label: entry.label,
            revision: next_revision,
            diff,
            events,
        })
    }

    pub fn begin_preview(
        &self,
        tx: Transaction,
        registry: &dyn NodeRegistry,
    ) -> Result<PreviewSession, BusError> {
        PreviewSession::from_transaction(Arc::clone(&self.current), tx, registry)
    }

    pub fn commit_preview(
        &mut self,
        session: PreviewSession,
        registry: &dyn NodeRegistry,
    ) -> Result<CommitOutcome, BusError> {
        if self.current.revision != session.base_revision() {
            return Err(BusError::BaseRevisionConflict {
                expected: session.base_revision(),
                actual: self.current.revision,
            });
        }
        let (candidate, tx_id, actor, label) = session.into_commit_parts();
        candidate.validate(registry)?;

        let next_revision = self.current.revision.next()?;
        let mut committed = (*candidate).clone();
        committed.revision = next_revision;
        let diff = compute_project_diff(&self.current, &committed);
        let events = compute_freeze_transition_events(&self.current, &committed);

        self.push_undo(HistoryEntry {
            transaction_id: tx_id,
            actor,
            label: label.clone(),
            snapshot: Arc::clone(&self.current),
        });
        self.redo_stack.clear();
        self.current = Arc::new(committed);

        Ok(CommitOutcome {
            transaction_id: tx_id,
            actor,
            label,
            revision: next_revision,
            diff,
            events,
        })
    }

    pub fn discard_preview(&self, session: PreviewSession) {
        drop(session);
    }

    fn push_undo(&mut self, entry: HistoryEntry) {
        self.undo_stack.push_back(entry);
        while self.undo_stack.len() > self.history_config.max_undo_depth.get() {
            self.undo_stack.pop_front();
        }
    }
}
