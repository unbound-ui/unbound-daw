use std::fmt;

#[cfg(test)]
mod tests;

const MIN_WINDOW_CAPACITY: usize = 2;
const MAX_WINDOW_CAPACITY: usize = 64;
const MAX_TRIM_RATIO: f64 = 0.45;
const MAX_SNAP_TOLERANCE: f64 = 0.25;
const MS_PER_MINUTE: f64 = 60_000.0;
const EPSILON: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapTempoError {
    InvalidWindowCapacity,
    InvalidTimeout,
    InvalidBpmBounds,
    InvalidMinInterval,
    InvalidTrimRatio,
    InvalidOutlierDeviationRatio,
    InvalidTimestamp,
    NonMonotonicTimestamp,
    ZeroInterval,
    InvalidAnchorBpm,
    InvalidSnapTolerance,
}

impl fmt::Display for TapTempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidWindowCapacity => "滑动窗口容量必须在 2 到 64 之间",
            Self::InvalidTimeout => "超时重置阈值必须为有限正数且不小于最小敲击间隔",
            Self::InvalidBpmBounds => "BPM 上下界必须为有限正数且下界不超过上界",
            Self::InvalidMinInterval => "最小敲击间隔必须为有限正数",
            Self::InvalidTrimRatio => "截尾比例必须位于 0.0 到 0.45 之间",
            Self::InvalidOutlierDeviationRatio => "离群偏差比例必须位于 0.0 到 1.0 之间",
            Self::InvalidTimestamp => "敲击时间戳必须为有限非负数",
            Self::NonMonotonicTimestamp => "敲击时间戳不能早于上一次敲击时间戳",
            Self::ZeroInterval => "相邻敲击间隔必须大于 0 毫秒",
            Self::InvalidAnchorBpm => "参考锚点 BPM 必须为有限正数",
            Self::InvalidSnapTolerance => "倍半速吸附容差比例必须位于 0.0 到 0.25 之间",
        };
        f.write_str(message)
    }
}

impl std::error::Error for TapTempoError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapTempoConfig {
    pub window_capacity: usize,
    pub timeout_ms: f64,
    pub min_interval_ms: f64,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub trim_ratio: f64,
    pub outlier_deviation_ratio: f64,
}

impl TapTempoConfig {
    pub fn default_config() -> Self {
        Self {
            window_capacity: 8,
            timeout_ms: 2_500.0,
            min_interval_ms: 150.0,
            min_bpm: 30.0,
            max_bpm: 300.0,
            trim_ratio: 0.2,
            outlier_deviation_ratio: 0.35,
        }
    }

