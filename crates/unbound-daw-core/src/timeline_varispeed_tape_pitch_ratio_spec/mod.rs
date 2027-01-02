use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SEMITONES_PER_OCTAVE: f64 = 12.0;
const CENTS_PER_SEMITONE: f64 = 100.0;
const PERCENT_SCALE: f64 = 100.0;
const DEFAULT_MIN_RATIO: f64 = 0.25;
const DEFAULT_MAX_RATIO: f64 = 4.0;
const DEFAULT_MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const DEFAULT_MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_BOUNDARY_EPSILON: f64 = 1e-6;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VarispeedError {
    InvalidFiniteValue(&'static str),
    PercentSpeedOutOfRange {
        value: String,
        min: String,
        max: String,
    },
    RatioOutOfRange {
        value: String,
        min: String,
        max: String,
    },
    SemitonesOutOfRange {
        value: String,
        min: String,
        max: String,
    },
    InvalidSampleRate {
        hz: u32,
        min: u32,
        max: u32,
    },
    ZeroFrameCount,
    InvalidDuration(String),
    InvalidTempoBpm(String),
    InvalidBounds(String),
    EmptyPresetName,
    PresetNotFound(String),
    DuplicatePreset(String),
    NonIntegerRatio {
        effective_ratio: String,
    },
}

impl fmt::Display for VarispeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFiniteValue(field) => {
                write!(f, "字段 {field} 必须是有限数值")
            }
            Self::PercentSpeedOutOfRange { value, min, max } => {
                write!(f, "百分比速度 {value}% 超出允许范围 [{min}%, {max}%]")
            }
            Self::RatioOutOfRange { value, min, max } => {
                write!(f, "倍速比率 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::SemitonesOutOfRange { value, min, max } => {
                write!(f, "半音偏移 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidSampleRate { hz, min, max } => {
                write!(f, "采样率 {hz} Hz 超出允许范围 [{min} Hz, {max} Hz]")
            }
            Self::ZeroFrameCount => {
                write!(f, "音频采样帧数必须大于零")
            }
            Self::InvalidDuration(value) => {
                write!(f, "持续时间无效：{value}")
            }
            Self::InvalidTempoBpm(value) => {
                write!(f, "速度 BPM 无效：{value}")
            }
            Self::InvalidBounds(reason) => {
                write!(f, "变速边界配置无效：{reason}")
            }
            Self::EmptyPresetName => {
                write!(f, "预设名称不能为空")
            }
            Self::PresetNotFound(name) => {
                write!(f, "未找到变速预设：{name}")
            }
            Self::DuplicatePreset(name) => {
                write!(f, "变速预设已存在：{name}")
            }
            Self::NonIntegerRatio { effective_ratio } => {
                write!(
                    f,
                    "严格整数倍策略要求有效采样比率为整数，当前值：{effective_ratio}"
                )
            }
        }
    }
}

