use std::error::Error;
use std::fmt;

const SEMITONES_PER_OCTAVE: f64 = 12.0;
const CENTS_PER_SEMITONE: f64 = 100.0;
const CENTS_PER_OCTAVE: f64 = 1200.0;
const PERCENT_SCALE: f64 = 100.0;
const NOMINAL_RATIO: f64 = 1.0;
const DEFAULT_MIN_RATIO: f64 = 0.25;
const DEFAULT_MAX_RATIO: f64 = 4.0;
const DEFAULT_MIN_BPM: f64 = 20.0;
const DEFAULT_MAX_BPM: f64 = 999.0;
const DEFAULT_MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const DEFAULT_MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_MAX_DURATION_SECS: f64 = 604_800.0;

#[derive(Debug, Clone, PartialEq)]
pub enum VarispeedError {
    NonFiniteInput {
        field: &'static str,
    },
    NonPositiveValue {
        field: &'static str,
        value: f64,
    },
    RatioOutOfRange {
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    SemitonesOutOfRange {
        semitones: f64,
        min_semitones: f64,
        max_semitones: f64,
    },
    PercentOutOfRange {
        percent: f64,
        min_percent: f64,
        max_percent: f64,
    },
    BpmOutOfRange {
        bpm: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    SampleRateOutOfRange {
        sample_rate_hz: f64,
        min_hz: f64,
        max_hz: f64,
    },
    DurationOutOfRange {
        seconds: f64,
        max_seconds: f64,
    },
    InvalidConfigRange {
        field: &'static str,
        min: f64,
        max: f64,
    },
    IncompatibleModes {
        left: VarispeedMode,
        right: VarispeedMode,
    },
    SegmentCountMismatch {
        durations: usize,
        ratios: usize,
    },
    EmptyTapeSegments,
    ClipPositionOutOfBounds {
        position_secs: f64,
        clip_start_secs: f64,
        clip_end_secs: f64,
    },
    SampleIndexOverflow,
}

impl fmt::Display for VarispeedError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteInput { field } => {
                write!(f, "字段 {field} 包含非有限数值（NaN 或无穷大）")
            }
            Self::NonPositiveValue { field, value } => {
                write!(f, "字段 {field} 必须为正数，当前值为 {value}")
            }
            Self::RatioOutOfRange {
                ratio,
                min_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "磁带变速比率 {ratio} 超出允许范围 [{min_ratio}, {max_ratio}]"
                )
            }
            Self::SemitonesOutOfRange {
                semitones,
                min_semitones,
                max_semitones,
            } => {
                write!(
                    f,
                    "半音偏移 {semitones} 超出允许范围 [{min_semitones}, {max_semitones}]"
                )
            }
            Self::PercentOutOfRange {
                percent,
                min_percent,
                max_percent,
            } => {
                write!(
                    f,
                    "速度百分比偏移 {percent}% 超出允许范围 [{min_percent}%, {max_percent}%]"
                )
            }
            Self::BpmOutOfRange {
                bpm,
                min_bpm,
                max_bpm,
            } => {
                write!(f, "曲速 {bpm} BPM 超出允许范围 [{min_bpm}, {max_bpm}]")
            }
            Self::SampleRateOutOfRange {
                sample_rate_hz,
                min_hz,
                max_hz,
            } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出允许范围 [{min_hz}, {max_hz}]"
                )
            }
            Self::DurationOutOfRange {
                seconds,
                max_seconds,
            } => {
                write!(f, "时长 {seconds} 秒超出有效范围 [0, {max_seconds}]")
            }
            Self::InvalidConfigRange { field, min, max } => {
                write!(f, "配置区间 {field} 非法：最小值 {min} 与最大值 {max} 无效")
            }
            Self::IncompatibleModes { left, right } => {
                write!(f, "无法串联不兼容的变速模式：左={left:?}，右={right:?}")
            }
            Self::SegmentCountMismatch { durations, ratios } => {
                write!(
                    f,
                    "磁带分段时长数量（{durations}）与变速比率数量（{ratios}）不一致"
                )
            }
            Self::EmptyTapeSegments => {
                write!(f, "磁带分段列表不能为空")
            }
            Self::ClipPositionOutOfBounds {
                position_secs,
                clip_start_secs,
                clip_end_secs,
            } => {
                write!(
                    f,
                    "时间线位置 {position_secs} 秒不在片段范围 [{clip_start_secs}, {clip_end_secs}] 内"
                )
            }
            Self::SampleIndexOverflow => {
                write!(f, "映射后的采样帧位置超出整数表示范围")
            }
        }
    }
}

