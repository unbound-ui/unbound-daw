use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const DEFAULT_SPEED_OF_SOUND_MPS: f64 = 343.0;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48_000;
const DEFAULT_MAX_RADIAL_SPEED_MPS: f64 = 120.0;
const DEFAULT_DOPPLER_FACTOR: f64 = 1.0;
const DEFAULT_MIN_PITCH_RATIO: f64 = 0.5;
const DEFAULT_MAX_PITCH_RATIO: f64 = 2.0;
const DEFAULT_MIN_DELAY_MS: f64 = 0.5;
const DEFAULT_MAX_DELAY_MS: f64 = 500.0;
const DEFAULT_MAX_DELAY_SLEW_MS_PER_SEC: f64 = 250.0;
const DEFAULT_SMOOTHING_TIME_MS: f64 = 15.0;
const MAX_SPEED_OF_SOUND_RATIO: f64 = 0.95;
const MAX_DOPPLER_FACTOR: f64 = 2.0;
const MAX_ALLOWED_PITCH_RATIO: f64 = 4.0;
const MAX_ALLOWED_DELAY_MS: f64 = 2_000.0;
const MAX_ALLOWED_SLEW_MS_PER_SEC: f64 = 2_000.0;
const MAX_ALLOWED_SMOOTHING_TIME_MS: f64 = 500.0;

#[derive(Debug, Clone, PartialEq)]
pub enum DopplerSpecError {
    InvalidSpeedOfSound {
        value: f64,
    },
    InvalidSampleRate {
        value: u32,
    },
    InvalidMaxRadialSpeed {
        value: f64,
        speed_of_sound: f64,
    },
    InvalidDopplerFactor {
        value: f64,
    },
    InvalidPitchRatioBounds {
        min_ratio: f64,
        max_ratio: f64,
    },
    InvalidDelayBounds {
        min_ms: f64,
        max_ms: f64,
    },
    InvalidSlewRate {
        value: f64,
    },
    InvalidSmoothingTime {
        value: f64,
    },
    InvalidNonFiniteInput {
        field: &'static str,
        value: f64,
    },
    InvalidBlockFrames {
        value: usize,
    },
    InvalidNegativeDistance {
        value: f64,
    },
    EmptyEmitterId,
    DuplicateEmitterId {
        id: String,
    },
    UnknownEmitterId {
        id: String,
    },
    EmptyBatch,
    PitchRatioOutOfBounds {
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    DelayOutOfBounds {
        delay_ms: f64,
        min_ms: f64,
        max_ms: f64,
    },
    SlewRateExceeded {
        actual_ms_per_sec: f64,
        max_ms_per_sec: f64,
    },
}

impl fmt::Display for DopplerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSpeedOfSound { value } => {
                write!(f, "声速参数无效：{value} m/s，必须为正有限值")
            }
            Self::InvalidSampleRate { value } => {
                write!(f, "采样率参数无效：{value} Hz，必须大于零")
            }
            Self::InvalidMaxRadialSpeed {
                value,
                speed_of_sound,
            } => write!(
                f,
                "最大径向速度限幅无效：{value} m/s，必须大于零且小于声速上限（声速 {speed_of_sound} m/s）"
            ),
            Self::InvalidDopplerFactor { value } => {
                write!(f, "多普勒强度系数无效：{value}，必须在 0.0 到 2.0 之间")
            }
            Self::InvalidPitchRatioBounds {
                min_ratio,
                max_ratio,
            } => write!(
                f,
                "音高倍率边界无效：[{min_ratio}, {max_ratio}]，需满足 0 < min <= 1 <= max <= 4"
            ),
            Self::InvalidDelayBounds { min_ms, max_ms } => write!(
                f,
                "延时边界无效：[{min_ms} ms, {max_ms} ms]，需满足 0 <= min < max <= 2000"
            ),
            Self::InvalidSlewRate { value } => {
                write!(f, "平滑延时斜率上限无效：{value} ms/s，必须在 (0, 2000] 内")
            }
            Self::InvalidSmoothingTime { value } => {
                write!(f, "延时平滑时间常数无效：{value} ms，必须在 [0, 500] 内")
            }
            Self::InvalidNonFiniteInput { field, value } => {
                write!(f, "输入字段 {field} 包含非有限数值：{value}")
            }
            Self::InvalidBlockFrames { value } => {
                write!(f, "音频块帧数无效：{value}，必须大于零")
            }
            Self::InvalidNegativeDistance { value } => {
                write!(f, "声源距离无效：{value} m，不能为负数")
            }
            Self::EmptyEmitterId => write!(f, "声源标识不能为空"),
            Self::DuplicateEmitterId { id } => write!(f, "检测到重复的声源标识：{id}"),
            Self::UnknownEmitterId { id } => write!(f, "未注册的声源标识：{id}"),
            Self::EmptyBatch => write!(f, "批量校验输入列表不能为空"),
            Self::PitchRatioOutOfBounds {
                ratio,
                min_ratio,
                max_ratio,
            } => write!(
                f,
                "音高倍率超出允许范围：{ratio}，允许区间为 [{min_ratio}, {max_ratio}]"
            ),
            Self::DelayOutOfBounds {
                delay_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "延时超出允许范围：{delay_ms} ms，允许区间为 [{min_ms} ms, {max_ms} ms]"
            ),
            Self::SlewRateExceeded {
                actual_ms_per_sec,
                max_ms_per_sec,
            } => write!(
                f,
                "延时变化斜率超出上限：{actual_ms_per_sec} ms/s，上限为 {max_ms_per_sec} ms/s"
            ),
        }
    }
}

