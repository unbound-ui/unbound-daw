use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum TapTempoError {
    InvalidWindowCapacity { capacity: usize },
    InvalidTimeoutMs { timeout_ms: u64 },
    InvalidBpmBounds { min_bpm: f64, max_bpm: f64 },
    InvalidMinValidIntervals { required: usize, capacity: usize },
    InvalidWeightProfile { reason: String },
    InvalidOutlierThreshold { threshold: f64 },
    InvalidTapTimestamp { timestamp_ms: u64, previous_ms: u64 },
    InvalidIntervalMs { interval_ms: u64 },
    InvalidChannelName,
    InsufficientSamples { required: usize, actual: usize },
    OutlierFilterExhausted,
    ArithmeticOverflow,
    ChannelNotFound { channel: String },
    DuplicateChannel { channel: String },
}

impl fmt::Display for TapTempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidWindowCapacity { capacity } => {
                write!(f, "滑动窗口容量必须位于 2 到 128 之间，当前为 {capacity}")
            }
            Self::InvalidTimeoutMs { timeout_ms } => {
                write!(f, "超时重置阈值必须大于 0 毫秒，当前为 {timeout_ms}")
            }
            Self::InvalidBpmBounds { min_bpm, max_bpm } => {
                write!(
                    f,
                    "速度上下界必须为有限正数且下界小于上界，当前为 {min_bpm} 到 {max_bpm}"
                )
            }
            Self::InvalidMinValidIntervals { required, capacity } => {
                write!(
                    f,
                    "最小有效间隔数量必须位于 1 到窗口容量 {capacity} 之间，当前为 {required}"
                )
            }
            Self::InvalidWeightProfile { reason } => {
                write!(f, "加权系数配置无效：{reason}")
            }
            Self::InvalidOutlierThreshold { threshold } => {
                write!(f, "离群间隔判定阈值必须为有限正数，当前为 {threshold}")
            }
            Self::InvalidTapTimestamp {
                timestamp_ms,
                previous_ms,
            } => {
                write!(
                    f,
                    "打拍时间戳必须严格递增且不得倒退，当前 {timestamp_ms} 毫秒，上一拍 {previous_ms} 毫秒"
                )
            }
            Self::InvalidIntervalMs { interval_ms } => {
                write!(f, "打拍间隔必须大于 0 毫秒，当前为 {interval_ms}")
            }
            Self::InvalidChannelName => write!(f, "通道名称不能为空白字符"),
            Self::InsufficientSamples { required, actual } => {
                write!(
                    f,
                    "有效打拍间隔数量不足，至少需要 {required} 个，当前为 {actual} 个"
                )
            }
            Self::OutlierFilterExhausted => {
                write!(f, "离群间隔剔除后无剩余有效样本")
            }
            Self::ArithmeticOverflow => {
                write!(f, "时间间隔或加权统计计算发生数值溢出")
            }
            Self::ChannelNotFound { channel } => {
                write!(f, "未找到指定的实时打拍测速通道：{channel}")
            }
            Self::DuplicateChannel { channel } => {
                write!(f, "实时打拍测速通道已存在：{channel}")
            }
        }
    }
}

