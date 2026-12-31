use unbound_ui::math::Rect;

use crate::views::score_export_dialog_ui::copy::{
    COPY_DEFAULT_PREFLIGHT_OVERFLOW, COPY_DEFAULT_PREFLIGHT_PAGE, COPY_DEFAULT_PREFLIGHT_PARTS,
    COPY_PREFLIGHT_ERROR, COPY_PREFLIGHT_PASSED, COPY_PREFLIGHT_WARNING, FORMAT_LABELS,
    PAPER_LABELS,
};

pub const MAX_EXPORT_DIALOG_DRAW2D_PRIMITIVES: usize = 950;
pub const MAX_COMBINED_SCORE_EXPORT_PRIMITIVES: usize = 2400;
pub const REF_SCORE_PREVIEW_BUDGET_PRIMITIVES: usize = 1150;
pub const FORMAT_OPTION_COUNT: usize = FORMAT_LABELS.len();
pub const PAPER_OPTION_COUNT: usize = PAPER_LABELS.len();
pub const MAX_VISIBLE_PREFLIGHT_ROWS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportPreflightSeverity {
    Passed,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExportPreflightItem {
    pub code: String,
    pub severity: ExportPreflightSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreExportDialogState {
    pub selected_format_index: usize,
    pub selected_paper_index: usize,
    pub landscape: bool,
    pub include_full_score: bool,
    pub batch_export_parts: bool,
    pub export_progress_ratio: f32,
    pub preflight_items: Vec<ExportPreflightItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreExportDialogBudgetReport {
    pub primitives_emitted: usize,
    pub within_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreflightSummaryCounts {
    pub passed: usize,
    pub warning: usize,
    pub error: usize,
}

impl PreflightSummaryCounts {
    #[must_use]
    pub const fn overall_severity(self) -> ExportPreflightSeverity {
        if self.error > 0 {
            ExportPreflightSeverity::Error
        } else if self.warning > 0 {
            ExportPreflightSeverity::Warning
        } else {
            ExportPreflightSeverity::Passed
        }
    }

    #[must_use]
    pub const fn overall_label(self) -> &'static str {
        match self.overall_severity() {
            ExportPreflightSeverity::Passed => COPY_PREFLIGHT_PASSED,
            ExportPreflightSeverity::Warning => COPY_PREFLIGHT_WARNING,
            ExportPreflightSeverity::Error => COPY_PREFLIGHT_ERROR,
        }
    }

    #[must_use]
    pub const fn can_export(self) -> bool {
        self.error == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScoreExportDialogAction {
    SelectFormat(usize),
    SelectPaper(usize),
    SetLandscape(bool),
    ToggleLandscape,
    ToggleIncludeFullScore,
    ToggleBatchExportParts,
    SetProgress(f32),
    CancelExport,
    StartExport,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScoreExportDialogLayout {
    pub root: Rect,
    pub header: Rect,
    pub config_panel: Rect,
    pub preflight_panel: Rect,
    pub footer: Rect,
    pub format_rects: [Rect; FORMAT_OPTION_COUNT],
    pub paper_rects: [Rect; PAPER_OPTION_COUNT],
    pub portrait_rect: Rect,
    pub landscape_rect: Rect,
    pub full_score_toggle_rect: Rect,
    pub batch_parts_toggle_rect: Rect,
    pub progress_track_rect: Rect,
    pub cancel_button_rect: Rect,
    pub export_button_rect: Rect,
}

impl ScoreExportDialogLayout {
    #[must_use]
    pub fn compute(root: Rect) -> Self {
        let pad = 16.0;
        let gap = 12.0;
        let header_h = 58.0;
        let footer_h = 74.0;
        let inner_w = (root.size.x - pad * 2.0).max(320.0);
        let body_y = root.origin.y + pad + header_h + gap;
        let body_h = (root.size.y - pad * 2.0 - header_h - footer_h - gap * 2.0).max(180.0);

        let left_w = ((inner_w - gap) * 0.54).max(220.0);
        let right_w = (inner_w - gap - left_w).max(180.0);

        let header = Rect::new(root.origin.x + pad, root.origin.y + pad, inner_w, header_h);
        let config_panel = Rect::new(root.origin.x + pad, body_y, left_w, body_h);
        let preflight_panel = Rect::new(config_panel.origin.x + left_w + gap, body_y, right_w, body_h);
        let footer = Rect::new(root.origin.x + pad, body_y + body_h + gap, inner_w, footer_h);

        let cfg_x = config_panel.origin.x + 14.0;
        let cfg_w = (config_panel.size.x - 28.0).max(180.0);

        let fmt_gap = 8.0;
        let fmt_w = ((cfg_w - fmt_gap * (FORMAT_OPTION_COUNT.saturating_sub(1) as f32))
            / (FORMAT_OPTION_COUNT as f32))
            .max(54.0);
        let fmt_y = config_panel.origin.y + 38.0;
        let format_rects = [
            Rect::new(cfg_x, fmt_y, fmt_w, 30.0),
            Rect::new(cfg_x + (fmt_w + fmt_gap), fmt_y, fmt_w, 30.0),
            Rect::new(cfg_x + (fmt_w + fmt_gap) * 2.0, fmt_y, fmt_w, 30.0),
        ];

        let paper_cols = 3usize;
        let paper_gap = 8.0;
        let paper_w = ((cfg_w - paper_gap * ((paper_cols - 1) as f32)) / (paper_cols as f32)).max(54.0);
        let paper_y = fmt_y + 58.0;
        let paper_rects = [
            Rect::new(cfg_x, paper_y, paper_w, 28.0),
            Rect::new(cfg_x + (paper_w + paper_gap), paper_y, paper_w, 28.0),
            Rect::new(cfg_x + (paper_w + paper_gap) * 2.0, paper_y, paper_w, 28.0),
            Rect::new(cfg_x, paper_y + 34.0, paper_w, 28.0),
            Rect::new(cfg_x + (paper_w + paper_gap), paper_y + 34.0, paper_w, 28.0),
        ];

        let orient_y = paper_y + 90.0;
        let half_w = ((cfg_w - 8.0) * 0.5).max(72.0);
        let portrait_rect = Rect::new(cfg_x, orient_y, half_w, 28.0);
        let landscape_rect = Rect::new(cfg_x + half_w + 8.0, orient_y, half_w, 28.0);

        let scope_y = orient_y + 56.0;
        let full_score_toggle_rect = Rect::new(cfg_x, scope_y, half_w, 30.0);
        let batch_parts_toggle_rect = Rect::new(cfg_x + half_w + 8.0, scope_y, half_w, 30.0);

        let btn_w = 112.0;
        let export_button_rect = Rect::new(
            footer.origin.x + footer.size.x - 14.0 - btn_w,
            footer.origin.y + 22.0,
            btn_w,
            32.0,
        );
        let cancel_button_rect = Rect::new(
            export_button_rect.origin.x - 10.0 - btn_w,
            footer.origin.y + 22.0,
            btn_w,
            32.0,
        );
        let progress_track_w = (cancel_button_rect.origin.x - footer.origin.x - 32.0).max(120.0);
        let progress_track_rect = Rect::new(footer.origin.x + 14.0, footer.origin.y + 36.0, progress_track_w, 10.0);

        Self {
            root,
            header,
            config_panel,
            preflight_panel,
            footer,
            format_rects,
            paper_rects,
            portrait_rect,
            landscape_rect,
            full_score_toggle_rect,
            batch_parts_toggle_rect,
            progress_track_rect,
            cancel_button_rect,
            export_button_rect,
        }
    }
}

impl Default for ScoreExportDialogState {
    fn default() -> Self {
        Self::new_default()
    }
}

impl ScoreExportDialogState {
    #[must_use]
    pub fn new_default() -> Self {
        Self {
            selected_format_index: 1,
            selected_paper_index: 0,
            landscape: false,
            include_full_score: true,
            batch_export_parts: false,
            export_progress_ratio: 0.0,
            preflight_items: vec![
                ExportPreflightItem {
                    code: String::from("PRE-001"),
                    severity: ExportPreflightSeverity::Passed,
                    message_zh: String::from(COPY_DEFAULT_PREFLIGHT_PAGE),
                },
                ExportPreflightItem {
                    code: String::from("PRE-002"),
                    severity: ExportPreflightSeverity::Passed,
                    message_zh: String::from(COPY_DEFAULT_PREFLIGHT_PARTS),
                },
                ExportPreflightItem {
                    code: String::from("PRE-003"),
                    severity: ExportPreflightSeverity::Warning,
                    message_zh: String::from(COPY_DEFAULT_PREFLIGHT_OVERFLOW),
                },
            ],
        }
    }

    #[must_use]
    pub fn clamped_progress(&self) -> f32 {
        clamp_progress_ratio(self.export_progress_ratio)
    }

    pub fn set_progress_ratio(&mut self, ratio: f32) {
        self.export_progress_ratio = clamp_progress_ratio(ratio);
    }

    pub fn select_format(&mut self, index: usize) {
        self.selected_format_index = index.min(FORMAT_OPTION_COUNT.saturating_sub(1));
    }

    pub fn select_paper(&mut self, index: usize) {
        self.selected_paper_index = index.min(PAPER_OPTION_COUNT.saturating_sub(1));
    }

    #[must_use]
    pub fn preflight_summary(&self) -> PreflightSummaryCounts {
        let mut passed = 0usize;
        let mut warning = 0usize;
        let mut error = 0usize;
        for item in &self.preflight_items {
            match item.severity {
                ExportPreflightSeverity::Passed => passed += 1,
                ExportPreflightSeverity::Warning => warning += 1,
                ExportPreflightSeverity::Error => error += 1,
            }
        }
        PreflightSummaryCounts {
            passed,
            warning,
            error,
        }
    }

    #[must_use]
    pub fn can_start_export(&self) -> bool {
        (self.include_full_score || self.batch_export_parts) && self.preflight_summary().can_export()
    }
}

#[must_use]
pub fn clamp_progress_ratio(ratio: f32) -> f32 {
    if ratio.is_finite() {
        ratio.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub fn apply_score_export_dialog_action(
    state: &mut ScoreExportDialogState,
    action: &ScoreExportDialogAction,
) {
    match *action {
        ScoreExportDialogAction::SelectFormat(index) => state.select_format(index),
        ScoreExportDialogAction::SelectPaper(index) => state.select_paper(index),
        ScoreExportDialogAction::SetLandscape(value) => state.landscape = value,
        ScoreExportDialogAction::ToggleLandscape => state.landscape = !state.landscape,
        ScoreExportDialogAction::ToggleIncludeFullScore => {
            state.include_full_score = !state.include_full_score;
        }
        ScoreExportDialogAction::ToggleBatchExportParts => {
            state.batch_export_parts = !state.batch_export_parts;
        }
        ScoreExportDialogAction::SetProgress(ratio) => state.set_progress_ratio(ratio),
        ScoreExportDialogAction::CancelExport => state.set_progress_ratio(0.0),
        ScoreExportDialogAction::StartExport => {
            if state.can_start_export() {
                state.set_progress_ratio(0.05);
            }
        }
    }
}
