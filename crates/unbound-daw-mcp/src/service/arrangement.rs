use std::collections::BTreeMap;

use serde_json::{Value, json};
use unbound_daw_core::arrangement::{
    ArrangementProposalDiff, MasteringProposalDiff, ProposalAbPreviewMetrics, ProposalId,
    ProposalKind, ProposalStatus, ReferenceAcousticProfile,
};
use unbound_daw_core::bus::{BusError, Command};
use unbound_daw_core::diff::compute_detailed_project_diff;
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::TickRange;

use crate::error::McpError;
use crate::service::McpSessionHost;

#[derive(Debug, Clone)]
pub struct StoredProposal {
    pub id: ProposalId,
    pub kind: ProposalKind,
    pub status: ProposalStatus,
    pub base_revision: ProjectRevision,
    pub reference_hash: String,
    pub tick_range: TickRange,
    pub commands: Vec<Command>,
    pub arrangement_diff: Option<ArrangementProposalDiff>,
    pub mastering_diff: Option<MasteringProposalDiff>,
    pub preview_metrics: Option<ProposalAbPreviewMetrics>,
    pub spectral_similarity_before: Option<f64>,
    pub spectral_similarity_after: Option<f64>,
    pub committed_revision: Option<ProjectRevision>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ArrangementStore {
    pub reference_profiles: BTreeMap<String, ReferenceAcousticProfile>,
    pub proposals: BTreeMap<ProposalId, StoredProposal>,
    pub next_proposal_id: u64,
}

impl ArrangementStore {
    pub fn new() -> Self {
        Self {
            reference_profiles: BTreeMap::new(),
            proposals: BTreeMap::new(),
            next_proposal_id: 1,
        }
    }
}

impl McpSessionHost {
    pub fn store_reference_profile(&mut self, profile: ReferenceAcousticProfile) {
        self.arrangement_store
            .reference_profiles
            .insert(profile.source_hash.clone(), profile);
    }

    pub fn get_reference_profile(&self, hash: &str) -> Option<&ReferenceAcousticProfile> {
        self.arrangement_store.reference_profiles.get(hash)
    }

    pub fn allocate_proposal_id(&mut self) -> Result<ProposalId, McpError> {
        let raw = self.arrangement_store.next_proposal_id;
        self.arrangement_store.next_proposal_id = raw.saturating_add(1);
        ProposalId::new(raw).map_err(|err| McpError::Internal(err.to_string()))
    }

    pub fn store_proposal(&mut self, proposal: StoredProposal) {
        self.arrangement_store
            .proposals
            .insert(proposal.id, proposal);
    }

    pub fn pending_async_proposals_handle(
        &self,
    ) -> std::sync::Arc<std::sync::Mutex<Vec<StoredProposal>>> {
        std::sync::Arc::clone(&self.pending_async_proposals)
    }

    pub fn drain_pending_async_proposals(&mut self) {
        let mut guard = self
            .pending_async_proposals
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        for proposal in guard.drain(..) {
            self.arrangement_store
                .proposals
                .insert(proposal.id, proposal);
        }
    }

    pub fn audio_assets(&self) -> &unbound_daw_dsp::audio_clip::AudioAssetStore {
        &self.audio_assets
    }

    pub fn audio_assets_mut(&mut self) -> &mut unbound_daw_dsp::audio_clip::AudioAssetStore {
        &mut self.audio_assets
    }

    pub fn set_audio_assets(&mut self, assets: unbound_daw_dsp::audio_clip::AudioAssetStore) {
        self.audio_assets = assets;
    }

    pub fn get_proposal(&self, proposal_id: ProposalId) -> Result<&StoredProposal, McpError> {
        self.arrangement_store
            .proposals
            .get(&proposal_id)
            .ok_or_else(|| {
                McpError::EntityNotFound(format!("proposal {} not found", proposal_id.get()))
            })
    }

