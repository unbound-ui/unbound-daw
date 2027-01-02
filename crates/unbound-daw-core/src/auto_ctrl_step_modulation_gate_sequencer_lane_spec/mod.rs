use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_STEP_COUNT: usize = 1;
const MAX_STEP_COUNT: usize = 64;
const MIN_FREE_RATE_HZ: f64 = 0.01;
const MAX_FREE_RATE_HZ: f64 = 64.0;
const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_GATE_RATIO: f64 = 0.0;
const MAX_GATE_RATIO: f64 = 1.0;
const MIN_SWING_RATIO: f64 = 0.0;
const MAX_SWING_RATIO: f64 = 0.75;
const MIN_BIPOLAR_VALUE: f64 = -1.0;
const MAX_BIPOLAR_VALUE: f64 = 1.0;
const MAX_TARGETS_PER_LANE: usize = 32;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepGateSequencerError {
    InvalidStepCount {
        count: usize,
    },
    StepIndexOutOfBounds {
        index: usize,
        count: usize,
    },
    NonFiniteValue {
        field: String,
    },
    ValueOutOfRange {
        field: String,
        value_text: String,
        min_text: String,
        max_text: String,
    },
    InvalidRange {
        field: String,
        min_text: String,
        max_text: String,
    },
    AllStepsSkipped,
    AllStepsMuted,
    EmptyTargetId,
    EmptyLaneId,
    DuplicateTargetId {
        target_id: String,
    },
    TargetNotFound {
        target_id: String,
    },
    TargetLimitExceeded {
        max_targets: usize,
    },
    EmptyStepList,
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidResetCycle {
        cycles: u32,
    },
    InvalidSnapshotHash {
        recorded_hex: String,
        actual_hex: String,
    },
    DivisionByZero {
        context: String,
    },
    PlaybackDirectionUnavailable {
        reason: String,
    },
    UnsupportedConfiguration {
        detail: String,
    },
}

impl fmt::Display for StepGateSequencerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStepCount { count } => {
                write!(
                    f,
                    "步进数量 {count} 无效，必须在 {MIN_STEP_COUNT} 到 {MAX_STEP_COUNT} 之间"
                )
            }
            Self::StepIndexOutOfBounds { index, count } => {
                write!(f, "步进索引 {index} 越界，当前步进总数为 {count}")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段「{field}」包含非有限数值（无穷大或非法数值）")
            }
            Self::ValueOutOfRange {
                field,
                value_text,
                min_text,
                max_text,
            } => {
                write!(
                    f,
                    "字段「{field}」的值 {value_text} 超出允许范围 [{min_text}, {max_text}]"
                )
            }
            Self::InvalidRange {
                field,
                min_text,
                max_text,
            } => {
                write!(
                    f,
                    "字段「{field}」区间非法：下界 {min_text} 大于或等于上界 {max_text}"
                )
            }
            Self::AllStepsSkipped => {
                write!(f, "所有步进均处于跳过状态，无法继续推进音序器")
            }
            Self::AllStepsMuted => {
                write!(f, "所有步进均处于静音状态，无法输出有效调制信号")
            }
            Self::EmptyTargetId => {
                write!(f, "目标参数标识不能为空")
            }
            Self::EmptyLaneId => {
                write!(f, "调制轨道标识不能为空")
            }
            Self::DuplicateTargetId { target_id } => {
                write!(f, "目标参数「{target_id}」已存在，不允许重复注册")
            }
            Self::TargetNotFound { target_id } => {
                write!(f, "未找到目标参数「{target_id}」")
            }
            Self::TargetLimitExceeded { max_targets } => {
                write!(f, "目标参数路由数量超过上限 {max_targets}")
            }
            Self::EmptyStepList => {
                write!(f, "步进列表不能为空")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号 {numerator}/{denominator} 非法")
            }
            Self::InvalidResetCycle { cycles } => {
                write!(f, "周期重置间隔 {cycles} 非法，必须大于 0")
            }
            Self::InvalidSnapshotHash {
                recorded_hex,
                actual_hex,
            } => {
                write!(
                    f,
                    "快照校验哈希不一致：目标为 {recorded_hex}，实际为 {actual_hex}"
                )
            }
            Self::DivisionByZero { context } => {
                write!(f, "计算「{context}」时发生除零错误")
            }
            Self::PlaybackDirectionUnavailable { reason } => {
                write!(f, "当前播放方向不可用：{reason}")
            }
            Self::UnsupportedConfiguration { detail } => {
                write!(f, "不支持的配置组合：{detail}")
            }
        }
    }
}

impl std::error::Error for StepGateSequencerError {}

pub type SeqResult<T> = Result<T, StepGateSequencerError>;

fn ensure_finite(value: f64, field: &str) -> SeqResult<f64> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(StepGateSequencerError::NonFiniteValue {
            field: field.to_string(),
        })
    }
}

fn ensure_range(value: f64, min: f64, max: f64, field: &str) -> SeqResult<f64> {
    let checked = ensure_finite(value, field)?;
    if checked < min || checked > max {
        Err(StepGateSequencerError::ValueOutOfRange {
            field: field.to_string(),
            value_text: format!("{checked:.6}"),
            min_text: format!("{min:.6}"),
            max_text: format!("{max:.6}"),
        })
    } else {
        Ok(checked)
    }
}

fn clamp_unit(value: f64) -> f64 {
    if !value.is_finite() {
        0.0
    } else if value < 0.0 {
        0.0
    } else if value > 1.0 {
        1.0
    } else {
        value
    }
}

fn clamp_bipolar(value: f64) -> f64 {
    if !value.is_finite() {
        0.0
    } else if value < MIN_BIPOLAR_VALUE {
        MIN_BIPOLAR_VALUE
    } else if value > MAX_BIPOLAR_VALUE {
        MAX_BIPOLAR_VALUE
    } else {
        value
    }
}

fn wrap_phase(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase.rem_euclid(1.0);
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    fnv1a_u64(hash, normalize_zero(value).to_bits())
}

fn fnv1a_str(mut hash: u64, text: &str) -> u64 {
    hash = fnv1a_u64(hash, text.len() as u64);
    for b in text.as_bytes() {
        hash = fnv1a_byte(hash, *b);
    }
    hash
}

