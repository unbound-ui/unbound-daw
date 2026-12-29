use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::bus::{BusError, TransactionBus};
use unbound_daw_core::id::{AutomationPointId, ClipId, NoteId, TrackId};
use unbound_daw_core::patch::NodeRegistry;
use unbound_ui::theme::ThemeKind;

use crate::views::piano_roll_lanes::cc_curves::{
    commit_reset_cc_lane, commit_scale_cc_values, commit_zero_pitch_bend,
};
use crate::views::piano_roll_lanes::copy::{
    COPY_STATUS_CHANNEL_RESET, COPY_STATUS_NO_CHANGE, COPY_STATUS_PITCH_ZEROED,
    COPY_STATUS_RAMP_APPLIED, COPY_STATUS_REDONE, COPY_STATUS_SCALED, COPY_STATUS_UNDONE,
};
use crate::views::piano_roll_lanes::velocity_ramp::{
    commit_reset_velocities, commit_scale_velocities, commit_velocity_ramp,
};

pub const VELOCITY_MIN: i32 = 1;
pub const VELOCITY_MAX: i32 = 127;
pub const VELOCITY_DEFAULT: i32 = 100;

pub const CC_MIN: i32 = 0;
pub const CC_MAX: i32 = 127;
pub const MOD_WHEEL_DEFAULT: i32 = 0;
pub const SUSTAIN_DEFAULT: i32 = 0;
pub const SUSTAIN_PEDAL_THRESHOLD: i32 = 64;

pub const PITCH_BEND_MIN: i32 = -8192;
pub const PITCH_BEND_MAX: i32 = 8191;
pub const PITCH_BEND_DEFAULT: i32 = 0;
pub const DEFAULT_PITCH_BEND_RANGE_SEMITONES: u8 = 2;

pub const LANE_MIN_HEIGHT_PX: f32 = 64.0;
pub const LANE_DEFAULT_HEIGHT_PX: f32 = 104.0;
pub const LANE_MAX_HEIGHT_PX: f32 = 220.0;
pub const LANE_COLLAPSED_HEIGHT_PX: f32 = 28.0;
pub const LANE_HEIGHT_STEP_PX: f32 = 20.0;
pub const LANE_HEADER_WIDTH_PX: f32 = 132.0;
pub const LANE_HEADER_COMPACT_WIDTH_PX: f32 = 96.0;
pub const LANE_NARROW_VIEWPORT_PX: f32 = 1080.0;
pub const LANE_SCALE_DOWN_FACTOR: f32 = 0.85;
pub const LANE_SCALE_UP_FACTOR: f32 = 1.15;
pub const DEFAULT_SIMPLIFY_EPSILON_NORM: f32 = 0.015;

