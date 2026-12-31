use thiserror::Error;
use unbound_app::prelude::{AppRuntime, Application};
use unbound_daw_core::comping::{
    CompingCommand, CompingError, CompingHistory, TakeLaneGroup, TakeLaneGroupId, TakeLaneId,
    apply_comping_command, load_project_comping, redo_comping_record, undo_comping_record,
};
use unbound_daw_core::model::Project;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::studio_theme::ssot::DawThemeId;

use super::copy::{
    COPY_STATUS_AUDITION_OFF, COPY_STATUS_AUDITION_ON, COPY_STATUS_CLEANED, COPY_STATUS_FLATTENED,
    COPY_STATUS_READY, COPY_STATUS_REDONE, COPY_STATUS_SWIPED, COPY_STATUS_UNDONE,
};

pub const CROSSFADE_PRESET_MS: [f64; 3] = [5.0, 10.0, 15.0];
pub const MASTER_LANE_HEIGHT_PX: f32 = 44.0;
pub const TAKE_LANE_HEIGHT_PX: f32 = 38.0;
pub const LANE_GAP_PX: f32 = 4.0;
pub const LANE_HEADER_WIDTH_PX: f32 = 128.0;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum CompingViewError {
    #[error("选轨核心操作失败: {0}")]
    Core(#[from] CompingError),
    #[error("当前未选中可用的选轨组")]
    NoActiveGroup,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SwipeDragState {
    pub take_id: TakeLaneId,
    pub anchor_tick: u64,
    pub current_tick: u64,
}

impl SwipeDragState {
    pub const fn normalized_range(self) -> (u64, u64) {
        if self.anchor_tick <= self.current_tick {
            (self.anchor_tick, self.current_tick)
        } else {
            (self.current_tick, self.anchor_tick)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompingLaneLayout {
    pub take_id: TakeLaneId,
    pub header_rect: Rect,
    pub body_rect: Rect,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompingHitTarget {
    MasterOverview,
    TakeHeader(TakeLaneId),
    TakeBody { take_id: TakeLaneId, tick: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompingViewAction {
    ToggleExpanded,
    BeginSwipe {
        take_id: TakeLaneId,
        tick: u64,
    },
    UpdateSwipe {
        tick: u64,
    },
    CommitSwipe {
        bpm_milli: u32,
    },
    CancelSwipe,
    SwipeRange {
        take_id: TakeLaneId,
        start_tick: u64,
        end_tick: u64,
        bpm_milli: u32,
    },
    ToggleAuditionTake(TakeLaneId),
    ToggleTakeFavorite(TakeLaneId),
    CycleMicroCrossfadeMs {
        bpm_milli: u32,
    },
    FlattenComp {
        cleanup_unused_takes: bool,
        bpm_milli: u32,
    },
    CleanupUnusedTakes,
    Undo,
    Redo,
    SetTheme(ThemeKind),
    SetDawTheme(DawThemeId),
}

#[derive(Debug, Clone)]
pub struct CompingViewState {
    pub active_group_id: Option<TakeLaneGroupId>,
    pub active_swipe: Option<SwipeDragState>,
    pub theme: ThemeKind,
    pub theme_id: DawThemeId,
    pub viewport_width: f32,
    pub status_message: String,
    pub history: CompingHistory,
    pub revision: u64,
}

impl Default for CompingViewState {
    fn default() -> Self {
        Self {
            active_group_id: None,
            active_swipe: None,
            theme: ThemeKind::Dark,
            theme_id: DawThemeId::Dark,
            viewport_width: 1280.0,
            status_message: COPY_STATUS_READY.to_string(),
            history: CompingHistory::default(),
            revision: 0,
        }
    }
}

impl CompingViewState {
    pub fn with_group(group_id: TakeLaneGroupId) -> Self {
        Self {
            active_group_id: Some(group_id),
            ..Self::default()
        }
    }

    pub fn is_compact_viewport(&self) -> bool {
        self.viewport_width < 1100.0
    }

    pub fn compute_lane_layouts(
        group: &TakeLaneGroup,
        canvas_w: f32,
    ) -> (Rect, Vec<CompingLaneLayout>) {
        let body_x = LANE_HEADER_WIDTH_PX.min(canvas_w * 0.35);
        let body_w = (canvas_w - body_x - 8.0).max(40.0);
        let master_rect = Rect::new(body_x, 4.0, body_w, MASTER_LANE_HEIGHT_PX);

        let mut lanes = Vec::new();
        if group.expanded {
            let mut y = master_rect.origin.y + master_rect.size.y + LANE_GAP_PX;
            for lane in &group.lanes {
                lanes.push(CompingLaneLayout {
                    take_id: lane.id,
                    header_rect: Rect::new(4.0, y, (body_x - 8.0).max(24.0), TAKE_LANE_HEIGHT_PX),
                    body_rect: Rect::new(body_x, y, body_w, TAKE_LANE_HEIGHT_PX),
                });
                y += TAKE_LANE_HEIGHT_PX + LANE_GAP_PX;
            }
        }
        (master_rect, lanes)
    }

    pub fn x_to_tick(group: &TakeLaneGroup, body_rect: Rect, x: f32) -> u64 {
        let span_ticks = group.end_tick.saturating_sub(group.start_tick);
        if span_ticks == 0 || body_rect.size.x <= 0.0 {
            return group.start_tick;
        }
        let ratio = ((x - body_rect.origin.x) / body_rect.size.x).clamp(0.0, 1.0);
        let offset = (f64::from(ratio) * (span_ticks as f64)).round() as u64;
        group.start_tick.saturating_add(offset).min(group.end_tick)
    }

    pub fn tick_to_x(group: &TakeLaneGroup, body_rect: Rect, tick: u64) -> f32 {
        let span_ticks = group.end_tick.saturating_sub(group.start_tick);
        if span_ticks == 0 {
            return body_rect.origin.x;
        }
        let clamped = tick.clamp(group.start_tick, group.end_tick);
        let ratio = (clamped - group.start_tick) as f64 / (span_ticks as f64);
        body_rect.origin.x + (ratio as f32) * body_rect.size.x
    }

    pub fn hit_test(group: &TakeLaneGroup, canvas_w: f32, point: Vec2) -> Option<CompingHitTarget> {
        let (master_rect, lanes) = Self::compute_lane_layouts(group, canvas_w);
        if rect_contains(master_rect, point) {
            return Some(CompingHitTarget::MasterOverview);
        }
        for lane in lanes {
            if rect_contains(lane.header_rect, point) {
                return Some(CompingHitTarget::TakeHeader(lane.take_id));
            }
            if rect_contains(lane.body_rect, point) {
                let tick = Self::x_to_tick(group, lane.body_rect, point.x);
                return Some(CompingHitTarget::TakeBody {
                    take_id: lane.take_id,
                    tick,
                });
            }
        }
        None
    }

    pub fn apply_action(
        &mut self,
        project: &mut Project,
        action: CompingViewAction,
    ) -> Result<bool, CompingViewError> {
        match action {
            CompingViewAction::SetTheme(theme) => {
                let next_theme_id = DawThemeId::from_theme_kind(theme);
                let changed = self.theme != theme || self.theme_id != next_theme_id;
                self.theme = theme;
                self.theme_id = next_theme_id;
                if changed {
                    self.revision = self.revision.saturating_add(1);
                }
                return Ok(changed);
            }
            CompingViewAction::SetDawTheme(theme_id) => {
                let next_kind = theme_id.theme_kind();
                let changed = self.theme_id != theme_id || self.theme != next_kind;
                self.theme_id = theme_id;
                self.theme = next_kind;
                if changed {
                    self.revision = self.revision.saturating_add(1);
                }
                return Ok(changed);
            }
            CompingViewAction::BeginSwipe { take_id, tick } => {
                self.active_swipe = Some(SwipeDragState {
                    take_id,
                    anchor_tick: tick,
                    current_tick: tick,
                });
                self.revision = self.revision.saturating_add(1);
                return Ok(true);
            }
            CompingViewAction::UpdateSwipe { tick } => {
                if let Some(swipe) = &mut self.active_swipe {
                    let changed = swipe.current_tick != tick;
                    swipe.current_tick = tick;
                    if changed {
                        self.revision = self.revision.saturating_add(1);
                    }
                    return Ok(changed);
                }
                return Ok(false);
            }
            CompingViewAction::CancelSwipe => {
                let had = self.active_swipe.take().is_some();
                if had {
                    self.revision = self.revision.saturating_add(1);
                }
                return Ok(had);
            }
            CompingViewAction::Undo => {
                let Some(record) = self.history.pop_undo() else {
                    return Ok(false);
                };
                undo_comping_record(project, &record)?;
                self.history.push_redo(record);
                self.active_swipe = None;
                self.status_message = COPY_STATUS_UNDONE.to_string();
                self.revision = self.revision.saturating_add(1);
                return Ok(true);
            }
            CompingViewAction::Redo => {
                let Some(record) = self.history.pop_redo() else {
                    return Ok(false);
                };
                redo_comping_record(project, &record)?;
                self.history.push_undo_without_clearing_redo(record);
                self.active_swipe = None;
                self.status_message = COPY_STATUS_REDONE.to_string();
                self.revision = self.revision.saturating_add(1);
                return Ok(true);
            }
            _ => {}
        }

        let group_id = self
            .active_group_id
            .ok_or(CompingViewError::NoActiveGroup)?;
        let current_state = load_project_comping(project)?;
        let current_group = current_state
            .groups
            .get(&group_id)
            .ok_or(CompingError::GroupNotFound(group_id))?;

        let (command, next_status) = match action {
            CompingViewAction::ToggleExpanded => (
                CompingCommand::SetExpanded {
                    group_id,
                    expanded: !current_group.expanded,
                },
                COPY_STATUS_READY,
            ),
            CompingViewAction::CommitSwipe { bpm_milli } => {
                let Some(drag) = self.active_swipe.take() else {
                    return Ok(false);
                };
                let (start_tick, end_tick) = drag.normalized_range();
                if start_tick >= end_tick {
                    self.revision = self.revision.saturating_add(1);
                    return Ok(true);
                }
                (
                    CompingCommand::SwipeSelect {
                        group_id,
                        take_id: drag.take_id,
                        start_tick,
                        end_tick,
                        bpm_milli,
                    },
                    COPY_STATUS_SWIPED,
                )
            }
            CompingViewAction::SwipeRange {
                take_id,
                start_tick,
                end_tick,
                bpm_milli,
            } => (
                CompingCommand::SwipeSelect {
                    group_id,
                    take_id,
                    start_tick,
                    end_tick,
                    bpm_milli,
                },
                COPY_STATUS_SWIPED,
            ),
            CompingViewAction::ToggleAuditionTake(take_id) => {
                let next = if current_group.audition_take_id == Some(take_id) {
                    None
                } else {
                    Some(take_id)
                };
                let msg = if next.is_some() {
                    COPY_STATUS_AUDITION_ON
                } else {
                    COPY_STATUS_AUDITION_OFF
                };
                (
                    CompingCommand::SetAuditionTake {
                        group_id,
                        take_id: next,
                    },
                    msg,
                )
            }
            CompingViewAction::ToggleTakeFavorite(take_id) => {
                let current_fav = current_group
                    .lane(take_id)
                    .ok_or(CompingError::TakeNotFound { group_id, take_id })?
                    .favorite;
                (
                    CompingCommand::SetTakeFavorite {
                        group_id,
                        take_id,
                        favorite: !current_fav,
                    },
                    COPY_STATUS_READY,
                )
            }
            CompingViewAction::CycleMicroCrossfadeMs { bpm_milli } => {
                let current_ms = current_group.micro_crossfade_ms;
                let next_ms = CROSSFADE_PRESET_MS
                    .iter()
                    .copied()
                    .find(|&preset| preset > current_ms + 0.5)
                    .unwrap_or(CROSSFADE_PRESET_MS[0]);
                (
                    CompingCommand::SetMicroCrossfadeMs {
                        group_id,
                        duration_ms: next_ms,
                        bpm_milli,
                    },
                    COPY_STATUS_READY,
                )
            }
            CompingViewAction::FlattenComp {
                cleanup_unused_takes,
                bpm_milli,
            } => (
                CompingCommand::FlattenComp {
                    group_id,
                    cleanup_unused_takes,
                    bpm_milli,
                },
                COPY_STATUS_FLATTENED,
            ),
            CompingViewAction::CleanupUnusedTakes => (
                CompingCommand::CleanupUnusedTakes { group_id },
                COPY_STATUS_CLEANED,
            ),
            CompingViewAction::SetTheme(_)
            | CompingViewAction::SetDawTheme(_)
            | CompingViewAction::BeginSwipe { .. }
            | CompingViewAction::UpdateSwipe { .. }
            | CompingViewAction::CancelSwipe
            | CompingViewAction::Undo
            | CompingViewAction::Redo => return Ok(false),
        };

        let record = apply_comping_command(project, &command)?;
        self.history.push(record);
        self.status_message = next_status.to_string();
        self.revision = self.revision.saturating_add(1);
        Ok(true)
    }
}

fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

pub fn apply_comping_view_action<A: Application>(
    state: &mut CompingViewState,
    project: &mut Project,
    runtime: &mut AppRuntime<A>,
    action: CompingViewAction,
) -> Result<bool, CompingViewError> {
    let result = state.apply_action(project, action);
    if matches!(result, Ok(true)) || result.is_err() {
        runtime.invalidate();
    }
    result
}
