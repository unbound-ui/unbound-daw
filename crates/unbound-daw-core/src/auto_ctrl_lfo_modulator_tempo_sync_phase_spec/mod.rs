use core::error::Error;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfoSyncDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    TripletQuarter,
    TripletEighth,
    DottedQuarter,
    DottedEighth,
}

impl LfoSyncDivision {
    pub fn beats(self) -> f64 {
        match self {
            Self::Whole => 4.0,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::TripletQuarter => 2.0 / 3.0,
            Self::TripletEighth => 1.0 / 3.0,
            Self::DottedQuarter => 1.5,
            Self::DottedEighth => 0.75,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Whole => "1/1",
            Self::Half => "1/2",
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
            Self::Sixteenth => "1/16",
            Self::TripletQuarter => "1/4T",
            Self::TripletEighth => "1/8T",
            Self::DottedQuarter => "1/4D",
            Self::DottedEighth => "1/8D",
        }
    }

    pub fn from_code(code: &str) -> Result<Self, LfoSpecError> {
        match code {
            "1/1" => Ok(Self::Whole),
            "1/2" => Ok(Self::Half),
            "1/4" => Ok(Self::Quarter),
            "1/8" => Ok(Self::Eighth),
            "1/16" => Ok(Self::Sixteenth),
            "1/4T" => Ok(Self::TripletQuarter),
            "1/8T" => Ok(Self::TripletEighth),
            "1/4D" => Ok(Self::DottedQuarter),
            "1/8D" => Ok(Self::DottedEighth),
            _ => Err(LfoSpecError::UnknownDivisionCode {
                code: code.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfoPolarity {
    Bipolar,
    UnipolarPositive,
    UnipolarNegative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfoPhaseResetMode {
    FreeRun,
    TransportStart,
    NoteTrigger,
    BarBoundary,
    BeatBoundary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LfoResetTrigger {
    TransportStart,
    NoteOn,
    BarCrossed { bar_index: u64 },
    BeatCrossed { beat_index: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub enum LfoSpecError {
    InvalidParameterId,
    DuplicateParameterId { parameter_id: String },
    ParameterNotFound { parameter_id: String },
    CapacityExceeded { max_entries: usize },
    UnknownDivisionCode { code: String },
    InvalidTempoBpm { bpm: f64 },
    InvalidFreeRateHz { hz: f64 },
    InvalidDepth { depth: f64 },
    InvalidBias { bias: f64 },
    InvalidPhaseOffset { phase_offset: f64 },
    InvalidBeatPosition { beat_position: f64 },
    InvalidSampleTime { sample_time_sec: f64 },
    InvalidBeatsPerBar { beats_per_bar: u32 },
    InvalidDutyCycle { duty_cycle: f64 },
    InvalidSmoothingRatio { smoothing_ratio: f64 },
    InvalidBaseNormalized { value: f64 },
    InvalidTargetRange { min: f64, max: f64 },
    InvalidSeed,
}

impl fmt::Display for LfoSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidParameterId => write!(f, "参数标识符不能为空"),
            Self::DuplicateParameterId { parameter_id } => {
                write!(f, "参数标识符重复：{parameter_id}")
            }
            Self::ParameterNotFound { parameter_id } => {
                write!(f, "未找到指定调制参数：{parameter_id}")
            }
            Self::CapacityExceeded { max_entries } => {
                write!(f, "调制器数量超出上限：{max_entries}")
            }
            Self::UnknownDivisionCode { code } => {
                write!(f, "不支持的节拍同步分频：{code}")
            }
            Self::InvalidTempoBpm { bpm } => {
                write!(f, "速度值无效，必须为有限正数：{bpm}")
            }
            Self::InvalidFreeRateHz { hz } => {
                write!(f, "自由运行频率无效，必须为有限正数：{hz}")
            }
            Self::InvalidDepth { depth } => {
                write!(f, "调制深度无效，必须位于有限数值区间：{depth}")
            }
            Self::InvalidBias { bias } => {
                write!(f, "极性偏置无效，必须位于有限数值区间：{bias}")
            }
            Self::InvalidPhaseOffset { phase_offset } => {
                write!(f, "相位偏移无效，必须为有限数值：{phase_offset}")
            }
            Self::InvalidBeatPosition { beat_position } => {
                write!(f, "节拍位置无效，必须为非负有限数值：{beat_position}")
            }
            Self::InvalidSampleTime { sample_time_sec } => {
                write!(f, "采样时间无效，必须为非负有限数值：{sample_time_sec}")
            }
            Self::InvalidBeatsPerBar { beats_per_bar } => {
                write!(f, "每小节拍数无效，必须大于零：{beats_per_bar}")
            }
            Self::InvalidDutyCycle { duty_cycle } => {
                write!(f, "方波占空比无效，必须位于零与一之间：{duty_cycle}")
            }
            Self::InvalidSmoothingRatio { smoothing_ratio } => {
                write!(f, "平滑系数无效，必须位于零到一闭区间：{smoothing_ratio}")
            }
            Self::InvalidBaseNormalized { value } => {
                write!(f, "基础归一化参数值无效，必须位于零到一闭区间：{value}")
            }
            Self::InvalidTargetRange { min, max } => {
                write!(f, "目标参数范围无效，下限必须小于上限：[{min}, {max}]")
            }
            Self::InvalidSeed => write!(f, "随机保持种子无效，不能为零"),
        }
    }
}

impl Error for LfoSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoParameterRange {
    pub min: f64,
    pub max: f64,
}

impl LfoParameterRange {
    pub fn validate(&self) -> Result<(), LfoSpecError> {
        if !self.min.is_finite() || !self.max.is_finite() || self.min >= self.max {
            return Err(LfoSpecError::InvalidTargetRange {
                min: self.min,
                max: self.max,
            });
        }
        Ok(())
    }

    pub fn denormalize(&self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        let mapped = self.min + (self.max - self.min) * clamped;
        mapped.clamp(self.min, self.max)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoModulatorConfig {
    pub parameter_id: String,
    pub waveform: LfoWaveform,
    pub sync_division: LfoSyncDivision,
    pub free_rate_hz: f64,
    pub tempo_sync: bool,
    pub polarity: LfoPolarity,
    pub phase_reset_mode: LfoPhaseResetMode,
    pub initial_phase: f64,
    pub depth: f64,
    pub bias: f64,
    pub duty_cycle: f64,
    pub invert: bool,
    pub smoothing_ratio: f64,
    pub seed: u64,
    pub target_range: LfoParameterRange,
    pub base_normalized: f64,
}

impl LfoModulatorConfig {
    pub fn validate(&self) -> Result<(), LfoSpecError> {
        if self.parameter_id.trim().is_empty() {
            return Err(LfoSpecError::InvalidParameterId);
        }
        if !self.free_rate_hz.is_finite() || self.free_rate_hz <= 0.0 {
            return Err(LfoSpecError::InvalidFreeRateHz {
                hz: self.free_rate_hz,
            });
        }
        if !self.initial_phase.is_finite() {
            return Err(LfoSpecError::InvalidPhaseOffset {
                phase_offset: self.initial_phase,
            });
        }
        if !self.depth.is_finite() || self.depth < 0.0 || self.depth > 1.0 {
            return Err(LfoSpecError::InvalidDepth { depth: self.depth });
        }
        if !self.bias.is_finite() || self.bias < -1.0 || self.bias > 1.0 {
            return Err(LfoSpecError::InvalidBias { bias: self.bias });
        }
        if !self.duty_cycle.is_finite() || self.duty_cycle <= 0.0 || self.duty_cycle >= 1.0 {
            return Err(LfoSpecError::InvalidDutyCycle {
                duty_cycle: self.duty_cycle,
            });
        }
        if !self.smoothing_ratio.is_finite()
            || self.smoothing_ratio < 0.0
            || self.smoothing_ratio > 1.0
        {
            return Err(LfoSpecError::InvalidSmoothingRatio {
                smoothing_ratio: self.smoothing_ratio,
            });
        }
        if !self.base_normalized.is_finite()
            || self.base_normalized < 0.0
            || self.base_normalized > 1.0
        {
            return Err(LfoSpecError::InvalidBaseNormalized {
                value: self.base_normalized,
            });
        }
        if self.waveform == LfoWaveform::SampleAndHold && self.seed == 0 {
            return Err(LfoSpecError::InvalidSeed);
        }
        self.target_range.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoEvaluationInput {
    pub bpm: f64,
    pub beat_position: f64,
    pub sample_time_sec: f64,
    pub beats_per_bar: u32,
    pub trigger: Option<LfoResetTrigger>,
}

impl LfoEvaluationInput {
    pub fn validate(&self) -> Result<(), LfoSpecError> {
        if !self.bpm.is_finite() || self.bpm <= 0.0 {
            return Err(LfoSpecError::InvalidTempoBpm { bpm: self.bpm });
        }
        if !self.beat_position.is_finite() || self.beat_position < 0.0 {
            return Err(LfoSpecError::InvalidBeatPosition {
                beat_position: self.beat_position,
            });
        }
        if !self.sample_time_sec.is_finite() || self.sample_time_sec < 0.0 {
            return Err(LfoSpecError::InvalidSampleTime {
                sample_time_sec: self.sample_time_sec,
            });
        }
        if self.beats_per_bar == 0 {
            return Err(LfoSpecError::InvalidBeatsPerBar {
                beats_per_bar: self.beats_per_bar,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfoEvaluationOutput {
    pub wrapped_phase: f64,
    pub cycle_index: u64,
    pub raw_wave: f64,
    pub polarized_wave: f64,
    pub biased_signal: f64,
    pub clamped_depth: f64,
    pub normalized_output: f64,
    pub target_value: f64,
    pub phase_was_reset: bool,
    pub output_was_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoModulatorState {
    pub config: LfoModulatorConfig,
    pub last_phase: f64,
    pub last_normalized_output: f64,
    pub last_cycle_index: u64,
    pub last_bar_index: Option<u64>,
    pub last_beat_index: Option<u64>,
    pub reset_count: u64,
}

impl LfoModulatorState {
    pub fn new(config: LfoModulatorConfig) -> Result<Self, LfoSpecError> {
        config.validate()?;
        let initial_phase = wrap_unit_phase(config.initial_phase);
        let initial_norm = config.base_normalized.clamp(0.0, 1.0);
        Ok(Self {
            config,
            last_phase: initial_phase,
            last_normalized_output: initial_norm,
            last_cycle_index: 0,
            last_bar_index: None,
            last_beat_index: None,
            reset_count: 0,
        })
    }

    pub fn reset_phase(&mut self) {
        self.last_phase = wrap_unit_phase(self.config.initial_phase);
        self.last_cycle_index = 0;
        self.last_bar_index = None;
        self.last_beat_index = None;
        self.last_normalized_output = self.config.base_normalized.clamp(0.0, 1.0);
        self.reset_count = self.reset_count.saturating_add(1);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoModulatorBank {
    entries: BTreeMap<String, LfoModulatorState>,
    max_entries: usize,
}

impl LfoModulatorBank {
    pub fn new(max_entries: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            max_entries,
        }
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn register(&mut self, config: LfoModulatorConfig) -> Result<(), LfoSpecError> {
        if self.entries.len() >= self.max_entries {
            return Err(LfoSpecError::CapacityExceeded {
                max_entries: self.max_entries,
            });
        }
        let id = config.parameter_id.clone();
        if self.entries.contains_key(&id) {
            return Err(LfoSpecError::DuplicateParameterId { parameter_id: id });
        }
        let state = LfoModulatorState::new(config)?;
        self.entries.insert(id, state);
        Ok(())
    }

    pub fn remove(&mut self, parameter_id: &str) -> Result<LfoModulatorState, LfoSpecError> {
        self.entries
            .remove(parameter_id)
            .ok_or_else(|| LfoSpecError::ParameterNotFound {
                parameter_id: parameter_id.to_string(),
            })
    }

    pub fn get(&self, parameter_id: &str) -> Option<&LfoModulatorState> {
        self.entries.get(parameter_id)
    }

    pub fn active_parameter_ids(&self) -> BTreeSet<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn reset_all(&mut self) {
        for state in self.entries.values_mut() {
            state.reset_phase();
        }
    }

    pub fn evaluate_all(
        &mut self,
        input: &LfoEvaluationInput,
    ) -> Result<BTreeMap<String, LfoEvaluationOutput>, LfoSpecError> {
        input.validate()?;
        let mut results = BTreeMap::new();
        for (id, state) in &mut self.entries {
            let output = evaluate_lfo_step(state, input)?;
            results.insert(id.clone(), output);
        }
        Ok(results)
    }
}

pub fn wrap_unit_phase(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    let wrapped = phase.rem_euclid(1.0);
    if wrapped >= 1.0 || wrapped < 0.0 {
        0.0
    } else {
        wrapped
    }
}

pub fn clamp_depth_soft(depth: f64) -> Result<(f64, bool), LfoSpecError> {
    if !depth.is_finite() {
        return Err(LfoSpecError::InvalidDepth { depth });
    }
    let clamped = depth.clamp(0.0, 1.0);
    Ok((clamped, (clamped - depth).abs() > f64::EPSILON))
}

pub fn clamp_bias_soft(bias: f64) -> Result<(f64, bool), LfoSpecError> {
    if !bias.is_finite() {
        return Err(LfoSpecError::InvalidBias { bias });
    }
    let clamped = bias.clamp(-1.0, 1.0);
    Ok((clamped, (clamped - bias).abs() > f64::EPSILON))
}

pub fn sample_and_hold_value(seed: u64, cycle_index: u64) -> f64 {
    let mut z = seed
        .wrapping_add(cycle_index.wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let unit = (z >> 11) as f64 / ((1_u64 << 53) as f64);
    (unit * 2.0 - 1.0).clamp(-1.0, 1.0)
}

pub fn evaluate_waveform(
    waveform: LfoWaveform,
    phase: f64,
    duty_cycle: f64,
    seed: u64,
    cycle_index: u64,
) -> f64 {
    let p = wrap_unit_phase(phase);
    let raw = match waveform {
        LfoWaveform::Sine => (p * core::f64::consts::TAU).sin(),
        LfoWaveform::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        LfoWaveform::SawUp => p * 2.0 - 1.0,
        LfoWaveform::SawDown => 1.0 - p * 2.0,
        LfoWaveform::Square => {
            let duty = duty_cycle.clamp(0.01, 0.99);
            if p < duty { 1.0 } else { -1.0 }
        }
        LfoWaveform::SampleAndHold => sample_and_hold_value(seed, cycle_index),
    };
    raw.clamp(-1.0, 1.0)
}

pub fn apply_polarity(raw_bipolar: f64, polarity: LfoPolarity, invert: bool) -> f64 {
    let signed = if invert { -raw_bipolar } else { raw_bipolar };
    let clamped_bipolar = signed.clamp(-1.0, 1.0);
    match polarity {
        LfoPolarity::Bipolar => clamped_bipolar,
        LfoPolarity::UnipolarPositive => (clamped_bipolar * 0.5 + 0.5).clamp(0.0, 1.0),
        LfoPolarity::UnipolarNegative => (clamped_bipolar * 0.5 - 0.5).clamp(-1.0, 0.0),
    }
}

pub fn apply_bias_and_clamp(polarized: f64, bias: f64, polarity: LfoPolarity) -> (f64, bool) {
    let (low, high) = match polarity {
        LfoPolarity::Bipolar => (-1.0, 1.0),
        LfoPolarity::UnipolarPositive => (0.0, 1.0),
        LfoPolarity::UnipolarNegative => (-1.0, 0.0),
    };
    let shifted = polarized + bias.clamp(-1.0, 1.0);
    let clamped = shifted.clamp(low, high);
    let was_clamped = (clamped - shifted).abs() > 1e-12;
    (clamped, was_clamped)
}

pub fn should_reset_phase(
    mode: LfoPhaseResetMode,
    trigger: Option<LfoResetTrigger>,
    last_bar_index: Option<u64>,
    last_beat_index: Option<u64>,
) -> bool {
    let Some(ev) = trigger else {
        return false;
    };
    match (mode, ev) {
        (LfoPhaseResetMode::FreeRun, _) => false,
        (LfoPhaseResetMode::TransportStart, LfoResetTrigger::TransportStart) => true,
        (LfoPhaseResetMode::NoteTrigger, LfoResetTrigger::NoteOn) => true,
        (LfoPhaseResetMode::BarBoundary, LfoResetTrigger::BarCrossed { bar_index }) => {
            last_bar_index != Some(bar_index)
        }
        (LfoPhaseResetMode::BeatBoundary, LfoResetTrigger::BeatCrossed { beat_index }) => {
            last_beat_index != Some(beat_index)
        }
        _ => false,
    }
}

pub fn evaluate_lfo_step(
    state: &mut LfoModulatorState,
    input: &LfoEvaluationInput,
) -> Result<LfoEvaluationOutput, LfoSpecError> {
    state.config.validate()?;
    input.validate()?;

    let current_bar = (input.beat_position / f64::from(input.beats_per_bar)).floor() as u64;
    let current_beat = input.beat_position.floor() as u64;

    let phase_was_reset = should_reset_phase(
        state.config.phase_reset_mode,
        input.trigger,
        state.last_bar_index,
        state.last_beat_index,
    );

    let (raw_phase, cycle_index) = if phase_was_reset {
        state.reset_count = state.reset_count.saturating_add(1);
        (wrap_unit_phase(state.config.initial_phase), 0_u64)
    } else if state.config.tempo_sync {
        let division_beats = state.config.sync_division.beats();
        let cycles = input.beat_position / division_beats;
        let phase = wrap_unit_phase(cycles + state.config.initial_phase);
        let idx = cycles.floor().max(0.0) as u64;
        (phase, idx)
    } else {
        let cycles = input.sample_time_sec * state.config.free_rate_hz;
        let phase = wrap_unit_phase(cycles + state.config.initial_phase);
        let idx = cycles.floor().max(0.0) as u64;
        (phase, idx)
    };

    let raw_wave = evaluate_waveform(
        state.config.waveform,
        raw_phase,
        state.config.duty_cycle,
        state.config.seed,
        cycle_index,
    );
    let polarized_wave = apply_polarity(raw_wave, state.config.polarity, state.config.invert);
    let (biased_signal, bias_clamped) =
        apply_bias_and_clamp(polarized_wave, state.config.bias, state.config.polarity);

    let (clamped_depth, depth_clamped) = clamp_depth_soft(state.config.depth)?;
    let candidate_norm = state.config.base_normalized + biased_signal * clamped_depth;
    let clamped_norm = candidate_norm.clamp(0.0, 1.0);
    let norm_clamped = (clamped_norm - candidate_norm).abs() > 1e-12;

    let alpha = state.config.smoothing_ratio.clamp(0.0, 1.0);
    let smoothed_norm =
        (state.last_normalized_output * alpha + clamped_norm * (1.0 - alpha)).clamp(0.0, 1.0);
    let target_value = state.config.target_range.denormalize(smoothed_norm);

    state.last_phase = raw_phase;
    state.last_normalized_output = smoothed_norm;
    state.last_cycle_index = cycle_index;
    state.last_bar_index = Some(current_bar);
    state.last_beat_index = Some(current_beat);

    Ok(LfoEvaluationOutput {
        wrapped_phase: raw_phase,
        cycle_index,
        raw_wave,
        polarized_wave,
        biased_signal,
        clamped_depth,
        normalized_output: smoothed_norm,
        target_value,
        phase_was_reset,
        output_was_clamped: bias_clamped || depth_clamped || norm_clamped,
    })
}

pub fn plan_sync_reset_points(
    bpm: f64,
    beats_per_bar: u32,
    division: LfoSyncDivision,
    start_beat: f64,
    end_beat: f64,
) -> Result<Vec<f64>, LfoSpecError> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(LfoSpecError::InvalidTempoBpm { bpm });
    }
    if beats_per_bar == 0 {
        return Err(LfoSpecError::InvalidBeatsPerBar { beats_per_bar });
    }
    if !start_beat.is_finite() || start_beat < 0.0 {
        return Err(LfoSpecError::InvalidBeatPosition {
            beat_position: start_beat,
        });
    }
    if !end_beat.is_finite() || end_beat < start_beat {
        return Err(LfoSpecError::InvalidBeatPosition {
            beat_position: end_beat,
        });
    }
    let step = division.beats();
    let first_index = (start_beat / step).ceil() as u64;
    let mut points = Vec::new();
    let mut idx = first_index;
    loop {
        let pos = (idx as f64) * step;
        if pos > end_beat + 1e-9 || points.len() >= 1024 {
            break;
        }
        points.push(pos);
        idx = idx.saturating_add(1);
    }
    Ok(points)
}

#[cfg(test)]
mod tests;
