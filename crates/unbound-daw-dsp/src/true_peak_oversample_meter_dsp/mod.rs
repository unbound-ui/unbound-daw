use core::error::Error;
use core::fmt;

const MAX_CHANNELS: usize = 8;
const OVERSAMPLE_FACTOR: usize = 4;
const TAPS_PER_PHASE: usize = 12;
const LATENCY_SAMPLES: usize = TAPS_PER_PHASE / 2;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DBTP_FLOOR: f64 = -144.0;
const MIN_LINEAR_FLOOR: f64 = 6.309_573_444_801_93e-8;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const CLIP_EPSILON: f64 = 1.0e-12;
const ISP_MARGIN_LINEAR: f64 = 1.0e-4;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_CHANNEL_COUNT: usize = 2;
const DEFAULT_HOLD_TIME_MS: f64 = 1_500.0;
const DEFAULT_RELEASE_DB_PER_SEC: f64 = 12.0;
const DEFAULT_CLIP_THRESHOLD_DBTP: f64 = 0.0;
const DEFAULT_ISP_ALERT_THRESHOLD_DBTP: f64 = -1.0;

const POLYPHASE_COEFFS: [[f64; TAPS_PER_PHASE]; OVERSAMPLE_FACTOR] = [
    [
        -0.000_910_162_864_304,
        0.004_144_243_030_366,
        -0.011_151_612_942_811,
        0.024_698_484_493_846,
        -0.052_052_113_158_104,
        0.132_828_392_446_985,
        0.974_119_168_237_921,
        -0.100_128_280_198_364,
        0.043_031_677_446_907,
        -0.020_450_375_192_227,
        0.008_927_329_098_584,
        -0.003_056_750_398_798,
    ],
    [
        -0.003_537_294_764_684,
        0.013_196_148_533_289,
        -0.033_259_020_031_458,
        0.071_809_490_141_333,
        -0.153_473_031_502_098,
        0.459_792_361_656_445,
        0.778_288_950_762_834,
        -0.190_240_380_362_910,
        0.086_333_480_026_498,
        -0.040_682_017_527_245,
        0.017_017_984_853_916,
        -0.005_246_671_785_919,
    ],
    [
        -0.005_246_671_785_919,
        0.017_017_984_853_916,
        -0.040_682_017_527_245,
        0.086_333_480_026_498,
        -0.190_240_380_362_910,
        0.778_288_950_762_834,
        0.459_792_361_656_445,
        -0.153_473_031_502_098,
        0.071_809_490_141_333,
        -0.033_259_020_031_458,
        0.013_196_148_533_289,
        -0.003_537_294_764_684,
    ],
    [
        -0.003_056_750_398_798,
        0.008_927_329_098_584,
        -0.020_450_375_192_227,
        0.043_031_677_446_907,
        -0.100_128_280_198_364,
        0.974_119_168_237_921,
        0.132_828_392_446_985,
        -0.052_052_113_158_104,
        0.024_698_484_493_846,
        -0.011_151_612_942_811,
        0.004_144_243_030_366,
        -0.000_910_162_864_304,
    ],
];

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum TruePeakError {
    InvalidSampleRate,
    InvalidChannelCount,
    InvalidHoldTime,
    InvalidReleaseRate,
    InvalidAlertThreshold,
    ChannelIndexOutOfRange,
    BufferLengthMismatch,
    EmptyInputBuffer,
}

impl TruePeakError {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidChannelCount => "声道数量无效，必须在 1 至 8 之间",
            Self::InvalidHoldTime => "峰值保持时间无效，必须为非负有限数值",
            Self::InvalidReleaseRate => "峰值回落速率无效，必须为正有限数值",
            Self::InvalidAlertThreshold => "告警阈值无效，必须为有限数值",
            Self::ChannelIndexOutOfRange => "声道索引超出当前配置范围",
            Self::BufferLengthMismatch => "输入采样缓冲长度与配置声道数不匹配",
            Self::EmptyInputBuffer => "输入采样缓冲不能为空",
        }
    }
}

