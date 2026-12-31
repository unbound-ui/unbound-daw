use std::collections::VecDeque;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MS_PER_MINUTE: f64 = 60_000.0;

#[derive(Debug, Clone, PartialEq)]
pub enum TapTempoError {
    InvalidConfig {
        detail: String,
    },
    NonFiniteTimestamp,
    NonMonotonicTimestamp {
        previous_ms: f64,
        current_ms: f64,
    },
    InsufficientTaps {
        required: usize,
        actual: usize,
    },
    AllIntervalsRejected,
    BpmOutOfRange {
        bpm: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidGridDivision,
    NonFiniteValue {
        field: &'static str,
    },
    InvalidBeatPeriod,
    NegativeTolerance,
}

impl fmt::Display for TapTempoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { detail } => write!(f, "打拍测速配置无效：{detail}"),
            Self::NonFiniteTimestamp => write!(f, "打拍时间戳必须为有限数值"),
            Self::NonMonotonicTimestamp {
                previous_ms,
                current_ms,
            } => write!(
                f,
                "打拍时间戳必须严格递增（上一拍 {previous_ms:.3} ms，当前 {current_ms:.3} ms）"
            ),
            Self::InsufficientTaps { required, actual } => {
                write!(
                    f,
                    "有效拍点数量不足：至少需要 {required} 次，当前仅 {actual} 次"
                )
            }
            Self::AllIntervalsRejected => write!(f, "全部拍点间隔均被离群剔除或超出速度范围"),
            Self::BpmOutOfRange {
                bpm,
                min_bpm,
                max_bpm,
            } => write!(
                f,
                "估算速度 {bpm:.2} BPM 超出允许范围 [{min_bpm:.2}, {max_bpm:.2}]"
            ),
            Self::InvalidGridDivision => write!(f, "吸附网格细分值必须大于零"),
            Self::NonFiniteValue { field } => write!(f, "字段「{field}」必须为有限数值"),
            Self::InvalidBeatPeriod => write!(f, "拍周期必须为有限正数"),
            Self::NegativeTolerance => write!(f, "吸附容差必须为有限非负数"),
        }
    }
}

impl Error for TapTempoError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TapTempoConfig {
    pub max_history: usize,
    pub timeout_ms: f64,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub min_taps_for_estimate: usize,
    pub mad_sigma_threshold: f64,
    pub mad_consistency_factor: f64,
    pub min_mad_floor_ms: f64,
    pub preferred_min_bpm: f64,
    pub preferred_max_bpm: f64,
}

impl Default for TapTempoConfig {
    fn default() -> Self {
        Self {
            max_history: 16,
            timeout_ms: 2_500.0,
            min_bpm: 40.0,
            max_bpm: 240.0,
            min_taps_for_estimate: 3,
            mad_sigma_threshold: 2.5,
            mad_consistency_factor: 1.4826,
            min_mad_floor_ms: 5.0,
            preferred_min_bpm: 70.0,
            preferred_max_bpm: 160.0,
        }
    }
}

