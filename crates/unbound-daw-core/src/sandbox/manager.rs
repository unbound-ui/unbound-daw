use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::acoustic::AcousticGateVerdict;
use crate::bus::{Command, Transaction, TransactionBus};
use crate::id::{ProjectRevision, TrackId};
use crate::model::Project;
use crate::patch::{NodeRegistry, NonEmptyString};

use super::partial_commit::{
    enforce_acoustic_gate, expand_selection_with_dependencies, resolve_selection,
};
use super::rebase::detect_rebase_conflicts;
use super::step::ProposalSandbox;
use super::types::{
    CommitSelection, HunkId, ProposalSlot, RebaseConflictReport, SandboxCommitOutcome,
    SandboxCommitRequest, SandboxError, SandboxRegionBounds, SandboxSlot, SlotComparisonEntry,
    SlotComparisonReport, StageStepOutcome, StageStepRequest, StepId,
};

#[derive(Debug, Clone)]
pub struct PlanSandboxManager {
    baseline: Arc<Project>,
    base_revision: ProjectRevision,
    active_slot: SandboxSlot,
    proposals: BTreeMap<ProposalSlot, ProposalSandbox>,
    next_step_raw: u64,
}

impl PlanSandboxManager {
    pub fn new(baseline: Arc<Project>) -> Self {
        let base_revision = baseline.revision;
        Self {
            baseline,
            base_revision,
            active_slot: SandboxSlot::Baseline,
            proposals: BTreeMap::new(),
            next_step_raw: 1,
        }
    }

    pub fn from_bus(bus: &TransactionBus) -> Self {
        Self::new(bus.snapshot())
    }

    pub fn baseline_snapshot(&self) -> Arc<Project> {
        Arc::clone(&self.baseline)
    }

    pub const fn base_revision(&self) -> ProjectRevision {
        self.base_revision
    }

    pub const fn active_slot(&self) -> SandboxSlot {
        self.active_slot
    }

    pub fn open_slots(&self) -> Vec<ProposalSlot> {
        self.proposals.keys().copied().collect()
    }

    pub fn proposal(&self, slot: ProposalSlot) -> Result<&ProposalSandbox, SandboxError> {
        self.proposals
            .get(&slot)
            .ok_or(SandboxError::SlotNotOpen(slot))
    }

    pub fn select_active_slot(&mut self, slot: SandboxSlot) -> Result<(), SandboxError> {
        if let Some(proposal_slot) = slot.as_proposal_slot()
            && !self.proposals.contains_key(&proposal_slot)
        {
            return Err(SandboxError::SlotNotOpen(proposal_slot));
        }
        self.active_slot = slot;
        Ok(())
    }

    pub fn active_snapshot(&self) -> Arc<Project> {
        match self.active_slot.as_proposal_slot() {
            None => Arc::clone(&self.baseline),
            Some(slot) => self.proposals.get(&slot).map_or_else(
                || Arc::clone(&self.baseline),
                |p| p.snapshot(&self.baseline),
            ),
        }
    }

    pub fn snapshot_for_slot(&self, slot: SandboxSlot) -> Result<Arc<Project>, SandboxError> {
        match slot.as_proposal_slot() {
            None => Ok(Arc::clone(&self.baseline)),
            Some(proposal_slot) => {
                let proposal = self.proposal(proposal_slot)?;
                Ok(proposal.snapshot(&self.baseline))
            }
        }
    }

    pub fn open_proposal(
        &mut self,
        slot: ProposalSlot,
        title: NonEmptyString,
        region_bounds: Option<SandboxRegionBounds>,
    ) -> Result<&ProposalSandbox, SandboxError> {
        if self.proposals.contains_key(&slot) {
            return Err(SandboxError::SlotAlreadyOpen(slot));
        }
        let sandbox = ProposalSandbox::new(slot, title, region_bounds, &self.baseline);
        self.proposals.insert(slot, sandbox);
        self.active_slot = slot.as_sandbox_slot();
        self.proposals
            .get(&slot)
            .ok_or(SandboxError::SlotNotOpen(slot))
    }

