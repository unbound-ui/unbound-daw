#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 8192;
const ALLPASS_STAGES: usize = 3;
const MIN_SAMPLE_RATE_HZ: f32 = 22_050.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_DELAY_MS: f32 = 0.5;
const MAX_DELAY_MS: f32 = 35.0;
const MIN_CROSSOVER_HZ: f32 = 60.0;
const MAX_CROSSOVER_HZ: f32 = 500.0;
const MIN_WIDTH: f32 = 0.0;
const MAX_WIDTH: f32 = 2.0;
const MIN_MIX: f32 = 0.0;
const MAX_MIX: f32 = 1.0;
const MIN_DAMPING_HZ: f32 = 1_500.0;
const MAX_DAMPING_HZ: f32 = 20_000.0;
const MAX_ABS_PAN_COMP_DB: f32 = 6.0;
const MIN_CORRELATION_FLOOR: f32 = -1.0;
const MAX_CORRELATION_FLOOR: f32 = 0.95;
const MIN_SMOOTHING_MS: f32 = 0.5;
const MAX_SMOOTHING_MS: f32 = 100.0;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;
const INV_LN2_F64: f64 = core::f64::consts::LOG2_E;
const EPS_F64: f64 = 1.0e-18;

#[inline]
fn clamp_f64(value: f64, lo: f64, hi: f64) -> f64 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

#[inline]
fn clamp_f32(value: f32, lo: f32, hi: f32) -> f32 {
    if value < lo {
        lo
    } else if value > hi {
        hi
    } else {
        value
    }
}

#[inline]
fn wrap_pi_f64(x: f64) -> f64 {
    let mut y = x;
    if y > PI_F64 || y < -PI_F64 {
        let k = ((y + PI_F64) / TAU_F64) as i64;
        y -= (k as f64) * TAU_F64;
        if y > PI_F64 {
            y -= TAU_F64;
        } else if y < -PI_F64 {
            y += TAU_F64;
        }
    }
    y
}

#[inline]
fn sin_f64(x: f64) -> f64 {
    let mut r = wrap_pi_f64(x);
    if r > 0.5 * PI_F64 {
        r = PI_F64 - r;
    } else if r < -0.5 * PI_F64 {
        r = -PI_F64 - r;
    }
    let x2 = r * r;
    let t3 = -1.666_666_666_666_666_6e-1;
    let t5 = 8.333_333_333_333_333e-3;
    let t7 = -1.984_126_984_126_984e-4;
    let t9 = 2.755_731_922_398_589_3e-6;
    let t11 = -2.505_210_838_544_172e-8;
    r * (1.0 + x2 * (t3 + x2 * (t5 + x2 * (t7 + x2 * (t9 + x2 * t11)))))
}

#[inline]
fn cos_f64(x: f64) -> f64 {
    sin_f64(x + 0.5 * PI_F64)
}

#[inline]
fn tan_safe_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -1.52, 1.52);
    let c = cos_f64(clamped);
    let denom = if c.abs() < 1.0e-6 { 1.0e-6 } else { c };
    sin_f64(clamped) / denom
}

#[inline]
fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(approx_bits);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    if y < 0.0 { 0.0 } else { y }
}

#[inline]
fn exp_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -80.0, 80.0);
    let k_f = clamped * INV_LN2_F64;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i32
    } else {
        (k_f - 0.5) as i32
    };
    let r = clamped - (k as f64) * LN2_F64;
    let r2 = r * r;
    let poly = 1.0
        + r
        + 0.5 * r2
        + r2 * r * (1.0 / 6.0)
        + r2 * r2 * (1.0 / 24.0)
        + r2 * r2 * r * (1.0 / 120.0)
        + r2 * r2 * r2 * (1.0 / 720.0);
    let exp_bits = ((k + 1023) as u64) << 52;
    poly * f64::from_bits(exp_bits)
}

#[inline]
fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -80.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let m = f64::from_bits(mant_bits);
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let series = u
        * (1.0
            + u2 * ((1.0 / 3.0)
                + u2 * ((1.0 / 5.0)
                    + u2 * ((1.0 / 7.0) + u2 * ((1.0 / 9.0) + u2 * (1.0 / 11.0))))));
    2.0 * series + (exp as f64) * LN2_F64
}

