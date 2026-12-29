use crate::views::workspace_shell::types::{
    BOTTOM_DRAWER_DEFAULT_HEIGHT_PX, BottomDrawerGroup, BrowserCategory,
    LEFT_BROWSER_DEFAULT_WIDTH_PX, RIGHT_INSPECTOR_DEFAULT_WIDTH_PX, WorkspaceLayoutPreset,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkspacePresetSpec {
    pub preset: WorkspaceLayoutPreset,
    pub left_browser_open: bool,
    pub left_browser_width_px: f32,
    pub right_inspector_open: bool,
    pub right_inspector_width_px: f32,
    pub bottom_drawer_open: bool,
    pub bottom_drawer_height_px: f32,
    pub active_bottom_group: BottomDrawerGroup,
    pub browser_category: BrowserCategory,
}

pub const fn preset_spec(preset: WorkspaceLayoutPreset) -> WorkspacePresetSpec {
    match preset {
        WorkspaceLayoutPreset::DefaultArrangement => WorkspacePresetSpec {
            preset,
            left_browser_open: true,
            left_browser_width_px: LEFT_BROWSER_DEFAULT_WIDTH_PX,
            right_inspector_open: true,
            right_inspector_width_px: RIGHT_INSPECTOR_DEFAULT_WIDTH_PX,
            bottom_drawer_open: true,
            bottom_drawer_height_px: BOTTOM_DRAWER_DEFAULT_HEIGHT_PX,
            active_bottom_group: BottomDrawerGroup::Arrangement,
            browser_category: BrowserCategory::Presets,
        },
        WorkspaceLayoutPreset::FocusedMixing => WorkspacePresetSpec {
            preset,
            left_browser_open: false,
            left_browser_width_px: LEFT_BROWSER_DEFAULT_WIDTH_PX,
            right_inspector_open: true,
            right_inspector_width_px: 300.0,
            bottom_drawer_open: true,
            bottom_drawer_height_px: 340.0,
            active_bottom_group: BottomDrawerGroup::Mixing,
            browser_category: BrowserCategory::EffectChains,
        },
        WorkspaceLayoutPreset::SoundDesign => WorkspacePresetSpec {
            preset,
            left_browser_open: true,
            left_browser_width_px: 280.0,
            right_inspector_open: true,
            right_inspector_width_px: 292.0,
            bottom_drawer_open: true,
            bottom_drawer_height_px: 290.0,
            active_bottom_group: BottomDrawerGroup::SoundDesign,
            browser_category: BrowserCategory::Instruments,
        },
        WorkspaceLayoutPreset::MinimalArrange => WorkspacePresetSpec {
            preset,
            left_browser_open: false,
            left_browser_width_px: LEFT_BROWSER_DEFAULT_WIDTH_PX,
            right_inspector_open: false,
            right_inspector_width_px: RIGHT_INSPECTOR_DEFAULT_WIDTH_PX,
            bottom_drawer_open: false,
            bottom_drawer_height_px: BOTTOM_DRAWER_DEFAULT_HEIGHT_PX,
            active_bottom_group: BottomDrawerGroup::Arrangement,
            browser_category: BrowserCategory::AudioAssets,
        },
    }
}
