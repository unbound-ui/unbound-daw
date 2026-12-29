use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::bus::{BusError, TransactionBus};
use unbound_daw_core::id::{AutomationPointId, ClipId, NoteId, TrackId};
use unbound_daw_core::patch::NodeRegistry;
use unbound_ui::theme::ThemeKind;

use crate::views::piano_roll_lanes::cc_curves::{
    commit_cc_reset_lane, commit_cc_scale_selected, commit_pitch_bend_reset_zero,
};
use crate::views::piano_roll_lanes::copy::{
    COPY_STATUS_LANE_RESET, COPY_STATUS_PB_RESET, COPY_STATUS_RAMP_APPLIED, COPY_STATUS_REDONE,
    COPY_STATUS_SCALED, COPY_STATUS_STACK_UPDATED, COPY_STATUS_UNDONE,
};
use crate::views::piano_roll_lanes::velocity_ramp::{
    commit_velocity_ramp, commit_velocity_reset, commit_velocity_scale,
};

pub const LANE_VELOCITY_MIN: i32 = 1;
pub const LANE_VELOCITY_MAX: i32 = 127;
pub const LANE_VELOCITY_DEFAULT: i32 = 100;

pub const LANE_CC_MIN: i32 = 0;
pub const LANE_CC_MAX: i32 = 127;
pub const LANE_SUSTAIN_THRESHOLD: i32 = 64;

pub const LANE_PITCH_BEND_MIN: i32 = -8192;
pub const LANE_PITCH_BEND_MAX: i32 = 8191;
pub const LANE_PITCH_BEND_CENTER: i32 = 0;
pub const LANE_PITCH_BEND_DEFAULT_SEMITONES: f32 = 2.0;

pub const LANE_MIN_HEIGHT_PX: f32 = 72.0;
pub const LANE_DEFAULT_HEIGHT_PX: f32 = 108.0;
pub const LANE_MAX_HEIGHT_PX: f32 = 240.0;
pub const LANE_COLLAPSED_HEIGHT_PX: f32 = 28.0;
pub const LANE_HEIGHT_STEP_PX: f32 = 24.0;
pub const LANE_NARROW_VIEWPORT_BREAKPOINT_PX: f32 = 880.0;
pub const LANE_HEADER_WIDTH_PX: f32 = 148.0;
pub const LANE_HEADER_COMPACT_WIDTH_PX: f32 = 104.0;
pub const LANE_SCALE_DOWN_FACTOR: f32 = 0.9;
pub const LANE_SCALE_UP_FACTOR: f32 = 1.1;

