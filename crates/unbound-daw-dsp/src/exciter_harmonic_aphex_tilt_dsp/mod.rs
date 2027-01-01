use core::error::Error;
use core::f64::consts::PI;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_TUNE_HZ: f32 = 600.0;
const MAX_TUNE_HZ: f32 = 16_000.0;
const MIN_DRIVE_DB: f32 = -12.0;
const MAX_DRIVE_DB: f32 = 24.0;
const MIN_TILT_PIVOT_HZ: f32 = 80.0;
const MAX_TILT_PIVOT_HZ: f32 = 12_000.0;
const MIN_TILT_GAIN_DB: f32 = -12.0;
const MAX_TILT_GAIN_DB: f32 = 12.0;
const MIN_TILT_SLOPE: f32 = 0.25;
const MAX_TILT_SLOPE: f32 = 1.50;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 24.0;
const MAX_SMOOTH_MS: f32 = 250.0;
const MAX_BYPASS_RAMP_MS: f32 = 200.0;
const MAX_ABS_BIAS: f32 = 0.85;
const DC_BLOCK_HZ: f64 = 20.0;
const DENORMAL_THRESHOLD_F32: f32 = 1.0e-24;
const DENORMAL_THRESHOLD_F64: f64 = 1.0e-30;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;
const TWO_PI: f64 = 2.0 * PI;
const HALF_PI: f64 = PI * 0.5;
const SQRT_2: f64 = core::f64::consts::SQRT_2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExciterAphexTiltError {
    InvalidSampleRate,
    InvalidTuneFrequency,
    InvalidHarmonicDrive,
    InvalidHarmonicMix,
    InvalidTiltPivot,
    InvalidTiltGain,
    InvalidTiltSlope,
    InvalidEvenOddBalance,
    InvalidBias,
    InvalidOutputTrim,
    InvalidDryWet,
    InvalidSmoothTime,
    InvalidBypassRamp,
    InvalidBufferLength,
    InvalidChannelCount,
    InvalidQueryFrequency,
}

impl ExciterAphexTiltError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000 Hz 至 384000 Hz 之间的有限值",
            Self::InvalidTuneFrequency => {
                "激励调谐频率无效，必须为 600 Hz 至 16000 Hz 且低于奈奎斯特频率 45% 的有限值"
            }
            Self::InvalidHarmonicDrive => "谐波驱动增益无效，必须为 -12 dB 至 24 dB 之间的有限值",
            Self::InvalidHarmonicMix => "谐波激励混合比例无效，必须为 0.0 至 1.0 之间的有限值",
            Self::InvalidTiltPivot => {
                "倾斜均衡支点频率无效，必须为 80 Hz 至 12000 Hz 且低于奈奎斯特频率 45% 的有限值"
            }
            Self::InvalidTiltGain => "倾斜均衡增益无效，必须为 -12 dB 至 12 dB 之间的有限值",
            Self::InvalidTiltSlope => "倾斜均衡斜率无效，必须为 0.25 至 1.50 之间的有限值",
            Self::InvalidEvenOddBalance => "偶奇谐波平衡无效，必须为 0.0 至 1.0 之间的有限值",
            Self::InvalidBias => "偏置电压偏移无效，必须为 -0.85 至 0.85 之间的有限值",
            Self::InvalidOutputTrim => "输出修剪增益无效，必须为 -24 dB 至 24 dB 之间的有限值",
            Self::InvalidDryWet => "干湿混合比无效，必须为 0.0 至 1.0 之间的有限值",
            Self::InvalidSmoothTime => "参数平滑时间无效，必须为 0 ms 至 250 ms 之间的有限值",
            Self::InvalidBypassRamp => "旁通淡化时间无效，必须为 0 ms 至 200 ms 之间的有限值",
            Self::InvalidBufferLength => "音频缓冲区长度不匹配或无法按声道数整除",
            Self::InvalidChannelCount => "交错缓冲区声道数无效，仅支持单声道或立体声",
            Self::InvalidQueryFrequency => {
                "频响查询频率无效，必须为大于 0 且低于奈奎斯特频率的有限值"
            }
        }
    }
}

impl fmt::Display for ExciterAphexTiltError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for ExciterAphexTiltError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExciterMode {
    AphexClassic,
    AirExciter,
    TapeWarmth,
    MasteringCrisp,
}

impl ExciterMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AphexClassic => "经典激励",
            Self::AirExciter => "空气感激励",
            Self::TapeWarmth => "磁带暖声",
            Self::MasteringCrisp => "母带清透",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TiltPosition {
    PreExciter,
    PostExciter,
    ExcitedPathOnly,
}

impl TiltPosition {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PreExciter => "激励前倾斜",
            Self::PostExciter => "激励后倾斜",
            Self::ExcitedPathOnly => "仅湿声倾斜",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversamplingFactor {
    X1,
    X2,
}

impl OversamplingFactor {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::X1 => "1 倍基频",
            Self::X2 => "2 倍过采样",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelTopology {
    StereoLinked,
    MidSide,
}

impl ChannelTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StereoLinked => "立体声联动",
            Self::MidSide => "中侧独立",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputSafety {
    Off,
    SoftLimit,
    HardClip,
}

impl OutputSafety {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭保护",
            Self::SoftLimit => "软限幅保护",
            Self::HardClip => "硬削波保护",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterAphexTiltConfig {
    pub sample_rate_hz: f32,
    pub mode: ExciterMode,
    pub tilt_position: TiltPosition,
    pub oversampling: OversamplingFactor,
    pub topology: ChannelTopology,
    pub output_safety: OutputSafety,
    pub tune_hz: f32,
    pub harmonic_drive_db: f32,
    pub harmonic_mix: f32,
    pub even_odd_balance: f32,
    pub bias: f32,
    pub phase_shift_enabled: bool,
    pub dc_block_enabled: bool,
    pub tilt_pivot_hz: f32,
    pub tilt_gain_db: f32,
    pub tilt_slope: f32,
    pub side_tilt_gain_db: f32,
    pub output_trim_db: f32,
    pub dry_wet: f32,
    pub smooth_ms: f32,
    pub bypass_ramp_ms: f32,
}

impl ExciterAphexTiltConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f32) -> Self {
        Self::from_preset(ExciterMode::AphexClassic, sample_rate_hz)
    }

