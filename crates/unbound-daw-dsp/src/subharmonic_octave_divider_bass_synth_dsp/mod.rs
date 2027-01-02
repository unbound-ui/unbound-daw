#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const QUARTER_PI: f64 = core::f64::consts::FRAC_PI_4;
const LN2: f64 = core::f64::consts::LN_2;
const LN10: f64 = core::f64::consts::LN_10;
const SQRT2: f64 = core::f64::consts::SQRT_2;
const INV_SQRT2: f64 = core::f64::consts::FRAC_1_SQRT_2;

const DENORMAL_FLOOR: f64 = 1.0e-24;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DETECT_HZ: f64 = 25.0;
const MAX_DETECT_HZ: f64 = 500.0;
const MIN_SUBSONIC_HZ: f64 = 10.0;
const MAX_SUBSONIC_HZ: f64 = 80.0;
const MIN_SUB_LP_HZ: f64 = 40.0;
const MAX_SUB_LP_HZ: f64 = 400.0;
const MIN_PLL_BW_HZ: f64 = 1.0;
const MAX_PLL_BW_HZ: f64 = 40.0;
const MIN_PHASE_DEG: f64 = -180.0;
const MAX_PHASE_DEG: f64 = 180.0;
const MIN_ATTACK_MS: f64 = 0.5;
const MAX_ATTACK_MS: f64 = 250.0;
const MIN_RELEASE_MS: f64 = 5.0;
const MAX_RELEASE_MS: f64 = 2_000.0;
const MIN_GATE_DB: f64 = -96.0;
const MAX_GATE_DB: f64 = 0.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;
const MAX_MIX_GAIN: f64 = 4.0;
const MAX_DRIVE: f64 = 1.0;
const SOFT_CLIP_THRESHOLD: f64 = 0.95;
const SOFT_CLIP_CEILING: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubharmonicDividerError {
    InvalidSampleRate,
    InvalidDetectBand,
    InvalidSubsonicHighpass,
    InvalidSubLowpass,
    InvalidPllBandwidth,
    InvalidPhaseOffset,
    InvalidEnvelopeTime,
    InvalidGateThreshold,
    InvalidMixGain,
    InvalidDrive,
    InvalidOutputTrim,
    BufferLengthMismatch,
    NonFiniteInput,
}

impl SubharmonicDividerError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000 至 384000 赫兹之间的有限数值",
            Self::InvalidDetectBand => "基频检测频带无效，需满足下限小于上限且低于奈奎斯特频率",
            Self::InvalidSubsonicHighpass => "次声保护高通截止频率无效，必须位于有效低频范围内",
            Self::InvalidSubLowpass => "次谐波低通截止频率无效，必须高于次声高通且低于奈奎斯特频率",
            Self::InvalidPllBandwidth => "锁相环带宽无效，必须位于 1 至 40 赫兹之间",
            Self::InvalidPhaseOffset => "相位偏移无效，必须位于负 180 度至正 180 度之间",
            Self::InvalidEnvelopeTime => "包络起音或释音时间无效，必须为规定范围内的有限数值",
            Self::InvalidGateThreshold => "噪声门阈值无效，必须位于负 96 分贝至 0 分贝之间",
            Self::InvalidMixGain => "干湿混合增益无效，必须位于 0 至 4 之间",
            Self::InvalidDrive => "模拟饱和驱动度无效，必须位于 0 至 1 之间",
            Self::InvalidOutputTrim => "输出微调增益无效，必须位于负 24 分贝至正 12 分贝之间",
            Self::BufferLengthMismatch => "音频缓冲区长度不一致，无法执行块处理",
            Self::NonFiniteInput => "检测到非有限音频输入样本，严格模式已拒绝处理",
        }
    }
}

impl fmt::Display for SubharmonicDividerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubharmonicWaveform {
    PureSine,
    WarmTriangle,
    AnalogPulse,
}

impl SubharmonicWaveform {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PureSine => "纯净正弦波",
            Self::WarmTriangle => "温暖三角波",
            Self::AnalogPulse => "模拟软脉冲",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseLockState {
    Unlocked,
    Acquiring,
    Locked,
}

impl PhaseLockState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::Acquiring => "捕获中",
            Self::Locked => "已锁定",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubharmonicDividerConfig {
    pub sample_rate_hz: f64,
    pub detect_low_hz: f64,
    pub detect_high_hz: f64,
    pub subsonic_hp_hz: f64,
    pub sub_lowpass_hz: f64,
    pub pll_bandwidth_hz: f64,
    pub phase_offset_deg: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub gate_threshold_db: f64,
    pub dry_gain: f64,
    pub sub1_gain: f64,
    pub sub2_gain: f64,
    pub drive: f64,
    pub output_trim_db: f64,
    pub waveform: SubharmonicWaveform,
    pub strict_finite_input: bool,
    pub bypass: bool,
}

impl Default for SubharmonicDividerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            detect_low_hz: 45.0,
            detect_high_hz: 220.0,
            subsonic_hp_hz: 24.0,
            sub_lowpass_hz: 120.0,
            pll_bandwidth_hz: 10.0,
            phase_offset_deg: 0.0,
            attack_ms: 4.0,
            release_ms: 85.0,
            gate_threshold_db: -54.0,
            dry_gain: 1.0,
            sub1_gain: 0.55,
            sub2_gain: 0.15,
            drive: 0.2,
            output_trim_db: 0.0,
            waveform: SubharmonicWaveform::PureSine,
            strict_finite_input: false,
            bypass: false,
        }
    }
}

