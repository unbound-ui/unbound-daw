use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MAX_BLOCK_FRAMES: usize = 16_384;
const MIN_DAMPING_RATIO: f64 = 0.1;
const MAX_DAMPING_RATIO: f64 = 4.0;
const MAX_ALLOWED_PPM_OFFSET: f64 = 5_000.0;
const PPM_PER_UNIT: f64 = 1_000_000.0;
const MAX_CONTROL_BW_RATIO: f64 = 0.15;
const OUT_OF_RANGE_LOCK_MULTIPLIER: f64 = 4.0;

#[derive(Debug, Clone, PartialEq)]
pub enum ClockDriftPllError {
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidBlockFrames {
        block_frames: usize,
    },
    InvalidTargetBufferFrames {
        target_frames: f64,
        capacity_frames: usize,
    },
    InvalidBandwidth {
        bandwidth_hz: f64,
    },
    InvalidDampingRatio {
        damping_ratio: f64,
    },
    InvalidMaxPpmOffset {
        max_ppm: f64,
    },
    InvalidLockThreshold {
        field_name: &'static str,
        value: f64,
    },
    InvalidLockConfirmBlocks {
        confirm_blocks: u32,
    },
    InvalidPhaseError {
        phase_error_frames: f64,
    },
    InvalidBufferLevel {
        fill_frames: f64,
    },
    InvalidRatioInput {
        ratio: f64,
    },
    InvalidDriftInput {
        drift_ppm: f64,
    },
    InvalidSimulationBlocks {
        blocks: usize,
    },
}

impl fmt::Display for ClockDriftPllError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效（当前 {} Hz），必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
                    sample_rate_hz
                )
            }
            Self::InvalidBlockFrames { block_frames } => {
                write!(
                    f,
                    "缓冲块帧数无效（当前 {} 帧），必须大于 0 且不超过 16384 帧",
                    block_frames
                )
            }
            Self::InvalidTargetBufferFrames {
                target_frames,
                capacity_frames,
            } => {
                write!(
                    f,
                    "目标缓冲水位无效（目标 {} 帧，容量 {} 帧），必须为有限正数且小于缓冲容量",
                    target_frames, capacity_frames
                )
            }
            Self::InvalidBandwidth { bandwidth_hz } => {
                write!(
                    f,
                    "环路自然频率无效（当前 {} Hz），必须为有限正数且低于控制采样率安全上限",
                    bandwidth_hz
                )
            }
            Self::InvalidDampingRatio { damping_ratio } => {
                write!(
                    f,
                    "阻尼比无效（当前 {}），必须为有限正数且位于 0.1 至 4.0 之间",
                    damping_ratio
                )
            }
            Self::InvalidMaxPpmOffset { max_ppm } => {
                write!(
                    f,
                    "最大频率补偿范围无效（当前 {} ppm），必须为有限正数且不超过 5000 ppm",
                    max_ppm
                )
            }
            Self::InvalidLockThreshold { field_name, value } => {
                write!(
                    f,
                    "锁定判定阈值无效（字段 {}，当前 {}），必须为有限正数",
                    field_name, value
                )
            }
            Self::InvalidLockConfirmBlocks { confirm_blocks } => {
                write!(f, "锁定确认块数无效（当前 {}），必须大于 0", confirm_blocks)
            }
            Self::InvalidPhaseError { phase_error_frames } => {
                write!(
                    f,
                    "相位误差输入无效（当前 {} 帧），必须为有限数值",
                    phase_error_frames
                )
            }
            Self::InvalidBufferLevel { fill_frames } => {
                write!(
                    f,
                    "缓冲填充水位无效（当前 {} 帧），必须为有限数值",
                    fill_frames
                )
            }
            Self::InvalidRatioInput { ratio } => {
                write!(f, "重采样比率无效（当前 {}），必须为有限正数", ratio)
            }
            Self::InvalidDriftInput { drift_ppm } => {
                write!(
                    f,
                    "仿真时钟漂移无效（当前 {} ppm），必须为有限数值",
                    drift_ppm
                )
            }
            Self::InvalidSimulationBlocks { blocks } => {
                write!(f, "仿真块数无效（当前 {}），必须大于 0", blocks)
            }
        }
    }
}

