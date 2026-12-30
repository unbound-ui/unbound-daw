use serde::{Deserialize, Serialize};
use unbound_daw_core::workspace_ergonomics::{
    AdaptiveDensityPreset, CanvasSurface, GridDivision, SnapMode, WorkflowIslandView,
};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;
use unbound_ui::widgets::Draw2dColor;

use crate::views::studio_theme::palette::Rgba8;
use crate::views::workspace_ergonomics::copy::{COPY_BTN_THEME_DARK, COPY_BTN_THEME_LIGHT};

pub const ERGO_MAX_FRAME_PRIMITIVES: usize = 1_400;

pub const fn ergo_key(name: &str) -> u64 {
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

pub const fn indexed_ergo_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

pub const KEY_ERGO_ROOT: u64 = ergo_key("daw_ergo_root");
pub const KEY_ERGO_TOP_TOOLBAR: u64 = ergo_key("daw_ergo_top_toolbar");
pub const KEY_ERGO_GRID_CAPSULE: u64 = ergo_key("daw_ergo_grid_capsule");
pub const KEY_ERGO_ZOOM_BAR: u64 = ergo_key("daw_ergo_zoom_bar");
pub const KEY_ERGO_BODY_ROW: u64 = ergo_key("daw_ergo_body_row");
pub const KEY_ERGO_MAIN_CANVAS_PANEL: u64 = ergo_key("daw_ergo_main_canvas_panel");
pub const KEY_ERGO_MAIN_CANVAS: u64 = ergo_key("daw_ergo_main_canvas");
pub const KEY_ERGO_SIDE_PANEL: u64 = ergo_key("daw_ergo_side_panel");
pub const KEY_ERGO_DOCK_PANEL: u64 = ergo_key("daw_ergo_dock_panel");
pub const KEY_ERGO_GESTURE_MATRIX: u64 = ergo_key("daw_ergo_gesture_matrix");
pub const KEY_ERGO_STATUS_BAR: u64 = ergo_key("daw_ergo_status_bar");

pub const KEY_ERGO_MODE_TOGGLE_BTN: u64 = ergo_key("daw_ergo_mode_toggle_btn");
pub const KEY_ERGO_SNAP_CYCLE_BTN: u64 = ergo_key("daw_ergo_snap_cycle_btn");
pub const KEY_ERGO_TRIPLET_BTN: u64 = ergo_key("daw_ergo_triplet_btn");
pub const KEY_ERGO_DENSITY_BTN_BASE: u64 = ergo_key("daw_ergo_density_btn_base");
pub const KEY_ERGO_ZOOM_UNDO_BTN: u64 = ergo_key("daw_ergo_zoom_undo_btn");
pub const KEY_ERGO_ZOOM_REDO_BTN: u64 = ergo_key("daw_ergo_zoom_redo_btn");
pub const KEY_ERGO_ZOOM_SEL_BTN: u64 = ergo_key("daw_ergo_zoom_sel_btn");
pub const KEY_ERGO_ZOOM_FIT_BTN: u64 = ergo_key("daw_ergo_zoom_fit_btn");
pub const KEY_ERGO_ZOOM_IN_BTN: u64 = ergo_key("daw_ergo_zoom_in_btn");
pub const KEY_ERGO_ZOOM_OUT_BTN: u64 = ergo_key("daw_ergo_zoom_out_btn");
pub const KEY_ERGO_THEME_BTN: u64 = ergo_key("daw_ergo_theme_btn");
pub const KEY_ERGO_PRIMARY_MODE_BTN: u64 = ergo_key("daw_ergo_primary_mode_btn");
pub const KEY_ERGO_DOCK_VIEW_BTN_BASE: u64 = ergo_key("daw_ergo_dock_view_btn_base");
pub const KEY_ERGO_SURFACE_TAB_BASE: u64 = ergo_key("daw_ergo_surface_tab_base");
pub const KEY_ERGO_MOD_ALT_BTN: u64 = ergo_key("daw_ergo_mod_alt_btn");
pub const KEY_ERGO_MOD_SHIFT_BTN: u64 = ergo_key("daw_ergo_mod_shift_btn");
pub const KEY_ERGO_MOD_CTRL_BTN: u64 = ergo_key("daw_ergo_mod_ctrl_btn");
pub const KEY_ERGO_GESTURE_ROW_BASE: u64 = ergo_key("daw_ergo_gesture_row_base");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkspaceErgonomicsTheme {
    #[default]
    DarkStudio,
    LightStudio,
}

impl WorkspaceErgonomicsTheme {
    pub const ALL: [Self; 2] = [Self::DarkStudio, Self::LightStudio];

    pub const fn theme_kind(self) -> ThemeKind {
        match self {
            Self::DarkStudio => ThemeKind::Dark,
            Self::LightStudio => ThemeKind::Light,
        }
    }

    pub const fn toggled(self) -> Self {
        match self {
            Self::DarkStudio => Self::LightStudio,
            Self::LightStudio => Self::DarkStudio,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::DarkStudio => COPY_BTN_THEME_DARK,
            Self::LightStudio => COPY_BTN_THEME_LIGHT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceErgonomicsPalette {
    pub canvas_bg: Rgba8,
    pub ruler_bg: Rgba8,
    pub card_bg: Rgba8,
    pub border: Rgba8,
    pub grid_bar: Rgba8,
    pub grid_beat: Rgba8,
    pub grid_sub: Rgba8,
    pub text_primary: Rgba8,
    pub text_secondary: Rgba8,
    pub accent: Rgba8,
    pub selection_fill: Rgba8,
    pub clip_primary: Rgba8,
    pub clip_secondary: Rgba8,
    pub clip_tertiary: Rgba8,
    pub playhead: Rgba8,
}

impl WorkspaceErgonomicsPalette {
    pub const fn for_theme(theme: WorkspaceErgonomicsTheme) -> Self {
        match theme {
            WorkspaceErgonomicsTheme::DarkStudio => Self {
                canvas_bg: Rgba8::rgb(18, 21, 28),
                ruler_bg: Rgba8::rgb(26, 31, 41),
                card_bg: Rgba8::rgb(24, 28, 37),
                border: Rgba8::rgb(58, 67, 84),
                grid_bar: Rgba8::rgb(96, 112, 138),
                grid_beat: Rgba8::rgb(54, 64, 82),
                grid_sub: Rgba8::rgb(35, 41, 54),
                text_primary: Rgba8::rgb(240, 244, 250),
                text_secondary: Rgba8::rgb(176, 189, 210),
                accent: Rgba8::rgb(88, 178, 255),
                selection_fill: Rgba8::rgb(46, 86, 134),
                clip_primary: Rgba8::rgb(56, 118, 186),
                clip_secondary: Rgba8::rgb(52, 138, 112),
                clip_tertiary: Rgba8::rgb(138, 94, 178),
                playhead: Rgba8::rgb(255, 192, 68),
            },
            WorkspaceErgonomicsTheme::LightStudio => Self {
                canvas_bg: Rgba8::rgb(248, 250, 253),
                ruler_bg: Rgba8::rgb(235, 240, 247),
                card_bg: Rgba8::rgb(255, 255, 255),
                border: Rgba8::rgb(186, 197, 214),
                grid_bar: Rgba8::rgb(122, 138, 164),
                grid_beat: Rgba8::rgb(182, 194, 212),
                grid_sub: Rgba8::rgb(218, 226, 238),
                text_primary: Rgba8::rgb(20, 26, 36),
                text_secondary: Rgba8::rgb(68, 80, 100),
                accent: Rgba8::rgb(16, 98, 192),
                selection_fill: Rgba8::rgb(198, 224, 252),
                clip_primary: Rgba8::rgb(38, 106, 186),
                clip_secondary: Rgba8::rgb(30, 122, 96),
                clip_tertiary: Rgba8::rgb(112, 68, 158),
                playhead: Rgba8::rgb(208, 82, 24),
            },
        }
    }

    pub const fn to_draw2d(c: Rgba8) -> Draw2dColor {
        c.to_draw2d()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkspaceErgonomicsViewportMetrics {
    pub width_px: f32,
    pub height_px: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub toolbar_height_px: f32,
    pub status_bar_height_px: f32,
    pub side_panel_width_px: f32,
    pub canvas_size: Vec2,
}

impl WorkspaceErgonomicsViewportMetrics {
    pub fn from_viewport(width_px: f32, height_px: f32, scale_factor: f32) -> Self {
        let w = width_px.max(960.0);
        let h = height_px.max(640.0);
        let compact = w < 1140.0;
        let toolbar_height_px = if compact { 52.0 } else { 48.0 };
        let status_bar_height_px = 40.0;
        let side_panel_width_px = if compact { 330.0 } else { 380.0 };
        let body_height = (h - toolbar_height_px - status_bar_height_px - 36.0).max(360.0);
        let canvas_w = (w - side_panel_width_px - 44.0).max(480.0);
        let canvas_h = (body_height - 54.0).max(280.0);
        Self {
            width_px: w,
            height_px: h,
            scale_factor: scale_factor.max(1.0),
            compact,
            toolbar_height_px,
            status_bar_height_px,
            side_panel_width_px,
            canvas_size: Vec2::new(canvas_w, canvas_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum WorkspaceErgonomicsAction {
    ToggleAdaptiveMode,
    SelectDensityPreset(AdaptiveDensityPreset),
    SelectFixedDivision(GridDivision),
    CycleSnapMode,
    SetSnapMode(SnapMode),
    ToggleTriplet,
    ZoomIn,
    ZoomOut,
    ZoomUndo,
    ZoomRedo,
    ZoomToSelection,
    FitFullProject,
    SelectSurface(CanvasSurface),
    ToggleAltModifier,
    ToggleShiftModifier,
    ToggleCtrlModifier,
    TogglePrimaryMode,
    ToggleDockView(WorkflowIslandView),
    ToggleTheme,
}
