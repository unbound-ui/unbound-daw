use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutlierMethod {
    MedianAbsoluteDeviation,
    InterquartileRange,
    RelativeMeanDeviation,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapTempoPolicy {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub window_size: usize,
    pub min_intervals_for_estimate: usize,
    pub timeout_ms: u64,
    pub outlier_method: OutlierMethod,
    pub outlier_threshold: f64,
    pub min_inlier_count: usize,
    pub rounding_decimals: u8,
    pub debounce_ms: u64,
    pub auto_reset_on_timeout: bool,
}

impl Default for TapTempoPolicy {
    fn default() -> Self {
        Self {
            min_bpm: 20.0,
            max_bpm: 300.0,
            window_size: 8,
            min_intervals_for_estimate: 2,
            timeout_ms: 2000,
            outlier_method: OutlierMethod::MedianAbsoluteDeviation,
            outlier_threshold: 2.5,
            min_inlier_count: 1,
            rounding_decimals: 2,
            debounce_ms: 60,
            auto_reset_on_timeout: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TapTempoError {
    InvalidPolicy(String),
    NonFiniteValue(String),
    TimestampRegression {
        previous_ms: u64,
        current_ms: u64,
    },
    DuplicateTapId {
        tap_id: u64,
    },
    IntervalTooShort {
        interval_ms: u64,
        min_allowed_ms: u64,
    },
    InsufficientTaps {
        recorded: usize,
        required: usize,
    },
    NoInliersRemaining {
        total_intervals: usize,
    },
    ArithmeticOverflow(String),
}

impl fmt::Display for TapTempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "策略参数无效：{msg}"),
            Self::NonFiniteValue(msg) => write!(f, "出现非有限数值：{msg}"),
            Self::TimestampRegression {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "敲击时间戳倒退：上次为 {previous_ms} 毫秒，本次为 {current_ms} 毫秒"
            ),
            Self::DuplicateTapId { tap_id } => {
                write!(f, "检测到重复敲击编号：{tap_id}")
            }
            Self::IntervalTooShort {
                interval_ms,
                min_allowed_ms,
            } => write!(
                f,
                "敲击间隔过短：{interval_ms} 毫秒，低于防抖下限 {min_allowed_ms} 毫秒"
            ),
            Self::InsufficientTaps { recorded, required } => write!(
                f,
                "有效敲击间隔数量不足：当前 {recorded} 个，至少需要 {required} 个"
            ),
            Self::NoInliersRemaining { total_intervals } => {
                write!(f, "离群值剔除后无剩余有效间隔：原始共 {total_intervals} 个")
            }
            Self::ArithmeticOverflow(msg) => write!(f, "数值计算溢出：{msg}"),
        }
    }
}

