use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

pub fn canonical_ppq() -> u64 {
    960
}

pub fn min_bpm_milli() -> u32 {
    20_000
}

pub fn max_bpm_milli() -> u32 {
    400_000
}

pub fn straight_swing_permille() -> u16 {
    500
}

pub fn min_swing_permille() -> u16 {
    333
}

pub fn max_swing_permille() -> u16 {
    750
}

pub fn max_timing_offset_ticks() -> i64 {
    480
}

pub fn max_humanize_ticks() -> u32 {
    120
}

pub fn max_humanize_velocity() -> u8 {
    40
}

pub fn max_cycle_steps() -> u8 {
    64
}

pub fn neutral_scale_permille() -> u16 {
    1000
}

pub fn max_velocity_scale_permille() -> u16 {
    2000
}

pub fn min_duration_scale_permille() -> u16 {
    50
}

pub fn max_duration_scale_permille() -> u16 {
    4000
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwingSpecError {
    InvalidPpq {
        actual: u32,
    },
    InvalidBpmMilli {
        actual: u32,
    },
    InvalidSampleRate {
        actual: u32,
    },
    InvalidSwingRatioPermille {
        actual: u16,
        min: u16,
        max: u16,
    },
    InvalidStepCount {
        actual: u8,
    },
    StepVectorLengthMismatch {
        expected: usize,
        actual: usize,
    },
    OffsetOutOfRange {
        offset_ticks: i64,
        limit_ticks: i64,
    },
    WeightOutOfRange {
        field: &'static str,
        value: u16,
        max: u16,
    },
    ScaleOutOfRange {
        field: &'static str,
        value: u16,
        min: u16,
        max: u16,
    },
    HumanizeRangeExceeded {
        field: &'static str,
        actual: u32,
        max: u32,
    },
    EmptyEventList,
    DuplicateEventId {
        event_id: u64,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidDuration {
        duration_ticks: u64,
    },
    InvalidNotePitch {
        pitch: u8,
    },
    InvalidChannel {
        channel: u8,
    },
    TickOverflow,
    PresetNotFound {
        code: String,
    },
}

impl fmt::Display for SwingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq { actual } => {
                write!(f, "不支持的时间基准 PPQ：{actual}（允许范围 1..=9600）")
            }
            Self::InvalidBpmMilli { actual } => {
                write!(
                    f,
                    "速度参数超出范围：{actual}（允许范围 {}..={} 毫 BPM）",
                    min_bpm_milli(),
                    max_bpm_milli()
                )
            }
            Self::InvalidSampleRate { actual } => {
                write!(f, "采样率非法：{actual} Hz（允许范围 8000..=384000 Hz）")
            }
            Self::InvalidSwingRatioPermille { actual, min, max } => {
                write!(f, "摇摆比例超出范围：{actual}‰（允许范围 {min}..={max}‰）")
            }
            Self::InvalidStepCount { actual } => {
                write!(
                    f,
                    "律动周期步数非法：{actual}（允许范围 1..={}）",
                    max_cycle_steps()
                )
            }
            Self::StepVectorLengthMismatch { expected, actual } => {
                write!(f, "步进表长度不匹配：期望 {expected}，实际 {actual}")
            }
            Self::OffsetOutOfRange {
                offset_ticks,
                limit_ticks,
            } => {
                write!(
                    f,
                    "微时序偏移超出上限：{offset_ticks} tick（允许绝对值不超过 {limit_ticks} tick）"
                )
            }
            Self::WeightOutOfRange { field, value, max } => {
                write!(
                    f,
                    "权重字段 {field} 超出范围：{value}‰（允许范围 0..={max}‰）"
                )
            }
            Self::ScaleOutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "缩放字段 {field} 超出范围：{value}‰（允许范围 {min}..={max}‰）"
                )
            }
            Self::HumanizeRangeExceeded { field, actual, max } => {
                write!(f, "人性化参数 {field} 超出上限：{actual}（最大值 {max}）")
            }
            Self::EmptyEventList => write!(f, "鼓组事件列表不能为空"),
            Self::DuplicateEventId { event_id } => {
                write!(f, "存在重复的事件编号：{event_id}")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "力度值非法：{velocity}（允许范围 1..=127）")
            }
            Self::InvalidDuration { duration_ticks } => {
                write!(f, "时值非法：{duration_ticks} tick（必须大于 0）")
            }
            Self::InvalidNotePitch { pitch } => {
                write!(f, "音高编号非法：{pitch}（允许范围 0..=127）")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "通道编号非法：{channel}（允许范围 0..=15）")
            }
            Self::TickOverflow => write!(f, "时间刻度计算发生数值溢出"),
            Self::PresetNotFound { code } => {
                write!(f, "未找到对应的摇摆律动预设：{code}")
            }
        }
    }
}

