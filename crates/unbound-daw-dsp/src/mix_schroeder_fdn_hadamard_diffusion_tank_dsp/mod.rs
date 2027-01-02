#![cfg_attr(not(test), no_std)]

use core::fmt;

const FDN_ORDER: usize = 8;
const AP_STAGES_PER_SIDE: usize = 4;
const EARLY_TAP_COUNT: usize = 8;
const MAX_PRE_DELAY_LEN: usize = 4096;
const MAX_EARLY_LEN: usize = 2048;
const MAX_AP_LEN: usize = 1024;
const MAX_FDN_LEN: usize = 4096;
const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 192000.0;
const MAX_PRE_DELAY_MS: f64 = 250.0;
const MIN_DECAY_RT60_S: f64 = 0.1;
const MAX_DECAY_RT60_S: f64 = 30.0;
const MAX_DAMPING: f64 = 0.99;
const MAX_DIFFUSION: f64 = 0.95;
const MIN_ROOM_SIZE: f64 = 0.25;
const MAX_ROOM_SIZE: f64 = 2.0;
const MAX_MOD_RATE_HZ: f64 = 5.0;
const MAX_MOD_DEPTH_MS: f64 = 3.0;
const MIN_LOW_CUT_HZ: f64 = 20.0;
const MAX_LOW_CUT_HZ: f64 = 2000.0;
const MIN_HIGH_CUT_HZ: f64 = 1000.0;
const MAX_HIGH_CUT_HZ: f64 = 20000.0;
const MAX_STEREO_WIDTH: f64 = 2.0;
const MIN_OUTPUT_GAIN_DB: f64 = -24.0;
const MAX_OUTPUT_GAIN_DB: f64 = 12.0;
const REF_SAMPLE_RATE_HZ: f64 = 48000.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-20;
const MIN_FLOOR_DB: f64 = -120.0;
const PI_F64: f64 = 3.141592653589793;
const TWO_PI_F64: f64 = 6.283185307179586;
const LN_2_F64: f64 = 0.6931471805599453;
const LN_10_F64: f64 = 2.302585092994046;
const INV_LN_10_F64: f64 = 0.4342944819032518;
const INV_SQRT_8_F64: f64 = 0.3535533905932738;
const SQRT_2_F64: f64 = 1.4142135623730951;
const INV_SQRT_2_F64: f64 = 0.7071067811865476;

const BASE_FDN_DELAYS_48K: [usize; FDN_ORDER] = [709, 853, 991, 1129, 1277, 1433, 1597, 1759];

const BASE_AP_DELAYS_LEFT_48K: [usize; AP_STAGES_PER_SIDE] = [149, 227, 347, 509];
const BASE_AP_DELAYS_RIGHT_48K: [usize; AP_STAGES_PER_SIDE] = [163, 251, 379, 541];

const EARLY_TAP_MS: [f64; EARLY_TAP_COUNT] = [4.7, 9.3, 13.9, 19.1, 25.3, 31.7, 39.1, 47.9];
const EARLY_TAP_GAINS: [f64; EARLY_TAP_COUNT] = [0.82, 0.71, 0.63, 0.54, 0.46, 0.39, 0.33, 0.27];
const EARLY_TAP_PAN: [f64; EARLY_TAP_COUNT] = [-0.65, 0.55, -0.35, 0.75, -0.80, 0.30, -0.20, 0.60];

