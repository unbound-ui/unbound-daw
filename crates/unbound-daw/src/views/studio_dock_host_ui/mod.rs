pub mod layout;
pub mod render;

#[cfg(test)]
mod tests;

use unbound_daw_core::studio_registry::{StudioMetadata, StudioRegistry};
use unbound_daw_core::window_layout_model::{
    FloatingWindowMode, MonitorId, WindowLayoutPresetKind, WindowLayoutState,
};

use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens, tokens_for};

pub use layout::{
    DOCK_HOST_HEADER_HEIGHT_PX, DOCK_HOST_STATUS_HEIGHT_PX, DockHostBreakpoint, DockHostGeometry,
    DockPaneGeometry, FloatingPreviewGeometry, compute_dock_host_geometry,
};
pub use render::{
    DOCK_HOST_HARD_CEILING_PRIMITIVES, DockHostRenderStats, KEY_STUDIO_DOCK_HOST_CANVAS,
    KEY_STUDIO_DOCK_HOST_ROOT, build_studio_dock_host_commands_with_stats,
    build_studio_dock_host_view,
};

pub const COPY_HOST_TITLE_ZH: &str = "工作室停靠宿主";
pub const COPY_HOST_BYPASS_ACTIVE_ZH: &str = "处理已启用";
pub const COPY_HOST_BYPASS_BYPASSED_ZH: &str = "已旁通";
pub const COPY_HOST_LOUDNESS_ON_ZH: &str = "等响度对齐开";
pub const COPY_HOST_LOUDNESS_OFF_ZH: &str = "等响度对齐关";
pub const COPY_HOST_SLOT_A_ZH: &str = "快照甲";
pub const COPY_HOST_SLOT_B_ZH: &str = "快照乙";
pub const COPY_HOST_EMPTY_PANE_ZH: &str = "未装载工作室，请从启动台选择";
pub const COPY_HOST_FLOATING_TAG_ZH: &str = "浮动窗";
pub const COPY_HOST_ACC_ROOT_ZH: &str = "工作室统一停靠宿主容器";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_HOST_TITLE_ZH,
    COPY_HOST_BYPASS_ACTIVE_ZH,
    COPY_HOST_BYPASS_BYPASSED_ZH,
    COPY_HOST_LOUDNESS_ON_ZH,
    COPY_HOST_LOUDNESS_OFF_ZH,
    COPY_HOST_SLOT_A_ZH,
    COPY_HOST_SLOT_B_ZH,
    COPY_HOST_EMPTY_PANE_ZH,
    COPY_HOST_FLOATING_TAG_ZH,
    COPY_HOST_ACC_ROOT_ZH,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DockHostSlotChoice {
    A,
    B,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StudioDockHostState {
    pub theme_id: DawThemeId,
    pub layout: WindowLayoutState,
    pub active_monitor: MonitorId,
    pub bypassed: bool,
    pub loudness_match_enabled: bool,
    pub active_slot: DockHostSlotChoice,
    pub active_studio_theme_mirror: DawThemeId,
    pub scale_factor: f32,
}

impl Default for StudioDockHostState {
    fn default() -> Self {
        Self::for_theme(DawThemeId::Dark)
    }
}

impl StudioDockHostState {
    #[must_use]
    pub fn for_theme(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            layout: WindowLayoutState::from_preset(WindowLayoutPresetKind::SingleScreenCompact),
            active_monitor: MonitorId::new(0),
            bypassed: false,
            loudness_match_enabled: true,
            active_slot: DockHostSlotChoice::A,
            active_studio_theme_mirror: theme_id,
            scale_factor: 1.0,
        }
    }

    #[must_use]
    pub fn with_preset(theme_id: DawThemeId, preset: WindowLayoutPresetKind) -> Self {
        Self {
            theme_id,
            layout: WindowLayoutState::from_preset(preset),
            active_monitor: MonitorId::new(0),
            bypassed: false,
            loudness_match_enabled: true,
            active_slot: DockHostSlotChoice::A,
            active_studio_theme_mirror: theme_id,
            scale_factor: 1.0,
        }
    }

    pub fn propagate_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.active_studio_theme_mirror = theme_id;
    }

    #[must_use]
    pub const fn resolve_tokens(&self) -> &'static StudioThemeTokens {
        tokens_for(self.theme_id)
    }

    #[must_use]
    pub fn active_studio_meta<'a>(
        &self,
        registry: &'a StudioRegistry,
    ) -> Option<&'a StudioMetadata> {
        let id = self.layout.active_studio_id.as_deref()?;
        registry.get(id)
    }

    #[must_use]
    pub fn floating_window_count(&self) -> usize {
        self.layout
            .floating_windows
            .values()
            .filter(|w| w.mode != FloatingWindowMode::Docked)
            .count()
    }
}
