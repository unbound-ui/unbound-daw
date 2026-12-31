use std::collections::{BTreeMap, BTreeSet};

use thiserror::Error;
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::comping_lane_hud_ui::copy::{
    COPY_CURVE_EQUAL_POWER, COPY_CURVE_LINEAR, COPY_CURVE_LOGARITHMIC, COPY_CURVE_S_CURVE,
    COPY_GROUP_ALL_UNLOCKED, COPY_GROUP_UNLOCKED, COPY_MODE_GRID, COPY_MODE_RIPPLE,
    COPY_MODE_SHUFFLE, COPY_MODE_SLIP, COPY_STATUS_AUDITION_UPDATED, COPY_STATUS_FAVORITE_UPDATED,
    COPY_STATUS_GROUP_CHANGED, COPY_STATUS_MODE_CHANGED, COPY_STATUS_MUTE_UPDATED,
    COPY_STATUS_PROTECTION_UPDATED, COPY_STATUS_READY, COPY_STATUS_REDONE,
    COPY_STATUS_SCHEME_CLONED, COPY_STATUS_SCHEME_SWITCHED, COPY_STATUS_SEAM_UPDATED,
    COPY_STATUS_SWIPE_APPLIED, COPY_STATUS_TAKE_SWITCHED, COPY_STATUS_UNDONE,
    format_group_lock_label,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const COMPING_LANE_HUD_MAX_PRIMITIVES: usize = 900;
pub const MAX_VISIBLE_TAKE_LANES: usize = 8;
pub const MAX_TAKE_LANES: usize = 16;
pub const MAX_COMP_SCHEMES: usize = 8;
pub const MAX_HUD_UNDO_DEPTH: usize = 64;
pub const DEFAULT_SEAM_CROSSFADE_MS: f64 = 10.0;
pub const MIN_SEAM_CROSSFADE_MS: f64 = 2.0;
pub const MAX_SEAM_CROSSFADE_MS: f64 = 50.0;
pub const DEFAULT_TIMELINE_TOTAL_TICKS: u64 = 15_360;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TimelineHudEditMode {
    #[default]
    Slip,
    Shuffle,
    Ripple,
    Grid,
}

impl TimelineHudEditMode {
    pub const ALL: [Self; 4] = [Self::Slip, Self::Shuffle, Self::Ripple, Self::Grid];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Slip => COPY_MODE_SLIP,
            Self::Shuffle => COPY_MODE_SHUFFLE,
            Self::Ripple => COPY_MODE_RIPPLE,
            Self::Grid => COPY_MODE_GRID,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Slip => Self::Shuffle,
            Self::Shuffle => Self::Ripple,
            Self::Ripple => Self::Grid,
            Self::Grid => Self::Slip,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum EditGroupLockMode {
    #[default]
    Unlocked,
    LockedGroup {
        group_id: u32,
    },
    AllUnlockedTracks,
}

impl EditGroupLockMode {
    pub fn label_zh(self) -> String {
        match self {
            Self::Unlocked => COPY_GROUP_UNLOCKED.to_string(),
            Self::LockedGroup { group_id } => format_group_lock_label(group_id),
            Self::AllUnlockedTracks => COPY_GROUP_ALL_UNLOCKED.to_string(),
        }
    }

    pub const fn is_locked(self) -> bool {
        !matches!(self, Self::Unlocked)
    }

    pub const fn cycle_next(self, default_group_id: u32) -> Self {
        match self {
            Self::Unlocked => Self::LockedGroup {
                group_id: default_group_id,
            },
            Self::LockedGroup { .. } => Self::AllUnlockedTracks,
            Self::AllUnlockedTracks => Self::Unlocked,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum SeamCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

impl SeamCurveKind {
    pub const ALL: [Self; 4] = [
        Self::EqualPower,
        Self::Linear,
        Self::SCurve,
        Self::Logarithmic,
    ];

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::EqualPower => COPY_CURVE_EQUAL_POWER,
            Self::Linear => COPY_CURVE_LINEAR,
            Self::SCurve => COPY_CURVE_S_CURVE,
            Self::Logarithmic => COPY_CURVE_LOGARITHMIC,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::EqualPower => Self::Linear,
            Self::Linear => Self::SCurve,
            Self::SCurve => Self::Logarithmic,
            Self::Logarithmic => Self::EqualPower,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SeamCrossfadeSpec {
    pub duration_ms: f64,
    pub center_bias: f64,
    pub curve: SeamCurveKind,
    pub zero_cross_snap: bool,
}

impl Default for SeamCrossfadeSpec {
    fn default() -> Self {
        Self {
            duration_ms: DEFAULT_SEAM_CROSSFADE_MS,
            center_bias: 0.0,
            curve: SeamCurveKind::EqualPower,
            zero_cross_snap: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TakeSliceSegmentVm {
    pub slice_id: u64,
    pub take_lane_id: u64,
    pub start_tick: u64,
    pub end_tick: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakeLaneHudVm {
    pub take_lane_id: u64,
    pub take_number: u32,
    pub label: String,
    pub peak_dbfs: f64,
    pub level_norm: f32,
    pub clipped: bool,
    pub favorite: bool,
    pub muted: bool,
    pub auditioning: bool,
    pub locked: bool,
    pub color_index: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompSchemeVm {
    pub scheme_id: u64,
    pub label: String,
    pub segments: Vec<TakeSliceSegmentVm>,
    pub seam: SeamCrossfadeSpec,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistVersionBadgeVm {
    pub version_id: u64,
    pub version_index: u32,
    pub version_count: usize,
    pub label: String,
    pub pinned: bool,
}

impl Default for PlaylistVersionBadgeVm {
    fn default() -> Self {
        Self {
            version_id: 1,
            version_index: 1,
            version_count: 1,
            label: "主唱初版".to_string(),
            pinned: false,
        }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CompingLaneHudError {
    #[error("目标轨道已保护或已冻结，无法执行拼轨切换")]
    TrackProtected,
    #[error("未找到指定的录音泳道：{0}")]
    TakeLaneNotFound(u64),
    #[error("未找到指定的拼轨方案：{0}")]
    SchemeNotFound(u64),
    #[error("拼轨方案数量已达上限（最多 {MAX_COMP_SCHEMES} 个）")]
    SchemeLimitReached,
    #[error("划选区间起止时刻无效")]
    InvalidSwipeRange,
    #[error("接缝交叉淡化时长超出允许范围（2 至 50 毫秒）")]
    InvalidSeamDuration,
    #[error("接缝参数包含非有限数值")]
    NonFiniteSeamParameter,
    #[error("编辑组编号必须大于零")]
    InvalidGroupId,
    #[error("撤销栈已空，无可撤销操作")]
    NothingToUndo,
    #[error("重做栈已空，无可重做操作")]
    NothingToRedo,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CompingLaneHudAction {
    SelectTheme(DawThemeId),
    SelectEditMode(TimelineHudEditMode),
    CycleEditMode,
    SetGroupLock(EditGroupLockMode),
    CycleGroupLock,
    SetTrackProtected(bool),
    SelectTakeLane(u64),
    ToggleTakeAudition(u64),
    ToggleTakeMute(u64),
    ToggleTakeFavorite(u64),
    AssignSwipeRange {
        take_lane_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    SelectScheme(u64),
    CloneActiveScheme {
        label: String,
    },
    UpdateSeam(SeamCrossfadeSpec),
    CycleSeamCurve,
    ToggleZeroCrossSnap,
    ScrollLaneOffset(usize),
    Undo,
    Redo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CompingHudRenderStats {
    pub header_primitives: usize,
    pub scheme_bar_primitives: usize,
    pub lane_rows_primitives: usize,
    pub seam_footer_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompingHudLayoutMetrics {
    pub root_rect: Draw2dRect,
    pub header_rect: Draw2dRect,
    pub scheme_bar_rect: Draw2dRect,
    pub lanes_rect: Draw2dRect,
    pub seam_footer_rect: Draw2dRect,
}

impl CompingHudLayoutMetrics {
    pub fn compute(rect: Draw2dRect) -> Self {
        let pad = 12.0;
        let gap = 8.0;
        let header_h = 48.0;
        let scheme_h = 36.0;
        let footer_h = 48.0;

        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(0.0);

        let header_y = rect.origin.y + pad;
        let scheme_y = header_y + header_h + gap;
        let lanes_y = scheme_y + scheme_h + gap;
        let footer_y = (rect.origin.y + rect.size.y - pad - footer_h).max(lanes_y);
        let lanes_h = (footer_y - gap - lanes_y).max(0.0);

        Self {
            root_rect: rect,
            header_rect: Rect::new(inner_x, header_y, inner_w, header_h),
            scheme_bar_rect: Rect::new(inner_x, scheme_y, inner_w, scheme_h),
            lanes_rect: Rect::new(inner_x, lanes_y, inner_w, lanes_h),
            seam_footer_rect: Rect::new(inner_x, footer_y, inner_w, footer_h),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
struct CompingHudSnapshot {
    active_take_lane_id: Option<u64>,
    active_scheme_id: u64,
    group_lock: EditGroupLockMode,
    edit_mode: TimelineHudEditMode,
    schemes: BTreeMap<u64, CompSchemeVm>,
    lanes: BTreeMap<u64, TakeLaneHudVm>,
    linked_take_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompingLaneHudState {
    pub theme_id: DawThemeId,
    pub edit_mode: TimelineHudEditMode,
    pub group_lock: EditGroupLockMode,
    pub track_protected: bool,
    pub total_ticks: u64,
    pub active_take_lane_id: Option<u64>,
    pub active_scheme_id: u64,
    pub next_scheme_id: u64,
    pub next_slice_id: u64,
    pub lane_scroll_offset: usize,
    pub version_badge: PlaylistVersionBadgeVm,
    pub lanes: BTreeMap<u64, TakeLaneHudVm>,
    pub schemes: BTreeMap<u64, CompSchemeVm>,
    pub linked_take_ids: BTreeSet<u64>,
    pub status_message: String,
    pub revision: u64,
    undo_stack: Vec<CompingHudSnapshot>,
    redo_stack: Vec<CompingHudSnapshot>,
}

impl Default for CompingLaneHudState {
    fn default() -> Self {
        Self::with_sample_takes()
    }
}

impl CompingLaneHudState {
    pub fn empty() -> Self {
        let mut schemes = BTreeMap::new();
        schemes.insert(
            1,
            CompSchemeVm {
                scheme_id: 1,
                label: "方案一".to_string(),
                segments: Vec::new(),
                seam: SeamCrossfadeSpec::default(),
            },
        );

        Self {
            theme_id: DawThemeId::Dark,
            edit_mode: TimelineHudEditMode::Ripple,
            group_lock: EditGroupLockMode::Unlocked,
            track_protected: false,
            total_ticks: DEFAULT_TIMELINE_TOTAL_TICKS,
            active_take_lane_id: None,
            active_scheme_id: 1,
            next_scheme_id: 2,
            next_slice_id: 1,
            lane_scroll_offset: 0,
            version_badge: PlaylistVersionBadgeVm::default(),
            lanes: BTreeMap::new(),
            schemes,
            linked_take_ids: BTreeSet::new(),
            status_message: COPY_STATUS_READY.to_string(),
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn with_sample_takes() -> Self {
        let mut state = Self::empty();
        let samples: [(u64, u32, &str, f64, f32, bool); 4] = [
            (1, 1, "主歌稳健版", -8.4, 0.72, false),
            (2, 2, "副歌爆发版", -4.1, 0.91, true),
            (3, 3, "抒情气声版", -11.2, 0.58, false),
            (4, 4, "高音冲刺版", -3.2, 0.95, false),
        ];
        for (idx, (id, num, label, peak, level, fav)) in samples.into_iter().enumerate() {
            state.lanes.insert(
                id,
                TakeLaneHudVm {
                    take_lane_id: id,
                    take_number: num,
                    label: label.to_string(),
                    peak_dbfs: peak,
                    level_norm: level,
                    clipped: false,
                    favorite: fav,
                    muted: false,
                    auditioning: false,
                    locked: false,
                    color_index: idx,
                },
            );
            state.linked_take_ids.insert(id);
        }
        state.active_take_lane_id = Some(2);
        state.group_lock = EditGroupLockMode::LockedGroup { group_id: 1 };
        if let Some(scheme) = state.schemes.get_mut(&1) {
            scheme.segments = vec![
                TakeSliceSegmentVm {
                    slice_id: 1,
                    take_lane_id: 1,
                    start_tick: 0,
                    end_tick: 3_840,
                },
                TakeSliceSegmentVm {
                    slice_id: 2,
                    take_lane_id: 2,
                    start_tick: 3_840,
                    end_tick: 11_520,
                },
                TakeSliceSegmentVm {
                    slice_id: 3,
                    take_lane_id: 4,
                    start_tick: 11_520,
                    end_tick: DEFAULT_TIMELINE_TOTAL_TICKS,
                },
            ];
        }
        state.next_slice_id = 4;
        state.version_badge = PlaylistVersionBadgeVm {
            version_id: 2,
            version_index: 2,
            version_count: 3,
            label: "副歌爆发版".to_string(),
            pinned: true,
        };
        state
    }

    pub fn active_scheme(&self) -> Option<&CompSchemeVm> {
        self.schemes.get(&self.active_scheme_id)
    }

    pub fn active_seam(&self) -> SeamCrossfadeSpec {
        self.active_scheme()
            .map(|scheme| scheme.seam)
            .unwrap_or_default()
    }

    pub fn undo_count(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_count(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn visible_lanes(&self) -> Vec<&TakeLaneHudVm> {
        self.lanes
            .values()
            .skip(self.lane_scroll_offset)
            .take(MAX_VISIBLE_TAKE_LANES)
            .collect()
    }

    pub fn lane_segments(&self, take_lane_id: u64) -> Vec<&TakeSliceSegmentVm> {
        match self.active_scheme() {
            Some(scheme) => scheme
                .segments
                .iter()
                .filter(|seg| seg.take_lane_id == take_lane_id)
                .collect(),
            None => Vec::new(),
        }
    }

    fn capture_snapshot(&self) -> CompingHudSnapshot {
        CompingHudSnapshot {
            active_take_lane_id: self.active_take_lane_id,
            active_scheme_id: self.active_scheme_id,
            group_lock: self.group_lock,
            edit_mode: self.edit_mode,
            schemes: self.schemes.clone(),
            lanes: self.lanes.clone(),
            linked_take_ids: self.linked_take_ids.clone(),
        }
    }

    fn restore_snapshot(&mut self, snapshot: CompingHudSnapshot) {
        self.active_take_lane_id = snapshot.active_take_lane_id;
        self.active_scheme_id = snapshot.active_scheme_id;
        self.group_lock = snapshot.group_lock;
        self.edit_mode = snapshot.edit_mode;
        self.schemes = snapshot.schemes;
        self.lanes = snapshot.lanes;
        self.linked_take_ids = snapshot.linked_take_ids;
        self.revision = self.revision.saturating_add(1);
    }

    fn push_undo_checkpoint(&mut self) {
        if self.undo_stack.len() >= MAX_HUD_UNDO_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.capture_snapshot());
        self.redo_stack.clear();
    }

    fn ensure_editable(&self) -> Result<(), CompingLaneHudError> {
        if self.track_protected {
            return Err(CompingLaneHudError::TrackProtected);
        }
        Ok(())
    }
}

fn validate_seam_spec(spec: SeamCrossfadeSpec) -> Result<SeamCrossfadeSpec, CompingLaneHudError> {
    if !spec.duration_ms.is_finite() || !spec.center_bias.is_finite() {
        return Err(CompingLaneHudError::NonFiniteSeamParameter);
    }
    if spec.duration_ms < MIN_SEAM_CROSSFADE_MS || spec.duration_ms > MAX_SEAM_CROSSFADE_MS {
        return Err(CompingLaneHudError::InvalidSeamDuration);
    }
    Ok(SeamCrossfadeSpec {
        duration_ms: spec.duration_ms,
        center_bias: spec.center_bias.clamp(-1.0, 1.0),
        curve: spec.curve,
        zero_cross_snap: spec.zero_cross_snap,
    })
}

fn assign_swipe_segments(
    segments: &mut Vec<TakeSliceSegmentVm>,
    take_lane_id: u64,
    start_tick: u64,
    end_tick: u64,
    next_slice_id: &mut u64,
) {
    let mut updated = Vec::with_capacity(segments.len().saturating_add(2));
    for existing in segments.iter() {
        if existing.end_tick <= start_tick || existing.start_tick >= end_tick {
            updated.push(existing.clone());
            continue;
        }
        if existing.start_tick < start_tick {
            updated.push(TakeSliceSegmentVm {
                slice_id: existing.slice_id,
                take_lane_id: existing.take_lane_id,
                start_tick: existing.start_tick,
                end_tick: start_tick,
            });
        }
        if existing.end_tick > end_tick {
            let right_id = *next_slice_id;
            *next_slice_id = next_slice_id.saturating_add(1);
            updated.push(TakeSliceSegmentVm {
                slice_id: right_id,
                take_lane_id: existing.take_lane_id,
                start_tick: end_tick,
                end_tick: existing.end_tick,
            });
        }
    }
    let inserted_id = *next_slice_id;
    *next_slice_id = next_slice_id.saturating_add(1);
    updated.push(TakeSliceSegmentVm {
        slice_id: inserted_id,
        take_lane_id,
        start_tick,
        end_tick,
    });
    updated.sort_by_key(|seg| (seg.start_tick, seg.end_tick, seg.slice_id));
    *segments = updated;
}

pub fn apply_comping_hud_action(
    state: &mut CompingLaneHudState,
    action: CompingLaneHudAction,
) -> Result<(), CompingLaneHudError> {
    match action {
        CompingLaneHudAction::SelectTheme(theme_id) => {
            state.theme_id = theme_id;
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::SelectEditMode(mode) => {
            state.push_undo_checkpoint();
            state.edit_mode = mode;
            state.status_message = COPY_STATUS_MODE_CHANGED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::CycleEditMode => {
            state.push_undo_checkpoint();
            state.edit_mode = state.edit_mode.next();
            state.status_message = COPY_STATUS_MODE_CHANGED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::SetGroupLock(mode) => {
            if let EditGroupLockMode::LockedGroup { group_id: 0 } = mode {
                return Err(CompingLaneHudError::InvalidGroupId);
            }
            state.push_undo_checkpoint();
            state.group_lock = mode;
            state.status_message = COPY_STATUS_GROUP_CHANGED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::CycleGroupLock => {
            state.push_undo_checkpoint();
            state.group_lock = state.group_lock.cycle_next(1);
            state.status_message = COPY_STATUS_GROUP_CHANGED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::SetTrackProtected(is_protected) => {
            state.track_protected = is_protected;
            state.status_message = COPY_STATUS_PROTECTION_UPDATED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::SelectTakeLane(take_lane_id) => {
            state.ensure_editable()?;
            if !state.lanes.contains_key(&take_lane_id) {
                return Err(CompingLaneHudError::TakeLaneNotFound(take_lane_id));
            }
            state.push_undo_checkpoint();
            state.active_take_lane_id = Some(take_lane_id);
            state.status_message = COPY_STATUS_TAKE_SWITCHED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::ToggleTakeAudition(take_lane_id) => {
            if !state.lanes.contains_key(&take_lane_id) {
                return Err(CompingLaneHudError::TakeLaneNotFound(take_lane_id));
            }
            state.push_undo_checkpoint();
            let next_flag = state
                .lanes
                .get(&take_lane_id)
                .map(|lane| !lane.auditioning)
                .unwrap_or(false);
            for lane in state.lanes.values_mut() {
                lane.auditioning = if lane.take_lane_id == take_lane_id {
                    next_flag
                } else {
                    false
                };
            }
            state.status_message = COPY_STATUS_AUDITION_UPDATED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::ToggleTakeMute(take_lane_id) => {
            state.ensure_editable()?;
            state.push_undo_checkpoint();
            let lane = state
                .lanes
                .get_mut(&take_lane_id)
                .ok_or(CompingLaneHudError::TakeLaneNotFound(take_lane_id))?;
            lane.muted = !lane.muted;
            state.status_message = COPY_STATUS_MUTE_UPDATED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::ToggleTakeFavorite(take_lane_id) => {
            state.push_undo_checkpoint();
            let lane = state
                .lanes
                .get_mut(&take_lane_id)
                .ok_or(CompingLaneHudError::TakeLaneNotFound(take_lane_id))?;
            lane.favorite = !lane.favorite;
            state.status_message = COPY_STATUS_FAVORITE_UPDATED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::AssignSwipeRange {
            take_lane_id,
            start_tick,
            end_tick,
        } => {
            state.ensure_editable()?;
            if !state.lanes.contains_key(&take_lane_id) {
                return Err(CompingLaneHudError::TakeLaneNotFound(take_lane_id));
            }
            if end_tick <= start_tick || end_tick > state.total_ticks {
                return Err(CompingLaneHudError::InvalidSwipeRange);
            }
            state.push_undo_checkpoint();
            let scheme_id = state.active_scheme_id;
            let mut next_slice_id = state.next_slice_id;
            let scheme = state
                .schemes
                .get_mut(&scheme_id)
                .ok_or(CompingLaneHudError::SchemeNotFound(scheme_id))?;
            assign_swipe_segments(
                &mut scheme.segments,
                take_lane_id,
                start_tick,
                end_tick,
                &mut next_slice_id,
            );
            state.next_slice_id = next_slice_id;
            state.active_take_lane_id = Some(take_lane_id);
            state.status_message = COPY_STATUS_SWIPE_APPLIED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::SelectScheme(scheme_id) => {
            if !state.schemes.contains_key(&scheme_id) {
                return Err(CompingLaneHudError::SchemeNotFound(scheme_id));
            }
            state.push_undo_checkpoint();
            state.active_scheme_id = scheme_id;
            state.status_message = COPY_STATUS_SCHEME_SWITCHED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::CloneActiveScheme { label } => {
            state.ensure_editable()?;
            if state.schemes.len() >= MAX_COMP_SCHEMES {
                return Err(CompingLaneHudError::SchemeLimitReached);
            }
            let current = state
                .schemes
                .get(&state.active_scheme_id)
                .cloned()
                .ok_or(CompingLaneHudError::SchemeNotFound(state.active_scheme_id))?;
            state.push_undo_checkpoint();
            let new_id = state.next_scheme_id;
            state.next_scheme_id = state.next_scheme_id.saturating_add(1);
            let next_label = if label.trim().is_empty() {
                format!("方案 {new_id}")
            } else {
                label
            };
            state.schemes.insert(
                new_id,
                CompSchemeVm {
                    scheme_id: new_id,
                    label: next_label,
                    segments: current.segments,
                    seam: current.seam,
                },
            );
            state.active_scheme_id = new_id;
            state.status_message = COPY_STATUS_SCHEME_CLONED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::UpdateSeam(spec) => {
            state.ensure_editable()?;
            let validated = validate_seam_spec(spec)?;
            state.push_undo_checkpoint();
            let scheme_id = state.active_scheme_id;
            let scheme = state
                .schemes
                .get_mut(&scheme_id)
                .ok_or(CompingLaneHudError::SchemeNotFound(scheme_id))?;
            scheme.seam = validated;
            state.status_message = COPY_STATUS_SEAM_UPDATED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::CycleSeamCurve => {
            state.ensure_editable()?;
            state.push_undo_checkpoint();
            let scheme_id = state.active_scheme_id;
            let scheme = state
                .schemes
                .get_mut(&scheme_id)
                .ok_or(CompingLaneHudError::SchemeNotFound(scheme_id))?;
            scheme.seam.curve = scheme.seam.curve.next();
            state.status_message = COPY_STATUS_SEAM_UPDATED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::ToggleZeroCrossSnap => {
            state.ensure_editable()?;
            state.push_undo_checkpoint();
            let scheme_id = state.active_scheme_id;
            let scheme = state
                .schemes
                .get_mut(&scheme_id)
                .ok_or(CompingLaneHudError::SchemeNotFound(scheme_id))?;
            scheme.seam.zero_cross_snap = !scheme.seam.zero_cross_snap;
            state.status_message = COPY_STATUS_SEAM_UPDATED.to_string();
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::ScrollLaneOffset(offset) => {
            let max_offset = state.lanes.len().saturating_sub(MAX_VISIBLE_TAKE_LANES);
            state.lane_scroll_offset = offset.min(max_offset);
            state.revision = state.revision.saturating_add(1);
            Ok(())
        }
        CompingLaneHudAction::Undo => {
            let snapshot = state
                .undo_stack
                .pop()
                .ok_or(CompingLaneHudError::NothingToUndo)?;
            let current = state.capture_snapshot();
            state.redo_stack.push(current);
            state.restore_snapshot(snapshot);
            state.status_message = COPY_STATUS_UNDONE.to_string();
            Ok(())
        }
        CompingLaneHudAction::Redo => {
            let snapshot = state
                .redo_stack
                .pop()
                .ok_or(CompingLaneHudError::NothingToRedo)?;
            let current = state.capture_snapshot();
            state.undo_stack.push(current);
            state.restore_snapshot(snapshot);
            state.status_message = COPY_STATUS_REDONE.to_string();
            Ok(())
        }
    }
}