#[inline]
fn abs_f64(value: f64) -> f64 {
    if value < 0.0 {
        -value
    } else if value == 0.0 {
        0.0
    } else {
        value
    }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f64(value: f64, low: f64, high: f64) -> f64 {
    if value < low {
        low
    } else if value > high {
        high
    } else {
        value
    }
}

#[inline]
fn sanitize_f64(value: f64) -> (f64, bool) {
    if !value.is_finite() {
        (0.0, true)
    } else if abs_f64(value) < DENORMAL_THRESHOLD {
        (0.0, false)
    } else {
        (value, false)
    }
}

#[inline]
fn floor_f64(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    let truncated = value as i64;
    let as_float = truncated as f64;
    if as_float > value {
        as_float - 1.0
    } else {
        as_float
    }
}

fn sqrt_f64(value: f64) -> f64 {
    if !value.is_finite() || value <= 0.0 {
        return 0.0;
    }
    let mut guess = if value >= 1.0 { value * 0.5 } else { 1.0 };
    let mut step = 0usize;
    while step < 24 {
        let next = 0.5 * (guess + value / guess);
        if abs_f64(next - guess) <= 1.0e-15 * max_f64(1.0, next) {
            return next;
        }
        guess = next;
        step += 1;
    }
    guess
}

fn exp_f64(input: f64) -> f64 {
    if !input.is_finite() {
        return if input > 0.0 { f64::INFINITY } else { 0.0 };
    }
    let x = clamp_f64(input, -700.0, 700.0);
    let k = floor_f64(x / LN_2_F64 + 0.5);
    let r = x - k * LN_2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1usize;
    while idx <= 18 {
        term *= r / (idx as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        idx += 1;
    }
    let mut scale = 1.0;
    let mut count = k as i64;
    if count >= 0 {
        while count > 0 {
            scale *= 2.0;
            count -= 1;
        }
        sum * scale
    } else {
        let mut neg = -count;
        while neg > 0 {
            scale *= 2.0;
            neg -= 1;
        }
        sum / scale
    }
}

fn ln_f64(input: f64) -> f64 {
    if !input.is_finite() || input <= 0.0 {
        return MIN_FLOOR_DB * LN_10_F64;
    }
    let mut m = input;
    let mut k = 0i64;
    while m >= SQRT_2_F64 {
        m *= 0.5;
        k += 1;
    }
    while m < INV_SQRT_2_F64 {
        m *= 2.0;
        k -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = t;
    let mut denom = 3usize;
    let mut iter = 0usize;
    while iter < 16 {
        power *= t2;
        let term = power / (denom as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        denom += 2;
        iter += 1;
    }
    2.0 * sum + (k as f64) * LN_2_F64
}

#[inline]
fn pow10_f64(exponent: f64) -> f64 {
    exp_f64(exponent * LN_10_F64)
}

#[inline]
fn log10_f64(value: f64) -> f64 {
    ln_f64(value) * INV_LN_10_F64
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

#[inline]
fn linear_to_db(linear: f64) -> f64 {
    let mag = abs_f64(linear);
    if mag <= 1.0e-6 {
        MIN_FLOOR_DB
    } else {
        max_f64(MIN_FLOOR_DB, 20.0 * log10_f64(mag))
    }
}

fn wrap_phase_f64(angle: f64) -> f64 {
    if !angle.is_finite() {
        return 0.0;
    }
    let cycles = floor_f64((angle + PI_F64) / TWO_PI_F64);
    angle - cycles * TWO_PI_F64
}

fn sin_f64(angle: f64) -> f64 {
    let mut x = wrap_phase_f64(angle);
    if x > PI_F64 * 0.5 {
        x = PI_F64 - x;
    } else if x < -PI_F64 * 0.5 {
        x = -PI_F64 - x;
    }
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    let mut n = 1usize;
    while n <= 9 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        term *= -x2 / (d1 * d2);
        sum += term;
        n += 1;
    }
    sum
}

fn tanh_soft_limit(input: f64) -> f64 {
    if !input.is_finite() {
        return 0.0;
    }
    let x = clamp_f64(input, -8.0, 8.0);
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReverbError {
    InvalidSampleRate,
    InvalidPreDelay,
    InvalidDecayTime,
    InvalidDamping,
    InvalidDiffusion,
    InvalidRoomSize,
    InvalidModRate,
    InvalidModDepth,
    InvalidLowCut,
    InvalidHighCut,
    InvalidCrossoverCutoff,
    InvalidEarlyLevel,
    InvalidLateLevel,
    InvalidStereoWidth,
    InvalidWetMix,
    InvalidOutputGain,
    InvalidBufferLength,
    NonFiniteInput,
}

impl ReverbError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，允许范围为 8000 Hz 至 192000 Hz",
            Self::InvalidPreDelay => "预延迟时间无效，允许范围为 0 ms 至 250 ms",
            Self::InvalidDecayTime => "混响衰减时间 RT60 无效，允许范围为 0.1 s 至 30.0 s",
            Self::InvalidDamping => "高频阻尼系数无效，允许范围为 0.0 至 0.99",
            Self::InvalidDiffusion => "扩散系数无效，允许范围为 0.0 至 0.95",
            Self::InvalidRoomSize => "房间尺度无效，允许范围为 0.25 至 2.0",
            Self::InvalidModRate => "调制速率无效，允许范围为 0.0 Hz 至 5.0 Hz",
            Self::InvalidModDepth => "调制深度无效，允许范围为 0.0 ms 至 3.0 ms",
            Self::InvalidLowCut => "低切频率无效，允许范围为 20 Hz 至 2000 Hz",
            Self::InvalidHighCut => "高切频率无效，允许范围为 1000 Hz 至 20000 Hz",
            Self::InvalidCrossoverCutoff => "低切频率必须严格低于高切频率且低于奈奎斯特频率",
            Self::InvalidEarlyLevel => "早期反射电平无效，允许范围为 0.0 至 1.0",
            Self::InvalidLateLevel => "晚期混响尾音电平无效，允许范围为 0.0 至 1.0",
            Self::InvalidStereoWidth => "立体声宽度无效，允许范围为 0.0 至 2.0",
            Self::InvalidWetMix => "湿声混合比无效，允许范围为 0.0 至 1.0",
            Self::InvalidOutputGain => "输出增益无效，允许范围为 -24 dB 至 +12 dB",
            Self::InvalidBufferLength => "左右声道缓冲区长度不一致",
            Self::NonFiniteInput => "输入音频包含非法非有限浮点值",
        }
    }
}

impl fmt::Display for ReverbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiffusionTankConfig {
    pub sample_rate_hz: f64,
    pub pre_delay_ms: f64,
    pub decay_rt60_s: f64,
    pub damping: f64,
    pub diffusion: f64,
    pub room_size: f64,
    pub mod_rate_hz: f64,
    pub mod_depth_ms: f64,
    pub low_cut_hz: f64,
    pub high_cut_hz: f64,
    pub early_level: f64,
    pub late_level: f64,
    pub stereo_width: f64,
    pub wet_mix: f64,
    pub output_gain_db: f64,
    pub freeze: bool,
    pub bypass: bool,
}

impl Default for DiffusionTankConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: REF_SAMPLE_RATE_HZ,
            pre_delay_ms: 18.0,
            decay_rt60_s: 2.4,
            damping: 0.35,
            diffusion: 0.72,
            room_size: 1.0,
            mod_rate_hz: 0.65,
            mod_depth_ms: 0.45,
            low_cut_hz: 80.0,
            high_cut_hz: 12000.0,
            early_level: 0.30,
            late_level: 0.85,
            stereo_width: 1.0,
            wet_mix: 0.35,
            output_gain_db: 0.0,
            freeze: false,
            bypass: false,
        }
    }
}

