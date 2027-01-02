#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const QUEUE_CAPACITY: usize = MAX_LOOKAHEAD_SAMPLES + 2;
const DELAY_CAPACITY: usize = MAX_LOOKAHEAD_SAMPLES + 1;
const SMOOTHER_CAPACITY: usize = MAX_LOOKAHEAD_SAMPLES + 1;
const SMOOTHER_REFRESH_INTERVAL: u32 = 4096;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_CEILING_DB: f32 = -24.0;
const MAX_CEILING_DB: f32 = 0.0;
const MIN_THRESHOLD_DB: f32 = -36.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_INPUT_GAIN_DB: f32 = -24.0;
const MAX_INPUT_GAIN_DB: f32 = 36.0;
const MIN_LOOKAHEAD_MS: f32 = 0.0;
const MAX_LOOKAHEAD_MS: f32 = 10.0;
const MIN_FAST_RELEASE_MS: f32 = 1.0;
const MAX_FAST_RELEASE_MS: f32 = 250.0;
const MIN_SLOW_RELEASE_MS: f32 = 20.0;
const MAX_SLOW_RELEASE_MS: f32 = 4_000.0;
const SLOW_ATTACK_MS: f32 = 35.0;
const GAIN_FLOOR_LINEAR: f32 = 1.0e-5;
const PEAK_FLOOR_LINEAR: f32 = 1.0e-12;
const LN_2: f32 = core::f32::consts::LN_2;
const LN_10: f32 = core::f32::consts::LN_10;
const INV_LN_2: f32 = core::f32::consts::LOG2_E;
const DB_TO_LN_FACTOR: f32 = LN_10 / 20.0;
const LN_TO_DB_FACTOR: f32 = 20.0 / LN_10;

fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if x < f { f - 1.0 } else { f }
}

fn round_usize(x: f32) -> usize {
    if x <= 0.0 {
        return 0;
    }
    floor_f32(x + 0.5) as usize
}

fn ldexp_pow2_f32(k: i32) -> f32 {
    if k < -126 {
        return 0.0;
    }
    if k > 127 {
        return f32::MAX;
    }
    let biased = (k + 127) as u32;
    f32::from_bits(biased << 23)
}

pub fn exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        if x.is_nan() {
            return f32::NAN;
        }
        return if x.is_sign_positive() {
            f32::INFINITY
        } else {
            0.0
        };
    }
    if x < -87.0 {
        return 0.0;
    }
    if x > 88.0 {
        return f32::MAX;
    }
    let k_f = floor_f32(x * INV_LN_2 + 0.5);
    let k = k_f as i32;
    let r = x - k_f * LN_2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * (0.5
            + r * (0.166_666_67 + r * (0.041_666_668 + r * (0.008_333_334 + r * 0.001_388_889))));
    poly * ldexp_pow2_f32(k)
}

pub fn ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return f32::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 23) & 0xff) as i32;
    let frac = bits & 0x007f_ffff;
    let mut exponent = exp_raw - 127;
    let mut mantissa = f32::from_bits(0x3f80_0000 | frac);
    if mantissa > core::f32::consts::SQRT_2 {
        mantissa *= 0.5;
        exponent += 1;
    }
    let t = (mantissa - 1.0) / (mantissa + 1.0);
    let t2 = t * t;
    let series = 2.0
        * t
        * (1.0
            + t2 * (0.333_333_34
                + t2 * (0.2 + t2 * (0.142_857_15 + t2 * (0.111_111_11 + t2 * 0.090_909_09)))));
    (exponent as f32) * LN_2 + series
}

pub fn db_to_linear(db: f32) -> f32 {
    exp_f32(db * DB_TO_LN_FACTOR)
}

pub fn linear_to_db(linear: f32) -> f32 {
    let clamped = if linear < PEAK_FLOOR_LINEAR {
        PEAK_FLOOR_LINEAR
    } else {
        linear
    };
    ln_f32(clamped) * LN_TO_DB_FACTOR
}

fn time_constant_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = (time_ms * 0.001) * sample_rate_hz;
    if samples <= 1.0e-6 {
        return 0.0;
    }
    exp_f32(-1.0 / samples)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterError {
    InvalidSampleRate,
    InvalidCeilingDb,
    InvalidThresholdDb,
    InvalidInputGainDb,
    InvalidLookaheadMs,
    InvalidReleaseMs,
    InvalidStereoLink,
    InvalidAdaptiveSensitivity,
    BufferLengthMismatch,
    NonFiniteSample,
}