const fn lane_key(s: &str) -> u64 {
    let bytes = s.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_LANES_ROOT: u64 = lane_key("daw_pr_lanes_root");
pub const KEY_LANES_TOOLBAR_ROW: u64 = lane_key("daw_pr_lanes_toolbar_row");
pub const KEY_LANES_VIEW_MODE_SEG: u64 = lane_key("daw_pr_lanes_view_mode_seg");
pub const KEY_LANES_TOOL_SEG: u64 = lane_key("daw_pr_lanes_tool_seg");
pub const KEY_LANES_CURVATURE_SEG: u64 = lane_key("daw_pr_lanes_curvature_seg");
pub const KEY_LANES_APPLY_RAMP_BTN: u64 = lane_key("daw_pr_lanes_apply_ramp_btn");
pub const KEY_LANES_ZERO_PITCH_BTN: u64 = lane_key("daw_pr_lanes_zero_pitch_btn");
pub const KEY_LANES_RESET_BTN: u64 = lane_key("daw_pr_lanes_reset_btn");
pub const KEY_LANES_SCALE_DOWN_BTN: u64 = lane_key("daw_pr_lanes_scale_down_btn");
pub const KEY_LANES_SCALE_UP_BTN: u64 = lane_key("daw_pr_lanes_scale_up_btn");
pub const KEY_LANES_UNDO_BTN: u64 = lane_key("daw_pr_lanes_undo_btn");
pub const KEY_LANES_REDO_BTN: u64 = lane_key("daw_pr_lanes_redo_btn");
pub const KEY_LANES_STACK_CONTAINER: u64 = lane_key("daw_pr_lanes_stack_container");

pub const fn channel_toggle_key(channel: ExprLaneChannel) -> u64 {
    match channel {
        ExprLaneChannel::Velocity => lane_key("daw_pr_lanes_toggle_velocity"),
        ExprLaneChannel::PitchBend => lane_key("daw_pr_lanes_toggle_pitch_bend"),
        ExprLaneChannel::ModWheelCc1 => lane_key("daw_pr_lanes_toggle_mod_wheel"),
        ExprLaneChannel::SustainCc64 => lane_key("daw_pr_lanes_toggle_sustain"),
    }
}

pub const fn channel_canvas_key(channel: ExprLaneChannel) -> u64 {
    match channel {
        ExprLaneChannel::Velocity => lane_key("daw_pr_lanes_canvas_velocity"),
        ExprLaneChannel::PitchBend => lane_key("daw_pr_lanes_canvas_pitch_bend"),
        ExprLaneChannel::ModWheelCc1 => lane_key("daw_pr_lanes_canvas_mod_wheel"),
        ExprLaneChannel::SustainCc64 => lane_key("daw_pr_lanes_canvas_sustain"),
    }
}

pub const fn channel_row_key(channel: ExprLaneChannel) -> u64 {
    match channel {
        ExprLaneChannel::Velocity => lane_key("daw_pr_lanes_row_velocity"),
        ExprLaneChannel::PitchBend => lane_key("daw_pr_lanes_row_pitch_bend"),
        ExprLaneChannel::ModWheelCc1 => lane_key("daw_pr_lanes_row_mod_wheel"),
        ExprLaneChannel::SustainCc64 => lane_key("daw_pr_lanes_row_sustain"),
    }
}

pub const fn channel_header_key(channel: ExprLaneChannel) -> u64 {
    match channel {
        ExprLaneChannel::Velocity => lane_key("daw_pr_lanes_header_velocity"),
        ExprLaneChannel::PitchBend => lane_key("daw_pr_lanes_header_pitch_bend"),
        ExprLaneChannel::ModWheelCc1 => lane_key("daw_pr_lanes_header_mod_wheel"),
        ExprLaneChannel::SustainCc64 => lane_key("daw_pr_lanes_header_sustain"),
    }
}

pub const fn channel_collapse_key(channel: ExprLaneChannel) -> u64 {
    match channel {
        ExprLaneChannel::Velocity => lane_key("daw_pr_lanes_collapse_velocity"),
        ExprLaneChannel::PitchBend => lane_key("daw_pr_lanes_collapse_pitch_bend"),
        ExprLaneChannel::ModWheelCc1 => lane_key("daw_pr_lanes_collapse_mod_wheel"),
        ExprLaneChannel::SustainCc64 => lane_key("daw_pr_lanes_collapse_sustain"),
    }
}

pub const fn channel_height_dec_key(channel: ExprLaneChannel) -> u64 {
    match channel {
        ExprLaneChannel::Velocity => lane_key("daw_pr_lanes_hdec_velocity"),
        ExprLaneChannel::PitchBend => lane_key("daw_pr_lanes_hdec_pitch_bend"),
        ExprLaneChannel::ModWheelCc1 => lane_key("daw_pr_lanes_hdec_mod_wheel"),
        ExprLaneChannel::SustainCc64 => lane_key("daw_pr_lanes_hdec_sustain"),
    }
}

pub const fn channel_height_inc_key(channel: ExprLaneChannel) -> u64 {
    match channel {
        ExprLaneChannel::Velocity => lane_key("daw_pr_lanes_hinc_velocity"),
        ExprLaneChannel::PitchBend => lane_key("daw_pr_lanes_hinc_pitch_bend"),
        ExprLaneChannel::ModWheelCc1 => lane_key("daw_pr_lanes_hinc_mod_wheel"),
        ExprLaneChannel::SustainCc64 => lane_key("daw_pr_lanes_hinc_sustain"),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ExprLaneChannel {
    Velocity,
    PitchBend,
    ModWheelCc1,
    SustainCc64,
}

impl ExprLaneChannel {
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

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Velocity,
            1 => Self::PitchBend,
            2 => Self::ModWheelCc1,
            _ => Self::SustainCc64,
        }
    }

    pub const fn min_value(self) -> i32 {
        match self {
            Self::Velocity => VELOCITY_MIN,
            Self::PitchBend => PITCH_BEND_MIN,
            Self::ModWheelCc1 | Self::SustainCc64 => CC_MIN,
        }
    }

    pub const fn max_value(self) -> i32 {
        match self {
            Self::Velocity => VELOCITY_MAX,
            Self::PitchBend => PITCH_BEND_MAX,
            Self::ModWheelCc1 | Self::SustainCc64 => CC_MAX,
        }
    }

    pub const fn default_value(self) -> i32 {
        match self {
            Self::Velocity => VELOCITY_DEFAULT,
            Self::PitchBend => PITCH_BEND_DEFAULT,
            Self::ModWheelCc1 => MOD_WHEEL_DEFAULT,
            Self::SustainCc64 => SUSTAIN_DEFAULT,
        }
    }

    pub const fn is_bipolar(self) -> bool {
        matches!(self, Self::PitchBend)
    }

    pub const fn storage_tag(self) -> Option<&'static str> {
        match self {
            Self::Velocity => None,
            Self::PitchBend => Some("pitch_bend"),
            Self::ModWheelCc1 => Some("mod_wheel_cc1"),
            Self::SustainCc64 => Some("sustain_cc64"),
        }
    }

    pub fn normalize(self, value: i32) -> f32 {
        let lo = self.min_value() as f32;
        let hi = self.max_value() as f32;
        let clamped = (value as f32).clamp(lo, hi);
        if (hi - lo).abs() < f32::EPSILON {
            0.0
        } else {
            ((clamped - lo) / (hi - lo)).clamp(0.0, 1.0)
        }
    }

    pub fn denormalize(self, norm: f32) -> i32 {
        let clamped = if norm.is_finite() {
            norm.clamp(0.0, 1.0)
        } else if self.is_bipolar() {
            0.5
        } else {
            0.0
        };
        let lo = self.min_value() as f32;
        let hi = self.max_value() as f32;
        (lo + (hi - lo) * clamped).round().clamp(lo, hi) as i32
    }

    pub fn value_to_bus_f64(self, value: i32) -> f64 {
        let clamped = value.clamp(self.min_value(), self.max_value());
        match self {
            Self::PitchBend => (f64::from(clamped) / 8192.0).clamp(-1.0, 1.0),
            Self::Velocity => ((f64::from(clamped) / 127.0) * 2.0 - 1.0).clamp(-1.0, 1.0),
            Self::ModWheelCc1 | Self::SustainCc64 => {
                ((f64::from(clamped) / 127.0) * 2.0 - 1.0).clamp(-1.0, 1.0)
            }
        }
    }

    pub fn bus_f64_to_value(self, raw: f64) -> i32 {
        let f = if raw.is_finite() {
            raw.clamp(-1.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::PitchBend => (f * 8192.0)
                .round()
                .clamp(f64::from(PITCH_BEND_MIN), f64::from(PITCH_BEND_MAX))
                as i32,
            Self::Velocity => (((f + 1.0) * 0.5) * 127.0)
                .round()
                .clamp(f64::from(VELOCITY_MIN), f64::from(VELOCITY_MAX))
                as i32,
            Self::ModWheelCc1 | Self::SustainCc64 => (((f + 1.0) * 0.5) * 127.0)
                .round()
                .clamp(f64::from(CC_MIN), f64::from(CC_MAX))
                as i32,
        }
    }

    pub fn pitch_bend_semitones(value: i32, range_semitones: f32) -> f32 {
        let clamped = value.clamp(PITCH_BEND_MIN, PITCH_BEND_MAX);
        let range = range_semitones.clamp(1.0, 24.0);
        if clamped >= 0 {
            (clamped as f32 / PITCH_BEND_MAX as f32) * range
        } else {
            (clamped as f32 / (-PITCH_BEND_MIN) as f32) * range
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ExprLaneTool {
    Brush,
    Ramp,
    MarqueeScale,
    Eraser,
}

impl ExprLaneTool {
    pub const fn index(self) -> usize {
        match self {
            Self::Brush => 0,
            Self::Ramp => 1,
            Self::MarqueeScale => 2,
            Self::Eraser => 3,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Brush,
            1 => Self::Ramp,
            2 => Self::MarqueeScale,
            _ => Self::Eraser,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RampCurvature {
    Linear,
    CrescendoConvex,
    DecrescendoConcave,
}

impl RampCurvature {
    pub const fn index(self) -> usize {
        match self {
            Self::Linear => 0,
            Self::CrescendoConvex => 1,
            Self::DecrescendoConcave => 2,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Linear,
            1 => Self::CrescendoConvex,
            _ => Self::DecrescendoConcave,
        }
    }

    pub const fn next(self) -> Self {
        match self {
            Self::Linear => Self::CrescendoConvex,
            Self::CrescendoConvex => Self::DecrescendoConcave,
            Self::DecrescendoConcave => Self::Linear,
        }
    }

    pub fn evaluate(self, t: f32) -> f32 {
        let u = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::Linear => u,
            Self::CrescendoConvex => 1.0 - (1.0 - u).powf(2.2),
            Self::DecrescendoConcave => u.powf(2.2),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LaneViewMode {
    Single,
    Stacked,
}

impl LaneViewMode {
    pub const fn index(self) -> usize {
        match self {
            Self::Single => 0,
            Self::Stacked => 1,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Single,
            _ => Self::Stacked,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneSlotConfig {
    pub channel: ExprLaneChannel,
    pub visible: bool,
    pub collapsed: bool,
    pub height_px: f32,
}

impl LaneSlotConfig {
    pub fn new(channel: ExprLaneChannel, visible: bool) -> Self {
        Self {
            channel,
            visible,
            collapsed: false,
            height_px: LANE_DEFAULT_HEIGHT_PX,
        }
    }

    pub fn effective_height_px(self) -> f32 {
        if self.collapsed {
            LANE_COLLAPSED_HEIGHT_PX
        } else {
            self.height_px.clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityRampDraft {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_velocity: u8,
    pub end_velocity: u8,
    pub curvature: RampCurvature,
}

impl VelocityRampDraft {
    pub fn new(
        start_tick: u64,
        end_tick: u64,
        start_velocity: u8,
        end_velocity: u8,
        curvature: RampCurvature,
    ) -> Self {
        Self {
            start_tick,
            end_tick,
            start_velocity: start_velocity.clamp(VELOCITY_MIN as u8, VELOCITY_MAX as u8),
            end_velocity: end_velocity.clamp(VELOCITY_MIN as u8, VELOCITY_MAX as u8),
            curvature,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneMarqueeDraft {
    pub channel: ExprLaneChannel,
    pub start_tick: u64,
    pub end_tick: u64,
    pub min_norm: f32,
    pub max_norm: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ActiveTensionDrag {
    pub channel: ExprLaneChannel,
    pub left_point_id: AutomationPointId,
    pub tension: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreehandStrokeBuffer {
    pub channel: ExprLaneChannel,
    pub samples: Vec<(u64, i32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PianoRollLanesAction {
    SelectChannel(ExprLaneChannel),
    ToggleChannelVisible(ExprLaneChannel),
    ToggleChannelCollapsed(ExprLaneChannel),
    AdjustChannelHeight(ExprLaneChannel, f32),
    SetViewMode(LaneViewMode),
    SelectTool(ExprLaneTool),
    SetRampCurvature(RampCurvature),
    CycleRampCurvature,
    ApplyVelocityRamp,
    ScaleSelected(f32),
    ZeroPitchBend,
    ResetActiveChannel,
    Undo,
    Redo,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiChannelExprState {
    pub active_channel: ExprLaneChannel,
    pub active_tool: ExprLaneTool,
    pub view_mode: LaneViewMode,
    pub ramp_curvature: RampCurvature,
    pub slots: [LaneSlotConfig; 4],
    pub selected_points: BTreeMap<ExprLaneChannel, BTreeSet<AutomationPointId>>,
    pub velocity_ramp: Option<VelocityRampDraft>,
    pub marquee: Option<LaneMarqueeDraft>,
    pub tension_drag: Option<ActiveTensionDrag>,
    pub freehand_stroke: Option<FreehandStrokeBuffer>,
    pub pitch_bend_range_semitones: u8,
    pub simplify_epsilon_norm: f32,
    pub viewport_width: f32,
    pub scale_factor: f32,
    pub theme: ThemeKind,
    pub last_status: Option<String>,
}

impl Default for MultiChannelExprState {
    fn default() -> Self {
        Self {
            active_channel: ExprLaneChannel::Velocity,
            active_tool: ExprLaneTool::Brush,
            view_mode: LaneViewMode::Stacked,
            ramp_curvature: RampCurvature::Linear,
            slots: [
                LaneSlotConfig::new(ExprLaneChannel::Velocity, true),
                LaneSlotConfig::new(ExprLaneChannel::PitchBend, true),
                LaneSlotConfig::new(ExprLaneChannel::ModWheelCc1, false),
                LaneSlotConfig::new(ExprLaneChannel::SustainCc64, false),
            ],
            selected_points: BTreeMap::new(),
            velocity_ramp: None,
            marquee: None,
            tension_drag: None,
            freehand_stroke: None,
            pitch_bend_range_semitones: DEFAULT_PITCH_BEND_RANGE_SEMITONES,
            simplify_epsilon_norm: DEFAULT_SIMPLIFY_EPSILON_NORM,
            viewport_width: 1280.0,
            scale_factor: 1.0,
            theme: ThemeKind::Dark,
            last_status: None,
        }
    }
}

impl MultiChannelExprState {
    pub fn with_viewport(viewport_width: f32, scale_factor: f32, theme: ThemeKind) -> Self {
        Self {
            viewport_width,
            scale_factor,
            theme,
            ..Self::default()
        }
    }

    pub fn is_narrow_viewport(&self) -> bool {
        let w = if self.viewport_width.is_finite() && self.viewport_width > 0.0 {
            self.viewport_width
        } else {
            1280.0
        };
        let sf = if self.scale_factor.is_finite() && self.scale_factor > 0.0 {
            self.scale_factor
        } else {
            1.0
        };
        w < LANE_NARROW_VIEWPORT_PX || (w / sf) < LANE_NARROW_VIEWPORT_PX
    }

    pub fn slot(&self, channel: ExprLaneChannel) -> LaneSlotConfig {
        self.slots[channel.index()]
    }

    pub fn slot_mut(&mut self, channel: ExprLaneChannel) -> &mut LaneSlotConfig {
        &mut self.slots[channel.index()]
    }

    pub fn visible_channels(&self) -> Vec<ExprLaneChannel> {
        match self.view_mode {
            LaneViewMode::Single => vec![self.active_channel],
            LaneViewMode::Stacked => {
                let mut out: Vec<ExprLaneChannel> = self
                    .slots
                    .iter()
                    .filter(|s| s.visible)
                    .map(|s| s.channel)
                    .collect();
                if out.is_empty() {
                    out.push(self.active_channel);
                }
                out
            }
        }
    }

    pub fn selected_points_for(&self, channel: ExprLaneChannel) -> BTreeSet<AutomationPointId> {
        self.selected_points
            .get(&channel)
            .cloned()
            .unwrap_or_default()
    }

    pub fn set_channel_visible(&mut self, channel: ExprLaneChannel, visible: bool) {
        self.slots[channel.index()].visible = visible;
        if visible {
            self.active_channel = channel;
        } else if !self.slots.iter().any(|s| s.visible) {
            self.slots[channel.index()].visible = true;
        } else if self.active_channel == channel
            && let Some(first) = self.slots.iter().find(|s| s.visible)
        {
            self.active_channel = first.channel;
        }
    }

    pub fn toggle_channel_visible(&mut self, channel: ExprLaneChannel) {
        let next = !self.slots[channel.index()].visible;
        self.set_channel_visible(channel, next);
    }

    pub fn toggle_channel_collapsed(&mut self, channel: ExprLaneChannel) {
        let slot = &mut self.slots[channel.index()];
        slot.collapsed = !slot.collapsed;
    }

    pub fn adjust_channel_height(&mut self, channel: ExprLaneChannel, delta_px: f32) {
        let slot = &mut self.slots[channel.index()];
        slot.collapsed = false;
        slot.height_px = (slot.height_px + delta_px).clamp(LANE_MIN_HEIGHT_PX, LANE_MAX_HEIGHT_PX);
    }

    pub fn begin_velocity_ramp(&mut self, start_tick: u64, start_velocity: u8) {
        self.velocity_ramp = Some(VelocityRampDraft::new(
            start_tick,
            start_tick,
            start_velocity,
            start_velocity,
            self.ramp_curvature,
        ));
    }

    pub fn update_velocity_ramp(&mut self, end_tick: u64, end_velocity: u8) {
        if let Some(draft) = &mut self.velocity_ramp {
            draft.end_tick = end_tick;
            draft.end_velocity = end_velocity.clamp(VELOCITY_MIN as u8, VELOCITY_MAX as u8);
            draft.curvature = self.ramp_curvature;
        }
    }

    pub fn begin_freehand_stroke(&mut self, channel: ExprLaneChannel, tick: u64, value: i32) {
        let clamped = value.clamp(channel.min_value(), channel.max_value());
        self.freehand_stroke = Some(FreehandStrokeBuffer {
            channel,
            samples: vec![(tick, clamped)],
        });
    }

    pub fn push_freehand_sample(&mut self, tick: u64, value: i32) {
        if let Some(buf) = &mut self.freehand_stroke {
            let clamped = value.clamp(buf.channel.min_value(), buf.channel.max_value());
            buf.samples.push((tick, clamped));
        }
    }

    pub fn execute_action_on_bus(
        &mut self,
        bus: &mut TransactionBus,
        registry: &dyn NodeRegistry,
        track_id: TrackId,
        clip_id: ClipId,
        selected_notes: &BTreeSet<NoteId>,
        action: &PianoRollLanesAction,
    ) -> Result<bool, BusError> {
        match action {
            PianoRollLanesAction::SelectChannel(ch) => {
                self.active_channel = *ch;
                self.slots[ch.index()].visible = true;
                self.slots[ch.index()].collapsed = false;
                Ok(true)
            }
            PianoRollLanesAction::ToggleChannelVisible(ch) => {
                self.toggle_channel_visible(*ch);
                Ok(true)
            }
            PianoRollLanesAction::ToggleChannelCollapsed(ch) => {
                self.toggle_channel_collapsed(*ch);
                Ok(true)
            }
            PianoRollLanesAction::AdjustChannelHeight(ch, delta) => {
                self.adjust_channel_height(*ch, *delta);
                Ok(true)
            }
            PianoRollLanesAction::SetViewMode(mode) => {
                self.view_mode = *mode;
                Ok(true)
            }
            PianoRollLanesAction::SelectTool(tool) => {
                self.active_tool = *tool;
                Ok(true)
            }
            PianoRollLanesAction::SetRampCurvature(curvature) => {
                self.ramp_curvature = *curvature;
                if let Some(draft) = &mut self.velocity_ramp {
                    draft.curvature = *curvature;
                }
                Ok(true)
            }
            PianoRollLanesAction::CycleRampCurvature => {
                let next = self.ramp_curvature.next();
                self.ramp_curvature = next;
                if let Some(draft) = &mut self.velocity_ramp {
                    draft.curvature = next;
                }
                Ok(true)
            }
            PianoRollLanesAction::ApplyVelocityRamp => {
                let draft = self.velocity_ramp.take().unwrap_or_else(|| {
                    let project = bus.snapshot();
                    let clip_dur = project
                        .tracks
                        .get(&track_id)
                        .and_then(|t| t.clips.get(&clip_id))
                        .map_or(0, |c| c.duration.get());
                    VelocityRampDraft::new(0, clip_dur, 48, 120, self.ramp_curvature)
                });
                let outcome =
                    commit_velocity_ramp(bus, registry, track_id, clip_id, selected_notes, draft)?;
                self.last_status = Some(
                    if outcome.is_some() {
                        COPY_STATUS_RAMP_APPLIED
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                Ok(outcome.is_some())
            }
            PianoRollLanesAction::ScaleSelected(factor) => {
                let outcome = if self.active_channel == ExprLaneChannel::Velocity {
                    commit_scale_velocities(
                        bus,
                        registry,
                        track_id,
                        clip_id,
                        selected_notes,
                        *factor,
                    )?
                } else {
                    let pts = self.selected_points_for(self.active_channel);
                    commit_scale_cc_values(
                        bus,
                        registry,
                        track_id,
                        clip_id,
                        self.active_channel,
                        &pts,
                        *factor,
                    )?
                };
                self.last_status = Some(
                    if outcome.is_some() {
                        COPY_STATUS_SCALED
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                Ok(outcome.is_some())
            }
            PianoRollLanesAction::ZeroPitchBend => {
                let outcome = commit_zero_pitch_bend(bus, registry, track_id, clip_id)?;
                self.selected_points.remove(&ExprLaneChannel::PitchBend);
                self.last_status = Some(
                    if outcome.is_some() {
                        COPY_STATUS_PITCH_ZEROED
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                Ok(outcome.is_some())
            }
            PianoRollLanesAction::ResetActiveChannel => {
                let outcome = if self.active_channel == ExprLaneChannel::Velocity {
                    commit_reset_velocities(bus, registry, track_id, clip_id, selected_notes)?
                } else {
                    let pts = self.selected_points_for(self.active_channel);
                    commit_reset_cc_lane(
                        bus,
                        registry,
                        track_id,
                        clip_id,
                        self.active_channel,
                        &pts,
                    )?
                };
                self.selected_points.remove(&self.active_channel);
                self.last_status = Some(
                    if outcome.is_some() {
                        COPY_STATUS_CHANNEL_RESET
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                Ok(outcome.is_some())
            }
            PianoRollLanesAction::Undo => {
                let changed = if bus.can_undo() {
                    let _ = bus.undo()?;
                    true
                } else {
                    false
                };
                self.last_status = Some(
                    if changed {
                        COPY_STATUS_UNDONE
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                Ok(changed)
            }
            PianoRollLanesAction::Redo => {
                let changed = if bus.can_redo() {
                    let _ = bus.redo()?;
                    true
                } else {
                    false
                };
                self.last_status = Some(
                    if changed {
                        COPY_STATUS_REDONE
                    } else {
                        COPY_STATUS_NO_CHANGE
                    }
                    .to_string(),
                );
                Ok(changed)
            }
        }
    }
}
