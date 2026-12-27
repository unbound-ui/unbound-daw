use serde_json::{Value, json};
use unbound_daw_core::audio_to_patch::{
    AudioToPatchPreviewMode, AudioToPatchSessionId, AudioToPatchSessionSnapshot, AudioToPatchStage,
};
use unbound_daw_core::diff::{DiffOverlaySnapshot, build_diff_overlay_snapshot};
use unbound_daw_core::id::{PreviewSessionId, ProjectRevision};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::preview::PreviewSlot;

use crate::error::McpError;
use crate::optimizer::{AudioToPatchSession, AudioToPatchSessionConfig};
use crate::service::McpSessionHost;
use crate::telemetry_gate::TelemetryRenderOutcome;

impl McpSessionHost {
    fn discard_owned_audio_to_patch_preview(&mut self) {
        if self.audio_to_patch_owns_preview {
            if let Some(preview) = self.active_preview.take() {
                self.bus.discard_preview(preview);
            }
            self.preview_commands.clear();
            self.audio_to_patch_owns_preview = false;
        }
    }

    fn mount_audio_to_patch_preview(
        &mut self,
        candidate_index: usize,
        slot: PreviewSlot,
    ) -> Result<(Option<PreviewSessionId>, DiffOverlaySnapshot), McpError> {
        self.discard_owned_audio_to_patch_preview();

        let (track_id, base_revision, commands) = {
            let session = self
                .active_audio_to_patch
                .as_ref()
                .ok_or(McpError::PreviewSessionMissing)?;
            (
                session.track_id(),
                session.base_revision(),
                session.candidate_commands(candidate_index)?,
            )
        };

        let mut preview_session_id = None;
        let mut preview_slot = None;

        if !commands.is_empty() && self.bus.revision() == base_revision {
            let base = self.bus.snapshot();
            let label = NonEmptyString::new(format!(
                "Audio-to-Patch preview track {} candidate {}",
                track_id.get(),
                candidate_index
            ))
            .map_err(|err| McpError::Internal(err.to_string()))?;
            let tracked_commands = commands.clone();
            let tx = Self::build_transaction(&base, label, commands)?;
            let mut preview = self.bus.begin_preview(tx, &self.registry)?;
            preview.select_slot(slot);
            preview_session_id = Some(preview.id());
            preview_slot = Some(slot);
            self.active_preview = Some(preview);
            self.preview_commands = tracked_commands;
            self.audio_to_patch_owns_preview = true;
        }

        let overlay = self
            .active_audio_to_patch
            .as_ref()
            .ok_or(McpError::PreviewSessionMissing)?
            .build_candidate_diff_overlay(candidate_index, preview_session_id, preview_slot)?;

        Ok((preview_session_id, overlay))
    }

    fn sync_audio_to_patch_review_state(&mut self) -> Result<(), McpError> {
        let should_mount = self.active_audio_to_patch.as_ref().is_some_and(|s| {
            s.stage() == AudioToPatchStage::ReadyForReview && s.candidate_count() > 0
        });
        if !should_mount {
            return Ok(());
        }

        let (preview_session_id, overlay) =
            self.mount_audio_to_patch_preview(0, PreviewSlot::CandidateB)?;
        if let Some(session) = &mut self.active_audio_to_patch {
            session.sync_review_overlay(preview_session_id, Some(overlay));
            if let (Some(cfg), Some(best)) = (session.config(), session.candidate(0)) {
                self.last_telemetry = Some(TelemetryRenderOutcome::new(
                    "audio_to_patch_session",
                    cfg.sample_rate.get(),
                    cfg.render_seed.get(),
                    cfg.tick_range.start().get(),
                    cfg.tick_range.end().get(),
                    best.report,
                    best.verdict.clone(),
                ));
            }
        }
        Ok(())
    }

    fn resolve_audio_to_patch_session_mut(
        &mut self,
        session_id: Option<AudioToPatchSessionId>,
    ) -> Result<&mut AudioToPatchSession, McpError> {
        let Some(session) = &mut self.active_audio_to_patch else {
            return Err(McpError::PreviewSessionMissing);
        };
        if let Some(req_id) = session_id
            && session.session_id() != req_id
        {
            return Err(McpError::EntityNotFound(format!(
                "audio-to-patch session {} not found",
                req_id.get()
            )));
        }
        Ok(session)
    }