impl SubharmonicDividerConfig {
    pub fn preset_kick_punch(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            detect_low_hz: 55.0,
            detect_high_hz: 180.0,
            subsonic_hp_hz: 28.0,
            sub_lowpass_hz: 105.0,
            pll_bandwidth_hz: 14.0,
            phase_offset_deg: 0.0,
            attack_ms: 1.5,
            release_ms: 55.0,
            gate_threshold_db: -42.0,
            dry_gain: 1.0,
            sub1_gain: 0.65,
            sub2_gain: 0.0,
            drive: 0.25,
            output_trim_db: -1.0,
            waveform: SubharmonicWaveform::PureSine,
            strict_finite_input: false,
            bypass: false,
        }
    }

    pub fn preset_bass_foundation(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            detect_low_hz: 50.0,
            detect_high_hz: 240.0,
            subsonic_hp_hz: 25.0,
            sub_lowpass_hz: 135.0,
            pll_bandwidth_hz: 9.0,
            phase_offset_deg: 0.0,
            attack_ms: 5.0,
            release_ms: 110.0,
            gate_threshold_db: -52.0,
            dry_gain: 0.95,
            sub1_gain: 0.6,
            sub2_gain: 0.12,
            drive: 0.35,
            output_trim_db: 0.0,
            waveform: SubharmonicWaveform::WarmTriangle,
            strict_finite_input: false,
            bypass: false,
        }
    }

    pub fn preset_cinematic_sub(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            detect_low_hz: 40.0,
            detect_high_hz: 190.0,
            subsonic_hp_hz: 18.0,
            sub_lowpass_hz: 95.0,
            pll_bandwidth_hz: 6.0,
            phase_offset_deg: 0.0,
            attack_ms: 12.0,
            release_ms: 220.0,
            gate_threshold_db: -60.0,
            dry_gain: 0.85,
            sub1_gain: 0.7,
            sub2_gain: 0.4,
            drive: 0.15,
            output_trim_db: -1.5,
            waveform: SubharmonicWaveform::AnalogPulse,
            strict_finite_input: false,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), SubharmonicDividerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SubharmonicDividerError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.45;
        if !self.detect_low_hz.is_finite()
            || !self.detect_high_hz.is_finite()
            || self.detect_low_hz < MIN_DETECT_HZ
            || self.detect_high_hz > MAX_DETECT_HZ
            || self.detect_low_hz >= self.detect_high_hz
            || self.detect_high_hz >= nyquist
        {
            return Err(SubharmonicDividerError::InvalidDetectBand);
        }
        if !self.subsonic_hp_hz.is_finite()
            || self.subsonic_hp_hz < MIN_SUBSONIC_HZ
            || self.subsonic_hp_hz > MAX_SUBSONIC_HZ
            || self.subsonic_hp_hz >= nyquist
        {
            return Err(SubharmonicDividerError::InvalidSubsonicHighpass);
        }
        if !self.sub_lowpass_hz.is_finite()
            || self.sub_lowpass_hz < MIN_SUB_LP_HZ
            || self.sub_lowpass_hz > MAX_SUB_LP_HZ
            || self.sub_lowpass_hz <= self.subsonic_hp_hz
            || self.sub_lowpass_hz >= nyquist
        {
            return Err(SubharmonicDividerError::InvalidSubLowpass);
        }
        if !self.pll_bandwidth_hz.is_finite()
            || self.pll_bandwidth_hz < MIN_PLL_BW_HZ
            || self.pll_bandwidth_hz > MAX_PLL_BW_HZ
        {
            return Err(SubharmonicDividerError::InvalidPllBandwidth);
        }
        if !self.phase_offset_deg.is_finite()
            || self.phase_offset_deg < MIN_PHASE_DEG
            || self.phase_offset_deg > MAX_PHASE_DEG
        {
            return Err(SubharmonicDividerError::InvalidPhaseOffset);
        }
        if !self.attack_ms.is_finite()
            || !self.release_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(SubharmonicDividerError::InvalidEnvelopeTime);
        }
        if !self.gate_threshold_db.is_finite()
            || self.gate_threshold_db < MIN_GATE_DB
            || self.gate_threshold_db > MAX_GATE_DB
        {
            return Err(SubharmonicDividerError::InvalidGateThreshold);
        }
        if !self.dry_gain.is_finite()
            || !self.sub1_gain.is_finite()
            || !self.sub2_gain.is_finite()
            || self.dry_gain < 0.0
            || self.dry_gain > MAX_MIX_GAIN
            || self.sub1_gain < 0.0
            || self.sub1_gain > MAX_MIX_GAIN
            || self.sub2_gain < 0.0
            || self.sub2_gain > MAX_MIX_GAIN
        {
            return Err(SubharmonicDividerError::InvalidMixGain);
        }
        if !self.drive.is_finite() || self.drive < 0.0 || self.drive > MAX_DRIVE {
            return Err(SubharmonicDividerError::InvalidDrive);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(SubharmonicDividerError::InvalidOutputTrim);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SubharmonicTelemetry {
    pub detected_fundamental_hz: f64,
    pub sub1_frequency_hz: f64,
    pub sub2_frequency_hz: f64,
    pub envelope_level: f64,
    pub envelope_db: f64,
    pub gate_openness: f64,
    pub lock_state: PhaseLockState,
    pub lock_confidence: f64,
    pub phase_error_rad: f64,
    pub sub_dry_correlation: f64,
    pub output_peak: f64,
    pub sanitized_non_finite_count: u64,
    pub processed_samples: u64,
}

impl Default for SubharmonicTelemetry {
    fn default() -> Self {
        Self {
            detected_fundamental_hz: 0.0,
            sub1_frequency_hz: 0.0,
            sub2_frequency_hz: 0.0,
            envelope_level: 0.0,
            envelope_db: MIN_GATE_DB,
            gate_openness: 0.0,
            lock_state: PhaseLockState::Unlocked,
            lock_confidence: 0.0,
            phase_error_rad: 0.0,
            sub_dry_correlation: 0.0,
            output_peak: 0.0,
            sanitized_non_finite_count: 0,
            processed_samples: 0,
        }
    }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn flush_denormal(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_sample(x: f64) -> (f64, bool) {
    if !x.is_finite() {
        (0.0, true)
    } else if abs_f64(x) < DENORMAL_FLOOR {
        (0.0, false)
    } else {
        (x, false)
    }
}

fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) >= 4_503_599_627_370_496.0 {
        return x;
    }
    let truncated = (x as i64) as f64;
    if x < truncated {
        truncated - 1.0
    } else {
        truncated
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(approx_bits);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { f64::MAX };
    }
    if x > 709.0 {
        return f64::MAX;
    }
    if x < -709.0 {
        return 0.0;
    }
    let k_float = floor_f64(x / LN2 + 0.5);
    let k = k_float as i32;
    let r = x - k_float * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let exp_bits = ((k + 1023) as u64) << 52;
    let scale = f64::from_bits(exp_bits);
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -709.0;
    }
    let bits = x.to_bits();
    let mut exponent = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mantissa_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mantissa_bits);
    if m > SQRT2 {
        m *= 0.5;
        exponent += 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut k = 3;
    while k <= 19 {
        term *= y2;
        sum += term / (k as f64);
        k += 2;
    }
    2.0 * sum + (exponent as f64) * LN2
}

