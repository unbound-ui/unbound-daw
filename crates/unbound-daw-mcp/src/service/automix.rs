use serde_json::{Value, json};
use unbound_daw_core::automix::{AutoMixSessionSnapshot, AutoMixStage};
use unbound_daw_core::bus::BusError;
use unbound_daw_core::diff::{DiffOverlaySnapshot, build_diff_overlay_snapshot};
use unbound_daw_core::id::{AutoMixSessionId, PreviewSessionId, ProjectRevision};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::preview::PreviewSlot;

use crate::automix::{AutoMixSession, AutoMixSessionConfig};
use crate::error::McpError;
use crate::service::McpSessionHost;
use crate::telemetry_gate::TelemetryRenderOutcome;

impl McpSessionHost {
    pub fn active_automix(&self) -> Option<&AutoMixSession> {
        self.active_automix.as_ref()
    }

    pub fn active_automix_snapshot(&self) -> Option<AutoMixSessionSnapshot> {
        self.active_automix.as_ref().map(AutoMixSession::snapshot)
    }

    pub(super) fn ensure_no_active_automix(&self) -> Result<(), McpError> {
        if let Some(existing) = &self.active_automix
            && existing.is_active()
        {
            return Err(McpError::PreviewSessionConflict(format!(
                "automix session {} is already active; apply or rollback it first",
                existing.session_id().get()
            )));
        }
        Ok(())
    }

    pub(super) fn discard_owned_automix_preview(&mut self) {
        if self.automix_owns_preview {
            if let Some(preview) = self.active_preview.take() {
                self.bus.discard_preview(preview);
            }
            self.preview_commands.clear();
            self.automix_owns_preview = false;
        }
    }

    fn resolve_automix_session_mut(
        &mut self,
        session_id: Option<AutoMixSessionId>,
    ) -> Result<&mut AutoMixSession, McpError> {
        let Some(session) = &mut self.active_automix else {
            return Err(McpError::PreviewSessionMissing);
        };
        if let Some(req_id) = session_id
            && session.session_id() != req_id
        {
            return Err(McpError::EntityNotFound(format!(
                "automix session {} not found",
                req_id.get()
            )));
        }
        Ok(session)
    }

    fn mount_automix_preview(
        &mut self,
        candidate_index: usize,
        slot: PreviewSlot,
    ) -> Result<(Option<PreviewSessionId>, DiffOverlaySnapshot), McpError> {
        self.discard_owned_automix_preview();

        let (base_revision, commands) = {
            let session = self
                .active_automix
                .as_ref()
                .ok_or(McpError::PreviewSessionMissing)?;
            (
                session.base_revision(),
                session.candidate_commands(candidate_index)?,
            )
        };

        let mut preview_session_id = None;
        let mut preview_slot = None;

        if !commands.is_empty() && self.bus.revision() == base_revision {
            let base = self.bus.snapshot();
            let label =
                NonEmptyString::new(format!("Auto-Mix preview candidate {candidate_index}"))
                    .map_err(|err| McpError::Internal(err.to_string()))?;
            let tx = Self::build_transaction(&base, label, commands.clone())?;
            let mut preview = self.bus.begin_preview(tx, &self.registry)?;
            preview.select_slot(slot);
            preview_session_id = Some(preview.id());
            preview_slot = Some(slot);
            self.active_preview = Some(preview);
            self.preview_commands = commands;
            self.automix_owns_preview = true;
        }

        let overlay = self
            .active_automix
            .as_ref()
            .ok_or(McpError::PreviewSessionMissing)?
            .build_candidate_diff_overlay(
                candidate_index,
                preview_session_id,
                preview_slot,
                &self.registry,
            )?;

        Ok((preview_session_id, overlay))
    }

