use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::copy::UI_COPY_CATALOG;

pub const MAX_DRAW2D_PRIMITIVES_W4: usize = 1150;
pub const MAX_VISIBLE_QUEUE_ROWS: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QueueFilterTab {
    All,
    Uploading,
    Downloading,
    Retrying,
    Verified,
    Failed,
}

impl QueueFilterTab {
    pub const ALL: [Self; 6] = [
        Self::All,
        Self::Uploading,
        Self::Downloading,
        Self::Retrying,
        Self::Verified,
        Self::Failed,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::All => 0,
            Self::Uploading => 1,
            Self::Downloading => 2,
            Self::Retrying => 3,
            Self::Verified => 4,
            Self::Failed => 5,
        }
    }

    pub const fn from_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::All),
            1 => Some(Self::Uploading),
            2 => Some(Self::Downloading),
            3 => Some(Self::Retrying),
            4 => Some(Self::Verified),
            5 => Some(Self::Failed),
            _ => None,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::All => UI_COPY_CATALOG.tab_all,
            Self::Uploading => UI_COPY_CATALOG.tab_uploading,
            Self::Downloading => UI_COPY_CATALOG.tab_downloading,
            Self::Retrying => UI_COPY_CATALOG.tab_retrying,
            Self::Verified => UI_COPY_CATALOG.tab_verified,
            Self::Failed => UI_COPY_CATALOG.tab_failed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudStemQueueRowView {
    pub task_id: String,
    pub stem_name: String,
    pub direction_label: String,
    pub priority_label: String,
    pub status_label: String,
    pub progress_percent: u8,
    pub verified_chunks: u32,
    pub total_chunks: u32,
    pub retry_attempts: u8,
    pub peak_alert: bool,
}

