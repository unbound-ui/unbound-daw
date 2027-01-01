#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{FRAC_1_SQRT_2, LN_2, LN_10, PI};
use core::fmt;

const MAX_EQ_BANDS: usize = 4;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 10.0;
const MIN_BASS_MONO_FREQ_HZ: f64 = 20.0;
const MAX_BASS_MONO_FREQ_HZ: f64 = 500.0;
const MIN_Q_FACTOR: f64 = 0.1;
const MAX_Q_FACTOR: f64 = 24.0;
const MIN_GAIN_DB: f64 = -24.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_WIDTH: f64 = 0.0;
const MAX_WIDTH: f64 = 2.0;
const MIN_BALANCE: f64 = -1.0;
const MAX_BALANCE: f64 = 1.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const MIN_METER_MS: f64 = 1.0;
const MAX_METER_MS: f64 = 2_000.0;
const DENORMAL_GUARD: f64 = 1.0e-25;
const METER_FLOOR_DB: f32 = -120.0;
const SMOOTH_SNAP_EPS: f64 = 1.0e-9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidSideDspError {
    InvalidSampleRate,
    InvalidBandIndex,
    InvalidFrequency,
    InvalidQualityFactor,
    InvalidGainDb,
    InvalidWidth,
    InvalidBalance,
    InvalidMix,
    InvalidSmoothingTime,
    InvalidMeterTime,
    BufferLengthMismatch,
    OddInterleavedLength,
}

