#![cfg_attr(not(test), no_std)]

use core::f64::consts::{FRAC_1_SQRT_2, FRAC_PI_2, LN_2, LN_10, PI};
use core::fmt;

const MAX_BANDS: usize = 4;
const MAX_SPLITS: usize = 3;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_SPLIT_RATIO: f64 = 1.05;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 5_000.0;
const MIN_RELEASE_MS: f64 = 0.5;
const MAX_RELEASE_MS: f64 = 10_000.0;
const MIN_RMS_WINDOW_MS: f64 = 0.5;
const MAX_RMS_WINDOW_MS: f64 = 2_000.0;
const MIN_THRESHOLD_DB: f64 = -120.0;
const MAX_THRESHOLD_DB: f64 = 24.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 100.0;
const MIN_RANGE_DB: f64 = 0.0;
const MAX_RANGE_DB: f64 = 48.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 48.0;
const MIN_STATIC_GAIN_DB: f64 = -36.0;
const MAX_STATIC_GAIN_DB: f64 = 36.0;
const MIN_BYPASS_RAMP_MS: f64 = 0.0;
const MAX_BYPASS_RAMP_MS: f64 = 500.0;
const MIN_LINEAR_LEVEL: f64 = 1.0e-12;
const FLOOR_DB: f64 = -240.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const GAIN_SMOOTH_MS: f64 = 2.0;

pub fn max_supported_bands() -> usize {
    MAX_BANDS
}

pub fn max_supported_splits() -> usize {
    MAX_SPLITS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicEqError {
    InvalidSampleRate,
    InvalidBandCount,
    InvalidCrossoverFrequency,
    CrossoverOrderViolation,
    InvalidAttackTime,
    InvalidReleaseTime,
    InvalidRmsWindow,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidRangeDb,
    InvalidKneeDb,
    InvalidStaticGainDb,
    InvalidBypassRampMs,
    BandIndexOutOfRange,
    BufferLengthMismatch,
    EmptyBuffer,
    NonFiniteSample,
}

impl DynamicEqError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于有效范围内",
            Self::InvalidBandCount => "分频频段数量必须在二至四段之间",
            Self::InvalidCrossoverFrequency => "分频点频率必须为有限正数且低于奈奎斯特安全上限",
            Self::CrossoverOrderViolation => "分频点频率必须严格递增并满足最小间隔比例",
            Self::InvalidAttackTime => "启动时间参数超出允许的毫秒范围或非有限值",
            Self::InvalidReleaseTime => "释放时间参数超出允许的毫秒范围或非有限值",
            Self::InvalidRmsWindow => "均方根检波窗口时间超出允许范围或非有限值",
            Self::InvalidThresholdDb => "动态阈值分贝参数超出允许范围或非有限值",
            Self::InvalidRatio => "压缩扩展比率参数必须不小于一且处于有效范围内",
            Self::InvalidRangeDb => "最大动态增益变化范围必须为非负有限分贝值",
            Self::InvalidKneeDb => "软拐点宽度参数必须为非负有限分贝值",
            Self::InvalidStaticGainDb => "静态频段增益参数超出允许分贝范围或非有限值",
            Self::InvalidBypassRampMs => "旁路平滑过渡时间超出允许毫秒范围或非有限值",
            Self::BandIndexOutOfRange => "指定的频段索引超出当前配置的活跃频段数量",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度不一致",
            Self::EmptyBuffer => "音频处理缓冲区不能为空",
            Self::NonFiniteSample => "音频样本包含非有限数值",
        }
    }
}

impl fmt::Display for DynamicEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicMode {
    Compress,
    Expand,
    DownwardExpand,
    Bidirectional,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn butterworth_lowpass(cutoff_hz: f64, sample_rate: f64) -> Result<Self, DynamicEqError> {
        validate_sample_rate(sample_rate)?;
        validate_frequency(cutoff_hz, sample_rate)?;
        let omega = 2.0 * PI * cutoff_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let one_minus_cos = 1.0 - cos_w;
        let b0 = one_minus_cos * 0.5;
        let b1 = one_minus_cos;
        let b2 = one_minus_cos * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Ok(Self::normalize(b0, b1, b2, a0, a1, a2))
    }

    pub fn butterworth_highpass(cutoff_hz: f64, sample_rate: f64) -> Result<Self, DynamicEqError> {
        validate_sample_rate(sample_rate)?;
        validate_frequency(cutoff_hz, sample_rate)?;
        let omega = 2.0 * PI * cutoff_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let one_plus_cos = 1.0 + cos_w;
        let b0 = one_plus_cos * 0.5;
        let b1 = -one_plus_cos;
        let b2 = one_plus_cos * 0.5;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Ok(Self::normalize(b0, b1, b2, a0, a1, a2))
    }

