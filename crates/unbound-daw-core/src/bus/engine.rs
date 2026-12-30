use std::fmt;
use std::sync::Arc;

use crate::diff::compute_project_diff;
use crate::id::ProjectRevision;
use crate::memory_budget::{BoundedUndoArena, DEFAULT_HOT_SNAPSHOT_COUNT, MemoryBudgetPolicy};
use crate::model::Project;
use crate::patch::{NodeRegistry, NonEmptyString};
use crate::preview::PreviewSession;
use crate::tx_wal::{TxWalEngine, WalAppendReceipt, WalError};

use super::apply::apply_transaction_with_events;
use super::command::{
    Actor, Command, CommitOutcome, HistoryConfig, HistoryEntrySummary, RevisionConflict,
    Transaction,
};
use super::conflict::collect_affected_entities;
use super::error::BusError;
use super::freeze_guard::compute_freeze_transition_events;

pub struct TransactionBus {
    current: Arc<Project>,
    undo_arena: BoundedUndoArena,
    history_config: HistoryConfig,
    wal: Option<TxWalEngine>,
}

impl fmt::Debug for TransactionBus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TransactionBus")
            .field("revision", &self.current.revision)
            .field("undo_depth", &self.undo_arena.undo_depth())
            .field("redo_depth", &self.undo_arena.redo_depth())
            .field("undo_stack_bytes", &self.undo_arena.undo_stack_bytes())
            .field("redo_stack_bytes", &self.undo_arena.redo_stack_bytes())
            .field("history_config", &self.history_config)
            .field("wal_attached", &self.wal.is_some())
            .finish()
    }
}

impl Clone for TransactionBus {
    fn clone(&self) -> Self {
        Self {
            current: Arc::clone(&self.current),
            undo_arena: self.undo_arena.clone(),
            history_config: self.history_config,
            wal: None,
        }
    }
}

impl TransactionBus {
    pub fn new(
        initial: Project,
        history_config: HistoryConfig,
        registry: &dyn NodeRegistry,
    ) -> Result<Self, BusError> {
        Self::with_memory_policy(
            initial,
            history_config,
            MemoryBudgetPolicy::default(),
            DEFAULT_HOT_SNAPSHOT_COUNT,
            registry,
        )
    }

    pub fn with_memory_policy(
        initial: Project,
        history_config: HistoryConfig,
        memory_policy: MemoryBudgetPolicy,
        hot_snapshot_count: usize,
        registry: &dyn NodeRegistry,
    ) -> Result<Self, BusError> {
        initial.validate(registry)?;
        let effective_policy = if memory_policy.validate().is_ok() {
            memory_policy
        } else {
            MemoryBudgetPolicy::default()
        };
        let effective_hot = hot_snapshot_count.max(1);
        let undo_arena =
            match BoundedUndoArena::new(&initial, effective_policy, effective_hot) {
                Ok(arena) => arena,
                Err(_) => {
                    return Err(BusError::RevisionNotFound(initial.revision));
                }
            };
        Ok(Self {
            current: Arc::new(initial),
            undo_arena,
            history_config,
            wal: None,
        })
    }

    pub fn attach_wal(&mut self, wal: TxWalEngine) {
        self.wal = Some(wal);
    }

    pub fn detach_wal(&mut self) -> Option<TxWalEngine> {
        self.wal.take()
    }

    pub fn wal_engine(&self) -> Option<&TxWalEngine> {
        self.wal.as_ref()
    }

    pub fn wal_engine_mut(&mut self) -> Option<&mut TxWalEngine> {
        self.wal.as_mut()
    }

    pub fn clean_shutdown_wal(&mut self) -> Result<Option<WalAppendReceipt>, WalError> {
        let Some(wal) = self.wal.take() else {
            return Ok(None);
        };
        wal.clean_shutdown().map(Some)
    }

    pub fn undo_arena(&self) -> &BoundedUndoArena {
        &self.undo_arena
    }

    pub fn undo_arena_mut(&mut self) -> &mut BoundedUndoArena {
        &mut self.undo_arena
    }

    pub fn undo_stack_bytes(&self) -> u64 {
        self.undo_arena.undo_stack_bytes()
    }

    pub fn undo_stack_peak_bytes(&self) -> u64 {
        self.undo_arena.undo_stack_peak_bytes()
    }

