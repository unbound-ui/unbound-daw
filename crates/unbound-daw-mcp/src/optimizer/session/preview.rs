use unbound_daw_core::acoustic::GateVerdictStatus;
use unbound_daw_core::audio_to_patch::{AudioToPatchCandidateView, AudioToPatchParamDelta};
use unbound_daw_core::bus::Command;
use unbound_daw_core::diff::{DiffOverlaySnapshot, build_diff_overlay_snapshot};
use unbound_daw_core::id::PreviewSessionId;
use unbound_daw_core::patch::{ParamKey, ParamValue};

use crate::error::McpError;
use crate::optimizer::EvalResult;
use crate::optimizer::session::state::{AudioToPatchSession, MAX_SESSION_CANDIDATES};

pub fn compute_candidate_confidence(distance: f64, gate_status: GateVerdictStatus) -> f64 {
    let gate_factor = match gate_status {
        GateVerdictStatus::Pass => 1.0,
        GateVerdictStatus::Warning => 0.85,
        GateVerdictStatus::Fail => 0.0,
    };
    if !distance.is_finite() || distance < 0.0 || gate_factor == 0.0 {
        return 0.0;
    }
    ((1.0 / (1.0 + distance)) * gate_factor).clamp(0.0, 1.0)
}

impl AudioToPatchSession {
    pub fn candidate_commands(&self, candidate_index: usize) -> Result<Vec<Command>, McpError> {
        let candidate = self.candidates.get(candidate_index).ok_or_else(|| {
            McpError::invalid_field(
                "candidate_index",
                format!(
                    "candidate_index {candidate_index} out of range (available: {})",
                    self.candidates.len()
                ),
            )
        })?;
        let mut commands = Vec::with_capacity(candidate.param_changes.len());
        for change in &candidate.param_changes {
            let key = ParamKey::new(change.param_key.clone())?;
            commands.push(Command::SetPatchNodeParam {
                track_id: self.track_id,
                node_id: change.node_id,
                key,
                value: change.after.clone(),
            });
        }
        Ok(commands)
    }

    pub fn build_candidate_diff_overlay(
        &self,
        candidate_index: usize,
        preview_session_id: Option<PreviewSessionId>,
        preview_slot: Option<unbound_daw_core::preview::PreviewSlot>,
    ) -> Result<DiffOverlaySnapshot, McpError> {
        let candidate = self.candidates.get(candidate_index).ok_or_else(|| {
            McpError::invalid_field(
                "candidate_index",
                format!(
                    "candidate_index {candidate_index} out of range (available: {})",
                    self.candidates.len()
                ),
            )
        })?;
        let mut projected = (*self.base_project).clone();
        if let Some(track) = projected.tracks.get_mut(&self.track_id) {
            for change in &candidate.param_changes {
                if let Some(node) = track.patch.nodes.get_mut(&change.node_id) {
                    let key = ParamKey::new(change.param_key.clone())?;
                    node.params.insert(key, change.after.clone());
                }
            }
        }
        Ok(build_diff_overlay_snapshot(
            &self.base_project,
            &projected,
            preview_session_id,
            preview_slot,
        ))
    }

    pub(super) fn record_feasible_candidate(
        &mut self,
        iteration: usize,
        values: &[ParamValue],
        eval: &EvalResult,
    ) {
        let baseline_distance = self.baseline_distance.unwrap_or(eval.distance);
        let improvement_ratio =
            ((baseline_distance - eval.distance) / baseline_distance.max(1e-9)).clamp(-1.0, 1.0);
        let confidence = compute_candidate_confidence(eval.distance, eval.verdict.status);
        let mut param_changes = Vec::new();
        for (param, after) in self.space.iter().zip(values.iter()) {
            if after != &param.initial {
                param_changes.push(AudioToPatchParamDelta {
                    node_id: param.node_id,
                    param_key: param.key.as_str().to_string(),
                    before: param.initial.clone(),
                    after: after.clone(),
                });
            }
        }

        let candidate = AudioToPatchCandidateView {
            candidate_index: 0,
            iteration,
            distance: eval.distance,
            baseline_distance,
            improvement_ratio,
            confidence,
            gate_status: eval.verdict.status,
            feasible: eval.feasible,
            param_changes,
            reference_band_levels: Vec::new(),
            candidate_band_levels: Vec::new(),
            pitch_match_pct: None,
            brightness_match_pct: None,
            loudness_match_pct: None,
            report: eval.report,
            verdict: eval.verdict.clone(),
        };

        if let Some(existing) = self
            .candidates
            .iter_mut()
            .find(|c| c.param_changes == candidate.param_changes)
        {
            if candidate.distance < existing.distance
                || (candidate.distance == existing.distance
                    && candidate.iteration < existing.iteration)
            {
                *existing = candidate;
            }
        } else {
            self.candidates.push(candidate);
        }

        self.candidates.sort_by(|a, b| {
            b.feasible
                .cmp(&a.feasible)
                .then_with(|| a.distance.total_cmp(&b.distance))
                .then_with(|| a.iteration.cmp(&b.iteration))
        });
        self.candidates.truncate(MAX_SESSION_CANDIDATES);
        for (idx, item) in self.candidates.iter_mut().enumerate() {
            item.candidate_index = idx;
        }
    }
}
