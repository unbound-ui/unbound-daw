use std::collections::BTreeSet;

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::pack_manager::copy::{
    COPY_STATUS_BLOCKED, COPY_STATUS_CONFLICT_UPDATED, COPY_STATUS_INSTALLED,
    COPY_STATUS_NO_ROLLBACK, COPY_STATUS_READY, COPY_STATUS_ROLLED_BACK, COPY_STATUS_UNINSTALLED,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const PACK_MANAGER_MAX_PRIMITIVES: usize = 1300;
pub const PACK_RECOVERY_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const MAX_VISIBLE_PACK_ROWS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PackCategoryFilter {
    All,
    Synth,
    FxChain,
    DrumKit,
    ProjectTemplate,
}

impl PackCategoryFilter {
    pub const ALL: [Self; 5] = [
        Self::All,
        Self::Synth,
        Self::FxChain,
        Self::DrumKit,
        Self::ProjectTemplate,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PackTrustBadge {
    Official,
    TrustedPublisher,
    Blocked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PackConflictChoice {
    Skip,
    RenameCopy,
    Overwrite,
}

impl PackConflictChoice {
    pub const ALL: [Self; 3] = [Self::Skip, Self::RenameCopy, Self::Overwrite];
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackListItemVm {
    pub pack_id: String,
    pub display_name_zh: String,
    pub publisher_zh: String,
    pub version_label: String,
    pub category: PackCategoryFilter,
    pub tags_zh: BTreeSet<String>,
    pub trust_badge: PackTrustBadge,
    pub installed: bool,
    pub disk_bytes: u64,
    pub rollback_versions: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackManagerViewState {
    pub theme_id: DawThemeId,
    pub category: PackCategoryFilter,
    pub active_tags: BTreeSet<String>,
    pub search_query: String,
    pub items: Vec<PackListItemVm>,
    pub selected_index: usize,
    pub scroll_offset: usize,
    pub visible_rows: usize,
    pub conflict_choice: PackConflictChoice,
    pub conflict_drawer_open: bool,
    pub uninstall_confirm_open: bool,
    pub used_bytes: u64,
    pub soft_quota_bytes: u64,
    pub hard_quota_bytes: u64,
    pub focus_index: usize,
    pub status_message: &'static str,
}

impl Default for PackManagerViewState {
    fn default() -> Self {
        Self::demo()
    }
}

impl PackManagerViewState {
    #[must_use]
    pub fn demo() -> Self {
        let items = vec![
            PackListItemVm {
                pack_id: "official.analog_synth".to_string(),
                display_name_zh: "模拟白盒合成器精选包".to_string(),
                publisher_zh: "无界官方音色工坊".to_string(),
                version_label: "1.2.0".to_string(),
                category: PackCategoryFilter::Synth,
                tags_zh: BTreeSet::from(["合成器".to_string(), "主音".to_string()]),
                trust_badge: PackTrustBadge::Official,
                installed: true,
                disk_bytes: 28 * 1024 * 1024,
                rollback_versions: vec!["1.0.0".to_string(), "1.1.0".to_string()],
            },
            PackListItemVm {
                pack_id: "official.master_fx".to_string(),
                display_name_zh: "母带与混音效果链合集".to_string(),
                publisher_zh: "无界官方音色工坊".to_string(),
                version_label: "2.0.1".to_string(),
                category: PackCategoryFilter::FxChain,
                tags_zh: BTreeSet::from(["母带".to_string(), "混音".to_string()]),
                trust_badge: PackTrustBadge::Official,
                installed: true,
                disk_bytes: 16 * 1024 * 1024,
                rollback_versions: vec!["2.0.0".to_string()],
            },
            PackListItemVm {
                pack_id: "partner.electro_drums".to_string(),
                display_name_zh: "电子脉冲程序化鼓组包".to_string(),
                publisher_zh: "声景律动工作室".to_string(),
                version_label: "1.0.0".to_string(),
                category: PackCategoryFilter::DrumKit,
                tags_zh: BTreeSet::from(["鼓组".to_string(), "电子".to_string()]),
                trust_badge: PackTrustBadge::TrustedPublisher,
                installed: false,
                disk_bytes: 18 * 1024 * 1024,
                rollback_versions: Vec::new(),
            },
            PackListItemVm {
                pack_id: "official.scoring_tpl".to_string(),
                display_name_zh: "影视配乐多轨编曲模板".to_string(),
                publisher_zh: "无界官方音色工坊".to_string(),
                version_label: "1.1.0".to_string(),
                category: PackCategoryFilter::ProjectTemplate,
                tags_zh: BTreeSet::from(["模板".to_string(), "配乐".to_string()]),
                trust_badge: PackTrustBadge::Official,
                installed: false,
                disk_bytes: 12 * 1024 * 1024,
                rollback_versions: Vec::new(),
            },
        ];
        let used_bytes: u64 = items
            .iter()
            .filter(|i| i.installed)
            .map(|i| i.disk_bytes)
            .sum();
        Self {
            theme_id: DawThemeId::Dark,
            category: PackCategoryFilter::All,
            active_tags: BTreeSet::new(),
            search_query: String::new(),
            items,
            selected_index: 0,
            scroll_offset: 0,
            visible_rows: MAX_VISIBLE_PACK_ROWS,
            conflict_choice: PackConflictChoice::Skip,
            conflict_drawer_open: false,
            uninstall_confirm_open: false,
            used_bytes,
            soft_quota_bytes: 256 * 1024 * 1024,
            hard_quota_bytes: 512 * 1024 * 1024,
            focus_index: 0,
            status_message: COPY_STATUS_READY,
        }
    }

    #[must_use]
    pub fn filtered_indices(&self) -> Vec<usize> {
        let query = self.search_query.trim().to_ascii_lowercase();
        let mut out = Vec::new();
        for (idx, item) in self.items.iter().enumerate() {
            if self.category != PackCategoryFilter::All && item.category != self.category {
                continue;
            }
            if !self.active_tags.is_empty()
                && !self.active_tags.iter().all(|t| item.tags_zh.contains(t))
            {
                continue;
            }
            if !query.is_empty() {
                let name_match = item.display_name_zh.to_ascii_lowercase().contains(&query);
                let pub_match = item.publisher_zh.to_ascii_lowercase().contains(&query);
                let id_match = item.pack_id.to_ascii_lowercase().contains(&query);
                if !name_match && !pub_match && !id_match {
                    continue;
                }
            }
            out.push(idx);
        }
        out
    }

    #[must_use]
    pub fn selected_item(&self) -> Option<&PackListItemVm> {
        let filtered = self.filtered_indices();
        let real_idx = filtered.get(self.selected_index).copied()?;
        self.items.get(real_idx)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackManagerAction {
    SelectCategory(PackCategoryFilter),
    ToggleTag(String),
    SetSearchQuery(String),
    SelectRow(usize),
    SetScrollOffset(usize),
    InstallSelected,
    ToggleConflictDrawer,
    SetConflictChoice(PackConflictChoice),
    RollbackSelected,
    RequestUninstall,
    ConfirmUninstall,
    CancelUninstall,
    FocusNext,
    FocusPrev,
    SetTheme(DawThemeId),
}

pub fn apply_pack_manager_action(state: &mut PackManagerViewState, action: PackManagerAction) {
    match action {
        PackManagerAction::SelectCategory(cat) => {
            state.category = cat;
            state.selected_index = 0;
            state.scroll_offset = 0;
            state.uninstall_confirm_open = false;
        }
        PackManagerAction::ToggleTag(tag) => {
            if !state.active_tags.remove(&tag) {
                state.active_tags.insert(tag);
            }
            state.selected_index = 0;
            state.scroll_offset = 0;
        }
        PackManagerAction::SetSearchQuery(q) => {
            state.search_query = q;
            state.selected_index = 0;
            state.scroll_offset = 0;
        }
        PackManagerAction::SelectRow(idx) => {
            let count = state.filtered_indices().len();
            if count > 0 {
                state.selected_index = idx.min(count - 1);
            } else {
                state.selected_index = 0;
            }
            state.uninstall_confirm_open = false;
        }
        PackManagerAction::SetScrollOffset(offset) => {
            let count = state.filtered_indices().len();
            let max_off = count.saturating_sub(state.visible_rows.max(1));
            state.scroll_offset = offset.min(max_off);
        }
        PackManagerAction::InstallSelected => {
            let filtered = state.filtered_indices();
            if let Some(&real_idx) = filtered.get(state.selected_index)
                && let Some(item) = state.items.get_mut(real_idx)
            {
                if item.trust_badge == PackTrustBadge::Blocked {
                    state.status_message = COPY_STATUS_BLOCKED;
                } else if !item.installed {
                    item.installed = true;
                    state.used_bytes = state.used_bytes.saturating_add(item.disk_bytes);
                    state.status_message = COPY_STATUS_INSTALLED;
                }
            }
        }
        PackManagerAction::ToggleConflictDrawer => {
            state.conflict_drawer_open = !state.conflict_drawer_open;
        }
        PackManagerAction::SetConflictChoice(choice) => {
            state.conflict_choice = choice;
            state.conflict_drawer_open = false;
            state.status_message = COPY_STATUS_CONFLICT_UPDATED;
        }
        PackManagerAction::RollbackSelected => {
            let filtered = state.filtered_indices();
            if let Some(&real_idx) = filtered.get(state.selected_index)
                && let Some(item) = state.items.get_mut(real_idx)
            {
                if let Some(prev) = item.rollback_versions.pop() {
                    item.version_label = prev;
                    state.status_message = COPY_STATUS_ROLLED_BACK;
                } else {
                    state.status_message = COPY_STATUS_NO_ROLLBACK;
                }
            }
        }
        PackManagerAction::RequestUninstall => {
            if state.selected_item().is_some_and(|i| i.installed) {
                state.uninstall_confirm_open = true;
            }
        }
        PackManagerAction::ConfirmUninstall => {
            let filtered = state.filtered_indices();
            if let Some(&real_idx) = filtered.get(state.selected_index)
                && let Some(item) = state.items.get_mut(real_idx)
                && item.installed
            {
                item.installed = false;
                state.used_bytes = state.used_bytes.saturating_sub(item.disk_bytes);
                state.status_message = COPY_STATUS_UNINSTALLED;
            }
            state.uninstall_confirm_open = false;
        }
        PackManagerAction::CancelUninstall => {
            state.uninstall_confirm_open = false;
        }
        PackManagerAction::FocusNext => {
            state.focus_index = (state.focus_index + 1) % 6;
        }
        PackManagerAction::FocusPrev => {
            state.focus_index = if state.focus_index == 0 {
                5
            } else {
                state.focus_index - 1
            };
        }
        PackManagerAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PackManagerLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub filter_rect: Rect,
    pub list_rect: Rect,
    pub detail_rect: Rect,
    pub quota_rect: Rect,
}

impl PackManagerLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0;
        let inner_w = (rect.size.x - pad * 2.0).max(320.0);
        let header_h = 54.0;
        let filter_h = 40.0;
        let quota_h = 56.0;
        let gap = 8.0;
        let body_y = rect.origin.y + pad + header_h + gap + filter_h + gap;
        let body_h =
            (rect.size.y - (pad * 2.0 + header_h + filter_h + quota_h + gap * 3.0)).max(160.0);
        let list_w = (inner_w * 0.60).max(200.0);
        let detail_w = (inner_w - list_w - gap).max(160.0);

        Self {
            root_rect: rect,
            header_rect: Rect::new(rect.origin.x + pad, rect.origin.y + pad, inner_w, header_h),
            filter_rect: Rect::new(
                rect.origin.x + pad,
                rect.origin.y + pad + header_h + gap,
                inner_w,
                filter_h,
            ),
            list_rect: Rect::new(rect.origin.x + pad, body_y, list_w, body_h),
            detail_rect: Rect::new(rect.origin.x + pad + list_w + gap, body_y, detail_w, body_h),
            quota_rect: Rect::new(rect.origin.x + pad, body_y + body_h + gap, inner_w, quota_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackManagerRenderStats {
    pub header_primitives: usize,
    pub filter_primitives: usize,
    pub list_primitives: usize,
    pub detail_primitives: usize,
    pub quota_primitives: usize,
    pub total_primitives: usize,
}
