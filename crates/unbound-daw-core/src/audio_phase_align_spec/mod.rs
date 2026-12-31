#[cfg(test)]
mod tests;

use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNELS: usize = 2;
const MAX_CHANNELS: usize = 64;
const MIN_SEARCH_WINDOW_MS: f64 = 0.5;
const MAX_SEARCH_WINDOW_MS: f64 = 250.0;
const DEFAULT_SEARCH_WINDOW_MS: f64 = 30.0;
const MIN_POLARITY_INVERT_THRESHOLD: f64 = 0.25;
const MAX_POLARITY_INVERT_THRESHOLD: f64 = 0.99;
const DEFAULT_POLARITY_INVERT_THRESHOLD: f64 = 0.55;
const MIN_PEAK_CONFIDENCE_RATIO: f64 = 1.15;
const MAX_PEAK_CONFIDENCE_RATIO: f64 = 20.0;
const DEFAULT_PEAK_CONFIDENCE_RATIO: f64 = 1.50;
const MIN_CORRELATION_ABS_THRESHOLD: f64 = 0.15;
const MAX_CORRELATION_ABS_THRESHOLD: f64 = 0.99;
const DEFAULT_CORRELATION_ABS_THRESHOLD: f64 = 0.35;
const MIN_RMS_ENERGY_FLOOR: f64 = 1e-6;
const MAX_RMS_ENERGY_FLOOR: f64 = 0.5;
const DEFAULT_RMS_ENERGY_FLOOR: f64 = 1e-4;
const SPEED_OF_SOUND_MS: f64 = 343.0;
const MILLISECONDS_PER_SECOND: f64 = 1000.0;
const MIN_FRAME_COUNT: usize = 16;
const SECONDARY_EXCLUSION_RADIUS: i64 = 1;
const MIN_CORRELATION_DENOM: f64 = 1e-12;
const MAX_SUB_SAMPLE_OFFSET: f64 = 0.5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PhaseAlignError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channel_count: usize,
    },
    InvalidSearchWindowMs {
        window_ms: String,
    },
    SearchWindowExceedsSignalLength {
        window_samples: usize,
        signal_samples: usize,
    },
    InvalidPolarityThreshold {
        threshold: String,
    },
    InvalidConfidenceRatio {
        ratio: String,
    },
    InvalidCorrelationThreshold {
        threshold: String,
    },
    InvalidEnergyFloor {
        floor: String,
    },
    EmptyChannelName {
        channel_index: usize,
    },
    DuplicateChannelId {
        channel_id: u32,
    },
    ReferenceChannelNotFound {
        channel_id: u32,
    },
    NoActiveReferenceCandidate,
    InsufficientSamples {
        actual: usize,
        minimum: usize,
    },
    MismatchedChannelLength {
        expected: usize,
        actual: usize,
    },
    NonFiniteSample {
        channel_index: usize,
    },
    NonFiniteMetric {
        field: &'static str,
    },
    CorrelationOutOfRange {
        value: String,
    },
    NegativeSecondaryPeak {
        value: String,
    },
    SubSampleOffsetOutOfRange {
        value: String,
    },
    LowPeakConfidence {
        primary: String,
        secondary: String,
        min_ratio: String,
    },
    LowCorrelationMagnitude {
        value: String,
        min_abs: String,
    },
    ChannelSignalCountMismatch {
        probe_count: usize,
        signal_count: usize,
    },
}

