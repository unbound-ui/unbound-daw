use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, PartialEq)]
pub enum ClockJitterError {
    InvalidConfig {
        reason: String,
    },
    NonMonotonicTimestamp {
        previous_us: u64,
        current_us: u64,
    },
    IntervalOutOfRange {
        interval_us: f64,
        min_us: f64,
        max_us: f64,
    },
    EmptyWindow,
    UnknownSource {
        source_id: String,
    },
    SourceAlreadyExists {
        source_id: String,
    },
    SourceQuarantined {
        source_id: String,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidTargetBpm {
        bpm: f64,
        min_bpm: f64,
        max_bpm: f64,
    },
    ZeroPpqn,
    DuplicateMessageSequence {
        previous_seq: u64,
        current_seq: u64,
    },
    ArithmeticOverflow {
        context: String,
    },
}

impl fmt::Display for ClockJitterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { reason } => write!(f, "时钟抖动补偿配置无效：{}", reason),
            Self::NonMonotonicTimestamp {
                previous_us,
                current_us,
            } => write!(
                f,
                "外部时钟时间戳非单调递增：前值 {} 微秒，当前 {} 微秒",
                previous_us, current_us
            ),
            Self::IntervalOutOfRange {
                interval_us,
                min_us,
                max_us,
            } => write!(
                f,
                "时钟脉冲间隔超出允许范围：当前 {:.2} 微秒，允许区间 [{:.2}, {:.2}] 微秒",
                interval_us, min_us, max_us
            ),
            Self::EmptyWindow => write!(f, "环形补偿窗口为空，无法计算平滑结果"),
            Self::UnknownSource { source_id } => write!(f, "未知的外部时钟源：{}", source_id),
            Self::SourceAlreadyExists { source_id } => {
                write!(f, "外部时钟源已存在，禁止重复注册：{}", source_id)
            }
            Self::SourceQuarantined { source_id } => {
                write!(f, "外部时钟源已被隔离，暂不接收脉冲：{}", source_id)
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效，必须为有限正数：{}", sample_rate_hz)
            }
            Self::InvalidTargetBpm {
                bpm,
                min_bpm,
                max_bpm,
            } => write!(
                f,
                "目标速度超出合法范围：当前 {:.2} BPM，允许区间 [{:.2}, {:.2}] BPM",
                bpm, min_bpm, max_bpm
            ),
            Self::ZeroPpqn => write!(f, "每四分音符脉冲数必须大于零"),
            Self::DuplicateMessageSequence {
                previous_seq,
                current_seq,
            } => write!(
                f,
                "时钟消息序号重复或回退：前值 {}，当前 {}",
                previous_seq, current_seq
            ),
            Self::ArithmeticOverflow { context } => {
                write!(f, "时钟计算发生算术溢出：{}", context)
            }
        }
    }
}

impl std::error::Error for ClockJitterError {}

#[derive(Clone, Debug, PartialEq)]
pub struct RingCompensationConfig {
    pub window_capacity: usize,
    pub ppqn: u32,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub ema_alpha: f64,
    pub phase_smoothing_gain: f64,
    pub max_phase_step_pulses: f64,
    pub jump_spike_ratio: f64,
    pub jump_drop_ratio: f64,
    pub consecutive_anomalies_to_resync: usize,
    pub outlier_trim_count: usize,
    pub holdover_multiplier: f64,
}

impl RingCompensationConfig {
    pub fn midi_24_ppqn() -> Self {
        Self {
            window_capacity: 24,
            ppqn: 24,
            min_bpm: 20.0,
            max_bpm: 320.0,
            ema_alpha: 0.25,
            phase_smoothing_gain: 0.2,
            max_phase_step_pulses: 0.5,
            jump_spike_ratio: 1.75,
            jump_drop_ratio: 0.55,
            consecutive_anomalies_to_resync: 3,
            outlier_trim_count: 2,
            holdover_multiplier: 3.0,
        }
    }

