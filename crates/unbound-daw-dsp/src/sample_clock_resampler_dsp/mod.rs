use core::error::Error;
use core::f64::consts::PI;
use core::fmt;

#[cfg(test)]
mod tests;

pub const MAX_RESAMPLER_CHANNELS: usize = 8;
pub const RING_CAPACITY: usize = 2048;
pub const RING_MASK: usize = RING_CAPACITY - 1;
pub const MAX_SINC_TAPS: usize = 16;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const MIN_DRIFT_RATIO: f64 = 0.5;
pub const MAX_DRIFT_RATIO: f64 = 2.0;
pub const MAX_DRIFT_PPM: f64 = 50_000.0;
pub const MIN_PLL_BANDWIDTH_HZ: f64 = 0.01;
pub const MAX_PLL_BANDWIDTH_HZ: f64 = 50.0;
pub const MIN_PLL_DAMPING: f64 = 0.25;
pub const MAX_PLL_DAMPING: f64 = 4.0;
pub const DENORMAL_THRESHOLD_F64: f64 = 1.0e-30;
pub const DENORMAL_THRESHOLD_F32: f32 = 1.0e-20;
pub const DEFAULT_TARGET_DELAY_SAMPLES: f64 = 64.0;
pub const DEFAULT_MIN_DELAY_SAMPLES: f64 = 16.0;
pub const DEFAULT_MAX_DELAY_SAMPLES: f64 = 1024.0;
pub const DEFAULT_PLL_BANDWIDTH_HZ: f64 = 1.5;
pub const DEFAULT_PLL_DAMPING: f64 = 0.9;
pub const DEFAULT_MAX_SLEW_PPM: f64 = 500.0;
pub const LOCK_ERROR_THRESHOLD_SAMPLES: f64 = 0.75;
pub const LOCK_HOLD_FRAMES_REQUIRED: u64 = 1024;
const ONE_MILLION: f64 = 1_000_000.0;
const EPSILON_SUM: f64 = 1.0e-12;

#[inline]
pub fn flush_denormal_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn flush_denormal_f32(value: f32) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD_F32 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn sanitize_f64(value: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        flush_denormal_f64(value)
    } else {
        fallback
    }
}

#[inline]
pub fn sanitize_f32(value: f32) -> f32 {
    flush_denormal_f32(value)
}

#[inline]
pub fn sanitize_slice_f32(samples: &mut [f32]) {
    for sample in samples {
        *sample = flush_denormal_f32(*sample);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockResamplerError {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidDriftRatio,
    InvalidDriftPpm,
    InvalidTargetDelay,
    InvalidPllParameters,
    ChannelSliceMismatch,
    BufferLengthMismatch,
    RingUnderflow,
    RingOverflow,
}

impl ClockResamplerError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidChannelCount => "声道数必须位于 1 至 8 之间",
            Self::InvalidDriftRatio => "时钟漂移比率必须为有限值且位于 0.5 至 2.0 之间",
            Self::InvalidDriftPpm => "时钟漂移 PPM 必须为有限值且绝对值不超过 50000",
            Self::InvalidTargetDelay => "目标延迟必须为有限值且位于安全容量范围内",
            Self::InvalidPllParameters => "锁相环带宽、阻尼系数或最大摆率参数无效",
            Self::ChannelSliceMismatch => "输入或输出声道切片数量与配置不一致",
            Self::BufferLengthMismatch => "输入或输出缓冲长度与声道数不一致",
            Self::RingUnderflow => "环形缓冲区数据不足，无法满足当前读取延迟",
            Self::RingOverflow => "环形缓冲区容量已满，发生写入覆盖",
        }
    }
}

impl fmt::Display for ClockResamplerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for ClockResamplerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    CubicLagrange4,
    CubicHermite4,
    WindowedSinc8,
    WindowedSinc16,
}

impl InterpolationMode {
    pub const fn required_lookahead(self) -> usize {
        match self {
            Self::Linear => 1,
            Self::CubicLagrange4 | Self::CubicHermite4 => 2,
            Self::WindowedSinc8 => 4,
            Self::WindowedSinc16 => 8,
        }
    }

