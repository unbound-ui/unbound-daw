use serde_json::{Value, json};
use unbound_daw_core::bus::{BusError, Command, ConflictEntityRef};
use unbound_daw_core::diff::{DiffOverlaySnapshot, build_diff_overlay_snapshot};
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::patch::{NonEmptyString, ParamKey};

use crate::error::McpError;
use crate::optimizer::{
    OptimizationApplyMode, OptimizationConfig, OptimizationStatus, OptimizationStopReason,
    run_audio_to_patch_optimization,
};
use crate::service::McpSessionHost;
use crate::telemetry_gate::TelemetryRenderOutcome;

impl McpSessionHost {
    pub fn auto_patch_optimize(
        &mut self,
        config: OptimizationConfig,
        apply_mode: OptimizationApplyMode,
        rollback_on_non_convergence: bool,
        expected_revision: Option<ProjectRevision>,
        label: NonEmptyString,
    ) -> Result<Value, McpError> {
        if apply_mode == OptimizationApplyMode::Preview
            && let Some(existing) = &self.active_preview
        {
            return Err(McpError::PreviewSessionConflict(format!(
                "preview session {} is already active; commit or discard it first",
                existing.id().get()
            )));
        }

        if let Some(exp) = expected_revision
            && exp != self.bus.revision()
        {
            let mut conflict = self.bus.build_revision_conflict(exp, &[]);
            conflict.affected_entities.push(ConflictEntityRef {
                entity_kind: "track".to_string(),
                entity_id: config.track_id.get().to_string(),
                path: Some("patch".to_string()),
            });
            return Err(McpError::Bus(BusError::RevisionConflict(conflict)));
        }

        let base_snapshot = self.bus.snapshot();
        let outcome = run_audio_to_patch_optimization(&base_snapshot, &config, &self.registry)?;

        self.last_telemetry = Some(TelemetryRenderOutcome::new(
            "auto_patch_optimize",
            config.sample_rate.get(),
            config.render_seed.get(),
            config.tick_range.start().get(),
            config.tick_range.end().get(),
            outcome.best_report,
            outcome.best_verdict.clone(),
        ));

        let converged = outcome.stop_reason == OptimizationStopReason::Converged;
        let improved = outcome.best_feasible
            && outcome.best_distance < outcome.baseline_distance
            && !outcome.best_params.is_empty();
        let should_apply =
            outcome.best_feasible && (converged || (!rollback_on_non_convergence && improved));

        if !should_apply {
            return Ok(json!({
                "status": OptimizationStatus::RolledBack,
                "stop_reason": outcome.stop_reason,
                "rolled_back": true,
                "apply_mode": apply_mode,
                "evaluations": outcome.evaluations,
                "optimizer_seed": outcome.optimizer_seed,
                "render_seed": outcome.render_seed,
                "baseline_distance": outcome.baseline_distance,
                "best_distance": outcome.best_distance,
                "baseline_report": outcome.baseline_report,
                "best_report": outcome.best_report,
                "best_verdict": outcome.best_verdict,
                "optimized_params": outcome.best_params,
                "trace": outcome.trace,
                "diff_overlay": null,
            }));
        }

        let status = if converged {
            OptimizationStatus::Converged
        } else {
            OptimizationStatus::AppliedBest
        };

        let mut commands = Vec::with_capacity(outcome.best_params.len());
        for change in &outcome.best_params {
            let key = ParamKey::new(change.param_key.clone())?;
            commands.push(Command::SetPatchNodeParam {
                track_id: config.track_id,
                node_id: change.node_id,
                key,
                value: change.after.clone(),
            });
        }

        let diff_overlay: Option<DiffOverlaySnapshot> = match apply_mode {
            OptimizationApplyMode::DryRun => {
                if commands.is_empty() {
                    None
                } else {
                    let mut preview_project = (*base_snapshot).clone();
                    if let Some(track) = preview_project.tracks.get_mut(&config.track_id) {
                        for change in &outcome.best_params {
                            if let Some(node) = track.patch.nodes.get_mut(&change.node_id) {
                                let key = ParamKey::new(change.param_key.clone())?;
                                node.params.insert(key, change.after.clone());
                            }
                        }
                    }
                    Some(build_diff_overlay_snapshot(
                        &base_snapshot,
                        &preview_project,
                        None,
                        None,
                    ))
                }
            }
            OptimizationApplyMode::Preview => {
                if commands.is_empty() {
                    None
                } else {
                    self.preview_begin(label, commands, expected_revision)?;
                    self.preview_diff_overlay()
                }
            }
            OptimizationApplyMode::Commit => {
                if commands.is_empty() {
                    None
                } else {
                    let before = self.bus.snapshot();
                    let tx = Self::build_transaction(&before, label, commands)?;
                    let _ = self
                        .bus
                        .dispatch_checked(tx, expected_revision, &self.registry)?;
                    self.record_current_snapshot();
                    Some(build_diff_overlay_snapshot(
                        &before,
                        &self.bus.snapshot(),
                        None,
                        None,
                    ))
                }
            }
        };

        Ok(json!({
            "status": status,
            "stop_reason": outcome.stop_reason,
            "rolled_back": false,
            "apply_mode": apply_mode,
            "evaluations": outcome.evaluations,
            "optimizer_seed": outcome.optimizer_seed,
            "render_seed": outcome.render_seed,
            "baseline_distance": outcome.baseline_distance,
            "best_distance": outcome.best_distance,
            "baseline_report": outcome.baseline_report,
            "best_report": outcome.best_report,
            "best_verdict": outcome.best_verdict,
            "optimized_params": outcome.best_params,
            "trace": outcome.trace,
            "diff_overlay": diff_overlay,
        }))
    }
}