    pub fn redo_stack_bytes(&self) -> u64 {
        self.undo_arena.redo_stack_bytes()
    }

    pub fn redo_stack_peak_bytes(&self) -> u64 {
        self.undo_arena.redo_stack_peak_bytes()
    }

    pub fn compress_undo_history(&mut self) {
        self.undo_arena.compress_all_hot_snapshots();
    }

    pub fn snapshot(&self) -> Arc<Project> {
        Arc::clone(&self.current)
    }

    pub fn revision(&self) -> ProjectRevision {
        self.current.revision
    }

    pub fn can_undo(&self) -> bool {
        self.undo_arena.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.undo_arena.can_redo()
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_arena.undo_depth()
    }

    pub fn redo_depth(&self) -> usize {
        self.undo_arena.redo_depth()
    }

    pub fn history_entries(&self) -> Vec<HistoryEntrySummary> {
        self.undo_arena.history_summaries()
    }

    pub fn rollback_to_revision(
        &mut self,
        target_revision: ProjectRevision,
        actor: Actor,
        label: NonEmptyString,
    ) -> Result<CommitOutcome, BusError> {
        let (meta, target_snapshot) = self
            .undo_arena
            .snapshot_at_revision(target_revision)
            .ok_or(BusError::RevisionNotFound(target_revision))?;

        let next_revision = self.current.revision.next()?;
        let mut restored = target_snapshot.to_project();
        restored.revision = next_revision;
        let diff = compute_project_diff(&self.current, &restored);
        let events = compute_freeze_transition_events(&self.current, &restored);

        self.undo_arena
            .commit_project(meta.transaction_id, actor, label.clone(), &restored);
        self.undo_arena
            .trim_undo_to_depth(self.history_config.max_undo_depth.get());
        self.current = Arc::new(restored);
        self.checkpoint_wal_best_effort();

        Ok(CommitOutcome {
            transaction_id: meta.transaction_id,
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
        let latest = self.undo_arena.latest_undo_meta();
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

        self.undo_arena
            .commit_project(tx.id, tx.actor, tx.label.clone(), &working);
        self.undo_arena
            .trim_undo_to_depth(self.history_config.max_undo_depth.get());
        self.current = Arc::new(working);

        if let Some(wal) = self.wal.as_mut() {
            let _ = wal.append_transaction(&tx, next_revision);
            let _ = wal.maybe_auto_checkpoint(&self.current);
        }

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
        if !self.undo_arena.can_undo() {
            return Err(BusError::NothingToUndo);
        }
        let next_revision = self.current.revision.next()?;
        let meta = self
            .undo_arena
            .undo()
            .map_err(|_| BusError::NothingToUndo)?;
        let mut restored = self.undo_arena.current_project();
        restored.revision = next_revision;
        let diff = compute_project_diff(&self.current, &restored);
        let events = compute_freeze_transition_events(&self.current, &restored);
        self.current = Arc::new(restored);
        self.checkpoint_wal_best_effort();

        Ok(CommitOutcome {
            transaction_id: meta.transaction_id,
            actor: meta.actor,
            label: meta.label,
            revision: next_revision,
            diff,
            events,
        })
    }

    pub fn redo(&mut self) -> Result<CommitOutcome, BusError> {
        if !self.undo_arena.can_redo() {
            return Err(BusError::NothingToRedo);
        }
        let next_revision = self.current.revision.next()?;
        let meta = self
            .undo_arena
            .redo()
            .map_err(|_| BusError::NothingToRedo)?;
        let mut restored = self.undo_arena.current_project();
        restored.revision = next_revision;
        let diff = compute_project_diff(&self.current, &restored);
        let events = compute_freeze_transition_events(&self.current, &restored);
        self.current = Arc::new(restored);
        self.checkpoint_wal_best_effort();

        Ok(CommitOutcome {
            transaction_id: meta.transaction_id,
            actor: meta.actor,
            label: meta.label,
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

        self.undo_arena
            .commit_project(tx_id, actor, label.clone(), &committed);
        self.undo_arena
            .trim_undo_to_depth(self.history_config.max_undo_depth.get());
        self.current = Arc::new(committed);
        self.checkpoint_wal_best_effort();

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

    fn checkpoint_wal_best_effort(&mut self) {
        if let Some(wal) = self.wal.as_mut() {
            let _ = wal.compact_checkpoint(&self.current);
        }
    }
}
