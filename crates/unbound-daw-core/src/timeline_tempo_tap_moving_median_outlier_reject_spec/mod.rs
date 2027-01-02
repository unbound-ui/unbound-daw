use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_DEBOUNCE_MIN_INTERVAL_MS: u64 = 120;
const DEFAULT_TIMEOUT_RESET_MS: u64 = 2500;
const DEFAULT_WINDOW_CAPACITY: usize = 8;
const DEFAULT_MIN_BPM: f64 = 30.0;
const DEFAULT_MAX_BPM: f64 = 300.0;
const DEFAULT_MAD_MULTIPLIER: f64 = 3.0;
const DEFAULT_MAD_FLOOR_MS: f64 = 12.0;
const DEFAULT_PREFERRED_MIN_BPM: f64 = 70.0;
const DEFAULT_PREFERRED_MAX_BPM: f64 = 180.0;
const MIN_REGRESSION_TAPS: usize = 2;
const MIN_MAD_INTERVALS: usize = 3;
const MS_PER_MINUTE: f64 = 60_000.0;
const MAD_CONSISTENCY_SCALE: f64 = 1.4826;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TapTempoSpecError {
    InvalidDebounceInterval {
        min_interval_ms: u64,
        timeout_reset_ms: u64,
    },
    InvalidWindowCapacity {
        capacity: usize,
    },
    InvalidBpmRange {
        min_bpm: u32,
        max_bpm: u32,
    },
    InvalidMadThreshold {
        scale_milli: u32,
    },
    InvalidPreferredRange {
        preferred_min_bpm: u32,
        preferred_max_bpm: u32,
        min_bpm: u32,
        max_bpm: u32,
    },
    NonMonotonicTimestamp {
        previous_ms: u64,
        current_ms: u64,
    },
}

impl fmt::Display for TapTempoSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDebounceInterval {
                min_interval_ms,
                timeout_reset_ms,
            } => write!(
                f,
                "防抖最小间隔（{}毫秒）必须大于0且小于超时重置阈值（{}毫秒）",
                min_interval_ms, timeout_reset_ms
            ),
            Self::InvalidWindowCapacity { capacity } => {
                write!(f, "滑动窗口容量（{}）必须至少为2", capacity)
            }
            Self::InvalidBpmRange { min_bpm, max_bpm } => {
                write!(
                    f,
                    "速度范围无效：下限{}必须大于0且小于上限{}",
                    min_bpm, max_bpm
                )
            }
            Self::InvalidMadThreshold { scale_milli } => {
                write!(
                    f,
                    "中值绝对偏差倍率（{:.3}）必须为有限正数",
                    *scale_milli as f64 / 1000.0
                )
            }
            Self::InvalidPreferredRange {
                preferred_min_bpm,
                preferred_max_bpm,
                min_bpm,
                max_bpm,
            } => write!(
                f,
                "常规速度偏好区间（{}–{}）必须满足{}<=下限<上限<={}",
                preferred_min_bpm, preferred_max_bpm, min_bpm, max_bpm
            ),
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "敲击时间戳非单调递增：上次{}毫秒，本次{}毫秒",
                previous_ms, current_ms
            ),
        }
    }
}

impl Error for TapTempoSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoSpecConfig {
    pub debounce_min_interval_ms: u64,
    pub timeout_reset_ms: u64,
    pub window_capacity: usize,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub mad_multiplier: f64,
    pub mad_floor_ms: f64,
    pub preferred_min_bpm: f64,
    pub preferred_max_bpm: f64,
}

impl Default for TapTempoSpecConfig {
    fn default() -> Self {
        Self {
            debounce_min_interval_ms: DEFAULT_DEBOUNCE_MIN_INTERVAL_MS,
            timeout_reset_ms: DEFAULT_TIMEOUT_RESET_MS,
            window_capacity: DEFAULT_WINDOW_CAPACITY,
            min_bpm: DEFAULT_MIN_BPM,
            max_bpm: DEFAULT_MAX_BPM,
            mad_multiplier: DEFAULT_MAD_MULTIPLIER,
            mad_floor_ms: DEFAULT_MAD_FLOOR_MS,
            preferred_min_bpm: DEFAULT_PREFERRED_MIN_BPM,
            preferred_max_bpm: DEFAULT_PREFERRED_MAX_BPM,
        }
    }
}

