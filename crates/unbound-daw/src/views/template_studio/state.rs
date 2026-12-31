use unbound_daw_core::template_studio::{
    MAX_WIZARD_BPM_MILLI, MIN_WIZARD_BPM_MILLI, QuickStartWizardConfig, SanitizeOptions,
    TemplateCategory, TemplateFilterQuery, TemplateLoadWarning, TemplateMetadata,
    UserTemplateLibrary, WizardPreviewSummary, commercial_template_catalog, preview_quick_start,
};
use unbound_ui::theme::ThemeKind;

use crate::views::template_studio::copy::{COPY_STATUS_READY, format_bpm};
use crate::views::template_studio::types::{TemplateStudioAction, TemplateStudioTab};

#[derive(Debug, Clone)]
pub struct SaveAsTemplateDraft {
    pub template_name: String,
    pub category: TemplateCategory,
    pub description: String,
    pub tags: Vec<String>,
    pub options: SanitizeOptions,
}

impl Default for SaveAsTemplateDraft {
    fn default() -> Self {
        Self {
            template_name: "我的编混模板".to_owned(),
            category: TemplateCategory::Custom,
            description: "保留完整编组总线、发送混响与母带保护链的个人起步工程模板。".to_owned(),
            tags: vec!["个人模板".to_owned(), "全总线".to_owned()],
            options: SanitizeOptions::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct TemplateStudioViewState {
    pub active_tab: TemplateStudioTab,
    pub theme: ThemeKind,
    pub filter: TemplateFilterQuery,
    pub templates: Vec<TemplateMetadata>,
    pub selected_template_id: Option<String>,
    pub default_startup_template_id: Option<String>,
    pub load_warnings: Vec<TemplateLoadWarning>,
    pub wizard_config: QuickStartWizardConfig,
    pub wizard_preview: WizardPreviewSummary,
    pub save_draft: SaveAsTemplateDraft,
    pub status_message: String,
    pub pending_create_template_id: Option<String>,
    pub pending_wizard_generate: bool,
    pub pending_save_as_template: bool,
    pub pending_import_request: bool,
    pub pending_export_template_id: Option<String>,
}

impl Default for TemplateStudioViewState {
    fn default() -> Self {
        let wizard_config = QuickStartWizardConfig::default();
        let wizard_preview =
            preview_quick_start(&wizard_config).unwrap_or_else(|_| WizardPreviewSummary {
                project_name: wizard_config.project_name.clone(),
                genre_name: String::new(),
                bpm_milli: wizard_config.bpm_milli,
                time_sig_numerator: wizard_config.time_sig_numerator,
                time_sig_denominator: wizard_config.time_sig_denominator,
                musical_key: wizard_config.musical_key,
                musical_scale: wizard_config.musical_scale,
                loudness_scenario: wizard_config.loudness_scenario,
                tracks: Vec::new(),
                group_buses: Vec::new(),
                return_buses: Vec::new(),
                has_master_protection_chain: wizard_config.enable_master_protection_chain,
            });
        let templates = build_builtin_metadata_snapshot();
        let selected_template_id = templates.first().map(|item| item.id.clone());
        Self {
            active_tab: TemplateStudioTab::Library,
            theme: ThemeKind::Dark,
            filter: TemplateFilterQuery::default(),
            templates,
            selected_template_id,
            default_startup_template_id: None,
            load_warnings: Vec::new(),
            wizard_config,
            wizard_preview,
            save_draft: SaveAsTemplateDraft::default(),
            status_message: COPY_STATUS_READY.to_owned(),
            pending_create_template_id: None,
            pending_wizard_generate: false,
            pending_save_as_template: false,
            pending_import_request: false,
            pending_export_template_id: None,
        }
    }
}

impl TemplateStudioViewState {
    pub fn sync_from_library(&mut self, library: &UserTemplateLibrary) {
        self.templates = library.list_all_metadata();
        self.default_startup_template_id = library.default_startup_template_id().map(str::to_owned);
        self.load_warnings = library.load_warnings().to_vec();
        if self
            .selected_template_id
            .as_deref()
            .is_none_or(|id| !self.templates.iter().any(|item| item.id == id))
        {
            self.selected_template_id = self.templates.first().map(|item| item.id.clone());
        }
        if !self.load_warnings.is_empty() {
            self.status_message = format!(
                "已载入 {} 套模板，自动跳过 {} 个损坏文件。",
                self.templates.len(),
                self.load_warnings.len()
            );
        }
    }

    pub fn visible_templates(&self) -> Vec<&TemplateMetadata> {
        let kw = self.filter.keyword.trim().to_lowercase();
        self.templates
            .iter()
            .filter(|item| self.filter.category.is_none_or(|cat| item.category == cat))
            .filter(|item| !self.filter.favorites_only || item.favorite)
            .filter(|item| {
                if kw.is_empty() {
                    return true;
                }
                item.name.to_lowercase().contains(&kw)
                    || item.description.to_lowercase().contains(&kw)
                    || item.tags.iter().any(|t| t.to_lowercase().contains(&kw))
            })
            .collect()
    }

    fn sort_templates(&mut self) {
        let default_id = self.default_startup_template_id.clone();
        self.templates.sort_by(|a, b| {
            let a_def = default_id.as_deref() == Some(a.id.as_str());
            let b_def = default_id.as_deref() == Some(b.id.as_str());
            b.pinned
                .cmp(&a.pinned)
                .then_with(|| b_def.cmp(&a_def))
                .then_with(|| b.favorite.cmp(&a.favorite))
                .then_with(|| a.name.cmp(&b.name))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    fn refresh_wizard_preview(&mut self) {
        if let Ok(summary) = preview_quick_start(&self.wizard_config) {
            self.wizard_preview = summary;
        }
    }
}

pub fn apply_template_studio_action(
    state: &mut TemplateStudioViewState,
    action: &TemplateStudioAction,
) -> bool {
    match action {
        TemplateStudioAction::SelectTab(tab) => {
            if state.active_tab == *tab {
                return false;
            }
            state.active_tab = *tab;
            true
        }
        TemplateStudioAction::SetCategoryFilter(cat) => {
            state.filter.category = *cat;
            state.status_message = match cat {
                Some(category) => format!("已筛选分类：{}", category.label_zh()),
                None => "已显示全部分类模板。".to_owned(),
            };
            true
        }
        TemplateStudioAction::ToggleFavoritesOnly => {
            state.filter.favorites_only = !state.filter.favorites_only;
            state.status_message = if state.filter.favorites_only {
                "仅展示已收藏模板。".to_owned()
            } else {
                "已展示全部模板。".to_owned()
            };
            true
        }
        TemplateStudioAction::SelectTemplate(id) => {
            state.selected_template_id = Some(id.clone());
            if let Some(meta) = state.templates.iter().find(|t| t.id == *id) {
                state.status_message = format!("已选中模板：{}", meta.name);
            }
            true
        }
        TemplateStudioAction::ToggleFavorite(id) => {
            if let Some(meta) = state.templates.iter_mut().find(|t| t.id == *id) {
                meta.favorite = !meta.favorite;
                let msg = if meta.favorite {
                    format!("已收藏模板“{}”。", meta.name)
                } else {
                    format!("已取消收藏“{}”。", meta.name)
                };
                state.sort_templates();
                state.status_message = msg;
                return true;
            }
            false
        }
        TemplateStudioAction::TogglePinned(id) => {
            if let Some(meta) = state.templates.iter_mut().find(|t| t.id == *id) {
                meta.pinned = !meta.pinned;
                let msg = if meta.pinned {
                    format!("已置顶模板“{}”。", meta.name)
                } else {
                    format!("已取消置顶“{}”。", meta.name)
                };
                state.sort_templates();
                state.status_message = msg;
                return true;
            }
            false
        }
        TemplateStudioAction::SetDefaultStartup(id) => {
            state.default_startup_template_id = id.clone();
            state.sort_templates();
            state.status_message = match id {
                Some(target) => {
                    let name = state
                        .templates
                        .iter()
                        .find(|t| t.id == *target)
                        .map_or(target.as_str(), |t| t.name.as_str());
                    format!("已将“{name}”设为默认新建工程模板。")
                }
                None => "已取消默认新建工程模板设置。".to_owned(),
            };
            true
        }
        TemplateStudioAction::RequestCreateFromTemplate(id) => {
            state.selected_template_id = Some(id.clone());
            state.pending_create_template_id = Some(id.clone());
            state.status_message = "正在从所选模板创建新工程…".to_owned();
            true
        }
        TemplateStudioAction::RequestImportTemplate => {
            state.pending_import_request = true;
            state.status_message = "请选择要导入的工程模板文件…".to_owned();
            true
        }
        TemplateStudioAction::RequestExportSelectedTemplate => {
            state.pending_export_template_id = state.selected_template_id.clone();
            state.status_message = if state.pending_export_template_id.is_some() {
                "正在准备导出当前选中的模板文件…".to_owned()
            } else {
                "请先选择一个模板再执行导出。".to_owned()
            };
            true
        }
        TemplateStudioAction::WizardSelectGenre(genre) => {
            let keep_group = state.wizard_config.enable_group_buses;
            let keep_reverb = state.wizard_config.enable_reverb_send;
            let keep_delay = state.wizard_config.enable_delay_send;
            let keep_master = state.wizard_config.enable_master_protection_chain;
            let mut next = QuickStartWizardConfig::for_genre(*genre);
            next.enable_group_buses = keep_group;
            next.enable_reverb_send = keep_reverb;
            next.enable_delay_send = keep_delay;
            next.enable_master_protection_chain = keep_master;
            state.wizard_config = next;
            state.refresh_wizard_preview();
            state.status_message = format!("向导已切换曲风：{}", state.wizard_preview.genre_name);
            true
        }
        TemplateStudioAction::WizardAdjustBpmMilli(delta) => {
            let current = i64::from(state.wizard_config.bpm_milli);
            let next = (current + i64::from(*delta)).clamp(
                i64::from(MIN_WIZARD_BPM_MILLI),
                i64::from(MAX_WIZARD_BPM_MILLI),
            ) as u32;
            state.wizard_config.bpm_milli = next;
            state.refresh_wizard_preview();
            state.status_message = format!("向导速度已更新为 {}", format_bpm(next));
            true
        }
        TemplateStudioAction::WizardCycleTimeSignature => {
            let (next_num, next_den) = match (
                state.wizard_config.time_sig_numerator,
                state.wizard_config.time_sig_denominator,
            ) {
                (4, 4) => (3, 4),
                (3, 4) => (6, 8),
                (6, 8) => (5, 4),
                _ => (4, 4),
            };
            state.wizard_config.time_sig_numerator = next_num;
            state.wizard_config.time_sig_denominator = next_den;
            state.refresh_wizard_preview();
            state.status_message = format!("向导拍号已切换为 {next_num}/{next_den}");
            true
        }
        TemplateStudioAction::WizardCycleMusicalKey => {
            state.wizard_config.musical_key = state.wizard_config.musical_key.next();
            state.refresh_wizard_preview();
            state.status_message = format!(
                "向导调性已切换为 {}",
                state.wizard_config.musical_key.label()
            );
            true
        }
        TemplateStudioAction::WizardCycleMusicalScale => {
            state.wizard_config.musical_scale = state.wizard_config.musical_scale.next();
            state.refresh_wizard_preview();
            state.status_message = format!(
                "向导音阶已切换为 {}",
                state.wizard_config.musical_scale.label_zh()
            );
            true
        }
        TemplateStudioAction::WizardCycleLoudnessScenario => {
            state.wizard_config.loudness_scenario = state.wizard_config.loudness_scenario.next();
            state.refresh_wizard_preview();
            state.status_message = format!(
                "目标响度场景已切换为 {}",
                state.wizard_config.loudness_scenario.label_zh()
            );
            true
        }
        TemplateStudioAction::WizardToggleGroupBuses => {
            state.wizard_config.enable_group_buses = !state.wizard_config.enable_group_buses;
            state.refresh_wizard_preview();
            true
        }
        TemplateStudioAction::WizardToggleReverbSend => {
            state.wizard_config.enable_reverb_send = !state.wizard_config.enable_reverb_send;
            state.refresh_wizard_preview();
            true
        }
        TemplateStudioAction::WizardToggleDelaySend => {
            state.wizard_config.enable_delay_send = !state.wizard_config.enable_delay_send;
            state.refresh_wizard_preview();
            true
        }
        TemplateStudioAction::WizardToggleMasterChain => {
            state.wizard_config.enable_master_protection_chain =
                !state.wizard_config.enable_master_protection_chain;
            state.refresh_wizard_preview();
            true
        }
        TemplateStudioAction::WizardGenerateProject => {
            state.pending_wizard_generate = true;
            state.status_message =
                format!("正在生成定制工程“{}”…", state.wizard_config.project_name);
            true
        }
        TemplateStudioAction::SaveToggleClearMidiClips => {
            state.save_draft.options.clear_midi_clips = !state.save_draft.options.clear_midi_clips;
            true
        }
        TemplateStudioAction::SaveToggleClearAudioClips => {
            state.save_draft.options.clear_audio_clips =
                !state.save_draft.options.clear_audio_clips;
            true
        }
        TemplateStudioAction::SaveToggleResetPlayheadAndLoop => {
            state.save_draft.options.reset_playhead_and_loop =
                !state.save_draft.options.reset_playhead_and_loop;
            true
        }
        TemplateStudioAction::SaveTogglePreserveGroupBuses => {
            state.save_draft.options.preserve_group_buses =
                !state.save_draft.options.preserve_group_buses;
            true
        }
        TemplateStudioAction::SaveTogglePreserveSends => {
            state.save_draft.options.preserve_sends = !state.save_draft.options.preserve_sends;
            true
        }
        TemplateStudioAction::SaveTogglePreserveFxChains => {
            state.save_draft.options.preserve_fx_chains =
                !state.save_draft.options.preserve_fx_chains;
            true
        }
        TemplateStudioAction::SaveTogglePreserveColorsAndMetadata => {
            state.save_draft.options.preserve_colors_and_metadata =
                !state.save_draft.options.preserve_colors_and_metadata;
            true
        }
        TemplateStudioAction::RequestSaveCurrentAsTemplate => {
            state.pending_save_as_template = true;
            state.status_message = format!(
                "正在将当前工程脱敏保存为模板“{}”…",
                state.save_draft.template_name
            );
            true
        }
    }
}

fn build_builtin_metadata_snapshot() -> Vec<TemplateMetadata> {
    commercial_template_catalog()
        .iter()
        .map(|desc| TemplateMetadata {
            id: desc.id.as_str().to_owned(),
            name: desc.name.to_owned(),
            category: desc.category,
            description: desc.summary.to_owned(),
            author: "官方商业模板包".to_owned(),
            tags: desc.tags.iter().map(|t| (*t).to_owned()).collect(),
            bpm_milli: desc.default_bpm_milli,
            time_sig_numerator: desc.time_sig_numerator,
            time_sig_denominator: desc.time_sig_denominator,
            musical_key: desc.musical_key,
            musical_scale: desc.musical_scale,
            loudness_scenario: desc.loudness_scenario,
            track_count: desc.tracks.len(),
            group_bus_count: desc.group_buses.len(),
            return_bus_count: desc.return_buses.len(),
            has_master_fx: true,
            is_builtin: true,
            favorite: false,
            pinned: false,
            created_at_unix_secs: 0,
            updated_at_unix_secs: 0,
        })
        .collect()
}