impl Error for TapTempoError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WeightProfile {
    Uniform,
    LinearRecency,
    ExponentialRecency { decay_permille: u16 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OutlierPolicy {
    Disabled,
    MedianDeviationRatio { max_deviation_ratio: f64 },
    InterquartileFence { fence_multiplier: f64 },
    MedianAbsoluteDeviation { max_sigma: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TapResetReason {
    ManualReset,
    TimeoutExpired { elapsed_ms: u64, timeout_ms: u64 },
    BoundsViolationReset,
    ConfigChanged,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TapIngestOutcome {
    FirstTap,
    IntervalRecorded {
        interval_ms: u64,
        is_outlier: bool,
        bpm_estimate: Option<f64>,
    },
    ResetAndRestarted {
        reason: TapResetReason,
    },
    RejectedOutOfBoundsInterval {
        interval_ms: u64,
        min_interval_ms: f64,
        max_interval_ms: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoConfig {
    pub window_capacity: usize,
    pub timeout_ms: u64,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub min_valid_intervals: usize,
    pub weight_profile: WeightProfile,
    pub outlier_policy: OutlierPolicy,
    pub auto_reset_on_timeout: bool,
}

impl Default for TapTempoConfig {
    fn default() -> Self {
        Self::default_spec()
    }
}

impl TapTempoConfig {
    pub fn default_spec() -> Self {
        Self {
            window_capacity: 8,
            timeout_ms: 2500,
            min_bpm: 20.0,
            max_bpm: 300.0,
            min_valid_intervals: 1,
            weight_profile: WeightProfile::LinearRecency,
            outlier_policy: OutlierPolicy::MedianDeviationRatio {
                max_deviation_ratio: 0.25,
            },
            auto_reset_on_timeout: true,
        }
    }

    pub fn validate(&self) -> Result<(), TapTempoError> {
        if !(2..=128).contains(&self.window_capacity) {
            return Err(TapTempoError::InvalidWindowCapacity {
                capacity: self.window_capacity,
            });
        }
        if self.timeout_ms == 0 {
            return Err(TapTempoError::InvalidTimeoutMs {
                timeout_ms: self.timeout_ms,
            });
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.max_bpm <= self.min_bpm
        {
            return Err(TapTempoError::InvalidBpmBounds {
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if self.min_valid_intervals == 0 || self.min_valid_intervals > self.window_capacity {
            return Err(TapTempoError::InvalidMinValidIntervals {
                required: self.min_valid_intervals,
                capacity: self.window_capacity,
            });
        }
        match self.weight_profile {
            WeightProfile::Uniform | WeightProfile::LinearRecency => {}
            WeightProfile::ExponentialRecency { decay_permille } => {
                if decay_permille == 0 || decay_permille > 1000 {
                    return Err(TapTempoError::InvalidWeightProfile {
                        reason: String::from("指数衰减千分比必须位于 1 到 1000 之间"),
                    });
                }
            }
        }
        match self.outlier_policy {
            OutlierPolicy::Disabled => {}
            OutlierPolicy::MedianDeviationRatio {
                max_deviation_ratio,
            } => {
                if !max_deviation_ratio.is_finite() || max_deviation_ratio <= 0.0 {
                    return Err(TapTempoError::InvalidOutlierThreshold {
                        threshold: max_deviation_ratio,
                    });
                }
            }
            OutlierPolicy::InterquartileFence { fence_multiplier } => {
                if !fence_multiplier.is_finite() || fence_multiplier <= 0.0 {
                    return Err(TapTempoError::InvalidOutlierThreshold {
                        threshold: fence_multiplier,
                    });
                }
            }
            OutlierPolicy::MedianAbsoluteDeviation { max_sigma } => {
                if !max_sigma.is_finite() || max_sigma <= 0.0 {
                    return Err(TapTempoError::InvalidOutlierThreshold {
                        threshold: max_sigma,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn interval_bounds_ms(&self) -> (f64, f64) {
        (60_000.0 / self.max_bpm, 60_000.0 / self.min_bpm)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapIntervalSample {
    pub sample_id: u64,
    pub start_ms: u64,
    pub end_ms: u64,
    pub interval_ms: u64,
    pub raw_bpm: f64,
    pub accepted: bool,
    pub weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WindowStatistics {
    pub total_samples_in_window: usize,
    pub accepted_count: usize,
    pub rejected_outlier_count: usize,
    pub median_interval_ms: Option<f64>,
    pub weighted_mean_interval_ms: Option<f64>,
    pub unweighted_mean_interval_ms: Option<f64>,
    pub estimated_bpm: Option<f64>,
    pub interval_spread_ms: Option<f64>,
    pub stability_score: f64,
    pub lower_fence_ms: Option<f64>,
    pub upper_fence_ms: Option<f64>,
}

impl WindowStatistics {
    fn empty() -> Self {
        Self {
            total_samples_in_window: 0,
            accepted_count: 0,
            rejected_outlier_count: 0,
            median_interval_ms: None,
            weighted_mean_interval_ms: None,
            unweighted_mean_interval_ms: None,
            estimated_bpm: None,
            interval_spread_ms: None,
            stability_score: 0.0,
            lower_fence_ms: None,
            upper_fence_ms: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TapResetEvent {
    pub event_index: u64,
    pub at_ms: u64,
    pub reason: TapResetReason,
    pub cleared_samples: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoSnapshot {
    pub config: TapTempoConfig,
    pub last_tap_ms: Option<u64>,
    pub tap_count_since_reset: u64,
    pub total_reset_count: u64,
    pub samples: Vec<TapIntervalSample>,
    pub stats: WindowStatistics,
    pub recent_resets: Vec<TapResetEvent>,
}

#[derive(Debug, Clone)]
pub struct TapTempoWindow {
    config: TapTempoConfig,
    samples: VecDeque<TapIntervalSample>,
    last_tap_ms: Option<u64>,
    next_sample_id: u64,
    tap_count_since_reset: u64,
    total_reset_count: u64,
    reset_history: Vec<TapResetEvent>,
    max_reset_history: usize,
    last_stats: WindowStatistics,
}

impl TapTempoWindow {
    pub fn new(config: TapTempoConfig) -> Result<Self, TapTempoError> {
        config.validate()?;
        Ok(Self {
            config,
            samples: VecDeque::new(),
            last_tap_ms: None,
            next_sample_id: 1,
            tap_count_since_reset: 0,
            total_reset_count: 0,
            reset_history: Vec::new(),
            max_reset_history: 32,
            last_stats: WindowStatistics::empty(),
        })
    }

    pub fn config(&self) -> &TapTempoConfig {
        &self.config
    }

    pub fn update_config(
        &mut self,
        config: TapTempoConfig,
        at_ms: u64,
        reset_window: bool,
    ) -> Result<(), TapTempoError> {
        config.validate()?;
        self.config = config;
        if reset_window {
            self.reset(at_ms, TapResetReason::ConfigChanged);
        } else {
            while self.samples.len() > self.config.window_capacity {
                self.samples.pop_front();
            }
            self.last_stats = self.evaluate_window();
        }
        Ok(())
    }

    pub fn reset(&mut self, at_ms: u64, reason: TapResetReason) {
        let cleared_samples = self.samples.len();
        self.samples.clear();
        self.last_tap_ms = None;
        self.tap_count_since_reset = 0;
        self.total_reset_count = self.total_reset_count.saturating_add(1);
        let event = TapResetEvent {
            event_index: self.total_reset_count,
            at_ms,
            reason,
            cleared_samples,
        };
        if self.reset_history.len() >= self.max_reset_history {
            self.reset_history.remove(0);
        }
        self.reset_history.push(event);
        self.last_stats = WindowStatistics::empty();
    }

    pub fn check_timeout(&mut self, now_ms: u64) -> Option<TapResetReason> {
        if !self.config.auto_reset_on_timeout {
            return None;
        }
        let last = self.last_tap_ms?;
        if now_ms < last {
            return None;
        }
        let elapsed_ms = now_ms - last;
        if elapsed_ms > self.config.timeout_ms {
            let reason = TapResetReason::TimeoutExpired {
                elapsed_ms,
                timeout_ms: self.config.timeout_ms,
            };
            self.reset(now_ms, reason);
            Some(reason)
        } else {
            None
        }
    }

    pub fn register_tap(&mut self, timestamp_ms: u64) -> Result<TapIngestOutcome, TapTempoError> {
        let Some(previous_ms) = self.last_tap_ms else {
            self.last_tap_ms = Some(timestamp_ms);
            self.tap_count_since_reset = 1;
            self.last_stats = WindowStatistics::empty();
            return Ok(TapIngestOutcome::FirstTap);
        };

        if timestamp_ms <= previous_ms {
            return Err(TapTempoError::InvalidTapTimestamp {
                timestamp_ms,
                previous_ms,
            });
        }

        let interval_ms = timestamp_ms
            .checked_sub(previous_ms)
            .ok_or(TapTempoError::ArithmeticOverflow)?;
        if interval_ms == 0 {
            return Err(TapTempoError::InvalidIntervalMs { interval_ms });
        }

        if self.config.auto_reset_on_timeout && interval_ms > self.config.timeout_ms {
            let reason = TapResetReason::TimeoutExpired {
                elapsed_ms: interval_ms,
                timeout_ms: self.config.timeout_ms,
            };
            self.reset(timestamp_ms, reason);
            self.last_tap_ms = Some(timestamp_ms);
            self.tap_count_since_reset = 1;
            return Ok(TapIngestOutcome::ResetAndRestarted { reason });
        }

        let (min_interval_ms, max_interval_ms) = self.config.interval_bounds_ms();
        let interval_f = interval_ms as f64;
        if interval_f < min_interval_ms || interval_f > max_interval_ms {
            self.last_tap_ms = Some(timestamp_ms);
            self.tap_count_since_reset = self.tap_count_since_reset.saturating_add(1);
            return Ok(TapIngestOutcome::RejectedOutOfBoundsInterval {
                interval_ms,
                min_interval_ms,
                max_interval_ms,
            });
        }

        let raw_bpm = bpm_from_interval_ms(interval_f).ok_or(TapTempoError::ArithmeticOverflow)?;
        let sample_id = self.next_sample_id;
        self.next_sample_id = self
            .next_sample_id
            .checked_add(1)
            .ok_or(TapTempoError::ArithmeticOverflow)?;

        let sample = TapIntervalSample {
            sample_id,
            start_ms: previous_ms,
            end_ms: timestamp_ms,
            interval_ms,
            raw_bpm,
            accepted: true,
            weight: 1.0,
        };

        if self.samples.len() == self.config.window_capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
        self.last_tap_ms = Some(timestamp_ms);
        self.tap_count_since_reset = self.tap_count_since_reset.saturating_add(1);

        let stats = self.evaluate_window();
        let is_outlier = self
            .samples
            .back()
            .map(|entry| !entry.accepted)
            .unwrap_or(false);
        self.last_stats = stats.clone();

        Ok(TapIngestOutcome::IntervalRecorded {
            interval_ms,
            is_outlier,
            bpm_estimate: stats.estimated_bpm,
        })
    }

    pub fn evaluate_window(&mut self) -> WindowStatistics {
        let total = self.samples.len();
        if total == 0 {
            self.last_stats = WindowStatistics::empty();
            return self.last_stats.clone();
        }

        let mut sorted: Vec<f64> = self.samples.iter().map(|s| s.interval_ms as f64).collect();
        sorted.sort_by(|a, b| a.total_cmp(b));

        let median_interval_ms = compute_median(&sorted);
        let fences = compute_outlier_fences(&sorted, &self.config.outlier_policy);

        let mut accepted_indices = Vec::with_capacity(total);
        for (idx, sample) in self.samples.iter_mut().enumerate() {
            let value = sample.interval_ms as f64;
            let keep = match fences {
                Some((lower, upper)) => value >= lower && value <= upper,
                None => true,
            };
            sample.accepted = keep;
            if keep {
                accepted_indices.push(idx);
            } else {
                sample.weight = 0.0;
            }
        }

        if accepted_indices.is_empty() {
            for (idx, sample) in self.samples.iter_mut().enumerate() {
                sample.accepted = true;
                accepted_indices.push(idx);
            }
        }

        let accepted_len = accepted_indices.len();
        let mut weighted_sum = 0.0;
        let mut weight_total = 0.0;
        let mut unweighted_sum = 0.0;
        let mut accepted_values = Vec::with_capacity(accepted_len);

        for (pos, &sample_idx) in accepted_indices.iter().enumerate() {
            if let Some(sample) = self.samples.get_mut(sample_idx) {
                let w = compute_weight(&self.config.weight_profile, pos, accepted_len);
                sample.weight = w;
                let value = sample.interval_ms as f64;
                weighted_sum += value * w;
                weight_total += w;
                unweighted_sum += value;
                accepted_values.push(value);
            }
        }

        let rejected_outlier_count = total.saturating_sub(accepted_len);
        let unweighted_mean_interval_ms = if accepted_len > 0 {
            Some(unweighted_sum / (accepted_len as f64))
        } else {
            None
        };
        let weighted_mean_interval_ms = if weight_total > 0.0 {
            Some(weighted_sum / weight_total)
        } else {
            None
        };

        let estimated_bpm = if accepted_len >= self.config.min_valid_intervals {
            weighted_mean_interval_ms.and_then(|mean| {
                bpm_from_interval_ms(mean).filter(|bpm| {
                    bpm.is_finite() && *bpm >= self.config.min_bpm && *bpm <= self.config.max_bpm
                })
            })
        } else {
            None
        };

        let (interval_spread_ms, stability_score) =
            match (unweighted_mean_interval_ms, accepted_values.len()) {
                (Some(mean), len) if len >= 2 && mean > 0.0 => {
                    let variance = accepted_values
                        .iter()
                        .map(|v| {
                            let d = *v - mean;
                            d * d
                        })
                        .sum::<f64>()
                        / (len as f64);
                    let std_dev = variance.sqrt();
                    let cv = std_dev / mean;
                    let score = (1.0 / (1.0 + cv * 4.0)).clamp(0.0, 1.0);
                    (Some(std_dev), score)
                }
                (Some(_), 1) => (Some(0.0), 1.0),
                _ => (None, 0.0),
            };

        let stats = WindowStatistics {
            total_samples_in_window: total,
            accepted_count: accepted_len,
            rejected_outlier_count,
            median_interval_ms,
            weighted_mean_interval_ms,
            unweighted_mean_interval_ms,
            estimated_bpm,
            interval_spread_ms,
            stability_score,
            lower_fence_ms: fences.map(|f| f.0),
            upper_fence_ms: fences.map(|f| f.1),
        };
        self.last_stats = stats.clone();
        stats
    }

    pub fn current_bpm(&self) -> Option<f64> {
        self.last_stats.estimated_bpm
    }

    pub fn require_current_bpm(&self) -> Result<f64, TapTempoError> {
        let accepted = self.last_stats.accepted_count;
        if accepted < self.config.min_valid_intervals {
            return Err(TapTempoError::InsufficientSamples {
                required: self.config.min_valid_intervals,
                actual: accepted,
            });
        }
        self.last_stats
            .estimated_bpm
            .ok_or(TapTempoError::OutlierFilterExhausted)
    }

    pub fn accepted_sample_ids(&self) -> BTreeSet<u64> {
        self.samples
            .iter()
            .filter(|s| s.accepted)
            .map(|s| s.sample_id)
            .collect()
    }

    pub fn outlier_sample_ids(&self) -> BTreeSet<u64> {
        self.samples
            .iter()
            .filter(|s| !s.accepted)
            .map(|s| s.sample_id)
            .collect()
    }

    pub fn snapshot(&self) -> TapTempoSnapshot {
        TapTempoSnapshot {
            config: self.config.clone(),
            last_tap_ms: self.last_tap_ms,
            tap_count_since_reset: self.tap_count_since_reset,
            total_reset_count: self.total_reset_count,
            samples: self.samples.iter().cloned().collect(),
            stats: self.last_stats.clone(),
            recent_resets: self.reset_history.clone(),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct TapTempoRegistry {
    channels: BTreeMap<String, TapTempoWindow>,
}

impl TapTempoRegistry {
    pub fn new() -> Self {
        Self {
            channels: BTreeMap::new(),
        }
    }

    pub fn register_channel(
        &mut self,
        name: &str,
        config: TapTempoConfig,
    ) -> Result<(), TapTempoError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(TapTempoError::InvalidChannelName);
        }
        if self.channels.contains_key(trimmed) {
            return Err(TapTempoError::DuplicateChannel {
                channel: String::from(trimmed),
            });
        }
        let window = TapTempoWindow::new(config)?;
        self.channels.insert(String::from(trimmed), window);
        Ok(())
    }

    pub fn remove_channel(&mut self, name: &str) -> Result<TapTempoWindow, TapTempoError> {
        self.channels
            .remove(name)
            .ok_or_else(|| TapTempoError::ChannelNotFound {
                channel: String::from(name),
            })
    }

    pub fn register_tap(
        &mut self,
        name: &str,
        timestamp_ms: u64,
    ) -> Result<TapIngestOutcome, TapTempoError> {
        let window = self
            .channels
            .get_mut(name)
            .ok_or_else(|| TapTempoError::ChannelNotFound {
                channel: String::from(name),
            })?;
        window.register_tap(timestamp_ms)
    }

    pub fn poll_timeouts(&mut self, now_ms: u64) -> BTreeMap<String, TapResetReason> {
        let mut triggered = BTreeMap::new();
        for (name, window) in &mut self.channels {
            if let Some(reason) = window.check_timeout(now_ms) {
                triggered.insert(name.clone(), reason);
            }
        }
        triggered
    }

    pub fn channel_snapshot(&self, name: &str) -> Result<TapTempoSnapshot, TapTempoError> {
        let window = self
            .channels
            .get(name)
            .ok_or_else(|| TapTempoError::ChannelNotFound {
                channel: String::from(name),
            })?;
        Ok(window.snapshot())
    }

    pub fn channel_bpm_table(&self) -> BTreeMap<String, Option<f64>> {
        self.channels
            .iter()
            .map(|(name, window)| (name.clone(), window.current_bpm()))
            .collect()
    }

    pub fn channel_count(&self) -> usize {
        self.channels.len()
    }
}

fn bpm_from_interval_ms(interval_ms: f64) -> Option<f64> {
    if !interval_ms.is_finite() || interval_ms <= 0.0 {
        return None;
    }
    let bpm = 60_000.0 / interval_ms;
    if bpm.is_finite() { Some(bpm) } else { None }
}

fn compute_median(sorted: &[f64]) -> Option<f64> {
    let len = sorted.len();
    if len == 0 {
        return None;
    }
    let mid = len / 2;
    if len.is_multiple_of(2) {
        Some((sorted[mid - 1] + sorted[mid]) * 0.5)
    } else {
        Some(sorted[mid])
    }
}

fn compute_percentile(sorted: &[f64], p: f64) -> Option<f64> {
    let len = sorted.len();
    if len == 0 || !p.is_finite() {
        return None;
    }
    if len == 1 {
        return Some(sorted[0]);
    }
    let clamped = p.clamp(0.0, 1.0);
    let pos = clamped * ((len - 1) as f64);
    let low = pos.floor() as usize;
    let high = pos.ceil() as usize;
    if low == high {
        Some(sorted[low])
    } else {
        let frac = pos - (low as f64);
        Some(sorted[low] * (1.0 - frac) + sorted[high] * frac)
    }
}

fn compute_outlier_fences(sorted: &[f64], policy: &OutlierPolicy) -> Option<(f64, f64)> {
    if sorted.len() < 3 {
        return None;
    }
    match policy {
        OutlierPolicy::Disabled => None,
        OutlierPolicy::MedianDeviationRatio {
            max_deviation_ratio,
        } => {
            let median = compute_median(sorted)?;
            let delta = median * (*max_deviation_ratio);
            Some(((median - delta).max(0.0), median + delta))
        }
        OutlierPolicy::InterquartileFence { fence_multiplier } => {
            if sorted.len() < 4 {
                return None;
            }
            let q1 = compute_percentile(sorted, 0.25)?;
            let q3 = compute_percentile(sorted, 0.75)?;
            let iqr = (q3 - q1).max(0.0);
            if iqr <= f64::EPSILON {
                return None;
            }
            let margin = iqr * (*fence_multiplier);
            Some(((q1 - margin).max(0.0), q3 + margin))
        }
        OutlierPolicy::MedianAbsoluteDeviation { max_sigma } => {
            let median = compute_median(sorted)?;
            let mut abs_devs: Vec<f64> = sorted.iter().map(|v| (v - median).abs()).collect();
            abs_devs.sort_by(|a, b| a.total_cmp(b));
            let mad = compute_median(&abs_devs)?;
            if mad <= f64::EPSILON {
                return None;
            }
            let robust_sigma = mad * 1.4826;
            let margin = robust_sigma * (*max_sigma);
            Some(((median - margin).max(0.0), median + margin))
        }
    }
}

fn compute_weight(profile: &WeightProfile, index_from_oldest: usize, total_len: usize) -> f64 {
    if total_len == 0 {
        return 0.0;
    }
    match profile {
        WeightProfile::Uniform => 1.0,
        WeightProfile::LinearRecency => (index_from_oldest + 1) as f64,
        WeightProfile::ExponentialRecency { decay_permille } => {
            let decay = (*decay_permille as f64) / 1000.0;
            let dist = total_len
                .saturating_sub(1)
                .saturating_sub(index_from_oldest);
            decay.powi(dist as i32)
        }
    }
}

#[cfg(test)]
mod tests;