impl MidSideDspError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为 8000 至 384000 赫兹之间的有限正数",
            Self::InvalidBandIndex => "均衡频段索引越界：超出单声道中侧独立四段均衡器上限",
            Self::InvalidFrequency => "频率参数无效：必须为有限正数且处于当前采样率安全范围内",
            Self::InvalidQualityFactor => "品质因数无效：必须为 0.1 至 24.0 之间的有限数值",
            Self::InvalidGainDb => "增益分贝值无效：必须为 -24.0 至 +24.0 分贝之间的有限数值",
            Self::InvalidWidth => "立体声宽度无效：必须为 0.0 至 2.0 之间的有限数值",
            Self::InvalidBalance => "声像平衡无效：必须为 -1.0 至 +1.0 之间的有限数值",
            Self::InvalidMix => "干湿混合比无效：必须为 0.0 至 1.0 之间的有限数值",
            Self::InvalidSmoothingTime => {
                "平滑时间常数无效：必须为 0.0 至 500.0 毫秒之间的有限数值"
            }
            Self::InvalidMeterTime => "表头积分时间无效：必须为 1.0 至 2000.0 毫秒之间的有限数值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致，无法执行立体声块处理",
            Self::OddInterleavedLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for MidSideDspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for MidSideDspError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidSideMatrixMode {
    StandardHalfSum,
    EnergyPreservingSqrt2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorSoloMode {
    Stereo,
    MidOnly,
    SideOnly,
    LeftOnly,
    RightOnly,
    MonoSum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BassMonoSlope {
    Order12DbPerOct,
    Order24DbPerOct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidthCompensationMode {
    RawSideScale,
    ConstantPowerNormalized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoBalanceLaw {
    LinearAttenuation,
    EqualPowerCosSin,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BiquadFilterType {
    Bypass,
    LowCut,
    LowShelf,
    Bell,
    HighShelf,
    HighCut,
    Notch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidSidePreset {
    NeutralMastering,
    TightBassWideAir,
    VocalFocusCenter,
    ClubMonoLowEnd,
}

impl MidSidePreset {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::NeutralMastering => "中性母带直通",
            Self::TightBassWideAir => "紧致低频与空气感拓宽",
            Self::VocalFocusCenter => "人声居中聚焦",
            Self::ClubMonoLowEnd => "俱乐部低频单声道收敛",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EqBandParams {
    pub enabled: bool,
    pub filter_type: BiquadFilterType,
    pub frequency_hz: f64,
    pub q_factor: f64,
    pub gain_db: f64,
}

impl EqBandParams {
    pub fn bypassed() -> Self {
        Self {
            enabled: false,
            filter_type: BiquadFilterType::Bypass,
            frequency_hz: 1_000.0,
            q_factor: FRAC_1_SQRT_2,
            gain_db: 0.0,
        }
    }

    pub fn new(
        filter_type: BiquadFilterType,
        frequency_hz: f64,
        q_factor: f64,
        gain_db: f64,
    ) -> Self {
        Self {
            enabled: filter_type != BiquadFilterType::Bypass,
            filter_type,
            frequency_hz,
            q_factor,
            gain_db,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BassMonoConfig {
    pub enabled: bool,
    pub cutoff_hz: f64,
    pub slope: BassMonoSlope,
}

impl BassMonoConfig {
    pub fn default_config() -> Self {
        Self {
            enabled: false,
            cutoff_hz: 120.0,
            slope: BassMonoSlope::Order12DbPerOct,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidSideEngineConfig {
    pub sample_rate: f64,
    pub matrix_mode: MidSideMatrixMode,
    pub width_compensation: WidthCompensationMode,
    pub balance_law: StereoBalanceLaw,
    pub smoothing_ms: f64,
    pub meter_window_ms: f64,
}

impl MidSideEngineConfig {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            matrix_mode: MidSideMatrixMode::StandardHalfSum,
            width_compensation: WidthCompensationMode::RawSideScale,
            balance_law: StereoBalanceLaw::EqualPowerCosSin,
            smoothing_ms: 15.0,
            meter_window_ms: 120.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoMeterSnapshot {
    pub correlation: f32,
    pub mid_rms_db: f32,
    pub side_rms_db: f32,
    pub left_peak_db: f32,
    pub right_peak_db: f32,
    pub balance_indicator: f32,
    pub mono_compatibility_warning: bool,
}

impl StereoMeterSnapshot {
    pub fn silent() -> Self {
        Self {
            correlation: 0.0,
            mid_rms_db: METER_FLOOR_DB,
            side_rms_db: METER_FLOOR_DB,
            left_peak_db: METER_FLOOR_DB,
            right_peak_db: METER_FLOOR_DB,
            balance_indicator: 0.0,
            mono_compatibility_warning: false,
        }
    }

    pub fn phase_status_label(&self) -> &'static str {
        if self.correlation >= 0.7 {
            "同相单声道安全"
        } else if self.correlation >= 0.2 {
            "立体声相位健康"
        } else if self.correlation >= 0.0 {
            "相位偏宽需关注"
        } else {
            "反相抵消风险"
        }
    }
}

pub fn max_eq_bands() -> usize {
    MAX_EQ_BANDS
}

pub fn encode_mid_side(left: f64, right: f64, mode: MidSideMatrixMode) -> (f64, f64) {
    match mode {
        MidSideMatrixMode::StandardHalfSum => (0.5 * (left + right), 0.5 * (left - right)),
        MidSideMatrixMode::EnergyPreservingSqrt2 => (
            FRAC_1_SQRT_2 * (left + right),
            FRAC_1_SQRT_2 * (left - right),
        ),
    }
}

pub fn decode_mid_side(mid: f64, side: f64, mode: MidSideMatrixMode) -> (f64, f64) {
    match mode {
        MidSideMatrixMode::StandardHalfSum => (mid + side, mid - side),
        MidSideMatrixMode::EnergyPreservingSqrt2 => {
            (FRAC_1_SQRT_2 * (mid + side), FRAC_1_SQRT_2 * (mid - side))
        }
    }
}

fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || abs_f64(value) < DENORMAL_GUARD {
        0.0
    } else {
        value
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1);
    let mut y = f64::from_bits(approx_bits);
    let mut idx = 0;
    while idx < 6 {
        y = 0.5 * (y + x / y);
        idx += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 1.0;
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let k_float = x / LN_2;
    let k_int = if k_float >= 0.0 {
        (k_float + 0.5) as i64
    } else {
        (k_float - 0.5) as i64
    };
    let r = x - (k_int as f64) * LN_2;
    let r2 = r * r;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (1.0 / 6.0
                    + r * (1.0 / 24.0
                        + r * (1.0 / 120.0
                            + r * (1.0 / 720.0
                                + r * (1.0 / 5_040.0
                                    + r * (1.0 / 40_320.0 + r * (1.0 / 362_880.0)))))))));
    let poly_extra = poly + r2 * r2 * r2 * r2 * r2 * (1.0 / 3_628_800.0);
    let exp_bits = ((k_int + 1023) as u64) << 52;
    poly_extra * f64::from_bits(exp_bits)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -100.0;
    }
    let bits = x.to_bits();
    let exp_unbiased = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mantissa = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    let (m, exp_adj) = if mantissa > 1.414_213_562_373_095_1 {
        (mantissa * 0.5, exp_unbiased + 1)
    } else {
        (mantissa, exp_unbiased)
    };
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut denom = 3.0;
    let mut idx = 0;
    while idx < 10 {
        term *= y2;
        sum += term / denom;
        denom += 2.0;
        idx += 1;
    }
    2.0 * sum + (exp_adj as f64) * LN_2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

fn linear_to_db(lin: f64) -> f32 {
    if !lin.is_finite() || lin <= 1.0e-6 {
        return METER_FLOOR_DB;
    }
    let db = 20.0 * (ln_f64(lin) / LN_10);
    if db < METER_FLOOR_DB as f64 {
        METER_FLOOR_DB
    } else {
        db as f32
    }
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    let two_pi = 2.0 * PI;
    let turns = angle / two_pi;
    let turns_int = if turns >= 0.0 {
        (turns + 0.5) as i64
    } else {
        (turns - 0.5) as i64
    };
    let mut x = angle - (turns_int as f64) * two_pi;
    let half_pi = 0.5 * PI;
    let mut sin_sign = 1.0;
    let mut cos_sign = 1.0;
    if x > half_pi {
        x = PI - x;
        cos_sign = -1.0;
    } else if x < -half_pi {
        x = -PI - x;
        cos_sign = -1.0;
    }
    let quarter_pi = 0.25 * PI;
    let swap = abs_f64(x) > quarter_pi;
    if swap {
        if x > 0.0 {
            x = half_pi - x;
        } else {
            x = -half_pi - x;
            sin_sign = -1.0;
        }
    }
    let x2 = x * x;
    let s = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
    let c = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0 + x2 * (-1.0 / 720.0 + x2 * (1.0 / 40_320.0 - x2 / 3_628_800.0))));
    if swap {
        (sin_sign * c, cos_sign * abs_f64(s))
    } else {
        (sin_sign * s, cos_sign * c)
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate: f64, smoothing_ms: f64) -> Self {
        let coeff = compute_smoothing_coeff(sample_rate, smoothing_ms);
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn set_time(&mut self, sample_rate: f64, smoothing_ms: f64) {
        self.coeff = compute_smoothing_coeff(sample_rate, smoothing_ms);
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn next(&mut self) -> f64 {
        let diff = self.target - self.current;
        if abs_f64(diff) <= SMOOTH_SNAP_EPS || self.coeff >= 1.0 {
            self.current = self.target;
        } else {
            self.current += diff * self.coeff;
        }
        self.current
    }

    fn target_value(&self) -> f64 {
        self.target
    }
}

fn compute_smoothing_coeff(sample_rate: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 || sample_rate <= 0.0 {
        return 1.0;
    }
    let tau_samples = (smoothing_ms * 0.001) * sample_rate;
    if tau_samples <= 1.0e-6 {
        1.0
    } else {
        1.0 - exp_f64(-1.0 / tau_samples)
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn from_params(params: EqBandParams, sample_rate: f64) -> Self {
        if !params.enabled || params.filter_type == BiquadFilterType::Bypass {
            return Self::identity();
        }
        let omega = 2.0 * PI * params.frequency_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let q = params.q_factor;
        let alpha = sin_w / (2.0 * q);
        let amp = pow10_f64(params.gain_db * 0.025);

        let (b0, b1, b2, a0, a1, a2) = match params.filter_type {
            BiquadFilterType::Bypass => (1.0, 0.0, 0.0, 1.0, 0.0, 0.0),
            BiquadFilterType::LowCut => {
                let c = 0.5 * (1.0 + cos_w);
                (c, -(1.0 + cos_w), c, 1.0 + alpha, -2.0 * cos_w, 1.0 - alpha)
            }
            BiquadFilterType::HighCut => {
                let c = 0.5 * (1.0 - cos_w);
                (c, 1.0 - cos_w, c, 1.0 + alpha, -2.0 * cos_w, 1.0 - alpha)
            }
            BiquadFilterType::Bell => (
                1.0 + alpha * amp,
                -2.0 * cos_w,
                1.0 - alpha * amp,
                1.0 + alpha / amp,
                -2.0 * cos_w,
                1.0 - alpha / amp,
            ),
            BiquadFilterType::Notch => (
                1.0,
                -2.0 * cos_w,
                1.0,
                1.0 + alpha,
                -2.0 * cos_w,
                1.0 - alpha,
            ),
            BiquadFilterType::LowShelf => {
                let two_sqrt_a_alpha = 2.0 * sqrt_f64(amp) * alpha;
                let ap1 = amp + 1.0;
                let am1 = amp - 1.0;
                (
                    amp * (ap1 - am1 * cos_w + two_sqrt_a_alpha),
                    2.0 * amp * (am1 - ap1 * cos_w),
                    amp * (ap1 - am1 * cos_w - two_sqrt_a_alpha),
                    ap1 + am1 * cos_w + two_sqrt_a_alpha,
                    -2.0 * (am1 + ap1 * cos_w),
                    ap1 + am1 * cos_w - two_sqrt_a_alpha,
                )
            }
            BiquadFilterType::HighShelf => {
                let two_sqrt_a_alpha = 2.0 * sqrt_f64(amp) * alpha;
                let ap1 = amp + 1.0;
                let am1 = amp - 1.0;
                (
                    amp * (ap1 + am1 * cos_w + two_sqrt_a_alpha),
                    -2.0 * amp * (am1 + ap1 * cos_w),
                    amp * (ap1 + am1 * cos_w - two_sqrt_a_alpha),
                    ap1 - am1 * cos_w + two_sqrt_a_alpha,
                    2.0 * (am1 - ap1 * cos_w),
                    ap1 - am1 * cos_w - two_sqrt_a_alpha,
                )
            }
        };

        if abs_f64(a0) < 1.0e-12 || !a0.is_finite() {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    fn magnitude_squared(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        let omega = 2.0 * PI * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let cos_2w = 2.0 * cos_w * cos_w - 1.0;
        let sin_2w = 2.0 * sin_w * cos_w;
        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -(self.b1 * sin_w + self.b2 * sin_2w);
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -(self.a1 * sin_w + self.a2 * sin_2w);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq < 1.0e-24 {
            1.0
        } else {
            num_sq / den_sq
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SmoothedBiquad {
    b0: OnePoleSmoother,
    b1: OnePoleSmoother,
    b2: OnePoleSmoother,
    a1: OnePoleSmoother,
    a2: OnePoleSmoother,
    target: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl SmoothedBiquad {
    fn new(sample_rate: f64, smoothing_ms: f64) -> Self {
        let id = BiquadCoeffs::identity();
        Self {
            b0: OnePoleSmoother::new(id.b0, sample_rate, smoothing_ms),
            b1: OnePoleSmoother::new(id.b1, sample_rate, smoothing_ms),
            b2: OnePoleSmoother::new(id.b2, sample_rate, smoothing_ms),
            a1: OnePoleSmoother::new(id.a1, sample_rate, smoothing_ms),
            a2: OnePoleSmoother::new(id.a2, sample_rate, smoothing_ms),
            target: id,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_smoothing_time(&mut self, sample_rate: f64, smoothing_ms: f64) {
        self.b0.set_time(sample_rate, smoothing_ms);
        self.b1.set_time(sample_rate, smoothing_ms);
        self.b2.set_time(sample_rate, smoothing_ms);
        self.a1.set_time(sample_rate, smoothing_ms);
        self.a2.set_time(sample_rate, smoothing_ms);
    }

    fn set_target(&mut self, coeffs: BiquadCoeffs) {
        self.target = coeffs;
        self.b0.set_target(coeffs.b0);
        self.b1.set_target(coeffs.b1);
        self.b2.set_target(coeffs.b2);
        self.a1.set_target(coeffs.a1);
        self.a2.set_target(coeffs.a2);
    }

    fn snap(&mut self) {
        self.b0.snap();
        self.b1.snap();
        self.b2.snap();
        self.a1.snap();
        self.a2.snap();
    }

    fn reset_state(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let b0 = self.b0.next();
        let b1 = self.b1.next();
        let b2 = self.b2.next();
        let a1 = self.a1.next();
        let a2 = self.a2.next();
        let y = b0 * input + self.z1;
        self.z1 = sanitize_f64(b1 * input - a1 * y + self.z2);
        self.z2 = sanitize_f64(b2 * input - a2 * y);
        sanitize_f64(y)
    }

    fn target_magnitude_squared(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        self.target.magnitude_squared(freq_hz, sample_rate)
    }
}

#[derive(Debug, Clone, Copy)]
struct StereoCorrelationMeter {
    coeff: f64,
    peak_decay: f64,
    sum_lr: f64,
    sum_ll: f64,
    sum_rr: f64,
    sum_mm: f64,
    sum_ss: f64,
    peak_l: f64,
    peak_r: f64,
}

impl StereoCorrelationMeter {
    fn new(sample_rate: f64, window_ms: f64) -> Self {
        Self {
            coeff: compute_smoothing_coeff(sample_rate, window_ms),
            peak_decay: exp_f64(-1.0 / (sample_rate * 0.25)),
            sum_lr: 0.0,
            sum_ll: 0.0,
            sum_rr: 0.0,
            sum_mm: 0.0,
            sum_ss: 0.0,
            peak_l: 0.0,
            peak_r: 0.0,
        }
    }

    fn set_window(&mut self, sample_rate: f64, window_ms: f64) {
        self.coeff = compute_smoothing_coeff(sample_rate, window_ms);
        self.peak_decay = exp_f64(-1.0 / (sample_rate * 0.25));
    }

    fn reset(&mut self) {
        self.sum_lr = 0.0;
        self.sum_ll = 0.0;
        self.sum_rr = 0.0;
        self.sum_mm = 0.0;
        self.sum_ss = 0.0;
        self.peak_l = 0.0;
        self.peak_r = 0.0;
    }

    fn update(&mut self, left: f64, right: f64) {
        let mid = 0.5 * (left + right);
        let side = 0.5 * (left - right);
        let a = self.coeff;
        self.sum_lr = sanitize_f64(self.sum_lr + a * (left * right - self.sum_lr));
        self.sum_ll = sanitize_f64(self.sum_ll + a * (left * left - self.sum_ll));
        self.sum_rr = sanitize_f64(self.sum_rr + a * (right * right - self.sum_rr));
        self.sum_mm = sanitize_f64(self.sum_mm + a * (mid * mid - self.sum_mm));
        self.sum_ss = sanitize_f64(self.sum_ss + a * (side * side - self.sum_ss));

        let abs_l = abs_f64(left);
        let abs_r = abs_f64(right);
        self.peak_l = if abs_l >= self.peak_l {
            abs_l
        } else {
            sanitize_f64(self.peak_l * self.peak_decay)
        };
        self.peak_r = if abs_r >= self.peak_r {
            abs_r
        } else {
            sanitize_f64(self.peak_r * self.peak_decay)
        };
    }

    fn snapshot(&self) -> StereoMeterSnapshot {
        let energy_prod = self.sum_ll * self.sum_rr;
        let correlation = if energy_prod <= 1.0e-20 {
            0.0
        } else {
            (self.sum_lr / sqrt_f64(energy_prod)).clamp(-1.0, 1.0)
        };
        let total_lr = self.sum_ll + self.sum_rr;
        let balance_indicator = if total_lr <= 1.0e-20 {
            0.0
        } else {
            ((self.sum_rr - self.sum_ll) / total_lr).clamp(-1.0, 1.0)
        };
        StereoMeterSnapshot {
            correlation: correlation as f32,
            mid_rms_db: linear_to_db(sqrt_f64(self.sum_mm)),
            side_rms_db: linear_to_db(sqrt_f64(self.sum_ss)),
            left_peak_db: linear_to_db(self.peak_l),
            right_peak_db: linear_to_db(self.peak_r),
            balance_indicator: balance_indicator as f32,
            mono_compatibility_warning: correlation < 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct MidSideEqStereoShaper {
    config: MidSideEngineConfig,
    monitor_mode: MonitorSoloMode,
    bass_mono: BassMonoConfig,
    bass_mono_stage_1: SmoothedBiquad,
    bass_mono_stage_2: SmoothedBiquad,
    mid_params: [EqBandParams; MAX_EQ_BANDS],
    side_params: [EqBandParams; MAX_EQ_BANDS],
    mid_bands: [SmoothedBiquad; MAX_EQ_BANDS],
    side_bands: [SmoothedBiquad; MAX_EQ_BANDS],
    width_smoother: OnePoleSmoother,
    balance_smoother: OnePoleSmoother,
    mid_gain_smoother: OnePoleSmoother,
    side_gain_smoother: OnePoleSmoother,
    output_gain_smoother: OnePoleSmoother,
    dry_wet_smoother: OnePoleSmoother,
    meter: StereoCorrelationMeter,
}

impl MidSideEqStereoShaper {
    pub fn new(sample_rate: f64) -> Result<Self, MidSideDspError> {
        Self::with_config(MidSideEngineConfig::new(sample_rate))
    }

    pub fn with_config(config: MidSideEngineConfig) -> Result<Self, MidSideDspError> {
        validate_sample_rate(config.sample_rate)?;
        validate_smoothing_ms(config.smoothing_ms)?;
        validate_meter_ms(config.meter_window_ms)?;

        let band_init = SmoothedBiquad::new(config.sample_rate, config.smoothing_ms);
        let bypass_param = EqBandParams::bypassed();
        Ok(Self {
            config,
            monitor_mode: MonitorSoloMode::Stereo,
            bass_mono: BassMonoConfig::default_config(),
            bass_mono_stage_1: band_init,
            bass_mono_stage_2: band_init,
            mid_params: [bypass_param; MAX_EQ_BANDS],
            side_params: [bypass_param; MAX_EQ_BANDS],
            mid_bands: [band_init; MAX_EQ_BANDS],
            side_bands: [band_init; MAX_EQ_BANDS],
            width_smoother: OnePoleSmoother::new(1.0, config.sample_rate, config.smoothing_ms),
            balance_smoother: OnePoleSmoother::new(0.0, config.sample_rate, config.smoothing_ms),
            mid_gain_smoother: OnePoleSmoother::new(1.0, config.sample_rate, config.smoothing_ms),
            side_gain_smoother: OnePoleSmoother::new(1.0, config.sample_rate, config.smoothing_ms),
            output_gain_smoother: OnePoleSmoother::new(
                1.0,
                config.sample_rate,
                config.smoothing_ms,
            ),
            dry_wet_smoother: OnePoleSmoother::new(1.0, config.sample_rate, config.smoothing_ms),
            meter: StereoCorrelationMeter::new(config.sample_rate, config.meter_window_ms),
        })
    }

    pub fn config(&self) -> MidSideEngineConfig {
        self.config
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) -> Result<(), MidSideDspError> {
        validate_sample_rate(sample_rate)?;
        self.config.sample_rate = sample_rate;
        let sm = self.config.smoothing_ms;
        self.bass_mono_stage_1.set_smoothing_time(sample_rate, sm);
        self.bass_mono_stage_2.set_smoothing_time(sample_rate, sm);
        let mut idx = 0;
        while idx < MAX_EQ_BANDS {
            self.mid_bands[idx].set_smoothing_time(sample_rate, sm);
            self.side_bands[idx].set_smoothing_time(sample_rate, sm);
            idx += 1;
        }
        self.width_smoother.set_time(sample_rate, sm);
        self.balance_smoother.set_time(sample_rate, sm);
        self.mid_gain_smoother.set_time(sample_rate, sm);
        self.side_gain_smoother.set_time(sample_rate, sm);
        self.output_gain_smoother.set_time(sample_rate, sm);
        self.dry_wet_smoother.set_time(sample_rate, sm);
        self.meter
            .set_window(sample_rate, self.config.meter_window_ms);
        self.refresh_all_filter_targets();
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), MidSideDspError> {
        validate_smoothing_ms(smoothing_ms)?;
        self.config.smoothing_ms = smoothing_ms;
        let sr = self.config.sample_rate;
        self.bass_mono_stage_1.set_smoothing_time(sr, smoothing_ms);
        self.bass_mono_stage_2.set_smoothing_time(sr, smoothing_ms);
        let mut idx = 0;
        while idx < MAX_EQ_BANDS {
            self.mid_bands[idx].set_smoothing_time(sr, smoothing_ms);
            self.side_bands[idx].set_smoothing_time(sr, smoothing_ms);
            idx += 1;
        }
        self.width_smoother.set_time(sr, smoothing_ms);
        self.balance_smoother.set_time(sr, smoothing_ms);
        self.mid_gain_smoother.set_time(sr, smoothing_ms);
        self.side_gain_smoother.set_time(sr, smoothing_ms);
        self.output_gain_smoother.set_time(sr, smoothing_ms);
        self.dry_wet_smoother.set_time(sr, smoothing_ms);
        Ok(())
    }

    pub fn set_meter_window_ms(&mut self, meter_window_ms: f64) -> Result<(), MidSideDspError> {
        validate_meter_ms(meter_window_ms)?;
        self.config.meter_window_ms = meter_window_ms;
        self.meter
            .set_window(self.config.sample_rate, meter_window_ms);
        Ok(())
    }

    pub fn set_matrix_mode(&mut self, mode: MidSideMatrixMode) {
        self.config.matrix_mode = mode;
    }

    pub fn set_width_compensation(&mut self, mode: WidthCompensationMode) {
        self.config.width_compensation = mode;
    }

    pub fn set_balance_law(&mut self, law: StereoBalanceLaw) {
        self.config.balance_law = law;
    }

    pub fn set_monitor_mode(&mut self, mode: MonitorSoloMode) {
        self.monitor_mode = mode;
    }

    pub fn monitor_mode(&self) -> MonitorSoloMode {
        self.monitor_mode
    }

    pub fn set_stereo_width(&mut self, width: f64) -> Result<(), MidSideDspError> {
        if !width.is_finite() || !(MIN_WIDTH..=MAX_WIDTH).contains(&width) {
            return Err(MidSideDspError::InvalidWidth);
        }
        self.width_smoother.set_target(width);
        Ok(())
    }

    pub fn stereo_width_target(&self) -> f64 {
        self.width_smoother.target_value()
    }

    pub fn set_stereo_balance(&mut self, balance: f64) -> Result<(), MidSideDspError> {
        if !balance.is_finite() || !(MIN_BALANCE..=MAX_BALANCE).contains(&balance) {
            return Err(MidSideDspError::InvalidBalance);
        }
        self.balance_smoother.set_target(balance);
        Ok(())
    }

    pub fn set_mid_gain_db(&mut self, gain_db: f64) -> Result<(), MidSideDspError> {
        validate_gain_db(gain_db)?;
        self.mid_gain_smoother.set_target(db_to_linear(gain_db));
        Ok(())
    }

    pub fn set_side_gain_db(&mut self, gain_db: f64) -> Result<(), MidSideDspError> {
        validate_gain_db(gain_db)?;
        self.side_gain_smoother.set_target(db_to_linear(gain_db));
        Ok(())
    }

    pub fn set_output_gain_db(&mut self, gain_db: f64) -> Result<(), MidSideDspError> {
        validate_gain_db(gain_db)?;
        self.output_gain_smoother.set_target(db_to_linear(gain_db));
        Ok(())
    }

    pub fn set_dry_wet_mix(&mut self, mix: f64) -> Result<(), MidSideDspError> {
        if !mix.is_finite() || !(0.0..=1.0).contains(&mix) {
            return Err(MidSideDspError::InvalidMix);
        }
        self.dry_wet_smoother.set_target(mix);
        Ok(())
    }

    pub fn set_bass_mono(&mut self, bass_mono: BassMonoConfig) -> Result<(), MidSideDspError> {
        let max_nyquist = self.config.sample_rate * 0.45;
        let upper = if max_nyquist < MAX_BASS_MONO_FREQ_HZ {
            max_nyquist
        } else {
            MAX_BASS_MONO_FREQ_HZ
        };
        if !bass_mono.cutoff_hz.is_finite()
            || bass_mono.cutoff_hz < MIN_BASS_MONO_FREQ_HZ
            || bass_mono.cutoff_hz > upper
        {
            return Err(MidSideDspError::InvalidFrequency);
        }
        self.bass_mono = bass_mono;
        self.update_bass_mono_targets();
        Ok(())
    }

    pub fn bass_mono_config(&self) -> BassMonoConfig {
        self.bass_mono
    }

    pub fn set_mid_band(
        &mut self,
        index: usize,
        params: EqBandParams,
    ) -> Result<(), MidSideDspError> {
        if index >= MAX_EQ_BANDS {
            return Err(MidSideDspError::InvalidBandIndex);
        }
        validate_eq_band(params, self.config.sample_rate)?;
        self.mid_params[index] = params;
        let coeffs = BiquadCoeffs::from_params(params, self.config.sample_rate);
        self.mid_bands[index].set_target(coeffs);
        Ok(())
    }

    pub fn set_side_band(
        &mut self,
        index: usize,
        params: EqBandParams,
    ) -> Result<(), MidSideDspError> {
        if index >= MAX_EQ_BANDS {
            return Err(MidSideDspError::InvalidBandIndex);
        }
        validate_eq_band(params, self.config.sample_rate)?;
        self.side_params[index] = params;
        let coeffs = BiquadCoeffs::from_params(params, self.config.sample_rate);
        self.side_bands[index].set_target(coeffs);
        Ok(())
    }

    pub fn mid_band_params(&self, index: usize) -> Result<EqBandParams, MidSideDspError> {
        if index >= MAX_EQ_BANDS {
            return Err(MidSideDspError::InvalidBandIndex);
        }
        Ok(self.mid_params[index])
    }

    pub fn side_band_params(&self, index: usize) -> Result<EqBandParams, MidSideDspError> {
        if index >= MAX_EQ_BANDS {
            return Err(MidSideDspError::InvalidBandIndex);
        }
        Ok(self.side_params[index])
    }

    pub fn apply_preset(&mut self, preset: MidSidePreset) -> Result<(), MidSideDspError> {
        let mut idx = 0;
        while idx < MAX_EQ_BANDS {
            self.set_mid_band(idx, EqBandParams::bypassed())?;
            self.set_side_band(idx, EqBandParams::bypassed())?;
            idx += 1;
        }
        self.set_stereo_balance(0.0)?;
        self.set_mid_gain_db(0.0)?;
        self.set_side_gain_db(0.0)?;
        self.set_output_gain_db(0.0)?;
        self.set_dry_wet_mix(1.0)?;

        match preset {
            MidSidePreset::NeutralMastering => {
                self.set_stereo_width(1.0)?;
                self.set_bass_mono(BassMonoConfig::default_config())?;
            }
            MidSidePreset::TightBassWideAir => {
                self.set_stereo_width(1.22)?;
                self.set_bass_mono(BassMonoConfig {
                    enabled: true,
                    cutoff_hz: 110.0,
                    slope: BassMonoSlope::Order24DbPerOct,
                })?;
                self.set_mid_band(
                    0,
                    EqBandParams::new(BiquadFilterType::LowShelf, 75.0, 0.707, 1.5),
                )?;
                self.set_side_band(
                    0,
                    EqBandParams::new(BiquadFilterType::HighShelf, 8_500.0, 0.707, 2.5),
                )?;
            }
            MidSidePreset::VocalFocusCenter => {
                self.set_stereo_width(1.05)?;
                self.set_bass_mono(BassMonoConfig {
                    enabled: true,
                    cutoff_hz: 95.0,
                    slope: BassMonoSlope::Order12DbPerOct,
                })?;
                self.set_mid_band(
                    0,
                    EqBandParams::new(BiquadFilterType::Bell, 2_800.0, 1.2, 2.2),
                )?;
                self.set_side_band(
                    0,
                    EqBandParams::new(BiquadFilterType::Bell, 2_800.0, 1.2, -1.8),
                )?;
            }
            MidSidePreset::ClubMonoLowEnd => {
                self.set_stereo_width(0.95)?;
                self.set_bass_mono(BassMonoConfig {
                    enabled: true,
                    cutoff_hz: 160.0,
                    slope: BassMonoSlope::Order24DbPerOct,
                })?;
                self.set_mid_band(
                    0,
                    EqBandParams::new(BiquadFilterType::LowCut, 28.0, 0.707, 0.0),
                )?;
                self.set_mid_band(1, EqBandParams::new(BiquadFilterType::Bell, 60.0, 1.1, 2.0))?;
            }
        }
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        self.bass_mono_stage_1.snap();
        self.bass_mono_stage_2.snap();
        let mut idx = 0;
        while idx < MAX_EQ_BANDS {
            self.mid_bands[idx].snap();
            self.side_bands[idx].snap();
            idx += 1;
        }
        self.width_smoother.snap();
        self.balance_smoother.snap();
        self.mid_gain_smoother.snap();
        self.side_gain_smoother.snap();
        self.output_gain_smoother.snap();
        self.dry_wet_smoother.snap();
    }

    pub fn reset_state(&mut self) {
        self.bass_mono_stage_1.reset_state();
        self.bass_mono_stage_2.reset_state();
        let mut idx = 0;
        while idx < MAX_EQ_BANDS {
            self.mid_bands[idx].reset_state();
            self.side_bands[idx].reset_state();
            idx += 1;
        }
        self.meter.reset();
    }

    pub fn meter_snapshot(&self) -> StereoMeterSnapshot {
        self.meter.snapshot()
    }

    pub fn mid_response_db(&self, freq_hz: f64) -> Result<f64, MidSideDspError> {
        validate_probe_frequency(freq_hz, self.config.sample_rate)?;
        let mut mag_sq = 1.0;
        let mut idx = 0;
        while idx < MAX_EQ_BANDS {
            mag_sq *=
                self.mid_bands[idx].target_magnitude_squared(freq_hz, self.config.sample_rate);
            idx += 1;
        }
        Ok(linear_to_db(sqrt_f64(mag_sq)) as f64)
    }

    pub fn side_response_db(&self, freq_hz: f64) -> Result<f64, MidSideDspError> {
        validate_probe_frequency(freq_hz, self.config.sample_rate)?;
        let mut mag_sq = self
            .bass_mono_stage_1
            .target_magnitude_squared(freq_hz, self.config.sample_rate)
            * self
                .bass_mono_stage_2
                .target_magnitude_squared(freq_hz, self.config.sample_rate);
        let mut idx = 0;
        while idx < MAX_EQ_BANDS {
            mag_sq *=
                self.side_bands[idx].target_magnitude_squared(freq_hz, self.config.sample_rate);
            idx += 1;
        }
        Ok(linear_to_db(sqrt_f64(mag_sq)) as f64)
    }

    pub fn process_sample(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let dry_l = sanitize_f64(left_in as f64);
        let dry_r = sanitize_f64(right_in as f64);

        let (mut mid, mut side) = encode_mid_side(dry_l, dry_r, self.config.matrix_mode);

        side = self.bass_mono_stage_1.process(side);
        side = self.bass_mono_stage_2.process(side);

        let mut idx = 0;
        while idx < MAX_EQ_BANDS {
            mid = self.mid_bands[idx].process(mid);
            side = self.side_bands[idx].process(side);
            idx += 1;
        }

        let width = self.width_smoother.next();
        let mid_gain = self.mid_gain_smoother.next();
        let side_gain = self.side_gain_smoother.next();

        let (width_mid_scale, width_side_scale) = match self.config.width_compensation {
            WidthCompensationMode::RawSideScale => (1.0, width),
            WidthCompensationMode::ConstantPowerNormalized => {
                let norm = sqrt_f64(2.0 / (1.0 + width * width));
                (norm, width * norm)
            }
        };

        mid *= mid_gain * width_mid_scale;
        side *= side_gain * width_side_scale;

        let (wet_l_raw, wet_r_raw) = decode_mid_side(mid, side, self.config.matrix_mode);
        let balance = self.balance_smoother.next();
        let (bal_l, bal_r) = compute_balance_gains(balance, self.config.balance_law);
        let out_gain = self.output_gain_smoother.next();
        let wet_mix = self.dry_wet_smoother.next();
        let dry_mix = 1.0 - wet_mix;

        let mixed_l = (dry_l * dry_mix + wet_l_raw * bal_l * wet_mix) * out_gain;
        let mixed_r = (dry_r * dry_mix + wet_r_raw * bal_r * wet_mix) * out_gain;

        let (out_l, out_r) = apply_monitor_mode(mixed_l, mixed_r, self.monitor_mode);
        let final_l = sanitize_f64(out_l);
        let final_r = sanitize_f64(out_r);

        self.meter.update(final_l, final_r);
        (final_l as f32, final_r as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), MidSideDspError> {
        if left.len() != right.len() {
            return Err(MidSideDspError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, interleaved: &mut [f32]) -> Result<(), MidSideDspError> {
        if interleaved.len() % 2 != 0 {
            return Err(MidSideDspError::OddInterleavedLength);
        }
        let mut idx = 0;
        while idx < interleaved.len() {
            let (out_l, out_r) = self.process_sample(interleaved[idx], interleaved[idx + 1]);
            interleaved[idx] = out_l;
            interleaved[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    fn update_bass_mono_targets(&mut self) {
        if !self.bass_mono.enabled {
            self.bass_mono_stage_1.set_target(BiquadCoeffs::identity());
            self.bass_mono_stage_2.set_target(BiquadCoeffs::identity());
            return;
        }
        let hp = EqBandParams::new(
            BiquadFilterType::LowCut,
            self.bass_mono.cutoff_hz,
            FRAC_1_SQRT_2,
            0.0,
        );
        let coeffs = BiquadCoeffs::from_params(hp, self.config.sample_rate);
        self.bass_mono_stage_1.set_target(coeffs);
        match self.bass_mono.slope {
            BassMonoSlope::Order12DbPerOct => {
                self.bass_mono_stage_2.set_target(BiquadCoeffs::identity());
            }
            BassMonoSlope::Order24DbPerOct => {
                self.bass_mono_stage_2.set_target(coeffs);
            }
        }
    }

    fn refresh_all_filter_targets(&mut self) {
        self.update_bass_mono_targets();
        let sr = self.config.sample_rate;
        let mut idx = 0;
        while idx < MAX_EQ_BANDS {
            let mid_coeffs = BiquadCoeffs::from_params(self.mid_params[idx], sr);
            let side_coeffs = BiquadCoeffs::from_params(self.side_params[idx], sr);
            self.mid_bands[idx].set_target(mid_coeffs);
            self.side_bands[idx].set_target(side_coeffs);
            idx += 1;
        }
    }
}

fn compute_balance_gains(balance: f64, law: StereoBalanceLaw) -> (f64, f64) {
    let b = balance.clamp(-1.0, 1.0);
    match law {
        StereoBalanceLaw::LinearAttenuation => {
            if b >= 0.0 {
                (1.0 - b, 1.0)
            } else {
                (1.0, 1.0 + b)
            }
        }
        StereoBalanceLaw::EqualPowerCosSin => {
            let angle = (b + 1.0) * 0.25 * PI;
            let (sin_a, cos_a) = sin_cos_f64(angle);
            let scale = 1.0 / FRAC_1_SQRT_2;
            (cos_a * scale, sin_a * scale)
        }
    }
}

fn apply_monitor_mode(left: f64, right: f64, mode: MonitorSoloMode) -> (f64, f64) {
    match mode {
        MonitorSoloMode::Stereo => (left, right),
        MonitorSoloMode::MidOnly => {
            let mid = 0.5 * (left + right);
            (mid, mid)
        }
        MonitorSoloMode::SideOnly => {
            let side = 0.5 * (left - right);
            (side, -side)
        }
        MonitorSoloMode::LeftOnly => (left, left),
        MonitorSoloMode::RightOnly => (right, right),
        MonitorSoloMode::MonoSum => {
            let mono = 0.5 * (left + right);
            (mono, mono)
        }
    }
}

fn validate_sample_rate(sample_rate: f64) -> Result<(), MidSideDspError> {
    if !sample_rate.is_finite() || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate)
    {
        return Err(MidSideDspError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_smoothing_ms(smoothing_ms: f64) -> Result<(), MidSideDspError> {
    if !smoothing_ms.is_finite() || !(0.0..=MAX_SMOOTHING_MS).contains(&smoothing_ms) {
        return Err(MidSideDspError::InvalidSmoothingTime);
    }
    Ok(())
}

fn validate_meter_ms(meter_window_ms: f64) -> Result<(), MidSideDspError> {
    if !meter_window_ms.is_finite() || !(MIN_METER_MS..=MAX_METER_MS).contains(&meter_window_ms) {
        return Err(MidSideDspError::InvalidMeterTime);
    }
    Ok(())
}

fn validate_gain_db(gain_db: f64) -> Result<(), MidSideDspError> {
    if !gain_db.is_finite() || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain_db) {
        return Err(MidSideDspError::InvalidGainDb);
    }
    Ok(())
}

fn validate_probe_frequency(freq_hz: f64, sample_rate: f64) -> Result<(), MidSideDspError> {
    let max_freq = sample_rate * 0.49;
    if !freq_hz.is_finite() || freq_hz < MIN_FREQ_HZ || freq_hz > max_freq {
        return Err(MidSideDspError::InvalidFrequency);
    }
    Ok(())
}

fn validate_eq_band(params: EqBandParams, sample_rate: f64) -> Result<(), MidSideDspError> {
    let max_freq = sample_rate * 0.45;
    if !params.frequency_hz.is_finite()
        || params.frequency_hz < MIN_FREQ_HZ
        || params.frequency_hz > max_freq
    {
        return Err(MidSideDspError::InvalidFrequency);
    }
    if !params.q_factor.is_finite() || !(MIN_Q_FACTOR..=MAX_Q_FACTOR).contains(&params.q_factor) {
        return Err(MidSideDspError::InvalidQualityFactor);
    }
    validate_gain_db(params.gain_db)?;
    Ok(())
}

#[cfg(test)]
mod tests;
