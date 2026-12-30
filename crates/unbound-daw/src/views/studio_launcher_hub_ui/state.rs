use std::collections::BTreeSet;

use unbound_daw_core::studio_registry::{
    StudioCategory, StudioMetadata, StudioQuery, StudioRegistry,
};
use unbound_daw_core::window_layout_model::WindowLayoutPresetKind;

use crate::views::studio_theme::ssot::DawThemeId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudioLauncherAction {
    SetSearchText(String),
    ClearSearch,
    SelectCategory(Option<StudioCategory>),
    SelectPreset(WindowLayoutPresetKind),
    SelectStudio(String),
    TogglePinStudio(String),
    LaunchSelectedStudio,
    SetTheme(DawThemeId),
    SetPage(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudioLauncherEvent {
    StudioLaunched {
        studio_id: String,
        preset: WindowLayoutPresetKind,
    },
    PresetSwitched {
        preset: WindowLayoutPresetKind,
    },
    ThemeChanged {
        theme_id: DawThemeId,
    },
}

#[derive(Debug, Clone)]
pub struct StudioLauncherHubState {
    pub theme_id: DawThemeId,
    pub registry: StudioRegistry,
    pub search_text: String,
    pub active_category: Option<StudioCategory>,
    pub active_preset: WindowLayoutPresetKind,
    pub selected_studio_id: Option<String>,
    pub pinned_studio_ids: BTreeSet<String>,
    pub page_index: usize,
    pub status_notice_zh: String,
    pub pending_events: Vec<StudioLauncherEvent>,
}

impl Default for StudioLauncherHubState {
    fn default() -> Self {
        Self::for_theme(DawThemeId::Dark)
    }
}

impl StudioLauncherHubState {
    #[must_use]
    pub fn for_theme(theme_id: DawThemeId) -> Self {
        let registry = StudioRegistry::with_builtin_catalog().unwrap_or_default();
        let selected_studio_id = registry
            .all_sorted()
            .first()
            .map(|m| m.id.as_str().to_owned());
        let mut pinned_studio_ids = BTreeSet::new();
        pinned_studio_ids.insert("spatial_reverb_studio".to_owned());
        pinned_studio_ids.insert("modular_studio".to_owned());
        pinned_studio_ids.insert("tape_console_studio".to_owned());
        pinned_studio_ids.insert("control_surface_studio".to_owned());

        let count = registry.len();
        Self {
            theme_id,
            registry,
            search_text: String::new(),
            active_category: None,
            active_preset: WindowLayoutPresetKind::SingleScreenCompact,
            selected_studio_id,
            pinned_studio_ids,
            page_index: 0,
            status_notice_zh: format!("已索引 {count} 座工作室，支持全键盘检索与多屏预设切换"),
            pending_events: Vec::new(),
        }
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
    }

    #[must_use]
    pub fn filtered_studios(&self) -> Vec<&StudioMetadata> {
        let query = StudioQuery {
            keyword: if self.search_text.trim().is_empty() {
                None
            } else {
                Some(self.search_text.clone())
            },
            category: self.active_category,
            ..StudioQuery::default()
        };
        let mut results = self.registry.search(&query);
        results.sort_by(|a, b| {
            let pin_a = self.pinned_studio_ids.contains(a.id.as_str());
            let pin_b = self.pinned_studio_ids.contains(b.id.as_str());
            pin_b
                .cmp(&pin_a)
                .then_with(|| a.priority_rank.cmp(&b.priority_rank))
                .then_with(|| a.id.cmp(&b.id))
        });
        results
    }

    pub fn drain_events(&mut self) -> Vec<StudioLauncherEvent> {
        std::mem::take(&mut self.pending_events)
    }

    pub fn apply_action(&mut self, action: StudioLauncherAction) -> bool {
        match action {
            StudioLauncherAction::SetSearchText(text) => {
                self.search_text = text;
                self.page_index = 0;
                let (hit_count, first_id) = {
                    let hits = self.filtered_studios();
                    (hits.len(), hits.first().map(|m| m.id.as_str().to_owned()))
                };
                self.selected_studio_id = first_id;
                self.status_notice_zh = format!("匹配到 {hit_count} 座工作室");
                true
            }
            StudioLauncherAction::ClearSearch => {
                self.search_text.clear();
                self.active_category = None;
                self.page_index = 0;
                let (hit_count, first_id) = {
                    let hits = self.filtered_studios();
                    (hits.len(), hits.first().map(|m| m.id.as_str().to_owned()))
                };
                self.selected_studio_id = first_id;
                self.status_notice_zh = format!("已重置筛选，共 {hit_count} 座工作室");
                true
            }
            StudioLauncherAction::SelectCategory(category) => {
                self.active_category = category;
                self.page_index = 0;
                let (hit_count, first_id) = {
                    let hits = self.filtered_studios();
                    (hits.len(), hits.first().map(|m| m.id.as_str().to_owned()))
                };
                self.selected_studio_id = first_id;
                let label = category.map_or("全部分类", StudioCategory::display_name_zh);
                self.status_notice_zh = format!("当前分类：{label}（{hit_count} 座）");
                true
            }
            StudioLauncherAction::SelectPreset(preset) => {
                self.active_preset = preset;
                self.status_notice_zh = format!("已切换多屏预设：{}", preset.display_name_zh());
                self.pending_events
                    .push(StudioLauncherEvent::PresetSwitched { preset });
                true
            }
            StudioLauncherAction::SelectStudio(studio_id) => {
                if let Some(meta) = self.registry.get(&studio_id) {
                    let name = meta.display_name_zh.clone();
                    self.selected_studio_id = Some(studio_id);
                    self.status_notice_zh = format!("已选中：{name}");
                    true
                } else {
                    false
                }
            }
            StudioLauncherAction::TogglePinStudio(studio_id) => {
                if !self.registry.contains(&studio_id) {
                    return false;
                }
                if self.pinned_studio_ids.contains(&studio_id) {
                    self.pinned_studio_ids.remove(&studio_id);
                    self.status_notice_zh = "已取消置顶工作室".to_owned();
                } else {
                    self.pinned_studio_ids.insert(studio_id);
                    self.status_notice_zh = "已置顶工作室".to_owned();
                }
                true
            }
            StudioLauncherAction::LaunchSelectedStudio => {
                let Some(studio_id) = self.selected_studio_id.clone() else {
                    return false;
                };
                if let Some(meta) = self.registry.get(&studio_id) {
                    let name = meta.display_name_zh.clone();
                    self.status_notice_zh = format!(
                        "正在装载 {name}（{}）",
                        self.active_preset.display_name_zh()
                    );
                    self.pending_events
                        .push(StudioLauncherEvent::StudioLaunched {
                            studio_id,
                            preset: self.active_preset,
                        });
                    true
                } else {
                    false
                }
            }
            StudioLauncherAction::SetTheme(theme_id) => {
                self.theme_id = theme_id;
                self.status_notice_zh = format!("已切换主题：{}", theme_id.display_name());
                self.pending_events
                    .push(StudioLauncherEvent::ThemeChanged { theme_id });
                true
            }
            StudioLauncherAction::SetPage(page) => {
                self.page_index = page;
                true
            }
        }
    }
}
