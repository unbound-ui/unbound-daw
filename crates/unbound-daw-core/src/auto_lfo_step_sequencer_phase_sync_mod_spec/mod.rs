use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_FREE_HZ: f64 = 0.001;
const MAX_FREE_HZ: f64 = 1000.0;
const MAX_BPM: f64 = 999.0;
const MAX_BEATS_PER_BAR: f64 = 32.0;
const MIN_STEP_COUNT: usize = 1;
const MAX_STEP_COUNT: usize = 32;
const MIN_PULSE_WIDTH: f64 = 0.01;
const MAX_PULSE_WIDTH: f64 = 0.99;

#[derive(Debug, Clone, PartialEq)]
pub enum ModSpecError {
    InvalidFrequencyHz(f64),
    InvalidBpm(f64),
    InvalidBeatsPerBar(f64),
    InvalidSampleRateHz(f64),
    InvalidSongBeat(f64),
    InvalidPhaseOffset(f64),
    InvalidPulseWidth(f64),
    InvalidStepCount(usize),
    InvalidStepValue { index: usize, value: f64 },
    InvalidGlide(f64),
    InvalidDepth(f64),
    InvalidOutputBias(f64),
    InvalidFadeDuration(f64),
    InvalidElapsedTime(f64),
    ModulatorNotFound(String),
}

impl fmt::Display for ModSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFrequencyHz(hz) => {
                write!(
                    f,
                    "自由频率非法：{hz} Hz，必须在 {MIN_FREE_HZ}..={MAX_FREE_HZ} 之间且为有限数值"
                )
            }
            Self::InvalidBpm(bpm) => {
                write!(f, "宿主速度非法：{bpm} BPM，必须大于 0 且不超过 {MAX_BPM}")
            }
            Self::InvalidBeatsPerBar(beats) => {
                write!(
                    f,
                    "每小节拍数非法：{beats}，必须大于 0 且不超过 {MAX_BEATS_PER_BAR}"
                )
            }
            Self::InvalidSampleRateHz(sr) => {
                write!(f, "采样率非法：{sr} Hz，必须为大于 0 的有限数值")
            }
            Self::InvalidSongBeat(beat) => {
                write!(f, "乐曲拍位非法：{beat}，必须为有限数值")
            }
            Self::InvalidPhaseOffset(offset) => {
                write!(f, "相位偏移非法：{offset}，必须为有限数值")
            }
            Self::InvalidPulseWidth(pw) => {
                write!(
                    f,
                    "脉宽非法：{pw}，必须在 {MIN_PULSE_WIDTH}..={MAX_PULSE_WIDTH} 之间"
                )
            }
            Self::InvalidStepCount(count) => {
                write!(
                    f,
                    "步进数量非法：{count}，必须在 {MIN_STEP_COUNT}..={MAX_STEP_COUNT} 之间"
                )
            }
            Self::InvalidStepValue { index, value } => {
                write!(
                    f,
                    "第 {index} 步数值非法：{value}，必须在 -1.0..=1.0 之间且为有限数值"
                )
            }
            Self::InvalidGlide(glide) => {
                write!(f, "步进滑音系数非法：{glide}，必须在 0.0..=1.0 之间")
            }
            Self::InvalidDepth(depth) => {
                write!(f, "调制深度非法：{depth}，必须在 0.0..=1.0 之间")
            }
            Self::InvalidOutputBias(bias) => {
                write!(f, "输出偏置非法：{bias}，必须在 -1.0..=1.0 之间")
            }
            Self::InvalidFadeDuration(sec) => {
                write!(f, "淡入时长非法：{sec} 秒，必须为大于等于 0 的有限数值")
            }
            Self::InvalidElapsedTime(sec) => {
                write!(f, "已流逝时间非法：{sec} 秒，必须为大于等于 0 的有限数值")
            }
            Self::ModulatorNotFound(name) => {
                write!(f, "未找到调制器：{name}")
            }
        }
    }
}