    pub fn stage_step(
        &mut self,
        slot: ProposalSlot,
        request: StageStepRequest,
        registry: &dyn NodeRegistry,
    ) -> Result<StageStepOutcome, SandboxError> {
        let step_id = self.allocate_step_id()?;
        let baseline = Arc::clone(&self.baseline);
        let proposal = self
            .proposals
            .get_mut(&slot)
            .ok_or(SandboxError::SlotNotOpen(slot))?;
        let hunk_ids = proposal.stage_step(&baseline, step_id, request, registry)?;
        Ok(StageStepOutcome {
            slot,
            step_id,
            step_count: proposal.step_count(),
            hunk_ids,
            cumulative_summary: proposal.diff_summary().clone(),
            gate_verdict: proposal.gate_verdict().cloned(),
        })
    }

    pub fn replace_step(
        &mut self,
        slot: ProposalSlot,
        target_step_id: StepId,
        replacement: StageStepRequest,
        registry: &dyn NodeRegistry,
    ) -> Result<StageStepOutcome, SandboxError> {
        let baseline = Arc::clone(&self.baseline);
        let proposal = self
            .proposals
            .get_mut(&slot)
            .ok_or(SandboxError::SlotNotOpen(slot))?;
        let hunk_ids = proposal.replace_step(&baseline, target_step_id, replacement, registry)?;
        Ok(StageStepOutcome {
            slot,
            step_id: target_step_id,
            step_count: proposal.step_count(),
            hunk_ids,
            cumulative_summary: proposal.diff_summary().clone(),
            gate_verdict: proposal.gate_verdict().cloned(),
        })
    }

    pub fn rollback_to_checkpoint(
        &mut self,
        slot: ProposalSlot,
        checkpoint_step_id: Option<StepId>,
    ) -> Result<(), SandboxError> {
        let baseline = Arc::clone(&self.baseline);
        let proposal = self
            .proposals
            .get_mut(&slot)
            .ok_or(SandboxError::SlotNotOpen(slot))?;
        proposal.rollback_to_checkpoint(&baseline, checkpoint_step_id)
    }

    pub fn fork_from_checkpoint(
        &mut self,
        source_slot: ProposalSlot,
        checkpoint_step_id: Option<StepId>,
        target_slot: ProposalSlot,
        title: NonEmptyString,
    ) -> Result<&ProposalSandbox, SandboxError> {
        if source_slot == target_slot {
            return Err(SandboxError::ForkSameSlot(source_slot));
        }
        if self.proposals.contains_key(&target_slot) {
            return Err(SandboxError::SlotAlreadyOpen(target_slot));
        }
        let source = self
            .proposals
            .get(&source_slot)
            .ok_or(SandboxError::SlotNotOpen(source_slot))?;
        let cloned_steps = match checkpoint_step_id {
            None => source.steps.clone(),
            Some(step_id) => {
                let pos = source
                    .steps
                    .iter()
                    .position(|step| step.step_id == step_id)
                    .ok_or(SandboxError::CheckpointNotFound {
                        slot: source_slot,
                        step_id,
                    })?;
                source.steps[..=pos].to_vec()
            }
        };
        let region_bounds = source.region_bounds.clone();
        let mut forked = ProposalSandbox::new(target_slot, title, region_bounds, &self.baseline);
        forked.steps = cloned_steps;
        forked.rebuild_derived(&self.baseline);
        self.proposals.insert(target_slot, forked);
        self.active_slot = target_slot.as_sandbox_slot();
        self.proposals
            .get(&target_slot)
            .ok_or(SandboxError::SlotNotOpen(target_slot))
    }

    pub fn set_slot_gate_verdict(
        &mut self,
        slot: ProposalSlot,
        verdict: Option<AcousticGateVerdict>,
    ) -> Result<(), SandboxError> {
        let proposal = self
            .proposals
            .get_mut(&slot)
            .ok_or(SandboxError::SlotNotOpen(slot))?;
        proposal.set_gate_verdict(verdict);
        Ok(())
    }

    pub fn resolve_partial_dependencies(
        &self,
        slot: ProposalSlot,
        selected_hunk_ids: &BTreeSet<HunkId>,
        selected_track_ids: &BTreeSet<TrackId>,
    ) -> Result<Vec<HunkId>, SandboxError> {
        let proposal = self.proposal(slot)?;
        expand_selection_with_dependencies(
            slot,
            &proposal.indexed_commands,
            selected_hunk_ids,
            selected_track_ids,
        )
    }

