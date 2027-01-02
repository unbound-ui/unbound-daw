#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_CEILING_DB: f32 = -24.0;
const MAX_CEILING_DB: f32 = 0.0;
const MIN_THRESHOLD_DB: f32 = -48.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_INPUT_GAIN_DB: f32 = -24.0;
const MAX_INPUT_GAIN_DB: f32 = 36.0;
const MIN_LOOKAHEAD_MS: f32 = 0.0;
const MAX_LOOKAHEAD_MS: f32 = 10.0;
const MIN_ATTACK_MS: f32 = 0.05;
const MAX_ATTACK_MS: f32 = 20.0;
const MIN_FAST_RELEASE_MS: f32 = 2.0;
const MAX_FAST_RELEASE_MS: f32 = 250.0;
const MIN_SLOW_RELEASE_MS: f32 = 50.0;
const MAX_SLOW_RELEASE_MS: f32 = 2500.0;
const MIN_KNEE_DB: f32 = 0.0;
const MAX_KNEE_DB: f32 = 6.0;

const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const POLYPHASE_TAPS: usize = 12;
const POLYPHASE_GROUP_DELAY: usize = 6;
const FLOOR_DB: f32 = -120.0;
const FLOOR_LINEAR: f32 = 1.0e-6;
const LOG2_E: f32 = 1.442_695_1;
const LN_2: f32 = 0.693_147_2;
const DB_TO_LOG2_SCALE: f32 = 0.166_096_4;
const LOG2_TO_DB_SCALE: f32 = 6.020_6;
const DC_BLOCKER_CUTOFF_HZ: f32 = 10.0;
const TWO_PI: f32 = 6.283_185_5;

