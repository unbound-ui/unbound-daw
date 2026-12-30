use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::acoustic::GateVerdictStatus;
use unbound_daw_core::bus::{Actor, TransactionBus};
use unbound_daw_core::id::{ProjectRevision, TrackId};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::sandbox::{
    PlanSandboxManager, ProposalSlot, SandboxCommitRequest, SandboxSlot, StageStepRequest,
};
use unbound_daw_dsp::DspNodeRegistry;

use super::acoustic_preview::render_preview_comparison;
use super::types::{
    BatchPlanApproveRequest, BatchPlanApproveResponse, BatchPlanError, BatchPlanPreviewResponse,
    BatchPlanStepReport, MacroPlanPhase, MacroPlanSubmission,
};
use super::validator::validate_macro_plan;
use super::window_selector::select_preview_window;

struct PendingPlanEntry {
    manager: PlanSandboxManager,
    slot: ProposalSlot,
    approval_ready: bool,
    gate_failed: bool,
    affected_tracks: BTreeSet<TrackId>,
}

#[derive(Default)]
pub struct BatchPlanGateway {
    pending: BTreeMap<String, PendingPlanEntry>,
}

impl BatchPlanGateway {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn has_pending(&self, plan_id: &str) -> bool {
        self.pending.contains_key(plan_id)
    }

    pub fn discard_plan(&mut self, plan_id: &str) -> bool {
        self.pending.remove(plan_id).is_some()
    }

    pub fn preview(
        &mut self,
        bus: &TransactionBus,
        submission: &MacroPlanSubmission,
        actor: Actor,
        dsp_registry: &DspNodeRegistry,
    ) -> Result<BatchPlanPreviewResponse, BatchPlanError> {
        let baseline = bus.snapshot();
        let validated = validate_macro_plan(&baseline, submission)?;

        let mut manager = PlanSandboxManager::from_bus(bus);
        let slot = ProposalSlot::ProposalA;
        let plan_title = NonEmptyString::new(submission.plan_id.clone())
            .map_err(|err| BatchPlanError::InvalidLabel(err.to_string()))?;
        manager.open_proposal(slot, plan_title, None)?;

        let mut step_reports = Vec::with_capacity(submission.steps.len());

        for (step_index, step) in submission.steps.iter().enumerate() {
            let title = NonEmptyString::new(step.title.clone())
                .map_err(|err| BatchPlanError::InvalidLabel(err.to_string()))?;
            let tool_name = NonEmptyString::new(step.tool_name.clone())
                .map_err(|err| BatchPlanError::InvalidLabel(err.to_string()))?;
            let stage_req = StageStepRequest {
                title,
                tool_name,
                actor,
                commands: step.commands.clone(),
                from_checkpoint: None,
                acoustic_delta: None,
                gate_verdict: None,
            };
            match manager.stage_step(slot, stage_req, dsp_registry) {
                Ok(outcome) => {
                    step_reports.push(BatchPlanStepReport {
                        step_index,
                        step_id: outcome.step_id,
                        title: step.title.clone(),
                        command_count: step.commands.len(),
                        hunk_ids: outcome.hunk_ids,
                    });
                }
                Err(source) => {
                    manager.discard_all();
                    return Err(BatchPlanError::StepStagingRolledBack { step_index, source });
                }
            }
        }

        let proposal = manager.proposal(slot)?;
        let hunks = proposal.hunks().to_vec();
        let mut affected_tracks_set: BTreeSet<TrackId> = BTreeSet::new();
        for hunk in &hunks {
            if let Some(track_id) = hunk.track_id {
                affected_tracks_set.insert(track_id);
            }
        }
        let affected_tracks: Vec<TrackId> = affected_tracks_set.iter().copied().collect();

        let candidate_snapshot = manager.snapshot_for_slot(SandboxSlot::ProposalA)?;

        let (
            preview_window,
            acoustic_preview,
            gate_status,
            clip_warning_zh,
            approval_ready,
            gate_failed,
        ) = if submission.skip_acoustic_preview {
            (None, None, None, None, true, false)
        } else {
            let window = select_preview_window(
                &candidate_snapshot,
                &hunks,
                &submission.preview_window,
                submission.sample_rate_hz,
            )?;
            let policy = submission.gate_policy.clone().unwrap_or_default();
            let snapshot = render_preview_comparison(
                &baseline,
                &candidate_snapshot,
                window,
                submission.sample_rate_hz,
                submission.render_seed,
                &policy,
                dsp_registry,
            )?;
            let status = snapshot.candidate_verdict.status;
            let warning = snapshot.clip_warning_zh.clone();
            let failed = status == GateVerdictStatus::Fail || warning.is_some();
            manager.set_slot_gate_verdict(slot, Some(snapshot.candidate_verdict.clone()))?;
            (
                Some(window),
                Some(snapshot),
                Some(status),
                warning,
                !failed,
                failed,
            )
        };

        let base_revision: ProjectRevision = baseline.revision;
        let phase = if approval_ready {
            MacroPlanPhase::AwaitingApproval
        } else {
            MacroPlanPhase::Previewed
        };

        self.pending.insert(
            submission.plan_id.clone(),
            PendingPlanEntry {
                manager,
                slot,
                approval_ready,
                gate_failed,
                affected_tracks: affected_tracks_set,
            },
        );

        Ok(BatchPlanPreviewResponse {
            plan_id: submission.plan_id.clone(),
            phase,
            base_revision,
            slot,
            effective_risk: validated.effective_risk,
            step_count: validated.step_count,
            total_command_count: validated.total_command_count,
            steps: step_reports,
            hunks,
            affected_tracks,
            preview_window,
            acoustic_preview,
            gate_status,
            clip_warning_zh,
            approval_ready,
        })
    }