impl fmt::Display for PhaseAlignError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率超出合法范围：{sample_rate_hz} Hz（允许 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidChannelCount { channel_count } => {
                write!(
                    f,
                    "通道数量超出合法范围：{channel_count}（允许 {MIN_CHANNELS}..={MAX_CHANNELS}）"
                )
            }
            Self::InvalidSearchWindowMs { window_ms } => {
                write!(
                    f,
                    "最大搜索窗时长超出合法范围：{window_ms} ms（允许 {MIN_SEARCH_WINDOW_MS}..={MAX_SEARCH_WINDOW_MS} ms）"
                )
            }
            Self::SearchWindowExceedsSignalLength {
                window_samples,
                signal_samples,
            } => {
                write!(
                    f,
                    "搜索窗采样点数 {window_samples} 超过或等于信号长度 {signal_samples}"
                )
            }
            Self::InvalidPolarityThreshold { threshold } => {
                write!(
                    f,
                    "极性反转决策阈值超出合法范围：{threshold}（允许 {MIN_POLARITY_INVERT_THRESHOLD}..={MAX_POLARITY_INVERT_THRESHOLD}）"
                )
            }
            Self::InvalidConfidenceRatio { ratio } => {
                write!(
                    f,
                    "互相关峰置信度比值阈值超出合法范围：{ratio}（允许 {MIN_PEAK_CONFIDENCE_RATIO}..={MAX_PEAK_CONFIDENCE_RATIO}）"
                )
            }
            Self::InvalidCorrelationThreshold { threshold } => {
                write!(
                    f,
                    "最小互相关幅值阈值超出合法范围：{threshold}（允许 {MIN_CORRELATION_ABS_THRESHOLD}..={MAX_CORRELATION_ABS_THRESHOLD}）"
                )
            }
            Self::InvalidEnergyFloor { floor } => {
                write!(
                    f,
                    "有效参考通道均方根能量下限超出合法范围：{floor}（允许 {MIN_RMS_ENERGY_FLOOR}..={MAX_RMS_ENERGY_FLOOR}）"
                )
            }
            Self::EmptyChannelName { channel_index } => {
                write!(f, "第 {channel_index} 号通道名称不能为空")
            }
            Self::DuplicateChannelId { channel_id } => {
                write!(f, "存在重复的通道编号：{channel_id}")
            }
            Self::ReferenceChannelNotFound { channel_id } => {
                write!(f, "未找到指定的参考通道编号：{channel_id}")
            }
            Self::NoActiveReferenceCandidate => {
                write!(f, "没有满足能量下限或有效瞬态条件的多通道参考候选")
            }
            Self::InsufficientSamples { actual, minimum } => {
                write!(f, "信号采样点数不足：当前 {actual}，最少需要 {minimum}")
            }
            Self::MismatchedChannelLength { expected, actual } => {
                write!(f, "通道信号长度不一致：参考 {expected}，目标 {actual}")
            }
            Self::NonFiniteSample { channel_index } => {
                write!(f, "第 {channel_index} 号通道包含非有限采样值")
            }
            Self::NonFiniteMetric { field } => {
                write!(f, "指标字段包含非有限数值：{field}")
            }
            Self::CorrelationOutOfRange { value } => {
                write!(f, "互相关系数超出合法范围：{value}（允许 -1.0..=1.0）")
            }
            Self::NegativeSecondaryPeak { value } => {
                write!(f, "次峰互相关幅值不能为负数：{value}")
            }
            Self::SubSampleOffsetOutOfRange { value } => {
                write!(f, "亚采样偏移超出合法范围：{value}（允许 -0.5..=0.5）")
            }
            Self::LowPeakConfidence {
                primary,
                secondary,
                min_ratio,
            } => {
                write!(
                    f,
                    "互相关主峰置信度不足：主峰 {primary}，次峰 {secondary}，最小比值要求 {min_ratio}"
                )
            }
            Self::LowCorrelationMagnitude { value, min_abs } => {
                write!(
                    f,
                    "互相关主峰幅值过低：当前 {value}，最小幅值要求 {min_abs}"
                )
            }
            Self::ChannelSignalCountMismatch {
                probe_count,
                signal_count,
            } => {
                write!(
                    f,
                    "通道探测信息数量与信号数组数量不一致：探测 {probe_count}，信号 {signal_count}"
                )
            }
        }
    }
}