    pub fn validate(&self) -> Result<(), ClockJitterError> {
        if self.window_capacity < 4 || self.window_capacity > 512 {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("环形窗口容量必须位于 4 到 512 之间"),
            });
        }
        if self.ppqn == 0 {
            return Err(ClockJitterError::ZeroPpqn);
        }
        if self.ppqn > 960 {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("每四分音符脉冲数不能超过 960"),
            });
        }
        if !self.min_bpm.is_finite()
            || !self.max_bpm.is_finite()
            || self.min_bpm <= 0.0
            || self.max_bpm <= self.min_bpm
        {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("速度上下限必须为有限正数且上限大于下限"),
            });
        }
        if !self.ema_alpha.is_finite() || self.ema_alpha <= 0.0 || self.ema_alpha > 1.0 {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("指数平滑系数必须位于 (0, 1] 区间"),
            });
        }
        if !self.phase_smoothing_gain.is_finite()
            || self.phase_smoothing_gain <= 0.0
            || self.phase_smoothing_gain > 1.0
        {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("相位平滑增益必须位于 (0, 1] 区间"),
            });
        }
        if !self.max_phase_step_pulses.is_finite()
            || self.max_phase_step_pulses <= 0.0
            || self.max_phase_step_pulses > 2.0
        {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("单步最大相位校正量必须位于 (0, 2] 脉冲区间"),
            });
        }
        if !self.jump_spike_ratio.is_finite() || self.jump_spike_ratio <= 1.0 {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("跳变拉长比例阈值必须大于 1.0"),
            });
        }
        if !self.jump_drop_ratio.is_finite()
            || self.jump_drop_ratio <= 0.0
            || self.jump_drop_ratio >= 1.0
        {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("跳变压缩比例阈值必须位于 (0, 1) 区间"),
            });
        }
        if self.consecutive_anomalies_to_resync == 0 {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("触发重同步的连续异常次数必须大于零"),
            });
        }
        if self.outlier_trim_count.saturating_mul(2) >= self.window_capacity {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("双端截断数量的两倍必须小于窗口容量"),
            });
        }
        if !self.holdover_multiplier.is_finite() || self.holdover_multiplier < 1.0 {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("保持期倍率必须大于或等于 1.0"),
            });
        }
        Ok(())
    }

    pub fn min_interval_us(&self) -> f64 {
        bpm_to_interval_us_unchecked(self.max_bpm, self.ppqn)
    }

    pub fn max_interval_us(&self) -> f64 {
        bpm_to_interval_us_unchecked(self.min_bpm, self.ppqn)
    }
}

impl Default for RingCompensationConfig {
    fn default() -> Self {
        Self::midi_24_ppqn()
    }
}

fn bpm_to_interval_us_unchecked(bpm: f64, ppqn: u32) -> f64 {
    60_000_000.0 / (bpm * f64::from(ppqn))
}

pub fn bpm_to_interval_us(bpm: f64, ppqn: u32) -> Result<f64, ClockJitterError> {
    if ppqn == 0 {
        return Err(ClockJitterError::ZeroPpqn);
    }
    if !bpm.is_finite() || bpm <= 0.0 {
        return Err(ClockJitterError::InvalidTargetBpm {
            bpm,
            min_bpm: 0.0,
            max_bpm: f64::MAX,
        });
    }
    Ok(bpm_to_interval_us_unchecked(bpm, ppqn))
}

pub fn interval_us_to_bpm(interval_us: f64, ppqn: u32) -> Result<f64, ClockJitterError> {
    if ppqn == 0 {
        return Err(ClockJitterError::ZeroPpqn);
    }
    if !interval_us.is_finite() || interval_us <= 0.0 {
        return Err(ClockJitterError::IntervalOutOfRange {
            interval_us,
            min_us: 0.0,
            max_us: f64::MAX,
        });
    }
    Ok(60_000_000.0 / (interval_us * f64::from(ppqn)))
}

