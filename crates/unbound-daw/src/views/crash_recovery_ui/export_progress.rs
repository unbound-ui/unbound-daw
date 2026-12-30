use std::collections::BTreeSet;

use unbound_app::Edges;
use unbound_app::prelude::{ButtonDesc, ButtonVariant, Dim, RawNodeDesc, Role, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::crash_recovery_ui::copy::{
    COPY_ACC_EXPORT_CANVAS, COPY_EXPORT_ACTION_RESUME, COPY_EXPORT_ACTION_SAFE_CANCEL,
    COPY_EXPORT_MONITOR_TITLE, COPY_EXPORT_PREFLIGHT_INSUFFICIENT, COPY_EXPORT_PREFLIGHT_PASSED,
    COPY_EXPORT_PREFLIGHT_PENDING, COPY_REPORT_LOUDNESS_PASS, COPY_REPORT_LOUDNESS_WARN,
    COPY_STAGE_BLOCKED_DISK, COPY_STAGE_CANCELLED, COPY_STAGE_CANCELLING, COPY_STAGE_COMPLETED,
    COPY_STAGE_FAILED, COPY_STAGE_FINALIZING, COPY_STAGE_IDLE, COPY_STAGE_LOUDNESS_SCAN,
    COPY_STAGE_PREFLIGHT, COPY_STAGE_STREAM_RENDERING, COPY_STEM_STATUS_CANCELLED,
    COPY_STEM_STATUS_COMPLETED, COPY_STEM_STATUS_PENDING, COPY_STEM_STATUS_RENDERING,
    COPY_STEM_STATUS_SKIPPED_CHECKPOINT, format_completion_report_zh,
    format_disk_preflight_deficit_zh, format_disk_preflight_passed_zh, format_export_eta_zh,
};
use crate::views::crash_recovery_ui::state::{
    CrashRecoveryPalette, CrashRecoveryUiAction, KEY_EXPORT_BTN_CANCEL, KEY_EXPORT_BTN_RESUME,
    KEY_EXPORT_MONITOR_CANVAS, KEY_EXPORT_MONITOR_PANEL,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiskPreflightStatus {
    Pending,
    Passed {
        required_bytes: u64,
        available_bytes: u64,
    },
    InsufficientSpace {
        required_bytes: u64,
        available_bytes: u64,
        deficit_bytes: u64,
    },
}

impl DiskPreflightStatus {
    #[must_use]
    pub const fn headline(self) -> &'static str {
        match self {
            Self::Pending => COPY_EXPORT_PREFLIGHT_PENDING,
            Self::Passed { .. } => COPY_EXPORT_PREFLIGHT_PASSED,
            Self::InsufficientSpace { .. } => COPY_EXPORT_PREFLIGHT_INSUFFICIENT,
        }
    }

    #[must_use]
    pub fn detail_line(self) -> String {
        match self {
            Self::Pending => COPY_EXPORT_PREFLIGHT_PENDING.to_string(),
            Self::Passed {
                required_bytes,
                available_bytes,
            } => format_disk_preflight_passed_zh(required_bytes, available_bytes),
            Self::InsufficientSpace {
                required_bytes,
                available_bytes,
                deficit_bytes,
            } => format_disk_preflight_deficit_zh(required_bytes, available_bytes, deficit_bytes),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportStage {
    Idle,
    Preflight,
    LoudnessScan,
    StreamRendering,
    Finalizing,
    Cancelling,
    Cancelled,
    BlockedInsufficientDisk,
    Completed,
    Failed,
}

impl ExportStage {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Idle => COPY_STAGE_IDLE,
            Self::Preflight => COPY_STAGE_PREFLIGHT,
            Self::LoudnessScan => COPY_STAGE_LOUDNESS_SCAN,
            Self::StreamRendering => COPY_STAGE_STREAM_RENDERING,
            Self::Finalizing => COPY_STAGE_FINALIZING,
            Self::Cancelling => COPY_STAGE_CANCELLING,
            Self::Cancelled => COPY_STAGE_CANCELLED,
            Self::BlockedInsufficientDisk => COPY_STAGE_BLOCKED_DISK,
            Self::Completed => COPY_STAGE_COMPLETED,
            Self::Failed => COPY_STAGE_FAILED,
        }
    }

    #[must_use]
    pub const fn is_cancellable(self) -> bool {
        matches!(
            self,
            Self::Preflight | Self::LoudnessScan | Self::StreamRendering | Self::Finalizing
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemExportStatus {
    Pending,
    Rendering,
    Completed,
    Cancelled,
    SkippedFromCheckpoint,
}

impl StemExportStatus {
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Pending => COPY_STEM_STATUS_PENDING,
            Self::Rendering => COPY_STEM_STATUS_RENDERING,
            Self::Completed => COPY_STEM_STATUS_COMPLETED,
            Self::Cancelled => COPY_STEM_STATUS_CANCELLED,
            Self::SkippedFromCheckpoint => COPY_STEM_STATUS_SKIPPED_CHECKPOINT,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemExportProgressItem {
    pub stem_name: String,
    pub status: StemExportStatus,
    pub completed_frames: u64,
    pub total_frames: u64,
    pub in_checkpoint: bool,
}

impl StemExportProgressItem {
    #[must_use]
    pub fn progress_ratio(&self) -> f32 {
        if self.total_frames == 0 {
            return match self.status {
                StemExportStatus::Completed | StemExportStatus::SkippedFromCheckpoint => 1.0,
                _ => 0.0,
            };
        }
        (self.completed_frames as f64 / self.total_frames as f64).clamp(0.0, 1.0) as f32
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportCompletionReport {
    pub completed_stem_count: usize,
    pub remaining_stem_count: usize,
    pub total_written_bytes: u64,
    pub total_elapsed_secs: f32,
    pub loudness_gate_passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StreamingExportMonitorState {
    pub preflight: DiskPreflightStatus,
    pub stage: ExportStage,
    pub stems: Vec<StemExportProgressItem>,
    pub active_stem_index: usize,
    pub completed_frames: u64,
    pub total_frames: u64,
    pub elapsed_secs: f32,
    pub estimated_remaining_secs: Option<f32>,
    pub written_bytes: u64,
    pub cancel_requested: bool,
    pub can_safe_cancel: bool,
    pub can_resume_from_checkpoint: bool,
    pub checkpoint_completed_stems: BTreeSet<String>,
    pub completion_report: Option<ExportCompletionReport>,
    pub error_message: Option<String>,
}

impl Default for StreamingExportMonitorState {
    fn default() -> Self {
        Self::new()
    }
}

impl StreamingExportMonitorState {
    #[must_use]
    pub fn new() -> Self {
        Self {
            preflight: DiskPreflightStatus::Pending,
            stage: ExportStage::Idle,
            stems: Vec::new(),
            active_stem_index: 0,
            completed_frames: 0,
            total_frames: 0,
            elapsed_secs: 0.0,
            estimated_remaining_secs: None,
            written_bytes: 0,
            cancel_requested: false,
            can_safe_cancel: false,
            can_resume_from_checkpoint: false,
            checkpoint_completed_stems: BTreeSet::new(),
            completion_report: None,
            error_message: None,
        }
    }

    pub fn apply_preflight_result(&mut self, status: DiskPreflightStatus) {
        self.preflight = status;
        match status {
            DiskPreflightStatus::Pending => {
                self.stage = ExportStage::Preflight;
                self.can_safe_cancel = true;
                self.can_resume_from_checkpoint = false;
            }
            DiskPreflightStatus::Passed { .. } => {
                self.error_message = None;
                if self.stage == ExportStage::Idle
                    || self.stage == ExportStage::Preflight
                    || self.stage == ExportStage::BlockedInsufficientDisk
                {
                    self.stage = ExportStage::LoudnessScan;
                }
                self.can_safe_cancel = self.stage.is_cancellable();
            }
            DiskPreflightStatus::InsufficientSpace { .. } => {
                self.stage = ExportStage::BlockedInsufficientDisk;
                self.cancel_requested = false;
                self.can_safe_cancel = false;
                self.can_resume_from_checkpoint = false;
                self.completion_report = None;
                self.error_message = Some(COPY_EXPORT_PREFLIGHT_INSUFFICIENT.to_string());
            }
        }
    }

    pub fn begin_stage(&mut self, stage: ExportStage) {
        self.stage = stage;
        self.cancel_requested = matches!(stage, ExportStage::Cancelling);
        self.can_safe_cancel = stage.is_cancellable();
        self.can_resume_from_checkpoint =
            matches!(stage, ExportStage::Cancelled | ExportStage::Failed)
                && self.has_unfinished_stems();
    }

    pub fn set_stems(&mut self, stems: Vec<StemExportProgressItem>) {
        self.checkpoint_completed_stems.clear();
        for item in &stems {
            if item.in_checkpoint {
                self.checkpoint_completed_stems
                    .insert(item.stem_name.clone());
            }
        }
        self.stems = stems;
    }

    pub fn update_stem_progress(
        &mut self,
        stem_index: usize,
        completed_frames: u64,
        total_frames: u64,
        elapsed_secs: f32,
        estimated_remaining_secs: f32,
        written_bytes: u64,
    ) {
        if let Some(stem) = self.stems.get_mut(stem_index) {
            stem.completed_frames = completed_frames.min(total_frames);
            stem.total_frames = total_frames;
            if total_frames > 0 && completed_frames >= total_frames {
                stem.status = StemExportStatus::Completed;
                stem.in_checkpoint = true;
                self.checkpoint_completed_stems
                    .insert(stem.stem_name.clone());
            } else {
                stem.status = StemExportStatus::Rendering;
            }
        }
        self.active_stem_index = stem_index;
        self.completed_frames = completed_frames.min(total_frames);
        self.total_frames = total_frames;
        self.elapsed_secs = if elapsed_secs.is_finite() {
            elapsed_secs.max(0.0)
        } else {
            0.0
        };
        self.estimated_remaining_secs = if estimated_remaining_secs.is_finite() {
            Some(estimated_remaining_secs.max(0.0))
        } else {
            None
        };
        self.written_bytes = written_bytes;
    }

    pub fn request_safe_cancel(&mut self) -> bool {
        if !self.stage.is_cancellable() || self.cancel_requested {
            return false;
        }
        self.cancel_requested = true;
        self.can_safe_cancel = false;
        self.stage = ExportStage::Cancelling;
        true
    }

    pub fn mark_cancelled_with_checkpoint(&mut self) {
        for stem in &mut self.stems {
            if stem.status == StemExportStatus::Rendering {
                stem.status = StemExportStatus::Cancelled;
            }
            if stem.status == StemExportStatus::Completed {
                stem.in_checkpoint = true;
                self.checkpoint_completed_stems
                    .insert(stem.stem_name.clone());
            }
        }
        self.stage = ExportStage::Cancelled;
        self.cancel_requested = false;
        self.can_safe_cancel = false;
        self.can_resume_from_checkpoint = self.has_unfinished_stems();
        self.estimated_remaining_secs = None;
    }

    pub fn resume_from_checkpoint(&mut self) -> bool {
        if !self.can_resume_from_checkpoint {
            return false;
        }
        if matches!(
            self.preflight,
            DiskPreflightStatus::InsufficientSpace { .. }
        ) {
            self.stage = ExportStage::BlockedInsufficientDisk;
            self.can_resume_from_checkpoint = false;
            return false;
        }
        let mut next_index = None;
        for (idx, stem) in self.stems.iter_mut().enumerate() {
            if self.checkpoint_completed_stems.contains(&stem.stem_name) {
                stem.status = StemExportStatus::SkippedFromCheckpoint;
                stem.in_checkpoint = true;
            } else {
                if next_index.is_none() {
                    next_index = Some(idx);
                    stem.status = StemExportStatus::Rendering;
                } else {
                    stem.status = StemExportStatus::Pending;
                }
                stem.completed_frames = 0;
            }
        }
        self.active_stem_index = next_index.unwrap_or(0);
        self.stage = ExportStage::StreamRendering;
        self.cancel_requested = false;
        self.can_safe_cancel = true;
        self.can_resume_from_checkpoint = false;
        self.error_message = None;
        true
    }

    pub fn mark_completed(&mut self, loudness_gate_passed: bool) {
        for stem in &mut self.stems {
            stem.status = StemExportStatus::Completed;
            stem.completed_frames = stem.total_frames;
            stem.in_checkpoint = true;
            self.checkpoint_completed_stems
                .insert(stem.stem_name.clone());
        }
        self.stage = ExportStage::Completed;
        self.cancel_requested = false;
        self.can_safe_cancel = false;
        self.can_resume_from_checkpoint = false;
        self.estimated_remaining_secs = Some(0.0);
        self.completion_report = Some(ExportCompletionReport {
            completed_stem_count: self.stems.len(),
            remaining_stem_count: 0,
            total_written_bytes: self.written_bytes,
            total_elapsed_secs: self.elapsed_secs,
            loudness_gate_passed,
        });
    }

    pub fn mark_failed(&mut self, reason_zh: String) {
        self.stage = ExportStage::Failed;
        self.cancel_requested = false;
        self.can_safe_cancel = false;
        self.can_resume_from_checkpoint = self.has_unfinished_stems();
        self.error_message = Some(reason_zh);
    }

    #[must_use]
    pub fn overall_progress_ratio(&self) -> f32 {
        if self.stems.is_empty() {
            if self.total_frames == 0 {
                return 0.0;
            }
            return (self.completed_frames as f64 / self.total_frames as f64).clamp(0.0, 1.0)
                as f32;
        }
        let sum: f32 = self
            .stems
            .iter()
            .map(StemExportProgressItem::progress_ratio)
            .sum();
        (sum / self.stems.len() as f32).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn has_unfinished_stems(&self) -> bool {
        self.stems.iter().any(|stem| {
            !matches!(
                stem.status,
                StemExportStatus::Completed | StemExportStatus::SkippedFromCheckpoint
            )
        })
    }
}

#[must_use]
pub fn build_export_monitor_commands(
    state: &StreamingExportMonitorState,
    palette: CrashRecoveryPalette,
    canvas_size: Vec2,
    compact: bool,
) -> Vec<Draw2dCommand> {
    let w = canvas_size.x.max(420.0);
    let h = canvas_size.y.max(190.0);
    let mut cmds = Vec::with_capacity(64);

    let (stage_color, stage_bg) = match state.stage {
        ExportStage::Completed => (palette.status_normal, palette.status_normal_soft),
        ExportStage::BlockedInsufficientDisk | ExportStage::Failed => {
            (palette.status_critical, palette.status_critical_soft)
        }
        ExportStage::Cancelling | ExportStage::Cancelled => {
            (palette.status_high, palette.status_high_soft)
        }
        _ => (palette.accent_primary, palette.accent_soft),
    };

    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(0.0, 0.0, w, h),
        radii: [8.0; 4],
        fill: palette.panel_bg.to_draw2d(),
        stroke: palette.border_strong.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 10.0, w - 160.0, 18.0),
        COPY_EXPORT_MONITOR_TITLE,
        if compact { 12.0 } else { 13.0 },
        palette.text_primary.to_draw2d(),
    ));

    let badge_w = 140.0;
    let badge_rect = Rect::new(w - badge_w - 12.0, 8.0, badge_w, 20.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: badge_rect,
        radii: [4.0; 4],
        fill: stage_bg.to_draw2d(),
        stroke: stage_color.to_draw2d(),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            badge_rect.origin.x + 6.0,
            badge_rect.origin.y + 3.0,
            badge_w - 12.0,
            14.0,
        ),
        state.stage.label(),
        9.6,
        palette.text_primary.to_draw2d(),
    ));

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 34.0, w - 24.0, 15.0),
        format!(
            "{} · {}",
            state.preflight.headline(),
            state.preflight.detail_line()
        ),
        10.0,
        palette.text_secondary.to_draw2d(),
    ));

    let overall_ratio = state.overall_progress_ratio();
    let bar_x = 12.0;
    let bar_y = 54.0;
    let bar_w = (w - 24.0).max(200.0);
    cmds.push(Draw2dCommand::RoundedRect {
        rect: Rect::new(bar_x, bar_y, bar_w, 12.0),
        radii: [4.0; 4],
        fill: palette.bar_track_bg.to_draw2d(),
        stroke: palette.border_subtle.to_draw2d(),
        stroke_width: 0.8,
        opacity: 1.0,
    });
    let fill_w = (bar_w * overall_ratio).clamp(0.0, bar_w);
    if fill_w >= 1.0 {
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(bar_x, bar_y + 1.0, fill_w, 10.0),
            fill: stage_color.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, 70.0, w - 24.0, 14.0),
        format!(
            "总体进度 {:.0}% · {}",
            overall_ratio * 100.0,
            format_export_eta_zh(state.elapsed_secs, state.estimated_remaining_secs)
        ),
        9.8,
        palette.text_secondary.to_draw2d(),
    ));

    let stem_top = 90.0;
    for (idx, stem) in state.stems.iter().take(4).enumerate() {
        let sy = stem_top + (idx as f32) * 20.0;
        if sy + 18.0 > h - 38.0 {
            break;
        }
        cmds.push(Draw2dCommand::text(
            Rect::new(14.0, sy, 130.0, 14.0),
            stem.stem_name.clone(),
            9.8,
            palette.text_primary.to_draw2d(),
        ));
        let track_x = 148.0;
        let track_w = (w - track_x - 84.0).max(80.0);
        cmds.push(Draw2dCommand::Rect {
            rect: Rect::new(track_x, sy + 3.0, track_w, 8.0),
            fill: palette.bar_track_bg.to_draw2d(),
            stroke: Draw2dColor::Token(Token::NONE),
            stroke_width: 0.0,
            opacity: 1.0,
        });
        let stem_fill = (track_w * stem.progress_ratio()).clamp(0.0, track_w);
        let stem_color = match stem.status {
            StemExportStatus::Completed | StemExportStatus::SkippedFromCheckpoint => {
                palette.status_normal
            }
            StemExportStatus::Cancelled => palette.status_high,
            StemExportStatus::Rendering => palette.accent_primary,
            StemExportStatus::Pending => palette.border_subtle,
        };
        if stem_fill >= 1.0 {
            cmds.push(Draw2dCommand::Rect {
                rect: Rect::new(track_x, sy + 3.0, stem_fill, 8.0),
                fill: stem_color.to_draw2d(),
                stroke: Draw2dColor::Token(Token::NONE),
                stroke_width: 0.0,
                opacity: 1.0,
            });
        }
        cmds.push(Draw2dCommand::text(
            Rect::new(track_x + track_w + 6.0, sy, 68.0, 14.0),
            stem.status.label(),
            9.5,
            palette.text_secondary.to_draw2d(),
        ));
    }

    let footer_y = (h - 34.0).max(150.0);
    let footer_line = if let Some(report) = &state.completion_report {
        let gate_note = if report.loudness_gate_passed {
            COPY_REPORT_LOUDNESS_PASS
        } else {
            COPY_REPORT_LOUDNESS_WARN
        };
        format!(
            "{} · {}",
            format_completion_report_zh(
                report.completed_stem_count,
                report.total_written_bytes,
                report.total_elapsed_secs
            ),
            gate_note
        )
    } else if let Some(err) = &state.error_message {
        err.clone()
    } else {
        format!(
            "已记入断点分轨：{} 条",
            state.checkpoint_completed_stems.len()
        )
    };
    cmds.push(Draw2dCommand::text(
        Rect::new(12.0, footer_y, w - 24.0, 16.0),
        footer_line,
        9.8,
        palette.text_secondary.to_draw2d(),
    ));

    cmds
}

