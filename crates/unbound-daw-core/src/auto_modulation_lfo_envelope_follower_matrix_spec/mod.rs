use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::TAU;
use std::fmt::{Display, Formatter};

const MIN_LFO_HZ: f64 = 0.001;
const MAX_LFO_HZ: f64 = 200.0;
const MIN_PULSE_WIDTH: f64 = 0.05;
const MAX_PULSE_WIDTH: f64 = 0.95;
const MAX_SLEW_SECONDS: f64 = 10.0;
const MIN_CUSTOM_BEATS: f64 = 0.03125;
const MAX_CUSTOM_BEATS: f64 = 64.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 5000.0;
const MIN_RELEASE_MS: f64 = 0.5;
const MAX_RELEASE_MS: f64 = 10000.0;
const MIN_GAIN_DB: f64 = -48.0;
const MAX_GAIN_DB: f64 = 48.0;
const MIN_CURVE_EXPONENT: f64 = 0.25;
const MAX_CURVE_EXPONENT: f64 = 4.0;
const MIN_OUTPUT_CEILING: f64 = 0.05;
const MAX_OUTPUT_CEILING: f64 = 4.0;
const MIN_ROUTE_DEPTH: f64 = -2.0;
const MAX_ROUTE_DEPTH: f64 = 2.0;
const MIN_AMOUNT_SCALE: f64 = 0.0;
const MAX_AMOUNT_SCALE: f64 = 2.0;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const MIN_SAMPLE_RATE_HZ: f64 = 1000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384000.0;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum ModulationMatrixError {
    EmptyIdentifier {
        field: &'static str,
    },
    InvalidFiniteValue {
        field: &'static str,
        value: f64,
    },
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidRange {
        field: &'static str,
        min: f64,
        max: f64,
    },
    DuplicateSourceId {
        source_id: String,
    },
    DuplicateTargetId {
        target_id: String,
    },
    DuplicateRouteId {
        route_id: String,
    },
    UnknownSource {
        source_id: String,
    },
    UnknownTarget {
        target_id: String,
    },
    SelfLoopRoute {
        route_id: String,
        node_id: String,
    },
    CycleDetected {
        cycle_path: Vec<String>,
    },
    MissingAudioSampleForEnvelope {
        source_id: String,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidTempoBpm {
        tempo_bpm: f64,
    },
    InvalidStepDuration {
        dt_seconds: f64,
    },
}

impl Display for ModulationMatrixError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "字段「{field}」不能为空标识"),
            Self::InvalidFiniteValue { field, value } => {
                write!(f, "字段「{field}」包含非法非有限数值: {value}")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => write!(f, "字段「{field}」数值 {value} 超出允许范围 [{min}, {max}]"),
            Self::InvalidRange { field, min, max } => {
                write!(f, "字段「{field}」边界无效，下界 {min} 必须小于上界 {max}")
            }
            Self::DuplicateSourceId { source_id } => {
                write!(f, "调制源标识「{source_id}」已存在，不允许重复注册")
            }
            Self::DuplicateTargetId { target_id } => {
                write!(f, "调制目标标识「{target_id}」已存在，不允许重复注册")
            }
            Self::DuplicateRouteId { route_id } => {
                write!(f, "调制路由标识「{route_id}」已存在，不允许重复注册")
            }
            Self::UnknownSource { source_id } => {
                write!(f, "未找到已注册的调制源「{source_id}」")
            }
            Self::UnknownTarget { target_id } => {
                write!(f, "未找到已注册的调制目标「{target_id}」")
            }
            Self::SelfLoopRoute { route_id, node_id } => {
                write!(
                    f,
                    "调制路由「{route_id}」存在自环依赖，节点「{node_id}」不能直接调制自身"
                )
            }
            Self::CycleDetected { cycle_path } => {
                write!(f, "调制矩阵检测到循环依赖环路: {}", cycle_path.join(" -> "))
            }
            Self::MissingAudioSampleForEnvelope { source_id } => {
                write!(f, "包络跟随器「{source_id}」缺少本步音频采样输入")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率 {sample_rate_hz} Hz 超出有效范围")
            }
            Self::InvalidTempoBpm { tempo_bpm } => {
                write!(f, "工程速度 {tempo_bpm} BPM 超出有效范围")
            }
            Self::InvalidStepDuration { dt_seconds } => {
                write!(f, "步进时长 {dt_seconds} 秒无效，必须为非负有限实数")
            }
        }
    }
}

impl Error for ModulationMatrixError {}

fn validate_non_empty(field: &'static str, value: &str) -> Result<(), ModulationMatrixError> {
    if value.trim().is_empty() {
        return Err(ModulationMatrixError::EmptyIdentifier { field });
    }
    Ok(())
}

fn validate_finite(field: &'static str, value: f64) -> Result<(), ModulationMatrixError> {
    if !value.is_finite() {
        return Err(ModulationMatrixError::InvalidFiniteValue { field, value });
    }
    Ok(())
}