impl TapTempoConfig {
    pub fn validate(&self) -> Result<(), TapTempoError> {
        if self.max_history < 3 {
            return Err(TapTempoError::InvalidConfig {
                detail: String::from("历史队列容量不得小于 3"),
            });
        }
        if !self.timeout_ms.is_finite() || self.timeout_ms <= 0.0 {
            return Err(TapTempoError::InvalidConfig {
                detail: String::from("超时复位阈值必须为有限正数"),
            });
        }
        if !self.min_bpm.is_finite() || self.min_bpm <= 0.0 {
            return Err(TapTempoError::InvalidConfig {
                detail: String::from("最小速度下限必须为有限正数"),
            });
        }
        if !self.max_bpm.is_finite() || self.max_bpm <= self.min_bpm {
            return Err(TapTempoError::InvalidConfig {
                detail: String::from("最大速度上限必须大于最小速度下限且为有限数值"),
            });
        }
        if self.min_taps_for_estimate < 2 || self.min_taps_for_estimate > self.max_history {
            return Err(TapTempoError::InvalidConfig {
                detail: String::from("最小估算拍点数必须在 2 与历史队列容量之间"),
            });
        }
        if !self.mad_sigma_threshold.is_finite() || self.mad_sigma_threshold <= 0.0 {
            return Err(TapTempoError::InvalidConfig {
                detail: String::from("MAD 离群判定倍数必须为有限正数"),
            });
        }
        if !self.mad_consistency_factor.is_finite() || self.mad_consistency_factor <= 0.0 {
            return Err(TapTempoError::InvalidConfig {
                detail: String::from("MAD 一致性系数必须为有限正数"),
            });
        }
        if !self.min_mad_floor_ms.is_finite() || self.min_mad_floor_ms < 0.0 {
            return Err(TapTempoError::InvalidConfig {
                detail: String::from("MAD 下限容差必须为有限非负数"),
            });
        }
        if !self.preferred_min_bpm.is_finite()
            || !self.preferred_max_bpm.is_finite()
            || self.preferred_min_bpm < self.min_bpm
            || self.preferred_max_bpm > self.max_bpm
            || self.preferred_min_bpm >= self.preferred_max_bpm
        {
            return Err(TapTempoError::InvalidConfig {
                detail: String::from("推荐速度区间必须位于允许速度范围内且下限小于上限"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TempoMultiplierSuggestion {
    KeepCurrent,
    HalfTime,
    DoubleTime,
}

impl TempoMultiplierSuggestion {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::KeepCurrent => "保持当前速度",
            Self::HalfTime => "建议半速修正（×0.5）",
            Self::DoubleTime => "建议倍速修正（×2）",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiplierAdvice {
    pub suggestion: TempoMultiplierSuggestion,
    pub suggested_bpm: f64,
    pub ratio: f64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RejectedInterval {
    pub index: usize,
    pub interval_ms: f64,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapEstimate {
    pub bpm: f64,
    pub beat_period_ms: f64,
    pub phase_offset_ms: f64,
    pub confidence: f64,
    pub r_squared: f64,
    pub cv_interval: f64,
    pub kept_intervals: usize,
    pub rejected_intervals: Vec<RejectedInterval>,
    pub median_interval_ms: f64,
    pub mad_ms: f64,
    pub multiplier_advice: MultiplierAdvice,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TapRecordStatus {
    Recorded {
        tap_count: usize,
        reset_due_to_timeout: bool,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeatSnapResult {
    pub original_ms: f64,
    pub snapped_ms: f64,
    pub delta_ms: f64,
    pub grid_step_index: i64,
    pub grid_step_ms: f64,
    pub within_tolerance: bool,
}

#[derive(Debug, Clone)]
pub struct TapTempoTracker {
    config: TapTempoConfig,
    timestamps: VecDeque<f64>,
}

impl TapTempoTracker {
    pub fn new(config: TapTempoConfig) -> Result<Self, TapTempoError> {
        config.validate()?;
        Ok(Self {
            config,
            timestamps: VecDeque::new(),
        })
    }

    pub fn config(&self) -> &TapTempoConfig {
        &self.config
    }

    pub fn len(&self) -> usize {
        self.timestamps.len()
    }

    pub fn is_empty(&self) -> bool {
        self.timestamps.is_empty()
    }

    pub fn timestamps(&self) -> &VecDeque<f64> {
        &self.timestamps
    }

    pub fn reset(&mut self) {
        self.timestamps.clear();
    }

    pub fn record_tap(&mut self, timestamp_ms: f64) -> Result<TapRecordStatus, TapTempoError> {
        if !timestamp_ms.is_finite() {
            return Err(TapTempoError::NonFiniteTimestamp);
        }
        let mut reset_due_to_timeout = false;
        if let Some(&previous_ms) = self.timestamps.back() {
            if timestamp_ms <= previous_ms {
                return Err(TapTempoError::NonMonotonicTimestamp {
                    previous_ms,
                    current_ms: timestamp_ms,
                });
            }
            if timestamp_ms - previous_ms > self.config.timeout_ms {
                self.timestamps.clear();
                reset_due_to_timeout = true;
            }
        }
        self.timestamps.push_back(timestamp_ms);
        while self.timestamps.len() > self.config.max_history {
            self.timestamps.pop_front();
        }
        Ok(TapRecordStatus::Recorded {
            tap_count: self.timestamps.len(),
            reset_due_to_timeout,
        })
    }

    pub fn estimate(&self) -> Result<TapEstimate, TapTempoError> {
        let actual = self.timestamps.len();
        if actual < self.config.min_taps_for_estimate {
            return Err(TapTempoError::InsufficientTaps {
                required: self.config.min_taps_for_estimate,
                actual,
            });
        }

        let ordered: Vec<f64> = self.timestamps.iter().copied().collect();
        let min_interval_ms = MS_PER_MINUTE / self.config.max_bpm;
        let max_interval_ms = MS_PER_MINUTE / self.config.min_bpm;

        let mut rejected_intervals = Vec::new();
        let mut range_candidates: Vec<(usize, f64)> = Vec::new();
        for (idx, pair) in ordered.windows(2).enumerate() {
            let dt = pair[1] - pair[0];
            if dt < min_interval_ms || dt > max_interval_ms {
                rejected_intervals.push(RejectedInterval {
                    index: idx,
                    interval_ms: dt,
                    reason: format!(
                        "间隔 {dt:.2} ms 超出速度对应范围 [{min_interval_ms:.2}, {max_interval_ms:.2}] ms"
                    ),
                });
            } else {
                range_candidates.push((idx, dt));
            }
        }

        if range_candidates.is_empty() {
            return Err(TapTempoError::AllIntervalsRejected);
        }

        let candidate_values: Vec<f64> = range_candidates.iter().map(|&(_, dt)| dt).collect();
        let median_interval_ms = compute_median(&candidate_values);
        let deviations: Vec<f64> = candidate_values
            .iter()
            .map(|&dt| (dt - median_interval_ms).abs())
            .collect();
        let mad_ms = compute_median(&deviations);
        let scaled_mad =
            (mad_ms * self.config.mad_consistency_factor).max(self.config.min_mad_floor_ms);
        let threshold_ms = self.config.mad_sigma_threshold * scaled_mad;

        let mut inlier_indices: Vec<(usize, f64)> = Vec::new();
        for (idx, dt) in range_candidates {
            let abs_dev = (dt - median_interval_ms).abs();
            if abs_dev > threshold_ms {
                rejected_intervals.push(RejectedInterval {
                    index: idx,
                    interval_ms: dt,
                    reason: format!(
                        "偏离中位数 {abs_dev:.2} ms 超过 MAD 阈值 {threshold_ms:.2} ms"
                    ),
                });
            } else {
                inlier_indices.push((idx, dt));
            }
        }
        rejected_intervals.sort_by_key(|item| item.index);

        if inlier_indices.is_empty() {
            return Err(TapTempoError::AllIntervalsRejected);
        }

        let kept_values: Vec<f64> = inlier_indices.iter().map(|&(_, dt)| dt).collect();
        let mean_dt = kept_values.iter().sum::<f64>() / (kept_values.len() as f64);
        let variance_dt = kept_values
            .iter()
            .map(|&dt| {
                let d = dt - mean_dt;
                d * d
            })
            .sum::<f64>()
            / (kept_values.len() as f64);
        let cv_interval = if mean_dt > 0.0 {
            variance_dt.sqrt() / mean_dt
        } else {
            1.0
        };

        let mut regression_points: Vec<(f64, f64)> = Vec::with_capacity(inlier_indices.len() + 1);
        let mut cumulative_beats = 0.0;
        let mut cumulative_time = 0.0;
        regression_points.push((0.0, 0.0));
        for &(_, dt) in &inlier_indices {
            cumulative_beats += 1.0;
            cumulative_time += dt;
            regression_points.push((cumulative_beats, cumulative_time));
        }

        let (phase_offset_ms, beat_period_ms, r_squared) = linear_regression(&regression_points);
        if !beat_period_ms.is_finite() || beat_period_ms <= 0.0 {
            return Err(TapTempoError::AllIntervalsRejected);
        }

        let bpm = MS_PER_MINUTE / beat_period_ms;
        if !bpm.is_finite() || bpm < self.config.min_bpm || bpm > self.config.max_bpm {
            return Err(TapTempoError::BpmOutOfRange {
                bpm,
                min_bpm: self.config.min_bpm,
                max_bpm: self.config.max_bpm,
            });
        }

        let total_intervals = ordered.len().saturating_sub(1);
        let inlier_ratio = if total_intervals > 0 {
            (inlier_indices.len() as f64) / (total_intervals as f64)
        } else {
            0.0
        };
        let count_factor = ((inlier_indices.len() as f64) / 6.0).clamp(0.0, 1.0);
        let stability_factor = (1.0 - cv_interval * 4.0).clamp(0.0, 1.0);
        let confidence = (0.35 * r_squared
            + 0.30 * stability_factor
            + 0.20 * inlier_ratio
            + 0.15 * count_factor)
            .clamp(0.0, 1.0);

        let multiplier_advice = build_multiplier_advice(bpm, &self.config);

        Ok(TapEstimate {
            bpm,
            beat_period_ms,
            phase_offset_ms,
            confidence,
            r_squared,
            cv_interval,
            kept_intervals: inlier_indices.len(),
            rejected_intervals,
            median_interval_ms,
            mad_ms,
            multiplier_advice,
        })
    }

    pub fn snap_timestamp(
        &self,
        timestamp_ms: f64,
        grid_division: u32,
        tolerance_ms: f64,
    ) -> Result<BeatSnapResult, TapTempoError> {
        let estimate = self.estimate()?;
        let anchor_ms = self.timestamps.front().copied().unwrap_or(0.0) + estimate.phase_offset_ms;
        snap_to_beat_grid(
            timestamp_ms,
            anchor_ms,
            estimate.beat_period_ms,
            grid_division,
            tolerance_ms,
        )
    }
}

pub fn snap_to_beat_grid(
    timestamp_ms: f64,
    anchor_ms: f64,
    beat_period_ms: f64,
    grid_division: u32,
    tolerance_ms: f64,
) -> Result<BeatSnapResult, TapTempoError> {
    if !timestamp_ms.is_finite() {
        return Err(TapTempoError::NonFiniteValue {
            field: "timestamp_ms",
        });
    }
    if !anchor_ms.is_finite() {
        return Err(TapTempoError::NonFiniteValue { field: "anchor_ms" });
    }
    if !beat_period_ms.is_finite() || beat_period_ms <= 0.0 {
        return Err(TapTempoError::InvalidBeatPeriod);
    }
    if grid_division == 0 {
        return Err(TapTempoError::InvalidGridDivision);
    }
    if !tolerance_ms.is_finite() || tolerance_ms < 0.0 {
        return Err(TapTempoError::NegativeTolerance);
    }

    let grid_step_ms = beat_period_ms / (grid_division as f64);
    let raw_index = (timestamp_ms - anchor_ms) / grid_step_ms;
    let rounded = raw_index.round();
    let grid_step_index = rounded as i64;
    let snapped_ms = anchor_ms + rounded * grid_step_ms;
    let delta_ms = snapped_ms - timestamp_ms;
    let within_tolerance = delta_ms.abs() <= tolerance_ms;

    Ok(BeatSnapResult {
        original_ms: timestamp_ms,
        snapped_ms,
        delta_ms,
        grid_step_index,
        grid_step_ms,
        within_tolerance,
    })
}

fn compute_median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.total_cmp(b));
    let mid = sorted.len() / 2;
    if sorted.len().is_multiple_of(2) {
        (sorted[mid - 1] + sorted[mid]) * 0.5
    } else {
        sorted[mid]
    }
}

fn linear_regression(points: &[(f64, f64)]) -> (f64, f64, f64) {
    let n = points.len() as f64;
    if points.len() < 2 {
        return (0.0, 0.0, 0.0);
    }
    let mean_x = points.iter().map(|&(x, _)| x).sum::<f64>() / n;
    let mean_y = points.iter().map(|&(_, y)| y).sum::<f64>() / n;
    let mut sxx = 0.0;
    let mut sxy = 0.0;
    let mut syy = 0.0;
    for &(x, y) in points {
        let dx = x - mean_x;
        let dy = y - mean_y;
        sxx += dx * dx;
        sxy += dx * dy;
        syy += dy * dy;
    }
    if sxx <= 0.0 {
        return (mean_y, 0.0, 0.0);
    }
    let slope = sxy / sxx;
    let intercept = mean_y - slope * mean_x;
    if syy <= 0.0 {
        return (intercept, slope, 1.0);
    }
    let mut sse = 0.0;
    for &(x, y) in points {
        let residual = y - (intercept + slope * x);
        sse += residual * residual;
    }
    let r_squared = (1.0 - sse / syy).clamp(0.0, 1.0);
    (intercept, slope, r_squared)
}

fn build_multiplier_advice(bpm: f64, config: &TapTempoConfig) -> MultiplierAdvice {
    if bpm > config.preferred_max_bpm {
        let half = bpm * 0.5;
        if half >= config.min_bpm {
            return MultiplierAdvice {
                suggestion: TempoMultiplierSuggestion::HalfTime,
                suggested_bpm: half,
                ratio: 0.5,
                reason: format!(
                    "当前速度 {bpm:.1} BPM 高于推荐上限 {:.1} BPM，可切换为半速 {half:.1} BPM",
                    config.preferred_max_bpm
                ),
            };
        }
    }
    if bpm < config.preferred_min_bpm {
        let doubled = bpm * 2.0;
        if doubled <= config.max_bpm {
            return MultiplierAdvice {
                suggestion: TempoMultiplierSuggestion::DoubleTime,
                suggested_bpm: doubled,
                ratio: 2.0,
                reason: format!(
                    "当前速度 {bpm:.1} BPM 低于推荐下限 {:.1} BPM，可切换为倍速 {doubled:.1} BPM",
                    config.preferred_min_bpm
                ),
            };
        }
    }
    MultiplierAdvice {
        suggestion: TempoMultiplierSuggestion::KeepCurrent,
        suggested_bpm: bpm,
        ratio: 1.0,
        reason: format!("当前速度 {bpm:.1} BPM 处于推荐区间，无需倍半速修正"),
    }
}