#[inline]
fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * (core::f64::consts::LN_10 / 20.0))
}

#[inline]
fn linear_to_db_f64(lin: f64) -> f64 {
    if lin <= 1.0e-10 {
        return -200.0;
    }
    20.0 * (ln_f64(lin) / core::f64::consts::LN_10)
}

#[inline]
fn smooth_coeff(sample_rate_hz: f64, time_ms: f64) -> f64 {
    let tau = (time_ms * 0.001).max(0.000_1);
    exp_f64(-1.0 / (sample_rate_hz * tau))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaasLeadChannel {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CombSafeMode {
    MonoSafeSide,
    BalancedAllPass,
    ClassicDamped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaasError {
    InvalidSampleRate,
    InvalidDelayMs,
    InvalidCrossoverHz,
    InvalidWidth,
    InvalidMix,
    InvalidDampingHz,
    InvalidPanCompDb,
    InvalidCorrelationFloor,
    InvalidMonoGuard,
    InvalidSmoothingMs,
    NonFiniteParameter,
    BufferLengthMismatch,
    InterleavedLengthOdd,
}

impl fmt::Display for HaasError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须在 22050.0 至 192000.0 Hz 之间且为有限值",
            Self::InvalidDelayMs => "哈斯延迟时间必须在 0.5 至 35.0 ms 之间且为有限值",
            Self::InvalidCrossoverHz => {
                "低频单声道分频点必须在 60.0 至 500.0 Hz 之间且小于奈奎斯特频率"
            }
            Self::InvalidWidth => "立体声宽度必须在 0.0 至 2.0 之间且为有限值",
            Self::InvalidMix => "干湿混合比必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidDampingHz => {
                "延迟尾部高频阻尼频率必须在 1500.0 至 20000.0 Hz 之间且小于奈奎斯特频率"
            }
            Self::InvalidPanCompDb => "优先效应声像补偿增益必须在 -6.0 至 6.0 dB 之间且为有限值",
            Self::InvalidCorrelationFloor => {
                "相位相关系数保护下限必须在 -1.0 至 0.95 之间且为有限值"
            }
            Self::InvalidMonoGuard => "单声道防梳状保护强度必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidSmoothingMs => "参数平滑时间常数必须在 0.5 至 100.0 ms 之间且为有限值",
            Self::NonFiniteParameter => "参数包含非有限值（NaN 或无穷大）",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
            Self::InterleavedLengthOdd => "交错立体声缓冲区长度必须为偶数",
        };
        f.write_str(msg)
    }
}

impl Error for HaasError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HaasCombSafeConfig {
    pub sample_rate_hz: f32,
    pub delay_ms: f32,
    pub mono_crossover_hz: f32,
    pub width: f32,
    pub mix: f32,
    pub damping_hz: f32,
    pub pan_compensation_db: f32,
    pub correlation_floor: f32,
    pub mono_guard_strength: f32,
    pub smoothing_ms: f32,
    pub lead_channel: HaasLeadChannel,
    pub mode: CombSafeMode,
    pub mono_guard_enabled: bool,
}

impl Default for HaasCombSafeConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            delay_ms: 11.5,
            mono_crossover_hz: 180.0,
            width: 1.0,
            mix: 0.75,
            damping_hz: 8_500.0,
            pan_compensation_db: -1.5,
            correlation_floor: 0.05,
            mono_guard_strength: 0.85,
            smoothing_ms: 12.0,
            lead_channel: HaasLeadChannel::Left,
            mode: CombSafeMode::MonoSafeSide,
            mono_guard_enabled: true,
        }
    }
}

