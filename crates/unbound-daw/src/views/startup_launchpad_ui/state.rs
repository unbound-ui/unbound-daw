use std::collections::BTreeSet;

use crate::views::startup_launchpad_ui::copy::{
    COPY_CATEGORY_ALL, COPY_CATEGORY_BLANK, COPY_CATEGORY_ELECTRONIC, COPY_CATEGORY_FILM,
    COPY_CATEGORY_LIVE, COPY_CATEGORY_MASTERING, COPY_CATEGORY_POP, COPY_CATEGORY_VOCAL,
    COPY_NAV_DEMOS, COPY_NAV_ONBOARDING, COPY_NAV_RECENT, COPY_NAV_TEMPLATES,
    COPY_ONBOARDING_TRACK_ARRANGEMENT, COPY_ONBOARDING_TRACK_EXPORT,
    COPY_ONBOARDING_TRACK_FIRST_SOUND, COPY_ONBOARDING_TRACK_MIXING,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const STARTUP_LAUNCHPAD_MAX_PRIMITIVES: usize = 1150;
pub const MAX_VISIBLE_GALLERY_CARDS: usize = 12;
pub const MAX_DETAIL_TRACK_PREVIEW_ROWS: usize = 8;
pub const DEMO_WAVEFORM_BAR_COUNT: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum LaunchpadNavSection {
    RecentProjects,
    #[default]
    TemplateFoundry,
    DemoProjects,
    QuickOnboarding,
}

impl LaunchpadNavSection {
    pub const ALL: [Self; 4] = [
        Self::RecentProjects,
        Self::TemplateFoundry,
        Self::DemoProjects,
        Self::QuickOnboarding,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::RecentProjects => COPY_NAV_RECENT,
            Self::TemplateFoundry => COPY_NAV_TEMPLATES,
            Self::DemoProjects => COPY_NAV_DEMOS,
            Self::QuickOnboarding => COPY_NAV_ONBOARDING,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TemplateCategoryFilter {
    #[default]
    All,
    ElectronicArrangement,
    PopSongwriting,
    VocalRecordingMix,
    FilmScoring,
    MasteringSuite,
    LivePerformance,
    BlankMinimal,
}

impl TemplateCategoryFilter {
    pub const ALL: [Self; 8] = [
        Self::All,
        Self::ElectronicArrangement,
        Self::PopSongwriting,
        Self::VocalRecordingMix,
        Self::FilmScoring,
        Self::MasteringSuite,
        Self::LivePerformance,
        Self::BlankMinimal,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::All => COPY_CATEGORY_ALL,
            Self::ElectronicArrangement => COPY_CATEGORY_ELECTRONIC,
            Self::PopSongwriting => COPY_CATEGORY_POP,
            Self::VocalRecordingMix => COPY_CATEGORY_VOCAL,
            Self::FilmScoring => COPY_CATEGORY_FILM,
            Self::MasteringSuite => COPY_CATEGORY_MASTERING,
            Self::LivePerformance => COPY_CATEGORY_LIVE,
            Self::BlankMinimal => COPY_CATEGORY_BLANK,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TemplateTrackPreviewVm {
    pub track_index: u16,
    pub title_zh: String,
    pub role_tag_zh: String,
    pub color_slot: u8,
    pub default_gain_db: f32,
    pub bus_name_zh: String,
    pub armed_for_record: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateBusPreviewVm {
    pub bus_index: u8,
    pub title_zh: String,
    pub routed_track_count: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TemplateCardVm {
    pub template_id: String,
    pub title_zh: String,
    pub subtitle_zh: String,
    pub category: TemplateCategoryFilter,
    pub bpm_milli: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub key_signature_zh: String,
    pub estimated_bars: u16,
    pub total_track_count: usize,
    pub recommended_studio_tab_zh: String,
    pub accent_slot: u8,
    pub tracks: Vec<TemplateTrackPreviewVm>,
    pub buses: Vec<TemplateBusPreviewVm>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DemoTrackPreviewVm {
    pub track_index: u16,
    pub title_zh: String,
    pub role_tag_zh: String,
    pub color_slot: u8,
    pub active_notes: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DemoProjectCardVm {
    pub demo_id: String,
    pub title_zh: String,
    pub subtitle_zh: String,
    pub bpm_milli: u32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub total_bars: u16,
    pub recommended_studio_tab_zh: String,
    pub accent_slot: u8,
    pub tracks: Vec<DemoTrackPreviewVm>,
    pub waveform_bars: [f32; DEMO_WAVEFORM_BAR_COUNT],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentProjectCardVm {
    pub project_id: String,
    pub title_zh: String,
    pub subtitle_zh: String,
    pub bpm_milli: u32,
    pub track_count: usize,
    pub last_opened_zh: String,
    pub recommended_studio_tab_zh: String,
    pub accent_slot: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OnboardingTrackPreviewVm {
    pub track_id: String,
    pub title_zh: String,
    pub subtitle_zh: String,
    pub step_count: u8,
    pub completed_steps: u8,
    pub accent_slot: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DemoBootstrapStage {
    #[default]
    Idle,
    Synthesizing,
    Verifying,
    Ready,
    Playing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DemoBootstrapProgressState {
    pub active_demo_id: Option<String>,
    pub stage: DemoBootstrapStage,
    pub progress_percent: u8,
    pub audition_playing: bool,
    pub playhead_norm: f32,
}

impl Default for DemoBootstrapProgressState {
    fn default() -> Self {
        Self {
            active_demo_id: Some("demo_synthwave_city_night".to_string()),
            stage: DemoBootstrapStage::Idle,
            progress_percent: 0,
            audition_playing: false,
            playhead_norm: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum StartupLaunchpadAction {
    SetTheme(DawThemeId),
    SelectNavSection(LaunchpadNavSection),
    SelectCategory(TemplateCategoryFilter),
    SetSearchQuery(String),
    ClearSearchQuery,
    SelectCard(String),
    TogglePinTemplate(String),
    ToggleShowOnStartup,
    CreateProjectFromTemplate(String),
    OpenRecentProject(String),
    StartDemoBootstrap(String),
    UpdateDemoBootstrapProgress {
        demo_id: String,
        stage: DemoBootstrapStage,
        progress_percent: u8,
        playhead_norm: f32,
    },
    ToggleDemoAudition(String),
    StartOnboardingTrack(String),
    DismissLaunchpad,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupLaunchpadCommand {
    InstantiateTemplate { template_id: String },
    OpenRecentProject { project_id: String },
    BootstrapDemoProject { demo_id: String },
    StartDemoAudition { demo_id: String },
    StopDemoAudition { demo_id: String },
    StartOnboardingTrack { track_id: String },
    SetShowOnStartup { enabled: bool },
    DismissLaunchpad,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartupLaunchpadState {
    pub theme_id: DawThemeId,
    pub active_nav: LaunchpadNavSection,
    pub active_category: TemplateCategoryFilter,
    pub search_query: String,
    pub show_launchpad_on_startup: bool,
    pub selected_card_id: String,
    pub pinned_template_ids: BTreeSet<String>,
    pub templates: Vec<TemplateCardVm>,
    pub demos: Vec<DemoProjectCardVm>,
    pub recents: Vec<RecentProjectCardVm>,
    pub onboarding_tracks: Vec<OnboardingTrackPreviewVm>,
    pub demo_bootstrap: DemoBootstrapProgressState,
    pub pending_commands: Vec<StartupLaunchpadCommand>,
}

impl Default for StartupLaunchpadState {
    fn default() -> Self {
        let templates = build_default_template_catalog();
        let selected_card_id = templates
            .first()
            .map(|t| t.template_id.clone())
            .unwrap_or_default();
        let mut pinned_template_ids = BTreeSet::new();
        pinned_template_ids.insert("tpl_pop_songwriting_8".to_string());
        pinned_template_ids.insert("tpl_electronic_pulse_12".to_string());
        Self {
            theme_id: DawThemeId::Dark,
            active_nav: LaunchpadNavSection::TemplateFoundry,
            active_category: TemplateCategoryFilter::All,
            search_query: String::new(),
            show_launchpad_on_startup: true,
            selected_card_id,
            pinned_template_ids,
            templates,
            demos: build_default_demo_catalog(),
            recents: build_default_recent_projects(),
            onboarding_tracks: build_default_onboarding_tracks(),
            demo_bootstrap: DemoBootstrapProgressState::default(),
            pending_commands: Vec::new(),
        }
    }
}

impl StartupLaunchpadState {
    #[must_use]
    pub fn with_theme(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn full_load_benchmark_state(theme_id: DawThemeId) -> Self {
        let mut state = Self::with_theme(theme_id);
        state.active_nav = LaunchpadNavSection::TemplateFoundry;
        state.active_category = TemplateCategoryFilter::All;
        state.selected_card_id = "tpl_electronic_pulse_12".to_string();
        state.demo_bootstrap = DemoBootstrapProgressState {
            active_demo_id: Some("demo_synthwave_city_night".to_string()),
            stage: DemoBootstrapStage::Playing,
            progress_percent: 100,
            audition_playing: true,
            playhead_norm: 0.42,
        };
        state
    }

    #[must_use]
    pub fn filtered_templates(&self) -> Vec<&TemplateCardVm> {
        let needle = self.search_query.trim().to_lowercase();
        let mut matched: Vec<&TemplateCardVm> = self
            .templates
            .iter()
            .filter(|tpl| {
                let category_ok = self.active_category == TemplateCategoryFilter::All
                    || tpl.category == self.active_category;
                if !category_ok {
                    return false;
                }
                if needle.is_empty() {
                    return true;
                }
                tpl.title_zh.to_lowercase().contains(&needle)
                    || tpl.subtitle_zh.to_lowercase().contains(&needle)
                    || tpl
                        .recommended_studio_tab_zh
                        .to_lowercase()
                        .contains(&needle)
                    || tpl.category.label_zh().to_lowercase().contains(&needle)
            })
            .collect();
        matched.sort_by(|a, b| {
            let a_pinned = self.pinned_template_ids.contains(&a.template_id);
            let b_pinned = self.pinned_template_ids.contains(&b.template_id);
            b_pinned
                .cmp(&a_pinned)
                .then_with(|| a.template_id.cmp(&b.template_id))
        });
        matched
    }

    #[must_use]
    pub fn filtered_demos(&self) -> Vec<&DemoProjectCardVm> {
        let needle = self.search_query.trim().to_lowercase();
        self.demos
            .iter()
            .filter(|demo| {
                if needle.is_empty() {
                    return true;
                }
                demo.title_zh.to_lowercase().contains(&needle)
                    || demo.subtitle_zh.to_lowercase().contains(&needle)
                    || demo
                        .recommended_studio_tab_zh
                        .to_lowercase()
                        .contains(&needle)
            })
            .collect()
    }

    #[must_use]
    pub fn filtered_recents(&self) -> Vec<&RecentProjectCardVm> {
        let needle = self.search_query.trim().to_lowercase();
        self.recents
            .iter()
            .filter(|recent| {
                if needle.is_empty() {
                    return true;
                }
                recent.title_zh.to_lowercase().contains(&needle)
                    || recent.subtitle_zh.to_lowercase().contains(&needle)
            })
            .collect()
    }

    #[must_use]
    pub fn selected_template(&self) -> Option<&TemplateCardVm> {
        self.templates
            .iter()
            .find(|tpl| tpl.template_id == self.selected_card_id)
            .or_else(|| self.filtered_templates().into_iter().next())
    }

    #[must_use]
    pub fn selected_demo(&self) -> Option<&DemoProjectCardVm> {
        self.demos
            .iter()
            .find(|demo| demo.demo_id == self.selected_card_id)
            .or_else(|| {
                self.demo_bootstrap
                    .active_demo_id
                    .as_deref()
                    .and_then(|id| self.demos.iter().find(|demo| demo.demo_id == id))
            })
            .or_else(|| self.demos.first())
    }

    #[must_use]
    pub fn selected_recent(&self) -> Option<&RecentProjectCardVm> {
        self.recents
            .iter()
            .find(|recent| recent.project_id == self.selected_card_id)
            .or_else(|| self.recents.first())
    }

    #[must_use]
    pub fn is_template_pinned(&self, template_id: &str) -> bool {
        self.pinned_template_ids.contains(template_id)
    }

    pub fn drain_commands(&mut self) -> Vec<StartupLaunchpadCommand> {
        std::mem::take(&mut self.pending_commands)
    }

    pub fn apply_action(&mut self, action: StartupLaunchpadAction) {
        match action {
            StartupLaunchpadAction::SetTheme(theme_id) => {
                self.theme_id = theme_id;
            }
            StartupLaunchpadAction::SelectNavSection(section) => {
                self.active_nav = section;
                match section {
                    LaunchpadNavSection::TemplateFoundry => {
                        let first_id = self
                            .filtered_templates()
                            .first()
                            .map(|tpl| tpl.template_id.clone());
                        if let Some(first_id) = first_id {
                            self.selected_card_id = first_id;
                        }
                    }
                    LaunchpadNavSection::DemoProjects => {
                        let first_id = self
                            .filtered_demos()
                            .first()
                            .map(|demo| demo.demo_id.clone());
                        if let Some(first_id) = first_id {
                            self.selected_card_id = first_id.clone();
                            self.demo_bootstrap.active_demo_id = Some(first_id);
                        }
                    }
                    LaunchpadNavSection::RecentProjects => {
                        let first_id = self
                            .filtered_recents()
                            .first()
                            .map(|recent| recent.project_id.clone());
                        if let Some(first_id) = first_id {
                            self.selected_card_id = first_id;
                        }
                    }
                    LaunchpadNavSection::QuickOnboarding => {}
                }
            }
            StartupLaunchpadAction::SelectCategory(category) => {
                self.active_nav = LaunchpadNavSection::TemplateFoundry;
                self.active_category = category;
                let first_id = self
                    .filtered_templates()
                    .first()
                    .map(|tpl| tpl.template_id.clone());
                if let Some(first_id) = first_id {
                    self.selected_card_id = first_id;
                }
            }
            StartupLaunchpadAction::SetSearchQuery(query) => {
                self.search_query = query;
                if self.active_nav == LaunchpadNavSection::TemplateFoundry {
                    let first_id = self
                        .filtered_templates()
                        .first()
                        .map(|tpl| tpl.template_id.clone());
                    if let Some(first_id) = first_id {
                        self.selected_card_id = first_id;
                    }
                }
            }
            StartupLaunchpadAction::ClearSearchQuery => {
                self.search_query.clear();
            }
            StartupLaunchpadAction::SelectCard(card_id) => {
                self.selected_card_id = card_id.clone();
                if self.demos.iter().any(|demo| demo.demo_id == card_id) {
                    self.demo_bootstrap.active_demo_id = Some(card_id);
                }
            }
            StartupLaunchpadAction::TogglePinTemplate(template_id) => {
                if !self.pinned_template_ids.remove(&template_id) {
                    self.pinned_template_ids.insert(template_id);
                }
            }
            StartupLaunchpadAction::ToggleShowOnStartup => {
                self.show_launchpad_on_startup = !self.show_launchpad_on_startup;
                self.pending_commands
                    .push(StartupLaunchpadCommand::SetShowOnStartup {
                        enabled: self.show_launchpad_on_startup,
                    });
            }
            StartupLaunchpadAction::CreateProjectFromTemplate(template_id) => {
                self.selected_card_id = template_id.clone();
                self.pending_commands
                    .push(StartupLaunchpadCommand::InstantiateTemplate { template_id });
            }
            StartupLaunchpadAction::OpenRecentProject(project_id) => {
                self.selected_card_id = project_id.clone();
                self.pending_commands
                    .push(StartupLaunchpadCommand::OpenRecentProject { project_id });
            }
            StartupLaunchpadAction::StartDemoBootstrap(demo_id) => {
                self.selected_card_id = demo_id.clone();
                self.demo_bootstrap.active_demo_id = Some(demo_id.clone());
                self.demo_bootstrap.stage = DemoBootstrapStage::Synthesizing;
                self.demo_bootstrap.progress_percent = 25;
                self.demo_bootstrap.audition_playing = false;
                self.pending_commands
                    .push(StartupLaunchpadCommand::BootstrapDemoProject { demo_id });
            }
            StartupLaunchpadAction::UpdateDemoBootstrapProgress {
                demo_id,
                stage,
                progress_percent,
                playhead_norm,
            } => {
                self.demo_bootstrap.active_demo_id = Some(demo_id);
                self.demo_bootstrap.stage = stage;
                self.demo_bootstrap.progress_percent = progress_percent.min(100);
                self.demo_bootstrap.audition_playing = stage == DemoBootstrapStage::Playing;
                self.demo_bootstrap.playhead_norm = playhead_norm.clamp(0.0, 1.0);
            }
            StartupLaunchpadAction::ToggleDemoAudition(demo_id) => {
                let is_same_playing = self.demo_bootstrap.audition_playing
                    && self.demo_bootstrap.active_demo_id.as_deref() == Some(demo_id.as_str());
                self.selected_card_id = demo_id.clone();
                self.demo_bootstrap.active_demo_id = Some(demo_id.clone());
                if is_same_playing {
                    self.demo_bootstrap.audition_playing = false;
                    self.demo_bootstrap.stage = DemoBootstrapStage::Ready;
                    self.pending_commands
                        .push(StartupLaunchpadCommand::StopDemoAudition { demo_id });
                } else {
                    self.demo_bootstrap.audition_playing = true;
                    self.demo_bootstrap.stage = DemoBootstrapStage::Playing;
                    self.demo_bootstrap.progress_percent = 100;
                    self.demo_bootstrap.playhead_norm = 0.15;
                    self.pending_commands
                        .push(StartupLaunchpadCommand::StartDemoAudition { demo_id });
                }
            }
            StartupLaunchpadAction::StartOnboardingTrack(track_id) => {
                self.pending_commands
                    .push(StartupLaunchpadCommand::StartOnboardingTrack { track_id });
            }
            StartupLaunchpadAction::DismissLaunchpad => {
                self.pending_commands
                    .push(StartupLaunchpadCommand::DismissLaunchpad);
            }
        }
    }
}

fn track_vm(
    track_index: u16,
    title_zh: &str,
    role_tag_zh: &str,
    color_slot: u8,
    default_gain_db: f32,
    bus_name_zh: &str,
    armed_for_record: bool,
) -> TemplateTrackPreviewVm {
    TemplateTrackPreviewVm {
        track_index,
        title_zh: title_zh.to_string(),
        role_tag_zh: role_tag_zh.to_string(),
        color_slot,
        default_gain_db,
        bus_name_zh: bus_name_zh.to_string(),
        armed_for_record,
    }
}

fn bus_vm(bus_index: u8, title_zh: &str, routed_track_count: u8) -> TemplateBusPreviewVm {
    TemplateBusPreviewVm {
        bus_index,
        title_zh: title_zh.to_string(),
        routed_track_count,
    }
}

#[must_use]
fn build_default_template_catalog() -> Vec<TemplateCardVm> {
    vec![
        TemplateCardVm {
            template_id: "tpl_blank_minimal".to_string(),
            title_zh: "空白极简工程".to_string(),
            subtitle_zh: "双轨纯净起步，零冗余插件负担".to_string(),
            category: TemplateCategoryFilter::BlankMinimal,
            bpm_milli: 120_000,
            time_sig_num: 4,
            time_sig_den: 4,
            key_signature_zh: "C 大调".to_string(),
            estimated_bars: 32,
            total_track_count: 2,
            recommended_studio_tab_zh: "编曲时间轴".to_string(),
            accent_slot: 0,
            tracks: vec![
                track_vm(1, "主乐器轨", "键盘", 0, 0.0, "主控母线", true),
                track_vm(2, "立体声音频轨", "录音", 1, 0.0, "主控母线", false),
            ],
            buses: vec![bus_vm(1, "主控母线", 2)],
        },
        TemplateCardVm {
            template_id: "tpl_pop_songwriting_8".to_string(),
            title_zh: "现代流行编曲 8 轨".to_string(),
            subtitle_zh: "鼓组、贝斯、电钢、吉他与主唱分层预路由".to_string(),
            category: TemplateCategoryFilter::PopSongwriting,
            bpm_milli: 112_000,
            time_sig_num: 4,
            time_sig_den: 4,
            key_signature_zh: "G 大调".to_string(),
            estimated_bars: 64,
            total_track_count: 8,
            recommended_studio_tab_zh: "编曲时间轴".to_string(),
            accent_slot: 1,
            tracks: vec![
                track_vm(1, "流行鼓组", "节奏", 0, -2.0, "节奏编组", false),
                track_vm(2, "电贝斯", "低频", 1, -3.5, "节奏编组", false),
                track_vm(3, "温暖电钢", "和声", 2, -4.0, "和声编组", false),
                track_vm(4, "原声扫弦吉他", "和声", 3, -5.0, "和声编组", false),
                track_vm(5, "合成器铺底", "氛围", 4, -6.5, "和声编组", false),
                track_vm(6, "副歌主旋律", "主音", 5, -2.5, "主唱编组", false),
                track_vm(7, "主唱录混轨", "人声", 6, -1.5, "主唱编组", true),
                track_vm(8, "伴唱和声双轨", "人声", 7, -5.5, "主唱编组", false),
            ],
            buses: vec![
                bus_vm(1, "节奏编组", 2),
                bus_vm(2, "和声编组", 3),
                bus_vm(3, "主唱编组", 3),
            ],
        },
        TemplateCardVm {
            template_id: "tpl_electronic_pulse_12".to_string(),
            title_zh: "电子舞曲脉冲 12 轨".to_string(),
            subtitle_zh: "预置侧链抽吸总线、低频单声道与琶音合成链".to_string(),
            category: TemplateCategoryFilter::ElectronicArrangement,
            bpm_milli: 128_000,
            time_sig_num: 4,
            time_sig_den: 4,
            key_signature_zh: "A 小调".to_string(),
            estimated_bars: 96,
            total_track_count: 12,
            recommended_studio_tab_zh: "模块化合成台".to_string(),
            accent_slot: 2,
            tracks: vec![
                track_vm(1, "四拍底鼓", "节奏", 0, -1.0, "鼓组总线", false),
                track_vm(2, "拍手与军鼓", "节奏", 1, -2.5, "鼓组总线", false),
                track_vm(3, "十六分踩镲", "节奏", 2, -5.0, "鼓组总线", false),
                track_vm(4, "次低音正弦", "低频", 3, -2.0, "低频侧链总线", false),
                track_vm(5, "失谐锯齿贝斯", "低频", 4, -3.5, "低频侧链总线", false),
                track_vm(6, "宽声场铺底", "和声", 5, -6.0, "合成器总线", false),
                track_vm(7, "高能琶音主音", "主音", 6, -3.0, "合成器总线", true),
                track_vm(8, "过渡上升扫频", "音效", 7, -7.5, "氛围特效总线", false),
            ],
            buses: vec![
                bus_vm(1, "鼓组总线", 4),
                bus_vm(2, "低频侧链总线", 2),
                bus_vm(3, "合成器总线", 4),
                bus_vm(4, "氛围特效总线", 2),
            ],
        },
        TemplateCardVm {
            template_id: "tpl_vocal_studio_10".to_string(),
            title_zh: "人声录混标准棚 10 轨".to_string(),
            subtitle_zh: "含主唱监听、齿音修整、并行压缩与板式混响发送".to_string(),
            category: TemplateCategoryFilter::VocalRecordingMix,
            bpm_milli: 96_000,
            time_sig_num: 4,
            time_sig_den: 4,
            key_signature_zh: "E 大调".to_string(),
            estimated_bars: 64,
            total_track_count: 10,
            recommended_studio_tab_zh: "人声修音台".to_string(),
            accent_slot: 3,
            tracks: vec![
                track_vm(1, "立体声伴奏轨", "伴奏", 0, -4.0, "伴奏总线", false),
                track_vm(2, "主唱精录 A", "主唱", 1, -1.0, "主唱总线", true),
                track_vm(3, "主唱精录 B", "主唱", 2, -1.0, "主唱总线", false),
                track_vm(4, "主唱双倍叠录", "和声", 3, -6.0, "主唱总线", false),
                track_vm(5, "左声道和声", "和声", 4, -7.0, "和声总线", false),
                track_vm(6, "右声道和声", "和声", 5, -7.0, "和声总线", false),
                track_vm(7, "气声与即兴点缀", "润色", 6, -8.5, "和声总线", false),
                track_vm(8, "板式混响返送", "空间", 7, -10.0, "空间返送总线", false),
            ],
            buses: vec![
                bus_vm(1, "伴奏总线", 1),
                bus_vm(2, "主唱总线", 4),
                bus_vm(3, "和声总线", 3),
                bus_vm(4, "空间返送总线", 2),
            ],
        },
        TemplateCardVm {
            template_id: "tpl_podcast_dialogue_6".to_string(),
            title_zh: "播客与对白精修 6 轨".to_string(),
            subtitle_zh: "双人主持降噪、自动闪避配乐与播客响度达标链".to_string(),
            category: TemplateCategoryFilter::VocalRecordingMix,
            bpm_milli: 100_000,
            time_sig_num: 4,
            time_sig_den: 4,
            key_signature_zh: "自由节拍".to_string(),
            estimated_bars: 120,
            total_track_count: 6,
            recommended_studio_tab_zh: "广播响度台".to_string(),
            accent_slot: 4,
            tracks: vec![
                track_vm(1, "主持人话筒一", "对白", 0, -1.5, "对白总线", true),
                track_vm(2, "嘉宾话筒二", "对白", 1, -1.5, "对白总线", false),
                track_vm(3, "远程连线轨", "对白", 2, -2.5, "对白总线", false),
                track_vm(4, "片头片尾音乐", "配乐", 3, -9.0, "配乐闪避总线", false),
                track_vm(5, "垫乐氛围床", "配乐", 4, -14.0, "配乐闪避总线", false),
                track_vm(6, "转场提示音效", "音效", 5, -8.0, "主控母线", false),
            ],
            buses: vec![bus_vm(1, "对白总线", 3), bus_vm(2, "配乐闪避总线", 2)],
        },
        TemplateCardVm {
            template_id: "tpl_rock_band_mix_14".to_string(),
            title_zh: "摇滚乐队分轨混音 14 轨".to_string(),
            subtitle_zh: "原声鼓多话筒编组、过载贝斯与双电吉他墙".to_string(),
            category: TemplateCategoryFilter::PopSongwriting,
            bpm_milli: 136_000,
            time_sig_num: 4,
            time_sig_den: 4,
            key_signature_zh: "D 小调".to_string(),
            estimated_bars: 80,
            total_track_count: 14,
            recommended_studio_tab_zh: "全景混音台".to_string(),
            accent_slot: 5,
            tracks: vec![
                track_vm(1, "底鼓近距话筒", "鼓组", 0, -1.5, "乐队鼓总线", false),
                track_vm(2, "军鼓上下话筒", "鼓组", 1, -2.0, "乐队鼓总线", false),
                track_vm(3, "吊麦立体声", "鼓组", 2, -4.5, "乐队鼓总线", false),
                track_vm(4, "房间环境话筒", "鼓组", 3, -7.0, "乐队鼓总线", false),
                track_vm(5, "过载电贝斯", "低频", 4, -2.5, "贝斯总线", false),
                track_vm(6, "节奏吉他左", "吉他", 5, -3.5, "吉他总线", false),
                track_vm(7, "节奏吉他右", "吉他", 6, -3.5, "吉他总线", false),
                track_vm(8, "独奏主音吉他", "吉他", 7, -2.0, "吉他总线", true),
            ],
            buses: vec![
                bus_vm(1, "乐队鼓总线", 6),
                bus_vm(2, "贝斯总线", 2),
                bus_vm(3, "吉他总线", 4),
                bus_vm(4, "主唱总线", 2),
            ],
        },
        TemplateCardVm {
            template_id: "tpl_mastering_suite_4".to_string(),
            title_zh: "母带润色与响度交付 4 轨".to_string(),
            subtitle_zh: "主混音、参考曲对比、多段润色与流媒体合规限幅".to_string(),
            category: TemplateCategoryFilter::MasteringSuite,
            bpm_milli: 120_000,
            time_sig_num: 4,
            time_sig_den: 4,
            key_signature_zh: "全曲交付".to_string(),
            estimated_bars: 96,
            total_track_count: 4,
            recommended_studio_tab_zh: "母带处理机架".to_string(),
            accent_slot: 6,
            tracks: vec![
                track_vm(1, "待处理成品混音", "主混音", 0, 0.0, "母带处理链", false),
                track_vm(
                    2,
                    "商业参考曲一",
                    "参考对比",
                    1,
                    -1.0,
                    "旁路监听总线",
                    false,
                ),
                track_vm(
                    3,
                    "商业参考曲二",
                    "参考对比",
                    2,
                    -1.0,
                    "旁路监听总线",
                    false,
                ),
                track_vm(4, "备选器乐版本", "版本交付", 3, 0.0, "母带处理链", false),
            ],
            buses: vec![bus_vm(1, "母带处理链", 2), bus_vm(2, "旁路监听总线", 2)],
        },
        TemplateCardVm {
            template_id: "tpl_film_scoring_16".to_string(),
            title_zh: "影视配乐管弦与氛围 16 轨".to_string(),
            subtitle_zh: "弦乐、铜管、木管、史诗打击乐与大堂空间混响".to_string(),
            category: TemplateCategoryFilter::FilmScoring,
            bpm_milli: 88_000,
            time_sig_num: 3,
            time_sig_den: 4,
            key_signature_zh: "C 小调".to_string(),
            estimated_bars: 128,
            total_track_count: 16,
            recommended_studio_tab_zh: "影视配乐工作台".to_string(),
            accent_slot: 7,
            tracks: vec![
                track_vm(1, "高音小提琴群", "弦乐", 0, -3.0, "弦乐总线", true),
                track_vm(2, "中提琴与大提琴", "弦乐", 1, -3.5, "弦乐总线", false),
                track_vm(3, "低音提琴铺底", "弦乐", 2, -4.0, "弦乐总线", false),
                track_vm(4, "圆号齐奏", "铜管", 3, -3.0, "铜管总线", false),
                track_vm(5, "长号与大号", "铜管", 4, -4.5, "铜管总线", false),
                track_vm(6, "长笛与双簧管", "木管", 5, -5.0, "木管总线", false),
                track_vm(7, "定音鼓与大鼓", "打击乐", 6, -2.5, "打击乐总线", false),
                track_vm(8, "模拟合成氛围床", "纹理", 7, -7.0, "氛围总线", false),
            ],
            buses: vec![
                bus_vm(1, "弦乐总线", 5),
                bus_vm(2, "铜管总线", 4),
                bus_vm(3, "木管总线", 3),
                bus_vm(4, "打击乐与氛围总线", 4),
            ],
        },
        TemplateCardVm {
            template_id: "tpl_live_session_8".to_string(),
            title_zh: "现场片段发射演出台 8 轨".to_string(),
            subtitle_zh: "量化场景触发、主控滤镜与无间断演出监听".to_string(),
            category: TemplateCategoryFilter::LivePerformance,
            bpm_milli: 124_000,
            time_sig_num: 4,
            time_sig_den: 4,
            key_signature_zh: "F 小调".to_string(),
            estimated_bars: 64,
            total_track_count: 8,
            recommended_studio_tab_zh: "现场片段发射台".to_string(),
            accent_slot: 8,
            tracks: vec![
                track_vm(1, "鼓机循环片段", "节奏", 0, -1.5, "现场主输出", false),
                track_vm(2, "打击乐加花", "节奏", 1, -4.0, "现场主输出", false),
                track_vm(3, "脉冲贝斯线", "低频", 2, -2.5, "现场主输出", false),
                track_vm(4, "和弦切片", "和声", 3, -5.0, "效果器主线", false),
                track_vm(5, "即兴主音合成", "主音", 4, -2.0, "效果器主线", true),
                track_vm(6, "人声切片采样", "人声", 5, -4.5, "效果器主线", false),
                track_vm(7, "过渡白噪冲击", "特效", 6, -7.0, "现场主输出", false),
                track_vm(8, "乐手耳机节拍轨", "监听", 7, -6.0, "独立耳机监听", false),
            ],
            buses: vec![
                bus_vm(1, "现场主输出", 4),
                bus_vm(2, "效果器主线", 3),
                bus_vm(3, "独立耳机监听", 1),
            ],
        },
        TemplateCardVm {
            template_id: "tpl_spatial_surround_10".to_string(),
            title_zh: "空间环绕声全景编排 10 轨".to_string(),
            subtitle_zh: "声床与三维动态对象分离路由，兼顾双耳耳机监听".to_string(),
            category: TemplateCategoryFilter::FilmScoring,
            bpm_milli: 105_000,
            time_sig_num: 4,
            time_sig_den: 4,
            key_signature_zh: "B 小调".to_string(),
            estimated_bars: 72,
            total_track_count: 10,
            recommended_studio_tab_zh: "空间全景穹顶".to_string(),
            accent_slot: 9,
            tracks: vec![
                track_vm(1, "环境声床", "声床", 0, -5.0, "空间声床总线", false),
                track_vm(2, "深沉次低音", "声床", 1, -3.0, "空间声床总线", false),
                track_vm(3, "头顶漂浮合成", "三维对象", 2, -4.5, "动态对象总线", true),
                track_vm(
                    4,
                    "环绕粒子雨滴",
                    "三维对象",
                    3,
                    -6.0,
                    "动态对象总线",
                    false,
                ),
                track_vm(5, "前方核心旋律", "声床", 4, -2.5, "空间声床总线", false),
                track_vm(
                    6,
                    "侧向打击回声",
                    "三维对象",
                    5,
                    -5.5,
                    "动态对象总线",
                    false,
                ),
                track_vm(7, "远景合唱氛围", "声床", 6, -6.5, "空间声床总线", false),
                track_vm(8, "双耳监听校准", "监听", 7, 0.0, "空间监听母线", false),
            ],
            buses: vec![
                bus_vm(1, "空间声床总线", 5),
                bus_vm(2, "动态对象总线", 4),
                bus_vm(3, "空间监听母线", 1),
            ],
        },
        TemplateCardVm {
            template_id: "tpl_lofi_chill_8".to_string(),
            title_zh: "松弛律动黑胶节拍 8 轨".to_string(),
            subtitle_zh: "温暖磁带染色、摇摆鼓点与柔和电钢七和弦".to_string(),
            category: TemplateCategoryFilter::ElectronicArrangement,
            bpm_milli: 84_000,
            time_sig_num: 4,
            time_sig_den: 4,
            key_signature_zh: "F 大调".to_string(),
            estimated_bars: 48,
            total_track_count: 8,
            recommended_studio_tab_zh: "模拟磁带机架".to_string(),
            accent_slot: 10,
            tracks: vec![
                track_vm(1, "摇摆低沉底鼓", "节奏", 0, -2.0, "磁带鼓总线", false),
                track_vm(2, "木质边击军鼓", "节奏", 1, -3.5, "磁带鼓总线", false),
                track_vm(3, "沙锤与刷镲", "节奏", 2, -6.0, "磁带鼓总线", false),
                track_vm(4, "温暖电钢七和弦", "和声", 3, -3.0, "温暖和声总线", true),
                track_vm(5, "圆润次低音贝斯", "低频", 4, -3.0, "温暖和声总线", false),
                track_vm(6, "尼龙吉他点缀", "旋律", 5, -5.0, "温暖和声总线", false),
                track_vm(7, "雨声环境纹理", "氛围", 6, -12.0, "环境纹理总线", false),
                track_vm(8, "磁带底噪润色", "质感", 7, -14.0, "环境纹理总线", false),
            ],
            buses: vec![
                bus_vm(1, "磁带鼓总线", 3),
                bus_vm(2, "温暖和声总线", 3),
                bus_vm(3, "环境纹理总线", 2),
            ],
        },
        TemplateCardVm {
            template_id: "tpl_acoustic_singer_6".to_string(),
            title_zh: "原声弹唱民谣棚 6 轨".to_string(),
            subtitle_zh: "立体声木吉他拾音、自然房混与人声清晰度均衡".to_string(),
            category: TemplateCategoryFilter::VocalRecordingMix,
            bpm_milli: 92_000,
            time_sig_num: 4,
            time_sig_den: 4,
            key_signature_zh: "D 大调".to_string(),
            estimated_bars: 56,
            total_track_count: 6,
            recommended_studio_tab_zh: "全景混音台".to_string(),
            accent_slot: 11,
            tracks: vec![
                track_vm(
                    1,
                    "木吉他十二品话筒",
                    "吉他",
                    0,
                    -2.5,
                    "原声吉他总线",
                    false,
                ),
                track_vm(2, "木吉他琴桥话筒", "吉他", 1, -3.5, "原声吉他总线", false),
                track_vm(3, "主唱电容话筒", "主唱", 2, -1.0, "人声总线", true),
                track_vm(4, "箱鼓轻击", "节奏", 3, -5.0, "主控母线", false),
                track_vm(5, "大提琴长音铺底", "弦乐", 4, -6.5, "主控母线", false),
                track_vm(6, "木质大厅混响", "空间", 5, -11.0, "主控母线", false),
            ],
            buses: vec![bus_vm(1, "原声吉他总线", 2), bus_vm(2, "人声总线", 1)],
        },
    ]
}

fn demo_track(
    track_index: u16,
    title_zh: &str,
    role_tag_zh: &str,
    color_slot: u8,
    active_notes: u32,
) -> DemoTrackPreviewVm {
    DemoTrackPreviewVm {
        track_index,
        title_zh: title_zh.to_string(),
        role_tag_zh: role_tag_zh.to_string(),
        color_slot,
        active_notes,
    }
}

#[must_use]
fn build_default_demo_catalog() -> Vec<DemoProjectCardVm> {
    vec![
        DemoProjectCardVm {
            demo_id: "demo_synthwave_city_night".to_string(),
            title_zh: "霓虹合成器之夜".to_string(),
            subtitle_zh: "零版权程序化八轨复古电子示范曲，含模拟锯齿贝斯与琶音主音".to_string(),
            bpm_milli: 118_000,
            time_sig_num: 4,
            time_sig_den: 4,
            total_bars: 16,
            recommended_studio_tab_zh: "编曲时间轴".to_string(),
            accent_slot: 2,
            tracks: vec![
                demo_track(1, "底鼓脉冲", "节奏", 0, 64),
                demo_track(2, "军鼓噪声包络", "节奏", 1, 32),
                demo_track(3, "十六分踩镲", "节奏", 2, 128),
                demo_track(4, "模拟锯齿贝斯", "低频", 3, 96),
                demo_track(5, "双失谐铺底和弦", "和声", 4, 32),
                demo_track(6, "琶音主音", "主音", 5, 112),
                demo_track(7, "立体声延迟氛围", "空间", 6, 48),
                demo_track(8, "母线柔和限幅", "母带", 7, 16),
            ],
            waveform_bars: [
                0.28, 0.44, 0.62, 0.54, 0.78, 0.85, 0.66, 0.72, 0.90, 0.82, 0.74, 0.68, 0.88, 0.94,
                0.79, 0.64, 0.84, 0.76, 0.70, 0.86, 0.92, 0.75, 0.58, 0.42,
            ],
        },
        DemoProjectCardVm {
            demo_id: "demo_lofi_study_groove".to_string(),
            title_zh: "雨夜松弛节拍".to_string(),
            subtitle_zh: "零版权六轨温暖律动示范曲，电钢七和弦配柔和磁带纹理".to_string(),
            bpm_milli: 84_000,
            time_sig_num: 4,
            time_sig_den: 4,
            total_bars: 16,
            recommended_studio_tab_zh: "模拟磁带机架".to_string(),
            accent_slot: 10,
            tracks: vec![
                demo_track(1, "柔和底鼓", "节奏", 0, 48),
                demo_track(2, "木质边击", "节奏", 1, 32),
                demo_track(3, "电钢和弦", "和声", 2, 64),
                demo_track(4, "温暖次低音", "低频", 3, 40),
                demo_track(5, "柔和磁带纹理", "氛围", 4, 16),
                demo_track(6, "旋律独奏", "主音", 5, 54),
            ],
            waveform_bars: [
                0.24, 0.36, 0.48, 0.52, 0.45, 0.60, 0.56, 0.49, 0.64, 0.58, 0.51, 0.46, 0.62, 0.66,
                0.55, 0.48, 0.59, 0.53, 0.47, 0.56, 0.61, 0.50, 0.38, 0.30,
            ],
        },
        DemoProjectCardVm {
            demo_id: "demo_acoustic_pop_sketch".to_string(),
            title_zh: "明快流行编曲草图".to_string(),
            subtitle_zh: "零版权六轨轻快流行示范曲，四拍鼓组、拨弦分解与副歌旋律".to_string(),
            bpm_milli: 124_000,
            time_sig_num: 4,
            time_sig_den: 4,
            total_bars: 16,
            recommended_studio_tab_zh: "全景混音台".to_string(),
            accent_slot: 1,
            tracks: vec![
                demo_track(1, "四拍底鼓", "节奏", 0, 64),
                demo_track(2, "拍手军鼓", "节奏", 1, 32),
                demo_track(3, "拨弦分解和弦", "和声", 2, 96),
                demo_track(4, "弹性贝斯", "低频", 3, 72),
                demo_track(5, "副歌主旋律", "主音", 4, 84),
                demo_track(6, "过渡扫描", "特效", 5, 24),
            ],
            waveform_bars: [
                0.32, 0.50, 0.58, 0.64, 0.72, 0.68, 0.76, 0.80, 0.70, 0.74, 0.82, 0.78, 0.86, 0.88,
                0.76, 0.72, 0.84, 0.80, 0.74, 0.82, 0.85, 0.68, 0.54, 0.40,
            ],
        },
    ]
}

#[must_use]
fn build_default_recent_projects() -> Vec<RecentProjectCardVm> {
    vec![
        RecentProjectCardVm {
            project_id: "recent_midnight_chorus".to_string(),
            title_zh: "午夜副歌编曲稿".to_string(),
            subtitle_zh: "含主唱修音与双层合成器铺底".to_string(),
            bpm_milli: 116_000,
            track_count: 14,
            last_opened_zh: "今天 14:20".to_string(),
            recommended_studio_tab_zh: "编曲时间轴".to_string(),
            accent_slot: 1,
        },
        RecentProjectCardVm {
            project_id: "recent_rain_cafe_beat".to_string(),
            title_zh: "雨天咖啡馆节拍".to_string(),
            subtitle_zh: "松弛律动黑胶与电钢七和弦草图".to_string(),
            bpm_milli: 86_000,
            track_count: 8,
            last_opened_zh: "昨天 21:05".to_string(),
            recommended_studio_tab_zh: "模拟磁带机架".to_string(),
            accent_slot: 10,
        },
        RecentProjectCardVm {
            project_id: "recent_podcast_ep12".to_string(),
            title_zh: "独立音乐人访谈第十二期".to_string(),
            subtitle_zh: "双人主持对白精修与自动闪避配乐".to_string(),
            bpm_milli: 100_000,
            track_count: 6,
            last_opened_zh: "三天前".to_string(),
            recommended_studio_tab_zh: "广播响度台".to_string(),
            accent_slot: 4,
        },
        RecentProjectCardVm {
            project_id: "recent_shortfilm_cue03".to_string(),
            title_zh: "短片配乐第三幕高潮".to_string(),
            subtitle_zh: "弦乐群与史诗打击乐分轨混音".to_string(),
            bpm_milli: 90_000,
            track_count: 16,
            last_opened_zh: "上周".to_string(),
            recommended_studio_tab_zh: "影视配乐工作台".to_string(),
            accent_slot: 7,
        },
    ]
}

#[must_use]
fn build_default_onboarding_tracks() -> Vec<OnboardingTrackPreviewVm> {
    vec![
        OnboardingTrackPreviewVm {
            track_id: "first_sound_5min".to_string(),
            title_zh: COPY_ONBOARDING_TRACK_FIRST_SOUND.to_string(),
            subtitle_zh: "打开示范工程并播放，十秒内听见专业多轨声音".to_string(),
            step_count: 5,
            completed_steps: 1,
            accent_slot: 2,
        },
        OnboardingTrackPreviewVm {
            track_id: "arrangement_basics".to_string(),
            title_zh: COPY_ONBOARDING_TRACK_ARRANGEMENT.to_string(),
            subtitle_zh: "绘制第一段旋律音符并设置小节循环区间".to_string(),
            step_count: 5,
            completed_steps: 0,
            accent_slot: 1,
        },
        OnboardingTrackPreviewVm {
            track_id: "mixing_and_buses".to_string(),
            title_zh: COPY_ONBOARDING_TRACK_MIXING.to_string(),
            subtitle_zh: "调节混音推子、独奏试听与编组总线平衡".to_string(),
            step_count: 5,
            completed_steps: 0,
            accent_slot: 5,
        },
        OnboardingTrackPreviewVm {
            track_id: "export_and_delivery".to_string(),
            title_zh: COPY_ONBOARDING_TRACK_EXPORT.to_string(),
            subtitle_zh: "检查响度表与母带限幅并导出成品音频".to_string(),
            step_count: 5,
            completed_steps: 0,
            accent_slot: 6,
        },
    ]
}
