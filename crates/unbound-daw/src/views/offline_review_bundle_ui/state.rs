use unbound_ui::widgets::Draw2dColor;

use crate::views::offline_review_bundle_ui::copy::UI_COPY_CATALOG;
use crate::views::studio_theme::palette::Rgba8;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

pub const MAX_DRAW2D_PRIMITIVES_W5: usize = 950;
pub const W4_BUDGET_REFERENCE_PRIMITIVES: usize = 1150;
pub const COMBINED_CLOUDSTEM_BUDGET_LIMIT: usize = 2100;
pub const COMBINED_CLOUDSTEM_HARD_CEILING: usize = 2400;
pub const MAX_VISIBLE_ANNOTATION_ROWS: usize = 16;
pub const FILTER_TAB_COUNT: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewFilterStatus {
    All,
    Open,
    Acknowledged,
    Resolved,
    Rejected,
}

impl ReviewFilterStatus {
    pub const ALL: [Self; FILTER_TAB_COUNT] = [
        Self::All,
        Self::Open,
        Self::Acknowledged,
        Self::Resolved,
        Self::Rejected,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::All => UI_COPY_CATALOG.tab_all,
            Self::Open => UI_COPY_CATALOG.tab_open,
            Self::Acknowledged => UI_COPY_CATALOG.tab_acknowledged,
            Self::Resolved => UI_COPY_CATALOG.tab_resolved,
            Self::Rejected => UI_COPY_CATALOG.tab_rejected,
        }
    }

    #[must_use]
    pub const fn from_tab_index(index: usize) -> Option<Self> {
        match index {
            0 => Some(Self::All),
            1 => Some(Self::Open),
            2 => Some(Self::Acknowledged),
            3 => Some(Self::Resolved),
            4 => Some(Self::Rejected),
            _ => None,
        }
    }

    #[must_use]
    pub fn matches_label(self, status_label: &str) -> bool {
        match self {
            Self::All => true,
            Self::Open => status_label == UI_COPY_CATALOG.tab_open,
            Self::Acknowledged => status_label == UI_COPY_CATALOG.tab_acknowledged,
            Self::Resolved => status_label == UI_COPY_CATALOG.tab_resolved,
            Self::Rejected => status_label == UI_COPY_CATALOG.tab_rejected,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewAnnotationRowView {
    pub annotation_id: String,
    pub author_name: String,
    pub stem_name: String,
    pub timecode_label: String,
    pub status_label: String,
    pub excerpt: String,
    pub selected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineReviewBundleViewModel {
    pub theme_id: DawThemeId,
    pub bundle_id: String,
    pub session_revision: u64,
    pub digest_short: String,
    pub active_status_filter: ReviewFilterStatus,
    pub open_count: usize,
    pub resolved_count: usize,
    pub rows: Vec<ReviewAnnotationRowView>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfflineReviewAction {
    SelectFilter(ReviewFilterStatus),
    SelectRow(usize),
    AcknowledgeSelected,
    ResolveSelected,
    RejectSelected,
    ExportBundle,
    PrevPage,
    NextPage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfflineReviewColors {
    pub theme_id: DawThemeId,
    pub canvas_bg: Rgba8,
    pub panel_bg: Rgba8,
    pub card_bg: Rgba8,
    pub header_bg: Rgba8,
    pub border_subtle: Rgba8,
    pub border_strong: Rgba8,
    pub divider: Rgba8,
    pub focus_ring: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub text_disabled: Rgba8,
    pub text_on_accent: Rgba8,
    pub accent_primary: Rgba8,
    pub accent_soft: Rgba8,
    pub selection_fill: Rgba8,
    pub selection_border: Rgba8,
    pub status_open: Rgba8,
    pub status_acknowledged: Rgba8,
    pub status_resolved: Rgba8,
    pub status_rejected: Rgba8,
}

impl OfflineReviewColors {
    #[must_use]
    pub const fn from_tokens(tokens: &StudioThemeTokens) -> Self {
        Self {
            theme_id: tokens.id,
            canvas_bg: tokens.surface.canvas,
            panel_bg: tokens.surface.panel,
            card_bg: tokens.surface.card,
            header_bg: tokens.surface.overlay,
            border_subtle: tokens.border.subtle,
            border_strong: tokens.border.strong,
            divider: tokens.border.divider,
            focus_ring: tokens.border.focus_ring,
            text_primary: tokens.text.primary,
            text_secondary: tokens.text.secondary,
            text_disabled: tokens.text.disabled,
            text_on_accent: tokens.text.on_accent,
            accent_primary: tokens.accent.primary,
            accent_soft: tokens.accent.soft,
            selection_fill: tokens.accent.selection_fill,
            selection_border: tokens.accent.selection_border,
            status_open: tokens.status.warning,
            status_acknowledged: tokens.status.collab_diff,
            status_resolved: tokens.status.success,
            status_rejected: tokens.status.error,
        }
    }

    #[must_use]
    pub const fn for_theme(theme_id: DawThemeId) -> Self {
        Self::from_tokens(tokens_for(theme_id))
    }

    #[must_use]
    pub const fn draw2d(color: Rgba8) -> Draw2dColor {
        color.to_draw2d()
    }

    #[must_use]
    pub const fn draw2d_alpha(color: Rgba8, alpha: u8) -> Draw2dColor {
        color.with_alpha(alpha).to_draw2d()
    }

    #[must_use]
    pub fn status_color(&self, status_label: &str) -> Rgba8 {
        if status_label == UI_COPY_CATALOG.tab_open {
            self.status_open
        } else if status_label == UI_COPY_CATALOG.tab_acknowledged {
            self.status_acknowledged
        } else if status_label == UI_COPY_CATALOG.tab_resolved {
            self.status_resolved
        } else if status_label == UI_COPY_CATALOG.tab_rejected {
            self.status_rejected
        } else {
            self.text_secondary
        }
    }
}

impl OfflineReviewBundleViewModel {
    #[must_use]
    pub fn filtered_indices(&self) -> Vec<usize> {
        self.rows
            .iter()
            .enumerate()
            .filter_map(|(idx, row)| {
                self.active_status_filter
                    .matches_label(&row.status_label)
                    .then_some(idx)
            })
            .collect()
    }

    #[must_use]
    pub fn selected_row_index(&self) -> Option<usize> {
        self.rows.iter().position(|row| row.selected)
    }

    #[must_use]
    pub fn page_count(&self) -> usize {
        let len = self.filtered_indices().len();
        if len == 0 {
            1
        } else {
            len.div_ceil(MAX_VISIBLE_ANNOTATION_ROWS)
        }
    }

    #[must_use]
    pub fn visible_slice_indices(&self, page_index: usize) -> Vec<usize> {
        let filtered = self.filtered_indices();
        let max_page = self.page_count().saturating_sub(1);
        let clamped_page = page_index.min(max_page);
        let start = clamped_page.saturating_mul(MAX_VISIBLE_ANNOTATION_ROWS);
        if start >= filtered.len() {
            return Vec::new();
        }
        let end = (start + MAX_VISIBLE_ANNOTATION_ROWS).min(filtered.len());
        filtered[start..end].to_vec()
    }

    pub fn recompute_counts(&mut self) {
        self.open_count = self
            .rows
            .iter()
            .filter(|row| row.status_label == UI_COPY_CATALOG.tab_open)
            .count();
        self.resolved_count = self
            .rows
            .iter()
            .filter(|row| row.status_label == UI_COPY_CATALOG.tab_resolved)
            .count();
    }

    pub fn apply_action(&mut self, action: OfflineReviewAction) -> bool {
        match action {
            OfflineReviewAction::SelectFilter(filter) => {
                if self.active_status_filter == filter {
                    false
                } else {
                    self.active_status_filter = filter;
                    true
                }
            }
            OfflineReviewAction::SelectRow(target_index) => {
                if target_index >= self.rows.len() {
                    return false;
                }
                let mut changed = false;
                for (idx, row) in self.rows.iter_mut().enumerate() {
                    let should_select = idx == target_index;
                    if row.selected != should_select {
                        row.selected = should_select;
                        changed = true;
                    }
                }
                changed
            }
            OfflineReviewAction::AcknowledgeSelected => {
                self.set_selected_status(UI_COPY_CATALOG.tab_acknowledged)
            }
            OfflineReviewAction::ResolveSelected => {
                self.set_selected_status(UI_COPY_CATALOG.tab_resolved)
            }
            OfflineReviewAction::RejectSelected => {
                self.set_selected_status(UI_COPY_CATALOG.tab_rejected)
            }
            OfflineReviewAction::ExportBundle
            | OfflineReviewAction::PrevPage
            | OfflineReviewAction::NextPage => false,
        }
    }

    fn set_selected_status(&mut self, new_status: &str) -> bool {
        let Some(idx) = self.selected_row_index() else {
            return false;
        };
        if self.rows[idx].status_label == new_status {
            return false;
        }
        self.rows[idx].status_label = new_status.to_string();
        self.recompute_counts();
        true
    }

    #[must_use]
    pub fn build_sample_bundle(theme_id: DawThemeId, row_count: usize) -> Self {
        let stems = [
            "主唱干声",
            "木吉他左",
            "木吉他右",
            "贝斯直录",
            "鼓组总轨",
            "合成铺底",
        ];
        let authors = ["林音", "陈混音", "周母带", "苏制作"];
        let statuses = [
            UI_COPY_CATALOG.tab_open,
            UI_COPY_CATALOG.tab_acknowledged,
            UI_COPY_CATALOG.tab_resolved,
            UI_COPY_CATALOG.tab_rejected,
        ];
        let mut rows = Vec::with_capacity(row_count);
        for idx in 0..row_count {
            let mins = idx / 6;
            let secs = (idx * 7) % 60;
            let frames = (idx * 13) % 75;
            rows.push(ReviewAnnotationRowView {
                annotation_id: format!("ann-{idx:04}"),
                author_name: authors[idx % authors.len()].to_string(),
                stem_name: stems[idx % stems.len()].to_string(),
                timecode_label: format!("{mins:02}:{secs:02}:{frames:02}"),
                status_label: statuses[idx % statuses.len()].to_string(),
                excerpt: format!("第 {} 处动态衔接需复核低频瞬态", idx + 1),
                selected: idx == 0,
            });
        }
        let mut vm = Self {
            theme_id,
            bundle_id: "rv-2026-001".to_string(),
            session_revision: 18,
            digest_short: "a1b2c3d4".to_string(),
            active_status_filter: ReviewFilterStatus::All,
            open_count: 0,
            resolved_count: 0,
            rows,
        };
        vm.recompute_counts();
        vm
    }
}