fn sin_cos_f64(rad: f64) -> (f64, f64) {
    if !rad.is_finite() {
        return (0.0, 1.0);
    }
    let wrapped = rad - floor_f64(rad / TAU) * TAU;
    let octant = floor_f64((wrapped + QUARTER_PI) / HALF_PI) as i32;
    let r = wrapped - (octant as f64) * HALF_PI;
    let r2 = r * r;
    let s = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    let c = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0 + r2 * (-1.0 / 720.0 + r2 * (1.0 / 40_320.0 - r2 / 3_628_800.0))));
    match octant & 3 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { -1.0 } else { 1.0 };
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN10 / 20.0))
}

fn linear_to_db(lin: f64) -> f64 {
    if lin <= 1.0e-12 {
        return MIN_GATE_DB;
    }
    let db = 20.0 * ln_f64(lin) / LN10;
    clamp_f64(db, MIN_GATE_DB, 24.0)
}

fn wrap_phase_pi(rad: f64) -> f64 {
    let w = rad - floor_f64((rad + PI) / TAU) * TAU;
    if w >= PI {
        w - TAU
    } else if w < -PI {
        w + TAU
    } else {
        w
    }
}

fn wrap_phase_tau(rad: f64) -> f64 {
    let w = rad - floor_f64(rad / TAU) * TAU;
    if w >= TAU {
        w - TAU
    } else if w < 0.0 {
        w + TAU
    } else {
        w
    }
}