impl LimiterError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效或超出支持范围",
            Self::InvalidCeilingDb => "天花板电平无效或超出允许范围",
            Self::InvalidThresholdDb => "阈值电平无效或高于天花板电平",
            Self::InvalidInputGainDb => "输入增益无效或超出允许范围",
            Self::InvalidLookaheadMs => "前瞻时间无效或超出固定缓冲容量上限",
            Self::InvalidReleaseMs => "快慢双级释放时间无效或慢释放小于快释放",
            Self::InvalidStereoLink => "立体声耦合系数无效或超出零到一范围",
            Self::InvalidAdaptiveSensitivity => "程序自适应灵敏度无效或超出零到一范围",
            Self::BufferLengthMismatch => "左右声道音频缓冲区长度不一致",
            Self::NonFiniteSample => "输入音频包含非有限浮点采样",
        }
    }
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for LimiterError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BrickwallLimiterConfig {
    pub sample_rate_hz: f32,
    pub ceiling_db: f32,
    pub threshold_db: f32,
    pub input_gain_db: f32,
    pub lookahead_ms: f32,
    pub fast_release_ms: f32,
    pub slow_release_ms: f32,
    pub adaptive_sensitivity: f32,
    pub stereo_link: f32,
    pub hard_clip_guard: bool,
}

impl Default for BrickwallLimiterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            ceiling_db: -0.3,
            threshold_db: -0.3,
            input_gain_db: 0.0,
            lookahead_ms: 3.0,
            fast_release_ms: 15.0,
            slow_release_ms: 250.0,
            adaptive_sensitivity: 0.65,
            stereo_link: 1.0,
            hard_clip_guard: true,
        }
    }
}

impl BrickwallLimiterConfig {
    pub fn max_lookahead_capacity() -> usize {
        MAX_LOOKAHEAD_SAMPLES
    }