pub fn interval_us_to_samples(
    interval_us: f64,
    sample_rate_hz: f64,
) -> Result<f64, ClockJitterError> {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return Err(ClockJitterError::InvalidSampleRate { sample_rate_hz });
    }
    if !interval_us.is_finite() || interval_us < 0.0 {
        return Err(ClockJitterError::IntervalOutOfRange {
            interval_us,
            min_us: 0.0,
            max_us: f64::MAX,
        });
    }
    Ok(interval_us * sample_rate_hz / 1_000_000.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockRealtimeMessage {
    TimingClock,
    Start,
    Continue,
    Stop,
    SongPositionPointer(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LockState {
    Unlocked,
    Acquiring,
    Locked,
    Holdover,
    Resyncing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnomalyKind {
    None,
    SpikeDelay,
    BurstCompress,
    GapDropout,
    TimestampRegression,
    LargePhaseError,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum JumpProtectionDecision {
    Accept,
    Clamp { clamped_interval_us: f64 },
    HoldLast { held_interval_us: f64 },
    TriggerResync { target_pulse: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClockSample {
    pub seq: u64,
    pub timestamp_us: u64,
    pub raw_interval_us: f64,
    pub accepted_interval_us: f64,
    pub phase_error_pulses: f64,
    pub anomaly: AnomalyKind,
}

#[derive(Clone, Debug)]
pub struct ClockIntervalRing {
    capacity: usize,
    storage: Vec<ClockSample>,
    head: usize,
    len: usize,
}

impl ClockIntervalRing {
    pub fn new(capacity: usize) -> Result<Self, ClockJitterError> {
        if capacity == 0 {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("环形窗口容量必须大于零"),
            });
        }
        Ok(Self {
            capacity,
            storage: Vec::with_capacity(capacity),
            head: 0,
            len: 0,
        })
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn is_full(&self) -> bool {
        self.len == self.capacity
    }

    pub fn clear(&mut self) {
        self.storage.clear();
        self.head = 0;
        self.len = 0;
    }

    pub fn push(&mut self, sample: ClockSample) {
        if self.len < self.capacity {
            self.storage.push(sample);
            self.len += 1;
            self.head = self.len % self.capacity;
        } else if let Some(slot) = self.storage.get_mut(self.head) {
            *slot = sample;
            self.head = (self.head + 1) % self.capacity;
        }
    }

    pub fn latest(&self) -> Option<&ClockSample> {
        if self.len == 0 {
            return None;
        }
        let idx = if self.len < self.capacity {
            self.len - 1
        } else if self.head == 0 {
            self.capacity - 1
        } else {
            self.head - 1
        };
        self.storage.get(idx)
    }

    pub fn chronological(&self) -> Vec<ClockSample> {
        let mut out = Vec::with_capacity(self.len);
        if self.len < self.capacity {
            out.extend_from_slice(&self.storage);
        } else {
            for offset in 0..self.capacity {
                let idx = (self.head + offset) % self.capacity;
                if let Some(sample) = self.storage.get(idx) {
                    out.push(*sample);
                }
            }
        }
        out
    }

    fn sorted_accepted_intervals(&self) -> Result<Vec<f64>, ClockJitterError> {
        if self.len == 0 {
            return Err(ClockJitterError::EmptyWindow);
        }
        let mut values: Vec<f64> = self
            .storage
            .iter()
            .map(|s| s.accepted_interval_us)
            .collect();
        values.sort_by(f64::total_cmp);
        Ok(values)
    }

    pub fn median_interval_us(&self) -> Result<f64, ClockJitterError> {
        let values = self.sorted_accepted_intervals()?;
        let mid = values.len() / 2;
        if values.len() % 2 == 1 {
            values
                .get(mid)
                .copied()
                .ok_or(ClockJitterError::EmptyWindow)
        } else {
            let a = values
                .get(mid - 1)
                .copied()
                .ok_or(ClockJitterError::EmptyWindow)?;
            let b = values
                .get(mid)
                .copied()
                .ok_or(ClockJitterError::EmptyWindow)?;
            Ok((a + b) * 0.5)
        }
    }

    pub fn trimmed_mean_interval_us(&self, trim_each_side: usize) -> Result<f64, ClockJitterError> {
        let values = self.sorted_accepted_intervals()?;
        let effective_trim = if trim_each_side.saturating_mul(2) >= values.len() {
            0
        } else {
            trim_each_side
        };
        let slice = values
            .get(effective_trim..values.len() - effective_trim)
            .ok_or(ClockJitterError::EmptyWindow)?;
        if slice.is_empty() {
            return Err(ClockJitterError::EmptyWindow);
        }
        let sum: f64 = slice.iter().copied().sum();
        Ok(sum / (slice.len() as f64))
    }

    pub fn jitter_std_dev_us(&self) -> Result<f64, ClockJitterError> {
        let values = self.sorted_accepted_intervals()?;
        if values.len() < 2 {
            return Ok(0.0);
        }
        let mean: f64 = values.iter().copied().sum::<f64>() / (values.len() as f64);
        let var: f64 = values
            .iter()
            .map(|v| {
                let d = *v - mean;
                d * d
            })
            .sum::<f64>()
            / ((values.len() - 1) as f64);
        Ok(var.sqrt())
    }

    pub fn min_max_interval_us(&self) -> Result<(f64, f64), ClockJitterError> {
        let values = self.sorted_accepted_intervals()?;
        let min_v = values
            .first()
            .copied()
            .ok_or(ClockJitterError::EmptyWindow)?;
        let max_v = values
            .last()
            .copied()
            .ok_or(ClockJitterError::EmptyWindow)?;
        Ok((min_v, max_v))
    }

    pub fn percentile_us(&self, percentile: f64) -> Result<f64, ClockJitterError> {
        let values = self.sorted_accepted_intervals()?;
        let clamped = percentile.clamp(0.0, 1.0);
        let max_idx = (values.len() - 1) as f64;
        let pos = clamped * max_idx;
        let low = pos.floor() as usize;
        let high = pos.ceil() as usize;
        let frac = pos - (low as f64);
        let a = values
            .get(low)
            .copied()
            .ok_or(ClockJitterError::EmptyWindow)?;
        let b = values
            .get(high)
            .copied()
            .ok_or(ClockJitterError::EmptyWindow)?;
        Ok(a + (b - a) * frac)
    }
}

#[derive(Clone, Debug)]
pub struct PhaseSmoother {
    expected_pulse_time_us: f64,
    smoothed_interval_us: f64,
    accumulated_phase_error_pulses: f64,
    last_correction_pulses: f64,
    initialized: bool,
}

impl PhaseSmoother {
    pub fn new(initial_interval_us: f64) -> Self {
        Self {
            expected_pulse_time_us: 0.0,
            smoothed_interval_us: initial_interval_us,
            accumulated_phase_error_pulses: 0.0,
            last_correction_pulses: 0.0,
            initialized: false,
        }
    }

    pub fn reset(&mut self, start_timestamp_us: u64, interval_us: f64) {
        self.expected_pulse_time_us = start_timestamp_us as f64;
        self.smoothed_interval_us = interval_us;
        self.accumulated_phase_error_pulses = 0.0;
        self.last_correction_pulses = 0.0;
        self.initialized = true;
    }

    pub fn smoothed_interval_us(&self) -> f64 {
        self.smoothed_interval_us
    }

    pub fn last_correction_pulses(&self) -> f64 {
        self.last_correction_pulses
    }

    pub fn accumulated_phase_error_pulses(&self) -> f64 {
        self.accumulated_phase_error_pulses
    }

    pub fn expected_pulse_time_us(&self) -> f64 {
        self.expected_pulse_time_us
    }

    pub fn update(
        &mut self,
        timestamp_us: u64,
        accepted_interval_us: f64,
        anchor_interval_us: f64,
        config: &RingCompensationConfig,
    ) -> (f64, f64) {
        if !self.initialized {
            self.reset(timestamp_us, accepted_interval_us);
            return (0.0, 0.0);
        }

        let target_interval = accepted_interval_us * 0.6 + anchor_interval_us * 0.4;
        self.smoothed_interval_us = self.smoothed_interval_us * (1.0 - config.ema_alpha)
            + target_interval * config.ema_alpha;

        let predicted_time = self.expected_pulse_time_us + self.smoothed_interval_us;
        let phase_error_us = (timestamp_us as f64) - predicted_time;
        let denom = self.smoothed_interval_us.max(1.0);
        let phase_error_pulses = phase_error_us / denom;

        let raw_correction = phase_error_pulses * config.phase_smoothing_gain;
        let clamped_correction =
            raw_correction.clamp(-config.max_phase_step_pulses, config.max_phase_step_pulses);

        self.expected_pulse_time_us = predicted_time + clamped_correction * denom;
        self.accumulated_phase_error_pulses =
            self.accumulated_phase_error_pulses * 0.85 + phase_error_pulses * 0.15;
        self.last_correction_pulses = clamped_correction;

        (phase_error_pulses, clamped_correction)
    }
}

#[derive(Clone, Debug)]
pub struct JumpProtector {
    consecutive_anomalies: usize,
    total_anomalies: u64,
    total_resyncs: u64,
    anomaly_histogram: BTreeMap<AnomalyKind, u64>,
}

impl JumpProtector {
    pub fn new() -> Self {
        Self {
            consecutive_anomalies: 0,
            total_anomalies: 0,
            total_resyncs: 0,
            anomaly_histogram: BTreeMap::new(),
        }
    }

    pub fn reset_streak(&mut self) {
        self.consecutive_anomalies = 0;
    }

    pub fn evaluate(
        &mut self,
        raw_interval_us: f64,
        reference_interval_us: f64,
        next_pulse: u64,
        config: &RingCompensationConfig,
    ) -> (AnomalyKind, JumpProtectionDecision) {
        let min_us = config.min_interval_us();
        let max_us = config.max_interval_us();
        let dropout_threshold_us = reference_interval_us * config.holdover_multiplier;

        if raw_interval_us >= dropout_threshold_us && raw_interval_us > max_us {
            return self.record_anomaly(
                AnomalyKind::GapDropout,
                JumpProtectionDecision::TriggerResync {
                    target_pulse: next_pulse,
                },
                true,
            );
        }

        if raw_interval_us < min_us {
            self.consecutive_anomalies += 1;
            if self.consecutive_anomalies >= config.consecutive_anomalies_to_resync {
                return self.record_anomaly(
                    AnomalyKind::BurstCompress,
                    JumpProtectionDecision::TriggerResync {
                        target_pulse: next_pulse,
                    },
                    true,
                );
            }
            return self.record_anomaly(
                AnomalyKind::BurstCompress,
                JumpProtectionDecision::Clamp {
                    clamped_interval_us: min_us,
                },
                false,
            );
        }

        if raw_interval_us > max_us {
            self.consecutive_anomalies += 1;
            if self.consecutive_anomalies >= config.consecutive_anomalies_to_resync {
                return self.record_anomaly(
                    AnomalyKind::SpikeDelay,
                    JumpProtectionDecision::TriggerResync {
                        target_pulse: next_pulse,
                    },
                    true,
                );
            }
            return self.record_anomaly(
                AnomalyKind::SpikeDelay,
                JumpProtectionDecision::Clamp {
                    clamped_interval_us: max_us,
                },
                false,
            );
        }

        let ratio = raw_interval_us / reference_interval_us.max(1.0);
        if ratio > config.jump_spike_ratio {
            self.consecutive_anomalies += 1;
            if self.consecutive_anomalies >= config.consecutive_anomalies_to_resync {
                return self.record_anomaly(
                    AnomalyKind::SpikeDelay,
                    JumpProtectionDecision::TriggerResync {
                        target_pulse: next_pulse,
                    },
                    true,
                );
            }
            return self.record_anomaly(
                AnomalyKind::SpikeDelay,
                JumpProtectionDecision::HoldLast {
                    held_interval_us: reference_interval_us,
                },
                false,
            );
        }

        if ratio < config.jump_drop_ratio {
            self.consecutive_anomalies += 1;
            if self.consecutive_anomalies >= config.consecutive_anomalies_to_resync {
                return self.record_anomaly(
                    AnomalyKind::BurstCompress,
                    JumpProtectionDecision::TriggerResync {
                        target_pulse: next_pulse,
                    },
                    true,
                );
            }
            return self.record_anomaly(
                AnomalyKind::BurstCompress,
                JumpProtectionDecision::HoldLast {
                    held_interval_us: reference_interval_us,
                },
                false,
            );
        }

        self.consecutive_anomalies = 0;
        (AnomalyKind::None, JumpProtectionDecision::Accept)
    }

    fn record_anomaly(
        &mut self,
        kind: AnomalyKind,
        decision: JumpProtectionDecision,
        is_resync: bool,
    ) -> (AnomalyKind, JumpProtectionDecision) {
        self.total_anomalies = self.total_anomalies.saturating_add(1);
        let entry = self.anomaly_histogram.entry(kind).or_insert(0);
        *entry = entry.saturating_add(1);
        if is_resync {
            self.total_resyncs = self.total_resyncs.saturating_add(1);
            self.consecutive_anomalies = 0;
        }
        (kind, decision)
    }

    pub fn consecutive_anomalies(&self) -> usize {
        self.consecutive_anomalies
    }

    pub fn total_anomalies(&self) -> u64 {
        self.total_anomalies
    }

    pub fn total_resyncs(&self) -> u64 {
        self.total_resyncs
    }

    pub fn anomaly_histogram(&self) -> &BTreeMap<AnomalyKind, u64> {
        &self.anomaly_histogram
    }
}

impl Default for JumpProtector {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompensatedTickSnapshot {
    pub source_id: String,
    pub message: ClockRealtimeMessage,
    pub seq: u64,
    pub timestamp_us: u64,
    pub raw_interval_us: f64,
    pub compensated_interval_us: f64,
    pub smoothed_bpm: f64,
    pub phase_error_pulses: f64,
    pub applied_phase_correction_pulses: f64,
    pub pulse_position: u64,
    pub quarter_note: u64,
    pub tick_in_quarter: u32,
    pub lock_state: LockState,
    pub anomaly: AnomalyKind,
    pub decision: JumpProtectionDecision,
    pub jitter_std_dev_us: f64,
    pub window_fill: usize,
    pub holdover_remaining_us: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SourceDiagnostics {
    pub source_id: String,
    pub running: bool,
    pub lock_state: LockState,
    pub pulse_position: u64,
    pub smoothed_bpm: f64,
    pub jitter_std_dev_us: f64,
    pub window_fill: usize,
    pub window_capacity: usize,
    pub total_pulses: u64,
    pub total_anomalies: u64,
    pub total_resyncs: u64,
    pub anomaly_histogram: BTreeMap<AnomalyKind, u64>,
    pub quarantined: bool,
}

#[derive(Clone, Debug)]
struct SourceClockTrack {
    source_id: String,
    ring: ClockIntervalRing,
    smoother: PhaseSmoother,
    protector: JumpProtector,
    running: bool,
    lock_state: LockState,
    pulse_position: u64,
    total_pulses: u64,
    last_seq: Option<u64>,
    last_timestamp_us: Option<u64>,
}

impl SourceClockTrack {
    fn new(source_id: String, config: &RingCompensationConfig) -> Result<Self, ClockJitterError> {
        let initial_interval = bpm_to_interval_us(120.0, config.ppqn)?;
        let ring = ClockIntervalRing::new(config.window_capacity)?;
        Ok(Self {
            source_id,
            ring,
            smoother: PhaseSmoother::new(initial_interval),
            protector: JumpProtector::new(),
            running: false,
            lock_state: LockState::Unlocked,
            pulse_position: 0,
            total_pulses: 0,
            last_seq: None,
            last_timestamp_us: None,
        })
    }

    fn diagnostics(&self, quarantined: bool, ppqn: u32) -> SourceDiagnostics {
        let smoothed_bpm =
            interval_us_to_bpm(self.smoother.smoothed_interval_us(), ppqn).unwrap_or(0.0);
        let jitter_std_dev_us = self.ring.jitter_std_dev_us().unwrap_or(0.0);
        SourceDiagnostics {
            source_id: self.source_id.clone(),
            running: self.running,
            lock_state: self.lock_state,
            pulse_position: self.pulse_position,
            smoothed_bpm,
            jitter_std_dev_us,
            window_fill: self.ring.len(),
            window_capacity: self.ring.capacity(),
            total_pulses: self.total_pulses,
            total_anomalies: self.protector.total_anomalies(),
            total_resyncs: self.protector.total_resyncs(),
            anomaly_histogram: self.protector.anomaly_histogram().clone(),
            quarantined,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MidiClockJitterCompensator {
    config: RingCompensationConfig,
    sources: BTreeMap<String, SourceClockTrack>,
    quarantined_sources: BTreeSet<String>,
    active_source: Option<String>,
}

impl MidiClockJitterCompensator {
    pub fn new(config: RingCompensationConfig) -> Result<Self, ClockJitterError> {
        config.validate()?;
        Ok(Self {
            config,
            sources: BTreeMap::new(),
            quarantined_sources: BTreeSet::new(),
            active_source: None,
        })
    }

    pub fn config(&self) -> &RingCompensationConfig {
        &self.config
    }

    pub fn active_source(&self) -> Option<&str> {
        self.active_source.as_deref()
    }

    pub fn register_source(&mut self, source_id: &str) -> Result<(), ClockJitterError> {
        if source_id.trim().is_empty() {
            return Err(ClockJitterError::InvalidConfig {
                reason: String::from("外部时钟源标识不能为空"),
            });
        }
        if self.sources.contains_key(source_id) {
            return Err(ClockJitterError::SourceAlreadyExists {
                source_id: source_id.to_owned(),
            });
        }
        let track = SourceClockTrack::new(source_id.to_owned(), &self.config)?;
        self.sources.insert(source_id.to_owned(), track);
        if self.active_source.is_none() {
            self.active_source = Some(source_id.to_owned());
        }
        Ok(())
    }

    pub fn remove_source(&mut self, source_id: &str) -> Result<(), ClockJitterError> {
        if self.sources.remove(source_id).is_none() {
            return Err(ClockJitterError::UnknownSource {
                source_id: source_id.to_owned(),
            });
        }
        self.quarantined_sources.remove(source_id);
        if self.active_source.as_deref() == Some(source_id) {
            self.active_source = self.sources.keys().next().cloned();
        }
        Ok(())
    }

    pub fn set_active_source(&mut self, source_id: &str) -> Result<(), ClockJitterError> {
        if !self.sources.contains_key(source_id) {
            return Err(ClockJitterError::UnknownSource {
                source_id: source_id.to_owned(),
            });
        }
        if self.quarantined_sources.contains(source_id) {
            return Err(ClockJitterError::SourceQuarantined {
                source_id: source_id.to_owned(),
            });
        }
        self.active_source = Some(source_id.to_owned());
        Ok(())
    }

    pub fn quarantine_source(&mut self, source_id: &str) -> Result<(), ClockJitterError> {
        if !self.sources.contains_key(source_id) {
            return Err(ClockJitterError::UnknownSource {
                source_id: source_id.to_owned(),
            });
        }
        self.quarantined_sources.insert(source_id.to_owned());
        Ok(())
    }

    pub fn release_source(&mut self, source_id: &str) -> Result<(), ClockJitterError> {
        if !self.sources.contains_key(source_id) {
            return Err(ClockJitterError::UnknownSource {
                source_id: source_id.to_owned(),
            });
        }
        self.quarantined_sources.remove(source_id);
        Ok(())
    }

    pub fn process_message(
        &mut self,
        source_id: &str,
        message: ClockRealtimeMessage,
        seq: u64,
        timestamp_us: u64,
    ) -> Result<CompensatedTickSnapshot, ClockJitterError> {
        if self.quarantined_sources.contains(source_id) {
            return Err(ClockJitterError::SourceQuarantined {
                source_id: source_id.to_owned(),
            });
        }
        let track =
            self.sources
                .get_mut(source_id)
                .ok_or_else(|| ClockJitterError::UnknownSource {
                    source_id: source_id.to_owned(),
                })?;

        if let Some(prev_seq) = track.last_seq
            && seq <= prev_seq
        {
            return Err(ClockJitterError::DuplicateMessageSequence {
                previous_seq: prev_seq,
                current_seq: seq,
            });
        }

        if let Some(prev_ts) = track.last_timestamp_us
            && timestamp_us < prev_ts
        {
            return Err(ClockJitterError::NonMonotonicTimestamp {
                previous_us: prev_ts,
                current_us: timestamp_us,
            });
        }

        track.last_seq = Some(seq);
        let prev_ts = track.last_timestamp_us;
        track.last_timestamp_us = Some(timestamp_us);

        let ppqn_u64 = u64::from(self.config.ppqn);

        match message {
            ClockRealtimeMessage::Start => {
                track.running = true;
                track.pulse_position = 0;
                track.lock_state = LockState::Acquiring;
                track.ring.clear();
                track.protector.reset_streak();
                let init_interval = track.smoother.smoothed_interval_us();
                track.smoother.reset(timestamp_us, init_interval);
                build_snapshot(
                    track,
                    message,
                    seq,
                    timestamp_us,
                    0.0,
                    init_interval,
                    0.0,
                    0.0,
                    AnomalyKind::None,
                    JumpProtectionDecision::Accept,
                    &self.config,
                )
            }
            ClockRealtimeMessage::Continue => {
                track.running = true;
                track.lock_state = if track.ring.is_full() {
                    LockState::Locked
                } else {
                    LockState::Acquiring
                };
                let interval = track.smoother.smoothed_interval_us();
                build_snapshot(
                    track,
                    message,
                    seq,
                    timestamp_us,
                    0.0,
                    interval,
                    0.0,
                    0.0,
                    AnomalyKind::None,
                    JumpProtectionDecision::Accept,
                    &self.config,
                )
            }
            ClockRealtimeMessage::Stop => {
                track.running = false;
                track.lock_state = LockState::Unlocked;
                let interval = track.smoother.smoothed_interval_us();
                build_snapshot(
                    track,
                    message,
                    seq,
                    timestamp_us,
                    0.0,
                    interval,
                    0.0,
                    0.0,
                    AnomalyKind::None,
                    JumpProtectionDecision::Accept,
                    &self.config,
                )
            }
            ClockRealtimeMessage::SongPositionPointer(sixteenth_units) => {
                let pulses_per_spp = (ppqn_u64 / 4).max(1);
                let target_pulse = u64::from(sixteenth_units)
                    .checked_mul(pulses_per_spp)
                    .ok_or_else(|| ClockJitterError::ArithmeticOverflow {
                        context: String::from("歌曲位置指针换算脉冲数溢出"),
                    })?;
                track.pulse_position = target_pulse;
                track.lock_state = LockState::Resyncing;
                track.ring.clear();
                track.protector.reset_streak();
                let interval = track.smoother.smoothed_interval_us();
                track.smoother.reset(timestamp_us, interval);
                build_snapshot(
                    track,
                    message,
                    seq,
                    timestamp_us,
                    0.0,
                    interval,
                    0.0,
                    0.0,
                    AnomalyKind::None,
                    JumpProtectionDecision::TriggerResync { target_pulse },
                    &self.config,
                )
            }
            ClockRealtimeMessage::TimingClock => {
                track.total_pulses = track.total_pulses.saturating_add(1);
                let next_pulse = track.pulse_position.saturating_add(1);
                track.pulse_position = next_pulse;

                let raw_interval_us = match prev_ts {
                    Some(prev) => (timestamp_us - prev) as f64,
                    None => track.smoother.smoothed_interval_us(),
                };

                let reference_interval_us = if track.ring.is_empty() {
                    track.smoother.smoothed_interval_us()
                } else {
                    track
                        .ring
                        .median_interval_us()
                        .unwrap_or_else(|_| track.smoother.smoothed_interval_us())
                };

                let (anomaly, decision) = if track.ring.len() < 2 {
                    let min_us = self.config.min_interval_us();
                    let max_us = self.config.max_interval_us();
                    let clamped = raw_interval_us.clamp(min_us, max_us);
                    if raw_interval_us < min_us {
                        (
                            AnomalyKind::BurstCompress,
                            JumpProtectionDecision::Clamp {
                                clamped_interval_us: clamped,
                            },
                        )
                    } else if raw_interval_us > max_us {
                        (
                            AnomalyKind::SpikeDelay,
                            JumpProtectionDecision::Clamp {
                                clamped_interval_us: clamped,
                            },
                        )
                    } else {
                        (AnomalyKind::None, JumpProtectionDecision::Accept)
                    }
                } else {
                    track.protector.evaluate(
                        raw_interval_us,
                        reference_interval_us,
                        next_pulse,
                        &self.config,
                    )
                };

                let accepted_interval_us = match decision {
                    JumpProtectionDecision::Accept => raw_interval_us,
                    JumpProtectionDecision::Clamp {
                        clamped_interval_us,
                    } => clamped_interval_us,
                    JumpProtectionDecision::HoldLast { held_interval_us } => held_interval_us,
                    JumpProtectionDecision::TriggerResync { .. } => {
                        let clamped = raw_interval_us
                            .clamp(self.config.min_interval_us(), self.config.max_interval_us());
                        track.ring.clear();
                        track.smoother.reset(timestamp_us, clamped);
                        clamped
                    }
                };

                let anchor_interval_us = track
                    .ring
                    .trimmed_mean_interval_us(self.config.outlier_trim_count)
                    .unwrap_or(accepted_interval_us);

                let (phase_error_pulses, applied_correction) = match decision {
                    JumpProtectionDecision::TriggerResync { .. } => (0.0, 0.0),
                    _ => track.smoother.update(
                        timestamp_us,
                        accepted_interval_us,
                        anchor_interval_us,
                        &self.config,
                    ),
                };

                let sample = ClockSample {
                    seq,
                    timestamp_us,
                    raw_interval_us,
                    accepted_interval_us,
                    phase_error_pulses,
                    anomaly,
                };
                track.ring.push(sample);

                track.lock_state = match decision {
                    JumpProtectionDecision::TriggerResync { .. } => LockState::Resyncing,
                    JumpProtectionDecision::HoldLast { .. }
                    | JumpProtectionDecision::Clamp { .. } => LockState::Holdover,
                    JumpProtectionDecision::Accept => {
                        if track.ring.len() >= self.config.window_capacity.min(6) {
                            LockState::Locked
                        } else {
                            LockState::Acquiring
                        }
                    }
                };

                build_snapshot(
                    track,
                    message,
                    seq,
                    timestamp_us,
                    raw_interval_us,
                    track.smoother.smoothed_interval_us(),
                    phase_error_pulses,
                    applied_correction,
                    anomaly,
                    decision,
                    &self.config,
                )
            }
        }
    }

    pub fn source_diagnostics(
        &self,
        source_id: &str,
    ) -> Result<SourceDiagnostics, ClockJitterError> {
        let track = self
            .sources
            .get(source_id)
            .ok_or_else(|| ClockJitterError::UnknownSource {
                source_id: source_id.to_owned(),
            })?;
        let quarantined = self.quarantined_sources.contains(source_id);
        Ok(track.diagnostics(quarantined, self.config.ppqn))
    }

    pub fn export_summary_table(&self) -> BTreeMap<String, SourceDiagnostics> {
        let mut table = BTreeMap::new();
        for (id, track) in &self.sources {
            let quarantined = self.quarantined_sources.contains(id);
            table.insert(id.clone(), track.diagnostics(quarantined, self.config.ppqn));
        }
        table
    }

    pub fn list_sources(&self) -> Vec<String> {
        self.sources.keys().cloned().collect()
    }

    pub fn list_quarantined_sources(&self) -> BTreeSet<String> {
        self.quarantined_sources.clone()
    }
}

#[allow(clippy::too_many_arguments)]
fn build_snapshot(
    track: &SourceClockTrack,
    message: ClockRealtimeMessage,
    seq: u64,
    timestamp_us: u64,
    raw_interval_us: f64,
    compensated_interval_us: f64,
    phase_error_pulses: f64,
    applied_phase_correction_pulses: f64,
    anomaly: AnomalyKind,
    decision: JumpProtectionDecision,
    config: &RingCompensationConfig,
) -> Result<CompensatedTickSnapshot, ClockJitterError> {
    let ppqn_u64 = u64::from(config.ppqn);
    let smoothed_bpm = interval_us_to_bpm(compensated_interval_us, config.ppqn)?;
    let jitter_std_dev_us = track.ring.jitter_std_dev_us().unwrap_or(0.0);
    let holdover_budget = compensated_interval_us * config.holdover_multiplier;
    let holdover_remaining_us = if track.lock_state == LockState::Holdover {
        (holdover_budget - raw_interval_us).max(0.0)
    } else {
        holdover_budget
    };
    Ok(CompensatedTickSnapshot {
        source_id: track.source_id.clone(),
        message,
        seq,
        timestamp_us,
        raw_interval_us,
        compensated_interval_us,
        smoothed_bpm,
        phase_error_pulses,
        applied_phase_correction_pulses,
        pulse_position: track.pulse_position,
        quarter_note: track.pulse_position / ppqn_u64,
        tick_in_quarter: (track.pulse_position % ppqn_u64) as u32,
        lock_state: track.lock_state,
        anomaly,
        decision,
        jitter_std_dev_us,
        window_fill: track.ring.len(),
        holdover_remaining_us,
    })
}

#[cfg(test)]
mod tests;
