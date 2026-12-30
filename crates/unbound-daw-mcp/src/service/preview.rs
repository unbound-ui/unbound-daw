use serde_json::{Value, json};
use unbound_daw_core::bus::{Actor, BusError, Command, CommitOutcome};
use unbound_daw_core::diff::compute_detailed_project_diff;
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::preview::PreviewSlot;

use crate::error::McpError;
use crate::resources::PreviewStatusSummary;
use crate::service::McpSessionHost;

impl McpSessionHost {
    pub fn preview_begin(
        &mut self,
        label: NonEmptyString,
        commands: Vec<Command>,
        expected_revision: Option<ProjectRevision>,
    ) -> Result<Value, McpError> {
        if let Some(existing) = &self.active_preview {
            return Err(McpError::PreviewSessionConflict(format!(
                "preview session {} is already active; commit or discard it first",
                existing.id().get()
            )));
        }
        if let Some(a2p) = &self.active_audio_to_patch
            && a2p.is_active()
        {
            return Err(McpError::PreviewSessionConflict(format!(
                "audio-to-patch session {} is already active; apply or rollback it first",
                a2p.session_id().get()
            )));
        }
        self.ensure_no_active_automix()?;
        self.verify_bus_revision(expected_revision, &commands)?;
        let base = self.bus.snapshot();
        let tracked_commands = commands.clone();
        let tx = Self::build_transaction(&base, label, commands)?;
        let session = self.bus.begin_preview(tx, &self.registry)?;
        let status = PreviewStatusSummary::from_session(&session);
        let detailed_diff = session.detailed_diff().clone();
        self.active_preview = Some(session);
        self.preview_commands = tracked_commands;
        self.audio_to_patch_owns_preview = false;
        self.automix_owns_preview = false;
        self.proposal_owns_preview = None;
        Ok(json!({
            "mode": "preview",
            "session": status,
            "detailed_diff": detailed_diff,
        }))
    }

    pub fn preview_apply(
        &mut self,
        label: NonEmptyString,
        commands: Vec<Command>,
    ) -> Result<Value, McpError> {
        let Some(session) = &mut self.active_preview else {
            return Err(McpError::PreviewSessionMissing);
        };
        let candidate = session.candidate_snapshot();
        let tracked_commands = commands.clone();
        let tx = Self::build_transaction(&candidate, label, commands)?;
        session.apply_preview_transaction(tx, &self.registry)?;
        self.preview_commands.extend(tracked_commands);
        let status = PreviewStatusSummary::from_session(session);
        let detailed_diff = session.detailed_diff().clone();
        Ok(json!({
            "mode": "preview",
            "session": status,
            "detailed_diff": detailed_diff,
        }))
    }

    pub fn preview_switch_slot(&mut self, slot: PreviewSlot) -> Result<Value, McpError> {
        let Some(session) = &mut self.active_preview else {
            return Err(McpError::PreviewSessionMissing);
        };
        session.select_slot(slot);
        let status = PreviewStatusSummary::from_session(session);
        Ok(json!({
            "session": status,
            "active_slot": slot,
        }))
    }

    pub fn preview_diff(&self) -> Result<Value, McpError> {
        let Some(session) = &self.active_preview else {
            return Err(McpError::PreviewSessionMissing);
        };
        let status = PreviewStatusSummary::from_session(session);
        Ok(json!({
            "session": status,
            "detailed_diff": session.detailed_diff(),
        }))
    }

    pub fn preview_commit(&mut self) -> Result<Value, McpError> {
        let Some(session_ref) = &self.active_preview else {
            return Err(McpError::PreviewSessionMissing);
        };
        let actual_revision = self.bus.revision();
        if actual_revision != session_ref.base_revision() {
            let conflict = self
                .bus
                .build_revision_conflict(session_ref.base_revision(), &self.preview_commands);
            return Err(McpError::Bus(BusError::RevisionConflict(conflict)));
        }
        let Some(session) = self.active_preview.take() else {
            return Err(McpError::PreviewSessionMissing);
        };
        self.audio_to_patch_owns_preview = false;
        self.automix_owns_preview = false;
        self.proposal_owns_preview = None;
        let session_id = session.id();
        let before = self.bus.snapshot();
        let committed_commands = std::mem::take(&mut self.preview_commands);
        let outcome = self.bus.commit_preview(session, &self.registry)?;
        self.record_current_snapshot();
        let after = self.bus.snapshot();
        self.record_journal_commit(super::JournalCommitRecord {
            before: &before,
            after: &after,
            committed_commands,
            hunk_decisions: Vec::new(),
            acoustic_delta: None,
            fallback_tool_name: "daw_preview_commit",
            fallback_params: json!({ "session_id": session_id.get() }),
        });
        let detailed_diff = compute_detailed_project_diff(&before, &after);
        Ok(json!({
            "committed_session_id": session_id,
            "outcome": outcome,
            "detailed_diff": detailed_diff,
        }))
    }

    pub fn preview_discard(&mut self) -> Result<Value, McpError> {
        let Some(session) = self.active_preview.take() else {
            return Err(McpError::PreviewSessionMissing);
        };
        self.audio_to_patch_owns_preview = false;
        self.automix_owns_preview = false;
        self.proposal_owns_preview = None;
        let session_id = session.id();
        self.preview_commands.clear();
        self.bus.discard_preview(session);
        Ok(json!({
            "discarded": true,
            "session_id": session_id,
            "current_revision": self.bus.revision(),
        }))
    }

    pub fn history_undo(&mut self) -> Result<CommitOutcome, McpError> {
        let outcome = self.bus.undo()?;
        self.record_current_snapshot();
        Ok(outcome)
    }

    pub fn history_redo(&mut self) -> Result<CommitOutcome, McpError> {
        let outcome = self.bus.redo()?;
        self.record_current_snapshot();
        Ok(outcome)
    }

    pub fn history_rollback_to_revision(
        &mut self,
        target_revision: ProjectRevision,
        label: NonEmptyString,
    ) -> Result<CommitOutcome, McpError> {
        let outcome = self
            .bus
            .rollback_to_revision(target_revision, Actor::Agent, label)?;
        self.record_current_snapshot();
        Ok(outcome)
    }
}