impl std::error::Error for VarispeedError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VarispeedMode {
    PercentSpeed,
    PitchSemitones,
    PlaybackRatio,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleRateCompensationPolicy {
    KeepHostClock,
    ResampleToTargetRate,
    StrictIntegerRatioOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VarispeedBounds {
    min_ratio: f64,
    max_ratio: f64,
    min_sample_rate_hz: u32,
    max_sample_rate_hz: u32,
    boundary_epsilon: f64,
}

impl VarispeedBounds {
    pub fn standard() -> Self {
        Self {
            min_ratio: DEFAULT_MIN_RATIO,
            max_ratio: DEFAULT_MAX_RATIO,
            min_sample_rate_hz: DEFAULT_MIN_SAMPLE_RATE_HZ,
            max_sample_rate_hz: DEFAULT_MAX_SAMPLE_RATE_HZ,
            boundary_epsilon: DEFAULT_BOUNDARY_EPSILON,
        }
    }

    pub fn new(
        min_ratio: f64,
        max_ratio: f64,
        min_sample_rate_hz: u32,
        max_sample_rate_hz: u32,
        boundary_epsilon: f64,
    ) -> Result<Self, VarispeedError> {
        if !min_ratio.is_finite() || !max_ratio.is_finite() {
            return Err(VarispeedError::InvalidFiniteValue("ratio_bounds"));
        }
        if !boundary_epsilon.is_finite() || boundary_epsilon < 0.0 {
            return Err(VarispeedError::InvalidBounds(
                "边界容差必须是非负有限数值".to_string(),
            ));
        }
        if min_ratio <= 0.0 || max_ratio <= 0.0 || min_ratio > max_ratio {
            return Err(VarispeedError::InvalidBounds(
                "最小与最大倍速比率必须为正数且最小值不大于最大值".to_string(),
            ));
        }
        if min_sample_rate_hz == 0 || min_sample_rate_hz > max_sample_rate_hz {
            return Err(VarispeedError::InvalidBounds(
                "采样率边界必须为正数且最小值不大于最大值".to_string(),
            ));
        }
        Ok(Self {
            min_ratio,
            max_ratio,
            min_sample_rate_hz,
            max_sample_rate_hz,
            boundary_epsilon,
        })
    }

    pub fn min_ratio(&self) -> f64 {
        self.min_ratio
    }

    pub fn max_ratio(&self) -> f64 {
        self.max_ratio
    }

    pub fn min_percent_speed(&self) -> f64 {
        self.min_ratio * PERCENT_SCALE
    }

    pub fn max_percent_speed(&self) -> f64 {
        self.max_ratio * PERCENT_SCALE
    }

    pub fn min_semitones(&self) -> f64 {
        SEMITONES_PER_OCTAVE * self.min_ratio.log2()
    }

    pub fn max_semitones(&self) -> f64 {
        SEMITONES_PER_OCTAVE * self.max_ratio.log2()
    }

    pub fn min_sample_rate_hz(&self) -> u32 {
        self.min_sample_rate_hz
    }

    pub fn max_sample_rate_hz(&self) -> u32 {
        self.max_sample_rate_hz
    }

    pub fn boundary_epsilon(&self) -> f64 {
        self.boundary_epsilon
    }

    pub fn validate_sample_rate(&self, hz: u32) -> Result<u32, VarispeedError> {
        if hz < self.min_sample_rate_hz || hz > self.max_sample_rate_hz {
            return Err(VarispeedError::InvalidSampleRate {
                hz,
                min: self.min_sample_rate_hz,
                max: self.max_sample_rate_hz,
            });
        }
        Ok(hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VarispeedState {
    ratio: f64,
    percent_speed: f64,
    semitones: f64,
    cents: f64,
    speed_delta_percent: f64,
    source_mode: VarispeedMode,
}

impl VarispeedState {
    pub fn nominal() -> Self {
        Self {
            ratio: 1.0,
            percent_speed: PERCENT_SCALE,
            semitones: 0.0,
            cents: 0.0,
            speed_delta_percent: 0.0,
            source_mode: VarispeedMode::PlaybackRatio,
        }
    }

    fn build_from_checked_ratio(ratio: f64, source_mode: VarispeedMode) -> Self {
        let semitones = SEMITONES_PER_OCTAVE * ratio.log2();
        let cents = semitones * CENTS_PER_SEMITONE;
        let percent_speed = ratio * PERCENT_SCALE;
        let speed_delta_percent = (ratio - 1.0) * PERCENT_SCALE;
        Self {
            ratio,
            percent_speed,
            semitones,
            cents,
            speed_delta_percent,
            source_mode,
        }
    }

    pub fn from_ratio(ratio: f64, bounds: &VarispeedBounds) -> Result<Self, VarispeedError> {
        if !ratio.is_finite() {
            return Err(VarispeedError::InvalidFiniteValue("ratio"));
        }
        if ratio < bounds.min_ratio - bounds.boundary_epsilon
            || ratio > bounds.max_ratio + bounds.boundary_epsilon
        {
            return Err(VarispeedError::RatioOutOfRange {
                value: format!("{ratio:.6}"),
                min: format!("{:.6}", bounds.min_ratio),
                max: format!("{:.6}", bounds.max_ratio),
            });
        }
        let clamped = ratio.clamp(bounds.min_ratio, bounds.max_ratio);
        Ok(Self::build_from_checked_ratio(
            clamped,
            VarispeedMode::PlaybackRatio,
        ))
    }

    pub fn from_percent_speed(
        percent_speed: f64,
        bounds: &VarispeedBounds,
    ) -> Result<Self, VarispeedError> {
        if !percent_speed.is_finite() {
            return Err(VarispeedError::InvalidFiniteValue("percent_speed"));
        }
        let min_pct = bounds.min_percent_speed();
        let max_pct = bounds.max_percent_speed();
        let pct_eps = bounds.boundary_epsilon * PERCENT_SCALE;
        if percent_speed < min_pct - pct_eps || percent_speed > max_pct + pct_eps {
            return Err(VarispeedError::PercentSpeedOutOfRange {
                value: format!("{percent_speed:.4}"),
                min: format!("{min_pct:.4}"),
                max: format!("{max_pct:.4}"),
            });
        }
        let ratio = (percent_speed / PERCENT_SCALE).clamp(bounds.min_ratio, bounds.max_ratio);
        Ok(Self::build_from_checked_ratio(
            ratio,
            VarispeedMode::PercentSpeed,
        ))
    }

    pub fn from_speed_delta_percent(
        delta_percent: f64,
        bounds: &VarispeedBounds,
    ) -> Result<Self, VarispeedError> {
        if !delta_percent.is_finite() {
            return Err(VarispeedError::InvalidFiniteValue("speed_delta_percent"));
        }
        Self::from_percent_speed(PERCENT_SCALE + delta_percent, bounds)
    }

    pub fn from_semitones(
        semitones: f64,
        bounds: &VarispeedBounds,
    ) -> Result<Self, VarispeedError> {
        if !semitones.is_finite() {
            return Err(VarispeedError::InvalidFiniteValue("semitones"));
        }
        let min_st = bounds.min_semitones();
        let max_st = bounds.max_semitones();
        let st_eps = bounds.boundary_epsilon * SEMITONES_PER_OCTAVE * 10.0;
        if semitones < min_st - st_eps || semitones > max_st + st_eps {
            return Err(VarispeedError::SemitonesOutOfRange {
                value: format!("{semitones:.4}"),
                min: format!("{min_st:.4}"),
                max: format!("{max_st:.4}"),
            });
        }
        let ratio = (2.0_f64.powf(semitones / SEMITONES_PER_OCTAVE))
            .clamp(bounds.min_ratio, bounds.max_ratio);
        Ok(Self::build_from_checked_ratio(
            ratio,
            VarispeedMode::PitchSemitones,
        ))
    }

    pub fn from_cents(cents: f64, bounds: &VarispeedBounds) -> Result<Self, VarispeedError> {
        if !cents.is_finite() {
            return Err(VarispeedError::InvalidFiniteValue("cents"));
        }
        Self::from_semitones(cents / CENTS_PER_SEMITONE, bounds)
    }

    pub fn ratio(&self) -> f64 {
        self.ratio
    }

    pub fn percent_speed(&self) -> f64 {
        self.percent_speed
    }

    pub fn semitones(&self) -> f64 {
        self.semitones
    }

    pub fn cents(&self) -> f64 {
        self.cents
    }

    pub fn speed_delta_percent(&self) -> f64 {
        self.speed_delta_percent
    }

    pub fn source_mode(&self) -> VarispeedMode {
        self.source_mode
    }

    pub fn is_nominal(&self, tolerance_ratio: f64) -> bool {
        tolerance_ratio.is_finite()
            && tolerance_ratio >= 0.0
            && (self.ratio - 1.0).abs() <= tolerance_ratio
    }

    pub fn inverse(&self, bounds: &VarispeedBounds) -> Result<Self, VarispeedError> {
        Self::from_ratio(1.0 / self.ratio, bounds)
    }

    pub fn effective_tempo_bpm(&self, base_bpm: f64) -> Result<f64, VarispeedError> {
        if !base_bpm.is_finite() || base_bpm <= 0.0 {
            return Err(VarispeedError::InvalidTempoBpm(format!("{base_bpm}")));
        }
        Ok(base_bpm * self.ratio)
    }

    pub fn effective_duration_seconds(
        &self,
        base_duration_seconds: f64,
    ) -> Result<f64, VarispeedError> {
        if !base_duration_seconds.is_finite() || base_duration_seconds <= 0.0 {
            return Err(VarispeedError::InvalidDuration(format!(
                "{base_duration_seconds}"
            )));
        }
        Ok(base_duration_seconds / self.ratio)
    }

    pub fn source_frame_from_timeline_frame(
        &self,
        timeline_frame: f64,
    ) -> Result<f64, VarispeedError> {
        if !timeline_frame.is_finite() || timeline_frame < 0.0 {
            return Err(VarispeedError::InvalidFiniteValue("timeline_frame"));
        }
        Ok(timeline_frame * self.ratio)
    }

    pub fn timeline_frame_from_source_frame(
        &self,
        source_frame: f64,
    ) -> Result<f64, VarispeedError> {
        if !source_frame.is_finite() || source_frame < 0.0 {
            return Err(VarispeedError::InvalidFiniteValue("source_frame"));
        }
        Ok(source_frame / self.ratio)
    }

    pub fn snap_to_nearest_semitone_if_within(
        &self,
        snap_window_cents: f64,
        bounds: &VarispeedBounds,
    ) -> Result<Self, VarispeedError> {
        if !snap_window_cents.is_finite() || snap_window_cents < 0.0 {
            return Err(VarispeedError::InvalidFiniteValue("snap_window_cents"));
        }
        let nearest = self.semitones.round();
        let diff_cents = (self.semitones - nearest).abs() * CENTS_PER_SEMITONE;
        if diff_cents <= snap_window_cents {
            Self::from_semitones(nearest, bounds)
        } else {
            Ok(*self)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SampleRateCompensationResult {
    pub source_sample_rate_hz: u32,
    pub host_sample_rate_hz: u32,
    pub varispeed_ratio: f64,
    pub clock_ratio: f64,
    pub effective_read_ratio: f64,
    pub effective_pitch_semitones: f64,
    pub compensated_sample_rate_hz: f64,
    pub output_frames_estimate: u64,
    pub pitch_drift_cents_vs_varispeed: f64,
    pub policy: SampleRateCompensationPolicy,
    pub notes: BTreeSet<String>,
}

pub fn compute_sample_rate_compensation(
    source_sample_rate_hz: u32,
    host_sample_rate_hz: u32,
    state: &VarispeedState,
    source_frames: u64,
    policy: SampleRateCompensationPolicy,
    bounds: &VarispeedBounds,
) -> Result<SampleRateCompensationResult, VarispeedError> {
    bounds.validate_sample_rate(source_sample_rate_hz)?;
    bounds.validate_sample_rate(host_sample_rate_hz)?;
    if source_frames == 0 {
        return Err(VarispeedError::ZeroFrameCount);
    }

    let source_hz = f64::from(source_sample_rate_hz);
    let host_hz = f64::from(host_sample_rate_hz);
    let clock_ratio = source_hz / host_hz;
    let varispeed_ratio = state.ratio();
    let mut notes = BTreeSet::new();

    let effective_read_ratio = match policy {
        SampleRateCompensationPolicy::KeepHostClock => {
            if source_sample_rate_hz != host_sample_rate_hz {
                notes.insert("源与宿主采样率不同，已保留未补偿的时钟漂移".to_string());
            }
            varispeed_ratio
        }
        SampleRateCompensationPolicy::ResampleToTargetRate => {
            if source_sample_rate_hz != host_sample_rate_hz {
                notes.insert("已按源与宿主采样率比率执行重采样补偿".to_string());
            }
            varispeed_ratio * clock_ratio
        }
        SampleRateCompensationPolicy::StrictIntegerRatioOnly => {
            let candidate = varispeed_ratio * clock_ratio;
            let rounded = candidate.round();
            if rounded < 1.0 || (candidate - rounded).abs() > bounds.boundary_epsilon() {
                return Err(VarispeedError::NonIntegerRatio {
                    effective_ratio: format!("{candidate:.6}"),
                });
            }
            notes.insert("满足严格整数倍采样比率约束".to_string());
            rounded
        }
    };

    let effective_pitch_semitones = SEMITONES_PER_OCTAVE * effective_read_ratio.log2();
    let pitch_drift_cents_vs_varispeed =
        (effective_pitch_semitones - state.semitones()) * CENTS_PER_SEMITONE;
    let compensated_sample_rate_hz = source_hz * varispeed_ratio;
    let raw_output_frames = (source_frames as f64) / effective_read_ratio;
    let rounded_frames = raw_output_frames.round();
    let output_frames_estimate = if rounded_frames < 1.0 {
        notes.insert("输出帧数低于 1，已夹紧至最小 1 帧".to_string());
        1
    } else {
        rounded_frames as u64
    };

    if (raw_output_frames - (output_frames_estimate as f64)).abs() > 1e-4 {
        notes.insert("输出帧数存在小数舍入误差".to_string());
    }

    Ok(SampleRateCompensationResult {
        source_sample_rate_hz,
        host_sample_rate_hz,
        varispeed_ratio,
        clock_ratio,
        effective_read_ratio,
        effective_pitch_semitones,
        compensated_sample_rate_hz,
        output_frames_estimate,
        pitch_drift_cents_vs_varispeed,
        policy,
        notes,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct VarispeedPresetRegistry {
    presets: BTreeMap<String, VarispeedState>,
}

impl VarispeedPresetRegistry {
    pub fn empty() -> Self {
        Self {
            presets: BTreeMap::new(),
        }
    }

    pub fn standard_tape_presets(bounds: &VarispeedBounds) -> Result<Self, VarispeedError> {
        let mut registry = Self::empty();
        registry.register(
            "half_speed",
            VarispeedState::from_percent_speed(50.0, bounds)?,
        )?;
        registry.register(
            "nominal",
            VarispeedState::from_percent_speed(100.0, bounds)?,
        )?;
        registry.register(
            "double_speed",
            VarispeedState::from_percent_speed(200.0, bounds)?,
        )?;
        registry.register(
            "tape_minus_7_percent",
            VarispeedState::from_speed_delta_percent(-7.0, bounds)?,
        )?;
        registry.register(
            "tape_plus_7_percent",
            VarispeedState::from_speed_delta_percent(7.0, bounds)?,
        )?;
        registry.register(
            "pitch_minus_1_semitone",
            VarispeedState::from_semitones(-1.0, bounds)?,
        )?;
        registry.register(
            "pitch_plus_1_semitone",
            VarispeedState::from_semitones(1.0, bounds)?,
        )?;
        Ok(registry)
    }

    pub fn register(&mut self, name: &str, state: VarispeedState) -> Result<(), VarispeedError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(VarispeedError::EmptyPresetName);
        }
        if self.presets.contains_key(trimmed) {
            return Err(VarispeedError::DuplicatePreset(trimmed.to_string()));
        }
        self.presets.insert(trimmed.to_string(), state);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<VarispeedState, VarispeedError> {
        let trimmed = name.trim();
        self.presets
            .get(trimmed)
            .copied()
            .ok_or_else(|| VarispeedError::PresetNotFound(trimmed.to_string()))
    }

    pub fn remove(&mut self, name: &str) -> Result<VarispeedState, VarispeedError> {
        let trimmed = name.trim();
        self.presets
            .remove(trimmed)
            .ok_or_else(|| VarispeedError::PresetNotFound(trimmed.to_string()))
    }

    pub fn names(&self) -> Vec<String> {
        self.presets.keys().cloned().collect()
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchConversionSummary {
    pub converted: BTreeMap<String, VarispeedState>,
    pub non_nominal_keys: BTreeSet<String>,
}

pub fn evaluate_batch_percent_speeds(
    inputs: &BTreeMap<String, f64>,
    nominal_tolerance_ratio: f64,
    bounds: &VarispeedBounds,
) -> Result<BatchConversionSummary, VarispeedError> {
    if !nominal_tolerance_ratio.is_finite() || nominal_tolerance_ratio < 0.0 {
        return Err(VarispeedError::InvalidFiniteValue(
            "nominal_tolerance_ratio",
        ));
    }
    let mut converted = BTreeMap::new();
    let mut non_nominal_keys = BTreeSet::new();
    for (key, percent) in inputs {
        let state = VarispeedState::from_percent_speed(*percent, bounds)?;
        if !state.is_nominal(nominal_tolerance_ratio) {
            non_nominal_keys.insert(key.clone());
        }
        converted.insert(key.clone(), state);
    }
    Ok(BatchConversionSummary {
        converted,
        non_nominal_keys,
    })
}

#[cfg(test)]
mod tests;
