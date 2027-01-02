use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 300.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_STEPS: usize = 64;
const MAX_SWING_PERCENT: f64 = 75.0;
const MAX_GLIDE_MS: f64 = 2_000.0;
const MIN_GATE_RATIO: f64 = 0.05;
const SECONDS_PER_MINUTE: f64 = 60.0;
const MS_PER_SECOND: f64 = 1_000.0;
const DEFAULT_RNG_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepDivision {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    TripletEighth,
    TripletSixteenth,
    DottedEighth,
    DottedQuarter,
}

impl StepDivision {
    pub fn beats_per_step(&self) -> f64 {
        match self {
            Self::Quarter => 1.0,
            Self::Eighth => 0.5,
            Self::Sixteenth => 0.25,
            Self::ThirtySecond => 0.125,
            Self::TripletEighth => 1.0 / 3.0,
            Self::TripletSixteenth => 1.0 / 6.0,
            Self::DottedEighth => 0.75,
            Self::DottedQuarter => 1.5,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
            Self::Sixteenth => "1/16",
            Self::ThirtySecond => "1/32",
            Self::TripletEighth => "1/8T",
            Self::TripletSixteenth => "1/16T",
            Self::DottedEighth => "1/8D",
            Self::DottedQuarter => "1/4D",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StepDirection {
    Forward,
    Backward,
    PingPong,
    RandomSeeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GlideCurve {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TriggerMode {
    FreeRun,
    HostSync,
    NoteRetrig,
    TransportReset,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepEntry {
    pub index: usize,
    pub level: f64,
    pub gate_ratio: f64,
    pub glide_ms: Option<f64>,
    pub probability: f64,
    pub accent: bool,
}

impl StepEntry {
    pub fn new(index: usize, level: f64) -> Self {
        Self {
            index,
            level,
            gate_ratio: 1.0,
            glide_ms: None,
            probability: 1.0,
            accent: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepModulatorConfig {
    pub pattern_id: String,
    pub bpm: f64,
    pub division: StepDivision,
    pub direction: StepDirection,
    pub trigger_mode: TriggerMode,
    pub glide_curve: GlideCurve,
    pub default_glide_ms: f64,
    pub swing_percent: f64,
    pub step_count: usize,
    pub phase_offset_beats: f64,
    pub sample_rate_hz: f64,
    pub steps: Vec<StepEntry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepTriggerState {
    pub current_step: usize,
    pub direction_sign: i8,
    pub active_value: f64,
    pub target_value: f64,
    pub start_value: f64,
    pub glide_elapsed_samples: usize,
    pub glide_total_samples: usize,
    pub elapsed_beats: f64,
    pub trigger_count: u64,
    pub rng_state: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepScheduleEntry {
    pub step_index: usize,
    pub start_beat: f64,
    pub duration_beats: f64,
    pub gate_end_beat: f64,
    pub value: f64,
    pub effective_glide_ms: f64,
    pub accent: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepModulatorSnapshot {
    pub frame_index: usize,
    pub step_index: usize,
    pub raw_value: f64,
    pub smoothed_value: f64,
    pub gate_open: bool,
    pub accented: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepPresetSummary {
    pub pattern_id: String,
    pub step_count: usize,
    pub active_steps: usize,
    pub accented_steps: usize,
    pub min_level: f64,
    pub max_level: f64,
    pub avg_level: f64,
    pub total_beats: f64,
    pub has_glide: bool,
    pub tags: BTreeSet<String>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StepModulatorError {
    EmptyPatternId,
    InvalidBpm,
    InvalidSampleRate,
    InvalidStepCount,
    StepLengthMismatch { declared: usize, actual: usize },
    DuplicateStepIndex { index: usize },
    StepIndexOutOfRange { index: usize, limit: usize },
    InvalidStepLevel { index: usize },
    InvalidGateRatio { index: usize },
    InvalidGlideMs { index: Option<usize> },
    InvalidProbability { index: usize },
    InvalidSwingPercent,
    InvalidPhaseOffset,
    InvalidBeatPosition,
    InvalidFrameCount,
}

impl fmt::Display for StepModulatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPatternId => write!(f, "步进调制器模板标识不能为空"),
            Self::InvalidBpm => write!(f, "速度参数超出有效范围（20.0 至 300.0 BPM）"),
            Self::InvalidSampleRate => write!(f, "采样率超出有效范围（8000 至 384000 Hz）"),
            Self::InvalidStepCount => write!(f, "步数必须介于 1 与 64 之间"),
            Self::StepLengthMismatch { declared, actual } => {
                write!(f, "声明步数为 {}，实际步长条目为 {}", declared, actual)
            }
            Self::DuplicateStepIndex { index } => write!(f, "存在重复的步进索引：{}", index),
            Self::StepIndexOutOfRange { index, limit } => {
                write!(f, "步进索引 {} 超出范围（上限 {}）", index, limit)
            }
            Self::InvalidStepLevel { index } => {
                write!(f, "步进 {} 的调制电平超出 [-1.0, 1.0] 或非有限数值", index)
            }
            Self::InvalidGateRatio { index } => {
                write!(f, "步进 {} 的门限比例超出 [0.05, 1.0] 或非有限数值", index)
            }
            Self::InvalidGlideMs { index: Some(i) } => {
                write!(
                    f,
                    "步进 {} 的滑音时间超出 [0.0, 2000.0] 毫秒或非有限数值",
                    i
                )
            }
            Self::InvalidGlideMs { index: None } => {
                write!(f, "默认滑音时间超出 [0.0, 2000.0] 毫秒或非有限数值")
            }
            Self::InvalidProbability { index } => {
                write!(f, "步进 {} 的触发概率超出 [0.0, 1.0] 或非有限数值", index)
            }
            Self::InvalidSwingPercent => {
                write!(f, "摇摆比例超出 [0.0, 75.0] 百分比或非有限数值")
            }
            Self::InvalidPhaseOffset => write!(f, "相位偏移必须为非负有限数值"),
            Self::InvalidBeatPosition => write!(f, "节拍位置必须为非负有限数值"),
            Self::InvalidFrameCount => write!(f, "采样帧数量必须大于 0"),
        }
    }
}

impl std::error::Error for StepModulatorError {}

pub fn clamp_level(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(-1.0, 1.0)
}

pub fn beats_to_ms(beats: f64, bpm: f64) -> f64 {
    if !beats.is_finite() || !bpm.is_finite() || bpm <= 0.0 || beats <= 0.0 {
        return 0.0;
    }
    (beats * SECONDS_PER_MINUTE / bpm) * MS_PER_SECOND
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: f64) -> usize {
    if !ms.is_finite() || !sample_rate_hz.is_finite() || ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0;
    }
    ((ms / MS_PER_SECOND) * sample_rate_hz).round() as usize
}

pub fn validate_config(config: &StepModulatorConfig) -> Result<(), StepModulatorError> {
    if config.pattern_id.trim().is_empty() {
        return Err(StepModulatorError::EmptyPatternId);
    }
    if !config.bpm.is_finite() || config.bpm < MIN_BPM || config.bpm > MAX_BPM {
        return Err(StepModulatorError::InvalidBpm);
    }
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(StepModulatorError::InvalidSampleRate);
    }
    if config.step_count == 0 || config.step_count > MAX_STEPS {
        return Err(StepModulatorError::InvalidStepCount);
    }
    if config.steps.len() != config.step_count {
        return Err(StepModulatorError::StepLengthMismatch {
            declared: config.step_count,
            actual: config.steps.len(),
        });
    }
    if !config.default_glide_ms.is_finite()
        || config.default_glide_ms < 0.0
        || config.default_glide_ms > MAX_GLIDE_MS
    {
        return Err(StepModulatorError::InvalidGlideMs { index: None });
    }
    if !config.swing_percent.is_finite()
        || config.swing_percent < 0.0
        || config.swing_percent > MAX_SWING_PERCENT
    {
        return Err(StepModulatorError::InvalidSwingPercent);
    }
    if !config.phase_offset_beats.is_finite() || config.phase_offset_beats < 0.0 {
        return Err(StepModulatorError::InvalidPhaseOffset);
    }

    let mut seen_indices = BTreeSet::new();
    for step in &config.steps {
        if step.index >= config.step_count {
            return Err(StepModulatorError::StepIndexOutOfRange {
                index: step.index,
                limit: config.step_count,
            });
        }
        if !seen_indices.insert(step.index) {
            return Err(StepModulatorError::DuplicateStepIndex { index: step.index });
        }
        if !step.level.is_finite() || step.level < -1.0 || step.level > 1.0 {
            return Err(StepModulatorError::InvalidStepLevel { index: step.index });
        }
        if !step.gate_ratio.is_finite() || step.gate_ratio < MIN_GATE_RATIO || step.gate_ratio > 1.0
        {
            return Err(StepModulatorError::InvalidGateRatio { index: step.index });
        }
        if let Some(glide) = step.glide_ms
            && (!glide.is_finite() || glide < 0.0 || glide > MAX_GLIDE_MS)
        {
            return Err(StepModulatorError::InvalidGlideMs {
                index: Some(step.index),
            });
        }
        if !step.probability.is_finite() || step.probability < 0.0 || step.probability > 1.0 {
            return Err(StepModulatorError::InvalidProbability { index: step.index });
        }
    }

    Ok(())
}

pub fn step_duration_beats(
    division: StepDivision,
    swing_percent: f64,
    step_index: usize,
) -> Result<f64, StepModulatorError> {
    if !swing_percent.is_finite() || swing_percent < 0.0 || swing_percent > MAX_SWING_PERCENT {
        return Err(StepModulatorError::InvalidSwingPercent);
    }
    let base = division.beats_per_step();
    let ratio = (swing_percent / 100.0) * 0.5;
    if step_index % 2 == 0 {
        Ok(base * (1.0 + ratio))
    } else {
        Ok(base * (1.0 - ratio))
    }
}

pub fn effective_glide_ms(step: &StepEntry, default_glide_ms: f64, max_step_ms: f64) -> f64 {
    let raw = step.glide_ms.unwrap_or(default_glide_ms);
    if !raw.is_finite() || raw <= 0.0 || !max_step_ms.is_finite() || max_step_ms <= 0.0 {
        return 0.0;
    }
    raw.min(max_step_ms).min(MAX_GLIDE_MS)
}

pub fn apply_glide_curve(curve: GlideCurve, start: f64, target: f64, progress: f64) -> f64 {
    let t = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        1.0
    };
    let shaped = match curve {
        GlideCurve::Linear => t,
        GlideCurve::Exponential => t * t,
        GlideCurve::Logarithmic => 1.0 - (1.0 - t) * (1.0 - t),
        GlideCurve::SCurve => t * t * (3.0 - 2.0 * t),
        GlideCurve::Hold => {
            if t >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
    };
    start + (target - start) * shaped
}

fn next_rng_u64(state: u64) -> u64 {
    let mut x = if state == 0 { DEFAULT_RNG_SEED } else { state };
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    x
}

pub fn next_step_index(
    current: usize,
    step_count: usize,
    direction: StepDirection,
    direction_sign: i8,
    rng_state: u64,
) -> (usize, i8, u64) {
    if step_count <= 1 {
        return (0, 1, rng_state);
    }
    let clamped = current % step_count;
    match direction {
        StepDirection::Forward => ((clamped + 1) % step_count, 1, rng_state),
        StepDirection::Backward => {
            let next = if clamped == 0 {
                step_count - 1
            } else {
                clamped - 1
            };
            (next, -1, rng_state)
        }
        StepDirection::PingPong => {
            let mut sign = if direction_sign < 0 { -1 } else { 1 };
            let next = if sign > 0 {
                if clamped + 1 >= step_count {
                    sign = -1;
                    clamped - 1
                } else {
                    clamped + 1
                }
            } else if clamped == 0 {
                sign = 1;
                1
            } else {
                clamped - 1
            };
            (next, sign, rng_state)
        }
        StepDirection::RandomSeeded => {
            let next_seed = next_rng_u64(rng_state);
            let next = (next_seed as usize) % step_count;
            (next, direction_sign, next_seed)
        }
    }
}

fn ordered_steps(config: &StepModulatorConfig) -> BTreeMap<usize, &StepEntry> {
    let mut ordered = BTreeMap::new();
    for step in &config.steps {
        ordered.insert(step.index, step);
    }
    ordered
}

pub fn build_schedule(
    config: &StepModulatorConfig,
) -> Result<Vec<StepScheduleEntry>, StepModulatorError> {
    validate_config(config)?;
    let ordered = ordered_steps(config);
    let mut schedule = Vec::with_capacity(config.step_count);
    let mut cursor_beat = config.phase_offset_beats;

    for idx in 0..config.step_count {
        let Some(step) = ordered.get(&idx) else {
            return Err(StepModulatorError::StepIndexOutOfRange {
                index: idx,
                limit: config.step_count,
            });
        };
        let duration_beats = step_duration_beats(config.division, config.swing_percent, idx)?;
        let step_ms = beats_to_ms(duration_beats, config.bpm);
        let glide = effective_glide_ms(step, config.default_glide_ms, step_ms);
        let gate_end_beat = cursor_beat + duration_beats * step.gate_ratio;
        schedule.push(StepScheduleEntry {
            step_index: idx,
            start_beat: cursor_beat,
            duration_beats,
            gate_end_beat,
            value: step.level,
            effective_glide_ms: glide,
            accent: step.accent,
        });
        cursor_beat += duration_beats;
    }

    Ok(schedule)
}

pub fn reset_state(
    config: &StepModulatorConfig,
    beat_position: f64,
    note_retrig: bool,
) -> Result<StepTriggerState, StepModulatorError> {
    validate_config(config)?;
    if !beat_position.is_finite() || beat_position < 0.0 {
        return Err(StepModulatorError::InvalidBeatPosition);
    }

    let ordered = ordered_steps(config);
    let (start_index, sign) = match config.trigger_mode {
        TriggerMode::NoteRetrig if note_retrig => match config.direction {
            StepDirection::Backward => (config.step_count - 1, -1i8),
            _ => (0, 1i8),
        },
        TriggerMode::TransportReset => match config.direction {
            StepDirection::Backward => (config.step_count - 1, -1i8),
            _ => (0, 1i8),
        },
        TriggerMode::HostSync | TriggerMode::FreeRun | TriggerMode::NoteRetrig => {
            let step_beats = config.division.beats_per_step();
            let raw_steps = ((beat_position + config.phase_offset_beats) / step_beats).floor();
            let offset = (raw_steps.max(0.0) as usize) % config.step_count;
            match config.direction {
                StepDirection::Backward => (config.step_count - 1 - offset, -1i8),
                _ => (offset, 1i8),
            }
        }
    };

    let initial_level = ordered
        .get(&start_index)
        .map(|s| s.level)
        .unwrap_or_default();

    Ok(StepTriggerState {
        current_step: start_index,
        direction_sign: sign,
        active_value: initial_level,
        target_value: initial_level,
        start_value: initial_level,
        glide_elapsed_samples: 0,
        glide_total_samples: 0,
        elapsed_beats: beat_position,
        trigger_count: 1,
        rng_state: DEFAULT_RNG_SEED,
    })
}

pub fn advance_frames(
    config: &StepModulatorConfig,
    state: &mut StepTriggerState,
    frame_count: usize,
) -> Result<Vec<StepModulatorSnapshot>, StepModulatorError> {
    validate_config(config)?;
    if frame_count == 0 {
        return Err(StepModulatorError::InvalidFrameCount);
    }

    let ordered = ordered_steps(config);
    let beats_per_frame = config.bpm / (SECONDS_PER_MINUTE * config.sample_rate_hz);
    let mut snapshots = Vec::with_capacity(frame_count);
    let mut step_elapsed_beats = 0.0;

    for frame_index in 0..frame_count {
        let step_dur =
            step_duration_beats(config.division, config.swing_percent, state.current_step)?;
        if step_elapsed_beats >= step_dur {
            step_elapsed_beats -= step_dur;
            let (next_idx, next_sign, next_rng) = next_step_index(
                state.current_step,
                config.step_count,
                config.direction,
                state.direction_sign,
                state.rng_state,
            );
            state.current_step = next_idx;
            state.direction_sign = next_sign;
            state.rng_state = next_rng;
            state.trigger_count = state.trigger_count.saturating_add(1);

            if let Some(next_step) = ordered.get(&state.current_step) {
                let next_dur =
                    step_duration_beats(config.division, config.swing_percent, state.current_step)?;
                let max_step_ms = beats_to_ms(next_dur, config.bpm);
                let glide_ms = effective_glide_ms(next_step, config.default_glide_ms, max_step_ms);
                state.start_value = state.active_value;
                state.target_value = next_step.level;
                state.glide_elapsed_samples = 0;
                state.glide_total_samples = ms_to_samples(glide_ms, config.sample_rate_hz);
            }
        }

        let current_step_ref = ordered.get(&state.current_step).copied();
        let raw_value = current_step_ref.map(|s| s.level).unwrap_or_default();
        let gate_ratio = current_step_ref.map(|s| s.gate_ratio).unwrap_or(1.0);
        let accented = current_step_ref.map(|s| s.accent).unwrap_or(false);
        let current_dur =
            step_duration_beats(config.division, config.swing_percent, state.current_step)?;
        let gate_open = step_elapsed_beats < current_dur * gate_ratio;

        let smoothed = if state.glide_total_samples == 0
            || state.glide_elapsed_samples >= state.glide_total_samples
        {
            state.target_value
        } else {
            let progress = state.glide_elapsed_samples as f64 / state.glide_total_samples as f64;
            let val = apply_glide_curve(
                config.glide_curve,
                state.start_value,
                state.target_value,
                progress,
            );
            state.glide_elapsed_samples = state.glide_elapsed_samples.saturating_add(1);
            val
        };

        state.active_value = clamp_level(smoothed);
        snapshots.push(StepModulatorSnapshot {
            frame_index,
            step_index: state.current_step,
            raw_value,
            smoothed_value: state.active_value,
            gate_open,
            accented,
        });

        step_elapsed_beats += beats_per_frame;
        state.elapsed_beats += beats_per_frame;
    }

    Ok(snapshots)
}

pub fn compute_preset_summary(
    config: &StepModulatorConfig,
) -> Result<StepPresetSummary, StepModulatorError> {
    let schedule = build_schedule(config)?;
    let ordered = ordered_steps(config);

    let mut min_level = f64::INFINITY;
    let mut max_level = f64::NEG_INFINITY;
    let mut sum_level = 0.0;
    let mut active_steps = 0usize;
    let mut accented_steps = 0usize;
    let mut has_glide = false;
    let mut total_beats = 0.0;

    for entry in &schedule {
        total_beats += entry.duration_beats;
        sum_level += entry.value;
        if entry.value < min_level {
            min_level = entry.value;
        }
        if entry.value > max_level {
            max_level = entry.value;
        }
        if entry.effective_glide_ms > 0.0 {
            has_glide = true;
        }
        if entry.accent {
            accented_steps += 1;
        }
        if let Some(step) = ordered.get(&entry.step_index)
            && step.probability > 0.0
        {
            active_steps += 1;
        }
    }

    let avg_level = sum_level / schedule.len() as f64;
    let mut tags = BTreeSet::new();
    tags.insert(config.division.code().to_string());
    if has_glide {
        tags.insert("glide".to_string());
    }
    if config.swing_percent > 0.0 {
        tags.insert("swing".to_string());
    }
    if accented_steps > 0 {
        tags.insert("accent".to_string());
    }

    let mut metadata = BTreeMap::new();
    metadata.insert("division".to_string(), config.division.code().to_string());
    metadata.insert("bpm".to_string(), format!("{:.2}", config.bpm));
    metadata.insert(
        "swing_percent".to_string(),
        format!("{:.1}", config.swing_percent),
    );

    Ok(StepPresetSummary {
        pattern_id: config.pattern_id.clone(),
        step_count: config.step_count,
        active_steps,
        accented_steps,
        min_level,
        max_level,
        avg_level,
        total_beats,
        has_glide,
        tags,
        metadata,
    })
}

#[cfg(test)]
mod tests;
