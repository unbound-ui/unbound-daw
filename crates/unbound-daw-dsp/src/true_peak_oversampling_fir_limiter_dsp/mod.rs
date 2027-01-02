#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const OVERSAMPLE_FACTOR: usize = 4;
const FIR_TAPS_PER_PHASE: usize = 12;
const FIR_TOTAL_TAPS: usize = OVERSAMPLE_FACTOR * FIR_TAPS_PER_PHASE;
const FIR_GROUP_DELAY_SAMPLES: f64 = 5.875;
const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const PEAK_DEQUE_CAPACITY: usize = MAX_LOOKAHEAD_SAMPLES + 1;
const MAX_CHANNELS: usize = 2;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CEILING_DBTP: f64 = -24.0;
const MAX_CEILING_DBTP: f64 = 0.0;
const MIN_INPUT_GAIN_DB: f64 = -24.0;
const MAX_INPUT_GAIN_DB: f64 = 24.0;
const MIN_RELEASE_MS: f64 = 0.5;
const MAX_RELEASE_MS: f64 = 5_000.0;
const SUSTAINED_TRACKER_MS: f64 = 120.0;
const METER_FLOOR_DB: f64 = -144.0;
const METER_FLOOR_LINEAR: f64 = 1.0e-7;

const LN_2: f64 = 0.693_147_180_559_945_3;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const LN_10: f64 = 2.302_585_092_994_046;
const INV_LN_10: f64 = 0.434_294_481_903_251_8;
const SQRT_2: f64 = 1.414_213_562_373_095_1;
const SQRT_HALF: f64 = 0.707_106_781_186_547_6;

const POLYPHASE_FIR_COEFFS: [[f64; FIR_TAPS_PER_PHASE]; OVERSAMPLE_FACTOR] = [
    [
        -0.000_485_752_353,
        0.003_023_022_923,
        -0.009_347_782_228,
        0.022_554_209_710,
        -0.050_147_178_210,
        0.131_742_306_442,
        0.973_637_910_406,
        -0.098_795_196_500,
        0.041_007_479_990,
        -0.018_343_000_644,
        0.007_274_682_365,
        -0.002_120_701_902,
    ],
    [
        -0.002_126_955_297,
        0.010_037_421_068,
        -0.028_577_207_868,
        0.066_602_810_805,
        -0.149_187_367_841,
        0.457_604_755_778,
        0.776_577_045_357,
        -0.186_402_734_500,
        0.081_216_652_921,
        -0.035_749_244_169,
        0.013_425_547_344,
        -0.003_420_723_598,
    ],
    [
        -0.003_420_723_598,
        0.013_425_547_344,
        -0.035_749_244_169,
        0.081_216_652_921,
        -0.186_402_734_500,
        0.776_577_045_357,
        0.457_604_755_778,
        -0.149_187_367_841,
        0.066_602_810_805,
        -0.028_577_207_868,
        0.010_037_421_068,
        -0.002_126_955_297,
    ],
    [
        -0.002_120_701_902,
        0.007_274_682_365,
        -0.018_343_000_644,
        0.041_007_479_990,
        -0.098_795_196_500,
        0.973_637_910_406,
        0.131_742_306_442,
        -0.050_147_178_210,
        0.022_554_209_710,
        -0.009_347_782_228,
        0.003_023_022_923,
        -0.000_485_752_353,
    ],
];

fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn ldexp_pow2_f64(exp_i32: i32) -> f64 {
    let clamped = exp_i32.clamp(-1022, 1023);
    let biased = (clamped + 1023) as u64;
    f64::from_bits(biased << 52)
}

pub(crate) fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_nan() {
            f64::NAN
        } else if x.is_sign_positive() {
            f64::INFINITY
        } else {
            0.0
        };
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -708.0 {
        return 0.0;
    }
    let k_i64 = round_to_i64(x * INV_LN_2);
    let k = k_i64 as i32;
    let r = x - (k as f64) * LN_2;
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut idx = 1;
    while idx <= 14 {
        term *= r / (idx as f64);
        sum += term;
        idx += 1;
    }
    sum * ldexp_pow2_f64(k)
}