    pub fn approve(
        &mut self,
        bus: &mut TransactionBus,
        request: &BatchPlanApproveRequest,
        actor: Actor,
        dsp_registry: &DspNodeRegistry,
    ) -> Result<BatchPlanApproveResponse, BatchPlanError> {
        let entry =
            self.pending
                .get(&request.plan_id)
                .ok_or_else(|| BatchPlanError::PlanNotFound {
                    plan_id: request.plan_id.clone(),
                })?;

        if (entry.gate_failed || !entry.approval_ready) && !request.allow_gate_warning {
            return Err(BatchPlanError::GateBlocked {
                plan_id: request.plan_id.clone(),
            });
        }

        let label = NonEmptyString::new(request.label.clone())
            .map_err(|err| BatchPlanError::InvalidLabel(err.to_string()))?;

        let mut owned =
            self.pending
                .remove(&request.plan_id)
                .ok_or_else(|| BatchPlanError::PlanNotFound {
                    plan_id: request.plan_id.clone(),
                })?;

        let commit_req = SandboxCommitRequest {
            slot: owned.slot,
            transaction_id: request.transaction_id,
            actor,
            label,
            selection: request.selection.clone(),
            allow_gate_warning: request.allow_gate_warning,
            gate_verdict_override: None,
        };

        let commit_outcome = match owned.manager.commit_proposal(bus, commit_req, dsp_registry) {
            Ok(outcome) => outcome,
            Err(err) => {
                self.pending.insert(request.plan_id.clone(), owned);
                return Err(BatchPlanError::Sandbox(err));
            }
        };

        Ok(BatchPlanApproveResponse {
            plan_id: request.plan_id.clone(),
            phase: MacroPlanPhase::Committed,
            committed_revision: commit_outcome.commit.revision,
            partial: commit_outcome.partial,
            applied_hunk_ids: commit_outcome.applied_hunk_ids,
            total_hunk_count: commit_outcome.total_hunk_count,
            gate_warning_acknowledged: commit_outcome.gate_warning_acknowledged,
            affected_tracks: owned.affected_tracks,
        })
    }
}

pub fn preview_macro_plan(
    gateway: &mut BatchPlanGateway,
    bus: &TransactionBus,
    submission: &MacroPlanSubmission,
    actor: Actor,
    dsp_registry: &DspNodeRegistry,
) -> Result<BatchPlanPreviewResponse, BatchPlanError> {
    gateway.preview(bus, submission, actor, dsp_registry)
}

pub fn approve_macro_plan(
    gateway: &mut BatchPlanGateway,
    bus: &mut TransactionBus,
    request: &BatchPlanApproveRequest,
    actor: Actor,
    dsp_registry: &DspNodeRegistry,
) -> Result<BatchPlanApproveResponse, BatchPlanError> {
    gateway.approve(bus, request, actor, dsp_registry)
}