impl Error for SwingSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumRole {
    Kick,
    Snare,
    ClosedHiHat,
    OpenHiHat,
    Ride,
    Tom,
    Clap,
    Percussion,
    GhostNote,
}

impl DrumRole {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::ClosedHiHat => "闭镲",
            Self::OpenHiHat => "开镲",
            Self::Ride => "叮叮镲",
            Self::Tom => "通鼓",
            Self::Clap => "拍手",
            Self::Percussion => "打击乐",
            Self::GhostNote => "幽灵音",
        }
    }

    pub fn default_microtiming_bias_ticks(self) -> i64 {
        match self {
            Self::Kick => 0,
            Self::Snare => 8,
            Self::ClosedHiHat => 4,
            Self::OpenHiHat => 6,
            Self::Ride => 3,
            Self::Tom => 5,
            Self::Clap => -4,
            Self::Percussion => 2,
            Self::GhostNote => 12,
        }
    }

    pub fn all() -> [DrumRole; 9] {
        [
            Self::Kick,
            Self::Snare,
            Self::ClosedHiHat,
            Self::OpenHiHat,
            Self::Ride,
            Self::Tom,
            Self::Clap,
            Self::Percussion,
            Self::GhostNote,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwingGrid {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    QuarterTriplet,
    EighthTriplet,
    SixteenthTriplet,
    ThirtySecondTriplet,
    SixtyFourthTriplet,
}

impl SwingGrid {
    pub fn step_ticks(self) -> u64 {
        match self {
            Self::Quarter => 960,
            Self::Eighth => 480,
            Self::Sixteenth => 240,
            Self::ThirtySecond => 120,
            Self::SixtyFourth => 60,
            Self::QuarterTriplet => 640,
            Self::EighthTriplet => 320,
            Self::SixteenthTriplet => 160,
            Self::ThirtySecondTriplet => 80,
            Self::SixtyFourthTriplet => 40,
        }
    }

    pub fn pair_ticks(self) -> u64 {
        self.step_ticks() * 2
    }

    pub fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::QuarterTriplet
                | Self::EighthTriplet
                | Self::SixteenthTriplet
                | Self::ThirtySecondTriplet
                | Self::SixtyFourthTriplet
        )
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::ThirtySecond => "三十二分音符",
            Self::SixtyFourth => "六十四分音符",
            Self::QuarterTriplet => "四分三连音",
            Self::EighthTriplet => "八分三连音",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecondTriplet => "三十二分三连音",
            Self::SixtyFourthTriplet => "六十四分三连音",
        }
    }

    pub fn all() -> [SwingGrid; 10] {
        [
            Self::Quarter,
            Self::Eighth,
            Self::Sixteenth,
            Self::ThirtySecond,
            Self::SixtyFourth,
            Self::QuarterTriplet,
            Self::EighthTriplet,
            Self::SixteenthTriplet,
            Self::ThirtySecondTriplet,
            Self::SixtyFourthTriplet,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SwingCurve {
    Linear,
    Quadratic,
    SCurve,
    StepHold,
}

impl SwingCurve {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::Quadratic => "二次平滑",
            Self::SCurve => "S 型缓动",
            Self::StepHold => "阶跃保持",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SwingPresetId {
    Straight,
    Swing16th54,
    Swing16th58,
    Swing16th62,
    Triplet67,
    Mpc55,
    Mpc57,
    Mpc60,
    LaidBackPocket,
    DrunkJazz,
}

impl SwingPresetId {
    pub fn code(self) -> &'static str {
        match self {
            Self::Straight => "straight",
            Self::Swing16th54 => "swing_16th_54",
            Self::Swing16th58 => "swing_16th_58",
            Self::Swing16th62 => "swing_16th_62",
            Self::Triplet67 => "triplet_67",
            Self::Mpc55 => "mpc_55",
            Self::Mpc57 => "mpc_57",
            Self::Mpc60 => "mpc_60",
            Self::LaidBackPocket => "laid_back_pocket",
            Self::DrunkJazz => "drunk_jazz",
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Straight => "直拍标准",
            Self::Swing16th54 => "十六分轻摇摆 54%",
            Self::Swing16th58 => "十六分中摇摆 58%",
            Self::Swing16th62 => "十六分深摇摆 62%",
            Self::Triplet67 => "三连音摇摆 67%",
            Self::Mpc55 => "MPC 55% 律动",
            Self::Mpc57 => "MPC 57% 律动",
            Self::Mpc60 => "MPC 60% 律动",
            Self::LaidBackPocket => "松弛后拍律动",
            Self::DrunkJazz => "微醺爵士摇摆",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        for preset in Self::all() {
            if preset.code() == code {
                return Some(preset);
            }
        }
        None
    }

    pub fn all() -> [SwingPresetId; 10] {
        [
            Self::Straight,
            Self::Swing16th54,
            Self::Swing16th58,
            Self::Swing16th62,
            Self::Triplet67,
            Self::Mpc55,
            Self::Mpc57,
            Self::Mpc60,
            Self::LaidBackPocket,
            Self::DrunkJazz,
        ]
    }

    pub fn profile(self) -> SwingGrooveProfile {
        let mut voice_offsets = BTreeMap::new();
        for role in DrumRole::all() {
            let bias = match self {
                Self::Straight => 0,
                Self::LaidBackPocket => match role {
                    DrumRole::Kick => 0,
                    DrumRole::Snare => 18,
                    DrumRole::ClosedHiHat => 8,
                    DrumRole::OpenHiHat => 10,
                    DrumRole::GhostNote => 20,
                    _ => role.default_microtiming_bias_ticks(),
                },
                Self::DrunkJazz => match role {
                    DrumRole::Kick => -4,
                    DrumRole::Snare => 14,
                    DrumRole::Ride => 12,
                    DrumRole::ClosedHiHat => 10,
                    DrumRole::GhostNote => 22,
                    _ => role.default_microtiming_bias_ticks(),
                },
                _ => role.default_microtiming_bias_ticks(),
            };
            voice_offsets.insert(
                role,
                DrumVoiceOffset {
                    tick_offset: bias,
                    velocity_permille: neutral_scale_permille(),
                    duration_permille: neutral_scale_permille(),
                },
            );
        }

        let (grid, ratio, curve, cycle_steps, step_ticks, step_vel, step_dur) = match self {
            Self::Straight => (
                SwingGrid::Sixteenth,
                500,
                SwingCurve::Linear,
                4,
                vec![0, 0, 0, 0],
                vec![1000, 1000, 1000, 1000],
                vec![1000, 1000, 1000, 1000],
            ),
            Self::Swing16th54 => (
                SwingGrid::Sixteenth,
                540,
                SwingCurve::Linear,
                4,
                vec![0, 0, 0, 0],
                vec![1040, 940, 1010, 950],
                vec![1000, 960, 1000, 960],
            ),
            Self::Swing16th58 => (
                SwingGrid::Sixteenth,
                580,
                SwingCurve::SCurve,
                4,
                vec![0, 0, 0, 0],
                vec![1060, 920, 1020, 930],
                vec![1020, 940, 1010, 950],
            ),
            Self::Swing16th62 => (
                SwingGrid::Sixteenth,
                620,
                SwingCurve::SCurve,
                4,
                vec![0, 0, 0, 0],
                vec![1080, 890, 1030, 900],
                vec![1040, 920, 1020, 920],
            ),
            Self::Triplet67 => (
                SwingGrid::Eighth,
                667,
                SwingCurve::Linear,
                4,
                vec![0, 0, 0, 0],
                vec![1070, 900, 1040, 910],
                vec![1050, 900, 1040, 900],
            ),
            Self::Mpc55 => (
                SwingGrid::Sixteenth,
                550,
                SwingCurve::Quadratic,
                4,
                vec![0, 2, 0, 3],
                vec![1050, 930, 1020, 940],
                vec![1000, 970, 1000, 970],
            ),
            Self::Mpc57 => (
                SwingGrid::Sixteenth,
                570,
                SwingCurve::Quadratic,
                4,
                vec![0, 4, 0, 5],
                vec![1065, 915, 1030, 925],
                vec![1010, 950, 1010, 950],
            ),
            Self::Mpc60 => (
                SwingGrid::Sixteenth,
                600,
                SwingCurve::Quadratic,
                4,
                vec![0, 6, 0, 7],
                vec![1080, 900, 1040, 910],
                vec![1020, 930, 1020, 930],
            ),
            Self::LaidBackPocket => (
                SwingGrid::Sixteenth,
                560,
                SwingCurve::SCurve,
                8,
                vec![0, 6, 12, 8, 2, 10, 16, 12],
                vec![1080, 880, 1060, 900, 1040, 870, 1070, 890],
                vec![1040, 940, 1050, 930, 1030, 940, 1040, 930],
            ),
            Self::DrunkJazz => (
                SwingGrid::Eighth,
                645,
                SwingCurve::SCurve,
                8,
                vec![0, 14, 6, 18, -4, 16, 8, 20],
                vec![1060, 850, 980, 880, 1020, 840, 990, 870],
                vec![1080, 880, 1020, 900, 1060, 860, 1030, 890],
            ),
        };

        SwingGrooveProfile {
            code: self.code().to_owned(),
            name_zh: self.display_name_zh().to_owned(),
            grid,
            swing_ratio_permille: ratio,
            curve,
            cycle_steps,
            step_tick_offsets: step_ticks,
            step_velocity_permille: step_vel,
            step_duration_permille: step_dur,
            voice_offsets,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrumVoiceOffset {
    pub tick_offset: i64,
    pub velocity_permille: u16,
    pub duration_permille: u16,
}

impl DrumVoiceOffset {
    pub fn neutral() -> Self {
        Self {
            tick_offset: 0,
            velocity_permille: neutral_scale_permille(),
            duration_permille: neutral_scale_permille(),
        }
    }

    pub fn validate(self) -> Result<(), SwingSpecError> {
        let limit = max_timing_offset_ticks();
        if self.tick_offset.unsigned_abs() > limit.unsigned_abs() {
            return Err(SwingSpecError::OffsetOutOfRange {
                offset_ticks: self.tick_offset,
                limit_ticks: limit,
            });
        }
        if self.velocity_permille > max_velocity_scale_permille() {
            return Err(SwingSpecError::ScaleOutOfRange {
                field: "velocity_permille",
                value: self.velocity_permille,
                min: 0,
                max: max_velocity_scale_permille(),
            });
        }
        if self.duration_permille < min_duration_scale_permille()
            || self.duration_permille > max_duration_scale_permille()
        {
            return Err(SwingSpecError::ScaleOutOfRange {
                field: "duration_permille",
                value: self.duration_permille,
                min: min_duration_scale_permille(),
                max: max_duration_scale_permille(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SwingGrooveProfile {
    pub code: String,
    pub name_zh: String,
    pub grid: SwingGrid,
    pub swing_ratio_permille: u16,
    pub curve: SwingCurve,
    pub cycle_steps: u8,
    pub step_tick_offsets: Vec<i64>,
    pub step_velocity_permille: Vec<u16>,
    pub step_duration_permille: Vec<u16>,
    pub voice_offsets: BTreeMap<DrumRole, DrumVoiceOffset>,
}

impl SwingGrooveProfile {
    pub fn validate(&self) -> Result<(), SwingSpecError> {
        let min_sw = min_swing_permille();
        let max_sw = max_swing_permille();
        if self.swing_ratio_permille < min_sw || self.swing_ratio_permille > max_sw {
            return Err(SwingSpecError::InvalidSwingRatioPermille {
                actual: self.swing_ratio_permille,
                min: min_sw,
                max: max_sw,
            });
        }
        if self.cycle_steps == 0 || self.cycle_steps > max_cycle_steps() {
            return Err(SwingSpecError::InvalidStepCount {
                actual: self.cycle_steps,
            });
        }
        let expected_len = usize::from(self.cycle_steps);
        if self.step_tick_offsets.len() != expected_len {
            return Err(SwingSpecError::StepVectorLengthMismatch {
                expected: expected_len,
                actual: self.step_tick_offsets.len(),
            });
        }
        if self.step_velocity_permille.len() != expected_len {
            return Err(SwingSpecError::StepVectorLengthMismatch {
                expected: expected_len,
                actual: self.step_velocity_permille.len(),
            });
        }
        if self.step_duration_permille.len() != expected_len {
            return Err(SwingSpecError::StepVectorLengthMismatch {
                expected: expected_len,
                actual: self.step_duration_permille.len(),
            });
        }
        let limit = max_timing_offset_ticks();
        for &offset in &self.step_tick_offsets {
            if offset.unsigned_abs() > limit.unsigned_abs() {
                return Err(SwingSpecError::OffsetOutOfRange {
                    offset_ticks: offset,
                    limit_ticks: limit,
                });
            }
        }
        for &vel_scale in &self.step_velocity_permille {
            if vel_scale > max_velocity_scale_permille() {
                return Err(SwingSpecError::ScaleOutOfRange {
                    field: "step_velocity_permille",
                    value: vel_scale,
                    min: 0,
                    max: max_velocity_scale_permille(),
                });
            }
        }
        for &dur_scale in &self.step_duration_permille {
            if dur_scale < min_duration_scale_permille()
                || dur_scale > max_duration_scale_permille()
            {
                return Err(SwingSpecError::ScaleOutOfRange {
                    field: "step_duration_permille",
                    value: dur_scale,
                    min: min_duration_scale_permille(),
                    max: max_duration_scale_permille(),
                });
            }
        }
        for offset in self.voice_offsets.values() {
            offset.validate()?;
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HumanizeParams {
    pub timing_weight_permille: u16,
    pub velocity_weight_permille: u16,
    pub duration_weight_permille: u16,
    pub jitter_ticks: u32,
    pub jitter_velocity: u8,
    pub seed: u64,
}

impl HumanizeParams {
    pub fn neutral(seed: u64) -> Self {
        Self {
            timing_weight_permille: 1000,
            velocity_weight_permille: 1000,
            duration_weight_permille: 1000,
            jitter_ticks: 0,
            jitter_velocity: 0,
            seed,
        }
    }

    pub fn validate(&self) -> Result<(), SwingSpecError> {
        if self.timing_weight_permille > 1000 {
            return Err(SwingSpecError::WeightOutOfRange {
                field: "timing_weight_permille",
                value: self.timing_weight_permille,
                max: 1000,
            });
        }
        if self.velocity_weight_permille > 1000 {
            return Err(SwingSpecError::WeightOutOfRange {
                field: "velocity_weight_permille",
                value: self.velocity_weight_permille,
                max: 1000,
            });
        }
        if self.duration_weight_permille > 1000 {
            return Err(SwingSpecError::WeightOutOfRange {
                field: "duration_weight_permille",
                value: self.duration_weight_permille,
                max: 1000,
            });
        }
        if self.jitter_ticks > max_humanize_ticks() {
            return Err(SwingSpecError::HumanizeRangeExceeded {
                field: "jitter_ticks",
                actual: self.jitter_ticks,
                max: max_humanize_ticks(),
            });
        }
        if self.jitter_velocity > max_humanize_velocity() {
            return Err(SwingSpecError::HumanizeRangeExceeded {
                field: "jitter_velocity",
                actual: u32::from(self.jitter_velocity),
                max: u32::from(max_humanize_velocity()),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DrumEvent {
    pub event_id: u64,
    pub role: DrumRole,
    pub pitch: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub channel: u8,
}

impl DrumEvent {
    pub fn validate(&self) -> Result<(), SwingSpecError> {
        if self.pitch > 127 {
            return Err(SwingSpecError::InvalidNotePitch { pitch: self.pitch });
        }
        if self.velocity == 0 || self.velocity > 127 {
            return Err(SwingSpecError::InvalidVelocity {
                velocity: self.velocity,
            });
        }
        if self.duration_ticks == 0 {
            return Err(SwingSpecError::InvalidDuration {
                duration_ticks: self.duration_ticks,
            });
        }
        if self.channel > 15 {
            return Err(SwingSpecError::InvalidChannel {
                channel: self.channel,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransformedDrumEvent {
    pub event_id: u64,
    pub role: DrumRole,
    pub pitch: u8,
    pub original_start_tick: u64,
    pub start_tick: u64,
    pub delta_ticks: i64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub channel: u8,
    pub swing_shift_ticks: i64,
    pub voice_shift_ticks: i64,
    pub jitter_shift_ticks: i64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrooveAuditReport {
    pub event_count: usize,
    pub min_delta_ticks: i64,
    pub max_delta_ticks: i64,
    pub mean_abs_delta_ticks: f64,
    pub max_velocity_delta: i16,
    pub clamped_start_count: usize,
    pub clamped_velocity_count: usize,
    pub preserves_order_per_voice: bool,
    pub ppq: u64,
}

pub fn lookup_preset_profile(code: &str) -> Result<SwingGrooveProfile, SwingSpecError> {
    SwingPresetId::from_code(code)
        .map(SwingPresetId::profile)
        .ok_or_else(|| SwingSpecError::PresetNotFound {
            code: code.to_owned(),
        })
}

pub fn normalize_legacy_tick(raw_tick: i64, source_ppq: u32) -> Result<i64, SwingSpecError> {
    if source_ppq == 0 || source_ppq > 9600 {
        return Err(SwingSpecError::InvalidPpq { actual: source_ppq });
    }
    let ppq_target = i128::from(canonical_ppq());
    let numerator = i128::from(raw_tick) * ppq_target;
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| SwingSpecError::TickOverflow)
}

pub fn ticks_to_microseconds(ticks: u64, bpm_milli: u32, ppq: u64) -> Result<u64, SwingSpecError> {
    if ppq == 0 || ppq > 9600 {
        let actual = u32::try_from(ppq).unwrap_or(u32::MAX);
        return Err(SwingSpecError::InvalidPpq { actual });
    }
    if bpm_milli < min_bpm_milli() || bpm_milli > max_bpm_milli() {
        return Err(SwingSpecError::InvalidBpmMilli { actual: bpm_milli });
    }
    let numerator = u128::from(ticks) * 60_000_000_000_u128;
    let denom = u128::from(bpm_milli) * u128::from(ppq);
    let rounded = (numerator + denom / 2) / denom;
    u64::try_from(rounded).map_err(|_| SwingSpecError::TickOverflow)
}

pub fn ticks_to_samples(
    ticks: u64,
    bpm_milli: u32,
    sample_rate_hz: u32,
    ppq: u64,
) -> Result<u64, SwingSpecError> {
    if sample_rate_hz < 8_000 || sample_rate_hz > 384_000 {
        return Err(SwingSpecError::InvalidSampleRate {
            actual: sample_rate_hz,
        });
    }
    if ppq == 0 || ppq > 9600 {
        let actual = u32::try_from(ppq).unwrap_or(u32::MAX);
        return Err(SwingSpecError::InvalidPpq { actual });
    }
    if bpm_milli < min_bpm_milli() || bpm_milli > max_bpm_milli() {
        return Err(SwingSpecError::InvalidBpmMilli { actual: bpm_milli });
    }
    let numerator = u128::from(ticks) * 60_000_u128 * u128::from(sample_rate_hz);
    let denom = u128::from(bpm_milli) * u128::from(ppq);
    let rounded = (numerator + denom / 2) / denom;
    u64::try_from(rounded).map_err(|_| SwingSpecError::TickOverflow)
}

pub fn splitmix64(input: u64) -> u64 {
    let mut z = input.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

pub fn deterministic_signed_offset(
    seed: u64,
    event_id: u64,
    step_index: u32,
    channel_tag: u64,
    amplitude: u32,
) -> i64 {
    if amplitude == 0 {
        return 0;
    }
    let mixed_a = splitmix64(seed ^ event_id.rotate_left(17));
    let mixed_b = splitmix64(mixed_a ^ u64::from(step_index).wrapping_mul(0x517c_c1b7_2722_0a95));
    let hash = splitmix64(mixed_b ^ channel_tag.rotate_left(31));
    let span = u64::from(amplitude) * 2 + 1;
    let bucket = hash % span;
    i64::try_from(bucket).unwrap_or(0) - i64::from(amplitude)
}

fn curve_shape_permille(phase_permille: u16, curve: SwingCurve) -> u16 {
    let p = u32::from(phase_permille.min(1000));
    let shaped = match curve {
        SwingCurve::Linear => p,
        SwingCurve::Quadratic => (p * p + 500) / 1000,
        SwingCurve::SCurve => (p * p * (3000 - 2 * p) + 500_000) / 1_000_000,
        SwingCurve::StepHold => {
            if p >= 500 {
                1000
            } else {
                0
            }
        }
    };
    u16::try_from(shaped.min(1000)).unwrap_or(1000)
}

pub fn compute_swing_shift(
    tick: u64,
    grid: SwingGrid,
    swing_ratio_permille: u16,
    curve: SwingCurve,
) -> Result<i64, SwingSpecError> {
    let min_sw = min_swing_permille();
    let max_sw = max_swing_permille();
    if swing_ratio_permille < min_sw || swing_ratio_permille > max_sw {
        return Err(SwingSpecError::InvalidSwingRatioPermille {
            actual: swing_ratio_permille,
            min: min_sw,
            max: max_sw,
        });
    }
    let step = grid.step_ticks();
    let pair = grid.pair_ticks();
    let raw_max_num = i128::from(pair) * (i128::from(swing_ratio_permille) - 500);
    let max_shift = if raw_max_num >= 0 {
        (raw_max_num + 500) / 1000
    } else {
        (raw_max_num - 500) / 1000
    };
    if max_shift == 0 {
        return Ok(0);
    }
    let pos_in_pair = tick % pair;
    let dist_from_offbeat = if pos_in_pair >= step {
        pos_in_pair - step
    } else {
        step - pos_in_pair
    };
    let raw_phase = 1000_u64.saturating_sub(dist_from_offbeat * 1000 / step);
    let phase_permille = u16::try_from(raw_phase.min(1000)).unwrap_or(1000);
    let shaped = i128::from(curve_shape_permille(phase_permille, curve));
    let shift = if max_shift >= 0 {
        (max_shift * shaped + 500) / 1000
    } else {
        (max_shift * shaped - 500) / 1000
    };
    i64::try_from(shift).map_err(|_| SwingSpecError::TickOverflow)
}

fn scale_weighted_permille(raw_permille: u16, weight_permille: u16) -> u128 {
    let neutral = 1000_i128;
    let delta = i128::from(raw_permille) - neutral;
    let weighted = neutral + (delta * i128::from(weight_permille)) / 1000;
    if weighted <= 0 {
        0
    } else {
        u128::try_from(weighted).unwrap_or(0)
    }
}

pub fn apply_groove_non_destructive(
    events: &[DrumEvent],
    profile: &SwingGrooveProfile,
    params: &HumanizeParams,
) -> Result<(Vec<TransformedDrumEvent>, GrooveAuditReport), SwingSpecError> {
    if events.is_empty() {
        return Err(SwingSpecError::EmptyEventList);
    }
    profile.validate()?;
    params.validate()?;

    let mut seen_ids = BTreeSet::new();
    let step_ticks = profile.grid.step_ticks();
    let cycle_len = u64::from(profile.cycle_steps);
    let mut output = Vec::with_capacity(events.len());
    let mut clamped_start_count = 0usize;
    let mut clamped_velocity_count = 0usize;
    let mut min_delta = i64::MAX;
    let mut max_delta = i64::MIN;
    let mut sum_abs_delta = 0_u128;
    let mut max_vel_delta = 0_i16;

    for event in events {
        event.validate()?;
        if !seen_ids.insert(event.event_id) {
            return Err(SwingSpecError::DuplicateEventId {
                event_id: event.event_id,
            });
        }

        let step_index_u64 = (event.start_tick / step_ticks) % cycle_len;
        let step_idx = usize::try_from(step_index_u64).unwrap_or(0);
        let step_index_u32 = u32::try_from(step_index_u64).unwrap_or(0);
        let voice = profile
            .voice_offsets
            .get(&event.role)
            .copied()
            .unwrap_or_else(DrumVoiceOffset::neutral);

        let raw_swing_shift = compute_swing_shift(
            event.start_tick,
            profile.grid,
            profile.swing_ratio_permille,
            profile.curve,
        )?;
        let step_tick_shift = profile.step_tick_offsets[step_idx];
        let weight_t = i128::from(params.timing_weight_permille);
        let swing_shift =
            i64::try_from((i128::from(raw_swing_shift + step_tick_shift) * weight_t) / 1000)
                .map_err(|_| SwingSpecError::TickOverflow)?;
        let voice_shift = i64::try_from((i128::from(voice.tick_offset) * weight_t) / 1000)
            .map_err(|_| SwingSpecError::TickOverflow)?;
        let jitter_shift = deterministic_signed_offset(
            params.seed,
            event.event_id,
            step_index_u32,
            u64::from(event.channel) ^ 0x1111_2222,
            params.jitter_ticks,
        );

        let combined_shift =
            i128::from(swing_shift) + i128::from(voice_shift) + i128::from(jitter_shift);
        let raw_start = i128::from(event.start_tick) + combined_shift;
        let final_start = if raw_start < 0 {
            clamped_start_count += 1;
            0_u64
        } else {
            u64::try_from(raw_start).map_err(|_| SwingSpecError::TickOverflow)?
        };
        let actual_delta = i64::try_from(i128::from(final_start) - i128::from(event.start_tick))
            .map_err(|_| SwingSpecError::TickOverflow)?;

        let vel_scale_step = scale_weighted_permille(
            profile.step_velocity_permille[step_idx],
            params.velocity_weight_permille,
        );
        let vel_scale_voice =
            scale_weighted_permille(voice.velocity_permille, params.velocity_weight_permille);
        let vel_jitter = deterministic_signed_offset(
            params.seed,
            event.event_id,
            step_index_u32,
            u64::from(event.channel) ^ 0x3333_4444,
            u32::from(params.jitter_velocity),
        );
        let scaled_vel =
            (u128::from(event.velocity) * vel_scale_step * vel_scale_voice + 500_000) / 1_000_000;
        let raw_vel = i128::try_from(scaled_vel).unwrap_or(127) + i128::from(vel_jitter);
        let final_vel = if raw_vel < 1 {
            clamped_velocity_count += 1;
            1_u8
        } else if raw_vel > 127 {
            clamped_velocity_count += 1;
            127_u8
        } else {
            u8::try_from(raw_vel).unwrap_or(127)
        };

        let dur_scale_step = scale_weighted_permille(
            profile.step_duration_permille[step_idx],
            params.duration_weight_permille,
        );
        let dur_scale_voice =
            scale_weighted_permille(voice.duration_permille, params.duration_weight_permille);
        let scaled_dur = (u128::from(event.duration_ticks) * dur_scale_step * dur_scale_voice
            + 500_000)
            / 1_000_000;
        let final_dur =
            u64::try_from(scaled_dur.max(1)).map_err(|_| SwingSpecError::TickOverflow)?;

        if actual_delta < min_delta {
            min_delta = actual_delta;
        }
        if actual_delta > max_delta {
            max_delta = actual_delta;
        }
        sum_abs_delta += u128::from(actual_delta.unsigned_abs());
        let vel_delta = i16::from(final_vel) - i16::from(event.velocity);
        if vel_delta.abs() > max_vel_delta.abs() {
            max_vel_delta = vel_delta;
        }

        output.push(TransformedDrumEvent {
            event_id: event.event_id,
            role: event.role,
            pitch: event.pitch,
            original_start_tick: event.start_tick,
            start_tick: final_start,
            delta_ticks: actual_delta,
            duration_ticks: final_dur,
            velocity: final_vel,
            channel: event.channel,
            swing_shift_ticks: swing_shift,
            voice_shift_ticks: voice_shift,
            jitter_shift_ticks: jitter_shift,
        });
    }

    let preserves_order_per_voice = verify_order_per_voice(&output);
    let mean_abs_delta_ticks = (sum_abs_delta as f64) / (output.len() as f64);

    let report = GrooveAuditReport {
        event_count: output.len(),
        min_delta_ticks: min_delta,
        max_delta_ticks: max_delta,
        mean_abs_delta_ticks,
        max_velocity_delta: max_vel_delta,
        clamped_start_count,
        clamped_velocity_count,
        preserves_order_per_voice,
        ppq: canonical_ppq(),
    };

    Ok((output, report))
}

fn verify_order_per_voice(events: &[TransformedDrumEvent]) -> bool {
    let mut by_voice: BTreeMap<DrumRole, Vec<(u64, u64)>> = BTreeMap::new();
    for event in events {
        by_voice
            .entry(event.role)
            .or_default()
            .push((event.original_start_tick, event.start_tick));
    }
    for pairs in by_voice.values_mut() {
        pairs.sort_by_key(|pair| pair.0);
        for window in pairs.windows(2) {
            if window[0].0 < window[1].0 && window[0].1 > window[1].1 {
                return false;
            }
        }
    }
    true
}

#[cfg(test)]
mod tests;
