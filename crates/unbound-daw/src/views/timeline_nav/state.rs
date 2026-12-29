use std::fmt;

use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::timeline_nav::copy::{
    COPY_FOLLOW_OFF, COPY_FOLLOW_PAGE, COPY_FOLLOW_SMOOTH, COPY_STATUS_FOLLOW_PAUSED,
    COPY_STATUS_FOLLOW_RESUMED, COPY_STATUS_MODE_OFF, COPY_STATUS_MODE_PAGE,
    COPY_STATUS_MODE_SMOOTH, COPY_STATUS_READY,
};
use crate::views::viewmodel::{DEFAULT_PIXELS_PER_TICK, DEFAULT_TRACK_HEIGHT_PX};

pub const MIN_TRACK_HEIGHT_PX: f32 = 28.0;
pub const MAX_TRACK_HEIGHT_PX: f32 = 160.0;
pub const MINIMAP_DEFAULT_HEIGHT_PX: f32 = 44.0;
pub const MINIMAP_COMPACT_HEIGHT_PX: f32 = 34.0;
pub const MINIMAP_HANDLE_HIT_WIDTH_PX: f32 = 8.0;
pub const MINIMAP_MIN_LENS_WIDTH_PX: f32 = 14.0;
pub const COMPACT_VIEWPORT_WIDTH_PX: f32 = 1120.0;
pub const DEFAULT_SMOOTH_ANCHOR_RATIO: f32 = 0.35;
pub const DEFAULT_ZOOM_DAMPING_LAMBDA: f32 = 14.0;
pub const DEFAULT_ZOOM_STEP_FACTOR: f32 = 1.25;
pub const DEFAULT_TRACK_ZOOM_STEP_FACTOR: f32 = 1.2;
pub const DEFAULT_MIN_PROJECT_SPAN_TICKS: u64 = PPQ * 16;

pub const fn timeline_nav_key(name: &str) -> u64 {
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

pub const KEY_TIMELINE_NAV_ROOT: u64 = timeline_nav_key("daw_timeline_nav_root");
pub const KEY_TIMELINE_NAV_TOOLBAR: u64 = timeline_nav_key("daw_timeline_nav_toolbar");
pub const KEY_TIMELINE_NAV_MINIMAP_CANVAS: u64 =
    timeline_nav_key("daw_timeline_nav_minimap_canvas");
pub const KEY_TIMELINE_NAV_ZOOM_OUT_BTN: u64 = timeline_nav_key("daw_timeline_nav_zoom_out_btn");
pub const KEY_TIMELINE_NAV_ZOOM_IN_BTN: u64 = timeline_nav_key("daw_timeline_nav_zoom_in_btn");
pub const KEY_TIMELINE_NAV_TRACK_OUT_BTN: u64 = timeline_nav_key("daw_timeline_nav_track_out_btn");
pub const KEY_TIMELINE_NAV_TRACK_IN_BTN: u64 = timeline_nav_key("daw_timeline_nav_track_in_btn");
pub const KEY_TIMELINE_NAV_FIT_PROJECT_BTN: u64 =
    timeline_nav_key("daw_timeline_nav_fit_project_btn");
pub const KEY_TIMELINE_NAV_FIT_LOOP_BTN: u64 = timeline_nav_key("daw_timeline_nav_fit_loop_btn");
pub const KEY_TIMELINE_NAV_FOLLOW_SEGMENTED: u64 =
    timeline_nav_key("daw_timeline_nav_follow_segmented");
pub const KEY_TIMELINE_NAV_RESUME_FOLLOW_BTN: u64 =
    timeline_nav_key("daw_timeline_nav_resume_follow_btn");
pub const KEY_TIMELINE_NAV_STATUS_BADGE: u64 = timeline_nav_key("daw_timeline_nav_status_badge");
pub const KEY_TIMELINE_NAV_ZOOM_BADGE: u64 = timeline_nav_key("daw_timeline_nav_zoom_badge");
pub const KEY_TIMELINE_NAV_RANGE_BADGE: u64 = timeline_nav_key("daw_timeline_nav_range_badge");

#[derive(Debug, Clone, PartialEq)]
pub enum TimelineNavError {
    NonFiniteInput { field: &'static str },
    InvalidZoomFactor { factor: f32 },
    InvalidViewportSize { width: f32, height: f32 },
    InvalidDeltaTime { dt_seconds: f32 },
    LoopRegionUnavailable,
}

impl fmt::Display for TimelineNavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => write!(f, "参数 {} 必须为有限数值", field),
            Self::InvalidZoomFactor { factor } => write!(f, "缩放倍数无效：{}", factor),
            Self::InvalidViewportSize { width, height } => {
                write!(f, "视口尺寸无效：{}×{}", width, height)
            }
            Self::InvalidDeltaTime { dt_seconds } => write!(f, "帧间隔时间无效：{}", dt_seconds),
            Self::LoopRegionUnavailable => write!(f, "当前工程未设置有效的循环区间"),
        }
    }
}

impl std::error::Error for TimelineNavError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PlayheadFollowMode {
    #[default]
    SmoothScroll,
    PageTurn,
    Off,
}

impl PlayheadFollowMode {
    pub fn from_index(idx: usize) -> Self {
        match idx {
            0 => Self::SmoothScroll,
            1 => Self::PageTurn,
            _ => Self::Off,
        }
    }

    pub fn to_index(self) -> usize {
        match self {
            Self::SmoothScroll => 0,
            Self::PageTurn => 1,
            Self::Off => 2,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SmoothScroll => COPY_FOLLOW_SMOOTH,
            Self::PageTurn => COPY_FOLLOW_PAGE,
            Self::Off => COPY_FOLLOW_OFF,
        }
    }

