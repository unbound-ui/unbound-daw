use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_PPQ: u32 = 96;
const MAX_PPQ: u32 = 15_360;
const MAX_HOTKEY_SLOT: u8 = 9;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct UiColorToken {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl UiColorToken {
    pub fn from_rgba_bytes(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub fn with_alpha(self, a: u8) -> Self {
        Self { a, ..self }
    }

    pub fn to_packed_u32(self) -> u32 {
        ((self.r as u32) << 24) | ((self.g as u32) << 16) | ((self.b as u32) << 8) | (self.a as u32)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportBarTheme {
    DarkStudio,
    HighContrast,
    LightArrange,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportBarPalette {
    pub cycle_active_fill: UiColorToken,
    pub cycle_disabled_fill: UiColorToken,
    pub cycle_inverted_fill: UiColorToken,
    pub cycle_border: UiColorToken,
    pub punch_active_fill: UiColorToken,
    pub punch_armed_fill: UiColorToken,
    pub punch_border: UiColorToken,
    pub preroll_hatch: UiColorToken,
    pub postroll_hatch: UiColorToken,
    pub locator_flag: UiColorToken,
    pub cue_pin_fill: UiColorToken,
    pub playhead_line: UiColorToken,
    pub handle_hover: UiColorToken,
    pub handle_dragging: UiColorToken,
    pub conflict_warning: UiColorToken,
}

impl TransportBarPalette {
    pub fn for_theme(theme: TransportBarTheme) -> Self {
        match theme {
            TransportBarTheme::DarkStudio => Self {
                cycle_active_fill: UiColorToken::from_rgba_bytes(62, 142, 238, 168),
                cycle_disabled_fill: UiColorToken::from_rgba_bytes(98, 110, 126, 96),
                cycle_inverted_fill: UiColorToken::from_rgba_bytes(198, 118, 46, 168),
                cycle_border: UiColorToken::from_rgba_bytes(120, 188, 255, 255),
                punch_active_fill: UiColorToken::from_rgba_bytes(216, 62, 68, 176),
                punch_armed_fill: UiColorToken::from_rgba_bytes(245, 42, 54, 224),
                punch_border: UiColorToken::from_rgba_bytes(255, 134, 138, 255),
                preroll_hatch: UiColorToken::from_rgba_bytes(224, 178, 72, 140),
                postroll_hatch: UiColorToken::from_rgba_bytes(168, 148, 220, 140),
                locator_flag: UiColorToken::from_rgba_bytes(230, 238, 248, 255),
                cue_pin_fill: UiColorToken::from_rgba_bytes(76, 198, 152, 255),
                playhead_line: UiColorToken::from_rgba_bytes(255, 255, 255, 245),
                handle_hover: UiColorToken::from_rgba_bytes(255, 220, 112, 255),
                handle_dragging: UiColorToken::from_rgba_bytes(255, 180, 48, 255),
                conflict_warning: UiColorToken::from_rgba_bytes(248, 162, 36, 255),
            },
            TransportBarTheme::HighContrast => Self {
                cycle_active_fill: UiColorToken::from_rgba_bytes(0, 176, 255, 220),
                cycle_disabled_fill: UiColorToken::from_rgba_bytes(120, 120, 120, 160),
                cycle_inverted_fill: UiColorToken::from_rgba_bytes(255, 140, 0, 220),
                cycle_border: UiColorToken::from_rgba_bytes(255, 255, 255, 255),
                punch_active_fill: UiColorToken::from_rgba_bytes(255, 32, 64, 224),
                punch_armed_fill: UiColorToken::from_rgba_bytes(255, 0, 40, 255),
                punch_border: UiColorToken::from_rgba_bytes(255, 255, 0, 255),
                preroll_hatch: UiColorToken::from_rgba_bytes(255, 230, 0, 200),
                postroll_hatch: UiColorToken::from_rgba_bytes(0, 255, 210, 200),
                locator_flag: UiColorToken::from_rgba_bytes(255, 255, 255, 255),
                cue_pin_fill: UiColorToken::from_rgba_bytes(0, 255, 128, 255),
                playhead_line: UiColorToken::from_rgba_bytes(255, 255, 0, 255),
                handle_hover: UiColorToken::from_rgba_bytes(255, 255, 255, 255),
                handle_dragging: UiColorToken::from_rgba_bytes(0, 255, 255, 255),
                conflict_warning: UiColorToken::from_rgba_bytes(255, 200, 0, 255),
            },
            TransportBarTheme::LightArrange => Self {
                cycle_active_fill: UiColorToken::from_rgba_bytes(44, 118, 214, 152),
                cycle_disabled_fill: UiColorToken::from_rgba_bytes(162, 170, 182, 110),
                cycle_inverted_fill: UiColorToken::from_rgba_bytes(212, 116, 36, 156),
                cycle_border: UiColorToken::from_rgba_bytes(26, 84, 168, 255),
                punch_active_fill: UiColorToken::from_rgba_bytes(204, 52, 60, 168),
                punch_armed_fill: UiColorToken::from_rgba_bytes(226, 28, 42, 224),
                punch_border: UiColorToken::from_rgba_bytes(152, 22, 30, 255),
                preroll_hatch: UiColorToken::from_rgba_bytes(198, 146, 24, 140),
                postroll_hatch: UiColorToken::from_rgba_bytes(124, 96, 194, 140),
                locator_flag: UiColorToken::from_rgba_bytes(32, 40, 52, 255),
                cue_pin_fill: UiColorToken::from_rgba_bytes(32, 152, 108, 255),
                playhead_line: UiColorToken::from_rgba_bytes(24, 28, 36, 245),
                handle_hover: UiColorToken::from_rgba_bytes(216, 142, 16, 255),
                handle_dragging: UiColorToken::from_rgba_bytes(196, 98, 12, 255),
                conflict_warning: UiColorToken::from_rgba_bytes(208, 118, 12, 255),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransportBarError {
    InvalidPpq {
        ppq: u32,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidProjectEnd {
        project_end_tick: u64,
    },
    InvalidSpanTooShort {
        actual_ticks: u64,
        min_span_ticks: u64,
    },
    InvertedRangeDisallowed {
        start_tick: u64,
        end_tick: u64,
    },
    TickOutOfProjectBounds {
        tick: u64,
        project_end_tick: u64,
    },
    RangeLocked {
        lane: BarLaneKind,
    },
    CueLocatorLocked {
        cue_id: u32,
    },
    DuplicateCueLocatorId {
        cue_id: u32,
    },
    DuplicateHotkeySlot {
        slot: u8,
        existing_cue_id: u32,
    },
    InvalidHotkeySlot {
        slot: u8,
    },
    EmptyCueLabel,
    CueLocatorNotFound {
        cue_id: u32,
    },
    HotkeySlotUnbound {
        slot: u8,
    },
    InvalidViewportMetrics {
        reason_zh: String,
    },
    DragSessionAlreadyActive,
    NoActiveDragSession,
    InvalidCoordinate {
        axis_zh: &'static str,
    },
    PunchRangeIncomplete,
}

impl TransportBarError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidPpq { ppq } => {
                format!(
                    "每四分音符脉冲数（PPQ）无效：{}，有效范围为 {} 至 {}",
                    ppq, MIN_PPQ, MAX_PPQ
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                format!(
                    "拍号无效：{}/{}，分子须在 1 至 32 之间且分母须为 1、2、4、8、16 或 32",
                    numerator, denominator
                )
            }
            Self::InvalidProjectEnd { project_end_tick } => {
                format!("工程终点刻度无效：{}，必须大于 0", project_end_tick)
            }
            Self::InvalidSpanTooShort {
                actual_ticks,
                min_span_ticks,
            } => {
                format!(
                    "区间跨度过短：当前为 {} 刻度，不能小于最小跨度 {} 刻度",
                    actual_ticks, min_span_ticks
                )
            }
            Self::InvertedRangeDisallowed {
                start_tick,
                end_tick,
            } => {
                format!(
                    "当前配置禁止反向区间：起点 {} 大于终点 {}",
                    start_tick, end_tick
                )
            }
            Self::TickOutOfProjectBounds {
                tick,
                project_end_tick,
            } => {
                format!(
                    "时间刻度 {} 超出工程范围（0 至 {}）",
                    tick, project_end_tick
                )
            }
            Self::RangeLocked { lane } => {
                format!("{}已锁定，无法修改定位点或拖拽区间", lane.label_zh())
            }
            Self::CueLocatorLocked { cue_id } => {
                format!("记忆定位点 #{} 已锁定，无法移动或删除", cue_id)
            }
            Self::DuplicateCueLocatorId { cue_id } => {
                format!("记忆定位点编号 #{} 已存在，不能重复注册", cue_id)
            }
            Self::DuplicateHotkeySlot {
                slot,
                existing_cue_id,
            } => {
                format!(
                    "快捷键槽位 {} 已被记忆定位点 #{} 占用",
                    slot, existing_cue_id
                )
            }
            Self::InvalidHotkeySlot { slot } => {
                format!(
                    "快捷键槽位 {} 无效，有效范围为 1 至 {}",
                    slot, MAX_HOTKEY_SLOT
                )
            }
            Self::EmptyCueLabel => "记忆定位点名称不能为空白".to_string(),
            Self::CueLocatorNotFound { cue_id } => {
                format!("未找到编号为 #{} 的记忆定位点", cue_id)
            }
            Self::HotkeySlotUnbound { slot } => {
                format!("快捷键槽位 {} 尚未绑定任何记忆定位点", slot)
            }
            Self::InvalidViewportMetrics { reason_zh } => {
                format!("视口几何参数无效：{}", reason_zh)
            }
            Self::DragSessionAlreadyActive => {
                "当前已有进行中的拖拽会话，请先提交或取消后再开始新拖拽".to_string()
            }
            Self::NoActiveDragSession => "当前没有进行中的拖拽会话".to_string(),
            Self::InvalidCoordinate { axis_zh } => {
                format!("指针{}坐标不是有限浮点数", axis_zh)
            }
            Self::PunchRangeIncomplete => {
                "穿插录音区间尚未同时启用穿入点与穿出点，无法执行区间边界操作".to_string()
            }
        }
    }
}

impl fmt::Display for TransportBarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for TransportBarError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, TransportBarError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denom {
            return Err(TransportBarError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn ticks_per_beat(self, ppq: u32) -> u64 {
        let whole_note = (ppq as u64).saturating_mul(4);
        let denom = self.denominator.max(1) as u64;
        (whole_note / denom).max(1)
    }

    pub fn ticks_per_bar(self, ppq: u32) -> u64 {
        self.ticks_per_beat(ppq)
            .saturating_mul(self.numerator.max(1) as u64)
            .max(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SnapResolution {
    Off,
    Bar,
    HalfBar,
    Beat,
    Eighth,
    Sixteenth,
    ThirtySecond,
    TripletEighth,
    TripletSixteenth,
}

impl SnapResolution {
    pub fn step_ticks(self, ppq: u32, sig: TimeSignature) -> u64 {
        let q = ppq as u64;
        match self {
            Self::Off => 1,
            Self::Bar => sig.ticks_per_bar(ppq),
            Self::HalfBar => (sig.ticks_per_bar(ppq) / 2).max(1),
            Self::Beat => sig.ticks_per_beat(ppq),
            Self::Eighth => (q / 2).max(1),
            Self::Sixteenth => (q / 4).max(1),
            Self::ThirtySecond => (q / 8).max(1),
            Self::TripletEighth => (q / 3).max(1),
            Self::TripletSixteenth => (q / 6).max(1),
        }
    }

    pub fn snap_tick(self, raw_tick: u64, ppq: u32, sig: TimeSignature) -> u64 {
        if self == Self::Off {
            return raw_tick;
        }
        let step = self.step_ticks(ppq, sig);
        let half = step / 2;
        let quotient = raw_tick / step;
        let rem = raw_tick % step;
        if rem >= half {
            quotient.saturating_add(1).saturating_mul(step)
        } else {
            quotient.saturating_mul(step)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BarLaneKind {
    CycleLane,
    PunchLane,
    LocatorMarkerLane,
    PlayheadOverlay,
}

impl BarLaneKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::CycleLane => "循环区间条",
            Self::PunchLane => "穿插录音条",
            Self::LocatorMarkerLane => "定位点标尺轨",
            Self::PlayheadOverlay => "播放头叠加层",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LocatorRole {
    LeftLocator,
    RightLocator,
    PunchIn,
    PunchOut,
    PreRollStart,
    PostRollEnd,
    CueMarker(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RangeStatus {
    Disabled,
    Active,
    InvertedSkip,
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CycleRangeSpec {
    pub left_tick: u64,
    pub right_tick: u64,
    pub enabled: bool,
    pub allow_inverted_skip: bool,
    pub locked: bool,
    pub min_span_ticks: u64,
}

impl CycleRangeSpec {
    pub fn new(left_tick: u64, right_tick: u64, min_span_ticks: u64) -> Self {
        Self {
            left_tick,
            right_tick,
            enabled: true,
            allow_inverted_skip: true,
            locked: false,
            min_span_ticks: min_span_ticks.max(1),
        }
    }

    pub fn is_inverted(self) -> bool {
        self.left_tick > self.right_tick
    }

    pub fn normalized_bounds(self) -> (u64, u64) {
        if self.left_tick <= self.right_tick {
            (self.left_tick, self.right_tick)
        } else {
            (self.right_tick, self.left_tick)
        }
    }

    pub fn span_ticks(self) -> u64 {
        let (lo, hi) = self.normalized_bounds();
        hi.saturating_sub(lo)
    }

    pub fn status(self) -> RangeStatus {
        if self.locked {
            RangeStatus::Locked
        } else if !self.enabled {
            RangeStatus::Disabled
        } else if self.is_inverted() {
            RangeStatus::InvertedSkip
        } else {
            RangeStatus::Active
        }
    }

    pub fn validate(self, project_end_tick: u64) -> Result<(), TransportBarError> {
        if self.left_tick > project_end_tick {
            return Err(TransportBarError::TickOutOfProjectBounds {
                tick: self.left_tick,
                project_end_tick,
            });
        }
        if self.right_tick > project_end_tick {
            return Err(TransportBarError::TickOutOfProjectBounds {
                tick: self.right_tick,
                project_end_tick,
            });
        }
        if self.is_inverted() && !self.allow_inverted_skip {
            return Err(TransportBarError::InvertedRangeDisallowed {
                start_tick: self.left_tick,
                end_tick: self.right_tick,
            });
        }
        let span = self.span_ticks();
        let min_span = self.min_span_ticks.max(1);
        if span < min_span {
            return Err(TransportBarError::InvalidSpanTooShort {
                actual_ticks: span,
                min_span_ticks: min_span,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PunchRangeSpec {
    pub punch_in_tick: u64,
    pub punch_out_tick: u64,
    pub punch_in_enabled: bool,
    pub punch_out_enabled: bool,
    pub auto_link_to_cycle: bool,
    pub locked: bool,
    pub pre_roll_ticks: u64,
    pub post_roll_ticks: u64,
    pub min_span_ticks: u64,
}

impl PunchRangeSpec {
    pub fn new(punch_in_tick: u64, punch_out_tick: u64, min_span_ticks: u64) -> Self {
        Self {
            punch_in_tick,
            punch_out_tick,
            punch_in_enabled: false,
            punch_out_enabled: false,
            auto_link_to_cycle: false,
            locked: false,
            pre_roll_ticks: 0,
            post_roll_ticks: 0,
            min_span_ticks: min_span_ticks.max(1),
        }
    }

    pub fn is_any_enabled(self) -> bool {
        self.punch_in_enabled || self.punch_out_enabled
    }

    pub fn is_window_complete(self) -> bool {
        self.punch_in_enabled && self.punch_out_enabled
    }

    pub fn effective_bounds(self, cycle: CycleRangeSpec) -> (u64, u64) {
        if self.auto_link_to_cycle {
            cycle.normalized_bounds()
        } else {
            (self.punch_in_tick, self.punch_out_tick)
        }
    }

    pub fn pre_roll_start(self, cycle: CycleRangeSpec) -> u64 {
        let (in_tick, _) = self.effective_bounds(cycle);
        in_tick.saturating_sub(self.pre_roll_ticks)
    }

    pub fn post_roll_end(self, cycle: CycleRangeSpec, project_end_tick: u64) -> u64 {
        let (_, out_tick) = self.effective_bounds(cycle);
        out_tick
            .saturating_add(self.post_roll_ticks)
            .min(project_end_tick)
    }

    pub fn status(self) -> RangeStatus {
        if self.locked {
            RangeStatus::Locked
        } else if self.is_any_enabled() {
            RangeStatus::Active
        } else {
            RangeStatus::Disabled
        }
    }

    pub fn validate(
        self,
        cycle: CycleRangeSpec,
        project_end_tick: u64,
    ) -> Result<(), TransportBarError> {
        let (in_tick, out_tick) = self.effective_bounds(cycle);
        if in_tick > project_end_tick {
            return Err(TransportBarError::TickOutOfProjectBounds {
                tick: in_tick,
                project_end_tick,
            });
        }
        if out_tick > project_end_tick {
            return Err(TransportBarError::TickOutOfProjectBounds {
                tick: out_tick,
                project_end_tick,
            });
        }
        if in_tick > out_tick {
            return Err(TransportBarError::InvertedRangeDisallowed {
                start_tick: in_tick,
                end_tick: out_tick,
            });
        }
        let span = out_tick.saturating_sub(in_tick);
        let min_span = self.min_span_ticks.max(1);
        if span < min_span {
            return Err(TransportBarError::InvalidSpanTooShort {
                actual_ticks: span,
                min_span_ticks: min_span,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CueLocator {
    pub id: u32,
    pub tick: u64,
    pub label: String,
    pub hotkey_slot: Option<u8>,
    pub locked: bool,
}

impl CueLocator {
    pub fn new(
        id: u32,
        tick: u64,
        label: impl Into<String>,
        hotkey_slot: Option<u8>,
    ) -> Result<Self, TransportBarError> {
        let text = label.into();
        if text.trim().is_empty() {
            return Err(TransportBarError::EmptyCueLabel);
        }
        if let Some(slot) = hotkey_slot
            && (slot == 0 || slot > MAX_HOTKEY_SLOT)
        {
            return Err(TransportBarError::InvalidHotkeySlot { slot });
        }
        Ok(Self {
            id,
            tick,
            label: text,
            hotkey_slot,
            locked: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RectF64 {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl RectF64 {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width: width.max(0.0),
            height: height.max(0.0),
        }
    }

    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    pub fn contains(self, px: f64, py: f64) -> bool {
        px >= self.x && px <= self.right() && py >= self.y && py <= self.bottom()
    }

    pub fn intersects(self, other: Self) -> bool {
        self.x < other.right()
            && self.right() > other.x
            && self.y < other.bottom()
            && self.bottom() > other.y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewportMetrics {
    pub origin_tick: u64,
    pub pixels_per_tick: f64,
    pub viewport_width_px: f64,
    pub bar_top_px: f64,
    pub cycle_lane_height_px: f64,
    pub punch_lane_height_px: f64,
    pub cue_lane_height_px: f64,
    pub handle_hit_radius_px: f64,
    pub min_visible_bar_width_px: f64,
}

impl ViewportMetrics {
    pub fn validate(self) -> Result<(), TransportBarError> {
        if !self.pixels_per_tick.is_finite() || self.pixels_per_tick <= 0.0 {
            return Err(TransportBarError::InvalidViewportMetrics {
                reason_zh: "每刻度像素比例必须为正有限数".to_string(),
            });
        }
        if !self.viewport_width_px.is_finite() || self.viewport_width_px <= 0.0 {
            return Err(TransportBarError::InvalidViewportMetrics {
                reason_zh: "视口宽度必须为正有限数".to_string(),
            });
        }
        if !self.bar_top_px.is_finite() {
            return Err(TransportBarError::InvalidViewportMetrics {
                reason_zh: "顶部偏移坐标必须为有限数".to_string(),
            });
        }
        if !self.cycle_lane_height_px.is_finite()
            || self.cycle_lane_height_px <= 0.0
            || !self.punch_lane_height_px.is_finite()
            || self.punch_lane_height_px <= 0.0
            || !self.cue_lane_height_px.is_finite()
            || self.cue_lane_height_px <= 0.0
        {
            return Err(TransportBarError::InvalidViewportMetrics {
                reason_zh: "循环轨、穿插轨与定位点轨高度均须为正有限数".to_string(),
            });
        }
        if !self.handle_hit_radius_px.is_finite() || self.handle_hit_radius_px <= 0.0 {
            return Err(TransportBarError::InvalidViewportMetrics {
                reason_zh: "手柄命中半径必须为正有限数".to_string(),
            });
        }
        if !self.min_visible_bar_width_px.is_finite() || self.min_visible_bar_width_px < 0.0 {
            return Err(TransportBarError::InvalidViewportMetrics {
                reason_zh: "最小可见条宽不能为负数或非有限数".to_string(),
            });
        }
        Ok(())
    }

    pub fn cycle_lane_rect(self) -> RectF64 {
        RectF64::new(
            0.0,
            self.bar_top_px,
            self.viewport_width_px,
            self.cycle_lane_height_px,
        )
    }

    pub fn punch_lane_rect(self) -> RectF64 {
        RectF64::new(
            0.0,
            self.bar_top_px + self.cycle_lane_height_px,
            self.viewport_width_px,
            self.punch_lane_height_px,
        )
    }

    pub fn cue_lane_rect(self) -> RectF64 {
        RectF64::new(
            0.0,
            self.bar_top_px + self.cycle_lane_height_px + self.punch_lane_height_px,
            self.viewport_width_px,
            self.cue_lane_height_px,
        )
    }

    pub fn total_height_px(self) -> f64 {
        self.cycle_lane_height_px + self.punch_lane_height_px + self.cue_lane_height_px
    }

    pub fn tick_to_x(self, tick: u64) -> f64 {
        let delta = (tick as f64) - (self.origin_tick as f64);
        delta * self.pixels_per_tick
    }

    pub fn x_to_tick(self, x_px: f64, project_end_tick: u64) -> Result<u64, TransportBarError> {
        if !x_px.is_finite() {
            return Err(TransportBarError::InvalidCoordinate {
                axis_zh: "水平 X"
            });
        }
        let raw = (self.origin_tick as f64) + (x_px / self.pixels_per_tick);
        if raw <= 0.0 {
            return Ok(0);
        }
        let rounded = raw.round() as u64;
        Ok(rounded.min(project_end_tick))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DragHandleKind {
    CycleLeftEdge,
    CycleRightEdge,
    CycleBody,
    PunchInEdge,
    PunchOutEdge,
    PunchBody,
    CueLocatorPin(u32),
    PlayheadScrub,
}

impl DragHandleKind {
    pub fn lane(self) -> BarLaneKind {
        match self {
            Self::CycleLeftEdge | Self::CycleRightEdge | Self::CycleBody => BarLaneKind::CycleLane,
            Self::PunchInEdge | Self::PunchOutEdge | Self::PunchBody => BarLaneKind::PunchLane,
            Self::CueLocatorPin(_) => BarLaneKind::LocatorMarkerLane,
            Self::PlayheadScrub => BarLaneKind::PlayheadOverlay,
        }
    }

    pub fn priority_rank(self) -> u8 {
        match self {
            Self::CycleLeftEdge | Self::CycleRightEdge => 1,
            Self::PunchInEdge | Self::PunchOutEdge => 2,
            Self::CueLocatorPin(_) => 3,
            Self::CycleBody => 4,
            Self::PunchBody => 5,
            Self::PlayheadScrub => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitTarget {
    pub handle: DragHandleKind,
    pub lane: BarLaneKind,
    pub distance_px: f64,
    pub anchor_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DragModifiers {
    pub bypass_snap: bool,
    pub fine_adjust: bool,
    pub preserve_span_slide: bool,
    pub allow_edge_flip: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DragSession {
    pub handle: DragHandleKind,
    pub start_x_px: f64,
    pub anchor_tick: u64,
    pub original_cycle: CycleRangeSpec,
    pub original_punch: PunchRangeSpec,
    pub original_cue_tick: Option<u64>,
    pub original_playhead_tick: u64,
    pub preview_cycle: CycleRangeSpec,
    pub preview_punch: PunchRangeSpec,
    pub preview_cue_tick: Option<u64>,
    pub preview_playhead_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DragPreview {
    pub handle: DragHandleKind,
    pub cycle: CycleRangeSpec,
    pub punch: PunchRangeSpec,
    pub cue_tick: Option<u64>,
    pub playhead_tick: u64,
    pub flipped_cycle_inverted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecordingGateState {
    Standby,
    PreRoll,
    PunchingIn,
    Recording,
    PunchingOut,
    PostRoll,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CycleJumpEvent {
    pub trigger_tick: u64,
    pub target_tick: u64,
    pub is_skip_jump: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransportSegment {
    pub start_tick: u64,
    pub end_tick: u64,
    pub recording_active: bool,
    pub gate_state: RecordingGateState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransportStepResult {
    pub previous_tick: u64,
    pub final_tick: u64,
    pub segments: Vec<TransportSegment>,
    pub jumps: Vec<CycleJumpEvent>,
    pub final_gate_state: RecordingGateState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RenderPrimitiveKind {
    CycleFill,
    CycleBorder,
    CycleLeftFlag,
    CycleRightFlag,
    PunchFill,
    PunchBorder,
    PunchInBracket,
    PunchOutBracket,
    PreRollStrip,
    PostRollStrip,
    CueLocatorPin,
    PlayheadCursor,
    DragHighlight,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarRenderPrimitive {
    pub kind: RenderPrimitiveKind,
    pub lane: BarLaneKind,
    pub rect: RectF64,
    pub color: UiColorToken,
    pub tick_start: u64,
    pub tick_end: u64,
    pub tag_id: Option<u32>,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarRenderPlan {
    pub primitives: Vec<BarRenderPrimitive>,
    pub visible_tick_start: u64,
    pub visible_tick_end: u64,
    pub layout_checksum: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BarConflictCode {
    PunchExceedsCycleBounds,
    OpenEndedPunchInOnly,
    OpenEndedPunchOutOnly,
    PreRollClampedAtZero,
    InvertedCycleWhileRecording,
    CueOutsideProjectEnd,
    CycleDisabledWhilePunchLinked,
}

impl BarConflictCode {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::PunchExceedsCycleBounds => "穿插录音区间超出当前激活的循环区间边界",
            Self::OpenEndedPunchInOnly => "仅启用了穿入点而未启用穿出点，录音将持续至手动停止",
            Self::OpenEndedPunchOutOnly => "仅启用了穿出点而未启用穿入点，录音将从播放起点开始",
            Self::PreRollClampedAtZero => "预卷起点早于零刻度，已自动钳位至工程起点",
            Self::InvertedCycleWhileRecording => {
                "录音待命期间启用了反向跳过循环，请确认是否预期跳过"
            }
            Self::CueOutsideProjectEnd => "存在超出工程终点的记忆定位点",
            Self::CycleDisabledWhilePunchLinked => "穿插区间已联动循环区间，但当前循环开关未启用",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarAuditReport {
    pub conflicts: BTreeSet<BarConflictCode>,
    pub cycle_status: RangeStatus,
    pub punch_status: RangeStatus,
    pub cue_count: usize,
    pub bound_hotkey_slots: BTreeSet<u8>,
    pub is_clean: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransportBarState {
    pub ppq: u32,
    pub time_signature: TimeSignature,
    pub project_end_tick: u64,
    pub playhead_tick: u64,
    pub is_playing: bool,
    pub is_recording: bool,
    pub snap_resolution: SnapResolution,
    pub cycle: CycleRangeSpec,
    pub punch: PunchRangeSpec,
    pub cue_locators: BTreeMap<u32, CueLocator>,
    pub active_drag: Option<DragSession>,
}

impl TransportBarState {
    pub fn new(
        ppq: u32,
        time_signature: TimeSignature,
        project_end_tick: u64,
    ) -> Result<Self, TransportBarError> {
        if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
            return Err(TransportBarError::InvalidPpq { ppq });
        }
        if project_end_tick == 0 {
            return Err(TransportBarError::InvalidProjectEnd { project_end_tick });
        }
        let bar_ticks = time_signature.ticks_per_bar(ppq);
        let beat_ticks = time_signature.ticks_per_beat(ppq);
        let default_right = bar_ticks.saturating_mul(4).min(project_end_tick).max(1);
        let min_span = (beat_ticks / 4).max(1).min(default_right);
        let cycle = CycleRangeSpec::new(0, default_right, min_span);
        let punch = PunchRangeSpec::new(0, default_right, min_span);
        Ok(Self {
            ppq,
            time_signature,
            project_end_tick,
            playhead_tick: 0,
            is_playing: false,
            is_recording: false,
            snap_resolution: SnapResolution::Beat,
            cycle,
            punch,
            cue_locators: BTreeMap::new(),
            active_drag: None,
        })
    }

    pub fn validate(&self) -> Result<(), TransportBarError> {
        if !(MIN_PPQ..=MAX_PPQ).contains(&self.ppq) {
            return Err(TransportBarError::InvalidPpq { ppq: self.ppq });
        }
        if self.project_end_tick == 0 {
            return Err(TransportBarError::InvalidProjectEnd {
                project_end_tick: self.project_end_tick,
            });
        }
        if self.playhead_tick > self.project_end_tick {
            return Err(TransportBarError::TickOutOfProjectBounds {
                tick: self.playhead_tick,
                project_end_tick: self.project_end_tick,
            });
        }
        self.cycle.validate(self.project_end_tick)?;
        self.punch.validate(self.cycle, self.project_end_tick)?;
        let mut used_slots = BTreeMap::new();
        for cue in self.cue_locators.values() {
            if cue.label.trim().is_empty() {
                return Err(TransportBarError::EmptyCueLabel);
            }
            if let Some(slot) = cue.hotkey_slot {
                if slot == 0 || slot > MAX_HOTKEY_SLOT {
                    return Err(TransportBarError::InvalidHotkeySlot { slot });
                }
                if let Some(&existing_id) = used_slots.get(&slot) {
                    return Err(TransportBarError::DuplicateHotkeySlot {
                        slot,
                        existing_cue_id: existing_id,
                    });
                }
                used_slots.insert(slot, cue.id);
            }
        }
        Ok(())
    }

    pub fn set_cycle_bounds(
        &mut self,
        left_tick: u64,
        right_tick: u64,
    ) -> Result<(), TransportBarError> {
        if self.cycle.locked {
            return Err(TransportBarError::RangeLocked {
                lane: BarLaneKind::CycleLane,
            });
        }
        let mut candidate = self.cycle;
        candidate.left_tick = left_tick;
        candidate.right_tick = right_tick;
        candidate.validate(self.project_end_tick)?;
        self.cycle = candidate;
        if self.punch.auto_link_to_cycle && !self.punch.locked {
            let (lo, hi) = self.cycle.normalized_bounds();
            self.punch.punch_in_tick = lo;
            self.punch.punch_out_tick = hi;
        }
        Ok(())
    }

    pub fn set_punch_bounds(
        &mut self,
        punch_in_tick: u64,
        punch_out_tick: u64,
    ) -> Result<(), TransportBarError> {
        if self.punch.locked {
            return Err(TransportBarError::RangeLocked {
                lane: BarLaneKind::PunchLane,
            });
        }
        let mut candidate = self.punch;
        candidate.auto_link_to_cycle = false;
        candidate.punch_in_tick = punch_in_tick;
        candidate.punch_out_tick = punch_out_tick;
        candidate.validate(self.cycle, self.project_end_tick)?;
        self.punch = candidate;
        Ok(())
    }

    pub fn set_punch_auto_link(&mut self, linked: bool) -> Result<(), TransportBarError> {
        if self.punch.locked {
            return Err(TransportBarError::RangeLocked {
                lane: BarLaneKind::PunchLane,
            });
        }
        self.punch.auto_link_to_cycle = linked;
        if linked {
            let (lo, hi) = self.cycle.normalized_bounds();
            self.punch.punch_in_tick = lo;
            self.punch.punch_out_tick = hi;
        }
        Ok(())
    }

    pub fn swap_cycle_locators(&mut self) -> Result<(), TransportBarError> {
        if self.cycle.locked {
            return Err(TransportBarError::RangeLocked {
                lane: BarLaneKind::CycleLane,
            });
        }
        self.set_cycle_bounds(self.cycle.right_tick, self.cycle.left_tick)
    }

    pub fn add_cue_locator(&mut self, cue: CueLocator) -> Result<(), TransportBarError> {
        if self.cue_locators.contains_key(&cue.id) {
            return Err(TransportBarError::DuplicateCueLocatorId { cue_id: cue.id });
        }
        if cue.tick > self.project_end_tick {
            return Err(TransportBarError::TickOutOfProjectBounds {
                tick: cue.tick,
                project_end_tick: self.project_end_tick,
            });
        }
        if let Some(slot) = cue.hotkey_slot {
            if slot == 0 || slot > MAX_HOTKEY_SLOT {
                return Err(TransportBarError::InvalidHotkeySlot { slot });
            }
            for existing in self.cue_locators.values() {
                if existing.hotkey_slot == Some(slot) {
                    return Err(TransportBarError::DuplicateHotkeySlot {
                        slot,
                        existing_cue_id: existing.id,
                    });
                }
            }
        }
        self.cue_locators.insert(cue.id, cue);
        Ok(())
    }

    pub fn move_cue_locator(
        &mut self,
        cue_id: u32,
        new_tick: u64,
    ) -> Result<(), TransportBarError> {
        if new_tick > self.project_end_tick {
            return Err(TransportBarError::TickOutOfProjectBounds {
                tick: new_tick,
                project_end_tick: self.project_end_tick,
            });
        }
        let Some(cue) = self.cue_locators.get_mut(&cue_id) else {
            return Err(TransportBarError::CueLocatorNotFound { cue_id });
        };
        if cue.locked {
            return Err(TransportBarError::CueLocatorLocked { cue_id });
        }
        cue.tick = new_tick;
        Ok(())
    }

    pub fn remove_cue_locator(&mut self, cue_id: u32) -> Result<CueLocator, TransportBarError> {
        let Some(existing) = self.cue_locators.get(&cue_id) else {
            return Err(TransportBarError::CueLocatorNotFound { cue_id });
        };
        if existing.locked {
            return Err(TransportBarError::CueLocatorLocked { cue_id });
        }
        let Some(removed) = self.cue_locators.remove(&cue_id) else {
            return Err(TransportBarError::CueLocatorNotFound { cue_id });
        };
        Ok(removed)
    }

    pub fn jump_to_locator(&mut self, role: LocatorRole) -> Result<u64, TransportBarError> {
        let target = match role {
            LocatorRole::LeftLocator => self.cycle.left_tick,
            LocatorRole::RightLocator => self.cycle.right_tick,
            LocatorRole::PunchIn => {
                if !self.punch.punch_in_enabled && !self.punch.auto_link_to_cycle {
                    return Err(TransportBarError::PunchRangeIncomplete);
                }
                self.punch.effective_bounds(self.cycle).0
            }
            LocatorRole::PunchOut => {
                if !self.punch.punch_out_enabled && !self.punch.auto_link_to_cycle {
                    return Err(TransportBarError::PunchRangeIncomplete);
                }
                self.punch.effective_bounds(self.cycle).1
            }
            LocatorRole::PreRollStart => self.punch.pre_roll_start(self.cycle),
            LocatorRole::PostRollEnd => self.punch.post_roll_end(self.cycle, self.project_end_tick),
            LocatorRole::CueMarker(cue_id) => match self.cue_locators.get(&cue_id) {
                Some(cue) => cue.tick,
                None => return Err(TransportBarError::CueLocatorNotFound { cue_id }),
            },
        };
        self.playhead_tick = target.min(self.project_end_tick);
        Ok(self.playhead_tick)
    }

    pub fn jump_to_cue_hotkey(&mut self, slot: u8) -> Result<u64, TransportBarError> {
        if slot == 0 || slot > MAX_HOTKEY_SLOT {
            return Err(TransportBarError::InvalidHotkeySlot { slot });
        }
        for cue in self.cue_locators.values() {
            if cue.hotkey_slot == Some(slot) {
                self.playhead_tick = cue.tick.min(self.project_end_tick);
                return Ok(self.playhead_tick);
            }
        }
        Err(TransportBarError::HotkeySlotUnbound { slot })
    }

    pub fn hit_test(
        &self,
        viewport: ViewportMetrics,
        x_px: f64,
        y_px: f64,
    ) -> Result<HitTarget, TransportBarError> {
        viewport.validate()?;
        if !x_px.is_finite() {
            return Err(TransportBarError::InvalidCoordinate {
                axis_zh: "水平 X"
            });
        }
        if !y_px.is_finite() {
            return Err(TransportBarError::InvalidCoordinate {
                axis_zh: "垂直 Y"
            });
        }

        let cycle_rect = viewport.cycle_lane_rect();
        let punch_rect = viewport.punch_lane_rect();
        let cue_rect = viewport.cue_lane_rect();
        let radius = viewport.handle_hit_radius_px;

        let mut candidates: Vec<HitTarget> = Vec::new();

        if cycle_rect.contains(x_px, y_px) {
            let left_x = viewport.tick_to_x(self.cycle.left_tick);
            let right_x = viewport.tick_to_x(self.cycle.right_tick);
            let dl = (x_px - left_x).abs();
            let dr = (x_px - right_x).abs();
            if dl <= radius {
                candidates.push(HitTarget {
                    handle: DragHandleKind::CycleLeftEdge,
                    lane: BarLaneKind::CycleLane,
                    distance_px: dl,
                    anchor_tick: self.cycle.left_tick,
                });
            }
            if dr <= radius {
                candidates.push(HitTarget {
                    handle: DragHandleKind::CycleRightEdge,
                    lane: BarLaneKind::CycleLane,
                    distance_px: dr,
                    anchor_tick: self.cycle.right_tick,
                });
            }
            let min_x = left_x.min(right_x);
            let max_x = left_x.max(right_x);
            if x_px >= min_x && x_px <= max_x {
                let tick = viewport.x_to_tick(x_px, self.project_end_tick)?;
                candidates.push(HitTarget {
                    handle: DragHandleKind::CycleBody,
                    lane: BarLaneKind::CycleLane,
                    distance_px: 0.0,
                    anchor_tick: tick,
                });
            }
        }

        if punch_rect.contains(x_px, y_px) {
            let (in_tick, out_tick) = self.punch.effective_bounds(self.cycle);
            let in_x = viewport.tick_to_x(in_tick);
            let out_x = viewport.tick_to_x(out_tick);
            let di = (x_px - in_x).abs();
            let do_dist = (x_px - out_x).abs();
            if di <= radius {
                candidates.push(HitTarget {
                    handle: DragHandleKind::PunchInEdge,
                    lane: BarLaneKind::PunchLane,
                    distance_px: di,
                    anchor_tick: in_tick,
                });
            }
            if do_dist <= radius {
                candidates.push(HitTarget {
                    handle: DragHandleKind::PunchOutEdge,
                    lane: BarLaneKind::PunchLane,
                    distance_px: do_dist,
                    anchor_tick: out_tick,
                });
            }
            if x_px >= in_x && x_px <= out_x {
                let tick = viewport.x_to_tick(x_px, self.project_end_tick)?;
                candidates.push(HitTarget {
                    handle: DragHandleKind::PunchBody,
                    lane: BarLaneKind::PunchLane,
                    distance_px: 0.0,
                    anchor_tick: tick,
                });
            }
        }

        if cue_rect.contains(x_px, y_px) {
            for cue in self.cue_locators.values() {
                let cx = viewport.tick_to_x(cue.tick);
                let dist = (x_px - cx).abs();
                if dist <= radius {
                    candidates.push(HitTarget {
                        handle: DragHandleKind::CueLocatorPin(cue.id),
                        lane: BarLaneKind::LocatorMarkerLane,
                        distance_px: dist,
                        anchor_tick: cue.tick,
                    });
                }
            }
        }

        if let Some(best) = select_best_hit(&candidates) {
            return Ok(best);
        }

        let fallback_tick = viewport.x_to_tick(x_px, self.project_end_tick)?;
        Ok(HitTarget {
            handle: DragHandleKind::PlayheadScrub,
            lane: BarLaneKind::PlayheadOverlay,
            distance_px: 0.0,
            anchor_tick: fallback_tick,
        })
    }

    pub fn begin_drag(
        &mut self,
        viewport: ViewportMetrics,
        x_px: f64,
        y_px: f64,
    ) -> Result<DragSession, TransportBarError> {
        if self.active_drag.is_some() {
            return Err(TransportBarError::DragSessionAlreadyActive);
        }
        let target = self.hit_test(viewport, x_px, y_px)?;
        match target.handle {
            DragHandleKind::CycleLeftEdge
            | DragHandleKind::CycleRightEdge
            | DragHandleKind::CycleBody => {
                if self.cycle.locked {
                    return Err(TransportBarError::RangeLocked {
                        lane: BarLaneKind::CycleLane,
                    });
                }
            }
            DragHandleKind::PunchInEdge
            | DragHandleKind::PunchOutEdge
            | DragHandleKind::PunchBody => {
                if self.punch.locked {
                    return Err(TransportBarError::RangeLocked {
                        lane: BarLaneKind::PunchLane,
                    });
                }
            }
            DragHandleKind::CueLocatorPin(cue_id) => {
                if let Some(cue) = self.cue_locators.get(&cue_id)
                    && cue.locked
                {
                    return Err(TransportBarError::CueLocatorLocked { cue_id });
                }
            }
            DragHandleKind::PlayheadScrub => {}
        }

        let cue_tick = match target.handle {
            DragHandleKind::CueLocatorPin(cue_id) => self.cue_locators.get(&cue_id).map(|c| c.tick),
            _ => None,
        };

        let session = DragSession {
            handle: target.handle,
            start_x_px: x_px,
            anchor_tick: target.anchor_tick,
            original_cycle: self.cycle,
            original_punch: self.punch,
            original_cue_tick: cue_tick,
            original_playhead_tick: self.playhead_tick,
            preview_cycle: self.cycle,
            preview_punch: self.punch,
            preview_cue_tick: cue_tick,
            preview_playhead_tick: self.playhead_tick,
        };
        self.active_drag = Some(session);
        Ok(session)
    }

    pub fn update_drag(
        &mut self,
        viewport: ViewportMetrics,
        current_x_px: f64,
        modifiers: DragModifiers,
    ) -> Result<DragPreview, TransportBarError> {
        viewport.validate()?;
        if !current_x_px.is_finite() {
            return Err(TransportBarError::InvalidCoordinate {
                axis_zh: "水平 X"
            });
        }
        let Some(mut session) = self.active_drag else {
            return Err(TransportBarError::NoActiveDragSession);
        };

        let scale = if modifiers.fine_adjust { 0.25 } else { 1.0 };
        let effective_x = session.start_x_px + (current_x_px - session.start_x_px) * scale;
        let raw_tick = viewport.x_to_tick(effective_x, self.project_end_tick)?;
        let snapped_tick = if modifiers.bypass_snap {
            raw_tick
        } else {
            self.snap_resolution
                .snap_tick(raw_tick, self.ppq, self.time_signature)
                .min(self.project_end_tick)
        };

        let mut next_cycle = session.original_cycle;
        let mut next_punch = session.original_punch;
        let mut next_cue_tick = session.original_cue_tick;
        let mut next_playhead = session.original_playhead_tick;

        match session.handle {
            DragHandleKind::CycleLeftEdge => {
                let min_span = next_cycle.min_span_ticks.max(1);
                if snapped_tick <= next_cycle.right_tick {
                    let clamped = snapped_tick.min(next_cycle.right_tick.saturating_sub(min_span));
                    next_cycle.left_tick = clamped;
                } else if next_cycle.allow_inverted_skip && modifiers.allow_edge_flip {
                    let clamped = snapped_tick
                        .max(next_cycle.right_tick.saturating_add(min_span))
                        .min(self.project_end_tick);
                    next_cycle.left_tick = clamped;
                } else {
                    next_cycle.left_tick = next_cycle.right_tick.saturating_sub(min_span);
                }
                if next_punch.auto_link_to_cycle && !next_punch.locked {
                    let (lo, hi) = next_cycle.normalized_bounds();
                    next_punch.punch_in_tick = lo;
                    next_punch.punch_out_tick = hi;
                }
            }
            DragHandleKind::CycleRightEdge => {
                let min_span = next_cycle.min_span_ticks.max(1);
                if snapped_tick >= next_cycle.left_tick {
                    let clamped = snapped_tick
                        .max(next_cycle.left_tick.saturating_add(min_span))
                        .min(self.project_end_tick);
                    next_cycle.right_tick = clamped;
                } else if next_cycle.allow_inverted_skip && modifiers.allow_edge_flip {
                    let clamped = snapped_tick.min(next_cycle.left_tick.saturating_sub(min_span));
                    next_cycle.right_tick = clamped;
                } else {
                    next_cycle.right_tick = next_cycle
                        .left_tick
                        .saturating_add(min_span)
                        .min(self.project_end_tick);
                }
                if next_punch.auto_link_to_cycle && !next_punch.locked {
                    let (lo, hi) = next_cycle.normalized_bounds();
                    next_punch.punch_in_tick = lo;
                    next_punch.punch_out_tick = hi;
                }
            }
            DragHandleKind::CycleBody => {
                let delta = (snapped_tick as i128) - (session.anchor_tick as i128);
                let (lo, hi) = next_cycle.normalized_bounds();
                let span = hi.saturating_sub(lo);
                let max_lo = self.project_end_tick.saturating_sub(span);
                let shifted_lo = ((lo as i128) + delta).clamp(0, max_lo as i128) as u64;
                let shifted_hi = shifted_lo.saturating_add(span);
                if next_cycle.is_inverted() {
                    next_cycle.left_tick = shifted_hi;
                    next_cycle.right_tick = shifted_lo;
                } else {
                    next_cycle.left_tick = shifted_lo;
                    next_cycle.right_tick = shifted_hi;
                }
                if next_punch.auto_link_to_cycle && !next_punch.locked {
                    next_punch.punch_in_tick = shifted_lo;
                    next_punch.punch_out_tick = shifted_hi;
                }
            }
            DragHandleKind::PunchInEdge => {
                let min_span = next_punch.min_span_ticks.max(1);
                let (_, out_tick) = next_punch.effective_bounds(next_cycle);
                next_punch.auto_link_to_cycle = false;
                next_punch.punch_in_tick = snapped_tick.min(out_tick.saturating_sub(min_span));
                next_punch.punch_out_tick = out_tick;
            }
            DragHandleKind::PunchOutEdge => {
                let min_span = next_punch.min_span_ticks.max(1);
                let (in_tick, _) = next_punch.effective_bounds(next_cycle);
                next_punch.auto_link_to_cycle = false;
                next_punch.punch_in_tick = in_tick;
                next_punch.punch_out_tick = snapped_tick
                    .max(in_tick.saturating_add(min_span))
                    .min(self.project_end_tick);
            }
            DragHandleKind::PunchBody => {
                let delta = (snapped_tick as i128) - (session.anchor_tick as i128);
                let (lo, hi) = next_punch.effective_bounds(next_cycle);
                let span = hi.saturating_sub(lo);
                let max_lo = self.project_end_tick.saturating_sub(span);
                let shifted_lo = if modifiers.preserve_span_slide || true {
                    ((lo as i128) + delta).clamp(0, max_lo as i128) as u64
                } else {
                    lo
                };
                next_punch.auto_link_to_cycle = false;
                next_punch.punch_in_tick = shifted_lo;
                next_punch.punch_out_tick = shifted_lo.saturating_add(span);
            }
            DragHandleKind::CueLocatorPin(_) => {
                next_cue_tick = Some(snapped_tick);
            }
            DragHandleKind::PlayheadScrub => {
                next_playhead = snapped_tick;
            }
        }

        session.preview_cycle = next_cycle;
        session.preview_punch = next_punch;
        session.preview_cue_tick = next_cue_tick;
        session.preview_playhead_tick = next_playhead;
        self.active_drag = Some(session);

        Ok(DragPreview {
            handle: session.handle,
            cycle: next_cycle,
            punch: next_punch,
            cue_tick: next_cue_tick,
            playhead_tick: next_playhead,
            flipped_cycle_inverted: next_cycle.is_inverted()
                != session.original_cycle.is_inverted(),
        })
    }

    pub fn commit_drag(&mut self) -> Result<DragPreview, TransportBarError> {
        let Some(session) = self.active_drag.take() else {
            return Err(TransportBarError::NoActiveDragSession);
        };
        session.preview_cycle.validate(self.project_end_tick)?;
        session
            .preview_punch
            .validate(session.preview_cycle, self.project_end_tick)?;
        self.cycle = session.preview_cycle;
        self.punch = session.preview_punch;
        self.playhead_tick = session.preview_playhead_tick.min(self.project_end_tick);
        if let (DragHandleKind::CueLocatorPin(cue_id), Some(new_tick)) =
            (session.handle, session.preview_cue_tick)
            && let Some(cue) = self.cue_locators.get_mut(&cue_id)
        {
            cue.tick = new_tick.min(self.project_end_tick);
        }
        Ok(DragPreview {
            handle: session.handle,
            cycle: self.cycle,
            punch: self.punch,
            cue_tick: session.preview_cue_tick,
            playhead_tick: self.playhead_tick,
            flipped_cycle_inverted: self.cycle.is_inverted()
                != session.original_cycle.is_inverted(),
        })
    }

    pub fn cancel_drag(&mut self) -> Result<(), TransportBarError> {
        let Some(session) = self.active_drag.take() else {
            return Err(TransportBarError::NoActiveDragSession);
        };
        self.cycle = session.original_cycle;
        self.punch = session.original_punch;
        self.playhead_tick = session.original_playhead_tick;
        Ok(())
    }

    pub fn recording_gate_at(&self, tick: u64) -> RecordingGateState {
        if !self.is_recording {
            return RecordingGateState::Standby;
        }
        let (punch_in, punch_out) = self.punch.effective_bounds(self.cycle);
        let pre_start = self.punch.pre_roll_start(self.cycle);
        let post_end = self.punch.post_roll_end(self.cycle, self.project_end_tick);

        match (self.punch.punch_in_enabled, self.punch.punch_out_enabled) {
            (false, false) => RecordingGateState::Recording,
            (true, false) => {
                if tick < punch_in {
                    if self.punch.pre_roll_ticks > 0 && tick >= pre_start {
                        RecordingGateState::PreRoll
                    } else {
                        RecordingGateState::Standby
                    }
                } else if tick == punch_in {
                    RecordingGateState::PunchingIn
                } else {
                    RecordingGateState::Recording
                }
            }
            (false, true) => {
                if tick < punch_out {
                    RecordingGateState::Recording
                } else if tick == punch_out {
                    RecordingGateState::PunchingOut
                } else if self.punch.post_roll_ticks > 0 && tick <= post_end {
                    RecordingGateState::PostRoll
                } else {
                    RecordingGateState::Standby
                }
            }
            (true, true) => {
                if tick < punch_in {
                    if self.punch.pre_roll_ticks > 0 && tick >= pre_start {
                        RecordingGateState::PreRoll
                    } else {
                        RecordingGateState::Standby
                    }
                } else if tick == punch_in {
                    RecordingGateState::PunchingIn
                } else if tick < punch_out {
                    RecordingGateState::Recording
                } else if tick == punch_out {
                    RecordingGateState::PunchingOut
                } else if self.punch.post_roll_ticks > 0 && tick <= post_end {
                    RecordingGateState::PostRoll
                } else {
                    RecordingGateState::Standby
                }
            }
        }
    }

    pub fn advance_transport(&mut self, delta_ticks: u64) -> TransportStepResult {
        let previous_tick = self.playhead_tick;
        let mut cursor = self.playhead_tick;
        let mut remaining = delta_ticks;
        let mut segments = Vec::new();
        let mut jumps = Vec::new();
        let mut guard_steps: u32 = 0;

        while remaining > 0 && guard_steps < 64 {
            guard_steps = guard_steps.saturating_add(1);

            if self.cycle.enabled && self.cycle.is_inverted() {
                let (skip_start, skip_end) = self.cycle.normalized_bounds();
                if cursor >= skip_start && cursor < skip_end {
                    jumps.push(CycleJumpEvent {
                        trigger_tick: cursor,
                        target_tick: skip_end,
                        is_skip_jump: true,
                    });
                    cursor = skip_end;
                    continue;
                }
            }

            let mut step_limit = cursor.saturating_add(remaining).min(self.project_end_tick);
            let mut cycle_wrap_target: Option<(u64, bool)> = None;

            if self.cycle.enabled {
                if !self.cycle.is_inverted() {
                    if cursor < self.cycle.right_tick && step_limit >= self.cycle.right_tick {
                        step_limit = self.cycle.right_tick;
                        cycle_wrap_target = Some((self.cycle.left_tick, false));
                    }
                } else {
                    let (skip_start, skip_end) = self.cycle.normalized_bounds();
                    if cursor < skip_start && step_limit >= skip_start {
                        step_limit = skip_start;
                        cycle_wrap_target = Some((skip_end, true));
                    }
                }
            }

            if step_limit > cursor {
                let consumed = step_limit.saturating_sub(cursor);
                self.push_punch_split_segments(cursor, step_limit, &mut segments);
                cursor = step_limit;
                remaining = remaining.saturating_sub(consumed);
            } else {
                break;
            }

            if let Some((target_tick, is_skip)) = cycle_wrap_target {
                jumps.push(CycleJumpEvent {
                    trigger_tick: cursor,
                    target_tick,
                    is_skip_jump: is_skip,
                });
                cursor = target_tick;
            }
        }

        self.playhead_tick = cursor.min(self.project_end_tick);
        let final_gate_state = self.recording_gate_at(self.playhead_tick);
        TransportStepResult {
            previous_tick,
            final_tick: self.playhead_tick,
            segments,
            jumps,
            final_gate_state,
        }
    }

    fn push_punch_split_segments(
        &self,
        seg_start: u64,
        seg_end: u64,
        out: &mut Vec<TransportSegment>,
    ) {
        let mut boundaries = BTreeSet::new();
        boundaries.insert(seg_start);
        boundaries.insert(seg_end);

        if self.is_recording {
            let (punch_in, punch_out) = self.punch.effective_bounds(self.cycle);
            let pre_start = self.punch.pre_roll_start(self.cycle);
            let post_end = self.punch.post_roll_end(self.cycle, self.project_end_tick);
            for pt in [pre_start, punch_in, punch_out, post_end] {
                if pt > seg_start && pt < seg_end {
                    boundaries.insert(pt);
                }
            }
        }

        let ordered: Vec<u64> = boundaries.into_iter().collect();
        for pair in ordered.windows(2) {
            let s = pair[0];
            let e = pair[1];
            if e <= s {
                continue;
            }
            let mid_probe = s;
            let gate = self.recording_gate_at(mid_probe);
            let recording_active = matches!(
                gate,
                RecordingGateState::PunchingIn | RecordingGateState::Recording
            );
            out.push(TransportSegment {
                start_tick: s,
                end_tick: e,
                recording_active,
                gate_state: gate,
            });
        }
    }

    pub fn compute_render_plan(
        &self,
        viewport: ViewportMetrics,
        palette: TransportBarPalette,
    ) -> Result<BarRenderPlan, TransportBarError> {
        viewport.validate()?;
        let visible_tick_start = viewport.origin_tick;
        let visible_tick_end =
            viewport.x_to_tick(viewport.viewport_width_px, self.project_end_tick)?;

        let active_cycle = match self.active_drag {
            Some(session) => session.preview_cycle,
            None => self.cycle,
        };
        let active_punch = match self.active_drag {
            Some(session) => session.preview_punch,
            None => self.punch,
        };
        let active_playhead = match self.active_drag {
            Some(session) => session.preview_playhead_tick,
            None => self.playhead_tick,
        };

        let mut primitives = Vec::new();
        let cycle_lane = viewport.cycle_lane_rect();
        let punch_lane = viewport.punch_lane_rect();
        let cue_lane = viewport.cue_lane_rect();

        let (c_lo, c_hi) = active_cycle.normalized_bounds();
        if let Some(bar_rect) =
            clip_horizontal_bar(viewport, c_lo, c_hi, cycle_lane.y, cycle_lane.height)
        {
            let fill_color = if !active_cycle.enabled {
                palette.cycle_disabled_fill
            } else if active_cycle.is_inverted() {
                palette.cycle_inverted_fill
            } else {
                palette.cycle_active_fill
            };
            primitives.push(BarRenderPrimitive {
                kind: RenderPrimitiveKind::CycleFill,
                lane: BarLaneKind::CycleLane,
                rect: bar_rect,
                color: fill_color,
                tick_start: c_lo,
                tick_end: c_hi,
                tag_id: None,
                label: if active_cycle.is_inverted() {
                    "反向跳过区间".to_string()
                } else {
                    "循环区间".to_string()
                },
            });
            primitives.push(BarRenderPrimitive {
                kind: RenderPrimitiveKind::CycleBorder,
                lane: BarLaneKind::CycleLane,
                rect: bar_rect,
                color: palette.cycle_border,
                tick_start: c_lo,
                tick_end: c_hi,
                tag_id: None,
                label: "循环边框".to_string(),
            });
        }

        push_locator_flag(
            &mut primitives,
            viewport,
            active_cycle.left_tick,
            cycle_lane,
            RenderPrimitiveKind::CycleLeftFlag,
            BarLaneKind::CycleLane,
            palette.locator_flag,
            "左定位点",
        );
        push_locator_flag(
            &mut primitives,
            viewport,
            active_cycle.right_tick,
            cycle_lane,
            RenderPrimitiveKind::CycleRightFlag,
            BarLaneKind::CycleLane,
            palette.locator_flag,
            "右定位点",
        );

        let (p_in, p_out) = active_punch.effective_bounds(active_cycle);
        if active_punch.pre_roll_ticks > 0 {
            let pre_start = active_punch.pre_roll_start(active_cycle);
            if pre_start < p_in
                && let Some(pre_rect) =
                    clip_horizontal_bar(viewport, pre_start, p_in, punch_lane.y, punch_lane.height)
            {
                primitives.push(BarRenderPrimitive {
                    kind: RenderPrimitiveKind::PreRollStrip,
                    lane: BarLaneKind::PunchLane,
                    rect: pre_rect,
                    color: palette.preroll_hatch,
                    tick_start: pre_start,
                    tick_end: p_in,
                    tag_id: None,
                    label: "预卷区间".to_string(),
                });
            }
        }

        if let Some(p_rect) =
            clip_horizontal_bar(viewport, p_in, p_out, punch_lane.y, punch_lane.height)
        {
            let punch_fill = if self.is_recording && active_punch.is_any_enabled() {
                palette.punch_armed_fill
            } else if active_punch.is_any_enabled() {
                palette.punch_active_fill
            } else {
                palette.cycle_disabled_fill
            };
            primitives.push(BarRenderPrimitive {
                kind: RenderPrimitiveKind::PunchFill,
                lane: BarLaneKind::PunchLane,
                rect: p_rect,
                color: punch_fill,
                tick_start: p_in,
                tick_end: p_out,
                tag_id: None,
                label: "穿插录音区间".to_string(),
            });
            primitives.push(BarRenderPrimitive {
                kind: RenderPrimitiveKind::PunchBorder,
                lane: BarLaneKind::PunchLane,
                rect: p_rect,
                color: palette.punch_border,
                tick_start: p_in,
                tick_end: p_out,
                tag_id: None,
                label: "穿插边框".to_string(),
            });
        }

        if active_punch.post_roll_ticks > 0 {
            let post_end = active_punch.post_roll_end(active_cycle, self.project_end_tick);
            if post_end > p_out
                && let Some(post_rect) =
                    clip_horizontal_bar(viewport, p_out, post_end, punch_lane.y, punch_lane.height)
            {
                primitives.push(BarRenderPrimitive {
                    kind: RenderPrimitiveKind::PostRollStrip,
                    lane: BarLaneKind::PunchLane,
                    rect: post_rect,
                    color: palette.postroll_hatch,
                    tick_start: p_out,
                    tick_end: post_end,
                    tag_id: None,
                    label: "后卷区间".to_string(),
                });
            }
        }

        push_locator_flag(
            &mut primitives,
            viewport,
            p_in,
            punch_lane,
            RenderPrimitiveKind::PunchInBracket,
            BarLaneKind::PunchLane,
            palette.punch_border,
            "穿入点",
        );
        push_locator_flag(
            &mut primitives,
            viewport,
            p_out,
            punch_lane,
            RenderPrimitiveKind::PunchOutBracket,
            BarLaneKind::PunchLane,
            palette.punch_border,
            "穿出点",
        );

        let mut ordered_cues: Vec<(u64, u32, &CueLocator)> = self
            .cue_locators
            .values()
            .map(|cue| {
                let tick = match self.active_drag {
                    Some(session) => match (session.handle, session.preview_cue_tick) {
                        (DragHandleKind::CueLocatorPin(id), Some(t)) if id == cue.id => t,
                        _ => cue.tick,
                    },
                    None => cue.tick,
                };
                (tick, cue.id, cue)
            })
            .collect();
        ordered_cues.sort_by_key(|(tick, id, _)| (*tick, *id));

        for (tick, id, cue) in ordered_cues {
            let x = viewport.tick_to_x(tick);
            if x >= -viewport.handle_hit_radius_px
                && x <= viewport.viewport_width_px + viewport.handle_hit_radius_px
            {
                primitives.push(BarRenderPrimitive {
                    kind: RenderPrimitiveKind::CueLocatorPin,
                    lane: BarLaneKind::LocatorMarkerLane,
                    rect: RectF64::new(x - 4.0, cue_lane.y, 8.0, cue_lane.height),
                    color: palette.cue_pin_fill,
                    tick_start: tick,
                    tick_end: tick,
                    tag_id: Some(id),
                    label: cue.label.clone(),
                });
            }
        }

        if let Some(session) = self.active_drag {
            let highlight_x = viewport.tick_to_x(match session.handle {
                DragHandleKind::CycleLeftEdge => session.preview_cycle.left_tick,
                DragHandleKind::CycleRightEdge => session.preview_cycle.right_tick,
                DragHandleKind::CycleBody => session.preview_cycle.normalized_bounds().0,
                DragHandleKind::PunchInEdge => {
                    session
                        .preview_punch
                        .effective_bounds(session.preview_cycle)
                        .0
                }
                DragHandleKind::PunchOutEdge => {
                    session
                        .preview_punch
                        .effective_bounds(session.preview_cycle)
                        .1
                }
                DragHandleKind::PunchBody => {
                    session
                        .preview_punch
                        .effective_bounds(session.preview_cycle)
                        .0
                }
                DragHandleKind::CueLocatorPin(_) => match session.preview_cue_tick {
                    Some(t) => t,
                    None => session.anchor_tick,
                },
                DragHandleKind::PlayheadScrub => session.preview_playhead_tick,
            });
            primitives.push(BarRenderPrimitive {
                kind: RenderPrimitiveKind::DragHighlight,
                lane: session.handle.lane(),
                rect: RectF64::new(
                    highlight_x - 3.0,
                    viewport.bar_top_px,
                    6.0,
                    viewport.total_height_px(),
                ),
                color: palette.handle_dragging,
                tick_start: session.anchor_tick,
                tick_end: session.anchor_tick,
                tag_id: None,
                label: "拖拽高亮".to_string(),
            });
        }

        let playhead_x = viewport.tick_to_x(active_playhead);
        if playhead_x >= -2.0 && playhead_x <= viewport.viewport_width_px + 2.0 {
            primitives.push(BarRenderPrimitive {
                kind: RenderPrimitiveKind::PlayheadCursor,
                lane: BarLaneKind::PlayheadOverlay,
                rect: RectF64::new(
                    playhead_x - 1.0,
                    viewport.bar_top_px,
                    2.0,
                    viewport.total_height_px(),
                ),
                color: palette.playhead_line,
                tick_start: active_playhead,
                tick_end: active_playhead,
                tag_id: None,
                label: "播放头".to_string(),
            });
        }

        let layout_checksum = compute_primitives_checksum(&primitives);
        Ok(BarRenderPlan {
            primitives,
            visible_tick_start,
            visible_tick_end,
            layout_checksum,
        })
    }

    pub fn audit_bar_state(&self) -> BarAuditReport {
        let mut conflicts = BTreeSet::new();
        let (c_lo, c_hi) = self.cycle.normalized_bounds();
        let (p_in, p_out) = self.punch.effective_bounds(self.cycle);

        if self.cycle.enabled && self.punch.is_any_enabled() && (p_in < c_lo || p_out > c_hi) {
            conflicts.insert(BarConflictCode::PunchExceedsCycleBounds);
        }
        if self.punch.punch_in_enabled && !self.punch.punch_out_enabled {
            conflicts.insert(BarConflictCode::OpenEndedPunchInOnly);
        }
        if !self.punch.punch_in_enabled && self.punch.punch_out_enabled {
            conflicts.insert(BarConflictCode::OpenEndedPunchOutOnly);
        }
        if self.punch.pre_roll_ticks > p_in {
            conflicts.insert(BarConflictCode::PreRollClampedAtZero);
        }
        if self.cycle.enabled && self.cycle.is_inverted() && self.is_recording {
            conflicts.insert(BarConflictCode::InvertedCycleWhileRecording);
        }
        if self.punch.auto_link_to_cycle && self.punch.is_any_enabled() && !self.cycle.enabled {
            conflicts.insert(BarConflictCode::CycleDisabledWhilePunchLinked);
        }
        for cue in self.cue_locators.values() {
            if cue.tick > self.project_end_tick {
                conflicts.insert(BarConflictCode::CueOutsideProjectEnd);
            }
        }

        let mut bound_hotkey_slots = BTreeSet::new();
        for cue in self.cue_locators.values() {
            if let Some(slot) = cue.hotkey_slot {
                bound_hotkey_slots.insert(slot);
            }
        }

        let is_clean = conflicts.is_empty();
        BarAuditReport {
            conflicts,
            cycle_status: self.cycle.status(),
            punch_status: self.punch.status(),
            cue_count: self.cue_locators.len(),
            bound_hotkey_slots,
            is_clean,
        }
    }
}

fn select_best_hit(candidates: &[HitTarget]) -> Option<HitTarget> {
    let mut best: Option<HitTarget> = None;
    for &item in candidates {
        match best {
            None => best = Some(item),
            Some(current) => {
                let item_rank = item.handle.priority_rank();
                let current_rank = current.handle.priority_rank();
                let better = if item_rank != current_rank {
                    item_rank < current_rank
                } else if (item.distance_px - current.distance_px).abs() > 1e-9 {
                    item.distance_px < current.distance_px
                } else {
                    item.handle < current.handle
                };
                if better {
                    best = Some(item);
                }
            }
        }
    }
    best
}

fn clip_horizontal_bar(
    viewport: ViewportMetrics,
    tick_start: u64,
    tick_end: u64,
    lane_y: f64,
    lane_height: f64,
) -> Option<RectF64> {
    let raw_x0 = viewport.tick_to_x(tick_start);
    let raw_x1 = viewport.tick_to_x(tick_end);
    if raw_x1 < 0.0 || raw_x0 > viewport.viewport_width_px {
        return None;
    }
    let clipped_x0 = raw_x0.clamp(0.0, viewport.viewport_width_px);
    let clipped_x1 = raw_x1.clamp(0.0, viewport.viewport_width_px);
    let width = (clipped_x1 - clipped_x0).max(viewport.min_visible_bar_width_px);
    Some(RectF64::new(clipped_x0, lane_y, width, lane_height))
}

#[allow(clippy::too_many_arguments)]
fn push_locator_flag(
    out: &mut Vec<BarRenderPrimitive>,
    viewport: ViewportMetrics,
    tick: u64,
    lane_rect: RectF64,
    kind: RenderPrimitiveKind,
    lane: BarLaneKind,
    color: UiColorToken,
    label: &str,
) {
    let x = viewport.tick_to_x(tick);
    if x >= -viewport.handle_hit_radius_px
        && x <= viewport.viewport_width_px + viewport.handle_hit_radius_px
    {
        out.push(BarRenderPrimitive {
            kind,
            lane,
            rect: RectF64::new(x - 4.0, lane_rect.y, 8.0, lane_rect.height),
            color,
            tick_start: tick,
            tick_end: tick,
            tag_id: None,
            label: label.to_string(),
        });
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= b as u64;
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn compute_primitives_checksum(primitives: &[BarRenderPrimitive]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for prim in primitives {
        fnv1a_update(&mut hash, &[prim.kind as u8, prim.lane as u8]);
        fnv1a_update(&mut hash, &prim.rect.x.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &prim.rect.y.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &prim.rect.width.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &prim.rect.height.to_bits().to_le_bytes());
        fnv1a_update(&mut hash, &prim.color.to_packed_u32().to_le_bytes());
        fnv1a_update(&mut hash, &prim.tick_start.to_le_bytes());
        fnv1a_update(&mut hash, &prim.tick_end.to_le_bytes());
        if let Some(tag) = prim.tag_id {
            fnv1a_update(&mut hash, &tag.to_le_bytes());
        }
        fnv1a_update(&mut hash, prim.label.as_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