    pub fn linkwitz_riley_allpass(
        center_hz: f64,
        sample_rate: f64,
    ) -> Result<Self, DynamicEqError> {
        validate_sample_rate(sample_rate)?;
        validate_frequency(center_hz, sample_rate)?;
        let omega = 2.0 * PI * center_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * FRAC_1_SQRT_2);
        let b0 = 1.0 - alpha;
        let b1 = -2.0 * cos_w;
        let b2 = 1.0 + alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Ok(Self::normalize(b0, b1, b2, a0, a1, a2))
    }

    fn normalize(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    pub fn frequency_response_at(&self, freq_hz: f64, sample_rate: f64) -> (f64, f64) {
        let omega = 2.0 * PI * freq_hz / sample_rate;
        let (sin1, cos1) = sin_cos_f64(omega);
        let (sin2, cos2) = sin_cos_f64(2.0 * omega);
        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq <= MIN_LINEAR_LEVEL * MIN_LINEAR_LEVEL {
            return (0.0, 0.0);
        }
        let inv = 1.0 / den_mag_sq;
        let re = (num_re * den_re + num_im * den_im) * inv;
        let im = (num_im * den_re - num_re * den_im) * inv;
        (re, im)
    }

    pub fn magnitude_at(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        let (re, im) = self.frequency_response_at(freq_hz, sample_rate);
        sqrt_f64(re * re + im * im)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    pub fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        let out = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * out + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(out)
    }
}

impl Default for BiquadState {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LinkwitzRiley4Split {
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    lp_stage1: BiquadState,
    lp_stage2: BiquadState,
    hp_stage1: BiquadState,
    hp_stage2: BiquadState,
}

impl LinkwitzRiley4Split {
    pub fn new(cutoff_hz: f64, sample_rate: f64) -> Result<Self, DynamicEqError> {
        let lp_coeffs = BiquadCoeffs::butterworth_lowpass(cutoff_hz, sample_rate)?;
        let hp_coeffs = BiquadCoeffs::butterworth_highpass(cutoff_hz, sample_rate)?;
        Ok(Self {
            lp_coeffs,
            hp_coeffs,
            lp_stage1: BiquadState::new(),
            lp_stage2: BiquadState::new(),
            hp_stage1: BiquadState::new(),
            hp_stage2: BiquadState::new(),
        })
    }

    pub fn reset(&mut self) {
        self.lp_stage1.reset();
        self.lp_stage2.reset();
        self.hp_stage1.reset();
        self.hp_stage2.reset();
    }

    pub fn lowpass_stage_coeffs(&self) -> BiquadCoeffs {
        self.lp_coeffs
    }

    pub fn highpass_stage_coeffs(&self) -> BiquadCoeffs {
        self.hp_coeffs
    }

    pub fn process(&mut self, input: f64) -> (f64, f64) {
        let lp1 = self.lp_stage1.process(&self.lp_coeffs, input);
        let lp2 = self.lp_stage2.process(&self.lp_coeffs, lp1);
        let hp1 = self.hp_stage1.process(&self.hp_coeffs, input);
        let hp2 = self.hp_stage2.process(&self.hp_coeffs, hp1);
        (lp2, hp2)
    }

    pub fn lowpass_response_at(&self, freq_hz: f64, sample_rate: f64) -> (f64, f64) {
        let h = self.lp_coeffs.frequency_response_at(freq_hz, sample_rate);
        complex_mul(h, h)
    }