const POLYPHASE_4X_COEFFS: [[f32; POLYPHASE_TAPS]; 4] = [
    [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [
        -0.00221921,
        0.00941558,
        -0.02692782,
        0.06478462,
        -0.15797627,
        0.89578308,
        0.28640779,
        -0.09925100,
        0.04226617,
        -0.01643724,
        0.00491537,
        -0.00076108,
    ],
    [
        -0.00193151,
        0.00975664,
        -0.02994709,
        0.07412563,
        -0.17559226,
        0.62358859,
        0.62358859,
        -0.17559226,
        0.07412563,
        -0.02994709,
        0.00975664,
        -0.00193151,
    ],
    [
        -0.00076108,
        0.00491537,
        -0.01643724,
        0.04226617,
        -0.09925100,
        0.28640779,
        0.89578308,
        -0.15797627,
        0.06478462,
        -0.02692782,
        0.00941558,
        -0.00221921,
    ],
];

pub fn max_lookahead_samples_capacity() -> usize {
    MAX_LOOKAHEAD_SAMPLES
}

pub fn polyphase_group_delay_samples() -> usize {
    POLYPHASE_GROUP_DELAY
}

#[inline]
pub fn abs_f32(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

#[inline]
pub fn min_f32(a: f32, b: f32) -> f32 {
    if a < b { a } else { b }
}

#[inline]
pub fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
pub fn clamp_f32(value: f32, low: f32, high: f32) -> f32 {
    max_f32(low, min_f32(value, high))
}

#[inline]
pub fn floor_f32(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let truncated = value as i32 as f32;
    if value < truncated {
        truncated - 1.0
    } else {
        truncated
    }
}

#[inline]
pub fn sqrt_f32(value: f32) -> f32 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut estimate = f32::from_bits((value.to_bits() >> 1) + 0x1fc0_0000);
    let mut step = 0usize;
    while step < 4 {
        estimate = 0.5 * (estimate + value / estimate);
        step += 1;
    }
    estimate
}

#[inline]
pub fn exp2_f32(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f32(value, -126.0, 126.0);
    let integer_part = floor_f32(clamped);
    let frac = clamped - integer_part;
    let pow2_int = f32::from_bits(((integer_part as i32 + 127) as u32) << 23);
    let poly = ((((0.001_333_355_8_f32 * frac + 0.009_618_129) * frac + 0.055_504_11) * frac
        + 0.240_226_5)
        * frac
        + 0.693_147_2)
        * frac
        + 1.0;
    pow2_int * poly
}

#[inline]
pub fn exp_f32(value: f32) -> f32 {
    exp2_f32(value * LOG2_E)
}

#[inline]
pub fn log2_f32(value: f32) -> f32 {
    if !value.is_finite() || value <= 0.0 {
        return -126.0;
    }
    let bits = value.to_bits();
    let mut e = (((bits >> 23) & 0xff) as i32 - 127) as f32;
    let mut m = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    if m > 1.414_213_5 {
        m *= 0.5;
        e += 1.0;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let series =
        t * (2.0 + t2 * (0.666_666_7 + t2 * (0.4 + t2 * (0.285_714_3 + t2 * 0.222_222_22))));
    e + series * LOG2_E
}

#[inline]
pub fn ln_f32(value: f32) -> f32 {
    log2_f32(value) * LN_2
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() || db <= FLOOR_DB {
        return 0.0;
    }
    exp2_f32(db * DB_TO_LOG2_SCALE)
}

#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    let magnitude = abs_f32(linear);
    if !magnitude.is_finite() || magnitude <= FLOOR_LINEAR {
        return FLOOR_DB;
    }
    max_f32(FLOOR_DB, log2_f32(magnitude) * LOG2_TO_DB_SCALE)
}

#[inline]
pub fn tanh_rational_f32(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    if value <= -3.0 {
        return -1.0;
    }
    if value >= 3.0 {
        return 1.0;
    }
    let sq = value * value;
    value * (27.0 + sq) / (27.0 + 9.0 * sq)
}

#[inline]
fn time_ms_to_pole(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= 1.0e-4 {
        return 0.0;
    }
    clamp_f32(exp_f32(-1.0 / samples), 0.0, 0.999_995)
}

#[inline]
fn in_range(value: f32, low: f32, high: f32) -> bool {
    value.is_finite() && value >= low && value <= high
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterError {
    InvalidSampleRate,
    InvalidCeilingDb,
    InvalidThresholdDb,
    InvalidInputGainDb,
    InvalidLookaheadMs,
    InvalidAttackMs,
    InvalidFastReleaseMs,
    InvalidSlowReleaseMs,
    ReleaseOrderInvalid,
    InvalidStereoLink,
    InvalidAutoReleaseSensitivity,
    InvalidKneeDb,
    BufferLengthMismatch,
    OddInterleavedBufferLength,
    NonFiniteSample,
}

impl LimiterError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidCeilingDb => {
                "天花板电平无效，必须在 -24.0 dBTP 至 0.0 dBTP 之间且为有限数值"
            }
            Self::InvalidThresholdDb => "阈值电平无效，必须在 -48.0 dB 至 0.0 dB 之间且为有限数值",
            Self::InvalidInputGainDb => "输入增益无效，必须在 -24.0 dB 至 36.0 dB 之间且为有限数值",
            Self::InvalidLookaheadMs => "前瞻时间无效，必须在 0.0 ms 至 10.0 ms 之间且为有限数值",
            Self::InvalidAttackMs => "启动时间无效，必须在 0.05 ms 至 20.0 ms 之间且为有限数值",
            Self::InvalidFastReleaseMs => {
                "快速释放时间无效，必须在 2.0 ms 至 250.0 ms 之间且为有限数值"
            }
            Self::InvalidSlowReleaseMs => {
                "慢速释放时间无效，必须在 50.0 ms 至 2500.0 ms 之间且为有限数值"
            }
            Self::ReleaseOrderInvalid => "慢速释放时间不能小于快速释放时间",
            Self::InvalidStereoLink => "立体声联动系数无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidAutoReleaseSensitivity => {
                "自适应释放灵敏度无效，必须在 0.0 至 1.0 之间且为有限数值"
            }
            Self::InvalidKneeDb => "软拐点宽度无效，必须在 0.0 dB 至 6.0 dB 之间且为有限数值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::OddInterleavedBufferLength => "交错立体声缓冲区长度必须为偶数",
            Self::NonFiniteSample => "检测到非有限音频采样值",
        }
    }
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversamplingMode {
    Off,
    FourX,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtectionMode {
    HardBrickwall,
    SoftSafetyCeiling,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterConfig {
    pub sample_rate_hz: f32,
    pub input_gain_db: f32,
    pub threshold_db: f32,
    pub ceiling_db: f32,
    pub lookahead_ms: f32,
    pub attack_ms: f32,
    pub fast_release_ms: f32,
    pub slow_release_ms: f32,
    pub auto_release_sensitivity: f32,
    pub stereo_link: f32,
    pub knee_db: f32,
    pub oversampling: OversamplingMode,
    pub protection: ProtectionMode,
    pub dc_blocker_enabled: bool,
    pub bypass: bool,
}

impl Default for LimiterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48000.0,
            input_gain_db: 0.0,
            threshold_db: -1.0,
            ceiling_db: -1.0,
            lookahead_ms: 2.5,
            attack_ms: 1.5,
            fast_release_ms: 25.0,
            slow_release_ms: 320.0,
            auto_release_sensitivity: 0.65,
            stereo_link: 1.0,
            knee_db: 0.5,
            oversampling: OversamplingMode::FourX,
            protection: ProtectionMode::HardBrickwall,
            dc_blocker_enabled: false,
            bypass: false,
        }
    }
}