impl Error for VarispeedError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VarispeedMode {
    SpeedAndPitch,
    SpeedOnly,
    PitchOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapeTransportDirection {
    Forward,
    Reverse,
}

impl TapeTransportDirection {
    pub fn sign(self) -> f64 {
        match self {
            Self::Forward => 1.0,
            Self::Reverse => -1.0,
        }
    }

    pub fn combine(self, other: Self) -> Self {
        if self == other {
            Self::Forward
        } else {
            Self::Reverse
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VarispeedConfig {
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub min_sample_rate_hz: f64,
    pub max_sample_rate_hz: f64,
    pub max_duration_secs: f64,
}

impl Default for VarispeedConfig {
    fn default() -> Self {
        Self {
            min_ratio: DEFAULT_MIN_RATIO,
            max_ratio: DEFAULT_MAX_RATIO,
            min_bpm: DEFAULT_MIN_BPM,
            max_bpm: DEFAULT_MAX_BPM,
            min_sample_rate_hz: DEFAULT_MIN_SAMPLE_RATE_HZ,
            max_sample_rate_hz: DEFAULT_MAX_SAMPLE_RATE_HZ,
            max_duration_secs: DEFAULT_MAX_DURATION_SECS,
        }
    }
}

impl VarispeedConfig {
    pub fn validate(&self) -> Result<(), VarispeedError> {
        ensure_positive_finite("min_ratio", self.min_ratio)?;
        ensure_positive_finite("max_ratio", self.max_ratio)?;
        if self.min_ratio > self.max_ratio {
            return Err(VarispeedError::InvalidConfigRange {
                field: "ratio",
                min: self.min_ratio,
                max: self.max_ratio,
            });
        }

        ensure_positive_finite("min_bpm", self.min_bpm)?;
        ensure_positive_finite("max_bpm", self.max_bpm)?;
        if self.min_bpm > self.max_bpm {
            return Err(VarispeedError::InvalidConfigRange {
                field: "bpm",
                min: self.min_bpm,
                max: self.max_bpm,
            });
        }

        ensure_positive_finite("min_sample_rate_hz", self.min_sample_rate_hz)?;
        ensure_positive_finite("max_sample_rate_hz", self.max_sample_rate_hz)?;
        if self.min_sample_rate_hz > self.max_sample_rate_hz {
            return Err(VarispeedError::InvalidConfigRange {
                field: "sample_rate_hz",
                min: self.min_sample_rate_hz,
                max: self.max_sample_rate_hz,
            });
        }

        ensure_positive_finite("max_duration_secs", self.max_duration_secs)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VarispeedRatio {
    speed_ratio: f64,
    mode: VarispeedMode,
    direction: TapeTransportDirection,
}

impl VarispeedRatio {
    pub fn nominal() -> Self {
        Self {
            speed_ratio: NOMINAL_RATIO,
            mode: VarispeedMode::SpeedAndPitch,
            direction: TapeTransportDirection::Forward,
        }
    }

    pub fn from_ratio(
        ratio: f64,
        mode: VarispeedMode,
        direction: TapeTransportDirection,
        cfg: &VarispeedConfig,
    ) -> Result<Self, VarispeedError> {
        cfg.validate()?;
        ensure_positive_finite("speed_ratio", ratio)?;
        if ratio < cfg.min_ratio || ratio > cfg.max_ratio {
            return Err(VarispeedError::RatioOutOfRange {
                ratio,
                min_ratio: cfg.min_ratio,
                max_ratio: cfg.max_ratio,
            });
        }
        Ok(Self {
            speed_ratio: ratio,
            mode,
            direction,
        })
    }

    pub fn from_semitones(
        semitones: f64,
        mode: VarispeedMode,
        direction: TapeTransportDirection,
        cfg: &VarispeedConfig,
    ) -> Result<Self, VarispeedError> {
        cfg.validate()?;
        ensure_finite("semitones", semitones)?;
        let min_semitones = SEMITONES_PER_OCTAVE * cfg.min_ratio.log2();
        let max_semitones = SEMITONES_PER_OCTAVE * cfg.max_ratio.log2();
        if semitones < min_semitones || semitones > max_semitones {
            return Err(VarispeedError::SemitonesOutOfRange {
                semitones,
                min_semitones,
                max_semitones,
            });
        }
        let ratio = semitones_to_ratio(semitones)?;
        Ok(Self {
            speed_ratio: ratio,
            mode,
            direction,
        })
    }

    pub fn from_cents(
        cents: f64,
        mode: VarispeedMode,
        direction: TapeTransportDirection,
        cfg: &VarispeedConfig,
    ) -> Result<Self, VarispeedError> {
        ensure_finite("cents", cents)?;
        let semitones = cents / CENTS_PER_SEMITONE;
        Self::from_semitones(semitones, mode, direction, cfg)
    }

    pub fn from_percent_offset(
        percent: f64,
        mode: VarispeedMode,
        direction: TapeTransportDirection,
        cfg: &VarispeedConfig,
    ) -> Result<Self, VarispeedError> {
        cfg.validate()?;
        ensure_finite("percent_offset", percent)?;
        let min_percent = (cfg.min_ratio - NOMINAL_RATIO) * PERCENT_SCALE;
        let max_percent = (cfg.max_ratio - NOMINAL_RATIO) * PERCENT_SCALE;
        if percent < min_percent || percent > max_percent {
            return Err(VarispeedError::PercentOutOfRange {
                percent,
                min_percent,
                max_percent,
            });
        }
        let ratio = NOMINAL_RATIO + percent / PERCENT_SCALE;
        Ok(Self {
            speed_ratio: ratio,
            mode,
            direction,
        })
    }

    pub fn from_bpm_change(
        source_bpm: f64,
        target_bpm: f64,
        mode: VarispeedMode,
        direction: TapeTransportDirection,
        cfg: &VarispeedConfig,
    ) -> Result<Self, VarispeedError> {
        cfg.validate()?;
        validate_bpm(source_bpm, cfg)?;
        validate_bpm(target_bpm, cfg)?;
        let ratio = target_bpm / source_bpm;
        Self::from_ratio(ratio, mode, direction, cfg)
    }

    pub fn from_sample_rate_shift(
        source_hz: f64,
        playback_hz: f64,
        mode: VarispeedMode,
        direction: TapeTransportDirection,
        cfg: &VarispeedConfig,
    ) -> Result<Self, VarispeedError> {
        cfg.validate()?;
        validate_sample_rate(source_hz, cfg)?;
        validate_sample_rate(playback_hz, cfg)?;
        let ratio = playback_hz / source_hz;
        Self::from_ratio(ratio, mode, direction, cfg)
    }

    pub fn from_durations(
        source_duration_secs: f64,
        target_duration_secs: f64,
        mode: VarispeedMode,
        direction: TapeTransportDirection,
        cfg: &VarispeedConfig,
    ) -> Result<Self, VarispeedError> {
        cfg.validate()?;
        validate_positive_duration("source_duration_secs", source_duration_secs, cfg)?;
        validate_positive_duration("target_duration_secs", target_duration_secs, cfg)?;
        let ratio = source_duration_secs / target_duration_secs;
        Self::from_ratio(ratio, mode, direction, cfg)
    }

    pub fn speed_ratio(&self) -> f64 {
        self.speed_ratio
    }

    pub fn mode(&self) -> VarispeedMode {
        self.mode
    }

    pub fn direction(&self) -> TapeTransportDirection {
        self.direction
    }

    pub fn signed_speed_ratio(&self) -> f64 {
        self.speed_ratio * self.direction.sign()
    }

    pub fn effective_speed_ratio(&self) -> f64 {
        match self.mode {
            VarispeedMode::SpeedAndPitch | VarispeedMode::SpeedOnly => self.speed_ratio,
            VarispeedMode::PitchOnly => NOMINAL_RATIO,
        }
    }

    pub fn pitch_ratio(&self) -> f64 {
        match self.mode {
            VarispeedMode::SpeedAndPitch | VarispeedMode::PitchOnly => self.speed_ratio,
            VarispeedMode::SpeedOnly => NOMINAL_RATIO,
        }
    }

    pub fn time_scale(&self) -> f64 {
        match self.mode {
            VarispeedMode::SpeedAndPitch | VarispeedMode::SpeedOnly => {
                NOMINAL_RATIO / self.speed_ratio
            }
            VarispeedMode::PitchOnly => NOMINAL_RATIO,
        }
    }

    pub fn percent_offset(&self) -> f64 {
        (self.speed_ratio - NOMINAL_RATIO) * PERCENT_SCALE
    }

    pub fn semitone_offset(&self) -> f64 {
        SEMITONES_PER_OCTAVE * self.pitch_ratio().log2()
    }

    pub fn cents_offset(&self) -> f64 {
        CENTS_PER_OCTAVE * self.pitch_ratio().log2()
    }

    pub fn is_linked(&self) -> bool {
        self.mode == VarispeedMode::SpeedAndPitch
    }

    pub fn is_nominal(&self, tolerance: f64) -> bool {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return false;
        }
        self.direction == TapeTransportDirection::Forward
            && (self.speed_ratio - NOMINAL_RATIO).abs() <= tolerance
    }

    pub fn invert(&self, cfg: &VarispeedConfig) -> Result<Self, VarispeedError> {
        let inverse = NOMINAL_RATIO / self.speed_ratio;
        Self::from_ratio(inverse, self.mode, self.direction, cfg)
    }

    pub fn compose(&self, next: &Self, cfg: &VarispeedConfig) -> Result<Self, VarispeedError> {
        if self.mode != next.mode {
            return Err(VarispeedError::IncompatibleModes {
                left: self.mode,
                right: next.mode,
            });
        }
        let combined_ratio = self.speed_ratio * next.speed_ratio;
        let combined_direction = self.direction.combine(next.direction);
        Self::from_ratio(combined_ratio, self.mode, combined_direction, cfg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapeDurationMapping {
    pub source_duration_secs: f64,
    pub mapped_duration_secs: f64,
    pub source_samples: u64,
    pub mapped_samples: u64,
    pub sample_rate_hz: f64,
    pub effective_playback_rate_hz: f64,
    pub source_bpm: f64,
    pub effective_bpm: f64,
    pub semitone_offset: f64,
    pub cents_offset: f64,
    pub percent_offset: f64,
    pub speed_ratio: f64,
    pub pitch_ratio: f64,
    pub time_scale: f64,
    pub mode: VarispeedMode,
    pub direction: TapeTransportDirection,
}

pub fn ratio_to_semitones(ratio: f64) -> Result<f64, VarispeedError> {
    ensure_positive_finite("ratio", ratio)?;
    Ok(SEMITONES_PER_OCTAVE * ratio.log2())
}

pub fn semitones_to_ratio(semitones: f64) -> Result<f64, VarispeedError> {
    ensure_finite("semitones", semitones)?;
    let ratio = 2.0_f64.powf(semitones / SEMITONES_PER_OCTAVE);
    ensure_positive_finite("ratio", ratio)?;
    Ok(ratio)
}

pub fn ratio_to_cents(ratio: f64) -> Result<f64, VarispeedError> {
    ensure_positive_finite("ratio", ratio)?;
    Ok(CENTS_PER_OCTAVE * ratio.log2())
}

pub fn cents_to_ratio(cents: f64) -> Result<f64, VarispeedError> {
    ensure_finite("cents", cents)?;
    let ratio = 2.0_f64.powf(cents / CENTS_PER_OCTAVE);
    ensure_positive_finite("ratio", ratio)?;
    Ok(ratio)
}

pub fn map_frequency_hz(source_hz: f64, varispeed: &VarispeedRatio) -> Result<f64, VarispeedError> {
    ensure_positive_finite("source_hz", source_hz)?;
    let mapped = source_hz * varispeed.pitch_ratio();
    ensure_positive_finite("mapped_hz", mapped)?;
    Ok(mapped)
}

pub fn map_duration_secs(
    source_duration_secs: f64,
    varispeed: &VarispeedRatio,
    cfg: &VarispeedConfig,
) -> Result<f64, VarispeedError> {
    cfg.validate()?;
    validate_non_negative_duration("source_duration_secs", source_duration_secs, cfg)?;
    let mapped = source_duration_secs * varispeed.time_scale();
    validate_non_negative_duration("mapped_duration_secs", mapped, cfg)?;
    Ok(mapped)
}

pub fn unmap_duration_secs(
    mapped_duration_secs: f64,
    varispeed: &VarispeedRatio,
    cfg: &VarispeedConfig,
) -> Result<f64, VarispeedError> {
    cfg.validate()?;
    validate_non_negative_duration("mapped_duration_secs", mapped_duration_secs, cfg)?;
    let source = mapped_duration_secs * varispeed.effective_speed_ratio();
    validate_non_negative_duration("source_duration_secs", source, cfg)?;
    Ok(source)
}

pub fn map_sample_position(
    source_frame: u64,
    varispeed: &VarispeedRatio,
) -> Result<u64, VarispeedError> {
    let mapped = (source_frame as f64) * varispeed.time_scale();
    if !mapped.is_finite() || mapped < 0.0 || mapped > (u64::MAX as f64) {
        return Err(VarispeedError::SampleIndexOverflow);
    }
    Ok(mapped.round() as u64)
}

pub fn map_timeline_position(
    source_secs: f64,
    clip_start_secs: f64,
    clip_duration_secs: f64,
    varispeed: &VarispeedRatio,
    cfg: &VarispeedConfig,
) -> Result<f64, VarispeedError> {
    cfg.validate()?;
    validate_non_negative_duration("source_secs", source_secs, cfg)?;
    validate_non_negative_duration("clip_start_secs", clip_start_secs, cfg)?;
    validate_non_negative_duration("clip_duration_secs", clip_duration_secs, cfg)?;
    let clip_end_secs = clip_start_secs + clip_duration_secs;
    if !clip_end_secs.is_finite() || source_secs < clip_start_secs || source_secs > clip_end_secs {
        return Err(VarispeedError::ClipPositionOutOfBounds {
            position_secs: source_secs,
            clip_start_secs,
            clip_end_secs,
        });
    }
    let relative = source_secs - clip_start_secs;
    let directed = match varispeed.direction() {
        TapeTransportDirection::Forward => relative,
        TapeTransportDirection::Reverse => clip_duration_secs - relative,
    };
    let mapped_relative = directed * varispeed.time_scale();
    let result = clip_start_secs + mapped_relative;
    validate_non_negative_duration("mapped_position_secs", result, cfg)?;
    Ok(result)
}

pub fn build_duration_mapping(
    source_duration_secs: f64,
    sample_rate_hz: f64,
    source_bpm: f64,
    varispeed: &VarispeedRatio,
    cfg: &VarispeedConfig,
) -> Result<TapeDurationMapping, VarispeedError> {
    cfg.validate()?;
    validate_non_negative_duration("source_duration_secs", source_duration_secs, cfg)?;
    validate_sample_rate(sample_rate_hz, cfg)?;
    validate_bpm(source_bpm, cfg)?;

    let mapped_duration_secs = map_duration_secs(source_duration_secs, varispeed, cfg)?;
    let source_samples = secs_to_samples(source_duration_secs, sample_rate_hz)?;
    let mapped_samples = secs_to_samples(mapped_duration_secs, sample_rate_hz)?;
    let effective_speed = varispeed.effective_speed_ratio();
    let effective_playback_rate_hz = sample_rate_hz * effective_speed;
    let effective_bpm = source_bpm * effective_speed;

    Ok(TapeDurationMapping {
        source_duration_secs,
        mapped_duration_secs,
        source_samples,
        mapped_samples,
        sample_rate_hz,
        effective_playback_rate_hz,
        source_bpm,
        effective_bpm,
        semitone_offset: varispeed.semitone_offset(),
        cents_offset: varispeed.cents_offset(),
        percent_offset: varispeed.percent_offset(),
        speed_ratio: varispeed.speed_ratio(),
        pitch_ratio: varispeed.pitch_ratio(),
        time_scale: varispeed.time_scale(),
        mode: varispeed.mode(),
        direction: varispeed.direction(),
    })
}

pub fn accumulate_tape_duration(
    segment_durations_secs: &[f64],
    ratios: &[VarispeedRatio],
    cfg: &VarispeedConfig,
) -> Result<f64, VarispeedError> {
    cfg.validate()?;
    if segment_durations_secs.is_empty() {
        return Err(VarispeedError::EmptyTapeSegments);
    }
    if segment_durations_secs.len() != ratios.len() {
        return Err(VarispeedError::SegmentCountMismatch {
            durations: segment_durations_secs.len(),
            ratios: ratios.len(),
        });
    }
    let mut total = 0.0;
    for (duration, ratio) in segment_durations_secs.iter().zip(ratios.iter()) {
        total += map_duration_secs(*duration, ratio, cfg)?;
        validate_non_negative_duration("accumulated_duration_secs", total, cfg)?;
    }
    Ok(total)
}

fn ensure_finite(field: &'static str, value: f64) -> Result<(), VarispeedError> {
    if !value.is_finite() {
        return Err(VarispeedError::NonFiniteInput { field });
    }
    Ok(())
}

fn ensure_positive_finite(field: &'static str, value: f64) -> Result<(), VarispeedError> {
    ensure_finite(field, value)?;
    if value <= 0.0 {
        return Err(VarispeedError::NonPositiveValue { field, value });
    }
    Ok(())
}

fn validate_bpm(bpm: f64, cfg: &VarispeedConfig) -> Result<(), VarispeedError> {
    ensure_finite("bpm", bpm)?;
    if bpm < cfg.min_bpm || bpm > cfg.max_bpm {
        return Err(VarispeedError::BpmOutOfRange {
            bpm,
            min_bpm: cfg.min_bpm,
            max_bpm: cfg.max_bpm,
        });
    }
    Ok(())
}

fn validate_sample_rate(sample_rate_hz: f64, cfg: &VarispeedConfig) -> Result<(), VarispeedError> {
    ensure_finite("sample_rate_hz", sample_rate_hz)?;
    if sample_rate_hz < cfg.min_sample_rate_hz || sample_rate_hz > cfg.max_sample_rate_hz {
        return Err(VarispeedError::SampleRateOutOfRange {
            sample_rate_hz,
            min_hz: cfg.min_sample_rate_hz,
            max_hz: cfg.max_sample_rate_hz,
        });
    }
    Ok(())
}

fn validate_positive_duration(
    field: &'static str,
    seconds: f64,
    cfg: &VarispeedConfig,
) -> Result<(), VarispeedError> {
    ensure_positive_finite(field, seconds)?;
    if seconds > cfg.max_duration_secs {
        return Err(VarispeedError::DurationOutOfRange {
            seconds,
            max_seconds: cfg.max_duration_secs,
        });
    }
    Ok(())
}

fn validate_non_negative_duration(
    field: &'static str,
    seconds: f64,
    cfg: &VarispeedConfig,
) -> Result<(), VarispeedError> {
    ensure_finite(field, seconds)?;
    if seconds < 0.0 || seconds > cfg.max_duration_secs {
        return Err(VarispeedError::DurationOutOfRange {
            seconds,
            max_seconds: cfg.max_duration_secs,
        });
    }
    Ok(())
}

fn secs_to_samples(seconds: f64, sample_rate_hz: f64) -> Result<u64, VarispeedError> {
    let raw = seconds * sample_rate_hz;
    if !raw.is_finite() || raw < 0.0 || raw > (u64::MAX as f64) {
        return Err(VarispeedError::SampleIndexOverflow);
    }
    Ok(raw.round() as u64)
}

#[cfg(test)]
mod tests;