    pub fn audio_to_patch_start(
        &mut self,
        config: AudioToPatchSessionConfig,
        run_immediately: bool,
        expected_revision: Option<ProjectRevision>,
    ) -> Result<AudioToPatchSessionSnapshot, McpError> {
        if let Some(existing) = &self.active_audio_to_patch
            && existing.is_active()
        {
            return Err(McpError::PreviewSessionConflict(format!(
                "audio-to-patch session {} is already active; apply or rollback it first",
                existing.session_id().get()
            )));
        }
        self.ensure_no_active_automix()?;
        if let Some(existing) = &self.active_preview {
            return Err(McpError::PreviewSessionConflict(format!(
                "preview session {} is already active; commit or discard it first",
                existing.id().get()
            )));
        }
        if let Some(exp) = expected_revision
            && exp != self.bus.revision()
        {
            return Err(self.build_track_patch_conflict(exp, config.track_id, &[]));
        }

        let session_id = AudioToPatchSessionId::new(self.next_audio_to_patch_session_id);
        self.next_audio_to_patch_session_id += 1;

        let base_snapshot = self.bus.snapshot();
        let track_id = config.track_id;
        let max_iterations = config.max_iterations;
        let max_total_render_secs = config.max_total_render_secs;

        let mut session = match AudioToPatchSession::start(
            session_id,
            base_snapshot.clone(),
            config,
            &self.registry,
        ) {
            Ok(s) => s,
            Err(err) => {
                self.active_audio_to_patch = Some(AudioToPatchSession::failed(
                    session_id,
                    track_id,
                    base_snapshot,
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

        self.active_audio_to_patch = Some(session);
        self.sync_audio_to_patch_review_state()?;

        Ok(self
            .active_audio_to_patch
            .as_ref()
            .ok_or(McpError::PreviewSessionMissing)?
            .snapshot())
    }

    pub fn audio_to_patch_step(
        &mut self,
        session_id: Option<AudioToPatchSessionId>,
        max_steps: usize,
    ) -> Result<AudioToPatchSessionSnapshot, McpError> {
        let registry = self.registry.clone();
        {
            let session = self.resolve_audio_to_patch_session_mut(session_id)?;
            session.step_batch(max_steps, &registry)?;
        }
        self.sync_audio_to_patch_review_state()?;
        Ok(self
            .active_audio_to_patch
            .as_ref()
            .ok_or(McpError::PreviewSessionMissing)?
            .snapshot())
    }

    pub fn audio_to_patch_status(
        &self,
        session_id: Option<AudioToPatchSessionId>,
    ) -> Result<Option<AudioToPatchSessionSnapshot>, McpError> {
        if let Some(req_id) = session_id {
            match &self.active_audio_to_patch {
                Some(session) if session.session_id() == req_id => {
                    return Ok(Some(session.snapshot()));
                }
                _ => {
                    return Err(McpError::EntityNotFound(format!(
                        "audio-to-patch session {} not found",
                        req_id.get()
                    )));
                }
            }
        }
        Ok(self.active_audio_to_patch_snapshot())
    }

    pub fn audio_to_patch_preview(
        &mut self,
        session_id: Option<AudioToPatchSessionId>,
        preview_mode: AudioToPatchPreviewMode,
        candidate_index: Option<usize>,
    ) -> Result<Value, McpError> {
        let cand_idx = {
            let session = self.resolve_audio_to_patch_session_mut(session_id)?;
            if !matches!(
                session.stage(),
                AudioToPatchStage::ReadyForReview | AudioToPatchStage::PreviewingCandidate
            ) {
                return Err(McpError::PreviewSessionConflict(format!(
                    "audio-to-patch session {} cannot switch preview in stage {:?}",
                    session.session_id().get(),
                    session.stage()
                )));
            }
            if preview_mode == AudioToPatchPreviewMode::ReferenceAudio
                && !session.has_reference_audio()
            {
                return Err(McpError::invalid_field(
                    "preview_mode",
                    "reference_audio preview requires a session started from reference_wav_path",
                ));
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

        let slot = match preview_mode {
            AudioToPatchPreviewMode::OriginalPatch | AudioToPatchPreviewMode::ReferenceAudio => {
                PreviewSlot::BaselineA
            }
            AudioToPatchPreviewMode::CandidatePatch => PreviewSlot::CandidateB,
        };

        let (preview_session_id, diff_overlay) =
            self.mount_audio_to_patch_preview(cand_idx, slot)?;
        let session = self.resolve_audio_to_patch_session_mut(session_id)?;
        session.set_preview_state(
            preview_mode,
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

    pub fn audio_to_patch_apply(
        &mut self,
        session_id: Option<AudioToPatchSessionId>,
        candidate_index: Option<usize>,
        expected_revision: Option<ProjectRevision>,
        label: Option<NonEmptyString>,
    ) -> Result<Value, McpError> {
        let (track_id, base_revision, cand_idx, commands) = {
            let session = self.resolve_audio_to_patch_session_mut(session_id)?;
            if !matches!(
                session.stage(),
                AudioToPatchStage::ReadyForReview | AudioToPatchStage::PreviewingCandidate
            ) {
                return Err(McpError::PreviewSessionConflict(format!(
                    "audio-to-patch session {} cannot apply in stage {:?}",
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
                session.track_id(),
                session.base_revision(),
                idx,
                session.candidate_commands(idx)?,
            )
        };

        if let Some(exp) = expected_revision
            && exp != self.bus.revision()
        {
            return Err(self.build_track_patch_conflict(exp, track_id, &commands));
        }
        if self.bus.revision() != base_revision {
            return Err(self.build_track_patch_conflict(base_revision, track_id, &commands));
        }

        self.discard_owned_audio_to_patch_preview();

        if commands.is_empty() {
            let current_rev = self.bus.revision();
            let session = self.resolve_audio_to_patch_session_mut(session_id)?;
            session.mark_applied(current_rev, cand_idx, None);
            return Ok(json!({
                "snapshot": session.snapshot(),
                "outcome": null,
                "diff_overlay": null,
            }));
        }

        let commit_label = match label {
            Some(l) => l,
            None => NonEmptyString::new(format!(
                "Apply Audio-to-Patch track {} candidate {}",
                track_id.get(),
                cand_idx
            ))
            .map_err(|err| McpError::Internal(err.to_string()))?,
        };
        let before = self.bus.snapshot();
        let tx = Self::build_transaction(&before, commit_label, commands)?;
        let outcome = self
            .bus
            .dispatch_checked(tx, Some(base_revision), &self.registry)?;
        self.record_current_snapshot();
        let diff_overlay = build_diff_overlay_snapshot(&before, &self.bus.snapshot(), None, None);

        let session = self.resolve_audio_to_patch_session_mut(session_id)?;
        session.mark_applied(outcome.revision, cand_idx, Some(diff_overlay.clone()));
        let snapshot = session.snapshot();

        Ok(json!({
            "snapshot": snapshot,
            "outcome": outcome,
            "diff_overlay": diff_overlay,
        }))
    }

    pub fn audio_to_patch_rollback(
        &mut self,
        session_id: Option<AudioToPatchSessionId>,
        expected_revision: Option<ProjectRevision>,
        label: Option<NonEmptyString>,
    ) -> Result<Value, McpError> {
        let (stage, track_id, base_revision, applied_revision) = {
            let session = self.resolve_audio_to_patch_session_mut(session_id)?;
            (
                session.stage(),
                session.track_id(),
                session.base_revision(),
                session.applied_revision(),
            )
        };

        match stage {
            AudioToPatchStage::AnalyzingReference
            | AudioToPatchStage::Optimizing
            | AudioToPatchStage::ReadyForReview
            | AudioToPatchStage::PreviewingCandidate => {
                self.discard_owned_audio_to_patch_preview();
                let session = self.resolve_audio_to_patch_session_mut(session_id)?;
                session.mark_rolled_back(None);
                Ok(json!({
                    "snapshot": session.snapshot(),
                    "rollback_outcome": null,
                }))
            }
            AudioToPatchStage::Applied => {
                let current_rev = self.bus.revision();
                if let Some(exp) = expected_revision
                    && exp != current_rev
                {
                    return Err(self.build_track_patch_conflict(exp, track_id, &[]));
                }
                if let Some(applied_rev) = applied_revision
                    && current_rev != applied_rev
                    && expected_revision != Some(current_rev)
                {
                    return Err(self.build_track_patch_conflict(applied_rev, track_id, &[]));
                }

                if current_rev == base_revision {
                    let session = self.resolve_audio_to_patch_session_mut(session_id)?;
                    session.mark_rolled_back(Some(base_revision));
                    return Ok(json!({
                        "snapshot": session.snapshot(),
                        "rollback_outcome": null,
                    }));
                }

                let rollback_label = match label {
                    Some(l) => l,
                    None => NonEmptyString::new(format!(
                        "Rollback Audio-to-Patch track {} to rev {}",
                        track_id.get(),
                        base_revision.get()
                    ))
                    .map_err(|err| McpError::Internal(err.to_string()))?,
                };
                let outcome = self.history_rollback_to_revision(base_revision, rollback_label)?;
                let session = self.resolve_audio_to_patch_session_mut(session_id)?;
                session.mark_rolled_back(Some(outcome.revision));
                Ok(json!({
                    "snapshot": session.snapshot(),
                    "rollback_outcome": outcome,
                }))
            }
            AudioToPatchStage::Idle | AudioToPatchStage::RolledBack | AudioToPatchStage::Failed => {
                Err(McpError::PreviewSessionConflict(format!(
                    "audio-to-patch session cannot be rolled back in stage {stage:?}"
                )))
            }
        }
    }
}
