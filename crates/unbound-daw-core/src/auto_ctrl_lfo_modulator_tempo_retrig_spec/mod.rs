use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MIN_BPM: f64 = 10.0;
const MAX_BPM: f64 = 999.0;
const MIN_SAMPLE_RATE: f64 = 8000.0;
const MAX_SAMPLE_RATE: f64 = 768000.0;
const MIN_FREE_RATE_HZ: f64 = 0.001;
const MAX_FREE_RATE_HZ: f64 = 200.0;
const MAX_STEPS: usize = 256;
const MAX_TELEMETRY_ENTRIES: usize = 512;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq)]
pub enum LfoTempoRetrigError {
    InvalidBpm { value: f64 },
    InvalidSampleRate { value: f64 },
    InvalidFreeRateHz { value: f64 },
    InvalidCustomRatio { numerator: u32, denominator: u32 },
    InvalidBarsMultiplier { value: f64 },
    InvalidTimeSignature { beats_per_bar: u32, beat_unit: u32 },
    InvalidSwingAmount { value: f64 },
    InvalidNormalizedPhase { field: &'static str, value: f64 },
    InvalidShapeParameter { field: &'static str, value: f64 },
    InvalidGainParameter { field: &'static str, value: f64 },
    InvalidTimingMs { field: &'static str, value: f64 },
    EmptyModulatorId,
    DuplicateModulatorId { id: String },
    ModulatorNotFound { id: String },
    EmptyStepSequence,
    TooManySteps { count: usize, limit: usize },
    InvalidStepValue { index: usize, value: f64 },
    NonMonotonicTimestamp { previous: u64, current: u64 },
    InvalidBeatPosition { value: f64 },
    DuplicateVoiceId { voice_id: u64 },
    VoiceNotFound { voice_id: u64 },
    InvalidFrameCount { count: usize },
    InvalidZeroCrossWaitSamples { value: u64 },
}

impl LfoTempoRetrigError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidBpm { value } => {
                format!("曲速 BPM 无效：{value}，必须在 {MIN_BPM} 到 {MAX_BPM} 之间且为有限数值")
            }
            Self::InvalidSampleRate { value } => {
                format!(
                    "采样率无效：{value}，必须在 {MIN_SAMPLE_RATE} 到 {MAX_SAMPLE_RATE} 之间且为有限数值"
                )
            }
            Self::InvalidFreeRateHz { value } => {
                format!(
                    "自由运行频率无效：{value} Hz，必须在 {MIN_FREE_RATE_HZ} 到 {MAX_FREE_RATE_HZ} 之间且为有限数值"
                )
            }
            Self::InvalidCustomRatio {
                numerator,
                denominator,
            } => {
                format!("自定义节拍比例无效：{numerator}/{denominator}，分子与分母必须大于 0")
            }
            Self::InvalidBarsMultiplier { value } => {
                format!("小节倍率无效：{value}，必须为大于 0 且不超过 256 的有限数值")
            }
            Self::InvalidTimeSignature {
                beats_per_bar,
                beat_unit,
            } => {
                format!(
                    "拍号无效：{beats_per_bar}/{beat_unit}，每小节拍数须大于 0 且拍号分母须为 2 的幂次"
                )
            }
            Self::InvalidSwingAmount { value } => {
                format!("摇摆偏移量无效：{value}，必须在 -0.5 到 0.5 之间且为有限数值")
            }
            Self::InvalidNormalizedPhase { field, value } => {
                format!("相位参数 {field} 无效：{value}，必须在 0.0 到 1.0 之间且为有限数值")
            }
            Self::InvalidShapeParameter { field, value } => {
                format!("波形塑形参数 {field} 无效：{value}，超出允许范围或非有限数值")
            }
            Self::InvalidGainParameter { field, value } => {
                format!("幅值参数 {field} 无效：{value}，超出允许范围或非有限数值")
            }
            Self::InvalidTimingMs { field, value } => {
                format!("时间参数 {field} 无效：{value} ms，必须为非负有限数值且不超过 60000 ms")
            }
            Self::EmptyModulatorId => "调制器标识不能为空或仅包含空白字符".to_string(),
            Self::DuplicateModulatorId { id } => format!("调制器标识重复：{id}"),
            Self::ModulatorNotFound { id } => format!("未找到指定调制器：{id}"),
            Self::EmptyStepSequence => "步进序列模式下步进数组不能为空".to_string(),
            Self::TooManySteps { count, limit } => {
                format!("步进数量超限：{count}，最大允许 {limit} 步")
            }
            Self::InvalidStepValue { index, value } => {
                format!("第 {index} 步数值无效：{value}，必须在 -1.0 到 1.0 之间且为有限数值")
            }
            Self::NonMonotonicTimestamp { previous, current } => {
                format!("事件采样时间戳非单调递增：上一位置 {previous}，当前位置 {current}")
            }
            Self::InvalidBeatPosition { value } => {
                format!("传输节拍位置无效：{value}，必须为非负有限数值")
            }
            Self::DuplicateVoiceId { voice_id } => {
                format!("复音声部标识已处于激活状态：{voice_id}")
            }
            Self::VoiceNotFound { voice_id } => {
                format!("未找到激活中的复音声部标识：{voice_id}")
            }
            Self::InvalidFrameCount { count } => {
                format!("批处理帧数无效：{count}，必须大于 0")
            }
            Self::InvalidZeroCrossWaitSamples { value } => {
                format!("过零点延迟等待采样数无效：{value}，必须大于 0")
            }
        }
    }
}

impl fmt::Display for LfoTempoRetrigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for LfoTempoRetrigError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    CustomRatio { numerator: u32, denominator: u32 },
}

impl NoteDivision {
    pub fn base_quarter_beats(self) -> Result<f64, LfoTempoRetrigError> {
        match self {
            Self::Whole => Ok(4.0),
            Self::Half => Ok(2.0),
            Self::Quarter => Ok(1.0),
            Self::Eighth => Ok(0.5),
            Self::Sixteenth => Ok(0.25),
            Self::ThirtySecond => Ok(0.125),
            Self::SixtyFourth => Ok(0.0625),
            Self::CustomRatio {
                numerator,
                denominator,
            } => {
                if numerator == 0 || denominator == 0 {
                    return Err(LfoTempoRetrigError::InvalidCustomRatio {
                        numerator,
                        denominator,
                    });
                }
                Ok((f64::from(numerator) / f64::from(denominator)) * 4.0)
            }
        }
    }

