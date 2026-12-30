use std::collections::BTreeSet;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::acoustic::{AcousticDelta, AcousticGateVerdict};
use crate::bus::{Actor, Command, Transaction, apply_transaction_to_snapshot};
use crate::diff::{
    DetailedProjectDiff, DiffOverlaySnapshot, DiffSummary, ProjectDiff,
    build_diff_overlay_snapshot, compute_detailed_project_diff, compute_project_diff,
};
use crate::id::{TrackId, TransactionId};
use crate::model::Project;
use crate::patch::{NodeRegistry, NonEmptyString};

use super::partial_commit::{IndexedCommand, build_indexed_commands};
use super::types::{
    HunkId, ProposalSlot, SandboxError, SandboxHunk, SandboxRegionBounds, StageStepRequest, StepId,
};

#[derive(Debug, Clone)]
pub struct PlanStep {
    pub step_id: StepId,
    pub title: NonEmptyString,
    pub tool_name: NonEmptyString,
    pub actor: Actor,
    pub commands: Vec<Command>,
    pub snapshot_after: Arc<Project>,
    pub step_diff: ProjectDiff,
    pub acoustic_delta: Option<AcousticDelta>,
    pub gate_verdict: Option<AcousticGateVerdict>,
}

impl PlanStep {
    pub fn summary(&self) -> PlanStepSummary {
        PlanStepSummary {
            step_id: self.step_id,
            title: self.title.clone(),
            tool_name: self.tool_name.clone(),
            actor: self.actor,
            command_count: self.commands.len(),
            hunk_ids: (0..self.commands.len())
                .map(|index| HunkId::from_step_and_index(self.step_id, index))
                .collect(),
            acoustic_delta: self.acoustic_delta,
            gate_verdict: self.gate_verdict.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanStepSummary {
    pub step_id: StepId,
    pub title: NonEmptyString,
    pub tool_name: NonEmptyString,
    pub actor: Actor,
    pub command_count: usize,
    pub hunk_ids: Vec<HunkId>,
    pub acoustic_delta: Option<AcousticDelta>,
    pub gate_verdict: Option<AcousticGateVerdict>,
}

#[derive(Debug, Clone)]
pub struct ProposalSandbox {
    pub(crate) slot: ProposalSlot,
    pub(crate) title: NonEmptyString,
    pub(crate) region_bounds: Option<SandboxRegionBounds>,
    pub(crate) steps: Vec<PlanStep>,
    pub(crate) cumulative_diff: ProjectDiff,
    pub(crate) cumulative_detailed_diff: DetailedProjectDiff,
    pub(crate) indexed_commands: Vec<IndexedCommand>,
    pub(crate) gate_verdict: Option<AcousticGateVerdict>,
}

impl ProposalSandbox {
    pub(crate) fn new(
        slot: ProposalSlot,
        title: NonEmptyString,
        region_bounds: Option<SandboxRegionBounds>,
        baseline: &Project,
    ) -> Self {
        let cumulative_diff = compute_project_diff(baseline, baseline);
        let cumulative_detailed_diff = compute_detailed_project_diff(baseline, baseline);
        Self {
            slot,
            title,
            region_bounds,
            steps: Vec::new(),
            cumulative_diff,
            cumulative_detailed_diff,
            indexed_commands: Vec::new(),
            gate_verdict: None,
        }
    }

    pub const fn slot(&self) -> ProposalSlot {
        self.slot
    }

    pub fn title(&self) -> &NonEmptyString {
        &self.title
    }

    pub fn region_bounds(&self) -> Option<&SandboxRegionBounds> {
        self.region_bounds.as_ref()
    }

    pub fn steps(&self) -> &[PlanStep] {
        &self.steps
    }

    pub fn step_count(&self) -> usize {
        self.steps.len()
    }

    pub fn step_summaries(&self) -> Vec<PlanStepSummary> {
        self.steps.iter().map(PlanStep::summary).collect()
    }

    pub fn snapshot(&self, baseline: &Arc<Project>) -> Arc<Project> {
        self.steps.last().map_or_else(
            || Arc::clone(baseline),
            |step| Arc::clone(&step.snapshot_after),
        )
    }

    pub fn snapshot_at_checkpoint(&self, step_id: StepId) -> Result<Arc<Project>, SandboxError> {
        self.steps
            .iter()
            .find(|step| step.step_id == step_id)
            .map(|step| Arc::clone(&step.snapshot_after))
            .ok_or(SandboxError::CheckpointNotFound {
                slot: self.slot,
                step_id,
            })
    }

    pub fn cumulative_diff(&self) -> &ProjectDiff {
        &self.cumulative_diff
    }

    pub fn cumulative_detailed_diff(&self) -> &DetailedProjectDiff {
        &self.cumulative_detailed_diff
    }

    pub fn diff_summary(&self) -> &DiffSummary {
        &self.cumulative_detailed_diff.summary
    }

    pub fn diff_overlay_snapshot(&self, baseline: &Arc<Project>) -> DiffOverlaySnapshot {
        let current = self.snapshot(baseline);
        build_diff_overlay_snapshot(baseline, &current, None, None)
    }

    pub fn hunks(&self) -> Vec<SandboxHunk> {
        self.indexed_commands
            .iter()
            .map(|item| item.hunk.clone())
            .collect()
    }

    pub fn affected_tracks(&self) -> Vec<TrackId> {
        let tracks: BTreeSet<TrackId> = self
            .indexed_commands
            .iter()
            .filter_map(|item| item.hunk.track_id)
            .collect();
        tracks.into_iter().collect()
    }

    pub fn latest_acoustic_delta(&self) -> Option<AcousticDelta> {
        self.steps.iter().rev().find_map(|step| step.acoustic_delta)
    }

    pub fn gate_verdict(&self) -> Option<&AcousticGateVerdict> {
        self.gate_verdict.as_ref()
    }

    pub(crate) fn set_gate_verdict(&mut self, verdict: Option<AcousticGateVerdict>) {
        self.gate_verdict = verdict;
    }

    pub(crate) fn rebuild_derived(&mut self, baseline: &Arc<Project>) {
        let tip = self.snapshot(baseline);
        self.cumulative_diff = compute_project_diff(baseline, &tip);
        self.cumulative_detailed_diff = compute_detailed_project_diff(baseline, &tip);
        let step_refs: Vec<(StepId, &[Command])> = self
            .steps
            .iter()
            .map(|step| (step.step_id, step.commands.as_slice()))
            .collect();
        self.indexed_commands = build_indexed_commands(baseline, &step_refs);
        self.gate_verdict = self
            .steps
            .iter()
            .rev()
            .find_map(|step| step.gate_verdict.clone());
    }

    pub(crate) fn stage_step(
        &mut self,
        baseline: &Arc<Project>,
        step_id: StepId,
        request: StageStepRequest,
        registry: &dyn NodeRegistry,
    ) -> Result<Vec<HunkId>, SandboxError> {
        let truncate_len = match request.from_checkpoint {
            None => self.steps.len(),
            Some(checkpoint_id) => self
                .steps
                .iter()
                .position(|step| step.step_id == checkpoint_id)
                .map(|idx| idx + 1)
                .ok_or(SandboxError::CheckpointNotFound {
                    slot: self.slot,
                    step_id: checkpoint_id,
                })?,
        };

        let base_snapshot = if truncate_len == 0 {
            Arc::clone(baseline)
        } else {
            Arc::clone(&self.steps[truncate_len - 1].snapshot_after)
        };

        let tx_id = TransactionId::new(base_snapshot.id_allocator.peek_next().max(step_id.get()));
        let tx = Transaction {
            id: tx_id,
            actor: request.actor,
            label: request.title.clone(),
            commands: request.commands.clone(),
        };

        let (next_project, step_diff) =
            apply_transaction_to_snapshot(&base_snapshot, &tx, registry)?;

        let new_step = PlanStep {
            step_id,
            title: request.title,
            tool_name: request.tool_name,
            actor: request.actor,
            commands: request.commands,
            snapshot_after: Arc::new(next_project),
            step_diff,
            acoustic_delta: request.acoustic_delta,
            gate_verdict: request.gate_verdict,
        };

        let hunk_ids: Vec<HunkId> = (0..new_step.commands.len())
            .map(|idx| HunkId::from_step_and_index(step_id, idx))
            .collect();

        self.steps.truncate(truncate_len);
        self.steps.push(new_step);
        self.rebuild_derived(baseline);
        Ok(hunk_ids)
    }

    pub(crate) fn replace_step(
        &mut self,
        baseline: &Arc<Project>,
        target_step_id: StepId,
        replacement: StageStepRequest,
        registry: &dyn NodeRegistry,
    ) -> Result<Vec<HunkId>, SandboxError> {
        let target_idx = self
            .steps
            .iter()
            .position(|step| step.step_id == target_step_id)
            .ok_or(SandboxError::CheckpointNotFound {
                slot: self.slot,
                step_id: target_step_id,
            })?;

        let mut working_steps = self.steps[..target_idx].to_vec();
        let mut current_snapshot = working_steps.last().map_or_else(
            || Arc::clone(baseline),
            |step| Arc::clone(&step.snapshot_after),
        );

        let replacement_tx_id = TransactionId::new(
            current_snapshot
                .id_allocator
                .peek_next()
                .max(target_step_id.get()),
        );
        let replacement_tx = Transaction {
            id: replacement_tx_id,
            actor: replacement.actor,
            label: replacement.title.clone(),
            commands: replacement.commands.clone(),
        };
        let (replaced_project, replaced_diff) =
            apply_transaction_to_snapshot(&current_snapshot, &replacement_tx, registry)?;
        current_snapshot = Arc::new(replaced_project);

        let hunk_ids: Vec<HunkId> = (0..replacement.commands.len())
            .map(|idx| HunkId::from_step_and_index(target_step_id, idx))
            .collect();

        working_steps.push(PlanStep {
            step_id: target_step_id,
            title: replacement.title,
            tool_name: replacement.tool_name,
            actor: replacement.actor,
            commands: replacement.commands,
            snapshot_after: Arc::clone(&current_snapshot),
            step_diff: replaced_diff,
            acoustic_delta: replacement.acoustic_delta,
            gate_verdict: replacement.gate_verdict,
        });

        for existing in &self.steps[target_idx + 1..] {
            let replay_tx_id = TransactionId::new(
                current_snapshot
                    .id_allocator
                    .peek_next()
                    .max(existing.step_id.get()),
            );
            let replay_tx = Transaction {
                id: replay_tx_id,
                actor: existing.actor,
                label: existing.title.clone(),
                commands: existing.commands.clone(),
            };
            let (replayed_project, replayed_diff) =
                apply_transaction_to_snapshot(&current_snapshot, &replay_tx, registry)?;
            current_snapshot = Arc::new(replayed_project);
            working_steps.push(PlanStep {
                step_id: existing.step_id,
                title: existing.title.clone(),
                tool_name: existing.tool_name.clone(),
                actor: existing.actor,
                commands: existing.commands.clone(),
                snapshot_after: Arc::clone(&current_snapshot),
                step_diff: replayed_diff,
                acoustic_delta: existing.acoustic_delta,
                gate_verdict: existing.gate_verdict.clone(),
            });
        }

        self.steps = working_steps;
        self.rebuild_derived(baseline);
        Ok(hunk_ids)
    }

    pub(crate) fn rollback_to_checkpoint(
        &mut self,
        baseline: &Arc<Project>,
        checkpoint_step_id: Option<StepId>,
    ) -> Result<(), SandboxError> {
        match checkpoint_step_id {
            None => {
                self.steps.clear();
            }
            Some(step_id) => {
                let pos = self
                    .steps
                    .iter()
                    .position(|step| step.step_id == step_id)
                    .ok_or(SandboxError::CheckpointNotFound {
                        slot: self.slot,
                        step_id,
                    })?;
                self.steps.truncate(pos + 1);
            }
        }
        self.rebuild_derived(baseline);
        Ok(())
    }
}