impl Error for ClockDriftPllError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockState {
    Acquiring,
    Locked,
    Holdover,
    UnlockedOutOfRange,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PllConfig {
    pub sample_rate_hz: f64,
    pub block_frames: usize,
    pub buffer_capacity_frames: usize,
    pub target_buffer_frames: f64,
    pub natural_frequency_hz: f64,
    pub damping_ratio: f64,
    pub max_ppm_offset: f64,
    pub lock_phase_threshold_frames: f64,
    pub lock_freq_threshold_ppm: f64,
    pub lock_confirm_blocks: u32,
}

impl PllConfig {
    pub fn default_48k() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            block_frames: 256,
            buffer_capacity_frames: 4_096,
            target_buffer_frames: 1_024.0,
            natural_frequency_hz: 0.5,
            damping_ratio: std::f64::consts::FRAC_1_SQRT_2,
            max_ppm_offset: 1_000.0,
            lock_phase_threshold_frames: 4.0,
            lock_freq_threshold_ppm: 5.0,
            lock_confirm_blocks: 16,
        }
    }

    pub fn block_period_sec(&self) -> Result<f64, ClockDriftPllError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ClockDriftPllError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.block_frames == 0 || self.block_frames > MAX_BLOCK_FRAMES {
            return Err(ClockDriftPllError::InvalidBlockFrames {
                block_frames: self.block_frames,
            });
        }
        Ok((self.block_frames as f64) / self.sample_rate_hz)
    }

    pub fn validate(&self) -> Result<(), ClockDriftPllError> {
        let dt_sec = self.block_period_sec()?;
        if self.buffer_capacity_frames == 0
            || !self.target_buffer_frames.is_finite()
            || self.target_buffer_frames <= 0.0
            || self.target_buffer_frames >= self.buffer_capacity_frames as f64
        {
            return Err(ClockDriftPllError::InvalidTargetBufferFrames {
                target_frames: self.target_buffer_frames,
                capacity_frames: self.buffer_capacity_frames,
            });
        }
        let max_bandwidth_hz = MAX_CONTROL_BW_RATIO / dt_sec;
        if !self.natural_frequency_hz.is_finite()
            || self.natural_frequency_hz <= 0.0
            || self.natural_frequency_hz > max_bandwidth_hz
        {
            return Err(ClockDriftPllError::InvalidBandwidth {
                bandwidth_hz: self.natural_frequency_hz,
            });
        }
        if !self.damping_ratio.is_finite()
            || self.damping_ratio < MIN_DAMPING_RATIO
            || self.damping_ratio > MAX_DAMPING_RATIO
        {
            return Err(ClockDriftPllError::InvalidDampingRatio {
                damping_ratio: self.damping_ratio,
            });
        }
        if !self.max_ppm_offset.is_finite()
            || self.max_ppm_offset <= 0.0
            || self.max_ppm_offset > MAX_ALLOWED_PPM_OFFSET
        {
            return Err(ClockDriftPllError::InvalidMaxPpmOffset {
                max_ppm: self.max_ppm_offset,
            });
        }
        if !self.lock_phase_threshold_frames.is_finite() || self.lock_phase_threshold_frames <= 0.0
        {
            return Err(ClockDriftPllError::InvalidLockThreshold {
                field_name: "lock_phase_threshold_frames",
                value: self.lock_phase_threshold_frames,
            });
        }
        if !self.lock_freq_threshold_ppm.is_finite() || self.lock_freq_threshold_ppm <= 0.0 {
            return Err(ClockDriftPllError::InvalidLockThreshold {
                field_name: "lock_freq_threshold_ppm",
                value: self.lock_freq_threshold_ppm,
            });
        }
        if self.lock_confirm_blocks == 0 {
            return Err(ClockDriftPllError::InvalidLockConfirmBlocks {
                confirm_blocks: self.lock_confirm_blocks,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllLoopGains {
    pub kp: f64,
    pub ki: f64,
    pub dt_sec: f64,
    pub omega_n: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllStepOutput {
    pub phase_error_frames: f64,
    pub frequency_offset_ppm: f64,
    pub resample_ratio: f64,
    pub lock_state: LockState,
    pub integrator_saturated: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SecondOrderClockPll {
    config: PllConfig,
    gains: PllLoopGains,
    max_ratio_offset: f64,
    integrator_ratio: f64,
    last_ratio: f64,
    last_ppm: f64,
    last_phase_error_frames: f64,
    lock_state: LockState,
    stable_blocks: u32,
    total_steps: u64,
    max_abs_phase_error_frames: f64,
}

impl SecondOrderClockPll {
    pub fn new(config: PllConfig) -> Result<Self, ClockDriftPllError> {
        config.validate()?;
        let dt_sec = config.block_period_sec()?;
        let omega_n = 2.0 * PI * config.natural_frequency_hz;
        let kp = 2.0 * config.damping_ratio * omega_n;
        let ki = omega_n * omega_n;
        let max_ratio_offset = config.max_ppm_offset / PPM_PER_UNIT;
        Ok(Self {
            config,
            gains: PllLoopGains {
                kp,
                ki,
                dt_sec,
                omega_n,
            },
            max_ratio_offset,
            integrator_ratio: 0.0,
            last_ratio: 1.0,
            last_ppm: 0.0,
            last_phase_error_frames: 0.0,
            lock_state: LockState::Acquiring,
            stable_blocks: 0,
            total_steps: 0,
            max_abs_phase_error_frames: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.integrator_ratio = 0.0;
        self.last_ratio = 1.0;
        self.last_ppm = 0.0;
        self.last_phase_error_frames = 0.0;
        self.lock_state = LockState::Acquiring;
        self.stable_blocks = 0;
        self.total_steps = 0;
        self.max_abs_phase_error_frames = 0.0;
    }

    pub fn enter_holdover(&mut self) {
        self.lock_state = LockState::Holdover;
        self.stable_blocks = 0;
    }

    pub fn update_from_buffer_level(
        &mut self,
        current_fill_frames: f64,
    ) -> Result<PllStepOutput, ClockDriftPllError> {
        if !current_fill_frames.is_finite() {
            return Err(ClockDriftPllError::InvalidBufferLevel {
                fill_frames: current_fill_frames,
            });
        }
        let phase_error_frames = current_fill_frames - self.config.target_buffer_frames;
        self.update_from_phase_error(phase_error_frames)
    }

    pub fn update_from_phase_error(
        &mut self,
        phase_error_frames: f64,
    ) -> Result<PllStepOutput, ClockDriftPllError> {
        if !phase_error_frames.is_finite() {
            return Err(ClockDriftPllError::InvalidPhaseError { phase_error_frames });
        }

        let phase_error_sec = phase_error_frames / self.config.sample_rate_hz;
        let next_integrator_raw =
            self.integrator_ratio + self.gains.ki * phase_error_sec * self.gains.dt_sec;
        let integrator_saturated = next_integrator_raw.abs() > self.max_ratio_offset;
        self.integrator_ratio =
            next_integrator_raw.clamp(-self.max_ratio_offset, self.max_ratio_offset);

        let proportional_ratio = self.gains.kp * phase_error_sec;
        let control_ratio_raw = proportional_ratio + self.integrator_ratio;
        let control_ratio = control_ratio_raw.clamp(-self.max_ratio_offset, self.max_ratio_offset);
        let control_saturated = control_ratio_raw.abs() > self.max_ratio_offset;

        let frequency_offset_ppm = control_ratio * PPM_PER_UNIT;
        let resample_ratio = 1.0 + control_ratio;
        let abs_phase_err = phase_error_frames.abs();
        let ppm_delta = (frequency_offset_ppm - self.last_ppm).abs();

        if abs_phase_err > self.max_abs_phase_error_frames {
            self.max_abs_phase_error_frames = abs_phase_err;
        }

        let out_of_range = control_saturated
            && abs_phase_err
                > self.config.lock_phase_threshold_frames * OUT_OF_RANGE_LOCK_MULTIPLIER;

        if out_of_range {
            self.lock_state = LockState::UnlockedOutOfRange;
            self.stable_blocks = 0;
        } else if abs_phase_err <= self.config.lock_phase_threshold_frames
            && ppm_delta <= self.config.lock_freq_threshold_ppm
        {
            self.stable_blocks = self.stable_blocks.saturating_add(1);
            if self.stable_blocks >= self.config.lock_confirm_blocks {
                self.lock_state = LockState::Locked;
            } else {
                self.lock_state = LockState::Acquiring;
            }
        } else {
            self.stable_blocks = 0;
            self.lock_state = LockState::Acquiring;
        }

        self.last_ratio = resample_ratio;
        self.last_ppm = frequency_offset_ppm;
        self.last_phase_error_frames = phase_error_frames;
        self.total_steps = self.total_steps.saturating_add(1);

        Ok(PllStepOutput {
            phase_error_frames,
            frequency_offset_ppm,
            resample_ratio,
            lock_state: self.lock_state,
            integrator_saturated: integrator_saturated || control_saturated,
        })
    }

    pub fn step_nco_phase(
        phase_accumulator: f64,
        resample_ratio: f64,
    ) -> Result<(f64, u64), ClockDriftPllError> {
        if !phase_accumulator.is_finite() || phase_accumulator < 0.0 {
            return Err(ClockDriftPllError::InvalidPhaseError {
                phase_error_frames: phase_accumulator,
            });
        }
        if !resample_ratio.is_finite() || resample_ratio <= 0.0 {
            return Err(ClockDriftPllError::InvalidRatioInput {
                ratio: resample_ratio,
            });
        }
        let next = phase_accumulator + resample_ratio;
        let advance = next.floor() as u64;
        let frac = next - next.floor();
        Ok((frac, advance))
    }

    pub fn current_ratio(&self) -> f64 {
        self.last_ratio
    }

    pub fn current_ppm(&self) -> f64 {
        self.last_ppm
    }

    pub fn last_phase_error_frames(&self) -> f64 {
        self.last_phase_error_frames
    }

    pub fn lock_state(&self) -> LockState {
        self.lock_state
    }

    pub fn gains(&self) -> PllLoopGains {
        self.gains
    }

    pub fn total_steps(&self) -> u64 {
        self.total_steps
    }

    pub fn max_abs_phase_error_frames(&self) -> f64 {
        self.max_abs_phase_error_frames
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DriftSimulationSummary {
    pub final_ppm: f64,
    pub ppm_error_abs: f64,
    pub final_phase_error_frames: f64,
    pub max_abs_phase_error_frames: f64,
    pub settled_block: Option<usize>,
    pub final_lock_state: LockState,
}

pub fn simulate_constant_drift(
    config: PllConfig,
    true_drift_ppm: f64,
    initial_offset_frames: f64,
    blocks: usize,
) -> Result<DriftSimulationSummary, ClockDriftPllError> {
    if !true_drift_ppm.is_finite() {
        return Err(ClockDriftPllError::InvalidDriftInput {
            drift_ppm: true_drift_ppm,
        });
    }
    if !initial_offset_frames.is_finite() {
        return Err(ClockDriftPllError::InvalidPhaseError {
            phase_error_frames: initial_offset_frames,
        });
    }
    if blocks == 0 {
        return Err(ClockDriftPllError::InvalidSimulationBlocks { blocks });
    }

    let block_frames = config.block_frames as f64;
    let target = config.target_buffer_frames;
    let mut pll = SecondOrderClockPll::new(config)?;
    let mut fill_frames = target + initial_offset_frames;
    let mut settled_block = None;
    let mut last_output = PllStepOutput {
        phase_error_frames: initial_offset_frames,
        frequency_offset_ppm: 0.0,
        resample_ratio: 1.0,
        lock_state: LockState::Acquiring,
        integrator_saturated: false,
    };

    for idx in 0..blocks {
        last_output = pll.update_from_buffer_level(fill_frames)?;
        if settled_block.is_none() && last_output.lock_state == LockState::Locked {
            settled_block = Some(idx);
        }
        let residual_ppm = true_drift_ppm - last_output.frequency_offset_ppm;
        fill_frames += (residual_ppm / PPM_PER_UNIT) * block_frames;
    }

    Ok(DriftSimulationSummary {
        final_ppm: last_output.frequency_offset_ppm,
        ppm_error_abs: (last_output.frequency_offset_ppm - true_drift_ppm).abs(),
        final_phase_error_frames: last_output.phase_error_frames,
        max_abs_phase_error_frames: pll.max_abs_phase_error_frames(),
        settled_block,
        final_lock_state: last_output.lock_state,
    })
}

#[cfg(test)]
mod tests;