impl TapTempoSpecConfig {
    pub fn new(
        debounce_min_interval_ms: u64,
        timeout_reset_ms: u64,
        window_capacity: usize,
        min_bpm: f64,
        max_bpm: f64,
        mad_multiplier: f64,
        mad_floor_ms: f64,
        preferred_min_bpm: f64,
        preferred_max_bpm: f64,
    ) -> Result<Self, TapTempoSpecError> {
        let cfg = Self {
            debounce_min_interval_ms,
            timeout_reset_ms,
            window_capacity,
            min_bpm,
            max_bpm,
            mad_multiplier,
            mad_floor_ms,
            preferred_min_bpm,
            preferred_max_bpm,
        };
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), TapTempoSpecError> {
        if self.debounce_min_interval_ms == 0
            || self.debounce_min_interval_ms >= self.timeout_reset_ms
        {
            return Err(TapTempoSpecError::InvalidDebounceInterval {
                min_interval_ms: self.debounce_min_interval_ms,
                timeout_reset_ms: self.timeout_reset_ms,
            });
        }
        if self.window_capacity < MIN_REGRESSION_TAPS {
            return Err(TapTempoSpecError::InvalidWindowCapacity {
                capacity: self.window_capacity,
            });
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.min_bpm >= self.max_bpm
        {
            return Err(TapTempoSpecError::InvalidBpmRange {
                min_bpm: self.min_bpm.max(0.0).round() as u32,
                max_bpm: self.max_bpm.max(0.0).round() as u32,
            });
        }
        if !self.mad_multiplier.is_finite()
            || self.mad_multiplier <= 0.0
            || !self.mad_floor_ms.is_finite()
            || self.mad_floor_ms <= 0.0
        {
            return Err(TapTempoSpecError::InvalidMadThreshold {
                scale_milli: (self.mad_multiplier.max(0.0) * 1000.0).round() as u32,
            });
        }
        if !self.preferred_min_bpm.is_finite()
            || !self.preferred_max_bpm.is_finite()
            || self.preferred_min_bpm < self.min_bpm
            || self.preferred_max_bpm > self.max_bpm
            || self.preferred_min_bpm >= self.preferred_max_bpm
        {
            return Err(TapTempoSpecError::InvalidPreferredRange {
                preferred_min_bpm: self.preferred_min_bpm.max(0.0).round() as u32,
                preferred_max_bpm: self.preferred_max_bpm.max(0.0).round() as u32,
                min_bpm: self.min_bpm.max(0.0).round() as u32,
                max_bpm: self.max_bpm.max(0.0).round() as u32,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapEventDisposition {
    InitialAnchor,
    Debounced,
    WindowReset,
    Accepted,
    OutlierRejected,
}

impl TapEventDisposition {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::InitialAnchor => "起始锚点",
            Self::Debounced => "防抖忽略",
            Self::WindowReset => "超时重置",
            Self::Accepted => "有效敲击",
            Self::OutlierRejected => "离群剔除",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoFoldDirection {
    KeepOriginal,
    SuggestHalfTime,
    SuggestDoubleTime,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TempoFoldHint {
    pub direction: TempoFoldDirection,
    pub suggested_bpm: f64,
    pub factor_label: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapSample {
    pub sequence_id: u64,
    pub timestamp_ms: u64,
    pub raw_interval_ms: Option<u64>,
    pub disposition: TapEventDisposition,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MedianOutlierStats {
    pub raw_interval_count: usize,
    pub kept_interval_count: usize,
    pub rejected_interval_count: usize,
    pub median_interval_ms: f64,
    pub mad_ms: f64,
    pub scaled_sigma_ms: f64,
    pub lower_bound_ms: f64,
    pub upper_bound_ms: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatPhasePrediction {
    pub slope_ms_per_beat: f64,
    pub intercept_ms: f64,
    pub next_beat_index: u64,
    pub next_beat_ms: f64,
    pub phase_residual_rms_ms: f64,
    pub current_phase_offset_ms: f64,
    pub confidence_ratio: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoEstimate {
    pub session_epoch: u64,
    pub disposition: TapEventDisposition,
    pub active_tap_count: usize,
    pub bpm: Option<f64>,
    pub interval_ms: Option<f64>,
    pub outlier_stats: Option<MedianOutlierStats>,
    pub prediction: Option<BeatPhasePrediction>,
    pub fold_hint: Option<TempoFoldHint>,
    pub disposition_counts: BTreeMap<String, usize>,
    pub rejected_sequences: BTreeSet<u64>,
}

#[derive(Debug, Clone)]
pub struct TapTempoEstimator {
    config: TapTempoSpecConfig,
    session_epoch: u64,
    next_sequence_id: u64,
    last_accepted_ms: Option<u64>,
    taps: Vec<(u64, u64)>,
    disposition_counts: BTreeMap<String, usize>,
    rejected_sequences: BTreeSet<u64>,
}

impl TapTempoEstimator {
    pub fn new(config: TapTempoSpecConfig) -> Result<Self, TapTempoSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            session_epoch: 1,
            next_sequence_id: 1,
            last_accepted_ms: None,
            taps: Vec::new(),
            disposition_counts: BTreeMap::new(),
            rejected_sequences: BTreeSet::new(),
        })
    }

    pub fn with_default_config() -> Self {
        Self {
            config: TapTempoSpecConfig::default(),
            session_epoch: 1,
            next_sequence_id: 1,
            last_accepted_ms: None,
            taps: Vec::new(),
            disposition_counts: BTreeMap::new(),
            rejected_sequences: BTreeSet::new(),
        }
    }

    pub fn config(&self) -> &TapTempoSpecConfig {
        &self.config
    }

    pub fn session_epoch(&self) -> u64 {
        self.session_epoch
    }

    pub fn active_tap_count(&self) -> usize {
        self.taps.len()
    }

    pub fn reset(&mut self) {
        self.session_epoch = self.session_epoch.saturating_add(1);
        self.last_accepted_ms = None;
        self.taps.clear();
        self.rejected_sequences.clear();
    }

    pub fn record_tap(&mut self, timestamp_ms: u64) -> Result<TapTempoEstimate, TapTempoSpecError> {
        if let Some(previous_ms) = self.last_accepted_ms {
            if timestamp_ms < previous_ms {
                return Err(TapTempoSpecError::NonMonotonicTimestamp {
                    previous_ms,
                    current_ms: timestamp_ms,
                });
            }
            let delta = timestamp_ms - previous_ms;
            if delta < self.config.debounce_min_interval_ms {
                self.bump_disposition(TapEventDisposition::Debounced);
                return Ok(self.evaluate(TapEventDisposition::Debounced));
            }
            if delta > self.config.timeout_reset_ms {
                self.reset();
                let seq = self.alloc_sequence();
                self.taps.push((seq, timestamp_ms));
                self.last_accepted_ms = Some(timestamp_ms);
                self.bump_disposition(TapEventDisposition::WindowReset);
                return Ok(self.evaluate(TapEventDisposition::WindowReset));
            }
        }

        let seq = self.alloc_sequence();
        let was_empty = self.taps.is_empty();
        self.taps.push((seq, timestamp_ms));
        self.last_accepted_ms = Some(timestamp_ms);
        while self.taps.len() > self.config.window_capacity {
            let removed = self.taps.remove(0);
            self.rejected_sequences.remove(&removed.0);
        }

        if was_empty {
            self.bump_disposition(TapEventDisposition::InitialAnchor);
            return Ok(self.evaluate(TapEventDisposition::InitialAnchor));
        }

        let intervals = self.collect_intervals();
        let latest_rejected = match evaluate_mad_filter(
            &intervals,
            self.config.mad_multiplier,
            self.config.mad_floor_ms,
            self.config.min_bpm,
            self.config.max_bpm,
        ) {
            Some((_, mask)) => mask.last().copied().map(|kept| !kept).unwrap_or(false),
            None => false,
        };

        let disposition = if latest_rejected {
            self.rejected_sequences.insert(seq);
            TapEventDisposition::OutlierRejected
        } else {
            TapEventDisposition::Accepted
        };
        self.bump_disposition(disposition);
        Ok(self.evaluate(disposition))
    }

    pub fn evaluate(&self, disposition: TapEventDisposition) -> TapTempoEstimate {
        let intervals = self.collect_intervals();
        let filter_result = evaluate_mad_filter(
            &intervals,
            self.config.mad_multiplier,
            self.config.mad_floor_ms,
            self.config.min_bpm,
            self.config.max_bpm,
        );

        let (outlier_stats, prediction, bpm, interval_ms, fold_hint) = match filter_result {
            Some((stats, mask)) => {
                let regression_points =
                    self.build_regression_points(&mask, stats.median_interval_ms);
                let pred = fit_least_squares_beat_grid(&regression_points);
                let chosen_interval = pred
                    .as_ref()
                    .map(|p| p.slope_ms_per_beat)
                    .filter(|s| s.is_finite() && *s > 0.0)
                    .unwrap_or(stats.median_interval_ms);
                let min_interval = MS_PER_MINUTE / self.config.max_bpm;
                let max_interval = MS_PER_MINUTE / self.config.min_bpm;
                let clamped_interval = chosen_interval.clamp(min_interval, max_interval);
                let computed_bpm = MS_PER_MINUTE / clamped_interval;
                let hint = suggest_tempo_fold(
                    computed_bpm,
                    self.config.preferred_min_bpm,
                    self.config.preferred_max_bpm,
                    self.config.min_bpm,
                    self.config.max_bpm,
                );
                (
                    Some(stats),
                    pred,
                    Some(computed_bpm),
                    Some(clamped_interval),
                    Some(hint),
                )
            }
            None => (None, None, None, None, None),
        };

        TapTempoEstimate {
            session_epoch: self.session_epoch,
            disposition,
            active_tap_count: self.taps.len(),
            bpm,
            interval_ms,
            outlier_stats,
            prediction,
            fold_hint,
            disposition_counts: self.disposition_counts.clone(),
            rejected_sequences: self.rejected_sequences.clone(),
        }
    }

    pub fn predict_phase_at(&self, query_timestamp_ms: u64) -> Option<BeatPhasePrediction> {
        let intervals = self.collect_intervals();
        let (stats, mask) = evaluate_mad_filter(
            &intervals,
            self.config.mad_multiplier,
            self.config.mad_floor_ms,
            self.config.min_bpm,
            self.config.max_bpm,
        )?;
        let points = self.build_regression_points(&mask, stats.median_interval_ms);
        let mut pred = fit_least_squares_beat_grid(&points)?;
        let query_f = query_timestamp_ms as f64;
        let est_beat = (query_f - pred.intercept_ms) / pred.slope_ms_per_beat;
        let nearest = est_beat.round();
        let nearest_ms = pred.intercept_ms + pred.slope_ms_per_beat * nearest;
        pred.current_phase_offset_ms = query_f - nearest_ms;
        let next_idx = if est_beat.floor() < 0.0 {
            0.0
        } else {
            est_beat.floor() + 1.0
        };
        pred.next_beat_index = next_idx as u64;
        pred.next_beat_ms = pred.intercept_ms + pred.slope_ms_per_beat * next_idx;
        Some(pred)
    }

    pub fn recent_samples(&self) -> Vec<TapSample> {
        let mut samples = Vec::with_capacity(self.taps.len());
        let mut prev_ms: Option<u64> = None;
        for (seq, ts) in &self.taps {
            let raw_interval_ms = prev_ms.map(|p| ts.saturating_sub(p));
            let disposition = if prev_ms.is_none() {
                TapEventDisposition::InitialAnchor
            } else if self.rejected_sequences.contains(seq) {
                TapEventDisposition::OutlierRejected
            } else {
                TapEventDisposition::Accepted
            };
            samples.push(TapSample {
                sequence_id: *seq,
                timestamp_ms: *ts,
                raw_interval_ms,
                disposition,
            });
            prev_ms = Some(*ts);
        }
        samples
    }

    fn alloc_sequence(&mut self) -> u64 {
        let seq = self.next_sequence_id;
        self.next_sequence_id = self.next_sequence_id.saturating_add(1);
        seq
    }

    fn bump_disposition(&mut self, disposition: TapEventDisposition) {
        let key = disposition.label_zh().to_string();
        let entry = self.disposition_counts.entry(key).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    fn collect_intervals(&self) -> Vec<f64> {
        if self.taps.len() < MIN_REGRESSION_TAPS {
            return Vec::new();
        }
        let mut intervals = Vec::with_capacity(self.taps.len() - 1);
        for idx in 1..self.taps.len() {
            let delta = self.taps[idx].1.saturating_sub(self.taps[idx - 1].1);
            intervals.push(delta as f64);
        }
        intervals
    }

    fn build_regression_points(&self, mask: &[bool], median_interval_ms: f64) -> Vec<(f64, f64)> {
        if self.taps.len() < MIN_REGRESSION_TAPS || median_interval_ms <= 0.0 {
            return Vec::new();
        }
        let mut points = Vec::with_capacity(self.taps.len());
        let first_ts = self.taps[0].1 as f64;
        points.push((0.0, first_ts));
        let mut last_kept_ms = first_ts;
        let mut beat_index = 0.0;
        for idx in 1..self.taps.len() {
            let kept = mask.get(idx - 1).copied().unwrap_or(false);
            let ts = self.taps[idx].1 as f64;
            if kept {
                let delta_from_kept = (ts - last_kept_ms).max(0.0);
                let step = (delta_from_kept / median_interval_ms).round().max(1.0);
                beat_index += step;
                points.push((beat_index, ts));
                last_kept_ms = ts;
            }
        }
        points
    }
}

pub fn compute_median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if sorted.is_empty() {
        return None;
    }
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    if sorted.len() % 2 == 1 {
        Some(sorted[mid])
    } else {
        Some((sorted[mid - 1] + sorted[mid]) * 0.5)
    }
}

pub fn compute_mad(values: &[f64], median: f64) -> Option<f64> {
    if values.is_empty() || !median.is_finite() {
        return None;
    }
    let deviations: Vec<f64> = values
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .map(|v| (v - median).abs())
        .collect();
    compute_median(&deviations)
}

pub fn evaluate_mad_filter(
    intervals_ms: &[f64],
    mad_multiplier: f64,
    mad_floor_ms: f64,
    min_bpm: f64,
    max_bpm: f64,
) -> Option<(MedianOutlierStats, Vec<bool>)> {
    if intervals_ms.is_empty() {
        return None;
    }
    let median_interval_ms = compute_median(intervals_ms)?;
    let mad_ms = compute_mad(intervals_ms, median_interval_ms)?;
    let scaled_sigma_ms = (mad_ms * MAD_CONSISTENCY_SCALE).max(mad_floor_ms);
    let min_allowed_ms = MS_PER_MINUTE / max_bpm;
    let max_allowed_ms = MS_PER_MINUTE / min_bpm;
    let (lower_bound_ms, upper_bound_ms) = if intervals_ms.len() < MIN_MAD_INTERVALS {
        (min_allowed_ms, max_allowed_ms)
    } else {
        let lower = (median_interval_ms - mad_multiplier * scaled_sigma_ms).max(min_allowed_ms);
        let upper = (median_interval_ms + mad_multiplier * scaled_sigma_ms).min(max_allowed_ms);
        (lower, upper)
    };

    let mut mask = Vec::with_capacity(intervals_ms.len());
    let mut kept_count = 0usize;
    let mut rejected_count = 0usize;
    for value in intervals_ms {
        let is_kept = value.is_finite() && *value >= lower_bound_ms && *value <= upper_bound_ms;
        if is_kept {
            kept_count += 1;
        } else {
            rejected_count += 1;
        }
        mask.push(is_kept);
    }

    let stats = MedianOutlierStats {
        raw_interval_count: intervals_ms.len(),
        kept_interval_count: kept_count,
        rejected_interval_count: rejected_count,
        median_interval_ms,
        mad_ms,
        scaled_sigma_ms,
        lower_bound_ms,
        upper_bound_ms,
    };
    Some((stats, mask))
}

pub fn fit_least_squares_beat_grid(points: &[(f64, f64)]) -> Option<BeatPhasePrediction> {
    if points.len() < MIN_REGRESSION_TAPS {
        return None;
    }
    let count = points.len() as f64;
    let sum_x: f64 = points.iter().map(|(x, _)| *x).sum();
    let sum_y: f64 = points.iter().map(|(_, y)| *y).sum();
    let mean_x = sum_x / count;
    let mean_y = sum_y / count;

    let mut sxx = 0.0;
    let mut sxy = 0.0;
    for (x, y) in points {
        let dx = *x - mean_x;
        let dy = *y - mean_y;
        sxx += dx * dx;
        sxy += dx * dy;
    }
    if sxx <= 0.0 || !sxx.is_finite() || !sxy.is_finite() {
        return None;
    }

    let slope_ms_per_beat = sxy / sxx;
    if !slope_ms_per_beat.is_finite() || slope_ms_per_beat <= 0.0 {
        return None;
    }
    let intercept_ms = mean_y - slope_ms_per_beat * mean_x;

    let mut sq_err_sum = 0.0;
    for (x, y) in points {
        let predicted = intercept_ms + slope_ms_per_beat * *x;
        let residual = *y - predicted;
        sq_err_sum += residual * residual;
    }
    let phase_residual_rms_ms = (sq_err_sum / count).sqrt();
    let last_point = points.last()?;
    let last_predicted = intercept_ms + slope_ms_per_beat * last_point.0;
    let current_phase_offset_ms = last_point.1 - last_predicted;
    let next_beat_index = last_point.0.round().max(0.0) as u64 + 1;
    let next_beat_ms = intercept_ms + slope_ms_per_beat * (next_beat_index as f64);
    let confidence_ratio =
        (1.0 - (phase_residual_rms_ms / slope_ms_per_beat).min(1.0)).clamp(0.0, 1.0);

    Some(BeatPhasePrediction {
        slope_ms_per_beat,
        intercept_ms,
        next_beat_index,
        next_beat_ms,
        phase_residual_rms_ms,
        current_phase_offset_ms,
        confidence_ratio,
    })
}

pub fn suggest_tempo_fold(
    bpm: f64,
    preferred_min_bpm: f64,
    preferred_max_bpm: f64,
    min_bpm: f64,
    max_bpm: f64,
) -> TempoFoldHint {
    if bpm < preferred_min_bpm && bpm * 2.0 <= max_bpm {
        let suggested = bpm * 2.0;
        TempoFoldHint {
            direction: TempoFoldDirection::SuggestDoubleTime,
            suggested_bpm: suggested,
            factor_label: "2x",
            message_zh: format!(
                "当前速度{:.1}拍/分偏慢，建议倍速折叠参考{:.1}拍/分",
                bpm, suggested
            ),
        }
    } else if bpm > preferred_max_bpm && bpm * 0.5 >= min_bpm {
        let suggested = bpm * 0.5;
        TempoFoldHint {
            direction: TempoFoldDirection::SuggestHalfTime,
            suggested_bpm: suggested,
            factor_label: "0.5x",
            message_zh: format!(
                "当前速度{:.1}拍/分偏快，建议半速折叠参考{:.1}拍/分",
                bpm, suggested
            ),
        }
    } else {
        TempoFoldHint {
            direction: TempoFoldDirection::KeepOriginal,
            suggested_bpm: bpm,
            factor_label: "1x",
            message_zh: format!("当前速度{:.1}拍/分处于常规区间，无需折叠", bpm),
        }
    }
}

#[cfg(test)]
mod tests;