const fn lanes_key(name: &str) -> u64 {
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

pub const KEY_LANES_ROOT: u64 = lanes_key("daw_pr_lanes_root");
pub const KEY_LANES_TOOLBAR: u64 = lanes_key("daw_pr_lanes_toolbar");
pub const KEY_LANES_STACK_BAR: u64 = lanes_key("daw_pr_lanes_stack_bar");
pub const KEY_LANES_MODE_SEG: u64 = lanes_key("daw_pr_lanes_mode_seg");
pub const KEY_LANES_TAB_SEG: u64 = lanes_key("daw_pr_lanes_tab_seg");
pub const KEY_LANES_TOOL_SEG: u64 = lanes_key("daw_pr_lanes_tool_seg");
pub const KEY_LANES_CURVE_SEG: u64 = lanes_key("daw_pr_lanes_curve_seg");
pub const KEY_LANES_APPLY_RAMP_BTN: u64 = lanes_key("daw_pr_lanes_apply_ramp_btn");
pub const KEY_LANES_PB_RESET_BTN: u64 = lanes_key("daw_pr_lanes_pb_reset_btn");
pub const KEY_LANES_SCALE_DOWN_BTN: u64 = lanes_key("daw_pr_lanes_scale_down_btn");
pub const KEY_LANES_SCALE_UP_BTN: u64 = lanes_key("daw_pr_lanes_scale_up_btn");
pub const KEY_LANES_RESET_BTN: u64 = lanes_key("daw_pr_lanes_reset_btn");
pub const KEY_LANES_UNDO_BTN: u64 = lanes_key("daw_pr_lanes_undo_btn");
pub const KEY_LANES_REDO_BTN: u64 = lanes_key("daw_pr_lanes_redo_btn");
pub const KEY_LANES_SUSTAIN_MODE_BTN: u64 = lanes_key("daw_pr_lanes_sustain_mode_btn");

pub const fn lane_canvas_key(kind: ExprLaneKind) -> u64 {
    lanes_key("daw_pr_lanes_canvas") ^ ((kind.index() as u64) + 1)
}

pub const fn lane_stack_toggle_key(kind: ExprLaneKind) -> u64 {
    lanes_key("daw_pr_lanes_stack_toggle") ^ ((kind.index() as u64) + 1)
}

pub const fn lane_collapse_key(kind: ExprLaneKind) -> u64 {
    lanes_key("daw_pr_lanes_collapse") ^ ((kind.index() as u64) + 1)
}

pub const fn lane_maximize_key(kind: ExprLaneKind) -> u64 {
    lanes_key("daw_pr_lanes_maximize") ^ ((kind.index() as u64) + 1)
}

pub const fn lane_resize_dec_key(kind: ExprLaneKind) -> u64 {
    lanes_key("daw_pr_lanes_resize_dec") ^ ((kind.index() as u64) + 1)
}

pub const fn lane_resize_inc_key(kind: ExprLaneKind) -> u64 {
    lanes_key("daw_pr_lanes_resize_inc") ^ ((kind.index() as u64) + 1)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum ExprLaneKind {
    #[default]
    Velocity,
    PitchBend,
    ModWheelCc1,
    SustainCc64,
}

impl ExprLaneKind {
    pub const ALL: [Self; 4] = [
        Self::Velocity,
        Self::PitchBend,
        Self::ModWheelCc1,
        Self::SustainCc64,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Velocity => 0,
            Self::PitchBend => 1,
            Self::ModWheelCc1 => 2,
            Self::SustainCc64 => 3,
        }
    }

    pub const fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::PitchBend,
            2 => Self::ModWheelCc1,
            3 => Self::SustainCc64,
            _ => Self::Velocity,
        }
    }

    pub const fn min_value(self) -> i32 {
        match self {
            Self::Velocity => LANE_VELOCITY_MIN,
            Self::PitchBend => LANE_PITCH_BEND_MIN,
            Self::ModWheelCc1 | Self::SustainCc64 => LANE_CC_MIN,
        }
    }

    pub const fn max_value(self) -> i32 {
        match self {
            Self::Velocity => LANE_VELOCITY_MAX,
            Self::PitchBend => LANE_PITCH_BEND_MAX,
            Self::ModWheelCc1 | Self::SustainCc64 => LANE_CC_MAX,
        }
    }

    pub const fn default_value(self) -> i32 {
        match self {
            Self::Velocity => LANE_VELOCITY_DEFAULT,
            Self::PitchBend => LANE_PITCH_BEND_CENTER,
            Self::ModWheelCc1 | Self::SustainCc64 => 0,
        }
    }

    pub const fn is_bipolar(self) -> bool {
        matches!(self, Self::PitchBend)
    }

    pub const fn storage_tag(self) -> Option<&'static str> {
        match self {
            Self::Velocity => None,
            Self::PitchBend => Some("pitch_bend"),
            Self::ModWheelCc1 => Some("mod_wheel"),
            Self::SustainCc64 => Some("sustain_cc64"),
        }
    }

    pub fn normalize(self, value: i32) -> f32 {
        let clamped = value.clamp(self.min_value(), self.max_value());
        let span = (self.max_value() - self.min_value()) as f32;
        if span <= 0.0 {
            return 0.0;
        }
        ((clamped - self.min_value()) as f32 / span).clamp(0.0, 1.0)
    }

    pub fn denormalize(self, norm: f32) -> i32 {
        let clamped = if norm.is_finite() {
            norm.clamp(0.0, 1.0)
        } else if self.is_bipolar() {
            0.5
        } else {
            0.0
        };
        let min_v = self.min_value() as f32;
        let max_v = self.max_value() as f32;
        (min_v + (max_v - min_v) * clamped)
            .round()
            .clamp(min_v, max_v) as i32
    }

    pub fn value_to_bus_f64(self, value: i32) -> f64 {
        let clamped = value.clamp(self.min_value(), self.max_value());
        if self.is_bipolar() {
            if clamped >= 0 {
                (f64::from(clamped) / f64::from(LANE_PITCH_BEND_MAX)).clamp(0.0, 1.0)
            } else {
                (f64::from(clamped) / f64::from(-LANE_PITCH_BEND_MIN)).clamp(-1.0, 0.0)
            }
        } else {
            let norm = f64::from(self.normalize(clamped));
            (norm * 2.0 - 1.0).clamp(-1.0, 1.0)
        }
    }

    pub fn bus_f64_to_value(self, raw: f64) -> i32 {
        let clamped = if raw.is_finite() {
            raw.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        if self.is_bipolar() {
            if clamped >= 0.0 {
                (clamped * f64::from(LANE_PITCH_BEND_MAX))
                    .round()
                    .clamp(0.0, f64::from(LANE_PITCH_BEND_MAX)) as i32
            } else {
                (clamped * f64::from(-LANE_PITCH_BEND_MIN))
                    .round()
                    .clamp(f64::from(LANE_PITCH_BEND_MIN), 0.0) as i32
            }
        } else {
            let norm = ((clamped + 1.0) * 0.5).clamp(0.0, 1.0) as f32;
            self.denormalize(norm)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LaneEditTool {
    #[default]
    Draw,
    Ramp,
    MarqueeScale,
    Eraser,
}

impl LaneEditTool {
    pub const fn index(self) -> usize {
        match self {
            Self::Draw => 0,
            Self::Ramp => 1,
            Self::MarqueeScale => 2,
            Self::Eraser => 3,
        }
    }

    pub const fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::Ramp,
            2 => Self::MarqueeScale,
            3 => Self::Eraser,
            _ => Self::Draw,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LaneDisplayMode {
    #[default]
    SingleTab,
    MultiStack,
}

impl LaneDisplayMode {
    pub const fn index(self) -> usize {
        match self {
            Self::SingleTab => 0,
            Self::MultiStack => 1,
        }
    }

    pub const fn from_index(idx: usize) -> Self {
        match idx {
            1 => Self::MultiStack,
            _ => Self::SingleTab,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum RampCurveShape {
    #[default]
    Linear,
    ConvexCrescendo,
    ConcaveDecrescendo,
    Custom(f32),
}

impl RampCurveShape {
    pub fn tension(self) -> f32 {
        match self {
            Self::Linear => 0.0,
            Self::ConvexCrescendo => 0.65,
            Self::ConcaveDecrescendo => -0.65,
            Self::Custom(t) => {
                if t.is_finite() {
                    t.clamp(-1.0, 1.0)
                } else {
                    0.0
                }
            }
        }
    }

    pub const fn preset_index(self) -> usize {
        match self {
            Self::Linear | Self::Custom(_) => 0,
            Self::ConvexCrescendo => 1,
            Self::ConcaveDecrescendo => 2,
        }
    }

    pub const fn from_preset_index(idx: usize) -> Self {
        match idx {
            1 => Self::ConvexCrescendo,
            2 => Self::ConcaveDecrescendo,
            _ => Self::Linear,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneSlotConfig {
    pub kind: ExprLaneKind,
    pub visible_in_stack: bool,
    pub collapsed: bool,
    pub height_px: f32,
    pub sustain_smooth_curve: bool,
    pub pitch_bend_range_semitones: f32,
}

impl LaneSlotConfig {
    pub const fn new(kind: ExprLaneKind, visible_in_stack: bool) -> Self {
        Self {
            kind,
            visible_in_stack,
            collapsed: false,
            height_px: LANE_DEFAULT_HEIGHT_PX,
            sustain_smooth_curve: false,
            pitch_bend_range_semitones: LANE_PITCH_BEND_DEFAULT_SEMITONES,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityRampDraft {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_velocity: i32,
    pub end_velocity: i32,
    pub curve: RampCurveShape,
    pub active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarqueeSelectionRect {
    pub lane: ExprLaneKind,
    pub start_tick: u64,
    pub end_tick: u64,
    pub min_norm: f32,
    pub max_norm: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityStemDisplay {
    pub note_id: NoteId,
    pub tick: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub ghost_velocity: Option<u8>,
    pub selected: bool,
    pub hovered: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CcCurvePointDisplay {
    pub id_raw: u64,
    pub tick: u64,
    pub value: i32,
    pub normalized: f32,
    pub tension: f32,
    pub selected: bool,
    pub hovered: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MultiChannelExprAction {
    SetDisplayMode(LaneDisplayMode),
    SelectActiveLane(ExprLaneKind),
    ToggleLaneInStack(ExprLaneKind),
    ToggleLaneCollapsed(ExprLaneKind),
    ToggleMaximizeLane(ExprLaneKind),
    ResizeLaneHeight { lane: ExprLaneKind, delta_px: f32 },
    SetLaneHeight { lane: ExprLaneKind, height_px: f32 },
    SelectTool(LaneEditTool),
    SelectRampCurve(RampCurveShape),
    ToggleSustainCurveMode,
    ApplyVelocityRamp,
    ResetPitchBendToZero,
    ScaleSelectedValues(f32),
    ResetActiveLane,
    Undo,
    Redo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiChannelExprState {
    pub display_mode: LaneDisplayMode,
    pub active_lane: ExprLaneKind,
    pub maximized_lane: Option<ExprLaneKind>,
    pub active_tool: LaneEditTool,
    pub ramp_curve: RampCurveShape,
    pub ramp_draft: Option<VelocityRampDraft>,
    pub marquee: Option<MarqueeSelectionRect>,
    pub slots: [LaneSlotConfig; 4],
    pub selected_points: BTreeMap<ExprLaneKind, BTreeSet<AutomationPointId>>,
    pub hovered_node: Option<(ExprLaneKind, u64)>,
    pub hovered_tension_segment: Option<(ExprLaneKind, usize)>,
    pub theme: ThemeKind,
    pub viewport_width: f32,
    pub scale_factor: f32,
    pub last_status: Option<String>,
}

impl Default for MultiChannelExprState {
    fn default() -> Self {
        Self {
            display_mode: LaneDisplayMode::SingleTab,
            active_lane: ExprLaneKind::Velocity,
            maximized_lane: None,
            active_tool: LaneEditTool::Draw,
            ramp_curve: RampCurveShape::Linear,
            ramp_draft: None,
            marquee: None,
            slots: [
                LaneSlotConfig::new(ExprLaneKind::Velocity, true),
                LaneSlotConfig::new(ExprLaneKind::PitchBend, true),
                LaneSlotConfig::new(ExprLaneKind::ModWheelCc1, false),
                LaneSlotConfig::new(ExprLaneKind::SustainCc64, false),
            ],
            selected_points: BTreeMap::new(),
            hovered_node: None,
            hovered_tension_segment: None,
            theme: ThemeKind::Dark,
            viewport_width: 1280.0,
            scale_factor: 1.0,
            last_status: None,
        }
    }
}

impl MultiChannelExprState {
    pub fn with_viewport(viewport_width: f32, scale_factor: f32, theme: ThemeKind) -> Self {
        Self {
            theme,
            viewport_width: if viewport_width.is_finite() {
                viewport_width.max(320.0)
            } else {
                1280.0
            },
            scale_factor: if scale_factor.is_finite() {
                scale_factor.clamp(1.0, 3.0)
            } else {
                1.0
            },
            ..Self::default()
        }
    }

    pub fn effective_logical_width(&self) -> f32 {
        let scale = if self.scale_factor.is_finite() {
            self.scale_factor.max(1.0)
        } else {
            1.0
        };
        let width = if self.viewport_width.is_finite() {
            self.viewport_width.max(320.0)
        } else {
            1280.0
        };
        width / scale
    }

    pub fn is_narrow_viewport(&self) -> bool {
        self.effective_logical_width() < LANE_NARROW_VIEWPORT_BREAKPOINT_PX
    }

    pub fn slot(&self, kind: ExprLaneKind) -> &LaneSlotConfig {
        &self.slots[kind.index()]
    }

    pub fn slot_mut(&mut self, kind: ExprLaneKind) -> &mut LaneSlotConfig {
        &mut self.slots[kind.index()]
    }

    pub fn visible_lanes(&self) -> Vec<ExprLaneKind> {
        if let Some(max_lane) = self.maximized_lane {
            return vec![max_lane];
        }
        match self.display_mode {
            LaneDisplayMode::SingleTab => vec![self.active_lane],
            LaneDisplayMode::MultiStack => {
                let mut lanes: Vec<ExprLaneKind> = self
                    .slots
                    .iter()
                    .filter(|s| s.visible_in_stack)
                    .map(|s| s.kind)
                    .collect();
                if lanes.is_empty() {
                    lanes.push(self.active_lane);
                }
                lanes
            }
        }
    }

    pub fn effective_lane_height(&self, kind: ExprLaneKind) -> f32 {
        let slot = self.slot(kind);
        if slot.collapsed && self.maximized_lane != Some(kind) {
            return LANE_COLLAPSED_HEIGHT_PX;
        }
        let base = if slot.height_px.is_finite() {
            slot.height_px.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX)
        } else {
            LANE_DEFAULT_HEIGHT_PX
        };
        if self.maximized_lane == Some(kind) {
            (base * 1.45).clamp(LANE_DEFAULT_HEIGHT_PX, LANE_MAX_HEIGHT_PX)
        } else {
            base
        }
    }

    pub fn total_stack_height(&self) -> f32 {
        let visible = self.visible_lanes();
        let sum: f32 = visible
            .iter()
            .map(|&k| self.effective_lane_height(k))
            .sum();
        let gaps = visible.len().saturating_sub(1) as f32 * 6.0;
        sum + gaps
    }

    pub fn selected_points_for(&self, kind: ExprLaneKind) -> BTreeSet<AutomationPointId> {
        self.selected_points.get(&kind).cloned().unwrap_or_default()
    }

    pub fn set_selected_points(
        &mut self,
        kind: ExprLaneKind,
        points: BTreeSet<AutomationPointId>,
    ) {
        if points.is_empty() {
            self.selected_points.remove(&kind);
        } else {
            self.selected_points.insert(kind, points);
        }
    }

    pub fn begin_velocity_ramp(&mut self, start_tick: u64, start_velocity: i32) {
        let clamped = start_velocity.clamp(LANE_VELOCITY_MIN, LANE_VELOCITY_MAX);
        self.ramp_draft = Some(VelocityRampDraft {
            start_tick,
            end_tick: start_tick,
            start_velocity: clamped,
            end_velocity: clamped,
            curve: self.ramp_curve,
            active: true,
        });
    }

    pub fn update_velocity_ramp(&mut self, end_tick: u64, end_velocity: i32) {
        if let Some(draft) = &mut self.ramp_draft {
            draft.end_tick = end_tick;
            draft.end_velocity = end_velocity.clamp(LANE_VELOCITY_MIN, LANE_VELOCITY_MAX);
            draft.curve = self.ramp_curve;
            draft.active = true;
        }
    }

    pub fn clear_velocity_ramp(&mut self) {
        self.ramp_draft = None;
    }

    pub fn apply_ui_action(&mut self, action: &MultiChannelExprAction) -> bool {
        match *action {
            MultiChannelExprAction::SetDisplayMode(mode) => {
                if self.display_mode == mode && self.maximized_lane.is_none() {
                    return false;
                }
                self.display_mode = mode;
                self.maximized_lane = None;
                self.last_status = Some(COPY_STATUS_STACK_UPDATED.to_string());
                true
            }
            MultiChannelExprAction::SelectActiveLane(kind) => {
                if self.active_lane == kind {
                    return false;
                }
                self.active_lane = kind;
                if self.maximized_lane.is_some() {
                    self.maximized_lane = Some(kind);
                }
                true
            }
            MultiChannelExprAction::ToggleLaneInStack(kind) => {
                let visible_count = self.slots.iter().filter(|s| s.visible_in_stack).count();
                let currently_visible = self.slot(kind).visible_in_stack;
                if currently_visible && visible_count <= 1 {
                    return false;
                }
                self.slot_mut(kind).visible_in_stack = !currently_visible;
                if !currently_visible {
                    self.active_lane = kind;
                    self.display_mode = LaneDisplayMode::MultiStack;
                }
                self.maximized_lane = None;
                self.last_status = Some(COPY_STATUS_STACK_UPDATED.to_string());
                true
            }
            MultiChannelExprAction::ToggleLaneCollapsed(kind) => {
                let slot = self.slot_mut(kind);
                slot.collapsed = !slot.collapsed;
                if slot.collapsed && self.maximized_lane == Some(kind) {
                    self.maximized_lane = None;
                }
                true
            }
            MultiChannelExprAction::ToggleMaximizeLane(kind) => {
                if self.maximized_lane == Some(kind) {
                    self.maximized_lane = None;
                } else {
                    self.maximized_lane = Some(kind);
                    self.active_lane = kind;
                    self.slot_mut(kind).collapsed = false;
                }
                true
            }
            MultiChannelExprAction::ResizeLaneHeight { lane, delta_px } => {
                if !delta_px.is_finite() {
                    return false;
                }
                let slot = self.slot_mut(lane);
                let next = (slot.height_px + delta_px).clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
                if (next - slot.height_px).abs() < 0.5 {
                    return false;
                }
                slot.height_px = next;
                slot.collapsed = false;
                true
            }
            MultiChannelExprAction::SetLaneHeight { lane, height_px } => {
                if !height_px.is_finite() {
                    return false;
                }
                let slot = self.slot_mut(lane);
                let next = height_px.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
                if (next - slot.height_px).abs() < 0.5 {
                    return false;
                }
                slot.height_px = next;
                slot.collapsed = false;
                true
            }
            MultiChannelExprAction::SelectTool(tool) => {
                if self.active_tool == tool {
                    return false;
                }
                self.active_tool = tool;
                if tool != LaneEditTool::Ramp {
                    self.ramp_draft = None;
                }
                true
            }
            MultiChannelExprAction::SelectRampCurve(curve) => {
                if self.ramp_curve == curve {
                    return false;
                }
                self.ramp_curve = curve;
                if let Some(draft) = &mut self.ramp_draft {
                    draft.curve = curve;
                }
                true
            }
            MultiChannelExprAction::ToggleSustainCurveMode => {
                let slot = self.slot_mut(ExprLaneKind::SustainCc64);
                slot.sustain_smooth_curve = !slot.sustain_smooth_curve;
                true
            }
            MultiChannelExprAction::ApplyVelocityRamp
            | MultiChannelExprAction::ResetPitchBendToZero
            | MultiChannelExprAction::ScaleSelectedValues(_)
            | MultiChannelExprAction::ResetActiveLane
            | MultiChannelExprAction::Undo
            | MultiChannelExprAction::Redo => false,
        }
    }

    pub fn execute_action_on_bus(
        &mut self,
        bus: &mut TransactionBus,
        registry: &dyn NodeRegistry,
        track_id: TrackId,
        clip_id: ClipId,
        selected_notes: &BTreeSet<NoteId>,
        action: &MultiChannelExprAction,
    ) -> Result<bool, BusError> {
        if self.apply_ui_action(action) {
            return Ok(true);
        }
        match *action {
            MultiChannelExprAction::ApplyVelocityRamp => {
                let draft = self.ramp_draft.unwrap_or(VelocityRampDraft {
                    start_tick: 0,
                    end_tick: bus
                        .snapshot()
                        .tracks
                        .get(&track_id)
                        .and_then(|t| t.clips.get(&clip_id))
                        .map_or(1920, |c| c.duration.get()),
                    start_velocity: 48,
                    end_velocity: 120,
                    curve: self.ramp_curve,
                    active: true,
                });
                let committed =
                    commit_velocity_ramp(bus, registry, track_id, clip_id, selected_notes, &draft)?
                        .is_some();
                self.ramp_draft = None;
                if committed {
                    self.last_status = Some(COPY_STATUS_RAMP_APPLIED.to_string());
                }
                Ok(committed)
            }
            MultiChannelExprAction::ResetPitchBendToZero => {
                let selected = self.selected_points_for(ExprLaneKind::PitchBend);
                let committed =
                    commit_pitch_bend_reset_zero(bus, registry, track_id, clip_id, &selected)?
                        .is_some();
                if committed {
                    self.last_status = Some(COPY_STATUS_PB_RESET.to_string());
                }
                Ok(committed)
            }
            MultiChannelExprAction::ScaleSelectedValues(factor) => {
                let committed = if self.active_lane == ExprLaneKind::Velocity {
                    commit_velocity_scale(bus, registry, track_id, clip_id, selected_notes, factor)?
                        .is_some()
                } else {
                    let selected = self.selected_points_for(self.active_lane);
                    commit_cc_scale_selected(
                        bus,
                        registry,
                        track_id,
                        clip_id,
                        self.active_lane,
                        &selected,
                        factor,
                    )?
                    .is_some()
                };
                if committed {
                    self.last_status = Some(COPY_STATUS_SCALED.to_string());
                }
                Ok(committed)
            }
            MultiChannelExprAction::ResetActiveLane => {
                let committed = if self.active_lane == ExprLaneKind::Velocity {
                    commit_velocity_reset(bus, registry, track_id, clip_id, selected_notes)?
                        .is_some()
                } else {
                    let selected = self.selected_points_for(self.active_lane);
                    commit_cc_reset_lane(
                        bus,
                        registry,
                        track_id,
                        clip_id,
                        self.active_lane,
                        &selected,
                    )?
                    .is_some()
                };
                if committed {
                    self.selected_points.remove(&self.active_lane);
                    self.last_status = Some(COPY_STATUS_LANE_RESET.to_string());
                }
                Ok(committed)
            }
            MultiChannelExprAction::Undo => {
                if !bus.can_undo() {
                    return Ok(false);
                }
                let _ = bus.undo()?;
                self.last_status = Some(COPY_STATUS_UNDONE.to_string());
                Ok(true)
            }
            MultiChannelExprAction::Redo => {
                if !bus.can_redo() {
                    return Ok(false);
                }
                let _ = bus.redo()?;
                self.last_status = Some(COPY_STATUS_REDONE.to_string());
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}
