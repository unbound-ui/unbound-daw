use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_MAX_RATIO_PPM: f64 = 500.0;
const ABSOLUTE_RATIO_LIMIT_PPM: f64 = 500.0;
const PPM_SCALE: f64 = 1_000_000.0;

#[derive(Debug, Clone, PartialEq)]
pub enum ClockDriftError {
    InvalidSampleRate {
        rate_hz: f64,
    },
    InvalidBufferCapacity {
        capacity_frames: usize,
    },
    InvalidWatermarks {
        underrun_frames: f64,
        target_frames: f64,
        overflow_frames: f64,
        capacity_frames: usize,
    },
    InvalidPiGains {
        kp_ppm_per_frame: f64,
        ki_ppm_per_frame_sec: f64,
        anti_windup_gain: f64,
    },
    InvalidIntegralBounds {
        min_ppm: f64,
        max_ppm: f64,
    },
    InvalidRatioClamp {
        max_ratio_ppm: f64,
    },
    InvalidSlewRate {
        max_slew_ppm_per_sec: f64,
    },
    InvalidSmoothingAlpha {
        name: String,
        alpha: f64,
    },
    InvalidLockParameters {
        lock_band_frames: f64,
        lock_drift_jitter_ppm: f64,
        lock_confirm_cycles: u32,
        recovery_hold_cycles: u32,
    },
    InvalidMeasurementWindow {
        master_frames: f64,
        device_frames: f64,
        dt_sec: f64,
    },
    EmptyDeviceId,
    DuplicateDeviceId {
        device_id: String,
    },
    MissingMasterClock,
    MultipleMasterClocks {
        existing_master: String,
        candidate_master: String,
    },
    UnknownDeviceId {
        device_id: String,
    },
    InvalidResampleRatio {
        ratio: f64,
    },
    InsufficientInterpolationSamples {
        provided: usize,
        required: usize,
    },
}

impl fmt::Display for ClockDriftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "采样率非法：{} Hz，必须为有限正数", rate_hz)
            }
            Self::InvalidBufferCapacity { capacity_frames } => {
                write!(
                    f,
                    "环形缓冲容量非法：{} 帧，至少需要 16 帧",
                    capacity_frames
                )
            }
            Self::InvalidWatermarks {
                underrun_frames,
                target_frames,
                overflow_frames,
                capacity_frames,
            } => write!(
                f,
                "缓冲水位阈值非法：欠载阈值 {}、目标水位 {}、溢出阈值 {} 与容量 {} 不满足严格递增约束",
                underrun_frames, target_frames, overflow_frames, capacity_frames
            ),
            Self::InvalidPiGains {
                kp_ppm_per_frame,
                ki_ppm_per_frame_sec,
                anti_windup_gain,
            } => write!(
                f,
                "比例积分伺服参数非法：比例增益 {}、积分增益 {} 或抗饱和增益 {} 必须为非负有限值",
                kp_ppm_per_frame, ki_ppm_per_frame_sec, anti_windup_gain
            ),
            Self::InvalidIntegralBounds { min_ppm, max_ppm } => write!(
                f,
                "积分限幅范围非法：下限 {} PPM 不得大于上限 {} PPM 且须为有限值",
                min_ppm, max_ppm
            ),
            Self::InvalidRatioClamp { max_ratio_ppm } => write!(
                f,
                "重采样率钳位上限非法：{} PPM，允许范围为 (0, 500] PPM",
                max_ratio_ppm
            ),
            Self::InvalidSlewRate {
                max_slew_ppm_per_sec,
            } => write!(
                f,
                "重采样率平滑斜率上限非法：{} PPM/秒，必须为有限正数",
                max_slew_ppm_per_sec
            ),
            Self::InvalidSmoothingAlpha { name, alpha } => write!(
                f,
                "平滑系数 {} 非法：{}，必须位于 (0, 1] 区间内",
                name, alpha
            ),
            Self::InvalidLockParameters {
                lock_band_frames,
                lock_drift_jitter_ppm,
                lock_confirm_cycles,
                recovery_hold_cycles,
            } => write!(
                f,
                "状态机锁定参数非法：锁定误差带 {} 帧、漂移抖动阈值 {} PPM、确认周期 {}、恢复保持周期 {}",
                lock_band_frames, lock_drift_jitter_ppm, lock_confirm_cycles, recovery_hold_cycles
            ),
            Self::InvalidMeasurementWindow {
                master_frames,
                device_frames,
                dt_sec,
            } => write!(
                f,
                "时钟漂移测量窗口非法：主时钟帧数 {}、设备帧数 {}、时间间隔 {} 秒必须为有限正数",
                master_frames, device_frames, dt_sec
            ),
            Self::EmptyDeviceId => write!(f, "音频设备标识不能为空"),
            Self::DuplicateDeviceId { device_id } => {
                write!(f, "音频设备标识重复：{}", device_id)
            }
            Self::MissingMasterClock => write!(f, "聚合音频设备缺少主时钟参考设备"),
            Self::MultipleMasterClocks {
                existing_master,
                candidate_master,
            } => write!(
                f,
                "聚合音频设备仅允许一个主时钟，已存在 {}，无法再将 {} 设为主时钟",
                existing_master, candidate_master
            ),
            Self::UnknownDeviceId { device_id } => {
                write!(f, "未找到指定的音频设备：{}", device_id)
            }
            Self::InvalidResampleRatio { ratio } => {
                write!(f, "重采样比值非法：{}，必须为有限正数", ratio)
            }
            Self::InsufficientInterpolationSamples { provided, required } => write!(
                f,
                "分数延迟插值样本不足：当前仅提供 {} 个样本，至少需要 {} 个样本",
                provided, required
            ),
        }
    }
}

