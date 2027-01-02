use std::collections::{BTreeMap, VecDeque};
use std::error::Error;
use std::fmt;

const MS_PER_MINUTE: f64 = 60_000.0;
const MAD_CONSISTENCY_SCALE: f64 = 1.4826;
const MIN_EFFECTIVE_MAD_MS: f64 = 1.0;
const MIN_MAD_FLOOR_RATIO: f64 = 0.06;

#[derive(Debug, Clone, PartialEq)]
pub enum TapTempoError {
    InvalidConfig { reason: String },
    NonMonotonicTimestamp { previous_ms: u64, received_ms: u64 },
    InvalidInterval { interval_ms: u64 },
}

impl fmt::Display for TapTempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { reason } => write!(f, "打拍测速配置无效：{}", reason),
            Self::NonMonotonicTimestamp {
                previous_ms,
                received_ms,
            } => write!(
                f,
                "打拍时间戳未递增：前值 {} 毫秒，当前 {} 毫秒",
                previous_ms, received_ms
            ),
            Self::InvalidInterval { interval_ms } => {
                write!(f, "打拍间隔无效：{} 毫秒", interval_ms)
            }
        }
    }
}

impl Error for TapTempoError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub window_size: usize,
    pub min_taps_for_estimate: usize,
    pub timeout_ms: u64,
    pub outlier_ratio_low: f64,
    pub outlier_ratio_high: f64,
    pub mad_multiplier: f64,
    pub smoothing_alpha: f64,
    pub convergence_epsilon_bpm: f64,
    pub convergence_streak_required: usize,
}

impl Default for TapTempoConfig {
    fn default() -> Self {
        Self {
            min_bpm: 40.0,
            max_bpm: 240.0,
            window_size: 8,
            min_taps_for_estimate: 2,
            timeout_ms: 2_500,
            outlier_ratio_low: 0.65,
            outlier_ratio_high: 1.55,
            mad_multiplier: 2.5,
            smoothing_alpha: 0.35,
            convergence_epsilon_bpm: 0.25,
            convergence_streak_required: 3,
        }
    }
}