impl std::error::Error for ModSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncSubdivision {
    Bar8,
    Bar4,
    Bar2,
    Bar1,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl SyncSubdivision {
    pub fn base_beats(self, beats_per_bar: f64) -> f64 {
        match self {
            Self::Bar8 => 8.0 * beats_per_bar,
            Self::Bar4 => 4.0 * beats_per_bar,
            Self::Bar2 => 2.0 * beats_per_bar,
            Self::Bar1 => beats_per_bar,
            Self::Half => 2.0,
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
            Self::SixtyFourth => 0.0625,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncModifier {
    Straight,
    Dotted,
    Triplet,
}

impl SyncModifier {
    pub fn factor(self) -> f64 {
        match self {
            Self::Straight => 1.0,
            Self::Dotted => 1.5,
            Self::Triplet => 2.0 / 3.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfoRateMode {
    FreeHz {
        hz: f64,
    },
    BeatSync {
        subdivision: SyncSubdivision,
        modifier: SyncModifier,
    },
}

impl LfoRateMode {
    pub fn validate(self) -> Result<(), ModSpecError> {
        match self {
            Self::FreeHz { hz } => {
                if !hz.is_finite() || !(MIN_FREE_HZ..=MAX_FREE_HZ).contains(&hz) {
                    return Err(ModSpecError::InvalidFrequencyHz(hz));
                }
                Ok(())
            }
            Self::BeatSync { .. } => Ok(()),
        }
    }

    pub fn period_beats(self, pos: &TransportPosition) -> Result<f64, ModSpecError> {
        pos.validate()?;
        self.validate()?;
        match self {
            Self::FreeHz { hz } => Ok(pos.bpm / (60.0 * hz)),
            Self::BeatSync {
                subdivision,
                modifier,
            } => Ok(subdivision.base_beats(pos.beats_per_bar) * modifier.factor()),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepSequenceConfig {
    steps: Vec<f64>,
    glide: f64,
}

impl StepSequenceConfig {
    pub fn new(steps: Vec<f64>, glide: f64) -> Result<Self, ModSpecError> {
        if !(MIN_STEP_COUNT..=MAX_STEP_COUNT).contains(&steps.len()) {
            return Err(ModSpecError::InvalidStepCount(steps.len()));
        }
        for (index, value) in steps.iter().copied().enumerate() {
            if !value.is_finite() || !(-1.0..=1.0).contains(&value) {
                return Err(ModSpecError::InvalidStepValue { index, value });
            }
        }
        if !glide.is_finite() || !(0.0..=1.0).contains(&glide) {
            return Err(ModSpecError::InvalidGlide(glide));
        }
        Ok(Self { steps, glide })
    }

    pub fn steps(&self) -> &[f64] {
        &self.steps
    }

    pub fn glide(&self) -> f64 {
        self.glide
    }

    pub fn active_step_indices(&self) -> BTreeSet<usize> {
        self.steps
            .iter()
            .enumerate()
            .filter_map(|(idx, val)| if val.abs() > 0.0 { Some(idx) } else { None })
            .collect()
    }

    pub fn evaluate(&self, phase: f64) -> f64 {
        let len = self.steps.len();
        let wrapped = wrap_unit_phase(phase);
        let scaled = wrapped * (len as f64);
        let idx = (scaled.floor() as usize) % len;
        let frac = scaled - scaled.floor();
        let curr = self.steps[idx];
        let prev = self.steps[(idx + len - 1) % len];
        if self.glide <= 0.0 || frac >= self.glide {
            curr
        } else {
            let t = frac / self.glide;
            let smooth = t * t * (3.0 - 2.0 * t);
            prev + (curr - prev) * smooth
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Waveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square { pulse_width: f64 },
    DeterministicSampleAndHold { seed: u64 },
    StepSequencer(StepSequenceConfig),
}

impl Waveform {
    pub fn validate(&self) -> Result<(), ModSpecError> {
        match self {
            Self::Square { pulse_width } => {
                if !pulse_width.is_finite()
                    || !(MIN_PULSE_WIDTH..=MAX_PULSE_WIDTH).contains(pulse_width)
                {
                    return Err(ModSpecError::InvalidPulseWidth(*pulse_width));
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    pub fn evaluate(&self, phase: f64, cycle_index: i64) -> f64 {
        let p = wrap_unit_phase(phase);
        match self {
            Self::Sine => (2.0 * PI * p).sin(),
            Self::Triangle => {
                if p < 0.25 {
                    4.0 * p
                } else if p < 0.75 {
                    2.0 - 4.0 * p
                } else {
                    4.0 * p - 4.0
                }
            }
            Self::SawUp => 2.0 * p - 1.0,
            Self::SawDown => 1.0 - 2.0 * p,
            Self::Square { pulse_width } => {
                if p < *pulse_width {
                    1.0
                } else {
                    -1.0
                }
            }
            Self::DeterministicSampleAndHold { seed } => deterministic_sh(*seed, cycle_index),
            Self::StepSequencer(cfg) => cfg.evaluate(p),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Polarity {
    Bipolar,
    Unipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    SmoothStep,
    Exponential,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FadeInEnvelope {
    duration_sec: f64,
    curve: FadeCurve,
}

impl FadeInEnvelope {
    pub fn new(duration_sec: f64, curve: FadeCurve) -> Result<Self, ModSpecError> {
        if !duration_sec.is_finite() || duration_sec < 0.0 {
            return Err(ModSpecError::InvalidFadeDuration(duration_sec));
        }
        Ok(Self {
            duration_sec,
            curve,
        })
    }

    pub fn gain(&self, elapsed_sec: f64) -> Result<f64, ModSpecError> {
        if !elapsed_sec.is_finite() || elapsed_sec < 0.0 {
            return Err(ModSpecError::InvalidElapsedTime(elapsed_sec));
        }
        if self.duration_sec == 0.0 || elapsed_sec >= self.duration_sec {
            return Ok(1.0);
        }
        let t = (elapsed_sec / self.duration_sec).clamp(0.0, 1.0);
        let shaped = match self.curve {
            FadeCurve::Linear => t,
            FadeCurve::SmoothStep => t * t * (3.0 - 2.0 * t),
            FadeCurve::Exponential => t * t * t,
        };
        Ok(shaped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransportPosition {
    pub sample_index: u64,
    pub song_beat: f64,
    pub bpm: f64,
    pub beats_per_bar: f64,
    pub sample_rate_hz: f64,
}

impl TransportPosition {
    pub fn validate(&self) -> Result<(), ModSpecError> {
        if !self.song_beat.is_finite() {
            return Err(ModSpecError::InvalidSongBeat(self.song_beat));
        }
        if !self.bpm.is_finite() || self.bpm <= 0.0 || self.bpm > MAX_BPM {
            return Err(ModSpecError::InvalidBpm(self.bpm));
        }
        if !self.beats_per_bar.is_finite()
            || self.beats_per_bar <= 0.0
            || self.beats_per_bar > MAX_BEATS_PER_BAR
        {
            return Err(ModSpecError::InvalidBeatsPerBar(self.beats_per_bar));
        }
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(ModSpecError::InvalidSampleRateHz(self.sample_rate_hz));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseState {
    pub phase: f64,
    pub cycle_index: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoModulator {
    pub rate: LfoRateMode,
    pub waveform: Waveform,
    pub polarity: Polarity,
    pub phase_offset: f64,
    pub depth: f64,
    pub output_bias: f64,
    pub fade_in: FadeInEnvelope,
    state: PhaseState,
}

impl LfoModulator {
    pub fn new(
        rate: LfoRateMode,
        waveform: Waveform,
        polarity: Polarity,
        phase_offset: f64,
        depth: f64,
        output_bias: f64,
        fade_in: FadeInEnvelope,
    ) -> Result<Self, ModSpecError> {
        rate.validate()?;
        waveform.validate()?;
        if !phase_offset.is_finite() {
            return Err(ModSpecError::InvalidPhaseOffset(phase_offset));
        }
        if !depth.is_finite() || !(0.0..=1.0).contains(&depth) {
            return Err(ModSpecError::InvalidDepth(depth));
        }
        if !output_bias.is_finite() || !(-1.0..=1.0).contains(&output_bias) {
            return Err(ModSpecError::InvalidOutputBias(output_bias));
        }
        Ok(Self {
            rate,
            waveform,
            polarity,
            phase_offset,
            depth,
            output_bias,
            fade_in,
            state: PhaseState {
                phase: wrap_unit_phase(phase_offset),
                cycle_index: 0,
            },
        })
    }

    pub fn phase_state(&self) -> PhaseState {
        self.state
    }

    pub fn compute_phase_at(&self, pos: &TransportPosition) -> Result<PhaseState, ModSpecError> {
        pos.validate()?;
        self.rate.validate()?;
        let total_cycles = match self.rate {
            LfoRateMode::FreeHz { hz } => {
                let seconds = (pos.sample_index as f64) / pos.sample_rate_hz;
                seconds * hz + self.phase_offset
            }
            LfoRateMode::BeatSync {
                subdivision,
                modifier,
            } => {
                let period = subdivision.base_beats(pos.beats_per_bar) * modifier.factor();
                pos.song_beat / period + self.phase_offset
            }
        };
        let cycle_index = total_cycles.floor() as i64;
        let phase = wrap_unit_phase(total_cycles);
        Ok(PhaseState { phase, cycle_index })
    }

    pub fn lock_to_position(
        &mut self,
        pos: &TransportPosition,
    ) -> Result<PhaseState, ModSpecError> {
        let locked = self.compute_phase_at(pos)?;
        self.state = locked;
        Ok(locked)
    }

    pub fn evaluate_at_position(
        &self,
        pos: &TransportPosition,
        elapsed_from_trigger_sec: f64,
    ) -> Result<f64, ModSpecError> {
        let phase_state = self.compute_phase_at(pos)?;
        self.evaluate_from_state(phase_state, elapsed_from_trigger_sec)
    }

    pub fn evaluate_current(&self, elapsed_from_trigger_sec: f64) -> Result<f64, ModSpecError> {
        self.evaluate_from_state(self.state, elapsed_from_trigger_sec)
    }

    fn evaluate_from_state(
        &self,
        phase_state: PhaseState,
        elapsed_from_trigger_sec: f64,
    ) -> Result<f64, ModSpecError> {
        let raw = self
            .waveform
            .evaluate(phase_state.phase, phase_state.cycle_index);
        let fade = self.fade_in.gain(elapsed_from_trigger_sec)?;
        let scaled = match self.polarity {
            Polarity::Bipolar => raw * self.depth * fade,
            Polarity::Unipolar => ((raw + 1.0) * 0.5) * self.depth * fade,
        };
        Ok((scaled + self.output_bias).clamp(-1.0, 1.0))
    }
}

#[derive(Debug, Clone, Default)]
pub struct ModulatorBank {
    entries: BTreeMap<String, LfoModulator>,
}

impl ModulatorBank {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, name: impl Into<String>, modulator: LfoModulator) {
        self.entries.insert(name.into(), modulator);
    }

    pub fn lock_all(
        &mut self,
        pos: &TransportPosition,
    ) -> Result<BTreeMap<String, PhaseState>, ModSpecError> {
        let mut locked = BTreeMap::new();
        for (name, modulator) in &mut self.entries {
            let state = modulator.lock_to_position(pos)?;
            locked.insert(name.clone(), state);
        }
        Ok(locked)
    }

    pub fn evaluate_one(
        &self,
        name: &str,
        pos: &TransportPosition,
        elapsed_sec: f64,
    ) -> Result<f64, ModSpecError> {
        let modulator = self
            .entries
            .get(name)
            .ok_or_else(|| ModSpecError::ModulatorNotFound(name.to_owned()))?;
        modulator.evaluate_at_position(pos, elapsed_sec)
    }

    pub fn snapshot_diagnostics(
        &self,
        pos: &TransportPosition,
        elapsed_sec: f64,
    ) -> Result<BTreeMap<String, f64>, ModSpecError> {
        let mut out = BTreeMap::new();
        for (name, modulator) in &self.entries {
            let value = modulator.evaluate_at_position(pos, elapsed_sec)?;
            out.insert(format!("{name}:输出值"), value);
        }
        Ok(out)
    }
}

fn wrap_unit_phase(value: f64) -> f64 {
    let wrapped = value.rem_euclid(1.0);
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

fn deterministic_sh(seed: u64, cycle_index: i64) -> f64 {
    let mut z = seed ^ (cycle_index as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let normalized = (z as f64) / (u64::MAX as f64);
    normalized * 2.0 - 1.0
}

#[cfg(test)]
mod tests;