fn fnv1a_bool(hash: u64, flag: bool) -> u64 {
    fnv1a_byte(hash, u8::from(flag))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SignalPolarity {
    Bipolar,
    UnipolarPositive,
    UnipolarInverted,
}

impl SignalPolarity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bipolar => "双极性",
            Self::UnipolarPositive => "正向单极性",
            Self::UnipolarInverted => "反向单极性",
        }
    }

    pub fn from_bipolar(self, bipolar: f64) -> f64 {
        let clamped = clamp_bipolar(bipolar);
        match self {
            Self::Bipolar => clamped,
            Self::UnipolarPositive => (clamped + 1.0) * 0.5,
            Self::UnipolarInverted => (1.0 - clamped) * 0.5,
        }
    }

    pub fn to_bipolar(self, value: f64) -> f64 {
        match self {
            Self::Bipolar => clamp_bipolar(value),
            Self::UnipolarPositive => clamp_bipolar(value * 2.0 - 1.0),
            Self::UnipolarInverted => clamp_bipolar(1.0 - value * 2.0),
        }
    }

    pub fn tag(self) -> u64 {
        match self {
            Self::Bipolar => 1,
            Self::UnipolarPositive => 2,
            Self::UnipolarInverted => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RampCurveKind {
    Hold,
    Linear,
    SmoothStep,
    Exponential,
    Logarithmic,
    Cosine,
    CubicHermite,
}

impl RampCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Hold => "阶梯保持",
            Self::Linear => "线性斜坡",
            Self::SmoothStep => "平滑阶跃",
            Self::Exponential => "指数曲线",
            Self::Logarithmic => "对数曲线",
            Self::Cosine => "余弦过渡",
            Self::CubicHermite => "三次埃尔米特",
        }
    }

    pub fn tag(self) -> u64 {
        match self {
            Self::Hold => 1,
            Self::Linear => 2,
            Self::SmoothStep => 3,
            Self::Exponential => 4,
            Self::Logarithmic => 5,
            Self::Cosine => 6,
            Self::CubicHermite => 7,
        }
    }

    pub fn shape(self, t: f64, curvature: f64) -> f64 {
        let u = clamp_unit(t);
        let k = if curvature.is_finite() {
            curvature.clamp(0.1, 8.0)
        } else {
            1.0
        };
        match self {
            Self::Hold => {
                if u >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Linear => u,
            Self::SmoothStep => u * u * (3.0 - 2.0 * u),
            Self::Exponential => u.powf(k),
            Self::Logarithmic => 1.0 - (1.0 - u).powf(k),
            Self::Cosine => 0.5 - 0.5 * (core::f64::consts::PI * u).cos(),
            Self::CubicHermite => {
                let u2 = u * u;
                let u3 = u2 * u;
                u3 * (u * (u * 6.0 - 15.0) + 10.0)
            }
        }
    }

    pub fn interpolate(self, start: f64, end: f64, t: f64, curvature: f64) -> f64 {
        let shaped = self.shape(t, curvature);
        start + (end - start) * shaped
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GateMode {
    HardCut,
    SmoothEnvelope,
    HoldToNext,
    InvertedCut,
}

impl GateMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HardCut => "硬门限切断",
            Self::SmoothEnvelope => "平滑门限包络",
            Self::HoldToNext => "保持至下一步",
            Self::InvertedCut => "反向门限切断",
        }
    }

    pub fn tag(self) -> u64 {
        match self {
            Self::HardCut => 1,
            Self::SmoothEnvelope => 2,
            Self::HoldToNext => 3,
            Self::InvertedCut => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BeatSubdivision {
    Bar4,
    Bar2,
    Bar1,
    Half,
    HalfDotted,
    HalfTriplet,
    Quarter,
    QuarterDotted,
    QuarterTriplet,
    Eighth,
    EighthDotted,
    EighthTriplet,
    Sixteenth,
    SixteenthDotted,
    SixteenthTriplet,
    ThirtySecond,
    ThirtySecondTriplet,
}

impl BeatSubdivision {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bar4 => "四小节",
            Self::Bar2 => "两小节",
            Self::Bar1 => "一小节",
            Self::Half => "二分音符",
            Self::HalfDotted => "附点二分音符",
            Self::HalfTriplet => "二分三连音",
            Self::Quarter => "四分音符",
            Self::QuarterDotted => "附点四分音符",
            Self::QuarterTriplet => "四分三连音",
            Self::Eighth => "八分音符",
            Self::EighthDotted => "附点八分音符",
            Self::EighthTriplet => "八分三连音",
            Self::Sixteenth => "十六分音符",
            Self::SixteenthDotted => "附点十六分音符",
            Self::SixteenthTriplet => "十六分三连音",
            Self::ThirtySecond => "三十二分音符",
            Self::ThirtySecondTriplet => "三十二分三连音",
        }
    }

    pub fn beats_per_step(self, beats_per_bar: f64) -> SeqResult<f64> {
        let bar = ensure_range(beats_per_bar, 1.0, 32.0, "每小节拍数")?;
        let beats = match self {
            Self::Bar4 => bar * 4.0,
            Self::Bar2 => bar * 2.0,
            Self::Bar1 => bar,
            Self::Half => 2.0,
            Self::HalfDotted => 3.0,
            Self::HalfTriplet => 4.0 / 3.0,
            Self::Quarter => 1.0,
            Self::QuarterDotted => 1.5,
            Self::QuarterTriplet => 2.0 / 3.0,
            Self::Eighth => 0.5,
            Self::EighthDotted => 0.75,
            Self::EighthTriplet => 1.0 / 3.0,
            Self::Sixteenth => 0.25,
            Self::SixteenthDotted => 0.375,
            Self::SixteenthTriplet => 1.0 / 6.0,
            Self::ThirtySecond => 0.125,
            Self::ThirtySecondTriplet => 1.0 / 12.0,
        };
        Ok(beats)
    }

    pub fn hz_at_bpm(self, bpm: f64, beats_per_bar: f64) -> SeqResult<f64> {
        let checked_bpm = ensure_range(bpm, MIN_BPM, MAX_BPM, "宿主速度BPM")?;
        let beats = self.beats_per_step(beats_per_bar)?;
        if beats <= EPSILON {
            return Err(StepGateSequencerError::DivisionByZero {
                context: "拍点分频转频率".to_string(),
            });
        }
        Ok((checked_bpm / 60.0) / beats)
    }

    pub fn tag(self) -> u64 {
        match self {
            Self::Bar4 => 1,
            Self::Bar2 => 2,
            Self::Bar1 => 3,
            Self::Half => 4,
            Self::HalfDotted => 5,
            Self::HalfTriplet => 6,
            Self::Quarter => 7,
            Self::QuarterDotted => 8,
            Self::QuarterTriplet => 9,
            Self::Eighth => 10,
            Self::EighthDotted => 11,
            Self::EighthTriplet => 12,
            Self::Sixteenth => 13,
            Self::SixteenthDotted => 14,
            Self::SixteenthTriplet => 15,
            Self::ThirtySecond => 16,
            Self::ThirtySecondTriplet => 17,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClockSyncMode {
    HostBeatSync {
        subdivision: BeatSubdivision,
        multiplier: f64,
    },
    FreeRateHz {
        rate_hz: f64,
    },
}

impl ClockSyncMode {
    pub fn validate(&self) -> SeqResult<()> {
        match self {
            Self::HostBeatSync { multiplier, .. } => {
                let _ = ensure_range(*multiplier, 0.0625, 16.0, "分频倍率")?;
                Ok(())
            }
            Self::FreeRateHz { rate_hz } => {
                let _ = ensure_range(*rate_hz, MIN_FREE_RATE_HZ, MAX_FREE_RATE_HZ, "自由速率Hz")?;
                Ok(())
            }
        }
    }

    pub fn is_synced(&self) -> bool {
        matches!(self, Self::HostBeatSync { .. })
    }

    pub fn effective_rate_hz(&self, bpm: f64, beats_per_bar: f64) -> SeqResult<f64> {
        self.validate()?;
        match self {
            Self::HostBeatSync {
                subdivision,
                multiplier,
            } => {
                let base_hz = subdivision.hz_at_bpm(bpm, beats_per_bar)?;
                Ok(base_hz * multiplier)
            }
            Self::FreeRateHz { rate_hz } => Ok(*rate_hz),
        }
    }

    pub fn effective_step_duration_sec(&self, bpm: f64, beats_per_bar: f64) -> SeqResult<f64> {
        let hz = self.effective_rate_hz(bpm, beats_per_bar)?;
        if hz <= EPSILON {
            return Err(StepGateSequencerError::DivisionByZero {
                context: "步进时长计算".to_string(),
            });
        }
        Ok(1.0 / hz)
    }

    pub fn hash_into(&self, mut hash: u64) -> u64 {
        match self {
            Self::HostBeatSync {
                subdivision,
                multiplier,
            } => {
                hash = fnv1a_u64(hash, 1);
                hash = fnv1a_u64(hash, subdivision.tag());
                fnv1a_f64(hash, *multiplier)
            }
            Self::FreeRateHz { rate_hz } => {
                hash = fnv1a_u64(hash, 2);
                fnv1a_f64(hash, *rate_hz)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhaseResetPolicy {
    ManualOnly,
    OnTransportStart,
    OnBarBoundary,
    EveryNCycles { cycles: u32 },
    OnMidiNoteTrigger,
    OnStepBoundary,
}

impl PhaseResetPolicy {
    pub fn validate(&self) -> SeqResult<()> {
        if let Self::EveryNCycles { cycles } = self
            && *cycles == 0
        {
            return Err(StepGateSequencerError::InvalidResetCycle { cycles: *cycles });
        }
        Ok(())
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ManualOnly => "仅手动重置",
            Self::OnTransportStart => "走带启动时重置",
            Self::OnBarBoundary => "小节边界重置",
            Self::EveryNCycles { .. } => "按周期次数重置",
            Self::OnMidiNoteTrigger => "音符触发时重置",
            Self::OnStepBoundary => "步进边界重置",
        }
    }

    pub fn hash_into(self, mut hash: u64) -> u64 {
        match self {
            Self::ManualOnly => fnv1a_u64(hash, 1),
            Self::OnTransportStart => fnv1a_u64(hash, 2),
            Self::OnBarBoundary => fnv1a_u64(hash, 3),
            Self::EveryNCycles { cycles } => {
                hash = fnv1a_u64(hash, 4);
                fnv1a_u64(hash, u64::from(cycles))
            }
            Self::OnMidiNoteTrigger => fnv1a_u64(hash, 5),
            Self::OnStepBoundary => fnv1a_u64(hash, 6),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlayDirection {
    Forward,
    Reverse,
    PingPong,
    PendulumInclusive,
    RandomSeeded,
    RandomNoRepeat,
}

impl PlayDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Forward => "正向循环",
            Self::Reverse => "反向循环",
            Self::PingPong => "乒乓往返",
            Self::PendulumInclusive => "含端点往返",
            Self::RandomSeeded => "固定种子随机",
            Self::RandomNoRepeat => "无连续重复随机",
        }
    }

    pub fn tag(self) -> u64 {
        match self {
            Self::Forward => 1,
            Self::Reverse => 2,
            Self::PingPong => 3,
            Self::PendulumInclusive => 4,
            Self::RandomSeeded => 5,
            Self::RandomNoRepeat => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> SeqResult<Self> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denom {
            return Err(StepGateSequencerError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn beats_per_bar(self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SwingMapper {
    pub amount: f64,
}

impl SwingMapper {
    pub fn new(amount: f64) -> SeqResult<Self> {
        let checked = ensure_range(amount, MIN_SWING_RATIO, MAX_SWING_RATIO, "摇摆偏移比例")?;
        Ok(Self { amount: checked })
    }

    pub fn neutral() -> Self {
        Self { amount: 0.0 }
    }

    pub fn split_point(&self) -> f64 {
        0.5 + self.amount * (1.0 / 3.0)
    }

    pub fn pair_phase_to_swung(&self, pair_phase: f64) -> f64 {
        let p = wrap_phase(pair_phase);
        let split = self.split_point();
        if p < split {
            (p / split) * 0.5
        } else {
            0.5 + ((p - split) / (1.0 - split)) * 0.5
        }
    }

    pub fn swung_to_pair_phase(&self, swung_phase: f64) -> f64 {
        let s = wrap_phase(swung_phase);
        let split = self.split_point();
        if s < 0.5 {
            (s / 0.5) * split
        } else {
            split + ((s - 0.5) / 0.5) * (1.0 - split)
        }
    }

    pub fn odd_step_duration_factor(&self) -> f64 {
        self.split_point() * 2.0
    }

    pub fn even_step_duration_factor(&self) -> f64 {
        (1.0 - self.split_point()) * 2.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeterministicPrng {
    state: u64,
}

impl DeterministicPrng {
    pub fn new(seed: u64) -> Self {
        let init = if seed == 0 {
            0x9e37_79b9_7f4a_7c15
        } else {
            seed
        };
        Self { state: init }
    }

    pub fn state(&self) -> u64 {
        self.state
    }

    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    pub fn next_unit(&mut self) -> f64 {
        let value = self.next_u64() >> 11;
        (value as f64) / ((1u64 << 53) as f64)
    }

    pub fn next_index(&mut self, bound: usize) -> usize {
        if bound <= 1 {
            0
        } else {
            (self.next_u64() as usize) % bound
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepCell {
    pub value: f64,
    pub gate_ratio: f64,
    pub gate_attack_ratio: f64,
    pub gate_release_ratio: f64,
    pub glide_ratio: f64,
    pub glide_curvature: f64,
    pub curve: RampCurveKind,
    pub gate_mode: GateMode,
    pub probability: f64,
    pub accent_boost: f64,
    pub tie_to_next: bool,
    pub muted: bool,
    pub skipped: bool,
}

impl Default for StepCell {
    fn default() -> Self {
        Self {
            value: 0.0,
            gate_ratio: 0.75,
            gate_attack_ratio: 0.05,
            gate_release_ratio: 0.15,
            glide_ratio: 0.0,
            glide_curvature: 1.0,
            curve: RampCurveKind::Linear,
            gate_mode: GateMode::SmoothEnvelope,
            probability: 1.0,
            accent_boost: 0.0,
            tie_to_next: false,
            muted: false,
            skipped: false,
        }
    }
}

impl StepCell {
    pub fn with_bipolar(value: f64, gate_ratio: f64) -> SeqResult<Self> {
        let mut cell = Self::default();
        cell.set_value(value)?;
        cell.set_gate_ratio(gate_ratio)?;
        Ok(cell)
    }

    pub fn set_value(&mut self, value: f64) -> SeqResult<()> {
        self.value = ensure_range(value, MIN_BIPOLAR_VALUE, MAX_BIPOLAR_VALUE, "步进调制值")?;
        Ok(())
    }

    pub fn set_gate_ratio(&mut self, gate_ratio: f64) -> SeqResult<()> {
        self.gate_ratio = ensure_range(gate_ratio, MIN_GATE_RATIO, MAX_GATE_RATIO, "门限占比")?;
        Ok(())
    }

    pub fn set_glide_ratio(&mut self, glide_ratio: f64) -> SeqResult<()> {
        self.glide_ratio = ensure_range(glide_ratio, 0.0, 1.0, "滑音斜坡占比")?;
        Ok(())
    }

    pub fn set_probability(&mut self, probability: f64) -> SeqResult<()> {
        self.probability = ensure_range(probability, 0.0, 1.0, "触发概率")?;
        Ok(())
    }

    pub fn set_accent_boost(&mut self, accent_boost: f64) -> SeqResult<()> {
        self.accent_boost = ensure_range(accent_boost, -1.0, 1.0, "重音增益")?;
        Ok(())
    }

    pub fn validate(&self) -> SeqResult<()> {
        let _ = ensure_range(
            self.value,
            MIN_BIPOLAR_VALUE,
            MAX_BIPOLAR_VALUE,
            "步进调制值",
        )?;
        let _ = ensure_range(self.gate_ratio, MIN_GATE_RATIO, MAX_GATE_RATIO, "门限占比")?;
        let _ = ensure_range(self.gate_attack_ratio, 0.0, 0.5, "门限起音占比")?;
        let _ = ensure_range(self.gate_release_ratio, 0.0, 0.5, "门限释音占比")?;
        let _ = ensure_range(self.glide_ratio, 0.0, 1.0, "滑音斜坡占比")?;
        let _ = ensure_range(self.glide_curvature, 0.1, 8.0, "滑音曲率")?;
        let _ = ensure_range(self.probability, 0.0, 1.0, "触发概率")?;
        let _ = ensure_range(self.accent_boost, -1.0, 1.0, "重音增益")?;
        Ok(())
    }

    pub fn effective_value(&self) -> f64 {
        if self.muted || self.skipped {
            0.0
        } else {
            clamp_bipolar(self.value + self.accent_boost)
        }
    }

    pub fn evaluate_gate(&self, local_phase: f64) -> f64 {
        if self.muted || self.skipped {
            return 0.0;
        }
        let p = wrap_phase(local_phase);
        if self.tie_to_next {
            return 1.0;
        }
        match self.gate_mode {
            GateMode::HoldToNext => 1.0,
            GateMode::HardCut => {
                if p < self.gate_ratio {
                    1.0
                } else {
                    0.0
                }
            }
            GateMode::InvertedCut => {
                if p >= self.gate_ratio {
                    1.0
                } else {
                    0.0
                }
            }
            GateMode::SmoothEnvelope => {
                if self.gate_ratio <= EPSILON {
                    return 0.0;
                }
                if p >= self.gate_ratio {
                    return 0.0;
                }
                let gate_pos = p / self.gate_ratio;
                let atk = self.gate_attack_ratio.clamp(0.0, 0.49);
                let rel = self.gate_release_ratio.clamp(0.0, 0.49);
                if atk > EPSILON && gate_pos < atk {
                    RampCurveKind::SmoothStep.shape(gate_pos / atk, 1.0)
                } else if rel > EPSILON && gate_pos > 1.0 - rel {
                    let tail = (1.0 - gate_pos) / rel;
                    RampCurveKind::SmoothStep.shape(tail, 1.0)
                } else {
                    1.0
                }
            }
        }
    }

    pub fn hash_into(&self, mut hash: u64) -> u64 {
        hash = fnv1a_f64(hash, self.value);
        hash = fnv1a_f64(hash, self.gate_ratio);
        hash = fnv1a_f64(hash, self.gate_attack_ratio);
        hash = fnv1a_f64(hash, self.gate_release_ratio);
        hash = fnv1a_f64(hash, self.glide_ratio);
        hash = fnv1a_f64(hash, self.glide_curvature);
        hash = fnv1a_u64(hash, self.curve.tag());
        hash = fnv1a_u64(hash, self.gate_mode.tag());
        hash = fnv1a_f64(hash, self.probability);
        hash = fnv1a_f64(hash, self.accent_boost);
        hash = fnv1a_bool(hash, self.tie_to_next);
        hash = fnv1a_bool(hash, self.muted);
        fnv1a_bool(hash, self.skipped)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlewLimiter {
    pub rise_time_ms: f64,
    pub fall_time_ms: f64,
    current_value: f64,
}

impl SlewLimiter {
    pub fn new(rise_time_ms: f64, fall_time_ms: f64) -> SeqResult<Self> {
        let rise = ensure_range(rise_time_ms, 0.0, 10_000.0, "上升平滑时间ms")?;
        let fall = ensure_range(fall_time_ms, 0.0, 10_000.0, "下降平滑时间ms")?;
        Ok(Self {
            rise_time_ms: rise,
            fall_time_ms: fall,
            current_value: 0.0,
        })
    }

    pub fn reset(&mut self, value: f64) -> SeqResult<()> {
        self.current_value =
            ensure_range(value, MIN_BIPOLAR_VALUE, MAX_BIPOLAR_VALUE, "平滑器初值")?;
        Ok(())
    }

    pub fn current(&self) -> f64 {
        self.current_value
    }

    pub fn process(&mut self, target: f64, dt_sec: f64) -> SeqResult<f64> {
        let checked_target =
            ensure_range(target, MIN_BIPOLAR_VALUE, MAX_BIPOLAR_VALUE, "平滑目标值")?;
        let checked_dt = ensure_range(dt_sec, 0.0, 60.0, "时间步长秒")?;
        if checked_dt <= EPSILON {
            return Ok(self.current_value);
        }
        let tau_ms = if checked_target >= self.current_value {
            self.rise_time_ms
        } else {
            self.fall_time_ms
        };
        if tau_ms <= EPSILON {
            self.current_value = checked_target;
            return Ok(self.current_value);
        }
        let tau_sec = tau_ms * 0.001;
        let coeff = 1.0 - (-checked_dt / tau_sec).exp();
        self.current_value += (checked_target - self.current_value) * coeff;
        self.current_value = clamp_bipolar(self.current_value);
        Ok(self.current_value)
    }

    pub fn process_max_delta(&mut self, target: f64, max_step_delta: f64) -> SeqResult<f64> {
        let checked_target =
            ensure_range(target, MIN_BIPOLAR_VALUE, MAX_BIPOLAR_VALUE, "平滑目标值")?;
        let checked_cap = ensure_range(max_step_delta, 0.0, 2.0, "最大斜率增量")?;
        let diff = checked_target - self.current_value;
        if diff.abs() <= checked_cap {
            self.current_value = checked_target;
        } else {
            self.current_value += diff.signum() * checked_cap;
        }
        self.current_value = clamp_bipolar(self.current_value);
        Ok(self.current_value)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ParameterTaper {
    Linear,
    Logarithmic,
    Exponential,
}

impl ParameterTaper {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性",
            Self::Logarithmic => "对数频率",
            Self::Exponential => "指数增益",
        }
    }

    pub fn apply(self, norm: f64) -> f64 {
        let u = clamp_unit(norm);
        match self {
            Self::Linear => u,
            Self::Logarithmic => {
                let ratio = 1000.0_f64;
                ((u * ratio.ln()).exp() - 1.0) / (ratio - 1.0)
            }
            Self::Exponential => u * u,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OverflowClampMode {
    HardClamp,
    SoftSaturate,
    Foldback,
}

impl OverflowClampMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HardClamp => "硬钳位",
            Self::SoftSaturate => "软饱和",
            Self::Foldback => "折返折叠",
        }
    }

    pub fn apply(self, value: f64, min: f64, max: f64) -> (f64, bool) {
        if value >= min && value <= max {
            return (value, false);
        }
        let span = max - min;
        if span <= EPSILON {
            return (min, true);
        }
        match self {
            Self::HardClamp => (value.clamp(min, max), true),
            Self::SoftSaturate => {
                let center = (min + max) * 0.5;
                let half = span * 0.5;
                let normalized = (value - center) / half;
                let saturated = normalized.tanh();
                (center + saturated * half, true)
            }
            Self::Foldback => {
                let cycle = span * 2.0;
                let shifted = (value - min).rem_euclid(cycle);
                let folded = if shifted <= span {
                    min + shifted
                } else {
                    max - (shifted - span)
                };
                (folded.clamp(min, max), true)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CombineMode {
    AdditiveSum,
    Average,
    MaxAbs,
    PriorityWins,
    Multiplicative,
}

impl CombineMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AdditiveSum => "增量叠加",
            Self::Average => "均值合成",
            Self::MaxAbs => "最大绝对值优先",
            Self::PriorityWins => "高优先级覆盖",
            Self::Multiplicative => "乘性缩放",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetParameterSpec {
    pub target_id: String,
    pub display_name: String,
    pub unit: String,
    pub min_value: f64,
    pub max_value: f64,
    pub default_value: f64,
    pub base_value: f64,
    pub taper: ParameterTaper,
    pub clamp_mode: OverflowClampMode,
    pub combine_mode: CombineMode,
}

impl TargetParameterSpec {
    pub fn new(
        target_id: impl Into<String>,
        display_name: impl Into<String>,
        unit: impl Into<String>,
        min_value: f64,
        max_value: f64,
        default_value: f64,
    ) -> SeqResult<Self> {
        let id = target_id.into();
        if id.trim().is_empty() {
            return Err(StepGateSequencerError::EmptyTargetId);
        }
        let min_checked = ensure_finite(min_value, "参数最小值")?;
        let max_checked = ensure_finite(max_value, "参数最大值")?;
        if min_checked >= max_checked {
            return Err(StepGateSequencerError::InvalidRange {
                field: format!("目标参数 {id}"),
                min_text: format!("{min_checked:.6}"),
                max_text: format!("{max_checked:.6}"),
            });
        }
        let def_checked = ensure_range(default_value, min_checked, max_checked, "参数默认值")?;
        Ok(Self {
            target_id: id,
            display_name: display_name.into(),
            unit: unit.into(),
            min_value: min_checked,
            max_value: max_checked,
            default_value: def_checked,
            base_value: def_checked,
            taper: ParameterTaper::Linear,
            clamp_mode: OverflowClampMode::HardClamp,
            combine_mode: CombineMode::AdditiveSum,
        })
    }

    pub fn normalized_to_physical(&self, norm: f64) -> f64 {
        let shaped = self.taper.apply(norm);
        self.min_value + (self.max_value - self.min_value) * shaped
    }

    pub fn physical_to_normalized(&self, value: f64) -> f64 {
        let span = self.max_value - self.min_value;
        if span <= EPSILON {
            0.0
        } else {
            clamp_unit((value - self.min_value) / span)
        }
    }

    pub fn set_base_value(&mut self, value: f64) -> SeqResult<()> {
        self.base_value = ensure_range(value, self.min_value, self.max_value, "参数基准值")?;
        Ok(())
    }

    pub fn apply_modulation(&self, raw_delta: f64) -> (f64, bool) {
        let span = self.max_value - self.min_value;
        let candidate = match self.combine_mode {
            CombineMode::Multiplicative => self.base_value * (1.0 + raw_delta),
            _ => self.base_value + raw_delta * span,
        };
        self.clamp_mode
            .apply(candidate, self.min_value, self.max_value)
    }

    pub fn validate(&self) -> SeqResult<()> {
        if self.target_id.trim().is_empty() {
            return Err(StepGateSequencerError::EmptyTargetId);
        }
        let min_checked = ensure_finite(self.min_value, "参数最小值")?;
        let max_checked = ensure_finite(self.max_value, "参数最大值")?;
        if min_checked >= max_checked {
            return Err(StepGateSequencerError::InvalidRange {
                field: format!("目标参数 {}", self.target_id),
                min_text: format!("{min_checked:.6}"),
                max_text: format!("{max_checked:.6}"),
            });
        }
        let _ = ensure_range(self.default_value, min_checked, max_checked, "参数默认值")?;
        let _ = ensure_range(self.base_value, min_checked, max_checked, "参数基准值")?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetMappingRoute {
    pub target_id: String,
    pub polarity: SignalPolarity,
    pub depth: f64,
    pub bias: f64,
    pub deadzone: f64,
    pub curve: RampCurveKind,
    pub curvature: f64,
    pub priority: u16,
    pub enabled: bool,
    pub apply_gate: bool,
}

impl TargetMappingRoute {
    pub fn new(target_id: impl Into<String>, depth: f64) -> SeqResult<Self> {
        let id = target_id.into();
        if id.trim().is_empty() {
            return Err(StepGateSequencerError::EmptyTargetId);
        }
        let checked_depth = ensure_range(depth, -2.0, 2.0, "映射深度")?;
        Ok(Self {
            target_id: id,
            polarity: SignalPolarity::Bipolar,
            depth: checked_depth,
            bias: 0.0,
            deadzone: 0.0,
            curve: RampCurveKind::Linear,
            curvature: 1.0,
            priority: 100,
            enabled: true,
            apply_gate: true,
        })
    }

    pub fn validate(&self) -> SeqResult<()> {
        if self.target_id.trim().is_empty() {
            return Err(StepGateSequencerError::EmptyTargetId);
        }
        let _ = ensure_range(self.depth, -2.0, 2.0, "映射深度")?;
        let _ = ensure_range(self.bias, -1.0, 1.0, "映射偏置")?;
        let _ = ensure_range(self.deadzone, 0.0, 0.5, "死区阈值")?;
        let _ = ensure_range(self.curvature, 0.1, 8.0, "映射曲率")?;
        Ok(())
    }

    pub fn map_bipolar_signal(&self, bipolar: f64, gate_level: f64) -> f64 {
        if !self.enabled {
            return 0.0;
        }
        let raw = clamp_bipolar(bipolar);
        let gated = if self.apply_gate {
            raw * clamp_unit(gate_level)
        } else {
            raw
        };
        let mag = gated.abs();
        if mag <= self.deadzone {
            return self.bias;
        }
        let rescaled = if self.deadzone > EPSILON {
            ((mag - self.deadzone) / (1.0 - self.deadzone)).clamp(0.0, 1.0)
        } else {
            mag
        };
        let curved = self.curve.shape(rescaled, self.curvature) * gated.signum();
        let polarized = self.polarity.from_bipolar(curved);
        polarized * self.depth + self.bias
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MappedTargetValue {
    pub target_id: String,
    pub normalized_delta: f64,
    pub physical_value: f64,
    pub clamped: bool,
    pub active_route_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoutingAuditReport {
    pub total_targets: usize,
    pub enabled_routes: usize,
    pub disabled_routes: usize,
    pub saturated_targets: BTreeSet<String>,
    pub conflict_targets: BTreeSet<String>,
}

impl RoutingAuditReport {
    pub fn summary_zh(&self) -> String {
        format!(
            "已注册目标 {} 个，启用路由 {} 条，停用路由 {} 条，饱和目标 {} 个，多路由冲突目标 {} 个",
            self.total_targets,
            self.enabled_routes,
            self.disabled_routes,
            self.saturated_targets.len(),
            self.conflict_targets.len()
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepGateSample {
    pub step_index: usize,
    pub next_step_index: usize,
    pub local_phase: f64,
    pub swung_phase: f64,
    pub raw_bipolar: f64,
    pub ramped_bipolar: f64,
    pub gate_level: f64,
    pub smoothed_bipolar: f64,
    pub cycle_count: u64,
    pub triggered: bool,
    pub reset_occurred: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneSnapshot {
    pub lane_id: String,
    pub step_count: usize,
    pub current_step: usize,
    pub local_phase: f64,
    pub cycle_count: u64,
    pub global_step_ticks: u64,
    pub prng_state: u64,
    pub state_hash: u64,
}

impl LaneSnapshot {
    pub fn hash_hex(&self) -> String {
        format!("{:016x}", self.state_hash)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneDiagnosticsReport {
    pub lane_id: String,
    pub step_count: usize,
    pub active_steps: usize,
    pub muted_steps: usize,
    pub skipped_steps: usize,
    pub tied_steps: usize,
    pub average_gate_ratio: f64,
    pub sync_mode_label_zh: String,
    pub direction_label_zh: String,
    pub reset_policy_label_zh: String,
    pub target_count: usize,
}

impl LaneDiagnosticsReport {
    pub fn summary_zh(&self) -> String {
        format!(
            "轨道「{}」：{} 步（有效 {}，静音 {}，跳过 {}，延音 {}），平均门限占比 {:.1}%，时钟：{}，方向：{}，重置：{}，目标数：{}",
            self.lane_id,
            self.step_count,
            self.active_steps,
            self.muted_steps,
            self.skipped_steps,
            self.tied_steps,
            self.average_gate_ratio * 100.0,
            self.sync_mode_label_zh,
            self.direction_label_zh,
            self.reset_policy_label_zh,
            self.target_count
        )
    }
}

#[derive(Debug, Clone)]
pub struct StepModulationGateLane {
    lane_id: String,
    steps: Vec<StepCell>,
    polarity: SignalPolarity,
    clock_mode: ClockSyncMode,
    time_signature: TimeSignature,
    bpm: f64,
    sample_rate_hz: f64,
    swing: SwingMapper,
    direction: PlayDirection,
    reset_policy: PhaseResetPolicy,
    phase_offset: f64,
    gate_floor_value: f64,
    slew: SlewLimiter,
    prng: DeterministicPrng,
    current_step: usize,
    previous_step: usize,
    local_phase: f64,
    cycle_count: u64,
    global_step_ticks: u64,
    ping_pong_forward: bool,
    step_triggered: bool,
    pending_reset_flag: bool,
    last_bar_index: u64,
    targets: BTreeMap<String, TargetParameterSpec>,
    routes: BTreeMap<String, Vec<TargetMappingRoute>>,
}

impl StepModulationGateLane {
    pub fn new(lane_id: impl Into<String>, step_count: usize) -> SeqResult<Self> {
        let id = lane_id.into();
        if id.trim().is_empty() {
            return Err(StepGateSequencerError::EmptyLaneId);
        }
        if !(MIN_STEP_COUNT..=MAX_STEP_COUNT).contains(&step_count) {
            return Err(StepGateSequencerError::InvalidStepCount { count: step_count });
        }
        let steps = vec![StepCell::default(); step_count];
        Ok(Self {
            lane_id: id,
            steps,
            polarity: SignalPolarity::Bipolar,
            clock_mode: ClockSyncMode::HostBeatSync {
                subdivision: BeatSubdivision::Sixteenth,
                multiplier: 1.0,
            },
            time_signature: TimeSignature::default(),
            bpm: 120.0,
            sample_rate_hz: 48_000.0,
            swing: SwingMapper::neutral(),
            direction: PlayDirection::Forward,
            reset_policy: PhaseResetPolicy::OnTransportStart,
            phase_offset: 0.0,
            gate_floor_value: 0.0,
            slew: SlewLimiter::new(2.0, 6.0)?,
            prng: DeterministicPrng::new(0x51a7_3c9d_2b11_f00d),
            current_step: 0,
            previous_step: 0,
            local_phase: 0.0,
            cycle_count: 0,
            global_step_ticks: 0,
            ping_pong_forward: true,
            step_triggered: true,
            pending_reset_flag: false,
            last_bar_index: 0,
            targets: BTreeMap::new(),
            routes: BTreeMap::new(),
        })
    }

    pub fn lane_id(&self) -> &str {
        &self.lane_id
    }

    pub fn step_count(&self) -> usize {
        self.steps.len()
    }

    pub fn current_step(&self) -> usize {
        self.current_step
    }

    pub fn local_phase(&self) -> f64 {
        self.local_phase
    }

    pub fn cycle_count(&self) -> u64 {
        self.cycle_count
    }

    pub fn polarity(&self) -> SignalPolarity {
        self.polarity
    }

    pub fn clock_mode(&self) -> ClockSyncMode {
        self.clock_mode
    }

    pub fn direction(&self) -> PlayDirection {
        self.direction
    }

    pub fn reset_policy(&self) -> PhaseResetPolicy {
        self.reset_policy
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn step(&self, index: usize) -> SeqResult<&StepCell> {
        self.steps
            .get(index)
            .ok_or(StepGateSequencerError::StepIndexOutOfBounds {
                index,
                count: self.steps.len(),
            })
    }

    pub fn step_mut(&mut self, index: usize) -> SeqResult<&mut StepCell> {
        let count = self.steps.len();
        self.steps
            .get_mut(index)
            .ok_or(StepGateSequencerError::StepIndexOutOfBounds { index, count })
    }

    pub fn set_step(&mut self, index: usize, cell: StepCell) -> SeqResult<()> {
        cell.validate()?;
        let slot = self.step_mut(index)?;
        *slot = cell;
        Ok(())
    }

    pub fn replace_steps(&mut self, new_steps: Vec<StepCell>) -> SeqResult<()> {
        if new_steps.is_empty() {
            return Err(StepGateSequencerError::EmptyStepList);
        }
        if !(MIN_STEP_COUNT..=MAX_STEP_COUNT).contains(&new_steps.len()) {
            return Err(StepGateSequencerError::InvalidStepCount {
                count: new_steps.len(),
            });
        }
        for cell in &new_steps {
            cell.validate()?;
        }
        self.steps = new_steps;
        if self.current_step >= self.steps.len() {
            self.current_step = 0;
        }
        if self.previous_step >= self.steps.len() {
            self.previous_step = self.current_step;
        }
        Ok(())
    }

    pub fn resize_steps(&mut self, new_count: usize) -> SeqResult<()> {
        if !(MIN_STEP_COUNT..=MAX_STEP_COUNT).contains(&new_count) {
            return Err(StepGateSequencerError::InvalidStepCount { count: new_count });
        }
        self.steps.resize_with(new_count, StepCell::default);
        if self.current_step >= new_count {
            self.current_step = 0;
        }
        if self.previous_step >= new_count {
            self.previous_step = self.current_step;
        }
        Ok(())
    }

    pub fn rotate_steps(&mut self, offset: isize) {
        let len = self.steps.len();
        if len <= 1 {
            return;
        }
        let shift = offset.rem_euclid(len as isize) as usize;
        if shift == 0 {
            return;
        }
        self.steps.rotate_right(shift);
    }

    pub fn set_bipolar_pattern(&mut self, values: &[f64]) -> SeqResult<()> {
        if values.is_empty() {
            return Err(StepGateSequencerError::EmptyStepList);
        }
        if values.len() != self.steps.len() {
            return Err(StepGateSequencerError::InvalidStepCount {
                count: values.len(),
            });
        }
        for v in values {
            let _ = ensure_range(*v, MIN_BIPOLAR_VALUE, MAX_BIPOLAR_VALUE, "步进模式值")?;
        }
        for (cell, v) in self.steps.iter_mut().zip(values.iter()) {
            cell.value = *v;
        }
        Ok(())
    }

    pub fn set_gate_pattern(&mut self, gates: &[f64]) -> SeqResult<()> {
        if gates.is_empty() {
            return Err(StepGateSequencerError::EmptyStepList);
        }
        if gates.len() != self.steps.len() {
            return Err(StepGateSequencerError::InvalidStepCount { count: gates.len() });
        }
        for g in gates {
            let _ = ensure_range(*g, MIN_GATE_RATIO, MAX_GATE_RATIO, "门限模式值")?;
        }
        for (cell, g) in self.steps.iter_mut().zip(gates.iter()) {
            cell.gate_ratio = *g;
        }
        Ok(())
    }

    pub fn set_polarity(&mut self, polarity: SignalPolarity) {
        self.polarity = polarity;
    }

    pub fn set_bpm(&mut self, bpm: f64) -> SeqResult<()> {
        self.bpm = ensure_range(bpm, MIN_BPM, MAX_BPM, "宿主速度BPM")?;
        Ok(())
    }

    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f64) -> SeqResult<()> {
        self.sample_rate_hz = ensure_range(
            sample_rate_hz,
            MIN_SAMPLE_RATE_HZ,
            MAX_SAMPLE_RATE_HZ,
            "采样率Hz",
        )?;
        Ok(())
    }

    pub fn set_time_signature(&mut self, time_signature: TimeSignature) -> SeqResult<()> {
        let _ = TimeSignature::new(time_signature.numerator, time_signature.denominator)?;
        self.time_signature = time_signature;
        Ok(())
    }

    pub fn set_swing(&mut self, amount: f64) -> SeqResult<()> {
        self.swing = SwingMapper::new(amount)?;
        Ok(())
    }

    pub fn set_direction(&mut self, direction: PlayDirection) {
        self.direction = direction;
    }

    pub fn set_reset_policy(&mut self, policy: PhaseResetPolicy) -> SeqResult<()> {
        policy.validate()?;
        self.reset_policy = policy;
        Ok(())
    }

    pub fn set_phase_offset(&mut self, phase_offset: f64) -> SeqResult<()> {
        let checked = ensure_finite(phase_offset, "相位偏移")?;
        self.phase_offset = wrap_phase(checked);
        Ok(())
    }

    pub fn set_gate_floor_value(&mut self, floor_value: f64) -> SeqResult<()> {
        self.gate_floor_value = ensure_range(
            floor_value,
            MIN_BIPOLAR_VALUE,
            MAX_BIPOLAR_VALUE,
            "门限关闭底值",
        )?;
        Ok(())
    }

    pub fn set_slew_times_ms(&mut self, rise_ms: f64, fall_ms: f64) -> SeqResult<()> {
        let current = self.slew.current();
        let mut next = SlewLimiter::new(rise_ms, fall_ms)?;
        next.reset(current)?;
        self.slew = next;
        Ok(())
    }

    pub fn set_seed(&mut self, seed: u64) {
        self.prng = DeterministicPrng::new(seed);
    }

    pub fn switch_clock_mode_preserve_phase(&mut self, next_mode: ClockSyncMode) -> SeqResult<f64> {
        next_mode.validate()?;
        let prev_hz = self
            .clock_mode
            .effective_rate_hz(self.bpm, self.time_signature.beats_per_bar())?;
        let next_hz = next_mode.effective_rate_hz(self.bpm, self.time_signature.beats_per_bar())?;
        self.clock_mode = next_mode;
        if prev_hz > EPSILON && next_hz > EPSILON {
            Ok(next_hz / prev_hz)
        } else {
            Ok(1.0)
        }
    }

    pub fn reset_phase(&mut self, reset_slew: bool) -> SeqResult<()> {
        let len = self.steps.len();
        self.current_step = match self.direction {
            PlayDirection::Reverse => len - 1,
            _ => 0,
        };
        self.previous_step = self.current_step;
        self.local_phase = 0.0;
        self.ping_pong_forward = true;
        self.step_triggered = true;
        self.pending_reset_flag = true;
        if reset_slew {
            let initial = self.steps[self.current_step].effective_value();
            self.slew.reset(initial)?;
        }
        Ok(())
    }

    pub fn notify_transport_start(&mut self) -> SeqResult<()> {
        if matches!(self.reset_policy, PhaseResetPolicy::OnTransportStart) {
            self.last_bar_index = 0;
            self.cycle_count = 0;
            self.reset_phase(true)?;
        }
        Ok(())
    }

    pub fn notify_midi_trigger(&mut self) -> SeqResult<()> {
        if matches!(self.reset_policy, PhaseResetPolicy::OnMidiNoteTrigger) {
            self.reset_phase(false)?;
        }
        Ok(())
    }

    pub fn sync_to_host_beat(&mut self, host_beat: f64) -> SeqResult<()> {
        let beat = ensure_finite(host_beat, "宿主拍点")?;
        if beat < 0.0 {
            return Err(StepGateSequencerError::ValueOutOfRange {
                field: "宿主拍点".to_string(),
                value_text: format!("{beat:.6}"),
                min_text: "0.000000".to_string(),
                max_text: "无穷大".to_string(),
            });
        }
        let bpb = self.time_signature.beats_per_bar();
        let current_bar = (beat / bpb).floor() as u64;
        if matches!(self.reset_policy, PhaseResetPolicy::OnBarBoundary)
            && current_bar != self.last_bar_index
        {
            self.last_bar_index = current_bar;
            self.reset_phase(false)?;
            return Ok(());
        }
        self.last_bar_index = current_bar;
        if let ClockSyncMode::HostBeatSync {
            subdivision,
            multiplier,
        } = self.clock_mode
        {
            let step_beats = subdivision.beats_per_step(bpb)? / multiplier;
            if step_beats <= EPSILON {
                return Err(StepGateSequencerError::DivisionByZero {
                    context: "宿主拍点位置同步".to_string(),
                });
            }
            let total_steps = (beat / step_beats) + self.phase_offset;
            let whole = total_steps.floor() as u64;
            let frac = total_steps - whole as f64;
            let len = self.steps.len() as u64;
            let next_idx = match self.direction {
                PlayDirection::Reverse => (len - 1) - (whole % len),
                _ => whole % len,
            } as usize;
            if next_idx != self.current_step {
                self.previous_step = self.current_step;
                self.current_step = next_idx;
                self.step_triggered = self.roll_step_trigger(next_idx);
            }
            self.local_phase = wrap_phase(frac);
            self.cycle_count = whole / len;
        }
        Ok(())
    }

    pub fn register_target(&mut self, spec: TargetParameterSpec) -> SeqResult<()> {
        spec.validate()?;
        if self.targets.contains_key(&spec.target_id) {
            return Err(StepGateSequencerError::DuplicateTargetId {
                target_id: spec.target_id,
            });
        }
        if self.targets.len() >= MAX_TARGETS_PER_LANE {
            return Err(StepGateSequencerError::TargetLimitExceeded {
                max_targets: MAX_TARGETS_PER_LANE,
            });
        }
        let id = spec.target_id.clone();
        self.targets.insert(id.clone(), spec);
        self.routes.entry(id).or_default();
        Ok(())
    }

    pub fn remove_target(&mut self, target_id: &str) -> SeqResult<TargetParameterSpec> {
        self.routes.remove(target_id);
        self.targets
            .remove(target_id)
            .ok_or_else(|| StepGateSequencerError::TargetNotFound {
                target_id: target_id.to_string(),
            })
    }

    pub fn add_route(&mut self, route: TargetMappingRoute) -> SeqResult<()> {
        route.validate()?;
        if !self.targets.contains_key(&route.target_id) {
            return Err(StepGateSequencerError::TargetNotFound {
                target_id: route.target_id,
            });
        }
        let list = self.routes.entry(route.target_id.clone()).or_default();
        list.push(route);
        Ok(())
    }

    pub fn clear_routes(&mut self, target_id: &str) -> SeqResult<usize> {
        if !self.targets.contains_key(target_id) {
            return Err(StepGateSequencerError::TargetNotFound {
                target_id: target_id.to_string(),
            });
        }
        let removed = self.routes.get_mut(target_id).map_or(0, |list| {
            let n = list.len();
            list.clear();
            n
        });
        Ok(removed)
    }

    pub fn target_spec(&self, target_id: &str) -> SeqResult<&TargetParameterSpec> {
        self.targets
            .get(target_id)
            .ok_or_else(|| StepGateSequencerError::TargetNotFound {
                target_id: target_id.to_string(),
            })
    }

    pub fn advance_seconds(&mut self, dt_sec: f64) -> SeqResult<StepGateSample> {
        let checked_dt = ensure_range(dt_sec, 0.0, 60.0, "推进时长秒")?;
        let active_count = self.active_non_skipped_count();
        if active_count == 0 {
            return Err(StepGateSequencerError::AllStepsSkipped);
        }
        let rate_hz = self
            .clock_mode
            .effective_rate_hz(self.bpm, self.time_signature.beats_per_bar())?;
        let phase_delta = checked_dt * rate_hz;
        let total = self.local_phase + phase_delta;
        let step_jumps = total.floor() as u64;
        self.local_phase = wrap_phase(total);

        for _ in 0..step_jumps {
            self.advance_one_step()?;
        }
        self.evaluate_current_sample(checked_dt)
    }

    pub fn advance_samples(&mut self, frame_count: usize) -> SeqResult<StepGateSample> {
        let dt_sec = frame_count as f64 / self.sample_rate_hz;
        self.advance_seconds(dt_sec)
    }

    pub fn evaluate_targets(&self, sample: &StepGateSample) -> Vec<MappedTargetValue> {
        let mut results = Vec::with_capacity(self.targets.len());
        for (target_id, spec) in &self.targets {
            let routes = match self.routes.get(target_id) {
                Some(list) => list,
                None => continue,
            };
            let mut active_values = Vec::new();
            let mut highest_priority = 0u16;
            let mut priority_value = 0.0;
            for route in routes {
                if !route.enabled {
                    continue;
                }
                let mapped = route.map_bipolar_signal(sample.smoothed_bipolar, sample.gate_level);
                active_values.push(mapped);
                if active_values.len() == 1 || route.priority >= highest_priority {
                    highest_priority = route.priority;
                    priority_value = mapped;
                }
            }
            let combined = if active_values.is_empty() {
                0.0
            } else {
                match spec.combine_mode {
                    CombineMode::AdditiveSum => active_values.iter().sum(),
                    CombineMode::Average => {
                        active_values.iter().sum::<f64>() / (active_values.len() as f64)
                    }
                    CombineMode::MaxAbs => active_values
                        .iter()
                        .copied()
                        .max_by(|a, b| a.abs().total_cmp(&b.abs()))
                        .unwrap_or(0.0),
                    CombineMode::PriorityWins => priority_value,
                    CombineMode::Multiplicative => {
                        active_values.iter().fold(1.0, |acc, v| acc * (1.0 + *v)) - 1.0
                    }
                }
            };
            let (physical_value, clamped) = spec.apply_modulation(combined);
            results.push(MappedTargetValue {
                target_id: target_id.clone(),
                normalized_delta: combined,
                physical_value,
                clamped,
                active_route_count: active_values.len(),
            });
        }
        results
    }

    pub fn audit_routing(&self, sample: &StepGateSample) -> RoutingAuditReport {
        let mut enabled_routes = 0usize;
        let mut disabled_routes = 0usize;
        let mut conflict_targets = BTreeSet::new();
        for (target_id, list) in &self.routes {
            let mut local_enabled = 0usize;
            for route in list {
                if route.enabled {
                    enabled_routes += 1;
                    local_enabled += 1;
                } else {
                    disabled_routes += 1;
                }
            }
            if local_enabled > 1 {
                conflict_targets.insert(target_id.clone());
            }
        }
        let evaluated = self.evaluate_targets(sample);
        let mut saturated_targets = BTreeSet::new();
        for item in evaluated {
            if item.clamped {
                saturated_targets.insert(item.target_id);
            }
        }
        RoutingAuditReport {
            total_targets: self.targets.len(),
            enabled_routes,
            disabled_routes,
            saturated_targets,
            conflict_targets,
        }
    }

    pub fn capture_snapshot(&self) -> LaneSnapshot {
        LaneSnapshot {
            lane_id: self.lane_id.clone(),
            step_count: self.steps.len(),
            current_step: self.current_step,
            local_phase: self.local_phase,
            cycle_count: self.cycle_count,
            global_step_ticks: self.global_step_ticks,
            prng_state: self.prng.state(),
            state_hash: self.compute_state_hash(),
        }
    }

    pub fn verify_snapshot(&self, snapshot: &LaneSnapshot) -> SeqResult<()> {
        let actual = self.compute_state_hash();
        if actual != snapshot.state_hash {
            return Err(StepGateSequencerError::InvalidSnapshotHash {
                recorded_hex: snapshot.hash_hex(),
                actual_hex: format!("{actual:016x}"),
            });
        }
        Ok(())
    }

    pub fn diagnostics_report(&self) -> LaneDiagnosticsReport {
        let mut active_steps = 0usize;
        let mut muted_steps = 0usize;
        let mut skipped_steps = 0usize;
        let mut tied_steps = 0usize;
        let mut gate_sum = 0.0;
        for step in &self.steps {
            if step.skipped {
                skipped_steps += 1;
            } else if step.muted {
                muted_steps += 1;
            } else {
                active_steps += 1;
                gate_sum += step.gate_ratio;
            }
            if step.tie_to_next {
                tied_steps += 1;
            }
        }
        let average_gate_ratio = if active_steps > 0 {
            gate_sum / (active_steps as f64)
        } else {
            0.0
        };
        let sync_mode_label_zh = match self.clock_mode {
            ClockSyncMode::HostBeatSync {
                subdivision,
                multiplier,
            } => format!(
                "宿主拍点同步（{} × {:.2}）",
                subdivision.label_zh(),
                multiplier
            ),
            ClockSyncMode::FreeRateHz { rate_hz } => format!("自由速率（{rate_hz:.2} Hz）"),
        };
        LaneDiagnosticsReport {
            lane_id: self.lane_id.clone(),
            step_count: self.steps.len(),
            active_steps,
            muted_steps,
            skipped_steps,
            tied_steps,
            average_gate_ratio,
            sync_mode_label_zh,
            direction_label_zh: self.direction.label_zh().to_string(),
            reset_policy_label_zh: self.reset_policy.label_zh().to_string(),
            target_count: self.targets.len(),
        }
    }

    pub fn render_block(
        &mut self,
        frame_count: usize,
        step_stride: usize,
    ) -> SeqResult<Vec<StepGateSample>> {
        let stride = step_stride.max(1);
        let mut out = Vec::new();
        let mut remaining = frame_count;
        while remaining > 0 {
            let chunk = remaining.min(stride);
            out.push(self.advance_samples(chunk)?);
            remaining -= chunk;
        }
        Ok(out)
    }

    pub fn evaluate_current_sample(&mut self, dt_sec: f64) -> SeqResult<StepGateSample> {
        let active_idx = self.current_step;
        let next_idx = self.peek_next_non_skipped(active_idx)?;
        let cell = &self.steps[active_idx];
        let next_cell = &self.steps[next_idx];

        let pair_phase = if active_idx % 2 == 0 {
            self.local_phase * 0.5
        } else {
            0.5 + self.local_phase * 0.5
        };
        let swung_pair = self.swing.pair_phase_to_swung(pair_phase);
        let swung_local = if swung_pair < 0.5 {
            swung_pair * 2.0
        } else {
            (swung_pair - 0.5) * 2.0
        };

        let raw_bipolar = if self.step_triggered {
            cell.effective_value()
        } else {
            0.0
        };
        let next_bipolar = next_cell.effective_value();

        let ramped_bipolar = if cell.glide_ratio > EPSILON {
            let glide_start = 1.0 - cell.glide_ratio;
            if swung_local >= glide_start {
                let u = (swung_local - glide_start) / cell.glide_ratio;
                cell.curve
                    .interpolate(raw_bipolar, next_bipolar, u, cell.glide_curvature)
            } else {
                raw_bipolar
            }
        } else if matches!(cell.curve, RampCurveKind::Hold) {
            raw_bipolar
        } else {
            cell.curve
                .interpolate(raw_bipolar, next_bipolar, swung_local, cell.glide_curvature)
        };

        let gate_level = if self.step_triggered {
            cell.evaluate_gate(swung_local)
        } else {
            0.0
        };

        let gated_target =
            self.gate_floor_value + (ramped_bipolar - self.gate_floor_value) * gate_level;
        let smoothed_bipolar = self.slew.process(gated_target, dt_sec)?;
        let reset_occurred = self.pending_reset_flag;
        self.pending_reset_flag = false;

        Ok(StepGateSample {
            step_index: active_idx,
            next_step_index: next_idx,
            local_phase: self.local_phase,
            swung_phase: swung_local,
            raw_bipolar,
            ramped_bipolar,
            gate_level,
            smoothed_bipolar,
            cycle_count: self.cycle_count,
            triggered: self.step_triggered,
            reset_occurred,
        })
    }

    pub fn active_non_skipped_count(&self) -> usize {
        self.steps.iter().filter(|s| !s.skipped).count()
    }

    pub fn ensure_has_audible_step(&self) -> SeqResult<()> {
        if self.active_non_skipped_count() == 0 {
            return Err(StepGateSequencerError::AllStepsSkipped);
        }
        if self.steps.iter().all(|s| s.muted || s.skipped) {
            return Err(StepGateSequencerError::AllStepsMuted);
        }
        Ok(())
    }

    pub fn normalized_output(&self, bipolar: f64) -> f64 {
        self.polarity.from_bipolar(bipolar)
    }

    fn advance_one_step(&mut self) -> SeqResult<()> {
        let candidate = self.compute_next_step_index()?;
        let wrapped_cycle = self.did_wrap_cycle(self.current_step, candidate);
        self.previous_step = self.current_step;
        self.current_step = candidate;
        self.global_step_ticks = self.global_step_ticks.saturating_add(1);
        if wrapped_cycle {
            self.cycle_count = self.cycle_count.saturating_add(1);
            if let PhaseResetPolicy::EveryNCycles { cycles } = self.reset_policy
                && cycles > 0
                && self.cycle_count.is_multiple_of(u64::from(cycles))
            {
                self.reset_phase(false)?;
                return Ok(());
            }
        }
        if matches!(self.reset_policy, PhaseResetPolicy::OnStepBoundary) {
            self.pending_reset_flag = true;
        }
        self.step_triggered = self.roll_step_trigger(self.current_step);
        Ok(())
    }

    fn roll_step_trigger(&mut self, index: usize) -> bool {
        let cell = &self.steps[index];
        if cell.skipped || cell.muted {
            return false;
        }
        if cell.probability >= 1.0 - EPSILON {
            return true;
        }
        if cell.probability <= EPSILON {
            return false;
        }
        self.prng.next_unit() <= cell.probability
    }

    fn did_wrap_cycle(&self, prev: usize, next: usize) -> bool {
        let len = self.steps.len();
        if len <= 1 {
            return true;
        }
        match self.direction {
            PlayDirection::Forward => next <= prev,
            PlayDirection::Reverse => next >= prev,
            PlayDirection::PingPong | PlayDirection::PendulumInclusive => next == 0 && prev != 0,
            PlayDirection::RandomSeeded | PlayDirection::RandomNoRepeat => {
                self.global_step_ticks > 0 && self.global_step_ticks.is_multiple_of(len as u64)
            }
        }
    }

    fn compute_next_step_index(&mut self) -> SeqResult<usize> {
        let len = self.steps.len();
        if len == 1 {
            if self.steps[0].skipped {
                return Err(StepGateSequencerError::AllStepsSkipped);
            }
            return Ok(0);
        }
        let non_skipped: Vec<usize> = self
            .steps
            .iter()
            .enumerate()
            .filter_map(|(i, s)| if !s.skipped { Some(i) } else { None })
            .collect();
        if non_skipped.is_empty() {
            return Err(StepGateSequencerError::AllStepsSkipped);
        }
        match self.direction {
            PlayDirection::Forward => {
                let mut idx = self.current_step;
                for _ in 0..len {
                    idx = (idx + 1) % len;
                    if !self.steps[idx].skipped {
                        return Ok(idx);
                    }
                }
                Err(StepGateSequencerError::AllStepsSkipped)
            }
            PlayDirection::Reverse => {
                let mut idx = self.current_step;
                for _ in 0..len {
                    idx = if idx == 0 { len - 1 } else { idx - 1 };
                    if !self.steps[idx].skipped {
                        return Ok(idx);
                    }
                }
                Err(StepGateSequencerError::AllStepsSkipped)
            }
            PlayDirection::PingPong => {
                for _ in 0..(len * 2) {
                    if self.ping_pong_forward {
                        if self.current_step + 1 >= len {
                            self.ping_pong_forward = false;
                            self.current_step = self.current_step.saturating_sub(1);
                        } else {
                            self.current_step += 1;
                        }
                    } else if self.current_step == 0 {
                        self.ping_pong_forward = true;
                        self.current_step = (self.current_step + 1).min(len - 1);
                    } else {
                        self.current_step -= 1;
                    }
                    if !self.steps[self.current_step].skipped {
                        return Ok(self.current_step);
                    }
                }
                Err(StepGateSequencerError::AllStepsSkipped)
            }
            PlayDirection::PendulumInclusive => {
                if self.ping_pong_forward {
                    if self.current_step + 1 >= len {
                        self.ping_pong_forward = false;
                        return Ok(self.current_step);
                    }
                    let mut idx = self.current_step + 1;
                    while idx < len {
                        if !self.steps[idx].skipped {
                            return Ok(idx);
                        }
                        idx += 1;
                    }
                    self.ping_pong_forward = false;
                    Ok(self.current_step)
                } else {
                    if self.current_step == 0 {
                        self.ping_pong_forward = true;
                        return Ok(0);
                    }
                    let mut idx = self.current_step;
                    while idx > 0 {
                        idx -= 1;
                        if !self.steps[idx].skipped {
                            return Ok(idx);
                        }
                    }
                    self.ping_pong_forward = true;
                    Ok(0)
                }
            }
            PlayDirection::RandomSeeded => {
                let pick = self.prng.next_index(non_skipped.len());
                Ok(non_skipped[pick])
            }
            PlayDirection::RandomNoRepeat => {
                if non_skipped.len() == 1 {
                    return Ok(non_skipped[0]);
                }
                let candidates: Vec<usize> = non_skipped
                    .into_iter()
                    .filter(|&i| i != self.current_step)
                    .collect();
                if candidates.is_empty() {
                    return Err(StepGateSequencerError::PlaybackDirectionUnavailable {
                        reason: "无其他可选非跳过步进".to_string(),
                    });
                }
                let pick = self.prng.next_index(candidates.len());
                Ok(candidates[pick])
            }
        }
    }

    fn peek_next_non_skipped(&self, from_index: usize) -> SeqResult<usize> {
        let len = self.steps.len();
        if len == 0 {
            return Err(StepGateSequencerError::EmptyStepList);
        }
        let step_dir_forward = !matches!(self.direction, PlayDirection::Reverse);
        let mut idx = from_index;
        for _ in 0..len {
            idx = if step_dir_forward {
                (idx + 1) % len
            } else if idx == 0 {
                len - 1
            } else {
                idx - 1
            };
            if !self.steps[idx].skipped {
                return Ok(idx);
            }
        }
        Err(StepGateSequencerError::AllStepsSkipped)
    }

    fn compute_state_hash(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_str(hash, &self.lane_id);
        hash = fnv1a_u64(hash, self.steps.len() as u64);
        for cell in &self.steps {
            hash = cell.hash_into(hash);
        }
        hash = fnv1a_u64(hash, self.polarity.tag());
        hash = self.clock_mode.hash_into(hash);
        hash = fnv1a_u64(hash, u64::from(self.time_signature.numerator));
        hash = fnv1a_u64(hash, u64::from(self.time_signature.denominator));
        hash = fnv1a_f64(hash, self.bpm);
        hash = fnv1a_f64(hash, self.sample_rate_hz);
        hash = fnv1a_f64(hash, self.swing.amount);
        hash = fnv1a_u64(hash, self.direction.tag());
        hash = self.reset_policy.hash_into(hash);
        hash = fnv1a_f64(hash, self.phase_offset);
        hash = fnv1a_f64(hash, self.gate_floor_value);
        hash = fnv1a_u64(hash, self.current_step as u64);
        hash = fnv1a_f64(hash, self.local_phase);
        hash = fnv1a_u64(hash, self.cycle_count);
        hash = fnv1a_u64(hash, self.global_step_ticks);
        hash = fnv1a_u64(hash, self.prng.state());
        for (id, spec) in &self.targets {
            hash = fnv1a_str(hash, id);
            hash = fnv1a_f64(hash, spec.min_value);
            hash = fnv1a_f64(hash, spec.max_value);
            hash = fnv1a_f64(hash, spec.base_value);
        }
        hash
    }
}

#[derive(Debug, Clone)]
pub struct MultiLaneRack {
    lanes: BTreeMap<String, StepModulationGateLane>,
}

impl Default for MultiLaneRack {
    fn default() -> Self {
        Self::new()
    }
}

impl MultiLaneRack {
    pub fn new() -> Self {
        Self {
            lanes: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.lanes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lanes.is_empty()
    }

    pub fn insert(&mut self, lane: StepModulationGateLane) -> SeqResult<()> {
        let id = lane.lane_id().to_string();
        if id.trim().is_empty() {
            return Err(StepGateSequencerError::EmptyLaneId);
        }
        if self.lanes.contains_key(&id) {
            return Err(StepGateSequencerError::UnsupportedConfiguration {
                detail: format!("轨道「{id}」已存在，不能重复添加"),
            });
        }
        self.lanes.insert(id, lane);
        Ok(())
    }

    pub fn get(&self, lane_id: &str) -> Option<&StepModulationGateLane> {
        self.lanes.get(lane_id)
    }

    pub fn get_mut(&mut self, lane_id: &str) -> Option<&mut StepModulationGateLane> {
        self.lanes.get_mut(lane_id)
    }

    pub fn remove(&mut self, lane_id: &str) -> Option<StepModulationGateLane> {
        self.lanes.remove(lane_id)
    }

    pub fn advance_all_seconds(
        &mut self,
        dt_sec: f64,
    ) -> SeqResult<BTreeMap<String, StepGateSample>> {
        let mut results = BTreeMap::new();
        for (id, lane) in &mut self.lanes {
            let sample = lane.advance_seconds(dt_sec)?;
            results.insert(id.clone(), sample);
        }
        Ok(results)
    }

    pub fn notify_all_transport_start(&mut self) -> SeqResult<()> {
        for lane in self.lanes.values_mut() {
            lane.notify_transport_start()?;
        }
        Ok(())
    }

    pub fn sync_all_to_host_beat(&mut self, host_beat: f64) -> SeqResult<()> {
        for lane in self.lanes.values_mut() {
            lane.sync_to_host_beat(host_beat)?;
        }
        Ok(())
    }

    pub fn summaries_zh(&self) -> Vec<String> {
        self.lanes
            .values()
            .map(|lane| lane.diagnostics_report().summary_zh())
            .collect()
    }
}

#[cfg(test)]
mod tests;
