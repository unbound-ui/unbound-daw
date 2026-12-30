pub mod render;
pub mod state;

#[cfg(test)]
mod tests;

pub use render::{
    KEY_STUDIO_LAUNCHER_HUB_CANVAS, KEY_STUDIO_LAUNCHER_HUB_ROOT,
    LAUNCHER_HUB_HARD_CEILING_PRIMITIVES, LauncherHubLayout, LauncherHubRenderStats,
    build_studio_launcher_hub_commands_with_stats, build_studio_launcher_hub_view,
    compute_launcher_hub_layout,
};
pub use state::{StudioLauncherAction, StudioLauncherEvent, StudioLauncherHubState};

pub const COPY_HUB_TITLE_ZH: &str = "工作室快速启动台";
pub const COPY_HUB_SEARCH_PLACEHOLDER_ZH: &str = "搜索工作室名称、分类或标签";
pub const COPY_HUB_ALL_CATEGORIES_ZH: &str = "全部分类";
pub const COPY_HUB_PRESET_BAR_ZH: &str = "多屏布局预设";
pub const COPY_HUB_PINNED_TAG_ZH: &str = "已置顶";
pub const COPY_HUB_LAUNCH_HINT_ZH: &str = "回车或点击卡片即可装载至当前停靠宿主";
pub const COPY_HUB_EMPTY_RESULT_ZH: &str = "未找到匹配的工作室，请调整关键词或分类筛选";
pub const COPY_HUB_ACC_ROOT_ZH: &str = "工作室快速启动台与布局预设面板";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_HUB_TITLE_ZH,
    COPY_HUB_SEARCH_PLACEHOLDER_ZH,
    COPY_HUB_ALL_CATEGORIES_ZH,
    COPY_HUB_PRESET_BAR_ZH,
    COPY_HUB_PINNED_TAG_ZH,
    COPY_HUB_LAUNCH_HINT_ZH,
    COPY_HUB_EMPTY_RESULT_ZH,
    COPY_HUB_ACC_ROOT_ZH,
];