impl LimiterConfig {
    pub fn mastering_streaming(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            input_gain_db: 2.0,
            lookahead_ms: 3.0,
            attack_ms: 1.8,
            fast_release_ms: 30.0,
            slow_release_ms: 380.0,
            auto_release_sensitivity: 0.7,
            dc_blocker_enabled: true,
            ..Self::default()
        }
    }

    pub fn broadcast_ebu_r128(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            lookahead_ms: 4.0,
            attack_ms: 2.0,
            fast_release_ms: 45.0,
            slow_release_ms: 500.0,
            auto_release_sensitivity: 0.8,
            knee_db: 1.0,
            dc_blocker_enabled: true,
            ..Self::default()
        }
    }

    pub fn transparent_bus(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            threshold_db: -0.5,
            ceiling_db: -0.3,
            lookahead_ms: 2.0,
            attack_ms: 1.2,
            fast_release_ms: 20.0,
            slow_release_ms: 260.0,
            auto_release_sensitivity: 0.55,
            stereo_link: 0.85,
            knee_db: 1.5,
            protection: ProtectionMode::SoftSafetyCeiling,
            ..Self::default()
        }
    }

    pub fn with_sample_rate(mut self, sample_rate_hz: f32) -> Self {
        self.sample_rate_hz = sample_rate_hz;
        self
    }

    pub fn with_ceiling_db(mut self, ceiling_db: f32) -> Self {
        self.ceiling_db = ceiling_db;
        self
    }

    pub fn with_lookahead_ms(mut self, lookahead_ms: f32) -> Self {
        self.lookahead_ms = lookahead_ms;
        self
    }

    pub fn with_stereo_link(mut self, stereo_link: f32) -> Self {
        self.stereo_link = stereo_link;
        self
    }

    pub fn with_bypass(mut self, bypass: bool) -> Self {
        self.bypass = bypass;
        self
    }

    pub fn validate(&self) -> Result<(), LimiterError> {
        if !in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(LimiterError::InvalidSampleRate);
        }
        if !in_range(self.ceiling_db, MIN_CEILING_DB, MAX_CEILING_DB) {
            return Err(LimiterError::InvalidCeilingDb);
        }
        if !in_range(self.threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(LimiterError::InvalidThresholdDb);
        }
        if !in_range(self.input_gain_db, MIN_INPUT_GAIN_DB, MAX_INPUT_GAIN_DB) {
            return Err(LimiterError::InvalidInputGainDb);
        }
        if !in_range(self.lookahead_ms, MIN_LOOKAHEAD_MS, MAX_LOOKAHEAD_MS) {
            return Err(LimiterError::InvalidLookaheadMs);
        }
        if !in_range(self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(LimiterError::InvalidAttackMs);
        }
        if !in_range(
            self.fast_release_ms,
            MIN_FAST_RELEASE_MS,
            MAX_FAST_RELEASE_MS,
        ) {
            return Err(LimiterError::InvalidFastReleaseMs);
        }
        if !in_range(
            self.slow_release_ms,
            MIN_SLOW_RELEASE_MS,
            MAX_SLOW_RELEASE_MS,
        ) {
            return Err(LimiterError::InvalidSlowReleaseMs);
        }
        if self.slow_release_ms < self.fast_release_ms {
            return Err(LimiterError::ReleaseOrderInvalid);
        }
        if !in_range(self.stereo_link, 0.0, 1.0) {
            return Err(LimiterError::InvalidStereoLink);
        }
        if !in_range(self.auto_release_sensitivity, 0.0, 1.0) {
            return Err(LimiterError::InvalidAutoReleaseSensitivity);
        }
        if !in_range(self.knee_db, MIN_KNEE_DB, MAX_KNEE_DB) {
            return Err(LimiterError::InvalidKneeDb);
        }
        Ok(())
    }

    pub fn lookahead_samples(&self) -> usize {
        let raw = floor_f32(self.lookahead_ms * 0.001 * self.sample_rate_hz + 0.5);
        clamp_f32(raw, 0.0, (MAX_LOOKAHEAD_SAMPLES - 1) as f32) as usize
    }

    pub fn total_latency_samples(&self) -> usize {
        let detector_delay = match self.oversampling {
            OversamplingMode::Off => 0,
            OversamplingMode::FourX => POLYPHASE_GROUP_DELAY,
        };
        detector_delay + self.lookahead_samples()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PolyphaseSampleFrame {
    pub aligned_sample: f32,
    pub phases: [f32; 4],
    pub true_peak: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Polyphase4xDetector {
    history: [f32; POLYPHASE_TAPS],
    write_pos: usize,
}

impl Polyphase4xDetector {
    pub fn new() -> Self {
        Self {
            history: [0.0; POLYPHASE_TAPS],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.history = [0.0; POLYPHASE_TAPS];
        self.write_pos = 0;
    }

    pub fn process_sample(&mut self, sample: f32) -> PolyphaseSampleFrame {
        self.history[self.write_pos] = sample;
        let newest = self.write_pos;
        self.write_pos = (self.write_pos + 1) % POLYPHASE_TAPS;

        let mut ordered = [0.0_f32; POLYPHASE_TAPS];
        for (idx, slot) in ordered.iter_mut().enumerate() {
            *slot = self.history[(newest + 1 + idx) % POLYPHASE_TAPS];
        }

        let mut phases = [0.0_f32; 4];
        let mut peak = 0.0_f32;
        for (phase, coeffs) in POLYPHASE_4X_COEFFS.iter().enumerate() {
            let mut acc = 0.0_f32;
            for tap in 0..POLYPHASE_TAPS {
                acc += ordered[tap] * coeffs[tap];
            }
            phases[phase] = acc;
            peak = max_f32(peak, abs_f32(acc));
        }

        PolyphaseSampleFrame {
            aligned_sample: ordered[POLYPHASE_TAPS - 1 - POLYPHASE_GROUP_DELAY],
            phases,
            true_peak: peak,
        }
    }
}

impl Default for Polyphase4xDetector {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlockerChannel {
    prev_input: f32,
    prev_output: f32,
    pole: f32,
}

impl DcBlockerChannel {
    fn new(sample_rate_hz: f32) -> Self {
        Self {
            prev_input: 0.0,
            prev_output: 0.0,
            pole: compute_dc_pole(sample_rate_hz),
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        self.pole = compute_dc_pole(sample_rate_hz);
    }

    fn reset(&mut self) {
        self.prev_input = 0.0;
        self.prev_output = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let output = input - self.prev_input + self.pole * self.prev_output;
        self.prev_input = input;
        self.prev_output = if abs_f32(output) < 1.0e-20 {
            0.0
        } else {
            output
        };
        self.prev_output
    }
}

#[inline]
fn compute_dc_pole(sample_rate_hz: f32) -> f32 {
    let omega = TWO_PI * DC_BLOCKER_CUTOFF_HZ / max_f32(sample_rate_hz, MIN_SAMPLE_RATE_HZ);
    clamp_f32(exp_f32(-omega), 0.9, 0.999_95)
}

#[derive(Debug, Clone, Copy)]
struct StereoLookaheadDelayLine {
    buffers: [[f32; MAX_LOOKAHEAD_SAMPLES]; 2],
    write_index: usize,
    delay_samples: usize,
}

impl StereoLookaheadDelayLine {
    fn new(delay_samples: usize) -> Self {
        Self {
            buffers: [[0.0; MAX_LOOKAHEAD_SAMPLES]; 2],
            write_index: 0,
            delay_samples: delay_samples.min(MAX_LOOKAHEAD_SAMPLES - 1),
        }
    }

    fn set_delay(&mut self, delay_samples: usize) {
        self.delay_samples = delay_samples.min(MAX_LOOKAHEAD_SAMPLES - 1);
    }

    fn reset(&mut self) {
        self.buffers = [[0.0; MAX_LOOKAHEAD_SAMPLES]; 2];
        self.write_index = 0;
    }

    #[inline]
    fn push_and_read(&mut self, input: [f32; 2]) -> [f32; 2] {
        self.buffers[0][self.write_index] = input[0];
        self.buffers[1][self.write_index] = input[1];
        let read_idx =
            (self.write_index + MAX_LOOKAHEAD_SAMPLES - self.delay_samples) % MAX_LOOKAHEAD_SAMPLES;
        let out = [self.buffers[0][read_idx], self.buffers[1][read_idx]];
        self.write_index = (self.write_index + 1) % MAX_LOOKAHEAD_SAMPLES;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct SlidingWindowPeakQueue {
    indices: [u64; MAX_LOOKAHEAD_SAMPLES],
    values: [f32; MAX_LOOKAHEAD_SAMPLES],
    head: usize,
    tail: usize,
    len: usize,
    window_samples: usize,
    sample_counter: u64,
}

impl SlidingWindowPeakQueue {
    fn new(window_samples: usize) -> Self {
        Self {
            indices: [0; MAX_LOOKAHEAD_SAMPLES],
            values: [0.0; MAX_LOOKAHEAD_SAMPLES],
            head: 0,
            tail: 0,
            len: 0,
            window_samples: window_samples.clamp(1, MAX_LOOKAHEAD_SAMPLES - 1),
            sample_counter: 0,
        }
    }

    fn set_window(&mut self, window_samples: usize) {
        self.window_samples = window_samples.clamp(1, MAX_LOOKAHEAD_SAMPLES - 1);
        self.evict_expired();
    }

    fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
        self.sample_counter = 0;
    }

    #[inline]
    fn evict_expired(&mut self) {
        let win = self.window_samples as u64;
        while self.len > 0 && self.sample_counter >= self.indices[self.head] + win {
            self.head = (self.head + 1) % MAX_LOOKAHEAD_SAMPLES;
            self.len -= 1;
        }
    }

    #[inline]
    fn push_and_max(&mut self, peak: f32) -> f32 {
        self.sample_counter += 1;
        let current_idx = self.sample_counter;

        while self.len > 0 {
            let back_pos = (self.tail + MAX_LOOKAHEAD_SAMPLES - 1) % MAX_LOOKAHEAD_SAMPLES;
            if self.values[back_pos] <= peak {
                self.tail = back_pos;
                self.len -= 1;
            } else {
                break;
            }
        }

        if self.len == MAX_LOOKAHEAD_SAMPLES {
            self.head = (self.head + 1) % MAX_LOOKAHEAD_SAMPLES;
            self.len -= 1;
        }

        self.indices[self.tail] = current_idx;
        self.values[self.tail] = peak;
        self.tail = (self.tail + 1) % MAX_LOOKAHEAD_SAMPLES;
        self.len += 1;
        self.evict_expired();
        if self.len == 0 {
            peak
        } else {
            self.values[self.head]
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct DualStageAdaptiveEnvelope {
    fast_reduction_db: f32,
    slow_reduction_db: f32,
    smoothed_reduction_db: f32,
    sustained_activity: f32,
    last_release_blend: f32,
    attack_pole: f32,
    fast_release_pole: f32,
    slow_release_pole: f32,
    activity_attack_pole: f32,
    activity_release_pole: f32,
    auto_release_sensitivity: f32,
}

impl DualStageAdaptiveEnvelope {
    fn new(config: &LimiterConfig) -> Self {
        let mut envelope = Self::default();
        envelope.update_coefficients(config);
        envelope
    }

    fn update_coefficients(&mut self, config: &LimiterConfig) {
        let effective_attack_ms = if config.lookahead_ms > 0.0 {
            min_f32(config.attack_ms, max_f32(0.05, config.lookahead_ms * 0.45))
        } else {
            min_f32(config.attack_ms, 0.25)
        };
        self.attack_pole = time_ms_to_pole(effective_attack_ms, config.sample_rate_hz);
        self.fast_release_pole = time_ms_to_pole(config.fast_release_ms, config.sample_rate_hz);
        self.slow_release_pole = time_ms_to_pole(config.slow_release_ms, config.sample_rate_hz);
        self.activity_attack_pole = time_ms_to_pole(35.0, config.sample_rate_hz);
        self.activity_release_pole = time_ms_to_pole(220.0, config.sample_rate_hz);
        self.auto_release_sensitivity = config.auto_release_sensitivity;
    }

    fn reset(&mut self) {
        self.fast_reduction_db = 0.0;
        self.slow_reduction_db = 0.0;
        self.smoothed_reduction_db = 0.0;
        self.sustained_activity = 0.0;
        self.last_release_blend = 0.0;
    }

    #[inline]
    fn process_target_reduction_db(&mut self, required_reduction_db: f32) -> f32 {
        let target = max_f32(0.0, required_reduction_db);

        self.fast_reduction_db = if target >= self.fast_reduction_db {
            target
        } else {
            self.fast_release_pole * self.fast_reduction_db
                + (1.0 - self.fast_release_pole) * target
        };

        self.slow_reduction_db = if target >= self.slow_reduction_db {
            self.attack_pole * self.slow_reduction_db + (1.0 - self.attack_pole) * target
        } else {
            self.slow_release_pole * self.slow_reduction_db
                + (1.0 - self.slow_release_pole) * target
        };

        let normalized_drive = clamp_f32(target / 12.0, 0.0, 1.0);
        let activity_pole = if normalized_drive > self.sustained_activity {
            self.activity_attack_pole
        } else {
            self.activity_release_pole
        };
        self.sustained_activity =
            activity_pole * self.sustained_activity + (1.0 - activity_pole) * normalized_drive;

        let blend = clamp_f32(
            self.sustained_activity * self.auto_release_sensitivity,
            0.0,
            1.0,
        );
        self.last_release_blend = blend;

        let released_target =
            self.fast_reduction_db * (1.0 - blend) + self.slow_reduction_db * blend;
        let combined_target = max_f32(target, released_target);

        self.smoothed_reduction_db = if combined_target > self.smoothed_reduction_db {
            self.attack_pole * self.smoothed_reduction_db
                + (1.0 - self.attack_pole) * combined_target
        } else {
            combined_target
        };

        if self.smoothed_reduction_db < 1.0e-5 {
            self.smoothed_reduction_db = 0.0;
        }
        self.smoothed_reduction_db
    }

    #[inline]
    fn release_blend(&self) -> f32 {
        self.last_release_blend
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterMeterSnapshot {
    pub input_peak_db: f32,
    pub input_true_peak_db: f32,
    pub output_peak_db: f32,
    pub output_true_peak_db: f32,
    pub gain_reduction_db: f32,
    pub max_gain_reduction_db: f32,
    pub release_blend: f32,
    pub safety_clip_events: u64,
    pub processed_frames: u64,
    pub latency_samples: usize,
}

impl Default for LimiterMeterSnapshot {
    fn default() -> Self {
        Self {
            input_peak_db: FLOOR_DB,
            input_true_peak_db: FLOOR_DB,
            output_peak_db: FLOOR_DB,
            output_true_peak_db: FLOOR_DB,
            gain_reduction_db: 0.0,
            max_gain_reduction_db: 0.0,
            release_blend: 0.0,
            safety_clip_events: 0,
            processed_frames: 0,
            latency_samples: 0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct MeterState {
    input_peak_lin: f32,
    input_true_peak_lin: f32,
    output_peak_lin: f32,
    output_true_peak_lin: f32,
    current_gain_reduction_db: f32,
    max_gain_reduction_db: f32,
    release_blend: f32,
    safety_clip_events: u64,
    processed_frames: u64,
}

impl MeterState {
    fn reset_peak_hold(&mut self) {
        self.input_peak_lin = 0.0;
        self.input_true_peak_lin = 0.0;
        self.output_peak_lin = 0.0;
        self.output_true_peak_lin = 0.0;
        self.max_gain_reduction_db = 0.0;
        self.safety_clip_events = 0;
    }

    fn reset_all(&mut self) {
        *self = Self::default();
    }

    fn snapshot(&self, latency_samples: usize) -> LimiterMeterSnapshot {
        LimiterMeterSnapshot {
            input_peak_db: linear_to_db(self.input_peak_lin),
            input_true_peak_db: linear_to_db(self.input_true_peak_lin),
            output_peak_db: linear_to_db(self.output_peak_lin),
            output_true_peak_db: linear_to_db(self.output_true_peak_lin),
            gain_reduction_db: self.current_gain_reduction_db,
            max_gain_reduction_db: self.max_gain_reduction_db,
            release_blend: self.release_blend,
            safety_clip_events: self.safety_clip_events,
            processed_frames: self.processed_frames,
            latency_samples,
        }
    }
}

#[inline]
fn compute_required_reduction_db(
    peak_linear: f32,
    threshold_db: f32,
    ceiling_db: f32,
    knee_db: f32,
) -> f32 {
    if peak_linear <= FLOOR_LINEAR {
        return 0.0;
    }
    let overshoot_db = linear_to_db(peak_linear) - min_f32(threshold_db, ceiling_db);
    if knee_db <= 1.0e-4 {
        return max_f32(0.0, overshoot_db);
    }
    let half_knee = 0.5 * knee_db;
    if overshoot_db <= -half_knee {
        0.0
    } else if overshoot_db >= half_knee {
        overshoot_db
    } else {
        let x = overshoot_db + half_knee;
        (x * x) / (2.0 * knee_db)
    }
}

#[inline]
fn apply_ceiling_protection(sample: f32, ceiling_linear: f32, mode: ProtectionMode) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if ceiling_linear <= 0.0 {
        return (0.0, abs_f32(sample) > 0.0);
    }
    let mag = abs_f32(sample);
    match mode {
        ProtectionMode::HardBrickwall => {
            if mag > ceiling_linear {
                (
                    if sample < 0.0 {
                        -ceiling_linear
                    } else {
                        ceiling_linear
                    },
                    true,
                )
            } else {
                (sample, false)
            }
        }
        ProtectionMode::SoftSafetyCeiling => {
            let knee_start = ceiling_linear * 0.92;
            if mag <= knee_start {
                return (sample, false);
            }
            let headroom = max_f32(ceiling_linear - knee_start, 1.0e-6);
            let shaped = knee_start + headroom * tanh_rational_f32((mag - knee_start) / headroom);
            let bounded = min_f32(shaped, ceiling_linear);
            (
                if sample < 0.0 { -bounded } else { bounded },
                mag > ceiling_linear,
            )
        }
    }
}

#[derive(Debug, Clone)]
pub struct TruePeakBrickwallLookaheadLimiter {
    config: LimiterConfig,
    input_gain_linear: f32,
    ceiling_linear: f32,
    dc_blockers: [DcBlockerChannel; 2],
    input_detectors: [Polyphase4xDetector; 2],
    output_detectors: [Polyphase4xDetector; 2],
    delay_line: StereoLookaheadDelayLine,
    peak_queues: [SlidingWindowPeakQueue; 2],
    channel_envelopes: [DualStageAdaptiveEnvelope; 2],
    linked_envelope: DualStageAdaptiveEnvelope,
    meter: MeterState,
}

impl TruePeakBrickwallLookaheadLimiter {
    pub fn new(config: LimiterConfig) -> Result<Self, LimiterError> {
        config.validate()?;
        let lookahead_samples = config.lookahead_samples();
        let window_len = lookahead_samples + 1;
        let dc = DcBlockerChannel::new(config.sample_rate_hz);
        let env = DualStageAdaptiveEnvelope::new(&config);
        Ok(Self {
            config,
            input_gain_linear: db_to_linear(config.input_gain_db),
            ceiling_linear: db_to_linear(config.ceiling_db),
            dc_blockers: [dc, dc],
            input_detectors: [Polyphase4xDetector::new(); 2],
            output_detectors: [Polyphase4xDetector::new(); 2],
            delay_line: StereoLookaheadDelayLine::new(lookahead_samples),
            peak_queues: [SlidingWindowPeakQueue::new(window_len); 2],
            channel_envelopes: [env, env],
            linked_envelope: env,
            meter: MeterState::default(),
        })
    }

    pub fn update_config(&mut self, config: LimiterConfig) -> Result<(), LimiterError> {
        config.validate()?;
        let lookahead_samples = config.lookahead_samples();
        let window_len = lookahead_samples + 1;
        self.config = config;
        self.input_gain_linear = db_to_linear(config.input_gain_db);
        self.ceiling_linear = db_to_linear(config.ceiling_db);
        self.delay_line.set_delay(lookahead_samples);
        for ch in 0..2 {
            self.dc_blockers[ch].set_sample_rate(config.sample_rate_hz);
            self.peak_queues[ch].set_window(window_len);
            self.channel_envelopes[ch].update_coefficients(&config);
        }
        self.linked_envelope.update_coefficients(&config);
        Ok(())
    }

    pub fn config(&self) -> LimiterConfig {
        self.config
    }

    pub fn ceiling_linear(&self) -> f32 {
        self.ceiling_linear
    }

    pub fn latency_samples(&self) -> usize {
        if self.config.bypass {
            0
        } else {
            self.config.total_latency_samples()
        }
    }

    pub fn reset(&mut self) {
        for ch in 0..2 {
            self.dc_blockers[ch].reset();
            self.input_detectors[ch].reset();
            self.output_detectors[ch].reset();
            self.peak_queues[ch].reset();
            self.channel_envelopes[ch].reset();
        }
        self.delay_line.reset();
        self.linked_envelope.reset();
        self.meter.reset_all();
    }

    pub fn reset_peak_hold(&mut self) {
        self.meter.reset_peak_hold();
    }

    pub fn current_gain_reduction_db(&self) -> f32 {
        self.meter.current_gain_reduction_db
    }

    pub fn meter_snapshot(&self) -> LimiterMeterSnapshot {
        self.meter.snapshot(self.latency_samples())
    }

    pub fn process_frame_checked(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), LimiterError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(LimiterError::NonFiniteSample);
        }
        Ok(self.process_frame_internal(left, right))
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let safe_left = if left.is_finite() { left } else { 0.0 };
        let safe_right = if right.is_finite() { right } else { 0.0 };
        self.process_frame_internal(safe_left, safe_right)
    }

    fn process_frame_internal(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.meter.processed_frames += 1;
        let raw_in_peak = max_f32(abs_f32(left), abs_f32(right));
        self.meter.input_peak_lin = max_f32(self.meter.input_peak_lin, raw_in_peak);
        if self.config.bypass {
            self.meter.current_gain_reduction_db = 0.0;
            self.meter.release_blend = 0.0;
            self.meter.output_peak_lin = max_f32(self.meter.output_peak_lin, raw_in_peak);
            return (left, right);
        }

        let mut driven = [
            left * self.input_gain_linear,
            right * self.input_gain_linear,
        ];
        let mut aligned = [0.0_f32; 2];
        let mut tp = [0.0_f32; 2];
        let mut ch = 0usize;
        while ch < 2 {
            if self.config.dc_blocker_enabled {
                driven[ch] = self.dc_blockers[ch].process(driven[ch]);
            }
            match self.config.oversampling {
                OversamplingMode::FourX => {
                    let frame = self.input_detectors[ch].process_sample(driven[ch]);
                    aligned[ch] = frame.aligned_sample;
                    tp[ch] = frame.true_peak;
                }
                OversamplingMode::Off => {
                    aligned[ch] = driven[ch];
                    tp[ch] = abs_f32(driven[ch]);
                }
            }
            ch += 1;
        }

        self.meter.input_true_peak_lin =
            max_f32(self.meter.input_true_peak_lin, max_f32(tp[0], tp[1]));
        let delayed = self.delay_line.push_and_read(aligned);
        let win_l = self.peak_queues[0].push_and_max(tp[0]);
        let win_r = self.peak_queues[1].push_and_max(tp[1]);
        let win_linked = max_f32(win_l, win_r);

        let cfg = self.config;
        let env_l = self.channel_envelopes[0].process_target_reduction_db(
            compute_required_reduction_db(win_l, cfg.threshold_db, cfg.ceiling_db, cfg.knee_db),
        );
        let env_r = self.channel_envelopes[1].process_target_reduction_db(
            compute_required_reduction_db(win_r, cfg.threshold_db, cfg.ceiling_db, cfg.knee_db),
        );
        let env_linked =
            self.linked_envelope
                .process_target_reduction_db(compute_required_reduction_db(
                    win_linked,
                    cfg.threshold_db,
                    cfg.ceiling_db,
                    cfg.knee_db,
                ));

        let link = cfg.stereo_link;
        let red = [
            env_l * (1.0 - link) + env_linked * link,
            env_r * (1.0 - link) + env_linked * link,
        ];

        let mut out = [0.0_f32; 2];
        let mut clipped_any = false;
        let mut out_tp = 0.0_f32;
        let mut idx = 0usize;
        while idx < 2 {
            let scaled = delayed[idx] * db_to_linear(-red[idx]);
            let (protected, clipped) =
                apply_ceiling_protection(scaled, self.ceiling_linear, cfg.protection);
            out[idx] = protected;
            clipped_any |= clipped;
            let ch_tp = match cfg.oversampling {
                OversamplingMode::FourX => {
                    self.output_detectors[idx]
                        .process_sample(protected)
                        .true_peak
                }
                OversamplingMode::Off => abs_f32(protected),
            };
            out_tp = max_f32(out_tp, ch_tp);
            idx += 1;
        }

        if clipped_any {
            self.meter.safety_clip_events += 1;
        }
        let out_sample_peak = max_f32(abs_f32(out[0]), abs_f32(out[1]));
        self.meter.output_peak_lin = max_f32(self.meter.output_peak_lin, out_sample_peak);
        self.meter.output_true_peak_lin = max_f32(self.meter.output_true_peak_lin, out_tp);

        let worst_reduction = max_f32(red[0], red[1]);
        self.meter.current_gain_reduction_db = -worst_reduction;
        self.meter.max_gain_reduction_db =
            min_f32(self.meter.max_gain_reduction_db, -worst_reduction);
        self.meter.release_blend = self.linked_envelope.release_blend();

        (out[0], out[1])
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<LimiterMeterSnapshot, LimiterError> {
        if left.len() != right.len() {
            return Err(LimiterError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame_checked(*l, *r)?;
            *l = out_l;
            *r = out_r;
        }
        Ok(self.meter_snapshot())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<LimiterMeterSnapshot, LimiterError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(LimiterError::OddInterleavedBufferLength);
        }
        for pair in interleaved.chunks_exact_mut(2) {
            let (out_l, out_r) = self.process_frame_checked(pair[0], pair[1])?;
            pair[0] = out_l;
            pair[1] = out_r;
        }
        Ok(self.meter_snapshot())
    }

    pub fn process_mono_block(
        &mut self,
        samples: &mut [f32],
    ) -> Result<LimiterMeterSnapshot, LimiterError> {
        for sample in samples.iter_mut() {
            let (out_mono, _) = self.process_frame_checked(*sample, *sample)?;
            *sample = out_mono;
        }
        Ok(self.meter_snapshot())
    }

    pub fn flush_tail(&mut self, left: &mut [f32], right: &mut [f32]) -> Result<(), LimiterError> {
        if left.len() != right.len() {
            return Err(LimiterError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame_internal(0.0, 0.0);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }
}

pub fn measure_buffer_true_peak_db(samples: &[f32]) -> Result<f32, LimiterError> {
    let mut detector = Polyphase4xDetector::new();
    let mut peak = 0.0_f32;
    for &s in samples {
        if !s.is_finite() {
            return Err(LimiterError::NonFiniteSample);
        }
        peak = max_f32(peak, detector.process_sample(s).true_peak);
    }
    for _ in 0..POLYPHASE_TAPS {
        peak = max_f32(peak, detector.process_sample(0.0).true_peak);
    }
    Ok(linear_to_db(peak))
}

#[cfg(test)]
mod tests;
