use thiserror::Error;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::timeline_nav::copy::{
    COPY_ACC_FIT_LOOP, COPY_ACC_FIT_PROJECT, COPY_ACC_FOLLOW_SEGMENTED, COPY_ACC_MINIMAP_CANVAS,
    COPY_ACC_RESUME_FOLLOW, COPY_ACC_TRACK_HEIGHT_DOWN, COPY_ACC_TRACK_HEIGHT_UP, COPY_ACC_ZOOM_IN,
    COPY_ACC_ZOOM_OUT, COPY_STATUS_FIT_LOOP, COPY_STATUS_FIT_PROJECT, COPY_STATUS_FOCUS_MOVED,
    COPY_STATUS_FOLLOW_MODE_UPDATED, COPY_STATUS_FOLLOW_PAUSED, COPY_STATUS_FOLLOW_RESUMED,
    COPY_STATUS_LENS_PANNED, COPY_STATUS_LENS_ZOOMED, COPY_STATUS_READY, COPY_STATUS_SEEKED,
    COPY_STATUS_TRACK_HEIGHT_UPDATED, COPY_STATUS_ZOOM_UPDATED,
};
use crate::views::timeline_nav::follow::{PlayheadFollowMode, PlayheadFollowState};
use crate::views::timeline_nav::minimap::{
    MinimapGeometry, MinimapHitZone, compute_click_seek_scroll, compute_lens_drag_scroll,
    compute_lens_edge_zoom, hit_test_minimap,
};
use crate::views::timeline_nav::zoom::{
    DEFAULT_FIT_PADDING_RATIO, SmoothBidirectionalZoom, TRACK_HEIGHT_STEP_FACTOR, ZOOM_STEP_FACTOR,
};
use crate::views::timeline_nav::{
    KEY_TIMELINE_NAV_FIT_LOOP_BTN, KEY_TIMELINE_NAV_FIT_PROJECT_BTN,
    KEY_TIMELINE_NAV_FOLLOW_SEGMENTED, KEY_TIMELINE_NAV_MINIMAP_CANVAS,
    KEY_TIMELINE_NAV_RESUME_FOLLOW_BTN, KEY_TIMELINE_NAV_TRACK_HEIGHT_DOWN_BTN,
    KEY_TIMELINE_NAV_TRACK_HEIGHT_UP_BTN, KEY_TIMELINE_NAV_ZOOM_IN_BTN,
    KEY_TIMELINE_NAV_ZOOM_OUT_BTN,
};
use crate::views::viewmodel::{
    DEFAULT_PIXELS_PER_TICK, DEFAULT_TRACK_HEIGHT_PX, TimelineViewState,
};