    pub fn from_preset(mode: ExciterMode, sample_rate_hz: f32) -> Self {
        let nyquist_cap = sample_rate_hz * 0.40;
        let clamp_hz = |hz: f32| {
            if hz > nyquist_cap && nyquist_cap > MIN_TUNE_HZ {
                nyquist_cap
            } else {
                hz
            }
        };
        match mode {
            ExciterMode::AphexClassic => Self {
                sample_rate_hz,
                mode,
                tilt_position: TiltPosition::PostExciter,
                oversampling: OversamplingFactor::X2,
                topology: ChannelTopology::StereoLinked,
                output_safety: OutputSafety::SoftLimit,
                tune_hz: clamp_hz(3_200.0),
                harmonic_drive_db: 6.0,
                harmonic_mix: 0.35,
                even_odd_balance: 0.72,
                bias: 0.18,
                phase_shift_enabled: true,
                dc_block_enabled: true,
                tilt_pivot_hz: clamp_hz(1_000.0),
                tilt_gain_db: 1.5,
                tilt_slope: 0.70,
                side_tilt_gain_db: 1.5,
                output_trim_db: 0.0,
                dry_wet: 1.0,
                smooth_ms: 15.0,
                bypass_ramp_ms: 10.0,
            },
            ExciterMode::AirExciter => Self {
                sample_rate_hz,
                mode,
                tilt_position: TiltPosition::ExcitedPathOnly,
                oversampling: OversamplingFactor::X2,
                topology: ChannelTopology::MidSide,
                output_safety: OutputSafety::SoftLimit,
                tune_hz: clamp_hz(6_800.0),
                harmonic_drive_db: 7.5,
                harmonic_mix: 0.40,
                even_odd_balance: 0.55,
                bias: 0.10,
                phase_shift_enabled: true,
                dc_block_enabled: true,
                tilt_pivot_hz: clamp_hz(2_500.0),
                tilt_gain_db: 2.5,
                tilt_slope: 0.85,
                side_tilt_gain_db: 3.0,
                output_trim_db: -0.5,
                dry_wet: 1.0,
                smooth_ms: 15.0,
                bypass_ramp_ms: 10.0,
            },
            ExciterMode::TapeWarmth => Self {
                sample_rate_hz,
                mode,
                tilt_position: TiltPosition::PreExciter,
                oversampling: OversamplingFactor::X2,
                topology: ChannelTopology::StereoLinked,
                output_safety: OutputSafety::SoftLimit,
                tune_hz: clamp_hz(1_800.0),
                harmonic_drive_db: 9.0,
                harmonic_mix: 0.45,
                even_odd_balance: 0.85,
                bias: 0.25,
                phase_shift_enabled: false,
                dc_block_enabled: true,
                tilt_pivot_hz: clamp_hz(800.0),
                tilt_gain_db: -1.5,
                tilt_slope: 0.65,
                side_tilt_gain_db: -1.0,
                output_trim_db: -1.0,
                dry_wet: 1.0,
                smooth_ms: 20.0,
                bypass_ramp_ms: 12.0,
            },
            ExciterMode::MasteringCrisp => Self {
                sample_rate_hz,
                mode,
                tilt_position: TiltPosition::PostExciter,
                oversampling: OversamplingFactor::X2,
                topology: ChannelTopology::MidSide,
                output_safety: OutputSafety::SoftLimit,
                tune_hz: clamp_hz(5_000.0),
                harmonic_drive_db: 3.0,
                harmonic_mix: 0.22,
                even_odd_balance: 0.62,
                bias: 0.08,
                phase_shift_enabled: true,
                dc_block_enabled: true,
                tilt_pivot_hz: clamp_hz(1_200.0),
                tilt_gain_db: 0.75,
                tilt_slope: 0.55,
                side_tilt_gain_db: 1.25,
                output_trim_db: 0.0,
                dry_wet: 1.0,
                smooth_ms: 25.0,
                bypass_ramp_ms: 15.0,
            },
        }
    }

