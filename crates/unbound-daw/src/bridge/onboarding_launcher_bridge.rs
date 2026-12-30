use std::collections::BTreeMap;

use thiserror::Error;
use unbound_daw_core::onboarding_journey_engine::{
    OnboardingJourneyEngine, OnboardingJourneyError, OnboardingJourneyState, OnboardingStepSpec,
    OnboardingTrackKind, ShortcutCategory, ShortcutCheatEntry, StepCompletionState,
    default_shortcut_cheatsheet, load_onboarding_state, reset_onboarding_in_extra_fields,
    save_onboarding_state, search_shortcut_cheatsheet,
};
use unbound_daw_core::project_template_foundry::{
    FactoryTemplateCatalog, InstantiatedTemplatePlan, ProjectTemplateCatalog, ProjectTemplateSpec,
    TemplateCategory, TemplateFoundryError, TemplateFoundryMetadata,
    instantiate_template_blueprint, load_template_metadata, save_template_metadata,
};
use unbound_daw_dsp::demo_project_bootstrap::{
    ALL_DEMO_PROJECT_IDS, DemoBootstrapError, DemoBootstrapSpec, DemoPresetMetadata, DemoProjectId,
    default_spec_for_demo, demo_preset_metadata,
};

use crate::views::onboarding_tour::{
    OnboardingMode, OnboardingTourEvent, OnboardingTourState, QuickStartChoice,
};

pub const DEFAULT_DEMO_SAMPLE_RATE_HZ: u32 = 48_000;
pub const ONBOARDING_DEFAULT_PROJECT_TITLE_ZH: &str = "新建未命名工程";
pub const COPY_FIRST_LAUNCH_OPEN_ZH: &str = "首次启动已开启引导启动台";
pub const COPY_FIRST_LAUNCH_RETURNING_ZH: &str = "欢迎回来，已保留您的启动台偏好";
pub const COPY_FIRST_LAUNCH_DIRECT_FILE_ZH: &str = "检测到命令行工程文件，已直接进入主工作台";
pub const COPY_FIRST_LAUNCH_DISMISSED_ZH: &str = "引导已永久关闭，可随时从帮助菜单重新开启";
pub const COPY_CHEATSHEET_OPENED_ZH: &str = "已呼出快捷键速查面板";
pub const COPY_CHEATSHEET_CLOSED_ZH: &str = "已关闭快捷键速查面板";
pub const COPY_JOURNEY_RESET_ZH: &str = "已重置全部新手引导进度";