impl Error for DopplerSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DopplerClampMode {
    Clamped,
    Rejected,
    ZeroShift,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerSpecConfig {
    pub speed_of_sound_mps: f64,
    pub sample_rate_hz: u32,
    pub max_radial_speed_mps: f64,
    pub doppler_factor: f64,
    pub min_pitch_ratio: f64,
    pub max_pitch_ratio: f64,
    pub min_delay_ms: f64,
    pub max_delay_ms: f64,
    pub max_delay_slew_ms_per_sec: f64,
    pub smoothing_time_ms: f64,
}

impl Default for DopplerSpecConfig {
    fn default() -> Self {
        Self {
            speed_of_sound_mps: DEFAULT_SPEED_OF_SOUND_MPS,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            max_radial_speed_mps: DEFAULT_MAX_RADIAL_SPEED_MPS,
            doppler_factor: DEFAULT_DOPPLER_FACTOR,
            min_pitch_ratio: DEFAULT_MIN_PITCH_RATIO,
            max_pitch_ratio: DEFAULT_MAX_PITCH_RATIO,
            min_delay_ms: DEFAULT_MIN_DELAY_MS,
            max_delay_ms: DEFAULT_MAX_DELAY_MS,
            max_delay_slew_ms_per_sec: DEFAULT_MAX_DELAY_SLEW_MS_PER_SEC,
            smoothing_time_ms: DEFAULT_SMOOTHING_TIME_MS,
        }
    }
}

impl DopplerSpecConfig {
    pub fn validate(&self) -> Result<(), DopplerSpecError> {
        if !self.speed_of_sound_mps.is_finite() || self.speed_of_sound_mps <= 0.0 {
            return Err(DopplerSpecError::InvalidSpeedOfSound {
                value: self.speed_of_sound_mps,
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(DopplerSpecError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        let max_safe_speed = self.speed_of_sound_mps * MAX_SPEED_OF_SOUND_RATIO;
        if !self.max_radial_speed_mps.is_finite()
            || self.max_radial_speed_mps <= 0.0
            || self.max_radial_speed_mps >= max_safe_speed
        {
            return Err(DopplerSpecError::InvalidMaxRadialSpeed {
                value: self.max_radial_speed_mps,
                speed_of_sound: self.speed_of_sound_mps,
            });
        }
        if !self.doppler_factor.is_finite()
            || self.doppler_factor < 0.0
            || self.doppler_factor > MAX_DOPPLER_FACTOR
        {
            return Err(DopplerSpecError::InvalidDopplerFactor {
                value: self.doppler_factor,
            });
        }
        if !self.min_pitch_ratio.is_finite()
            || !self.max_pitch_ratio.is_finite()
            || self.min_pitch_ratio <= 0.0
            || self.min_pitch_ratio > 1.0
            || self.max_pitch_ratio < 1.0
            || self.max_pitch_ratio > MAX_ALLOWED_PITCH_RATIO
            || self.min_pitch_ratio > self.max_pitch_ratio
        {
            return Err(DopplerSpecError::InvalidPitchRatioBounds {
                min_ratio: self.min_pitch_ratio,
                max_ratio: self.max_pitch_ratio,
            });
        }
        if !self.min_delay_ms.is_finite()
            || !self.max_delay_ms.is_finite()
            || self.min_delay_ms < 0.0
            || self.min_delay_ms >= self.max_delay_ms
            || self.max_delay_ms > MAX_ALLOWED_DELAY_MS
        {
            return Err(DopplerSpecError::InvalidDelayBounds {
                min_ms: self.min_delay_ms,
                max_ms: self.max_delay_ms,
            });
        }
        if !self.max_delay_slew_ms_per_sec.is_finite()
            || self.max_delay_slew_ms_per_sec <= 0.0
            || self.max_delay_slew_ms_per_sec > MAX_ALLOWED_SLEW_MS_PER_SEC
        {
            return Err(DopplerSpecError::InvalidSlewRate {
                value: self.max_delay_slew_ms_per_sec,
            });
        }
        if !self.smoothing_time_ms.is_finite()
            || self.smoothing_time_ms < 0.0
            || self.smoothing_time_ms > MAX_ALLOWED_SMOOTHING_TIME_MS
        {
            return Err(DopplerSpecError::InvalidSmoothingTime {
                value: self.smoothing_time_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EmitterKinematics {
    pub emitter_id: String,
    pub distance_m: f64,
    pub relative_radial_speed_mps: f64,
    pub previous_delay_ms: f64,
    pub block_frames: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerEvaluation {
    pub emitter_id: String,
    pub clamped_radial_speed_mps: f64,
    pub speed_clamped: bool,
    pub raw_pitch_ratio: f64,
    pub clamped_pitch_ratio: f64,
    pub pitch_clamped: bool,
    pub target_delay_ms: f64,
    pub smoothed_delay_ms: f64,
    pub applied_slew_ms_per_sec: f64,
    pub slew_limited: bool,
    pub delay_samples: f64,
    pub pitch_semitones: f64,
    pub delay_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerBatchReport {
    pub evaluations: BTreeMap<String, DopplerEvaluation>,
    pub clamped_emitters: BTreeSet<String>,
    pub slew_limited_emitters: BTreeSet<String>,
    pub max_applied_slew_ms_per_sec: f64,
    pub min_pitch_ratio_observed: f64,
    pub max_pitch_ratio_observed: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DopplerDelayLineSpec {
    config: DopplerSpecConfig,
    delay_state_ms: BTreeMap<String, f64>,
}

fn require_finite(field: &'static str, value: f64) -> Result<(), DopplerSpecError> {
    if !value.is_finite() {
        return Err(DopplerSpecError::InvalidNonFiniteInput { field, value });
    }
    Ok(())
}

pub fn compute_delay_ms(distance_m: f64, speed_of_sound_mps: f64) -> Result<f64, DopplerSpecError> {
    require_finite("distance_m", distance_m)?;
    if distance_m < 0.0 {
        return Err(DopplerSpecError::InvalidNegativeDistance { value: distance_m });
    }
    if !speed_of_sound_mps.is_finite() || speed_of_sound_mps <= 0.0 {
        return Err(DopplerSpecError::InvalidSpeedOfSound {
            value: speed_of_sound_mps,
        });
    }
    Ok((distance_m / speed_of_sound_mps) * 1_000.0)
}

pub fn compute_pitch_ratio(
    radial_speed_mps: f64,
    speed_of_sound_mps: f64,
    doppler_factor: f64,
) -> Result<f64, DopplerSpecError> {
    require_finite("radial_speed_mps", radial_speed_mps)?;
    if !speed_of_sound_mps.is_finite() || speed_of_sound_mps <= 0.0 {
        return Err(DopplerSpecError::InvalidSpeedOfSound {
            value: speed_of_sound_mps,
        });
    }
    if !doppler_factor.is_finite() || doppler_factor < 0.0 || doppler_factor > MAX_DOPPLER_FACTOR {
        return Err(DopplerSpecError::InvalidDopplerFactor {
            value: doppler_factor,
        });
    }
    let effective_speed = radial_speed_mps * doppler_factor;
    let denominator = speed_of_sound_mps + effective_speed;
    if !denominator.is_finite() || denominator <= 0.0 {
        return Err(DopplerSpecError::InvalidMaxRadialSpeed {
            value: radial_speed_mps.abs(),
            speed_of_sound: speed_of_sound_mps,
        });
    }
    Ok(speed_of_sound_mps / denominator)
}

pub fn smoothing_coeff(
    smoothing_time_ms: f64,
    block_frames: usize,
    sample_rate_hz: u32,
) -> Result<f64, DopplerSpecError> {
    if !smoothing_time_ms.is_finite()
        || smoothing_time_ms < 0.0
        || smoothing_time_ms > MAX_ALLOWED_SMOOTHING_TIME_MS
    {
        return Err(DopplerSpecError::InvalidSmoothingTime {
            value: smoothing_time_ms,
        });
    }
    if block_frames == 0 {
        return Err(DopplerSpecError::InvalidBlockFrames {
            value: block_frames,
        });
    }
    if sample_rate_hz == 0 {
        return Err(DopplerSpecError::InvalidSampleRate {
            value: sample_rate_hz,
        });
    }
    if smoothing_time_ms == 0.0 {
        return Ok(1.0);
    }
    let dt_ms = (block_frames as f64 / sample_rate_hz as f64) * 1_000.0;
    let coeff = 1.0 - (-dt_ms / smoothing_time_ms).exp();
    Ok(coeff.clamp(0.0, 1.0))
}

pub fn evaluate_emitter(
    config: &DopplerSpecConfig,
    input: &EmitterKinematics,
    mode: DopplerClampMode,
) -> Result<DopplerEvaluation, DopplerSpecError> {
    config.validate()?;
    if input.emitter_id.trim().is_empty() {
        return Err(DopplerSpecError::EmptyEmitterId);
    }
    if input.block_frames == 0 {
        return Err(DopplerSpecError::InvalidBlockFrames {
            value: input.block_frames,
        });
    }
    require_finite("distance_m", input.distance_m)?;
    require_finite("relative_radial_speed_mps", input.relative_radial_speed_mps)?;
    require_finite("previous_delay_ms", input.previous_delay_ms)?;
    if input.distance_m < 0.0 {
        return Err(DopplerSpecError::InvalidNegativeDistance {
            value: input.distance_m,
        });
    }

    let raw_delay_ms = compute_delay_ms(input.distance_m, config.speed_of_sound_mps)?;
    let (target_delay_ms, delay_clamped) =
        if raw_delay_ms < config.min_delay_ms || raw_delay_ms > config.max_delay_ms {
            if mode == DopplerClampMode::Rejected {
                return Err(DopplerSpecError::DelayOutOfBounds {
                    delay_ms: raw_delay_ms,
                    min_ms: config.min_delay_ms,
                    max_ms: config.max_delay_ms,
                });
            }
            (
                raw_delay_ms.clamp(config.min_delay_ms, config.max_delay_ms),
                true,
            )
        } else {
            (raw_delay_ms, false)
        };

    let raw_speed = if mode == DopplerClampMode::ZeroShift {
        0.0
    } else {
        input.relative_radial_speed_mps
    };
    let clamped_radial_speed_mps =
        raw_speed.clamp(-config.max_radial_speed_mps, config.max_radial_speed_mps);
    let speed_clamped = (clamped_radial_speed_mps - raw_speed).abs() > f64::EPSILON;

    let raw_pitch_ratio = if mode == DopplerClampMode::ZeroShift {
        1.0
    } else {
        compute_pitch_ratio(
            clamped_radial_speed_mps,
            config.speed_of_sound_mps,
            config.doppler_factor,
        )?
    };

    let (clamped_pitch_ratio, pitch_clamped) =
        if raw_pitch_ratio < config.min_pitch_ratio || raw_pitch_ratio > config.max_pitch_ratio {
            if mode == DopplerClampMode::Rejected {
                return Err(DopplerSpecError::PitchRatioOutOfBounds {
                    ratio: raw_pitch_ratio,
                    min_ratio: config.min_pitch_ratio,
                    max_ratio: config.max_pitch_ratio,
                });
            }
            (
                raw_pitch_ratio.clamp(config.min_pitch_ratio, config.max_pitch_ratio),
                true,
            )
        } else {
            (raw_pitch_ratio, false)
        };

    let coeff = smoothing_coeff(
        config.smoothing_time_ms,
        input.block_frames,
        config.sample_rate_hz,
    )?;
    let smoothed_candidate =
        input.previous_delay_ms + (target_delay_ms - input.previous_delay_ms) * coeff;
    let dt_sec = input.block_frames as f64 / config.sample_rate_hz as f64;
    let max_delta_ms = config.max_delay_slew_ms_per_sec * dt_sec;
    let candidate_delta_ms = smoothed_candidate - input.previous_delay_ms;
    let candidate_slew_ms_per_sec = candidate_delta_ms.abs() / dt_sec;

    let (smoothed_delay_ms, slew_limited) = if candidate_delta_ms.abs() > max_delta_ms {
        if mode == DopplerClampMode::Rejected {
            return Err(DopplerSpecError::SlewRateExceeded {
                actual_ms_per_sec: candidate_slew_ms_per_sec,
                max_ms_per_sec: config.max_delay_slew_ms_per_sec,
            });
        }
        let limited = input.previous_delay_ms + candidate_delta_ms.signum() * max_delta_ms;
        (
            limited.clamp(config.min_delay_ms, config.max_delay_ms),
            true,
        )
    } else {
        (
            smoothed_candidate.clamp(config.min_delay_ms, config.max_delay_ms),
            false,
        )
    };

    let applied_slew_ms_per_sec = (smoothed_delay_ms - input.previous_delay_ms).abs() / dt_sec;
    let delay_samples = (smoothed_delay_ms / 1_000.0) * config.sample_rate_hz as f64;
    let pitch_semitones = 12.0 * clamped_pitch_ratio.log2();

    Ok(DopplerEvaluation {
        emitter_id: input.emitter_id.clone(),
        clamped_radial_speed_mps,
        speed_clamped,
        raw_pitch_ratio,
        clamped_pitch_ratio,
        pitch_clamped,
        target_delay_ms,
        smoothed_delay_ms,
        applied_slew_ms_per_sec,
        slew_limited,
        delay_samples,
        pitch_semitones,
        delay_clamped,
    })
}

pub fn evaluate_batch(
    config: &DopplerSpecConfig,
    inputs: &[EmitterKinematics],
    mode: DopplerClampMode,
) -> Result<DopplerBatchReport, DopplerSpecError> {
    config.validate()?;
    if inputs.is_empty() {
        return Err(DopplerSpecError::EmptyBatch);
    }

    let mut evaluations = BTreeMap::new();
    let mut clamped_emitters = BTreeSet::new();
    let mut slew_limited_emitters = BTreeSet::new();
    let mut max_applied_slew_ms_per_sec = 0.0_f64;
    let mut min_pitch_ratio_observed = f64::INFINITY;
    let mut max_pitch_ratio_observed = 0.0_f64;

    for input in inputs {
        if evaluations.contains_key(&input.emitter_id) {
            return Err(DopplerSpecError::DuplicateEmitterId {
                id: input.emitter_id.clone(),
            });
        }
        let evaluation = evaluate_emitter(config, input, mode)?;
        if evaluation.speed_clamped || evaluation.pitch_clamped || evaluation.delay_clamped {
            clamped_emitters.insert(evaluation.emitter_id.clone());
        }
        if evaluation.slew_limited {
            slew_limited_emitters.insert(evaluation.emitter_id.clone());
        }
        if evaluation.applied_slew_ms_per_sec > max_applied_slew_ms_per_sec {
            max_applied_slew_ms_per_sec = evaluation.applied_slew_ms_per_sec;
        }
        if evaluation.clamped_pitch_ratio < min_pitch_ratio_observed {
            min_pitch_ratio_observed = evaluation.clamped_pitch_ratio;
        }
        if evaluation.clamped_pitch_ratio > max_pitch_ratio_observed {
            max_pitch_ratio_observed = evaluation.clamped_pitch_ratio;
        }
        evaluations.insert(evaluation.emitter_id.clone(), evaluation);
    }

    Ok(DopplerBatchReport {
        evaluations,
        clamped_emitters,
        slew_limited_emitters,
        max_applied_slew_ms_per_sec,
        min_pitch_ratio_observed,
        max_pitch_ratio_observed,
    })
}

impl DopplerDelayLineSpec {
    pub fn new(config: DopplerSpecConfig) -> Result<Self, DopplerSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            delay_state_ms: BTreeMap::new(),
        })
    }

    pub fn register_emitter(
        &mut self,
        emitter_id: String,
        initial_delay_ms: f64,
    ) -> Result<(), DopplerSpecError> {
        if emitter_id.trim().is_empty() {
            return Err(DopplerSpecError::EmptyEmitterId);
        }
        if self.delay_state_ms.contains_key(&emitter_id) {
            return Err(DopplerSpecError::DuplicateEmitterId { id: emitter_id });
        }
        require_finite("initial_delay_ms", initial_delay_ms)?;
        if initial_delay_ms < self.config.min_delay_ms
            || initial_delay_ms > self.config.max_delay_ms
        {
            return Err(DopplerSpecError::DelayOutOfBounds {
                delay_ms: initial_delay_ms,
                min_ms: self.config.min_delay_ms,
                max_ms: self.config.max_delay_ms,
            });
        }
        self.delay_state_ms.insert(emitter_id, initial_delay_ms);
        Ok(())
    }

    pub fn step_emitter(
        &mut self,
        emitter_id: &str,
        distance_m: f64,
        relative_radial_speed_mps: f64,
        block_frames: usize,
        mode: DopplerClampMode,
    ) -> Result<DopplerEvaluation, DopplerSpecError> {
        let previous_delay_ms = match self.delay_state_ms.get(emitter_id) {
            Some(value) => *value,
            None => {
                return Err(DopplerSpecError::UnknownEmitterId {
                    id: emitter_id.to_owned(),
                });
            }
        };
        let input = EmitterKinematics {
            emitter_id: emitter_id.to_owned(),
            distance_m,
            relative_radial_speed_mps,
            previous_delay_ms,
            block_frames,
        };
        let evaluation = evaluate_emitter(&self.config, &input, mode)?;
        self.delay_state_ms
            .insert(emitter_id.to_owned(), evaluation.smoothed_delay_ms);
        Ok(evaluation)
    }

    pub fn last_delay_ms(&self, emitter_id: &str) -> Result<f64, DopplerSpecError> {
        match self.delay_state_ms.get(emitter_id) {
            Some(value) => Ok(*value),
            None => Err(DopplerSpecError::UnknownEmitterId {
                id: emitter_id.to_owned(),
            }),
        }
    }

    pub fn emitter_ids(&self) -> BTreeSet<String> {
        self.delay_state_ms.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests;
