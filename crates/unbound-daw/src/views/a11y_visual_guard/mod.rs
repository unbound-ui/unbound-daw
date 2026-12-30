pub mod contrast_matrix;
pub mod copy;
pub mod cvd_sim;
pub mod hit_target;
pub mod inspector_view;
pub mod safe_palette;

#[cfg(test)]
mod tests;

use unbound_ui::math::Rect;

pub use contrast_matrix::{
    A11yContrastMatrixEntry, A11yContrastMatrixReport, A11yContrastSlot, A11yTokenOverride,
    adjust_color_for_surfaces, apply_token_override, audit_contrast_matrix,
    compute_a11y_token_override,
};
pub use cvd_sim::{
    CieLab, CvdSimulationMode, delta_e_cie76, delta_e_under_cvd, linear_to_srgb_channel,
    machado_matrix, rgba_to_cielab, simulate_cvd, simulate_cvd_with_severity,
};
pub use hit_target::{
    HitTargetAuditEntry, HitTargetAuditReport, HitTargetCandidate, HitTargetKind,
    MIN_HIT_TARGET_PX, audit_hit_targets, audit_hit_targets_with_min, compute_expanded_hit_rect,
    default_workspace_hit_target_samples,
};
pub use inspector_view::{
    A11yVisualInspectorState, MAX_INSPECTOR_DRAW2D_PRIMITIVES,
    build_a11y_inspector_canvas_commands, build_a11y_visual_inspector_view,
};
pub use safe_palette::{
    CvdModeAuditSummary, CvdPaletteAuditReport, DeltaEPairCheck, GeometryGlyph,
    METER_ADJACENT_MIN_DELTA_E, MeterSegmentRole, NonColorPattern, RedundantVisualCue,
    STATUS_PAIR_MIN_DELTA_E, SafeMeterPalette, SafePalette, SafeStatusPalette, SafeTrackSwatch,
    TRACK_COLLISION_DELTA_E_THRESHOLD, TrackControlRole, audit_safe_palette, build_safe_palette,
};

use crate::views::studio_theme::ssot::DawThemeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum A11yVisualGuardAction {
    SelectTheme(DawThemeId),
    SelectThemeByIndex(usize),
    SelectCvdMode(CvdSimulationMode),
    SelectCvdModeByIndex(usize),
    CycleNextCvdMode,
    ToggleCvdSafePalette,
    ToggleContrastOverride,
    ToggleHitTargetOverlay,
}

#[derive(Debug, Clone, PartialEq)]
pub struct A11yVisualAuditSnapshot {
    pub theme_id: DawThemeId,
    pub token_override: A11yTokenOverride,
    pub contrast_report: A11yContrastMatrixReport,
    pub palette: SafePalette,
    pub cvd_report: CvdPaletteAuditReport,
    pub hit_target_report: HitTargetAuditReport,
}

impl A11yVisualAuditSnapshot {
    #[must_use]
    pub fn all_gates_passed(&self) -> bool {
        self.contrast_report.all_passed()
            && self.cvd_report.all_passed()
            && self.hit_target_report.all_expanded_compliant()
    }
}

#[must_use]
pub fn audit_theme_visual_guard(
    state: &A11yVisualInspectorState,
    hit_candidates: &[HitTargetCandidate],
    viewport_bounds: Option<Rect>,
) -> A11yVisualAuditSnapshot {
    let token_override = compute_a11y_token_override(state.theme_id);
    let contrast_report = audit_contrast_matrix(state.theme_id, state.contrast_override_enabled);
    let palette = build_safe_palette(state.theme_id, state.cvd_safe_enabled);
    let cvd_report = audit_safe_palette(&palette);
    let hit_target_report = audit_hit_targets(hit_candidates, viewport_bounds);

    A11yVisualAuditSnapshot {
        theme_id: state.theme_id,
        token_override,
        contrast_report,
        palette,
        cvd_report,
        hit_target_report,
    }
}

impl A11yVisualInspectorState {
    pub fn apply_action(&mut self, action: A11yVisualGuardAction) -> bool {
        match action {
            A11yVisualGuardAction::SelectTheme(theme) => {
                if self.theme_id == theme {
                    false
                } else {
                    self.theme_id = theme;
                    true
                }
            }
            A11yVisualGuardAction::SelectThemeByIndex(index) => {
                if let Some(theme) = DawThemeId::from_index(index) {
                    self.apply_action(A11yVisualGuardAction::SelectTheme(theme))
                } else {
                    false
                }
            }
            A11yVisualGuardAction::SelectCvdMode(mode) => {
                if self.cvd_mode == mode {
                    false
                } else {
                    self.cvd_mode = mode;
                    true
                }
            }
            A11yVisualGuardAction::SelectCvdModeByIndex(index) => {
                if let Some(mode) = CvdSimulationMode::from_index(index) {
                    self.apply_action(A11yVisualGuardAction::SelectCvdMode(mode))
                } else {
                    false
                }
            }
            A11yVisualGuardAction::CycleNextCvdMode => {
                self.cvd_mode = self.cvd_mode.next();
                true
            }
            A11yVisualGuardAction::ToggleCvdSafePalette => {
                self.cvd_safe_enabled = !self.cvd_safe_enabled;
                true
            }
            A11yVisualGuardAction::ToggleContrastOverride => {
                self.contrast_override_enabled = !self.contrast_override_enabled;
                true
            }
            A11yVisualGuardAction::ToggleHitTargetOverlay => {
                self.show_hit_target_overlay = !self.show_hit_target_overlay;
                true
            }
        }
    }
}
