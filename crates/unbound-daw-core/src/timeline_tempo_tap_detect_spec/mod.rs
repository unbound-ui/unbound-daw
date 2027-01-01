use std::collections::VecDeque;
use std::error::Error;
use std::fmt;

const DEFAULT_WINDOW_SIZE: usize = 8;
const DEFAULT_MIN_BPM: f64 = 30.0;
const DEFAULT_MAX_BPM: f64 = 300.0;
const DEFAULT_RESET_GAP_MS: f64 = 2500.0;
const DEFAULT_OUTLIER_FACTOR: f64 = 2.5;
const DEFAULT_OCTAVE_TOLERANCE: f64 = 0.08;
const MAD_SCALE: f64 = 1.4826;
const MIN_SPREAD_EPS: f64 = 1e-6;
const MS_PER_MINUTE: f64 = 60_000.0;

#[derive(Clone, Debug, PartialEq)]
pub enum TapTempoError {
    NonFiniteTimestamp,
    NonMonotonicTimestamp,
    NonFiniteBpm,
    BpmOutOfRange { min: f64, max: f64 },
    InvalidWindowSize,
    InvalidOutlierThreshold,
    InvalidResetGap,
    InvalidSmoothingAlpha,
    InvalidOctaveTolerance,
    InsufficientTaps,
    AllIntervalsRejected,
}

impl fmt::Display for TapTempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteTimestamp => write!(f, "敲击时间戳必须为有限数值"),
            Self::NonMonotonicTimestamp => write!(f, "敲击时间戳必须严格递增"),
            Self::NonFiniteBpm => write!(f, "速度值必须为有限数值"),
            Self::BpmOutOfRange { min, max } => {
                write!(f, "速度值超出允许范围：{min:.2} 至 {max:.2} BPM")
            }
            Self::InvalidWindowSize => write!(f, "滑动窗口容量必须至少为 2"),
            Self::InvalidOutlierThreshold => write!(f, "离群值判定阈值必须为大于 0 的有限数值"),
            Self::InvalidResetGap => write!(f, "会话重置间隔必须为大于 0 的有限数值"),
            Self::InvalidSmoothingAlpha => write!(f, "指数平滑系数必须位于 (0, 1] 区间内"),
            Self::InvalidOctaveTolerance => write!(f, "倍半拍判定容差必须位于 (0, 0.5) 区间内"),
            Self::InsufficientTaps => write!(f, "敲击样本不足，至少需要两次有效敲击"),
            Self::AllIntervalsRejected => write!(f, "窗口内全部间隔均被判定为离群值"),
        }
    }
}

