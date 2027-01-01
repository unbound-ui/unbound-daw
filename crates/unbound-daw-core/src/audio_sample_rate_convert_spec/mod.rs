use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseMode {
    LinearOdd,
    LinearEven,
    MinimumPhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BufferZone {
    UnderrunRisk,
    Low,
    Nominal,
    High,
    OverrunRisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleAction {
    Hold,
    CatchUp,
    SlowDown,
    RefillWait,
    DrainTrim,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AsrcError {
    InvalidSampleRate {
        field: &'static str,
        value: u32,
    },
    InvalidBlockFrames {
        value: usize,
    },
    InvalidBufferCapacity {
        capacity: usize,
        required_min: usize,
    },
    InvalidTargetFill {
        low: usize,
        target: usize,
        high: usize,
        capacity: usize,
    },
    InvalidDriftLimit {
        value: f64,
    },
    InvalidRatioStepLimit {
        value: f64,
    },
    InvalidLoopGain {
        value: f64,
    },
    InvalidFilterTaps {
        value: usize,
        mode: PhaseMode,
    },
    InvalidPhaseTolerance {
        field: &'static str,
        value: f64,
    },
    InvalidMeasurement {
        field: &'static str,
        value: f64,
    },
    EmptyPhaseResponse,
    NonMonotonicFrequency {
        prev: f64,
        current: f64,
    },
    BufferOverflow {
        fill: usize,
        added: usize,
        capacity: usize,
    },
    BufferUnderflow {
        fill: usize,
        requested: usize,
    },
    ArithmeticOverflow {
        context: &'static str,
    },
    TapCountMismatch {
        expected: usize,
        actual: usize,
    },
}

impl fmt::Display for AsrcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { field, value } => {
                write!(
                    f,
                    "采样率参数无效：{field}={value} Hz，必须位于有效正数范围内"
                )
            }
            Self::InvalidBlockFrames { value } => {
                write!(f, "音频块帧数无效：{value}，必须大于 0")
            }
            Self::InvalidBufferCapacity {
                capacity,
                required_min,
            } => {
                write!(
                    f,
                    "环形缓冲容量不足：当前 {capacity} 帧，至少需要 {required_min} 帧"
                )
            }
            Self::InvalidTargetFill {
                low,
                target,
                high,
                capacity,
            } => {
                write!(
                    f,
                    "缓冲水位阈值顺序无效：低水位={low}、目标水位={target}、高水位={high}、容量={capacity}"
                )
            }
            Self::InvalidDriftLimit { value } => {
                write!(
                    f,
                    "最大时钟漂移限制无效：{value} ppm，必须为有限非负值且不超过 5000 ppm"
                )
            }
            Self::InvalidRatioStepLimit { value } => {
                write!(
                    f,
                    "单块比率步进上限无效：{value} ppm，必须为有限正值且不超过 500 ppm"
                )
            }
            Self::InvalidLoopGain { value } => {
                write!(f, "比例控制增益无效：{value}，必须为有限正值且不超过 2.0")
            }
            Self::InvalidFilterTaps { value, mode } => {
                write!(f, "滤波器阶数无效：抽头数={value}，相位模式={mode:?}")
            }
            Self::InvalidPhaseTolerance { field, value } => {
                write!(f, "相位容差参数无效：{field}={value}，必须为有限非负值")
            }
            Self::InvalidMeasurement { field, value } => {
                write!(f, "测量数值无效：{field}={value}，必须为有限数值")
            }
            Self::EmptyPhaseResponse => write!(f, "相位响应采样点为空，无法评估线性度"),
            Self::NonMonotonicFrequency { prev, current } => {
                write!(f, "归一化频率必须严格递增：前一点={prev}，当前点={current}")
            }
            Self::BufferOverflow {
                fill,
                added,
                capacity,
            } => {
                write!(
                    f,
                    "环形缓冲上溢：当前 {fill} 帧，写入 {added} 帧后超出容量 {capacity} 帧"
                )
            }
            Self::BufferUnderflow { fill, requested } => {
                write!(
                    f,
                    "环形缓冲下溢：当前可用 {fill} 帧，请求消费 {requested} 帧"
                )
            }
            Self::ArithmeticOverflow { context } => {
                write!(f, "算术计算溢出：{context}")
            }
            Self::TapCountMismatch { expected, actual } => {
                write!(f, "滤波器抽头长度不匹配：期望 {expected}，实际 {actual}")
            }
        }
    }
}

