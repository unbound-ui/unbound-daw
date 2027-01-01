#![cfg_attr(not(test), no_std)]

use core::fmt;

const OVERSAMPLE_FACTOR: usize = 4;
const FIR_TAPS_PER_PHASE: usize = 12;
const FIR_GROUP_DELAY_SAMPLES: usize = 5;
const MAX_LOOKAHEAD_SAMPLES: usize = 1024;
const AUDIO_DELAY_CAPACITY: usize = MAX_LOOKAHEAD_SAMPLES + FIR_GROUP_DELAY_SAMPLES + 1;
const DEQUE_CAPACITY: usize = MAX_LOOKAHEAD_SAMPLES + 2;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_INPUT_GAIN_DB: f32 = -24.0;
const MAX_INPUT_GAIN_DB: f32 = 36.0;
const MIN_CEILING_DBTP: f32 = -24.0;
const MAX_CEILING_DBTP: f32 = 0.0;
const MIN_LOOKAHEAD_MS: f32 = 0.0;
const MAX_LOOKAHEAD_MS: f32 = 20.0;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 5_000.0;
const MIN_METER_RELEASE_MS: f32 = 10.0;
const MAX_METER_RELEASE_MS: f32 = 2_000.0;

const FLOOR_DB: f32 = -140.0;
const MIN_LINEAR: f32 = 1.0e-7;
const LIMITING_THRESHOLD_DB: f32 = 0.05;

const LN_2: f64 = 0.693_147_180_559_945_3;
const LN_10: f64 = 2.302_585_092_994_046;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;

const POLYPHASE_FIR_4X: [[f32; FIR_TAPS_PER_PHASE]; OVERSAMPLE_FACTOR] = [
    [
        0.00000000, 0.00000000, 0.00000000, 0.00000000, 0.00000000, 1.00000000, 0.00000000,
        0.00000000, 0.00000000, 0.00000000, 0.00000000, 0.00000000,
    ],
    [
        0.00094834,
        -0.00276269,
        0.00101889,
        0.01856924,
        -0.09919210,
        0.83682625,
        0.33229065,
        -0.12639090,
        0.05320491,
        -0.01841111,
        0.00430982,
        -0.00041129,
    ],
    [
        -0.00019696,
        0.00295403,
        -0.01580441,
        0.05472793,
        -0.15811952,
        0.61643893,
        0.61643893,
        -0.15811952,
        0.05472793,
        -0.01580441,
        0.00295403,
        -0.00019696,
    ],
    [
        -0.00041129,
        0.00430982,
        -0.01841111,
        0.05320491,
        -0.12639090,
        0.33229065,
        0.83682625,
        -0.09919210,
        0.01856924,
        0.00101889,
        -0.00276269,
        0.00094834,
    ],
];

#[inline]
fn abs_f32(value: f32) -> f32 {
    if value < 0.0 { -value } else { value }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f32(value: f32, min_val: f32, max_val: f32) -> f32 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

#[inline]
fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

#[inline]
fn floor_f64(value: f64) -> f64 {
    let truncated = value as i64 as f64;
    if value < truncated {
        truncated - 1.0
    } else {
        truncated
    }
}

#[inline]
fn round_usize_f32(value: f32) -> usize {
    if value <= 0.0 || !value.is_finite() {
        0
    } else {
        (value + 0.5) as usize
    }
}

fn exp_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value < -700.0 {
        return 0.0;
    }
    if value > 700.0 {
        return f64::MAX;
    }
    let k_f64 = floor_f64(value * INV_LN_2 + 0.5);
    let k = k_f64 as i64;
    let r = value - k_f64 * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1;
    while idx <= 12 {
        term *= r / (idx as f64);
        sum += term;
        idx += 1;
    }

    let biased = k + 1023;
    if biased <= 0 {
        return 0.0;
    }
    if biased >= 2047 {
        return f64::MAX;
    }
    let scale = f64::from_bits((biased as u64) << 52);
    sum * scale
}

fn ln_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return -1000.0;
    }
    let bits = value.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mut exp = raw_exp - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let mut m = f64::from_bits(mantissa_bits);

    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        exp += 1;
    }

    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut y_pow = y;
    let mut series = 0.0;
    let mut denom = 1.0;
    let mut step = 0;
    while step < 7 {
        series += y_pow / denom;
        y_pow *= y2;
        denom += 2.0;
        step += 1;
    }
    (exp as f64) * LN_2 + 2.0 * series
}

pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= FLOOR_DB {
        return 0.0;
    }
    exp_f64((db as f64) * (LN_10 / 20.0)) as f32
}

pub fn linear_to_db(linear: f32) -> f32 {
    if !linear.is_finite() {
        return FLOOR_DB;
    }
    let mag = abs_f32(linear);
    if mag <= MIN_LINEAR {
        return FLOOR_DB;
    }
    let db = (20.0 * ln_f64(mag as f64) / LN_10) as f32;
    max_f32(db, FLOOR_DB)
}

fn time_constant_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let samples = (time_ms as f64) * 0.001 * (sample_rate_hz as f64);
    if samples <= 1.0e-6 {
        return 0.0;
    }
    clamp_f32(exp_f64(-1.0 / samples) as f32, 0.0, 0.999_999)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterError {
    InvalidSampleRate,
    InvalidInputGain,
    InvalidCeiling,
    InvalidLookahead,
    LookaheadExceedsCapacity,
    InvalidReleaseRange,
    InvalidAutoReleaseAmount,
    InvalidStereoLink,
    InvalidMeterRelease,
    MismatchedChannelBuffers,
    InvalidInterleavedLength,
}

impl LimiterError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidInputGain => "输入增益必须为有限数值且位于 -24.0 dB 至 +36.0 dB 之间",
            Self::InvalidCeiling => "输出天花板必须为有限数值且位于 -24.0 dBTP 至 0.0 dBTP 之间",
            Self::InvalidLookahead => "前瞻时间必须为有限数值且位于 0.0 ms 至 20.0 ms 之间",
            Self::LookaheadExceedsCapacity => "当前采样率下的前瞻样本数超出定长环形延迟线容量上限",
            Self::InvalidReleaseRange => {
                "快速释放与慢速释放时间必须位于 1.0 ms 至 5000.0 ms 之间，且快速释放不得大于慢速释放"
            }
            Self::InvalidAutoReleaseAmount => "自适应释放权重必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidStereoLink => "立体声链接系数必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidMeterRelease => {
                "表头回落时间必须为有限正数且位于 10.0 ms 至 2000.0 ms 之间"
            }
            Self::MismatchedChannelBuffers => "左右声道输入或输出缓冲区长度不一致",
            Self::InvalidInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterConfig {
    pub sample_rate_hz: f32,
    pub input_gain_db: f32,
    pub ceiling_dbtp: f32,
    pub lookahead_ms: f32,
    pub fast_release_ms: f32,
    pub slow_release_ms: f32,
    pub auto_release_amount: f32,
    pub stereo_link: f32,
    pub meter_release_ms: f32,
    pub safety_brickwall_clamp: bool,
}

impl LimiterConfig {
    pub fn max_lookahead_samples() -> usize {
        MAX_LOOKAHEAD_SAMPLES
    }

    pub fn oversample_factor() -> usize {
        OVERSAMPLE_FACTOR
    }

    pub fn fir_taps_per_phase() -> usize {
        FIR_TAPS_PER_PHASE
    }

    pub fn fir_group_delay_samples() -> usize {
        FIR_GROUP_DELAY_SAMPLES
    }

