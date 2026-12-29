use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_ui::math::Vec2;

use crate::views::welcome_hub::demo_projects::DemoSongId;
use crate::views::welcome_hub::templates::{ProjectTemplateId, TemplateCategory};

pub const fn welcome_hub_key(name: &str) -> u64 {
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

pub const fn indexed_welcome_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64).wrapping_add(1).wrapping_mul(0x9e37_79b9))
}

pub const KEY_WELCOME_ROOT: u64 = welcome_hub_key("daw_welcome_hub_root");
pub const KEY_WELCOME_NAV_RAIL: u64 = welcome_hub_key("daw_welcome_hub_nav_rail");
pub const KEY_WELCOME_CONTENT_SCROLL: u64 = welcome_hub_key("daw_welcome_hub_content_scroll");
pub const KEY_WELCOME_HERO_BANNER: u64 = welcome_hub_key("daw_welcome_hub_hero_banner");
pub const KEY_WELCOME_STATUS_LINE: u64 = welcome_hub_key("daw_welcome_hub_status_line");
pub const KEY_WELCOME_ACTION_BLANK: u64 = welcome_hub_key("daw_welcome_hub_action_blank");
pub const KEY_WELCOME_ACTION_OPEN_LOCAL: u64 = welcome_hub_key("daw_welcome_hub_action_open_local");
pub const KEY_WELCOME_STARTUP_TOGGLE: u64 = welcome_hub_key("daw_welcome_hub_startup_toggle");
pub const KEY_WELCOME_ACTION_DISMISS: u64 = welcome_hub_key("daw_welcome_hub_action_dismiss");
pub const KEY_WELCOME_RECENT_PRUNE_BTN: u64 = welcome_hub_key("daw_welcome_hub_recent_prune_btn");
pub const KEY_WELCOME_SEARCH_CLEAR_BTN: u64 = welcome_hub_key("daw_welcome_hub_search_clear_btn");

pub const KEY_WELCOME_TAB_BASE: u64 = welcome_hub_key("daw_welcome_hub_tab");
pub const KEY_WELCOME_RECENT_CARD_BASE: u64 = welcome_hub_key("daw_welcome_hub_recent_card");
pub const KEY_WELCOME_RECENT_OPEN_BASE: u64 = welcome_hub_key("daw_welcome_hub_recent_open");
pub const KEY_WELCOME_RECENT_PIN_BASE: u64 = welcome_hub_key("daw_welcome_hub_recent_pin");
pub const KEY_WELCOME_RECENT_REMOVE_BASE: u64 = welcome_hub_key("daw_welcome_hub_recent_remove");
pub const KEY_WELCOME_TEMPLATE_CATEGORY_BASE: u64 =
    welcome_hub_key("daw_welcome_hub_template_category");
pub const KEY_WELCOME_TEMPLATE_CARD_BASE: u64 = welcome_hub_key("daw_welcome_hub_template_card");
pub const KEY_WELCOME_TEMPLATE_CREATE_BASE: u64 =
    welcome_hub_key("daw_welcome_hub_template_create");
pub const KEY_WELCOME_DEMO_CARD_BASE: u64 = welcome_hub_key("daw_welcome_hub_demo_card");
pub const KEY_WELCOME_DEMO_OPEN_BASE: u64 = welcome_hub_key("daw_welcome_hub_demo_open");
pub const KEY_WELCOME_DEMO_PLAY_BASE: u64 = welcome_hub_key("daw_welcome_hub_demo_play");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WelcomeHubTab {
    #[default]
    QuickStart,
    RecentProjects,
    Templates,
    DemoSongs,
}

impl WelcomeHubTab {
    pub const ALL: [Self; 4] = [
        Self::QuickStart,
        Self::RecentProjects,
        Self::Templates,
        Self::DemoSongs,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::QuickStart => 0,
            Self::RecentProjects => 1,
            Self::Templates => 2,
            Self::DemoSongs => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WelcomeHubAction {
    SelectTab(WelcomeHubTab),
    SelectTemplateCategory(Option<TemplateCategory>),
    SetSearchQuery(String),
    ClearSearchQuery,
    ToggleShowOnStartup,
    SetShowOnStartup(bool),
    CreateBlankProject,
    CreateFromTemplate(ProjectTemplateId),
    OpenRecentProject(PathBuf),
    TogglePinRecent(PathBuf),
    RemoveRecent(PathBuf),
    PruneMissingRecent,
    OpenLocalFileDialog,
    OpenDemoSong { id: DemoSongId, autoplay: bool },
    DismissWelcomeHub,
    SetTheme(unbound_ui::theme::ThemeKind),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WelcomeHubEvent {
    CreateBlankProject,
    CreateFromTemplate(ProjectTemplateId),
    OpenRecentProject(PathBuf),
    OpenFileDialog,
    OpenDemoSong { id: DemoSongId, autoplay: bool },
    Dismiss { show_on_startup: bool },
    StartupPreferenceChanged { show_on_startup: bool },
    RecentListChanged,
}

#[derive(Debug, Error)]
pub enum WelcomeHubError {
    #[error("最近工程路径不能为空")]
    EmptyRecentPath,
    #[error("工程路径不存在或已移动：{0}")]
    MissingRecentPath(PathBuf),
    #[error("最近工程存储版本不受支持：{found:?}，期望版本：{expected}")]
    UnsupportedStoreSchemaVersion { found: Option<u32>, expected: u32 },
    #[error("最近工程存储格式解析失败：{0}")]
    StoreParse(String),
    #[error("最近工程存储读写失败：{0}")]
    StoreIo(String),
    #[error("工程蓝图构建失败：{0}")]
    ProjectBuild(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WelcomeHubViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub nav_rail_width_px: f32,
    pub content_width_px: f32,
    pub grid_columns: usize,
    pub card_width_px: f32,
    pub hero_banner_size: Vec2,
    pub template_accent_size: Vec2,
    pub demo_waveform_size: Vec2,
}

impl WelcomeHubViewportMetrics {
    pub fn from_viewport(viewport_width: f32, viewport_height: f32, scale_factor: f32) -> Self {
        let clamped_w = viewport_width.max(760.0);
        let clamped_h = viewport_height.max(540.0);
        let clamped_scale = scale_factor.clamp(1.0, 3.0);
        let compact = clamped_w < 1160.0;
        let nav_rail_width_px = if compact { 184.0 } else { 224.0 };
        let content_width_px = (clamped_w - nav_rail_width_px - 44.0).max(480.0);
        let grid_columns = if clamped_w >= 1600.0 {
            3
        } else if clamped_w >= 960.0 {
            2
        } else {
            1
        };
        let col_gap = if compact { 10.0 } else { 14.0 };
        let card_width_px = ((content_width_px - col_gap * ((grid_columns as f32) - 1.0) - 24.0)
            / (grid_columns as f32))
            .max(220.0);
        let hero_banner_size = Vec2::new(
            (content_width_px - 24.0).max(320.0),
            if compact { 44.0 } else { 54.0 },
        );
        let template_accent_size = Vec2::new((card_width_px - 24.0).max(160.0), 6.0);
        let demo_waveform_size = Vec2::new(
            (card_width_px - 24.0).max(180.0),
            if compact { 36.0 } else { 44.0 },
        );

        Self {
            viewport_width: clamped_w,
            viewport_height: clamped_h,
            scale_factor: clamped_scale,
            compact,
            nav_rail_width_px,
            content_width_px,
            grid_columns,
            card_width_px,
            hero_banner_size,
            template_accent_size,
            demo_waveform_size,
        }
    }
}
