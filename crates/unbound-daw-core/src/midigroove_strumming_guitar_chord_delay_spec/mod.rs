use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SPEC_PPQ: u64 = 960;
const MIN_BPM_MILLI: u32 = 20_000;
const MAX_BPM_MILLI: u32 = 400_000;
const MAX_STRINGS: usize = 12;
const MAX_STRUM_SPREAD_TICKS: u64 = 960;
const MAX_STRUM_SPREAD_MS: f64 = 250.0;
const MIN_CURVE_TENSION: f64 = 0.2;
const MAX_CURVE_TENSION: f64 = 4.0;
const MIN_UPSTROKE_SPREAD_SCALE: f64 = 0.4;
const MAX_UPSTROKE_SPREAD_SCALE: f64 = 1.6;
const MIN_VELOCITY_SLOPE: f64 = -0.85;
const MAX_VELOCITY_SLOPE: f64 = 0.85;
const MIN_UPSTROKE_VELOCITY_SCALE: f64 = 0.5;
const MAX_UPSTROKE_VELOCITY_SCALE: f64 = 1.3;
const MAX_FIRST_STRING_ACCENT_ABS: i8 = 30;
const MAX_ACCENT_STEP_BOOST: u8 = 30;
const MIN_MUTE_DURATION_RATIO: f64 = 0.05;
const MAX_MUTE_DURATION_RATIO: f64 = 1.0;
const MIN_MUTE_MAX_TICKS: u64 = 15;
const MAX_MUTE_MAX_TICKS: u64 = 960;
const MIN_MUTE_VELOCITY_SCALE: f64 = 0.15;
const MAX_MUTE_VELOCITY_SCALE: f64 = 1.25;
const MAX_MUTE_RELEASE_OFFSET_ABS: i32 = 120;
const MIN_ALLOWED_NOTE_DURATION_TICKS: u64 = 10;
const MAX_ALLOWED_MIN_NOTE_DURATION_TICKS: u64 = 240;
const MAX_PROTECTION_GAP_TICKS: u64 = 240;
const MAX_HUMANIZE_TIMING_TICKS: u32 = 60;
const MAX_HUMANIZE_VELOCITY: u8 = 24;
const MAX_PATTERN_STEPS: usize = 32;
const MAX_CHORD_EVENTS: usize = 512;
const MAX_MIDI_VALUE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

pub fn spec_ppq() -> u64 {
    SPEC_PPQ
}

pub fn max_supported_strings() -> usize {
    MAX_STRINGS
}

pub fn max_strum_spread_ticks() -> u64 {
    MAX_STRUM_SPREAD_TICKS
}

pub fn max_strum_spread_ms() -> f64 {
    MAX_STRUM_SPREAD_MS
}

#[derive(Debug, Clone, PartialEq)]
pub enum StrumSpecError {
    InvalidBpm {
        bpm_milli: u32,
    },
    InvalidSpreadTicks {
        spread_ticks: u64,
        max_ticks: u64,
    },
    InvalidSpreadMs {
        spread_ms: f64,
        max_ms: f64,
    },
    InvalidCurveTension {
        tension: f64,
    },
    InvalidUpstrokeSpreadScale {
        scale: f64,
    },
    InvalidVelocitySlope {
        slope: f64,
    },
    InvalidFirstStringAccent {
        delta: i8,
    },
    InvalidAccentStepBoost {
        boost: u8,
    },
    InvalidUpstrokeVelocityScale {
        scale: f64,
    },
    InvalidVelocityBounds {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidMuteDurationRatio {
        ratio: f64,
    },
    InvalidMuteMaxTicks {
        max_ticks: u64,
    },
    InvalidMuteReleaseOffset {
        offset_ticks: i32,
    },
    InvalidMuteVelocityScale {
        scale: f64,
    },
    InvalidDampingCcNumber {
        cc_number: u8,
    },
    InvalidDampingCcValue {
        cc_value: u8,
    },
    InvalidMinDurationTicks {
        min_ticks: u64,
    },
    InvalidProtectionGap {
        gap_ticks: u64,
        max_gap_ticks: u64,
    },
    InvalidHumanizeTiming {
        jitter_ticks: u32,
        max_ticks: u32,
    },
    InvalidHumanizeVelocity {
        jitter_vel: u8,
        max_vel: u8,
    },
    InvalidMaxStrings {
        max_strings: usize,
    },
    InvalidSubdivisionTicks {
        subdivision_ticks: u64,
    },
    EmptyDirectionPattern,
    PatternTooLong {
        len: usize,
        max_len: usize,
    },
    EmptyChordNotes {
        chord_index: usize,
    },
    TooManyStringsInChord {
        chord_index: usize,
        count: usize,
        max_strings: usize,
    },
    InvalidMidiPitch {
        chord_index: usize,
        pitch: u8,
    },
    InvalidMidiVelocity {
        chord_index: usize,
        velocity: u8,
    },
    InvalidMidiChannel {
        chord_index: usize,
        channel: u8,
    },
    InvalidStringIndex {
        chord_index: usize,
        string_index: u8,
        max_strings: usize,
    },
    ZeroDurationNote {
        chord_index: usize,
        note_id: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    TooManyChordEvents {
        count: usize,
        max_count: usize,
    },
    UnsortedChordSequence {
        chord_index: usize,
        prev_tick: u64,
        next_tick: u64,
    },
    EmptyPresetKey,
    DuplicatePresetKey {
        key: String,
    },
    PresetNotFound {
        key: String,
    },
    TickOverflow,
}

impl fmt::Display for StrumSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBpm { bpm_milli } => write!(
                f,
                "曲速毫拍值 {} 超出允许范围（{} 至 {}）",
                bpm_milli, MIN_BPM_MILLI, MAX_BPM_MILLI
            ),
            Self::InvalidSpreadTicks {
                spread_ticks,
                max_ticks,
            } => write!(f, "扫弦总跨度 {} 刻超出上限 {} 刻", spread_ticks, max_ticks),
            Self::InvalidSpreadMs { spread_ms, max_ms } => write!(
                f,
                "扫弦总跨度 {:.2} 毫秒无效或超出上限 {:.2} 毫秒",
                spread_ms, max_ms
            ),
            Self::InvalidCurveTension { tension } => write!(
                f,
                "弦间微延迟曲线张力系数 {:.3} 超出允许范围（{:.2} 至 {:.2}）",
                tension, MIN_CURVE_TENSION, MAX_CURVE_TENSION
            ),
            Self::InvalidUpstrokeSpreadScale { scale } => write!(
                f,
                "上扫跨度缩放比例 {:.3} 超出允许范围（{:.2} 至 {:.2}）",
                scale, MIN_UPSTROKE_SPREAD_SCALE, MAX_UPSTROKE_SPREAD_SCALE
            ),
            Self::InvalidVelocitySlope { slope } => write!(
                f,
                "力度衰减斜率 {:.3} 超出允许范围（{:.2} 至 {:.2}）",
                slope, MIN_VELOCITY_SLOPE, MAX_VELOCITY_SLOPE
            ),
            Self::InvalidFirstStringAccent { delta } => write!(
                f,
                "首弦重音偏移量 {} 超出允许范围（-{} 至 {}）",
                delta, MAX_FIRST_STRING_ACCENT_ABS, MAX_FIRST_STRING_ACCENT_ABS
            ),
            Self::InvalidAccentStepBoost { boost } => write!(
                f,
                "重音步进力度增益 {} 超出上限 {}",
                boost, MAX_ACCENT_STEP_BOOST
            ),
            Self::InvalidUpstrokeVelocityScale { scale } => write!(
                f,
                "上扫力度缩放比例 {:.3} 超出允许范围（{:.2} 至 {:.2}）",
                scale, MIN_UPSTROKE_VELOCITY_SCALE, MAX_UPSTROKE_VELOCITY_SCALE
            ),
            Self::InvalidVelocityBounds {
                min_velocity,
                max_velocity,
            } => write!(
                f,
                "力度边界无效：最小力度 {} 与最大力度 {} 必须满足 1 <= 最小值 <= 最大值 <= 127",
                min_velocity, max_velocity
            ),
            Self::InvalidMuteDurationRatio { ratio } => write!(
                f,
                "制音时值保留比例 {:.3} 超出允许范围（{:.2} 至 {:.2}）",
                ratio, MIN_MUTE_DURATION_RATIO, MAX_MUTE_DURATION_RATIO
            ),
            Self::InvalidMuteMaxTicks { max_ticks } => write!(
                f,
                "制音最大时值上限 {} 刻超出允许范围（{} 至 {} 刻）",
                max_ticks, MIN_MUTE_MAX_TICKS, MAX_MUTE_MAX_TICKS
            ),
            Self::InvalidMuteReleaseOffset { offset_ticks } => write!(
                f,
                "制音释放偏移 {} 刻超出允许范围（-{} 至 {} 刻）",
                offset_ticks, MAX_MUTE_RELEASE_OFFSET_ABS, MAX_MUTE_RELEASE_OFFSET_ABS
            ),
            Self::InvalidMuteVelocityScale { scale } => write!(
                f,
                "制音力度缩放系数 {:.3} 超出允许范围（{:.2} 至 {:.2}）",
                scale, MIN_MUTE_VELOCITY_SCALE, MAX_MUTE_VELOCITY_SCALE
            ),
            Self::InvalidDampingCcNumber { cc_number } => {
                write!(
                    f,
                    "制音阻尼控制器编号 {} 超出有效范围（0 至 127）",
                    cc_number
                )
            }
            Self::InvalidDampingCcValue { cc_value } => {
                write!(
                    f,
                    "制音阻尼控制器数值 {} 超出有效范围（0 至 127）",
                    cc_value
                )
            }
            Self::InvalidMinDurationTicks { min_ticks } => write!(
                f,
                "最小保护时值 {} 刻超出允许范围（{} 至 {} 刻）",
                min_ticks, MIN_ALLOWED_NOTE_DURATION_TICKS, MAX_ALLOWED_MIN_NOTE_DURATION_TICKS
            ),
            Self::InvalidProtectionGap {
                gap_ticks,
                max_gap_ticks,
            } => write!(
                f,
                "防截断保护间隔 {} 刻超出上限 {} 刻",
                gap_ticks, max_gap_ticks
            ),
            Self::InvalidHumanizeTiming {
                jitter_ticks,
                max_ticks,
            } => write!(
                f,
                "时序人性化抖动 {} 刻超出上限 {} 刻",
                jitter_ticks, max_ticks
            ),
            Self::InvalidHumanizeVelocity {
                jitter_vel,
                max_vel,
            } => write!(f, "力度人性化抖动 {} 超出上限 {}", jitter_vel, max_vel),
            Self::InvalidMaxStrings { max_strings } => write!(
                f,
                "最大弦数配置 {} 无效，必须在 1 至 {} 之间",
                max_strings, MAX_STRINGS
            ),
            Self::InvalidSubdivisionTicks { subdivision_ticks } => write!(
                f,
                "网格同步细分时值 {} 刻无效，必须大于 0",
                subdivision_ticks
            ),
            Self::EmptyDirectionPattern => write!(f, "自定义扫弦方向样式不能为空"),
            Self::PatternTooLong { len, max_len } => {
                write!(f, "自定义扫弦方向样式长度 {} 超出上限 {}", len, max_len)
            }
            Self::EmptyChordNotes { chord_index } => {
                write!(f, "第 {} 个和弦不包含任何音符", chord_index)
            }
            Self::TooManyStringsInChord {
                chord_index,
                count,
                max_strings,
            } => write!(
                f,
                "第 {} 个和弦包含 {} 个音符，超出最大弦数限制 {}",
                chord_index, count, max_strings
            ),
            Self::InvalidMidiPitch { chord_index, pitch } => write!(
                f,
                "第 {} 个和弦存在无效音高 {}，有效范围为 0 至 127",
                chord_index, pitch
            ),
            Self::InvalidMidiVelocity {
                chord_index,
                velocity,
            } => write!(
                f,
                "第 {} 个和弦存在无效力度 {}，有效范围为 1 至 127",
                chord_index, velocity
            ),
            Self::InvalidMidiChannel {
                chord_index,
                channel,
            } => write!(
                f,
                "第 {} 个和弦存在无效通道 {}，有效范围为 0 至 15",
                chord_index, channel
            ),
            Self::InvalidStringIndex {
                chord_index,
                string_index,
                max_strings,
            } => write!(
                f,
                "第 {} 个和弦指定了无效弦号 {}，有效范围为 1 至 {}",
                chord_index, string_index, max_strings
            ),
            Self::ZeroDurationNote {
                chord_index,
                note_id,
            } => write!(
                f,
                "第 {} 个和弦中编号为 {} 的音符时值为零",
                chord_index, note_id
            ),
            Self::DuplicateNoteId { note_id } => {
                write!(f, "扫弦序列中出现重复音符编号 {}", note_id)
            }
            Self::TooManyChordEvents { count, max_count } => {
                write!(f, "和弦事件数量 {} 超出单批处理上限 {}", count, max_count)
            }
            Self::UnsortedChordSequence {
                chord_index,
                prev_tick,
                next_tick,
            } => write!(
                f,
                "第 {} 个和弦起始刻 {} 早于前一和弦起始刻 {}，序列必须按时间升序排列",
                chord_index, next_tick, prev_tick
            ),
            Self::EmptyPresetKey => write!(f, "预设名称键不能为空或纯空白"),
            Self::DuplicatePresetKey { key } => write!(f, "扫弦预设名称「{}」已存在", key),
            Self::PresetNotFound { key } => write!(f, "未找到名为「{}」的扫弦预设", key),
            Self::TickOverflow => write!(f, "时间刻计算发生整数溢出"),
        }
    }
}