    fn tag_byte(self) -> u8 {
        match self {
            Self::Whole => 1,
            Self::Half => 2,
            Self::Quarter => 3,
            Self::Eighth => 4,
            Self::Sixteenth => 5,
            Self::ThirtySecond => 6,
            Self::SixtyFourth => 7,
            Self::CustomRatio { .. } => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DivisionModifier {
    Straight,
    Dotted,
    Triplet,
    DoubleDotted,
}

impl DivisionModifier {
    pub fn multiplier(self) -> f64 {
        match self {
            Self::Straight => 1.0,
            Self::Dotted => 1.5,
            Self::Triplet => 2.0 / 3.0,
            Self::DoubleDotted => 1.75,
        }
    }

    fn tag_byte(self) -> u8 {
        match self {
            Self::Straight => 1,
            Self::Dotted => 2,
            Self::Triplet => 3,
            Self::DoubleDotted => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncMode {
    FreeHz,
    TempoSynced,
    TempoLockedToTransport,
    HostBeatRatio,
}

impl SyncMode {
    pub fn is_tempo_based(self) -> bool {
        !matches!(self, Self::FreeHz)
    }

    fn tag_byte(self) -> u8 {
        match self {
            Self::FreeHz => 1,
            Self::TempoSynced => 2,
            Self::TempoLockedToTransport => 3,
            Self::HostBeatRatio => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TempoSyncSpec {
    pub division: NoteDivision,
    pub modifier: DivisionModifier,
    pub bars_multiplier: f64,
    pub beats_per_bar: u32,
    pub beat_unit: u32,
    pub swing_amount: f64,
}

impl TempoSyncSpec {
    pub fn validate(&self) -> Result<(), LfoTempoRetrigError> {
        let _ = self.division.base_quarter_beats()?;
        if !self.bars_multiplier.is_finite()
            || self.bars_multiplier <= 0.0
            || self.bars_multiplier > 256.0
        {
            return Err(LfoTempoRetrigError::InvalidBarsMultiplier {
                value: self.bars_multiplier,
            });
        }
        if self.beats_per_bar == 0
            || self.beat_unit == 0
            || !self.beat_unit.is_power_of_two()
            || self.beat_unit > 64
        {
            return Err(LfoTempoRetrigError::InvalidTimeSignature {
                beats_per_bar: self.beats_per_bar,
                beat_unit: self.beat_unit,
            });
        }
        if !self.swing_amount.is_finite() || self.swing_amount < -0.5 || self.swing_amount > 0.5 {
            return Err(LfoTempoRetrigError::InvalidSwingAmount {
                value: self.swing_amount,
            });
        }
        Ok(())
    }

    pub fn period_quarter_beats(&self) -> Result<f64, LfoTempoRetrigError> {
        self.validate()?;
        let base = self.division.base_quarter_beats()?;
        let scale = self.modifier.multiplier() * self.bars_multiplier;
        let result = base * scale;
        if !result.is_finite() || result <= 0.0 {
            return Err(LfoTempoRetrigError::InvalidBarsMultiplier {
                value: self.bars_multiplier,
            });
        }
        Ok(result)
    }

    pub fn bar_length_quarter_beats(&self) -> Result<f64, LfoTempoRetrigError> {
        self.validate()?;
        Ok(f64::from(self.beats_per_bar) * (4.0 / f64::from(self.beat_unit)))
    }
}

pub fn validate_bpm(bpm: f64) -> Result<(), LfoTempoRetrigError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        return Err(LfoTempoRetrigError::InvalidBpm { value: bpm });
    }
    Ok(())
}

pub fn validate_sample_rate(sample_rate: f64) -> Result<(), LfoTempoRetrigError> {
    if !sample_rate.is_finite() || !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&sample_rate) {
        return Err(LfoTempoRetrigError::InvalidSampleRate { value: sample_rate });
    }
    Ok(())
}

pub fn compute_period_beats(spec: &TempoSyncSpec) -> Result<f64, LfoTempoRetrigError> {
    spec.period_quarter_beats()
}

pub fn compute_synced_frequency_hz(
    bpm: f64,
    spec: &TempoSyncSpec,
) -> Result<f64, LfoTempoRetrigError> {
    validate_bpm(bpm)?;
    let period_beats = spec.period_quarter_beats()?;
    let beats_per_sec = bpm / 60.0;
    let hz = beats_per_sec / period_beats;
    if !hz.is_finite() || hz <= 0.0 {
        return Err(LfoTempoRetrigError::InvalidBpm { value: bpm });
    }
    Ok(hz)
}

pub fn compute_period_samples(
    bpm: f64,
    sample_rate: f64,
    spec: &TempoSyncSpec,
) -> Result<f64, LfoTempoRetrigError> {
    validate_sample_rate(sample_rate)?;
    let hz = compute_synced_frequency_hz(bpm, spec)?;
    Ok(sample_rate / hz)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
    SmoothRandom,
    StepSequence,
}

impl LfoWaveform {
    fn tag_byte(self) -> u8 {
        match self {
            Self::Sine => 1,
            Self::Triangle => 2,
            Self::SawUp => 3,
            Self::SawDown => 4,
            Self::Square => 5,
            Self::SampleAndHold => 6,
            Self::SmoothRandom => 7,
            Self::StepSequence => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfoPolarity {
    Bipolar,
    UnipolarPositive,
    UnipolarNegative,
}

impl LfoPolarity {
    fn tag_byte(self) -> u8 {
        match self {
            Self::Bipolar => 1,
            Self::UnipolarPositive => 2,
            Self::UnipolarNegative => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeParams {
    pub skew: f64,
    pub pulse_width: f64,
    pub curvature: f64,
    pub invert: bool,
}

impl ShapeParams {
    pub fn neutral() -> Self {
        Self {
            skew: 0.0,
            pulse_width: 0.5,
            curvature: 0.0,
            invert: false,
        }
    }

    pub fn validate(&self) -> Result<(), LfoTempoRetrigError> {
        if !self.skew.is_finite() || self.skew < -0.95 || self.skew > 0.95 {
            return Err(LfoTempoRetrigError::InvalidShapeParameter {
                field: "skew",
                value: self.skew,
            });
        }
        if !self.pulse_width.is_finite() || self.pulse_width < 0.01 || self.pulse_width > 0.99 {
            return Err(LfoTempoRetrigError::InvalidShapeParameter {
                field: "pulse_width",
                value: self.pulse_width,
            });
        }
        if !self.curvature.is_finite() || self.curvature < -1.0 || self.curvature > 1.0 {
            return Err(LfoTempoRetrigError::InvalidShapeParameter {
                field: "curvature",
                value: self.curvature,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RetrigMode {
    FreeRun,
    KeySync,
    KeySyncFirstVoiceOnly,
    TransportSync,
    BarDownbeatSync,
    LegatoCarry,
}

impl RetrigMode {
    fn tag_byte(self) -> u8 {
        match self {
            Self::FreeRun => 1,
            Self::KeySync => 2,
            Self::KeySyncFirstVoiceOnly => 3,
            Self::TransportSync => 4,
            Self::BarDownbeatSync => 5,
            Self::LegatoCarry => 6,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PhaseTransitionPolicy {
    HardSnap,
    LinearCrossfade { fade_samples: u64 },
    OnePoleSmooth { slew_ms: f64 },
    ZeroCrossDefer { max_wait_samples: u64 },
}

impl PhaseTransitionPolicy {
    pub fn validate(&self) -> Result<(), LfoTempoRetrigError> {
        match self {
            Self::HardSnap => Ok(()),
            Self::LinearCrossfade { .. } => Ok(()),
            Self::OnePoleSmooth { slew_ms } => {
                if !slew_ms.is_finite() || *slew_ms < 0.0 || *slew_ms > 60000.0 {
                    return Err(LfoTempoRetrigError::InvalidTimingMs {
                        field: "slew_ms",
                        value: *slew_ms,
                    });
                }
                Ok(())
            }
            Self::ZeroCrossDefer { max_wait_samples } => {
                if *max_wait_samples == 0 {
                    return Err(LfoTempoRetrigError::InvalidZeroCrossWaitSamples {
                        value: *max_wait_samples,
                    });
                }
                Ok(())
            }
        }
    }

    fn tag_byte(&self) -> u8 {
        match self {
            Self::HardSnap => 1,
            Self::LinearCrossfade { .. } => 2,
            Self::OnePoleSmooth { .. } => 3,
            Self::ZeroCrossDefer { .. } => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OneShotMode {
    Loop,
    OneShotHoldLast,
    OneShotReturnZero,
    PingPong,
}

impl OneShotMode {
    fn tag_byte(self) -> u8 {
        match self {
            Self::Loop => 1,
            Self::OneShotHoldLast => 2,
            Self::OneShotReturnZero => 3,
            Self::PingPong => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoModulatorConfig {
    pub id: String,
    pub sync_mode: SyncMode,
    pub free_rate_hz: f64,
    pub tempo_spec: TempoSyncSpec,
    pub waveform: LfoWaveform,
    pub polarity: LfoPolarity,
    pub shape: ShapeParams,
    pub retrig_mode: RetrigMode,
    pub transition_policy: PhaseTransitionPolicy,
    pub one_shot_mode: OneShotMode,
    pub start_phase: f64,
    pub stereo_phase_offset: f64,
    pub depth: f64,
    pub offset: f64,
    pub fade_in_ms: f64,
    pub delay_ms: f64,
    pub clamp_output: bool,
    pub step_values: Vec<f64>,
    pub sh_seed: u64,
}

impl LfoModulatorConfig {
    pub fn validate(&self) -> Result<(), LfoTempoRetrigError> {
        if self.id.trim().is_empty() {
            return Err(LfoTempoRetrigError::EmptyModulatorId);
        }
        if !self.free_rate_hz.is_finite()
            || !(MIN_FREE_RATE_HZ..=MAX_FREE_RATE_HZ).contains(&self.free_rate_hz)
        {
            return Err(LfoTempoRetrigError::InvalidFreeRateHz {
                value: self.free_rate_hz,
            });
        }
        self.tempo_spec.validate()?;
        self.shape.validate()?;
        self.transition_policy.validate()?;
        if !self.start_phase.is_finite() || !(0.0..=1.0).contains(&self.start_phase) {
            return Err(LfoTempoRetrigError::InvalidNormalizedPhase {
                field: "start_phase",
                value: self.start_phase,
            });
        }
        if !self.stereo_phase_offset.is_finite() || !(0.0..=1.0).contains(&self.stereo_phase_offset)
        {
            return Err(LfoTempoRetrigError::InvalidNormalizedPhase {
                field: "stereo_phase_offset",
                value: self.stereo_phase_offset,
            });
        }
        if !self.depth.is_finite() || !(0.0..=1.0).contains(&self.depth) {
            return Err(LfoTempoRetrigError::InvalidGainParameter {
                field: "depth",
                value: self.depth,
            });
        }
        if !self.offset.is_finite() || !(-1.0..=1.0).contains(&self.offset) {
            return Err(LfoTempoRetrigError::InvalidGainParameter {
                field: "offset",
                value: self.offset,
            });
        }
        if !self.fade_in_ms.is_finite() || self.fade_in_ms < 0.0 || self.fade_in_ms > 60000.0 {
            return Err(LfoTempoRetrigError::InvalidTimingMs {
                field: "fade_in_ms",
                value: self.fade_in_ms,
            });
        }
        if !self.delay_ms.is_finite() || self.delay_ms < 0.0 || self.delay_ms > 60000.0 {
            return Err(LfoTempoRetrigError::InvalidTimingMs {
                field: "delay_ms",
                value: self.delay_ms,
            });
        }
        if self.waveform == LfoWaveform::StepSequence && self.step_values.is_empty() {
            return Err(LfoTempoRetrigError::EmptyStepSequence);
        }
        if self.step_values.len() > MAX_STEPS {
            return Err(LfoTempoRetrigError::TooManySteps {
                count: self.step_values.len(),
                limit: MAX_STEPS,
            });
        }
        for (index, value) in self.step_values.iter().enumerate() {
            if !value.is_finite() || !(-1.0..=1.0).contains(value) {
                return Err(LfoTempoRetrigError::InvalidStepValue {
                    index,
                    value: *value,
                });
            }
        }
        Ok(())
    }
}

pub fn default_synced_sine_config(id: &str) -> LfoModulatorConfig {
    LfoModulatorConfig {
        id: id.to_string(),
        sync_mode: SyncMode::TempoSynced,
        free_rate_hz: 1.0,
        tempo_spec: TempoSyncSpec {
            division: NoteDivision::Quarter,
            modifier: DivisionModifier::Straight,
            bars_multiplier: 1.0,
            beats_per_bar: 4,
            beat_unit: 4,
            swing_amount: 0.0,
        },
        waveform: LfoWaveform::Sine,
        polarity: LfoPolarity::Bipolar,
        shape: ShapeParams::neutral(),
        retrig_mode: RetrigMode::KeySync,
        transition_policy: PhaseTransitionPolicy::HardSnap,
        one_shot_mode: OneShotMode::Loop,
        start_phase: 0.0,
        stereo_phase_offset: 0.0,
        depth: 1.0,
        offset: 0.0,
        fade_in_ms: 0.0,
        delay_ms: 0.0,
        clamp_output: true,
        step_values: Vec::new(),
        sh_seed: 0x9e3779b97f4a7c15,
    }
}

pub fn percussive_saw_duck_config(id: &str) -> LfoModulatorConfig {
    LfoModulatorConfig {
        id: id.to_string(),
        sync_mode: SyncMode::TempoLockedToTransport,
        free_rate_hz: 2.0,
        tempo_spec: TempoSyncSpec {
            division: NoteDivision::Quarter,
            modifier: DivisionModifier::Straight,
            bars_multiplier: 1.0,
            beats_per_bar: 4,
            beat_unit: 4,
            swing_amount: 0.0,
        },
        waveform: LfoWaveform::SawUp,
        polarity: LfoPolarity::UnipolarPositive,
        shape: ShapeParams {
            skew: 0.0,
            pulse_width: 0.5,
            curvature: 0.35,
            invert: false,
        },
        retrig_mode: RetrigMode::TransportSync,
        transition_policy: PhaseTransitionPolicy::LinearCrossfade { fade_samples: 64 },
        one_shot_mode: OneShotMode::Loop,
        start_phase: 0.0,
        stereo_phase_offset: 0.0,
        depth: 1.0,
        offset: 0.0,
        fade_in_ms: 0.0,
        delay_ms: 0.0,
        clamp_output: true,
        step_values: Vec::new(),
        sh_seed: 0x517cc1b727220a95,
    }
}

pub fn poly_pad_freerun_vibrato_config(id: &str) -> LfoModulatorConfig {
    LfoModulatorConfig {
        id: id.to_string(),
        sync_mode: SyncMode::FreeHz,
        free_rate_hz: 5.2,
        tempo_spec: TempoSyncSpec {
            division: NoteDivision::Eighth,
            modifier: DivisionModifier::Straight,
            bars_multiplier: 1.0,
            beats_per_bar: 4,
            beat_unit: 4,
            swing_amount: 0.0,
        },
        waveform: LfoWaveform::Sine,
        polarity: LfoPolarity::Bipolar,
        shape: ShapeParams::neutral(),
        retrig_mode: RetrigMode::FreeRun,
        transition_policy: PhaseTransitionPolicy::OnePoleSmooth { slew_ms: 8.0 },
        one_shot_mode: OneShotMode::Loop,
        start_phase: 0.0,
        stereo_phase_offset: 0.25,
        depth: 0.6,
        offset: 0.0,
        fade_in_ms: 250.0,
        delay_ms: 120.0,
        clamp_output: true,
        step_values: Vec::new(),
        sh_seed: 0x243f6a8885a308d3,
    }
}

pub fn acid_step_filter_config(id: &str) -> LfoModulatorConfig {
    LfoModulatorConfig {
        id: id.to_string(),
        sync_mode: SyncMode::TempoSynced,
        free_rate_hz: 4.0,
        tempo_spec: TempoSyncSpec {
            division: NoteDivision::Quarter,
            modifier: DivisionModifier::Straight,
            bars_multiplier: 1.0,
            beats_per_bar: 4,
            beat_unit: 4,
            swing_amount: 0.12,
        },
        waveform: LfoWaveform::StepSequence,
        polarity: LfoPolarity::UnipolarPositive,
        shape: ShapeParams::neutral(),
        retrig_mode: RetrigMode::KeySyncFirstVoiceOnly,
        transition_policy: PhaseTransitionPolicy::HardSnap,
        one_shot_mode: OneShotMode::Loop,
        start_phase: 0.0,
        stereo_phase_offset: 0.0,
        depth: 1.0,
        offset: 0.0,
        fade_in_ms: 0.0,
        delay_ms: 0.0,
        clamp_output: true,
        step_values: vec![1.0, -0.5, 0.25, -1.0, 0.75, 0.0, 0.5, -0.25],
        sh_seed: 0x13198a2e03707344,
    }
}

pub fn transport_locked_autopan_config(id: &str) -> LfoModulatorConfig {
    LfoModulatorConfig {
        id: id.to_string(),
        sync_mode: SyncMode::TempoLockedToTransport,
        free_rate_hz: 0.5,
        tempo_spec: TempoSyncSpec {
            division: NoteDivision::Whole,
            modifier: DivisionModifier::Straight,
            bars_multiplier: 1.0,
            beats_per_bar: 4,
            beat_unit: 4,
            swing_amount: 0.0,
        },
        waveform: LfoWaveform::Triangle,
        polarity: LfoPolarity::Bipolar,
        shape: ShapeParams::neutral(),
        retrig_mode: RetrigMode::BarDownbeatSync,
        transition_policy: PhaseTransitionPolicy::ZeroCrossDefer {
            max_wait_samples: 2048,
        },
        one_shot_mode: OneShotMode::Loop,
        start_phase: 0.0,
        stereo_phase_offset: 0.5,
        depth: 0.85,
        offset: 0.0,
        fade_in_ms: 0.0,
        delay_ms: 0.0,
        clamp_output: true,
        step_values: Vec::new(),
        sh_seed: 0xa4093822299f31d0,
    }
}

pub fn wrap_phase(phase: f64) -> f64 {
    let wrapped = phase.rem_euclid(1.0);
    if wrapped >= 1.0 || !wrapped.is_finite() {
        0.0
    } else {
        wrapped
    }
}

fn apply_skew(phase: f64, skew: f64) -> f64 {
    let p = wrap_phase(phase);
    let pivot = (0.5 + skew * 0.49).clamp(0.01, 0.99);
    if p < pivot {
        0.5 * (p / pivot)
    } else {
        0.5 + 0.5 * ((p - pivot) / (1.0 - pivot))
    }
}

fn apply_curvature(value: f64, curvature: f64) -> f64 {
    if curvature.abs() < 1.0e-9 {
        return value;
    }
    let sign = if value < 0.0 { -1.0 } else { 1.0 };
    let mag = value.abs().clamp(0.0, 1.0);
    let exponent = if curvature > 0.0 {
        1.0 + curvature * 2.5
    } else {
        1.0 / (1.0 - curvature * 2.5)
    };
    sign * mag.powf(exponent)
}

fn apply_swing(phase: f64, swing_amount: f64) -> f64 {
    if swing_amount.abs() < 1.0e-9 {
        return wrap_phase(phase);
    }
    let p = wrap_phase(phase);
    let midpoint = (0.5 + swing_amount * 0.35).clamp(0.15, 0.85);
    if p < 0.5 {
        p * (midpoint / 0.5)
    } else {
        midpoint + (p - 0.5) * ((1.0 - midpoint) / 0.5)
    }
}

pub fn evaluate_waveform(
    waveform: LfoWaveform,
    phase_01: f64,
    shape: &ShapeParams,
    step_values: &[f64],
    sh_current: f64,
    sh_previous: f64,
) -> f64 {
    let skewed = apply_skew(phase_01, shape.skew);
    let raw = match waveform {
        LfoWaveform::Sine => (skewed * 2.0 * PI).sin(),
        LfoWaveform::Triangle => {
            if skewed < 0.25 {
                skewed * 4.0
            } else if skewed < 0.75 {
                2.0 - skewed * 4.0
            } else {
                skewed * 4.0 - 4.0
            }
        }
        LfoWaveform::SawUp => skewed * 2.0 - 1.0,
        LfoWaveform::SawDown => 1.0 - skewed * 2.0,
        LfoWaveform::Square => {
            if skewed < shape.pulse_width {
                1.0
            } else {
                -1.0
            }
        }
        LfoWaveform::SampleAndHold => sh_current.clamp(-1.0, 1.0),
        LfoWaveform::SmoothRandom => {
            let t = 0.5 - 0.5 * (skewed * PI).cos();
            (sh_previous + (sh_current - sh_previous) * t).clamp(-1.0, 1.0)
        }
        LfoWaveform::StepSequence => {
            if step_values.is_empty() {
                0.0
            } else {
                let raw_index = (skewed * step_values.len() as f64).floor() as usize;
                let index = raw_index.min(step_values.len() - 1);
                step_values[index].clamp(-1.0, 1.0)
            }
        }
    };
    let curved = apply_curvature(raw, shape.curvature);
    if shape.invert { -curved } else { curved }
}

pub fn apply_polarity(
    raw_bipolar: f64,
    polarity: LfoPolarity,
    depth: f64,
    offset: f64,
    clamp_output: bool,
) -> f64 {
    let shaped = match polarity {
        LfoPolarity::Bipolar => raw_bipolar * depth + offset,
        LfoPolarity::UnipolarPositive => ((raw_bipolar + 1.0) * 0.5) * depth + offset,
        LfoPolarity::UnipolarNegative => ((raw_bipolar - 1.0) * 0.5) * depth + offset,
    };
    if !clamp_output {
        return shaped;
    }
    match polarity {
        LfoPolarity::Bipolar => shaped.clamp(-1.0, 1.0),
        LfoPolarity::UnipolarPositive => shaped.clamp(0.0, 1.0),
        LfoPolarity::UnipolarNegative => shaped.clamp(-1.0, 0.0),
    }
}

fn next_random_bipolar(state: &mut u64) -> f64 {
    let mut x = *state;
    if x == 0 {
        x = 0x9e3779b97f4a7c15;
    }
    x = x.wrapping_add(0x9e3779b97f4a7c15);
    *state = x;
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^= z >> 31;
    let unit = (z >> 11) as f64 / ((1u64 << 53) as f64);
    unit * 2.0 - 1.0
}

fn fnv_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for b in bytes {
        *hash ^= u64::from(*b);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

fn fnv_update_u64(hash: &mut u64, value: u64) {
    fnv_update_bytes(hash, &value.to_le_bytes());
}

fn fnv_update_f64(hash: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv_update_u64(hash, normalized.to_bits());
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetrigReason {
    NoteOnKeySync,
    NoteOnFirstVoice,
    TransportSeek,
    BarDownbeat,
    IgnoredFreeRun,
    IgnoredLegatoCarry,
    IgnoredAlreadyVoiced,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetrigDecision {
    pub triggered: bool,
    pub deferred: bool,
    pub reason: RetrigReason,
    pub previous_phase: f64,
    pub target_phase: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetrigTelemetryEntry {
    pub sample_position: u64,
    pub reason: RetrigReason,
    pub previous_phase: f64,
    pub target_phase: f64,
    pub deferred: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoPhaseSample {
    pub sample_position: u64,
    pub phase_left: f64,
    pub phase_right: f64,
    pub cycle_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoStereoFrame {
    pub sample_position: u64,
    pub phase_left: f64,
    pub phase_right: f64,
    pub left: f64,
    pub right: f64,
    pub cycle_count: u64,
    pub one_shot_finished: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoAuditReport {
    pub id: String,
    pub valid: bool,
    pub effective_rate_hz: f64,
    pub phase_in_bounds: bool,
    pub outputs_finite: bool,
    pub active_voice_count: usize,
    pub retrig_count: u64,
    pub cycle_count: u64,
    pub deferred_reset_pending: bool,
    pub fingerprint: u64,
    pub warnings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoSnapshot {
    pub id: String,
    pub sample_position: u64,
    pub phase: f64,
    pub left: f64,
    pub right: f64,
    pub cycle_count: u64,
    pub retrig_count: u64,
    pub active_voice_count: usize,
    pub one_shot_finished: bool,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoSnapshotDiff {
    pub id: String,
    pub phase_delta: f64,
    pub left_delta: f64,
    pub right_delta: f64,
    pub cycle_delta: i128,
    pub retrig_delta: i128,
    pub fingerprint_changed: bool,
}

#[derive(Debug, Clone, Copy)]
struct FadeTransitionState {
    active: bool,
    from_left: f64,
    from_right: f64,
    progress_samples: u64,
    total_samples: u64,
}

impl FadeTransitionState {
    fn inactive() -> Self {
        Self {
            active: false,
            from_left: 0.0,
            from_right: 0.0,
            progress_samples: 0,
            total_samples: 0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LfoModulatorEngine {
    config: LfoModulatorConfig,
    sample_rate: f64,
    phase: f64,
    direction: i8,
    cycle_count: u64,
    active_voices: BTreeSet<u64>,
    current_sample: u64,
    last_event_sample: u64,
    has_event_sample: bool,
    last_transport_beat: f64,
    last_output_left: f64,
    last_output_right: f64,
    last_raw_left: f64,
    one_shot_finished: bool,
    fade_state: FadeTransitionState,
    smooth_active: bool,
    smooth_left: f64,
    smooth_right: f64,
    delay_remaining_samples: u64,
    fade_in_progress_samples: u64,
    deferred_reset_pending: bool,
    deferred_wait_remaining: u64,
    retrig_count: u64,
    sh_rng_state: u64,
    sh_current_value: f64,
    sh_previous_value: f64,
    telemetry_history: Vec<RetrigTelemetryEntry>,
}

impl LfoModulatorEngine {
    pub fn new(config: LfoModulatorConfig, sample_rate: f64) -> Result<Self, LfoTempoRetrigError> {
        config.validate()?;
        validate_sample_rate(sample_rate)?;
        let mut rng_state = config.sh_seed;
        let initial_prev = next_random_bipolar(&mut rng_state);
        let initial_curr = next_random_bipolar(&mut rng_state);
        let start_phase = wrap_phase(config.start_phase);
        let delay_samples = ((config.delay_ms * 0.001) * sample_rate).round().max(0.0) as u64;
        Ok(Self {
            config,
            sample_rate,
            phase: start_phase,
            direction: 1,
            cycle_count: 0,
            active_voices: BTreeSet::new(),
            current_sample: 0,
            last_event_sample: 0,
            has_event_sample: false,
            last_transport_beat: 0.0,
            last_output_left: 0.0,
            last_output_right: 0.0,
            last_raw_left: 0.0,
            one_shot_finished: false,
            fade_state: FadeTransitionState::inactive(),
            smooth_active: false,
            smooth_left: 0.0,
            smooth_right: 0.0,
            delay_remaining_samples: delay_samples,
            fade_in_progress_samples: 0,
            deferred_reset_pending: false,
            deferred_wait_remaining: 0,
            retrig_count: 0,
            sh_rng_state: rng_state,
            sh_current_value: initial_curr,
            sh_previous_value: initial_prev,
            telemetry_history: Vec::new(),
        })
    }

    pub fn config(&self) -> &LfoModulatorConfig {
        &self.config
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn phase(&self) -> f64 {
        self.phase
    }

    pub fn cycle_count(&self) -> u64 {
        self.cycle_count
    }

    pub fn retrig_count(&self) -> u64 {
        self.retrig_count
    }

    pub fn active_voice_count(&self) -> usize {
        self.active_voices.len()
    }

    pub fn one_shot_finished(&self) -> bool {
        self.one_shot_finished
    }

    pub fn deferred_reset_pending(&self) -> bool {
        self.deferred_reset_pending
    }

    pub fn telemetry_history(&self) -> &[RetrigTelemetryEntry] {
        &self.telemetry_history
    }

    pub fn effective_rate_hz(&self, bpm: f64) -> Result<f64, LfoTempoRetrigError> {
        validate_bpm(bpm)?;
        match self.config.sync_mode {
            SyncMode::FreeHz => Ok(self.config.free_rate_hz),
            SyncMode::TempoSynced | SyncMode::TempoLockedToTransport | SyncMode::HostBeatRatio => {
                compute_synced_frequency_hz(bpm, &self.config.tempo_spec)
            }
        }
    }

    fn record_event_timestamp(&mut self, sample_position: u64) -> Result<(), LfoTempoRetrigError> {
        if self.has_event_sample && sample_position < self.last_event_sample {
            return Err(LfoTempoRetrigError::NonMonotonicTimestamp {
                previous: self.last_event_sample,
                current: sample_position,
            });
        }
        self.has_event_sample = true;
        self.last_event_sample = sample_position;
        self.current_sample = sample_position;
        Ok(())
    }

    fn push_telemetry(&mut self, entry: RetrigTelemetryEntry) {
        if self.telemetry_history.len() >= MAX_TELEMETRY_ENTRIES {
            let overflow = self.telemetry_history.len() + 1 - MAX_TELEMETRY_ENTRIES;
            self.telemetry_history.drain(0..overflow);
        }
        self.telemetry_history.push(entry);
    }

    fn trigger_phase_reset(
        &mut self,
        target_phase: f64,
        sample_position: u64,
        reason: RetrigReason,
    ) -> RetrigDecision {
        let previous_phase = self.phase;
        let wrapped_target = wrap_phase(target_phase);
        self.delay_remaining_samples = ((self.config.delay_ms * 0.001) * self.sample_rate)
            .round()
            .max(0.0) as u64;
        self.fade_in_progress_samples = 0;
        self.one_shot_finished = false;
        self.direction = 1;

        match self.config.transition_policy {
            PhaseTransitionPolicy::HardSnap => {
                self.phase = wrapped_target;
                self.fade_state = FadeTransitionState::inactive();
                self.smooth_active = false;
                self.deferred_reset_pending = false;
                self.deferred_wait_remaining = 0;
                self.retrig_count = self.retrig_count.saturating_add(1);
                self.push_telemetry(RetrigTelemetryEntry {
                    sample_position,
                    reason,
                    previous_phase,
                    target_phase: wrapped_target,
                    deferred: false,
                });
                RetrigDecision {
                    triggered: true,
                    deferred: false,
                    reason,
                    previous_phase,
                    target_phase: wrapped_target,
                }
            }
            PhaseTransitionPolicy::LinearCrossfade { fade_samples } => {
                self.fade_state = FadeTransitionState {
                    active: fade_samples > 0,
                    from_left: self.last_output_left,
                    from_right: self.last_output_right,
                    progress_samples: 0,
                    total_samples: fade_samples,
                };
                self.smooth_active = false;
                self.phase = wrapped_target;
                self.deferred_reset_pending = false;
                self.deferred_wait_remaining = 0;
                self.retrig_count = self.retrig_count.saturating_add(1);
                self.push_telemetry(RetrigTelemetryEntry {
                    sample_position,
                    reason,
                    previous_phase,
                    target_phase: wrapped_target,
                    deferred: false,
                });
                RetrigDecision {
                    triggered: true,
                    deferred: false,
                    reason,
                    previous_phase,
                    target_phase: wrapped_target,
                }
            }
            PhaseTransitionPolicy::OnePoleSmooth { .. } => {
                self.smooth_active = true;
                self.smooth_left = self.last_output_left;
                self.smooth_right = self.last_output_right;
                self.fade_state = FadeTransitionState::inactive();
                self.phase = wrapped_target;
                self.deferred_reset_pending = false;
                self.deferred_wait_remaining = 0;
                self.retrig_count = self.retrig_count.saturating_add(1);
                self.push_telemetry(RetrigTelemetryEntry {
                    sample_position,
                    reason,
                    previous_phase,
                    target_phase: wrapped_target,
                    deferred: false,
                });
                RetrigDecision {
                    triggered: true,
                    deferred: false,
                    reason,
                    previous_phase,
                    target_phase: wrapped_target,
                }
            }
            PhaseTransitionPolicy::ZeroCrossDefer { max_wait_samples } => {
                self.deferred_reset_pending = true;
                self.deferred_wait_remaining = max_wait_samples;
                self.push_telemetry(RetrigTelemetryEntry {
                    sample_position,
                    reason,
                    previous_phase,
                    target_phase: wrapped_target,
                    deferred: true,
                });
                RetrigDecision {
                    triggered: false,
                    deferred: true,
                    reason,
                    previous_phase,
                    target_phase: wrapped_target,
                }
            }
        }
    }

    pub fn apply_transport_seek(
        &mut self,
        beat_position: f64,
        sample_position: u64,
        bpm: f64,
    ) -> Result<LfoPhaseSample, LfoTempoRetrigError> {
        validate_bpm(bpm)?;
        if !beat_position.is_finite() || beat_position < 0.0 {
            return Err(LfoTempoRetrigError::InvalidBeatPosition {
                value: beat_position,
            });
        }
        self.record_event_timestamp(sample_position)?;
        self.last_transport_beat = beat_position;
        if self.config.sync_mode.is_tempo_based() {
            let period_beats = self.config.tempo_spec.period_quarter_beats()?;
            let aligned_phase = wrap_phase(beat_position / period_beats + self.config.start_phase);
            let _ = self.trigger_phase_reset(
                aligned_phase,
                sample_position,
                RetrigReason::TransportSeek,
            );
        } else {
            let seconds = beat_position * 60.0 / bpm;
            let aligned_phase =
                wrap_phase(seconds * self.config.free_rate_hz + self.config.start_phase);
            let _ = self.trigger_phase_reset(
                aligned_phase,
                sample_position,
                RetrigReason::TransportSeek,
            );
        }
        let phase_right = wrap_phase(self.phase + self.config.stereo_phase_offset);
        Ok(LfoPhaseSample {
            sample_position: self.current_sample,
            phase_left: self.phase,
            phase_right,
            cycle_count: self.cycle_count,
        })
    }

    pub fn handle_note_on(
        &mut self,
        voice_id: u64,
        sample_position: u64,
        bpm: f64,
    ) -> Result<RetrigDecision, LfoTempoRetrigError> {
        validate_bpm(bpm)?;
        if self.active_voices.contains(&voice_id) {
            return Err(LfoTempoRetrigError::DuplicateVoiceId { voice_id });
        }
        self.record_event_timestamp(sample_position)?;
        let was_empty = self.active_voices.is_empty();
        self.active_voices.insert(voice_id);

        match self.config.retrig_mode {
            RetrigMode::FreeRun => Ok(RetrigDecision {
                triggered: false,
                deferred: false,
                reason: RetrigReason::IgnoredFreeRun,
                previous_phase: self.phase,
                target_phase: self.phase,
            }),
            RetrigMode::KeySync => Ok(self.trigger_phase_reset(
                self.config.start_phase,
                sample_position,
                RetrigReason::NoteOnKeySync,
            )),
            RetrigMode::KeySyncFirstVoiceOnly => {
                if was_empty {
                    Ok(self.trigger_phase_reset(
                        self.config.start_phase,
                        sample_position,
                        RetrigReason::NoteOnFirstVoice,
                    ))
                } else {
                    Ok(RetrigDecision {
                        triggered: false,
                        deferred: false,
                        reason: RetrigReason::IgnoredAlreadyVoiced,
                        previous_phase: self.phase,
                        target_phase: self.phase,
                    })
                }
            }
            RetrigMode::LegatoCarry => {
                if was_empty {
                    Ok(self.trigger_phase_reset(
                        self.config.start_phase,
                        sample_position,
                        RetrigReason::NoteOnFirstVoice,
                    ))
                } else {
                    Ok(RetrigDecision {
                        triggered: false,
                        deferred: false,
                        reason: RetrigReason::IgnoredLegatoCarry,
                        previous_phase: self.phase,
                        target_phase: self.phase,
                    })
                }
            }
            RetrigMode::TransportSync => {
                let period_beats = self.config.tempo_spec.period_quarter_beats()?;
                let target =
                    wrap_phase(self.last_transport_beat / period_beats + self.config.start_phase);
                Ok(self.trigger_phase_reset(target, sample_position, RetrigReason::TransportSeek))
            }
            RetrigMode::BarDownbeatSync => {
                let bar_beats = self.config.tempo_spec.bar_length_quarter_beats()?;
                let pos_in_bar = self.last_transport_beat.rem_euclid(bar_beats);
                let period_beats = self.config.tempo_spec.period_quarter_beats()?;
                let target = wrap_phase(pos_in_bar / period_beats + self.config.start_phase);
                Ok(self.trigger_phase_reset(target, sample_position, RetrigReason::BarDownbeat))
            }
        }
    }

    pub fn handle_note_off(&mut self, voice_id: u64) -> Result<(), LfoTempoRetrigError> {
        if !self.active_voices.remove(&voice_id) {
            return Err(LfoTempoRetrigError::VoiceNotFound { voice_id });
        }
        Ok(())
    }

    pub fn handle_bar_downbeat(
        &mut self,
        sample_position: u64,
        bpm: f64,
    ) -> Result<RetrigDecision, LfoTempoRetrigError> {
        validate_bpm(bpm)?;
        self.record_event_timestamp(sample_position)?;
        if matches!(
            self.config.retrig_mode,
            RetrigMode::BarDownbeatSync | RetrigMode::TransportSync
        ) {
            Ok(self.trigger_phase_reset(
                self.config.start_phase,
                sample_position,
                RetrigReason::BarDownbeat,
            ))
        } else {
            Ok(RetrigDecision {
                triggered: false,
                deferred: false,
                reason: RetrigReason::IgnoredFreeRun,
                previous_phase: self.phase,
                target_phase: self.phase,
            })
        }
    }

    fn advance_sh_values(&mut self) {
        self.sh_previous_value = self.sh_current_value;
        self.sh_current_value = next_random_bipolar(&mut self.sh_rng_state);
    }

    fn evaluate_envelope_gain(&mut self) -> f64 {
        if self.delay_remaining_samples > 0 {
            self.delay_remaining_samples -= 1;
            return 0.0;
        }
        if self.config.fade_in_ms <= 0.0 {
            return 1.0;
        }
        let fade_in_samples = ((self.config.fade_in_ms * 0.001) * self.sample_rate)
            .round()
            .max(1.0) as u64;
        if self.fade_in_progress_samples >= fade_in_samples {
            1.0
        } else {
            let gain = self.fade_in_progress_samples as f64 / fade_in_samples as f64;
            self.fade_in_progress_samples += 1;
            gain
        }
    }

    pub fn process_sample(&mut self, bpm: f64) -> Result<LfoStereoFrame, LfoTempoRetrigError> {
        let rate_hz = self.effective_rate_hz(bpm)?;
        let phase_inc = rate_hz / self.sample_rate;
        let phase_left = apply_swing(self.phase, self.config.tempo_spec.swing_amount);
        let phase_right = wrap_phase(phase_left + self.config.stereo_phase_offset);

        let (raw_left, raw_right) = if self.one_shot_finished {
            match self.config.one_shot_mode {
                OneShotMode::OneShotReturnZero => (0.0, 0.0),
                OneShotMode::OneShotHoldLast => (self.last_raw_left, self.last_raw_left),
                OneShotMode::Loop | OneShotMode::PingPong => (
                    evaluate_waveform(
                        self.config.waveform,
                        phase_left,
                        &self.config.shape,
                        &self.config.step_values,
                        self.sh_current_value,
                        self.sh_previous_value,
                    ),
                    evaluate_waveform(
                        self.config.waveform,
                        phase_right,
                        &self.config.shape,
                        &self.config.step_values,
                        self.sh_current_value,
                        self.sh_previous_value,
                    ),
                ),
            }
        } else {
            let l = evaluate_waveform(
                self.config.waveform,
                phase_left,
                &self.config.shape,
                &self.config.step_values,
                self.sh_current_value,
                self.sh_previous_value,
            );
            let r = evaluate_waveform(
                self.config.waveform,
                phase_right,
                &self.config.shape,
                &self.config.step_values,
                self.sh_current_value,
                self.sh_previous_value,
            );
            (l, r)
        };

        if self.deferred_reset_pending {
            let crossed_zero =
                (self.last_raw_left <= 0.0 && raw_left >= 0.0) || self.deferred_wait_remaining <= 1;
            if crossed_zero {
                self.phase = wrap_phase(self.config.start_phase);
                self.deferred_reset_pending = false;
                self.deferred_wait_remaining = 0;
                self.retrig_count = self.retrig_count.saturating_add(1);
            } else {
                self.deferred_wait_remaining -= 1;
            }
        }

        let env_gain = self.evaluate_envelope_gain();
        let target_left = apply_polarity(
            raw_left * env_gain,
            self.config.polarity,
            self.config.depth,
            self.config.offset,
            self.config.clamp_output,
        );
        let target_right = apply_polarity(
            raw_right * env_gain,
            self.config.polarity,
            self.config.depth,
            self.config.offset,
            self.config.clamp_output,
        );

        let (out_left, out_right) = if self.fade_state.active && self.fade_state.total_samples > 0 {
            let mix = (self.fade_state.progress_samples as f64
                / self.fade_state.total_samples as f64)
                .clamp(0.0, 1.0);
            let blended_l = self.fade_state.from_left * (1.0 - mix) + target_left * mix;
            let blended_r = self.fade_state.from_right * (1.0 - mix) + target_right * mix;
            self.fade_state.progress_samples += 1;
            if self.fade_state.progress_samples >= self.fade_state.total_samples {
                self.fade_state.active = false;
            }
            (blended_l, blended_r)
        } else if self.smooth_active {
            let slew_ms = match self.config.transition_policy {
                PhaseTransitionPolicy::OnePoleSmooth { slew_ms } => slew_ms,
                _ => 0.0,
            };
            if slew_ms <= 0.0 {
                self.smooth_active = false;
                (target_left, target_right)
            } else {
                let tau_samples = (slew_ms * 0.001) * self.sample_rate;
                let coeff = 1.0 - (-1.0 / tau_samples.max(1.0)).exp();
                self.smooth_left += (target_left - self.smooth_left) * coeff;
                self.smooth_right += (target_right - self.smooth_right) * coeff;
                if (target_left - self.smooth_left).abs() < 1.0e-5
                    && (target_right - self.smooth_right).abs() < 1.0e-5
                {
                    self.smooth_active = false;
                }
                (self.smooth_left, self.smooth_right)
            }
        } else {
            (target_left, target_right)
        };

        self.last_raw_left = raw_left;
        self.last_output_left = out_left;
        self.last_output_right = out_right;

        let frame = LfoStereoFrame {
            sample_position: self.current_sample,
            phase_left,
            phase_right,
            left: out_left,
            right: out_right,
            cycle_count: self.cycle_count,
            one_shot_finished: self.one_shot_finished,
        };

        self.current_sample = self.current_sample.saturating_add(1);
        self.last_transport_beat += (bpm / 60.0) / self.sample_rate;

        if !self.one_shot_finished {
            match self.config.one_shot_mode {
                OneShotMode::Loop => {
                    let next = self.phase + phase_inc;
                    if next >= 1.0 {
                        let wraps = next.floor() as u64;
                        self.cycle_count = self.cycle_count.saturating_add(wraps);
                        self.phase = wrap_phase(next);
                        self.advance_sh_values();
                    } else {
                        self.phase = next;
                    }
                }
                OneShotMode::OneShotHoldLast | OneShotMode::OneShotReturnZero => {
                    let next = self.phase + phase_inc;
                    if next >= 1.0 {
                        self.phase = 0.999999999999;
                        self.cycle_count = self.cycle_count.saturating_add(1);
                        self.one_shot_finished = true;
                        self.advance_sh_values();
                    } else {
                        self.phase = next;
                    }
                }
                OneShotMode::PingPong => {
                    let signed_inc = phase_inc * f64::from(self.direction);
                    let next = self.phase + signed_inc;
                    if next >= 1.0 {
                        self.phase = (2.0 - next).clamp(0.0, 1.0);
                        self.direction = -1;
                        self.cycle_count = self.cycle_count.saturating_add(1);
                        self.advance_sh_values();
                    } else if next <= 0.0 {
                        self.phase = (-next).clamp(0.0, 1.0);
                        self.direction = 1;
                        self.cycle_count = self.cycle_count.saturating_add(1);
                        self.advance_sh_values();
                    } else {
                        self.phase = next;
                    }
                }
            }
        }

        Ok(frame)
    }

    pub fn process_block(
        &mut self,
        bpm: f64,
        frame_count: usize,
    ) -> Result<Vec<LfoStereoFrame>, LfoTempoRetrigError> {
        if frame_count == 0 {
            return Err(LfoTempoRetrigError::InvalidFrameCount { count: frame_count });
        }
        validate_bpm(bpm)?;
        let mut frames = Vec::with_capacity(frame_count);
        for _ in 0..frame_count {
            frames.push(self.process_sample(bpm)?);
        }
        Ok(frames)
    }

    pub fn snapshot(&self) -> LfoSnapshot {
        LfoSnapshot {
            id: self.config.id.clone(),
            sample_position: self.current_sample,
            phase: self.phase,
            left: self.last_output_left,
            right: self.last_output_right,
            cycle_count: self.cycle_count,
            retrig_count: self.retrig_count,
            active_voice_count: self.active_voices.len(),
            one_shot_finished: self.one_shot_finished,
            fingerprint: self.compute_state_fingerprint(),
        }
    }

    pub fn compute_state_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv_update_bytes(&mut hash, self.config.id.as_bytes());
        fnv_update_bytes(&mut hash, &[self.config.sync_mode.tag_byte()]);
        fnv_update_bytes(&mut hash, &[self.config.tempo_spec.division.tag_byte()]);
        fnv_update_bytes(&mut hash, &[self.config.tempo_spec.modifier.tag_byte()]);
        fnv_update_bytes(&mut hash, &[self.config.waveform.tag_byte()]);
        fnv_update_bytes(&mut hash, &[self.config.polarity.tag_byte()]);
        fnv_update_bytes(&mut hash, &[self.config.retrig_mode.tag_byte()]);
        fnv_update_bytes(&mut hash, &[self.config.transition_policy.tag_byte()]);
        fnv_update_bytes(&mut hash, &[self.config.one_shot_mode.tag_byte()]);
        fnv_update_f64(&mut hash, self.sample_rate);
        fnv_update_f64(&mut hash, self.phase);
        fnv_update_u64(&mut hash, self.current_sample);
        fnv_update_u64(&mut hash, self.cycle_count);
        fnv_update_u64(&mut hash, self.retrig_count);
        fnv_update_f64(&mut hash, self.last_output_left);
        fnv_update_f64(&mut hash, self.last_output_right);
        fnv_update_u64(&mut hash, self.active_voices.len() as u64);
        fnv_update_bytes(&mut hash, &[u8::from(self.one_shot_finished)]);
        fnv_update_bytes(&mut hash, &[u8::from(self.deferred_reset_pending)]);
        hash
    }

    pub fn audit_integrity(&self, bpm: f64) -> LfoAuditReport {
        let mut warnings_zh = Vec::new();
        let effective_rate_hz = match self.effective_rate_hz(bpm) {
            Ok(rate) => rate,
            Err(err) => {
                warnings_zh.push(format!("频率计算失败：{}", err.message_zh()));
                0.0
            }
        };
        let phase_in_bounds = self.phase.is_finite() && (0.0..1.0).contains(&self.phase);
        if !phase_in_bounds {
            warnings_zh.push(format!("当前相位越界或非有限值：{}", self.phase));
        }
        let outputs_finite =
            self.last_output_left.is_finite() && self.last_output_right.is_finite();
        if !outputs_finite {
            warnings_zh.push("最近一次立体声输出包含非有限值".to_string());
        }
        if effective_rate_hz > self.sample_rate * 0.25 {
            warnings_zh.push("有效调制频率接近奈奎斯特四分之一阈值，可能产生混叠".to_string());
        }
        if self.deferred_reset_pending {
            warnings_zh.push("存在等待过零点的延迟重触发请求".to_string());
        }
        let valid = phase_in_bounds && outputs_finite && effective_rate_hz > 0.0;
        LfoAuditReport {
            id: self.config.id.clone(),
            valid,
            effective_rate_hz,
            phase_in_bounds,
            outputs_finite,
            active_voice_count: self.active_voices.len(),
            retrig_count: self.retrig_count,
            cycle_count: self.cycle_count,
            deferred_reset_pending: self.deferred_reset_pending,
            fingerprint: self.compute_state_fingerprint(),
            warnings_zh,
        }
    }
}

pub fn diff_snapshots(before: &LfoSnapshot, after: &LfoSnapshot) -> LfoSnapshotDiff {
    LfoSnapshotDiff {
        id: after.id.clone(),
        phase_delta: after.phase - before.phase,
        left_delta: after.left - before.left,
        right_delta: after.right - before.right,
        cycle_delta: i128::from(after.cycle_count) - i128::from(before.cycle_count),
        retrig_delta: i128::from(after.retrig_count) - i128::from(before.retrig_count),
        fingerprint_changed: before.fingerprint != after.fingerprint,
    }
}

#[derive(Debug, Clone)]
pub struct LfoModulatorBank {
    sample_rate: f64,
    modulators: BTreeMap<String, LfoModulatorEngine>,
}

impl LfoModulatorBank {
    pub fn new(sample_rate: f64) -> Result<Self, LfoTempoRetrigError> {
        validate_sample_rate(sample_rate)?;
        Ok(Self {
            sample_rate,
            modulators: BTreeMap::new(),
        })
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn len(&self) -> usize {
        self.modulators.len()
    }

    pub fn is_empty(&self) -> bool {
        self.modulators.is_empty()
    }

    pub fn register(&mut self, config: LfoModulatorConfig) -> Result<(), LfoTempoRetrigError> {
        let id = config.id.clone();
        if self.modulators.contains_key(&id) {
            return Err(LfoTempoRetrigError::DuplicateModulatorId { id });
        }
        let engine = LfoModulatorEngine::new(config, self.sample_rate)?;
        self.modulators.insert(id, engine);
        Ok(())
    }

    pub fn remove(&mut self, id: &str) -> Result<LfoModulatorEngine, LfoTempoRetrigError> {
        self.modulators
            .remove(id)
            .ok_or_else(|| LfoTempoRetrigError::ModulatorNotFound { id: id.to_string() })
    }

    pub fn get(&self, id: &str) -> Option<&LfoModulatorEngine> {
        self.modulators.get(id)
    }

    pub fn get_mut(&mut self, id: &str) -> Option<&mut LfoModulatorEngine> {
        self.modulators.get_mut(id)
    }

    pub fn broadcast_transport_seek(
        &mut self,
        beat_position: f64,
        sample_position: u64,
        bpm: f64,
    ) -> Result<BTreeMap<String, LfoPhaseSample>, LfoTempoRetrigError> {
        let mut results = BTreeMap::new();
        for (id, engine) in &mut self.modulators {
            let phase_sample = engine.apply_transport_seek(beat_position, sample_position, bpm)?;
            results.insert(id.clone(), phase_sample);
        }
        Ok(results)
    }

    pub fn broadcast_note_on(
        &mut self,
        voice_id: u64,
        sample_position: u64,
        bpm: f64,
    ) -> Result<BTreeMap<String, RetrigDecision>, LfoTempoRetrigError> {
        let mut results = BTreeMap::new();
        for (id, engine) in &mut self.modulators {
            let decision = engine.handle_note_on(voice_id, sample_position, bpm)?;
            results.insert(id.clone(), decision);
        }
        Ok(results)
    }

    pub fn broadcast_note_off(&mut self, voice_id: u64) -> Result<(), LfoTempoRetrigError> {
        for engine in self.modulators.values_mut() {
            engine.handle_note_off(voice_id)?;
        }
        Ok(())
    }

    pub fn broadcast_bar_downbeat(
        &mut self,
        sample_position: u64,
        bpm: f64,
    ) -> Result<BTreeMap<String, RetrigDecision>, LfoTempoRetrigError> {
        let mut results = BTreeMap::new();
        for (id, engine) in &mut self.modulators {
            let decision = engine.handle_bar_downbeat(sample_position, bpm)?;
            results.insert(id.clone(), decision);
        }
        Ok(results)
    }

    pub fn process_all_block(
        &mut self,
        bpm: f64,
        frame_count: usize,
    ) -> Result<BTreeMap<String, Vec<LfoStereoFrame>>, LfoTempoRetrigError> {
        if frame_count == 0 {
            return Err(LfoTempoRetrigError::InvalidFrameCount { count: frame_count });
        }
        validate_bpm(bpm)?;
        let mut results = BTreeMap::new();
        for (id, engine) in &mut self.modulators {
            let block = engine.process_block(bpm, frame_count)?;
            results.insert(id.clone(), block);
        }
        Ok(results)
    }

    pub fn snapshot_all(&self) -> BTreeMap<String, LfoSnapshot> {
        let mut out = BTreeMap::new();
        for (id, engine) in &self.modulators {
            out.insert(id.clone(), engine.snapshot());
        }
        out
    }

    pub fn audit_all(&self, bpm: f64) -> BTreeMap<String, LfoAuditReport> {
        let mut out = BTreeMap::new();
        for (id, engine) in &self.modulators {
            out.insert(id.clone(), engine.audit_integrity(bpm));
        }
        out
    }

    pub fn compute_bank_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        fnv_update_f64(&mut hash, self.sample_rate);
        fnv_update_u64(&mut hash, self.modulators.len() as u64);
        for (id, engine) in &self.modulators {
            fnv_update_bytes(&mut hash, id.as_bytes());
            fnv_update_u64(&mut hash, engine.compute_state_fingerprint());
        }
        hash
    }
}

#[cfg(test)]
mod tests;