fn time_constant_coeff(ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = ms * 0.001 * sample_rate_hz;
    if samples <= 1.0 {
        1.0
    } else {
        1.0 - exp_f64(-1.0 / samples)
    }
}

fn soft_limit(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax <= SOFT_CLIP_THRESHOLD {
        return x;
    }
    let excess = ax - SOFT_CLIP_THRESHOLD;
    let span = SOFT_CLIP_CEILING - SOFT_CLIP_THRESHOLD;
    let shaped = SOFT_CLIP_THRESHOLD + span * tanh_f64(excess / span);
    if x < 0.0 { -shaped } else { shaped }
}

#[derive(Debug, Clone, Copy)]
struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    fn new() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_lowpass(&mut self, sample_rate_hz: f64, cutoff_hz: f64, q: f64) {
        let omega = TAU * clamp_f64(cutoff_hz, 5.0, sample_rate_hz * 0.45) / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_minus_cos = 1.0 - cos_w;
        self.b0 = (one_minus_cos * 0.5) * inv_a0;
        self.b1 = one_minus_cos * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_highpass(&mut self, sample_rate_hz: f64, cutoff_hz: f64, q: f64) {
        let omega = TAU * clamp_f64(cutoff_hz, 5.0, sample_rate_hz * 0.45) / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_plus_cos = 1.0 + cos_w;
        self.b0 = (one_plus_cos * 0.5) * inv_a0;
        self.b1 = -one_plus_cos * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        flush_denormal(y)
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    r: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let mut blocker = Self {
            r: 0.999,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        blocker.configure(sample_rate_hz);
        blocker
    }

    fn configure(&mut self, sample_rate_hz: f64) {
        let cutoff = 5.0;
        self.r = exp_f64(-TAU * cutoff / sample_rate_hz);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(x - self.prev_in + self.r * self.prev_out);
        self.prev_in = x;
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: time_constant_coeff(ms, sample_rate_hz),
        }
    }

    fn set_target(&mut self, target: f64, ms: f64, sample_rate_hz: f64) {
        self.target = target;
        self.coeff = time_constant_coeff(ms, sample_rate_hz);
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current = flush_denormal(self.current + self.coeff * (self.target - self.current));
        self.current
    }
}

#[derive(Debug, Clone)]
pub struct SubharmonicOctaveDividerDsp {
    config: SubharmonicDividerConfig,
    dc_blocker: DcBlocker,
    detect_hp_a: BiquadFilter,
    detect_hp_b: BiquadFilter,
    detect_lp_a: BiquadFilter,
    detect_lp_b: BiquadFilter,
    sub_lp_a: BiquadFilter,
    sub_lp_b: BiquadFilter,
    subsonic_hp_a: BiquadFilter,
    subsonic_hp_b: BiquadFilter,
    dry_smoother: OnePoleSmoother,
    sub1_smoother: OnePoleSmoother,
    sub2_smoother: OnePoleSmoother,
    trim_smoother: OnePoleSmoother,
    attack_coeff: f64,
    release_coeff: f64,
    gate_attack_coeff: f64,
    gate_release_coeff: f64,
    gate_open_threshold: f64,
    gate_close_threshold: f64,
    phase_offset_rad: f64,
    min_period_samples: f64,
    max_period_samples: f64,
    pll_alpha: f64,
    pll_beta: f64,
    envelope_level: f64,
    gate_active: bool,
    gate_openness: f64,
    prev_band_sample: f64,
    samples_since_zc: f64,
    valid_zc_streak: u32,
    flip_flop_sub1: bool,
    flip_flop_sub2: bool,
    detected_fundamental_hz: f64,
    nco_phase_sub1: f64,
    nco_phase_sub2: f64,
    nco_freq_sub1: f64,
    nco_freq_sub2: f64,
    phase_error_rad: f64,
    lock_confidence: f64,
    lock_state: PhaseLockState,
    corr_xy: f64,
    corr_xx: f64,
    corr_yy: f64,
    corr_coeff: f64,
    output_peak: f64,
    sanitized_non_finite_count: u64,
    processed_samples: u64,
}