impl Error for StrumSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StrumWarningKind {
    DelayExceededOriginalDuration,
    ClampedToMinDuration,
    OverlapGuardTrimmed,
    SpreadClampedByBpmConversion,
    SamePitchDuplicateInChord,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumWarning {
    pub kind: StrumWarningKind,
    pub chord_id: u64,
    pub note_id: Option<u64>,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StrumDirection {
    Downstroke,
    Upstroke,
}

impl StrumDirection {
    pub fn opposite(self) -> Self {
        match self {
            Self::Downstroke => Self::Upstroke,
            Self::Upstroke => Self::Downstroke,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Downstroke => "下扫",
            Self::Upstroke => "上扫",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DirectionPatternStep {
    Down,
    Up,
    DownAccent,
    UpAccent,
    MuteChuckDown,
    MuteChuckUp,
    Rest,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DirectionAlternationMode {
    AlwaysDown,
    AlwaysUp,
    AlternateStartDown,
    AlternateStartUp,
    GridBeatSynced {
        subdivision_ticks: u64,
        down_on_even_slot: bool,
    },
    CustomPattern,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DelayCurveKind {
    Linear,
    Accelerating,
    Decelerating,
    SCurve,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SpreadUnit {
    Ticks(u64),
    Milliseconds(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub struct DelayCurveConfig {
    pub spread: SpreadUnit,
    pub curve: DelayCurveKind,
    pub tension: f64,
    pub upstroke_spread_scale: f64,
    pub proportional_to_string_gap: bool,
}

impl Default for DelayCurveConfig {
    fn default() -> Self {
        Self {
            spread: SpreadUnit::Ticks(48),
            curve: DelayCurveKind::Linear,
            tension: 1.0,
            upstroke_spread_scale: 0.85,
            proportional_to_string_gap: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VelocitySlopeMode {
    LinearDecay,
    ExponentialDecay,
    ConvexBell,
    Flat,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocitySlopeConfig {
    pub mode: VelocitySlopeMode,
    pub slope_ratio: f64,
    pub first_string_accent_delta: i8,
    pub upstroke_velocity_scale: f64,
    pub accent_step_boost: u8,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

impl Default for VelocitySlopeConfig {
    fn default() -> Self {
        Self {
            mode: VelocitySlopeMode::LinearDecay,
            slope_ratio: 0.18,
            first_string_accent_delta: 6,
            upstroke_velocity_scale: 0.90,
            accent_step_boost: 12,
            min_velocity: 20,
            max_velocity: 124,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MuteArticulationKind {
    None,
    PalmMute,
    ChuckMute,
    DeadNote,
    HandLiftMute,
}

impl MuteArticulationKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "自然开放",
            Self::PalmMute => "手掌闷音",
            Self::ChuckMute => "拍弦切音",
            Self::DeadNote => "虚按死音",
            Self::HandLiftMute => "抬指干脆止音",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MuteReleaseSpec {
    pub kind: MuteArticulationKind,
    pub duration_ratio: f64,
    pub max_duration_ticks: u64,
    pub release_offset_ticks: i32,
    pub velocity_scale: f64,
    pub damping_cc_number: Option<u8>,
    pub damping_cc_value: u8,
    pub unified_release_across_strings: bool,
}

impl Default for MuteReleaseSpec {
    fn default() -> Self {
        Self {
            kind: MuteArticulationKind::None,
            duration_ratio: 1.0,
            max_duration_ticks: 480,
            release_offset_ticks: 0,
            velocity_scale: 1.0,
            damping_cc_number: None,
            damping_cc_value: 0,
            unified_release_across_strings: false,
        }
    }
}

impl MuteReleaseSpec {
    pub fn palm_mute_default() -> Self {
        Self {
            kind: MuteArticulationKind::PalmMute,
            duration_ratio: 0.42,
            max_duration_ticks: 210,
            release_offset_ticks: -8,
            velocity_scale: 0.82,
            damping_cc_number: Some(74),
            damping_cc_value: 42,
            unified_release_across_strings: true,
        }
    }

    pub fn chuck_mute_default() -> Self {
        Self {
            kind: MuteArticulationKind::ChuckMute,
            duration_ratio: 0.16,
            max_duration_ticks: 75,
            release_offset_ticks: -12,
            velocity_scale: 0.72,
            damping_cc_number: Some(74),
            damping_cc_value: 18,
            unified_release_across_strings: true,
        }
    }

    pub fn dead_note_default() -> Self {
        Self {
            kind: MuteArticulationKind::DeadNote,
            duration_ratio: 0.12,
            max_duration_ticks: 60,
            release_offset_ticks: -10,
            velocity_scale: 0.55,
            damping_cc_number: Some(74),
            damping_cc_value: 10,
            unified_release_across_strings: true,
        }
    }

    pub fn hand_lift_default() -> Self {
        Self {
            kind: MuteArticulationKind::HandLiftMute,
            duration_ratio: 0.65,
            max_duration_ticks: 360,
            release_offset_ticks: 0,
            velocity_scale: 0.96,
            damping_cc_number: None,
            damping_cc_value: 0,
            unified_release_across_strings: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TailAlignmentPolicy {
    PreserveOriginalEnd,
    ShiftEndWithStart,
    AlignToLatestStringEnd,
    ClampToNextStrum,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapProtectionPolicy {
    pub enable_same_pitch_guard: bool,
    pub enable_same_string_guard: bool,
    pub enable_chord_retrigger_guard: bool,
    pub guard_gap_ticks: u64,
    pub min_note_duration_ticks: u64,
}

impl Default for OverlapProtectionPolicy {
    fn default() -> Self {
        Self {
            enable_same_pitch_guard: true,
            enable_same_string_guard: true,
            enable_chord_retrigger_guard: false,
            guard_gap_ticks: 18,
            min_note_duration_ticks: 30,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HumanizeSpec {
    pub enabled: bool,
    pub seed: u64,
    pub timing_jitter_ticks: u32,
    pub velocity_jitter: u8,
}

impl Default for HumanizeSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            seed: 0x517c_c1b7_2722_0a95,
            timing_jitter_ticks: 6,
            velocity_jitter: 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrummingSpecConfig {
    pub bpm_milli: u32,
    pub max_strings: usize,
    pub direction_mode: DirectionAlternationMode,
    pub reset_alternation_per_bar: bool,
    pub custom_pattern: Vec<DirectionPatternStep>,
    pub delay_curve: DelayCurveConfig,
    pub velocity_slope: VelocitySlopeConfig,
    pub mute_release: MuteReleaseSpec,
    pub tail_alignment: TailAlignmentPolicy,
    pub overlap_protection: OverlapProtectionPolicy,
    pub humanize: HumanizeSpec,
}

impl Default for StrummingSpecConfig {
    fn default() -> Self {
        Self {
            bpm_milli: 120_000,
            max_strings: 6,
            direction_mode: DirectionAlternationMode::AlternateStartDown,
            reset_alternation_per_bar: false,
            custom_pattern: Vec::new(),
            delay_curve: DelayCurveConfig::default(),
            velocity_slope: VelocitySlopeConfig::default(),
            mute_release: MuteReleaseSpec::default(),
            tail_alignment: TailAlignmentPolicy::PreserveOriginalEnd,
            overlap_protection: OverlapProtectionPolicy::default(),
            humanize: HumanizeSpec::default(),
        }
    }
}

impl StrummingSpecConfig {
    pub fn validate(&self) -> Result<(), StrumSpecError> {
        if self.bpm_milli < MIN_BPM_MILLI || self.bpm_milli > MAX_BPM_MILLI {
            return Err(StrumSpecError::InvalidBpm {
                bpm_milli: self.bpm_milli,
            });
        }
        if self.max_strings == 0 || self.max_strings > MAX_STRINGS {
            return Err(StrumSpecError::InvalidMaxStrings {
                max_strings: self.max_strings,
            });
        }
        match self.direction_mode {
            DirectionAlternationMode::GridBeatSynced {
                subdivision_ticks, ..
            } => {
                if subdivision_ticks == 0 {
                    return Err(StrumSpecError::InvalidSubdivisionTicks { subdivision_ticks });
                }
            }
            DirectionAlternationMode::CustomPattern => {
                if self.custom_pattern.is_empty() {
                    return Err(StrumSpecError::EmptyDirectionPattern);
                }
                if self.custom_pattern.len() > MAX_PATTERN_STEPS {
                    return Err(StrumSpecError::PatternTooLong {
                        len: self.custom_pattern.len(),
                        max_len: MAX_PATTERN_STEPS,
                    });
                }
            }
            DirectionAlternationMode::AlwaysDown
            | DirectionAlternationMode::AlwaysUp
            | DirectionAlternationMode::AlternateStartDown
            | DirectionAlternationMode::AlternateStartUp => {}
        }
        match self.delay_curve.spread {
            SpreadUnit::Ticks(ticks) => {
                if ticks > MAX_STRUM_SPREAD_TICKS {
                    return Err(StrumSpecError::InvalidSpreadTicks {
                        spread_ticks: ticks,
                        max_ticks: MAX_STRUM_SPREAD_TICKS,
                    });
                }
            }
            SpreadUnit::Milliseconds(ms) => {
                if !ms.is_finite() || ms < 0.0 || ms > MAX_STRUM_SPREAD_MS {
                    return Err(StrumSpecError::InvalidSpreadMs {
                        spread_ms: ms,
                        max_ms: MAX_STRUM_SPREAD_MS,
                    });
                }
            }
        }
        if !self.delay_curve.tension.is_finite()
            || self.delay_curve.tension < MIN_CURVE_TENSION
            || self.delay_curve.tension > MAX_CURVE_TENSION
        {
            return Err(StrumSpecError::InvalidCurveTension {
                tension: self.delay_curve.tension,
            });
        }
        if !self.delay_curve.upstroke_spread_scale.is_finite()
            || self.delay_curve.upstroke_spread_scale < MIN_UPSTROKE_SPREAD_SCALE
            || self.delay_curve.upstroke_spread_scale > MAX_UPSTROKE_SPREAD_SCALE
        {
            return Err(StrumSpecError::InvalidUpstrokeSpreadScale {
                scale: self.delay_curve.upstroke_spread_scale,
            });
        }
        if !self.velocity_slope.slope_ratio.is_finite()
            || self.velocity_slope.slope_ratio < MIN_VELOCITY_SLOPE
            || self.velocity_slope.slope_ratio > MAX_VELOCITY_SLOPE
        {
            return Err(StrumSpecError::InvalidVelocitySlope {
                slope: self.velocity_slope.slope_ratio,
            });
        }
        if self.velocity_slope.first_string_accent_delta < -MAX_FIRST_STRING_ACCENT_ABS
            || self.velocity_slope.first_string_accent_delta > MAX_FIRST_STRING_ACCENT_ABS
        {
            return Err(StrumSpecError::InvalidFirstStringAccent {
                delta: self.velocity_slope.first_string_accent_delta,
            });
        }
        if self.velocity_slope.accent_step_boost > MAX_ACCENT_STEP_BOOST {
            return Err(StrumSpecError::InvalidAccentStepBoost {
                boost: self.velocity_slope.accent_step_boost,
            });
        }
        if !self.velocity_slope.upstroke_velocity_scale.is_finite()
            || self.velocity_slope.upstroke_velocity_scale < MIN_UPSTROKE_VELOCITY_SCALE
            || self.velocity_slope.upstroke_velocity_scale > MAX_UPSTROKE_VELOCITY_SCALE
        {
            return Err(StrumSpecError::InvalidUpstrokeVelocityScale {
                scale: self.velocity_slope.upstroke_velocity_scale,
            });
        }
        if self.velocity_slope.min_velocity == 0
            || self.velocity_slope.max_velocity > MAX_MIDI_VALUE
            || self.velocity_slope.min_velocity > self.velocity_slope.max_velocity
        {
            return Err(StrumSpecError::InvalidVelocityBounds {
                min_velocity: self.velocity_slope.min_velocity,
                max_velocity: self.velocity_slope.max_velocity,
            });
        }
        if !self.mute_release.duration_ratio.is_finite()
            || self.mute_release.duration_ratio < MIN_MUTE_DURATION_RATIO
            || self.mute_release.duration_ratio > MAX_MUTE_DURATION_RATIO
        {
            return Err(StrumSpecError::InvalidMuteDurationRatio {
                ratio: self.mute_release.duration_ratio,
            });
        }
        if self.mute_release.max_duration_ticks < MIN_MUTE_MAX_TICKS
            || self.mute_release.max_duration_ticks > MAX_MUTE_MAX_TICKS
        {
            return Err(StrumSpecError::InvalidMuteMaxTicks {
                max_ticks: self.mute_release.max_duration_ticks,
            });
        }
        if self.mute_release.release_offset_ticks < -MAX_MUTE_RELEASE_OFFSET_ABS
            || self.mute_release.release_offset_ticks > MAX_MUTE_RELEASE_OFFSET_ABS
        {
            return Err(StrumSpecError::InvalidMuteReleaseOffset {
                offset_ticks: self.mute_release.release_offset_ticks,
            });
        }
        if !self.mute_release.velocity_scale.is_finite()
            || self.mute_release.velocity_scale < MIN_MUTE_VELOCITY_SCALE
            || self.mute_release.velocity_scale > MAX_MUTE_VELOCITY_SCALE
        {
            return Err(StrumSpecError::InvalidMuteVelocityScale {
                scale: self.mute_release.velocity_scale,
            });
        }
        if let Some(cc_number) = self.mute_release.damping_cc_number
            && cc_number > MAX_MIDI_VALUE
        {
            return Err(StrumSpecError::InvalidDampingCcNumber { cc_number });
        }
        if self.mute_release.damping_cc_value > MAX_MIDI_VALUE {
            return Err(StrumSpecError::InvalidDampingCcValue {
                cc_value: self.mute_release.damping_cc_value,
            });
        }
        if self.overlap_protection.min_note_duration_ticks < MIN_ALLOWED_NOTE_DURATION_TICKS
            || self.overlap_protection.min_note_duration_ticks > MAX_ALLOWED_MIN_NOTE_DURATION_TICKS
        {
            return Err(StrumSpecError::InvalidMinDurationTicks {
                min_ticks: self.overlap_protection.min_note_duration_ticks,
            });
        }
        if self.overlap_protection.guard_gap_ticks > MAX_PROTECTION_GAP_TICKS {
            return Err(StrumSpecError::InvalidProtectionGap {
                gap_ticks: self.overlap_protection.guard_gap_ticks,
                max_gap_ticks: MAX_PROTECTION_GAP_TICKS,
            });
        }
        if self.humanize.timing_jitter_ticks > MAX_HUMANIZE_TIMING_TICKS {
            return Err(StrumSpecError::InvalidHumanizeTiming {
                jitter_ticks: self.humanize.timing_jitter_ticks,
                max_ticks: MAX_HUMANIZE_TIMING_TICKS,
            });
        }
        if self.humanize.velocity_jitter > MAX_HUMANIZE_VELOCITY {
            return Err(StrumSpecError::InvalidHumanizeVelocity {
                jitter_vel: self.humanize.velocity_jitter,
                max_vel: MAX_HUMANIZE_VELOCITY,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordNoteInput {
    pub note_id: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub channel: u8,
    pub duration_ticks: u64,
    pub string_index: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordStrumInput {
    pub chord_id: u64,
    pub start_tick: u64,
    pub bar_index: u32,
    pub direction_override: Option<StrumDirection>,
    pub mute_override: Option<MuteArticulationKind>,
    pub accent: bool,
    pub notes: Vec<ChordNoteInput>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrummedNoteEvent {
    pub note_id: u64,
    pub chord_id: u64,
    pub pitch: u8,
    pub channel: u8,
    pub original_start_tick: u64,
    pub strummed_start_tick: u64,
    pub delay_offset_ticks: u64,
    pub original_end_tick: u64,
    pub final_end_tick: u64,
    pub final_duration_ticks: u64,
    pub original_velocity: u8,
    pub final_velocity: u8,
    pub direction: StrumDirection,
    pub string_order_index: usize,
    pub assigned_string: u8,
    pub mute_kind: MuteArticulationKind,
    pub trimmed_by_overlap_guard: bool,
    pub clamped_to_min_duration: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuteControlEvent {
    pub chord_id: u64,
    pub tick: u64,
    pub channel: u8,
    pub cc_number: u8,
    pub cc_value: u8,
    pub mute_kind: MuteArticulationKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordStrumSummary {
    pub chord_id: u64,
    pub direction: StrumDirection,
    pub mute_kind: MuteArticulationKind,
    pub note_count: usize,
    pub first_note_start_tick: u64,
    pub last_note_start_tick: u64,
    pub actual_spread_ticks: u64,
    pub earliest_end_tick: u64,
    pub latest_end_tick: u64,
    pub min_final_velocity: u8,
    pub max_final_velocity: u8,
    pub skipped_rest: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumSequenceReport {
    pub events: Vec<StrummedNoteEvent>,
    pub mute_controls: Vec<MuteControlEvent>,
    pub chord_summaries: Vec<ChordStrumSummary>,
    pub warnings: Vec<StrumWarning>,
    pub pitch_overlap_fixes: usize,
    pub string_overlap_fixes: usize,
    pub chord_retrigger_fixes: usize,
    pub min_duration_clamps: usize,
    pub downstroke_count: usize,
    pub upstroke_count: usize,
    pub muted_chord_count: usize,
    pub deterministic_hash: u64,
}

#[derive(Debug, Clone, Copy)]
struct ResolvedStepDecision {
    direction: StrumDirection,
    accent: bool,
    mute_override: Option<MuteArticulationKind>,
    is_rest: bool,
}

pub fn ms_to_ticks_rounded(ms: f64, bpm_milli: u32) -> Result<u64, StrumSpecError> {
    if bpm_milli < MIN_BPM_MILLI || bpm_milli > MAX_BPM_MILLI {
        return Err(StrumSpecError::InvalidBpm { bpm_milli });
    }
    if !ms.is_finite() || ms < 0.0 || ms > MAX_STRUM_SPREAD_MS {
        return Err(StrumSpecError::InvalidSpreadMs {
            spread_ms: ms,
            max_ms: MAX_STRUM_SPREAD_MS,
        });
    }
    let ms_micros = (ms * 1000.0).round() as u128;
    let numerator = ms_micros
        .checked_mul(u128::from(bpm_milli))
        .and_then(|v| v.checked_mul(u128::from(SPEC_PPQ)))
        .ok_or(StrumSpecError::TickOverflow)?;
    let denominator: u128 = 60_000_000_000;
    let ticks = (numerator + denominator / 2) / denominator;
    u64::try_from(ticks).map_err(|_| StrumSpecError::TickOverflow)
}

pub fn resolve_spread_ticks(
    config: &DelayCurveConfig,
    bpm_milli: u32,
    direction: StrumDirection,
) -> Result<(u64, bool), StrumSpecError> {
    let base_ticks = match config.spread {
        SpreadUnit::Ticks(ticks) => {
            if ticks > MAX_STRUM_SPREAD_TICKS {
                return Err(StrumSpecError::InvalidSpreadTicks {
                    spread_ticks: ticks,
                    max_ticks: MAX_STRUM_SPREAD_TICKS,
                });
            }
            ticks
        }
        SpreadUnit::Milliseconds(ms) => ms_to_ticks_rounded(ms, bpm_milli)?,
    };
    let scaled_f64 = match direction {
        StrumDirection::Downstroke => base_ticks as f64,
        StrumDirection::Upstroke => (base_ticks as f64) * config.upstroke_spread_scale,
    };
    let rounded = scaled_f64.round().max(0.0) as u64;
    if rounded > MAX_STRUM_SPREAD_TICKS {
        Ok((MAX_STRUM_SPREAD_TICKS, true))
    } else {
        Ok((rounded, false))
    }
}

pub fn evaluate_delay_curve(curve: DelayCurveKind, t: f64, tension: f64) -> f64 {
    let u = t.clamp(0.0, 1.0);
    if u <= 0.0 {
        return 0.0;
    }
    if u >= 1.0 {
        return 1.0;
    }
    let clamped_tension = tension.clamp(MIN_CURVE_TENSION, MAX_CURVE_TENSION);
    let raw = match curve {
        DelayCurveKind::Linear => u,
        DelayCurveKind::Accelerating => {
            let exponent = 1.0 + clamped_tension;
            u.powf(exponent)
        }
        DelayCurveKind::Decelerating => {
            let exponent = 1.0 + clamped_tension;
            1.0 - (1.0 - u).powf(exponent)
        }
        DelayCurveKind::SCurve => {
            let smooth = u * u * (3.0 - 2.0 * u);
            let blend = ((clamped_tension - MIN_CURVE_TENSION)
                / (MAX_CURVE_TENSION - MIN_CURVE_TENSION))
                .clamp(0.0, 1.0);
            let sharp = smooth * smooth * (3.0 - 2.0 * smooth);
            smooth + (sharp - smooth) * blend
        }
        DelayCurveKind::Exponential => {
            let k = clamped_tension * 2.2;
            let denom = k.exp() - 1.0;
            if denom.abs() < 1.0e-9 {
                u
            } else {
                ((k * u).exp() - 1.0) / denom
            }
        }
    };
    raw.clamp(0.0, 1.0)
}

pub fn evaluate_velocity_multiplier(
    config: &VelocitySlopeConfig,
    t: f64,
    direction: StrumDirection,
) -> f64 {
    let u = t.clamp(0.0, 1.0);
    let slope = config.slope_ratio;
    let curve_factor = match config.mode {
        VelocitySlopeMode::Flat => 1.0,
        VelocitySlopeMode::LinearDecay => 1.0 - slope * u,
        VelocitySlopeMode::ExponentialDecay => {
            let base = (1.0 - slope).clamp(0.15, 1.85);
            base.powf(u)
        }
        VelocitySlopeMode::ConvexBell => {
            let centered = 1.0 - (2.0 * u - 1.0).powi(2);
            let linear_tilt = 1.0 - (slope * 0.5) * u;
            let bell_boost = 1.0 + slope.abs() * 0.25 * centered;
            linear_tilt * bell_boost
        }
    };
    let dir_scale = match direction {
        StrumDirection::Downstroke => 1.0,
        StrumDirection::Upstroke => config.upstroke_velocity_scale,
    };
    (curve_factor * dir_scale).clamp(0.1, 2.0)
}

pub fn sort_chord_notes_for_direction(
    notes: &[ChordNoteInput],
    direction: StrumDirection,
) -> Vec<ChordNoteInput> {
    let mut sorted = notes.to_vec();
    match direction {
        StrumDirection::Downstroke => {
            sorted.sort_by(|a, b| {
                a.pitch
                    .cmp(&b.pitch)
                    .then_with(|| a.note_id.cmp(&b.note_id))
            });
        }
        StrumDirection::Upstroke => {
            sorted.sort_by(|a, b| {
                b.pitch
                    .cmp(&a.pitch)
                    .then_with(|| a.note_id.cmp(&b.note_id))
            });
        }
    }
    sorted
}

fn compute_normalized_positions(
    sorted_notes: &[ChordNoteInput],
    proportional_to_gap: bool,
) -> Vec<f64> {
    let count = sorted_notes.len();
    if count <= 1 {
        return vec![0.0; count];
    }
    if proportional_to_gap {
        let first_pitch = i32::from(sorted_notes[0].pitch);
        let last_pitch = i32::from(sorted_notes[count - 1].pitch);
        let span = (last_pitch - first_pitch).abs();
        if span > 0 {
            let mut positions = Vec::with_capacity(count);
            for note in sorted_notes {
                let dist = (i32::from(note.pitch) - first_pitch).abs();
                positions.push((dist as f64 / span as f64).clamp(0.0, 1.0));
            }
            return positions;
        }
    }
    let denom = (count - 1) as f64;
    let mut positions = Vec::with_capacity(count);
    for idx in 0..count {
        positions.push((idx as f64 / denom).clamp(0.0, 1.0));
    }
    positions
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

fn deterministic_signed_jitter(
    seed: u64,
    chord_id: u64,
    note_id: u64,
    salt: u64,
    max_abs: i64,
) -> i64 {
    if max_abs <= 0 {
        return 0;
    }
    let mixed = splitmix64(
        seed ^ chord_id.wrapping_mul(0x9e37_79b1_85eb_ca87)
            ^ note_id.wrapping_mul(0xc2b2_ae3d_27d4_eb4f)
            ^ salt,
    );
    let span = (max_abs as u64).saturating_mul(2).saturating_add(1);
    let bucket = (mixed % span) as i64;
    bucket - max_abs
}

fn resolve_mute_spec(
    base: &MuteReleaseSpec,
    override_kind: Option<MuteArticulationKind>,
) -> MuteReleaseSpec {
    match override_kind {
        None => base.clone(),
        Some(kind) if kind == base.kind => base.clone(),
        Some(MuteArticulationKind::None) => MuteReleaseSpec::default(),
        Some(MuteArticulationKind::PalmMute) => MuteReleaseSpec::palm_mute_default(),
        Some(MuteArticulationKind::ChuckMute) => MuteReleaseSpec::chuck_mute_default(),
        Some(MuteArticulationKind::DeadNote) => MuteReleaseSpec::dead_note_default(),
        Some(MuteArticulationKind::HandLiftMute) => MuteReleaseSpec::hand_lift_default(),
    }
}

fn resolve_step_decision(
    config: &StrummingSpecConfig,
    chord: &ChordStrumInput,
    alternation_counter: usize,
    pattern_index: usize,
) -> ResolvedStepDecision {
    let mut accent = chord.accent;
    let mut mute_override = chord.mute_override;
    let mut is_rest = false;

    let base_direction = match config.direction_mode {
        DirectionAlternationMode::AlwaysDown => StrumDirection::Downstroke,
        DirectionAlternationMode::AlwaysUp => StrumDirection::Upstroke,
        DirectionAlternationMode::AlternateStartDown => {
            if alternation_counter.is_multiple_of(2) {
                StrumDirection::Downstroke
            } else {
                StrumDirection::Upstroke
            }
        }
        DirectionAlternationMode::AlternateStartUp => {
            if alternation_counter.is_multiple_of(2) {
                StrumDirection::Upstroke
            } else {
                StrumDirection::Downstroke
            }
        }
        DirectionAlternationMode::GridBeatSynced {
            subdivision_ticks,
            down_on_even_slot,
        } => {
            let slot = chord.start_tick / subdivision_ticks.max(1);
            let is_even = slot.is_multiple_of(2);
            if is_even == down_on_even_slot {
                StrumDirection::Downstroke
            } else {
                StrumDirection::Upstroke
            }
        }
        DirectionAlternationMode::CustomPattern => {
            let step = config.custom_pattern[pattern_index % config.custom_pattern.len()];
            match step {
                DirectionPatternStep::Down => StrumDirection::Downstroke,
                DirectionPatternStep::Up => StrumDirection::Upstroke,
                DirectionPatternStep::DownAccent => {
                    accent = true;
                    StrumDirection::Downstroke
                }
                DirectionPatternStep::UpAccent => {
                    accent = true;
                    StrumDirection::Upstroke
                }
                DirectionPatternStep::MuteChuckDown => {
                    if mute_override.is_none() {
                        mute_override = Some(MuteArticulationKind::ChuckMute);
                    }
                    StrumDirection::Downstroke
                }
                DirectionPatternStep::MuteChuckUp => {
                    if mute_override.is_none() {
                        mute_override = Some(MuteArticulationKind::ChuckMute);
                    }
                    StrumDirection::Upstroke
                }
                DirectionPatternStep::Rest => {
                    is_rest = true;
                    StrumDirection::Downstroke
                }
            }
        }
    };

    let direction = match chord.direction_override {
        Some(dir) => dir,
        None => base_direction,
    };

    ResolvedStepDecision {
        direction,
        accent,
        mute_override,
        is_rest,
    }
}

fn assign_string_slot(
    note: &ChordNoteInput,
    order_index: usize,
    total_notes: usize,
    direction: StrumDirection,
    max_strings: usize,
) -> u8 {
    if let Some(explicit) = note.string_index {
        return explicit;
    }
    let pitch_rank_from_high = match direction {
        StrumDirection::Downstroke => total_notes.saturating_sub(1).saturating_sub(order_index),
        StrumDirection::Upstroke => order_index,
    };
    let slot = pitch_rank_from_high.saturating_add(1).min(max_strings);
    slot as u8
}

fn fnv1a_update_u64(state: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn fnv1a_update_u8(state: &mut u64, value: u8) {
    *state ^= u64::from(value);
    *state = state.wrapping_mul(FNV_PRIME);
}

fn compute_report_hash(events: &[StrummedNoteEvent], mute_controls: &[MuteControlEvent]) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    fnv1a_update_u64(&mut hash, events.len() as u64);
    for ev in events {
        fnv1a_update_u64(&mut hash, ev.note_id);
        fnv1a_update_u64(&mut hash, ev.chord_id);
        fnv1a_update_u8(&mut hash, ev.pitch);
        fnv1a_update_u8(&mut hash, ev.channel);
        fnv1a_update_u64(&mut hash, ev.strummed_start_tick);
        fnv1a_update_u64(&mut hash, ev.final_end_tick);
        fnv1a_update_u8(&mut hash, ev.final_velocity);
        fnv1a_update_u8(&mut hash, ev.assigned_string);
        fnv1a_update_u8(
            &mut hash,
            match ev.direction {
                StrumDirection::Downstroke => 1,
                StrumDirection::Upstroke => 2,
            },
        );
        fnv1a_update_u8(
            &mut hash,
            match ev.mute_kind {
                MuteArticulationKind::None => 0,
                MuteArticulationKind::PalmMute => 1,
                MuteArticulationKind::ChuckMute => 2,
                MuteArticulationKind::DeadNote => 3,
                MuteArticulationKind::HandLiftMute => 4,
            },
        );
    }
    fnv1a_update_u64(&mut hash, mute_controls.len() as u64);
    for cc in mute_controls {
        fnv1a_update_u64(&mut hash, cc.chord_id);
        fnv1a_update_u64(&mut hash, cc.tick);
        fnv1a_update_u8(&mut hash, cc.channel);
        fnv1a_update_u8(&mut hash, cc.cc_number);
        fnv1a_update_u8(&mut hash, cc.cc_value);
    }
    hash
}

fn validate_chord_sequence(
    config: &StrummingSpecConfig,
    chords: &[ChordStrumInput],
) -> Result<(), StrumSpecError> {
    if chords.len() > MAX_CHORD_EVENTS {
        return Err(StrumSpecError::TooManyChordEvents {
            count: chords.len(),
            max_count: MAX_CHORD_EVENTS,
        });
    }
    let mut seen_note_ids = BTreeSet::new();
    let mut prev_start_tick: Option<u64> = None;

    for (chord_idx, chord) in chords.iter().enumerate() {
        if let Some(prev) = prev_start_tick
            && chord.start_tick < prev
        {
            return Err(StrumSpecError::UnsortedChordSequence {
                chord_index: chord_idx,
                prev_tick: prev,
                next_tick: chord.start_tick,
            });
        }
        prev_start_tick = Some(chord.start_tick);

        if chord.notes.is_empty() {
            return Err(StrumSpecError::EmptyChordNotes {
                chord_index: chord_idx,
            });
        }
        if chord.notes.len() > config.max_strings {
            return Err(StrumSpecError::TooManyStringsInChord {
                chord_index: chord_idx,
                count: chord.notes.len(),
                max_strings: config.max_strings,
            });
        }

        for note in &chord.notes {
            if note.pitch > MAX_MIDI_VALUE {
                return Err(StrumSpecError::InvalidMidiPitch {
                    chord_index: chord_idx,
                    pitch: note.pitch,
                });
            }
            if note.velocity == 0 || note.velocity > MAX_MIDI_VALUE {
                return Err(StrumSpecError::InvalidMidiVelocity {
                    chord_index: chord_idx,
                    velocity: note.velocity,
                });
            }
            if note.channel > MAX_MIDI_CHANNEL {
                return Err(StrumSpecError::InvalidMidiChannel {
                    chord_index: chord_idx,
                    channel: note.channel,
                });
            }
            if note.duration_ticks == 0 {
                return Err(StrumSpecError::ZeroDurationNote {
                    chord_index: chord_idx,
                    note_id: note.note_id,
                });
            }
            if let Some(string_idx) = note.string_index
                && (string_idx == 0 || usize::from(string_idx) > config.max_strings)
            {
                return Err(StrumSpecError::InvalidStringIndex {
                    chord_index: chord_idx,
                    string_index: string_idx,
                    max_strings: config.max_strings,
                });
            }
            if !seen_note_ids.insert(note.note_id) {
                return Err(StrumSpecError::DuplicateNoteId {
                    note_id: note.note_id,
                });
            }
            if chord.start_tick.checked_add(note.duration_ticks).is_none() {
                return Err(StrumSpecError::TickOverflow);
            }
        }
    }
    Ok(())
}

fn apply_tail_and_mute_for_chord(
    chord_events: &mut [StrummedNoteEvent],
    config: &StrummingSpecConfig,
    mute_spec: &MuteReleaseSpec,
    next_chord_start_tick: Option<u64>,
    warnings: &mut Vec<StrumWarning>,
    min_duration_clamps: &mut usize,
) -> Result<(), StrumSpecError> {
    let min_dur = config.overlap_protection.min_note_duration_ticks;
    let guard_gap = config.overlap_protection.guard_gap_ticks;

    for ev in chord_events.iter_mut() {
        let mut target_end = match config.tail_alignment {
            TailAlignmentPolicy::PreserveOriginalEnd => ev.original_end_tick,
            TailAlignmentPolicy::ShiftEndWithStart => ev
                .strummed_start_tick
                .checked_add(ev.original_end_tick.saturating_sub(ev.original_start_tick))
                .ok_or(StrumSpecError::TickOverflow)?,
            TailAlignmentPolicy::AlignToLatestStringEnd => ev
                .strummed_start_tick
                .checked_add(ev.original_end_tick.saturating_sub(ev.original_start_tick))
                .ok_or(StrumSpecError::TickOverflow)?,
            TailAlignmentPolicy::ClampToNextStrum => {
                let shifted_end = ev
                    .strummed_start_tick
                    .checked_add(ev.original_end_tick.saturating_sub(ev.original_start_tick))
                    .ok_or(StrumSpecError::TickOverflow)?;
                match next_chord_start_tick {
                    Some(next_start) => {
                        let boundary = next_start.saturating_sub(guard_gap);
                        shifted_end.min(boundary)
                    }
                    None => shifted_end,
                }
            }
        };

        if ev.strummed_start_tick >= ev.original_end_tick
            && config.tail_alignment == TailAlignmentPolicy::PreserveOriginalEnd
        {
            warnings.push(StrumWarning {
                kind: StrumWarningKind::DelayExceededOriginalDuration,
                chord_id: ev.chord_id,
                note_id: Some(ev.note_id),
                message: format!(
                    "音符 {} 的扫弦延迟已超过原结束点，已启用最小时值底线保护",
                    ev.note_id
                ),
            });
        }

        if mute_spec.kind != MuteArticulationKind::None {
            let base_dur = target_end.saturating_sub(ev.strummed_start_tick);
            let scaled_dur = ((base_dur as f64) * mute_spec.duration_ratio)
                .round()
                .max(0.0) as u64;
            let capped_dur = scaled_dur.min(mute_spec.max_duration_ticks);
            let raw_end = ev
                .strummed_start_tick
                .checked_add(capped_dur)
                .ok_or(StrumSpecError::TickOverflow)?;
            let adjusted = if mute_spec.release_offset_ticks >= 0 {
                raw_end
                    .checked_add(mute_spec.release_offset_ticks as u64)
                    .ok_or(StrumSpecError::TickOverflow)?
            } else {
                raw_end.saturating_sub(mute_spec.release_offset_ticks.unsigned_abs() as u64)
            };
            target_end = adjusted;
        }

        let min_allowed_end = ev
            .strummed_start_tick
            .checked_add(min_dur)
            .ok_or(StrumSpecError::TickOverflow)?;
        if target_end < min_allowed_end {
            target_end = min_allowed_end;
            ev.clamped_to_min_duration = true;
            *min_duration_clamps += 1;
            warnings.push(StrumWarning {
                kind: StrumWarningKind::ClampedToMinDuration,
                chord_id: ev.chord_id,
                note_id: Some(ev.note_id),
                message: format!(
                    "音符 {} 释放点已钳位至最小保护时值 {} 刻",
                    ev.note_id, min_dur
                ),
            });
        }

        ev.final_end_tick = target_end;
        ev.final_duration_ticks = target_end.saturating_sub(ev.strummed_start_tick);
    }

    if config.tail_alignment == TailAlignmentPolicy::AlignToLatestStringEnd
        && !chord_events.is_empty()
    {
        let mut latest_end = 0_u64;
        for ev in chord_events.iter() {
            if ev.final_end_tick > latest_end {
                latest_end = ev.final_end_tick;
            }
        }
        for ev in chord_events.iter_mut() {
            if ev.final_end_tick < latest_end {
                ev.final_end_tick = latest_end;
                ev.final_duration_ticks = latest_end.saturating_sub(ev.strummed_start_tick);
            }
        }
    }

    if mute_spec.kind != MuteArticulationKind::None
        && mute_spec.unified_release_across_strings
        && !chord_events.is_empty()
    {
        let mut last_start = 0_u64;
        let mut unified_end = u64::MAX;
        for ev in chord_events.iter() {
            if ev.strummed_start_tick > last_start {
                last_start = ev.strummed_start_tick;
            }
            if ev.final_end_tick < unified_end {
                unified_end = ev.final_end_tick;
            }
        }
        let safe_unified_end = unified_end.max(
            last_start
                .checked_add(min_dur)
                .ok_or(StrumSpecError::TickOverflow)?,
        );
        for ev in chord_events.iter_mut() {
            ev.final_end_tick = safe_unified_end;
            ev.final_duration_ticks = safe_unified_end.saturating_sub(ev.strummed_start_tick);
        }
    }

    Ok(())
}

fn apply_continuous_overlap_protection(
    events: &mut [StrummedNoteEvent],
    policy: &OverlapProtectionPolicy,
    warnings: &mut Vec<StrumWarning>,
) -> (usize, usize, usize, usize) {
    let mut active_by_pitch: BTreeMap<(u8, u8), usize> = BTreeMap::new();
    let mut active_by_string: BTreeMap<(u8, u8), usize> = BTreeMap::new();
    let mut chord_index_ranges: BTreeMap<u64, Vec<usize>> = BTreeMap::new();

    let mut pitch_fixes = 0_usize;
    let mut string_fixes = 0_usize;
    let mut retrigger_fixes = 0_usize;
    let mut extra_min_clamps = 0_usize;

    let mut prev_chord_id: Option<u64> = None;

    for idx in 0..events.len() {
        let cur_chord_id = events[idx].chord_id;
        let cur_start = events[idx].strummed_start_tick;
        let cur_channel = events[idx].channel;
        let cur_pitch = events[idx].pitch;
        let cur_string = events[idx].assigned_string;

        if policy.enable_chord_retrigger_guard
            && let Some(prev_id) = prev_chord_id
            && prev_id != cur_chord_id
            && let Some(prev_indices) = chord_index_ranges.get(&prev_id)
        {
            for &prev_idx in prev_indices {
                let cutoff = cur_start.saturating_sub(policy.guard_gap_ticks);
                if events[prev_idx].final_end_tick > cutoff {
                    let min_end = events[prev_idx]
                        .strummed_start_tick
                        .saturating_add(policy.min_note_duration_ticks);
                    let new_end = if cutoff >= min_end {
                        cutoff
                    } else {
                        extra_min_clamps += 1;
                        events[prev_idx].clamped_to_min_duration = true;
                        min_end.min(cur_start.max(events[prev_idx].strummed_start_tick + 1))
                    };
                    if new_end < events[prev_idx].final_end_tick {
                        events[prev_idx].final_end_tick = new_end;
                        events[prev_idx].final_duration_ticks =
                            new_end.saturating_sub(events[prev_idx].strummed_start_tick);
                        events[prev_idx].trimmed_by_overlap_guard = true;
                        retrigger_fixes += 1;
                    }
                }
            }
        }

        if policy.enable_same_pitch_guard
            && let Some(&prev_idx) = active_by_pitch.get(&(cur_channel, cur_pitch))
            && events[prev_idx].chord_id != cur_chord_id
        {
            let cutoff = cur_start.saturating_sub(policy.guard_gap_ticks);
            if events[prev_idx].final_end_tick > cutoff {
                let min_end = events[prev_idx]
                    .strummed_start_tick
                    .saturating_add(policy.min_note_duration_ticks);
                let new_end = if cutoff >= min_end {
                    cutoff
                } else {
                    extra_min_clamps += 1;
                    events[prev_idx].clamped_to_min_duration = true;
                    min_end.min(cur_start.max(events[prev_idx].strummed_start_tick + 1))
                };
                if new_end < events[prev_idx].final_end_tick {
                    events[prev_idx].final_end_tick = new_end;
                    events[prev_idx].final_duration_ticks =
                        new_end.saturating_sub(events[prev_idx].strummed_start_tick);
                    events[prev_idx].trimmed_by_overlap_guard = true;
                    pitch_fixes += 1;
                    warnings.push(StrumWarning {
                        kind: StrumWarningKind::OverlapGuardTrimmed,
                        chord_id: events[prev_idx].chord_id,
                        note_id: Some(events[prev_idx].note_id),
                        message: format!(
                            "同音高重触发保护已将音符 {} 提前截断至刻 {}",
                            events[prev_idx].note_id, new_end
                        ),
                    });
                }
            }
        }

        if policy.enable_same_string_guard
            && let Some(&prev_idx) = active_by_string.get(&(cur_channel, cur_string))
            && events[prev_idx].chord_id != cur_chord_id
        {
            let cutoff = cur_start.saturating_sub(policy.guard_gap_ticks);
            if events[prev_idx].final_end_tick > cutoff {
                let min_end = events[prev_idx]
                    .strummed_start_tick
                    .saturating_add(policy.min_note_duration_ticks);
                let new_end = if cutoff >= min_end {
                    cutoff
                } else {
                    extra_min_clamps += 1;
                    events[prev_idx].clamped_to_min_duration = true;
                    min_end.min(cur_start.max(events[prev_idx].strummed_start_tick + 1))
                };
                if new_end < events[prev_idx].final_end_tick {
                    events[prev_idx].final_end_tick = new_end;
                    events[prev_idx].final_duration_ticks =
                        new_end.saturating_sub(events[prev_idx].strummed_start_tick);
                    events[prev_idx].trimmed_by_overlap_guard = true;
                    string_fixes += 1;
                    warnings.push(StrumWarning {
                        kind: StrumWarningKind::OverlapGuardTrimmed,
                        chord_id: events[prev_idx].chord_id,
                        note_id: Some(events[prev_idx].note_id),
                        message: format!(
                            "同弦单音保护已将音符 {}（第 {} 弦）提前截断至刻 {}",
                            events[prev_idx].note_id, cur_string, new_end
                        ),
                    });
                }
            }
        }

        active_by_pitch.insert((cur_channel, cur_pitch), idx);
        active_by_string.insert((cur_channel, cur_string), idx);
        chord_index_ranges
            .entry(cur_chord_id)
            .or_default()
            .push(idx);
        prev_chord_id = Some(cur_chord_id);
    }

    (pitch_fixes, string_fixes, retrigger_fixes, extra_min_clamps)
}

#[derive(Debug, Clone)]
pub struct StrummingSpecEngine {
    config: StrummingSpecConfig,
}

impl StrummingSpecEngine {
    pub fn new(config: StrummingSpecConfig) -> Result<Self, StrumSpecError> {
        config.validate()?;
        Ok(Self { config })
    }

    pub fn config(&self) -> &StrummingSpecConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: StrummingSpecConfig) -> Result<(), StrumSpecError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn render_sequence(
        &self,
        chords: &[ChordStrumInput],
    ) -> Result<StrumSequenceReport, StrumSpecError> {
        self.config.validate()?;
        validate_chord_sequence(&self.config, chords)?;

        let mut all_events: Vec<StrummedNoteEvent> = Vec::new();
        let mut mute_controls: Vec<MuteControlEvent> = Vec::new();
        let mut chord_summaries: Vec<ChordStrumSummary> = Vec::with_capacity(chords.len());
        let mut warnings: Vec<StrumWarning> = Vec::new();

        let mut alternation_counter = 0_usize;
        let mut pattern_index = 0_usize;
        let mut last_bar: Option<u32> = None;
        let mut downstroke_count = 0_usize;
        let mut upstroke_count = 0_usize;
        let mut muted_chord_count = 0_usize;
        let mut min_duration_clamps = 0_usize;

        for (chord_idx, chord) in chords.iter().enumerate() {
            if self.config.reset_alternation_per_bar
                && let Some(prev_bar) = last_bar
                && chord.bar_index != prev_bar
            {
                alternation_counter = 0;
                pattern_index = 0;
            }
            last_bar = Some(chord.bar_index);

            let decision =
                resolve_step_decision(&self.config, chord, alternation_counter, pattern_index);
            alternation_counter += 1;
            pattern_index += 1;

            if decision.is_rest {
                chord_summaries.push(ChordStrumSummary {
                    chord_id: chord.chord_id,
                    direction: decision.direction,
                    mute_kind: MuteArticulationKind::None,
                    note_count: 0,
                    first_note_start_tick: chord.start_tick,
                    last_note_start_tick: chord.start_tick,
                    actual_spread_ticks: 0,
                    earliest_end_tick: chord.start_tick,
                    latest_end_tick: chord.start_tick,
                    min_final_velocity: 0,
                    max_final_velocity: 0,
                    skipped_rest: true,
                });
                continue;
            }

            match decision.direction {
                StrumDirection::Downstroke => downstroke_count += 1,
                StrumDirection::Upstroke => upstroke_count += 1,
            }

            let mute_spec = resolve_mute_spec(&self.config.mute_release, decision.mute_override);
            if mute_spec.kind != MuteArticulationKind::None {
                muted_chord_count += 1;
            }

            let (spread_ticks, spread_clamped) = resolve_spread_ticks(
                &self.config.delay_curve,
                self.config.bpm_milli,
                decision.direction,
            )?;
            if spread_clamped {
                warnings.push(StrumWarning {
                    kind: StrumWarningKind::SpreadClampedByBpmConversion,
                    chord_id: chord.chord_id,
                    note_id: None,
                    message: format!(
                        "和弦 {} 按当前曲速换算的扫弦跨度超出上限，已钳位至 {} 刻",
                        chord.chord_id, MAX_STRUM_SPREAD_TICKS
                    ),
                });
            }

            let sorted_notes = sort_chord_notes_for_direction(&chord.notes, decision.direction);
            let mut seen_pitches = BTreeSet::new();
            for note in &sorted_notes {
                if !seen_pitches.insert(note.pitch) {
                    warnings.push(StrumWarning {
                        kind: StrumWarningKind::SamePitchDuplicateInChord,
                        chord_id: chord.chord_id,
                        note_id: Some(note.note_id),
                        message: format!(
                            "和弦 {} 内存在重复音高 {}（音符 {}）",
                            chord.chord_id, note.pitch, note.note_id
                        ),
                    });
                }
            }

            let positions = compute_normalized_positions(
                &sorted_notes,
                self.config.delay_curve.proportional_to_string_gap,
            );

            let mut chord_events: Vec<StrummedNoteEvent> = Vec::with_capacity(sorted_notes.len());
            let mut prev_assigned_start = chord.start_tick;

            for (order_idx, note) in sorted_notes.iter().enumerate() {
                let norm_t = positions[order_idx];
                let curved_t = evaluate_delay_curve(
                    self.config.delay_curve.curve,
                    norm_t,
                    self.config.delay_curve.tension,
                );
                let mut delay_offset = ((spread_ticks as f64) * curved_t).round().max(0.0) as u64;

                if self.config.humanize.enabled && self.config.humanize.timing_jitter_ticks > 0 {
                    let jitter = deterministic_signed_jitter(
                        self.config.humanize.seed,
                        chord.chord_id,
                        note.note_id,
                        0x101,
                        i64::from(self.config.humanize.timing_jitter_ticks),
                    );
                    let shifted = (delay_offset as i64).saturating_add(jitter);
                    delay_offset = shifted.max(0) as u64;
                }

                let mut strummed_start = chord
                    .start_tick
                    .checked_add(delay_offset)
                    .ok_or(StrumSpecError::TickOverflow)?;
                if order_idx > 0 && strummed_start < prev_assigned_start {
                    strummed_start = prev_assigned_start;
                    delay_offset = strummed_start.saturating_sub(chord.start_tick);
                }
                prev_assigned_start = strummed_start;

                let original_end = chord
                    .start_tick
                    .checked_add(note.duration_ticks)
                    .ok_or(StrumSpecError::TickOverflow)?;

                let vel_mult = evaluate_velocity_multiplier(
                    &self.config.velocity_slope,
                    norm_t,
                    decision.direction,
                );
                let mut vel_f64 = f64::from(note.velocity) * vel_mult;
                if order_idx == 0 {
                    vel_f64 += f64::from(self.config.velocity_slope.first_string_accent_delta);
                }
                if decision.accent {
                    vel_f64 += f64::from(self.config.velocity_slope.accent_step_boost);
                }
                if mute_spec.kind != MuteArticulationKind::None {
                    vel_f64 *= mute_spec.velocity_scale;
                }
                if self.config.humanize.enabled && self.config.humanize.velocity_jitter > 0 {
                    let vel_jitter = deterministic_signed_jitter(
                        self.config.humanize.seed,
                        chord.chord_id,
                        note.note_id,
                        0x202,
                        i64::from(self.config.humanize.velocity_jitter),
                    );
                    vel_f64 += vel_jitter as f64;
                }

                let clamped_vel = vel_f64.round().clamp(
                    f64::from(self.config.velocity_slope.min_velocity),
                    f64::from(self.config.velocity_slope.max_velocity),
                ) as u8;

                let assigned_string = assign_string_slot(
                    note,
                    order_idx,
                    sorted_notes.len(),
                    decision.direction,
                    self.config.max_strings,
                );

                chord_events.push(StrummedNoteEvent {
                    note_id: note.note_id,
                    chord_id: chord.chord_id,
                    pitch: note.pitch,
                    channel: note.channel,
                    original_start_tick: chord.start_tick,
                    strummed_start_tick: strummed_start,
                    delay_offset_ticks: delay_offset,
                    original_end_tick: original_end,
                    final_end_tick: original_end,
                    final_duration_ticks: note.duration_ticks,
                    original_velocity: note.velocity,
                    final_velocity: clamped_vel,
                    direction: decision.direction,
                    string_order_index: order_idx,
                    assigned_string,
                    mute_kind: mute_spec.kind,
                    trimmed_by_overlap_guard: false,
                    clamped_to_min_duration: false,
                });
            }

            let next_chord_start = chords.get(chord_idx + 1).map(|next| next.start_tick);
            apply_tail_and_mute_for_chord(
                &mut chord_events,
                &self.config,
                &mute_spec,
                next_chord_start,
                &mut warnings,
                &mut min_duration_clamps,
            )?;

            if mute_spec.kind != MuteArticulationKind::None
                && let Some(cc_number) = mute_spec.damping_cc_number
            {
                let mut channels = BTreeSet::new();
                for ev in &chord_events {
                    channels.insert(ev.channel);
                }
                for ch in channels {
                    mute_controls.push(MuteControlEvent {
                        chord_id: chord.chord_id,
                        tick: chord.start_tick,
                        channel: ch,
                        cc_number,
                        cc_value: mute_spec.damping_cc_value,
                        mute_kind: mute_spec.kind,
                    });
                }
            }

            let first_start = chord_events[0].strummed_start_tick;
            let last_start = chord_events[chord_events.len() - 1].strummed_start_tick;
            let mut earliest_end = u64::MAX;
            let mut latest_end = 0_u64;
            let mut min_vel = u8::MAX;
            let mut max_vel = 0_u8;
            for ev in &chord_events {
                if ev.final_end_tick < earliest_end {
                    earliest_end = ev.final_end_tick;
                }
                if ev.final_end_tick > latest_end {
                    latest_end = ev.final_end_tick;
                }
                if ev.final_velocity < min_vel {
                    min_vel = ev.final_velocity;
                }
                if ev.final_velocity > max_vel {
                    max_vel = ev.final_velocity;
                }
            }

            chord_summaries.push(ChordStrumSummary {
                chord_id: chord.chord_id,
                direction: decision.direction,
                mute_kind: mute_spec.kind,
                note_count: chord_events.len(),
                first_note_start_tick: first_start,
                last_note_start_tick: last_start,
                actual_spread_ticks: last_start.saturating_sub(first_start),
                earliest_end_tick: earliest_end,
                latest_end_tick: latest_end,
                min_final_velocity: min_vel,
                max_final_velocity: max_vel,
                skipped_rest: false,
            });

            all_events.extend(chord_events);
        }

        let (pitch_overlap_fixes, string_overlap_fixes, chord_retrigger_fixes, extra_clamps) =
            apply_continuous_overlap_protection(
                &mut all_events,
                &self.config.overlap_protection,
                &mut warnings,
            );
        min_duration_clamps += extra_clamps;

        if !chord_summaries.is_empty() && !all_events.is_empty() {
            let mut bounds_by_chord: BTreeMap<u64, (u64, u64)> = BTreeMap::new();
            for ev in &all_events {
                bounds_by_chord
                    .entry(ev.chord_id)
                    .and_modify(|entry| {
                        if ev.final_end_tick < entry.0 {
                            entry.0 = ev.final_end_tick;
                        }
                        if ev.final_end_tick > entry.1 {
                            entry.1 = ev.final_end_tick;
                        }
                    })
                    .or_insert((ev.final_end_tick, ev.final_end_tick));
            }
            for summary in &mut chord_summaries {
                if let Some(&(earliest, latest)) = bounds_by_chord.get(&summary.chord_id) {
                    summary.earliest_end_tick = earliest;
                    summary.latest_end_tick = latest;
                }
            }
        }

        let deterministic_hash = compute_report_hash(&all_events, &mute_controls);

        Ok(StrumSequenceReport {
            events: all_events,
            mute_controls,
            chord_summaries,
            warnings,
            pitch_overlap_fixes,
            string_overlap_fixes,
            chord_retrigger_fixes,
            min_duration_clamps,
            downstroke_count,
            upstroke_count,
            muted_chord_count,
            deterministic_hash,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StrummingPresetId {
    AcousticFolkDownUp,
    FunkySixteenthChuck,
    RockPalmMutePower,
    JazzWarmDecelerating,
    LatinAcceleratingRasgueado,
    BalladArpeggiatedSlow,
}

impl StrummingPresetId {
    pub fn key(self) -> &'static str {
        match self {
            Self::AcousticFolkDownUp => "acoustic_folk_down_up",
            Self::FunkySixteenthChuck => "funky_sixteenth_chuck",
            Self::RockPalmMutePower => "rock_palm_mute_power",
            Self::JazzWarmDecelerating => "jazz_warm_decelerating",
            Self::LatinAcceleratingRasgueado => "latin_accelerating_rasgueado",
            Self::BalladArpeggiatedSlow => "ballad_arpeggiated_slow",
        }
    }

    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::AcousticFolkDownUp => "民谣木吉他上下交替扫弦",
            Self::FunkySixteenthChuck => "放克十六分切音制音律动",
            Self::RockPalmMutePower => "摇滚电吉他手掌闷音下扫",
            Self::JazzWarmDecelerating => "爵士吉他柔和减速扫弦",
            Self::LatinAcceleratingRasgueado => "拉丁加速轮指扫弦",
            Self::BalladArpeggiatedSlow => "抒情慢速宽幅扫弦",
        }
    }

    pub fn build_config(self) -> StrummingSpecConfig {
        match self {
            Self::AcousticFolkDownUp => StrummingSpecConfig {
                bpm_milli: 112_000,
                max_strings: 6,
                direction_mode: DirectionAlternationMode::AlternateStartDown,
                reset_alternation_per_bar: true,
                custom_pattern: Vec::new(),
                delay_curve: DelayCurveConfig {
                    spread: SpreadUnit::Milliseconds(26.0),
                    curve: DelayCurveKind::Linear,
                    tension: 1.0,
                    upstroke_spread_scale: 0.85,
                    proportional_to_string_gap: true,
                },
                velocity_slope: VelocitySlopeConfig {
                    mode: VelocitySlopeMode::LinearDecay,
                    slope_ratio: 0.16,
                    first_string_accent_delta: 6,
                    upstroke_velocity_scale: 0.88,
                    accent_step_boost: 10,
                    min_velocity: 28,
                    max_velocity: 122,
                },
                mute_release: MuteReleaseSpec::default(),
                tail_alignment: TailAlignmentPolicy::PreserveOriginalEnd,
                overlap_protection: OverlapProtectionPolicy {
                    enable_same_pitch_guard: true,
                    enable_same_string_guard: true,
                    enable_chord_retrigger_guard: false,
                    guard_gap_ticks: 18,
                    min_note_duration_ticks: 30,
                },
                humanize: HumanizeSpec::default(),
            },
            Self::FunkySixteenthChuck => StrummingSpecConfig {
                bpm_milli: 104_000,
                max_strings: 6,
                direction_mode: DirectionAlternationMode::CustomPattern,
                reset_alternation_per_bar: true,
                custom_pattern: vec![
                    DirectionPatternStep::DownAccent,
                    DirectionPatternStep::MuteChuckUp,
                    DirectionPatternStep::MuteChuckDown,
                    DirectionPatternStep::Up,
                ],
                delay_curve: DelayCurveConfig {
                    spread: SpreadUnit::Milliseconds(16.0),
                    curve: DelayCurveKind::Accelerating,
                    tension: 1.5,
                    upstroke_spread_scale: 0.82,
                    proportional_to_string_gap: false,
                },
                velocity_slope: VelocitySlopeConfig {
                    mode: VelocitySlopeMode::LinearDecay,
                    slope_ratio: 0.12,
                    first_string_accent_delta: 8,
                    upstroke_velocity_scale: 0.86,
                    accent_step_boost: 16,
                    min_velocity: 24,
                    max_velocity: 125,
                },
                mute_release: MuteReleaseSpec::chuck_mute_default(),
                tail_alignment: TailAlignmentPolicy::ClampToNextStrum,
                overlap_protection: OverlapProtectionPolicy {
                    enable_same_pitch_guard: true,
                    enable_same_string_guard: true,
                    enable_chord_retrigger_guard: true,
                    guard_gap_ticks: 15,
                    min_note_duration_ticks: 24,
                },
                humanize: HumanizeSpec::default(),
            },
            Self::RockPalmMutePower => StrummingSpecConfig {
                bpm_milli: 136_000,
                max_strings: 6,
                direction_mode: DirectionAlternationMode::AlwaysDown,
                reset_alternation_per_bar: false,
                custom_pattern: Vec::new(),
                delay_curve: DelayCurveConfig {
                    spread: SpreadUnit::Milliseconds(12.0),
                    curve: DelayCurveKind::Accelerating,
                    tension: 1.8,
                    upstroke_spread_scale: 0.90,
                    proportional_to_string_gap: false,
                },
                velocity_slope: VelocitySlopeConfig {
                    mode: VelocitySlopeMode::ExponentialDecay,
                    slope_ratio: 0.22,
                    first_string_accent_delta: 12,
                    upstroke_velocity_scale: 0.95,
                    accent_step_boost: 14,
                    min_velocity: 40,
                    max_velocity: 127,
                },
                mute_release: MuteReleaseSpec::palm_mute_default(),
                tail_alignment: TailAlignmentPolicy::ClampToNextStrum,
                overlap_protection: OverlapProtectionPolicy {
                    enable_same_pitch_guard: true,
                    enable_same_string_guard: true,
                    enable_chord_retrigger_guard: true,
                    guard_gap_ticks: 14,
                    min_note_duration_ticks: 25,
                },
                humanize: HumanizeSpec::default(),
            },
            Self::JazzWarmDecelerating => StrummingSpecConfig {
                bpm_milli: 96_000,
                max_strings: 6,
                direction_mode: DirectionAlternationMode::GridBeatSynced {
                    subdivision_ticks: 480,
                    down_on_even_slot: true,
                },
                reset_alternation_per_bar: false,
                custom_pattern: Vec::new(),
                delay_curve: DelayCurveConfig {
                    spread: SpreadUnit::Milliseconds(38.0),
                    curve: DelayCurveKind::Decelerating,
                    tension: 1.4,
                    upstroke_spread_scale: 0.92,
                    proportional_to_string_gap: true,
                },
                velocity_slope: VelocitySlopeConfig {
                    mode: VelocitySlopeMode::ConvexBell,
                    slope_ratio: 0.20,
                    first_string_accent_delta: 2,
                    upstroke_velocity_scale: 0.92,
                    accent_step_boost: 8,
                    min_velocity: 26,
                    max_velocity: 108,
                },
                mute_release: MuteReleaseSpec::hand_lift_default(),
                tail_alignment: TailAlignmentPolicy::AlignToLatestStringEnd,
                overlap_protection: OverlapProtectionPolicy {
                    enable_same_pitch_guard: true,
                    enable_same_string_guard: true,
                    enable_chord_retrigger_guard: false,
                    guard_gap_ticks: 20,
                    min_note_duration_ticks: 35,
                },
                humanize: HumanizeSpec::default(),
            },
            Self::LatinAcceleratingRasgueado => StrummingSpecConfig {
                bpm_milli: 118_000,
                max_strings: 6,
                direction_mode: DirectionAlternationMode::AlternateStartDown,
                reset_alternation_per_bar: false,
                custom_pattern: Vec::new(),
                delay_curve: DelayCurveConfig {
                    spread: SpreadUnit::Milliseconds(44.0),
                    curve: DelayCurveKind::Exponential,
                    tension: 2.0,
                    upstroke_spread_scale: 0.78,
                    proportional_to_string_gap: false,
                },
                velocity_slope: VelocitySlopeConfig {
                    mode: VelocitySlopeMode::LinearDecay,
                    slope_ratio: -0.25,
                    first_string_accent_delta: 4,
                    upstroke_velocity_scale: 0.94,
                    accent_step_boost: 12,
                    min_velocity: 32,
                    max_velocity: 126,
                },
                mute_release: MuteReleaseSpec::default(),
                tail_alignment: TailAlignmentPolicy::ShiftEndWithStart,
                overlap_protection: OverlapProtectionPolicy {
                    enable_same_pitch_guard: true,
                    enable_same_string_guard: true,
                    enable_chord_retrigger_guard: false,
                    guard_gap_ticks: 16,
                    min_note_duration_ticks: 28,
                },
                humanize: HumanizeSpec::default(),
            },
            Self::BalladArpeggiatedSlow => StrummingSpecConfig {
                bpm_milli: 74_000,
                max_strings: 6,
                direction_mode: DirectionAlternationMode::AlwaysDown,
                reset_alternation_per_bar: false,
                custom_pattern: Vec::new(),
                delay_curve: DelayCurveConfig {
                    spread: SpreadUnit::Ticks(120),
                    curve: DelayCurveKind::SCurve,
                    tension: 1.6,
                    upstroke_spread_scale: 0.90,
                    proportional_to_string_gap: true,
                },
                velocity_slope: VelocitySlopeConfig {
                    mode: VelocitySlopeMode::LinearDecay,
                    slope_ratio: 0.14,
                    first_string_accent_delta: 5,
                    upstroke_velocity_scale: 0.90,
                    accent_step_boost: 8,
                    min_velocity: 22,
                    max_velocity: 110,
                },
                mute_release: MuteReleaseSpec::default(),
                tail_alignment: TailAlignmentPolicy::AlignToLatestStringEnd,
                overlap_protection: OverlapProtectionPolicy {
                    enable_same_pitch_guard: true,
                    enable_same_string_guard: true,
                    enable_chord_retrigger_guard: false,
                    guard_gap_ticks: 24,
                    min_note_duration_ticks: 40,
                },
                humanize: HumanizeSpec::default(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RegistryAuditReport {
    pub total_presets: usize,
    pub compliant_keys: BTreeSet<String>,
    pub failed_entries: BTreeMap<String, StrumSpecError>,
}

impl RegistryAuditReport {
    pub fn is_all_compliant(&self) -> bool {
        self.failed_entries.is_empty() && self.compliant_keys.len() == self.total_presets
    }
}

#[derive(Debug, Clone, Default)]
pub struct StrummingPresetRegistry {
    entries: BTreeMap<String, StrummingSpecConfig>,
}

impl StrummingPresetRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn with_factory_presets() -> Self {
        let mut registry = Self::new();
        let all_ids = [
            StrummingPresetId::AcousticFolkDownUp,
            StrummingPresetId::FunkySixteenthChuck,
            StrummingPresetId::RockPalmMutePower,
            StrummingPresetId::JazzWarmDecelerating,
            StrummingPresetId::LatinAcceleratingRasgueado,
            StrummingPresetId::BalladArpeggiatedSlow,
        ];
        for id in all_ids {
            registry
                .entries
                .insert(id.key().to_string(), id.build_config());
        }
        registry
    }

    pub fn register(
        &mut self,
        key: impl Into<String>,
        config: StrummingSpecConfig,
    ) -> Result<(), StrumSpecError> {
        let key_str = key.into();
        if key_str.trim().is_empty() {
            return Err(StrumSpecError::EmptyPresetKey);
        }
        if self.entries.contains_key(&key_str) {
            return Err(StrumSpecError::DuplicatePresetKey { key: key_str });
        }
        config.validate()?;
        self.entries.insert(key_str, config);
        Ok(())
    }

    pub fn upsert(
        &mut self,
        key: impl Into<String>,
        config: StrummingSpecConfig,
    ) -> Result<(), StrumSpecError> {
        let key_str = key.into();
        if key_str.trim().is_empty() {
            return Err(StrumSpecError::EmptyPresetKey);
        }
        config.validate()?;
        self.entries.insert(key_str, config);
        Ok(())
    }

    pub fn get(&self, key: &str) -> Result<&StrummingSpecConfig, StrumSpecError> {
        self.entries
            .get(key)
            .ok_or_else(|| StrumSpecError::PresetNotFound {
                key: key.to_string(),
            })
    }

    pub fn remove(&mut self, key: &str) -> Result<StrummingSpecConfig, StrumSpecError> {
        self.entries
            .remove(key)
            .ok_or_else(|| StrumSpecError::PresetNotFound {
                key: key.to_string(),
            })
    }

    pub fn keys(&self) -> BTreeSet<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn audit_all(&self) -> RegistryAuditReport {
        let mut compliant_keys = BTreeSet::new();
        let mut failed_entries = BTreeMap::new();
        for (key, config) in &self.entries {
            match config.validate() {
                Ok(()) => {
                    compliant_keys.insert(key.clone());
                }
                Err(err) => {
                    failed_entries.insert(key.clone(), err);
                }
            }
        }
        RegistryAuditReport {
            total_presets: self.entries.len(),
            compliant_keys,
            failed_entries,
        }
    }
}

#[cfg(test)]
mod tests;