impl DiffusionTankConfig {
    pub fn validate(&self) -> Result<(), ReverbError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ReverbError::InvalidSampleRate);
        }
        if !self.pre_delay_ms.is_finite()
            || self.pre_delay_ms < 0.0
            || self.pre_delay_ms > MAX_PRE_DELAY_MS
        {
            return Err(ReverbError::InvalidPreDelay);
        }
        if !self.decay_rt60_s.is_finite()
            || self.decay_rt60_s < MIN_DECAY_RT60_S
            || self.decay_rt60_s > MAX_DECAY_RT60_S
        {
            return Err(ReverbError::InvalidDecayTime);
        }
        if !self.damping.is_finite() || self.damping < 0.0 || self.damping > MAX_DAMPING {
            return Err(ReverbError::InvalidDamping);
        }
        if !self.diffusion.is_finite() || self.diffusion < 0.0 || self.diffusion > MAX_DIFFUSION {
            return Err(ReverbError::InvalidDiffusion);
        }
        if !self.room_size.is_finite()
            || self.room_size < MIN_ROOM_SIZE
            || self.room_size > MAX_ROOM_SIZE
        {
            return Err(ReverbError::InvalidRoomSize);
        }
        if !self.mod_rate_hz.is_finite()
            || self.mod_rate_hz < 0.0
            || self.mod_rate_hz > MAX_MOD_RATE_HZ
        {
            return Err(ReverbError::InvalidModRate);
        }
        if !self.mod_depth_ms.is_finite()
            || self.mod_depth_ms < 0.0
            || self.mod_depth_ms > MAX_MOD_DEPTH_MS
        {
            return Err(ReverbError::InvalidModDepth);
        }
        if !self.low_cut_hz.is_finite()
            || self.low_cut_hz < MIN_LOW_CUT_HZ
            || self.low_cut_hz > MAX_LOW_CUT_HZ
        {
            return Err(ReverbError::InvalidLowCut);
        }
        if !self.high_cut_hz.is_finite()
            || self.high_cut_hz < MIN_HIGH_CUT_HZ
            || self.high_cut_hz > MAX_HIGH_CUT_HZ
        {
            return Err(ReverbError::InvalidHighCut);
        }
        let nyquist = self.sample_rate_hz * 0.49;
        if self.low_cut_hz >= self.high_cut_hz || self.low_cut_hz >= nyquist {
            return Err(ReverbError::InvalidCrossoverCutoff);
        }
        if !self.early_level.is_finite() || self.early_level < 0.0 || self.early_level > 1.0 {
            return Err(ReverbError::InvalidEarlyLevel);
        }
        if !self.late_level.is_finite() || self.late_level < 0.0 || self.late_level > 1.0 {
            return Err(ReverbError::InvalidLateLevel);
        }
        if !self.stereo_width.is_finite()
            || self.stereo_width < 0.0
            || self.stereo_width > MAX_STEREO_WIDTH
        {
            return Err(ReverbError::InvalidStereoWidth);
        }
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(ReverbError::InvalidWetMix);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(ReverbError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiffusionTankTelemetry {
    pub peak_input_db: f64,
    pub peak_output_db: f64,
    pub tank_energy: f64,
    pub effective_rt60_s: f64,
    pub processed_frames: u64,
    pub freeze_active: bool,
    pub clipped_samples: u64,
    pub non_finite_resets: u64,
}

impl Default for DiffusionTankTelemetry {
    fn default() -> Self {
        Self {
            peak_input_db: MIN_FLOOR_DB,
            peak_output_db: MIN_FLOOR_DB,
            tank_energy: 0.0,
            effective_rt60_s: 2.4,
            processed_frames: 0,
            freeze_active: false,
            clipped_samples: 0,
            non_finite_resets: 0,
        }
    }
}

pub fn apply_hadamard_8x8(input: [f64; FDN_ORDER]) -> [f64; FDN_ORDER] {
    let a0 = input[0] + input[1];
    let a1 = input[0] - input[1];
    let a2 = input[2] + input[3];
    let a3 = input[2] - input[3];
    let a4 = input[4] + input[5];
    let a5 = input[4] - input[5];
    let a6 = input[6] + input[7];
    let a7 = input[6] - input[7];

    let b0 = a0 + a2;
    let b1 = a1 + a3;
    let b2 = a0 - a2;
    let b3 = a1 - a3;
    let b4 = a4 + a6;
    let b5 = a5 + a7;
    let b6 = a4 - a6;
    let b7 = a5 - a7;

    [
        (b0 + b4) * INV_SQRT_8_F64,
        (b1 + b5) * INV_SQRT_8_F64,
        (b2 + b6) * INV_SQRT_8_F64,
        (b3 + b7) * INV_SQRT_8_F64,
        (b0 - b4) * INV_SQRT_8_F64,
        (b1 - b5) * INV_SQRT_8_F64,
        (b2 - b6) * INV_SQRT_8_F64,
        (b3 - b7) * INV_SQRT_8_F64,
    ]
}

pub fn compute_rt60_feedback_gain(delay_samples: f64, sample_rate_hz: f64, rt60_s: f64) -> f64 {
    if !delay_samples.is_finite()
        || !sample_rate_hz.is_finite()
        || !rt60_s.is_finite()
        || delay_samples <= 0.0
        || sample_rate_hz <= 0.0
        || rt60_s <= 0.0
    {
        return 0.0;
    }
    let exponent = -3.0 * delay_samples / (sample_rate_hz * rt60_s);
    clamp_f64(pow10_f64(exponent), 0.0, 0.99995)
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    coeff: f64,
    state: f64,
}

impl OnePoleLowpass {
    fn new() -> Self {
        Self {
            coeff: 0.0,
            state: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let clamped_hz = clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.48);
        let w = TWO_PI_F64 * clamped_hz / sample_rate_hz;
        self.coeff = clamp_f64(exp_f64(-w), 0.0, 0.9999);
    }

    fn process(&mut self, input: f64) -> f64 {
        let next = input * (1.0 - self.coeff) + self.state * self.coeff;
        let (clean, _) = sanitize_f64(next);
        self.state = clean;
        clean
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHighpass {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleHighpass {
    fn new() -> Self {
        Self {
            coeff: 0.99,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let clamped_hz = clamp_f64(cutoff_hz, 10.0, sample_rate_hz * 0.45);
        let w = TWO_PI_F64 * clamped_hz / sample_rate_hz;
        self.coeff = clamp_f64(exp_f64(-w), 0.0, 0.9999);
    }

    fn process(&mut self, input: f64) -> f64 {
        let next = self.coeff * (self.prev_out + input - self.prev_in);
        let (clean, _) = sanitize_f64(next);
        self.prev_in = input;
        self.prev_out = clean;
        clean
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }
}

struct AllpassStage {
    buffer: [f32; MAX_AP_LEN],
    write_pos: usize,
    delay_samples: usize,
}

impl AllpassStage {
    fn new(delay_samples: usize) -> Self {
        Self {
            buffer: [0.0; MAX_AP_LEN],
            write_pos: 0,
            delay_samples: delay_samples.clamp(1, MAX_AP_LEN - 1),
        }
    }

    fn set_delay(&mut self, delay_samples: usize) {
        self.delay_samples = delay_samples.clamp(1, MAX_AP_LEN - 1);
    }

    fn process(&mut self, input: f64, gain: f64) -> f64 {
        let read_pos = (self.write_pos + MAX_AP_LEN - self.delay_samples) % MAX_AP_LEN;
        let delayed = self.buffer[read_pos] as f64;
        let v = input + gain * delayed;
        let (clean_v, _) = sanitize_f64(v);
        let output = delayed - gain * clean_v;
        self.buffer[self.write_pos] = clean_v as f32;
        self.write_pos = (self.write_pos + 1) % MAX_AP_LEN;
        let (clean_out, _) = sanitize_f64(output);
        clean_out
    }

    fn reset(&mut self) {
        let mut i = 0usize;
        while i < MAX_AP_LEN {
            self.buffer[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
    }
}

struct PreDelayBuffer {
    left: [f32; MAX_PRE_DELAY_LEN],
    right: [f32; MAX_PRE_DELAY_LEN],
    write_pos: usize,
    delay_samples: usize,
}

impl PreDelayBuffer {
    fn new() -> Self {
        Self {
            left: [0.0; MAX_PRE_DELAY_LEN],
            right: [0.0; MAX_PRE_DELAY_LEN],
            write_pos: 0,
            delay_samples: 0,
        }
    }

    fn set_delay(&mut self, delay_samples: usize) {
        self.delay_samples = delay_samples.min(MAX_PRE_DELAY_LEN - 1);
    }

    fn process(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        self.left[self.write_pos] = in_l as f32;
        self.right[self.write_pos] = in_r as f32;
        let read_pos =
            (self.write_pos + MAX_PRE_DELAY_LEN - self.delay_samples) % MAX_PRE_DELAY_LEN;
        let out_l = self.left[read_pos] as f64;
        let out_r = self.right[read_pos] as f64;
        self.write_pos = (self.write_pos + 1) % MAX_PRE_DELAY_LEN;
        (out_l, out_r)
    }

    fn reset(&mut self) {
        let mut i = 0usize;
        while i < MAX_PRE_DELAY_LEN {
            self.left[i] = 0.0;
            self.right[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
    }
}

struct EarlyReflectionsBank {
    buffer: [f32; MAX_EARLY_LEN],
    write_pos: usize,
    tap_offsets: [usize; EARLY_TAP_COUNT],
    tap_left_gains: [f64; EARLY_TAP_COUNT],
    tap_right_gains: [f64; EARLY_TAP_COUNT],
}

impl EarlyReflectionsBank {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_EARLY_LEN],
            write_pos: 0,
            tap_offsets: [1; EARLY_TAP_COUNT],
            tap_left_gains: [0.0; EARLY_TAP_COUNT],
            tap_right_gains: [0.0; EARLY_TAP_COUNT],
        }
    }

    fn configure(&mut self, sample_rate_hz: f64, room_size: f64) {
        let mut i = 0usize;
        while i < EARLY_TAP_COUNT {
            let ms = EARLY_TAP_MS[i] * room_size;
            let raw_samples = (ms * sample_rate_hz * 0.001) as usize;
            self.tap_offsets[i] = raw_samples.clamp(1, MAX_EARLY_LEN - 1);
            let pan = EARLY_TAP_PAN[i];
            let theta = (pan + 1.0) * 0.25 * PI_F64;
            let sign = if i % 2 == 0 { 1.0 } else { -1.0 };
            let gain = EARLY_TAP_GAINS[i] * 0.28 * sign;
            self.tap_left_gains[i] = gain * sin_f64(PI_F64 * 0.5 - theta);
            self.tap_right_gains[i] = gain * sin_f64(theta);
            i += 1;
        }
    }

    fn process(&mut self, mono_in: f64) -> (f64, f64) {
        self.buffer[self.write_pos] = mono_in as f32;
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        let mut i = 0usize;
        while i < EARLY_TAP_COUNT {
            let read_pos = (self.write_pos + MAX_EARLY_LEN - self.tap_offsets[i]) % MAX_EARLY_LEN;
            let tap = self.buffer[read_pos] as f64;
            sum_l += tap * self.tap_left_gains[i];
            sum_r += tap * self.tap_right_gains[i];
            i += 1;
        }
        self.write_pos = (self.write_pos + 1) % MAX_EARLY_LEN;
        (sum_l, sum_r)
    }

    fn reset(&mut self) {
        let mut i = 0usize;
        while i < MAX_EARLY_LEN {
            self.buffer[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
    }
}

struct FdnDelayLine {
    buffer: [f32; MAX_FDN_LEN],
    write_pos: usize,
    base_delay: f64,
    feedback_gain: f64,
    damping_state: f64,
}

impl FdnDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_FDN_LEN],
            write_pos: 0,
            base_delay: 1024.0,
            feedback_gain: 0.5,
            damping_state: 0.0,
        }
    }

    fn read_fractional(&self, delay_samples: f64) -> f64 {
        let max_delay = (MAX_FDN_LEN - 4) as f64;
        let clamped = clamp_f64(delay_samples, 1.0, max_delay);
        let int_delay = clamped as usize;
        let frac = clamped - (int_delay as f64);
        let idx0 = (self.write_pos + MAX_FDN_LEN - int_delay) % MAX_FDN_LEN;
        let idx1 = (idx0 + MAX_FDN_LEN - 1) % MAX_FDN_LEN;
        let s0 = self.buffer[idx0] as f64;
        let s1 = self.buffer[idx1] as f64;
        s0 + (s1 - s0) * frac
    }

    fn write(&mut self, value: f64) {
        let (clean, _) = sanitize_f64(value);
        self.buffer[self.write_pos] = clean as f32;
        self.write_pos = (self.write_pos + 1) % MAX_FDN_LEN;
    }

    fn reset(&mut self) {
        let mut i = 0usize;
        while i < MAX_FDN_LEN {
            self.buffer[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
        self.damping_state = 0.0;
    }
}

pub struct SchroederFdnDiffusionTank {
    config: DiffusionTankConfig,
    pre_delay: PreDelayBuffer,
    early_bank: EarlyReflectionsBank,
    diffusers_left: [AllpassStage; AP_STAGES_PER_SIDE],
    diffusers_right: [AllpassStage; AP_STAGES_PER_SIDE],
    fdn_lines: [FdnDelayLine; FDN_ORDER],
    input_low_cut_l: OnePoleHighpass,
    input_low_cut_r: OnePoleHighpass,
    wet_high_cut_l: OnePoleLowpass,
    wet_high_cut_r: OnePoleLowpass,
    lfo_phase: f64,
    lfo_inc: f64,
    mod_depth_samples: f64,
    output_gain_linear: f64,
    peak_input_lin: f64,
    peak_output_lin: f64,
    tank_energy: f64,
    processed_frames: u64,
    clipped_samples: u64,
    non_finite_resets: u64,
}

impl SchroederFdnDiffusionTank {
    pub fn new(config: DiffusionTankConfig) -> Result<Self, ReverbError> {
        config.validate()?;
        let mut instance = Self {
            config,
            pre_delay: PreDelayBuffer::new(),
            early_bank: EarlyReflectionsBank::new(),
            diffusers_left: [
                AllpassStage::new(BASE_AP_DELAYS_LEFT_48K[0]),
                AllpassStage::new(BASE_AP_DELAYS_LEFT_48K[1]),
                AllpassStage::new(BASE_AP_DELAYS_LEFT_48K[2]),
                AllpassStage::new(BASE_AP_DELAYS_LEFT_48K[3]),
            ],
            diffusers_right: [
                AllpassStage::new(BASE_AP_DELAYS_RIGHT_48K[0]),
                AllpassStage::new(BASE_AP_DELAYS_RIGHT_48K[1]),
                AllpassStage::new(BASE_AP_DELAYS_RIGHT_48K[2]),
                AllpassStage::new(BASE_AP_DELAYS_RIGHT_48K[3]),
            ],
            fdn_lines: [
                FdnDelayLine::new(),
                FdnDelayLine::new(),
                FdnDelayLine::new(),
                FdnDelayLine::new(),
                FdnDelayLine::new(),
                FdnDelayLine::new(),
                FdnDelayLine::new(),
                FdnDelayLine::new(),
            ],
            input_low_cut_l: OnePoleHighpass::new(),
            input_low_cut_r: OnePoleHighpass::new(),
            wet_high_cut_l: OnePoleLowpass::new(),
            wet_high_cut_r: OnePoleLowpass::new(),
            lfo_phase: 0.0,
            lfo_inc: 0.0,
            mod_depth_samples: 0.0,
            output_gain_linear: 1.0,
            peak_input_lin: 0.0,
            peak_output_lin: 0.0,
            tank_energy: 0.0,
            processed_frames: 0,
            clipped_samples: 0,
            non_finite_resets: 0,
        };
        instance.recompute_coefficients();
        Ok(instance)
    }

    pub fn config(&self) -> &DiffusionTankConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: DiffusionTankConfig) -> Result<(), ReverbError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_freeze(&mut self, freeze: bool) {
        self.config.freeze = freeze;
        self.recompute_coefficients();
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn reset(&mut self) {
        self.pre_delay.reset();
        self.early_bank.reset();
        let mut i = 0usize;
        while i < AP_STAGES_PER_SIDE {
            self.diffusers_left[i].reset();
            self.diffusers_right[i].reset();
            i += 1;
        }
        let mut j = 0usize;
        while j < FDN_ORDER {
            self.fdn_lines[j].reset();
            j += 1;
        }
        self.input_low_cut_l.reset();
        self.input_low_cut_r.reset();
        self.wet_high_cut_l.reset();
        self.wet_high_cut_r.reset();
        self.lfo_phase = 0.0;
        self.peak_input_lin = 0.0;
        self.peak_output_lin = 0.0;
        self.tank_energy = 0.0;
        self.processed_frames = 0;
        self.clipped_samples = 0;
        self.non_finite_resets = 0;
    }

    pub fn telemetry(&self) -> DiffusionTankTelemetry {
        DiffusionTankTelemetry {
            peak_input_db: linear_to_db(self.peak_input_lin),
            peak_output_db: linear_to_db(self.peak_output_lin),
            tank_energy: self.tank_energy,
            effective_rt60_s: if self.config.freeze {
                f64::INFINITY
            } else {
                self.config.decay_rt60_s
            },
            processed_frames: self.processed_frames,
            freeze_active: self.config.freeze,
            clipped_samples: self.clipped_samples,
            non_finite_resets: self.non_finite_resets,
        }
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz;
        let sr_scale = sr / REF_SAMPLE_RATE_HZ;
        let room = self.config.room_size;
        let pre_samples = (self.config.pre_delay_ms * sr * 0.001) as usize;
        self.pre_delay.set_delay(pre_samples);
        self.early_bank.configure(sr, room);
        let mut i = 0usize;
        while i < AP_STAGES_PER_SIDE {
            let d_l = ((BASE_AP_DELAYS_LEFT_48K[i] as f64) * sr_scale * room) as usize;
            let d_r = ((BASE_AP_DELAYS_RIGHT_48K[i] as f64) * sr_scale * room) as usize;
            self.diffusers_left[i].set_delay(d_l);
            self.diffusers_right[i].set_delay(d_r);
            i += 1;
        }
        let max_safe_delay = (MAX_FDN_LEN - 32) as f64;
        let mut j = 0usize;
        while j < FDN_ORDER {
            let raw = (BASE_FDN_DELAYS_48K[j] as f64) * sr_scale * room;
            let clamped = clamp_f64(raw, 64.0, max_safe_delay);
            self.fdn_lines[j].base_delay = clamped;
            self.fdn_lines[j].feedback_gain = if self.config.freeze {
                1.0
            } else {
                compute_rt60_feedback_gain(clamped, sr, self.config.decay_rt60_s)
            };
            j += 1;
        }
        self.input_low_cut_l.set_cutoff(self.config.low_cut_hz, sr);
        self.input_low_cut_r.set_cutoff(self.config.low_cut_hz, sr);
        self.wet_high_cut_l.set_cutoff(self.config.high_cut_hz, sr);
        self.wet_high_cut_r.set_cutoff(self.config.high_cut_hz, sr);
        self.lfo_inc = TWO_PI_F64 * self.config.mod_rate_hz / sr;
        self.mod_depth_samples = self.config.mod_depth_ms * sr * 0.001;
        self.output_gain_linear = db_to_linear(self.config.output_gain_db);
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (clean_in_l, bad_l) = sanitize_f64(left);
        let (clean_in_r, bad_r) = sanitize_f64(right);
        if bad_l || bad_r {
            self.non_finite_resets += 1;
        }
        let in_peak = max_f64(abs_f64(clean_in_l), abs_f64(clean_in_r));
        if in_peak > self.peak_input_lin {
            self.peak_input_lin = in_peak;
        }
        self.processed_frames += 1;

        if self.config.bypass {
            if in_peak > self.peak_output_lin {
                self.peak_output_lin = in_peak;
            }
            return (clean_in_l, clean_in_r);
        }

        let (pre_l, pre_r) = self.pre_delay.process(clean_in_l, clean_in_r);
        let hp_l = self.input_low_cut_l.process(pre_l);
        let hp_r = self.input_low_cut_r.process(pre_r);
        let mono_pre = 0.5 * (hp_l + hp_r);
        let (early_l, early_r) = if self.config.freeze {
            (0.0, 0.0)
        } else {
            self.early_bank.process(mono_pre)
        };

        let mut diff_l = if self.config.freeze { 0.0 } else { hp_l };
        let mut diff_r = if self.config.freeze { 0.0 } else { hp_r };
        let ap_gain = self.config.diffusion;
        let mut s = 0usize;
        while s < AP_STAGES_PER_SIDE {
            diff_l = self.diffusers_left[s].process(diff_l, ap_gain);
            diff_r = self.diffusers_right[s].process(diff_r, ap_gain);
            s += 1;
        }

        let mut taps = [0.0; FDN_ORDER];
        let damp = if self.config.freeze {
            0.0
        } else {
            self.config.damping
        };
        let one_minus_damp = 1.0 - damp;
        let mut energy_sum = 0.0;
        let mut i = 0usize;
        while i < FDN_ORDER {
            let phase_offset = (i as f64) * TWO_PI_F64 / (FDN_ORDER as f64);
            let mod_offset = if self.mod_depth_samples > 0.0 {
                sin_f64(self.lfo_phase + phase_offset) * self.mod_depth_samples
            } else {
                0.0
            };
            let delay_len = max_f64(4.0, self.fdn_lines[i].base_delay + mod_offset);
            let raw_tap = self.fdn_lines[i].read_fractional(delay_len);
            let damped = raw_tap * one_minus_damp + self.fdn_lines[i].damping_state * damp;
            let (clean_damped, _) = sanitize_f64(damped);
            self.fdn_lines[i].damping_state = clean_damped;
            taps[i] = clean_damped;
            energy_sum += clean_damped * clean_damped;
            i += 1;
        }

        self.lfo_phase += self.lfo_inc;
        if self.lfo_phase >= TWO_PI_F64 {
            self.lfo_phase -= TWO_PI_F64;
        }

        let mixed = apply_hadamard_8x8(taps);
        let input_scale = if self.config.freeze {
            0.0
        } else {
            0.3535533905932738
        };
        let mut k = 0usize;
        while k < FDN_ORDER {
            let injected = match k {
                0 => diff_l,
                1 => diff_r,
                2 => -diff_l,
                3 => -diff_r,
                4 => 0.7071067811865476 * (diff_l + diff_r),
                5 => 0.7071067811865476 * (diff_l - diff_r),
                6 => 0.7071067811865476 * (-diff_l + diff_r),
                _ => 0.7071067811865476 * (-diff_l - diff_r),
            };
            let next_val = mixed[k] * self.fdn_lines[k].feedback_gain + injected * input_scale;
            let bounded = if abs_f64(next_val) > 4.0 {
                tanh_soft_limit(next_val * 0.25) * 4.0
            } else {
                next_val
            };
            self.fdn_lines[k].write(bounded);
            k += 1;
        }

        self.tank_energy = sqrt_f64(energy_sum / (FDN_ORDER as f64));

        let late_l = 0.5 * (taps[0] - taps[2] + taps[4] - taps[6]);
        let late_r = 0.5 * (taps[1] - taps[3] + taps[5] - taps[7]);
        let raw_wet_l = early_l * self.config.early_level + late_l * self.config.late_level;
        let raw_wet_r = early_r * self.config.early_level + late_r * self.config.late_level;

        let filt_l = self.wet_high_cut_l.process(raw_wet_l);
        let filt_r = self.wet_high_cut_r.process(raw_wet_r);

        let mid = 0.5 * (filt_l + filt_r);
        let side = 0.5 * (filt_l - filt_r) * self.config.stereo_width;
        let wet_l = mid + side;
        let wet_r = mid - side;

        let wet = self.config.wet_mix;
        let dry = 1.0 - wet;
        let mut out_l = (clean_in_l * dry + wet_l * wet) * self.output_gain_linear;
        let mut out_r = (clean_in_r * dry + wet_r * wet) * self.output_gain_linear;

        if abs_f64(out_l) > 1.0 || abs_f64(out_r) > 1.0 {
            self.clipped_samples += 1;
            out_l = tanh_soft_limit(out_l);
            out_r = tanh_soft_limit(out_r);
        }

        let (final_l, reset_l) = sanitize_f64(out_l);
        let (final_r, reset_r) = sanitize_f64(out_r);
        if reset_l || reset_r {
            self.non_finite_resets += 1;
        }
        let out_peak = max_f64(abs_f64(final_l), abs_f64(final_r));
        if out_peak > self.peak_output_lin {
            self.peak_output_lin = out_peak;
        }
        (final_l, final_r)
    }

    pub fn process_block_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), ReverbError> {
        if left.len() != right.len() {
            return Err(ReverbError::InvalidBufferLength);
        }
        let mut i = 0usize;
        while i < left.len() {
            if !left[i].is_finite() || !right[i].is_finite() {
                return Err(ReverbError::NonFiniteInput);
            }
            let (out_l, out_r) = self.process_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ReverbError> {
        if left.len() != right.len() {
            return Err(ReverbError::InvalidBufferLength);
        }
        let mut i = 0usize;
        while i < left.len() {
            if !left[i].is_finite() || !right[i].is_finite() {
                return Err(ReverbError::NonFiniteInput);
            }
            let (out_l, out_r) = self.process_sample(left[i] as f64, right[i] as f64);
            left[i] = out_l as f32;
            right[i] = out_r as f32;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