    pub fn compare_slots(&self) -> SlotComparisonReport {
        let proposals = self
            .proposals
            .values()
            .map(|proposal| SlotComparisonEntry {
                slot: proposal.slot(),
                title: proposal.title().clone(),
                step_count: proposal.step_count(),
                hunk_count: proposal.indexed_commands.len(),
                affected_tracks: proposal.affected_tracks(),
                diff_summary: proposal.diff_summary().clone(),
                latest_acoustic_delta: proposal.latest_acoustic_delta(),
                gate_verdict: proposal.gate_verdict().cloned(),
            })
            .collect();
        SlotComparisonReport {
            base_revision: self.base_revision,
            active_slot: self.active_slot,
            proposals,
        }
    }

    pub fn preview_rebase_conflicts(
        &self,
        slot: ProposalSlot,
        current_project: &Project,
        selection: &CommitSelection,
    ) -> Result<Option<RebaseConflictReport>, SandboxError> {
        let proposal = self.proposal(slot)?;
        if proposal.indexed_commands.is_empty() {
            return Err(SandboxError::EmptyProposal(slot));
        }
        let (selected, _) = resolve_selection(slot, &proposal.indexed_commands, selection)?;
        if current_project.revision == self.base_revision {
            return Ok(None);
        }
        let commands: Vec<Command> = selected.into_iter().map(|item| item.command).collect();
        Ok(detect_rebase_conflicts(
            &self.baseline,
            current_project,
            &commands,
        ))
    }

    pub fn commit_proposal(
        &mut self,
        bus: &mut TransactionBus,
        request: SandboxCommitRequest,
        registry: &dyn NodeRegistry,
    ) -> Result<SandboxCommitOutcome, SandboxError> {
        let proposal = self.proposal(request.slot)?;
        if proposal.indexed_commands.is_empty() {
            return Err(SandboxError::EmptyProposal(request.slot));
        }

        let effective_verdict = request
            .gate_verdict_override
            .as_ref()
            .or_else(|| proposal.gate_verdict());
        let gate_warning_acknowledged =
            enforce_acoustic_gate(request.slot, effective_verdict, request.allow_gate_warning)?;

        let total_hunk_count = proposal.indexed_commands.len();
        let (selected, partial) =
            resolve_selection(request.slot, &proposal.indexed_commands, &request.selection)?;
        let applied_hunk_ids: Vec<HunkId> = selected
            .iter()
            .map(|item| item.hunk.hunk_id.clone())
            .collect();
        let commands: Vec<Command> = selected.into_iter().map(|item| item.command).collect();

        let current_snapshot = bus.snapshot();
        let rebased = current_snapshot.revision != self.base_revision;
        if rebased
            && let Some(report) =
                detect_rebase_conflicts(&self.baseline, &current_snapshot, &commands)
        {
            return Err(SandboxError::RebaseConflict(report));
        }

        let tx = Transaction {
            id: request.transaction_id,
            actor: request.actor,
            label: request.label,
            commands,
        };
        let commit = bus.dispatch(tx, registry)?;

        self.proposals.remove(&request.slot);
        if self.active_slot == request.slot.as_sandbox_slot() {
            self.active_slot = SandboxSlot::Baseline;
        }

        Ok(SandboxCommitOutcome {
            slot: request.slot,
            commit,
            rebased,
            partial,
            applied_hunk_ids,
            total_hunk_count,
            gate_warning_acknowledged,
        })
    }

    pub fn discard_proposal(&mut self, slot: ProposalSlot) -> Result<(), SandboxError> {
        self.proposals
            .remove(&slot)
            .ok_or(SandboxError::SlotNotOpen(slot))?;
        if self.active_slot == slot.as_sandbox_slot() {
            self.active_slot = SandboxSlot::Baseline;
        }
        Ok(())
    }

    pub fn discard_all(&mut self) {
        self.proposals.clear();
        self.active_slot = SandboxSlot::Baseline;
    }

    fn allocate_step_id(&mut self) -> Result<StepId, SandboxError> {
        let raw = self.next_step_raw;
        self.next_step_raw = self.next_step_raw.saturating_add(1);
        StepId::new(raw)
    }
}
