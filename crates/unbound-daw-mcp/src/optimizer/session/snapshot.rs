use unbound_daw_core::audio_to_patch::{
    AudioToPatchProgress, AudioToPatchSessionSnapshot, AudioToPatchStage,
};

use crate::optimizer::OptimizationStopReason;
use crate::optimizer::session::state::{AudioToPatchSession, SearchPhase};

impl AudioToPatchSession {
    pub(super) fn finish_search(&mut self, stop_reason: OptimizationStopReason) {
        self.phase = SearchPhase::Finished;
        self.stop_reason = Some(stop_reason_str(stop_reason).to_string());

        let converged = stop_reason == OptimizationStopReason::Converged;
        let has_feasible = !self.candidates.is_empty();
        let should_review = has_feasible && (converged || !self.rollback_on_non_convergence);

        if should_review {
            self.stage = AudioToPatchStage::ReadyForReview;
            self.selected_candidate_index = 0;
            self.diff_overlay = self.build_candidate_diff_overlay(0, None, None).ok();
        } else {
            self.stage = AudioToPatchStage::RolledBack;
            self.diff_overlay = None;
        }
    }

    pub fn snapshot(&self) -> AudioToPatchSessionSnapshot {
        let best_candidate = self.candidates.first().cloned();
        let best_confidence = best_candidate.as_ref().map(|c| c.confidence);
        let progress = AudioToPatchProgress {
            completed_iterations: self.completed_iterations,
            max_iterations: self.max_iterations,
            elapsed_render_secs: self.elapsed_render_secs,
            max_total_render_secs: self.max_total_render_secs,
            current_distance: self.current_distance,
            best_distance: self.best_distance,
            best_confidence,
        };
        AudioToPatchSessionSnapshot {
            session_id: self.session_id,
            track_id: self.track_id,
            base_revision: self.base_revision,
            stage: self.stage,
            preview_mode: self.preview_mode,
            preview_session_id: self.preview_session_id,
            reference: self.reference.clone(),
            progress,
            best_candidate,
            candidates: self.candidates.clone(),
            diff_overlay: self.diff_overlay.clone(),
            stop_reason: self.stop_reason.clone(),
            error_code: self.error_code.clone(),
            error_message: self.error_message.clone(),
            applied_revision: self.applied_revision,
            rolled_back_to_revision: self.rolled_back_to_revision,
        }
    }
}

fn stop_reason_str(reason: OptimizationStopReason) -> &'static str {
    match reason {
        OptimizationStopReason::Converged => "converged",
        OptimizationStopReason::BudgetExhausted => "budget_exhausted",
        OptimizationStopReason::Stagnated => "stagnated",
        OptimizationStopReason::NoFeasibleCandidate => "no_feasible_candidate",
    }
}
