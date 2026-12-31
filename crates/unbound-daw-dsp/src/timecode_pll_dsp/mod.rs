use core::fmt;

const MAX_MEDIAN_WINDOW: usize = 15;
const JITTER_WINDOW_CAP: usize = 32;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_LOOP_BANDWIDTH_HZ: f64 = 0.05;
const MAX_LOOP_BANDWIDTH_HZ: f64 = 50.0;
const MIN_DAMPING_RATIO: f64 = 0.2;
const MAX_DAMPING_RATIO: f64 = 4.0;
const MIN_RATE_DEVIATION_PPM: f64 = 10.0;
const MAX_RATE_DEVIATION_PPM: f64 = 100_000.0;
const MIN_SMOOTH_TAU_MS: f64 = 0.1;
const MAX_SMOOTH_TAU_MS: f64 = 200.0;
const NTSC_NUMERATOR: f64 = 30_000.0;
const NTSC_DENOMINATOR: f64 = 1_001.0;
const MINUTES_PER_HOUR: u64 = 60;
const SECONDS_PER_MINUTE: u64 = 60;
const HOURS_PER_DAY: u64 = 24;
const SECONDS_PER_HOUR: u64 = 3_600;
const DF_FRAMES_PER_MIN: u64 = 1_798;
const DF_FRAMES_PER_10_MIN: u64 = 17_982;
const DF_FRAMES_PER_DAY: u64 = 2_589_408;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimecodeSource {
    Ltc,
    Mtc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameRate {
    Fps24,
    Fps25,
    Fps2997Drop,
    Fps2997NonDrop,
    Fps30,
}

impl FrameRate {
    pub const fn nominal_fps(self) -> f64 {
        match self {
            Self::Fps24 => 24.0,
            Self::Fps25 => 25.0,
            Self::Fps2997Drop | Self::Fps2997NonDrop => NTSC_NUMERATOR / NTSC_DENOMINATOR,
            Self::Fps30 => 30.0,
        }
    }

    pub const fn nominal_int_fps(self) -> u32 {
        match self {
            Self::Fps24 => 24,
            Self::Fps25 => 25,
            Self::Fps2997Drop | Self::Fps2997NonDrop | Self::Fps30 => 30,
        }
    }

    pub const fn is_drop_frame(self) -> bool {
        matches!(self, Self::Fps2997Drop)
    }

    pub const fn frame_period_seconds(self) -> f64 {
        match self {
            Self::Fps24 => 1.0 / 24.0,
            Self::Fps25 => 1.0 / 25.0,
            Self::Fps2997Drop | Self::Fps2997NonDrop => NTSC_DENOMINATOR / NTSC_NUMERATOR,
            Self::Fps30 => 1.0 / 30.0,
        }
    }

    pub fn frame_period_samples(self, sample_rate_hz: f64) -> f64 {
        sample_rate_hz * self.frame_period_seconds()
    }

    pub const fn frames_per_day(self) -> u64 {
        match self {
            Self::Fps24 => 24 * SECONDS_PER_HOUR * HOURS_PER_DAY,
            Self::Fps25 => 25 * SECONDS_PER_HOUR * HOURS_PER_DAY,
            Self::Fps2997Drop => DF_FRAMES_PER_DAY,
            Self::Fps2997NonDrop | Self::Fps30 => 30 * SECONDS_PER_HOUR * HOURS_PER_DAY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimecodePllError {
    InvalidSampleRate,
    InvalidLoopBandwidth,
    InvalidDampingRatio,
    InvalidRateClamp,
    InvalidThreshold,
    InvalidHoldDuration,
    InvalidWindowSize,
    InvalidSmoothTimeConstant,
    InvalidTimecodeHour,
    InvalidTimecodeMinute,
    InvalidTimecodeSecond,
    InvalidTimecodeFrame,
    IllegalDropFrameNumber,
    NonFiniteSample,
    FrameOrderRegression,
    BufferLengthMismatch,
}

impl fmt::Display for TimecodePllError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidLoopBandwidth => "环路带宽无效，必须在 0.05 Hz 至 50.0 Hz 之间且为有限值",
            Self::InvalidDampingRatio => "阻尼比无效，必须在 0.2 至 4.0 之间且为有限值",
            Self::InvalidRateClamp => {
                "最大速率偏差无效，必须在 10 ppm 至 100000 ppm 之间且为有限值"
            }
            Self::InvalidThreshold => {
                "锁相或失锁相位误差阈值无效，必须为正数且失锁阈值不小于锁定阈值"
            }
            Self::InvalidHoldDuration => "确认帧数、飞轮保持帧数或最大帧间隔无效，必须至少为 1",
            Self::InvalidWindowSize => "中值滤波窗口大小无效，必须为 1 至 15 之间的奇数",
            Self::InvalidSmoothTimeConstant => {
                "相位平滑时间常数无效，必须在 0.1 ms 至 200.0 ms 之间且为有限值"
            }
            Self::InvalidTimecodeHour => "时间码小时字段越界，必须在 0 至 23 之间",
            Self::InvalidTimecodeMinute => "时间码分钟字段越界，必须在 0 至 59 之间",
            Self::InvalidTimecodeSecond => "时间码秒字段越界，必须在 0 至 59 之间",
            Self::InvalidTimecodeFrame => "时间码帧字段越界，超出当前帧率允许范围",
            Self::IllegalDropFrameNumber => "丢帧时间码不允许在非 10 的倍数分钟出现 00 或 01 帧",
            Self::NonFiniteSample => "时间码锁相环内部或输入出现非有限浮点数值",
            Self::FrameOrderRegression => "观测采样索引发生回退，违反单调递增约束",
            Self::BufferLengthMismatch => "输出缓冲区长度不足，无法容纳请求的采样帧数",
        };
        f.write_str(message)
    }
}

impl std::error::Error for TimecodePllError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SmpteTimecode {
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
    pub frames: u8,
    pub drop_frame: bool,
}

impl SmpteTimecode {
    pub fn new(
        hours: u8,
        minutes: u8,
        seconds: u8,
        frames: u8,
        rate: FrameRate,
    ) -> Result<Self, TimecodePllError> {
        if hours >= HOURS_PER_DAY as u8 {
            return Err(TimecodePllError::InvalidTimecodeHour);
        }
        if minutes >= MINUTES_PER_HOUR as u8 {
            return Err(TimecodePllError::InvalidTimecodeMinute);
        }
        if seconds >= SECONDS_PER_MINUTE as u8 {
            return Err(TimecodePllError::InvalidTimecodeSecond);
        }
        let max_fps = rate.nominal_int_fps() as u8;
        if frames >= max_fps {
            return Err(TimecodePllError::InvalidTimecodeFrame);
        }
        let drop_frame = rate.is_drop_frame();
        if drop_frame && seconds == 0 && frames < 2 && !minutes.is_multiple_of(10) {
            return Err(TimecodePllError::IllegalDropFrameNumber);
        }
        Ok(Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame,
        })
    }

    pub fn to_total_frames(self, rate: FrameRate) -> Result<u64, TimecodePllError> {
        let checked = Self::new(self.hours, self.minutes, self.seconds, self.frames, rate)?;
        let fps = u64::from(rate.nominal_int_fps());
        let h = u64::from(checked.hours);
        let m = u64::from(checked.minutes);
        let s = u64::from(checked.seconds);
        let fr = u64::from(checked.frames);
        let raw_frames = ((h * SECONDS_PER_HOUR) + (m * SECONDS_PER_MINUTE) + s) * fps + fr;
        if rate.is_drop_frame() {
            let total_minutes = h * MINUTES_PER_HOUR + m;
            let dropped = 2 * (total_minutes - (total_minutes / 10));
            Ok(raw_frames - dropped)
        } else {
            Ok(raw_frames)
        }
    }

    pub fn from_total_frames(total_frames: u64, rate: FrameRate) -> Self {
        let day_frames = rate.frames_per_day();
        let wrapped = total_frames % day_frames;
        let fps = u64::from(rate.nominal_int_fps());
        let adjusted = if rate.is_drop_frame() {
            let ten_min_blocks = wrapped / DF_FRAMES_PER_10_MIN;
            let rem_10_min = wrapped % DF_FRAMES_PER_10_MIN;
            if rem_10_min < 2 {
                wrapped + 18 * ten_min_blocks
            } else {
                let extra_minutes = (rem_10_min - 2) / DF_FRAMES_PER_MIN;
                wrapped + 18 * ten_min_blocks + 2 * extra_minutes
            }
        } else {
            wrapped
        };
        let frames = (adjusted % fps) as u8;
        let total_seconds = adjusted / fps;
        let seconds = (total_seconds % SECONDS_PER_MINUTE) as u8;
        let total_minutes = total_seconds / SECONDS_PER_MINUTE;
        let minutes = (total_minutes % MINUTES_PER_HOUR) as u8;
        let hours = ((total_minutes / MINUTES_PER_HOUR) % HOURS_PER_DAY) as u8;
        Self {
            hours,
            minutes,
            seconds,
            frames,
            drop_frame: rate.is_drop_frame(),
        }
    }

    pub fn to_seconds(self, rate: FrameRate) -> Result<f64, TimecodePllError> {
        let total_frames = self.to_total_frames(rate)?;
        Ok((total_frames as f64) * rate.frame_period_seconds())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllConfig {
    pub sample_rate_hz: f64,
    pub frame_rate: FrameRate,
    pub source: TimecodeSource,
    pub loop_bandwidth_hz: f64,
    pub damping_ratio: f64,
    pub max_rate_deviation_ppm: f64,
    pub lock_phase_error_ms: f64,
    pub unlock_phase_error_ms: f64,
    pub lock_confirm_frames: u32,
    pub unlock_confirm_frames: u32,
    pub flywheel_timeout_frames: u32,
    pub max_frame_gap_frames: u32,
    pub jitter_median_window: usize,
    pub smooth_time_constant_ms: f64,
}

impl Default for PllConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            frame_rate: FrameRate::Fps2997Drop,
            source: TimecodeSource::Ltc,
            loop_bandwidth_hz: 2.0,
            damping_ratio: 0.707_106_781_186_547_6,
            max_rate_deviation_ppm: 5_000.0,
            lock_phase_error_ms: 0.5,
            unlock_phase_error_ms: 4.0,
            lock_confirm_frames: 8,
            unlock_confirm_frames: 4,
            flywheel_timeout_frames: 12,
            max_frame_gap_frames: 30,
            jitter_median_window: 5,
            smooth_time_constant_ms: 8.0,
        }
    }
}