    pub fn validate(&self) -> Result<(), ExciterAphexTiltError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ExciterAphexTiltError::InvalidSampleRate);
        }
        let max_valid_hz = self.sample_rate_hz * 0.45;
        if !self.tune_hz.is_finite()
            || self.tune_hz < MIN_TUNE_HZ
            || self.tune_hz > MAX_TUNE_HZ
            || self.tune_hz >= max_valid_hz
        {
            return Err(ExciterAphexTiltError::InvalidTuneFrequency);
        }
        if !self.harmonic_drive_db.is_finite()
            || self.harmonic_drive_db < MIN_DRIVE_DB
            || self.harmonic_drive_db > MAX_DRIVE_DB
        {
            return Err(ExciterAphexTiltError::InvalidHarmonicDrive);
        }
        if !self.harmonic_mix.is_finite() || self.harmonic_mix < 0.0 || self.harmonic_mix > 1.0 {
            return Err(ExciterAphexTiltError::InvalidHarmonicMix);
        }
        if !self.even_odd_balance.is_finite()
            || self.even_odd_balance < 0.0
            || self.even_odd_balance > 1.0
        {
            return Err(ExciterAphexTiltError::InvalidEvenOddBalance);
        }
        if !self.bias.is_finite() || self.bias.abs() > MAX_ABS_BIAS {
            return Err(ExciterAphexTiltError::InvalidBias);
        }
        if !self.tilt_pivot_hz.is_finite()
            || self.tilt_pivot_hz < MIN_TILT_PIVOT_HZ
            || self.tilt_pivot_hz > MAX_TILT_PIVOT_HZ
            || self.tilt_pivot_hz >= max_valid_hz
        {
            return Err(ExciterAphexTiltError::InvalidTiltPivot);
        }
        if !self.tilt_gain_db.is_finite()
            || self.tilt_gain_db < MIN_TILT_GAIN_DB
            || self.tilt_gain_db > MAX_TILT_GAIN_DB
        {
            return Err(ExciterAphexTiltError::InvalidTiltGain);
        }
        if !self.side_tilt_gain_db.is_finite()
            || self.side_tilt_gain_db < MIN_TILT_GAIN_DB
            || self.side_tilt_gain_db > MAX_TILT_GAIN_DB
        {
            return Err(ExciterAphexTiltError::InvalidTiltGain);
        }
        if !self.tilt_slope.is_finite()
            || self.tilt_slope < MIN_TILT_SLOPE
            || self.tilt_slope > MAX_TILT_SLOPE
        {
            return Err(ExciterAphexTiltError::InvalidTiltSlope);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(ExciterAphexTiltError::InvalidOutputTrim);
        }
        if !self.dry_wet.is_finite() || self.dry_wet < 0.0 || self.dry_wet > 1.0 {
            return Err(ExciterAphexTiltError::InvalidDryWet);
        }
        if !self.smooth_ms.is_finite() || self.smooth_ms < 0.0 || self.smooth_ms > MAX_SMOOTH_MS {
            return Err(ExciterAphexTiltError::InvalidSmoothTime);
        }
        if !self.bypass_ramp_ms.is_finite()
            || self.bypass_ramp_ms < 0.0
            || self.bypass_ramp_ms > MAX_BYPASS_RAMP_MS
        {
            return Err(ExciterAphexTiltError::InvalidBypassRamp);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterAphexTiltTelemetry {
    pub frames_processed: u64,
    pub sanitized_input_count: u64,
    pub denormal_flush_count: u64,
    pub clip_count: u64,
    pub peak_input: f32,
    pub peak_output: f32,
    pub peak_excited: f32,
    pub rms_input: f32,
    pub rms_output: f32,
    pub active_tilt_gain_db: f32,
    pub active_harmonic_mix: f32,
}

pub fn sanitize_f32(sample: f32) -> (f32, bool, bool) {
    if !sample.is_finite() {
        return (0.0, true, false);
    }
    if sample != 0.0 && sample.abs() < DENORMAL_THRESHOLD_F32 {
        return (0.0, false, true);
    }
    (sample, false, false)
}

pub fn flush_denormal_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

fn approx_sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 12 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    if y < 0.0 { 0.0 } else { y }
}

fn approx_exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0e12 } else { 0.0 };
    }
    let xc = x.clamp(-40.0, 40.0);
    let k_f = (xc * INV_LN_2).clamp(-58.0, 58.0);
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i32
    } else {
        (k_f - 0.5) as i32
    };
    let r = xc - (k as f64) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r3 * r3;
    let poly = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    let mut pow2 = 1.0_f64;
    let abs_k = k.abs();
    let mut step = 0;
    while step < abs_k {
        pow2 *= 2.0;
        step += 1;
    }
    if k >= 0 { poly * pow2 } else { poly / pow2 }
}

fn approx_ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -80.0;
    }
    let mut v = x;
    let mut exp2 = 0_i32;
    while v >= 2.0 && exp2 < 100 {
        v *= 0.5;
        exp2 += 1;
    }
    while v < 0.5 && exp2 > -100 {
        v *= 2.0;
        exp2 -= 1;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let mut sum = t;
    let mut term = t;
    let mut n = 1;
    while n < 8 {
        term *= t2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (exp2 as f64) * LN_2
}

fn approx_pow10_f64(x: f64) -> f64 {
    approx_exp_f64(x * LN_10)
}

fn wrap_pi(angle: f64) -> f64 {
    let mut a = angle;
    if !a.is_finite() {
        return 0.0;
    }
    let turns = (a / TWO_PI) as i64;
    a -= (turns as f64) * TWO_PI;
    while a > PI {
        a -= TWO_PI;
    }
    while a < -PI {
        a += TWO_PI;
    }
    a
}

fn approx_sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = wrap_pi(angle);
    let mut sign_cos = 1.0_f64;
    if x > HALF_PI {
        x = PI - x;
        sign_cos = -1.0;
    } else if x < -HALF_PI {
        x = -PI - x;
        sign_cos = -1.0;
    }
    let x2 = x * x;
    let sin_x = x * (1.0 + x2 * (-1.0 / 6.0 + x2 * (1.0 / 120.0 - x2 / 5_040.0)));
    let cos_x =
        sign_cos * (1.0 + x2 * (-0.5 + x2 * (1.0 / 24.0 + x2 * (-1.0 / 720.0 + x2 / 40_320.0))));
    (sin_x, cos_x)
}

fn approx_tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    if x > 4.9 {
        return 1.0;
    }
    if x < -4.9 {
        return -1.0;
    }
    let e2x = approx_exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

