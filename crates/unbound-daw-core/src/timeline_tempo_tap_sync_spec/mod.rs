use std::error::Error;
use std::fmt;

const DEFAULT_MIN_BPM: f64 = 40.0;
const DEFAULT_MAX_BPM: f64 = 240.0;
const DEFAULT_MIN_TAPS: usize = 3;
const DEFAULT_MAX_TAPS: usize = 16;
const DEFAULT_MAD_SCALE: f64 = 2.5;
const DEFAULT_MIN_RATIO: f64 = 0.55;
const DEFAULT_MAX_RATIO: f64 = 1.8;
const DEFAULT_MIN_KEEP_INTERVALS: usize = 2;
const DEFAULT_TIMEOUT_MS: f64 = 2500.0;
const DEFAULT_PHASE_GAIN: f64 = 0.35;
const DEFAULT_MAX_STEP_BEATS: f64 = 0.125;
const DEFAULT_TOLERANCE_BEATS: f64 = 0.005;
const DEFAULT_SUBDIVISION: u32 = 1;
const MAD_TO_SIGMA: f64 = 1.4826;
const MS_PER_MINUTE: f64 = 60_000.0;
const VARIANCE_EPS: f64 = 1e-12;

#[derive(Debug, Clone, PartialEq)]
pub enum TapSyncError {
    InvalidBpmBounds {
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidWindowSize {
        min_taps: usize,
        max_taps: usize,
    },
    InvalidOutlierConfig {
        mad_scale: f64,
        min_ratio: f64,
        max_ratio: f64,
        min_keep_intervals: usize,
    },
    InvalidTimeout {
        timeout_ms: f64,
    },
    InvalidPhaseConfig {
        gain: f64,
        max_step_beats: f64,
        tolerance_beats: f64,
    },
    InvalidSubdivision {
        subdivision: u32,
    },
    InvalidTimestamp {
        index: usize,
        value_ms: f64,
    },
    NonMonotonicTimestamp {
        index: usize,
        prev_ms: f64,
        curr_ms: f64,
    },
    InsufficientTaps {
        count: usize,
        required: usize,
    },
    InsufficientValidIntervals {
        valid: usize,
        required: usize,
    },
    InvalidBpmEstimate {
        bpm: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    InvalidPhaseOffset {
        offset_beats: f64,
    },
    InvalidGridPosition {
        position_ms: f64,
        anchor_ms: f64,
    },
    ZeroVarianceRegression,
}

impl TapSyncError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidBpmBounds { min_bpm, max_bpm } => {
                format!(
                    "速度上下限配置无效：最小 BPM 为 {min_bpm}，最大 BPM 为 {max_bpm}，要求均为有限正数且最小值小于最大值"
                )
            }
            Self::InvalidWindowSize { min_taps, max_taps } => {
                format!(
                    "滑动窗口配置无效：最小拍数为 {min_taps}，最大拍数为 {max_taps}，要求最小拍数不小于 2 且不大于最大拍数"
                )
            }
            Self::InvalidOutlierConfig {
                mad_scale,
                min_ratio,
                max_ratio,
                min_keep_intervals,
            } => {
                format!(
                    "异常值剔除配置无效：系数为 {mad_scale}，比例区间为 [{min_ratio}, {max_ratio}]，最少保留间隔数为 {min_keep_intervals}"
                )
            }
            Self::InvalidTimeout { timeout_ms } => {
                format!("超时重置配置无效：超时时间为 {timeout_ms} 毫秒，要求为有限正数")
            }
            Self::InvalidPhaseConfig {
                gain,
                max_step_beats,
                tolerance_beats,
            } => {
                format!(
                    "相位收敛配置无效：增益为 {gain}，单步上限为 {max_step_beats} 拍，收敛容差为 {tolerance_beats} 拍"
                )
            }
            Self::InvalidSubdivision { subdivision } => {
                format!("网格细分配置无效：细分数为 {subdivision}，要求大于等于 1")
            }
            Self::InvalidTimestamp { index, value_ms } => {
                format!("第 {index} 个打拍时间戳无效：{value_ms} 毫秒，要求为非负有限数")
            }
            Self::NonMonotonicTimestamp {
                index,
                prev_ms,
                curr_ms,
            } => {
                format!(
                    "第 {index} 个打拍时间戳未严格递增：前一拍为 {prev_ms} 毫秒，当前拍为 {curr_ms} 毫秒"
                )
            }
            Self::InsufficientTaps { count, required } => {
                format!("有效打拍数量不足：当前为 {count} 次，至少需要 {required} 次")
            }
            Self::InsufficientValidIntervals { valid, required } => {
                format!("剔除异常值后有效拍间隔不足：当前为 {valid} 个，至少需要 {required} 个")
            }
            Self::InvalidBpmEstimate {
                bpm,
                min_bpm,
                max_bpm,
            } => {
                format!("估计速度超出允许范围：{bpm} BPM，允许范围为 [{min_bpm}, {max_bpm}]")
            }
            Self::InvalidPhaseOffset { offset_beats } => {
                format!("相位偏移无效：{offset_beats} 拍，要求为有限数")
            }
            Self::InvalidGridPosition {
                position_ms,
                anchor_ms,
            } => {
                format!("网格对齐位置无效：当前位置为 {position_ms} 毫秒，锚点为 {anchor_ms} 毫秒")
            }
            Self::ZeroVarianceRegression => {
                "最小二乘回归失败：自变量方差过小，无法估计稳定速度".to_string()
            }
        }
    }
}