impl std::error::Error for ClockDriftError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockRole {
    Master,
    SlaveInput,
    SlaveOutput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum InterpolationKernel {
    CubicHermite,
    Lagrange4,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockLockState {
    Acquiring,
    Tracking,
    Locked,
    EmergencyReset,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetReason {
    BufferOverflow,
    BufferUnderrun,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RingBufferConfig {
    pub capacity_frames: usize,
    pub target_fill_frames: f64,
    pub underrun_threshold_frames: f64,
    pub overflow_threshold_frames: f64,
}

impl RingBufferConfig {
    pub fn default_standard() -> Self {
        Self {
            capacity_frames: 2048,
            target_fill_frames: 1024.0,
            underrun_threshold_frames: 128.0,
            overflow_threshold_frames: 1920.0,
        }
    }

    pub fn validate(&self) -> Result<(), ClockDriftError> {
        if self.capacity_frames < 16 {
            return Err(ClockDriftError::InvalidBufferCapacity {
                capacity_frames: self.capacity_frames,
            });
        }
        let cap = self.capacity_frames as f64;
        let finite = self.underrun_threshold_frames.is_finite()
            && self.target_fill_frames.is_finite()
            && self.overflow_threshold_frames.is_finite();
        if !finite
            || self.underrun_threshold_frames < 0.0
            || self.underrun_threshold_frames >= self.target_fill_frames
            || self.target_fill_frames >= self.overflow_threshold_frames
            || self.overflow_threshold_frames > cap
        {
            return Err(ClockDriftError::InvalidWatermarks {
                underrun_frames: self.underrun_threshold_frames,
                target_frames: self.target_fill_frames,
                overflow_frames: self.overflow_threshold_frames,
                capacity_frames: self.capacity_frames,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PiServoConfig {
    pub kp_ppm_per_frame: f64,
    pub ki_ppm_per_frame_sec: f64,
    pub anti_windup_gain: f64,
    pub integral_min_ppm: f64,
    pub integral_max_ppm: f64,
}

impl PiServoConfig {
    pub fn default_standard() -> Self {
        Self {
            kp_ppm_per_frame: 30.0,
            ki_ppm_per_frame_sec: 12.0,
            anti_windup_gain: 0.8,
            integral_min_ppm: -DEFAULT_MAX_RATIO_PPM,
            integral_max_ppm: DEFAULT_MAX_RATIO_PPM,
        }
    }

    pub fn validate(&self) -> Result<(), ClockDriftError> {
        if !self.kp_ppm_per_frame.is_finite()
            || !self.ki_ppm_per_frame_sec.is_finite()
            || !self.anti_windup_gain.is_finite()
            || self.kp_ppm_per_frame < 0.0
            || self.ki_ppm_per_frame_sec < 0.0
            || self.anti_windup_gain < 0.0
        {
            return Err(ClockDriftError::InvalidPiGains {
                kp_ppm_per_frame: self.kp_ppm_per_frame,
                ki_ppm_per_frame_sec: self.ki_ppm_per_frame_sec,
                anti_windup_gain: self.anti_windup_gain,
            });
        }
        if !self.integral_min_ppm.is_finite()
            || !self.integral_max_ppm.is_finite()
            || self.integral_min_ppm > self.integral_max_ppm
        {
            return Err(ClockDriftError::InvalidIntegralBounds {
                min_ppm: self.integral_min_ppm,
                max_ppm: self.integral_max_ppm,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClockDriftResamplerConfig {
    pub nominal_sample_rate_hz: f64,
    pub buffer: RingBufferConfig,
    pub servo: PiServoConfig,
    pub max_ratio_ppm: f64,
    pub max_slew_ppm_per_sec: f64,
    pub drift_ema_alpha: f64,
    pub ratio_smooth_alpha: f64,
    pub lock_error_band_frames: f64,
    pub lock_drift_jitter_ppm: f64,
    pub lock_confirm_cycles: u32,
    pub recovery_hold_cycles: u32,
    pub kernel: InterpolationKernel,
}

impl ClockDriftResamplerConfig {
    pub fn default_48k() -> Self {
        Self {
            nominal_sample_rate_hz: 48_000.0,
            buffer: RingBufferConfig::default_standard(),
            servo: PiServoConfig::default_standard(),
            max_ratio_ppm: DEFAULT_MAX_RATIO_PPM,
            max_slew_ppm_per_sec: 2500.0,
            drift_ema_alpha: 0.25,
            ratio_smooth_alpha: 0.35,
            lock_error_band_frames: 6.0,
            lock_drift_jitter_ppm: 5.0,
            lock_confirm_cycles: 8,
            recovery_hold_cycles: 3,
            kernel: InterpolationKernel::CubicHermite,
        }
    }

    pub fn validate(&self) -> Result<(), ClockDriftError> {
        if !self.nominal_sample_rate_hz.is_finite() || self.nominal_sample_rate_hz <= 0.0 {
            return Err(ClockDriftError::InvalidSampleRate {
                rate_hz: self.nominal_sample_rate_hz,
            });
        }
        self.buffer.validate()?;
        self.servo.validate()?;
        if !self.max_ratio_ppm.is_finite()
            || self.max_ratio_ppm <= 0.0
            || self.max_ratio_ppm > ABSOLUTE_RATIO_LIMIT_PPM
        {
            return Err(ClockDriftError::InvalidRatioClamp {
                max_ratio_ppm: self.max_ratio_ppm,
            });
        }
        if !self.max_slew_ppm_per_sec.is_finite() || self.max_slew_ppm_per_sec <= 0.0 {
            return Err(ClockDriftError::InvalidSlewRate {
                max_slew_ppm_per_sec: self.max_slew_ppm_per_sec,
            });
        }
        if !self.drift_ema_alpha.is_finite()
            || self.drift_ema_alpha <= 0.0
            || self.drift_ema_alpha > 1.0
        {
            return Err(ClockDriftError::InvalidSmoothingAlpha {
                name: String::from("漂移平滑系数"),
                alpha: self.drift_ema_alpha,
            });
        }
        if !self.ratio_smooth_alpha.is_finite()
            || self.ratio_smooth_alpha <= 0.0
            || self.ratio_smooth_alpha > 1.0
        {
            return Err(ClockDriftError::InvalidSmoothingAlpha {
                name: String::from("比值平滑系数"),
                alpha: self.ratio_smooth_alpha,
            });
        }
        if !self.lock_error_band_frames.is_finite()
            || self.lock_error_band_frames <= 0.0
            || !self.lock_drift_jitter_ppm.is_finite()
            || self.lock_drift_jitter_ppm <= 0.0
            || self.lock_confirm_cycles == 0
            || self.recovery_hold_cycles == 0
        {
            return Err(ClockDriftError::InvalidLockParameters {
                lock_band_frames: self.lock_error_band_frames,
                lock_drift_jitter_ppm: self.lock_drift_jitter_ppm,
                lock_confirm_cycles: self.lock_confirm_cycles,
                recovery_hold_cycles: self.recovery_hold_cycles,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CrystalDriftEstimator {
    ema_alpha: f64,
    estimated_ppm: f64,
    last_instant_ppm: f64,
    last_jitter_ppm: f64,
    observations: u64,
}

impl CrystalDriftEstimator {
    pub fn new(ema_alpha: f64) -> Result<Self, ClockDriftError> {
        if !ema_alpha.is_finite() || ema_alpha <= 0.0 || ema_alpha > 1.0 {
            return Err(ClockDriftError::InvalidSmoothingAlpha {
                name: String::from("晶振漂移平滑系数"),
                alpha: ema_alpha,
            });
        }
        Ok(Self {
            ema_alpha,
            estimated_ppm: 0.0,
            last_instant_ppm: 0.0,
            last_jitter_ppm: 0.0,
            observations: 0,
        })
    }

    pub fn observe(
        &mut self,
        master_frames: f64,
        device_frames: f64,
        dt_sec: f64,
    ) -> Result<f64, ClockDriftError> {
        if !master_frames.is_finite()
            || master_frames <= 0.0
            || !device_frames.is_finite()
            || device_frames <= 0.0
            || !dt_sec.is_finite()
            || dt_sec <= 0.0
        {
            return Err(ClockDriftError::InvalidMeasurementWindow {
                master_frames,
                device_frames,
                dt_sec,
            });
        }
        let instant_ppm = ((device_frames - master_frames) / master_frames) * PPM_SCALE;
        let clamped_instant = instant_ppm.clamp(-5000.0, 5000.0);
        if self.observations == 0 {
            self.estimated_ppm = clamped_instant;
            self.last_jitter_ppm = 0.0;
        } else {
            let prev = self.estimated_ppm;
            self.estimated_ppm = prev + self.ema_alpha * (clamped_instant - prev);
            self.last_jitter_ppm = (self.estimated_ppm - prev).abs();
        }
        self.last_instant_ppm = clamped_instant;
        self.observations = self.observations.saturating_add(1);
        Ok(self.estimated_ppm)
    }

    pub fn estimated_ppm(&self) -> f64 {
        self.estimated_ppm
    }

    pub fn last_instant_ppm(&self) -> f64 {
        self.last_instant_ppm
    }

    pub fn last_jitter_ppm(&self) -> f64 {
        self.last_jitter_ppm
    }

    pub fn observations(&self) -> u64 {
        self.observations
    }

    pub fn decay_after_reset(&mut self, retention: f64) {
        let factor = retention.clamp(0.0, 1.0);
        self.estimated_ppm *= factor;
        self.last_jitter_ppm = 0.0;
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PiServoStep {
    pub proportional_ppm: f64,
    pub integral_ppm: f64,
    pub unclamped_total_ppm: f64,
    pub clamped_total_ppm: f64,
    pub saturated: bool,
    pub anti_windup_engaged: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PiServoController {
    config: PiServoConfig,
    integral_ppm: f64,
    windup_clamp_events: u64,
}

impl PiServoController {
    pub fn new(config: PiServoConfig) -> Result<Self, ClockDriftError> {
        config.validate()?;
        Ok(Self {
            config,
            integral_ppm: 0.0,
            windup_clamp_events: 0,
        })
    }

    pub fn step(
        &mut self,
        fill_error_frames: f64,
        feedforward_ppm: f64,
        dt_sec: f64,
        output_limit_ppm: f64,
    ) -> PiServoStep {
        let proportional_ppm = self.config.kp_ppm_per_frame * fill_error_frames;
        let candidate_integral = (self.integral_ppm
            + self.config.ki_ppm_per_frame_sec * fill_error_frames * dt_sec)
            .clamp(self.config.integral_min_ppm, self.config.integral_max_ppm);
        let unclamped_total_ppm = feedforward_ppm + proportional_ppm + candidate_integral;
        let clamped_total_ppm = unclamped_total_ppm.clamp(-output_limit_ppm, output_limit_ppm);
        let saturation_diff = clamped_total_ppm - unclamped_total_ppm;
        let saturated = saturation_diff.abs() > 1e-12;
        let mut anti_windup_engaged = false;

        if saturated {
            let pushing_further = (unclamped_total_ppm > output_limit_ppm
                && fill_error_frames > 0.0)
                || (unclamped_total_ppm < -output_limit_ppm && fill_error_frames < 0.0);
            if pushing_further {
                let back_calc =
                    self.integral_ppm + self.config.anti_windup_gain * saturation_diff * dt_sec;
                self.integral_ppm =
                    back_calc.clamp(self.config.integral_min_ppm, self.config.integral_max_ppm);
                self.windup_clamp_events = self.windup_clamp_events.saturating_add(1);
                anti_windup_engaged = true;
            } else {
                self.integral_ppm = candidate_integral;
            }
        } else {
            self.integral_ppm = candidate_integral;
        }

        PiServoStep {
            proportional_ppm,
            integral_ppm: self.integral_ppm,
            unclamped_total_ppm,
            clamped_total_ppm,
            saturated,
            anti_windup_engaged,
        }
    }

    pub fn reset_integrator(&mut self) {
        self.integral_ppm = 0.0;
    }

    pub fn integral_ppm(&self) -> f64 {
        self.integral_ppm
    }

    pub fn windup_clamp_events(&self) -> u64 {
        self.windup_clamp_events
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FractionalDelayInterpolator {
    kernel: InterpolationKernel,
    fractional_phase: f64,
    history: [f64; 4],
    total_input_consumed: u64,
    total_output_produced: u64,
}

impl FractionalDelayInterpolator {
    pub fn new(kernel: InterpolationKernel) -> Self {
        Self {
            kernel,
            fractional_phase: 0.0,
            history: [0.0; 4],
            total_input_consumed: 0,
            total_output_produced: 0,
        }
    }

    pub fn kernel(&self) -> InterpolationKernel {
        self.kernel
    }

    pub fn set_kernel(&mut self, kernel: InterpolationKernel) {
        self.kernel = kernel;
    }

    pub fn fractional_phase(&self) -> f64 {
        self.fractional_phase
    }

    pub fn total_input_consumed(&self) -> u64 {
        self.total_input_consumed
    }

    pub fn total_output_produced(&self) -> u64 {
        self.total_output_produced
    }

    pub fn reset(&mut self) {
        self.fractional_phase = 0.0;
        self.history = [0.0; 4];
    }

    pub fn eval_four_point(kernel: InterpolationKernel, window: [f64; 4], frac: f64) -> f64 {
        let t = frac.clamp(0.0, 1.0);
        let y0 = window[0];
        let y1 = window[1];
        let y2 = window[2];
        let y3 = window[3];
        match kernel {
            InterpolationKernel::CubicHermite => {
                let c0 = y1;
                let c1 = 0.5 * (y2 - y0);
                let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
                let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
                ((c3 * t + c2) * t + c1) * t + c0
            }
            InterpolationKernel::Lagrange4 => {
                let l0 = -t * (t - 1.0) * (t - 2.0) / 6.0;
                let l1 = (t + 1.0) * (t - 1.0) * (t - 2.0) / 2.0;
                let l2 = -(t + 1.0) * t * (t - 2.0) / 2.0;
                let l3 = (t + 1.0) * t * (t - 1.0) / 6.0;
                l0 * y0 + l1 * y1 + l2 * y2 + l3 * y3
            }
        }
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        ratio: f64,
        max_output_frames: usize,
    ) -> Result<Vec<f64>, ClockDriftError> {
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(ClockDriftError::InvalidResampleRatio { ratio });
        }
        if input.len() < 4 {
            return Err(ClockDriftError::InsufficientInterpolationSamples {
                provided: input.len(),
                required: 4,
            });
        }
        let mut output = Vec::with_capacity(max_output_frames);
        let mut read_index: usize = 0;

        while output.len() < max_output_frames && read_index + 3 < input.len() {
            let window = [
                input[read_index],
                input[read_index + 1],
                input[read_index + 2],
                input[read_index + 3],
            ];
            self.history = window;
            let sample = Self::eval_four_point(self.kernel, window, self.fractional_phase);
            output.push(sample);
            self.total_output_produced = self.total_output_produced.saturating_add(1);

            let next_phase = self.fractional_phase + ratio;
            let step = next_phase.floor() as usize;
            self.fractional_phase = next_phase - (step as f64);
            read_index = read_index.saturating_add(step);
        }

        self.total_input_consumed = self.total_input_consumed.saturating_add(read_index as u64);
        Ok(output)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CycleTelemetry {
    pub state: ClockLockState,
    pub buffer_fill_frames: f64,
    pub fill_error_frames: f64,
    pub estimated_drift_ppm: f64,
    pub target_ppm: f64,
    pub smoothed_ppm: f64,
    pub resample_ratio: f64,
    pub saturated: bool,
    pub anti_windup_engaged: bool,
    pub reset_triggered: Option<ResetReason>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeviceClockResamplerChannel {
    device_id: String,
    role: ClockRole,
    config: ClockDriftResamplerConfig,
    estimator: CrystalDriftEstimator,
    servo: PiServoController,
    interpolator: FractionalDelayInterpolator,
    state: ClockLockState,
    buffer_fill_frames: f64,
    smoothed_ppm: f64,
    lock_stable_cycles: u32,
    recovery_remaining_cycles: u32,
    overflow_count: u64,
    underrun_count: u64,
    reset_count: u64,
}

impl DeviceClockResamplerChannel {
    pub fn new(
        device_id: String,
        role: ClockRole,
        config: ClockDriftResamplerConfig,
    ) -> Result<Self, ClockDriftError> {
        if device_id.trim().is_empty() {
            return Err(ClockDriftError::EmptyDeviceId);
        }
        config.validate()?;
        let estimator = CrystalDriftEstimator::new(config.drift_ema_alpha)?;
        let servo = PiServoController::new(config.servo.clone())?;
        let interpolator = FractionalDelayInterpolator::new(config.kernel);
        let initial_fill = config.buffer.target_fill_frames;
        let initial_state = if role == ClockRole::Master {
            ClockLockState::Locked
        } else {
            ClockLockState::Acquiring
        };
        Ok(Self {
            device_id,
            role,
            config,
            estimator,
            servo,
            interpolator,
            state: initial_state,
            buffer_fill_frames: initial_fill,
            smoothed_ppm: 0.0,
            lock_stable_cycles: 0,
            recovery_remaining_cycles: 0,
            overflow_count: 0,
            underrun_count: 0,
            reset_count: 0,
        })
    }

    pub fn device_id(&self) -> &str {
        &self.device_id
    }

    pub fn role(&self) -> ClockRole {
        self.role
    }

    pub fn state(&self) -> ClockLockState {
        self.state
    }

    pub fn buffer_fill_frames(&self) -> f64 {
        self.buffer_fill_frames
    }

    pub fn smoothed_ppm(&self) -> f64 {
        self.smoothed_ppm
    }

    pub fn current_resample_ratio(&self) -> f64 {
        1.0 + self.smoothed_ppm / PPM_SCALE
    }

    pub fn overflow_count(&self) -> u64 {
        self.overflow_count
    }

    pub fn underrun_count(&self) -> u64 {
        self.underrun_count
    }

    pub fn reset_count(&self) -> u64 {
        self.reset_count
    }

    pub fn servo(&self) -> &PiServoController {
        &self.servo
    }

    pub fn estimator(&self) -> &CrystalDriftEstimator {
        &self.estimator
    }

    pub fn interpolator_mut(&mut self) -> &mut FractionalDelayInterpolator {
        &mut self.interpolator
    }

    pub fn inject_buffer_fill_frames(&mut self, fill_frames: f64) {
        self.buffer_fill_frames = fill_frames;
    }

    pub fn step_cycle(
        &mut self,
        master_frames: f64,
        device_frames: f64,
        dt_sec: f64,
    ) -> Result<CycleTelemetry, ClockDriftError> {
        let estimated_ppm = self
            .estimator
            .observe(master_frames, device_frames, dt_sec)?;

        if self.role == ClockRole::Master {
            self.smoothed_ppm = 0.0;
            self.state = ClockLockState::Locked;
            return Ok(CycleTelemetry {
                state: self.state,
                buffer_fill_frames: self.buffer_fill_frames,
                fill_error_frames: 0.0,
                estimated_drift_ppm: estimated_ppm,
                target_ppm: 0.0,
                smoothed_ppm: 0.0,
                resample_ratio: 1.0,
                saturated: false,
                anti_windup_engaged: false,
                reset_triggered: None,
            });
        }

        let current_ratio = self.current_resample_ratio();
        let consumed_frames = master_frames * current_ratio;
        match self.role {
            ClockRole::SlaveInput => {
                self.buffer_fill_frames += device_frames - consumed_frames;
            }
            ClockRole::SlaveOutput => {
                self.buffer_fill_frames += consumed_frames - device_frames;
            }
            ClockRole::Master => {}
        }

        if self.buffer_fill_frames >= self.config.buffer.overflow_threshold_frames {
            self.overflow_count = self.overflow_count.saturating_add(1);
            return Ok(self.trigger_emergency_reset(ResetReason::BufferOverflow, estimated_ppm));
        }
        if self.buffer_fill_frames <= self.config.buffer.underrun_threshold_frames {
            self.underrun_count = self.underrun_count.saturating_add(1);
            return Ok(self.trigger_emergency_reset(ResetReason::BufferUnderrun, estimated_ppm));
        }

        let raw_fill_error = self.buffer_fill_frames - self.config.buffer.target_fill_frames;
        let signed_error = match self.role {
            ClockRole::SlaveInput => raw_fill_error,
            ClockRole::SlaveOutput => -raw_fill_error,
            ClockRole::Master => 0.0,
        };

        let servo_step = self.servo.step(
            signed_error,
            estimated_ppm,
            dt_sec,
            self.config.max_ratio_ppm,
        );

        let target_ppm = servo_step.clamped_total_ppm;
        let max_delta = self.config.max_slew_ppm_per_sec * dt_sec;
        let slew_limited =
            self.smoothed_ppm + (target_ppm - self.smoothed_ppm).clamp(-max_delta, max_delta);
        let blended =
            self.smoothed_ppm + self.config.ratio_smooth_alpha * (slew_limited - self.smoothed_ppm);
        self.smoothed_ppm = blended.clamp(-self.config.max_ratio_ppm, self.config.max_ratio_ppm);

        self.advance_state_machine(raw_fill_error.abs(), self.estimator.last_jitter_ppm());

        Ok(CycleTelemetry {
            state: self.state,
            buffer_fill_frames: self.buffer_fill_frames,
            fill_error_frames: raw_fill_error,
            estimated_drift_ppm: estimated_ppm,
            target_ppm,
            smoothed_ppm: self.smoothed_ppm,
            resample_ratio: self.current_resample_ratio(),
            saturated: servo_step.saturated,
            anti_windup_engaged: servo_step.anti_windup_engaged,
            reset_triggered: None,
        })
    }

    fn trigger_emergency_reset(
        &mut self,
        reason: ResetReason,
        estimated_ppm: f64,
    ) -> CycleTelemetry {
        self.reset_count = self.reset_count.saturating_add(1);
        self.buffer_fill_frames = self.config.buffer.target_fill_frames;
        self.servo.reset_integrator();
        self.interpolator.reset();
        self.estimator.decay_after_reset(0.5);
        self.smoothed_ppm = self
            .estimator
            .estimated_ppm()
            .clamp(-self.config.max_ratio_ppm, self.config.max_ratio_ppm);
        self.state = ClockLockState::EmergencyReset;
        self.lock_stable_cycles = 0;
        self.recovery_remaining_cycles = self.config.recovery_hold_cycles;

        CycleTelemetry {
            state: self.state,
            buffer_fill_frames: self.buffer_fill_frames,
            fill_error_frames: 0.0,
            estimated_drift_ppm: estimated_ppm,
            target_ppm: self.smoothed_ppm,
            smoothed_ppm: self.smoothed_ppm,
            resample_ratio: self.current_resample_ratio(),
            saturated: false,
            anti_windup_engaged: false,
            reset_triggered: Some(reason),
        }
    }

    fn advance_state_machine(&mut self, abs_fill_error: f64, drift_jitter_ppm: f64) {
        if self.state == ClockLockState::EmergencyReset {
            if self.recovery_remaining_cycles > 1 {
                self.recovery_remaining_cycles -= 1;
                return;
            }
            self.recovery_remaining_cycles = 0;
            self.state = ClockLockState::Acquiring;
            self.lock_stable_cycles = 0;
            return;
        }

        if self.estimator.observations() < 3 {
            self.state = ClockLockState::Acquiring;
            self.lock_stable_cycles = 0;
            return;
        }

        let within_band = abs_fill_error <= self.config.lock_error_band_frames
            && drift_jitter_ppm <= self.config.lock_drift_jitter_ppm;
        if within_band {
            self.lock_stable_cycles = self.lock_stable_cycles.saturating_add(1);
            if self.lock_stable_cycles >= self.config.lock_confirm_cycles {
                self.state = ClockLockState::Locked;
            } else {
                self.state = ClockLockState::Tracking;
            }
        } else {
            self.lock_stable_cycles = 0;
            self.state = ClockLockState::Tracking;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AggregateClockSnapshot {
    pub master_device_id: String,
    pub locked_devices: BTreeSet<String>,
    pub reset_devices: BTreeSet<String>,
    pub device_ratios: BTreeMap<String, f64>,
    pub device_states: BTreeMap<String, ClockLockState>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AggregateClockCoordinator {
    master_device_id: Option<String>,
    channels: BTreeMap<String, DeviceClockResamplerChannel>,
}

impl AggregateClockCoordinator {
    pub fn new() -> Self {
        Self {
            master_device_id: None,
            channels: BTreeMap::new(),
        }
    }

    pub fn register_device(
        &mut self,
        device_id: String,
        role: ClockRole,
        config: ClockDriftResamplerConfig,
    ) -> Result<(), ClockDriftError> {
        if device_id.trim().is_empty() {
            return Err(ClockDriftError::EmptyDeviceId);
        }
        if self.channels.contains_key(&device_id) {
            return Err(ClockDriftError::DuplicateDeviceId { device_id });
        }
        if role == ClockRole::Master {
            if let Some(existing) = &self.master_device_id {
                return Err(ClockDriftError::MultipleMasterClocks {
                    existing_master: existing.clone(),
                    candidate_master: device_id,
                });
            }
            self.master_device_id = Some(device_id.clone());
        }
        let channel = DeviceClockResamplerChannel::new(device_id.clone(), role, config)?;
        self.channels.insert(device_id, channel);
        Ok(())
    }

    pub fn step_all(
        &mut self,
        master_frames: f64,
        device_frame_counts: &BTreeMap<String, f64>,
        dt_sec: f64,
    ) -> Result<BTreeMap<String, CycleTelemetry>, ClockDriftError> {
        if self.master_device_id.is_none() {
            return Err(ClockDriftError::MissingMasterClock);
        }
        for id in device_frame_counts.keys() {
            if !self.channels.contains_key(id) {
                return Err(ClockDriftError::UnknownDeviceId {
                    device_id: id.clone(),
                });
            }
        }
        let mut results = BTreeMap::new();
        for (id, channel) in &mut self.channels {
            let dev_frames = match device_frame_counts.get(id) {
                Some(val) => *val,
                None => master_frames,
            };
            let telemetry = channel.step_cycle(master_frames, dev_frames, dt_sec)?;
            results.insert(id.clone(), telemetry);
        }
        Ok(results)
    }

    pub fn snapshot(&self) -> Result<AggregateClockSnapshot, ClockDriftError> {
        let master_device_id = match &self.master_device_id {
            Some(id) => id.clone(),
            None => return Err(ClockDriftError::MissingMasterClock),
        };
        let mut locked_devices = BTreeSet::new();
        let mut reset_devices = BTreeSet::new();
        let mut device_ratios = BTreeMap::new();
        let mut device_states = BTreeMap::new();

        for (id, channel) in &self.channels {
            let state = channel.state();
            if state == ClockLockState::Locked {
                locked_devices.insert(id.clone());
            } else if state == ClockLockState::EmergencyReset {
                reset_devices.insert(id.clone());
            }
            device_ratios.insert(id.clone(), channel.current_resample_ratio());
            device_states.insert(id.clone(), state);
        }

        Ok(AggregateClockSnapshot {
            master_device_id,
            locked_devices,
            reset_devices,
            device_ratios,
            device_states,
        })
    }

    pub fn channel(&self, device_id: &str) -> Option<&DeviceClockResamplerChannel> {
        self.channels.get(device_id)
    }

    pub fn channel_mut(&mut self, device_id: &str) -> Option<&mut DeviceClockResamplerChannel> {
        self.channels.get_mut(device_id)
    }
}

impl Default for AggregateClockCoordinator {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
