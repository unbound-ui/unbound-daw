#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const DEQUE_CAPACITY: usize = 512;
const DELAY_CAPACITY: usize = 512;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_CEILING_DB: f32 = -60.0;
const MAX_CEILING_DB: f32 = 0.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 24.0;
const MIN_LOOKAHEAD_MS: f32 = 0.0;
const MAX_LOOKAHEAD_MS: f32 = 10.0;
const MIN_HOLD_MS: f32 = 0.0;
const MAX_HOLD_MS: f32 = 500.0;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 5000.0;
const MIN_SOFT_KNEE_DB: f32 = 0.0;
const MAX_SOFT_KNEE_DB: f32 = 12.0;
const DENORMAL_FLOOR: f32 = 1.0e-20;
const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const DB_TO_LN: f64 = LN_10 / 20.0;
const LN_TO_DB: f64 = 20.0 / LN_10;

fn abs_f32(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

fn round_usize_f64(value: f64) -> usize {
    if value <= 0.0 || !value.is_finite() {
        0
    } else {
        (value + 0.5) as usize
    }
}

fn floor_f64(value: f64) -> f64 {
    let truncated = value as i64;
    let as_f64 = truncated as f64;
    if as_f64 > value { as_f64 - 1.0 } else { as_f64 }
}

fn exp_f64(value: f64) -> f64 {
    if !value.is_finite() {
        if value > 0.0 {
            return f64::INFINITY;
        }
        return 0.0;
    }
    if value < -700.0 {
        return 0.0;
    }
    if value > 700.0 {
        return f64::INFINITY;
    }
    let scaled = value / LN_2;
    let k_f64 = floor_f64(scaled + 0.5);
    let k = k_f64 as i64;
    let r = value - k_f64 * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1usize;
    while n <= 12 {
        term = term * r / (n as f64);
        sum += term;
        n += 1;
    }
    let mut factor = 1.0;
    let abs_k = if k < 0 { -k } else { k };
    let mut bit = 0u64;
    let mut base = 2.0;
    let mut rem = abs_k as u64;
    while rem > 0 {
        if (rem & 1) == 1 {
            factor *= base;
        }
        base *= base;
        rem >>= 1;
        bit += 1;
        if bit > 62 {
            break;
        }
    }
    if k < 0 { sum / factor } else { sum * factor }
}

fn ln_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return -1000.0;
    }
    let bits = value.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i64;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mantissa_bits);
    let exponent = exp_bits - 1023;
    let mut norm = m;
    let mut k = exponent;
    if norm > 1.414_213_562_373_095_1 {
        norm *= 0.5;
        k += 1;
    }
    let y = (norm - 1.0) / (norm + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut denom = 3.0;
    let mut i = 0usize;
    while i < 12 {
        term *= y2;
        sum += term / denom;
        denom += 2.0;
        i += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn db_to_linear(db: f32) -> f32 {
    exp_f64((db as f64) * DB_TO_LN) as f32
}

fn linear_to_db(linear: f32) -> f32 {
    if linear <= DENORMAL_FLOOR {
        -120.0
    } else {
        (ln_f64(linear as f64) * LN_TO_DB) as f32
    }
}

fn one_pole_release_coeff(release_ms: f32, sample_rate_hz: f32) -> f32 {
    let time_samples = (release_ms as f64) * 0.001 * (sample_rate_hz as f64);
    if time_samples <= 1.0 {
        0.0
    } else {
        exp_f64(-1.0 / time_samples) as f32
    }
}

fn sanitize_denormal(value: f32) -> f32 {
    if abs_f32(value) < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn catmull_rom(x0: f32, x1: f32, x2: f32, x3: f32, t: f32) -> f32 {
    let t2 = t * t;
    let t3 = t2 * t;
    let c0 = 2.0 * x1;
    let c1 = -x0 + x2;
    let c2 = 2.0 * x0 - 5.0 * x1 + 4.0 * x2 - x3;
    let c3 = -x0 + 3.0 * x1 - 3.0 * x2 + x3;
    0.5 * (c0 + c1 * t + c2 * t2 + c3 * t3)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterError {
    InvalidSampleRate,
    InvalidCeilingDb,
    InvalidDriveDb,
    InvalidLookaheadMs,
    LookaheadTooLong,
    InvalidHoldMs,
    InvalidReleaseMs,
    InvalidStereoLink,
    InvalidSoftKneeDb,
    NonFiniteSample,
    BufferLengthMismatch,
}

impl LimiterError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率参数非法，必须在 8000 至 384000 Hz 之间且为有限值",
            Self::InvalidCeilingDb => "输出天花板电平非法，必须在 -60.0 至 0.0 dB 之间且为有限值",
            Self::InvalidDriveDb => "输入增益驱动非法，必须在 -24.0 至 24.0 dB 之间且为有限值",
            Self::InvalidLookaheadMs => "前瞻时间非法，必须在 0.0 至 10.0 ms 之间且为有限值",
            Self::LookaheadTooLong => "前瞻采样点数超过固定环形缓冲区上限 512",
            Self::InvalidHoldMs => "释放保持时间非法，必须在 0.0 至 500.0 ms 之间且为有限值",
            Self::InvalidReleaseMs => "释放时间非法，必须在 1.0 至 5000.0 ms 之间且为有限值",
            Self::InvalidStereoLink => "立体声联动系数非法，必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidSoftKneeDb => "软拐点宽度非法，必须在 0.0 至 12.0 dB 之间且为有限值",
            Self::NonFiniteSample => "输入音频采样包含非有限数值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterConfig {
    pub sample_rate_hz: f32,
    pub ceiling_db: f32,
    pub drive_db: f32,
    pub lookahead_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub stereo_link: f32,
    pub soft_knee_db: f32,
    pub true_peak_4x: bool,
    pub hard_clip_safety: bool,
}

impl Default for LimiterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            ceiling_db: -1.0,
            drive_db: 0.0,
            lookahead_ms: 2.0,
            hold_ms: 10.0,
            release_ms: 80.0,
            stereo_link: 1.0,
            soft_knee_db: 0.0,
            true_peak_4x: true,
            hard_clip_safety: true,
        }
    }
}