pub fn db_to_lin_f64(db: f64) -> f64 {
    approx_pow10_f64(db / 20.0)
}

pub fn lin_to_db_f64(lin: f64) -> f64 {
    if !lin.is_finite() || lin <= 1.0e-12 {
        return -240.0;
    }
    20.0 * (approx_ln_f64(lin) / LN_10)
}

fn compute_smooth_coeff(sample_rate_hz: f32, time_ms: f32) -> f64 {
    if time_ms <= 0.0 {
        return 1.0;
    }
    let samples = (sample_rate_hz as f64) * (time_ms as f64) * 0.001;
    if samples < 1.0 {
        return 1.0;
    }
    (1.0 - approx_exp_f64(-1.0 / samples)).clamp(0.0, 1.0)
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(value: f64, coeff: f64) -> Self {
        Self {
            current: value,
            target: value,
            coeff: coeff.clamp(0.0, 1.0),
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = if target.is_finite() {
            target
        } else {
            self.target
        };
    }

    fn set_coeff(&mut self, coeff: f64) {
        self.coeff = coeff.clamp(0.0, 1.0);
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn next(&mut self) -> f64 {
        let delta = self.target - self.current;
        if delta.abs() < 1.0e-9 {
            self.current = self.target;
        } else {
            self.current += delta * self.coeff;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadTdf2 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadTdf2 {
    fn identity() -> Self {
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

    fn set_highpass(&mut self, freq_hz: f64, q: f64, sample_rate_hz: f64) {
        let w0 = TWO_PI * (freq_hz / sample_rate_hz).clamp(0.0001, 0.45);
        let (sin_w0, cos_w0) = approx_sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q.max(0.1));
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 + cos_w0) * 0.5) * inv_a0;
        self.b1 = -(1.0 + cos_w0) * inv_a0;
        self.b2 = ((1.0 + cos_w0) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_low_shelf(&mut self, freq_hz: f64, gain_db: f64, slope: f64, sample_rate_hz: f64) {
        let amp = approx_pow10_f64(gain_db / 40.0);
        let w0 = TWO_PI * (freq_hz / sample_rate_hz).clamp(0.0001, 0.45);
        let (sin_w0, cos_w0) = approx_sin_cos_f64(w0);
        let s = slope.clamp(0.1, 2.0);
        let inner = (amp + 1.0 / amp) * (1.0 / s - 1.0) + 2.0;
        let alpha = (sin_w0 * 0.5) * approx_sqrt_f64(inner.max(0.0));
        let two_sqrt_a_alpha = 2.0 * approx_sqrt_f64(amp) * alpha;
        let a0 = (amp + 1.0) + (amp - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = if a0.abs() > 1.0e-12 { 1.0 / a0 } else { 1.0 };
        self.b0 = (amp * ((amp + 1.0) - (amp - 1.0) * cos_w0 + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (2.0 * amp * ((amp - 1.0) - (amp + 1.0) * cos_w0)) * inv_a0;
        self.b2 = (amp * ((amp + 1.0) - (amp - 1.0) * cos_w0 - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (-2.0 * ((amp - 1.0) + (amp + 1.0) * cos_w0)) * inv_a0;
        self.a2 = ((amp + 1.0) + (amp - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }

    fn set_high_shelf(&mut self, freq_hz: f64, gain_db: f64, slope: f64, sample_rate_hz: f64) {
        let amp = approx_pow10_f64(gain_db / 40.0);
        let w0 = TWO_PI * (freq_hz / sample_rate_hz).clamp(0.0001, 0.45);
        let (sin_w0, cos_w0) = approx_sin_cos_f64(w0);
        let s = slope.clamp(0.1, 2.0);
        let inner = (amp + 1.0 / amp) * (1.0 / s - 1.0) + 2.0;
        let alpha = (sin_w0 * 0.5) * approx_sqrt_f64(inner.max(0.0));
        let two_sqrt_a_alpha = 2.0 * approx_sqrt_f64(amp) * alpha;
        let a0 = (amp + 1.0) - (amp - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = if a0.abs() > 1.0e-12 { 1.0 / a0 } else { 1.0 };
        self.b0 = (amp * ((amp + 1.0) + (amp - 1.0) * cos_w0 + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (-2.0 * amp * ((amp - 1.0) + (amp + 1.0) * cos_w0)) * inv_a0;
        self.b2 = (amp * ((amp + 1.0) + (amp - 1.0) * cos_w0 - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (2.0 * ((amp - 1.0) - (amp + 1.0) * cos_w0)) * inv_a0;
        self.a2 = ((amp + 1.0) - (amp - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = flush_denormal_f64(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal_f64(self.b2 * input - self.a2 * out);
        flush_denormal_f64(out)
    }

    fn magnitude_sq_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let w = TWO_PI * (freq_hz / sample_rate_hz);
        let (sin_w, cos_w) = approx_sin_cos_f64(w);
        let (sin_2w, cos_2w) = approx_sin_cos_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -(self.b1 * sin_w + self.b2 * sin_2w);
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -(self.a1 * sin_w + self.a2 * sin_2w);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = den_re * den_re + den_im * den_im;
        if den_sq > 1.0e-18 {
            num_sq / den_sq
        } else {
            1.0
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct HighpassDetector {
    stage1: BiquadTdf2,
    stage2: BiquadTdf2,
}

impl HighpassDetector {
    fn new(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let mut detector = Self {
            stage1: BiquadTdf2::identity(),
            stage2: BiquadTdf2::identity(),
        };
        detector.configure(freq_hz, sample_rate_hz);
        detector
    }

    fn configure(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        let q = 1.0 / SQRT_2;
        self.stage1.set_highpass(freq_hz, q, sample_rate_hz);
        self.stage2.set_highpass(freq_hz, q, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    fn process(&mut self, input: f64) -> f64 {
        let s1 = self.stage1.process(input);
        self.stage2.process(s1)
    }

    fn magnitude_db_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let mag_sq = self.stage1.magnitude_sq_at(freq_hz, sample_rate_hz)
            * self.stage2.magnitude_sq_at(freq_hz, sample_rate_hz);
        lin_to_db_f64(approx_sqrt_f64(mag_sq))
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64) -> Self {
        let mut blocker = Self {
            coeff: 0.995,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        blocker.configure(sample_rate_hz);
        blocker
    }

    fn configure(&mut self, sample_rate_hz: f64) {
        self.coeff = approx_exp_f64(-TWO_PI * DC_BLOCK_HZ / sample_rate_hz).clamp(0.90, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal_f64(input - self.prev_in + self.coeff * self.prev_out);
        self.prev_in = flush_denormal_f64(input);
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassPhaseShifter {
    a1: f64,
    prev_in: f64,
    prev_out: f64,
}

impl AllpassPhaseShifter {
    fn new(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let mut shifter = Self {
            a1: 0.0,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        shifter.configure(freq_hz, sample_rate_hz);
        shifter
    }

    fn configure(&mut self, freq_hz: f64, sample_rate_hz: f64) {
        let w = (PI * freq_hz / sample_rate_hz).clamp(0.0001, HALF_PI * 0.95);
        let (sin_w, cos_w) = approx_sin_cos_f64(w);
        let tan_w = if cos_w.abs() > 1.0e-9 {
            sin_w / cos_w
        } else {
            100.0
        };
        self.a1 = ((tan_w - 1.0) / (tan_w + 1.0)).clamp(-0.99, 0.99);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal_f64(self.a1 * input + self.prev_in - self.a1 * self.prev_out);
        self.prev_in = flush_denormal_f64(input);
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct TiltEqualizer {
    low_shelf: BiquadTdf2,
    high_shelf: BiquadTdf2,
}

impl TiltEqualizer {
    fn new(pivot_hz: f64, gain_db: f64, slope: f64, sample_rate_hz: f64) -> Self {
        let mut eq = Self {
            low_shelf: BiquadTdf2::identity(),
            high_shelf: BiquadTdf2::identity(),
        };
        eq.configure(pivot_hz, gain_db, slope, sample_rate_hz);
        eq
    }

    fn configure(&mut self, pivot_hz: f64, gain_db: f64, slope: f64, sample_rate_hz: f64) {
        let half_gain = gain_db * 0.5;
        self.low_shelf
            .set_low_shelf(pivot_hz, -half_gain, slope, sample_rate_hz);
        self.high_shelf
            .set_high_shelf(pivot_hz, half_gain, slope, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.low_shelf.reset();
        self.high_shelf.reset();
    }

    fn process(&mut self, input: f64) -> f64 {
        let low = self.low_shelf.process(input);
        self.high_shelf.process(low)
    }

    fn magnitude_db_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let mag_sq = self.low_shelf.magnitude_sq_at(freq_hz, sample_rate_hz)
            * self.high_shelf.magnitude_sq_at(freq_hz, sample_rate_hz);
        lin_to_db_f64(approx_sqrt_f64(mag_sq))
    }
}

#[derive(Debug, Clone, Copy)]
struct HalfbandOversampler2x {
    up_prev: f64,
    down_l1: f64,
    down_l2: f64,
    down_h1: f64,
    down_h2: f64,
}

impl HalfbandOversampler2x {
    fn new() -> Self {
        Self {
            up_prev: 0.0,
            down_l1: 0.0,
            down_l2: 0.0,
            down_h1: 0.0,
            down_h2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.up_prev = 0.0;
        self.down_l1 = 0.0;
        self.down_l2 = 0.0;
        self.down_h1 = 0.0;
        self.down_h2 = 0.0;
    }

    fn upsample(&mut self, input: f64) -> (f64, f64) {
        let mid = 0.5 * (input + self.up_prev);
        self.up_prev = flush_denormal_f64(input);
        (mid, input)
    }

    fn downsample(&mut self, s0: f64, s1: f64) -> f64 {
        let a0 = 0.161758498;
        let a1 = 0.733028932;
        let t0 = flush_denormal_f64(a0 * (s0 + self.down_l1) - self.down_l2);
        self.down_l2 = self.down_l1;
        self.down_l1 = s0;
        let t1 = flush_denormal_f64(a1 * (s1 + self.down_h1) - self.down_h2);
        self.down_h2 = self.down_h1;
        self.down_h1 = s1;
        flush_denormal_f64(0.5 * (t0 + t1))
    }
}

fn shape_harmonic_sample(input: f64, drive_lin: f64, even_odd_balance: f64, bias: f64) -> f64 {
    let driven = input * drive_lin;
    let odd = approx_tanh_f64(driven);
    let biased = approx_tanh_f64(driven + bias);
    let bias_offset = approx_tanh_f64(bias);
    let even_raw = biased - bias_offset;
    let rectified = driven * approx_tanh_f64(driven * 1.5);
    let even = even_raw * 0.78 + (rectified * 0.22 - approx_tanh_f64(0.0));
    let raw_mix = odd * (1.0 - even_odd_balance) + even * even_odd_balance;
    let norm = 1.0 / (1.0 + 0.35 * (drive_lin - 1.0).max(0.0));
    flush_denormal_f64(raw_mix * norm)
}

#[derive(Debug, Clone, Copy)]
struct ExciterChannelState {
    hp_detector: HighpassDetector,
    dc_blocker: DcBlocker,
    phase_shifter: AllpassPhaseShifter,
    tilt_eq: TiltEqualizer,
    oversampler: HalfbandOversampler2x,
}

impl ExciterChannelState {
    fn new(config: &ExciterAphexTiltConfig, tilt_gain_db: f64) -> Self {
        let sr = config.sample_rate_hz as f64;
        Self {
            hp_detector: HighpassDetector::new(config.tune_hz as f64, sr),
            dc_blocker: DcBlocker::new(sr),
            phase_shifter: AllpassPhaseShifter::new(config.tune_hz as f64 * 0.85, sr),
            tilt_eq: TiltEqualizer::new(
                config.tilt_pivot_hz as f64,
                tilt_gain_db,
                config.tilt_slope as f64,
                sr,
            ),
            oversampler: HalfbandOversampler2x::new(),
        }
    }

    fn reconfigure(&mut self, config: &ExciterAphexTiltConfig, tilt_gain_db: f64) {
        let sr = config.sample_rate_hz as f64;
        self.hp_detector.configure(config.tune_hz as f64, sr);
        self.dc_blocker.configure(sr);
        self.phase_shifter
            .configure(config.tune_hz as f64 * 0.85, sr);
        self.tilt_eq.configure(
            config.tilt_pivot_hz as f64,
            tilt_gain_db,
            config.tilt_slope as f64,
            sr,
        );
    }

    fn reset(&mut self) {
        self.hp_detector.reset();
        self.dc_blocker.reset();
        self.phase_shifter.reset();
        self.tilt_eq.reset();
        self.oversampler.reset();
    }

    fn process(
        &mut self,
        input: f64,
        config: &ExciterAphexTiltConfig,
        drive_lin: f64,
        harmonic_mix: f64,
        even_odd_balance: f64,
        bias: f64,
    ) -> (f64, f64) {
        let pre_sig = if config.tilt_position == TiltPosition::PreExciter {
            self.tilt_eq.process(input)
        } else {
            input
        };

        let hp = self.hp_detector.process(pre_sig);
        let shaped = match config.oversampling {
            OversamplingFactor::X1 => shape_harmonic_sample(hp, drive_lin, even_odd_balance, bias),
            OversamplingFactor::X2 => {
                let (s0, s1) = self.oversampler.upsample(hp);
                let y0 = shape_harmonic_sample(s0, drive_lin, even_odd_balance, bias);
                let y1 = shape_harmonic_sample(s1, drive_lin, even_odd_balance, bias);
                self.oversampler.downsample(y0, y1)
            }
        };

        let dc_clean = if config.dc_block_enabled {
            self.dc_blocker.process(shaped)
        } else {
            shaped
        };

        let phased = if config.phase_shift_enabled {
            self.phase_shifter.process(dc_clean)
        } else {
            dc_clean
        };

        let excited_branch = if config.tilt_position == TiltPosition::ExcitedPathOnly {
            self.tilt_eq.process(phased)
        } else {
            phased
        };

        let combined = pre_sig + excited_branch * harmonic_mix;
        let final_out = if config.tilt_position == TiltPosition::PostExciter {
            self.tilt_eq.process(combined)
        } else {
            combined
        };

        (final_out, excited_branch * harmonic_mix)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ExciterAphexTiltDsp {
    config: ExciterAphexTiltConfig,
    left: ExciterChannelState,
    right: ExciterChannelState,
    drive_smoother: OnePoleSmoother,
    harmonic_mix_smoother: OnePoleSmoother,
    even_odd_smoother: OnePoleSmoother,
    bias_smoother: OnePoleSmoother,
    output_trim_smoother: OnePoleSmoother,
    dry_wet_smoother: OnePoleSmoother,
    bypass_smoother: OnePoleSmoother,
    bypassed: bool,
    delta_listen: bool,
    frames_processed: u64,
    sanitized_input_count: u64,
    denormal_flush_count: u64,
    clip_count: u64,
    peak_input: f32,
    peak_output: f32,
    peak_excited: f32,
    rms_input_sq_sum: f64,
    rms_output_sq_sum: f64,
}

impl ExciterAphexTiltDsp {
    pub fn new(config: ExciterAphexTiltConfig) -> Result<Self, ExciterAphexTiltError> {
        config.validate()?;
        let smooth_coeff = compute_smooth_coeff(config.sample_rate_hz, config.smooth_ms);
        let bypass_coeff = compute_smooth_coeff(config.sample_rate_hz, config.bypass_ramp_ms);
        let right_tilt_db = match config.topology {
            ChannelTopology::StereoLinked => config.tilt_gain_db as f64,
            ChannelTopology::MidSide => config.side_tilt_gain_db as f64,
        };
        Ok(Self {
            config,
            left: ExciterChannelState::new(&config, config.tilt_gain_db as f64),
            right: ExciterChannelState::new(&config, right_tilt_db),
            drive_smoother: OnePoleSmoother::new(
                db_to_lin_f64(config.harmonic_drive_db as f64),
                smooth_coeff,
            ),
            harmonic_mix_smoother: OnePoleSmoother::new(config.harmonic_mix as f64, smooth_coeff),
            even_odd_smoother: OnePoleSmoother::new(config.even_odd_balance as f64, smooth_coeff),
            bias_smoother: OnePoleSmoother::new(config.bias as f64, smooth_coeff),
            output_trim_smoother: OnePoleSmoother::new(
                db_to_lin_f64(config.output_trim_db as f64),
                smooth_coeff,
            ),
            dry_wet_smoother: OnePoleSmoother::new(config.dry_wet as f64, smooth_coeff),
            bypass_smoother: OnePoleSmoother::new(1.0, bypass_coeff),
            bypassed: false,
            delta_listen: false,
            frames_processed: 0,
            sanitized_input_count: 0,
            denormal_flush_count: 0,
            clip_count: 0,
            peak_input: 0.0,
            peak_output: 0.0,
            peak_excited: 0.0,
            rms_input_sq_sum: 0.0,
            rms_output_sq_sum: 0.0,
        })
    }

    pub fn config(&self) -> ExciterAphexTiltConfig {
        self.config
    }

    pub fn update_config(
        &mut self,
        config: ExciterAphexTiltConfig,
    ) -> Result<(), ExciterAphexTiltError> {
        config.validate()?;
        let smooth_coeff = compute_smooth_coeff(config.sample_rate_hz, config.smooth_ms);
        let bypass_coeff = compute_smooth_coeff(config.sample_rate_hz, config.bypass_ramp_ms);
        let right_tilt_db = match config.topology {
            ChannelTopology::StereoLinked => config.tilt_gain_db as f64,
            ChannelTopology::MidSide => config.side_tilt_gain_db as f64,
        };
        self.left.reconfigure(&config, config.tilt_gain_db as f64);
        self.right.reconfigure(&config, right_tilt_db);
        self.drive_smoother.set_coeff(smooth_coeff);
        self.drive_smoother
            .set_target(db_to_lin_f64(config.harmonic_drive_db as f64));
        self.harmonic_mix_smoother.set_coeff(smooth_coeff);
        self.harmonic_mix_smoother
            .set_target(config.harmonic_mix as f64);
        self.even_odd_smoother.set_coeff(smooth_coeff);
        self.even_odd_smoother
            .set_target(config.even_odd_balance as f64);
        self.bias_smoother.set_coeff(smooth_coeff);
        self.bias_smoother.set_target(config.bias as f64);
        self.output_trim_smoother.set_coeff(smooth_coeff);
        self.output_trim_smoother
            .set_target(db_to_lin_f64(config.output_trim_db as f64));
        self.dry_wet_smoother.set_coeff(smooth_coeff);
        self.dry_wet_smoother.set_target(config.dry_wet as f64);
        self.bypass_smoother.set_coeff(bypass_coeff);
        self.config = config;
        Ok(())
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
        self.bypass_smoother
            .set_target(if bypassed { 0.0 } else { 1.0 });
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn set_delta_listen(&mut self, enabled: bool) {
        self.delta_listen = enabled;
    }

    pub fn is_delta_listen(&self) -> bool {
        self.delta_listen
    }

    pub fn snap_smoothing(&mut self) {
        self.drive_smoother.snap();
        self.harmonic_mix_smoother.snap();
        self.even_odd_smoother.snap();
        self.bias_smoother.snap();
        self.output_trim_smoother.snap();
        self.dry_wet_smoother.snap();
        self.bypass_smoother.snap();
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.snap_smoothing();
        self.reset_telemetry();
    }

    pub fn reset_telemetry(&mut self) {
        self.frames_processed = 0;
        self.sanitized_input_count = 0;
        self.denormal_flush_count = 0;
        self.clip_count = 0;
        self.peak_input = 0.0;
        self.peak_output = 0.0;
        self.peak_excited = 0.0;
        self.rms_input_sq_sum = 0.0;
        self.rms_output_sq_sum = 0.0;
    }

    fn apply_output_safety(&mut self, sample: f64) -> f64 {
        match self.config.output_safety {
            OutputSafety::Off => sample,
            OutputSafety::SoftLimit => {
                if sample.abs() > 0.98 {
                    self.clip_count += 1;
                }
                approx_tanh_f64(sample * 0.95) * 1.0526315789473684
            }
            OutputSafety::HardClip => {
                if sample > 1.0 {
                    self.clip_count += 1;
                    1.0
                } else if sample < -1.0 {
                    self.clip_count += 1;
                    -1.0
                } else {
                    sample
                }
            }
        }
    }

    pub fn process_sample_stereo(&mut self, raw_left: f32, raw_right: f32) -> (f32, f32) {
        let (in_l, bad_l, den_l) = sanitize_f32(raw_left);
        let (in_r, bad_r, den_r) = sanitize_f32(raw_right);
        if bad_l {
            self.sanitized_input_count += 1;
        }
        if bad_r {
            self.sanitized_input_count += 1;
        }
        if den_l {
            self.denormal_flush_count += 1;
        }
        if den_r {
            self.denormal_flush_count += 1;
        }

        let in_l_f64 = in_l as f64;
        let in_r_f64 = in_r as f64;
        let drive_lin = self.drive_smoother.next();
        let harmonic_mix = self.harmonic_mix_smoother.next();
        let even_odd = self.even_odd_smoother.next();
        let bias = self.bias_smoother.next();
        let out_trim = self.output_trim_smoother.next();
        let dry_wet = self.dry_wet_smoother.next();
        let bypass_gain = self.bypass_smoother.next();

        let (wet_l, wet_r, exc_l, exc_r) = match self.config.topology {
            ChannelTopology::StereoLinked => {
                let (wl, el) = self.left.process(
                    in_l_f64,
                    &self.config,
                    drive_lin,
                    harmonic_mix,
                    even_odd,
                    bias,
                );
                let (wr, er) = self.right.process(
                    in_r_f64,
                    &self.config,
                    drive_lin,
                    harmonic_mix,
                    even_odd,
                    bias,
                );
                (wl, wr, el, er)
            }
            ChannelTopology::MidSide => {
                let inv_sqrt2 = 1.0 / SQRT_2;
                let mid = (in_l_f64 + in_r_f64) * inv_sqrt2;
                let side = (in_l_f64 - in_r_f64) * inv_sqrt2;
                let (wm, em) =
                    self.left
                        .process(mid, &self.config, drive_lin, harmonic_mix, even_odd, bias);
                let (ws, es) =
                    self.right
                        .process(side, &self.config, drive_lin, harmonic_mix, even_odd, bias);
                (
                    (wm + ws) * inv_sqrt2,
                    (wm - ws) * inv_sqrt2,
                    (em + es) * inv_sqrt2,
                    (em - es) * inv_sqrt2,
                )
            }
        };

        let target_l = if self.delta_listen { exc_l } else { wet_l };
        let target_r = if self.delta_listen { exc_r } else { wet_r };

        let blended_l = (in_l_f64 * (1.0 - dry_wet) + target_l * dry_wet) * out_trim;
        let blended_r = (in_r_f64 * (1.0 - dry_wet) + target_r * dry_wet) * out_trim;

        let post_l = in_l_f64 * (1.0 - bypass_gain) + blended_l * bypass_gain;
        let post_r = in_r_f64 * (1.0 - bypass_gain) + blended_r * bypass_gain;

        let safe_l = self.apply_output_safety(post_l);
        let safe_r = self.apply_output_safety(post_r);

        let (out_l, _, out_den_l) = sanitize_f32(safe_l as f32);
        let (out_r, _, out_den_r) = sanitize_f32(safe_r as f32);
        if out_den_l {
            self.denormal_flush_count += 1;
        }
        if out_den_r {
            self.denormal_flush_count += 1;
        }

        let in_abs = in_l.abs().max(in_r.abs());
        let out_abs = out_l.abs().max(out_r.abs());
        let exc_abs = (exc_l.abs().max(exc_r.abs())) as f32;
        if in_abs > self.peak_input {
            self.peak_input = in_abs;
        }
        if out_abs > self.peak_output {
            self.peak_output = out_abs;
        }
        if exc_abs > self.peak_excited {
            self.peak_excited = exc_abs;
        }
        self.rms_input_sq_sum += 0.5 * (in_l_f64 * in_l_f64 + in_r_f64 * in_r_f64);
        self.rms_output_sq_sum +=
            0.5 * ((out_l as f64) * (out_l as f64) + (out_r as f64) * (out_r as f64));
        self.frames_processed += 1;

        (out_l, out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ExciterAphexTiltError> {
        if left.len() != right.len() {
            return Err(ExciterAphexTiltError::InvalidBufferLength);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample_stereo(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        buffer: &mut [f32],
        channels: usize,
    ) -> Result<(), ExciterAphexTiltError> {
        if channels != 1 && channels != 2 {
            return Err(ExciterAphexTiltError::InvalidChannelCount);
        }
        if !buffer.len().is_multiple_of(channels) {
            return Err(ExciterAphexTiltError::InvalidBufferLength);
        }
        if channels == 1 {
            let mut idx = 0;
            while idx < buffer.len() {
                let (out_l, _) = self.process_sample_stereo(buffer[idx], buffer[idx]);
                buffer[idx] = out_l;
                idx += 1;
            }
        } else {
            let mut idx = 0;
            while idx < buffer.len() {
                let (out_l, out_r) = self.process_sample_stereo(buffer[idx], buffer[idx + 1]);
                buffer[idx] = out_l;
                buffer[idx + 1] = out_r;
                idx += 2;
            }
        }
        Ok(())
    }

    pub fn tilt_magnitude_db_at(&self, freq_hz: f32) -> Result<f32, ExciterAphexTiltError> {
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= self.config.sample_rate_hz * 0.5 {
            return Err(ExciterAphexTiltError::InvalidQueryFrequency);
        }
        Ok(self
            .left
            .tilt_eq
            .magnitude_db_at(freq_hz as f64, self.config.sample_rate_hz as f64) as f32)
    }

    pub fn excited_hp_magnitude_db_at(&self, freq_hz: f32) -> Result<f32, ExciterAphexTiltError> {
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= self.config.sample_rate_hz * 0.5 {
            return Err(ExciterAphexTiltError::InvalidQueryFrequency);
        }
        Ok(self
            .left
            .hp_detector
            .magnitude_db_at(freq_hz as f64, self.config.sample_rate_hz as f64) as f32)
    }

    pub fn telemetry(&self) -> ExciterAphexTiltTelemetry {
        let rms_in = if self.frames_processed > 0 {
            approx_sqrt_f64(self.rms_input_sq_sum / (self.frames_processed as f64)) as f32
        } else {
            0.0
        };
        let rms_out = if self.frames_processed > 0 {
            approx_sqrt_f64(self.rms_output_sq_sum / (self.frames_processed as f64)) as f32
        } else {
            0.0
        };
        ExciterAphexTiltTelemetry {
            frames_processed: self.frames_processed,
            sanitized_input_count: self.sanitized_input_count,
            denormal_flush_count: self.denormal_flush_count,
            clip_count: self.clip_count,
            peak_input: self.peak_input,
            peak_output: self.peak_output,
            peak_excited: self.peak_excited,
            rms_input: rms_in,
            rms_output: rms_out,
            active_tilt_gain_db: self.config.tilt_gain_db,
            active_harmonic_mix: self.harmonic_mix_smoother.current as f32,
        }
    }
}