impl SubharmonicOctaveDividerDsp {
    pub fn new(config: SubharmonicDividerConfig) -> Result<Self, SubharmonicDividerError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let default_fund = sqrt_f64(config.detect_low_hz * config.detect_high_hz);
        let mut dsp = Self {
            config,
            dc_blocker: DcBlocker::new(sr),
            detect_hp_a: BiquadFilter::new(),
            detect_hp_b: BiquadFilter::new(),
            detect_lp_a: BiquadFilter::new(),
            detect_lp_b: BiquadFilter::new(),
            sub_lp_a: BiquadFilter::new(),
            sub_lp_b: BiquadFilter::new(),
            subsonic_hp_a: BiquadFilter::new(),
            subsonic_hp_b: BiquadFilter::new(),
            dry_smoother: OnePoleSmoother::new(config.dry_gain, 8.0, sr),
            sub1_smoother: OnePoleSmoother::new(config.sub1_gain, 8.0, sr),
            sub2_smoother: OnePoleSmoother::new(config.sub2_gain, 8.0, sr),
            trim_smoother: OnePoleSmoother::new(db_to_linear(config.output_trim_db), 8.0, sr),
            attack_coeff: 0.0,
            release_coeff: 0.0,
            gate_attack_coeff: 0.0,
            gate_release_coeff: 0.0,
            gate_open_threshold: 0.0,
            gate_close_threshold: 0.0,
            phase_offset_rad: 0.0,
            min_period_samples: 0.0,
            max_period_samples: 0.0,
            pll_alpha: 0.0,
            pll_beta: 0.0,
            envelope_level: 0.0,
            gate_active: false,
            gate_openness: 0.0,
            prev_band_sample: 0.0,
            samples_since_zc: 0.0,
            valid_zc_streak: 0,
            flip_flop_sub1: false,
            flip_flop_sub2: false,
            detected_fundamental_hz: default_fund,
            nco_phase_sub1: 0.0,
            nco_phase_sub2: 0.0,
            nco_freq_sub1: default_fund * 0.5,
            nco_freq_sub2: default_fund * 0.25,
            phase_error_rad: 0.0,
            lock_confidence: 0.0,
            lock_state: PhaseLockState::Unlocked,
            corr_xy: 0.0,
            corr_xx: 0.0,
            corr_yy: 0.0,
            corr_coeff: 0.0,
            output_peak: 0.0,
            sanitized_non_finite_count: 0,
            processed_samples: 0,
        };
        dsp.recompute_coefficients();
        Ok(dsp)
    }

    pub fn config(&self) -> SubharmonicDividerConfig {
        self.config
    }

    pub fn update_config(
        &mut self,
        config: SubharmonicDividerConfig,
    ) -> Result<(), SubharmonicDividerError> {
        config.validate()?;
        let rate_changed = abs_f64(self.config.sample_rate_hz - config.sample_rate_hz) > 1.0e-6;
        self.config = config;
        self.recompute_coefficients();
        if rate_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.dc_blocker.reset();
        self.detect_hp_a.reset();
        self.detect_hp_b.reset();
        self.detect_lp_a.reset();
        self.detect_lp_b.reset();
        self.sub_lp_a.reset();
        self.sub_lp_b.reset();
        self.subsonic_hp_a.reset();
        self.subsonic_hp_b.reset();
        self.dry_smoother.snap(self.config.dry_gain);
        self.sub1_smoother.snap(self.config.sub1_gain);
        self.sub2_smoother.snap(self.config.sub2_gain);
        self.trim_smoother
            .snap(db_to_linear(self.config.output_trim_db));
        let default_fund = sqrt_f64(self.config.detect_low_hz * self.config.detect_high_hz);
        self.envelope_level = 0.0;
        self.gate_active = false;
        self.gate_openness = 0.0;
        self.prev_band_sample = 0.0;
        self.samples_since_zc = 0.0;
        self.valid_zc_streak = 0;
        self.flip_flop_sub1 = false;
        self.flip_flop_sub2 = false;
        self.detected_fundamental_hz = default_fund;
        self.nco_phase_sub1 = 0.0;
        self.nco_phase_sub2 = 0.0;
        self.nco_freq_sub1 = default_fund * 0.5;
        self.nco_freq_sub2 = default_fund * 0.25;
        self.phase_error_rad = 0.0;
        self.lock_confidence = 0.0;
        self.lock_state = PhaseLockState::Unlocked;
        self.corr_xy = 0.0;
        self.corr_xx = 0.0;
        self.corr_yy = 0.0;
        self.output_peak = 0.0;
        self.sanitized_non_finite_count = 0;
        self.processed_samples = 0;
    }

    pub fn is_locked(&self) -> bool {
        self.lock_state == PhaseLockState::Locked
    }

    pub fn telemetry(&self) -> SubharmonicTelemetry {
        let denom = sqrt_f64(self.corr_xx * self.corr_yy);
        let correlation = if denom > 1.0e-12 {
            clamp_f64(self.corr_xy / denom, -1.0, 1.0)
        } else {
            0.0
        };
        SubharmonicTelemetry {
            detected_fundamental_hz: if self.lock_state == PhaseLockState::Unlocked {
                0.0
            } else {
                self.detected_fundamental_hz
            },
            sub1_frequency_hz: if self.lock_state == PhaseLockState::Unlocked {
                0.0
            } else {
                self.nco_freq_sub1
            },
            sub2_frequency_hz: if self.lock_state == PhaseLockState::Unlocked {
                0.0
            } else {
                self.nco_freq_sub2
            },
            envelope_level: self.envelope_level,
            envelope_db: linear_to_db(self.envelope_level),
            gate_openness: self.gate_openness,
            lock_state: self.lock_state,
            lock_confidence: self.lock_confidence,
            phase_error_rad: self.phase_error_rad,
            sub_dry_correlation: correlation,
            output_peak: self.output_peak,
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            processed_samples: self.processed_samples,
        }
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz;
        self.dc_blocker.configure(sr);
        self.detect_hp_a
            .set_highpass(sr, self.config.detect_low_hz, INV_SQRT2);
        self.detect_hp_b
            .set_highpass(sr, self.config.detect_low_hz, INV_SQRT2);
        self.detect_lp_a
            .set_lowpass(sr, self.config.detect_high_hz, INV_SQRT2);
        self.detect_lp_b
            .set_lowpass(sr, self.config.detect_high_hz, INV_SQRT2);
        self.sub_lp_a
            .set_lowpass(sr, self.config.sub_lowpass_hz, INV_SQRT2);
        self.sub_lp_b
            .set_lowpass(sr, self.config.sub_lowpass_hz, INV_SQRT2);
        self.subsonic_hp_a
            .set_highpass(sr, self.config.subsonic_hp_hz, INV_SQRT2);
        self.subsonic_hp_b
            .set_highpass(sr, self.config.subsonic_hp_hz, INV_SQRT2);

        self.dry_smoother.set_target(self.config.dry_gain, 8.0, sr);
        self.sub1_smoother
            .set_target(self.config.sub1_gain, 8.0, sr);
        self.sub2_smoother
            .set_target(self.config.sub2_gain, 8.0, sr);
        self.trim_smoother
            .set_target(db_to_linear(self.config.output_trim_db), 8.0, sr);

        self.attack_coeff = time_constant_coeff(self.config.attack_ms, sr);
        self.release_coeff = time_constant_coeff(self.config.release_ms, sr);
        self.gate_attack_coeff = time_constant_coeff(2.0, sr);
        self.gate_release_coeff = time_constant_coeff(35.0, sr);
        self.gate_open_threshold = db_to_linear(self.config.gate_threshold_db);
        self.gate_close_threshold = self.gate_open_threshold * INV_SQRT2;
        self.phase_offset_rad = self.config.phase_offset_deg * (PI / 180.0);

        self.min_period_samples = sr / (self.config.detect_high_hz * 1.15);
        self.max_period_samples = sr / (self.config.detect_low_hz * 0.85);

        let bw_norm = clamp_f64(self.config.pll_bandwidth_hz / 40.0, 0.025, 1.0);
        self.pll_alpha = clamp_f64(0.28 + 0.52 * bw_norm, 0.2, 0.85);
        self.pll_beta = clamp_f64(0.18 + 0.42 * bw_norm, 0.12, 0.65);
        self.corr_coeff = time_constant_coeff(60.0, sr);
    }

    fn synthesize_wave(&self, phase_rad: f64) -> f64 {
        let (s1, _) = sin_cos_f64(phase_rad);
        match self.config.waveform {
            SubharmonicWaveform::PureSine => s1,
            SubharmonicWaveform::WarmTriangle => {
                let (s3, _) = sin_cos_f64(phase_rad * 3.0);
                let (s5, _) = sin_cos_f64(phase_rad * 5.0);
                (s1 - (1.0 / 9.0) * s3 + (1.0 / 25.0) * s5) * 0.92
            }
            SubharmonicWaveform::AnalogPulse => {
                let norm = tanh_f64(2.2);
                tanh_f64(2.2 * s1) / norm
            }
        }
    }

    fn apply_warm_drive(&self, sample: f64) -> f64 {
        if self.config.drive <= 1.0e-6 {
            return sample;
        }
        let amount = 1.0 + self.config.drive * 2.8;
        let norm = tanh_f64(amount);
        tanh_f64(sample * amount) / norm
    }

    fn step_detector_and_synth(&mut self, mono_input: f64) -> (f64, f64) {
        let dc_clean = self.dc_blocker.process(mono_input);
        let hp1 = self.detect_hp_a.process(dc_clean);
        let hp2 = self.detect_hp_b.process(hp1);
        let lp1 = self.detect_lp_a.process(hp2);
        let band_sample = self.detect_lp_b.process(lp1);

        let rectified = abs_f64(band_sample) * HALF_PI;
        let env_coeff = if rectified > self.envelope_level {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.envelope_level =
            flush_denormal(self.envelope_level + env_coeff * (rectified - self.envelope_level));

        if !self.gate_active && self.envelope_level >= self.gate_open_threshold {
            self.gate_active = true;
        } else if self.gate_active && self.envelope_level < self.gate_close_threshold {
            self.gate_active = false;
        }
        let gate_target = if self.gate_active { 1.0 } else { 0.0 };
        let gate_coeff = if self.gate_active {
            self.gate_attack_coeff
        } else {
            self.gate_release_coeff
        };
        self.gate_openness =
            flush_denormal(self.gate_openness + gate_coeff * (gate_target - self.gate_openness));

        let sr = self.config.sample_rate_hz;
        self.nco_phase_sub1 = wrap_phase_tau(self.nco_phase_sub1 + TAU * self.nco_freq_sub1 / sr);
        self.nco_phase_sub2 = wrap_phase_tau(self.nco_phase_sub2 + TAU * self.nco_freq_sub2 / sr);
        self.samples_since_zc += 1.0;

        let rising_zc = self.prev_band_sample <= 0.0 && band_sample > 0.0;
        if rising_zc && self.gate_active {
            let delta = band_sample - self.prev_band_sample;
            let frac = if delta > 1.0e-12 {
                clamp_f64(-self.prev_band_sample / delta, 0.0, 1.0)
            } else {
                0.0
            };
            let measured_period = self.samples_since_zc - (1.0 - frac);
            self.samples_since_zc = 1.0 - frac;

            if measured_period >= self.min_period_samples
                && measured_period <= self.max_period_samples
            {
                let inst_fund = clamp_f64(
                    sr / measured_period,
                    self.config.detect_low_hz * 0.85,
                    self.config.detect_high_hz * 1.15,
                );
                let target_sub1_freq = inst_fund * 0.5;
                let target_sub2_freq = inst_fund * 0.25;

                self.flip_flop_sub1 = !self.flip_flop_sub1;
                if self.flip_flop_sub1 {
                    self.flip_flop_sub2 = !self.flip_flop_sub2;
                }

                let sub1_base_phase = if self.flip_flop_sub1 { 0.0 } else { PI };
                let sub1_target_phase =
                    wrap_phase_tau(sub1_base_phase + (1.0 - frac) * TAU * target_sub1_freq / sr);

                let sub2_quadrant = match (self.flip_flop_sub2, self.flip_flop_sub1) {
                    (true, true) => 0.0,
                    (true, false) => HALF_PI,
                    (false, true) => PI,
                    (false, false) => PI + HALF_PI,
                };
                let sub2_target_phase =
                    wrap_phase_tau(sub2_quadrant + (1.0 - frac) * TAU * target_sub2_freq / sr);

                if self.valid_zc_streak == 0 {
                    self.detected_fundamental_hz = inst_fund;
                    self.nco_freq_sub1 = target_sub1_freq;
                    self.nco_freq_sub2 = target_sub2_freq;
                    self.nco_phase_sub1 = sub1_target_phase;
                    self.nco_phase_sub2 = sub2_target_phase;
                    self.phase_error_rad = 0.0;
                } else {
                    let err1 = wrap_phase_pi(sub1_target_phase - self.nco_phase_sub1);
                    let err2 = wrap_phase_pi(sub2_target_phase - self.nco_phase_sub2);
                    self.phase_error_rad = err1;
                    self.nco_phase_sub1 =
                        wrap_phase_tau(self.nco_phase_sub1 + self.pll_alpha * err1);
                    self.nco_phase_sub2 =
                        wrap_phase_tau(self.nco_phase_sub2 + self.pll_alpha * err2);

                    let freq_step1 = self.pll_beta * (target_sub1_freq - self.nco_freq_sub1);
                    let freq_step2 = self.pll_beta * (target_sub2_freq - self.nco_freq_sub2);
                    self.nco_freq_sub1 = clamp_f64(
                        self.nco_freq_sub1 + freq_step1,
                        self.config.detect_low_hz * 0.4,
                        self.config.detect_high_hz * 0.6,
                    );
                    self.nco_freq_sub2 = clamp_f64(
                        self.nco_freq_sub2 + freq_step2,
                        self.config.detect_low_hz * 0.2,
                        self.config.detect_high_hz * 0.3,
                    );
                    self.detected_fundamental_hz = self.nco_freq_sub1 * 2.0;
                }

                self.valid_zc_streak = self.valid_zc_streak.saturating_add(1);
                let phase_score = clamp_f64(1.0 - abs_f64(self.phase_error_rad) / PI, 0.0, 1.0);
                let streak_score = clamp_f64((self.valid_zc_streak as f64) / 6.0, 0.0, 1.0);
                self.lock_confidence =
                    flush_denormal(0.75 * self.lock_confidence + 0.25 * phase_score * streak_score);
                if self.valid_zc_streak >= 4 && abs_f64(self.phase_error_rad) < 0.35 {
                    self.lock_state = PhaseLockState::Locked;
                } else {
                    self.lock_state = PhaseLockState::Acquiring;
                }
            }
        } else if !self.gate_active || self.samples_since_zc > self.max_period_samples * 2.5 {
            self.valid_zc_streak = 0;
            self.lock_confidence = flush_denormal(self.lock_confidence * 0.995);
            if self.lock_confidence < 0.05 || !self.gate_active {
                self.lock_state = PhaseLockState::Unlocked;
                self.phase_error_rad = 0.0;
            }
        }

        self.prev_band_sample = band_sample;

        let sub1_gain = self.sub1_smoother.next();
        let sub2_gain = self.sub2_smoother.next();
        let sub1_wave = self.synthesize_wave(self.nco_phase_sub1 + self.phase_offset_rad);
        let sub2_wave = self.synthesize_wave(self.nco_phase_sub2 + self.phase_offset_rad);

        let raw_sub = (sub1_wave * sub1_gain + sub2_wave * sub2_gain)
            * self.envelope_level
            * self.gate_openness;
        let driven_sub = self.apply_warm_drive(raw_sub);
        let lp_sub1 = self.sub_lp_a.process(driven_sub);
        let lp_sub2 = self.sub_lp_b.process(lp_sub1);
        let hp_sub1 = self.subsonic_hp_a.process(lp_sub2);
        let shaped_sub = self.subsonic_hp_b.process(hp_sub1);

        self.corr_xy = flush_denormal(
            self.corr_xy + self.corr_coeff * (band_sample * shaped_sub - self.corr_xy),
        );
        self.corr_xx = flush_denormal(
            self.corr_xx + self.corr_coeff * (band_sample * band_sample - self.corr_xx),
        );
        self.corr_yy = flush_denormal(
            self.corr_yy + self.corr_coeff * (shaped_sub * shaped_sub - self.corr_yy),
        );

        (shaped_sub, band_sample)
    }

    pub fn process_sample(&mut self, input: f64) -> Result<f64, SubharmonicDividerError> {
        let (clean, was_non_finite) = sanitize_sample(input);
        if was_non_finite {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
            if self.config.strict_finite_input {
                return Err(SubharmonicDividerError::NonFiniteInput);
            }
        }
        self.processed_samples = self.processed_samples.saturating_add(1);

        let dry_gain = self.dry_smoother.next();
        let trim_gain = self.trim_smoother.next();
        let (shaped_sub, _) = self.step_detector_and_synth(clean);

        let out = if self.config.bypass {
            clean
        } else {
            soft_limit((clean * dry_gain + shaped_sub) * trim_gain)
        };
        let clean_out = flush_denormal(out);
        let peak = abs_f64(clean_out);
        if peak > self.output_peak {
            self.output_peak = peak;
        }
        Ok(clean_out)
    }

    pub fn process_stereo_sample(
        &mut self,
        left: f64,
        right: f64,
    ) -> Result<(f64, f64), SubharmonicDividerError> {
        let (clean_l, non_fin_l) = sanitize_sample(left);
        let (clean_r, non_fin_r) = sanitize_sample(right);
        if non_fin_l {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
        }
        if non_fin_r {
            self.sanitized_non_finite_count = self.sanitized_non_finite_count.saturating_add(1);
        }
        if (non_fin_l || non_fin_r) && self.config.strict_finite_input {
            return Err(SubharmonicDividerError::NonFiniteInput);
        }
        self.processed_samples = self.processed_samples.saturating_add(1);

        let dry_gain = self.dry_smoother.next();
        let trim_gain = self.trim_smoother.next();
        let mono_sum = 0.5 * (clean_l + clean_r);
        let (shaped_sub, _) = self.step_detector_and_synth(mono_sum);

        let (out_l, out_r) = if self.config.bypass {
            (clean_l, clean_r)
        } else {
            (
                soft_limit((clean_l * dry_gain + shaped_sub) * trim_gain),
                soft_limit((clean_r * dry_gain + shaped_sub) * trim_gain),
            )
        };
        let final_l = flush_denormal(out_l);
        let final_r = flush_denormal(out_r);
        let peak = if abs_f64(final_l) > abs_f64(final_r) {
            abs_f64(final_l)
        } else {
            abs_f64(final_r)
        };
        if peak > self.output_peak {
            self.output_peak = peak;
        }
        Ok((final_l, final_r))
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), SubharmonicDividerError> {
        if input.len() != output.len() {
            return Err(SubharmonicDividerError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < input.len() {
            output[i] = self.process_sample(input[i])?;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_in_place(
        &mut self,
        buffer: &mut [f64],
    ) -> Result<(), SubharmonicDividerError> {
        let mut i = 0;
        while i < buffer.len() {
            buffer[i] = self.process_sample(buffer[i])?;
            i += 1;
        }
        Ok(())
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), SubharmonicDividerError> {
        if left.len() != right.len() {
            return Err(SubharmonicDividerError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (l, r) = self.process_stereo_sample(left[i], right[i])?;
            left[i] = l;
            right[i] = r;
            i += 1;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