    pub fn lookahead_samples(&self) -> Result<usize, LimiterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(LimiterError::InvalidSampleRate);
        }
        if !self.lookahead_ms.is_finite()
            || self.lookahead_ms < MIN_LOOKAHEAD_MS
            || self.lookahead_ms > MAX_LOOKAHEAD_MS
        {
            return Err(LimiterError::InvalidLookaheadMs);
        }
        let samples = round_usize((self.lookahead_ms * 0.001) * self.sample_rate_hz);
        if samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(LimiterError::InvalidLookaheadMs);
        }
        Ok(samples)
    }

    pub fn validate(&self) -> Result<(), LimiterError> {
        let _ = self.lookahead_samples()?;
        if !self.ceiling_db.is_finite()
            || self.ceiling_db < MIN_CEILING_DB
            || self.ceiling_db > MAX_CEILING_DB
        {
            return Err(LimiterError::InvalidCeilingDb);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
            || self.threshold_db > self.ceiling_db
        {
            return Err(LimiterError::InvalidThresholdDb);
        }
        if !self.input_gain_db.is_finite()
            || self.input_gain_db < MIN_INPUT_GAIN_DB
            || self.input_gain_db > MAX_INPUT_GAIN_DB
        {
            return Err(LimiterError::InvalidInputGainDb);
        }
        if !self.fast_release_ms.is_finite()
            || !self.slow_release_ms.is_finite()
            || self.fast_release_ms < MIN_FAST_RELEASE_MS
            || self.fast_release_ms > MAX_FAST_RELEASE_MS
            || self.slow_release_ms < MIN_SLOW_RELEASE_MS
            || self.slow_release_ms > MAX_SLOW_RELEASE_MS
            || self.slow_release_ms < self.fast_release_ms
        {
            return Err(LimiterError::InvalidReleaseMs);
        }
        if !self.adaptive_sensitivity.is_finite()
            || self.adaptive_sensitivity < 0.0
            || self.adaptive_sensitivity > 1.0
        {
            return Err(LimiterError::InvalidAdaptiveSensitivity);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(LimiterError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct MonotonicPeakQueue {
    indices: [u64; QUEUE_CAPACITY],
    values: [f32; QUEUE_CAPACITY],
    head: usize,
    tail: usize,
    len: usize,
    window_size: usize,
}

impl MonotonicPeakQueue {
    pub fn new(window_size: usize) -> Self {
        let clamped_window = if window_size == 0 {
            1
        } else if window_size > MAX_LOOKAHEAD_SAMPLES + 1 {
            MAX_LOOKAHEAD_SAMPLES + 1
        } else {
            window_size
        };
        Self {
            indices: [0; QUEUE_CAPACITY],
            values: [0.0; QUEUE_CAPACITY],
            head: 0,
            tail: 0,
            len: 0,
            window_size: clamped_window,
        }
    }

    pub fn set_window_size(&mut self, window_size: usize) {
        self.window_size = if window_size == 0 {
            1
        } else if window_size > MAX_LOOKAHEAD_SAMPLES + 1 {
            MAX_LOOKAHEAD_SAMPLES + 1
        } else {
            window_size
        };
        self.reset();
    }

    pub fn window_size(&self) -> usize {
        self.window_size
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
    }

    pub fn current_max(&self) -> f32 {
        if self.len == 0 {
            0.0
        } else {
            self.values[self.head]
        }
    }

    pub fn push(&mut self, sample_index: u64, value: f32) -> f32 {
        let abs_val = if value.is_finite() { value.abs() } else { 0.0 };
        while self.len > 0 {
            let back_pos = if self.tail == 0 {
                QUEUE_CAPACITY - 1
            } else {
                self.tail - 1
            };
            if self.values[back_pos] <= abs_val {
                self.tail = back_pos;
                self.len -= 1;
            } else {
                break;
            }
        }
        if self.len < QUEUE_CAPACITY {
            self.indices[self.tail] = sample_index;
            self.values[self.tail] = abs_val;
            self.tail = (self.tail + 1) % QUEUE_CAPACITY;
            self.len += 1;
        }
        let span = self.window_size as u64;
        while self.len > 0 {
            let oldest_idx = self.indices[self.head];
            if sample_index >= oldest_idx.saturating_add(span) {
                self.head = (self.head + 1) % QUEUE_CAPACITY;
                self.len -= 1;
            } else {
                break;
            }
        }
        self.current_max()
    }
}

#[derive(Debug, Clone)]
struct StereoLookaheadDelay {
    left: [f32; DELAY_CAPACITY],
    right: [f32; DELAY_CAPACITY],
    write_pos: usize,
    delay_samples: usize,
}

impl StereoLookaheadDelay {
    fn new(delay_samples: usize) -> Self {
        let clamped = if delay_samples > MAX_LOOKAHEAD_SAMPLES {
            MAX_LOOKAHEAD_SAMPLES
        } else {
            delay_samples
        };
        Self {
            left: [0.0; DELAY_CAPACITY],
            right: [0.0; DELAY_CAPACITY],
            write_pos: 0,
            delay_samples: clamped,
        }
    }

    fn set_delay(&mut self, delay_samples: usize) {
        self.delay_samples = if delay_samples > MAX_LOOKAHEAD_SAMPLES {
            MAX_LOOKAHEAD_SAMPLES
        } else {
            delay_samples
        };
        self.reset();
    }

    fn reset(&mut self) {
        self.left = [0.0; DELAY_CAPACITY];
        self.right = [0.0; DELAY_CAPACITY];
        self.write_pos = 0;
    }

    fn push_and_pop(&mut self, in_l: f32, in_r: f32) -> (f32, f32) {
        if self.delay_samples == 0 {
            return (in_l, in_r);
        }
        let read_pos = (self.write_pos + DELAY_CAPACITY - self.delay_samples) % DELAY_CAPACITY;
        let out_l = self.left[read_pos];
        let out_r = self.right[read_pos];
        self.left[self.write_pos] = in_l;
        self.right[self.write_pos] = in_r;
        self.write_pos = (self.write_pos + 1) % DELAY_CAPACITY;
        (out_l, out_r)
    }
}

#[derive(Debug, Clone)]
struct MovingAverageSmoother {
    buffer: [f32; SMOOTHER_CAPACITY],
    pos: usize,
    len: usize,
    sum: f64,
    ticks_since_refresh: u32,
}

impl MovingAverageSmoother {
    fn new(len: usize) -> Self {
        let clamped = if len == 0 {
            1
        } else if len > SMOOTHER_CAPACITY {
            SMOOTHER_CAPACITY
        } else {
            len
        };
        Self {
            buffer: [1.0; SMOOTHER_CAPACITY],
            pos: 0,
            len: clamped,
            sum: clamped as f64,
            ticks_since_refresh: 0,
        }
    }

    fn set_len(&mut self, len: usize) {
        self.len = if len == 0 {
            1
        } else if len > SMOOTHER_CAPACITY {
            SMOOTHER_CAPACITY
        } else {
            len
        };
        self.reset();
    }

    fn reset(&mut self) {
        self.buffer = [1.0; SMOOTHER_CAPACITY];
        self.pos = 0;
        self.sum = self.len as f64;
        self.ticks_since_refresh = 0;
    }

    fn process(&mut self, input: f32) -> f32 {
        if self.len <= 1 {
            return input;
        }
        let old = self.buffer[self.pos] as f64;
        self.buffer[self.pos] = input;
        self.sum += (input as f64) - old;
        self.pos = (self.pos + 1) % self.len;
        self.ticks_since_refresh = self.ticks_since_refresh.wrapping_add(1);
        if self.ticks_since_refresh >= SMOOTHER_REFRESH_INTERVAL {
            let mut exact_sum = 0.0f64;
            let mut idx = 0;
            while idx < self.len {
                exact_sum += self.buffer[idx] as f64;
                idx += 1;
            }
            self.sum = exact_sum;
            self.ticks_since_refresh = 0;
        }
        let avg = (self.sum / (self.len as f64)) as f32;
        avg.clamp(GAIN_FLOOR_LINEAR, 1.0)
    }
}

#[derive(Debug, Clone, Copy)]
struct DualStageReleaseChannel {
    fast_gr_db: f32,
    slow_gr_db: f32,
}

impl DualStageReleaseChannel {
    fn new() -> Self {
        Self {
            fast_gr_db: 0.0,
            slow_gr_db: 0.0,
        }
    }

    fn reset(&mut self) {
        self.fast_gr_db = 0.0;
        self.slow_gr_db = 0.0;
    }

    fn process(
        &mut self,
        target_gr_db: f32,
        fast_release_coeff: f32,
        slow_attack_coeff: f32,
        slow_release_coeff: f32,
        adaptive_sensitivity: f32,
    ) -> f32 {
        let clamped_target = if target_gr_db < 0.0 {
            0.0
        } else {
            target_gr_db
        };

        if clamped_target >= self.fast_gr_db {
            self.fast_gr_db = clamped_target;
        } else {
            self.fast_gr_db =
                clamped_target + fast_release_coeff * (self.fast_gr_db - clamped_target);
        }

        if clamped_target >= self.slow_gr_db {
            self.slow_gr_db =
                clamped_target + slow_attack_coeff * (self.slow_gr_db - clamped_target);
        } else {
            self.slow_gr_db =
                clamped_target + slow_release_coeff * (self.slow_gr_db - clamped_target);
        }

        let adaptive_slow = self.slow_gr_db * adaptive_sensitivity;
        let combined = if adaptive_slow > self.fast_gr_db {
            adaptive_slow
        } else {
            self.fast_gr_db
        };
        if combined < clamped_target {
            clamped_target
        } else {
            combined
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterMeterSnapshot {
    pub gain_reduction_db: f32,
    pub max_gain_reduction_db: f32,
    pub fast_release_gr_db: f32,
    pub slow_release_gr_db: f32,
    pub input_peak_linear: f32,
    pub output_peak_linear: f32,
    pub ceiling_linear: f32,
    pub lookahead_latency_samples: usize,
    pub clip_guard_activations: u64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone)]
pub struct BrickwallLookaheadLimiter {
    config: BrickwallLimiterConfig,
    lookahead_samples: usize,
    input_gain_linear: f32,
    threshold_linear: f32,
    ceiling_linear: f32,
    makeup_linear: f32,
    fast_release_coeff: f32,
    slow_attack_coeff: f32,
    slow_release_coeff: f32,
    peak_queue_l: MonotonicPeakQueue,
    peak_queue_r: MonotonicPeakQueue,
    delay_line: StereoLookaheadDelay,
    release_l: DualStageReleaseChannel,
    release_r: DualStageReleaseChannel,
    smoother_l: MovingAverageSmoother,
    smoother_r: MovingAverageSmoother,
    sample_index: u64,
    current_gr_db: f32,
    max_gr_db: f32,
    input_peak_linear: f32,
    output_peak_linear: f32,
    clip_guard_activations: u64,
}

impl BrickwallLookaheadLimiter {
    pub fn new(config: BrickwallLimiterConfig) -> Result<Self, LimiterError> {
        config.validate()?;
        let lookahead_samples = config.lookahead_samples()?;
        let window_size = lookahead_samples + 1;
        let input_gain_linear = db_to_linear(config.input_gain_db);
        let threshold_linear = db_to_linear(config.threshold_db);
        let ceiling_linear = db_to_linear(config.ceiling_db);
        let makeup_linear = if threshold_linear > GAIN_FLOOR_LINEAR {
            ceiling_linear / threshold_linear
        } else {
            1.0
        };
        let fast_release_coeff = time_constant_coeff(config.fast_release_ms, config.sample_rate_hz);
        let slow_attack_coeff = time_constant_coeff(SLOW_ATTACK_MS, config.sample_rate_hz);
        let slow_release_coeff = time_constant_coeff(config.slow_release_ms, config.sample_rate_hz);

        Ok(Self {
            config,
            lookahead_samples,
            input_gain_linear,
            threshold_linear,
            ceiling_linear,
            makeup_linear,
            fast_release_coeff,
            slow_attack_coeff,
            slow_release_coeff,
            peak_queue_l: MonotonicPeakQueue::new(window_size),
            peak_queue_r: MonotonicPeakQueue::new(window_size),
            delay_line: StereoLookaheadDelay::new(lookahead_samples),
            release_l: DualStageReleaseChannel::new(),
            release_r: DualStageReleaseChannel::new(),
            smoother_l: MovingAverageSmoother::new(window_size),
            smoother_r: MovingAverageSmoother::new(window_size),
            sample_index: 0,
            current_gr_db: 0.0,
            max_gr_db: 0.0,
            input_peak_linear: 0.0,
            output_peak_linear: 0.0,
            clip_guard_activations: 0,
        })
    }

    pub fn config(&self) -> BrickwallLimiterConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.lookahead_samples
    }

    pub fn update_config(&mut self, config: BrickwallLimiterConfig) -> Result<(), LimiterError> {
        config.validate()?;
        let new_lookahead = config.lookahead_samples()?;
        let lookahead_changed = new_lookahead != self.lookahead_samples;
        self.config = config;
        self.lookahead_samples = new_lookahead;
        self.input_gain_linear = db_to_linear(config.input_gain_db);
        self.threshold_linear = db_to_linear(config.threshold_db);
        self.ceiling_linear = db_to_linear(config.ceiling_db);
        self.makeup_linear = if self.threshold_linear > GAIN_FLOOR_LINEAR {
            self.ceiling_linear / self.threshold_linear
        } else {
            1.0
        };
        self.fast_release_coeff =
            time_constant_coeff(config.fast_release_ms, config.sample_rate_hz);
        self.slow_attack_coeff = time_constant_coeff(SLOW_ATTACK_MS, config.sample_rate_hz);
        self.slow_release_coeff =
            time_constant_coeff(config.slow_release_ms, config.sample_rate_hz);

        if lookahead_changed {
            let window_size = new_lookahead + 1;
            self.peak_queue_l.set_window_size(window_size);
            self.peak_queue_r.set_window_size(window_size);
            self.delay_line.set_delay(new_lookahead);
            self.smoother_l.set_len(window_size);
            self.smoother_r.set_len(window_size);
            self.release_l.reset();
            self.release_r.reset();
            self.sample_index = 0;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.peak_queue_l.reset();
        self.peak_queue_r.reset();
        self.delay_line.reset();
        self.release_l.reset();
        self.release_r.reset();
        self.smoother_l.reset();
        self.smoother_r.reset();
        self.sample_index = 0;
        self.reset_meters();
    }

    pub fn reset_meters(&mut self) {
        self.current_gr_db = 0.0;
        self.max_gr_db = 0.0;
        self.input_peak_linear = 0.0;
        self.output_peak_linear = 0.0;
        self.clip_guard_activations = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> Result<(f32, f32), LimiterError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(LimiterError::NonFiniteSample);
        }

        let driven_l = left * self.input_gain_linear;
        let driven_r = right * self.input_gain_linear;
        if !driven_l.is_finite() || !driven_r.is_finite() {
            return Err(LimiterError::NonFiniteSample);
        }

        let abs_l = driven_l.abs();
        let abs_r = driven_r.abs();
        let frame_in_peak = if abs_l > abs_r { abs_l } else { abs_r };
        if frame_in_peak > self.input_peak_linear {
            self.input_peak_linear = frame_in_peak;
        }

        let link = self.config.stereo_link;
        let det_l = abs_l + link * (frame_in_peak - abs_l);
        let det_r = abs_r + link * (frame_in_peak - abs_r);

        let window_peak_l = self.peak_queue_l.push(self.sample_index, det_l);
        let window_peak_r = self.peak_queue_r.push(self.sample_index, det_r);

        let target_gr_l = if window_peak_l > self.threshold_linear {
            let ratio = (self.threshold_linear / window_peak_l).clamp(GAIN_FLOOR_LINEAR, 1.0);
            -linear_to_db(ratio)
        } else {
            0.0
        };
        let target_gr_r = if window_peak_r > self.threshold_linear {
            let ratio = (self.threshold_linear / window_peak_r).clamp(GAIN_FLOOR_LINEAR, 1.0);
            -linear_to_db(ratio)
        } else {
            0.0
        };

        let env_gr_l = self.release_l.process(
            target_gr_l,
            self.fast_release_coeff,
            self.slow_attack_coeff,
            self.slow_release_coeff,
            self.config.adaptive_sensitivity,
        );
        let env_gr_r = self.release_r.process(
            target_gr_r,
            self.fast_release_coeff,
            self.slow_attack_coeff,
            self.slow_release_coeff,
            self.config.adaptive_sensitivity,
        );

        let env_gain_l = db_to_linear(-env_gr_l).clamp(GAIN_FLOOR_LINEAR, 1.0);
        let env_gain_r = db_to_linear(-env_gr_r).clamp(GAIN_FLOOR_LINEAR, 1.0);

        let smooth_gain_l = self.smoother_l.process(env_gain_l);
        let smooth_gain_r = self.smoother_r.process(env_gain_r);

        let (delayed_l, delayed_r) = self.delay_line.push_and_pop(driven_l, driven_r);

        let mut out_l = delayed_l * smooth_gain_l * self.makeup_linear;
        let mut out_r = delayed_r * smooth_gain_r * self.makeup_linear;

        if self.config.hard_clip_guard {
            let mut clipped = false;
            if out_l > self.ceiling_linear {
                out_l = self.ceiling_linear;
                clipped = true;
            } else if out_l < -self.ceiling_linear {
                out_l = -self.ceiling_linear;
                clipped = true;
            }
            if out_r > self.ceiling_linear {
                out_r = self.ceiling_linear;
                clipped = true;
            } else if out_r < -self.ceiling_linear {
                out_r = -self.ceiling_linear;
                clipped = true;
            }
            if clipped {
                self.clip_guard_activations = self.clip_guard_activations.saturating_add(1);
            }
        }

        let applied_gain = if smooth_gain_l < smooth_gain_r {
            smooth_gain_l
        } else {
            smooth_gain_r
        };
        let applied_gr_db = if applied_gain < 1.0 {
            linear_to_db(applied_gain)
        } else {
            0.0
        };
        self.current_gr_db = applied_gr_db;
        if applied_gr_db < self.max_gr_db {
            self.max_gr_db = applied_gr_db;
        }

        let out_abs_l = out_l.abs();
        let out_abs_r = out_r.abs();
        let frame_out_peak = if out_abs_l > out_abs_r {
            out_abs_l
        } else {
            out_abs_r
        };
        if frame_out_peak > self.output_peak_linear {
            self.output_peak_linear = frame_out_peak;
        }

        self.sample_index = self.sample_index.saturating_add(1);
        Ok((out_l, out_r))
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<LimiterMeterSnapshot, LimiterError> {
        if left.len() != right.len() {
            return Err(LimiterError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx])?;
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(self.meter_snapshot())
    }

    pub fn meter_snapshot(&self) -> LimiterMeterSnapshot {
        let fast_gr = if self.release_l.fast_gr_db > self.release_r.fast_gr_db {
            self.release_l.fast_gr_db
        } else {
            self.release_r.fast_gr_db
        };
        let slow_gr = if self.release_l.slow_gr_db > self.release_r.slow_gr_db {
            self.release_l.slow_gr_db
        } else {
            self.release_r.slow_gr_db
        };
        LimiterMeterSnapshot {
            gain_reduction_db: self.current_gr_db,
            max_gain_reduction_db: self.max_gr_db,
            fast_release_gr_db: fast_gr,
            slow_release_gr_db: slow_gr,
            input_peak_linear: self.input_peak_linear,
            output_peak_linear: self.output_peak_linear,
            ceiling_linear: self.ceiling_linear,
            lookahead_latency_samples: self.lookahead_samples,
            clip_guard_activations: self.clip_guard_activations,
            processed_frames: self.sample_index,
        }
    }

    pub fn diagnostic_summary(&self) -> &'static str {
        if self.clip_guard_activations > 0 {
            "限幅保护：已触发严格天花板防削波保护"
        } else if self.current_gr_db < -0.05 {
            "限幅工作：双级程序自适应释放平滑控幅中"
        } else {
            "限幅待机：输出电平低于天花板且未发生衰减"
        }
    }
}

#[cfg(test)]
mod tests;