    pub fn get_proposal_mut(
        &mut self,
        proposal_id: ProposalId,
    ) -> Result<&mut StoredProposal, McpError> {
        self.arrangement_store
            .proposals
            .get_mut(&proposal_id)
            .ok_or_else(|| {
                McpError::EntityNotFound(format!("proposal {} not found", proposal_id.get()))
            })
    }

    pub fn discard_owned_proposal_preview(&mut self, proposal_id: ProposalId) {
        if self.proposal_owns_preview == Some(proposal_id) {
            if let Some(preview) = self.active_preview.take() {
                self.bus.discard_preview(preview);
            }
            self.preview_commands.clear();
            self.proposal_owns_preview = None;
        }
    }

    pub fn mount_proposal_preview(
        &mut self,
        proposal_id: ProposalId,
        label: NonEmptyString,
        commands: Vec<Command>,
    ) -> Result<bool, McpError> {
        if let Some(a2p) = &self.active_audio_to_patch
            && a2p.is_active()
        {
            return Err(McpError::PreviewSessionConflict(format!(
                "audio-to-patch session {} is already active; apply or rollback it first",
                a2p.session_id().get()
            )));
        }
        self.ensure_no_active_automix()?;
        if let Some(existing) = &self.active_preview
            && self.proposal_owns_preview != Some(proposal_id)
        {
            return Err(McpError::PreviewSessionConflict(format!(
                "preview session {} is already active; commit or discard it first",
                existing.id().get()
            )));
        }
        self.discard_owned_proposal_preview(proposal_id);
        if commands.is_empty() {
            return Ok(false);
        }
        let base = self.bus.snapshot();
        let tracked = commands.clone();
        let tx = Self::build_transaction(&base, label, commands)?;
        let session = self.bus.begin_preview(tx, &self.registry)?;
        self.active_preview = Some(session);
        self.preview_commands = tracked;
        self.audio_to_patch_owns_preview = false;
        self.automix_owns_preview = false;
        self.proposal_owns_preview = Some(proposal_id);
        Ok(true)
    }

    pub fn commit_proposal(
        &mut self,
        proposal_id: ProposalId,
        expected_revision: ProjectRevision,
        label: Option<NonEmptyString>,
    ) -> Result<Value, McpError> {
        let (kind, status, base_revision, commands, gate_passed) = {
            let proposal = self.get_proposal(proposal_id)?;
            let gate_passed = proposal
                .preview_metrics
                .as_ref()
                .is_some_and(|m| m.gate_passed);
            (
                proposal.kind,
                proposal.status,
                proposal.base_revision,
                proposal.commands.clone(),
                gate_passed,
            )
        };

        match status {
            ProposalStatus::Draft => {
                return Err(McpError::TelemetryInvalid(format!(
                    "proposal {} must complete preview_ab before commit",
                    proposal_id.get()
                )));
            }
            ProposalStatus::Committed | ProposalStatus::RolledBack => {
                return Err(McpError::PreviewSessionConflict(format!(
                    "proposal {} cannot be committed in status {status:?}",
                    proposal_id.get()
                )));
            }
            ProposalStatus::Previewed => {}
        }

        if !gate_passed {
            return Err(McpError::TelemetryInvalid(format!(
                "proposal {} failed acoustic gate and cannot be committed",
                proposal_id.get()
            )));
        }

        let current_rev = self.bus.revision();
        if expected_revision != current_rev {
            return Err(McpError::Bus(BusError::RevisionConflict(
                self.bus
                    .build_revision_conflict(expected_revision, &commands),
            )));
        }
        if base_revision != current_rev {
            return Err(McpError::Bus(BusError::RevisionConflict(
                self.bus.build_revision_conflict(base_revision, &commands),
            )));
        }

        self.discard_owned_proposal_preview(proposal_id);

        if commands.is_empty() {
            let proposal = self.get_proposal_mut(proposal_id)?;
            proposal.status = ProposalStatus::Committed;
            proposal.committed_revision = Some(current_rev);
            return Ok(json!({
                "proposal_id": proposal_id,
                "kind": kind,
                "status": ProposalStatus::Committed,
                "revision": current_rev,
                "outcome": null,
                "detailed_diff": null,
            }));
        }

        let commit_label = match label {
            Some(l) => l,
            None => NonEmptyString::new(format!("Commit proposal {}", proposal_id.get()))
                .map_err(|err| McpError::Internal(err.to_string()))?,
        };
        let before = self.bus.snapshot();
        let tx = Self::build_transaction(&before, commit_label, commands)?;
        let outcome = self
            .bus
            .dispatch_checked(tx, Some(expected_revision), &self.registry)?;
        self.record_current_snapshot();
        let detailed_diff = compute_detailed_project_diff(&before, &self.bus.snapshot());

        let proposal = self.get_proposal_mut(proposal_id)?;
        proposal.status = ProposalStatus::Committed;
        proposal.committed_revision = Some(outcome.revision);

        Ok(json!({
            "proposal_id": proposal_id,
            "kind": kind,
            "status": ProposalStatus::Committed,
            "revision": outcome.revision,
            "outcome": outcome,
            "detailed_diff": detailed_diff,
        }))
    }

