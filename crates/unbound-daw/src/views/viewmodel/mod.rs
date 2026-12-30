pub mod actions;
pub mod automation;
pub mod palette;
pub mod piano_roll;
pub mod timeline;
pub mod workspace_action;

use thiserror::Error;
use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::timebase::PPQ;
use unbound_ui::math::Rect;

use crate::bridge::TransportState;
use crate::views::render_layer_cache::{CanvasLayerMask, DirtyRegionSet};

pub use actions::compile_workspace_action;
pub use automation::{
    AUTOMATION_LANE_INNER_PAD_PX, AUTOMATION_TENSION_SNAP_EPSILON, AutomationOverlayState,
    AutomationTargetPreset, TransientAutomationPointDrag, TransientAutomationTensionDrag,
    automation_target_label, automation_target_range, automation_target_track_id,
    automation_value_to_y, evaluate_automation_segment, format_automation_value,
    format_tension_label, y_to_automation_value,
};
pub use palette::{
    DEFAULT_PIANO_KEY_WIDTH_PX, DEFAULT_PIANO_ROW_HEIGHT_PX, DEFAULT_PIXELS_PER_TICK,
    DEFAULT_TRACK_HEIGHT_PX, DEFAULT_VELOCITY_LANE_HEIGHT_PX, MAX_FRAME_PRIMITIVES_BUDGET,
    MAX_PIXELS_PER_TICK, MAX_TRACK_COLOR_INDEX, MIN_PIXELS_PER_TICK, PAD_CYAN_COLOR_INDEX,
    PAD_CYAN_DARK_RGBA, PAD_CYAN_DARK_TOP_RGBA, PAD_CYAN_LIGHT_RGBA, PAD_CYAN_LIGHT_TOP_RGBA,
    TRACK_COLOR_COUNT, track_accent_bar_draw, track_accent_bar_token, track_color_draw,
    track_color_label, track_color_token,
};
pub use piano_roll::{
    DEFAULT_PIANO_SCROLL_TOP_PITCH, MarqueeSelection, NoteDragMode, NoteUpdateSpec,
    PianoRollViewState, TransientNoteDrag,
};
pub use timeline::{
    ClipDragMode, LoopBraceDragMode, TimelineViewState, TransientClipDrag, TransientLoopDrag,
    check_clip_overlap, compute_bar_ruler_step,
};
pub use workspace_action::WorkspaceAction;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuantizeGrid {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl QuantizeGrid {
    pub const ALL: [Self; 6] = [
        Self::Quarter,
        Self::Eighth,
        Self::Sixteenth,
        Self::ThirtySecond,
        Self::EighthTriplet,
        Self::SixteenthTriplet,
    ];

    pub const fn ticks(self) -> u64 {
        match self {
            Self::Quarter => PPQ,
            Self::Eighth => PPQ / 2,
            Self::Sixteenth => PPQ / 4,
            Self::ThirtySecond => PPQ / 8,
            Self::EighthTriplet => PPQ / 3,
            Self::SixteenthTriplet => PPQ / 6,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
            Self::Sixteenth => "1/16",
            Self::ThirtySecond => "1/32",
            Self::EighthTriplet => "1/8T",
            Self::SixteenthTriplet => "1/16T",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Quarter => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
            Self::EighthTriplet => 4,
            Self::SixteenthTriplet => 5,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Quarter,
            1 => Self::Eighth,
            2 => Self::Sixteenth,
            3 => Self::ThirtySecond,
            4 => Self::EighthTriplet,
            _ => Self::SixteenthTriplet,
        }
    }

    pub const fn quantize_tick(self, tick: u64) -> u64 {
        let step = self.ticks();
        let half = step / 2;
        tick.saturating_add(half) / step * step
    }

    pub const fn quantize_duration(self, duration: u64) -> u64 {
        let step = self.ticks();
        let snapped = self.quantize_tick(duration);
        if snapped < step { step } else { snapped }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ViewModelError {
    #[error("音轨不存在")]
    TrackNotFound,
    #[error("片段不存在")]
    ClipNotFound,
    #[error("音频片段不存在")]
    AudioClipNotFound,
    #[error("音频素材不存在")]
    AudioAssetNotFound,
    #[error("音频片段参数无效")]
    InvalidAudioClipParam,
    #[error("音符不存在")]
    NoteNotFound,
    #[error("名称不能为空")]
    EmptyName,
    #[error("区间参数无效")]
    InvalidRange,
    #[error("片段区间与同轨其他片段重叠")]
    ClipOverlap,
    #[error("音符参数无效")]
    InvalidNoteParam,
    #[error("轨道参数无效")]
    InvalidTrackParam,
    #[error("效果节点不存在")]
    NodeNotFound,
    #[error("发送通道不存在")]
    SendNotFound,
    #[error("自动化轨不存在")]
    AutomationLaneNotFound,
    #[error("自动化关键帧不存在")]
    AutomationPointNotFound,
    #[error("自动化参数值无效")]
    InvalidAutomationValue,
    #[error("标识分配溢出")]
    IdOverflow,
}

#[derive(Debug, Clone)]
pub struct FrameInvalidationTracker {
    last_playhead_tick: u64,
    last_was_active: bool,
    layout_generation: u64,
    dirty_regions: DirtyRegionSet,
    last_layer_mask: CanvasLayerMask,
}

impl Default for FrameInvalidationTracker {
    fn default() -> Self {
        Self {
            last_playhead_tick: 0,
            last_was_active: false,
            layout_generation: 0,
            dirty_regions: DirtyRegionSet::new(Rect::new(0.0, 0.0, 1280.0, 800.0)),
            last_layer_mask: CanvasLayerMask::ALL,
        }
    }
}

impl FrameInvalidationTracker {
    pub fn evaluate_tick(
        &mut self,
        transport: TransportState,
        playhead_tick: u64,
        meters_active: bool,
    ) -> DirtyFlags {
        let (flags, _) = self.evaluate_tick_layered(transport, playhead_tick, meters_active);
        flags
    }

    pub fn evaluate_tick_layered(
        &mut self,
        transport: TransportState,
        playhead_tick: u64,
        meters_active: bool,
    ) -> (DirtyFlags, CanvasLayerMask) {
        let is_playing = transport == TransportState::Playing;
        let playhead_moved = playhead_tick != self.last_playhead_tick;
        let is_active = is_playing || meters_active || playhead_moved;
        let needs_paint = is_active || self.last_was_active;

        self.last_playhead_tick = playhead_tick;
        self.last_was_active = is_active;

        if needs_paint {
            self.last_layer_mask = CanvasLayerMask::DYNAMIC_OVERLAY;
            (DirtyFlags::PAINT, CanvasLayerMask::DYNAMIC_OVERLAY)
        } else {
            self.last_layer_mask = CanvasLayerMask::NONE;
            (DirtyFlags::NONE, CanvasLayerMask::NONE)
        }
    }

    pub fn mark_dynamic_region(&mut self, rect: Rect) {
        self.dirty_regions.mark_rect(rect);
        self.last_layer_mask = self.last_layer_mask.union(CanvasLayerMask::DYNAMIC_OVERLAY);
    }

    pub fn mark_static_dirty(&mut self) {
        self.dirty_regions.mark_full_dirty();
        self.last_layer_mask = CanvasLayerMask::ALL;
    }

    pub fn resize_canvas_bounds(&mut self, bounds: Rect) {
        self.dirty_regions.resize_bounds(bounds);
        self.last_layer_mask = CanvasLayerMask::ALL;
    }

    pub fn clear_dirty_regions(&mut self) {
        self.dirty_regions.clear();
        self.last_layer_mask = CanvasLayerMask::NONE;
    }

    pub const fn dirty_regions(&self) -> &DirtyRegionSet {
        &self.dirty_regions
    }

    pub const fn last_layer_mask(&self) -> CanvasLayerMask {
        self.last_layer_mask
    }

    pub fn notify_layout_change(&mut self) -> DirtyFlags {
        self.layout_generation = self.layout_generation.saturating_add(1);
        self.dirty_regions.mark_full_dirty();
        self.last_layer_mask = CanvasLayerMask::ALL;
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub fn layout_generation(&self) -> u64 {
        self.layout_generation
    }
}

pub(crate) fn apply_signed_delta(base: u64, delta: i64) -> u64 {
    if delta < 0 {
        base.saturating_sub(delta.unsigned_abs())
    } else {
        base.saturating_add(delta as u64)
    }
}