    pub fn mastering_streaming_default(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            input_gain_db: 0.0,
            ceiling_dbtp: -1.0,
            lookahead_ms: 2.0,
            fast_release_ms: 35.0,
            slow_release_ms: 320.0,
            auto_release_amount: 0.75,
            stereo_link: 1.0,
            meter_release_ms: 220.0,
            safety_brickwall_clamp: true,
        }
    }

    pub fn transparent_bus_default(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            input_gain_db: 0.0,
            ceiling_dbtp: -0.3,
            lookahead_ms: 3.0,
            fast_release_ms: 50.0,
            slow_release_ms: 450.0,
            auto_release_amount: 0.85,
            stereo_link: 0.85,
            meter_release_ms: 250.0,
            safety_brickwall_clamp: true,
        }
    }

    pub fn aggressive_loudness_default(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            input_gain_db: 4.0,
            ceiling_dbtp: -0.1,
            lookahead_ms: 1.5,
            fast_release_ms: 15.0,
            slow_release_ms: 180.0,
            auto_release_amount: 0.60,
            stereo_link: 0.90,
            meter_release_ms: 180.0,
            safety_brickwall_clamp: true,
        }
    }

    pub fn lookahead_samples(&self) -> usize {
        round_usize_f32(self.lookahead_ms * 0.001 * self.sample_rate_hz)
    }

    pub fn validate(&self) -> Result<(), LimiterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(LimiterError::InvalidSampleRate);
        }
        if !self.input_gain_db.is_finite()
            || self.input_gain_db < MIN_INPUT_GAIN_DB
            || self.input_gain_db > MAX_INPUT_GAIN_DB
        {
            return Err(LimiterError::InvalidInputGain);
        }
        if !self.ceiling_dbtp.is_finite()
            || self.ceiling_dbtp < MIN_CEILING_DBTP
            || self.ceiling_dbtp > MAX_CEILING_DBTP
        {
            return Err(LimiterError::InvalidCeiling);
        }
        if !self.lookahead_ms.is_finite()
            || self.lookahead_ms < MIN_LOOKAHEAD_MS
            || self.lookahead_ms > MAX_LOOKAHEAD_MS
        {
            return Err(LimiterError::InvalidLookahead);
        }
        if self.lookahead_samples() > MAX_LOOKAHEAD_SAMPLES {
            return Err(LimiterError::LookaheadExceedsCapacity);
        }
        if !self.fast_release_ms.is_finite()
            || !self.slow_release_ms.is_finite()
            || self.fast_release_ms < MIN_RELEASE_MS
            || self.fast_release_ms > MAX_RELEASE_MS
            || self.slow_release_ms < MIN_RELEASE_MS
            || self.slow_release_ms > MAX_RELEASE_MS
            || self.fast_release_ms > self.slow_release_ms
        {
            return Err(LimiterError::InvalidReleaseRange);
        }
        if !self.auto_release_amount.is_finite()
            || self.auto_release_amount < 0.0
            || self.auto_release_amount > 1.0
        {
            return Err(LimiterError::InvalidAutoReleaseAmount);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(LimiterError::InvalidStereoLink);
        }
        if !self.meter_release_ms.is_finite()
            || self.meter_release_ms < MIN_METER_RELEASE_MS
            || self.meter_release_ms > MAX_METER_RELEASE_MS
        {
            return Err(LimiterError::InvalidMeterRelease);
        }
        Ok(())
    }
}