impl LimiterConfig {
    pub fn validate(self) -> Result<usize, LimiterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(LimiterError::InvalidSampleRate);
        }
        if !self.ceiling_db.is_finite()
            || self.ceiling_db < MIN_CEILING_DB
            || self.ceiling_db > MAX_CEILING_DB
        {
            return Err(LimiterError::InvalidCeilingDb);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(LimiterError::InvalidDriveDb);
        }
        if !self.lookahead_ms.is_finite()
            || self.lookahead_ms < MIN_LOOKAHEAD_MS
            || self.lookahead_ms > MAX_LOOKAHEAD_MS
        {
            return Err(LimiterError::InvalidLookaheadMs);
        }
        let lookahead_samples =
            round_usize_f64((self.lookahead_ms as f64) * 0.001 * (self.sample_rate_hz as f64));
        if lookahead_samples >= MAX_LOOKAHEAD_SAMPLES {
            return Err(LimiterError::LookaheadTooLong);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(LimiterError::InvalidHoldMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(LimiterError::InvalidReleaseMs);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(LimiterError::InvalidStereoLink);
        }
        if !self.soft_knee_db.is_finite()
            || self.soft_knee_db < MIN_SOFT_KNEE_DB
            || self.soft_knee_db > MAX_SOFT_KNEE_DB
        {
            return Err(LimiterError::InvalidSoftKneeDb);
        }
        Ok(lookahead_samples)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f32,
    pub right: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProcessOutcome {
    pub frame: StereoFrame,
    pub gain_linear: f32,
    pub true_peak_linear: f32,
    pub safety_clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterMetrics {
    pub last_true_peak_linear: f32,
    pub last_gain_linear: f32,
    pub last_gain_reduction_db: f32,
    pub max_gain_reduction_db: f32,
    pub last_output_peak_linear: f32,
    pub clipped_safety_samples: u64,
    pub hold_active: bool,
    pub lookahead_samples: usize,
}

#[derive(Debug, Clone, Copy)]
struct DequeEntry {
    index: u64,
    value: f32,
}

impl DequeEntry {
    const fn empty() -> Self {
        Self {
            index: 0,
            value: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SlidingMaxDeque {
    ring: [DequeEntry; DEQUE_CAPACITY],
    head: usize,
    tail: usize,
    len: usize,
}

impl SlidingMaxDeque {
    pub fn new() -> Self {
        Self {
            ring: [DequeEntry::empty(); DEQUE_CAPACITY],
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    pub fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn push_and_max(&mut self, index: u64, value: f32, window_len: u64) -> f32 {
        let effective_window = if window_len == 0 { 1 } else { window_len };
        while self.len > 0 {
            let front = self.ring[self.head];
            if index.saturating_sub(front.index) >= effective_window {
                self.head = (self.head + 1) & (DEQUE_CAPACITY - 1);
                self.len -= 1;
            } else {
                break;
            }
        }
        while self.len > 0 {
            let back_idx = (self.tail + DEQUE_CAPACITY - 1) & (DEQUE_CAPACITY - 1);
            if self.ring[back_idx].value <= value {
                self.tail = back_idx;
                self.len -= 1;
            } else {
                break;
            }
        }
        if self.len < DEQUE_CAPACITY {
            self.ring[self.tail] = DequeEntry { index, value };
            self.tail = (self.tail + 1) & (DEQUE_CAPACITY - 1);
            self.len += 1;
        }
        if self.len > 0 {
            self.ring[self.head].value
        } else {
            value
        }
    }
}

impl Default for SlidingMaxDeque {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone)]
struct TruePeakEstimator4x {
    history: [f32; 4],
}

impl TruePeakEstimator4x {
    fn new() -> Self {
        Self { history: [0.0; 4] }
    }

    fn reset(&mut self) {
        self.history = [0.0; 4];
    }

    fn push(&mut self, sample: f32, oversample_4x: bool) -> f32 {
        self.history[0] = self.history[1];
        self.history[1] = self.history[2];
        self.history[2] = self.history[3];
        self.history[3] = sample;
        let mut peak = abs_f32(sample);
        if oversample_4x {
            let x0 = self.history[0];
            let x1 = self.history[1];
            let x2 = self.history[2];
            let x3 = self.history[3];
            let p_abs2 = abs_f32(x2);
            if p_abs2 > peak {
                peak = p_abs2;
            }
            let p1 = abs_f32(catmull_rom(x0, x1, x2, x3, 0.25));
            let p2 = abs_f32(catmull_rom(x0, x1, x2, x3, 0.50));
            let p3 = abs_f32(catmull_rom(x0, x1, x2, x3, 0.75));
            if p1 > peak {
                peak = p1;
            }
            if p2 > peak {
                peak = p2;
            }
            if p3 > peak {
                peak = p3;
            }
        }
        peak
    }
}

#[derive(Debug, Clone)]
struct StereoDelayLine {
    left: [f32; DELAY_CAPACITY],
    right: [f32; DELAY_CAPACITY],
    write_pos: usize,
}

impl StereoDelayLine {
    fn new() -> Self {
        Self {
            left: [0.0; DELAY_CAPACITY],
            right: [0.0; DELAY_CAPACITY],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.left = [0.0; DELAY_CAPACITY];
        self.right = [0.0; DELAY_CAPACITY];
        self.write_pos = 0;
    }

    fn push_read(&mut self, in_left: f32, in_right: f32, delay_samples: usize) -> StereoFrame {
        if delay_samples == 0 {
            return StereoFrame {
                left: in_left,
                right: in_right,
            };
        }
        let clamped_delay = if delay_samples >= DELAY_CAPACITY {
            DELAY_CAPACITY - 1
        } else {
            delay_samples
        };
        self.left[self.write_pos] = in_left;
        self.right[self.write_pos] = in_right;
        let read_pos = (self.write_pos + DELAY_CAPACITY - clamped_delay) & (DELAY_CAPACITY - 1);
        self.write_pos = (self.write_pos + 1) & (DELAY_CAPACITY - 1);
        StereoFrame {
            left: self.left[read_pos],
            right: self.right[read_pos],
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReleaseHoldEnvelope {
    gain: f32,
    hold_counter: u32,
}

impl ReleaseHoldEnvelope {
    pub fn new() -> Self {
        Self {
            gain: 1.0,
            hold_counter: 0,
        }
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
        self.hold_counter = 0;
    }

    pub fn current_gain(&self) -> f32 {
        self.gain
    }

    pub fn is_holding(&self) -> bool {
        self.hold_counter > 0
    }

    pub fn step(&mut self, target_gain: f32, hold_samples: u32, release_coeff: f32) -> f32 {
        let target = target_gain.clamp(0.0, 1.0);
        if target <= self.gain {
            self.gain = target;
            self.hold_counter = hold_samples;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
        } else {
            let next = target + (self.gain - target) * release_coeff;
            self.gain = next.clamp(0.0, target);
        }
        self.gain
    }
}

impl Default for ReleaseHoldEnvelope {
    fn default() -> Self {
        Self::new()
    }
}

fn compute_target_gain(peak: f32, ceiling_linear: f32, ceiling_db: f32, soft_knee_db: f32) -> f32 {
    if peak <= DENORMAL_FLOOR {
        return 1.0;
    }
    let hard_gain = (ceiling_linear / peak).min(1.0);
    if soft_knee_db <= 0.0 {
        return hard_gain;
    }
    let peak_db = linear_to_db(peak);
    let knee_start_db = ceiling_db - soft_knee_db;
    if peak_db <= knee_start_db {
        return 1.0;
    }
    let overshoot_db = peak_db - ceiling_db;
    if peak_db < ceiling_db + soft_knee_db {
        let delta = peak_db - knee_start_db;
        let reduction_db = (delta * delta) / (4.0 * soft_knee_db);
        let soft_gain = db_to_linear(-reduction_db);
        soft_gain.min(hard_gain)
    } else {
        let _ = overshoot_db;
        hard_gain
    }
}

#[derive(Debug, Clone)]
pub struct BrickwallLookaheadTruePeakLimiter {
    config: LimiterConfig,
    drive_linear: f32,
    ceiling_linear: f32,
    lookahead_samples: usize,
    hold_samples: u32,
    release_coeff: f32,
    sample_index: u64,
    peak_left: TruePeakEstimator4x,
    peak_right: TruePeakEstimator4x,
    deque_left: SlidingMaxDeque,
    deque_right: SlidingMaxDeque,
    env_left: ReleaseHoldEnvelope,
    env_right: ReleaseHoldEnvelope,
    delay: StereoDelayLine,
    last_true_peak_linear: f32,
    last_gain_linear: f32,
    max_gain_reduction_db: f32,
    last_output_peak_linear: f32,
    clipped_safety_samples: u64,
}

impl BrickwallLookaheadTruePeakLimiter {
    pub fn new(config: LimiterConfig) -> Result<Self, LimiterError> {
        let lookahead_samples = config.validate()?;
        let hold_samples =
            round_usize_f64((config.hold_ms as f64) * 0.001 * (config.sample_rate_hz as f64))
                as u32;
        Ok(Self {
            drive_linear: db_to_linear(config.drive_db),
            ceiling_linear: db_to_linear(config.ceiling_db),
            lookahead_samples,
            hold_samples,
            release_coeff: one_pole_release_coeff(config.release_ms, config.sample_rate_hz),
            config,
            sample_index: 0,
            peak_left: TruePeakEstimator4x::new(),
            peak_right: TruePeakEstimator4x::new(),
            deque_left: SlidingMaxDeque::new(),
            deque_right: SlidingMaxDeque::new(),
            env_left: ReleaseHoldEnvelope::new(),
            env_right: ReleaseHoldEnvelope::new(),
            delay: StereoDelayLine::new(),
            last_true_peak_linear: 0.0,
            last_gain_linear: 1.0,
            max_gain_reduction_db: 0.0,
            last_output_peak_linear: 0.0,
            clipped_safety_samples: 0,
        })
    }

    pub fn config(&self) -> LimiterConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.lookahead_samples
    }

    pub fn set_config(&mut self, config: LimiterConfig) -> Result<(), LimiterError> {
        let lookahead_samples = config.validate()?;
        self.drive_linear = db_to_linear(config.drive_db);
        self.ceiling_linear = db_to_linear(config.ceiling_db);
        self.lookahead_samples = lookahead_samples;
        self.hold_samples =
            round_usize_f64((config.hold_ms as f64) * 0.001 * (config.sample_rate_hz as f64))
                as u32;
        self.release_coeff = one_pole_release_coeff(config.release_ms, config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sample_index = 0;
        self.peak_left.reset();
        self.peak_right.reset();
        self.deque_left.reset();
        self.deque_right.reset();
        self.env_left.reset();
        self.env_right.reset();
        self.delay.reset();
        self.reset_metrics();
    }

    pub fn reset_metrics(&mut self) {
        self.last_true_peak_linear = 0.0;
        self.last_gain_linear = 1.0;
        self.max_gain_reduction_db = 0.0;
        self.last_output_peak_linear = 0.0;
        self.clipped_safety_samples = 0;
    }

    pub fn metrics(&self) -> LimiterMetrics {
        let gr_db = if self.last_gain_linear < 1.0 {
            -linear_to_db(self.last_gain_linear)
        } else {
            0.0
        };
        LimiterMetrics {
            last_true_peak_linear: self.last_true_peak_linear,
            last_gain_linear: self.last_gain_linear,
            last_gain_reduction_db: gr_db.max(0.0),
            max_gain_reduction_db: self.max_gain_reduction_db,
            last_output_peak_linear: self.last_output_peak_linear,
            clipped_safety_samples: self.clipped_safety_samples,
            hold_active: self.env_left.is_holding() || self.env_right.is_holding(),
            lookahead_samples: self.lookahead_samples,
        }
    }

    pub fn process_sample(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<ProcessOutcome, LimiterError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(LimiterError::NonFiniteSample);
        }
        let driven_left = sanitize_denormal(left * self.drive_linear);
        let driven_right = sanitize_denormal(right * self.drive_linear);
        if !driven_left.is_finite() || !driven_right.is_finite() {
            return Err(LimiterError::NonFiniteSample);
        }

        let tp_left = self.peak_left.push(driven_left, self.config.true_peak_4x);
        let tp_right = self.peak_right.push(driven_right, self.config.true_peak_4x);
        let max_tp = if tp_left > tp_right {
            tp_left
        } else {
            tp_right
        };
        let linked_left = tp_left + self.config.stereo_link * (max_tp - tp_left);
        let linked_right = tp_right + self.config.stereo_link * (max_tp - tp_right);

        let window_len = (self.lookahead_samples as u64) + 1;
        let win_peak_left =
            self.deque_left
                .push_and_max(self.sample_index, linked_left, window_len);
        let win_peak_right =
            self.deque_right
                .push_and_max(self.sample_index, linked_right, window_len);
        self.sample_index = self.sample_index.wrapping_add(1);

        let target_left = compute_target_gain(
            win_peak_left,
            self.ceiling_linear,
            self.config.ceiling_db,
            self.config.soft_knee_db,
        );
        let target_right = compute_target_gain(
            win_peak_right,
            self.ceiling_linear,
            self.config.ceiling_db,
            self.config.soft_knee_db,
        );

        let gain_left = self
            .env_left
            .step(target_left, self.hold_samples, self.release_coeff);
        let gain_right = self
            .env_right
            .step(target_right, self.hold_samples, self.release_coeff);

        let delayed = self
            .delay
            .push_read(driven_left, driven_right, self.lookahead_samples);
        let mut out_left = sanitize_denormal(delayed.left * gain_left);
        let mut out_right = sanitize_denormal(delayed.right * gain_right);

        let mut safety_clamped = false;
        if self.config.hard_clip_safety {
            let ceil = self.ceiling_linear;
            if out_left > ceil {
                out_left = ceil;
                safety_clamped = true;
            } else if out_left < -ceil {
                out_left = -ceil;
                safety_clamped = true;
            }
            if out_right > ceil {
                out_right = ceil;
                safety_clamped = true;
            } else if out_right < -ceil {
                out_right = -ceil;
                safety_clamped = true;
            }
            if safety_clamped {
                self.clipped_safety_samples = self.clipped_safety_samples.saturating_add(1);
            }
        }

        let min_gain = if gain_left < gain_right {
            gain_left
        } else {
            gain_right
        };
        let out_peak = if abs_f32(out_left) > abs_f32(out_right) {
            abs_f32(out_left)
        } else {
            abs_f32(out_right)
        };
        let gr_db = if min_gain < 1.0 {
            (-linear_to_db(min_gain)).max(0.0)
        } else {
            0.0
        };
        if gr_db > self.max_gain_reduction_db {
            self.max_gain_reduction_db = gr_db;
        }
        self.last_true_peak_linear = max_tp;
        self.last_gain_linear = min_gain;
        self.last_output_peak_linear = out_peak;

        Ok(ProcessOutcome {
            frame: StereoFrame {
                left: out_left,
                right: out_right,
            },
            gain_linear: min_gain,
            true_peak_linear: max_tp,
            safety_clamped,
        })
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), LimiterError> {
        if left.len() != right.len() {
            return Err(LimiterError::BufferLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < left.len() {
            let outcome = self.process_sample(left[idx], right[idx])?;
            left[idx] = outcome.frame.left;
            right[idx] = outcome.frame.right;
            idx += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