impl CloudStemQueueRowView {
    pub fn matches_filter(&self, tab: QueueFilterTab) -> bool {
        match tab {
            QueueFilterTab::All => true,
            QueueFilterTab::Uploading => {
                self.direction_label == UI_COPY_CATALOG.direction_upload
                    && self.status_label == UI_COPY_CATALOG.status_uploading
            }
            QueueFilterTab::Downloading => {
                self.direction_label == UI_COPY_CATALOG.direction_download
                    && self.status_label == UI_COPY_CATALOG.status_downloading
            }
            QueueFilterTab::Retrying => self.status_label == UI_COPY_CATALOG.status_retrying,
            QueueFilterTab::Verified => self.status_label == UI_COPY_CATALOG.status_verified,
            QueueFilterTab::Failed => self.status_label == UI_COPY_CATALOG.status_failed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudStemQueueViewModel {
    pub theme_id: DawThemeId,
    pub active_filter: QueueFilterTab,
    pub bandwidth_kbps: u64,
    pub active_task_count: usize,
    pub failed_task_count: usize,
    pub rows: Vec<CloudStemQueueRowView>,
}

impl Default for CloudStemQueueViewModel {
    fn default() -> Self {
        Self {
            theme_id: DawThemeId::Dark,
            active_filter: QueueFilterTab::All,
            bandwidth_kbps: 12_800,
            active_task_count: 0,
            failed_task_count: 0,
            rows: Vec::new(),
        }
    }
}

impl CloudStemQueueViewModel {
    pub fn filtered_indices(&self) -> Vec<usize> {
        let mut indices = Vec::new();
        for (idx, row) in self.rows.iter().enumerate() {
            if row.matches_filter(self.active_filter) {
                indices.push(idx);
            }
        }
        indices
    }

    pub fn visible_window_indices(&self, scroll_offset: usize, max_rows: usize) -> Vec<usize> {
        let cap = max_rows.min(MAX_VISIBLE_QUEUE_ROWS);
        if cap == 0 {
            return Vec::new();
        }
        let filtered = self.filtered_indices();
        if filtered.is_empty() {
            return Vec::new();
        }
        let max_start = filtered.len().saturating_sub(cap);
        let start = scroll_offset.min(max_start);
        let end = start.saturating_add(cap).min(filtered.len());
        filtered[start..end].to_vec()
    }

    pub fn recompute_counts(&mut self) {
        let mut active = 0usize;
        let mut failed = 0usize;
        for row in &self.rows {
            if row.status_label == UI_COPY_CATALOG.status_uploading
                || row.status_label == UI_COPY_CATALOG.status_downloading
                || row.status_label == UI_COPY_CATALOG.status_retrying
                || row.status_label == UI_COPY_CATALOG.status_verifying
            {
                active = active.saturating_add(1);
            } else if row.status_label == UI_COPY_CATALOG.status_failed {
                failed = failed.saturating_add(1);
            }
        }
        self.active_task_count = active;
        self.failed_task_count = failed;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudStemQueueAction {
    SelectFilter(QueueFilterTab),
    PauseTask(usize),
    ResumeTask(usize),
    RetryTask(usize),
    CancelTask(usize),
    SwitchTheme(DawThemeId),
}

pub fn apply_queue_action(vm: &mut CloudStemQueueViewModel, action: CloudStemQueueAction) -> bool {
    match action {
        CloudStemQueueAction::SelectFilter(tab) => {
            if vm.active_filter == tab {
                false
            } else {
                vm.active_filter = tab;
                true
            }
        }
        CloudStemQueueAction::PauseTask(index) => {
            let Some(row) = vm.rows.get_mut(index) else {
                return false;
            };
            if row.status_label == UI_COPY_CATALOG.status_uploading
                || row.status_label == UI_COPY_CATALOG.status_downloading
                || row.status_label == UI_COPY_CATALOG.status_retrying
                || row.status_label == UI_COPY_CATALOG.status_pending
            {
                row.status_label = UI_COPY_CATALOG.status_paused.to_string();
                vm.recompute_counts();
                true
            } else {
                false
            }
        }
        CloudStemQueueAction::ResumeTask(index) => {
            let Some(row) = vm.rows.get_mut(index) else {
                return false;
            };
            if row.status_label == UI_COPY_CATALOG.status_paused {
                row.status_label = if row.direction_label == UI_COPY_CATALOG.direction_upload {
                    UI_COPY_CATALOG.status_uploading.to_string()
                } else {
                    UI_COPY_CATALOG.status_downloading.to_string()
                };
                vm.recompute_counts();
                true
            } else {
                false
            }
        }
        CloudStemQueueAction::RetryTask(index) => {
            let Some(row) = vm.rows.get_mut(index) else {
                return false;
            };
            if row.status_label == UI_COPY_CATALOG.status_failed
                || row.status_label == UI_COPY_CATALOG.status_cancelled
            {
                row.retry_attempts = row.retry_attempts.saturating_add(1);
                row.status_label = UI_COPY_CATALOG.status_retrying.to_string();
                vm.recompute_counts();
                true
            } else {
                false
            }
        }
        CloudStemQueueAction::CancelTask(index) => {
            let Some(row) = vm.rows.get_mut(index) else {
                return false;
            };
            if row.status_label != UI_COPY_CATALOG.status_verified
                && row.status_label != UI_COPY_CATALOG.status_cancelled
            {
                row.status_label = UI_COPY_CATALOG.status_cancelled.to_string();
                vm.recompute_counts();
                true
            } else {
                false
            }
        }
        CloudStemQueueAction::SwitchTheme(theme_id) => {
            if vm.theme_id == theme_id {
                false
            } else {
                vm.theme_id = theme_id;
                true
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CloudStemQueuePalette {
    pub theme_id: DawThemeId,
    pub canvas_bg: Draw2dColor,
    pub panel_bg: Draw2dColor,
    pub card_bg: Draw2dColor,
    pub overlay_bg: Draw2dColor,
    pub border_subtle: Draw2dColor,
    pub border_strong: Draw2dColor,
    pub border_control: Draw2dColor,
    pub divider: Draw2dColor,
    pub text_primary: Draw2dColor,
    pub text_secondary: Draw2dColor,
    pub text_on_accent: Draw2dColor,
    pub accent_primary: Draw2dColor,
    pub accent_soft: Draw2dColor,
    pub status_success: Draw2dColor,
    pub status_success_soft: Draw2dColor,
    pub status_warning: Draw2dColor,
    pub status_warning_soft: Draw2dColor,
    pub status_error: Draw2dColor,
    pub status_error_soft: Draw2dColor,
    pub status_info: Draw2dColor,
    pub status_info_soft: Draw2dColor,
}

impl CloudStemQueuePalette {
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        Self {
            theme_id,
            canvas_bg: tokens.surface.canvas.to_draw2d(),
            panel_bg: tokens.surface.panel.to_draw2d(),
            card_bg: tokens.surface.card.to_draw2d(),
            overlay_bg: tokens.surface.overlay.to_draw2d(),
            border_subtle: tokens.border.subtle.to_draw2d(),
            border_strong: tokens.border.strong.to_draw2d(),
            border_control: tokens.border.control_border.to_draw2d(),
            divider: tokens.border.divider.to_draw2d(),
            text_primary: tokens.text.primary.to_draw2d(),
            text_secondary: tokens.text.secondary.to_draw2d(),
            text_on_accent: tokens.text.on_accent.to_draw2d(),
            accent_primary: tokens.accent.primary.to_draw2d(),
            accent_soft: tokens.accent.soft.to_draw2d(),
            status_success: tokens.status.success.to_draw2d(),
            status_success_soft: tokens.status.success_soft.to_draw2d(),
            status_warning: tokens.status.warning.to_draw2d(),
            status_warning_soft: tokens.status.warning_soft.to_draw2d(),
            status_error: tokens.status.error.to_draw2d(),
            status_error_soft: tokens.status.error_soft.to_draw2d(),
            status_info: tokens.status.collab_diff.to_draw2d(),
            status_info_soft: tokens.status.collab_diff_soft.to_draw2d(),
        }
    }
}

pub fn sample_high_load_view_model(
    theme_id: DawThemeId,
    row_count: usize,
) -> CloudStemQueueViewModel {
    let mut rows = Vec::with_capacity(row_count);
    for idx in 0..row_count {
        let is_upload = idx % 2 == 0;
        let direction_label = if is_upload {
            UI_COPY_CATALOG.direction_upload
        } else {
            UI_COPY_CATALOG.direction_download
        };
        let priority_label = match idx % 4 {
            0 => UI_COPY_CATALOG.priority_critical,
            1 => UI_COPY_CATALOG.priority_high,
            2 => UI_COPY_CATALOG.priority_normal,
            _ => UI_COPY_CATALOG.priority_background,
        };
        let status_label = match idx % 6 {
            0 => UI_COPY_CATALOG.status_uploading,
            1 => UI_COPY_CATALOG.status_downloading,
            2 => UI_COPY_CATALOG.status_retrying,
            3 => UI_COPY_CATALOG.status_verified,
            4 => UI_COPY_CATALOG.status_failed,
            _ => UI_COPY_CATALOG.status_paused,
        };
        let total_chunks = 64u32;
        let verified_chunks = if status_label == UI_COPY_CATALOG.status_verified {
            total_chunks
        } else {
            ((idx as u32 * 7) % total_chunks).max(1)
        };
        let progress_percent =
            ((verified_chunks.saturating_mul(100)) / total_chunks).min(100) as u8;
        let retry_attempts = match idx % 6 {
            2 => 2,
            4 => 4,
            _ => 0,
        };
        rows.push(CloudStemQueueRowView {
            task_id: format!("stem-{:03}", idx + 1),
            stem_name: format!("干声轨 {:03}", idx + 1),
            direction_label: direction_label.to_string(),
            priority_label: priority_label.to_string(),
            status_label: status_label.to_string(),
            progress_percent,
            verified_chunks,
            total_chunks,
            retry_attempts,
            peak_alert: idx % 5 == 0,
        });
    }
    let mut vm = CloudStemQueueViewModel {
        theme_id,
        active_filter: QueueFilterTab::All,
        bandwidth_kbps: 24_500,
        active_task_count: 0,
        failed_task_count: 0,
        rows,
    };
    vm.recompute_counts();
    vm
}
