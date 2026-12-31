pub mod copy;

#[cfg(test)]
mod tests;

use unbound_app::prelude::{Dim, RawNodeDesc, Role, TextStyle};
use unbound_app::{Edges, ViewBuilder};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

pub use crate::views::batch_render_queue_ui::copy::UI_COPY_CATALOG;
use crate::views::batch_render_queue_ui::copy::{
    COPY_ACC_PANEL_CANVAS, COPY_ACC_PANEL_ROOT, COPY_BTN_CANCEL, COPY_BTN_CANCEL_ACTIVE,
    COPY_BTN_CLEAR_DONE, COPY_BTN_RETRY, COPY_BTN_RETRY_ALL_FAILED, COPY_COL_ACTION,
    COPY_COL_FORMAT, COPY_COL_PROGRESS, COPY_COL_STATUS, COPY_COL_TASK, COPY_DEFAULT_TASK_BASS,
    COPY_DEFAULT_TASK_DRUMS, COPY_DEFAULT_TASK_INST, COPY_DEFAULT_TASK_MASTER,
    COPY_DEFAULT_TASK_VOCAL, COPY_EMPTY_QUEUE, COPY_ERROR_CANCELLED, COPY_ERROR_DISK_FULL,
    COPY_FORMAT_COMPACT_SPEC, COPY_FORMAT_MASTER_SPEC, COPY_FORMAT_STEM_SPEC, COPY_PANEL_SUBTITLE,
    COPY_PANEL_TITLE, COPY_PROGRESS_HEADER, COPY_STATUS_CANCELLED, COPY_STATUS_COMPLETED,
    COPY_STATUS_FAILED, COPY_STATUS_QUEUED, COPY_STATUS_RUNNING, COPY_SUMMARY_CANCELLED_LABEL,
    COPY_SUMMARY_COMPLETED_LABEL, COPY_SUMMARY_FAILED_LABEL, COPY_SUMMARY_QUEUED_LABEL,
    COPY_SUMMARY_RUNNING_LABEL, COPY_SUMMARY_TOTAL_LABEL, format_count_label, format_eta_text,
    format_progress_percent,
};
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

pub const MAX_BATCH_RENDER_QUEUE_COMMANDS: usize = 1050;

const MIN_VIEW_WIDTH: f32 = 640.0;
const MIN_VIEW_HEIGHT: f32 = 420.0;
const OUTER_PAD: f32 = 12.0;
const HEADER_HEIGHT: f32 = 48.0;
const SUMMARY_HEIGHT: f32 = 72.0;
const SECTION_GAP: f32 = 10.0;
const TABLE_HEADER_HEIGHT: f32 = 28.0;
const ROW_HEIGHT: f32 = 58.0;
const ROW_GAP: f32 = 6.0;
const ACTION_BTN_W: f32 = 58.0;
const ACTION_BTN_H: f32 = 26.0;
const ACTION_BTN_GAP: f32 = 6.0;
const TOOLBAR_BTN_H: f32 = 28.0;

const fn queue_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_BATCH_RENDER_QUEUE_ROOT: u64 = queue_key("daw_batch_render_queue_root");
pub const KEY_BATCH_RENDER_QUEUE_HEADER: u64 = queue_key("daw_batch_render_queue_header");
pub const KEY_BATCH_RENDER_QUEUE_CANVAS: u64 = queue_key("daw_batch_render_queue_canvas");

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderTaskStatus {
    Queued,
    Running,
    Completed,
    Failed,
    Cancelled,
}