impl Error for PhaseAlignError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReferenceSelectionPolicy {
    ExplicitChannel(u32),
    HighestRmsEnergy,
    LowestNoiseFloor,
    EarliestTransient,
    ClosestToGroupCentroid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolarityDecision {
    Normal,
    Invert,
    Ambiguous,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PhaseAlignSpec {
    pub sample_rate_hz: u32,
    pub max_search_window_ms: f64,
    pub polarity_invert_threshold: f64,
    pub min_peak_confidence_ratio: f64,
    pub min_correlation_abs: f64,
    pub rms_energy_floor: f64,
    pub reference_policy: ReferenceSelectionPolicy,
    pub allow_sub_sample_interpolation: bool,
}

impl PhaseAlignSpec {
    pub fn default_for_sample_rate(sample_rate_hz: u32) -> Result<Self, PhaseAlignError> {
        let spec = Self {
            sample_rate_hz,
            max_search_window_ms: DEFAULT_SEARCH_WINDOW_MS,
            polarity_invert_threshold: DEFAULT_POLARITY_INVERT_THRESHOLD,
            min_peak_confidence_ratio: DEFAULT_PEAK_CONFIDENCE_RATIO,
            min_correlation_abs: DEFAULT_CORRELATION_ABS_THRESHOLD,
            rms_energy_floor: DEFAULT_RMS_ENERGY_FLOOR,
            reference_policy: ReferenceSelectionPolicy::HighestRmsEnergy,
            allow_sub_sample_interpolation: true,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), PhaseAlignError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(PhaseAlignError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if !self.max_search_window_ms.is_finite()
            || !(MIN_SEARCH_WINDOW_MS..=MAX_SEARCH_WINDOW_MS).contains(&self.max_search_window_ms)
        {
            return Err(PhaseAlignError::InvalidSearchWindowMs {
                window_ms: format_metric(self.max_search_window_ms),
            });
        }
        if !self.polarity_invert_threshold.is_finite()
            || !(MIN_POLARITY_INVERT_THRESHOLD..=MAX_POLARITY_INVERT_THRESHOLD)
                .contains(&self.polarity_invert_threshold)
        {
            return Err(PhaseAlignError::InvalidPolarityThreshold {
                threshold: format_metric(self.polarity_invert_threshold),
            });
        }
        if !self.min_peak_confidence_ratio.is_finite()
            || !(MIN_PEAK_CONFIDENCE_RATIO..=MAX_PEAK_CONFIDENCE_RATIO)
                .contains(&self.min_peak_confidence_ratio)
        {
            return Err(PhaseAlignError::InvalidConfidenceRatio {
                ratio: format_metric(self.min_peak_confidence_ratio),
            });
        }
        if !self.min_correlation_abs.is_finite()
            || !(MIN_CORRELATION_ABS_THRESHOLD..=MAX_CORRELATION_ABS_THRESHOLD)
                .contains(&self.min_correlation_abs)
        {
            return Err(PhaseAlignError::InvalidCorrelationThreshold {
                threshold: format_metric(self.min_correlation_abs),
            });
        }
        if !self.rms_energy_floor.is_finite()
            || !(MIN_RMS_ENERGY_FLOOR..=MAX_RMS_ENERGY_FLOOR).contains(&self.rms_energy_floor)
        {
            return Err(PhaseAlignError::InvalidEnergyFloor {
                floor: format_metric(self.rms_energy_floor),
            });
        }
        Ok(())
    }

    pub fn max_search_window_samples(&self) -> Result<usize, PhaseAlignError> {
        self.validate()?;
        let samples =
            (self.max_search_window_ms / MILLISECONDS_PER_SECOND) * f64::from(self.sample_rate_hz);
        let rounded = samples.round();
        if rounded < 1.0 {
            return Ok(1);
        }
        Ok(rounded as usize)
    }

    pub fn max_acoustic_distance_meters(&self) -> Result<f64, PhaseAlignError> {
        self.validate()?;
        Ok((self.max_search_window_ms / MILLISECONDS_PER_SECOND) * SPEED_OF_SOUND_MS)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelProbe {
    pub channel_id: u32,
    pub name: String,
    pub rms_energy: f64,
    pub noise_floor_rms: f64,
    pub first_transient_sample: Option<usize>,
    pub group_distance_meters: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CorrelationPeak {
    pub lag_samples: i64,
    pub signed_peak: f64,
    pub secondary_peak_abs: f64,
    pub sub_sample_offset: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChannelAlignmentPlan {
    pub channel_id: u32,
    pub reference_channel_id: u32,
    pub delay_offset_samples: i64,
    pub delay_offset_ms: f64,
    pub sub_sample_offset: f64,
    pub polarity: PolarityDecision,
    pub signed_correlation: f64,
    pub confidence_ratio: f64,
    pub confident: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MultiChannelAlignmentSummary {
    pub reference_channel_id: u32,
    pub max_search_window_samples: usize,
    pub plans: Vec<ChannelAlignmentPlan>,
}

fn format_metric(value: f64) -> String {
    format!("{value:.4}")
}

fn validate_probes(channels: &[ChannelProbe]) -> Result<(), PhaseAlignError> {
    if !(MIN_CHANNELS..=MAX_CHANNELS).contains(&channels.len()) {
        return Err(PhaseAlignError::InvalidChannelCount {
            channel_count: channels.len(),
        });
    }
    let mut seen_ids: Vec<u32> = Vec::with_capacity(channels.len());
    for (index, probe) in channels.iter().enumerate() {
        if probe.name.trim().is_empty() {
            return Err(PhaseAlignError::EmptyChannelName {
                channel_index: index,
            });
        }
        if seen_ids.contains(&probe.channel_id) {
            return Err(PhaseAlignError::DuplicateChannelId {
                channel_id: probe.channel_id,
            });
        }
        seen_ids.push(probe.channel_id);
        if !probe.rms_energy.is_finite() || probe.rms_energy < 0.0 {
            return Err(PhaseAlignError::NonFiniteMetric {
                field: "rms_energy",
            });
        }
        if !probe.noise_floor_rms.is_finite() || probe.noise_floor_rms < 0.0 {
            return Err(PhaseAlignError::NonFiniteMetric {
                field: "noise_floor_rms",
            });
        }
        if !probe.group_distance_meters.is_finite() || probe.group_distance_meters < 0.0 {
            return Err(PhaseAlignError::NonFiniteMetric {
                field: "group_distance_meters",
            });
        }
    }
    Ok(())
}

pub fn select_reference_channel(
    spec: &PhaseAlignSpec,
    channels: &[ChannelProbe],
) -> Result<u32, PhaseAlignError> {
    spec.validate()?;
    validate_probes(channels)?;

    match spec.reference_policy {
        ReferenceSelectionPolicy::ExplicitChannel(target_id) => {
            let probe = channels
                .iter()
                .find(|item| item.channel_id == target_id)
                .ok_or(PhaseAlignError::ReferenceChannelNotFound {
                    channel_id: target_id,
                })?;
            if probe.rms_energy < spec.rms_energy_floor {
                return Err(PhaseAlignError::NoActiveReferenceCandidate);
            }
            Ok(probe.channel_id)
        }
        ReferenceSelectionPolicy::HighestRmsEnergy => {
            let mut best: Option<&ChannelProbe> = None;
            for probe in channels {
                if probe.rms_energy < spec.rms_energy_floor {
                    continue;
                }
                let replace = match best {
                    None => true,
                    Some(current) => {
                        probe.rms_energy > current.rms_energy
                            || (probe.rms_energy == current.rms_energy
                                && probe.channel_id < current.channel_id)
                    }
                };
                if replace {
                    best = Some(probe);
                }
            }
            best.map(|item| item.channel_id)
                .ok_or(PhaseAlignError::NoActiveReferenceCandidate)
        }
        ReferenceSelectionPolicy::LowestNoiseFloor => {
            let mut best: Option<&ChannelProbe> = None;
            for probe in channels {
                if probe.rms_energy < spec.rms_energy_floor {
                    continue;
                }
                let replace = match best {
                    None => true,
                    Some(current) => {
                        probe.noise_floor_rms < current.noise_floor_rms
                            || (probe.noise_floor_rms == current.noise_floor_rms
                                && probe.channel_id < current.channel_id)
                    }
                };
                if replace {
                    best = Some(probe);
                }
            }
            best.map(|item| item.channel_id)
                .ok_or(PhaseAlignError::NoActiveReferenceCandidate)
        }
        ReferenceSelectionPolicy::EarliestTransient => {
            let mut best: Option<(&ChannelProbe, usize)> = None;
            for probe in channels {
                if probe.rms_energy < spec.rms_energy_floor {
                    continue;
                }
                let Some(transient) = probe.first_transient_sample else {
                    continue;
                };
                let replace = match best {
                    None => true,
                    Some((current, current_transient)) => {
                        transient < current_transient
                            || (transient == current_transient
                                && probe.channel_id < current.channel_id)
                    }
                };
                if replace {
                    best = Some((probe, transient));
                }
            }
            best.map(|(item, _)| item.channel_id)
                .ok_or(PhaseAlignError::NoActiveReferenceCandidate)
        }
        ReferenceSelectionPolicy::ClosestToGroupCentroid => {
            let mut best: Option<&ChannelProbe> = None;
            for probe in channels {
                if probe.rms_energy < spec.rms_energy_floor {
                    continue;
                }
                let replace = match best {
                    None => true,
                    Some(current) => {
                        probe.group_distance_meters < current.group_distance_meters
                            || (probe.group_distance_meters == current.group_distance_meters
                                && probe.channel_id < current.channel_id)
                    }
                };
                if replace {
                    best = Some(probe);
                }
            }
            best.map(|item| item.channel_id)
                .ok_or(PhaseAlignError::NoActiveReferenceCandidate)
        }
    }
}

pub fn decide_polarity(
    spec: &PhaseAlignSpec,
    signed_peak: f64,
) -> Result<PolarityDecision, PhaseAlignError> {
    spec.validate()?;
    if !signed_peak.is_finite() || !(-1.0..=1.0).contains(&signed_peak) {
        return Err(PhaseAlignError::CorrelationOutOfRange {
            value: format_metric(signed_peak),
        });
    }
    if signed_peak <= -spec.polarity_invert_threshold {
        Ok(PolarityDecision::Invert)
    } else if signed_peak >= spec.polarity_invert_threshold {
        Ok(PolarityDecision::Normal)
    } else {
        Ok(PolarityDecision::Ambiguous)
    }
}

pub fn validate_peak_confidence(
    spec: &PhaseAlignSpec,
    peak: &CorrelationPeak,
) -> Result<f64, PhaseAlignError> {
    spec.validate()?;
    if !peak.signed_peak.is_finite() || !(-1.0..=1.0).contains(&peak.signed_peak) {
        return Err(PhaseAlignError::CorrelationOutOfRange {
            value: format_metric(peak.signed_peak),
        });
    }
    if !peak.secondary_peak_abs.is_finite() || peak.secondary_peak_abs < 0.0 {
        return Err(PhaseAlignError::NegativeSecondaryPeak {
            value: format_metric(peak.secondary_peak_abs),
        });
    }
    if !peak.sub_sample_offset.is_finite()
        || !(-MAX_SUB_SAMPLE_OFFSET..=MAX_SUB_SAMPLE_OFFSET).contains(&peak.sub_sample_offset)
    {
        return Err(PhaseAlignError::SubSampleOffsetOutOfRange {
            value: format_metric(peak.sub_sample_offset),
        });
    }
    let primary_abs = peak.signed_peak.abs();
    if primary_abs < spec.min_correlation_abs {
        return Err(PhaseAlignError::LowCorrelationMagnitude {
            value: format_metric(primary_abs),
            min_abs: format_metric(spec.min_correlation_abs),
        });
    }
    let ratio = if peak.secondary_peak_abs == 0.0 {
        f64::INFINITY
    } else {
        primary_abs / peak.secondary_peak_abs
    };
    if ratio < spec.min_peak_confidence_ratio {
        return Err(PhaseAlignError::LowPeakConfidence {
            primary: format_metric(primary_abs),
            secondary: format_metric(peak.secondary_peak_abs),
            min_ratio: format_metric(spec.min_peak_confidence_ratio),
        });
    }
    Ok(ratio)
}

fn validate_signal_pair(reference: &[f64], target: &[f64]) -> Result<(), PhaseAlignError> {
    if reference.len() < MIN_FRAME_COUNT {
        return Err(PhaseAlignError::InsufficientSamples {
            actual: reference.len(),
            minimum: MIN_FRAME_COUNT,
        });
    }
    if reference.len() != target.len() {
        return Err(PhaseAlignError::MismatchedChannelLength {
            expected: reference.len(),
            actual: target.len(),
        });
    }
    for sample in reference {
        if !sample.is_finite() {
            return Err(PhaseAlignError::NonFiniteSample { channel_index: 0 });
        }
    }
    for sample in target {
        if !sample.is_finite() {
            return Err(PhaseAlignError::NonFiniteSample { channel_index: 1 });
        }
    }
    Ok(())
}

fn normalized_correlation_at_lag(reference: &[f64], target: &[f64], lag: i64) -> f64 {
    let len = reference.len() as i64;
    let start = if lag >= 0 { lag } else { 0 };
    let end = if lag >= 0 { len } else { len + lag };
    if end <= start {
        return 0.0;
    }
    let mut dot = 0.0;
    let mut ref_energy = 0.0;
    let mut tgt_energy = 0.0;
    let mut index = start;
    while index < end {
        let tgt_idx = index as usize;
        let ref_idx = (index - lag) as usize;
        let r = reference[ref_idx];
        let t = target[tgt_idx];
        dot += r * t;
        ref_energy += r * r;
        tgt_energy += t * t;
        index += 1;
    }
    let denom = (ref_energy * tgt_energy).sqrt();
    if denom < MIN_CORRELATION_DENOM {
        return 0.0;
    }
    (dot / denom).clamp(-1.0, 1.0)
}

fn parabolic_sub_sample_offset(prev: f64, center: f64, next: f64) -> f64 {
    let denom = prev - 2.0 * center + next;
    if denom.abs() < MIN_CORRELATION_DENOM {
        return 0.0;
    }
    let delta = 0.5 * (prev - next) / denom;
    if !delta.is_finite() {
        return 0.0;
    }
    delta.clamp(-MAX_SUB_SAMPLE_OFFSET, MAX_SUB_SAMPLE_OFFSET)
}

pub fn estimate_delay_offset(
    spec: &PhaseAlignSpec,
    reference: &[f64],
    target: &[f64],
) -> Result<CorrelationPeak, PhaseAlignError> {
    spec.validate()?;
    validate_signal_pair(reference, target)?;
    let max_lag = spec.max_search_window_samples()?;
    if max_lag >= reference.len() {
        return Err(PhaseAlignError::SearchWindowExceedsSignalLength {
            window_samples: max_lag,
            signal_samples: reference.len(),
        });
    }
    let max_lag_i64 = max_lag as i64;
    let capacity = max_lag.saturating_mul(2).saturating_add(1);
    let mut correlations: Vec<f64> = Vec::with_capacity(capacity);
    let mut lag = -max_lag_i64;
    while lag <= max_lag_i64 {
        correlations.push(normalized_correlation_at_lag(reference, target, lag));
        lag += 1;
    }

    let mut best_idx = 0usize;
    let mut best_abs = -1.0;
    for (idx, value) in correlations.iter().enumerate() {
        let abs_val = value.abs();
        if abs_val > best_abs {
            best_abs = abs_val;
            best_idx = idx;
        }
    }

    let best_lag = best_idx as i64 - max_lag_i64;
    let signed_peak = correlations[best_idx];

    let mut secondary_peak_abs = 0.0;
    for (idx, value) in correlations.iter().enumerate() {
        let current_lag = idx as i64 - max_lag_i64;
        if (current_lag - best_lag).abs() <= SECONDARY_EXCLUSION_RADIUS {
            continue;
        }
        let abs_val = value.abs();
        if abs_val > secondary_peak_abs {
            secondary_peak_abs = abs_val;
        }
    }

    let sub_sample_offset =
        if spec.allow_sub_sample_interpolation && best_idx > 0 && best_idx + 1 < correlations.len()
        {
            parabolic_sub_sample_offset(
                correlations[best_idx - 1].abs(),
                correlations[best_idx].abs(),
                correlations[best_idx + 1].abs(),
            )
        } else {
            0.0
        };

    Ok(CorrelationPeak {
        lag_samples: best_lag,
        signed_peak,
        secondary_peak_abs,
        sub_sample_offset,
    })
}

pub fn plan_channel_alignment(
    spec: &PhaseAlignSpec,
    reference_channel_id: u32,
    channel_id: u32,
    reference: &[f64],
    target: &[f64],
) -> Result<ChannelAlignmentPlan, PhaseAlignError> {
    let peak = estimate_delay_offset(spec, reference, target)?;
    let polarity = decide_polarity(spec, peak.signed_peak)?;
    let confidence_ratio = if peak.secondary_peak_abs == 0.0 {
        f64::INFINITY
    } else {
        peak.signed_peak.abs() / peak.secondary_peak_abs
    };
    let confident = validate_peak_confidence(spec, &peak).is_ok();
    let delay_offset_ms = (peak.lag_samples as f64 + peak.sub_sample_offset)
        * MILLISECONDS_PER_SECOND
        / f64::from(spec.sample_rate_hz);
    Ok(ChannelAlignmentPlan {
        channel_id,
        reference_channel_id,
        delay_offset_samples: peak.lag_samples,
        delay_offset_ms,
        sub_sample_offset: peak.sub_sample_offset,
        polarity,
        signed_correlation: peak.signed_peak,
        confidence_ratio,
        confident,
    })
}

pub fn build_alignment_summary(
    spec: &PhaseAlignSpec,
    probes: &[ChannelProbe],
    signals: &[&[f64]],
) -> Result<MultiChannelAlignmentSummary, PhaseAlignError> {
    spec.validate()?;
    if probes.len() != signals.len() {
        return Err(PhaseAlignError::ChannelSignalCountMismatch {
            probe_count: probes.len(),
            signal_count: signals.len(),
        });
    }
    let reference_channel_id = select_reference_channel(spec, probes)?;
    let ref_index = probes
        .iter()
        .position(|probe| probe.channel_id == reference_channel_id)
        .ok_or(PhaseAlignError::ReferenceChannelNotFound {
            channel_id: reference_channel_id,
        })?;
    let reference_signal = signals[ref_index];
    let max_search_window_samples = spec.max_search_window_samples()?;

    let mut plans = Vec::with_capacity(probes.len().saturating_sub(1));
    for (idx, probe) in probes.iter().enumerate() {
        if idx == ref_index {
            continue;
        }
        let plan = plan_channel_alignment(
            spec,
            reference_channel_id,
            probe.channel_id,
            reference_signal,
            signals[idx],
        )?;
        plans.push(plan);
    }

    Ok(MultiChannelAlignmentSummary {
        reference_channel_id,
        max_search_window_samples,
        plans,
    })
}