    pub const fn required_lookbehind(self) -> usize {
        match self {
            Self::Linear => 0,
            Self::CubicLagrange4 | Self::CubicHermite4 => 1,
            Self::WindowedSinc8 => 3,
            Self::WindowedSinc16 => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriftTrackingState {
    Acquiring,
    Tracking,
    Locked,
    Holdover,
}

#[inline]
pub fn linear_interpolate(x0: f64, x1: f64, frac: f64) -> f64 {
    let t = frac.clamp(0.0, 1.0);
    flush_denormal_f64(x0 + (x1 - x0) * t)
}

#[inline]
pub fn lagrange4_interpolate(xm1: f64, x0: f64, x1: f64, x2: f64, frac: f64) -> f64 {
    let t = frac.clamp(0.0, 1.0);
    let tm1 = t - 1.0;
    let tm2 = t - 2.0;
    let tp1 = t + 1.0;

    let c_m1 = -(t * tm1 * tm2) * (1.0 / 6.0);
    let c_0 = (tp1 * tm1 * tm2) * 0.5;
    let c_1 = -(tp1 * t * tm2) * 0.5;
    let c_2 = (tp1 * t * tm1) * (1.0 / 6.0);

    let y = c_m1 * xm1 + c_0 * x0 + c_1 * x1 + c_2 * x2;
    flush_denormal_f64(y)
}

#[inline]
pub fn hermite4_interpolate(xm1: f64, x0: f64, x1: f64, x2: f64, frac: f64) -> f64 {
    let t = frac.clamp(0.0, 1.0);
    let c0 = x0;
    let c1 = 0.5 * (x1 - xm1);
    let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
    let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
    let y = ((c3 * t + c2) * t + c1) * t + c0;
    flush_denormal_f64(y)
}

#[inline]
pub fn sinc_normalized(x: f64) -> f64 {
    if x.abs() < 1.0e-9 {
        1.0
    } else {
        let pix = PI * x;
        pix.sin() / pix
    }
}

#[inline]
pub fn blackman_window(pos: f64, taps: usize) -> f64 {
    let denom = (taps.saturating_sub(1)) as f64;
    if denom <= 0.0 {
        return 1.0;
    }
    let ratio = (pos / denom).clamp(0.0, 1.0);
    let angle = 2.0 * PI * ratio;
    let w = 0.42 - 0.5 * angle.cos() + 0.08 * (2.0 * angle).cos();
    if w < 0.0 { 0.0 } else { w }
}

#[inline]
pub fn read_ring_interpolated(
    ring: &[f32; RING_CAPACITY],
    read_pos: usize,
    frac: f64,
    mode: InterpolationMode,
    cutoff_ratio: f64,
) -> f32 {
    let t = frac.clamp(0.0, 1.0);
    let y = match mode {
        InterpolationMode::Linear => {
            let i0 = read_pos & RING_MASK;
            let i1 = (read_pos + 1) & RING_MASK;
            linear_interpolate(
                flush_denormal_f32(ring[i0]) as f64,
                flush_denormal_f32(ring[i1]) as f64,
                t,
            )
        }
        InterpolationMode::CubicLagrange4 => {
            let im1 = read_pos.wrapping_sub(1) & RING_MASK;
            let i0 = read_pos & RING_MASK;
            let i1 = (read_pos + 1) & RING_MASK;
            let i2 = (read_pos + 2) & RING_MASK;
            lagrange4_interpolate(
                flush_denormal_f32(ring[im1]) as f64,
                flush_denormal_f32(ring[i0]) as f64,
                flush_denormal_f32(ring[i1]) as f64,
                flush_denormal_f32(ring[i2]) as f64,
                t,
            )
        }
        InterpolationMode::CubicHermite4 => {
            let im1 = read_pos.wrapping_sub(1) & RING_MASK;
            let i0 = read_pos & RING_MASK;
            let i1 = (read_pos + 1) & RING_MASK;
            let i2 = (read_pos + 2) & RING_MASK;
            hermite4_interpolate(
                flush_denormal_f32(ring[im1]) as f64,
                flush_denormal_f32(ring[i0]) as f64,
                flush_denormal_f32(ring[i1]) as f64,
                flush_denormal_f32(ring[i2]) as f64,
                t,
            )
        }
        InterpolationMode::WindowedSinc8 => {
            windowed_sinc_sample(ring, read_pos, t, 8, cutoff_ratio)
        }
        InterpolationMode::WindowedSinc16 => {
            windowed_sinc_sample(ring, read_pos, t, 16, cutoff_ratio)
        }
    };
    flush_denormal_f32(y as f32)
}

#[inline]
pub fn windowed_sinc_sample(
    ring: &[f32; RING_CAPACITY],
    read_pos: usize,
    frac: f64,
    taps: usize,
    cutoff_ratio: f64,
) -> f64 {
    let clamped_taps = taps.clamp(2, MAX_SINC_TAPS);
    let half = (clamped_taps / 2) as isize;
    let cutoff = cutoff_ratio.clamp(0.1, 1.0);
    let mut acc = 0.0;
    let mut weight_sum = 0.0;
    let center = (clamped_taps as f64 - 1.0) * 0.5;
    let mut k = 0usize;
    while k < clamped_taps {
        let rel = (k as isize) - half + 1;
        let idx = if rel >= 0 {
            read_pos.wrapping_add(rel as usize) & RING_MASK
        } else {
            read_pos.wrapping_sub((-rel) as usize) & RING_MASK
        };
        let dist = (rel as f64) - frac;
        let win_pos = center + dist;
        let w = blackman_window(win_pos, clamped_taps);
        let coeff = sinc_normalized(dist * cutoff) * cutoff * w;
        let s = flush_denormal_f32(ring[idx]) as f64;
        acc += s * coeff;
        weight_sum += coeff;
        k += 1;
    }
    if weight_sum.abs() <= EPSILON_SUM {
        flush_denormal_f32(ring[read_pos & RING_MASK]) as f64
    } else {
        flush_denormal_f64(acc / weight_sum)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockResamplerConfig {
    pub channels: usize,
    pub input_sample_rate_hz: f64,
    pub output_sample_rate_hz: f64,
    pub target_delay_samples: f64,
    pub pll_bandwidth_hz: f64,
    pub pll_damping: f64,
    pub max_slew_ppm: f64,
    pub interpolation: InterpolationMode,
}

impl ClockResamplerConfig {
    pub const fn default_stereo(sample_rate_hz: f64) -> Self {
        Self {
            channels: 2,
            input_sample_rate_hz: sample_rate_hz,
            output_sample_rate_hz: sample_rate_hz,
            target_delay_samples: DEFAULT_TARGET_DELAY_SAMPLES,
            pll_bandwidth_hz: DEFAULT_PLL_BANDWIDTH_HZ,
            pll_damping: DEFAULT_PLL_DAMPING,
            max_slew_ppm: DEFAULT_MAX_SLEW_PPM,
            interpolation: InterpolationMode::CubicLagrange4,
        }
    }

    pub fn validate(&self) -> Result<(), ClockResamplerError> {
        if self.channels == 0 || self.channels > MAX_RESAMPLER_CHANNELS {
            return Err(ClockResamplerError::InvalidChannelCount);
        }
        if !self.input_sample_rate_hz.is_finite()
            || self.input_sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.input_sample_rate_hz > MAX_SAMPLE_RATE_HZ
            || !self.output_sample_rate_hz.is_finite()
            || self.output_sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.output_sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ClockResamplerError::InvalidSampleRate);
        }
        let nominal = self.input_sample_rate_hz / self.output_sample_rate_hz;
        if !nominal.is_finite() || nominal < MIN_DRIFT_RATIO || nominal > MAX_DRIFT_RATIO {
            return Err(ClockResamplerError::InvalidDriftRatio);
        }
        let min_safe = (self.interpolation.required_lookbehind()
            + self.interpolation.required_lookahead()
            + 4) as f64;
        let max_safe = DEFAULT_MAX_DELAY_SAMPLES;
        if !self.target_delay_samples.is_finite()
            || self.target_delay_samples < min_safe.max(DEFAULT_MIN_DELAY_SAMPLES)
            || self.target_delay_samples > max_safe
        {
            return Err(ClockResamplerError::InvalidTargetDelay);
        }
        if !self.pll_bandwidth_hz.is_finite()
            || self.pll_bandwidth_hz < MIN_PLL_BANDWIDTH_HZ
            || self.pll_bandwidth_hz > MAX_PLL_BANDWIDTH_HZ
            || !self.pll_damping.is_finite()
            || self.pll_damping < MIN_PLL_DAMPING
            || self.pll_damping > MAX_PLL_DAMPING
            || !self.max_slew_ppm.is_finite()
            || self.max_slew_ppm <= 0.0
            || self.max_slew_ppm > MAX_DRIFT_PPM
        {
            return Err(ClockResamplerError::InvalidPllParameters);
        }
        Ok(())
    }

    #[inline]
    pub fn nominal_ratio(&self) -> f64 {
        (self.input_sample_rate_hz / self.output_sample_rate_hz)
            .clamp(MIN_DRIFT_RATIO, MAX_DRIFT_RATIO)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockResamplerTelemetry {
    pub fill_level_samples: f64,
    pub delay_error_samples: f64,
    pub estimated_drift_ppm: f64,
    pub current_ratio: f64,
    pub tracking_state: DriftTrackingState,
    pub underrun_count: u64,
    pub overrun_count: u64,
    pub total_input_frames: u64,
    pub total_output_frames: u64,
    pub resync_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ClockDriftPll {
    kp: f64,
    ki: f64,
    integrator: f64,
    max_slew_ppm: f64,
    current_drift_ppm: f64,
    holdover: bool,
    stable_frames: u64,
    state: DriftTrackingState,
}

impl ClockDriftPll {
    pub fn new(
        bandwidth_hz: f64,
        damping: f64,
        max_slew_ppm: f64,
    ) -> Result<Self, ClockResamplerError> {
        if !bandwidth_hz.is_finite()
            || bandwidth_hz < MIN_PLL_BANDWIDTH_HZ
            || bandwidth_hz > MAX_PLL_BANDWIDTH_HZ
            || !damping.is_finite()
            || damping < MIN_PLL_DAMPING
            || damping > MAX_PLL_DAMPING
            || !max_slew_ppm.is_finite()
            || max_slew_ppm <= 0.0
            || max_slew_ppm > MAX_DRIFT_PPM
        {
            return Err(ClockResamplerError::InvalidPllParameters);
        }
        let omega = 2.0 * PI * bandwidth_hz;
        let kp = 2.0 * damping * omega;
        let ki = omega * omega;
        Ok(Self {
            kp,
            ki,
            integrator: 0.0,
            max_slew_ppm,
            current_drift_ppm: 0.0,
            holdover: false,
            stable_frames: 0,
            state: DriftTrackingState::Acquiring,
        })
    }

    pub fn reset(&mut self) {
        self.integrator = 0.0;
        self.current_drift_ppm = 0.0;
        self.holdover = false;
        self.stable_frames = 0;
        self.state = DriftTrackingState::Acquiring;
    }

    pub fn set_holdover(&mut self, hold: bool) {
        self.holdover = hold;
        if hold {
            self.state = DriftTrackingState::Holdover;
        } else if self.stable_frames >= LOCK_HOLD_FRAMES_REQUIRED {
            self.state = DriftTrackingState::Locked;
        } else {
            self.state = DriftTrackingState::Tracking;
        }
    }

    #[inline]
    pub fn update(&mut self, error_samples: f64, dt_seconds: f64, sample_frames: u64) -> f64 {
        if self.holdover {
            self.state = DriftTrackingState::Holdover;
            return self.current_drift_ppm;
        }
        let err = sanitize_f64(error_samples, 0.0);
        let dt = dt_seconds.clamp(1.0e-6, 0.1);
        let next_integrator =
            (self.integrator + self.ki * err * dt).clamp(-self.max_slew_ppm, self.max_slew_ppm);
        self.integrator = flush_denormal_f64(next_integrator);
        let output = (self.kp * err + self.integrator).clamp(-self.max_slew_ppm, self.max_slew_ppm);
        self.current_drift_ppm = flush_denormal_f64(output);

        if err.abs() <= LOCK_ERROR_THRESHOLD_SAMPLES {
            self.stable_frames = self.stable_frames.saturating_add(sample_frames);
            if self.stable_frames >= LOCK_HOLD_FRAMES_REQUIRED {
                self.state = DriftTrackingState::Locked;
            } else {
                self.state = DriftTrackingState::Tracking;
            }
        } else {
            self.stable_frames = 0;
            self.state = if err.abs() > 8.0 {
                DriftTrackingState::Acquiring
            } else {
                DriftTrackingState::Tracking
            };
        }
        self.current_drift_ppm
    }

    #[inline]
    pub fn current_drift_ppm(&self) -> f64 {
        self.current_drift_ppm
    }

    #[inline]
    pub fn tracking_state(&self) -> DriftTrackingState {
        self.state
    }
}

#[derive(Debug, Clone)]
pub struct SampleClockResampler {
    rings: [[f32; RING_CAPACITY]; MAX_RESAMPLER_CHANNELS],
    config: ClockResamplerConfig,
    write_pos: usize,
    read_pos: usize,
    read_frac: f64,
    available_samples: f64,
    pll: ClockDriftPll,
    current_ratio: f64,
    manual_drift_ppm: f64,
    auto_track: bool,
    underrun_count: u64,
    overrun_count: u64,
    total_input_frames: u64,
    total_output_frames: u64,
    resync_count: u64,
}

impl SampleClockResampler {
    pub fn new(config: ClockResamplerConfig) -> Result<Self, ClockResamplerError> {
        config.validate()?;
        let pll = ClockDriftPll::new(
            config.pll_bandwidth_hz,
            config.pll_damping,
            config.max_slew_ppm,
        )?;
        let nominal_ratio = config.nominal_ratio();
        let mut instance = Self {
            rings: [[0.0; RING_CAPACITY]; MAX_RESAMPLER_CHANNELS],
            config,
            write_pos: 0,
            read_pos: 0,
            read_frac: 0.0,
            available_samples: 0.0,
            pll,
            current_ratio: nominal_ratio,
            manual_drift_ppm: 0.0,
            auto_track: true,
            underrun_count: 0,
            overrun_count: 0,
            total_input_frames: 0,
            total_output_frames: 0,
            resync_count: 0,
        };
        instance.prime_target_delay();
        Ok(instance)
    }

    fn prime_target_delay(&mut self) {
        let prime = (self.config.target_delay_samples.round() as usize).clamp(
            self.config.interpolation.required_lookbehind()
                + self.config.interpolation.required_lookahead()
                + 2,
            RING_CAPACITY / 2,
        );
        self.write_pos = prime & RING_MASK;
        self.read_pos = self.config.interpolation.required_lookbehind() & RING_MASK;
        self.read_frac = 0.0;
        self.available_samples = (prime.saturating_sub(self.read_pos)) as f64;
    }

    pub fn reset(&mut self) {
        let mut ch = 0usize;
        while ch < self.config.channels {
            self.rings[ch].fill(0.0);
            ch += 1;
        }
        self.pll.reset();
        self.current_ratio = self.config.nominal_ratio();
        self.underrun_count = 0;
        self.overrun_count = 0;
        self.total_input_frames = 0;
        self.total_output_frames = 0;
        self.resync_count = 0;
        self.prime_target_delay();
    }

    pub fn set_interpolation_mode(&mut self, mode: InterpolationMode) {
        self.config.interpolation = mode;
    }

    pub fn set_auto_track(&mut self, enabled: bool) {
        self.auto_track = enabled;
    }

    pub fn set_holdover(&mut self, hold: bool) {
        self.pll.set_holdover(hold);
    }

    pub fn set_manual_drift_ppm(&mut self, ppm: f64) -> Result<(), ClockResamplerError> {
        if !ppm.is_finite() || ppm.abs() > MAX_DRIFT_PPM {
            return Err(ClockResamplerError::InvalidDriftPpm);
        }
        self.manual_drift_ppm = flush_denormal_f64(ppm);
        self.recompute_ratio();
        Ok(())
    }

    pub fn set_sample_rates(
        &mut self,
        input_sample_rate_hz: f64,
        output_sample_rate_hz: f64,
    ) -> Result<(), ClockResamplerError> {
        if !input_sample_rate_hz.is_finite()
            || input_sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || input_sample_rate_hz > MAX_SAMPLE_RATE_HZ
            || !output_sample_rate_hz.is_finite()
            || output_sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || output_sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ClockResamplerError::InvalidSampleRate);
        }
        let nominal = input_sample_rate_hz / output_sample_rate_hz;
        if !nominal.is_finite() || nominal < MIN_DRIFT_RATIO || nominal > MAX_DRIFT_RATIO {
            return Err(ClockResamplerError::InvalidDriftRatio);
        }
        self.config.input_sample_rate_hz = input_sample_rate_hz;
        self.config.output_sample_rate_hz = output_sample_rate_hz;
        self.recompute_ratio();
        Ok(())
    }

    #[inline]
    fn recompute_ratio(&mut self) {
        let nominal = self.config.nominal_ratio();
        let active_ppm = if self.auto_track {
            self.manual_drift_ppm + self.pll.current_drift_ppm()
        } else {
            self.manual_drift_ppm
        };
        let ratio = nominal * (1.0 + active_ppm / ONE_MILLION);
        self.current_ratio = ratio.clamp(MIN_DRIFT_RATIO, MAX_DRIFT_RATIO);
    }

    #[inline]
    pub fn config(&self) -> &ClockResamplerConfig {
        &self.config
    }

    #[inline]
    pub fn fill_level_samples(&self) -> f64 {
        self.available_samples
    }

    #[inline]
    pub fn effective_ratio(&self) -> f64 {
        self.current_ratio
    }

    #[inline]
    pub fn push_frame(&mut self, frame: &[f32]) -> Result<(), ClockResamplerError> {
        let channels = self.config.channels;
        if frame.len() != channels {
            return Err(ClockResamplerError::ChannelSliceMismatch);
        }
        let max_fill = (RING_CAPACITY.saturating_sub(MAX_SINC_TAPS + 4)) as f64;
        if self.available_samples >= max_fill {
            self.overrun_count = self.overrun_count.saturating_add(1);
            self.read_pos = (self.read_pos + 1) & RING_MASK;
            self.available_samples = (self.available_samples - 1.0).max(0.0);
        }
        let w = self.write_pos & RING_MASK;
        let mut ch = 0usize;
        while ch < channels {
            self.rings[ch][w] = flush_denormal_f32(frame[ch]);
            ch += 1;
        }
        self.write_pos = (w + 1) & RING_MASK;
        self.available_samples += 1.0;
        self.total_input_frames = self.total_input_frames.saturating_add(1);
        Ok(())
    }

    pub fn push_planar(&mut self, inputs: &[&[f32]]) -> Result<usize, ClockResamplerError> {
        let channels = self.config.channels;
        if inputs.len() != channels {
            return Err(ClockResamplerError::ChannelSliceMismatch);
        }
        let frames = inputs[0].len();
        let mut ch = 1usize;
        while ch < channels {
            if inputs[ch].len() != frames {
                return Err(ClockResamplerError::BufferLengthMismatch);
            }
            ch += 1;
        }
        let mut idx = 0usize;
        let mut frame_buf = [0.0f32; MAX_RESAMPLER_CHANNELS];
        while idx < frames {
            let mut c = 0usize;
            while c < channels {
                frame_buf[c] = inputs[c][idx];
                c += 1;
            }
            self.push_frame(&frame_buf[..channels])?;
            idx += 1;
        }
        Ok(frames)
    }

    pub fn push_interleaved(&mut self, interleaved: &[f32]) -> Result<usize, ClockResamplerError> {
        let channels = self.config.channels;
        if !interleaved.len().is_multiple_of(channels) {
            return Err(ClockResamplerError::BufferLengthMismatch);
        }
        let frames = interleaved.len() / channels;
        let mut idx = 0usize;
        while idx < frames {
            let start = idx * channels;
            self.push_frame(&interleaved[start..start + channels])?;
            idx += 1;
        }
        Ok(frames)
    }

    #[inline]
    pub fn pull_frame(&mut self, out: &mut [f32]) -> Result<(), ClockResamplerError> {
        let channels = self.config.channels;
        if out.len() != channels {
            return Err(ClockResamplerError::ChannelSliceMismatch);
        }
        let min_needed = (self.config.interpolation.required_lookahead() + 1) as f64;
        if self.available_samples <= min_needed {
            self.underrun_count = self.underrun_count.saturating_add(1);
            out.fill(0.0);
            self.total_output_frames = self.total_output_frames.saturating_add(1);
            return Ok(());
        }

        let cutoff_ratio = if self.current_ratio > 1.0 {
            (1.0 / self.current_ratio).clamp(0.1, 1.0)
        } else {
            1.0
        };
        let mut ch = 0usize;
        while ch < channels {
            out[ch] = read_ring_interpolated(
                &self.rings[ch],
                self.read_pos,
                self.read_frac,
                self.config.interpolation,
                cutoff_ratio,
            );
            ch += 1;
        }

        let advance_total = self.read_frac + self.current_ratio;
        let whole = advance_total.floor();
        let whole_usize = if whole >= 0.0 { whole as usize } else { 0 };
        self.read_frac = (advance_total - whole).clamp(0.0, 1.0);
        self.read_pos = self.read_pos.wrapping_add(whole_usize) & RING_MASK;
        self.available_samples = (self.available_samples - self.current_ratio).max(0.0);
        self.total_output_frames = self.total_output_frames.saturating_add(1);
        Ok(())
    }

    fn update_pll_for_block(&mut self, output_frames: usize) {
        if !self.auto_track || output_frames == 0 {
            self.recompute_ratio();
            return;
        }
        let delay_error = self.available_samples - self.config.target_delay_samples;
        let dt_seconds = (output_frames as f64) / self.config.output_sample_rate_hz;
        let _ = self
            .pll
            .update(delay_error, dt_seconds, output_frames as u64);
        if delay_error.abs() > (RING_CAPACITY as f64) * 0.45 {
            self.resync_count = self.resync_count.saturating_add(1);
            self.recompute_ratio();
        } else {
            self.recompute_ratio();
        }
    }

    pub fn process_planar(
        &mut self,
        inputs: &[&[f32]],
        outputs: &mut [&mut [f32]],
    ) -> Result<ClockResamplerTelemetry, ClockResamplerError> {
        let channels = self.config.channels;
        if inputs.len() != channels || outputs.len() != channels {
            return Err(ClockResamplerError::ChannelSliceMismatch);
        }
        let out_frames = outputs[0].len();
        let mut ch = 1usize;
        while ch < channels {
            if outputs[ch].len() != out_frames {
                return Err(ClockResamplerError::BufferLengthMismatch);
            }
            ch += 1;
        }
        let _ = self.push_planar(inputs)?;
        self.update_pll_for_block(out_frames);

        let mut frame_out = [0.0f32; MAX_RESAMPLER_CHANNELS];
        let mut i = 0usize;
        while i < out_frames {
            self.pull_frame(&mut frame_out[..channels])?;
            let mut c = 0usize;
            while c < channels {
                outputs[c][i] = frame_out[c];
                c += 1;
            }
            i += 1;
        }
        Ok(self.telemetry())
    }

    pub fn process_interleaved(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<ClockResamplerTelemetry, ClockResamplerError> {
        let channels = self.config.channels;
        if !input.len().is_multiple_of(channels) || !output.len().is_multiple_of(channels) {
            return Err(ClockResamplerError::BufferLengthMismatch);
        }
        let out_frames = output.len() / channels;
        let _ = self.push_interleaved(input)?;
        self.update_pll_for_block(out_frames);

        let mut i = 0usize;
        while i < out_frames {
            let start = i * channels;
            self.pull_frame(&mut output[start..start + channels])?;
            i += 1;
        }
        Ok(self.telemetry())
    }

    #[inline]
    pub fn telemetry(&self) -> ClockResamplerTelemetry {
        let delay_error = self.available_samples - self.config.target_delay_samples;
        ClockResamplerTelemetry {
            fill_level_samples: self.available_samples,
            delay_error_samples: delay_error,
            estimated_drift_ppm: self.pll.current_drift_ppm(),
            current_ratio: self.current_ratio,
            tracking_state: self.pll.tracking_state(),
            underrun_count: self.underrun_count,
            overrun_count: self.overrun_count,
            total_input_frames: self.total_input_frames,
            total_output_frames: self.total_output_frames,
            resync_count: self.resync_count,
        }
    }
}