impl std::error::Error for TapTempoError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapEvent {
    pub tap_id: u64,
    pub timestamp_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TapStatus {
    Primed,
    ResetByTimeout {
        gap_ms: u64,
    },
    IgnoredDebounce {
        interval_ms: u64,
    },
    AcceptedInterval {
        interval_ms: u64,
        instantaneous_bpm: f64,
    },
    OutOfRangeInterval {
        interval_ms: u64,
        raw_bpm: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IntervalClassification {
    Inlier,
    OutlierLow,
    OutlierHigh,
}

impl IntervalClassification {
    pub fn as_label(self) -> &'static str {
        match self {
            Self::Inlier => "有效内点",
            Self::OutlierLow => "偏短离群值",
            Self::OutlierHigh => "偏长离群值",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IntervalSample {
    pub tap_id: u64,
    pub interval_ms: u64,
    pub instantaneous_bpm: f64,
    pub classification: IntervalClassification,
    pub deviation_score: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoEstimate {
    pub bpm: f64,
    pub rounded_bpm: f64,
    pub mean_interval_ms: f64,
    pub median_interval_ms: f64,
    pub raw_interval_count: usize,
    pub inlier_count: usize,
    pub outlier_count: usize,
    pub stability_ratio: f64,
    pub jitter_ms: f64,
    pub samples: Vec<IntervalSample>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoReport {
    pub total_taps: usize,
    pub accepted_intervals: usize,
    pub timeout_resets: usize,
    pub debounced_taps: usize,
    pub out_of_range_taps: usize,
    pub session_index: u64,
    pub estimate: Option<TapTempoEstimate>,
    pub classification_counts: BTreeMap<String, usize>,
    pub seen_tap_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, Copy)]
struct IntervalRecord {
    tap_id: u64,
    interval_ms: u64,
}

#[derive(Debug, Clone)]
pub struct TapTempoTracker {
    policy: TapTempoPolicy,
    last_tap_ms: Option<u64>,
    session_index: u64,
    window: Vec<IntervalRecord>,
    seen_tap_ids: BTreeSet<u64>,
    total_taps: usize,
    accepted_intervals: usize,
    timeout_resets: usize,
    debounced_taps: usize,
    out_of_range_taps: usize,
}

pub fn validate_policy(policy: &TapTempoPolicy) -> Result<(), TapTempoError> {
    if !policy.min_bpm.is_finite() || !policy.max_bpm.is_finite() {
        return Err(TapTempoError::NonFiniteValue(
            "速度上下限必须为有限实数".to_string(),
        ));
    }
    if policy.min_bpm < 10.0 || policy.max_bpm > 600.0 || policy.min_bpm >= policy.max_bpm {
        return Err(TapTempoError::InvalidPolicy(
            "速度范围须满足 10.0 <= 最低速度 < 最高速度 <= 600.0".to_string(),
        ));
    }
    if policy.window_size < 2 || policy.window_size > 64 {
        return Err(TapTempoError::InvalidPolicy(
            "滑动窗口容量须在 2 至 64 之间".to_string(),
        ));
    }
    if policy.min_intervals_for_estimate == 0
        || policy.min_intervals_for_estimate > policy.window_size
    {
        return Err(TapTempoError::InvalidPolicy(
            "最少估计间隔数须在 1 至窗口容量之间".to_string(),
        ));
    }
    if policy.timeout_ms < 200 || policy.timeout_ms > 30_000 {
        return Err(TapTempoError::InvalidPolicy(
            "超时重置阈值须在 200 至 30000 毫秒之间".to_string(),
        ));
    }
    if !policy.outlier_threshold.is_finite()
        || policy.outlier_threshold <= 0.0
        || policy.outlier_threshold > 10.0
    {
        return Err(TapTempoError::InvalidPolicy(
            "离群判定阈值须为有限正数且不超过 10.0".to_string(),
        ));
    }
    if policy.min_inlier_count == 0 || policy.min_inlier_count > policy.min_intervals_for_estimate {
        return Err(TapTempoError::InvalidPolicy(
            "最少有效内点数须在 1 至最少估计间隔数之间".to_string(),
        ));
    }
    if policy.rounding_decimals > 4 {
        return Err(TapTempoError::InvalidPolicy(
            "速度小数舍入位数不能超过 4 位".to_string(),
        ));
    }
    let min_interval_for_max_bpm = bpm_to_interval_ms(policy.max_bpm)?;
    if (policy.debounce_ms as f64) > min_interval_for_max_bpm {
        return Err(TapTempoError::InvalidPolicy(
            "防抖时长不能超过最高速度对应的理论最小间隔".to_string(),
        ));
    }
    Ok(())
}

pub fn interval_ms_to_bpm(interval_ms: u64) -> Result<f64, TapTempoError> {
    if interval_ms == 0 {
        return Err(TapTempoError::IntervalTooShort {
            interval_ms,
            min_allowed_ms: 1,
        });
    }
    let bpm = 60_000.0 / (interval_ms as f64);
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(TapTempoError::NonFiniteValue(
            "敲击间隔换算速度结果非有限".to_string(),
        ));
    }
    Ok(bpm)
}

pub fn bpm_to_interval_ms(bpm: f64) -> Result<f64, TapTempoError> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(TapTempoError::NonFiniteValue(
            "速度值必须为有限正数".to_string(),
        ));
    }
    let interval_ms = 60_000.0 / bpm;
    if !interval_ms.is_finite() || interval_ms <= 0.0 {
        return Err(TapTempoError::NonFiniteValue(
            "速度换算敲击间隔结果非有限".to_string(),
        ));
    }
    Ok(interval_ms)
}

fn round_to_decimals(value: f64, decimals: u8) -> f64 {
    let mut factor = 1.0_f64;
    let mut idx = 0_u8;
    while idx < decimals {
        factor *= 10.0;
        idx += 1;
    }
    (value * factor).round() / factor
}

fn median_sorted(sorted: &[f64]) -> f64 {
    let len = sorted.len();
    if len == 0 {
        return 0.0;
    }
    if len % 2 == 1 {
        sorted[len / 2]
    } else {
        (sorted[len / 2 - 1] + sorted[len / 2]) * 0.5
    }
}

fn percentile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = p * ((sorted.len() - 1) as f64);
    let low = pos.floor() as usize;
    let high = pos.ceil() as usize;
    let frac = pos - (low as f64);
    sorted[low] * (1.0 - frac) + sorted[high] * frac
}

fn classify_samples(
    records: &[IntervalRecord],
    policy: &TapTempoPolicy,
) -> Result<(Vec<IntervalSample>, f64), TapTempoError> {
    let mut values: Vec<f64> = records.iter().map(|r| r.interval_ms as f64).collect();
    values.sort_by(|a, b| a.total_cmp(b));
    let median = median_sorted(&values);

    let (center, scale_low, scale_high) = match policy.outlier_method {
        OutlierMethod::MedianAbsoluteDeviation => {
            let mut abs_devs: Vec<f64> = values.iter().map(|v| (v - median).abs()).collect();
            abs_devs.sort_by(|a, b| a.total_cmp(b));
            let mad = median_sorted(&abs_devs);
            if mad == 0.0 {
                let bound = (median * 0.15).max(1.0);
                (median, bound, bound)
            } else {
                let sigma = 1.4826 * mad;
                let bound = policy.outlier_threshold * sigma;
                (median, bound, bound)
            }
        }
        OutlierMethod::InterquartileRange => {
            let q1 = percentile_sorted(&values, 0.25);
            let q3 = percentile_sorted(&values, 0.75);
            let iqr = q3 - q1;
            if iqr == 0.0 {
                let bound = (median * 0.15).max(1.0);
                (median, bound, bound)
            } else {
                let spread = policy.outlier_threshold * iqr;
                let lower_limit = q1 - spread;
                let upper_limit = q3 + spread;
                (median, median - lower_limit, upper_limit - median)
            }
        }
        OutlierMethod::RelativeMeanDeviation => {
            let sum: f64 = values.iter().sum();
            let mean = sum / (values.len() as f64);
            let bound = (mean * (policy.outlier_threshold * 0.1)).max(1.0);
            (mean, bound, bound)
        }
    };

    let mut samples = Vec::with_capacity(records.len());
    for record in records {
        let v = record.interval_ms as f64;
        let bpm = interval_ms_to_bpm(record.interval_ms)?;
        let (classification, score) = match policy.outlier_method {
            OutlierMethod::InterquartileRange => {
                if v < center - scale_low {
                    let denom = if scale_low > 0.0 { scale_low } else { 1.0 };
                    (IntervalClassification::OutlierLow, (center - v) / denom)
                } else if v > center + scale_high {
                    let denom = if scale_high > 0.0 { scale_high } else { 1.0 };
                    (IntervalClassification::OutlierHigh, (v - center) / denom)
                } else {
                    let denom = if scale_high > 0.0 { scale_high } else { 1.0 };
                    (IntervalClassification::Inlier, (v - center).abs() / denom)
                }
            }
            OutlierMethod::MedianAbsoluteDeviation | OutlierMethod::RelativeMeanDeviation => {
                let denom = if scale_high > 0.0 { scale_high } else { 1.0 };
                let diff = v - center;
                let ratio = diff.abs() / denom;
                if diff < -scale_low {
                    (IntervalClassification::OutlierLow, ratio)
                } else if diff > scale_high {
                    (IntervalClassification::OutlierHigh, ratio)
                } else {
                    (IntervalClassification::Inlier, ratio)
                }
            }
        };
        samples.push(IntervalSample {
            tap_id: record.tap_id,
            interval_ms: record.interval_ms,
            instantaneous_bpm: bpm,
            classification,
            deviation_score: score,
        });
    }

    Ok((samples, median))
}

impl TapTempoTracker {
    pub fn new(policy: TapTempoPolicy) -> Result<Self, TapTempoError> {
        validate_policy(&policy)?;
        Ok(Self {
            policy,
            last_tap_ms: None,
            session_index: 1,
            window: Vec::with_capacity(policy.window_size),
            seen_tap_ids: BTreeSet::new(),
            total_taps: 0,
            accepted_intervals: 0,
            timeout_resets: 0,
            debounced_taps: 0,
            out_of_range_taps: 0,
        })
    }

    pub fn policy(&self) -> &TapTempoPolicy {
        &self.policy
    }

    pub fn window_len(&self) -> usize {
        self.window.len()
    }

    pub fn session_index(&self) -> u64 {
        self.session_index
    }

    pub fn reset(&mut self) {
        self.last_tap_ms = None;
        self.window.clear();
        self.session_index = self.session_index.saturating_add(1);
    }

    pub fn record_tap(&mut self, event: TapEvent) -> Result<TapStatus, TapTempoError> {
        if self.seen_tap_ids.contains(&event.tap_id) {
            return Err(TapTempoError::DuplicateTapId {
                tap_id: event.tap_id,
            });
        }

        let Some(previous_ms) = self.last_tap_ms else {
            self.seen_tap_ids.insert(event.tap_id);
            self.last_tap_ms = Some(event.timestamp_ms);
            self.total_taps = self.total_taps.checked_add(1).ok_or_else(|| {
                TapTempoError::ArithmeticOverflow("敲击总数超出计数上限".to_string())
            })?;
            return Ok(TapStatus::Primed);
        };

        if event.timestamp_ms < previous_ms {
            return Err(TapTempoError::TimestampRegression {
                previous_ms,
                current_ms: event.timestamp_ms,
            });
        }

        let gap_ms = event.timestamp_ms - previous_ms;
        self.seen_tap_ids.insert(event.tap_id);
        self.total_taps = self
            .total_taps
            .checked_add(1)
            .ok_or_else(|| TapTempoError::ArithmeticOverflow("敲击总数超出计数上限".to_string()))?;

        if self.policy.auto_reset_on_timeout && gap_ms > self.policy.timeout_ms {
            self.window.clear();
            self.last_tap_ms = Some(event.timestamp_ms);
            self.session_index = self.session_index.saturating_add(1);
            self.timeout_resets = self.timeout_resets.saturating_add(1);
            return Ok(TapStatus::ResetByTimeout { gap_ms });
        }

        if gap_ms < self.policy.debounce_ms {
            self.debounced_taps = self.debounced_taps.saturating_add(1);
            return Ok(TapStatus::IgnoredDebounce {
                interval_ms: gap_ms,
            });
        }

        self.last_tap_ms = Some(event.timestamp_ms);
        let raw_bpm = interval_ms_to_bpm(gap_ms)?;
        if raw_bpm < self.policy.min_bpm || raw_bpm > self.policy.max_bpm {
            self.out_of_range_taps = self.out_of_range_taps.saturating_add(1);
            return Ok(TapStatus::OutOfRangeInterval {
                interval_ms: gap_ms,
                raw_bpm,
            });
        }

        if self.window.len() >= self.policy.window_size {
            self.window.remove(0);
        }
        self.window.push(IntervalRecord {
            tap_id: event.tap_id,
            interval_ms: gap_ms,
        });
        self.accepted_intervals = self.accepted_intervals.saturating_add(1);

        Ok(TapStatus::AcceptedInterval {
            interval_ms: gap_ms,
            instantaneous_bpm: raw_bpm,
        })
    }

    pub fn evaluate_window(&self) -> Result<TapTempoEstimate, TapTempoError> {
        let recorded = self.window.len();
        if recorded < self.policy.min_intervals_for_estimate {
            return Err(TapTempoError::InsufficientTaps {
                recorded,
                required: self.policy.min_intervals_for_estimate,
            });
        }

        let (samples, median_interval_ms) = classify_samples(&self.window, &self.policy)?;
        let inliers: Vec<f64> = samples
            .iter()
            .filter(|s| s.classification == IntervalClassification::Inlier)
            .map(|s| s.interval_ms as f64)
            .collect();

        if inliers.is_empty() {
            return Err(TapTempoError::NoInliersRemaining {
                total_intervals: samples.len(),
            });
        }
        if inliers.len() < self.policy.min_inlier_count {
            return Err(TapTempoError::InsufficientTaps {
                recorded: inliers.len(),
                required: self.policy.min_inlier_count,
            });
        }

        let sum: f64 = inliers.iter().sum();
        let mean_interval_ms = sum / (inliers.len() as f64);
        if !mean_interval_ms.is_finite() || mean_interval_ms <= 0.0 {
            return Err(TapTempoError::NonFiniteValue(
                "有效内点均值非有限".to_string(),
            ));
        }

        let variance = inliers
            .iter()
            .map(|v| {
                let d = *v - mean_interval_ms;
                d * d
            })
            .sum::<f64>()
            / (inliers.len() as f64);
        let jitter_ms = variance.sqrt();

        let bpm = 60_000.0 / mean_interval_ms;
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(TapTempoError::NonFiniteValue(
                "估计速度结果非有限".to_string(),
            ));
        }
        let rounded_bpm = round_to_decimals(bpm, self.policy.rounding_decimals);
        let inlier_count = inliers.len();
        let outlier_count = samples.len() - inlier_count;
        let stability_ratio = (inlier_count as f64) / (samples.len() as f64);

        Ok(TapTempoEstimate {
            bpm,
            rounded_bpm,
            mean_interval_ms,
            median_interval_ms,
            raw_interval_count: samples.len(),
            inlier_count,
            outlier_count,
            stability_ratio,
            jitter_ms,
            samples,
        })
    }

    pub fn build_report(&self) -> TapTempoReport {
        let estimate = self.evaluate_window().ok();
        let mut classification_counts: BTreeMap<String, usize> = BTreeMap::new();
        if let Some(ref est) = estimate {
            for sample in &est.samples {
                let key = sample.classification.as_label().to_string();
                let entry = classification_counts.entry(key).or_insert(0);
                *entry += 1;
            }
        }
        TapTempoReport {
            total_taps: self.total_taps,
            accepted_intervals: self.accepted_intervals,
            timeout_resets: self.timeout_resets,
            debounced_taps: self.debounced_taps,
            out_of_range_taps: self.out_of_range_taps,
            session_index: self.session_index,
            estimate,
            classification_counts,
            seen_tap_ids: self.seen_tap_ids.clone(),
        }
    }
}

pub fn process_tap_sequence(
    policy: &TapTempoPolicy,
    events: &[TapEvent],
) -> Result<(Vec<TapStatus>, TapTempoReport), TapTempoError> {
    let mut tracker = TapTempoTracker::new(*policy)?;
    let mut statuses = Vec::with_capacity(events.len());
    for event in events {
        statuses.push(tracker.record_tap(*event)?);
    }
    Ok((statuses, tracker.build_report()))
}

#[cfg(test)]
mod tests;