    pub fn rollback_proposal(
        &mut self,
        proposal_id: ProposalId,
        expected_revision: Option<ProjectRevision>,
        label: Option<NonEmptyString>,
    ) -> Result<Value, McpError> {
        let (kind, status, base_revision, committed_revision) = {
            let proposal = self.get_proposal(proposal_id)?;
            (
                proposal.kind,
                proposal.status,
                proposal.base_revision,
                proposal.committed_revision,
            )
        };

        match status {
            ProposalStatus::Draft | ProposalStatus::Previewed => {
                self.discard_owned_proposal_preview(proposal_id);
                let proposal = self.get_proposal_mut(proposal_id)?;
                proposal.status = ProposalStatus::RolledBack;
                Ok(json!({
                    "proposal_id": proposal_id,
                    "kind": kind,
                    "status": ProposalStatus::RolledBack,
                    "rolled_back_from": "preview",
                    "current_revision": self.bus.revision(),
                    "rollback_outcome": null,
                }))
            }
            ProposalStatus::Committed => {
                let current_rev = self.bus.revision();
                if let Some(exp) = expected_revision
                    && exp != current_rev
                {
                    return Err(McpError::Bus(BusError::RevisionConflict(
                        self.bus.build_revision_conflict(exp, &[]),
                    )));
                }
                if let Some(comm_rev) = committed_revision
                    && current_rev != comm_rev
                    && expected_revision != Some(current_rev)
                {
                    return Err(McpError::Bus(BusError::RevisionConflict(
                        self.bus.build_revision_conflict(comm_rev, &[]),
                    )));
                }

                if current_rev == base_revision {
                    let proposal = self.get_proposal_mut(proposal_id)?;
                    proposal.status = ProposalStatus::RolledBack;
                    return Ok(json!({
                        "proposal_id": proposal_id,
                        "kind": kind,
                        "status": ProposalStatus::RolledBack,
                        "rolled_back_from": "committed",
                        "current_revision": current_rev,
                        "rollback_outcome": null,
                    }));
                }

                let rollback_label = match label {
                    Some(l) => l,
                    None => NonEmptyString::new(format!(
                        "Rollback proposal {} to rev {}",
                        proposal_id.get(),
                        base_revision.get()
                    ))
                    .map_err(|err| McpError::Internal(err.to_string()))?,
                };
                let outcome = self.history_rollback_to_revision(base_revision, rollback_label)?;
                let proposal = self.get_proposal_mut(proposal_id)?;
                proposal.status = ProposalStatus::RolledBack;
                Ok(json!({
                    "proposal_id": proposal_id,
                    "kind": kind,
                    "status": ProposalStatus::RolledBack,
                    "rolled_back_from": "committed",
                    "current_revision": outcome.revision,
                    "rollback_outcome": outcome,
                }))
            }
            ProposalStatus::RolledBack => Err(McpError::PreviewSessionConflict(format!(
                "proposal {} is already rolled back",
                proposal_id.get()
            ))),
        }
    }
}