pub fn build_export_monitor_section(
    state: &StreamingExportMonitorState,
    palette: CrashRecoveryPalette,
    canvas_size: Vec2,
    compact: bool,
    view: &mut ViewBuilder<'_>,
) {
    let col_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(canvas_size.x))
        .gap(6.0);
    view.container(KEY_EXPORT_MONITOR_PANEL, col_desc, |col| {
        let cmds = build_export_monitor_commands(state, palette, canvas_size, compact);
        col.canvas_draw_list(KEY_EXPORT_MONITOR_CANVAS, Some(canvas_size), cmds);
        col.declare_semantic(
            KEY_EXPORT_MONITOR_CANVAS,
            Role::Group,
            COPY_ACC_EXPORT_CANVAS,
        );

        let action_row = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill(Token::SURFACE_RAISED.raw())
            .padding(Edges::ltrb(8.0, 4.0, 8.0, 4.0))
            .gap(8.0);
        col.container(KEY_EXPORT_BTN_CANCEL ^ 1, action_row, |row| {
            let cancel_btn = ButtonDesc::new(Rect::ZERO, COPY_EXPORT_ACTION_SAFE_CANCEL)
                .with_variant(if state.can_safe_cancel {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_EXPORT_ACTION_SAFE_CANCEL);
            row.button_action(
                KEY_EXPORT_BTN_CANCEL,
                cancel_btn,
                CrashRecoveryUiAction::RequestSafeCancelExport,
            );

            let resume_btn = ButtonDesc::new(Rect::ZERO, COPY_EXPORT_ACTION_RESUME)
                .with_variant(if state.can_resume_from_checkpoint {
                    ButtonVariant::Primary
                } else {
                    ButtonVariant::Subtle
                })
                .compact()
                .with_accessible_name(COPY_EXPORT_ACTION_RESUME);
            row.button_action(
                KEY_EXPORT_BTN_RESUME,
                resume_btn,
                CrashRecoveryUiAction::ResumeExportFromCheckpoint,
            );
        });
    });
}