    fn sync_automix_review_state(&mut self) -> Result<(), McpError> {
        let should_mount = self
            .active_automix
            .as_ref()
            .is_some_and(|s| s.stage() == AutoMixStage::ReadyForReview && s.candidate_count() > 0);
        if !should_mount {
            return Ok(());
        }

        let (preview_session_id, overlay) =
            self.mount_automix_preview(0, PreviewSlot::CandidateB)?;
        if let Some(session) = &mut self.active_automix {
            let active_slot = preview_session_id.map(|_| PreviewSlot::CandidateB);
            session.sync_review_overlay(preview_session_id, active_slot, Some(overlay));
            if let (Some(cfg), Some(best)) = (session.config(), session.candidate(0)) {
                self.last_telemetry = Some(TelemetryRenderOutcome {
                    target: "automix_session".to_string(),
                    sample_rate_hz: cfg.sample_rate.get(),
                    seed: cfg.render_seed.get(),
                    start_tick: cfg.tick_range.start().get(),
                    end_tick: cfg.tick_range.end().get(),
                    report: best.report,
                    verdict: best.verdict.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn automix_start(
        &mut self,
        config: AutoMixSessionConfig,
        run_immediately: bool,
        expected_revision: Option<ProjectRevision>,
    ) -> Result<AutoMixSessionSnapshot, McpError> {
        self.ensure_no_active_automix()?;
        if let Some(existing) = &self.active_audio_to_patch
            && existing.is_active()
        {
            return Err(McpError::PreviewSessionConflict(format!(
                "audio-to-patch session {} is already active; apply or rollback it first",
                existing.session_id().get()
            )));
        }
        if let Some(existing) = &self.active_preview {
            return Err(McpError::PreviewSessionConflict(format!(
                "preview session {} is already active; commit or discard it first",
                existing.id().get()
            )));
        }
        if let Some(exp) = expected_revision
            && exp != self.bus.revision()
        {
            return Err(McpError::Bus(BusError::RevisionConflict(
                self.bus.build_revision_conflict(exp, &[]),
            )));
        }

        let session_id = AutoMixSessionId::new(self.next_automix_session_id);
        self.next_automix_session_id += 1;

        let base_snapshot = self.bus.snapshot();
        let (target_clone, max_iterations, max_total_render_secs) = (
            config.target.clone(),
            config.max_iterations,
            config.max_total_render_secs,
        );

        let mut session = match AutoMixSession::start(
            session_id,
            base_snapshot.clone(),
            config,
            &self.registry,
        ) {
            Ok(s) => s,
            Err(err) => {
                self.active_automix = Some(AutoMixSession::failed(
                    session_id,
                    base_snapshot,
                    target_clone,
                    max_iterations,
                    max_total_render_secs,
                    err.machine_code(),
                    err.to_string(),
                ));
                return Err(err);
            }
        };

        if run_immediately {
            session.run_to_completion(&self.registry)?;
        }
        self.active_automix = Some(session);
        self.sync_automix_review_state()?;
        self.active_automix_snapshot()
            .ok_or(McpError::PreviewSessionMissing)
    }

    pub fn automix_step(
        &mut self,
        session_id: Option<AutoMixSessionId>,
        max_steps: usize,
    ) -> Result<AutoMixSessionSnapshot, McpError> {
        let registry = self.registry.clone();
        self.resolve_automix_session_mut(session_id)?
            .step_batch(max_steps, &registry)?;
        self.sync_automix_review_state()?;
        self.active_automix_snapshot()
            .ok_or(McpError::PreviewSessionMissing)
    }

    pub fn automix_status(
        &self,
        session_id: Option<AutoMixSessionId>,
    ) -> Result<Option<AutoMixSessionSnapshot>, McpError> {
        if let Some(req_id) = session_id {
            match &self.active_automix {
                Some(session) if session.session_id() == req_id => {
                    return Ok(Some(session.snapshot()));
                }
                _ => {
                    return Err(McpError::EntityNotFound(format!(
                        "automix session {} not found",
                        req_id.get()
                    )));
                }
            }
        }
        Ok(self.active_automix_snapshot())
    }

    pub fn automix_preview(
        &mut self,
        session_id: Option<AutoMixSessionId>,
        slot: PreviewSlot,
        candidate_index: Option<usize>,
    ) -> Result<Value, McpError> {
        let cand_idx = {
            let session = self.resolve_automix_session_mut(session_id)?;
            if !matches!(
                session.stage(),
                AutoMixStage::ReadyForReview | AutoMixStage::PreviewingCandidate
            ) {
                return Err(McpError::PreviewSessionConflict(format!(
                    "automix session {} cannot switch preview in stage {:?}",
                    session.session_id().get(),
                    session.stage()
                )));
            }
            let idx = candidate_index.unwrap_or(session.selected_candidate_index());
            if idx >= session.candidate_count() {
                return Err(McpError::invalid_field(
                    "candidate_index",
                    format!(
                        "candidate_index {idx} out of range (available: {})",
                        session.candidate_count()
                    ),
                ));
            }
            idx
        };

        let (preview_session_id, diff_overlay) = self.mount_automix_preview(cand_idx, slot)?;
        let session = self.resolve_automix_session_mut(session_id)?;
        session.set_preview_state(
            slot,
            cand_idx,
            preview_session_id,
            Some(diff_overlay.clone()),
        );
        let snapshot = session.snapshot();
        Ok(json!({
            "snapshot": snapshot,
            "diff_overlay": diff_overlay,
        }))
    }

    pub fn automix_apply(
        &mut self,
        session_id: Option<AutoMixSessionId>,
        candidate_index: Option<usize>,
        expected_revision: Option<ProjectRevision>,
        label: Option<NonEmptyString>,
    ) -> Result<Value, McpError> {
        let (base_revision, cand_idx, commands) = {
            let session = self.resolve_automix_session_mut(session_id)?;
            if !matches!(
                session.stage(),
                AutoMixStage::ReadyForReview | AutoMixStage::PreviewingCandidate
            ) {
                return Err(McpError::PreviewSessionConflict(format!(
                    "automix session {} cannot apply in stage {:?}",
                    session.session_id().get(),
                    session.stage()
                )));
            }
            let idx = candidate_index.unwrap_or(session.selected_candidate_index());
            let candidate = session.candidate(idx).ok_or_else(|| {
                McpError::invalid_field(
                    "candidate_index",
                    format!(
                        "candidate_index {idx} out of range (available: {})",
                        session.candidate_count()
                    ),
                )
            })?;
            if !candidate.feasible {
                return Err(McpError::PreviewSessionConflict(format!(
                    "candidate {idx} did not pass the acoustic gate and cannot be applied"
                )));
            }
            (
                session.base_revision(),
                idx,
                session.candidate_commands(idx)?,
            )
        };

        if let Some(exp) = expected_revision
            && exp != self.bus.revision()
        {
            return Err(McpError::Bus(BusError::RevisionConflict(
                self.bus.build_revision_conflict(exp, &commands),
            )));
        }
        if self.bus.revision() != base_revision {
            return Err(McpError::Bus(BusError::RevisionConflict(
                self.bus.build_revision_conflict(base_revision, &commands),
            )));
        }

        self.discard_owned_automix_preview();

        if commands.is_empty() {
            let current_rev = self.bus.revision();
            let session = self.resolve_automix_session_mut(session_id)?;
            session.mark_applied(current_rev, cand_idx, None);
            return Ok(json!({
                "snapshot": session.snapshot(),
                "outcome": null,
                "diff_overlay": null,
            }));
        }

        let commit_label = match label {
            Some(l) => l,
            None => NonEmptyString::new(format!("Apply Auto-Mix candidate {cand_idx}"))
                .map_err(|err| McpError::Internal(err.to_string()))?,
        };
        let before = self.bus.snapshot();
        let tx = Self::build_transaction(&before, commit_label, commands)?;
        let preview = self.bus.begin_preview(tx, &self.registry)?;
        let outcome = self.bus.commit_preview(preview, &self.registry)?;
        self.record_current_snapshot();
        let diff_overlay = build_diff_overlay_snapshot(&before, &self.bus.snapshot(), None, None);

        let session = self.resolve_automix_session_mut(session_id)?;
        session.mark_applied(outcome.revision, cand_idx, Some(diff_overlay.clone()));
        let snapshot = session.snapshot();

        Ok(json!({
            "snapshot": snapshot,
            "outcome": outcome,
            "diff_overlay": diff_overlay,
        }))
    }

    pub fn automix_rollback(
        &mut self,
        session_id: Option<AutoMixSessionId>,
        expected_revision: Option<ProjectRevision>,
        label: Option<NonEmptyString>,
    ) -> Result<Value, McpError> {
        let (stage, base_revision, applied_revision) = {
            let session = self.resolve_automix_session_mut(session_id)?;
            (
                session.stage(),
                session.base_revision(),
                session.applied_revision(),
            )
        };

        match stage {
            AutoMixStage::AnalyzingStems
            | AutoMixStage::Optimizing
            | AutoMixStage::ReadyForReview
            | AutoMixStage::PreviewingCandidate => {
                self.discard_owned_automix_preview();
                let session = self.resolve_automix_session_mut(session_id)?;
                session.mark_rolled_back(None);
                Ok(json!({
                    "snapshot": session.snapshot(),
                    "rollback_outcome": null,
                }))
            }
            AutoMixStage::Applied => {
                let current_rev = self.bus.revision();
                if let Some(exp) = expected_revision
                    && exp != current_rev
                {
                    return Err(McpError::Bus(BusError::RevisionConflict(
                        self.bus.build_revision_conflict(exp, &[]),
                    )));
                }
                if let Some(applied_rev) = applied_revision
                    && current_rev != applied_rev
                    && expected_revision != Some(current_rev)
                {
                    return Err(McpError::Bus(BusError::RevisionConflict(
                        self.bus.build_revision_conflict(applied_rev, &[]),
                    )));
                }

                if current_rev == base_revision {
                    let session = self.resolve_automix_session_mut(session_id)?;
                    session.mark_rolled_back(Some(base_revision));
                    return Ok(json!({
                        "snapshot": session.snapshot(),
                        "rollback_outcome": null,
                    }));
                }

                let rollback_label = match label {
                    Some(l) => l,
                    None => NonEmptyString::new(format!(
                        "Rollback Auto-Mix to rev {}",
                        base_revision.get()
                    ))
                    .map_err(|err| McpError::Internal(err.to_string()))?,
                };
                let outcome = self.history_rollback_to_revision(base_revision, rollback_label)?;
                let session = self.resolve_automix_session_mut(session_id)?;
                session.mark_rolled_back(Some(outcome.revision));
                Ok(json!({
                    "snapshot": session.snapshot(),
                    "rollback_outcome": outcome,
                }))
            }
            AutoMixStage::Idle | AutoMixStage::RolledBack | AutoMixStage::Failed => {
                Err(McpError::PreviewSessionConflict(format!(
                    "automix session cannot be rolled back in stage {stage:?}"
                )))
            }
        }
    }
}