impl HaasCombSafeConfig {
    pub fn validate(&self) -> Result<(), HaasError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(HaasError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.48;
        if !self.delay_ms.is_finite()
            || self.delay_ms < MIN_DELAY_MS
            || self.delay_ms > MAX_DELAY_MS
        {
            return Err(HaasError::InvalidDelayMs);
        }
        if !self.mono_crossover_hz.is_finite()
            || self.mono_crossover_hz < MIN_CROSSOVER_HZ
            || self.mono_crossover_hz > MAX_CROSSOVER_HZ
            || self.mono_crossover_hz >= nyquist
        {
            return Err(HaasError::InvalidCrossoverHz);
        }
        if !self.width.is_finite() || self.width < MIN_WIDTH || self.width > MAX_WIDTH {
            return Err(HaasError::InvalidWidth);
        }
        if !self.mix.is_finite() || self.mix < MIN_MIX || self.mix > MAX_MIX {
            return Err(HaasError::InvalidMix);
        }
        if !self.damping_hz.is_finite()
            || self.damping_hz < MIN_DAMPING_HZ
            || self.damping_hz > MAX_DAMPING_HZ
            || self.damping_hz >= nyquist
        {
            return Err(HaasError::InvalidDampingHz);
        }
        if !self.pan_compensation_db.is_finite()
            || self.pan_compensation_db < -MAX_ABS_PAN_COMP_DB
            || self.pan_compensation_db > MAX_ABS_PAN_COMP_DB
        {
            return Err(HaasError::InvalidPanCompDb);
        }
        if !self.correlation_floor.is_finite()
            || self.correlation_floor < MIN_CORRELATION_FLOOR
            || self.correlation_floor > MAX_CORRELATION_FLOOR
        {
            return Err(HaasError::InvalidCorrelationFloor);
        }
        if !self.mono_guard_strength.is_finite()
            || self.mono_guard_strength < 0.0
            || self.mono_guard_strength > 1.0
        {
            return Err(HaasError::InvalidMonoGuard);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(HaasError::InvalidSmoothingMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HaasTelemetrySnapshot {
    pub correlation: f32,
    pub mono_retention_ratio: f32,
    pub comb_risk_db: f32,
    pub applied_guard_gain: f32,
    pub effective_delay_ms: f32,
    pub width_active: f32,
    pub processed_frames: u64,
    pub non_finite_clamped: u64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleLowpass {
    a1: f64,
    b0: f64,
    z1: f64,
}

impl OnePoleLowpass {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let safe_fc = clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.48);
        let a1 = exp_f64(-TAU_F64 * safe_fc / sample_rate_hz);
        Self {
            a1,
            b0: 1.0 - a1,
            z1: 0.0,
        }
    }

    fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let safe_fc = clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.48);
        let a1 = exp_f64(-TAU_F64 * safe_fc / sample_rate_hz);
        self.a1 = a1;
        self.b0 = 1.0 - a1;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.a1 * self.z1;
        self.z1 = if y.is_finite() { y } else { 0.0 };
        self.z1
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn zero() -> Self {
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

    fn butterworth_lp(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let k = tan_safe_f64(
            PI_F64 * clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.48) / sample_rate_hz,
        );
        let k2 = k * k;
        let sqrt2 = core::f64::consts::SQRT_2;
        let norm = 1.0 / (1.0 + sqrt2 * k + k2);
        Self {
            b0: k2 * norm,
            b1: 2.0 * k2 * norm,
            b2: k2 * norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - sqrt2 * k + k2) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_hp(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let k = tan_safe_f64(
            PI_F64 * clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.48) / sample_rate_hz,
        );
        let k2 = k * k;
        let sqrt2 = core::f64::consts::SQRT_2;
        let norm = 1.0 / (1.0 + sqrt2 * k + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - sqrt2 * k + k2) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn allpass_second_order(sample_rate_hz: f64, center_hz: f64, q: f64) -> Self {
        let w0 = TAU_F64 * clamp_f64(center_hz, 40.0, sample_rate_hz * 0.48) / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let alpha = sin_f64(w0) / (2.0 * clamp_f64(q, 0.25, 4.0));
        let norm = 1.0 / (1.0 + alpha);
        Self {
            b0: (1.0 - alpha) * norm,
            b1: (-2.0 * cos_w0) * norm,
            b2: (1.0 + alpha) * norm,
            a1: (-2.0 * cos_w0) * norm,
            a2: (1.0 - alpha) * norm,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn copy_coeffs_from(&mut self, other: &Self) {
        self.b0 = other.b0;
        self.b1 = other.b1;
        self.b2 = other.b2;
        self.a1 = other.a1;
        self.a2 = other.a2;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        let next_z1 = self.b1 * x - self.a1 * y + self.z2;
        let next_z2 = self.b2 * x - self.a2 * y;
        self.z1 = if next_z1.is_finite() { next_z1 } else { 0.0 };
        self.z2 = if next_z2.is_finite() { next_z2 } else { 0.0 };
        if y.is_finite() { y } else { 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct LinkwitzRileySplit {
    lp_a: BiquadState,
    lp_b: BiquadState,
    hp_a: BiquadState,
    hp_b: BiquadState,
}

impl LinkwitzRileySplit {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let lp = BiquadState::butterworth_lp(sample_rate_hz, cutoff_hz);
        let hp = BiquadState::butterworth_hp(sample_rate_hz, cutoff_hz);
        Self {
            lp_a: lp,
            lp_b: lp,
            hp_a: hp,
            hp_b: hp,
        }
    }

    fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        let lp = BiquadState::butterworth_lp(sample_rate_hz, cutoff_hz);
        let hp = BiquadState::butterworth_hp(sample_rate_hz, cutoff_hz);
        self.lp_a.copy_coeffs_from(&lp);
        self.lp_b.copy_coeffs_from(&lp);
        self.hp_a.copy_coeffs_from(&hp);
        self.hp_b.copy_coeffs_from(&hp);
    }

    #[inline]
    fn split(&mut self, x: f64) -> (f64, f64) {
        let low = self.lp_b.process(self.lp_a.process(x));
        let high = self.hp_b.process(self.hp_a.process(x));
        (low, high)
    }

    fn reset(&mut self) {
        self.lp_a.reset();
        self.lp_b.reset();
        self.hp_a.reset();
        self.hp_b.reset();
    }
}

#[derive(Debug, Clone)]
struct FractionalDelayLine {
    buf: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl FractionalDelayLine {
    fn new() -> Self {
        Self {
            buf: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    #[inline]
    fn write(&mut self, sample: f64) {
        let safe = if sample.is_finite() {
            sample as f32
        } else {
            0.0
        };
        self.buf[self.write_pos] = safe;
        self.write_pos = (self.write_pos + 1) & (MAX_DELAY_SAMPLES - 1);
    }

    #[inline]
    fn read_cubic(&self, delay_samples: f64) -> f64 {
        let max_delay = (MAX_DELAY_SAMPLES - 4) as f64;
        let d = clamp_f64(delay_samples, 1.0, max_delay);
        let d_int = d as usize;
        let frac = d - (d_int as f64);
        let base = (self.write_pos + MAX_DELAY_SAMPLES - 1 - d_int) & (MAX_DELAY_SAMPLES - 1);
        let i0 = (base + 1) & (MAX_DELAY_SAMPLES - 1);
        let i1 = base;
        let i2 = (base + MAX_DELAY_SAMPLES - 1) & (MAX_DELAY_SAMPLES - 1);
        let i3 = (base + MAX_DELAY_SAMPLES - 2) & (MAX_DELAY_SAMPLES - 1);
        let y0 = self.buf[i0] as f64;
        let y1 = self.buf[i1] as f64;
        let y2 = self.buf[i2] as f64;
        let y3 = self.buf[i3] as f64;
        let a0 = y3 - y2 - y0 + y1;
        let a1 = y0 - y1 - a0;
        let a2 = y2 - y0;
        let a3 = y1;
        ((a0 * frac + a1) * frac + a2) * frac + a3
    }

    fn reset(&mut self) {
        self.buf = [0.0; MAX_DELAY_SAMPLES];
        self.write_pos = 0;
    }
}

#[derive(Debug, Clone)]
pub struct StereoHaasCombSafeWidener {
    config: HaasCombSafeConfig,
    split_l: LinkwitzRileySplit,
    split_r: LinkwitzRileySplit,
    delay_line: FractionalDelayLine,
    allpass_a: [BiquadState; ALLPASS_STAGES],
    allpass_b: [BiquadState; ALLPASS_STAGES],
    damping_lp: OnePoleLowpass,
    smooth_alpha: f64,
    current_delay_samples: f64,
    target_delay_samples: f64,
    current_width: f64,
    target_width: f64,
    current_mix: f64,
    target_mix: f64,
    current_guard_gain: f64,
    current_pan_comp_lin: f64,
    target_pan_comp_lin: f64,
    meter_alpha: f64,
    ema_ll: f64,
    ema_rr: f64,
    ema_lr: f64,
    ema_mono_sq: f64,
    ema_stereo_sq: f64,
    processed_frames: u64,
    non_finite_clamped: u64,
}

impl StereoHaasCombSafeWidener {
    pub fn new(config: HaasCombSafeConfig) -> Result<Self, HaasError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let target_delay_samples = clamp_f64(
            (config.delay_ms as f64) * 0.001 * sr,
            1.0,
            (MAX_DELAY_SAMPLES - 4) as f64,
        );
        let smooth_alpha = smooth_coeff(sr, config.smoothing_ms as f64);
        let meter_alpha = smooth_coeff(sr, 45.0);
        let pan_comp_lin = db_to_linear_f64(config.pan_compensation_db as f64);
        let allpass_a = Self::build_allpass_bank(sr, false);
        let allpass_b = Self::build_allpass_bank(sr, true);
        Ok(Self {
            config,
            split_l: LinkwitzRileySplit::new(sr, config.mono_crossover_hz as f64),
            split_r: LinkwitzRileySplit::new(sr, config.mono_crossover_hz as f64),
            delay_line: FractionalDelayLine::new(),
            allpass_a,
            allpass_b,
            damping_lp: OnePoleLowpass::new(sr, config.damping_hz as f64),
            smooth_alpha,
            current_delay_samples: target_delay_samples,
            target_delay_samples,
            current_width: config.width as f64,
            target_width: config.width as f64,
            current_mix: config.mix as f64,
            target_mix: config.mix as f64,
            current_guard_gain: 1.0,
            current_pan_comp_lin: pan_comp_lin,
            target_pan_comp_lin: pan_comp_lin,
            meter_alpha,
            ema_ll: 0.0,
            ema_rr: 0.0,
            ema_lr: 0.0,
            ema_mono_sq: 0.0,
            ema_stereo_sq: 0.0,
            processed_frames: 0,
            non_finite_clamped: 0,
        })
    }

    fn build_allpass_bank(sample_rate_hz: f64, secondary: bool) -> [BiquadState; ALLPASS_STAGES] {
        let freqs = if secondary {
            [430.0, 1_370.0, 3_620.0]
        } else {
            [590.0, 1_840.0, 4_790.0]
        };
        let qs = if secondary {
            [0.72, 0.85, 0.68]
        } else {
            [0.78, 0.92, 0.74]
        };
        let mut bank = [BiquadState::zero(); ALLPASS_STAGES];
        let mut idx = 0;
        while idx < ALLPASS_STAGES {
            bank[idx] = BiquadState::allpass_second_order(sample_rate_hz, freqs[idx], qs[idx]);
            idx += 1;
        }
        bank
    }

    fn update_allpass_bank(
        bank: &mut [BiquadState; ALLPASS_STAGES],
        sample_rate_hz: f64,
        secondary: bool,
    ) {
        let target = Self::build_allpass_bank(sample_rate_hz, secondary);
        let mut idx = 0;
        while idx < ALLPASS_STAGES {
            bank[idx].copy_coeffs_from(&target[idx]);
            idx += 1;
        }
    }

    pub fn config(&self) -> HaasCombSafeConfig {
        self.config
    }

    pub fn update_config(&mut self, config: HaasCombSafeConfig) -> Result<(), HaasError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        let sr_changed = (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 0.5;
        self.config = config;
        self.split_l.update(sr, config.mono_crossover_hz as f64);
        self.split_r.update(sr, config.mono_crossover_hz as f64);
        self.damping_lp.update(sr, config.damping_hz as f64);
        if sr_changed {
            Self::update_allpass_bank(&mut self.allpass_a, sr, false);
            Self::update_allpass_bank(&mut self.allpass_b, sr, true);
            self.meter_alpha = smooth_coeff(sr, 45.0);
        }
        self.smooth_alpha = smooth_coeff(sr, config.smoothing_ms as f64);
        self.target_delay_samples = clamp_f64(
            (config.delay_ms as f64) * 0.001 * sr,
            1.0,
            (MAX_DELAY_SAMPLES - 4) as f64,
        );
        self.target_width = config.width as f64;
        self.target_mix = config.mix as f64;
        self.target_pan_comp_lin = db_to_linear_f64(config.pan_compensation_db as f64);
        Ok(())
    }

    pub fn set_delay_ms(&mut self, delay_ms: f32) -> Result<(), HaasError> {
        if !delay_ms.is_finite() || !(MIN_DELAY_MS..=MAX_DELAY_MS).contains(&delay_ms) {
            return Err(HaasError::InvalidDelayMs);
        }
        self.config.delay_ms = delay_ms;
        self.target_delay_samples = clamp_f64(
            (delay_ms as f64) * 0.001 * (self.config.sample_rate_hz as f64),
            1.0,
            (MAX_DELAY_SAMPLES - 4) as f64,
        );
        Ok(())
    }

    pub fn set_width(&mut self, width: f32) -> Result<(), HaasError> {
        if !width.is_finite() || !(MIN_WIDTH..=MAX_WIDTH).contains(&width) {
            return Err(HaasError::InvalidWidth);
        }
        self.config.width = width;
        self.target_width = width as f64;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), HaasError> {
        if !mix.is_finite() || !(MIN_MIX..=MAX_MIX).contains(&mix) {
            return Err(HaasError::InvalidMix);
        }
        self.config.mix = mix;
        self.target_mix = mix as f64;
        Ok(())
    }

    pub fn set_mode(&mut self, mode: CombSafeMode) {
        self.config.mode = mode;
    }

    pub fn set_lead_channel(&mut self, lead: HaasLeadChannel) {
        self.config.lead_channel = lead;
    }

    pub fn reset(&mut self) {
        self.split_l.reset();
        self.split_r.reset();
        self.delay_line.reset();
        let mut idx = 0;
        while idx < ALLPASS_STAGES {
            self.allpass_a[idx].reset();
            self.allpass_b[idx].reset();
            idx += 1;
        }
        self.damping_lp.reset();
        self.current_delay_samples = self.target_delay_samples;
        self.current_width = self.target_width;
        self.current_mix = self.target_mix;
        self.current_guard_gain = 1.0;
        self.current_pan_comp_lin = self.target_pan_comp_lin;
        self.ema_ll = 0.0;
        self.ema_rr = 0.0;
        self.ema_lr = 0.0;
        self.ema_mono_sq = 0.0;
        self.ema_stereo_sq = 0.0;
        self.processed_frames = 0;
        self.non_finite_clamped = 0;
    }

    #[inline]
    fn sanitize_input(&mut self, x: f32) -> f64 {
        if x.is_finite() {
            x as f64
        } else {
            self.non_finite_clamped = self.non_finite_clamped.saturating_add(1);
            0.0
        }
    }

    #[inline]
    fn run_allpass_chain(bank: &mut [BiquadState; ALLPASS_STAGES], input: f64) -> f64 {
        let mut s = input;
        let mut idx = 0;
        while idx < ALLPASS_STAGES {
            s = bank[idx].process(s);
            idx += 1;
        }
        s
    }

    #[inline]
    fn current_correlation_f64(&self) -> f64 {
        let denom = sqrt_f64(self.ema_ll * self.ema_rr);
        if denom < EPS_F64 {
            1.0
        } else {
            clamp_f64(self.ema_lr / denom, -1.0, 1.0)
        }
    }

    #[inline]
    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let in_l = self.sanitize_input(left);
        let in_r = self.sanitize_input(right);

        let a = self.smooth_alpha;
        let one_minus_a = 1.0 - a;
        self.current_delay_samples =
            a * self.current_delay_samples + one_minus_a * self.target_delay_samples;
        self.current_width = a * self.current_width + one_minus_a * self.target_width;
        self.current_mix = a * self.current_mix + one_minus_a * self.target_mix;
        self.current_pan_comp_lin =
            a * self.current_pan_comp_lin + one_minus_a * self.target_pan_comp_lin;

        let (low_l, high_l) = self.split_l.split(in_l);
        let (low_r, high_r) = self.split_r.split(in_r);

        let low_mono = 0.5 * (low_l + low_r);
        let high_mid = 0.5 * (high_l + high_r);
        let high_side = 0.5 * (high_l - high_r);

        let source_for_delay = match self.config.lead_channel {
            HaasLeadChannel::Left => high_mid + 0.35 * high_side,
            HaasLeadChannel::Right => high_mid - 0.35 * high_side,
        };
        self.delay_line.write(source_for_delay);
        let delayed_raw = self.delay_line.read_cubic(self.current_delay_samples);
        let delayed_damped = self.damping_lp.process(delayed_raw);

        let guard_target = if self.config.mono_guard_enabled {
            let corr = self.current_correlation_f64();
            let floor = self.config.correlation_floor as f64;
            if corr < floor {
                let deficit = clamp_f64((floor - corr) / (floor + 1.0).max(0.1), 0.0, 1.0);
                clamp_f64(
                    1.0 - deficit * (self.config.mono_guard_strength as f64),
                    0.12,
                    1.0,
                )
            } else {
                1.0
            }
        } else {
            1.0
        };
        self.current_guard_gain = a * self.current_guard_gain + one_minus_a * guard_target;

        let sign = match self.config.lead_channel {
            HaasLeadChannel::Left => 1.0,
            HaasLeadChannel::Right => -1.0,
        };

        let (wet_high_l, wet_high_r) = match self.config.mode {
            CombSafeMode::MonoSafeSide => {
                let diffused = Self::run_allpass_chain(&mut self.allpass_a, delayed_damped);
                let side_haas =
                    sign * diffused * 0.45 * self.current_width * self.current_guard_gain;
                let total_side = high_side * self.current_width + side_haas;
                (high_mid + total_side, high_mid - total_side)
            }
            CombSafeMode::BalancedAllPass => {
                let diff_a = Self::run_allpass_chain(&mut self.allpass_a, delayed_damped);
                let diff_b = Self::run_allpass_chain(&mut self.allpass_b, high_mid);
                let side_inject =
                    sign * diff_a * 0.40 * self.current_width * self.current_guard_gain;
                let mid_phase_blend = high_mid * 0.72 + diff_b * 0.28;
                let total_side = high_side * self.current_width + side_inject;
                let mut out_l = mid_phase_blend + total_side;
                let mut out_r = mid_phase_blend - total_side;
                if matches!(self.config.lead_channel, HaasLeadChannel::Left) {
                    out_l *= self.current_pan_comp_lin;
                } else {
                    out_r *= self.current_pan_comp_lin;
                }
                (out_l, out_r)
            }
            CombSafeMode::ClassicDamped => {
                let diffused = Self::run_allpass_chain(&mut self.allpass_a, delayed_damped);
                let side_scale = 0.55 * self.current_width * self.current_guard_gain;
                let base_l = high_mid + high_side * self.current_width;
                let base_r = high_mid - high_side * self.current_width;
                match self.config.lead_channel {
                    HaasLeadChannel::Left => (
                        base_l * self.current_pan_comp_lin,
                        base_r + side_scale * (diffused - high_mid * 0.5),
                    ),
                    HaasLeadChannel::Right => (
                        base_l + side_scale * (diffused - high_mid * 0.5),
                        base_r * self.current_pan_comp_lin,
                    ),
                }
            }
        };

        let wet_l = low_mono + wet_high_l;
        let wet_r = low_mono + wet_high_r;
        let m = self.current_mix;
        let out_l = (1.0 - m) * in_l + m * wet_l;
        let out_r = (1.0 - m) * in_r + m * wet_r;

        let ma = self.meter_alpha;
        let oma = 1.0 - ma;
        let mono_sum = 0.5 * (out_l + out_r);
        let stereo_pow = 0.5 * (out_l * out_l + out_r * out_r);
        self.ema_ll = ma * self.ema_ll + oma * (out_l * out_l);
        self.ema_rr = ma * self.ema_rr + oma * (out_r * out_r);
        self.ema_lr = ma * self.ema_lr + oma * (out_l * out_r);
        self.ema_mono_sq = ma * self.ema_mono_sq + oma * (mono_sum * mono_sum);
        self.ema_stereo_sq = ma * self.ema_stereo_sq + oma * stereo_pow;
        self.processed_frames = self.processed_frames.saturating_add(1);

        let final_l = if out_l.is_finite() { out_l as f32 } else { 0.0 };
        let final_r = if out_r.is_finite() { out_r as f32 } else { 0.0 };
        (final_l, final_r)
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HaasError> {
        if left.len() != right.len() {
            return Err(HaasError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (ol, or) = self.process_sample(left[idx], right[idx]);
            left[idx] = ol;
            right[idx] = or;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(&mut self, buffer: &mut [f32]) -> Result<(), HaasError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(HaasError::InterleavedLengthOdd);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (ol, or) = self.process_sample(buffer[idx], buffer[idx + 1]);
            buffer[idx] = ol;
            buffer[idx + 1] = or;
            idx += 2;
        }
        Ok(())
    }

    pub fn estimate_first_comb_notch_hz(&self) -> f32 {
        let delay_sec = (self.config.delay_ms as f64) * 0.001;
        if delay_sec <= 1.0e-6 {
            return 0.0;
        }
        (0.5 / delay_sec) as f32
    }

    pub fn estimate_comb_safe_score(&self) -> f32 {
        let snap = self.telemetry();
        let mode_bonus = match self.config.mode {
            CombSafeMode::MonoSafeSide => 1.0,
            CombSafeMode::BalancedAllPass => 0.85,
            CombSafeMode::ClassicDamped => 0.65,
        };
        let retention = clamp_f64(snap.mono_retention_ratio as f64, 0.0, 1.0);
        let corr_norm = clamp_f64(((snap.correlation as f64) + 1.0) * 0.5, 0.0, 1.0);
        clamp_f32(
            (0.45 * retention + 0.35 * corr_norm + 0.20 * mode_bonus) as f32,
            0.0,
            1.0,
        )
    }

    pub fn telemetry(&self) -> HaasTelemetrySnapshot {
        let corr = self.current_correlation_f64();
        let retention = if self.ema_stereo_sq > EPS_F64 {
            clamp_f64(sqrt_f64(self.ema_mono_sq / self.ema_stereo_sq), 0.0, 1.0)
        } else {
            1.0
        };
        let comb_risk_db = match self.config.mode {
            CombSafeMode::MonoSafeSide => 0.0,
            CombSafeMode::BalancedAllPass => {
                let raw = -linear_to_db_f64(retention.max(0.25)) * 0.35;
                clamp_f64(raw, 0.0, 18.0)
            }
            CombSafeMode::ClassicDamped => {
                let raw = -linear_to_db_f64(retention.max(0.1));
                clamp_f64(raw, 0.0, 30.0)
            }
        };
        let effective_delay_ms =
            (self.current_delay_samples / (self.config.sample_rate_hz as f64)) * 1000.0;
        HaasTelemetrySnapshot {
            correlation: corr as f32,
            mono_retention_ratio: retention as f32,
            comb_risk_db: comb_risk_db as f32,
            applied_guard_gain: self.current_guard_gain as f32,
            effective_delay_ms: effective_delay_ms as f32,
            width_active: self.current_width as f32,
            processed_frames: self.processed_frames,
            non_finite_clamped: self.non_finite_clamped,
        }
    }
}

#[cfg(test)]
mod tests;