impl TapTempoConfig {
    pub fn validate(&self) -> Result<(), TapTempoError> {
        if !self.min_bpm.is_finite() || self.min_bpm <= 0.0 {
            return Err(TapTempoError::InvalidConfig {
                reason: "最小速度必须为有限正数".to_string(),
            });
        }
        if !self.max_bpm.is_finite() || self.max_bpm <= self.min_bpm {
            return Err(TapTempoError::InvalidConfig {
                reason: "最大速度必须为有限数值且大于最小速度".to_string(),
            });
        }
        if self.window_size < 2 {
            return Err(TapTempoError::InvalidConfig {
                reason: "滑动窗口大小不能小于 2".to_string(),
            });
        }
        if self.min_taps_for_estimate < 2 || self.min_taps_for_estimate > self.window_size + 1 {
            return Err(TapTempoError::InvalidConfig {
                reason: "最小测速打拍次数必须在 2 到窗口大小加 1 之间".to_string(),
            });
        }
        if self.timeout_ms == 0 {
            return Err(TapTempoError::InvalidConfig {
                reason: "超时重置阈值必须大于 0 毫秒".to_string(),
            });
        }
        if !self.outlier_ratio_low.is_finite()
            || self.outlier_ratio_low <= 0.0
            || self.outlier_ratio_low >= 1.0
        {
            return Err(TapTempoError::InvalidConfig {
                reason: "异常值下限比例必须位于 0 与 1 之间".to_string(),
            });
        }
        if !self.outlier_ratio_high.is_finite() || self.outlier_ratio_high <= 1.0 {
            return Err(TapTempoError::InvalidConfig {
                reason: "异常值上限比例必须大于 1".to_string(),
            });
        }
        if !self.mad_multiplier.is_finite() || self.mad_multiplier <= 0.0 {
            return Err(TapTempoError::InvalidConfig {
                reason: "中位绝对偏差倍数必须为有限正数".to_string(),
            });
        }
        if !self.smoothing_alpha.is_finite()
            || self.smoothing_alpha <= 0.0
            || self.smoothing_alpha > 1.0
        {
            return Err(TapTempoError::InvalidConfig {
                reason: "平滑系数必须位于左开右闭区间 (0, 1]".to_string(),
            });
        }
        if !self.convergence_epsilon_bpm.is_finite() || self.convergence_epsilon_bpm <= 0.0 {
            return Err(TapTempoError::InvalidConfig {
                reason: "收敛误差阈值必须为有限正数".to_string(),
            });
        }
        if self.convergence_streak_required == 0 {
            return Err(TapTempoError::InvalidConfig {
                reason: "收敛连续稳定次数必须大于 0".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapRejectionReason {
    OutOfRangeBpm,
    RatioDeviation,
    MadDeviation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TapResetReason {
    Manual,
    Timeout,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapObservation {
    pub timestamp_ms: u64,
    pub interval_ms: u64,
    pub instant_bpm: f64,
    pub accepted: bool,
    pub rejection_reason: Option<TapRejectionReason>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoSnapshot {
    pub tap_count: usize,
    pub window_interval_count: usize,
    pub accepted_interval_count: usize,
    pub rejected_interval_count: usize,
    pub median_interval_ms: Option<f64>,
    pub raw_mean_bpm: Option<f64>,
    pub smoothed_bpm: Option<f64>,
    pub spread_bpm: Option<f64>,
    pub converged: bool,
    pub convergence_streak: usize,
    pub rejection_counts: BTreeMap<TapRejectionReason, usize>,
    pub last_reset_reason: Option<TapResetReason>,
    pub last_tap_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapEventOutcome {
    pub reset_triggered: Option<TapResetReason>,
    pub observation: Option<TapObservation>,
    pub snapshot: TapTempoSnapshot,
}

pub fn interval_ms_to_bpm(interval_ms: f64) -> Option<f64> {
    if !interval_ms.is_finite() || interval_ms <= 0.0 {
        return None;
    }
    let bpm = MS_PER_MINUTE / interval_ms;
    if bpm.is_finite() { Some(bpm) } else { None }
}

pub fn bpm_to_interval_ms(bpm: f64) -> Option<f64> {
    if !bpm.is_finite() || bpm <= 0.0 {
        return None;
    }
    let interval = MS_PER_MINUTE / bpm;
    if interval.is_finite() {
        Some(interval)
    } else {
        None
    }
}

pub fn compute_median(values: &[f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = Vec::with_capacity(values.len());
    for &value in values {
        if !value.is_finite() {
            return None;
        }
        sorted.push(value);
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
    let mut deviations = Vec::with_capacity(values.len());
    for &value in values {
        if !value.is_finite() {
            return None;
        }
        deviations.push((value - median).abs());
    }
    compute_median(&deviations)
}

#[derive(Debug, Clone)]
struct IntervalSample {
    interval_ms: u64,
    bpm: f64,
}

#[derive(Debug, Clone)]
pub struct TapTempoSession {
    config: TapTempoConfig,
    intervals: VecDeque<IntervalSample>,
    last_tap_ms: Option<u64>,
    tap_count: usize,
    accepted_interval_count: usize,
    rejected_interval_count: usize,
    smoothed_bpm: Option<f64>,
    convergence_streak: usize,
    rejection_counts: BTreeMap<TapRejectionReason, usize>,
    last_reset_reason: Option<TapResetReason>,
}

impl TapTempoSession {
    pub fn new(config: TapTempoConfig) -> Result<Self, TapTempoError> {
        config.validate()?;
        Ok(Self {
            config,
            intervals: VecDeque::new(),
            last_tap_ms: None,
            tap_count: 0,
            accepted_interval_count: 0,
            rejected_interval_count: 0,
            smoothed_bpm: None,
            convergence_streak: 0,
            rejection_counts: BTreeMap::new(),
            last_reset_reason: None,
        })
    }

    pub fn with_defaults() -> Result<Self, TapTempoError> {
        Self::new(TapTempoConfig::default())
    }

    pub fn config(&self) -> &TapTempoConfig {
        &self.config
    }

    pub fn reset(&mut self, reason: TapResetReason) {
        self.intervals.clear();
        self.last_tap_ms = None;
        self.tap_count = 0;
        self.accepted_interval_count = 0;
        self.rejected_interval_count = 0;
        self.smoothed_bpm = None;
        self.convergence_streak = 0;
        self.rejection_counts.clear();
        self.last_reset_reason = Some(reason);
    }

    pub fn check_timeout(&mut self, now_ms: u64) -> Result<bool, TapTempoError> {
        if let Some(previous_ms) = self.last_tap_ms {
            if now_ms < previous_ms {
                return Err(TapTempoError::NonMonotonicTimestamp {
                    previous_ms,
                    received_ms: now_ms,
                });
            }
            if now_ms.saturating_sub(previous_ms) >= self.config.timeout_ms {
                self.reset(TapResetReason::Timeout);
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub fn record_tap(&mut self, timestamp_ms: u64) -> Result<TapEventOutcome, TapTempoError> {
        let mut reset_triggered = None;
        if let Some(previous_ms) = self.last_tap_ms {
            if timestamp_ms <= previous_ms {
                return Err(TapTempoError::NonMonotonicTimestamp {
                    previous_ms,
                    received_ms: timestamp_ms,
                });
            }
            let elapsed_ms = timestamp_ms.saturating_sub(previous_ms);
            if elapsed_ms >= self.config.timeout_ms {
                self.reset(TapResetReason::Timeout);
                reset_triggered = Some(TapResetReason::Timeout);
                self.last_tap_ms = Some(timestamp_ms);
                self.tap_count = 1;
                return Ok(TapEventOutcome {
                    reset_triggered,
                    observation: None,
                    snapshot: self.snapshot(),
                });
            }

            let instant_bpm =
                interval_ms_to_bpm(elapsed_ms as f64).ok_or(TapTempoError::InvalidInterval {
                    interval_ms: elapsed_ms,
                })?;
            let rejection_reason = self.classify_outlier(elapsed_ms as f64, instant_bpm);
            let accepted = rejection_reason.is_none();

            self.last_tap_ms = Some(timestamp_ms);
            self.tap_count += 1;

            if let Some(reason) = rejection_reason {
                self.rejected_interval_count += 1;
                *self.rejection_counts.entry(reason).or_insert(0) += 1;
                self.convergence_streak = 0;
            } else {
                self.accepted_interval_count += 1;
                if self.intervals.len() == self.config.window_size {
                    self.intervals.pop_front();
                }
                self.intervals.push_back(IntervalSample {
                    interval_ms: elapsed_ms,
                    bpm: instant_bpm,
                });
                self.update_smoothing();
            }

            let observation = TapObservation {
                timestamp_ms,
                interval_ms: elapsed_ms,
                instant_bpm,
                accepted,
                rejection_reason,
            };
            return Ok(TapEventOutcome {
                reset_triggered,
                observation: Some(observation),
                snapshot: self.snapshot(),
            });
        }

        self.last_tap_ms = Some(timestamp_ms);
        self.tap_count = 1;
        Ok(TapEventOutcome {
            reset_triggered,
            observation: None,
            snapshot: self.snapshot(),
        })
    }

    pub fn evaluate_batch(
        &mut self,
        timestamps_ms: &[u64],
    ) -> Result<Vec<TapEventOutcome>, TapTempoError> {
        let mut outcomes = Vec::with_capacity(timestamps_ms.len());
        for &timestamp_ms in timestamps_ms {
            outcomes.push(self.record_tap(timestamp_ms)?);
        }
        Ok(outcomes)
    }

    pub fn snapshot(&self) -> TapTempoSnapshot {
        let interval_values: Vec<f64> = self
            .intervals
            .iter()
            .map(|sample| sample.interval_ms as f64)
            .collect();
        let median_interval_ms = compute_median(&interval_values);
        let raw_mean_bpm = self.compute_raw_mean_bpm();
        let spread_bpm = self.compute_spread_bpm();
        let converged = self.smoothed_bpm.is_some()
            && self.convergence_streak >= self.config.convergence_streak_required;

        TapTempoSnapshot {
            tap_count: self.tap_count,
            window_interval_count: self.intervals.len(),
            accepted_interval_count: self.accepted_interval_count,
            rejected_interval_count: self.rejected_interval_count,
            median_interval_ms,
            raw_mean_bpm,
            smoothed_bpm: self.smoothed_bpm,
            spread_bpm,
            converged,
            convergence_streak: self.convergence_streak,
            rejection_counts: self.rejection_counts.clone(),
            last_reset_reason: self.last_reset_reason,
            last_tap_ms: self.last_tap_ms,
        }
    }

    fn classify_outlier(&self, interval_ms: f64, instant_bpm: f64) -> Option<TapRejectionReason> {
        if instant_bpm < self.config.min_bpm || instant_bpm > self.config.max_bpm {
            return Some(TapRejectionReason::OutOfRangeBpm);
        }
        if self.intervals.len() < 2 {
            return None;
        }
        let history: Vec<f64> = self
            .intervals
            .iter()
            .map(|sample| sample.interval_ms as f64)
            .collect();
        let median = match compute_median(&history) {
            Some(value) if value > 0.0 => value,
            _ => return None,
        };
        let ratio = interval_ms / median;
        if ratio < self.config.outlier_ratio_low || ratio > self.config.outlier_ratio_high {
            return Some(TapRejectionReason::RatioDeviation);
        }
        if history.len() >= 3 {
            if let Some(mad) = compute_mad(&history, median) {
                let effective_mad = (mad * MAD_CONSISTENCY_SCALE)
                    .max(median * MIN_MAD_FLOOR_RATIO)
                    .max(MIN_EFFECTIVE_MAD_MS);
                let deviation = (interval_ms - median).abs();
                if deviation > self.config.mad_multiplier * effective_mad {
                    return Some(TapRejectionReason::MadDeviation);
                }
            }
        }
        None
    }

    fn compute_raw_mean_bpm(&self) -> Option<f64> {
        if self.tap_count < self.config.min_taps_for_estimate || self.intervals.is_empty() {
            return None;
        }
        let sum_ms: f64 = self
            .intervals
            .iter()
            .map(|sample| sample.interval_ms as f64)
            .sum();
        let mean_ms = sum_ms / self.intervals.len() as f64;
        interval_ms_to_bpm(mean_ms)
    }

    fn compute_spread_bpm(&self) -> Option<f64> {
        if self.intervals.len() < 2 {
            return None;
        }
        let mut min_bpm = f64::INFINITY;
        let mut max_bpm = f64::NEG_INFINITY;
        for sample in &self.intervals {
            if sample.bpm < min_bpm {
                min_bpm = sample.bpm;
            }
            if sample.bpm > max_bpm {
                max_bpm = sample.bpm;
            }
        }
        if min_bpm.is_finite() && max_bpm.is_finite() {
            Some(max_bpm - min_bpm)
        } else {
            None
        }
    }

    fn update_smoothing(&mut self) {
        let Some(target_bpm) = self.compute_raw_mean_bpm() else {
            return;
        };
        let previous = self.smoothed_bpm;
        let next = match previous {
            Some(prev) => prev + self.config.smoothing_alpha * (target_bpm - prev),
            None => target_bpm,
        };
        let delta = match previous {
            Some(prev) => (next - prev).abs(),
            None => f64::INFINITY,
        };
        self.smoothed_bpm = Some(next);
        if delta <= self.config.convergence_epsilon_bpm {
            self.convergence_streak += 1;
        } else {
            self.convergence_streak = 0;
        }
    }
}

#[cfg(test)]
mod tests;