impl RenderTaskStatus {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Queued => COPY_STATUS_QUEUED,
            Self::Running => COPY_STATUS_RUNNING,
            Self::Completed => COPY_STATUS_COMPLETED,
            Self::Failed => COPY_STATUS_FAILED,
            Self::Cancelled => COPY_STATUS_CANCELLED,
        }
    }

    #[must_use]
    pub const fn can_retry(self) -> bool {
        matches!(self, Self::Failed | Self::Cancelled)
    }

    #[must_use]
    pub const fn can_cancel(self) -> bool {
        matches!(self, Self::Queued | Self::Running)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchRenderTask {
    pub id: u64,
    pub title: String,
    pub format_spec: String,
    pub status: RenderTaskStatus,
    pub progress: f32,
    pub eta_seconds: Option<u32>,
    pub error_reason: Option<String>,
}

impl BatchRenderTask {
    #[must_use]
    pub fn normalized_progress(&self) -> f32 {
        match self.status {
            RenderTaskStatus::Completed => 1.0,
            RenderTaskStatus::Queued => 0.0,
            RenderTaskStatus::Running | RenderTaskStatus::Failed | RenderTaskStatus::Cancelled => {
                if self.progress.is_finite() {
                    self.progress.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchRenderQueueAction {
    SelectTask(u64),
    RetryTask(u64),
    CancelTask(u64),
    RetryAllFailed,
    CancelAllActive,
    ClearCompleted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BatchRenderQueueCounts {
    pub total: usize,
    pub queued: usize,
    pub running: usize,
    pub completed: usize,
    pub failed: usize,
    pub cancelled: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchRenderQueueState {
    pub tasks: Vec<BatchRenderTask>,
    pub selected_task_id: Option<u64>,
    pub theme_id: DawThemeId,
}

impl BatchRenderQueueState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        Self {
            tasks: Vec::new(),
            selected_task_id: None,
            theme_id,
        }
    }

    #[must_use]
    pub fn sample(theme_id: DawThemeId) -> Self {
        let tasks = vec![
            BatchRenderTask {
                id: 101,
                title: COPY_DEFAULT_TASK_MASTER.to_owned(),
                format_spec: COPY_FORMAT_MASTER_SPEC.to_owned(),
                status: RenderTaskStatus::Running,
                progress: 0.64,
                eta_seconds: Some(42),
                error_reason: None,
            },
            BatchRenderTask {
                id: 102,
                title: COPY_DEFAULT_TASK_VOCAL.to_owned(),
                format_spec: COPY_FORMAT_STEM_SPEC.to_owned(),
                status: RenderTaskStatus::Queued,
                progress: 0.0,
                eta_seconds: Some(95),
                error_reason: None,
            },
            BatchRenderTask {
                id: 103,
                title: COPY_DEFAULT_TASK_DRUMS.to_owned(),
                format_spec: COPY_FORMAT_STEM_SPEC.to_owned(),
                status: RenderTaskStatus::Completed,
                progress: 1.0,
                eta_seconds: None,
                error_reason: None,
            },
            BatchRenderTask {
                id: 104,
                title: COPY_DEFAULT_TASK_BASS.to_owned(),
                format_spec: COPY_FORMAT_STEM_SPEC.to_owned(),
                status: RenderTaskStatus::Failed,
                progress: 0.31,
                eta_seconds: None,
                error_reason: Some(COPY_ERROR_DISK_FULL.to_owned()),
            },
            BatchRenderTask {
                id: 105,
                title: COPY_DEFAULT_TASK_INST.to_owned(),
                format_spec: COPY_FORMAT_COMPACT_SPEC.to_owned(),
                status: RenderTaskStatus::Cancelled,
                progress: 0.18,
                eta_seconds: None,
                error_reason: Some(COPY_ERROR_CANCELLED.to_owned()),
            },
        ];
        Self {
            tasks,
            selected_task_id: Some(101),
            theme_id,
        }
    }

    #[must_use]
    pub fn counts(&self) -> BatchRenderQueueCounts {
        let mut counts = BatchRenderQueueCounts {
            total: self.tasks.len(),
            ..BatchRenderQueueCounts::default()
        };
        for task in &self.tasks {
            match task.status {
                RenderTaskStatus::Queued => counts.queued += 1,
                RenderTaskStatus::Running => counts.running += 1,
                RenderTaskStatus::Completed => counts.completed += 1,
                RenderTaskStatus::Failed => counts.failed += 1,
                RenderTaskStatus::Cancelled => counts.cancelled += 1,
            }
        }
        counts
    }

    #[must_use]
    pub fn overall_progress(&self) -> f32 {
        if self.tasks.is_empty() {
            return 0.0;
        }
        let mut sum = 0.0_f32;
        for task in &self.tasks {
            sum += task.normalized_progress();
        }
        (sum / (self.tasks.len() as f32)).clamp(0.0, 1.0)
    }

    pub fn apply_action(&mut self, action: BatchRenderQueueAction) -> bool {
        match action {
            BatchRenderQueueAction::SelectTask(task_id) => {
                let exists = self.tasks.iter().any(|task| task.id == task_id);
                if exists && self.selected_task_id != Some(task_id) {
                    self.selected_task_id = Some(task_id);
                    return true;
                }
                false
            }
            BatchRenderQueueAction::RetryTask(task_id) => {
                if let Some(task) = self.tasks.iter_mut().find(|task| task.id == task_id)
                    && task.status.can_retry()
                {
                    task.status = RenderTaskStatus::Queued;
                    task.progress = 0.0;
                    task.eta_seconds = None;
                    task.error_reason = None;
                    self.selected_task_id = Some(task_id);
                    return true;
                }
                false
            }
            BatchRenderQueueAction::CancelTask(task_id) => {
                if let Some(task) = self.tasks.iter_mut().find(|task| task.id == task_id)
                    && task.status.can_cancel()
                {
                    task.status = RenderTaskStatus::Cancelled;
                    task.eta_seconds = None;
                    task.error_reason = Some(COPY_ERROR_CANCELLED.to_owned());
                    self.selected_task_id = Some(task_id);
                    return true;
                }
                false
            }
            BatchRenderQueueAction::RetryAllFailed => {
                let mut changed = false;
                for task in &mut self.tasks {
                    if task.status == RenderTaskStatus::Failed {
                        task.status = RenderTaskStatus::Queued;
                        task.progress = 0.0;
                        task.eta_seconds = None;
                        task.error_reason = None;
                        changed = true;
                    }
                }
                changed
            }
            BatchRenderQueueAction::CancelAllActive => {
                let mut changed = false;
                for task in &mut self.tasks {
                    if task.status.can_cancel() {
                        task.status = RenderTaskStatus::Cancelled;
                        task.eta_seconds = None;
                        task.error_reason = Some(COPY_ERROR_CANCELLED.to_owned());
                        changed = true;
                    }
                }
                changed
            }
            BatchRenderQueueAction::ClearCompleted => {
                let before = self.tasks.len();
                self.tasks
                    .retain(|task| task.status != RenderTaskStatus::Completed);
                let removed = self.tasks.len() != before;
                if removed
                    && let Some(selected_id) = self.selected_task_id
                    && !self.tasks.iter().any(|task| task.id == selected_id)
                {
                    self.selected_task_id = self.tasks.first().map(|task| task.id);
                }
                removed
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TaskRowLayout {
    pub task_id: u64,
    pub row_rect: Rect,
    pub title_rect: Rect,
    pub format_rect: Rect,
    pub status_badge_rect: Rect,
    pub progress_track_rect: Rect,
    pub progress_fill_rect: Rect,
    pub progress_label_rect: Rect,
    pub retry_button_rect: Option<Rect>,
    pub cancel_button_rect: Option<Rect>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchRenderQueueLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub summary_bar_rect: Rect,
    pub overall_progress_track_rect: Rect,
    pub overall_progress_fill_rect: Rect,
    pub retry_all_button_rect: Rect,
    pub cancel_active_button_rect: Rect,
    pub clear_done_button_rect: Rect,
    pub list_card_rect: Rect,
    pub table_header_rect: Rect,
    pub rows: Vec<TaskRowLayout>,
}

#[must_use]
const fn to_draw2d(color: Rgba8) -> Draw2dColor {
    color.to_draw2d()
}

#[must_use]
fn bounded_rect(x: f32, y: f32, w: f32, h: f32, bounds: Rect) -> Rect {
    let cx = x.clamp(bounds.origin.x, bounds.origin.x + bounds.size.x);
    let cy = y.clamp(bounds.origin.y, bounds.origin.y + bounds.size.y);
    let max_w = (bounds.origin.x + bounds.size.x - cx).max(0.0);
    let max_h = (bounds.origin.y + bounds.size.y - cy).max(0.0);
    Rect::new(cx, cy, w.clamp(0.0, max_w), h.clamp(0.0, max_h))
}

#[must_use]
fn point_in_rect(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn compute_batch_render_queue_layout(
    state: &BatchRenderQueueState,
    width: f32,
    height: f32,
) -> BatchRenderQueueLayout {
    let safe_w = if width.is_finite() {
        width.max(MIN_VIEW_WIDTH)
    } else {
        MIN_VIEW_WIDTH
    };
    let safe_h = if height.is_finite() {
        height.max(MIN_VIEW_HEIGHT)
    } else {
        MIN_VIEW_HEIGHT
    };
    let root_rect = Rect::new(0.0, 0.0, safe_w, safe_h);
    let content_w = (safe_w - OUTER_PAD * 2.0).max(320.0);

    let header_rect = bounded_rect(OUTER_PAD, OUTER_PAD, content_w, HEADER_HEIGHT, root_rect);
    let summary_y = header_rect.origin.y + header_rect.size.y + SECTION_GAP;
    let summary_bar_rect = bounded_rect(OUTER_PAD, summary_y, content_w, SUMMARY_HEIGHT, root_rect);

    let clear_w = 96.0;
    let cancel_all_w = 104.0;
    let retry_all_w = 112.0;
    let btn_y = summary_bar_rect.origin.y + 12.0;
    let right_edge = summary_bar_rect.origin.x + summary_bar_rect.size.x - 12.0;

    let clear_done_button_rect = bounded_rect(
        right_edge - clear_w,
        btn_y,
        clear_w,
        TOOLBAR_BTN_H,
        summary_bar_rect,
    );
    let cancel_active_button_rect = bounded_rect(
        clear_done_button_rect.origin.x - ACTION_BTN_GAP - cancel_all_w,
        btn_y,
        cancel_all_w,
        TOOLBAR_BTN_H,
        summary_bar_rect,
    );
    let retry_all_button_rect = bounded_rect(
        cancel_active_button_rect.origin.x - ACTION_BTN_GAP - retry_all_w,
        btn_y,
        retry_all_w,
        TOOLBAR_BTN_H,
        summary_bar_rect,
    );

    let overall_progress_track_rect = bounded_rect(
        summary_bar_rect.origin.x + 12.0,
        summary_bar_rect.origin.y + 46.0,
        (summary_bar_rect.size.x - 24.0).max(160.0),
        12.0,
        summary_bar_rect,
    );
    let overall_ratio = state.overall_progress();
    let overall_progress_fill_rect = Rect::new(
        overall_progress_track_rect.origin.x,
        overall_progress_track_rect.origin.y,
        overall_progress_track_rect.size.x * overall_ratio,
        overall_progress_track_rect.size.y,
    );

    let list_y = summary_bar_rect.origin.y + summary_bar_rect.size.y + SECTION_GAP;
    let list_h = (safe_h - list_y - OUTER_PAD).max(140.0);
    let list_card_rect = bounded_rect(OUTER_PAD, list_y, content_w, list_h, root_rect);
    let table_header_rect = bounded_rect(
        list_card_rect.origin.x + 10.0,
        list_card_rect.origin.y + 8.0,
        (list_card_rect.size.x - 20.0).max(200.0),
        TABLE_HEADER_HEIGHT,
        list_card_rect,
    );

    let rows_top = table_header_rect.origin.y + table_header_rect.size.y + 6.0;
    let rows_avail_h = (list_card_rect.origin.y + list_card_rect.size.y - rows_top - 10.0).max(0.0);
    let max_visible_rows = if rows_avail_h < ROW_HEIGHT {
        0
    } else {
        (((rows_avail_h + ROW_GAP) / (ROW_HEIGHT + ROW_GAP)).floor()).max(1.0) as usize
    };

    let mut rows = Vec::new();
    for (idx, task) in state.tasks.iter().take(max_visible_rows).enumerate() {
        let row_y = rows_top + (idx as f32) * (ROW_HEIGHT + ROW_GAP);
        let row_rect = bounded_rect(
            list_card_rect.origin.x + 10.0,
            row_y,
            (list_card_rect.size.x - 20.0).max(200.0),
            ROW_HEIGHT,
            list_card_rect,
        );
        let inner_w = row_rect.size.x;
        let title_w = (inner_w * 0.24).clamp(120.0, 240.0);
        let status_w = 72.0;
        let action_area_w = ACTION_BTN_W * 2.0 + ACTION_BTN_GAP + 10.0;
        let progress_w = (inner_w - title_w - status_w - action_area_w - 48.0).max(110.0);

        let title_rect = bounded_rect(row_rect.origin.x + 12.0, row_rect.origin.y + 10.0, title_w, 18.0, row_rect);
        let format_rect = bounded_rect(row_rect.origin.x + 12.0, row_rect.origin.y + 30.0, title_w, 16.0, row_rect);
        let status_badge_rect = bounded_rect(
            title_rect.origin.x + title_w + 10.0,
            row_rect.origin.y + 18.0,
            status_w,
            22.0,
            row_rect,
        );
        let progress_track_rect = bounded_rect(
            status_badge_rect.origin.x + status_w + 12.0,
            row_rect.origin.y + 24.0,
            progress_w,
            10.0,
            row_rect,
        );
        let progress_fill_rect = Rect::new(
            progress_track_rect.origin.x,
            progress_track_rect.origin.y,
            progress_track_rect.size.x * task.normalized_progress(),
            progress_track_rect.size.y,
        );
        let progress_label_rect = bounded_rect(
            progress_track_rect.origin.x,
            row_rect.origin.y + 7.0,
            progress_w,
            15.0,
            row_rect,
        );

        let action_right = row_rect.origin.x + row_rect.size.x - 10.0;
        let btn_top = row_rect.origin.y + (row_rect.size.y - ACTION_BTN_H) * 0.5;
        let cancel_slot = bounded_rect(
            action_right - ACTION_BTN_W,
            btn_top,
            ACTION_BTN_W,
            ACTION_BTN_H,
            row_rect,
        );
        let retry_slot = bounded_rect(
            cancel_slot.origin.x - ACTION_BTN_GAP - ACTION_BTN_W,
            btn_top,
            ACTION_BTN_W,
            ACTION_BTN_H,
            row_rect,
        );

        let retry_button_rect = if task.status.can_retry() {
            Some(retry_slot)
        } else {
            None
        };
        let cancel_button_rect = if task.status.can_cancel() {
            Some(cancel_slot)
        } else {
            None
        };

        rows.push(TaskRowLayout {
            task_id: task.id,
            row_rect,
            title_rect,
            format_rect,
            status_badge_rect,
            progress_track_rect,
            progress_fill_rect,
            progress_label_rect,
            retry_button_rect,
            cancel_button_rect,
        });
    }

    BatchRenderQueueLayout {
        root_rect,
        header_rect,
        summary_bar_rect,
        overall_progress_track_rect,
        overall_progress_fill_rect,
        retry_all_button_rect,
        cancel_active_button_rect,
        clear_done_button_rect,
        list_card_rect,
        table_header_rect,
        rows,
    }
}

#[must_use]
pub fn hit_test_batch_render_queue(
    state: &BatchRenderQueueState,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
) -> Option<BatchRenderQueueAction> {
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let layout = compute_batch_render_queue_layout(state, width, height);
    if point_in_rect(layout.retry_all_button_rect, x, y) {
        return Some(BatchRenderQueueAction::RetryAllFailed);
    }
    if point_in_rect(layout.cancel_active_button_rect, x, y) {
        return Some(BatchRenderQueueAction::CancelAllActive);
    }
    if point_in_rect(layout.clear_done_button_rect, x, y) {
        return Some(BatchRenderQueueAction::ClearCompleted);
    }
    for row in &layout.rows {
        if let Some(retry_rect) = row.retry_button_rect
            && point_in_rect(retry_rect, x, y)
        {
            return Some(BatchRenderQueueAction::RetryTask(row.task_id));
        }
        if let Some(cancel_rect) = row.cancel_button_rect
            && point_in_rect(cancel_rect, x, y)
        {
            return Some(BatchRenderQueueAction::CancelTask(row.task_id));
        }
        if point_in_rect(row.row_rect, x, y) {
            return Some(BatchRenderQueueAction::SelectTask(row.task_id));
        }
    }
    None
}

fn status_colors(status: RenderTaskStatus, tokens: &StudioThemeTokens) -> (Rgba8, Rgba8, Rgba8) {
    match status {
        RenderTaskStatus::Queued => (
            tokens.surface.overlay,
            tokens.border.control_border,
            tokens.text.secondary,
        ),
        RenderTaskStatus::Running => (
            tokens.accent.soft,
            tokens.accent.primary,
            tokens.accent.primary,
        ),
        RenderTaskStatus::Completed => (
            tokens.status.success_soft,
            tokens.status.success,
            tokens.status.success,
        ),
        RenderTaskStatus::Failed => (
            tokens.status.error_soft,
            tokens.status.error,
            tokens.status.error,
        ),
        RenderTaskStatus::Cancelled => (
            tokens.status.warning_soft,
            tokens.status.warning,
            tokens.status.warning,
        ),
    }
}

fn push_button(
    cmds: &mut Vec<Draw2dCommand>,
    rect: Rect,
    label: &str,
    fill: Rgba8,
    stroke: Rgba8,
    text_color: Rgba8,
    font_size: f32,
) {
    cmds.push(Draw2dCommand::RoundedRect {
        rect,
        radii: [5.0; 4],
        fill: to_draw2d(fill),
        stroke: to_draw2d(stroke),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            rect.origin.x + 6.0,
            rect.origin.y + ((rect.size.y - font_size - 2.0) * 0.5).max(2.0),
            (rect.size.x - 12.0).max(16.0),
            font_size + 4.0,
        ),
        label,
        font_size,
        to_draw2d(text_color),
    ));
}

#[must_use]
pub fn render_batch_render_queue_commands(
    state: &BatchRenderQueueState,
    tokens: &StudioThemeTokens,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let layout = compute_batch_render_queue_layout(state, width, height);
    let mut cmds = Vec::with_capacity(192);

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.root_rect,
        radii: [0.0; 4],
        fill: to_draw2d(tokens.surface.canvas),
        stroke: to_draw2d(tokens.surface.canvas),
        stroke_width: 0.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.header_rect,
        radii: [8.0; 4],
        fill: to_draw2d(tokens.surface.card),
        stroke: to_draw2d(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 8.0,
            (layout.header_rect.size.x * 0.45).max(140.0),
            18.0,
        ),
        COPY_PANEL_TITLE,
        14.0,
        to_draw2d(tokens.text.primary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.header_rect.origin.x + 14.0,
            layout.header_rect.origin.y + 27.0,
            (layout.header_rect.size.x - 28.0).max(200.0),
            15.0,
        ),
        COPY_PANEL_SUBTITLE,
        11.0,
        to_draw2d(tokens.text.secondary),
    ));

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.summary_bar_rect,
        radii: [8.0; 4],
        fill: to_draw2d(tokens.surface.card),
        stroke: to_draw2d(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    let counts = state.counts();
    let summary_items = [
        (COPY_SUMMARY_TOTAL_LABEL, counts.total, tokens.text.primary),
        (COPY_SUMMARY_RUNNING_LABEL, counts.running, tokens.accent.primary),
        (COPY_SUMMARY_QUEUED_LABEL, counts.queued, tokens.text.secondary),
        (COPY_SUMMARY_COMPLETED_LABEL, counts.completed, tokens.status.success),
        (COPY_SUMMARY_FAILED_LABEL, counts.failed, tokens.status.error),
        (COPY_SUMMARY_CANCELLED_LABEL, counts.cancelled, tokens.status.warning),
    ];
    let mut sx = layout.summary_bar_rect.origin.x + 12.0;
    let max_summary_x = layout.retry_all_button_rect.origin.x - 10.0;
    for (label, count, color) in summary_items {
        if sx + 68.0 > max_summary_x {
            break;
        }
        cmds.push(Draw2dCommand::text(
            Rect::new(sx, layout.summary_bar_rect.origin.y + 15.0, 68.0, 16.0),
            format_count_label(label, count),
            11.0,
            to_draw2d(color),
        ));
        sx += 70.0;
    }

    push_button(
        &mut cmds,
        layout.retry_all_button_rect,
        COPY_BTN_RETRY_ALL_FAILED,
        if counts.failed > 0 {
            tokens.accent.primary
        } else {
            tokens.surface.overlay
        },
        if counts.failed > 0 {
            tokens.accent.selection_border
        } else {
            tokens.border.control_border
        },
        if counts.failed > 0 {
            tokens.text.on_accent
        } else {
            tokens.text.secondary
        },
        10.5,
    );
    push_button(
        &mut cmds,
        layout.cancel_active_button_rect,
        COPY_BTN_CANCEL_ACTIVE,
        tokens.surface.overlay,
        tokens.border.control_border,
        if counts.running > 0 || counts.queued > 0 {
            tokens.text.primary
        } else {
            tokens.text.disabled
        },
        10.5,
    );
    push_button(
        &mut cmds,
        layout.clear_done_button_rect,
        COPY_BTN_CLEAR_DONE,
        tokens.surface.overlay,
        tokens.border.control_border,
        if counts.completed > 0 {
            tokens.text.primary
        } else {
            tokens.text.disabled
        },
        10.5,
    );

    cmds.push(Draw2dCommand::text(
        Rect::new(
            layout.overall_progress_track_rect.origin.x,
            layout.summary_bar_rect.origin.y + 32.0,
            180.0,
            12.0,
        ),
        format!(
            "{COPY_PROGRESS_HEADER} {}",
            format_progress_percent(state.overall_progress())
        ),
        10.0,
        to_draw2d(tokens.text.secondary),
    ));
    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.overall_progress_track_rect,
        radii: [4.0; 4],
        fill: to_draw2d(tokens.surface.overlay),
        stroke: to_draw2d(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    if layout.overall_progress_fill_rect.size.x > 0.5 {
        cmds.push(Draw2dCommand::RoundedRect {
            rect: layout.overall_progress_fill_rect,
            radii: [4.0; 4],
            fill: to_draw2d(tokens.accent.primary),
            stroke: to_draw2d(tokens.accent.primary),
            stroke_width: 0.0,
            opacity: 1.0,
        });
    }

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.list_card_rect,
        radii: [8.0; 4],
        fill: to_draw2d(tokens.surface.panel),
        stroke: to_draw2d(tokens.border.subtle),
        stroke_width: 1.0,
        opacity: 1.0,
    });

    cmds.push(Draw2dCommand::RoundedRect {
        rect: layout.table_header_rect,
        radii: [4.0; 4],
        fill: to_draw2d(tokens.surface.card),
        stroke: to_draw2d(tokens.border.divider),
        stroke_width: 1.0,
        opacity: 1.0,
    });
    let header_y = layout.table_header_rect.origin.y + 7.0;
    let hx = layout.table_header_rect.origin.x;
    let hw = layout.table_header_rect.size.x;
    let title_col_w = (hw * 0.24).clamp(120.0, 240.0);
    cmds.push(Draw2dCommand::text(
        Rect::new(hx + 12.0, header_y, title_col_w * 0.5, 14.0),
        COPY_COL_TASK,
        10.5,
        to_draw2d(tokens.text.secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hx + 12.0 + title_col_w * 0.52, header_y, title_col_w * 0.48, 14.0),
        COPY_COL_FORMAT,
        10.5,
        to_draw2d(tokens.text.secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hx + 22.0 + title_col_w, header_y, 72.0, 14.0),
        COPY_COL_STATUS,
        10.5,
        to_draw2d(tokens.text.secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hx + 106.0 + title_col_w, header_y, 96.0, 14.0),
        COPY_COL_PROGRESS,
        10.5,
        to_draw2d(tokens.text.secondary),
    ));
    cmds.push(Draw2dCommand::text(
        Rect::new(hx + hw - ACTION_BTN_W * 2.0 - 16.0, header_y, ACTION_BTN_W * 2.0, 14.0),
        COPY_COL_ACTION,
        10.5,
        to_draw2d(tokens.text.secondary),
    ));

    if state.tasks.is_empty() {
        cmds.push(Draw2dCommand::text(
            Rect::new(
                layout.list_card_rect.origin.x + 18.0,
                layout.table_header_rect.origin.y + layout.table_header_rect.size.y + 24.0,
                (layout.list_card_rect.size.x - 36.0).max(160.0),
                18.0,
            ),
            COPY_EMPTY_QUEUE,
            12.0,
            to_draw2d(tokens.text.secondary),
        ));
    } else {
        for row in &layout.rows {
            let Some(task) = state.tasks.iter().find(|item| item.id == row.task_id) else {
                continue;
            };
            let selected = state.selected_task_id == Some(task.id);
            let (badge_fill, badge_stroke, bar_color) = status_colors(task.status, tokens);

            cmds.push(Draw2dCommand::RoundedRect {
                rect: row.row_rect,
                radii: [6.0; 4],
                fill: to_draw2d(if selected {
                    tokens.surface.overlay
                } else {
                    tokens.surface.card
                }),
                stroke: to_draw2d(if selected {
                    tokens.accent.selection_border
                } else {
                    tokens.border.subtle
                }),
                stroke_width: if selected { 1.5 } else { 1.0 },
                opacity: 1.0,
            });

            cmds.push(Draw2dCommand::text(
                row.title_rect,
                task.title.as_str(),
                12.0,
                to_draw2d(tokens.text.primary),
            ));
            let secondary_detail = if let Some(reason) = &task.error_reason {
                reason.as_str()
            } else {
                task.format_spec.as_str()
            };
            cmds.push(Draw2dCommand::text(
                row.format_rect,
                secondary_detail,
                10.0,
                to_draw2d(if task.status == RenderTaskStatus::Failed {
                    tokens.status.error
                } else {
                    tokens.text.secondary
                }),
            ));

            cmds.push(Draw2dCommand::RoundedRect {
                rect: row.status_badge_rect,
                radii: [4.0; 4],
                fill: to_draw2d(badge_fill),
                stroke: to_draw2d(badge_stroke),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            cmds.push(Draw2dCommand::text(
                Rect::new(
                    row.status_badge_rect.origin.x + 8.0,
                    row.status_badge_rect.origin.y + 4.0,
                    (row.status_badge_rect.size.x - 16.0).max(20.0),
                    14.0,
                ),
                task.status.label_zh(),
                10.5,
                to_draw2d(tokens.text.primary),
            ));

            let progress_text = if let Some(eta) = task.eta_seconds
                && task.status == RenderTaskStatus::Running
            {
                format!(
                    "{}  {}",
                    format_progress_percent(task.normalized_progress()),
                    format_eta_text(eta)
                )
            } else {
                format_progress_percent(task.normalized_progress())
            };
            cmds.push(Draw2dCommand::text(
                row.progress_label_rect,
                progress_text,
                10.0,
                to_draw2d(tokens.text.secondary),
            ));

            cmds.push(Draw2dCommand::RoundedRect {
                rect: row.progress_track_rect,
                radii: [4.0; 4],
                fill: to_draw2d(tokens.surface.canvas),
                stroke: to_draw2d(tokens.border.subtle),
                stroke_width: 1.0,
                opacity: 1.0,
            });
            if row.progress_fill_rect.size.x > 0.5 {
                cmds.push(Draw2dCommand::RoundedRect {
                    rect: row.progress_fill_rect,
                    radii: [4.0; 4],
                    fill: to_draw2d(bar_color),
                    stroke: to_draw2d(bar_color),
                    stroke_width: 0.0,
                    opacity: 1.0,
                });
            }

            if let Some(retry_rect) = row.retry_button_rect {
                push_button(
                    &mut cmds,
                    retry_rect,
                    COPY_BTN_RETRY,
                    tokens.accent.primary,
                    tokens.accent.selection_border,
                    tokens.text.on_accent,
                    10.5,
                );
            }
            if let Some(cancel_rect) = row.cancel_button_rect {
                push_button(
                    &mut cmds,
                    cancel_rect,
                    COPY_BTN_CANCEL,
                    tokens.status.error_soft,
                    tokens.status.error,
                    tokens.text.primary,
                    10.5,
                );
            }
        }
    }

    cmds.truncate(MAX_BATCH_RENDER_QUEUE_COMMANDS);
    cmds
}

#[must_use]
pub fn render_batch_render_queue_for_theme(
    state: &BatchRenderQueueState,
    width: f32,
    height: f32,
) -> Vec<Draw2dCommand> {
    let tokens = StudioThemeTokens::for_theme(state.theme_id);
    render_batch_render_queue_commands(state, tokens, width, height)
}

pub fn build_batch_render_queue_view(
    state: &BatchRenderQueueState,
    width: f32,
    height: f32,
    view: &mut ViewBuilder<'_>,
) {
    let tokens = StudioThemeTokens::for_theme(state.theme_id);
    let panel_w = if width.is_finite() {
        width.max(MIN_VIEW_WIDTH)
    } else {
        MIN_VIEW_WIDTH
    };
    let panel_h = if height.is_finite() {
        height.max(MIN_VIEW_HEIGHT)
    } else {
        MIN_VIEW_HEIGHT
    };
    let canvas_w = (panel_w - 16.0).max(MIN_VIEW_WIDTH - 16.0);
    let canvas_h = (panel_h - 46.0).max(MIN_VIEW_HEIGHT - 46.0);

    let root_desc = RawNodeDesc::container()
        .column()
        .width(Dim::px(panel_w))
        .height(Dim::px(panel_h))
        .fill_rgba(tokens.surface.panel.to_rgba_array())
        .padding(Edges::ltrb(8.0, 6.0, 8.0, 6.0))
        .gap(6.0);

    view.container(KEY_BATCH_RENDER_QUEUE_ROOT, root_desc, |root| {
        let header_desc = RawNodeDesc::container()
            .row()
            .width(Dim::percent(100.0))
            .fill_rgba(tokens.surface.card.to_rgba_array())
            .padding(Edges::ltrb(10.0, 5.0, 10.0, 5.0))
            .gap(10.0);
        root.container(KEY_BATCH_RENDER_QUEUE_HEADER, header_desc, |header| {
            header.text(
                queue_key("daw_batch_render_queue_title"),
                COPY_PANEL_TITLE,
                TextStyle::sized(14.0),
            );
            header.text(
                queue_key("daw_batch_render_queue_subtitle"),
                COPY_PANEL_SUBTITLE,
                TextStyle::sized(11.0),
            );
        });

        let commands = render_batch_render_queue_commands(state, tokens, canvas_w, canvas_h);
        root.canvas_draw_list(
            KEY_BATCH_RENDER_QUEUE_CANVAS,
            Some(Vec2::new(canvas_w, canvas_h)),
            commands,
        );
        root.declare_semantic(
            KEY_BATCH_RENDER_QUEUE_CANVAS,
            Role::Region,
            COPY_ACC_PANEL_CANVAS,
        );
        root.declare_semantic(
            KEY_BATCH_RENDER_QUEUE_ROOT,
            Role::Group,
            COPY_ACC_PANEL_ROOT,
        );
    });
}