pub(crate) fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return if x == 0.0 {
            f64::NEG_INFINITY
        } else {
            f64::NAN
        };
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let mut exp = raw_exp - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52));
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    } else if m < SQRT_HALF {
        m *= 2.0;
        exp -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = 0.0;
    let mut denom = 1.0;
    let mut step = 0;
    while step < 12 {
        sum += term / denom;
        term *= y2;
        denom += 2.0;
        step += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

pub(crate) fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * 0.05 * LN_10)
}

pub(crate) fn linear_to_db_f64(linear: f64) -> f64 {
    let abs_val = linear.abs();
    if abs_val <= METER_FLOOR_LINEAR {
        return METER_FLOOR_DB;
    }
    20.0 * ln_f64(abs_val) * INV_LN_10
}

fn time_constant_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    exp_f64(-1_000.0 / (time_ms * sample_rate_hz))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterError {
    InvalidSampleRate,
    InvalidCeilingDb,
    InvalidInputGainDb,
    InvalidLookaheadMs,
    InvalidReleaseMs,
    InvalidAdaptiveBlend,
    InvalidBlockLength,
    NonFiniteSample,
}

impl LimiterError {
    pub const fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => {
                "采样率无效：必须为有限正数且处于 8000 Hz 至 384000 Hz 范围内"
            }
            Self::InvalidCeilingDb => {
                "天花板电平无效：必须为有限值且处于 -24.0 dBTP 至 0.0 dBTP 范围内"
            }
            Self::InvalidInputGainDb => {
                "输入增益无效：必须为有限值且处于 -24.0 dB 至 24.0 dB 范围内"
            }
            Self::InvalidLookaheadMs => {
                "前瞻时间无效：必须为有限非负数且对应延迟不超过 512 采样上限"
            }
            Self::InvalidReleaseMs => {
                "释放时间常数无效：快慢释放均须处于 0.5 ms 至 5000.0 ms 且慢速不小于快速"
            }
            Self::InvalidAdaptiveBlend => {
                "自适应释放混合系数无效：必须为有限值且处于 0.0 至 1.0 范围内"
            }
            Self::InvalidBlockLength => "立体声缓冲长度不一致：左右声道切片长度必须相等",
            Self::NonFiniteSample => "检测到非有限音频样本：输入包含 NaN 或无穷大数值",
        }
    }
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelMode {
    Mono,
    Stereo,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterConfig {
    pub sample_rate_hz: f64,
    pub ceiling_dbtp: f64,
    pub input_gain_db: f64,
    pub lookahead_ms: f64,
    pub fast_release_ms: f64,
    pub slow_release_ms: f64,
    pub adaptive_release_blend: f64,
    pub channel_mode: ChannelMode,
    pub strict_output_true_peak_clamp: bool,
}

impl Default for LimiterConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            ceiling_dbtp: -1.0,
            input_gain_db: 0.0,
            lookahead_ms: 5.0,
            fast_release_ms: 25.0,
            slow_release_ms: 250.0,
            adaptive_release_blend: 0.65,
            channel_mode: ChannelMode::Stereo,
            strict_output_true_peak_clamp: true,
        }
    }
}