impl fmt::Display for TruePeakError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error for TruePeakError {}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TruePeakConfig {
    pub sample_rate_hz: f64,
    pub channel_count: usize,
    pub hold_time_ms: f64,
    pub release_db_per_sec: f64,
    pub clip_threshold_dbtp: f64,
    pub isp_alert_threshold_dbtp: f64,
}

impl Default for TruePeakConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            channel_count: DEFAULT_CHANNEL_COUNT,
            hold_time_ms: DEFAULT_HOLD_TIME_MS,
            release_db_per_sec: DEFAULT_RELEASE_DB_PER_SEC,
            clip_threshold_dbtp: DEFAULT_CLIP_THRESHOLD_DBTP,
            isp_alert_threshold_dbtp: DEFAULT_ISP_ALERT_THRESHOLD_DBTP,
        }
    }
}

impl TruePeakConfig {
    pub fn validate(self) -> Result<(), TruePeakError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(TruePeakError::InvalidSampleRate);
        }
        if self.channel_count == 0 || self.channel_count > MAX_CHANNELS {
            return Err(TruePeakError::InvalidChannelCount);
        }
        if !self.hold_time_ms.is_finite() || self.hold_time_ms < 0.0 {
            return Err(TruePeakError::InvalidHoldTime);
        }
        if !self.release_db_per_sec.is_finite() || self.release_db_per_sec <= 0.0 {
            return Err(TruePeakError::InvalidReleaseRate);
        }
        if !self.clip_threshold_dbtp.is_finite() || !self.isp_alert_threshold_dbtp.is_finite() {
            return Err(TruePeakError::InvalidAlertThreshold);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ChannelPeakSnapshot {
    pub sample_peak_linear: f64,
    pub true_peak_linear: f64,
    pub sample_peak_dbtp: f64,
    pub true_peak_dbtp: f64,
    pub held_true_peak_linear: f64,
    pub held_true_peak_dbtp: f64,
    pub max_sample_peak_linear: f64,
    pub max_true_peak_linear: f64,
    pub max_true_peak_dbtp: f64,
    pub inter_sample_delta_db: f64,
    pub clip_count: u64,
    pub isp_count: u64,
    pub sanitized_count: u64,
    pub is_clipped: bool,
    pub is_isp_alert: bool,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TruePeakSummary {
    pub channel_count: usize,
    pub max_sample_peak_linear: f64,
    pub max_true_peak_linear: f64,
    pub max_sample_peak_dbtp: f64,
    pub max_true_peak_dbtp: f64,
    pub held_true_peak_dbtp: f64,
    pub total_clip_count: u64,
    pub total_isp_count: u64,
    pub total_sanitized_count: u64,
    pub processed_frames: u64,
}

#[derive(Copy, Clone, Debug)]
struct ChannelPeakState {
    history: [f64; TAPS_PER_PHASE],
    cursor: usize,
    sample_peak: f64,
    true_peak: f64,
    max_sample_peak: f64,
    max_true_peak: f64,
    held_true_peak: f64,
    hold_remaining_samples: u64,
    clip_count: u64,
    isp_count: u64,
    sanitized_count: u64,
}

impl ChannelPeakState {
    const fn new() -> Self {
        Self {
            history: [0.0; TAPS_PER_PHASE],
            cursor: 0,
            sample_peak: 0.0,
            true_peak: 0.0,
            max_sample_peak: 0.0,
            max_true_peak: 0.0,
            held_true_peak: 0.0,
            hold_remaining_samples: 0,
            clip_count: 0,
            isp_count: 0,
            sanitized_count: 0,
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }

    fn reset_hold(&mut self) {
        self.held_true_peak = 0.0;
        self.hold_remaining_samples = 0;
        self.max_sample_peak = 0.0;
        self.max_true_peak = 0.0;
        self.clip_count = 0;
        self.isp_count = 0;
        self.sanitized_count = 0;
    }

    fn push_and_interpolate(&mut self, sample: f64) -> f64 {
        self.history[self.cursor] = sample;
        let mut peak = abs_f64(sample);
        for coeffs in &POLYPHASE_COEFFS {
            let mut acc = 0.0;
            let mut idx = self.cursor;
            for coeff in coeffs {
                acc += self.history[idx] * *coeff;
                if idx == 0 {
                    idx = TAPS_PER_PHASE - 1;
                } else {
                    idx -= 1;
                }
            }
            let mag = abs_f64(acc);
            if mag > peak {
                peak = mag;
            }
        }
        self.cursor = (self.cursor + 1) % TAPS_PER_PHASE;
        peak
    }
}

pub struct TruePeakOversampleMeter {
    config: TruePeakConfig,
    channels: [ChannelPeakState; MAX_CHANNELS],
    hold_samples: u64,
    release_factor_per_sample: f64,
    clip_threshold_linear: f64,
    isp_alert_threshold_linear: f64,
    processed_frames: u64,
}

impl TruePeakOversampleMeter {
    pub fn new(config: TruePeakConfig) -> Result<Self, TruePeakError> {
        config.validate()?;
        let hold_samples = ms_to_samples(config.hold_time_ms, config.sample_rate_hz);
        let release_db_per_sample = -config.release_db_per_sec / config.sample_rate_hz;
        let release_factor_per_sample = dbtp_to_linear(release_db_per_sample);
        let clip_threshold_linear = dbtp_to_linear(config.clip_threshold_dbtp);
        let isp_alert_threshold_linear = dbtp_to_linear(config.isp_alert_threshold_dbtp);
        Ok(Self {
            config,
            channels: [ChannelPeakState::new(); MAX_CHANNELS],
            hold_samples,
            release_factor_per_sample,
            clip_threshold_linear,
            isp_alert_threshold_linear,
            processed_frames: 0,
        })
    }

    pub fn default_stereo_48k() -> Self {
        let config = TruePeakConfig::default();
        let hold_samples = ms_to_samples(config.hold_time_ms, config.sample_rate_hz);
        let release_factor_per_sample =
            dbtp_to_linear(-config.release_db_per_sec / config.sample_rate_hz);
        let clip_threshold_linear = dbtp_to_linear(config.clip_threshold_dbtp);
        let isp_alert_threshold_linear = dbtp_to_linear(config.isp_alert_threshold_dbtp);
        Self {
            config,
            channels: [ChannelPeakState::new(); MAX_CHANNELS],
            hold_samples,
            release_factor_per_sample,
            clip_threshold_linear,
            isp_alert_threshold_linear,
            processed_frames: 0,
        }
    }

    pub fn config(&self) -> TruePeakConfig {
        self.config
    }

    pub fn oversample_factor(&self) -> usize {
        OVERSAMPLE_FACTOR
    }

    pub fn latency_samples(&self) -> usize {
        LATENCY_SAMPLES
    }

    pub fn reconfigure(&mut self, config: TruePeakConfig) -> Result<(), TruePeakError> {
        config.validate()?;
        self.hold_samples = ms_to_samples(config.hold_time_ms, config.sample_rate_hz);
        self.release_factor_per_sample =
            dbtp_to_linear(-config.release_db_per_sec / config.sample_rate_hz);
        self.clip_threshold_linear = dbtp_to_linear(config.clip_threshold_dbtp);
        self.isp_alert_threshold_linear = dbtp_to_linear(config.isp_alert_threshold_dbtp);
        self.config = config;
        self.reset();
        Ok(())
    }

    pub fn reset(&mut self) {
        for ch in &mut self.channels {
            ch.reset();
        }
        self.processed_frames = 0;
    }

    pub fn reset_hold(&mut self) {
        for ch in &mut self.channels {
            ch.reset_hold();
        }
    }

    pub fn process_sample(&mut self, channel: usize, sample: f64) -> Result<f64, TruePeakError> {
        if channel >= self.config.channel_count {
            return Err(TruePeakError::ChannelIndexOutOfRange);
        }
        let (clean, was_non_finite) = sanitize_sample(sample);
        let state = &mut self.channels[channel];
        if was_non_finite {
            state.sanitized_count = state.sanitized_count.saturating_add(1);
        }
        let sample_mag = normalize_zero(abs_f64(clean));
        let true_peak = normalize_zero(state.push_and_interpolate(clean));
        state.sample_peak = sample_mag;
        state.true_peak = true_peak;
        if sample_mag > state.max_sample_peak {
            state.max_sample_peak = sample_mag;
        }
        if true_peak > state.max_true_peak {
            state.max_true_peak = true_peak;
        }
        if true_peak >= state.held_true_peak {
            state.held_true_peak = true_peak;
            state.hold_remaining_samples = self.hold_samples;
        } else if state.hold_remaining_samples > 0 {
            state.hold_remaining_samples -= 1;
        } else {
            let decayed = normalize_zero(state.held_true_peak * self.release_factor_per_sample);
            state.held_true_peak = if decayed > true_peak {
                decayed
            } else {
                true_peak
            };
        }
        if true_peak > self.clip_threshold_linear + CLIP_EPSILON {
            state.clip_count = state.clip_count.saturating_add(1);
        }
        if true_peak > self.isp_alert_threshold_linear && true_peak > sample_mag + ISP_MARGIN_LINEAR
        {
            state.isp_count = state.isp_count.saturating_add(1);
        }
        Ok(true_peak)
    }

    pub fn process_frame(&mut self, frame: &[f64]) -> Result<f64, TruePeakError> {
        if frame.len() != self.config.channel_count {
            return Err(TruePeakError::BufferLengthMismatch);
        }
        let mut frame_peak = 0.0;
        for (ch, sample) in frame.iter().enumerate() {
            let tp = self.process_sample(ch, *sample)?;
            if tp > frame_peak {
                frame_peak = tp;
            }
        }
        self.processed_frames = self.processed_frames.saturating_add(1);
        Ok(frame_peak)
    }

    pub fn process_interleaved(&mut self, input: &[f64]) -> Result<TruePeakSummary, TruePeakError> {
        if input.is_empty() {
            return Err(TruePeakError::EmptyInputBuffer);
        }
        let channels = self.config.channel_count;
        if input.len() % channels != 0 {
            return Err(TruePeakError::BufferLengthMismatch);
        }
        let frames = input.len() / channels;
        for frame_idx in 0..frames {
            let base = frame_idx * channels;
            for ch in 0..channels {
                self.process_sample(ch, input[base + ch])?;
            }
            self.processed_frames = self.processed_frames.saturating_add(1);
        }
        Ok(self.summary())
    }

    pub fn process_planar_stereo(
        &mut self,
        left: &[f64],
        right: &[f64],
    ) -> Result<TruePeakSummary, TruePeakError> {
        if self.config.channel_count < 2 {
            return Err(TruePeakError::BufferLengthMismatch);
        }
        if left.is_empty() || right.is_empty() {
            return Err(TruePeakError::EmptyInputBuffer);
        }
        if left.len() != right.len() {
            return Err(TruePeakError::BufferLengthMismatch);
        }
        for (l, r) in left.iter().zip(right.iter()) {
            self.process_sample(0, *l)?;
            self.process_sample(1, *r)?;
            self.processed_frames = self.processed_frames.saturating_add(1);
        }
        Ok(self.summary())
    }

    pub fn channel_snapshot(&self, channel: usize) -> Result<ChannelPeakSnapshot, TruePeakError> {
        if channel >= self.config.channel_count {
            return Err(TruePeakError::ChannelIndexOutOfRange);
        }
        let state = &self.channels[channel];
        let sample_peak_dbtp = linear_to_dbtp(state.sample_peak);
        let true_peak_dbtp = linear_to_dbtp(state.true_peak);
        let held_true_peak_dbtp = linear_to_dbtp(state.held_true_peak);
        let max_true_peak_dbtp = linear_to_dbtp(state.max_true_peak);
        let inter_sample_delta_db = if state.max_true_peak > state.max_sample_peak {
            linear_to_dbtp(state.max_true_peak) - linear_to_dbtp(state.max_sample_peak)
        } else {
            0.0
        };
        Ok(ChannelPeakSnapshot {
            sample_peak_linear: state.sample_peak,
            true_peak_linear: state.true_peak,
            sample_peak_dbtp,
            true_peak_dbtp,
            held_true_peak_linear: state.held_true_peak,
            held_true_peak_dbtp,
            max_sample_peak_linear: state.max_sample_peak,
            max_true_peak_linear: state.max_true_peak,
            max_true_peak_dbtp,
            inter_sample_delta_db: normalize_zero(inter_sample_delta_db),
            clip_count: state.clip_count,
            isp_count: state.isp_count,
            sanitized_count: state.sanitized_count,
            is_clipped: state.max_true_peak > self.clip_threshold_linear + CLIP_EPSILON,
            is_isp_alert: state.isp_count > 0,
        })
    }

    pub fn summary(&self) -> TruePeakSummary {
        let mut max_sample_peak = 0.0;
        let mut max_true_peak = 0.0;
        let mut held_true_peak = 0.0;
        let mut total_clip_count: u64 = 0;
        let mut total_isp_count: u64 = 0;
        let mut total_sanitized_count: u64 = 0;
        for ch in 0..self.config.channel_count {
            let state = &self.channels[ch];
            if state.max_sample_peak > max_sample_peak {
                max_sample_peak = state.max_sample_peak;
            }
            if state.max_true_peak > max_true_peak {
                max_true_peak = state.max_true_peak;
            }
            if state.held_true_peak > held_true_peak {
                held_true_peak = state.held_true_peak;
            }
            total_clip_count = total_clip_count.saturating_add(state.clip_count);
            total_isp_count = total_isp_count.saturating_add(state.isp_count);
            total_sanitized_count = total_sanitized_count.saturating_add(state.sanitized_count);
        }
        TruePeakSummary {
            channel_count: self.config.channel_count,
            max_sample_peak_linear: max_sample_peak,
            max_true_peak_linear: max_true_peak,
            max_sample_peak_dbtp: linear_to_dbtp(max_sample_peak),
            max_true_peak_dbtp: linear_to_dbtp(max_true_peak),
            held_true_peak_dbtp: linear_to_dbtp(held_true_peak),
            total_clip_count,
            total_isp_count,
            total_sanitized_count,
            processed_frames: self.processed_frames,
        }
    }
}

pub fn linear_to_dbtp(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR_FLOOR {
        return MIN_DBTP_FLOOR;
    }
    let db = 20.0 * (ln_approx(linear) / LN_10);
    if db < MIN_DBTP_FLOOR {
        MIN_DBTP_FLOOR
    } else {
        normalize_zero(db)
    }
}

pub fn dbtp_to_linear(dbtp: f64) -> f64 {
    if !dbtp.is_finite() || dbtp <= MIN_DBTP_FLOOR {
        return 0.0;
    }
    normalize_zero(exp_approx((dbtp * 0.05) * LN_10))
}

fn sanitize_sample(sample: f64) -> (f64, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if abs_f64(sample) < DENORMAL_THRESHOLD {
        return (0.0, false);
    }
    (normalize_zero(sample), false)
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn abs_f64(value: f64) -> f64 {
    f64::from_bits(value.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn ms_to_samples(hold_time_ms: f64, sample_rate_hz: f64) -> u64 {
    let raw = (hold_time_ms * 0.001) * sample_rate_hz;
    if !raw.is_finite() || raw <= 0.0 {
        0
    } else if raw >= (u64::MAX as f64) {
        u64::MAX
    } else {
        raw as u64
    }
}

fn ln_approx(x: f64) -> f64 {
    let bits = x.to_bits();
    let exp_biased = ((bits >> 52) & 0x7ff) as i64;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mantissa_bits);
    let mut e = exp_biased - 1023;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        e += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut denom = 3.0;
    while denom <= 25.0 {
        term *= y2;
        sum += term / denom;
        denom += 2.0;
    }
    2.0 * sum + (e as f64) * LN_2
}

fn exp_approx(x: f64) -> f64 {
    if x <= -745.0 {
        return 0.0;
    }
    if x >= 709.0 {
        return f64::MAX;
    }
    let k_float = x / LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i64
    } else {
        (k_float - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1.0;
    while n <= 14.0 {
        term *= r / n;
        sum += term;
        n += 1.0;
    }
    let shifted_exp = (k + 1023) as u64;
    let scale = f64::from_bits(shifted_exp << 52);
    sum * scale
}

#[cfg(test)]
mod tests;