#[derive(Debug, Error)]
pub enum OnboardingBridgeError {
    #[error("工程模板处理失败：{0}")]
    Template(#[from] TemplateFoundryError),
    #[error("新手引导状态异常：{0}")]
    Journey(#[from] OnboardingJourneyError),
    #[error("示范工程参数无效：{0}")]
    Demo(#[from] DemoBootstrapError),
    #[error("未找到指定工程模板：{template_id}")]
    TemplateNotFound { template_id: String },
    #[error("模板名称不能为空")]
    EmptyProjectTitle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LaunchpadRouteDecision {
    #[default]
    ShowLaunchpad,
    EnterWorkspaceDirect,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FirstLaunchDecision {
    pub route: LaunchpadRouteDecision,
    pub should_auto_start_tour: bool,
    pub is_first_launch: bool,
    pub reason_zh: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShortcutPlatformLayout {
    #[default]
    WindowsLinux,
    MacOs,
}

impl ShortcutPlatformLayout {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::WindowsLinux => "Windows / Linux",
            Self::MacOs => "macOS",
        }
    }

    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::WindowsLinux => Self::MacOs,
            Self::MacOs => Self::WindowsLinux,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheatSheetModalState {
    pub is_open: bool,
    pub active_category: Option<ShortcutCategory>,
    pub search_query: String,
    pub platform_layout: ShortcutPlatformLayout,
    pub total_entries: usize,
    pub last_status_zh: String,
}

impl Default for CheatSheetModalState {
    fn default() -> Self {
        Self {
            is_open: false,
            active_category: None,
            search_query: String::new(),
            platform_layout: ShortcutPlatformLayout::WindowsLinux,
            total_entries: 0,
            last_status_zh: COPY_CHEATSHEET_CLOSED_ZH.to_owned(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateCardSnapshot {
    pub template_id: String,
    pub title_zh: String,
    pub subtitle_zh: String,
    pub category: TemplateCategory,
    pub category_label_zh: &'static str,
    pub bpm_milli: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub track_count: usize,
    pub bus_count: usize,
    pub recommended_studio_tab: String,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoProjectCardSnapshot {
    pub demo_id: DemoProjectId,
    pub title_zh: &'static str,
    pub default_bpm_milli: u32,
    pub track_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnboardingProgressSnapshot {
    pub active_track: Option<OnboardingTrackKind>,
    pub active_step_id: Option<String>,
    pub active_step_title_zh: Option<String>,
    pub active_step_instruction_zh: Option<String>,
    pub active_step_shortcut_hint: Option<String>,
    pub active_track_ratio_bps: u16,
    pub completed_milestone_count: u32,
    pub show_launchpad_on_startup: bool,
    pub dismissed_forever: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShortcutDisplayItem {
    pub entry_id: String,
    pub category: ShortcutCategory,
    pub category_label_zh: &'static str,
    pub action_title_zh: String,
    pub description_zh: String,
    pub key_combo_label: String,
    pub context_scope_zh: String,
}

pub struct OnboardingBridge {
    journey: OnboardingJourneyEngine,
    template_meta: TemplateFoundryMetadata,
    cheatsheet_entries: Vec<ShortcutCheatEntry>,
    cheatsheet_modal: CheatSheetModalState,
    selected_template_id: Option<String>,
    selected_category: Option<TemplateCategory>,
    selected_demo_id: DemoProjectId,
    has_seen_persisted_state: bool,
    status_notice_zh: String,
}

impl Default for OnboardingBridge {
    fn default() -> Self {
        Self::new_default()
    }
}

impl OnboardingBridge {
    #[must_use]
    pub fn new_default() -> Self {
        let cheatsheet_entries = default_shortcut_cheatsheet();
        let total_entries = cheatsheet_entries.len();
        let catalog = FactoryTemplateCatalog::new();
        let selected_template_id = catalog
            .factory_templates()
            .first()
            .map(|spec| spec.template_id.clone());
        let mut cheatsheet_modal = CheatSheetModalState::default();
        cheatsheet_modal.total_entries = total_entries;
        Self {
            journey: OnboardingJourneyEngine::new_default(),
            template_meta: TemplateFoundryMetadata::default(),
            cheatsheet_entries,
            cheatsheet_modal,
            selected_template_id,
            selected_category: None,
            selected_demo_id: DemoProjectId::SynthwaveCityNight,
            has_seen_persisted_state: false,
            status_notice_zh: COPY_FIRST_LAUNCH_OPEN_ZH.to_owned(),
        }
    }

    pub fn from_extra_fields(
        extra_fields: &BTreeMap<String, serde_json::Value>,
    ) -> Result<Self, OnboardingBridgeError> {
        let mut bridge = Self::new_default();
        let loaded_journey = load_onboarding_state(extra_fields)?;
        let loaded_templates = load_template_metadata(extra_fields)?;
        if let Some(state) = loaded_journey {
            bridge.journey = OnboardingJourneyEngine::from_state(state)?;
            bridge.has_seen_persisted_state = true;
            bridge.status_notice_zh = COPY_FIRST_LAUNCH_RETURNING_ZH.to_owned();
        }
        if let Some(meta) = loaded_templates {
            if !meta.origin_template_id.is_empty() {
                bridge.selected_template_id = Some(meta.origin_template_id.clone());
            }
            bridge.template_meta = meta;
        }
        Ok(bridge)
    }

    pub fn save_to_extra_fields(
        &self,
        extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ) -> Result<(), OnboardingBridgeError> {
        save_onboarding_state(extra_fields, &self.journey.state)?;
        save_template_metadata(extra_fields, &self.template_meta)?;
        Ok(())
    }

    #[must_use]
    pub fn evaluate_first_launch(&self, has_cli_project_file: bool) -> FirstLaunchDecision {
        if has_cli_project_file {
            return FirstLaunchDecision {
                route: LaunchpadRouteDecision::EnterWorkspaceDirect,
                should_auto_start_tour: false,
                is_first_launch: !self.has_seen_persisted_state,
                reason_zh: COPY_FIRST_LAUNCH_DIRECT_FILE_ZH,
            };
        }
        if self.journey.state.dismissed_forever {
            return FirstLaunchDecision {
                route: if self.journey.state.show_launchpad_on_startup {
                    LaunchpadRouteDecision::ShowLaunchpad
                } else {
                    LaunchpadRouteDecision::EnterWorkspaceDirect
                },
                should_auto_start_tour: false,
                is_first_launch: false,
                reason_zh: COPY_FIRST_LAUNCH_DISMISSED_ZH,
            };
        }
        let is_first =
            !self.has_seen_persisted_state && self.journey.state.completed_milestone_count == 0;
        let route = if self.journey.state.show_launchpad_on_startup {
            LaunchpadRouteDecision::ShowLaunchpad
        } else {
            LaunchpadRouteDecision::EnterWorkspaceDirect
        };
        FirstLaunchDecision {
            route,
            should_auto_start_tour: is_first,
            is_first_launch: is_first,
            reason_zh: if is_first {
                COPY_FIRST_LAUNCH_OPEN_ZH
            } else {
                COPY_FIRST_LAUNCH_RETURNING_ZH
            },
        }
    }

    pub fn set_show_launchpad_on_startup(&mut self, show: bool) {
        self.journey.set_show_launchpad_on_startup(show);
        self.status_notice_zh = if show {
            "已设为下次启动显示启动台".to_owned()
        } else {
            "已设为下次启动直接进入主工作台".to_owned()
        };
    }

    pub fn set_template_category(&mut self, category: Option<TemplateCategory>) {
        self.selected_category = category;
    }

    #[must_use]
    pub fn list_template_cards(&self) -> Vec<TemplateCardSnapshot> {
        let catalog = FactoryTemplateCatalog::new();
        catalog
            .merged_templates(&self.template_meta)
            .into_iter()
            .filter(|spec| {
                self.selected_category
                    .is_none_or(|cat| spec.category == cat)
            })
            .map(|spec| TemplateCardSnapshot {
                pinned: self.template_meta.is_pinned(&spec.template_id),
                category_label_zh: spec.category.label_zh(),
                track_count: spec.tracks.len(),
                bus_count: spec.buses.len(),
                template_id: spec.template_id,
                title_zh: spec.title_zh,
                subtitle_zh: spec.subtitle_zh,
                category: spec.category,
                bpm_milli: spec.bpm_milli,
                time_sig_num: spec.time_sig_num,
                time_sig_den: spec.time_sig_den,
                recommended_studio_tab: spec.recommended_studio_tab,
            })
            .collect()
    }

    #[must_use]
    pub fn find_template_spec(&self, template_id: &str) -> Option<ProjectTemplateSpec> {
        if let Some(custom) = self.template_meta.custom_templates.get(template_id) {
            return Some(custom.clone());
        }
        FactoryTemplateCatalog::new().find_template(template_id)
    }

    pub fn toggle_pin_template(
        &mut self,
        template_id: &str,
    ) -> Result<bool, OnboardingBridgeError> {
        if self.find_template_spec(template_id).is_none() {
            return Err(OnboardingBridgeError::TemplateNotFound {
                template_id: template_id.to_owned(),
            });
        }
        let pinned = self.template_meta.toggle_pin(template_id)?;
        self.status_notice_zh = if pinned {
            "已置顶所选工程模板".to_owned()
        } else {
            "已取消置顶工程模板".to_owned()
        };
        Ok(pinned)
    }

    pub fn load_template(
        &mut self,
        template_id: &str,
        project_title_zh: &str,
    ) -> Result<InstantiatedTemplatePlan, OnboardingBridgeError> {
        let trimmed_title = project_title_zh.trim();
        if trimmed_title.is_empty() {
            return Err(OnboardingBridgeError::EmptyProjectTitle);
        }
        let spec = self.find_template_spec(template_id).ok_or_else(|| {
            OnboardingBridgeError::TemplateNotFound {
                template_id: template_id.to_owned(),
            }
        })?;
        let plan = instantiate_template_blueprint(&spec, trimmed_title)?;
        self.selected_template_id = Some(spec.template_id.clone());
        self.template_meta.origin_template_id = spec.template_id.clone();
        self.template_meta.created_from_demo = false;
        self.status_notice_zh = format!("已载入模板：{}", spec.title_zh);
        Ok(plan)
    }

    pub fn save_custom_template(
        &mut self,
        spec: ProjectTemplateSpec,
    ) -> Result<(), OnboardingBridgeError> {
        let title = spec.title_zh.clone();
        self.template_meta.save_custom_template(spec)?;
        self.status_notice_zh = format!("已保存自定义模板：{title}");
        Ok(())
    }

    #[must_use]
    pub fn list_demo_cards(&self) -> Vec<DemoProjectCardSnapshot> {
        ALL_DEMO_PROJECT_IDS
            .iter()
            .copied()
            .map(|demo_id| {
                let meta: DemoPresetMetadata = demo_preset_metadata(demo_id);
                DemoProjectCardSnapshot {
                    demo_id,
                    title_zh: meta.title_zh,
                    default_bpm_milli: meta.default_bpm_milli,
                    track_count: meta.track_count,
                }
            })
            .collect()
    }

    pub fn select_demo_project(
        &mut self,
        demo_id: DemoProjectId,
    ) -> Result<DemoBootstrapSpec, OnboardingBridgeError> {
        let spec = default_spec_for_demo(demo_id, DEFAULT_DEMO_SAMPLE_RATE_HZ);
        let meta = demo_preset_metadata(demo_id);
        self.selected_demo_id = demo_id;
        self.template_meta.created_from_demo = true;
        self.journey.report_user_event("demo_project_opened");
        self.status_notice_zh = format!("已载入示范工程：{}", meta.title_zh);
        Ok(spec)
    }

    pub fn start_onboarding_track(
        &mut self,
        track: OnboardingTrackKind,
    ) -> Option<&OnboardingStepSpec> {
        self.status_notice_zh = format!("已开启引导路径：{}", track.label_zh());
        self.journey.start_track(track)
    }

    pub fn report_user_event(&mut self, trigger_event_key: &str) -> Vec<String> {
        let completed = self.journey.report_user_event(trigger_event_key);
        if !completed.is_empty() {
            self.status_notice_zh = format!("已完成 {} 个引导步骤", completed.len());
        }
        completed
    }

    pub fn skip_active_step(&mut self) -> Option<&OnboardingStepSpec> {
        let next = self.journey.skip_active_step();
        self.status_notice_zh = if next.is_some() {
            "已跳过当前步骤并进入下一步".to_owned()
        } else {
            "当前引导路径已结束".to_owned()
        };
        next
    }

    pub fn dismiss_onboarding_forever(&mut self) {
        self.journey.dismiss_forever();
        self.status_notice_zh = COPY_FIRST_LAUNCH_DISMISSED_ZH.to_owned();
    }

    pub fn reset_onboarding(
        &mut self,
        extra_fields: &mut BTreeMap<String, serde_json::Value>,
    ) -> Result<(), OnboardingBridgeError> {
        let fresh = reset_onboarding_in_extra_fields(extra_fields)?;
        self.journey = OnboardingJourneyEngine::from_state(fresh)?;
        self.has_seen_persisted_state = false;
        self.status_notice_zh = COPY_JOURNEY_RESET_ZH.to_owned();
        Ok(())
    }

    #[must_use]
    pub fn progress_snapshot(&self) -> OnboardingProgressSnapshot {
        let active_step = self.journey.active_step();
        let active_track_ratio_bps = self
            .journey
            .state
            .active_track
            .map_or(0, |track| self.journey.completion_ratio_bps(track));
        OnboardingProgressSnapshot {
            active_track: self.journey.state.active_track,
            active_step_id: active_step.map(|spec| spec.step_id.clone()),
            active_step_title_zh: active_step.map(|spec| spec.title_zh.clone()),
            active_step_instruction_zh: active_step.map(|spec| spec.instruction_zh.clone()),
            active_step_shortcut_hint: active_step.map(|spec| spec.shortcut_hint.clone()),
            active_track_ratio_bps,
            completed_milestone_count: self.journey.state.completed_milestone_count,
            show_launchpad_on_startup: self.journey.state.show_launchpad_on_startup,
            dismissed_forever: self.journey.state.dismissed_forever,
        }
    }

    #[must_use]
    pub fn step_state(&self, step_id: &str) -> Option<StepCompletionState> {
        self.journey.step_state(step_id)
    }

    pub fn open_cheatsheet(&mut self) {
        self.cheatsheet_modal.is_open = true;
        self.cheatsheet_modal.last_status_zh = COPY_CHEATSHEET_OPENED_ZH.to_owned();
        self.status_notice_zh = COPY_CHEATSHEET_OPENED_ZH.to_owned();
    }

    pub fn close_cheatsheet(&mut self) {
        self.cheatsheet_modal.is_open = false;
        self.cheatsheet_modal.last_status_zh = COPY_CHEATSHEET_CLOSED_ZH.to_owned();
        self.status_notice_zh = COPY_CHEATSHEET_CLOSED_ZH.to_owned();
    }

    pub fn toggle_cheatsheet(&mut self) -> bool {
        if self.cheatsheet_modal.is_open {
            self.close_cheatsheet();
        } else {
            self.open_cheatsheet();
        }
        self.cheatsheet_modal.is_open
    }

    pub fn set_cheatsheet_category(&mut self, category: Option<ShortcutCategory>) {
        self.cheatsheet_modal.active_category = category;
    }

    pub fn set_cheatsheet_query(&mut self, query: impl Into<String>) {
        self.cheatsheet_modal.search_query = query.into();
    }

    pub fn toggle_shortcut_platform(&mut self) -> ShortcutPlatformLayout {
        let next = self.cheatsheet_modal.platform_layout.toggle();
        self.cheatsheet_modal.platform_layout = next;
        self.status_notice_zh = format!("已切换键位显示平台：{}", next.label_zh());
        next
    }

    #[must_use]
    pub fn query_cheatsheet_items(&self) -> Vec<ShortcutDisplayItem> {
        search_shortcut_cheatsheet(
            &self.cheatsheet_entries,
            self.cheatsheet_modal.active_category,
            &self.cheatsheet_modal.search_query,
        )
        .into_iter()
        .map(|entry| ShortcutDisplayItem {
            entry_id: entry.entry_id.clone(),
            category: entry.category,
            category_label_zh: entry.category.label_zh(),
            action_title_zh: entry.action_title_zh.clone(),
            description_zh: entry.description_zh.clone(),
            key_combo_label: match self.cheatsheet_modal.platform_layout {
                ShortcutPlatformLayout::WindowsLinux => entry.key_combo_win_linux.clone(),
                ShortcutPlatformLayout::MacOs => entry.key_combo_macos.clone(),
            },
            context_scope_zh: entry.context_scope_zh.clone(),
        })
        .collect()
    }

    pub fn sync_from_tour_events(
        &mut self,
        tour_state: &mut OnboardingTourState,
    ) -> Result<Vec<String>, OnboardingBridgeError> {
        let events = tour_state.drain_events();
        let mut completed_steps = Vec::new();
        for event in events {
            match event {
                OnboardingTourEvent::RequestQuickStart(choice) => match choice {
                    QuickStartChoice::LoadDemoNeonNightDrive => {
                        let _ = self.select_demo_project(DemoProjectId::SynthwaveCityNight)?;
                    }
                    QuickStartChoice::LoadDemoMorningRainLofi => {
                        let _ = self.select_demo_project(DemoProjectId::LoFiStudyGroove)?;
                    }
                    QuickStartChoice::CreateBlankProject => {
                        let _ = self
                            .load_template("blank-minimal", ONBOARDING_DEFAULT_PROJECT_TITLE_ZH)?;
                    }
                    QuickStartChoice::OpenTemplateBeat => {
                        let _ = self
                            .load_template("edm-pulse-12", ONBOARDING_DEFAULT_PROJECT_TITLE_ZH)?;
                    }
                },
                OnboardingTourEvent::TourDismissed => {
                    self.dismiss_onboarding_forever();
                }
                OnboardingTourEvent::TourReplayed => {
                    self.journey.reset_progress();
                    let _ = self
                        .journey
                        .start_track(OnboardingTrackKind::FirstSound5Min);
                    self.status_notice_zh = COPY_JOURNEY_RESET_ZH.to_owned();
                }
                OnboardingTourEvent::RequestAudioDeviceProbe
                | OnboardingTourEvent::RequestPlayTestTone => {
                    completed_steps.extend(self.journey.report_user_event("audio_check_passed"));
                }
                OnboardingTourEvent::StepAdvanced { .. }
                | OnboardingTourEvent::TourCompleted(_) => {
                    if tour_state.mode() == OnboardingMode::Completed {
                        completed_steps.push("tour_completed".to_owned());
                    }
                }
            }
        }
        Ok(completed_steps)
    }

    #[must_use]
    pub fn journey_state(&self) -> &OnboardingJourneyState {
        &self.journey.state
    }

    #[must_use]
    pub fn template_metadata(&self) -> &TemplateFoundryMetadata {
        &self.template_meta
    }

    #[must_use]
    pub fn cheatsheet_modal(&self) -> &CheatSheetModalState {
        &self.cheatsheet_modal
    }

    #[must_use]
    pub fn selected_template_id(&self) -> Option<&str> {
        self.selected_template_id.as_deref()
    }

    #[must_use]
    pub fn selected_demo_id(&self) -> DemoProjectId {
        self.selected_demo_id
    }

    #[must_use]
    pub fn status_notice_zh(&self) -> &str {
        &self.status_notice_zh
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::onboarding_tour::OnboardingTourAction;
    use unbound_ui::theme::ThemeKind;

    #[test]
    fn first_launch_opens_launchpad_and_auto_starts_tour() {
        let bridge = OnboardingBridge::new_default();
        let decision = bridge.evaluate_first_launch(false);
        assert_eq!(decision.route, LaunchpadRouteDecision::ShowLaunchpad);
        assert!(decision.should_auto_start_tour);
        assert!(decision.is_first_launch);
        assert_eq!(decision.reason_zh, COPY_FIRST_LAUNCH_OPEN_ZH);
    }

    #[test]
    fn cli_project_file_bypasses_launchpad_and_tour() {
        let bridge = OnboardingBridge::new_default();
        let decision = bridge.evaluate_first_launch(true);
        assert_eq!(decision.route, LaunchpadRouteDecision::EnterWorkspaceDirect);
        assert!(!decision.should_auto_start_tour);
        assert_eq!(decision.reason_zh, COPY_FIRST_LAUNCH_DIRECT_FILE_ZH);
    }

    #[test]
    fn dismissed_state_disables_auto_tour_but_respects_launchpad_toggle() {
        let mut bridge = OnboardingBridge::new_default();
        bridge.dismiss_onboarding_forever();
        let with_launchpad = bridge.evaluate_first_launch(false);
        assert_eq!(with_launchpad.route, LaunchpadRouteDecision::ShowLaunchpad);
        assert!(!with_launchpad.should_auto_start_tour);
        assert_eq!(with_launchpad.reason_zh, COPY_FIRST_LAUNCH_DISMISSED_ZH);

        bridge.set_show_launchpad_on_startup(false);
        let direct = bridge.evaluate_first_launch(false);
        assert_eq!(direct.route, LaunchpadRouteDecision::EnterWorkspaceDirect);
        assert!(!direct.should_auto_start_tour);
    }

    #[test]
    fn template_catalog_filter_and_load_work_with_chinese_metadata() {
        let mut bridge = OnboardingBridge::new_default();
        let all_cards = bridge.list_template_cards();
        assert!(all_cards.len() >= 10);

        bridge.set_template_category(Some(TemplateCategory::MasteringSuite));
        let mastering_cards = bridge.list_template_cards();
        assert!(!mastering_cards.is_empty());
        assert!(
            mastering_cards
                .iter()
                .all(|card| card.category == TemplateCategory::MasteringSuite)
        );

        let result = bridge.load_template("mastering-loudness-4", "我的母带交付");
        assert!(result.is_ok());
        if let Ok(plan) = result {
            assert_eq!(plan.project_title_zh, "我的母带交付");
            assert_eq!(plan.template_id, "mastering-loudness-4");
            assert!(!plan.tracks.is_empty());
        }
        assert_eq!(bridge.selected_template_id(), Some("mastering-loudness-4"));
    }

    #[test]
    fn load_template_rejects_empty_title_and_unknown_id() {
        let mut bridge = OnboardingBridge::new_default();
        assert!(matches!(
            bridge.load_template("blank-minimal", "   "),
            Err(OnboardingBridgeError::EmptyProjectTitle)
        ));
        assert!(matches!(
            bridge.load_template("missing-template", "测试工程"),
            Err(OnboardingBridgeError::TemplateNotFound { .. })
        ));
    }

    #[test]
    fn pin_template_toggles_and_sorts_first() {
        let mut bridge = OnboardingBridge::new_default();
        let pinned = bridge.toggle_pin_template("pop-songwriting-8");
        assert!(matches!(pinned, Ok(true)));
        let cards = bridge.list_template_cards();
        assert_eq!(
            cards.first().map(|card| card.template_id.as_str()),
            Some("pop-songwriting-8")
        );
        let unpinned = bridge.toggle_pin_template("pop-songwriting-8");
        assert!(matches!(unpinned, Ok(false)));
    }

    #[test]
    fn journey_track_advances_idempotently_and_supports_skip() {
        let mut bridge = OnboardingBridge::new_default();
        let first_step = bridge.start_onboarding_track(OnboardingTrackKind::FirstSound5Min);
        assert!(first_step.is_some());
        let first_event = first_step
            .map(|step| step.trigger_event_key.clone())
            .unwrap_or_default();
        let first_id = first_step
            .map(|step| step.step_id.clone())
            .unwrap_or_default();

        let completed_once = bridge.report_user_event(&first_event);
        assert_eq!(completed_once, vec![first_id.clone()]);
        let completed_twice = bridge.report_user_event(&first_event);
        assert!(completed_twice.is_empty());
        assert_eq!(
            bridge.step_state(&first_id),
            Some(StepCompletionState::Completed)
        );

        let before = bridge.progress_snapshot();
        assert_eq!(before.completed_milestone_count, 1);
        assert!(before.active_track_ratio_bps > 0);

        let skipped_next = bridge.skip_active_step();
        assert!(skipped_next.is_some());
        if let Some(prev_id) = before.active_step_id {
            assert_eq!(
                bridge.step_state(&prev_id),
                Some(StepCompletionState::Skipped)
            );
        }
    }

    #[test]
    fn cheatsheet_modal_toggle_filter_search_and_platform_switch() {
        let mut bridge = OnboardingBridge::new_default();
        assert!(!bridge.cheatsheet_modal().is_open);
        assert!(bridge.toggle_cheatsheet());
        assert!(bridge.cheatsheet_modal().is_open);
        assert!(bridge.cheatsheet_modal().total_entries >= 40);

        bridge.set_cheatsheet_category(Some(ShortcutCategory::Transport));
        bridge.set_cheatsheet_query("Space");
        let win_items = bridge.query_cheatsheet_items();
        assert!(!win_items.is_empty());
        assert!(
            win_items
                .iter()
                .all(|item| item.category == ShortcutCategory::Transport)
        );

        assert_eq!(
            bridge.toggle_shortcut_platform(),
            ShortcutPlatformLayout::MacOs
        );
        bridge.set_cheatsheet_category(None);
        bridge.set_cheatsheet_query("撤销");
        let mac_items = bridge.query_cheatsheet_items();
        assert!(!mac_items.is_empty());
        assert!(!bridge.toggle_cheatsheet());
    }

    #[test]
    fn persistence_roundtrip_and_reset_work_via_extra_fields() {
        let mut bridge = OnboardingBridge::new_default();
        let _ = bridge.toggle_pin_template("edm-pulse-12");
        bridge.set_show_launchpad_on_startup(false);
        let _ = bridge.start_onboarding_track(OnboardingTrackKind::FirstSound5Min);
        let _ = bridge.report_user_event("demo_project_opened");

        let mut extra_fields = BTreeMap::new();
        assert!(bridge.save_to_extra_fields(&mut extra_fields).is_ok());

        let restored_result = OnboardingBridge::from_extra_fields(&extra_fields);
        assert!(restored_result.is_ok());
        if let Ok(mut restored) = restored_result {
            assert!(!restored.journey_state().show_launchpad_on_startup);
            assert!(restored.template_metadata().is_pinned("edm-pulse-12"));
            assert_eq!(restored.journey_state().completed_milestone_count, 1);

            let decision = restored.evaluate_first_launch(false);
            assert!(!decision.is_first_launch);

            assert!(restored.reset_onboarding(&mut extra_fields).is_ok());
            assert_eq!(restored.journey_state().completed_milestone_count, 0);
            assert!(restored.journey_state().show_launchpad_on_startup);
        }
    }

    #[test]
    fn sync_from_tour_events_loads_demo_and_handles_dismiss() {
        let mut bridge = OnboardingBridge::new_default();
        let mut tour_state = OnboardingTourState::new(ThemeKind::Dark);
        let _ = bridge.start_onboarding_track(OnboardingTrackKind::FirstSound5Min);

        assert!(
            tour_state.apply_action(OnboardingTourAction::SelectQuickStart(
                QuickStartChoice::LoadDemoMorningRainLofi
            ))
        );
        assert!(bridge.sync_from_tour_events(&mut tour_state).is_ok());
        assert_eq!(bridge.selected_demo_id(), DemoProjectId::LoFiStudyGroove);
        assert!(bridge.template_metadata().created_from_demo);
        assert_eq!(
            bridge.step_state("first_sound_01_open_demo"),
            Some(StepCompletionState::Completed)
        );

        assert!(tour_state.apply_action(OnboardingTourAction::Dismiss));
        assert!(bridge.sync_from_tour_events(&mut tour_state).is_ok());
        assert!(bridge.journey_state().dismissed_forever);
    }

    #[test]
    fn demo_cards_expose_all_builtin_demos() {
        let bridge = OnboardingBridge::new_default();
        let cards = bridge.list_demo_cards();
        assert_eq!(cards.len(), ALL_DEMO_PROJECT_IDS.len());
        assert!(cards.iter().all(|card| !card.title_zh.is_empty()));
        assert!(cards.iter().all(|card| card.track_count > 0));
    }
}