impl fmt::Display for TapSyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for TapSyncError {}

#[derive(Debug, Clone, PartialEq)]
pub struct OutlierPolicy {
    pub mad_scale: f64,
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub min_keep_intervals: usize,
}

impl Default for OutlierPolicy {
    fn default() -> Self {
        Self {
            mad_scale: DEFAULT_MAD_SCALE,
            min_ratio: DEFAULT_MIN_RATIO,
            max_ratio: DEFAULT_MAX_RATIO,
            min_keep_intervals: DEFAULT_MIN_KEEP_INTERVALS,
        }
    }
}

impl OutlierPolicy {
    pub fn validate(&self) -> Result<(), TapSyncError> {
        let scale_ok = self.mad_scale.is_finite() && self.mad_scale > 0.0;
        let ratio_ok = self.min_ratio.is_finite()
            && self.max_ratio.is_finite()
            && self.min_ratio > 0.0
            && self.min_ratio < 1.0
            && self.max_ratio > 1.0;
        let keep_ok = self.min_keep_intervals >= 1;
        if !(scale_ok && ratio_ok && keep_ok) {
            return Err(TapSyncError::InvalidOutlierConfig {
                mad_scale: self.mad_scale,
                min_ratio: self.min_ratio,
                max_ratio: self.max_ratio,
                min_keep_intervals: self.min_keep_intervals,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TimeoutResetPolicy {
    pub timeout_ms: f64,
    pub preserve_last_bpm: bool,
    pub reset_phase_offset: bool,
}

impl Default for TimeoutResetPolicy {
    fn default() -> Self {
        Self {
            timeout_ms: DEFAULT_TIMEOUT_MS,
            preserve_last_bpm: true,
            reset_phase_offset: true,
        }
    }
}

impl TimeoutResetPolicy {
    pub fn validate(&self) -> Result<(), TapSyncError> {
        if !self.timeout_ms.is_finite() || self.timeout_ms <= 0.0 {
            return Err(TapSyncError::InvalidTimeout {
                timeout_ms: self.timeout_ms,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseAlignPolicy {
    pub gain: f64,
    pub max_step_beats: f64,
    pub tolerance_beats: f64,
    pub grid_subdivision: u32,
}

impl Default for PhaseAlignPolicy {
    fn default() -> Self {
        Self {
            gain: DEFAULT_PHASE_GAIN,
            max_step_beats: DEFAULT_MAX_STEP_BEATS,
            tolerance_beats: DEFAULT_TOLERANCE_BEATS,
            grid_subdivision: DEFAULT_SUBDIVISION,
        }
    }
}

impl PhaseAlignPolicy {
    pub fn validate(&self) -> Result<(), TapSyncError> {
        let gain_ok = self.gain.is_finite() && self.gain > 0.0 && self.gain <= 1.0;
        let step_ok = self.max_step_beats.is_finite()
            && self.max_step_beats > 0.0
            && self.max_step_beats <= 0.5;
        let tol_ok = self.tolerance_beats.is_finite()
            && self.tolerance_beats >= 0.0
            && self.tolerance_beats < 0.5;
        if !(gain_ok && step_ok && tol_ok) {
            return Err(TapSyncError::InvalidPhaseConfig {
                gain: self.gain,
                max_step_beats: self.max_step_beats,
                tolerance_beats: self.tolerance_beats,
            });
        }
        if self.grid_subdivision == 0 {
            return Err(TapSyncError::InvalidSubdivision {
                subdivision: self.grid_subdivision,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapSyncConfig {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub min_taps: usize,
    pub max_taps: usize,
    pub outlier: OutlierPolicy,
    pub timeout: TimeoutResetPolicy,
    pub phase: PhaseAlignPolicy,
}

impl Default for TapSyncConfig {
    fn default() -> Self {
        Self {
            min_bpm: DEFAULT_MIN_BPM,
            max_bpm: DEFAULT_MAX_BPM,
            min_taps: DEFAULT_MIN_TAPS,
            max_taps: DEFAULT_MAX_TAPS,
            outlier: OutlierPolicy::default(),
            timeout: TimeoutResetPolicy::default(),
            phase: PhaseAlignPolicy::default(),
        }
    }
}

impl TapSyncConfig {
    pub fn validate(&self) -> Result<(), TapSyncError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.max_bpm <= 0.0
            || self.min_bpm >= self.max_bpm
        {
            return Err(TapSyncError::InvalidBpmBounds {
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if self.min_taps < 2 || self.min_taps > self.max_taps {
            return Err(TapSyncError::InvalidWindowSize {
                min_taps: self.min_taps,
                max_taps: self.max_taps,
            });
        }
        self.outlier.validate()?;
        self.timeout.validate()?;
        self.phase.validate()?;
        Ok(())
    }

    pub fn validate_bpm(&self, bpm: f64) -> Result<f64, TapSyncError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.min_bpm >= self.max_bpm
        {
            return Err(TapSyncError::InvalidBpmBounds {
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if !bpm.is_finite() || bpm < self.min_bpm || bpm > self.max_bpm {
            return Err(TapSyncError::InvalidBpmEstimate {
                bpm,
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        Ok(bpm)
    }

    pub fn clamp_bpm(&self, bpm: f64) -> Result<f64, TapSyncError> {
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.min_bpm >= self.max_bpm
        {
            return Err(TapSyncError::InvalidBpmBounds {
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(TapSyncError::InvalidBpmEstimate {
                bpm,
                min_bpm: self.min_bpm,
                max_bpm: self.max_bpm,
            });
        }
        Ok(bpm.clamp(self.min_bpm, self.max_bpm))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IntervalSample {
    pub index: usize,
    pub interval_ms: f64,
    pub deviation_ratio: f64,
    pub rejected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapEstimate {
    pub bpm: f64,
    pub period_ms: f64,
    pub intercept_ms: f64,
    pub r_squared: f64,
    pub residual_rms_ms: f64,
    pub median_interval_ms: f64,
    pub mad_ms: f64,
    pub valid_interval_count: usize,
    pub rejected_interval_count: usize,
    pub intervals: Vec<IntervalSample>,
    pub window_taps_ms: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseAlignmentStep {
    pub raw_offset_beats: f64,
    pub applied_step_beats: f64,
    pub remaining_offset_beats: f64,
    pub converged: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapSyncOutcome {
    pub timed_out_reset: bool,
    pub estimate: Option<TapEstimate>,
    pub phase_step: Option<PhaseAlignmentStep>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TapSyncState {
    pub taps_ms: Vec<f64>,
    pub last_bpm: Option<f64>,
    pub grid_anchor_ms: f64,
    pub phase_offset_beats: f64,
    pub reset_count: usize,
    pub converged: bool,
}

impl TapSyncState {
    pub fn new(grid_anchor_ms: f64) -> Self {
        Self {
            taps_ms: Vec::new(),
            last_bpm: None,
            grid_anchor_ms,
            phase_offset_beats: 0.0,
            reset_count: 0,
            converged: false,
        }
    }

    pub fn reset(&mut self, preserve_last_bpm: bool, reset_phase_offset: bool) {
        self.taps_ms.clear();
        if !preserve_last_bpm {
            self.last_bpm = None;
        }
        if reset_phase_offset {
            self.phase_offset_beats = 0.0;
            self.converged = false;
        }
        self.reset_count += 1;
    }

    pub fn record_tap(
        &mut self,
        config: &TapSyncConfig,
        timestamp_ms: f64,
    ) -> Result<TapSyncOutcome, TapSyncError> {
        config.validate()?;
        if !timestamp_ms.is_finite() || timestamp_ms < 0.0 {
            return Err(TapSyncError::InvalidTimestamp {
                index: self.taps_ms.len(),
                value_ms: timestamp_ms,
            });
        }

        let mut timed_out_reset = false;
        if let Some(&prev_ms) = self.taps_ms.last() {
            if timestamp_ms <= prev_ms {
                return Err(TapSyncError::NonMonotonicTimestamp {
                    index: self.taps_ms.len(),
                    prev_ms,
                    curr_ms: timestamp_ms,
                });
            }
            if timestamp_ms - prev_ms > config.timeout.timeout_ms {
                self.reset(
                    config.timeout.preserve_last_bpm,
                    config.timeout.reset_phase_offset,
                );
                timed_out_reset = true;
            }
        }

        self.taps_ms.push(timestamp_ms);
        if self.taps_ms.len() > config.max_taps {
            let overflow = self.taps_ms.len() - config.max_taps;
            self.taps_ms.drain(0..overflow);
        }

        if self.taps_ms.len() < config.min_taps {
            return Ok(TapSyncOutcome {
                timed_out_reset,
                estimate: None,
                phase_step: None,
            });
        }

        let estimate = estimate_tap_tempo(config, &self.taps_ms)?;
        self.last_bpm = Some(estimate.bpm);
        let raw_offset = compute_phase_offset_beats(
            timestamp_ms,
            self.grid_anchor_ms,
            estimate.bpm,
            config.phase.grid_subdivision,
        )?;
        let phase_step = self.step_phase_align(config, raw_offset)?;
        Ok(TapSyncOutcome {
            timed_out_reset,
            estimate: Some(estimate),
            phase_step: Some(phase_step),
        })
    }

    pub fn step_phase_align(
        &mut self,
        config: &TapSyncConfig,
        raw_offset_beats: f64,
    ) -> Result<PhaseAlignmentStep, TapSyncError> {
        config.phase.validate()?;
        if !raw_offset_beats.is_finite() {
            return Err(TapSyncError::InvalidPhaseOffset {
                offset_beats: raw_offset_beats,
            });
        }
        let wrapped = wrap_half_beat(raw_offset_beats);
        if wrapped.abs() <= config.phase.tolerance_beats {
            self.phase_offset_beats = 0.0;
            self.converged = true;
            return Ok(PhaseAlignmentStep {
                raw_offset_beats: wrapped,
                applied_step_beats: wrapped,
                remaining_offset_beats: 0.0,
                converged: true,
            });
        }
        let scaled = wrapped * config.phase.gain;
        let step = scaled.clamp(-config.phase.max_step_beats, config.phase.max_step_beats);
        let remaining = wrapped - step;
        let converged = remaining.abs() <= config.phase.tolerance_beats;
        self.phase_offset_beats = if converged { 0.0 } else { remaining };
        self.converged = converged;
        Ok(PhaseAlignmentStep {
            raw_offset_beats: wrapped,
            applied_step_beats: step,
            remaining_offset_beats: self.phase_offset_beats,
            converged,
        })
    }

    pub fn estimate_from_taps(&self, config: &TapSyncConfig) -> Result<TapEstimate, TapSyncError> {
        estimate_tap_tempo(config, &self.taps_ms)
    }
}

fn median_sorted(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    let len = values.len();
    if len == 0 {
        return 0.0;
    }
    let mid = len / 2;
    if len.is_multiple_of(2) {
        (values[mid - 1] + values[mid]) * 0.5
    } else {
        values[mid]
    }
}

fn wrap_half_beat(offset: f64) -> f64 {
    let frac = offset - offset.floor();
    if frac > 0.5 {
        frac - 1.0
    } else if frac < -0.5 {
        frac + 1.0
    } else {
        frac
    }
}

pub fn compute_phase_offset_beats(
    position_ms: f64,
    anchor_ms: f64,
    bpm: f64,
    subdivision: u32,
) -> Result<f64, TapSyncError> {
    if !position_ms.is_finite() || !anchor_ms.is_finite() {
        return Err(TapSyncError::InvalidGridPosition {
            position_ms,
            anchor_ms,
        });
    }
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(TapSyncError::InvalidBpmEstimate {
            bpm,
            min_bpm: DEFAULT_MIN_BPM,
            max_bpm: DEFAULT_MAX_BPM,
        });
    }
    if subdivision == 0 {
        return Err(TapSyncError::InvalidSubdivision { subdivision });
    }
    let grid_period_ms = MS_PER_MINUTE / (bpm * f64::from(subdivision));
    let elapsed_cells = (position_ms - anchor_ms) / grid_period_ms;
    Ok(wrap_half_beat(elapsed_cells))
}

pub fn reject_interval_outliers(
    intervals_ms: &[f64],
    policy: &OutlierPolicy,
) -> Result<(Vec<IntervalSample>, f64, f64), TapSyncError> {
    policy.validate()?;
    if intervals_ms.len() < policy.min_keep_intervals {
        return Err(TapSyncError::InsufficientValidIntervals {
            valid: intervals_ms.len(),
            required: policy.min_keep_intervals,
        });
    }
    let mut scratch = intervals_ms.to_vec();
    let median = median_sorted(&mut scratch);
    let mut deviations: Vec<f64> = intervals_ms.iter().map(|v| (v - median).abs()).collect();
    let mad = median_sorted(&mut deviations);
    let mad_limit = policy.mad_scale * mad * MAD_TO_SIGMA;

    let mut samples = Vec::with_capacity(intervals_ms.len());
    let mut valid_count = 0usize;
    for (index, &interval_ms) in intervals_ms.iter().enumerate() {
        let ratio = if median > 0.0 {
            interval_ms / median
        } else {
            0.0
        };
        let ratio_outlier = ratio < policy.min_ratio || ratio > policy.max_ratio;
        let mad_outlier = mad > 0.0 && (interval_ms - median).abs() > mad_limit;
        let rejected = ratio_outlier || mad_outlier;
        if !rejected {
            valid_count += 1;
        }
        samples.push(IntervalSample {
            index,
            interval_ms,
            deviation_ratio: ratio,
            rejected,
        });
    }

    if valid_count < policy.min_keep_intervals {
        return Err(TapSyncError::InsufficientValidIntervals {
            valid: valid_count,
            required: policy.min_keep_intervals,
        });
    }
    Ok((samples, median, mad))
}

pub fn compute_ols_bpm(
    points: &[(f64, f64)],
    min_bpm: f64,
    max_bpm: f64,
) -> Result<(f64, f64, f64, f64, f64), TapSyncError> {
    if !min_bpm.is_finite() || !max_bpm.is_finite() || min_bpm <= 0.0 || min_bpm >= max_bpm {
        return Err(TapSyncError::InvalidBpmBounds { min_bpm, max_bpm });
    }
    if points.len() < 2 {
        return Err(TapSyncError::InsufficientTaps {
            count: points.len(),
            required: 2,
        });
    }
    let count = points.len() as f64;
    let sum_x: f64 = points.iter().map(|p| p.0).sum();
    let sum_y: f64 = points.iter().map(|p| p.1).sum();
    let mean_x = sum_x / count;
    let mean_y = sum_y / count;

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
    if sxx <= VARIANCE_EPS {
        return Err(TapSyncError::ZeroVarianceRegression);
    }
    let slope = sxy / sxx;
    if !slope.is_finite() || slope <= 0.0 {
        return Err(TapSyncError::ZeroVarianceRegression);
    }
    let intercept = mean_y - slope * mean_x;
    let bpm = MS_PER_MINUTE / slope;
    if !bpm.is_finite() || bpm < min_bpm || bpm > max_bpm {
        return Err(TapSyncError::InvalidBpmEstimate {
            bpm,
            min_bpm,
            max_bpm,
        });
    }

    let mut sse = 0.0;
    for &(x, y) in points {
        let residual = y - (intercept + slope * x);
        sse += residual * residual;
    }
    let r_squared = if syy <= VARIANCE_EPS {
        1.0
    } else {
        (1.0 - sse / syy).clamp(0.0, 1.0)
    };
    let residual_rms_ms = (sse / count).sqrt();
    Ok((bpm, slope, intercept, r_squared, residual_rms_ms))
}

pub fn estimate_tap_tempo(
    config: &TapSyncConfig,
    taps_ms: &[f64],
) -> Result<TapEstimate, TapSyncError> {
    config.validate()?;
    if taps_ms.len() < config.min_taps {
        return Err(TapSyncError::InsufficientTaps {
            count: taps_ms.len(),
            required: config.min_taps,
        });
    }

    let window_start = taps_ms.len().saturating_sub(config.max_taps);
    let window_taps = &taps_ms[window_start..];
    for (index, &value_ms) in window_taps.iter().enumerate() {
        if !value_ms.is_finite() || value_ms < 0.0 {
            return Err(TapSyncError::InvalidTimestamp { index, value_ms });
        }
        if index > 0 {
            let prev_ms = window_taps[index - 1];
            if value_ms <= prev_ms {
                return Err(TapSyncError::NonMonotonicTimestamp {
                    index,
                    prev_ms,
                    curr_ms: value_ms,
                });
            }
        }
    }

    let mut intervals_ms = Vec::with_capacity(window_taps.len() - 1);
    for pair in window_taps.windows(2) {
        intervals_ms.push(pair[1] - pair[0]);
    }
    let (intervals, median_interval_ms, mad_ms) =
        reject_interval_outliers(&intervals_ms, &config.outlier)?;

    let mut points = Vec::with_capacity(intervals.len() + 1);
    let mut x = 0.0;
    let mut y = window_taps[0];
    points.push((x, y));
    let mut valid_interval_count = 0usize;
    let mut rejected_interval_count = 0usize;
    for sample in &intervals {
        if sample.rejected {
            rejected_interval_count += 1;
        } else {
            valid_interval_count += 1;
            x += 1.0;
            y += sample.interval_ms;
            points.push((x, y));
        }
    }

    let (bpm, period_ms, intercept_ms, r_squared, residual_rms_ms) =
        compute_ols_bpm(&points, config.min_bpm, config.max_bpm)?;

    Ok(TapEstimate {
        bpm,
        period_ms,
        intercept_ms,
        r_squared,
        residual_rms_ms,
        median_interval_ms,
        mad_ms,
        valid_interval_count,
        rejected_interval_count,
        intervals,
        window_taps_ms: window_taps.to_vec(),
    })
}

#[cfg(test)]
mod tests;