impl Error for AsrcError {}

#[derive(Debug, Clone, PartialEq)]
pub struct AsrcConfig {
    pub input_rate_hz: u32,
    pub output_rate_hz: u32,
    pub block_frames: usize,
    pub ring_capacity_frames: usize,
    pub low_watermark_frames: usize,
    pub target_fill_frames: usize,
    pub high_watermark_frames: usize,
    pub max_drift_ppm: f64,
    pub max_ratio_step_ppm: f64,
    pub loop_gain_kp: f64,
    pub filter_taps: usize,
    pub phase_mode: PhaseMode,
    pub max_phase_error_deg: f64,
    pub max_group_delay_ripple_samples: f64,
}

impl AsrcConfig {
    pub fn validate(&self) -> Result<(), AsrcError> {
        if self.input_rate_hz < 8_000 || self.input_rate_hz > 384_000 {
            return Err(AsrcError::InvalidSampleRate {
                field: "输入采样率",
                value: self.input_rate_hz,
            });
        }
        if self.output_rate_hz < 8_000 || self.output_rate_hz > 384_000 {
            return Err(AsrcError::InvalidSampleRate {
                field: "输出采样率",
                value: self.output_rate_hz,
            });
        }
        if self.block_frames == 0 {
            return Err(AsrcError::InvalidBlockFrames {
                value: self.block_frames,
            });
        }
        let required_min =
            self.block_frames
                .checked_mul(4)
                .ok_or(AsrcError::ArithmeticOverflow {
                    context: "最小缓冲容量计算",
                })?;
        if self.ring_capacity_frames < required_min {
            return Err(AsrcError::InvalidBufferCapacity {
                capacity: self.ring_capacity_frames,
                required_min,
            });
        }
        if self.low_watermark_frames == 0
            || self.low_watermark_frames >= self.target_fill_frames
            || self.target_fill_frames >= self.high_watermark_frames
            || self.high_watermark_frames >= self.ring_capacity_frames
        {
            return Err(AsrcError::InvalidTargetFill {
                low: self.low_watermark_frames,
                target: self.target_fill_frames,
                high: self.high_watermark_frames,
                capacity: self.ring_capacity_frames,
            });
        }
        if !self.max_drift_ppm.is_finite()
            || self.max_drift_ppm < 0.0
            || self.max_drift_ppm > 5_000.0
        {
            return Err(AsrcError::InvalidDriftLimit {
                value: self.max_drift_ppm,
            });
        }
        if !self.max_ratio_step_ppm.is_finite()
            || self.max_ratio_step_ppm <= 0.0
            || self.max_ratio_step_ppm > 500.0
        {
            return Err(AsrcError::InvalidRatioStepLimit {
                value: self.max_ratio_step_ppm,
            });
        }
        if !self.loop_gain_kp.is_finite() || self.loop_gain_kp <= 0.0 || self.loop_gain_kp > 2.0 {
            return Err(AsrcError::InvalidLoopGain {
                value: self.loop_gain_kp,
            });
        }
        let taps_valid = match self.phase_mode {
            PhaseMode::LinearOdd => self.filter_taps >= 3 && self.filter_taps % 2 == 1,
            PhaseMode::LinearEven => self.filter_taps >= 2 && self.filter_taps % 2 == 0,
            PhaseMode::MinimumPhase => self.filter_taps >= 2,
        };
        if !taps_valid {
            return Err(AsrcError::InvalidFilterTaps {
                value: self.filter_taps,
                mode: self.phase_mode,
            });
        }
        if !self.max_phase_error_deg.is_finite() || self.max_phase_error_deg < 0.0 {
            return Err(AsrcError::InvalidPhaseTolerance {
                field: "最大相位误差(度)",
                value: self.max_phase_error_deg,
            });
        }
        if !self.max_group_delay_ripple_samples.is_finite()
            || self.max_group_delay_ripple_samples < 0.0
        {
            return Err(AsrcError::InvalidPhaseTolerance {
                field: "最大群延迟纹波(样本)",
                value: self.max_group_delay_ripple_samples,
            });
        }
        Ok(())
    }