    pub fn highpass_response_at(&self, freq_hz: f64, sample_rate: f64) -> (f64, f64) {
        let h = self.hp_coeffs.frequency_response_at(freq_hz, sample_rate);
        complex_mul(h, h)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverNetworkConfig {
    pub sample_rate: f64,
    pub band_count: usize,
    pub split_freqs_hz: [f64; MAX_SPLITS],
}

impl CrossoverNetworkConfig {
    pub fn two_band(sample_rate: f64, split_hz: f64) -> Self {
        Self {
            sample_rate,
            band_count: 2,
            split_freqs_hz: [split_hz, 0.0, 0.0],
        }
    }

    pub fn three_band(sample_rate: f64, low_mid_hz: f64, mid_high_hz: f64) -> Self {
        Self {
            sample_rate,
            band_count: 3,
            split_freqs_hz: [low_mid_hz, mid_high_hz, 0.0],
        }
    }

    pub fn four_band(sample_rate: f64, low_hz: f64, mid_hz: f64, high_hz: f64) -> Self {
        Self {
            sample_rate,
            band_count: 4,
            split_freqs_hz: [low_hz, mid_hz, high_hz],
        }
    }

    pub fn validate(&self) -> Result<(), DynamicEqError> {
        validate_sample_rate(self.sample_rate)?;
        if self.band_count < 2 || self.band_count > MAX_BANDS {
            return Err(DynamicEqError::InvalidBandCount);
        }
        let split_count = self.band_count - 1;
        for idx in 0..split_count {
            validate_frequency(self.split_freqs_hz[idx], self.sample_rate)?;
            if idx > 0 {
                let prev = self.split_freqs_hz[idx - 1];
                let curr = self.split_freqs_hz[idx];
                if curr <= prev || curr < prev * MIN_SPLIT_RATIO {
                    return Err(DynamicEqError::CrossoverOrderViolation);
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossoverNetwork {
    config: CrossoverNetworkConfig,
    splits: [LinkwitzRiley4Split; MAX_SPLITS],
    ap_low_for_split1: BiquadCoeffs,
    ap_low_for_split2: BiquadCoeffs,
    ap_low_mid_for_split2: BiquadCoeffs,
    ap_low_state1: BiquadState,
    ap_low_state2: BiquadState,
    ap_low_mid_state: BiquadState,
}

impl CrossoverNetwork {
    pub fn new(config: CrossoverNetworkConfig) -> Result<Self, DynamicEqError> {
        config.validate()?;
        let default_split = LinkwitzRiley4Split::new(1_000.0, config.sample_rate)?;
        let mut splits = [default_split; MAX_SPLITS];
        let split_count = config.band_count - 1;
        for idx in 0..split_count {
            splits[idx] = LinkwitzRiley4Split::new(config.split_freqs_hz[idx], config.sample_rate)?;
        }
        let ap_low_for_split1 = if config.band_count >= 3 {
            BiquadCoeffs::linkwitz_riley_allpass(config.split_freqs_hz[1], config.sample_rate)?
        } else {
            BiquadCoeffs::identity()
        };
        let ap_low_for_split2 = if config.band_count == 4 {
            BiquadCoeffs::linkwitz_riley_allpass(config.split_freqs_hz[2], config.sample_rate)?
        } else {
            BiquadCoeffs::identity()
        };
        let ap_low_mid_for_split2 = ap_low_for_split2;
        Ok(Self {
            config,
            splits,
            ap_low_for_split1,
            ap_low_for_split2,
            ap_low_mid_for_split2,
            ap_low_state1: BiquadState::new(),
            ap_low_state2: BiquadState::new(),
            ap_low_mid_state: BiquadState::new(),
        })
    }

    pub fn config(&self) -> CrossoverNetworkConfig {
        self.config
    }

    pub fn band_count(&self) -> usize {
        self.config.band_count
    }

    pub fn phase_alignment_coeffs(&self) -> [BiquadCoeffs; 3] {
        [
            self.ap_low_for_split1,
            self.ap_low_for_split2,
            self.ap_low_mid_for_split2,
        ]
    }

    pub fn reset(&mut self) {
        for split in &mut self.splits {
            split.reset();
        }
        self.ap_low_state1.reset();
        self.ap_low_state2.reset();
        self.ap_low_mid_state.reset();
    }

    pub fn split_sample(&mut self, input: f64) -> [f64; MAX_BANDS] {
        let mut bands = [0.0; MAX_BANDS];
        match self.config.band_count {
            2 => {
                let (low, high) = self.splits[0].process(input);
                bands[0] = low;
                bands[1] = high;
            }
            3 => {
                let (low_raw, mid_high) = self.splits[0].process(input);
                let (mid, high) = self.splits[1].process(mid_high);
                let low_aligned = self.ap_low_state1.process(&self.ap_low_for_split1, low_raw);
                bands[0] = low_aligned;
                bands[1] = mid;
                bands[2] = high;
            }
            _ => {
                let (low_raw, rest1) = self.splits[0].process(input);
                let (low_mid_raw, rest2) = self.splits[1].process(rest1);
                let (high_mid, high) = self.splits[2].process(rest2);
                let low_s1 = self.ap_low_state1.process(&self.ap_low_for_split1, low_raw);
                let low_aligned = self.ap_low_state2.process(&self.ap_low_for_split2, low_s1);
                let low_mid_aligned = self
                    .ap_low_mid_state
                    .process(&self.ap_low_mid_for_split2, low_mid_raw);
                bands[0] = low_aligned;
                bands[1] = low_mid_aligned;
                bands[2] = high_mid;
                bands[3] = high;
            }
        }
        bands
    }

    pub fn band_response_at(
        &self,
        band_index: usize,
        freq_hz: f64,
    ) -> Result<(f64, f64), DynamicEqError> {
        if band_index >= self.config.band_count {
            return Err(DynamicEqError::BandIndexOutOfRange);
        }
        let sr = self.config.sample_rate;
        let resp = match self.config.band_count {
            2 => match band_index {
                0 => self.splits[0].lowpass_response_at(freq_hz, sr),
                _ => self.splits[0].highpass_response_at(freq_hz, sr),
            },
            3 => match band_index {
                0 => {
                    let lp0 = self.splits[0].lowpass_response_at(freq_hz, sr);
                    let ap1 = self.ap_low_for_split1.frequency_response_at(freq_hz, sr);
                    complex_mul(lp0, ap1)
                }
                1 => {
                    let hp0 = self.splits[0].highpass_response_at(freq_hz, sr);
                    let lp1 = self.splits[1].lowpass_response_at(freq_hz, sr);
                    complex_mul(hp0, lp1)
                }
                _ => {
                    let hp0 = self.splits[0].highpass_response_at(freq_hz, sr);
                    let hp1 = self.splits[1].highpass_response_at(freq_hz, sr);
                    complex_mul(hp0, hp1)
                }
            },
            _ => match band_index {
                0 => {
                    let lp0 = self.splits[0].lowpass_response_at(freq_hz, sr);
                    let ap1 = self.ap_low_for_split1.frequency_response_at(freq_hz, sr);
                    let ap2 = self.ap_low_for_split2.frequency_response_at(freq_hz, sr);
                    complex_mul(complex_mul(lp0, ap1), ap2)
                }
                1 => {
                    let hp0 = self.splits[0].highpass_response_at(freq_hz, sr);
                    let lp1 = self.splits[1].lowpass_response_at(freq_hz, sr);
                    let ap2 = self
                        .ap_low_mid_for_split2
                        .frequency_response_at(freq_hz, sr);
                    complex_mul(complex_mul(hp0, lp1), ap2)
                }
                2 => {
                    let hp0 = self.splits[0].highpass_response_at(freq_hz, sr);
                    let hp1 = self.splits[1].highpass_response_at(freq_hz, sr);
                    let lp2 = self.splits[2].lowpass_response_at(freq_hz, sr);
                    complex_mul(complex_mul(hp0, hp1), lp2)
                }
                _ => {
                    let hp0 = self.splits[0].highpass_response_at(freq_hz, sr);
                    let hp1 = self.splits[1].highpass_response_at(freq_hz, sr);
                    let hp2 = self.splits[2].highpass_response_at(freq_hz, sr);
                    complex_mul(complex_mul(hp0, hp1), hp2)
                }
            },
        };
        Ok(resp)
    }

    pub fn summed_magnitude_at(&self, freq_hz: f64) -> f64 {
        let mut sum_re = 0.0;
        let mut sum_im = 0.0;
        for idx in 0..self.config.band_count {
            if let Ok((re, im)) = self.band_response_at(idx, freq_hz) {
                sum_re += re;
                sum_im += im;
            }
        }
        sqrt_f64(sum_re * sum_re + sum_im * sum_im)
    }
}

pub fn zero_phase_two_band_split(
    input: &[f64],
    low_out: &mut [f64],
    high_out: &mut [f64],
    scratch: &mut [f64],
    cutoff_hz: f64,
    sample_rate: f64,
) -> Result<(), DynamicEqError> {
    if input.is_empty() {
        return Err(DynamicEqError::EmptyBuffer);
    }
    let len = input.len();
    if low_out.len() != len || high_out.len() != len || scratch.len() != len {
        return Err(DynamicEqError::BufferLengthMismatch);
    }
    for &sample in input {
        if !sample.is_finite() {
            return Err(DynamicEqError::NonFiniteSample);
        }
    }
    let lp = BiquadCoeffs::butterworth_lowpass(cutoff_hz, sample_rate)?;
    let hp = BiquadCoeffs::butterworth_highpass(cutoff_hz, sample_rate)?;
    run_forward_backward(&lp, input, scratch, low_out);
    run_forward_backward(&hp, input, scratch, high_out);
    Ok(())
}

fn run_forward_backward(
    coeffs: &BiquadCoeffs,
    input: &[f64],
    scratch: &mut [f64],
    output: &mut [f64],
) {
    let mut fwd = BiquadState::new();
    for (idx, &sample) in input.iter().enumerate() {
        scratch[idx] = fwd.process(coeffs, sample);
    }
    let mut rev = BiquadState::new();
    let mut idx = input.len();
    while idx > 0 {
        idx -= 1;
        output[idx] = rev.process(coeffs, scratch[idx]);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicBandConfig {
    pub enabled: bool,
    pub detection_mode: DetectionMode,
    pub dynamic_mode: DynamicMode,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub rms_window_ms: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub range_db: f64,
    pub knee_db: f64,
    pub static_gain_db: f64,
}

impl DynamicBandConfig {
    pub fn neutral() -> Self {
        Self {
            enabled: true,
            detection_mode: DetectionMode::Peak,
            dynamic_mode: DynamicMode::Compress,
            attack_ms: 10.0,
            release_ms: 80.0,
            rms_window_ms: 20.0,
            threshold_db: -18.0,
            ratio: 2.0,
            range_db: 12.0,
            knee_db: 6.0,
            static_gain_db: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), DynamicEqError> {
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DynamicEqError::InvalidAttackTime);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DynamicEqError::InvalidReleaseTime);
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_WINDOW_MS
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(DynamicEqError::InvalidRmsWindow);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DynamicEqError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DynamicEqError::InvalidRatio);
        }
        if !self.range_db.is_finite()
            || self.range_db < MIN_RANGE_DB
            || self.range_db > MAX_RANGE_DB
        {
            return Err(DynamicEqError::InvalidRangeDb);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(DynamicEqError::InvalidKneeDb);
        }
        if !self.static_gain_db.is_finite()
            || self.static_gain_db < MIN_STATIC_GAIN_DB
            || self.static_gain_db > MAX_STATIC_GAIN_DB
        {
            return Err(DynamicEqError::InvalidStaticGainDb);
        }
        Ok(())
    }

    pub fn compute_dynamic_gain_db(&self, detector_db: f64) -> f64 {
        if !self.enabled || self.range_db <= 0.0 || self.ratio <= 1.0 {
            return 0.0;
        }
        let slope = 1.0 - (1.0 / self.ratio);
        match self.dynamic_mode {
            DynamicMode::Compress => {
                let over = soft_knee_excess(detector_db - self.threshold_db, self.knee_db);
                let cut = (over * slope).min(self.range_db);
                -cut
            }
            DynamicMode::Expand => {
                let over = soft_knee_excess(detector_db - self.threshold_db, self.knee_db);
                (over * slope).min(self.range_db)
            }
            DynamicMode::DownwardExpand => {
                let under = soft_knee_excess(self.threshold_db - detector_db, self.knee_db);
                let cut = (under * slope).min(self.range_db);
                -cut
            }
            DynamicMode::Bidirectional => {
                let diff = detector_db - self.threshold_db;
                if diff >= 0.0 {
                    let over = soft_knee_excess(diff, self.knee_db);
                    let cut = (over * slope).min(self.range_db);
                    -cut
                } else {
                    let under = soft_knee_excess(-diff, self.knee_db);
                    (under * slope).min(self.range_db)
                }
            }
        }
    }
}

fn soft_knee_excess(delta_db: f64, knee_db: f64) -> f64 {
    if knee_db <= 1.0e-9 {
        if delta_db > 0.0 { delta_db } else { 0.0 }
    } else {
        let half_knee = 0.5 * knee_db;
        if delta_db <= -half_knee {
            0.0
        } else if delta_db >= half_knee {
            delta_db
        } else {
            let shifted = delta_db + half_knee;
            (shifted * shifted) / (2.0 * knee_db)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeDetector {
    mode: DetectionMode,
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
    envelope: f64,
    rms_energy: f64,
}

impl EnvelopeDetector {
    pub fn new(
        mode: DetectionMode,
        attack_ms: f64,
        release_ms: f64,
        rms_window_ms: f64,
        sample_rate: f64,
    ) -> Self {
        Self {
            mode,
            attack_coeff: time_ms_to_coeff(attack_ms, sample_rate),
            release_coeff: time_ms_to_coeff(release_ms, sample_rate),
            rms_coeff: time_ms_to_coeff(rms_window_ms, sample_rate),
            envelope: 0.0,
            rms_energy: 0.0,
        }
    }

    pub fn update_params(
        &mut self,
        mode: DetectionMode,
        attack_ms: f64,
        release_ms: f64,
        rms_window_ms: f64,
        sample_rate: f64,
    ) {
        self.mode = mode;
        self.attack_coeff = time_ms_to_coeff(attack_ms, sample_rate);
        self.release_coeff = time_ms_to_coeff(release_ms, sample_rate);
        self.rms_coeff = time_ms_to_coeff(rms_window_ms, sample_rate);
    }

    pub fn reset(&mut self) {
        self.envelope = 0.0;
        self.rms_energy = 0.0;
    }

    pub fn process(&mut self, sample: f64) -> f64 {
        let abs_val = abs_f64(sample);
        let instant = match self.mode {
            DetectionMode::Peak => abs_val,
            DetectionMode::Rms => {
                let sq = abs_val * abs_val;
                self.rms_energy =
                    flush_denormal(self.rms_coeff * self.rms_energy + (1.0 - self.rms_coeff) * sq);
                sqrt_f64(self.rms_energy)
            }
        };
        let coeff = if instant > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope = flush_denormal(coeff * self.envelope + (1.0 - coeff) * instant);
        self.envelope
    }

    pub fn level_linear(&self) -> f64 {
        self.envelope
    }

    pub fn level_db(&self) -> f64 {
        linear_to_db(self.envelope)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BypassSmoother {
    bypassed: bool,
    wet_mix: f64,
    step: f64,
}

impl BypassSmoother {
    pub fn new(bypassed: bool, ramp_ms: f64, sample_rate: f64) -> Self {
        let step = compute_ramp_step(ramp_ms, sample_rate);
        Self {
            bypassed,
            wet_mix: if bypassed { 0.0 } else { 1.0 },
            step,
        }
    }

    pub fn set_ramp_ms(&mut self, ramp_ms: f64, sample_rate: f64) {
        self.step = compute_ramp_step(ramp_ms, sample_rate);
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn current_wet_mix(&self) -> f64 {
        self.wet_mix
    }

    pub fn reset(&mut self) {
        self.wet_mix = if self.bypassed { 0.0 } else { 1.0 };
    }

    pub fn next_wet_mix(&mut self) -> f64 {
        let target = if self.bypassed { 0.0 } else { 1.0 };
        if self.step >= 1.0 {
            self.wet_mix = target;
        } else if self.wet_mix < target {
            self.wet_mix = (self.wet_mix + self.step).min(target);
        } else if self.wet_mix > target {
            self.wet_mix = (self.wet_mix - self.step).max(target);
        }
        self.wet_mix
    }
}

fn compute_ramp_step(ramp_ms: f64, sample_rate: f64) -> f64 {
    let samples = ramp_ms * 0.001 * sample_rate;
    if samples <= 1.0 { 1.0 } else { 1.0 / samples }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqConfig {
    pub crossover: CrossoverNetworkConfig,
    pub bands: [DynamicBandConfig; MAX_BANDS],
    pub bypassed: bool,
    pub bypass_ramp_ms: f64,
}

impl DynamicEqConfig {
    pub fn new(crossover: CrossoverNetworkConfig) -> Self {
        Self {
            crossover,
            bands: [DynamicBandConfig::neutral(); MAX_BANDS],
            bypassed: false,
            bypass_ramp_ms: 10.0,
        }
    }

    pub fn validate(&self) -> Result<(), DynamicEqError> {
        self.crossover.validate()?;
        for idx in 0..self.crossover.band_count {
            self.bands[idx].validate()?;
        }
        if !self.bypass_ramp_ms.is_finite()
            || self.bypass_ramp_ms < MIN_BYPASS_RAMP_MS
            || self.bypass_ramp_ms > MAX_BYPASS_RAMP_MS
        {
            return Err(DynamicEqError::InvalidBypassRampMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameOutput {
    pub output: f64,
    pub band_outputs: [f64; MAX_BANDS],
    pub band_gain_db: [f64; MAX_BANDS],
    pub band_envelope_db: [f64; MAX_BANDS],
    pub active_bands: usize,
    pub bypass_wet_mix: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrameOutput {
    pub left: f64,
    pub right: f64,
    pub band_gain_db: [f64; MAX_BANDS],
    pub band_envelope_db: [f64; MAX_BANDS],
    pub active_bands: usize,
    pub bypass_wet_mix: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicEqCrossoverProcessor {
    config: DynamicEqConfig,
    crossover_left: CrossoverNetwork,
    crossover_right: CrossoverNetwork,
    crossover_sidechain: CrossoverNetwork,
    detectors: [EnvelopeDetector; MAX_BANDS],
    smoothed_gain_linear: [f64; MAX_BANDS],
    gain_smooth_coeff: f64,
    bypass_smoother: BypassSmoother,
}

impl DynamicEqCrossoverProcessor {
    pub fn new(config: DynamicEqConfig) -> Result<Self, DynamicEqError> {
        config.validate()?;
        let crossover_left = CrossoverNetwork::new(config.crossover)?;
        let crossover_right = CrossoverNetwork::new(config.crossover)?;
        let crossover_sidechain = CrossoverNetwork::new(config.crossover)?;
        let sr = config.crossover.sample_rate;
        let mut detectors =
            [EnvelopeDetector::new(DetectionMode::Peak, 10.0, 80.0, 20.0, sr); MAX_BANDS];
        let mut smoothed_gain_linear = [1.0; MAX_BANDS];
        for idx in 0..config.crossover.band_count {
            let b = config.bands[idx];
            detectors[idx] = EnvelopeDetector::new(
                b.detection_mode,
                b.attack_ms,
                b.release_ms,
                b.rms_window_ms,
                sr,
            );
            smoothed_gain_linear[idx] = if b.enabled {
                db_to_linear(b.static_gain_db)
            } else {
                1.0
            };
        }
        let gain_smooth_coeff = time_ms_to_coeff(GAIN_SMOOTH_MS, sr);
        let bypass_smoother = BypassSmoother::new(config.bypassed, config.bypass_ramp_ms, sr);
        Ok(Self {
            config,
            crossover_left,
            crossover_right,
            crossover_sidechain,
            detectors,
            smoothed_gain_linear,
            gain_smooth_coeff,
            bypass_smoother,
        })
    }

    pub fn config(&self) -> DynamicEqConfig {
        self.config
    }

    pub fn crossover_network(&self) -> &CrossoverNetwork {
        &self.crossover_left
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
        self.bypass_smoother.set_bypassed(bypassed);
    }

    pub fn set_bypass_ramp_ms(&mut self, ramp_ms: f64) -> Result<(), DynamicEqError> {
        if !ramp_ms.is_finite() || ramp_ms < MIN_BYPASS_RAMP_MS || ramp_ms > MAX_BYPASS_RAMP_MS {
            return Err(DynamicEqError::InvalidBypassRampMs);
        }
        self.config.bypass_ramp_ms = ramp_ms;
        self.bypass_smoother
            .set_ramp_ms(ramp_ms, self.config.crossover.sample_rate);
        Ok(())
    }

    pub fn update_band_config(
        &mut self,
        band_index: usize,
        band_config: DynamicBandConfig,
    ) -> Result<(), DynamicEqError> {
        if band_index >= self.config.crossover.band_count {
            return Err(DynamicEqError::BandIndexOutOfRange);
        }
        band_config.validate()?;
        self.config.bands[band_index] = band_config;
        self.detectors[band_index].update_params(
            band_config.detection_mode,
            band_config.attack_ms,
            band_config.release_ms,
            band_config.rms_window_ms,
            self.config.crossover.sample_rate,
        );
        Ok(())
    }

    pub fn reset(&mut self) {
        self.crossover_left.reset();
        self.crossover_right.reset();
        self.crossover_sidechain.reset();
        for idx in 0..MAX_BANDS {
            self.detectors[idx].reset();
            let b = self.config.bands[idx];
            self.smoothed_gain_linear[idx] = if idx < self.config.crossover.band_count && b.enabled
            {
                db_to_linear(b.static_gain_db)
            } else {
                1.0
            };
        }
        self.bypass_smoother.reset();
    }

    pub fn process_frame(&mut self, input: f64) -> Result<FrameOutput, DynamicEqError> {
        self.process_frame_with_sidechain(input, None)
    }

    pub fn process_frame_with_sidechain(
        &mut self,
        input: f64,
        sidechain: Option<f64>,
    ) -> Result<FrameOutput, DynamicEqError> {
        if !input.is_finite() {
            return Err(DynamicEqError::NonFiniteSample);
        }
        if let Some(sc) = sidechain {
            if !sc.is_finite() {
                return Err(DynamicEqError::NonFiniteSample);
            }
        }
        let active_bands = self.config.crossover.band_count;
        let audio_bands = self.crossover_left.split_sample(input);
        let key_bands = match sidechain {
            Some(sc) => self.crossover_sidechain.split_sample(sc),
            None => audio_bands,
        };
        let mut band_outputs = [0.0; MAX_BANDS];
        let mut band_gain_db = [0.0; MAX_BANDS];
        let mut band_envelope_db = [FLOOR_DB; MAX_BANDS];
        let mut wet_sum = 0.0;
        for idx in 0..active_bands {
            let env_lin = self.detectors[idx].process(key_bands[idx]);
            let env_db = linear_to_db(env_lin);
            band_envelope_db[idx] = env_db;
            let band_cfg = self.config.bands[idx];
            let target_gain_db = if band_cfg.enabled {
                band_cfg.static_gain_db + band_cfg.compute_dynamic_gain_db(env_db)
            } else {
                0.0
            };
            let target_gain_lin = db_to_linear(target_gain_db);
            let smooth = self.gain_smooth_coeff * self.smoothed_gain_linear[idx]
                + (1.0 - self.gain_smooth_coeff) * target_gain_lin;
            self.smoothed_gain_linear[idx] = smooth;
            band_gain_db[idx] = linear_to_db(smooth);
            let processed = audio_bands[idx] * smooth;
            band_outputs[idx] = processed;
            wet_sum += processed;
        }
        let wet_mix = self.bypass_smoother.next_wet_mix();
        let output = input * (1.0 - wet_mix) + wet_sum * wet_mix;
        Ok(FrameOutput {
            output,
            band_outputs,
            band_gain_db,
            band_envelope_db,
            active_bands,
            bypass_wet_mix: wet_mix,
        })
    }

    pub fn process_stereo_frame(
        &mut self,
        left: f64,
        right: f64,
    ) -> Result<StereoFrameOutput, DynamicEqError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(DynamicEqError::NonFiniteSample);
        }
        let active_bands = self.config.crossover.band_count;
        let left_bands = self.crossover_left.split_sample(left);
        let right_bands = self.crossover_right.split_sample(right);
        let mut band_gain_db = [0.0; MAX_BANDS];
        let mut band_envelope_db = [FLOOR_DB; MAX_BANDS];
        let mut wet_left = 0.0;
        let mut wet_right = 0.0;
        for idx in 0..active_bands {
            let linked_key = abs_f64(left_bands[idx]).max(abs_f64(right_bands[idx]));
            let env_lin = self.detectors[idx].process(linked_key);
            let env_db = linear_to_db(env_lin);
            band_envelope_db[idx] = env_db;
            let band_cfg = self.config.bands[idx];
            let target_gain_db = if band_cfg.enabled {
                band_cfg.static_gain_db + band_cfg.compute_dynamic_gain_db(env_db)
            } else {
                0.0
            };
            let target_gain_lin = db_to_linear(target_gain_db);
            let smooth = self.gain_smooth_coeff * self.smoothed_gain_linear[idx]
                + (1.0 - self.gain_smooth_coeff) * target_gain_lin;
            self.smoothed_gain_linear[idx] = smooth;
            band_gain_db[idx] = linear_to_db(smooth);
            wet_left += left_bands[idx] * smooth;
            wet_right += right_bands[idx] * smooth;
        }
        let wet_mix = self.bypass_smoother.next_wet_mix();
        let dry_mix = 1.0 - wet_mix;
        Ok(StereoFrameOutput {
            left: left * dry_mix + wet_left * wet_mix,
            right: right * dry_mix + wet_right * wet_mix,
            band_gain_db,
            band_envelope_db,
            active_bands,
            bypass_wet_mix: wet_mix,
        })
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), DynamicEqError> {
        if input.is_empty() {
            return Err(DynamicEqError::EmptyBuffer);
        }
        if input.len() != output.len() {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        for (idx, &sample) in input.iter().enumerate() {
            let frame = self.process_frame(sample)?;
            output[idx] = frame.output;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), DynamicEqError> {
        if left_in.is_empty() {
            return Err(DynamicEqError::EmptyBuffer);
        }
        let len = left_in.len();
        if right_in.len() != len || left_out.len() != len || right_out.len() != len {
            return Err(DynamicEqError::BufferLengthMismatch);
        }
        for idx in 0..len {
            let frame = self.process_stereo_frame(left_in[idx], right_in[idx])?;
            left_out[idx] = frame.left;
            right_out[idx] = frame.right;
        }
        Ok(())
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * 0.05 * LN_10)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clamped = abs_f64(linear);
    if clamped <= MIN_LINEAR_LEVEL {
        FLOOR_DB
    } else {
        20.0 * ln_f64(clamped) / LN_10
    }
}

fn validate_sample_rate(sample_rate: f64) -> Result<(), DynamicEqError> {
    if !sample_rate.is_finite()
        || sample_rate < MIN_SAMPLE_RATE_HZ
        || sample_rate > MAX_SAMPLE_RATE_HZ
    {
        return Err(DynamicEqError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_frequency(freq_hz: f64, sample_rate: f64) -> Result<(), DynamicEqError> {
    let max_hz = sample_rate * MAX_NYQUIST_RATIO;
    if !freq_hz.is_finite() || freq_hz < MIN_CROSSOVER_HZ || freq_hz > max_hz {
        return Err(DynamicEqError::InvalidCrossoverFrequency);
    }
    Ok(())
}

fn time_ms_to_coeff(time_ms: f64, sample_rate: f64) -> f64 {
    let samples = time_ms * 0.001 * sample_rate;
    if samples <= 1.0e-9 {
        0.0
    } else {
        exp_f64(-1.0 / samples)
    }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn complex_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if !x.is_finite() {
        return x;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = if exp >= 0 { exp / 2 } else { (exp - 1) / 2 };
    let mantissa = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    let mut y = (0.5 + 0.5 * mantissa) * pow2_i64(half_exp);
    if (exp & 1) != 0 {
        y *= 1.414_213_562_373_095_1;
    }
    for _ in 0..7 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn pow2_i64(exp: i64) -> f64 {
    let clamped = exp.clamp(-1022, 1023);
    let biased = (clamped + 1023) as u64;
    f64::from_bits(biased << 52)
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let two_pi = 2.0 * PI;
    let k = floor_f64(x / two_pi);
    let mut r = x - k * two_pi;
    if r < 0.0 {
        r += two_pi;
    }
    let quadrant = floor_f64(r / FRAC_PI_2) as i32;
    let t = r - (quadrant as f64) * FRAC_PI_2;
    let (s, c) = sin_cos_quadrant(t);
    match quadrant & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn sin_cos_quadrant(t: f64) -> (f64, f64) {
    let t2 = t * t;
    let mut sin_sum = t;
    let mut sin_term = t;
    let mut cos_sum = 1.0;
    let mut cos_term = 1.0;
    for n in 1..=9 {
        let k = (2 * n) as f64;
        cos_term = -cos_term * t2 / ((k - 1.0) * k);
        cos_sum += cos_term;
        sin_term = -sin_term * t2 / (k * (k + 1.0));
        sin_sum += sin_term;
    }
    (sin_sum, cos_sum)
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if x < f { f - 1.0 } else { f }
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let k = floor_f64(x / LN_2 + 0.5) as i64;
    let r = x - (k as f64) * LN_2;
    let mut sum = 1.0;
    let mut term = 1.0;
    for n in 1..=16 {
        term *= r / (n as f64);
        sum += term;
    }
    sum * pow2_i64(k)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return FLOOR_DB;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52));
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        exp += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = 0.0;
    for n in 0..12 {
        sum += term / ((2 * n + 1) as f64);
        term *= y2;
    }
    2.0 * sum + (exp as f64) * LN_2
}

#[cfg(test)]
mod tests;