impl LimiterConfig {
    pub fn validate(&self) -> Result<(), LimiterError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(LimiterError::InvalidSampleRate);
        }
        if !self.ceiling_dbtp.is_finite()
            || self.ceiling_dbtp < MIN_CEILING_DBTP
            || self.ceiling_dbtp > MAX_CEILING_DBTP
        {
            return Err(LimiterError::InvalidCeilingDb);
        }
        if !self.input_gain_db.is_finite()
            || self.input_gain_db < MIN_INPUT_GAIN_DB
            || self.input_gain_db > MAX_INPUT_GAIN_DB
        {
            return Err(LimiterError::InvalidInputGainDb);
        }
        if !self.lookahead_ms.is_finite() || self.lookahead_ms < 0.0 {
            return Err(LimiterError::InvalidLookaheadMs);
        }
        let lookahead_samples_f64 = self.lookahead_ms * self.sample_rate_hz * 0.001;
        if !lookahead_samples_f64.is_finite()
            || round_to_i64(lookahead_samples_f64) > (MAX_LOOKAHEAD_SAMPLES as i64)
        {
            return Err(LimiterError::InvalidLookaheadMs);
        }
        if !self.fast_release_ms.is_finite()
            || !self.slow_release_ms.is_finite()
            || self.fast_release_ms < MIN_RELEASE_MS
            || self.fast_release_ms > MAX_RELEASE_MS
            || self.slow_release_ms < MIN_RELEASE_MS
            || self.slow_release_ms > MAX_RELEASE_MS
            || self.slow_release_ms < self.fast_release_ms
        {
            return Err(LimiterError::InvalidReleaseMs);
        }
        if !self.adaptive_release_blend.is_finite()
            || self.adaptive_release_blend < 0.0
            || self.adaptive_release_blend > 1.0
        {
            return Err(LimiterError::InvalidAdaptiveBlend);
        }
        Ok(())
    }

    fn resolved_lookahead_samples(&self) -> usize {
        let raw = round_to_i64(self.lookahead_ms * self.sample_rate_hz * 0.001);
        if raw <= 0 {
            0
        } else {
            (raw as usize).min(MAX_LOOKAHEAD_SAMPLES)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GroupDelayReport {
    pub audio_path_lookahead_samples: usize,
    pub fir_oversampling_group_delay_samples: f64,
    pub total_compensated_delay_samples: f64,
    pub audio_path_latency_ms: f64,
    pub total_compensated_latency_ms: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterTelemetry {
    pub input_true_peak_dbtp: f64,
    pub output_true_peak_dbtp: f64,
    pub current_gain_reduction_db: f64,
    pub max_gain_reduction_db: f64,
    pub fast_envelope_gain: f64,
    pub slow_envelope_gain: f64,
    pub effective_release_blend: f64,
    pub ceiling_clamp_events: u64,
    pub processed_frames: u64,
}

impl Default for LimiterTelemetry {
    fn default() -> Self {
        Self {
            input_true_peak_dbtp: METER_FLOOR_DB,
            output_true_peak_dbtp: METER_FLOOR_DB,
            current_gain_reduction_db: 0.0,
            max_gain_reduction_db: 0.0,
            fast_envelope_gain: 1.0,
            slow_envelope_gain: 1.0,
            effective_release_blend: 0.0,
            ceiling_clamp_events: 0,
            processed_frames: 0,
        }
    }
}

impl LimiterTelemetry {
    pub const fn status_label_zh(&self) -> &'static str {
        if self.current_gain_reduction_db >= -0.05 {
            "空闲无衰减"
        } else if self.current_gain_reduction_db >= -2.0 {
            "轻度真峰值限幅中"
        } else if self.current_gain_reduction_db >= -6.0 {
            "中度母带动态限幅中"
        } else {
            "深度砖墙限幅保护中"
        }
    }
}

#[derive(Debug, Clone)]
pub struct PolyphaseFirTruePeakEstimator {
    history: [f64; FIR_TAPS_PER_PHASE],
    write_pos: usize,
}

impl Default for PolyphaseFirTruePeakEstimator {
    fn default() -> Self {
        Self::new()
    }
}

impl PolyphaseFirTruePeakEstimator {
    pub const fn new() -> Self {
        Self {
            history: [0.0; FIR_TAPS_PER_PHASE],
            write_pos: 0,
        }
    }

    pub fn reset(&mut self) {
        self.history = [0.0; FIR_TAPS_PER_PHASE];
        self.write_pos = 0;
    }

    pub const fn group_delay_samples() -> f64 {
        FIR_GROUP_DELAY_SAMPLES
    }

    pub const fn oversampling_factor() -> usize {
        OVERSAMPLE_FACTOR
    }

    pub const fn taps_per_phase() -> usize {
        FIR_TAPS_PER_PHASE
    }

    pub const fn total_taps() -> usize {
        FIR_TOTAL_TAPS
    }

    pub fn process_sample(&mut self, sample: f64) -> [f64; OVERSAMPLE_FACTOR] {
        self.history[self.write_pos] = sample;
        let mut out = [0.0; OVERSAMPLE_FACTOR];
        let mut phase = 0;
        while phase < OVERSAMPLE_FACTOR {
            let mut acc = 0.0;
            let mut tap = 0;
            while tap < FIR_TAPS_PER_PHASE {
                let idx = (self.write_pos + FIR_TAPS_PER_PHASE - tap) % FIR_TAPS_PER_PHASE;
                acc += POLYPHASE_FIR_COEFFS[phase][tap] * self.history[idx];
                tap += 1;
            }
            out[phase] = acc;
            phase += 1;
        }
        self.write_pos = (self.write_pos + 1) % FIR_TAPS_PER_PHASE;
        out
    }

    pub fn estimate_true_peak(&mut self, sample: f64) -> f64 {
        let oversampled = self.process_sample(sample);
        let mut peak = sample.abs();
        let mut phase = 0;
        while phase < OVERSAMPLE_FACTOR {
            let mag = oversampled[phase].abs();
            if mag > peak {
                peak = mag;
            }
            phase += 1;
        }
        peak
    }

    pub fn peek_true_peak(&self, sample: f64) -> f64 {
        let mut peak = sample.abs();
        let mut phase = 0;
        while phase < OVERSAMPLE_FACTOR {
            let mut acc = POLYPHASE_FIR_COEFFS[phase][0] * sample;
            let mut tap = 1;
            while tap < FIR_TAPS_PER_PHASE {
                let idx = (self.write_pos + FIR_TAPS_PER_PHASE - tap) % FIR_TAPS_PER_PHASE;
                acc += POLYPHASE_FIR_COEFFS[phase][tap] * self.history[idx];
                tap += 1;
            }
            let mag = acc.abs();
            if mag > peak {
                peak = mag;
            }
            phase += 1;
        }
        peak
    }
}

#[derive(Debug, Clone)]
struct SlidingMaxPeakWindow {
    values: [f64; PEAK_DEQUE_CAPACITY],
    indices: [u64; PEAK_DEQUE_CAPACITY],
    head: usize,
    tail: usize,
    len: usize,
    step: u64,
}

impl SlidingMaxPeakWindow {
    const fn new() -> Self {
        Self {
            values: [0.0; PEAK_DEQUE_CAPACITY],
            indices: [0; PEAK_DEQUE_CAPACITY],
            head: 0,
            tail: 0,
            len: 0,
            step: 0,
        }
    }

    fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
        self.step = 0;
    }

    fn push_and_max(&mut self, value: f64, window_len: usize) -> f64 {
        let effective_window = window_len.clamp(1, MAX_LOOKAHEAD_SAMPLES) as u64;
        let current_idx = self.step;
        self.step = self.step.wrapping_add(1);

        while self.len > 0 {
            let back = (self.tail + PEAK_DEQUE_CAPACITY - 1) % PEAK_DEQUE_CAPACITY;
            if self.values[back] <= value {
                self.tail = back;
                self.len -= 1;
            } else {
                break;
            }
        }

        if self.len < PEAK_DEQUE_CAPACITY {
            self.values[self.tail] = value;
            self.indices[self.tail] = current_idx;
            self.tail = (self.tail + 1) % PEAK_DEQUE_CAPACITY;
            self.len += 1;
        }

        while self.len > 0 {
            let front_idx = self.indices[self.head];
            if current_idx.saturating_sub(front_idx) >= effective_window {
                self.head = (self.head + 1) % PEAK_DEQUE_CAPACITY;
                self.len -= 1;
            } else {
                break;
            }
        }

        if self.len > 0 {
            self.values[self.head]
        } else {
            value
        }
    }
}

#[derive(Debug, Clone)]
pub struct TruePeakOversamplingFirLimiter {
    config: LimiterConfig,
    ceiling_linear: f64,
    input_gain_linear: f64,
    lookahead_samples: usize,
    attack_coeff: f64,
    fast_release_coeff: f64,
    slow_release_coeff: f64,
    sustained_tracker_coeff: f64,
    input_detectors: [PolyphaseFirTruePeakEstimator; MAX_CHANNELS],
    output_detectors: [PolyphaseFirTruePeakEstimator; MAX_CHANNELS],
    delay_lines: [[f64; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS],
    delay_write_pos: usize,
    peak_window: SlidingMaxPeakWindow,
    fast_gain: f64,
    slow_gain: f64,
    sustained_gr_tracker: f64,
    telemetry: LimiterTelemetry,
}

impl TruePeakOversamplingFirLimiter {
    pub const fn oversampling_factor() -> usize {
        OVERSAMPLE_FACTOR
    }

    pub const fn fir_taps_per_phase() -> usize {
        FIR_TAPS_PER_PHASE
    }

    pub const fn fir_total_taps() -> usize {
        FIR_TOTAL_TAPS
    }

    pub const fn fir_group_delay_samples() -> f64 {
        FIR_GROUP_DELAY_SAMPLES
    }

    pub const fn max_lookahead_samples() -> usize {
        MAX_LOOKAHEAD_SAMPLES
    }

    pub fn new(config: LimiterConfig) -> Result<Self, LimiterError> {
        config.validate()?;
        let lookahead_samples = config.resolved_lookahead_samples();
        let attack_ms = if lookahead_samples > 0 {
            (config.lookahead_ms * 0.35).max(0.1)
        } else {
            0.0
        };
        Ok(Self {
            config,
            ceiling_linear: db_to_linear_f64(config.ceiling_dbtp),
            input_gain_linear: db_to_linear_f64(config.input_gain_db),
            lookahead_samples,
            attack_coeff: time_constant_coeff(attack_ms, config.sample_rate_hz),
            fast_release_coeff: time_constant_coeff(config.fast_release_ms, config.sample_rate_hz),
            slow_release_coeff: time_constant_coeff(config.slow_release_ms, config.sample_rate_hz),
            sustained_tracker_coeff: time_constant_coeff(
                SUSTAINED_TRACKER_MS,
                config.sample_rate_hz,
            ),
            input_detectors: [
                PolyphaseFirTruePeakEstimator::new(),
                PolyphaseFirTruePeakEstimator::new(),
            ],
            output_detectors: [
                PolyphaseFirTruePeakEstimator::new(),
                PolyphaseFirTruePeakEstimator::new(),
            ],
            delay_lines: [[0.0; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS],
            delay_write_pos: 0,
            peak_window: SlidingMaxPeakWindow::new(),
            fast_gain: 1.0,
            slow_gain: 1.0,
            sustained_gr_tracker: 0.0,
            telemetry: LimiterTelemetry::default(),
        })
    }

    pub fn update_config(&mut self, config: LimiterConfig) -> Result<(), LimiterError> {
        config.validate()?;
        let new_lookahead = config.resolved_lookahead_samples();
        let lookahead_changed = new_lookahead != self.lookahead_samples;
        self.config = config;
        self.ceiling_linear = db_to_linear_f64(config.ceiling_dbtp);
        self.input_gain_linear = db_to_linear_f64(config.input_gain_db);
        self.lookahead_samples = new_lookahead;
        let attack_ms = if new_lookahead > 0 {
            (config.lookahead_ms * 0.35).max(0.1)
        } else {
            0.0
        };
        self.attack_coeff = time_constant_coeff(attack_ms, config.sample_rate_hz);
        self.fast_release_coeff =
            time_constant_coeff(config.fast_release_ms, config.sample_rate_hz);
        self.slow_release_coeff =
            time_constant_coeff(config.slow_release_ms, config.sample_rate_hz);
        self.sustained_tracker_coeff =
            time_constant_coeff(SUSTAINED_TRACKER_MS, config.sample_rate_hz);
        if lookahead_changed {
            self.delay_lines = [[0.0; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS];
            self.delay_write_pos = 0;
            self.peak_window.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.input_detectors[0].reset();
        self.input_detectors[1].reset();
        self.output_detectors[0].reset();
        self.output_detectors[1].reset();
        self.delay_lines = [[0.0; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS];
        self.delay_write_pos = 0;
        self.peak_window.reset();
        self.fast_gain = 1.0;
        self.slow_gain = 1.0;
        self.sustained_gr_tracker = 0.0;
        self.telemetry = LimiterTelemetry::default();
    }

    pub fn reset_peak_meters(&mut self) {
        self.telemetry.input_true_peak_dbtp = METER_FLOOR_DB;
        self.telemetry.output_true_peak_dbtp = METER_FLOOR_DB;
        self.telemetry.max_gain_reduction_db = 0.0;
        self.telemetry.ceiling_clamp_events = 0;
    }

    pub const fn config(&self) -> LimiterConfig {
        self.config
    }

    pub const fn telemetry(&self) -> LimiterTelemetry {
        self.telemetry
    }

    pub fn group_delay_report(&self) -> GroupDelayReport {
        let total_samples = (self.lookahead_samples as f64) + FIR_GROUP_DELAY_SAMPLES;
        let inv_sr_ms = 1_000.0 / self.config.sample_rate_hz;
        GroupDelayReport {
            audio_path_lookahead_samples: self.lookahead_samples,
            fir_oversampling_group_delay_samples: FIR_GROUP_DELAY_SAMPLES,
            total_compensated_delay_samples: total_samples,
            audio_path_latency_ms: (self.lookahead_samples as f64) * inv_sr_ms,
            total_compensated_latency_ms: total_samples * inv_sr_ms,
        }
    }

    pub fn process_mono_sample(&mut self, sample: f64) -> Result<f64, LimiterError> {
        let [out_l, _] = self.process_internal(sample, 0.0, false)?;
        Ok(out_l)
    }

    pub fn process_stereo_frame(
        &mut self,
        left: f64,
        right: f64,
    ) -> Result<[f64; 2], LimiterError> {
        self.process_internal(left, right, true)
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f64]) -> Result<(), LimiterError> {
        let mut idx = 0;
        while idx < buffer.len() {
            buffer[idx] = self.process_mono_sample(buffer[idx])?;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), LimiterError> {
        if left.len() != right.len() {
            return Err(LimiterError::InvalidBlockLength);
        }
        let mut idx = 0;
        while idx < left.len() {
            let [out_l, out_r] = self.process_stereo_frame(left[idx], right[idx])?;
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    fn process_internal(
        &mut self,
        left: f64,
        right: f64,
        stereo: bool,
    ) -> Result<[f64; 2], LimiterError> {
        if !left.is_finite() || (stereo && !right.is_finite()) {
            return Err(LimiterError::NonFiniteSample);
        }

        let in_l = left * self.input_gain_linear;
        let in_r = if stereo {
            right * self.input_gain_linear
        } else {
            0.0
        };

        let tp_l = self.input_detectors[0].estimate_true_peak(in_l);
        let tp_r = if stereo {
            self.input_detectors[1].estimate_true_peak(in_r)
        } else {
            0.0
        };
        let input_tp = tp_l.max(tp_r);

        let (delayed_l, delayed_r) = if self.lookahead_samples == 0 {
            (in_l, in_r)
        } else {
            let dl = self.delay_lines[0][self.delay_write_pos];
            let dr = self.delay_lines[1][self.delay_write_pos];
            self.delay_lines[0][self.delay_write_pos] = in_l;
            self.delay_lines[1][self.delay_write_pos] = in_r;
            self.delay_write_pos = (self.delay_write_pos + 1) % self.lookahead_samples;
            (dl, dr)
        };

        let window_len = self.lookahead_samples.max(1);
        let window_tp = self.peak_window.push_and_max(input_tp, window_len);
        let delayed_abs = delayed_l.abs().max(delayed_r.abs());
        let detector_peak = window_tp.max(delayed_abs);

        let target_gain = if detector_peak > self.ceiling_linear {
            (self.ceiling_linear / detector_peak).clamp(0.0, 1.0)
        } else {
            1.0
        };

        if target_gain < self.fast_gain {
            self.fast_gain = target_gain + self.attack_coeff * (self.fast_gain - target_gain);
        } else {
            self.fast_gain = target_gain + self.fast_release_coeff * (self.fast_gain - target_gain);
        }

        if target_gain < self.slow_gain {
            self.slow_gain = target_gain + self.attack_coeff * (self.slow_gain - target_gain);
        } else {
            self.slow_gain = target_gain + self.slow_release_coeff * (self.slow_gain - target_gain);
        }

        let inst_gr = (1.0 - target_gain).clamp(0.0, 1.0);
        self.sustained_gr_tracker =
            inst_gr + self.sustained_tracker_coeff * (self.sustained_gr_tracker - inst_gr);

        let slow_weight = (self.config.adaptive_release_blend
            * (self.sustained_gr_tracker * 2.5).clamp(0.0, 1.0))
        .clamp(0.0, 1.0);
        let blended_gain = self.fast_gain * (1.0 - slow_weight) + self.slow_gain * slow_weight;

        let instant_safe_gain = if delayed_abs > self.ceiling_linear {
            (self.ceiling_linear / delayed_abs).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let mut applied_gain = blended_gain.min(instant_safe_gain).clamp(0.0, 1.0);
        if applied_gain < self.fast_gain {
            self.fast_gain = applied_gain;
        }
        if applied_gain < self.slow_gain {
            self.slow_gain = applied_gain;
        }

        let mut out_l = delayed_l * applied_gain;
        let mut out_r = if stereo {
            delayed_r * applied_gain
        } else {
            0.0
        };

        let mut clamped = false;
        if self.config.strict_output_true_peak_clamp {
            let peek_l = self.output_detectors[0].peek_true_peak(out_l);
            let peek_r = if stereo {
                self.output_detectors[1].peek_true_peak(out_r)
            } else {
                0.0
            };
            let peek_tp = peek_l.max(peek_r);
            if peek_tp > self.ceiling_linear {
                let trim = (self.ceiling_linear / peek_tp).clamp(0.0, 1.0);
                out_l *= trim;
                out_r *= trim;
                applied_gain *= trim;
                self.fast_gain = self.fast_gain.min(applied_gain);
                self.slow_gain = self.slow_gain.min(applied_gain);
                clamped = true;
            }
            if out_l.abs() > self.ceiling_linear {
                out_l = out_l.clamp(-self.ceiling_linear, self.ceiling_linear);
                clamped = true;
            }
            if stereo && out_r.abs() > self.ceiling_linear {
                out_r = out_r.clamp(-self.ceiling_linear, self.ceiling_linear);
                clamped = true;
            }
        }

        let out_tp_l = self.output_detectors[0].estimate_true_peak(out_l);
        let out_tp_r = if stereo {
            self.output_detectors[1].estimate_true_peak(out_r)
        } else {
            0.0
        };
        let output_tp = out_tp_l.max(out_tp_r);

        let input_dbtp = linear_to_db_f64(input_tp);
        let output_dbtp = linear_to_db_f64(output_tp);
        let gr_db = linear_to_db_f64(applied_gain).min(0.0);

        if input_dbtp > self.telemetry.input_true_peak_dbtp {
            self.telemetry.input_true_peak_dbtp = input_dbtp;
        }
        if output_dbtp > self.telemetry.output_true_peak_dbtp {
            self.telemetry.output_true_peak_dbtp = output_dbtp;
        }
        self.telemetry.current_gain_reduction_db = gr_db;
        if gr_db < self.telemetry.max_gain_reduction_db {
            self.telemetry.max_gain_reduction_db = gr_db;
        }
        self.telemetry.fast_envelope_gain = self.fast_gain;
        self.telemetry.slow_envelope_gain = self.slow_gain;
        self.telemetry.effective_release_blend = slow_weight;
        if clamped {
            self.telemetry.ceiling_clamp_events =
                self.telemetry.ceiling_clamp_events.saturating_add(1);
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        Ok([out_l, out_r])
    }
}