    pub fn nominal_ratio(&self) -> Result<f64, AsrcError> {
        self.validate()?;
        Ok(f64::from(self.input_rate_hz) / f64::from(self.output_rate_hz))
    }

    pub fn expected_group_delay_samples(&self) -> Result<f64, AsrcError> {
        self.validate()?;
        Ok((self.filter_taps as f64 - 1.0) * 0.5)
    }

    pub fn block_duration_ms(&self) -> Result<f64, AsrcError> {
        self.validate()?;
        Ok((self.block_frames as f64 / f64::from(self.output_rate_hz)) * 1_000.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScheduleStep {
    pub fill_frames: usize,
    pub zone: BufferZone,
    pub action: ScheduleAction,
    pub raw_drift_ppm: f64,
    pub clamped_drift_ppm: f64,
    pub effective_ratio: f64,
    pub input_frames_needed: usize,
    pub output_frames_planned: usize,
    pub underrun_count: u64,
    pub overrun_count: u64,
    pub digest_fnv64: u64,
}

#[derive(Debug, Clone)]
pub struct AsrcScheduler {
    config: AsrcConfig,
    fill_frames: usize,
    last_drift_ppm: f64,
    underrun_count: u64,
    overrun_count: u64,
    total_input_pushed: u64,
    total_output_popped: u64,
}

impl AsrcScheduler {
    pub fn new(config: AsrcConfig) -> Result<Self, AsrcError> {
        config.validate()?;
        let initial_fill = config.target_fill_frames;
        Ok(Self {
            config,
            fill_frames: initial_fill,
            last_drift_ppm: 0.0,
            underrun_count: 0,
            overrun_count: 0,
            total_input_pushed: 0,
            total_output_popped: 0,
        })
    }

    pub fn config(&self) -> &AsrcConfig {
        &self.config
    }

    pub fn fill_frames(&self) -> usize {
        self.fill_frames
    }

    pub fn fill_ratio(&self) -> f64 {
        self.fill_frames as f64 / self.config.ring_capacity_frames as f64
    }

    pub fn underrun_count(&self) -> u64 {
        self.underrun_count
    }

    pub fn overrun_count(&self) -> u64 {
        self.overrun_count
    }

    pub fn total_input_pushed(&self) -> u64 {
        self.total_input_pushed
    }

    pub fn total_output_popped(&self) -> u64 {
        self.total_output_popped
    }

    pub fn reset(&mut self) {
        self.fill_frames = self.config.target_fill_frames;
        self.last_drift_ppm = 0.0;
        self.underrun_count = 0;
        self.overrun_count = 0;
        self.total_input_pushed = 0;
        self.total_output_popped = 0;
    }

    pub fn classify_zone(&self, fill_frames: usize) -> BufferZone {
        let critical_low = self.config.low_watermark_frames / 2;
        let critical_high = self.config.high_watermark_frames.saturating_add(
            (self.config.ring_capacity_frames - self.config.high_watermark_frames) / 2,
        );
        if fill_frames <= critical_low {
            BufferZone::UnderrunRisk
        } else if fill_frames < self.config.low_watermark_frames {
            BufferZone::Low
        } else if fill_frames <= self.config.high_watermark_frames {
            BufferZone::Nominal
        } else if fill_frames < critical_high {
            BufferZone::High
        } else {
            BufferZone::OverrunRisk
        }
    }

    pub fn push_input_frames(&mut self, frames: usize) -> Result<usize, AsrcError> {
        let next = self
            .fill_frames
            .checked_add(frames)
            .ok_or(AsrcError::ArithmeticOverflow {
                context: "写入缓冲帧数累加",
            })?;
        if next > self.config.ring_capacity_frames {
            self.overrun_count = self.overrun_count.saturating_add(1);
            return Err(AsrcError::BufferOverflow {
                fill: self.fill_frames,
                added: frames,
                capacity: self.config.ring_capacity_frames,
            });
        }
        self.fill_frames = next;
        self.total_input_pushed = self.total_input_pushed.saturating_add(frames as u64);
        Ok(self.fill_frames)
    }

    pub fn pop_output_frames(
        &mut self,
        input_consumed: usize,
        output_frames: usize,
    ) -> Result<usize, AsrcError> {
        if input_consumed > self.fill_frames {
            self.underrun_count = self.underrun_count.saturating_add(1);
            return Err(AsrcError::BufferUnderflow {
                fill: self.fill_frames,
                requested: input_consumed,
            });
        }
        self.fill_frames -= input_consumed;
        self.total_output_popped = self
            .total_output_popped
            .saturating_add(output_frames as u64);
        Ok(self.fill_frames)
    }

    pub fn plan_block(&mut self, output_frames_planned: usize) -> Result<ScheduleStep, AsrcError> {
        if output_frames_planned == 0 {
            return Err(AsrcError::InvalidBlockFrames {
                value: output_frames_planned,
            });
        }
        let nominal = f64::from(self.config.input_rate_hz) / f64::from(self.config.output_rate_hz);
        let fill_error = self.fill_frames as f64 - self.config.target_fill_frames as f64;
        let norm_error = fill_error / self.config.ring_capacity_frames as f64;
        let raw_drift_ppm = norm_error * self.config.loop_gain_kp * self.config.max_drift_ppm;
        let delta = (raw_drift_ppm - self.last_drift_ppm).clamp(
            -self.config.max_ratio_step_ppm,
            self.config.max_ratio_step_ppm,
        );
        let clamped_drift_ppm = (self.last_drift_ppm + delta)
            .clamp(-self.config.max_drift_ppm, self.config.max_drift_ppm);
        self.last_drift_ppm = clamped_drift_ppm;

        let effective_ratio = nominal * (1.0 + clamped_drift_ppm * 1e-6);
        let input_frames_needed = (output_frames_planned as f64 * effective_ratio)
            .round()
            .max(1.0) as usize;
        let zone = self.classify_zone(self.fill_frames);
        let action = match zone {
            BufferZone::UnderrunRisk => ScheduleAction::RefillWait,
            BufferZone::Low => ScheduleAction::SlowDown,
            BufferZone::Nominal => ScheduleAction::Hold,
            BufferZone::High => ScheduleAction::CatchUp,
            BufferZone::OverrunRisk => ScheduleAction::DrainTrim,
        };

        let digest_fnv64 = digest_step(
            self.fill_frames,
            zone,
            action,
            clamped_drift_ppm,
            input_frames_needed,
            output_frames_planned,
        );

        Ok(ScheduleStep {
            fill_frames: self.fill_frames,
            zone,
            action,
            raw_drift_ppm,
            clamped_drift_ppm,
            effective_ratio,
            input_frames_needed,
            output_frames_planned,
            underrun_count: self.underrun_count,
            overrun_count: self.overrun_count,
            digest_fnv64,
        })
    }

    pub fn schedule_timeline(
        &mut self,
        input_pushes: &[usize],
        output_blocks: &[usize],
    ) -> Result<Vec<ScheduleStep>, AsrcError> {
        let steps_len = input_pushes.len().min(output_blocks.len());
        let mut results = Vec::with_capacity(steps_len);
        for idx in 0..steps_len {
            let _ = self.push_input_frames(input_pushes[idx])?;
            let step = self.plan_block(output_blocks[idx])?;
            let consume = step.input_frames_needed.min(self.fill_frames);
            if step.input_frames_needed > self.fill_frames {
                self.underrun_count = self.underrun_count.saturating_add(1);
            }
            let _ = self.pop_output_frames(consume, step.output_frames_planned)?;
            let mut recorded = step;
            recorded.underrun_count = self.underrun_count;
            recorded.overrun_count = self.overrun_count;
            results.push(recorded);
        }
        Ok(results)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhasePoint {
    pub freq_norm: f64,
    pub phase_rad: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseLinearityReport {
    pub point_count: usize,
    pub expected_group_delay_samples: f64,
    pub mean_group_delay_samples: f64,
    pub max_phase_error_deg: f64,
    pub max_group_delay_ripple_samples: f64,
    pub fir_symmetric: Option<bool>,
    pub is_linear_phase: bool,
    pub band_summary: BTreeMap<String, f64>,
    pub digest_fnv64: u64,
}

pub fn verify_fir_symmetry(taps: &[f64], tolerance: f64) -> Result<bool, AsrcError> {
    if !tolerance.is_finite() || tolerance < 0.0 {
        return Err(AsrcError::InvalidPhaseTolerance {
            field: "对称容差",
            value: tolerance,
        });
    }
    if taps.len() < 2 {
        return Err(AsrcError::InvalidFilterTaps {
            value: taps.len(),
            mode: PhaseMode::LinearOdd,
        });
    }
    for &tap in taps {
        if !tap.is_finite() {
            return Err(AsrcError::InvalidMeasurement {
                field: "滤波器抽头",
                value: tap,
            });
        }
    }
    let half = taps.len() / 2;
    let last = taps.len() - 1;
    for i in 0..half {
        if (taps[i] - taps[last - i]).abs() > tolerance {
            return Ok(false);
        }
    }
    Ok(true)
}

pub fn evaluate_phase_linearity(
    config: &AsrcConfig,
    points: &[PhasePoint],
    fir_taps: Option<&[f64]>,
) -> Result<PhaseLinearityReport, AsrcError> {
    config.validate()?;
    if points.is_empty() {
        return Err(AsrcError::EmptyPhaseResponse);
    }

    let expected_delay = config.expected_group_delay_samples()?;
    let mut prev_freq: Option<f64> = None;
    let mut max_phase_err_deg = 0.0_f64;
    let mut max_delay_ripple = 0.0_f64;
    let mut delay_sum = 0.0_f64;
    let mut delay_count = 0_usize;

    for (idx, pt) in points.iter().enumerate() {
        if !pt.freq_norm.is_finite() || pt.freq_norm < 0.0 || pt.freq_norm > 1.0 {
            return Err(AsrcError::InvalidMeasurement {
                field: "归一化频率",
                value: pt.freq_norm,
            });
        }
        if !pt.phase_rad.is_finite() {
            return Err(AsrcError::InvalidMeasurement {
                field: "相位(弧度)",
                value: pt.phase_rad,
            });
        }
        if let Some(prev) = prev_freq
            && pt.freq_norm <= prev
        {
            return Err(AsrcError::NonMonotonicFrequency {
                prev,
                current: pt.freq_norm,
            });
        }
        let ideal_phase = -std::f64::consts::PI * pt.freq_norm * expected_delay;
        let phase_err_deg = (pt.phase_rad - ideal_phase).abs().to_degrees();
        if phase_err_deg > max_phase_err_deg {
            max_phase_err_deg = phase_err_deg;
        }
        if idx > 0 {
            let prev = points[idx - 1];
            let df = (pt.freq_norm - prev.freq_norm) * std::f64::consts::PI;
            let dp = pt.phase_rad - prev.phase_rad;
            let local_delay = -dp / df;
            delay_sum += local_delay;
            delay_count += 1;
            let ripple = (local_delay - expected_delay).abs();
            if ripple > max_delay_ripple {
                max_delay_ripple = ripple;
            }
        }
        prev_freq = Some(pt.freq_norm);
    }

    let mean_delay = if delay_count > 0 {
        delay_sum / delay_count as f64
    } else {
        expected_delay
    };

    let fir_symmetric = match fir_taps {
        Some(taps) => {
            if taps.len() != config.filter_taps {
                return Err(AsrcError::TapCountMismatch {
                    expected: config.filter_taps,
                    actual: taps.len(),
                });
            }
            Some(verify_fir_symmetry(taps, 1e-6)?)
        }
        None => None,
    };

    let symmetry_ok = match config.phase_mode {
        PhaseMode::LinearOdd | PhaseMode::LinearEven => fir_symmetric.unwrap_or(true),
        PhaseMode::MinimumPhase => false,
    };
    let is_linear_phase = symmetry_ok
        && max_phase_err_deg <= config.max_phase_error_deg
        && max_delay_ripple <= config.max_group_delay_ripple_samples;

    let mut band_summary = BTreeMap::new();
    band_summary.insert("期望群延迟(样本)".to_string(), expected_delay);
    band_summary.insert("平均群延迟(样本)".to_string(), mean_delay);
    band_summary.insert("最大相位误差(度)".to_string(), max_phase_err_deg);
    band_summary.insert("最大群延迟纹波(样本)".to_string(), max_delay_ripple);

    let digest_fnv64 = digest_phase(
        points.len(),
        expected_delay,
        mean_delay,
        max_phase_err_deg,
        max_delay_ripple,
        is_linear_phase,
    );

    Ok(PhaseLinearityReport {
        point_count: points.len(),
        expected_group_delay_samples: expected_delay,
        mean_group_delay_samples: mean_delay,
        max_phase_error_deg: max_phase_err_deg,
        max_group_delay_ripple_samples: max_delay_ripple,
        fir_symmetric,
        is_linear_phase,
        band_summary,
        digest_fnv64,
    })
}

fn fnv1a_u64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}

fn digest_step(
    fill_frames: usize,
    zone: BufferZone,
    action: ScheduleAction,
    clamped_drift_ppm: f64,
    input_frames_needed: usize,
    output_frames_planned: usize,
) -> u64 {
    let mut buf = Vec::with_capacity(48);
    buf.extend_from_slice(&(fill_frames as u64).to_le_bytes());
    buf.push(zone as u8);
    buf.push(action as u8);
    buf.extend_from_slice(&clamped_drift_ppm.to_bits().to_le_bytes());
    buf.extend_from_slice(&(input_frames_needed as u64).to_le_bytes());
    buf.extend_from_slice(&(output_frames_planned as u64).to_le_bytes());
    fnv1a_u64(&buf)
}

fn digest_phase(
    point_count: usize,
    expected_delay: f64,
    mean_delay: f64,
    max_phase_err_deg: f64,
    max_delay_ripple: f64,
    is_linear_phase: bool,
) -> u64 {
    let mut buf = Vec::with_capacity(48);
    buf.extend_from_slice(&(point_count as u64).to_le_bytes());
    buf.extend_from_slice(&expected_delay.to_bits().to_le_bytes());
    buf.extend_from_slice(&mean_delay.to_bits().to_le_bytes());
    buf.extend_from_slice(&max_phase_err_deg.to_bits().to_le_bytes());
    buf.extend_from_slice(&max_delay_ripple.to_bits().to_le_bytes());
    buf.push(u8::from(is_linear_phase));
    fnv1a_u64(&buf)
}

#[cfg(test)]
mod tests;