    pub fn status_message(self) -> &'static str {
        match self {
            Self::SmoothScroll => COPY_STATUS_MODE_SMOOTH,
            Self::PageTurn => COPY_STATUS_MODE_PAGE,
            Self::Off => COPY_STATUS_MODE_OFF,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinimapDragMode {
    PanLens,
    ResizeLeft,
    ResizeRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinimapHitTarget {
    Background,
    LensBody,
    LeftHandle,
    RightHandle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineNavAction {
    ZoomInHorizontal,
    ZoomOutHorizontal,
    ZoomInVertical,
    ZoomOutVertical,
    FitToProject,
    FitToLoop,
    SetFollowModeIndex(usize),
    ResumeFollow,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SmoothZoomState {
    pub target_pixels_per_tick: f32,
    pub target_track_height_px: f32,
    pub anchor_x_px: f32,
    pub anchor_tick: u64,
    pub anchor_y_px: f32,
    pub anchor_track_pos: f32,
    pub damping_lambda: f32,
    pub horizontal_active: bool,
    pub vertical_active: bool,
}

impl Default for SmoothZoomState {
    fn default() -> Self {
        Self {
            target_pixels_per_tick: DEFAULT_PIXELS_PER_TICK,
            target_track_height_px: DEFAULT_TRACK_HEIGHT_PX,
            anchor_x_px: 0.0,
            anchor_tick: 0,
            anchor_y_px: 0.0,
            anchor_track_pos: 0.0,
            damping_lambda: DEFAULT_ZOOM_DAMPING_LAMBDA,
            horizontal_active: false,
            vertical_active: false,
        }
    }
}

impl SmoothZoomState {
    pub fn is_animating(&self) -> bool {
        self.horizontal_active || self.vertical_active
    }

    pub fn sync_from_timeline(&mut self, pixels_per_tick: f32, track_height_px: f32) {
        self.target_pixels_per_tick = pixels_per_tick;
        self.target_track_height_px = track_height_px;
        self.horizontal_active = false;
        self.vertical_active = false;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MinimapDragState {
    pub mode: MinimapDragMode,
    pub origin_pointer_x: f32,
    pub origin_scroll_x_ticks: u64,
    pub origin_visible_span_ticks: u64,
    pub origin_pixels_per_tick: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineNavViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub compact: bool,
    pub minimap_size: Vec2,
}

impl TimelineNavViewportMetrics {
    pub fn from_viewport(width_logical: f32, height_logical: f32, scale_factor: f32) -> Self {
        let w = if width_logical.is_finite() && width_logical > 0.0 {
            width_logical
        } else {
            1280.0
        };
        let h = if height_logical.is_finite() && height_logical > 0.0 {
            height_logical
        } else {
            800.0
        };
        let sf = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        let effective_w = w / sf.max(1.0);
        let compact = w <= COMPACT_VIEWPORT_WIDTH_PX || effective_w <= 900.0;
        let pad = if compact { 16.0 } else { 24.0 };
        let minimap_w = (w - pad).max(240.0);
        let minimap_h = if compact {
            MINIMAP_COMPACT_HEIGHT_PX
        } else {
            MINIMAP_DEFAULT_HEIGHT_PX
        };
        Self {
            width_logical: w,
            height_logical: h,
            scale_factor: sf,
            compact,
            minimap_size: Vec2::new(minimap_w, minimap_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineNavState {
    pub theme: ThemeKind,
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub follow_mode: PlayheadFollowMode,
    pub follow_paused_by_user: bool,
    pub smooth_anchor_ratio: f32,
    pub smooth_zoom: SmoothZoomState,
    pub minimap_drag: Option<MinimapDragState>,
    pub status_message: String,
    pub focused_widget: Option<u64>,
}

impl Default for TimelineNavState {
    fn default() -> Self {
        Self::with_viewport(1280.0, 800.0, 1.0, ThemeKind::Dark)
    }
}

impl TimelineNavState {
    pub fn with_viewport(
        viewport_width: f32,
        viewport_height: f32,
        scale_factor: f32,
        theme: ThemeKind,
    ) -> Self {
        Self {
            theme,
            viewport_width,
            viewport_height,
            scale_factor,
            follow_mode: PlayheadFollowMode::SmoothScroll,
            follow_paused_by_user: false,
            smooth_anchor_ratio: DEFAULT_SMOOTH_ANCHOR_RATIO,
            smooth_zoom: SmoothZoomState::default(),
            minimap_drag: None,
            status_message: COPY_STATUS_READY.to_string(),
            focused_widget: None,
        }
    }

    pub fn metrics(&self) -> TimelineNavViewportMetrics {
        TimelineNavViewportMetrics::from_viewport(
            self.viewport_width,
            self.viewport_height,
            self.scale_factor,
        )
    }

    pub fn is_compact(&self) -> bool {
        self.metrics().compact
    }

    pub fn is_follow_temporarily_paused(&self) -> bool {
        self.follow_paused_by_user && self.follow_mode != PlayheadFollowMode::Off
    }

    pub fn set_follow_mode(&mut self, mode: PlayheadFollowMode) {
        self.follow_mode = mode;
        self.follow_paused_by_user = false;
        self.status_message = mode.status_message().to_string();
    }

    pub fn mark_manual_interaction(&mut self, is_playing: bool) -> bool {
        if is_playing && self.follow_mode != PlayheadFollowMode::Off {
            self.follow_paused_by_user = true;
            self.status_message = COPY_STATUS_FOLLOW_PAUSED.to_string();
            true
        } else {
            false
        }
    }

    pub fn clear_follow_pause(&mut self) {
        self.follow_paused_by_user = false;
        self.status_message = COPY_STATUS_FOLLOW_RESUMED.to_string();
    }
}
