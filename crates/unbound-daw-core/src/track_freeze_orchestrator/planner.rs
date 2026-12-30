use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::freeze::FreezeAssetMeta;
use crate::id::{PatchNodeId, TrackId};
use crate::model::Project;
use crate::patch::PatchGraph;

use super::fingerprint::compute_track_freeze_fingerprint;
use super::ledger::{TrackFreezeLedger, TrackFreezeLedgerEntry};
use super::persistence::{load_project_freeze_ledger, store_project_freeze_ledger};
use super::{
    DEFAULT_FREEZE_TAIL_FRAMES, FreezeDependencyFingerprint, FreezeInvalidationReason,
    FreezeOrchestratorError, FreezeScopeMode, TrackFreezeOrchestratorPort,
    collect_sorted_non_output_nodes, is_instrument_node_kind, validate_sample_rate,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreezeTargetSpec {
    pub track_id: TrackId,
    pub scope: FreezeScopeMode,
    pub sample_rate_hz: u32,
    pub pdc_samples: u32,
    pub control_room_offline_bypass: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrackFreezePlanEntry {
    pub track_id: TrackId,
    pub scope: FreezeScopeMode,
    pub fingerprint: FreezeDependencyFingerprint,
    pub bypassed_node_ids: Vec<PatchNodeId>,
    pub preserved_post_fader_node_ids: Vec<PatchNodeId>,
    pub estimated_tail_frames: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FreezePlanReport {
    pub entries: Vec<TrackFreezePlanEntry>,
    pub skipped_up_to_date: Vec<TrackId>,
    pub control_room_bypass_verified: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnfreezeRestorePlan {
    pub track_id: TrackId,
    pub scope: FreezeScopeMode,
    pub restore_node_ids: Vec<PatchNodeId>,
    pub expected_fingerprint: FreezeDependencyFingerprint,
    pub verified_ledger_checksum: u64,
}

#[must_use]
pub fn partition_nodes_for_scope(
    patch: &PatchGraph,
    scope: FreezeScopeMode,
) -> (Vec<PatchNodeId>, Vec<PatchNodeId>) {
    let ordered = collect_sorted_non_output_nodes(patch.nodes.keys().copied(), patch.output_node);
    match scope {
        FreezeScopeMode::FullTrackPreFader => (ordered, Vec::new()),
        FreezeScopeMode::UpToInsertSlot { last_frozen_slot } => {
            let split_at = usize::from(last_frozen_slot)
                .saturating_add(1)
                .min(ordered.len());
            let frozen = ordered[..split_at].to_vec();
            let preserved = ordered[split_at..].to_vec();
            (frozen, preserved)
        }
        FreezeScopeMode::InstrumentOnly => {
            let mut frozen = Vec::new();
            let mut preserved = Vec::new();
            for node_id in ordered {
                let is_inst = patch
                    .nodes
                    .get(&node_id)
                    .is_some_and(|node| is_instrument_node_kind(node.kind.as_str()));
                if is_inst {
                    frozen.push(node_id);
                } else {
                    preserved.push(node_id);
                }
            }
            (frozen, preserved)
        }
    }
}

#[derive(Debug, Clone)]
pub struct TrackFreezeOrchestrator {
    pub sample_rate_hz: u32,
    pub pdc_by_track: BTreeMap<TrackId, u32>,
    pub control_room_offline_bypass: bool,
}

impl TrackFreezeOrchestrator {
    pub fn new(
        sample_rate_hz: u32,
        control_room_offline_bypass: bool,
    ) -> Result<Self, FreezeOrchestratorError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            pdc_by_track: BTreeMap::new(),
            control_room_offline_bypass,
        })
    }

    pub fn set_track_pdc_samples(&mut self, track_id: TrackId, pdc_samples: u32) {
        self.pdc_by_track.insert(track_id, pdc_samples);
    }

    pub fn commit_freeze_record(
        &self,
        project: &mut Project,
        plan_entry: &TrackFreezePlanEntry,
        asset_sha256_hex: String,
    ) -> Result<TrackFreezeLedger, FreezeOrchestratorError> {
        if !self.control_room_offline_bypass {
            return Err(FreezeOrchestratorError::ControlRoomOfflineBypassRequired);
        }
        if !FreezeAssetMeta::is_valid_sha256_hex(&asset_sha256_hex) {
            return Err(FreezeOrchestratorError::SerializationError(
                "freeze asset sha256_hex must be 64 lowercase hex characters".to_string(),
            ));
        }
        let mut ledger = load_project_freeze_ledger(project);
        let entry = TrackFreezeLedgerEntry::new(
            plan_entry.track_id,
            plan_entry.scope,
            plan_entry.bypassed_node_ids.clone(),
            plan_entry.fingerprint.clone(),
            asset_sha256_hex,
            true,
        );
        ledger.upsert_entry(entry);
        store_project_freeze_ledger(project, &ledger)?;
        Ok(ledger)
    }

    pub fn apply_unfreeze_record(
        &self,
        project: &mut Project,
        track_id: TrackId,
    ) -> Result<UnfreezeRestorePlan, FreezeOrchestratorError> {
        let plan = self.build_unfreeze_restore_plan(project, track_id)?;
        let mut ledger = load_project_freeze_ledger(project);
        let _ = ledger.remove_entry(track_id);
        store_project_freeze_ledger(project, &ledger)?;
        Ok(plan)
    }
}

impl TrackFreezeOrchestratorPort for TrackFreezeOrchestrator {
    fn compute_fingerprint(
        &self,
        project: &Project,
        track_id: TrackId,
        scope: FreezeScopeMode,
    ) -> Result<FreezeDependencyFingerprint, FreezeOrchestratorError> {
        let pdc = self.pdc_by_track.get(&track_id).copied().unwrap_or(0);
        compute_track_freeze_fingerprint(project, track_id, scope, pdc, self.sample_rate_hz)
    }

    fn evaluate_invalidation(
        &self,
        project: &Project,
        track_id: TrackId,
    ) -> FreezeInvalidationReason {
        let Some(track) = project.tracks.get(&track_id) else {
            return FreezeInvalidationReason::AssetMissingOrCorrupt;
        };
        let ledger = load_project_freeze_ledger(project);
        let Some(record) = ledger.get(track_id) else {
            return FreezeInvalidationReason::AssetMissingOrCorrupt;
        };
        if record.verify_integrity().is_err()
            || !FreezeAssetMeta::is_valid_sha256_hex(&record.asset_sha256_hex)
            || !record.control_room_bypass_verified
        {
            return FreezeInvalidationReason::AssetMissingOrCorrupt;
        }
        if let Some(meta) = track.freeze_state.meta()
            && meta.sha256_hex != record.asset_sha256_hex
        {
            return FreezeInvalidationReason::AssetMissingOrCorrupt;
        }
        if record.fingerprint.sample_rate_hz != self.sample_rate_hz {
            return FreezeInvalidationReason::SampleRateMismatch;
        }
        let pdc = self
            .pdc_by_track
            .get(&track_id)
            .copied()
            .unwrap_or(record.fingerprint.pdc_samples);
        let Ok(current) = compute_track_freeze_fingerprint(
            project,
            track_id,
            record.scope,
            pdc,
            self.sample_rate_hz,
        ) else {
            return FreezeInvalidationReason::AssetMissingOrCorrupt;
        };
        if current.clips_fnv1a != record.fingerprint.clips_fnv1a {
            return FreezeInvalidationReason::ClipEdited;
        }
        if current.dsp_chain_fnv1a != record.fingerprint.dsp_chain_fnv1a
            || current.pdc_samples != record.fingerprint.pdc_samples
        {
            return FreezeInvalidationReason::DspParamChanged;
        }
        if current.automation_fnv1a != record.fingerprint.automation_fnv1a {
            return FreezeInvalidationReason::AutomationEdited;
        }
        if current.combined_fnv1a != record.fingerprint.combined_fnv1a {
            return FreezeInvalidationReason::AssetMissingOrCorrupt;
        }
        FreezeInvalidationReason::UpToDate
    }

    fn build_freeze_plan(
        &self,
        project: &Project,
        targets: &[FreezeTargetSpec],
    ) -> Result<FreezePlanReport, FreezeOrchestratorError> {
        if targets.is_empty() {
            return Err(FreezeOrchestratorError::EmptyTargets);
        }
        if !self.control_room_offline_bypass {
            return Err(FreezeOrchestratorError::ControlRoomOfflineBypassRequired);
        }

        let ledger = load_project_freeze_ledger(project);
        let mut entries = Vec::with_capacity(targets.len());
        let mut skipped_up_to_date = Vec::new();

        for target in targets {
            if !target.control_room_offline_bypass {
                return Err(FreezeOrchestratorError::ControlRoomOfflineBypassRequired);
            }
            validate_sample_rate(target.sample_rate_hz)?;
            let track = project
                .tracks
                .get(&target.track_id)
                .ok_or(FreezeOrchestratorError::TrackNotFound(target.track_id))?;
            let fingerprint = compute_track_freeze_fingerprint(
                project,
                target.track_id,
                target.scope,
                target.pdc_samples,
                target.sample_rate_hz,
            )?;

            if let Some(existing) = ledger.get(target.track_id)
                && existing.verify_integrity().is_ok()
                && existing.scope == target.scope
                && existing.fingerprint.combined_fnv1a == fingerprint.combined_fnv1a
                && existing.control_room_bypass_verified
            {
                skipped_up_to_date.push(target.track_id);
                continue;
            }

            let (bypassed_node_ids, preserved_post_fader_node_ids) =
                partition_nodes_for_scope(&track.patch, target.scope);
            let tail_frames = DEFAULT_FREEZE_TAIL_FRAMES
                .saturating_add(u64::from(target.pdc_samples).saturating_mul(2));
            entries.push(TrackFreezePlanEntry {
                track_id: target.track_id,
                scope: target.scope,
                fingerprint,
                bypassed_node_ids,
                preserved_post_fader_node_ids,
                estimated_tail_frames: tail_frames,
            });
        }

        Ok(FreezePlanReport {
            entries,
            skipped_up_to_date,
            control_room_bypass_verified: true,
        })
    }

    fn build_unfreeze_restore_plan(
        &self,
        project: &Project,
        track_id: TrackId,
    ) -> Result<UnfreezeRestorePlan, FreezeOrchestratorError> {
        if !project.tracks.contains_key(&track_id) {
            return Err(FreezeOrchestratorError::TrackNotFound(track_id));
        }
        let ledger = load_project_freeze_ledger(project);
        let record = ledger
            .get(track_id)
            .ok_or(FreezeOrchestratorError::TrackNotFrozenInLedger(track_id))?;
        record.verify_integrity()?;
        Ok(UnfreezeRestorePlan {
            track_id,
            scope: record.scope,
            restore_node_ids: record.bypassed_node_ids.clone(),
            expected_fingerprint: record.fingerprint.clone(),
            verified_ledger_checksum: record.entry_fnv1a,
        })
    }
}