impl PllConfig {
    pub fn validate(&self) -> Result<(), TimecodePllError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TimecodePllError::InvalidSampleRate);
        }
        if !self.loop_bandwidth_hz.is_finite()
            || self.loop_bandwidth_hz < MIN_LOOP_BANDWIDTH_HZ
            || self.loop_bandwidth_hz > MAX_LOOP_BANDWIDTH_HZ
        {
            return Err(TimecodePllError::InvalidLoopBandwidth);
        }
        if !self.damping_ratio.is_finite()
            || self.damping_ratio < MIN_DAMPING_RATIO
            || self.damping_ratio > MAX_DAMPING_RATIO
        {
            return Err(TimecodePllError::InvalidDampingRatio);
        }
        if !self.max_rate_deviation_ppm.is_finite()
            || self.max_rate_deviation_ppm < MIN_RATE_DEVIATION_PPM
            || self.max_rate_deviation_ppm > MAX_RATE_DEVIATION_PPM
        {
            return Err(TimecodePllError::InvalidRateClamp);
        }
        if !self.lock_phase_error_ms.is_finite()
            || !self.unlock_phase_error_ms.is_finite()
            || self.lock_phase_error_ms <= 0.0
            || self.unlock_phase_error_ms < self.lock_phase_error_ms
        {
            return Err(TimecodePllError::InvalidThreshold);
        }
        if self.lock_confirm_frames == 0
            || self.unlock_confirm_frames == 0
            || self.flywheel_timeout_frames == 0
            || self.max_frame_gap_frames == 0
        {
            return Err(TimecodePllError::InvalidHoldDuration);
        }
        if self.jitter_median_window == 0
            || self.jitter_median_window > MAX_MEDIAN_WINDOW
            || self.jitter_median_window.is_multiple_of(2)
        {
            return Err(TimecodePllError::InvalidWindowSize);
        }
        if !self.smooth_time_constant_ms.is_finite()
            || self.smooth_time_constant_ms < MIN_SMOOTH_TAU_MS
            || self.smooth_time_constant_ms > MAX_SMOOTH_TAU_MS
        {
            return Err(TimecodePllError::InvalidSmoothTimeConstant);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PllLockState {
    Unlocked,
    Acquiring,
    Locked,
    FlywheelHold,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PllAlarmFlags {
    pub unlock_alarm: bool,
    pub drop_frame_detected: bool,
    pub flywheel_active: bool,
    pub jitter_spike: bool,
    pub rate_clamped: bool,
    pub resync_required: bool,
    pub discontinuity: bool,
}

impl PllAlarmFlags {
    pub const fn any_active(self) -> bool {
        self.unlock_alarm
            || self.drop_frame_detected
            || self.flywheel_active
            || self.jitter_spike
            || self.rate_clamped
            || self.resync_required
            || self.discontinuity
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimecodeObservation {
    pub source: TimecodeSource,
    pub sample_index: u64,
    pub total_frames: u64,
    pub frame_rate: FrameRate,
    pub valid: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PllSnapshot {
    pub lock_state: PllLockState,
    pub estimated_position_seconds: f64,
    pub estimated_position_samples: f64,
    pub estimated_rate_ratio: f64,
    pub rate_deviation_ppm: f64,
    pub phase_error_seconds: f64,
    pub jitter_rms_seconds: f64,
    pub jitter_peak_seconds: f64,
    pub smoothed_phase_offset_seconds: f64,
    pub consecutive_locked_frames: u32,
    pub consecutive_missed_frames: u32,
    pub dropped_frames_compensated: u64,
    pub total_observations: u64,
    pub total_resyncs: u64,
    pub alarms: PllAlarmFlags,
    pub estimated_timecode: SmpteTimecode,
}

#[derive(Debug, Clone, Copy)]
struct MedianFilter {
    ring: [f64; MAX_MEDIAN_WINDOW],
    scratch: [f64; MAX_MEDIAN_WINDOW],
    window: usize,
    len: usize,
    head: usize,
}

impl MedianFilter {
    const fn new(window: usize) -> Self {
        Self {
            ring: [0.0; MAX_MEDIAN_WINDOW],
            scratch: [0.0; MAX_MEDIAN_WINDOW],
            window,
            len: 0,
            head: 0,
        }
    }

    fn reset(&mut self) {
        self.ring = [0.0; MAX_MEDIAN_WINDOW];
        self.scratch = [0.0; MAX_MEDIAN_WINDOW];
        self.len = 0;
        self.head = 0;
    }

    fn set_window(&mut self, window: usize) {
        self.window = window;
        self.reset();
    }

    fn push(&mut self, value: f64) -> f64 {
        if self.window == 1 {
            return value;
        }
        self.ring[self.head] = value;
        self.head += 1;
        if self.head >= self.window {
            self.head = 0;
        }
        if self.len < self.window {
            self.len += 1;
        }
        let count = self.len;
        for i in 0..count {
            self.scratch[i] = self.ring[i];
        }
        for i in 1..count {
            let key = self.scratch[i];
            let mut j = i;
            while j > 0 && self.scratch[j - 1] > key {
                self.scratch[j] = self.scratch[j - 1];
                j -= 1;
            }
            self.scratch[j] = key;
        }
        self.scratch[count / 2]
    }
}

#[derive(Debug, Clone, Copy)]
struct JitterStatsWindow {
    samples_sq: [f64; JITTER_WINDOW_CAP],
    head: usize,
    len: usize,
    sum_sq: f64,
    peak: f64,
    updates_since_resync: u32,
}

impl JitterStatsWindow {
    const fn new() -> Self {
        Self {
            samples_sq: [0.0; JITTER_WINDOW_CAP],
            head: 0,
            len: 0,
            sum_sq: 0.0,
            peak: 0.0,
            updates_since_resync: 0,
        }
    }

    fn reset(&mut self) {
        self.samples_sq = [0.0; JITTER_WINDOW_CAP];
        self.head = 0;
        self.len = 0;
        self.sum_sq = 0.0;
        self.peak = 0.0;
        self.updates_since_resync = 0;
    }

    fn push(&mut self, abs_error_seconds: f64) {
        let sq = abs_error_seconds * abs_error_seconds;
        let old = self.samples_sq[self.head];
        self.samples_sq[self.head] = sq;
        self.head = (self.head + 1) & (JITTER_WINDOW_CAP - 1);
        if self.len < JITTER_WINDOW_CAP {
            self.len += 1;
        }
        self.sum_sq = (self.sum_sq - old + sq).max(0.0);
        if abs_error_seconds > self.peak {
            self.peak = abs_error_seconds;
        }
        self.updates_since_resync += 1;
        if self.updates_since_resync >= 128 {
            self.resync_aggregates();
        }
    }

    fn resync_aggregates(&mut self) {
        let mut sum = 0.0;
        let mut max_sq = 0.0;
        for i in 0..self.len {
            let v = self.samples_sq[i];
            sum += v;
            if v > max_sq {
                max_sq = v;
            }
        }
        self.sum_sq = sum;
        self.peak = max_sq.sqrt();
        self.updates_since_resync = 0;
    }

    fn rms(&self) -> f64 {
        if self.len == 0 {
            0.0
        } else {
            (self.sum_sq / (self.len as f64)).sqrt()
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TimecodePllDsp {
    config: PllConfig,
    kp: f64,
    ki: f64,
    max_rate_delta: f64,
    lock_phase_error_sec: f64,
    unlock_phase_error_sec: f64,
    smooth_coeff_per_sample: f64,
    lock_state: PllLockState,
    initialized: bool,
    current_sample_index: u64,
    last_observation_sample: u64,
    last_observed_frame: u64,
    estimated_position_seconds: f64,
    integrator_rate_delta: f64,
    estimated_rate_ratio: f64,
    last_phase_error_seconds: f64,
    smoothed_phase_offset_seconds: f64,
    consecutive_locked_frames: u32,
    consecutive_unlock_frames: u32,
    consecutive_missed_frames: u32,
    dropped_frames_compensated: u64,
    total_observations: u64,
    total_resyncs: u64,
    alarms: PllAlarmFlags,
    median_filter: MedianFilter,
    jitter_stats: JitterStatsWindow,
}

impl TimecodePllDsp {
    pub fn new(config: PllConfig) -> Result<Self, TimecodePllError> {
        config.validate()?;
        let (kp, ki, max_rate_delta, lock_sec, unlock_sec, smooth_coeff) =
            Self::derive_coefficients(&config);
        Ok(Self {
            median_filter: MedianFilter::new(config.jitter_median_window),
            jitter_stats: JitterStatsWindow::new(),
            config,
            kp,
            ki,
            max_rate_delta,
            lock_phase_error_sec: lock_sec,
            unlock_phase_error_sec: unlock_sec,
            smooth_coeff_per_sample: smooth_coeff,
            lock_state: PllLockState::Unlocked,
            initialized: false,
            current_sample_index: 0,
            last_observation_sample: 0,
            last_observed_frame: 0,
            estimated_position_seconds: 0.0,
            integrator_rate_delta: 0.0,
            estimated_rate_ratio: 1.0,
            last_phase_error_seconds: 0.0,
            smoothed_phase_offset_seconds: 0.0,
            consecutive_locked_frames: 0,
            consecutive_unlock_frames: 0,
            consecutive_missed_frames: 0,
            dropped_frames_compensated: 0,
            total_observations: 0,
            total_resyncs: 0,
            alarms: PllAlarmFlags::default(),
        })
    }

    fn derive_coefficients(config: &PllConfig) -> (f64, f64, f64, f64, f64, f64) {
        let dt = config.frame_rate.frame_period_seconds();
        let zeta = config.damping_ratio;
        let denom = zeta + 1.0 / (4.0 * zeta);
        let omega_n = (config.loop_bandwidth_hz * core::f64::consts::TAU) / denom;
        let kp = (2.0 * zeta * omega_n * dt).clamp(0.01, 0.55);
        let ki = (omega_n * omega_n * dt).clamp(0.0001, 1.5);
        let max_rate_delta = config.max_rate_deviation_ppm * 1.0e-6;
        let lock_sec = config.lock_phase_error_ms * 1.0e-3;
        let unlock_sec = config.unlock_phase_error_ms * 1.0e-3;
        let tau_sec = config.smooth_time_constant_ms * 1.0e-3;
        let smooth_coeff = 1.0 - (-1.0 / (config.sample_rate_hz * tau_sec)).exp();
        (kp, ki, max_rate_delta, lock_sec, unlock_sec, smooth_coeff)
    }

    pub const fn config(&self) -> PllConfig {
        self.config
    }

    pub fn set_frame_rate(&mut self, frame_rate: FrameRate) {
        if self.config.frame_rate != frame_rate {
            self.config.frame_rate = frame_rate;
            let (kp, ki, max_rate_delta, lock_sec, unlock_sec, smooth_coeff) =
                Self::derive_coefficients(&self.config);
            self.kp = kp;
            self.ki = ki;
            self.max_rate_delta = max_rate_delta;
            self.lock_phase_error_sec = lock_sec;
            self.unlock_phase_error_sec = unlock_sec;
            self.smooth_coeff_per_sample = smooth_coeff;
            self.alarms.resync_required = true;
            self.initialized = false;
            self.lock_state = PllLockState::Unlocked;
            self.consecutive_locked_frames = 0;
            self.consecutive_unlock_frames = 0;
        }
    }

    pub const fn set_source(&mut self, source: TimecodeSource) {
        self.config.source = source;
    }

    pub fn reconfigure(&mut self, config: PllConfig) -> Result<(), TimecodePllError> {
        config.validate()?;
        let window_changed = config.jitter_median_window != self.config.jitter_median_window;
        let rate_changed = config.frame_rate != self.config.frame_rate;
        let (kp, ki, max_rate_delta, lock_sec, unlock_sec, smooth_coeff) =
            Self::derive_coefficients(&config);
        self.config = config;
        self.kp = kp;
        self.ki = ki;
        self.max_rate_delta = max_rate_delta;
        self.lock_phase_error_sec = lock_sec;
        self.unlock_phase_error_sec = unlock_sec;
        self.smooth_coeff_per_sample = smooth_coeff;
        if window_changed {
            self.median_filter.set_window(config.jitter_median_window);
        }
        if rate_changed {
            self.initialized = false;
            self.lock_state = PllLockState::Unlocked;
            self.consecutive_locked_frames = 0;
            self.consecutive_unlock_frames = 0;
            self.alarms.resync_required = true;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.lock_state = PllLockState::Unlocked;
        self.initialized = false;
        self.current_sample_index = 0;
        self.last_observation_sample = 0;
        self.last_observed_frame = 0;
        self.estimated_position_seconds = 0.0;
        self.integrator_rate_delta = 0.0;
        self.estimated_rate_ratio = 1.0;
        self.last_phase_error_seconds = 0.0;
        self.smoothed_phase_offset_seconds = 0.0;
        self.consecutive_locked_frames = 0;
        self.consecutive_unlock_frames = 0;
        self.consecutive_missed_frames = 0;
        self.dropped_frames_compensated = 0;
        self.total_observations = 0;
        self.total_resyncs = 0;
        self.alarms = PllAlarmFlags::default();
        self.median_filter.reset();
        self.jitter_stats.reset();
    }

    pub fn push_observation(
        &mut self,
        obs: TimecodeObservation,
    ) -> Result<PllSnapshot, TimecodePllError> {
        if self.initialized && obs.sample_index < self.current_sample_index {
            return Err(TimecodePllError::FrameOrderRegression);
        }
        if obs.frame_rate != self.config.frame_rate {
            self.set_frame_rate(obs.frame_rate);
        }
        self.config.source = obs.source;

        if self.initialized && obs.sample_index > self.current_sample_index {
            let delta = obs.sample_index - self.current_sample_index;
            self.advance_internal(delta);
        }

        self.total_observations = self.total_observations.saturating_add(1);

        if !obs.valid {
            self.handle_missed_frame();
            return Ok(self.snapshot());
        }

        let obs_seconds = (obs.total_frames as f64) * self.config.frame_rate.frame_period_seconds();
        if !obs_seconds.is_finite() {
            return Err(TimecodePllError::NonFiniteSample);
        }

        if !self.initialized {
            self.initialized = true;
            self.current_sample_index = obs.sample_index;
            self.last_observation_sample = obs.sample_index;
            self.last_observed_frame = obs.total_frames;
            self.estimated_position_seconds = obs_seconds;
            self.integrator_rate_delta = 0.0;
            self.estimated_rate_ratio = 1.0;
            self.last_phase_error_seconds = 0.0;
            self.smoothed_phase_offset_seconds = 0.0;
            self.consecutive_locked_frames = 0;
            self.consecutive_unlock_frames = 0;
            self.consecutive_missed_frames = 0;
            self.lock_state = PllLockState::Acquiring;
            self.alarms = PllAlarmFlags::default();
            self.median_filter.reset();
            self.jitter_stats.reset();
            return Ok(self.snapshot());
        }

        let frame_delta_signed = obs.total_frames as i128 - self.last_observed_frame as i128;
        let max_gap = i128::from(self.config.max_frame_gap_frames);
        self.alarms.drop_frame_detected = false;
        self.alarms.discontinuity = false;
        self.alarms.resync_required = false;
        self.alarms.jitter_spike = false;
        self.alarms.flywheel_active = false;

        if frame_delta_signed < 0 || frame_delta_signed > max_gap {
            self.total_resyncs = self.total_resyncs.saturating_add(1);
            self.estimated_position_seconds = obs_seconds;
            self.last_observed_frame = obs.total_frames;
            self.last_observation_sample = obs.sample_index;
            self.last_phase_error_seconds = 0.0;
            self.smoothed_phase_offset_seconds = 0.0;
            self.consecutive_locked_frames = 0;
            self.consecutive_unlock_frames = 0;
            self.consecutive_missed_frames = 0;
            self.lock_state = PllLockState::Acquiring;
            self.alarms.discontinuity = true;
            self.alarms.resync_required = true;
            self.alarms.unlock_alarm = true;
            self.median_filter.reset();
            return Ok(self.snapshot());
        }

        if frame_delta_signed > 1 {
            let dropped = (frame_delta_signed - 1) as u64;
            self.dropped_frames_compensated =
                self.dropped_frames_compensated.saturating_add(dropped);
            self.alarms.drop_frame_detected = true;
            self.alarms.flywheel_active = true;
        }

        let raw_phase_error = obs_seconds - self.estimated_position_seconds;
        if !raw_phase_error.is_finite() {
            return Err(TimecodePllError::NonFiniteSample);
        }

        let abs_raw_error = raw_phase_error.abs();
        self.jitter_stats.push(abs_raw_error);
        let filtered_error = self.median_filter.push(raw_phase_error);
        let spike_threshold = self.unlock_phase_error_sec * 2.5;
        if (raw_phase_error - filtered_error).abs() > spike_threshold
            && abs_raw_error > spike_threshold
        {
            self.alarms.jitter_spike = true;
        }

        let dt_samples = obs
            .sample_index
            .saturating_sub(self.last_observation_sample);
        let dt_frames = if dt_samples > 0 {
            let dt_sec = (dt_samples as f64) / self.config.sample_rate_hz;
            (dt_sec / self.config.frame_rate.frame_period_seconds()).clamp(0.25, max_gap as f64)
        } else {
            1.0
        };

        let integrator_step = self.ki * filtered_error * dt_frames;
        let unclamped_integrator = self.integrator_rate_delta + integrator_step;
        let clamped_integrator =
            unclamped_integrator.clamp(-self.max_rate_delta, self.max_rate_delta);

        let same_direction_sat = (unclamped_integrator > self.max_rate_delta
            && integrator_step > 0.0)
            || (unclamped_integrator < -self.max_rate_delta && integrator_step < 0.0);
        if !same_direction_sat {
            self.integrator_rate_delta = clamped_integrator;
        }

        let target_rate_delta = self
            .integrator_rate_delta
            .clamp(-self.max_rate_delta, self.max_rate_delta);
        self.alarms.rate_clamped = unclamped_integrator.abs() > self.max_rate_delta;
        self.estimated_rate_ratio = 1.0 + target_rate_delta;

        let phase_correction = self.kp * filtered_error;
        self.estimated_position_seconds += phase_correction;
        if frame_delta_signed > 1 {
            self.smoothed_phase_offset_seconds =
                (self.smoothed_phase_offset_seconds + (filtered_error - phase_correction)).clamp(
                    -self.config.frame_rate.frame_period_seconds() * 2.0,
                    self.config.frame_rate.frame_period_seconds() * 2.0,
                );
        }
        self.last_phase_error_seconds = raw_phase_error;
        self.last_observed_frame = obs.total_frames;
        self.last_observation_sample = obs.sample_index;
        self.consecutive_missed_frames = 0;

        let err_for_lock = filtered_error.abs();
        if err_for_lock <= self.lock_phase_error_sec {
            self.consecutive_locked_frames = self.consecutive_locked_frames.saturating_add(1);
            self.consecutive_unlock_frames = 0;
            if self.consecutive_locked_frames >= self.config.lock_confirm_frames {
                self.lock_state = PllLockState::Locked;
                self.alarms.unlock_alarm = false;
            } else if self.lock_state != PllLockState::Locked {
                self.lock_state = PllLockState::Acquiring;
            }
        } else if err_for_lock >= self.unlock_phase_error_sec {
            self.consecutive_unlock_frames = self.consecutive_unlock_frames.saturating_add(1);
            self.consecutive_locked_frames = 0;
            if self.consecutive_unlock_frames >= self.config.unlock_confirm_frames {
                self.lock_state = PllLockState::Unlocked;
                self.alarms.unlock_alarm = true;
            } else if self.lock_state == PllLockState::Locked {
                self.lock_state = PllLockState::FlywheelHold;
                self.alarms.flywheel_active = true;
            }
        } else {
            self.consecutive_unlock_frames = 0;
            if self.lock_state == PllLockState::FlywheelHold {
                self.lock_state = PllLockState::Acquiring;
            }
        }

        Ok(self.snapshot())
    }

    pub fn advance_samples(&mut self, frame_count: u64) -> PllSnapshot {
        self.advance_internal(frame_count);
        self.snapshot()
    }

    pub fn process_sample_clock(
        &mut self,
        sample_count: usize,
        out_positions_seconds: &mut [f64],
        out_rates: &mut [f64],
    ) -> Result<PllSnapshot, TimecodePllError> {
        if out_positions_seconds.len() < sample_count || out_rates.len() < sample_count {
            return Err(TimecodePllError::BufferLengthMismatch);
        }
        let inv_sr = 1.0 / self.config.sample_rate_hz;
        let smooth_alpha = self.smooth_coeff_per_sample;
        for i in 0..sample_count {
            let step_offset = self.smoothed_phase_offset_seconds * smooth_alpha;
            self.smoothed_phase_offset_seconds -= step_offset;
            self.estimated_position_seconds += self.estimated_rate_ratio * inv_sr + step_offset;
            self.current_sample_index = self.current_sample_index.saturating_add(1);
            out_positions_seconds[i] = self.estimated_position_seconds;
            out_rates[i] = self.estimated_rate_ratio;
        }
        self.check_flywheel_timeout();
        Ok(self.snapshot())
    }

    fn advance_internal(&mut self, frame_count: u64) {
        if frame_count == 0 {
            return;
        }
        self.current_sample_index = self.current_sample_index.saturating_add(frame_count);
        let dt_sec = (frame_count as f64) / self.config.sample_rate_hz;
        self.estimated_position_seconds += self.estimated_rate_ratio * dt_sec;
        let decay = (1.0 - self.smooth_coeff_per_sample).powf(frame_count as f64);
        let applied = self.smoothed_phase_offset_seconds * (1.0 - decay);
        self.smoothed_phase_offset_seconds *= decay;
        self.estimated_position_seconds += applied;
        if self.smoothed_phase_offset_seconds.abs() < 1.0e-12 {
            self.smoothed_phase_offset_seconds = 0.0;
        }
        self.check_flywheel_timeout();
    }

    fn handle_missed_frame(&mut self) {
        self.consecutive_missed_frames = self.consecutive_missed_frames.saturating_add(1);
        self.dropped_frames_compensated = self.dropped_frames_compensated.saturating_add(1);
        self.consecutive_locked_frames = 0;
        self.alarms.drop_frame_detected = true;
        if self.consecutive_missed_frames >= self.config.flywheel_timeout_frames {
            self.lock_state = PllLockState::Unlocked;
            self.alarms.flywheel_active = false;
            self.alarms.unlock_alarm = true;
        } else if self.initialized {
            self.lock_state = PllLockState::FlywheelHold;
            self.alarms.flywheel_active = true;
        }
    }

    fn check_flywheel_timeout(&mut self) {
        if !self.initialized {
            return;
        }
        let elapsed_samples = self
            .current_sample_index
            .saturating_sub(self.last_observation_sample);
        let period_samples = self
            .config
            .frame_rate
            .frame_period_samples(self.config.sample_rate_hz);
        if period_samples <= 0.0 {
            return;
        }
        let missed_est = (elapsed_samples as f64) / period_samples;
        if missed_est >= f64::from(self.config.flywheel_timeout_frames) {
            self.lock_state = PllLockState::Unlocked;
            self.alarms.flywheel_active = false;
            self.alarms.unlock_alarm = true;
        } else if missed_est >= 2.0 && self.lock_state == PllLockState::Locked {
            self.lock_state = PllLockState::FlywheelHold;
            self.alarms.flywheel_active = true;
        }
    }

    pub const fn estimate_next_sample_delta(&self) -> f64 {
        self.estimated_rate_ratio
    }

    pub fn snapshot(&self) -> PllSnapshot {
        let rate = self.config.frame_rate;
        let est_frames =
            (self.estimated_position_seconds.max(0.0) * rate.nominal_fps()).round() as u64;
        let estimated_timecode = SmpteTimecode::from_total_frames(est_frames, rate);
        PllSnapshot {
            lock_state: self.lock_state,
            estimated_position_seconds: self.estimated_position_seconds,
            estimated_position_samples: self.estimated_position_seconds
                * self.config.sample_rate_hz,
            estimated_rate_ratio: self.estimated_rate_ratio,
            rate_deviation_ppm: (self.estimated_rate_ratio - 1.0) * 1.0e6,
            phase_error_seconds: self.last_phase_error_seconds,
            jitter_rms_seconds: self.jitter_stats.rms(),
            jitter_peak_seconds: self.jitter_stats.peak,
            smoothed_phase_offset_seconds: self.smoothed_phase_offset_seconds,
            consecutive_locked_frames: self.consecutive_locked_frames,
            consecutive_missed_frames: self.consecutive_missed_frames,
            dropped_frames_compensated: self.dropped_frames_compensated,
            total_observations: self.total_observations,
            total_resyncs: self.total_resyncs,
            alarms: self.alarms,
            estimated_timecode,
        }
    }
}

#[cfg(test)]
mod tests;