pub const DEFAULT_NAV_VIEWPORT_WIDTH_PX: f32 = 960.0;
pub const DEFAULT_NAV_VIEWPORT_HEIGHT_PX: f32 = 420.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum TimelineNavError {
    #[error("缩放倍率必须为有限正数")]
    InvalidZoomFactor(f32),
    #[error("缩放边界配置无效")]
    InvalidZoomBounds,
    #[error("时间步长必须为有限非负数")]
    InvalidDeltaTime(f32),
    #[error("坐标参数无效")]
    InvalidCoordinate(f32),
    #[error("视口尺寸必须为有限正数")]
    InvalidViewportSize { width_px: f32, height_px: f32 },
    #[error("时间区间无效，终点必须大于起点")]
    InvalidTickRange { start_tick: u64, end_tick: u64 },
    #[error("播放头跟随参数配置无效")]
    InvalidFollowConfig,
    #[error("当前不存在进行中的缩略图拖拽会话")]
    NoActiveMinimapDrag,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimelineViewportWindow {
    pub scroll_x_ticks: u64,
    pub scroll_y_px: f32,
    pub pixels_per_tick: f32,
    pub track_height_px: f32,
    pub viewport_width_px: f32,
    pub viewport_height_px: f32,
}

impl Default for TimelineViewportWindow {
    fn default() -> Self {
        Self {
            scroll_x_ticks: 0,
            scroll_y_px: 0.0,
            pixels_per_tick: DEFAULT_PIXELS_PER_TICK,
            track_height_px: DEFAULT_TRACK_HEIGHT_PX,
            viewport_width_px: DEFAULT_NAV_VIEWPORT_WIDTH_PX,
            viewport_height_px: DEFAULT_NAV_VIEWPORT_HEIGHT_PX,
        }
    }
}

impl TimelineViewportWindow {
    pub fn visible_span_ticks(&self) -> u64 {
        let ppt = self.pixels_per_tick.max(1e-6);
        (f64::from(self.viewport_width_px.max(1.0)) / f64::from(ppt)).ceil() as u64
    }

    pub fn visible_end_tick(&self) -> u64 {
        self.scroll_x_ticks
            .saturating_add(self.visible_span_ticks())
    }

    pub fn tick_to_x(&self, tick: u64) -> f32 {
        (tick as f64 - self.scroll_x_ticks as f64) as f32 * self.pixels_per_tick
    }

    pub fn x_to_tick(&self, x_px: f32) -> u64 {
        let delta = (f64::from(x_px) / f64::from(self.pixels_per_tick.max(1e-6))).round();
        let raw = self.scroll_x_ticks as f64 + delta;
        if raw <= 0.0 { 0 } else { raw as u64 }
    }

    pub fn track_units_to_y(&self, track_units: f64) -> f32 {
        (track_units * f64::from(self.track_height_px) - f64::from(self.scroll_y_px)) as f32
    }

    pub fn sync_from_timeline_view(&mut self, timeline: &TimelineViewState) {
        self.scroll_x_ticks = timeline.scroll_x_ticks;
        self.scroll_y_px = timeline.scroll_y_px.max(0.0);
        self.pixels_per_tick = timeline.pixels_per_tick;
        self.track_height_px = timeline.track_height_px;
    }

    pub fn apply_to_timeline_view(&self, timeline: &mut TimelineViewState) {
        timeline.scroll_x_ticks = self.scroll_x_ticks;
        timeline.scroll_y_px = self.scroll_y_px.max(0.0);
        timeline.pixels_per_tick = self.pixels_per_tick;
        timeline.track_height_px = self.track_height_px;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MinimapDragMode {
    PanLens,
    ResizeLeftEdge,
    ResizeRightEdge,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MinimapDragState {
    pub mode: MinimapDragMode,
    pub origin_pointer_x_px: f32,
    pub origin_scroll_x_ticks: u64,
    pub origin_end_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NavFocusTarget {
    #[default]
    MinimapCanvas,
    FollowMode,
    ResumeFollow,
    ZoomOut,
    ZoomIn,
    FitToProject,
    FitToLoop,
    TrackHeightDown,
    TrackHeightUp,
}

impl NavFocusTarget {
    pub const ALL: [Self; 9] = [
        Self::MinimapCanvas,
        Self::FollowMode,
        Self::ResumeFollow,
        Self::ZoomOut,
        Self::ZoomIn,
        Self::FitToProject,
        Self::FitToLoop,
        Self::TrackHeightDown,
        Self::TrackHeightUp,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::MinimapCanvas => 0,
            Self::FollowMode => 1,
            Self::ResumeFollow => 2,
            Self::ZoomOut => 3,
            Self::ZoomIn => 4,
            Self::FitToProject => 5,
            Self::FitToLoop => 6,
            Self::TrackHeightDown => 7,
            Self::TrackHeightUp => 8,
        }
    }

    pub const fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    pub const fn prev(self) -> Self {
        let len = Self::ALL.len();
        Self::ALL[(self.index() + len - 1) % len]
    }

    pub const fn widget_key(self) -> u64 {
        match self {
            Self::MinimapCanvas => KEY_TIMELINE_NAV_MINIMAP_CANVAS,
            Self::FollowMode => KEY_TIMELINE_NAV_FOLLOW_SEGMENTED,
            Self::ResumeFollow => KEY_TIMELINE_NAV_RESUME_FOLLOW_BTN,
            Self::ZoomOut => KEY_TIMELINE_NAV_ZOOM_OUT_BTN,
            Self::ZoomIn => KEY_TIMELINE_NAV_ZOOM_IN_BTN,
            Self::FitToProject => KEY_TIMELINE_NAV_FIT_PROJECT_BTN,
            Self::FitToLoop => KEY_TIMELINE_NAV_FIT_LOOP_BTN,
            Self::TrackHeightDown => KEY_TIMELINE_NAV_TRACK_HEIGHT_DOWN_BTN,
            Self::TrackHeightUp => KEY_TIMELINE_NAV_TRACK_HEIGHT_UP_BTN,
        }
    }

    pub const fn accessible_label(self) -> &'static str {
        match self {
            Self::MinimapCanvas => COPY_ACC_MINIMAP_CANVAS,
            Self::FollowMode => COPY_ACC_FOLLOW_SEGMENTED,
            Self::ResumeFollow => COPY_ACC_RESUME_FOLLOW,
            Self::ZoomOut => COPY_ACC_ZOOM_OUT,
            Self::ZoomIn => COPY_ACC_ZOOM_IN,
            Self::FitToProject => COPY_ACC_FIT_PROJECT,
            Self::FitToLoop => COPY_ACC_FIT_LOOP,
            Self::TrackHeightDown => COPY_ACC_TRACK_HEIGHT_DOWN,
            Self::TrackHeightUp => COPY_ACC_TRACK_HEIGHT_UP,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TimelineNavAction {
    ClickMinimap {
        x_px: f32,
        total_span_ticks: u64,
        minimap_width_px: f32,
        minimap_height_px: f32,
    },
    BeginMinimapDrag {
        pointer_pos: Vec2,
        total_span_ticks: u64,
        minimap_width_px: f32,
        minimap_height_px: f32,
    },
    UpdateMinimapDrag {
        pointer_x_px: f32,
        total_span_ticks: u64,
        minimap_width_px: f32,
        minimap_height_px: f32,
    },
    EndMinimapDrag,
    HoverMinimap {
        pointer_pos: Option<Vec2>,
        total_span_ticks: u64,
        minimap_width_px: f32,
        minimap_height_px: f32,
    },
    ZoomHorizontalAnchored {
        factor: f32,
        anchor_screen_x_px: f32,
    },
    ZoomVerticalAnchored {
        factor: f32,
        anchor_screen_y_px: f32,
    },
    ZoomBidirectionalAnchored {
        horizontal_factor: f32,
        vertical_factor: f32,
        anchor_screen_x_px: f32,
        anchor_screen_y_px: f32,
    },
    ZoomInStep,
    ZoomOutStep,
    TrackHeightStepUp,
    TrackHeightStepDown,
    FitToProject {
        project_end_tick: u64,
    },
    FitToLoop {
        loop_start_tick: u64,
        loop_end_tick: u64,
    },
    SetFollowMode(PlayheadFollowMode),
    NotifyManualScroll {
        delta_ticks: i64,
        delta_y_px: f32,
    },
    ResumeFollow,
    AdvanceFrame {
        dt_sec: f32,
        playhead_tick: u64,
        is_playing: bool,
    },
    SetTheme(ThemeKind),
    ResizeViewport {
        width_px: f32,
        height_px: f32,
        scale_factor: f32,
    },
    FocusNext,
    FocusPrev,
    FocusTarget(NavFocusTarget),
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimelineNavState {
    pub viewport: TimelineViewportWindow,
    pub zoom: SmoothBidirectionalZoom,
    pub follow: PlayheadFollowState,
    pub drag: Option<MinimapDragState>,
    pub hovered_zone: Option<MinimapHitZone>,
    pub theme: ThemeKind,
    pub scale_factor: f32,
    pub focused_target: NavFocusTarget,
    pub status_message: String,
    pub revision: u64,
    pub is_playing: bool,
}

impl Default for TimelineNavState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl TimelineNavState {
    pub fn new(theme: ThemeKind) -> Self {
        Self {
            viewport: TimelineViewportWindow::default(),
            zoom: SmoothBidirectionalZoom::default(),
            follow: PlayheadFollowState::default(),
            drag: None,
            hovered_zone: None,
            theme,
            scale_factor: 1.0,
            focused_target: NavFocusTarget::MinimapCanvas,
            status_message: COPY_STATUS_READY.to_string(),
            revision: 0,
            is_playing: false,
        }
    }

    pub fn is_dark_theme(&self) -> bool {
        self.theme == ThemeKind::Dark
    }

    pub fn apply_action(&mut self, action: TimelineNavAction) -> Result<bool, TimelineNavError> {
        let changed = match action {
            TimelineNavAction::ClickMinimap {
                x_px,
                total_span_ticks,
                minimap_width_px,
                minimap_height_px,
            } => {
                let geom =
                    MinimapGeometry::new(minimap_width_px, minimap_height_px, total_span_ticks)?;
                let next_scroll =
                    compute_click_seek_scroll(&geom, x_px, self.viewport.visible_span_ticks())?;
                let moved = next_scroll != self.viewport.scroll_x_ticks;
                self.viewport.scroll_x_ticks = next_scroll;
                let paused = self.follow.notify_manual_navigation(self.is_playing);
                self.status_message = if paused {
                    COPY_STATUS_FOLLOW_PAUSED.to_string()
                } else {
                    COPY_STATUS_SEEKED.to_string()
                };
                moved || paused
            }
            TimelineNavAction::BeginMinimapDrag {
                pointer_pos,
                total_span_ticks,
                minimap_width_px,
                minimap_height_px,
            } => {
                if !pointer_pos.x.is_finite() || !pointer_pos.y.is_finite() {
                    return Err(TimelineNavError::InvalidCoordinate(pointer_pos.x));
                }
                let geom =
                    MinimapGeometry::new(minimap_width_px, minimap_height_px, total_span_ticks)?;
                let visible_span = self.viewport.visible_span_ticks();
                let lens = geom.lens_rect(self.viewport.scroll_x_ticks, visible_span);
                let zone = hit_test_minimap(&geom, lens, pointer_pos);
                self.hovered_zone = zone;
                let Some(hit) = zone else {
                    return Ok(false);
                };
                match hit {
                    MinimapHitZone::OverviewTrack => {
                        let next_scroll =
                            compute_click_seek_scroll(&geom, pointer_pos.x, visible_span)?;
                        self.viewport.scroll_x_ticks = next_scroll;
                        self.drag = Some(MinimapDragState {
                            mode: MinimapDragMode::PanLens,
                            origin_pointer_x_px: pointer_pos.x,
                            origin_scroll_x_ticks: next_scroll,
                            origin_end_tick: next_scroll.saturating_add(visible_span),
                        });
                        let paused = self.follow.notify_manual_navigation(self.is_playing);
                        self.status_message = if paused {
                            COPY_STATUS_FOLLOW_PAUSED.to_string()
                        } else {
                            COPY_STATUS_SEEKED.to_string()
                        };
                        true
                    }
                    MinimapHitZone::LensBody => {
                        self.drag = Some(MinimapDragState {
                            mode: MinimapDragMode::PanLens,
                            origin_pointer_x_px: pointer_pos.x,
                            origin_scroll_x_ticks: self.viewport.scroll_x_ticks,
                            origin_end_tick: self.viewport.visible_end_tick(),
                        });
                        let paused = self.follow.notify_manual_navigation(self.is_playing);
                        if paused {
                            self.status_message = COPY_STATUS_FOLLOW_PAUSED.to_string();
                        }
                        true
                    }
                    MinimapHitZone::LensLeftHandle => {
                        self.drag = Some(MinimapDragState {
                            mode: MinimapDragMode::ResizeLeftEdge,
                            origin_pointer_x_px: pointer_pos.x,
                            origin_scroll_x_ticks: self.viewport.scroll_x_ticks,
                            origin_end_tick: self.viewport.visible_end_tick(),
                        });
                        let paused = self.follow.notify_manual_navigation(self.is_playing);
                        if paused {
                            self.status_message = COPY_STATUS_FOLLOW_PAUSED.to_string();
                        }
                        true
                    }
                    MinimapHitZone::LensRightHandle => {
                        self.drag = Some(MinimapDragState {
                            mode: MinimapDragMode::ResizeRightEdge,
                            origin_pointer_x_px: pointer_pos.x,
                            origin_scroll_x_ticks: self.viewport.scroll_x_ticks,
                            origin_end_tick: self.viewport.visible_end_tick(),
                        });
                        let paused = self.follow.notify_manual_navigation(self.is_playing);
                        if paused {
                            self.status_message = COPY_STATUS_FOLLOW_PAUSED.to_string();
                        }
                        true
                    }
                }
            }
            TimelineNavAction::UpdateMinimapDrag {
                pointer_x_px,
                total_span_ticks,
                minimap_width_px,
                minimap_height_px,
            } => {
                let Some(drag) = self.drag else {
                    return Err(TimelineNavError::NoActiveMinimapDrag);
                };
                let geom =
                    MinimapGeometry::new(minimap_width_px, minimap_height_px, total_span_ticks)?;
                let delta_x = pointer_x_px - drag.origin_pointer_x_px;
                match drag.mode {
                    MinimapDragMode::PanLens => {
                        let visible_span = drag
                            .origin_end_tick
                            .saturating_sub(drag.origin_scroll_x_ticks)
                            .max(1);
                        let next_scroll = compute_lens_drag_scroll(
                            &geom,
                            drag.origin_scroll_x_ticks,
                            delta_x,
                            visible_span,
                        )?;
                        let moved = next_scroll != self.viewport.scroll_x_ticks;
                        self.viewport.scroll_x_ticks = next_scroll;
                        if moved {
                            self.status_message = COPY_STATUS_LENS_PANNED.to_string();
                        }
                        moved
                    }
                    MinimapDragMode::ResizeLeftEdge | MinimapDragMode::ResizeRightEdge => {
                        let is_left = drag.mode == MinimapDragMode::ResizeLeftEdge;
                        let (next_scroll, next_ppt) = compute_lens_edge_zoom(
                            &geom,
                            is_left,
                            drag.origin_scroll_x_ticks,
                            drag.origin_end_tick,
                            delta_x,
                            self.viewport.viewport_width_px,
                            self.zoom.bounds,
                        )?;
                        let changed = next_scroll != self.viewport.scroll_x_ticks
                            || (next_ppt - self.viewport.pixels_per_tick).abs() > f32::EPSILON;
                        self.viewport.scroll_x_ticks = next_scroll;
                        self.viewport.pixels_per_tick = next_ppt;
                        self.zoom
                            .sync_immediate(next_ppt, self.viewport.track_height_px)?;
                        if changed {
                            self.status_message = COPY_STATUS_LENS_ZOOMED.to_string();
                        }
                        changed
                    }
                }
            }
            TimelineNavAction::EndMinimapDrag => self.drag.take().is_some(),
            TimelineNavAction::HoverMinimap {
                pointer_pos,
                total_span_ticks,
                minimap_width_px,
                minimap_height_px,
            } => {
                let next_hover = if let Some(pos) = pointer_pos {
                    let geom = MinimapGeometry::new(
                        minimap_width_px,
                        minimap_height_px,
                        total_span_ticks,
                    )?;
                    let lens = geom.lens_rect(
                        self.viewport.scroll_x_ticks,
                        self.viewport.visible_span_ticks(),
                    );
                    hit_test_minimap(&geom, lens, pos)
                } else {
                    None
                };
                let changed = self.hovered_zone != next_hover;
                self.hovered_zone = next_hover;
                changed
            }
            TimelineNavAction::ZoomHorizontalAnchored {
                factor,
                anchor_screen_x_px,
            } => {
                let changed = self.zoom.request_horizontal_zoom(
                    factor,
                    anchor_screen_x_px,
                    self.viewport.scroll_x_ticks,
                    self.viewport.scroll_y_px,
                )?;
                if changed {
                    self.status_message = COPY_STATUS_ZOOM_UPDATED.to_string();
                }
                changed
            }
            TimelineNavAction::ZoomVerticalAnchored {
                factor,
                anchor_screen_y_px,
            } => {
                let changed = self.zoom.request_vertical_zoom(
                    factor,
                    anchor_screen_y_px,
                    self.viewport.scroll_x_ticks,
                    self.viewport.scroll_y_px,
                )?;
                if changed {
                    self.status_message = COPY_STATUS_TRACK_HEIGHT_UPDATED.to_string();
                }
                changed
            }
            TimelineNavAction::ZoomBidirectionalAnchored {
                horizontal_factor,
                vertical_factor,
                anchor_screen_x_px,
                anchor_screen_y_px,
            } => {
                let changed = self.zoom.request_bidirectional_zoom(
                    horizontal_factor,
                    vertical_factor,
                    anchor_screen_x_px,
                    anchor_screen_y_px,
                    self.viewport.scroll_x_ticks,
                    self.viewport.scroll_y_px,
                )?;
                if changed {
                    self.status_message = COPY_STATUS_ZOOM_UPDATED.to_string();
                }
                changed
            }
            TimelineNavAction::ZoomInStep => {
                let center_x = (self.viewport.viewport_width_px * 0.5).max(0.0);
                let changed = self.zoom.request_horizontal_zoom(
                    ZOOM_STEP_FACTOR,
                    center_x,
                    self.viewport.scroll_x_ticks,
                    self.viewport.scroll_y_px,
                )?;
                if changed {
                    self.status_message = COPY_STATUS_ZOOM_UPDATED.to_string();
                }
                changed
            }
            TimelineNavAction::ZoomOutStep => {
                let center_x = (self.viewport.viewport_width_px * 0.5).max(0.0);
                let changed = self.zoom.request_horizontal_zoom(
                    1.0 / ZOOM_STEP_FACTOR,
                    center_x,
                    self.viewport.scroll_x_ticks,
                    self.viewport.scroll_y_px,
                )?;
                if changed {
                    self.status_message = COPY_STATUS_ZOOM_UPDATED.to_string();
                }
                changed
            }
            TimelineNavAction::TrackHeightStepUp => {
                let center_y = (self.viewport.viewport_height_px * 0.5).max(0.0);
                let changed = self.zoom.request_vertical_zoom(
                    TRACK_HEIGHT_STEP_FACTOR,
                    center_y,
                    self.viewport.scroll_x_ticks,
                    self.viewport.scroll_y_px,
                )?;
                if changed {
                    self.status_message = COPY_STATUS_TRACK_HEIGHT_UPDATED.to_string();
                }
                changed
            }
            TimelineNavAction::TrackHeightStepDown => {
                let center_y = (self.viewport.viewport_height_px * 0.5).max(0.0);
                let changed = self.zoom.request_vertical_zoom(
                    1.0 / TRACK_HEIGHT_STEP_FACTOR,
                    center_y,
                    self.viewport.scroll_x_ticks,
                    self.viewport.scroll_y_px,
                )?;
                if changed {
                    self.status_message = COPY_STATUS_TRACK_HEIGHT_UPDATED.to_string();
                }
                changed
            }
            TimelineNavAction::FitToProject { project_end_tick } => {
                let changed = self.zoom.fit_to_range(
                    0,
                    project_end_tick,
                    self.viewport.viewport_width_px,
                    DEFAULT_FIT_PADDING_RATIO,
                    &mut self.viewport.scroll_x_ticks,
                )?;
                self.viewport.pixels_per_tick = self.zoom.current_pixels_per_tick;
                if changed {
                    self.status_message = COPY_STATUS_FIT_PROJECT.to_string();
                }
                changed
            }
            TimelineNavAction::FitToLoop {
                loop_start_tick,
                loop_end_tick,
            } => {
                let changed = self.zoom.fit_to_range(
                    loop_start_tick,
                    loop_end_tick,
                    self.viewport.viewport_width_px,
                    DEFAULT_FIT_PADDING_RATIO,
                    &mut self.viewport.scroll_x_ticks,
                )?;
                self.viewport.pixels_per_tick = self.zoom.current_pixels_per_tick;
                if changed {
                    self.status_message = COPY_STATUS_FIT_LOOP.to_string();
                }
                changed
            }
            TimelineNavAction::SetFollowMode(mode) => {
                let changed = self.follow.set_mode(mode);
                if changed {
                    self.status_message = COPY_STATUS_FOLLOW_MODE_UPDATED.to_string();
                }
                changed
            }
            TimelineNavAction::NotifyManualScroll {
                delta_ticks,
                delta_y_px,
            } => {
                if !delta_y_px.is_finite() {
                    return Err(TimelineNavError::InvalidCoordinate(delta_y_px));
                }
                let prev_x = self.viewport.scroll_x_ticks;
                let prev_y = self.viewport.scroll_y_px;
                if delta_ticks < 0 {
                    self.viewport.scroll_x_ticks = self
                        .viewport
                        .scroll_x_ticks
                        .saturating_sub(delta_ticks.unsigned_abs());
                } else {
                    self.viewport.scroll_x_ticks = self
                        .viewport
                        .scroll_x_ticks
                        .saturating_add(delta_ticks as u64);
                }
                self.viewport.scroll_y_px = (self.viewport.scroll_y_px + delta_y_px).max(0.0);
                let paused = self.follow.notify_manual_navigation(self.is_playing);
                if paused {
                    self.status_message = COPY_STATUS_FOLLOW_PAUSED.to_string();
                }
                paused
                    || self.viewport.scroll_x_ticks != prev_x
                    || (self.viewport.scroll_y_px - prev_y).abs() > f32::EPSILON
            }
            TimelineNavAction::ResumeFollow => {
                let resumed = self.follow.resume_follow();
                if resumed {
                    self.status_message = COPY_STATUS_FOLLOW_RESUMED.to_string();
                }
                resumed
            }
            TimelineNavAction::AdvanceFrame {
                dt_sec,
                playhead_tick,
                is_playing,
            } => {
                let mut any_changed = false;
                if self.is_playing && !is_playing && self.follow.on_transport_stopped() {
                    any_changed = true;
                }
                self.is_playing = is_playing;

                let zoom_moved = self.zoom.step(
                    dt_sec,
                    &mut self.viewport.scroll_x_ticks,
                    &mut self.viewport.scroll_y_px,
                )?;
                if zoom_moved {
                    self.viewport.pixels_per_tick = self.zoom.current_pixels_per_tick;
                    self.viewport.track_height_px = self.zoom.current_track_height_px;
                    any_changed = true;
                }

                let follow_step = self.follow.advance(
                    playhead_tick,
                    self.viewport.scroll_x_ticks,
                    self.viewport.visible_span_ticks(),
                    is_playing,
                    dt_sec,
                )?;
                if follow_step.viewport_moved {
                    self.viewport.scroll_x_ticks = follow_step.next_scroll_x_ticks;
                    any_changed = true;
                }
                any_changed
            }
            TimelineNavAction::SetTheme(theme) => {
                let changed = self.theme != theme;
                self.theme = theme;
                changed
            }
            TimelineNavAction::ResizeViewport {
                width_px,
                height_px,
                scale_factor,
            } => {
                if !width_px.is_finite()
                    || !height_px.is_finite()
                    || !scale_factor.is_finite()
                    || width_px <= 0.0
                    || height_px <= 0.0
                    || scale_factor <= 0.0
                {
                    return Err(TimelineNavError::InvalidViewportSize {
                        width_px,
                        height_px,
                    });
                }
                let changed = (self.viewport.viewport_width_px - width_px).abs() > f32::EPSILON
                    || (self.viewport.viewport_height_px - height_px).abs() > f32::EPSILON
                    || (self.scale_factor - scale_factor).abs() > f32::EPSILON;
                self.viewport.viewport_width_px = width_px;
                self.viewport.viewport_height_px = height_px;
                self.scale_factor = scale_factor;
                changed
            }
            TimelineNavAction::FocusNext => {
                self.focused_target = self.focused_target.next();
                self.status_message = COPY_STATUS_FOCUS_MOVED.to_string();
                true
            }
            TimelineNavAction::FocusPrev => {
                self.focused_target = self.focused_target.prev();
                self.status_message = COPY_STATUS_FOCUS_MOVED.to_string();
                true
            }
            TimelineNavAction::FocusTarget(target) => {
                let changed = self.focused_target != target;
                self.focused_target = target;
                if changed {
                    self.status_message = COPY_STATUS_FOCUS_MOVED.to_string();
                }
                changed
            }
        };

        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        Ok(changed)
    }
}