    pub fn validate(&self) -> Result<(), TapTempoError> {
        if !(MIN_WINDOW_CAPACITY..=MAX_WINDOW_CAPACITY).contains(&self.window_capacity) {
            return Err(TapTempoError::InvalidWindowCapacity);
        }
        if !self.min_interval_ms.is_finite() || self.min_interval_ms <= 0.0 {
            return Err(TapTempoError::InvalidMinInterval);
        }
        if !self.timeout_ms.is_finite()
            || self.timeout_ms <= 0.0
            || self.timeout_ms < self.min_interval_ms
        {
            return Err(TapTempoError::InvalidTimeout);
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.max_bpm <= 0.0
            || self.min_bpm > self.max_bpm
        {
            return Err(TapTempoError::InvalidBpmBounds);
        }
        if !self.trim_ratio.is_finite() || self.trim_ratio < 0.0 || self.trim_ratio > MAX_TRIM_RATIO
        {
            return Err(TapTempoError::InvalidTrimRatio);
        }
        if !self.outlier_deviation_ratio.is_finite()
            || self.outlier_deviation_ratio < 0.0
            || self.outlier_deviation_ratio > 1.0
        {
            return Err(TapTempoError::InvalidOutlierDeviationRatio);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TapStabilityLevel {
    InsufficientSamples,
    Unstable,
    Converging,
    Locked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TempoOctaveSnap {
    Original,
    DoubleTime,
    HalfTime,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapTempoSnapshot {
    pub tap_count: usize,
    pub window_len: usize,
    pub accepted_interval_count: usize,
    pub rejected_outlier_count: usize,
    pub reset_due_to_timeout: bool,
    pub raw_median_ms: Option<f64>,
    pub trimmed_mean_ms: Option<f64>,
    pub estimated_bpm: Option<f64>,
    pub clamped_bpm: Option<f64>,
    pub jitter_cv: Option<f64>,
    pub stability_score: f64,
    pub stability_level: TapStabilityLevel,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OctaveSnapResult {
    pub source_bpm: f64,
    pub anchor_bpm: f64,
    pub snapped_bpm: f64,
    pub relation: TempoOctaveSnap,
    pub relative_error: f64,
}

#[derive(Clone, Debug)]
pub struct TapTempoEstimator {
    config: TapTempoConfig,
    intervals_ms: Vec<f64>,
    last_tap_ms: Option<f64>,
    tap_count: usize,
}

impl TapTempoEstimator {
    pub fn new(config: TapTempoConfig) -> Result<Self, TapTempoError> {
        config.validate()?;
        Ok(Self {
            config,
            intervals_ms: Vec::with_capacity(config.window_capacity),
            last_tap_ms: None,
            tap_count: 0,
        })
    }

    pub fn config(&self) -> &TapTempoConfig {
        &self.config
    }

    pub fn reset(&mut self) {
        self.intervals_ms.clear();
        self.last_tap_ms = None;
        self.tap_count = 0;
    }

    pub fn tap_count(&self) -> usize {
        self.tap_count
    }

    pub fn window_intervals(&self) -> &[f64] {
        &self.intervals_ms
    }

    pub fn last_tap_ms(&self) -> Option<f64> {
        self.last_tap_ms
    }

    pub fn record_tap(&mut self, timestamp_ms: f64) -> Result<TapTempoSnapshot, TapTempoError> {
        if !timestamp_ms.is_finite() || timestamp_ms < 0.0 {
            return Err(TapTempoError::InvalidTimestamp);
        }

        let mut reset_due_to_timeout = false;
        if let Some(prev_ms) = self.last_tap_ms {
            if timestamp_ms < prev_ms {
                return Err(TapTempoError::NonMonotonicTimestamp);
            }
            let delta_ms = timestamp_ms - prev_ms;
            if delta_ms <= EPSILON {
                return Err(TapTempoError::ZeroInterval);
            }
            if delta_ms > self.config.timeout_ms {
                self.intervals_ms.clear();
                self.tap_count = 1;
                self.last_tap_ms = Some(timestamp_ms);
                reset_due_to_timeout = true;
            } else {
                if delta_ms >= self.config.min_interval_ms {
                    if self.intervals_ms.len() == self.config.window_capacity {
                        self.intervals_ms.remove(0);
                    }
                    self.intervals_ms.push(delta_ms);
                }
                self.tap_count += 1;
                self.last_tap_ms = Some(timestamp_ms);
            }
        } else {
            self.tap_count = 1;
            self.last_tap_ms = Some(timestamp_ms);
        }

        Ok(self.build_snapshot(reset_due_to_timeout))
    }

    pub fn current_snapshot(&self) -> TapTempoSnapshot {
        self.build_snapshot(false)
    }

    fn build_snapshot(&self, reset_due_to_timeout: bool) -> TapTempoSnapshot {
        let raw_median_ms = compute_median(&self.intervals_ms);
        let (accepted, rejected_outlier_count) =
            filter_jitter_outliers(&self.intervals_ms, self.config.outlier_deviation_ratio);
        let accepted_interval_count = accepted.len();
        let trimmed_mean_ms = compute_trimmed_mean(&accepted, self.config.trim_ratio);
        let effective_ms = trimmed_mean_ms.or(raw_median_ms);
        let estimated_bpm = effective_ms.and_then(interval_ms_to_bpm);
        let clamped_bpm =
            estimated_bpm.map(|bpm| clamp_bpm(bpm, self.config.min_bpm, self.config.max_bpm));
        let jitter_cv = compute_coefficient_of_variation(&accepted);
        let stability_score = compute_stability_score(
            accepted_interval_count,
            self.intervals_ms.len(),
            self.config.window_capacity,
            jitter_cv,
        );
        let stability_level =
            classify_stability(accepted_interval_count, stability_score, jitter_cv);

        TapTempoSnapshot {
            tap_count: self.tap_count,
            window_len: self.intervals_ms.len(),
            accepted_interval_count,
            rejected_outlier_count,
            reset_due_to_timeout,
            raw_median_ms,
            trimmed_mean_ms,
            estimated_bpm,
            clamped_bpm,
            jitter_cv,
            stability_score,
            stability_level,
        }
    }
}

pub fn compute_median(values: &[f64]) -> Option<f64> {
    let mut sorted: Vec<f64> = values
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(f64::total_cmp);
    let mid = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        Some((sorted[mid - 1] + sorted[mid]) * 0.5)
    } else {
        Some(sorted[mid])
    }
}

pub fn compute_trimmed_mean(values: &[f64], trim_ratio: f64) -> Option<f64> {
    let mut sorted: Vec<f64> = values
        .iter()
        .copied()
        .filter(|v| v.is_finite() && *v > 0.0)
        .collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(f64::total_cmp);
    let bounded_ratio = trim_ratio.clamp(0.0, MAX_TRIM_RATIO);
    let max_trim = (sorted.len().saturating_sub(1)) / 2;
    let trim_count = ((sorted.len() as f64) * bounded_ratio).floor() as usize;
    let actual_trim = trim_count.min(max_trim);
    let slice = &sorted[actual_trim..sorted.len() - actual_trim];
    if slice.is_empty() {
        return None;
    }
    let sum: f64 = slice.iter().copied().sum();
    Some(sum / (slice.len() as f64))
}

pub fn filter_jitter_outliers(values: &[f64], deviation_ratio: f64) -> (Vec<f64>, usize) {
    let Some(median) = compute_median(values) else {
        return (Vec::new(), 0);
    };
    let ratio = deviation_ratio.clamp(0.0, 1.0);
    let lower = median * (1.0 - ratio);
    let upper = median * (1.0 + ratio);
    let mut accepted = Vec::with_capacity(values.len());
    let mut rejected = 0usize;
    for &value in values {
        if value.is_finite() && value > 0.0 && value >= lower && value <= upper {
            accepted.push(value);
        } else {
            rejected += 1;
        }
    }
    if accepted.is_empty() {
        let valid: Vec<f64> = values
            .iter()
            .copied()
            .filter(|v| v.is_finite() && *v > 0.0)
            .collect();
        return (valid, 0);
    }
    (accepted, rejected)
}

pub fn interval_ms_to_bpm(interval_ms: f64) -> Option<f64> {
    if !interval_ms.is_finite() || interval_ms <= 0.0 {
        return None;
    }
    let bpm = MS_PER_MINUTE / interval_ms;
    bpm.is_finite().then_some(bpm)
}

pub fn clamp_bpm(bpm: f64, min_bpm: f64, max_bpm: f64) -> f64 {
    let lo = min_bpm.min(max_bpm);
    let hi = min_bpm.max(max_bpm);
    bpm.clamp(lo, hi)
}

pub fn snap_octave_bpm(
    source_bpm: f64,
    anchor_bpm: f64,
    tolerance_ratio: f64,
    min_bpm: f64,
    max_bpm: f64,
) -> Result<OctaveSnapResult, TapTempoError> {
    if !source_bpm.is_finite() || source_bpm <= 0.0 {
        return Err(TapTempoError::InvalidBpmBounds);
    }
    if !anchor_bpm.is_finite() || anchor_bpm <= 0.0 {
        return Err(TapTempoError::InvalidAnchorBpm);
    }
    if !min_bpm.is_finite()
        || !max_bpm.is_finite()
        || min_bpm <= 0.0
        || max_bpm <= 0.0
        || min_bpm > max_bpm
    {
        return Err(TapTempoError::InvalidBpmBounds);
    }
    if !tolerance_ratio.is_finite() || tolerance_ratio < 0.0 || tolerance_ratio > MAX_SNAP_TOLERANCE
    {
        return Err(TapTempoError::InvalidSnapTolerance);
    }

    let candidates = [
        (TempoOctaveSnap::Original, source_bpm),
        (TempoOctaveSnap::DoubleTime, source_bpm * 2.0),
        (TempoOctaveSnap::HalfTime, source_bpm * 0.5),
    ];

    let mut best_relation = TempoOctaveSnap::Original;
    let mut best_bpm = clamp_bpm(source_bpm, min_bpm, max_bpm);
    let mut best_error = ((source_bpm - anchor_bpm) / anchor_bpm).abs();

    for (relation, candidate_bpm) in candidates {
        if candidate_bpm < min_bpm || candidate_bpm > max_bpm {
            continue;
        }
        let error = ((candidate_bpm - anchor_bpm) / anchor_bpm).abs();
        if error <= tolerance_ratio && error + EPSILON < best_error {
            best_relation = relation;
            best_bpm = candidate_bpm;
            best_error = error;
        } else if relation == TempoOctaveSnap::Original && error <= tolerance_ratio {
            best_relation = TempoOctaveSnap::Original;
            best_bpm = candidate_bpm;
            best_error = error;
        }
    }

    if best_relation == TempoOctaveSnap::Original && best_error > tolerance_ratio {
        best_bpm = clamp_bpm(source_bpm, min_bpm, max_bpm);
    }

    Ok(OctaveSnapResult {
        source_bpm,
        anchor_bpm,
        snapped_bpm: best_bpm,
        relation: best_relation,
        relative_error: best_error,
    })
}

fn compute_coefficient_of_variation(values: &[f64]) -> Option<f64> {
    if values.len() < 2 {
        return None;
    }
    let mean = values.iter().copied().sum::<f64>() / (values.len() as f64);
    if !mean.is_finite() || mean <= EPSILON {
        return None;
    }
    let variance = values
        .iter()
        .map(|v| {
            let diff = *v - mean;
            diff * diff
        })
        .sum::<f64>()
        / (values.len() as f64);
    Some(variance.sqrt() / mean)
}

fn compute_stability_score(
    accepted_count: usize,
    total_window_count: usize,
    window_capacity: usize,
    jitter_cv: Option<f64>,
) -> f64 {
    if accepted_count < 2 || total_window_count == 0 || window_capacity == 0 {
        return 0.0;
    }
    let target_samples = window_capacity.min(4) as f64;
    let sample_factor = ((accepted_count as f64) / target_samples).clamp(0.0, 1.0);
    let retention_factor = ((accepted_count as f64) / (total_window_count as f64)).clamp(0.0, 1.0);
    let cv = jitter_cv.unwrap_or(1.0);
    let consistency_factor = (1.0 - cv / 0.15).clamp(0.0, 1.0);
    (sample_factor * 0.35 + retention_factor * 0.15 + consistency_factor * 0.50).clamp(0.0, 1.0)
}

fn classify_stability(
    accepted_count: usize,
    stability_score: f64,
    jitter_cv: Option<f64>,
) -> TapStabilityLevel {
    if accepted_count < 2 {
        return TapStabilityLevel::InsufficientSamples;
    }
    let cv = jitter_cv.unwrap_or(1.0);
    if accepted_count >= 3 && stability_score >= 0.85 && cv <= 0.03 {
        TapStabilityLevel::Locked
    } else if stability_score >= 0.55 {
        TapStabilityLevel::Converging
    } else {
        TapStabilityLevel::Unstable
    }
}