fn validate_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), ModulationMatrixError> {
    validate_finite(field, value)?;
    if value < min || value > max {
        return Err(ModulationMatrixError::OutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn splitmix64_next(state: u64) -> u64 {
    let mut z = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn deterministic_sample_hold_bipolar(seed: u64, cycle_index: u64) -> f64 {
    let mixed = splitmix64_next(seed ^ cycle_index.wrapping_mul(0xD1B5_4A32_D192_ED03));
    let unit = ((mixed >> 11) as f64) / ((1u64 << 53) as f64);
    (unit * 2.0 - 1.0).clamp(-1.0, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
}

impl LfoWaveform {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sine => "正弦波",
            Self::Triangle => "三角波",
            Self::SawUp => "上升锯齿波",
            Self::SawDown => "下降锯齿波",
            Self::Square => "方波",
            Self::SampleAndHold => "采样保持随机波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BeatDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    DottedQuarter,
    DottedEighth,
    TripletQuarter,
    TripletEighth,
    CustomBeats(f64),
}

impl BeatDivision {
    pub fn beats_per_cycle(self) -> Result<f64, ModulationMatrixError> {
        let beats = match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::DottedQuarter => 1.5,
            Self::DottedEighth => 0.75,
            Self::TripletQuarter => 2.0 / 3.0,
            Self::TripletEighth => 1.0 / 3.0,
            Self::CustomBeats(custom) => {
                validate_range("节拍自定义周期", custom, MIN_CUSTOM_BEATS, MAX_CUSTOM_BEATS)?;
                custom
            }
        };
        Ok(beats)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Whole => "全音符",
            Self::Half => "二分音符",
            Self::Quarter => "四分音符",
            Self::Eighth => "八分音符",
            Self::Sixteenth => "十六分音符",
            Self::DottedQuarter => "附点四分音符",
            Self::DottedEighth => "附点八分音符",
            Self::TripletQuarter => "四分三连音",
            Self::TripletEighth => "八分三连音",
            Self::CustomBeats(_) => "自定义节拍周期",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfoRateMode {
    FreeHz(f64),
    TempoSync(BeatDivision),
}

impl LfoRateMode {
    pub fn validate(self) -> Result<(), ModulationMatrixError> {
        match self {
            Self::FreeHz(hz) => validate_range("LFO 自由频率", hz, MIN_LFO_HZ, MAX_LFO_HZ),
            Self::TempoSync(division) => {
                let _ = division.beats_per_cycle()?;
                Ok(())
            }
        }
    }

    pub fn effective_frequency_hz(self, tempo_bpm: f64) -> Result<f64, ModulationMatrixError> {
        if !tempo_bpm.is_finite() || tempo_bpm < MIN_TEMPO_BPM || tempo_bpm > MAX_TEMPO_BPM {
            return Err(ModulationMatrixError::InvalidTempoBpm { tempo_bpm });
        }
        match self {
            Self::FreeHz(hz) => {
                validate_range("LFO 自由频率", hz, MIN_LFO_HZ, MAX_LFO_HZ)?;
                Ok(hz)
            }
            Self::TempoSync(division) => {
                let beats = division.beats_per_cycle()?;
                Ok(tempo_bpm / (60.0 * beats))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationPolarity {
    Unipolar,
    Bipolar,
}

impl ModulationPolarity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unipolar => "单极模式",
            Self::Bipolar => "双极模式",
        }
    }

    pub fn map_bipolar_input(self, bipolar_value: f64) -> f64 {
        let clamped = bipolar_value.clamp(-1.0, 1.0);
        match self {
            Self::Bipolar => clamped,
            Self::Unipolar => (clamped + 1.0) * 0.5,
        }
    }

    pub fn map_unipolar_input(self, unipolar_value: f64) -> f64 {
        let clamped = unipolar_value.clamp(0.0, 1.0);
        match self {
            Self::Unipolar => clamped,
            Self::Bipolar => clamped * 2.0 - 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoConfig {
    pub id: String,
    pub waveform: LfoWaveform,
    pub rate: LfoRateMode,
    pub phase_offset_turns: f64,
    pub pulse_width: f64,
    pub slew_seconds: f64,
    pub polarity: ModulationPolarity,
    pub seed: u64,
    pub enabled: bool,
}

impl LfoConfig {
    pub fn new(id: impl Into<String>, waveform: LfoWaveform, rate: LfoRateMode) -> Self {
        Self {
            id: id.into(),
            waveform,
            rate,
            phase_offset_turns: 0.0,
            pulse_width: 0.5,
            slew_seconds: 0.0,
            polarity: ModulationPolarity::Bipolar,
            seed: 0x56A0_1704_0000_0001,
            enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), ModulationMatrixError> {
        validate_non_empty("LFO 标识", &self.id)?;
        self.rate.validate()?;
        validate_finite("LFO 相位偏移", self.phase_offset_turns)?;
        validate_range(
            "LFO 方波占空比",
            self.pulse_width,
            MIN_PULSE_WIDTH,
            MAX_PULSE_WIDTH,
        )?;
        validate_range("LFO 平滑斜率时长", self.slew_seconds, 0.0, MAX_SLEW_SECONDS)?;
        Ok(())
    }

    pub fn evaluate_waveform_bipolar(&self, normalized_phase: f64, cycle_index: u64) -> f64 {
        let phase = normalized_phase.rem_euclid(1.0);
        match self.waveform {
            LfoWaveform::Sine => (phase * TAU).sin(),
            LfoWaveform::Triangle => {
                if phase < 0.25 {
                    phase * 4.0
                } else if phase < 0.75 {
                    2.0 - phase * 4.0
                } else {
                    phase * 4.0 - 4.0
                }
            }
            LfoWaveform::SawUp => phase * 2.0 - 1.0,
            LfoWaveform::SawDown => 1.0 - phase * 2.0,
            LfoWaveform::Square => {
                if phase < self.pulse_width {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoWaveform::SampleAndHold => deterministic_sample_hold_bipolar(self.seed, cycle_index),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoSample {
    pub normalized_phase: f64,
    pub cycle_index: u64,
    pub raw_value: f64,
    pub smoothed_value: f64,
    pub effective_hz: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoRuntimeState {
    accumulated_cycles: f64,
    smoothed_value: f64,
    initialized: bool,
}

impl Default for LfoRuntimeState {
    fn default() -> Self {
        Self::new()
    }
}

impl LfoRuntimeState {
    pub fn new() -> Self {
        Self {
            accumulated_cycles: 0.0,
            smoothed_value: 0.0,
            initialized: false,
        }
    }

    pub fn reset(&mut self) {
        self.accumulated_cycles = 0.0;
        self.smoothed_value = 0.0;
        self.initialized = false;
    }

    pub fn accumulated_cycles(&self) -> f64 {
        self.accumulated_cycles
    }

    pub fn advance(
        &mut self,
        config: &LfoConfig,
        dt_seconds: f64,
        tempo_bpm: f64,
    ) -> Result<LfoSample, ModulationMatrixError> {
        config.validate()?;
        if !dt_seconds.is_finite() || dt_seconds < 0.0 {
            return Err(ModulationMatrixError::InvalidStepDuration { dt_seconds });
        }
        let effective_hz = config.rate.effective_frequency_hz(tempo_bpm)?;
        if !config.enabled {
            return Ok(LfoSample {
                normalized_phase: (self.accumulated_cycles + config.phase_offset_turns)
                    .rem_euclid(1.0),
                cycle_index: (self.accumulated_cycles + config.phase_offset_turns)
                    .floor()
                    .max(0.0) as u64,
                raw_value: 0.0,
                smoothed_value: 0.0,
                effective_hz,
            });
        }
        self.accumulated_cycles += effective_hz * dt_seconds;
        let shifted = self.accumulated_cycles + config.phase_offset_turns;
        let normalized_phase = shifted.rem_euclid(1.0);
        let cycle_index = shifted.floor().max(0.0) as u64;
        let bipolar_raw = config.evaluate_waveform_bipolar(normalized_phase, cycle_index);
        let raw_value = config.polarity.map_bipolar_input(bipolar_raw);
        let smoothed_value = if !self.initialized || config.slew_seconds <= EPSILON {
            raw_value
        } else if dt_seconds <= EPSILON {
            self.smoothed_value
        } else {
            let alpha = 1.0 - (-dt_seconds / config.slew_seconds).exp();
            self.smoothed_value + alpha * (raw_value - self.smoothed_value)
        };
        self.smoothed_value = smoothed_value;
        self.initialized = true;
        Ok(LfoSample {
            normalized_phase,
            cycle_index,
            raw_value,
            smoothed_value,
            effective_hz,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeRectificationMode {
    AbsolutePeak,
    RmsSquare,
}

impl EnvelopeRectificationMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AbsolutePeak => "绝对值峰值整流",
            Self::RmsSquare => "均方根能量整流",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeFollowerConfig {
    pub id: String,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub input_gain_db: f64,
    pub threshold_linear: f64,
    pub rise_curve_exponent: f64,
    pub fall_curve_exponent: f64,
    pub output_ceiling: f64,
    pub rectification: EnvelopeRectificationMode,
    pub enabled: bool,
}

impl EnvelopeFollowerConfig {
    pub fn new(id: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            attack_ms: 10.0,
            release_ms: 120.0,
            input_gain_db: 0.0,
            threshold_linear: 0.02,
            rise_curve_exponent: 1.0,
            fall_curve_exponent: 1.0,
            output_ceiling: 1.0,
            rectification: EnvelopeRectificationMode::AbsolutePeak,
            enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), ModulationMatrixError> {
        validate_non_empty("包络跟随器标识", &self.id)?;
        validate_range("包络启动时间", self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS)?;
        validate_range(
            "包络释放时间",
            self.release_ms,
            MIN_RELEASE_MS,
            MAX_RELEASE_MS,
        )?;
        validate_range("包络输入增益", self.input_gain_db, MIN_GAIN_DB, MAX_GAIN_DB)?;
        validate_range("包络触发门限", self.threshold_linear, 0.0, 0.999)?;
        validate_range(
            "包络上升曲线指数",
            self.rise_curve_exponent,
            MIN_CURVE_EXPONENT,
            MAX_CURVE_EXPONENT,
        )?;
        validate_range(
            "包络下降曲线指数",
            self.fall_curve_exponent,
            MIN_CURVE_EXPONENT,
            MAX_CURVE_EXPONENT,
        )?;
        validate_range(
            "包络输出上限",
            self.output_ceiling,
            MIN_OUTPUT_CEILING,
            MAX_OUTPUT_CEILING,
        )?;
        Ok(())
    }

    pub fn linear_gain(&self) -> f64 {
        10.0_f64.powf(self.input_gain_db / 20.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeSample {
    pub raw_envelope: f64,
    pub mapped_value: f64,
    pub is_rising: bool,
    pub gate_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeFollowerState {
    raw_envelope: f64,
    mapped_value: f64,
    is_rising: bool,
    gate_active: bool,
}

impl Default for EnvelopeFollowerState {
    fn default() -> Self {
        Self::new()
    }
}

impl EnvelopeFollowerState {
    pub fn new() -> Self {
        Self {
            raw_envelope: 0.0,
            mapped_value: 0.0,
            is_rising: false,
            gate_active: false,
        }
    }

    pub fn reset(&mut self) {
        self.raw_envelope = 0.0;
        self.mapped_value = 0.0;
        self.is_rising = false;
        self.gate_active = false;
    }

    pub fn current_envelope(&self) -> f64 {
        self.raw_envelope
    }

    pub fn process_sample(
        &mut self,
        config: &EnvelopeFollowerConfig,
        audio_sample: f64,
        sample_rate_hz: f64,
    ) -> Result<EnvelopeSample, ModulationMatrixError> {
        config.validate()?;
        if !sample_rate_hz.is_finite()
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ModulationMatrixError::InvalidSampleRate { sample_rate_hz });
        }
        validate_finite("音频输入采样", audio_sample)?;
        if !config.enabled {
            self.mapped_value = 0.0;
            self.is_rising = false;
            self.gate_active = false;
            return Ok(EnvelopeSample {
                raw_envelope: self.raw_envelope,
                mapped_value: 0.0,
                is_rising: false,
                gate_active: false,
            });
        }
        let gained = audio_sample * config.linear_gain();
        let rectified = match config.rectification {
            EnvelopeRectificationMode::AbsolutePeak => gained.abs(),
            EnvelopeRectificationMode::RmsSquare => (gained * gained).sqrt(),
        };
        let rising = rectified > self.raw_envelope;
        let time_ms = if rising {
            config.attack_ms
        } else {
            config.release_ms
        };
        let coeff = 1.0 - (-1.0 / ((time_ms * 0.001) * sample_rate_hz)).exp();
        self.raw_envelope += coeff * (rectified - self.raw_envelope);
        let gate_active = self.raw_envelope > config.threshold_linear;
        let mapped = if !gate_active {
            0.0
        } else {
            let span = (1.0 - config.threshold_linear).max(EPSILON);
            let normalized = ((self.raw_envelope - config.threshold_linear) / span).clamp(0.0, 1.0);
            let exponent = if rising {
                config.rise_curve_exponent
            } else {
                config.fall_curve_exponent
            };
            (normalized.powf(exponent) * config.output_ceiling).clamp(0.0, config.output_ceiling)
        };
        self.mapped_value = mapped;
        self.is_rising = rising;
        self.gate_active = gate_active;
        Ok(EnvelopeSample {
            raw_envelope: self.raw_envelope,
            mapped_value: mapped,
            is_rising: rising,
            gate_active,
        })
    }

    pub fn process_block(
        &mut self,
        config: &EnvelopeFollowerConfig,
        samples: &[f64],
        sample_rate_hz: f64,
    ) -> Result<EnvelopeSample, ModulationMatrixError> {
        if samples.is_empty() {
            return Err(ModulationMatrixError::MissingAudioSampleForEnvelope {
                source_id: config.id.clone(),
            });
        }
        let mut latest = EnvelopeSample {
            raw_envelope: self.raw_envelope,
            mapped_value: self.mapped_value,
            is_rising: self.is_rising,
            gate_active: self.gate_active,
        };
        for &sample in samples {
            latest = self.process_sample(config, sample, sample_rate_hz)?;
        }
        Ok(latest)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MacroSourceConfig {
    pub id: String,
    pub default_value: f64,
    pub native_polarity: ModulationPolarity,
    pub enabled: bool,
}

impl MacroSourceConfig {
    pub fn validate(&self) -> Result<(), ModulationMatrixError> {
        validate_non_empty("宏观调制源标识", &self.id)?;
        match self.native_polarity {
            ModulationPolarity::Bipolar => {
                validate_range("宏观调制源默认值", self.default_value, -1.0, 1.0)
            }
            ModulationPolarity::Unipolar => {
                validate_range("宏观调制源默认值", self.default_value, 0.0, 1.0)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetLimitMode {
    Clamp,
    Fold,
}

impl TargetLimitMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Clamp => "硬限幅截断",
            Self::Fold => "三角镜像折叠",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimitAuditOutcome {
    WithinBounds,
    ClampedLow,
    ClampedHigh,
    Folded { fold_count: u32 },
}

impl LimitAuditOutcome {
    pub fn label_zh(self) -> String {
        match self {
            Self::WithinBounds => "未触及安全边界".to_string(),
            Self::ClampedLow => "触发下界硬限幅".to_string(),
            Self::ClampedHigh => "触发上界硬限幅".to_string(),
            Self::Folded { fold_count } => format!("触发安全折叠，折叠次数 {fold_count}"),
        }
    }
}

pub fn apply_target_limit(
    value: f64,
    min_value: f64,
    max_value: f64,
    mode: TargetLimitMode,
) -> Result<(f64, LimitAuditOutcome), ModulationMatrixError> {
    validate_finite("目标待限幅数值", value)?;
    validate_finite("目标下界", min_value)?;
    validate_finite("目标上界", max_value)?;
    if min_value >= max_value {
        return Err(ModulationMatrixError::InvalidRange {
            field: "目标参数安全范围",
            min: min_value,
            max: max_value,
        });
    }
    if value >= min_value && value <= max_value {
        return Ok((value, LimitAuditOutcome::WithinBounds));
    }
    match mode {
        TargetLimitMode::Clamp => {
            if value < min_value {
                Ok((min_value, LimitAuditOutcome::ClampedLow))
            } else {
                Ok((max_value, LimitAuditOutcome::ClampedHigh))
            }
        }
        TargetLimitMode::Fold => {
            let span = max_value - min_value;
            let shifted = value - min_value;
            let raw_cycles = (shifted / span).floor();
            let fold_count = raw_cycles.abs().max(1.0) as u32;
            let period = 2.0 * span;
            let wrapped = shifted.rem_euclid(period);
            let folded = if wrapped <= span {
                min_value + wrapped
            } else {
                max_value - (wrapped - span)
            };
            Ok((
                folded.clamp(min_value, max_value),
                LimitAuditOutcome::Folded { fold_count },
            ))
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationTargetSpec {
    pub id: String,
    pub display_name: String,
    pub base_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub limit_mode: TargetLimitMode,
    pub max_total_delta: Option<f64>,
}

impl ModulationTargetSpec {
    pub fn validate(&self) -> Result<(), ModulationMatrixError> {
        validate_non_empty("调制目标标识", &self.id)?;
        validate_non_empty("调制目标显示名", &self.display_name)?;
        validate_finite("目标下界", self.min_value)?;
        validate_finite("目标上界", self.max_value)?;
        if self.min_value >= self.max_value {
            return Err(ModulationMatrixError::InvalidRange {
                field: "目标参数安全范围",
                min: self.min_value,
                max: self.max_value,
            });
        }
        validate_range(
            "目标基准值",
            self.base_value,
            self.min_value,
            self.max_value,
        )?;
        if let Some(limit) = self.max_total_delta {
            validate_range(
                "目标最大偏移预算",
                limit,
                0.0,
                (self.max_value - self.min_value) * 10.0,
            )?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationRoute {
    pub id: String,
    pub source_id: String,
    pub target_id: String,
    pub depth: f64,
    pub polarity: ModulationPolarity,
    pub amount_scale: f64,
    pub enabled: bool,
    pub priority: u32,
}

impl ModulationRoute {
    pub fn new(
        id: impl Into<String>,
        source_id: impl Into<String>,
        target_id: impl Into<String>,
        depth: f64,
        polarity: ModulationPolarity,
    ) -> Self {
        Self {
            id: id.into(),
            source_id: source_id.into(),
            target_id: target_id.into(),
            depth,
            polarity,
            amount_scale: 1.0,
            enabled: true,
            priority: 100,
        }
    }

    pub fn validate(&self) -> Result<(), ModulationMatrixError> {
        validate_non_empty("调制路由标识", &self.id)?;
        validate_non_empty("调制路由源标识", &self.source_id)?;
        validate_non_empty("调制路由目标标识", &self.target_id)?;
        if self.source_id == self.target_id {
            return Err(ModulationMatrixError::SelfLoopRoute {
                route_id: self.id.clone(),
                node_id: self.source_id.clone(),
            });
        }
        validate_range("调制路由深度", self.depth, MIN_ROUTE_DEPTH, MAX_ROUTE_DEPTH)?;
        validate_range(
            "调制路由强度倍率",
            self.amount_scale,
            MIN_AMOUNT_SCALE,
            MAX_AMOUNT_SCALE,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteContribution {
    pub route_id: String,
    pub source_id: String,
    pub raw_source_value: f64,
    pub polarity_mapped_value: f64,
    pub scaled_delta: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetEvaluationReport {
    pub target_id: String,
    pub display_name: String,
    pub base_value: f64,
    pub summed_delta: f64,
    pub budget_clamped: bool,
    pub unclamped_value: f64,
    pub final_value: f64,
    pub limit_mode: TargetLimitMode,
    pub limit_audit: LimitAuditOutcome,
    pub contributions: Vec<RouteContribution>,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixStepInput {
    pub dt_seconds: f64,
    pub tempo_bpm: f64,
    pub sample_rate_hz: f64,
    pub envelope_audio_blocks: BTreeMap<String, Vec<f64>>,
    pub macro_overrides: BTreeMap<String, f64>,
}

impl MatrixStepInput {
    pub fn new(dt_seconds: f64, tempo_bpm: f64, sample_rate_hz: f64) -> Self {
        Self {
            dt_seconds,
            tempo_bpm,
            sample_rate_hz,
            envelope_audio_blocks: BTreeMap::new(),
            macro_overrides: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixAuditReport {
    pub step_index: u64,
    pub active_route_count: usize,
    pub clamped_target_count: usize,
    pub folded_target_count: usize,
    pub cycle_free: bool,
    pub evaluation_order: Vec<String>,
    pub source_outputs: BTreeMap<String, f64>,
    pub target_reports: BTreeMap<String, TargetEvaluationReport>,
    pub audit_notes_zh: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SourceNativeKind {
    Lfo(ModulationPolarity),
    EnvelopeFollower,
    Macro(ModulationPolarity),
}

#[derive(Debug, Clone, Default)]
pub struct ModulationMatrixEngine {
    lfos: BTreeMap<String, LfoConfig>,
    lfo_states: BTreeMap<String, LfoRuntimeState>,
    envelopes: BTreeMap<String, EnvelopeFollowerConfig>,
    envelope_states: BTreeMap<String, EnvelopeFollowerState>,
    macros: BTreeMap<String, MacroSourceConfig>,
    targets: BTreeMap<String, ModulationTargetSpec>,
    routes: BTreeMap<String, ModulationRoute>,
    step_counter: u64,
}

impl ModulationMatrixEngine {
    pub fn new() -> Self {
        Self::default()
    }

    fn has_source(&self, source_id: &str) -> bool {
        self.lfos.contains_key(source_id)
            || self.envelopes.contains_key(source_id)
            || self.macros.contains_key(source_id)
    }

    fn source_native_kind(&self, source_id: &str) -> Option<SourceNativeKind> {
        if let Some(lfo) = self.lfos.get(source_id) {
            return Some(SourceNativeKind::Lfo(lfo.polarity));
        }
        if self.envelopes.contains_key(source_id) {
            return Some(SourceNativeKind::EnvelopeFollower);
        }
        if let Some(mac) = self.macros.get(source_id) {
            return Some(SourceNativeKind::Macro(mac.native_polarity));
        }
        None
    }

    pub fn register_lfo(&mut self, config: LfoConfig) -> Result<(), ModulationMatrixError> {
        config.validate()?;
        if self.has_source(&config.id) {
            return Err(ModulationMatrixError::DuplicateSourceId {
                source_id: config.id,
            });
        }
        let id = config.id.clone();
        self.lfos.insert(id.clone(), config);
        self.lfo_states.insert(id, LfoRuntimeState::new());
        Ok(())
    }

    pub fn register_envelope_follower(
        &mut self,
        config: EnvelopeFollowerConfig,
    ) -> Result<(), ModulationMatrixError> {
        config.validate()?;
        if self.has_source(&config.id) {
            return Err(ModulationMatrixError::DuplicateSourceId {
                source_id: config.id,
            });
        }
        let id = config.id.clone();
        self.envelopes.insert(id.clone(), config);
        self.envelope_states
            .insert(id, EnvelopeFollowerState::new());
        Ok(())
    }

    pub fn register_macro_source(
        &mut self,
        config: MacroSourceConfig,
    ) -> Result<(), ModulationMatrixError> {
        config.validate()?;
        if self.has_source(&config.id) {
            return Err(ModulationMatrixError::DuplicateSourceId {
                source_id: config.id,
            });
        }
        self.macros.insert(config.id.clone(), config);
        Ok(())
    }

    pub fn register_target(
        &mut self,
        target: ModulationTargetSpec,
    ) -> Result<(), ModulationMatrixError> {
        target.validate()?;
        if self.targets.contains_key(&target.id) {
            return Err(ModulationMatrixError::DuplicateTargetId {
                target_id: target.id,
            });
        }
        self.targets.insert(target.id.clone(), target);
        Ok(())
    }

    pub fn add_route(&mut self, route: ModulationRoute) -> Result<(), ModulationMatrixError> {
        route.validate()?;
        if self.routes.contains_key(&route.id) {
            return Err(ModulationMatrixError::DuplicateRouteId { route_id: route.id });
        }
        if !self.has_source(&route.source_id) && !self.targets.contains_key(&route.source_id) {
            return Err(ModulationMatrixError::UnknownSource {
                source_id: route.source_id,
            });
        }
        if !self.targets.contains_key(&route.target_id) {
            return Err(ModulationMatrixError::UnknownTarget {
                target_id: route.target_id,
            });
        }
        let route_id = route.id.clone();
        self.routes.insert(route_id.clone(), route);
        if let Err(err) = self.detect_cycles() {
            self.routes.remove(&route_id);
            return Err(err);
        }
        Ok(())
    }

    pub fn set_route_enabled(
        &mut self,
        route_id: &str,
        enabled: bool,
    ) -> Result<(), ModulationMatrixError> {
        let Some(route) = self.routes.get_mut(route_id) else {
            return Err(ModulationMatrixError::UnknownSource {
                source_id: route_id.to_string(),
            });
        };
        route.enabled = enabled;
        Ok(())
    }

    pub fn reset_states(&mut self) {
        for state in self.lfo_states.values_mut() {
            state.reset();
        }
        for state in self.envelope_states.values_mut() {
            state.reset();
        }
        self.step_counter = 0;
    }

    fn build_dependency_adjacency(&self) -> (BTreeSet<String>, BTreeMap<String, BTreeSet<String>>) {
        let mut nodes = BTreeSet::new();
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for id in self.lfos.keys() {
            nodes.insert(id.clone());
        }
        for id in self.envelopes.keys() {
            nodes.insert(id.clone());
        }
        for id in self.macros.keys() {
            nodes.insert(id.clone());
        }
        for id in self.targets.keys() {
            nodes.insert(id.clone());
        }
        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            nodes.insert(route.source_id.clone());
            nodes.insert(route.target_id.clone());
            adjacency
                .entry(route.source_id.clone())
                .or_default()
                .insert(route.target_id.clone());
        }
        (nodes, adjacency)
    }

    pub fn detect_cycles(&self) -> Result<(), ModulationMatrixError> {
        let (nodes, adjacency) = self.build_dependency_adjacency();
        let mut state: BTreeMap<String, u8> = BTreeMap::new();
        let mut stack: Vec<String> = Vec::new();
        for node in nodes {
            if state.get(&node).copied().unwrap_or(0) == 0 {
                if let Some(cycle_path) =
                    Self::dfs_find_cycle(&node, &adjacency, &mut state, &mut stack)
                {
                    return Err(ModulationMatrixError::CycleDetected { cycle_path });
                }
            }
        }
        Ok(())
    }

    fn dfs_find_cycle(
        current: &str,
        adjacency: &BTreeMap<String, BTreeSet<String>>,
        state: &mut BTreeMap<String, u8>,
        stack: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        state.insert(current.to_string(), 1);
        stack.push(current.to_string());
        if let Some(neighbors) = adjacency.get(current) {
            for next in neighbors {
                match state.get(next).copied().unwrap_or(0) {
                    1 => {
                        if let Some(pos) = stack.iter().position(|item| item == next) {
                            let mut cycle = stack[pos..].to_vec();
                            cycle.push(next.clone());
                            return Some(cycle);
                        }
                    }
                    0 => {
                        if let Some(cycle) = Self::dfs_find_cycle(next, adjacency, state, stack) {
                            return Some(cycle);
                        }
                    }
                    _ => {}
                }
            }
        }
        stack.pop();
        state.insert(current.to_string(), 2);
        None
    }

    pub fn topological_evaluation_order(&self) -> Result<Vec<String>, ModulationMatrixError> {
        self.detect_cycles()?;
        let (nodes, adjacency) = self.build_dependency_adjacency();
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        for node in &nodes {
            indegree.insert(node.clone(), 0);
        }
        for targets in adjacency.values() {
            for target in targets {
                if let Some(entry) = indegree.get_mut(target) {
                    *entry += 1;
                }
            }
        }
        let mut ready: BTreeSet<String> = indegree
            .iter()
            .filter_map(|(node, &deg)| if deg == 0 { Some(node.clone()) } else { None })
            .collect();
        let mut order = Vec::with_capacity(nodes.len());
        while let Some(node) = ready.pop_first() {
            order.push(node.clone());
            if let Some(neighbors) = adjacency.get(&node) {
                for next in neighbors {
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(next.clone());
                        }
                    }
                }
            }
        }
        Ok(order)
    }

    pub fn evaluate_step(
        &mut self,
        input: &MatrixStepInput,
    ) -> Result<MatrixAuditReport, ModulationMatrixError> {
        if !input.dt_seconds.is_finite() || input.dt_seconds < 0.0 {
            return Err(ModulationMatrixError::InvalidStepDuration {
                dt_seconds: input.dt_seconds,
            });
        }
        if !input.tempo_bpm.is_finite()
            || input.tempo_bpm < MIN_TEMPO_BPM
            || input.tempo_bpm > MAX_TEMPO_BPM
        {
            return Err(ModulationMatrixError::InvalidTempoBpm {
                tempo_bpm: input.tempo_bpm,
            });
        }
        if !input.sample_rate_hz.is_finite()
            || input.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || input.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ModulationMatrixError::InvalidSampleRate {
                sample_rate_hz: input.sample_rate_hz,
            });
        }
        let evaluation_order = self.topological_evaluation_order()?;
        let mut source_outputs: BTreeMap<String, f64> = BTreeMap::new();

        for (id, config) in &self.lfos {
            let state = self
                .lfo_states
                .entry(id.clone())
                .or_insert_with(LfoRuntimeState::new);
            let sample = state.advance(config, input.dt_seconds, input.tempo_bpm)?;
            source_outputs.insert(id.clone(), sample.smoothed_value);
        }

        for (id, config) in &self.envelopes {
            let state = self
                .envelope_states
                .entry(id.clone())
                .or_insert_with(EnvelopeFollowerState::new);
            if !config.enabled {
                source_outputs.insert(id.clone(), 0.0);
                continue;
            }
            let Some(block) = input.envelope_audio_blocks.get(id) else {
                return Err(ModulationMatrixError::MissingAudioSampleForEnvelope {
                    source_id: id.clone(),
                });
            };
            let sample = state.process_block(config, block, input.sample_rate_hz)?;
            source_outputs.insert(id.clone(), sample.mapped_value);
        }

        for (id, config) in &self.macros {
            if !config.enabled {
                source_outputs.insert(id.clone(), 0.0);
                continue;
            }
            let raw = input
                .macro_overrides
                .get(id)
                .copied()
                .unwrap_or(config.default_value);
            validate_finite("宏观调制源实时输入", raw)?;
            let clamped = match config.native_polarity {
                ModulationPolarity::Bipolar => raw.clamp(-1.0, 1.0),
                ModulationPolarity::Unipolar => raw.clamp(0.0, 1.0),
            };
            source_outputs.insert(id.clone(), clamped);
        }

        let mut routes_by_target: BTreeMap<String, Vec<&ModulationRoute>> = BTreeMap::new();
        let mut active_route_count = 0usize;
        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            active_route_count += 1;
            routes_by_target
                .entry(route.target_id.clone())
                .or_default()
                .push(route);
        }
        for route_list in routes_by_target.values_mut() {
            route_list.sort_by(|a, b| a.priority.cmp(&b.priority).then_with(|| a.id.cmp(&b.id)));
        }

        let mut target_reports: BTreeMap<String, TargetEvaluationReport> = BTreeMap::new();
        let mut target_normalized_outputs: BTreeMap<String, f64> = BTreeMap::new();
        let mut clamped_target_count = 0usize;
        let mut folded_target_count = 0usize;
        let mut audit_notes_zh = Vec::new();

        for node_id in &evaluation_order {
            let Some(target) = self.targets.get(node_id) else {
                continue;
            };
            let span = target.max_value - target.min_value;
            let mut contributions = Vec::new();
            let mut raw_sum_delta = 0.0;

            if let Some(incoming) = routes_by_target.get(node_id) {
                for route in incoming {
                    let (raw_source_value, polarity_mapped_value) =
                        if let Some(&src_val) = source_outputs.get(&route.source_id) {
                            let mapped = match self.source_native_kind(&route.source_id) {
                                Some(SourceNativeKind::Lfo(ModulationPolarity::Bipolar))
                                | Some(SourceNativeKind::Macro(ModulationPolarity::Bipolar)) => {
                                    route.polarity.map_bipolar_input(src_val)
                                }
                                Some(SourceNativeKind::Lfo(ModulationPolarity::Unipolar))
                                | Some(SourceNativeKind::Macro(ModulationPolarity::Unipolar))
                                | Some(SourceNativeKind::EnvelopeFollower) => {
                                    let unit = src_val.clamp(0.0, 1.0);
                                    route.polarity.map_unipolar_input(unit)
                                }
                                None => route.polarity.map_bipolar_input(src_val),
                            };
                            (src_val, mapped)
                        } else if let Some(&upstream_unit) =
                            target_normalized_outputs.get(&route.source_id)
                        {
                            let mapped = route.polarity.map_unipolar_input(upstream_unit);
                            (upstream_unit, mapped)
                        } else {
                            (0.0, 0.0)
                        };

                    let scaled_delta =
                        polarity_mapped_value * route.depth * route.amount_scale * span;
                    raw_sum_delta += scaled_delta;
                    contributions.push(RouteContribution {
                        route_id: route.id.clone(),
                        source_id: route.source_id.clone(),
                        raw_source_value,
                        polarity_mapped_value,
                        scaled_delta,
                    });
                }
            }

            let (summed_delta, budget_clamped) = if let Some(max_delta) = target.max_total_delta {
                if raw_sum_delta.abs() > max_delta {
                    (raw_sum_delta.clamp(-max_delta, max_delta), true)
                } else {
                    (raw_sum_delta, false)
                }
            } else {
                (raw_sum_delta, false)
            };

            let unclamped_value = target.base_value + summed_delta;
            let (final_value, limit_audit) = apply_target_limit(
                unclamped_value,
                target.min_value,
                target.max_value,
                target.limit_mode,
            )?;

            match limit_audit {
                LimitAuditOutcome::ClampedLow | LimitAuditOutcome::ClampedHigh => {
                    clamped_target_count += 1;
                    audit_notes_zh.push(format!(
                        "目标「{}」({}): 叠加后为 {:.4}，已按{}处理为 {:.4}",
                        target.display_name,
                        target.id,
                        unclamped_value,
                        target.limit_mode.label_zh(),
                        final_value
                    ));
                }
                LimitAuditOutcome::Folded { fold_count } => {
                    folded_target_count += 1;
                    audit_notes_zh.push(format!(
                        "目标「{}」({}): 叠加后为 {:.4}，已折叠 {} 次至 {:.4}",
                        target.display_name, target.id, unclamped_value, fold_count, final_value
                    ));
                }
                LimitAuditOutcome::WithinBounds => {}
            }

            let summary_zh = format!(
                "目标「{}」基准 {:.4} + 调制偏移 {:.4} -> 最终 {:.4}（{}）",
                target.display_name,
                target.base_value,
                summed_delta,
                final_value,
                limit_audit.label_zh()
            );

            let normalized_out = ((final_value - target.min_value) / span).clamp(0.0, 1.0);
            target_normalized_outputs.insert(node_id.clone(), normalized_out);

            target_reports.insert(
                node_id.clone(),
                TargetEvaluationReport {
                    target_id: target.id.clone(),
                    display_name: target.display_name.clone(),
                    base_value: target.base_value,
                    summed_delta,
                    budget_clamped,
                    unclamped_value,
                    final_value,
                    limit_mode: target.limit_mode,
                    limit_audit,
                    contributions,
                    summary_zh,
                },
            );
        }

        self.step_counter += 1;
        Ok(MatrixAuditReport {
            step_index: self.step_counter,
            active_route_count,
            clamped_target_count,
            folded_target_count,
            cycle_free: true,
            evaluation_order,
            source_outputs,
            target_reports,
            audit_notes_zh,
        })
    }

    pub fn format_audit_digest_zh(report: &MatrixAuditReport) -> String {
        format!(
            "第 {} 步调制审计：激活路由 {} 条，硬限幅目标 {} 个，折叠目标 {} 个，环路状态：{}",
            report.step_index,
            report.active_route_count,
            report.clamped_target_count,
            report.folded_target_count,
            if report.cycle_free {
                "无循环依赖"
            } else {
                "存在循环依赖"
            }
        )
    }
}

#[cfg(test)]
mod tests;