impl Default for LimiterConfig {
    fn default() -> Self {
        Self::mastering_streaming_default(48_000.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TruePeakSample {
    pub phase_samples: [f32; OVERSAMPLE_FACTOR],
    pub true_peak_linear: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct TruePeakDetector4x {
    history: [f32; FIR_TAPS_PER_PHASE],
    write_index: usize,
}

impl TruePeakDetector4x {
    pub fn new() -> Self {
        Self {
            history: [0.0; FIR_TAPS_PER_PHASE],
            write_index: 0,
        }
    }

    pub fn group_delay_samples() -> usize {
        FIR_GROUP_DELAY_SAMPLES
    }

    pub fn reset(&mut self) {
        self.history = [0.0; FIR_TAPS_PER_PHASE];
        self.write_index = 0;
    }

    pub fn process_sample(&mut self, input: f32) -> TruePeakSample {
        let clean = sanitize_sample(input);
        self.history[self.write_index] = clean;

        let mut phase_samples = [0.0_f32; OVERSAMPLE_FACTOR];
        let mut peak = 0.0_f32;

        let mut phase = 0;
        while phase < OVERSAMPLE_FACTOR {
            let coeffs = &POLYPHASE_FIR_4X[phase];
            let mut acc = 0.0_f32;
            let mut tap = 0;
            while tap < FIR_TAPS_PER_PHASE {
                let idx = (self.write_index + FIR_TAPS_PER_PHASE - tap) % FIR_TAPS_PER_PHASE;
                acc += coeffs[tap] * self.history[idx];
                tap += 1;
            }
            phase_samples[phase] = acc;
            let mag = abs_f32(acc);
            if mag > peak {
                peak = mag;
            }
            phase += 1;
        }

        self.write_index = (self.write_index + 1) % FIR_TAPS_PER_PHASE;

        TruePeakSample {
            phase_samples,
            true_peak_linear: peak,
        }
    }
}

impl Default for TruePeakDetector4x {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy)]
struct FixedDelayLine {
    buffer: [f32; AUDIO_DELAY_CAPACITY],
    write_pos: usize,
    delay_samples: usize,
}

impl FixedDelayLine {
    const fn new(delay_samples: usize) -> Self {
        Self {
            buffer: [0.0; AUDIO_DELAY_CAPACITY],
            write_pos: 0,
            delay_samples,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; AUDIO_DELAY_CAPACITY];
        self.write_pos = 0;
    }

    fn set_delay(&mut self, delay_samples: usize) {
        if delay_samples < AUDIO_DELAY_CAPACITY {
            self.delay_samples = delay_samples;
        }
    }

    fn push_and_read(&mut self, input: f32) -> f32 {
        self.buffer[self.write_pos] = input;
        let read_pos =
            (self.write_pos + AUDIO_DELAY_CAPACITY - self.delay_samples) % AUDIO_DELAY_CAPACITY;
        let output = self.buffer[read_pos];
        self.write_pos = (self.write_pos + 1) % AUDIO_DELAY_CAPACITY;
        output
    }
}

#[derive(Debug, Clone, Copy)]
struct SlidingMaxQueue {
    values: [f32; DEQUE_CAPACITY],
    indices: [u64; DEQUE_CAPACITY],
    head: usize,
    tail: usize,
    len: usize,
}

impl SlidingMaxQueue {
    const fn new() -> Self {
        Self {
            values: [0.0; DEQUE_CAPACITY],
            indices: [0; DEQUE_CAPACITY],
            head: 0,
            tail: 0,
            len: 0,
        }
    }

    fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
    }

    fn push_and_max(&mut self, sample_index: u64, value: f32, window_len: usize) -> f32 {
        let effective_window = if window_len == 0 { 1 } else { window_len };
        let expire_before = sample_index.saturating_sub((effective_window - 1) as u64);

        while self.len > 0 && self.indices[self.head] < expire_before {
            self.head = (self.head + 1) % DEQUE_CAPACITY;
            self.len -= 1;
        }

        while self.len > 0 {
            let back = (self.tail + DEQUE_CAPACITY - 1) % DEQUE_CAPACITY;
            if self.values[back] <= value {
                self.tail = back;
                self.len -= 1;
            } else {
                break;
            }
        }

        if self.len < DEQUE_CAPACITY {
            self.values[self.tail] = value;
            self.indices[self.tail] = sample_index;
            self.tail = (self.tail + 1) % DEQUE_CAPACITY;
            self.len += 1;
        }

        self.values[self.head]
    }
}

#[derive(Debug, Clone, Copy)]
struct ProgramDependentEnvelope {
    fast_env_db: f32,
    slow_env_db: f32,
    output_gr_db: f32,
    sustained_activity: f32,
    attack_coeff: f32,
    fast_release_coeff: f32,
    slow_release_coeff: f32,
    activity_attack_coeff: f32,
    activity_release_coeff: f32,
    fast_release_ms: f32,
    slow_release_ms: f32,
    auto_release_amount: f32,
    effective_release_ms: f32,
}

impl ProgramDependentEnvelope {
    fn new(config: &LimiterConfig) -> Self {
        let mut env = Self {
            fast_env_db: 0.0,
            slow_env_db: 0.0,
            output_gr_db: 0.0,
            sustained_activity: 0.0,
            attack_coeff: 0.0,
            fast_release_coeff: 0.0,
            slow_release_coeff: 0.0,
            activity_attack_coeff: 0.0,
            activity_release_coeff: 0.0,
            fast_release_ms: config.fast_release_ms,
            slow_release_ms: config.slow_release_ms,
            auto_release_amount: config.auto_release_amount,
            effective_release_ms: config.fast_release_ms,
        };
        env.update_coefficients(config);
        env
    }

    fn update_coefficients(&mut self, config: &LimiterConfig) {
        let attack_ms = if config.lookahead_ms > 0.0 {
            config.lookahead_ms * 0.22
        } else {
            0.0
        };
        self.attack_coeff = time_constant_coeff(attack_ms, config.sample_rate_hz);
        self.fast_release_coeff =
            time_constant_coeff(config.fast_release_ms, config.sample_rate_hz);
        self.slow_release_coeff =
            time_constant_coeff(config.slow_release_ms, config.sample_rate_hz);
        self.activity_attack_coeff = time_constant_coeff(30.0, config.sample_rate_hz);
        self.activity_release_coeff =
            time_constant_coeff(config.slow_release_ms * 0.75, config.sample_rate_hz);
        self.fast_release_ms = config.fast_release_ms;
        self.slow_release_ms = config.slow_release_ms;
        self.auto_release_amount = config.auto_release_amount;
    }

    fn reset(&mut self) {
        self.fast_env_db = 0.0;
        self.slow_env_db = 0.0;
        self.output_gr_db = 0.0;
        self.sustained_activity = 0.0;
        self.effective_release_ms = self.fast_release_ms;
    }

    fn process(&mut self, lookahead_target_gr_db: f32, aligned_required_gr_db: f32) -> f32 {
        let target = max_f32(lookahead_target_gr_db, 0.0);
        let floor_req = max_f32(aligned_required_gr_db, 0.0);

        if target >= self.fast_env_db {
            self.fast_env_db =
                self.attack_coeff * self.fast_env_db + (1.0 - self.attack_coeff) * target;
        } else {
            self.fast_env_db = self.fast_release_coeff * self.fast_env_db
                + (1.0 - self.fast_release_coeff) * target;
        }

        if target >= self.slow_env_db {
            self.slow_env_db =
                self.attack_coeff * self.slow_env_db + (1.0 - self.attack_coeff) * target;
        } else {
            self.slow_env_db = self.slow_release_coeff * self.slow_env_db
                + (1.0 - self.slow_release_coeff) * target;
        }

        let active_drive = clamp_f32(target / 6.0, 0.0, 1.0);
        if active_drive >= self.sustained_activity {
            self.sustained_activity = self.activity_attack_coeff * self.sustained_activity
                + (1.0 - self.activity_attack_coeff) * active_drive;
        } else {
            self.sustained_activity = self.activity_release_coeff * self.sustained_activity
                + (1.0 - self.activity_release_coeff) * active_drive;
        }

        let blend = clamp_f32(self.auto_release_amount * self.sustained_activity, 0.0, 1.0);
        let blended = self.fast_env_db + blend * (self.slow_env_db - self.fast_env_db);

        self.effective_release_ms =
            self.fast_release_ms + blend * (self.slow_release_ms - self.fast_release_ms);
        self.output_gr_db = max_f32(blended, floor_req);

        if self.fast_env_db < floor_req {
            self.fast_env_db = floor_req;
        }
        if self.slow_env_db < floor_req {
            self.slow_env_db = floor_req;
        }

        self.output_gr_db
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterMeterSnapshot {
    pub input_true_peak_dbtp_l: f32,
    pub input_true_peak_dbtp_r: f32,
    pub output_true_peak_dbtp_l: f32,
    pub output_true_peak_dbtp_r: f32,
    pub gain_reduction_db_l: f32,
    pub gain_reduction_db_r: f32,
    pub gain_reduction_db: f32,
    pub max_gain_reduction_db: f32,
    pub max_output_true_peak_dbtp: f32,
    pub effective_release_ms: f32,
    pub safety_clamp_events: u64,
    pub is_limiting: bool,
}

impl LimiterMeterSnapshot {
    pub fn silent() -> Self {
        Self {
            input_true_peak_dbtp_l: FLOOR_DB,
            input_true_peak_dbtp_r: FLOOR_DB,
            output_true_peak_dbtp_l: FLOOR_DB,
            output_true_peak_dbtp_r: FLOOR_DB,
            gain_reduction_db_l: 0.0,
            gain_reduction_db_r: 0.0,
            gain_reduction_db: 0.0,
            max_gain_reduction_db: 0.0,
            max_output_true_peak_dbtp: FLOOR_DB,
            effective_release_ms: 0.0,
            safety_clamp_events: 0,
            is_limiting: false,
        }
    }
}

pub struct TruePeakBrickwallLimiter {
    config: LimiterConfig,
    bypass: bool,
    input_gain_linear: f32,
    ceiling_linear: f32,
    lookahead_samples: usize,
    sample_counter: u64,

    input_detector_l: TruePeakDetector4x,
    input_detector_r: TruePeakDetector4x,
    output_detector_l: TruePeakDetector4x,
    output_detector_r: TruePeakDetector4x,

    audio_delay_l: FixedDelayLine,
    audio_delay_r: FixedDelayLine,
    aligned_tp_delay_l: FixedDelayLine,
    aligned_tp_delay_r: FixedDelayLine,

    peak_window_l: SlidingMaxQueue,
    peak_window_r: SlidingMaxQueue,

    envelope_l: ProgramDependentEnvelope,
    envelope_r: ProgramDependentEnvelope,

    meter_release_coeff: f32,
    meter_in_tp_l: f32,
    meter_in_tp_r: f32,
    meter_out_tp_l: f32,
    meter_out_tp_r: f32,
    meter_gr_db_l: f32,
    meter_gr_db_r: f32,
    max_gr_db: f32,
    max_out_tp_linear: f32,
    safety_clamp_events: u64,
}

impl TruePeakBrickwallLimiter {
    pub fn new(config: LimiterConfig) -> Result<Self, LimiterError> {
        config.validate()?;
        let lookahead_samples = config.lookahead_samples();
        let total_audio_delay = lookahead_samples + FIR_GROUP_DELAY_SAMPLES;
        let envelope_l = ProgramDependentEnvelope::new(&config);
        let envelope_r = ProgramDependentEnvelope::new(&config);

        Ok(Self {
            config,
            bypass: false,
            input_gain_linear: db_to_linear(config.input_gain_db),
            ceiling_linear: db_to_linear(config.ceiling_dbtp),
            lookahead_samples,
            sample_counter: 0,
            input_detector_l: TruePeakDetector4x::new(),
            input_detector_r: TruePeakDetector4x::new(),
            output_detector_l: TruePeakDetector4x::new(),
            output_detector_r: TruePeakDetector4x::new(),
            audio_delay_l: FixedDelayLine::new(total_audio_delay),
            audio_delay_r: FixedDelayLine::new(total_audio_delay),
            aligned_tp_delay_l: FixedDelayLine::new(lookahead_samples),
            aligned_tp_delay_r: FixedDelayLine::new(lookahead_samples),
            peak_window_l: SlidingMaxQueue::new(),
            peak_window_r: SlidingMaxQueue::new(),
            envelope_l,
            envelope_r,
            meter_release_coeff: time_constant_coeff(
                config.meter_release_ms,
                config.sample_rate_hz,
            ),
            meter_in_tp_l: 0.0,
            meter_in_tp_r: 0.0,
            meter_out_tp_l: 0.0,
            meter_out_tp_r: 0.0,
            meter_gr_db_l: 0.0,
            meter_gr_db_r: 0.0,
            max_gr_db: 0.0,
            max_out_tp_linear: 0.0,
            safety_clamp_events: 0,
        })
    }

    pub fn config(&self) -> LimiterConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.lookahead_samples + FIR_GROUP_DELAY_SAMPLES
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypass
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.bypass = bypass;
    }

    pub fn update_config(&mut self, config: LimiterConfig) -> Result<(), LimiterError> {
        config.validate()?;
        let new_lookahead = config.lookahead_samples();
        let lookahead_changed = new_lookahead != self.lookahead_samples;

        self.config = config;
        self.input_gain_linear = db_to_linear(config.input_gain_db);
        self.ceiling_linear = db_to_linear(config.ceiling_dbtp);
        self.lookahead_samples = new_lookahead;
        self.envelope_l.update_coefficients(&config);
        self.envelope_r.update_coefficients(&config);
        self.meter_release_coeff =
            time_constant_coeff(config.meter_release_ms, config.sample_rate_hz);

        if lookahead_changed {
            let total_audio_delay = new_lookahead + FIR_GROUP_DELAY_SAMPLES;
            self.audio_delay_l.set_delay(total_audio_delay);
            self.audio_delay_r.set_delay(total_audio_delay);
            self.aligned_tp_delay_l.set_delay(new_lookahead);
            self.aligned_tp_delay_r.set_delay(new_lookahead);
            self.peak_window_l.reset();
            self.peak_window_r.reset();
        }
        Ok(())
    }

    pub fn set_ceiling_dbtp(&mut self, ceiling_dbtp: f32) -> Result<(), LimiterError> {
        let mut next = self.config;
        next.ceiling_dbtp = ceiling_dbtp;
        self.update_config(next)
    }

    pub fn set_input_gain_db(&mut self, input_gain_db: f32) -> Result<(), LimiterError> {
        let mut next = self.config;
        next.input_gain_db = input_gain_db;
        self.update_config(next)
    }

    pub fn set_stereo_link(&mut self, stereo_link: f32) -> Result<(), LimiterError> {
        let mut next = self.config;
        next.stereo_link = stereo_link;
        self.update_config(next)
    }

    pub fn set_auto_release_amount(&mut self, amount: f32) -> Result<(), LimiterError> {
        let mut next = self.config;
        next.auto_release_amount = amount;
        self.update_config(next)
    }

    pub fn reset(&mut self) {
        self.sample_counter = 0;
        self.input_detector_l.reset();
        self.input_detector_r.reset();
        self.output_detector_l.reset();
        self.output_detector_r.reset();
        self.audio_delay_l.reset();
        self.audio_delay_r.reset();
        self.aligned_tp_delay_l.reset();
        self.aligned_tp_delay_r.reset();
        self.peak_window_l.reset();
        self.peak_window_r.reset();
        self.envelope_l.reset();
        self.envelope_r.reset();
        self.reset_meters();
    }

    pub fn reset_meters(&mut self) {
        self.meter_in_tp_l = 0.0;
        self.meter_in_tp_r = 0.0;
        self.meter_out_tp_l = 0.0;
        self.meter_out_tp_r = 0.0;
        self.meter_gr_db_l = 0.0;
        self.meter_gr_db_r = 0.0;
        self.max_gr_db = 0.0;
        self.max_out_tp_linear = 0.0;
        self.safety_clamp_events = 0;
    }

    pub fn reset_peak_hold(&mut self) {
        self.max_gr_db = 0.0;
        self.max_out_tp_linear = 0.0;
        self.safety_clamp_events = 0;
    }

    pub fn meter_snapshot(&self) -> LimiterMeterSnapshot {
        let gr_l = -self.meter_gr_db_l;
        let gr_r = -self.meter_gr_db_r;
        let worst_gr = if gr_l < gr_r { gr_l } else { gr_r };
        let eff_rel = max_f32(
            self.envelope_l.effective_release_ms,
            self.envelope_r.effective_release_ms,
        );
        let is_limiting = !self.bypass
            && (self.envelope_l.output_gr_db >= LIMITING_THRESHOLD_DB
                || self.envelope_r.output_gr_db >= LIMITING_THRESHOLD_DB);

        LimiterMeterSnapshot {
            input_true_peak_dbtp_l: linear_to_db(self.meter_in_tp_l),
            input_true_peak_dbtp_r: linear_to_db(self.meter_in_tp_r),
            output_true_peak_dbtp_l: linear_to_db(self.meter_out_tp_l),
            output_true_peak_dbtp_r: linear_to_db(self.meter_out_tp_r),
            gain_reduction_db_l: gr_l,
            gain_reduction_db_r: gr_r,
            gain_reduction_db: worst_gr,
            max_gain_reduction_db: -self.max_gr_db,
            max_output_true_peak_dbtp: linear_to_db(self.max_out_tp_linear),
            effective_release_ms: eff_rel,
            safety_clamp_events: self.safety_clamp_events,
            is_limiting,
        }
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let driven_l = sanitize_sample(left) * self.input_gain_linear;
        let driven_r = sanitize_sample(right) * self.input_gain_linear;

        let in_tp_l = self
            .input_detector_l
            .process_sample(driven_l)
            .true_peak_linear;
        let in_tp_r = self
            .input_detector_r
            .process_sample(driven_r)
            .true_peak_linear;

        let window_len = self.lookahead_samples + 1;
        let win_peak_l = self
            .peak_window_l
            .push_and_max(self.sample_counter, in_tp_l, window_len);
        let win_peak_r = self
            .peak_window_r
            .push_and_max(self.sample_counter, in_tp_r, window_len);

        let aligned_tp_l = self.aligned_tp_delay_l.push_and_read(in_tp_l);
        let aligned_tp_r = self.aligned_tp_delay_r.push_and_read(in_tp_r);

        let delayed_l = self.audio_delay_l.push_and_read(driven_l);
        let delayed_r = self.audio_delay_r.push_and_read(driven_r);

        self.sample_counter = self.sample_counter.wrapping_add(1);

        let ceiling_db = self.config.ceiling_dbtp;
        let target_gr_l = max_f32(0.0, linear_to_db(win_peak_l) - ceiling_db);
        let target_gr_r = max_f32(0.0, linear_to_db(win_peak_r) - ceiling_db);

        let aligned_peak_l = max_f32(aligned_tp_l, abs_f32(delayed_l));
        let aligned_peak_r = max_f32(aligned_tp_r, abs_f32(delayed_r));
        let aligned_gr_l = max_f32(0.0, linear_to_db(aligned_peak_l) - ceiling_db);
        let aligned_gr_r = max_f32(0.0, linear_to_db(aligned_peak_r) - ceiling_db);

        let link = self.config.stereo_link;
        let linked_target = max_f32(target_gr_l, target_gr_r);
        let linked_aligned = max_f32(aligned_gr_l, aligned_gr_r);

        let eff_target_l = target_gr_l + link * (linked_target - target_gr_l);
        let eff_target_r = target_gr_r + link * (linked_target - target_gr_r);
        let eff_aligned_l = aligned_gr_l + link * (linked_aligned - aligned_gr_l);
        let eff_aligned_r = aligned_gr_r + link * (linked_aligned - aligned_gr_r);

        let applied_gr_l = self.envelope_l.process(eff_target_l, eff_aligned_l);
        let applied_gr_r = self.envelope_r.process(eff_target_r, eff_aligned_r);

        let (mut out_l, mut out_r, active_gr_l, active_gr_r) = if self.bypass {
            (delayed_l, delayed_r, 0.0_f32, 0.0_f32)
        } else {
            let gain_l = db_to_linear(-applied_gr_l);
            let gain_r = db_to_linear(-applied_gr_r);
            (
                delayed_l * gain_l,
                delayed_r * gain_r,
                applied_gr_l,
                applied_gr_r,
            )
        };

        if !self.bypass && self.config.safety_brickwall_clamp {
            let limit = self.ceiling_linear;
            if out_l > limit {
                out_l = limit;
                self.safety_clamp_events = self.safety_clamp_events.saturating_add(1);
            } else if out_l < -limit {
                out_l = -limit;
                self.safety_clamp_events = self.safety_clamp_events.saturating_add(1);
            }

            if out_r > limit {
                out_r = limit;
                self.safety_clamp_events = self.safety_clamp_events.saturating_add(1);
            } else if out_r < -limit {
                out_r = -limit;
                self.safety_clamp_events = self.safety_clamp_events.saturating_add(1);
            }
        }

        let out_tp_l = self
            .output_detector_l
            .process_sample(out_l)
            .true_peak_linear;
        let out_tp_r = self
            .output_detector_r
            .process_sample(out_r)
            .true_peak_linear;

        let mr = self.meter_release_coeff;
        self.meter_in_tp_l = max_f32(in_tp_l, self.meter_in_tp_l * mr);
        self.meter_in_tp_r = max_f32(in_tp_r, self.meter_in_tp_r * mr);
        self.meter_out_tp_l = max_f32(out_tp_l, self.meter_out_tp_l * mr);
        self.meter_out_tp_r = max_f32(out_tp_r, self.meter_out_tp_r * mr);
        self.meter_gr_db_l = max_f32(active_gr_l, self.meter_gr_db_l * mr);
        self.meter_gr_db_r = max_f32(active_gr_r, self.meter_gr_db_r * mr);

        let frame_max_gr = max_f32(active_gr_l, active_gr_r);
        if frame_max_gr > self.max_gr_db {
            self.max_gr_db = frame_max_gr;
        }
        let frame_max_out_tp = max_f32(out_tp_l, out_tp_r);
        if frame_max_out_tp > self.max_out_tp_linear {
            self.max_out_tp_linear = frame_max_out_tp;
        }

        (out_l, out_r)
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), LimiterError> {
        if left.len() != right.len() {
            return Err(LimiterError::MismatchedChannelBuffers);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block(
        &mut self,
        input_left: &[f32],
        input_right: &[f32],
        output_left: &mut [f32],
        output_right: &mut [f32],
    ) -> Result<(), LimiterError> {
        let len = input_left.len();
        if input_right.len() != len || output_left.len() != len || output_right.len() != len {
            return Err(LimiterError::MismatchedChannelBuffers);
        }
        let mut idx = 0;
        while idx < len {
            let (out_l, out_r) = self.process_frame(input_left[idx], input_right[idx]);
            output_left[idx] = out_l;
            output_right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), LimiterError> {
        if interleaved.len() % 2 != 0 {
            return Err(LimiterError::InvalidInterleavedLength);
        }
        let mut idx = 0;
        while idx < interleaved.len() {
            let (out_l, out_r) = self.process_frame(interleaved[idx], interleaved[idx + 1]);
            interleaved[idx] = out_l;
            interleaved[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