impl Error for TapTempoError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutlierPolicy {
    Ignore,
    TrimMedianMad,
    IqrFence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OctaveRelation {
    Normal,
    DoubleTime,
    HalfTime,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SmoothingMode {
    SimpleMean,
    WeightedMean,
    Exponential { alpha: f64 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct TapDetectConfig {
    pub window_size: usize,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub reset_gap_ms: f64,
    pub outlier_policy: OutlierPolicy,
    pub outlier_factor: f64,
    pub smoothing: SmoothingMode,
    pub reference_bpm: Option<f64>,
    pub octave_tolerance_ratio: f64,
}

impl Default for TapDetectConfig {
    fn default() -> Self {
        Self {
            window_size: DEFAULT_WINDOW_SIZE,
            min_bpm: DEFAULT_MIN_BPM,
            max_bpm: DEFAULT_MAX_BPM,
            reset_gap_ms: DEFAULT_RESET_GAP_MS,
            outlier_policy: OutlierPolicy::TrimMedianMad,
            outlier_factor: DEFAULT_OUTLIER_FACTOR,
            smoothing: SmoothingMode::WeightedMean,
            reference_bpm: None,
            octave_tolerance_ratio: DEFAULT_OCTAVE_TOLERANCE,
        }
    }
}

impl TapDetectConfig {
    pub fn validate(&self) -> Result<(), TapTempoError> {
        if self.window_size < 2 {
            return Err(TapTempoError::InvalidWindowSize);
        }
        if !self.min_bpm.is_finite() || !self.max_bpm.is_finite() {
            return Err(TapTempoError::NonFiniteBpm);
        }
        if self.min_bpm <= 0.0 || self.max_bpm <= self.min_bpm {
            return Err(TapTempoError::BpmOutOfRange {
                min: self.min_bpm,
                max: self.max_bpm,
            });
        }
        if !self.reset_gap_ms.is_finite() || self.reset_gap_ms <= 0.0 {
            return Err(TapTempoError::InvalidResetGap);
        }
        if !self.outlier_factor.is_finite() || self.outlier_factor <= 0.0 {
            return Err(TapTempoError::InvalidOutlierThreshold);
        }
        if let SmoothingMode::Exponential { alpha } = self.smoothing {
            if !alpha.is_finite() || alpha <= 0.0 || alpha > 1.0 {
                return Err(TapTempoError::InvalidSmoothingAlpha);
            }
        }
        if let Some(reference) = self.reference_bpm {
            if !reference.is_finite() {
                return Err(TapTempoError::NonFiniteBpm);
            }
            if reference < self.min_bpm || reference > self.max_bpm {
                return Err(TapTempoError::BpmOutOfRange {
                    min: self.min_bpm,
                    max: self.max_bpm,
                });
            }
        }
        if !self.octave_tolerance_ratio.is_finite()
            || self.octave_tolerance_ratio <= 0.0
            || self.octave_tolerance_ratio >= 0.5
        {
            return Err(TapTempoError::InvalidOctaveTolerance);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TapAnalysis {
    pub raw_bpm: f64,
    pub smoothed_bpm: f64,
    pub effective_bpm: f64,
    pub mean_interval_ms: f64,
    pub median_interval_ms: f64,
    pub accepted_intervals: usize,
    pub rejected_intervals: usize,
    pub octave_relation: OctaveRelation,
    pub session_reset: bool,
    pub confidence: f64,
}

#[derive(Clone, Debug)]
pub struct TapTempoDetector {
    config: TapDetectConfig,
    intervals_ms: VecDeque<f64>,
    last_timestamp_ms: Option<f64>,
    tap_count: usize,
    last_analysis: Option<TapAnalysis>,
}

impl TapTempoDetector {
    pub fn new(config: TapDetectConfig) -> Result<Self, TapTempoError> {
        config.validate()?;
        Ok(Self {
            config,
            intervals_ms: VecDeque::new(),
            last_timestamp_ms: None,
            tap_count: 0,
            last_analysis: None,
        })
    }

    pub fn config(&self) -> &TapDetectConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.intervals_ms.clear();
        self.last_timestamp_ms = None;
        self.tap_count = 0;
        self.last_analysis = None;
    }

    pub fn tap_count(&self) -> usize {
        self.tap_count
    }

    pub fn interval_count(&self) -> usize {
        self.intervals_ms.len()
    }

    pub fn last_analysis(&self) -> Option<&TapAnalysis> {
        self.last_analysis.as_ref()
    }

    pub fn record_tap(&mut self, timestamp_ms: f64) -> Result<Option<TapAnalysis>, TapTempoError> {
        if !timestamp_ms.is_finite() {
            return Err(TapTempoError::NonFiniteTimestamp);
        }
        let mut session_reset = false;
        if let Some(prev) = self.last_timestamp_ms {
            if timestamp_ms <= prev {
                return Err(TapTempoError::NonMonotonicTimestamp);
            }
            let delta = timestamp_ms - prev;
            if delta > self.config.reset_gap_ms {
                self.intervals_ms.clear();
                self.tap_count = 0;
                self.last_analysis = None;
                session_reset = true;
            } else {
                if self.intervals_ms.len() == self.config.window_size {
                    let _ = self.intervals_ms.pop_front();
                }
                self.intervals_ms.push_back(delta);
            }
        }
        self.last_timestamp_ms = Some(timestamp_ms);
        self.tap_count += 1;

        if self.intervals_ms.is_empty() {
            return Ok(None);
        }

        let slice: Vec<f64> = self.intervals_ms.iter().copied().collect();
        let mut analysis = self.analyze_intervals(&slice)?;
        analysis.session_reset = session_reset;
        self.last_analysis = Some(analysis.clone());
        Ok(Some(analysis))
    }

    pub fn record_taps(
        &mut self,
        timestamps_ms: &[f64],
    ) -> Result<Option<TapAnalysis>, TapTempoError> {
        let mut latest = None;
        for &timestamp in timestamps_ms {
            latest = self.record_tap(timestamp)?;
        }
        Ok(latest)
    }

    pub fn analyze_intervals(&self, intervals_ms: &[f64]) -> Result<TapAnalysis, TapTempoError> {
        if intervals_ms.is_empty() {
            return Err(TapTempoError::InsufficientTaps);
        }
        for &value in intervals_ms {
            if !value.is_finite() || value <= 0.0 {
                return Err(TapTempoError::NonMonotonicTimestamp);
            }
        }

        let sorted_all = sorted_copy(intervals_ms);
        let median_all = median_of_sorted(&sorted_all);
        let (kept, rejected) = filter_outliers(
            intervals_ms,
            self.config.outlier_policy,
            self.config.outlier_factor,
        );
        if kept.is_empty() {
            return Err(TapTempoError::AllIntervalsRejected);
        }

        let mean_ms = kept.iter().sum::<f64>() / (kept.len() as f64);
        let smoothed_ms = smooth_intervals(&kept, self.config.smoothing);
        let raw_bpm = MS_PER_MINUTE / mean_ms;
        let smoothed_bpm = MS_PER_MINUTE / smoothed_ms;

        if !raw_bpm.is_finite() || !smoothed_bpm.is_finite() {
            return Err(TapTempoError::NonFiniteBpm);
        }

        let (octave_relation, effective_bpm) = classify_octave(
            smoothed_bpm,
            self.config.reference_bpm,
            self.config.octave_tolerance_ratio,
        );

        if effective_bpm < self.config.min_bpm || effective_bpm > self.config.max_bpm {
            return Err(TapTempoError::BpmOutOfRange {
                min: self.config.min_bpm,
                max: self.config.max_bpm,
            });
        }

        let confidence = compute_confidence(&kept, rejected, mean_ms);

        Ok(TapAnalysis {
            raw_bpm,
            smoothed_bpm,
            effective_bpm,
            mean_interval_ms: mean_ms,
            median_interval_ms: median_all,
            accepted_intervals: kept.len(),
            rejected_intervals: rejected,
            octave_relation,
            session_reset: false,
            confidence,
        })
    }
}

fn sorted_copy(values: &[f64]) -> Vec<f64> {
    let mut copy = values.to_vec();
    copy.sort_by(f64::total_cmp);
    copy
}

fn median_of_sorted(sorted: &[f64]) -> f64 {
    let len = sorted.len();
    if len == 0 {
        return 0.0;
    }
    let mid = len / 2;
    if len.is_multiple_of(2) {
        0.5 * (sorted[mid - 1] + sorted[mid])
    } else {
        sorted[mid]
    }
}

fn quantile_of_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = q * ((sorted.len() - 1) as f64);
    let low = pos.floor() as usize;
    let high = pos.ceil() as usize;
    let weight = pos - (low as f64);
    sorted[low] * (1.0 - weight) + sorted[high] * weight
}

fn filter_outliers(intervals: &[f64], policy: OutlierPolicy, factor: f64) -> (Vec<f64>, usize) {
    if intervals.len() < 3 || matches!(policy, OutlierPolicy::Ignore) {
        return (intervals.to_vec(), 0);
    }

    let sorted = sorted_copy(intervals);
    let (lower, upper) = match policy {
        OutlierPolicy::Ignore => return (intervals.to_vec(), 0),
        OutlierPolicy::TrimMedianMad => {
            let median = median_of_sorted(&sorted);
            let deviations: Vec<f64> = sorted.iter().map(|v| (v - median).abs()).collect();
            let sorted_dev = sorted_copy(&deviations);
            let mad = median_of_sorted(&sorted_dev);
            if mad <= MIN_SPREAD_EPS {
                let tolerance = median * 0.15 * (factor / DEFAULT_OUTLIER_FACTOR);
                (median - tolerance, median + tolerance)
            } else {
                let half_band = factor * MAD_SCALE * mad;
                (median - half_band, median + half_band)
            }
        }
        OutlierPolicy::IqrFence => {
            let q1 = quantile_of_sorted(&sorted, 0.25);
            let q3 = quantile_of_sorted(&sorted, 0.75);
            let iqr = q3 - q1;
            if iqr <= MIN_SPREAD_EPS {
                let median = median_of_sorted(&sorted);
                let tolerance = median * 0.15 * (factor / DEFAULT_OUTLIER_FACTOR);
                (median - tolerance, median + tolerance)
            } else {
                (q1 - factor * iqr, q3 + factor * iqr)
            }
        }
    };

    let mut kept = Vec::with_capacity(intervals.len());
    let mut rejected = 0usize;
    for &value in intervals {
        if value >= lower && value <= upper {
            kept.push(value);
        } else {
            rejected += 1;
        }
    }
    (kept, rejected)
}

fn smooth_intervals(intervals: &[f64], mode: SmoothingMode) -> f64 {
    if intervals.is_empty() {
        return 0.0;
    }
    match mode {
        SmoothingMode::SimpleMean => intervals.iter().sum::<f64>() / (intervals.len() as f64),
        SmoothingMode::WeightedMean => {
            let mut weighted_sum = 0.0;
            let mut weight_total = 0.0;
            for (idx, &value) in intervals.iter().enumerate() {
                let weight = (idx + 1) as f64;
                weighted_sum += value * weight;
                weight_total += weight;
            }
            weighted_sum / weight_total
        }
        SmoothingMode::Exponential { alpha } => {
            let mut acc = intervals[0];
            for &value in &intervals[1..] {
                acc = alpha * value + (1.0 - alpha) * acc;
            }
            acc
        }
    }
}

fn classify_octave(bpm: f64, reference: Option<f64>, tolerance: f64) -> (OctaveRelation, f64) {
    let Some(ref_bpm) = reference else {
        return (OctaveRelation::Normal, bpm);
    };
    let double_ref = ref_bpm * 2.0;
    let half_ref = ref_bpm * 0.5;
    if ((bpm - double_ref).abs() / double_ref) <= tolerance {
        (OctaveRelation::DoubleTime, bpm * 0.5)
    } else if ((bpm - half_ref).abs() / half_ref) <= tolerance {
        (OctaveRelation::HalfTime, bpm * 2.0)
    } else {
        (OctaveRelation::Normal, bpm)
    }
}

fn compute_confidence(intervals: &[f64], rejected: usize, mean_ms: f64) -> f64 {
    let total = intervals.len() + rejected;
    if total == 0 || mean_ms <= MIN_SPREAD_EPS {
        return 0.0;
    }
    let retention = (intervals.len() as f64) / (total as f64);
    let sample_factor = ((intervals.len() as f64) / 4.0).clamp(0.25, 1.0);
    let variance = intervals
        .iter()
        .map(|v| {
            let d = v - mean_ms;
            d * d
        })
        .sum::<f64>()
        / (intervals.len() as f64);
    let cv = variance.sqrt() / mean_ms;
    let stability = (1.0 - cv * 2.0).clamp(0.0, 1.0);
    (retention * sample_factor * stability).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests;
