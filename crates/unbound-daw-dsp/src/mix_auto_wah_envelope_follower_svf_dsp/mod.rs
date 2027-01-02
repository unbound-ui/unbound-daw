#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI: f64 = core::f64::consts::PI;
const LN2: f64 = core::f64::consts::LN_2;

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn sanitize_f64(x: f64, fallback: f64) -> f64 {
    if x.is_finite() { x } else { fallback }
}

fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn ldexp_pow2(exp: i32) -> f64 {
    if exp < -1022 {
        return 0.0;
    }
    if exp > 1023 {
        return f64::INFINITY;
    }
    let bits = ((exp + 1023) as u64) << 52;
    f64::from_bits(bits)
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            f64::INFINITY
        } else {
            0.0
        };
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -709.0 {
        return 0.0;
    }
    let k = round_to_i64(x / LN2) as i32;
    let r = x - (k as f64) * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 18 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    sum * ldexp_pow2(k)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 52) & 0x7ff) as i32) - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023_u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    let mut k = exp;
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut n = 1;
    while n <= 12 {
        term *= t2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (k as f64) * LN2
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = f64::from_bits((x.to_bits() >> 1) + (1023_u64 << 51));
    let mut i = 0;
    while i < 6 {
        guess = 0.5 * (guess + x / guess);
        i += 1;
    }
    guess
}

fn sin_cos_small(x: f64) -> (f64, f64) {
    let x2 = x * x;
    let mut s_term = x;
    let mut s_sum = x;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut n = 1;
    while n <= 10 {
        let k = 2 * n;
        c_term *= -x2 / (((k - 1) * k) as f64);
        c_sum += c_term;
        s_term *= -x2 / ((k * (k + 1)) as f64);
        s_sum += s_term;
        n += 1;
    }
    (s_sum, c_sum)
}

fn tan_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, 1.0e-6, 0.495 * PI);
    if clamped > 0.25 * PI {
        let (s, c) = sin_cos_small(0.5 * PI - clamped);
        if abs_f64(s) < 1.0e-12 { 1.0e12 } else { c / s }
    } else {
        let (s, c) = sin_cos_small(clamped);
        if abs_f64(c) < 1.0e-12 { 1.0e12 } else { s / c }
    }
}

fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { 1.0 } else { -1.0 };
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
    exp_f64(db * (LN2 / 6.020599913279624))
}

fn one_pole_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 1.0;
    }
    let tau_samples = (time_ms * 0.001) * sample_rate_hz;
    clamp_f64(1.0 - exp_f64(-1.0 / tau_samples), 0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoWahFilterMode {
    LowPass,
    BandPass,
    HighPass,
    Notch,
    Peak,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepDirection {
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepCurve {
    Linear,
    Exponential,
    SCurve,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AutoWahError {
    InvalidSampleRate { value: f64 },
    InvalidBaseCutoff { value: f64 },
    InvalidMaxCutoff { value: f64 },
    CutoffOrderViolation { base_hz: f64, max_hz: f64 },
    CutoffExceedsNyquist { max_hz: f64, nyquist_limit_hz: f64 },
    InvalidResonance { value: f64 },
    InvalidSensitivity { value: f64 },
    InvalidSensitivitySmoothMs { value: f64 },
    InvalidAttackMs { value: f64 },
    InvalidReleaseMs { value: f64 },
    InvalidDriveDb { value: f64 },
    InvalidMix { value: f64 },
    InvalidOutputGainDb { value: f64 },
}

impl fmt::Display for AutoWahError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Self::InvalidSampleRate { value } => {
                write!(
                    f,
                    "采样率参数无效：{}，必须位于有限正值区间 8000..=384000 赫兹",
                    value
                )
            }
            Self::InvalidBaseCutoff { value } => {
                write!(f, "起始截止频率无效：{}，必须为有限值且至少 20 赫兹", value)
            }
            Self::InvalidMaxCutoff { value } => {
                write!(f, "最大截止频率无效：{}，必须为有限值且大于 20 赫兹", value)
            }
            Self::CutoffOrderViolation { base_hz, max_hz } => {
                write!(
                    f,
                    "频率范围顺序错误：起始频率 {} 赫兹必须小于最大频率 {} 赫兹",
                    base_hz, max_hz
                )
            }
            Self::CutoffExceedsNyquist {
                max_hz,
                nyquist_limit_hz,
            } => {
                write!(
                    f,
                    "最大截止频率 {} 赫兹超出奈奎斯特安全上限 {} 赫兹",
                    max_hz, nyquist_limit_hz
                )
            }
            Self::InvalidResonance { value } => {
                write!(f, "共振品质因数无效：{}，必须位于 0.5..=20.0 之间", value)
            }
            Self::InvalidSensitivity { value } => {
                write!(f, "包络灵敏度无效：{}，必须位于 0.0..=4.0 之间", value)
            }
            Self::InvalidSensitivitySmoothMs { value } => {
                write!(
                    f,
                    "灵敏度平滑时间无效：{}，必须位于 0.0..=500.0 毫秒之间",
                    value
                )
            }
            Self::InvalidAttackMs { value } => {
                write!(
                    f,
                    "包络启动时间无效：{}，必须位于 0.1..=500.0 毫秒之间",
                    value
                )
            }
            Self::InvalidReleaseMs { value } => {
                write!(
                    f,
                    "包络释放时间无效：{}，必须位于 1.0..=2000.0 毫秒之间",
                    value
                )
            }
            Self::InvalidDriveDb { value } => {
                write!(
                    f,
                    "输入驱动增益无效：{}，必须位于 -12.0..=24.0 分贝之间",
                    value
                )
            }
            Self::InvalidMix { value } => {
                write!(f, "干湿混合比无效：{}，必须位于 0.0..=1.0 之间", value)
            }
            Self::InvalidOutputGainDb { value } => {
                write!(
                    f,
                    "输出补偿增益无效：{}，必须位于 -24.0..=24.0 分贝之间",
                    value
                )
            }
        }
    }
}

impl Error for AutoWahError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoWahConfig {
    pub sample_rate_hz: f64,
    pub mode: AutoWahFilterMode,
    pub direction: SweepDirection,
    pub detector: DetectorMode,
    pub curve: SweepCurve,
    pub base_cutoff_hz: f64,
    pub max_cutoff_hz: f64,
    pub resonance_q: f64,
    pub sensitivity: f64,
    pub sensitivity_smooth_ms: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub drive_db: f64,
    pub mix: f64,
    pub output_gain_db: f64,
}

impl Default for AutoWahConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: AutoWahFilterMode::BandPass,
            direction: SweepDirection::Up,
            detector: DetectorMode::Peak,
            curve: SweepCurve::Exponential,
            base_cutoff_hz: 220.0,
            max_cutoff_hz: 3_600.0,
            resonance_q: 3.5,
            sensitivity: 1.5,
            sensitivity_smooth_ms: 25.0,
            attack_ms: 4.0,
            release_ms: 120.0,
            drive_db: 0.0,
            mix: 1.0,
            output_gain_db: 0.0,
        }
    }
}

impl AutoWahConfig {
    pub fn validate(&self) -> Result<(), AutoWahError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(AutoWahError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if !self.base_cutoff_hz.is_finite() || self.base_cutoff_hz < 20.0 {
            return Err(AutoWahError::InvalidBaseCutoff {
                value: self.base_cutoff_hz,
            });
        }
        if !self.max_cutoff_hz.is_finite() || self.max_cutoff_hz <= 20.0 {
            return Err(AutoWahError::InvalidMaxCutoff {
                value: self.max_cutoff_hz,
            });
        }
        if self.base_cutoff_hz >= self.max_cutoff_hz {
            return Err(AutoWahError::CutoffOrderViolation {
                base_hz: self.base_cutoff_hz,
                max_hz: self.max_cutoff_hz,
            });
        }
        let nyquist_limit_hz = self.sample_rate_hz * 0.48;
        if self.max_cutoff_hz > nyquist_limit_hz {
            return Err(AutoWahError::CutoffExceedsNyquist {
                max_hz: self.max_cutoff_hz,
                nyquist_limit_hz,
            });
        }
        if !self.resonance_q.is_finite() || self.resonance_q < 0.5 || self.resonance_q > 20.0 {
            return Err(AutoWahError::InvalidResonance {
                value: self.resonance_q,
            });
        }
        if !self.sensitivity.is_finite() || self.sensitivity < 0.0 || self.sensitivity > 4.0 {
            return Err(AutoWahError::InvalidSensitivity {
                value: self.sensitivity,
            });
        }
        if !self.sensitivity_smooth_ms.is_finite()
            || self.sensitivity_smooth_ms < 0.0
            || self.sensitivity_smooth_ms > 500.0
        {
            return Err(AutoWahError::InvalidSensitivitySmoothMs {
                value: self.sensitivity_smooth_ms,
            });
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.1 || self.attack_ms > 500.0 {
            return Err(AutoWahError::InvalidAttackMs {
                value: self.attack_ms,
            });
        }
        if !self.release_ms.is_finite() || self.release_ms < 1.0 || self.release_ms > 2_000.0 {
            return Err(AutoWahError::InvalidReleaseMs {
                value: self.release_ms,
            });
        }
        if !self.drive_db.is_finite() || self.drive_db < -12.0 || self.drive_db > 24.0 {
            return Err(AutoWahError::InvalidDriveDb {
                value: self.drive_db,
            });
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(AutoWahError::InvalidMix { value: self.mix });
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < -24.0
            || self.output_gain_db > 24.0
        {
            return Err(AutoWahError::InvalidOutputGainDb {
                value: self.output_gain_db,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoWahTelemetry {
    pub envelope_level: f64,
    pub smoothed_sensitivity: f64,
    pub normalized_sweep: f64,
    pub cutoff_hz: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct SensitivitySmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl SensitivitySmoother {
    pub fn new(initial: f64, smooth_ms: f64, sample_rate_hz: f64) -> Self {
        let clamped = clamp_f64(sanitize_f64(initial, 1.0), 0.0, 4.0);
        Self {
            current: clamped,
            target: clamped,
            coeff: one_pole_coeff(smooth_ms, sample_rate_hz),
        }
    }

    pub fn set_target(&mut self, target: f64) {
        self.target = clamp_f64(sanitize_f64(target, self.target), 0.0, 4.0);
    }

    pub fn set_time_ms(&mut self, smooth_ms: f64, sample_rate_hz: f64) {
        self.coeff = one_pole_coeff(smooth_ms, sample_rate_hz);
    }

    pub fn next(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        self.current
    }

    pub fn current(&self) -> f64 {
        self.current
    }

    pub fn reset(&mut self, value: f64) {
        let clamped = clamp_f64(sanitize_f64(value, self.target), 0.0, 4.0);
        self.current = clamped;
        self.target = clamped;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EnvelopeFollower {
    state: f64,
    attack_coeff: f64,
    release_coeff: f64,
    mode: DetectorMode,
}

impl EnvelopeFollower {
    pub fn new(mode: DetectorMode, attack_ms: f64, release_ms: f64, sample_rate_hz: f64) -> Self {
        Self {
            state: 0.0,
            attack_coeff: one_pole_coeff(attack_ms, sample_rate_hz),
            release_coeff: one_pole_coeff(release_ms, sample_rate_hz),
            mode,
        }
    }

    pub fn configure(
        &mut self,
        mode: DetectorMode,
        attack_ms: f64,
        release_ms: f64,
        sample_rate_hz: f64,
    ) {
        self.mode = mode;
        self.attack_coeff = one_pole_coeff(attack_ms, sample_rate_hz);
        self.release_coeff = one_pole_coeff(release_ms, sample_rate_hz);
    }

    pub fn process(&mut self, sample: f64) -> f64 {
        let clean = sanitize_f64(sample, 0.0);
        let input = match self.mode {
            DetectorMode::Peak => abs_f64(clean),
            DetectorMode::Rms => clean * clean,
        };
        let coeff = if input > self.state {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.state = clamp_f64(self.state + coeff * (input - self.state), 0.0, 64.0);
        match self.mode {
            DetectorMode::Peak => self.state,
            DetectorMode::Rms => sqrt_f64(self.state),
        }
    }

    pub fn current_level(&self) -> f64 {
        match self.mode {
            DetectorMode::Peak => self.state,
            DetectorMode::Rms => sqrt_f64(self.state),
        }
    }

    pub fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ZdfSvfCore {
    ic1eq: f64,
    ic2eq: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    g: f64,
    k: f64,
    cutoff_hz: f64,
}

impl ZdfSvfCore {
    pub fn new(sample_rate_hz: f64, cutoff_hz: f64, resonance_q: f64) -> Self {
        let mut core = Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            g: 0.0,
            k: 0.0,
            cutoff_hz,
        };
        core.update(sample_rate_hz, cutoff_hz, resonance_q);
        core
    }

    pub fn update(&mut self, sample_rate_hz: f64, cutoff_hz: f64, resonance_q: f64) {
        let nyquist_limit = sample_rate_hz * 0.48;
        let fc = clamp_f64(sanitize_f64(cutoff_hz, 400.0), 20.0, nyquist_limit);
        let q = clamp_f64(sanitize_f64(resonance_q, 1.0), 0.5, 20.0);
        let g = tan_f64(PI * fc / sample_rate_hz);
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        self.g = g;
        self.k = k;
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = a3;
        self.cutoff_hz = fc;
    }

    pub fn process(&mut self, input: f64, mode: AutoWahFilterMode) -> f64 {
        let v0 = sanitize_f64(input, 0.0);
        let v3 = v0 - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = sanitize_f64(2.0 * v1 - self.ic1eq, 0.0);
        self.ic2eq = sanitize_f64(2.0 * v2 - self.ic2eq, 0.0);
        let out = match mode {
            AutoWahFilterMode::LowPass => v2,
            AutoWahFilterMode::BandPass => v1,
            AutoWahFilterMode::HighPass => v0 - self.k * v1 - v2,
            AutoWahFilterMode::Notch => v0 - self.k * v1,
            AutoWahFilterMode::Peak => 2.0 * v2 - v0 + self.k * v1,
        };
        sanitize_f64(out, 0.0)
    }

    pub fn cutoff_hz(&self) -> f64 {
        self.cutoff_hz
    }

    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }
}

pub fn map_sweep_cutoff_hz(
    envelope: f64,
    sensitivity: f64,
    base_cutoff_hz: f64,
    max_cutoff_hz: f64,
    direction: SweepDirection,
    curve: SweepCurve,
) -> (f64, f64) {
    let raw = clamp_f64(
        sanitize_f64(envelope, 0.0) * sanitize_f64(sensitivity, 0.0),
        0.0,
        1.0,
    );
    let curved = match curve {
        SweepCurve::Linear => raw,
        SweepCurve::Exponential => raw * raw,
        SweepCurve::SCurve => raw * raw * (3.0 - 2.0 * raw),
    };
    let shaped = match direction {
        SweepDirection::Up => curved,
        SweepDirection::Down => 1.0 - curved,
    };
    let lo = max_f64(20.0, sanitize_f64(base_cutoff_hz, 200.0));
    let hi = max_f64(lo + 1.0, sanitize_f64(max_cutoff_hz, 3_000.0));
    let cutoff = exp_f64(ln_f64(lo) + shaped * (ln_f64(hi) - ln_f64(lo)));
    (shaped, clamp_f64(cutoff, lo, hi))
}

#[derive(Clone, Copy, Debug)]
pub struct AutoWahSvfDsp {
    config: AutoWahConfig,
    follower: EnvelopeFollower,
    sensitivity_smoother: SensitivitySmoother,
    svf: ZdfSvfCore,
    drive_gain: f64,
    output_gain: f64,
    last_telemetry: AutoWahTelemetry,
}

impl AutoWahSvfDsp {
    pub fn new(config: AutoWahConfig) -> Result<Self, AutoWahError> {
        config.validate()?;
        let follower = EnvelopeFollower::new(
            config.detector,
            config.attack_ms,
            config.release_ms,
            config.sample_rate_hz,
        );
        let sensitivity_smoother = SensitivitySmoother::new(
            config.sensitivity,
            config.sensitivity_smooth_ms,
            config.sample_rate_hz,
        );
        let initial_cutoff = match config.direction {
            SweepDirection::Up => config.base_cutoff_hz,
            SweepDirection::Down => config.max_cutoff_hz,
        };
        let svf = ZdfSvfCore::new(config.sample_rate_hz, initial_cutoff, config.resonance_q);
        Ok(Self {
            config,
            follower,
            sensitivity_smoother,
            svf,
            drive_gain: db_to_linear(config.drive_db),
            output_gain: db_to_linear(config.output_gain_db),
            last_telemetry: AutoWahTelemetry {
                envelope_level: 0.0,
                smoothed_sensitivity: config.sensitivity,
                normalized_sweep: match config.direction {
                    SweepDirection::Up => 0.0,
                    SweepDirection::Down => 1.0,
                },
                cutoff_hz: initial_cutoff,
            },
        })
    }

    pub fn config(&self) -> AutoWahConfig {
        self.config
    }

    pub fn last_telemetry(&self) -> AutoWahTelemetry {
        self.last_telemetry
    }

    pub fn set_sensitivity(&mut self, sensitivity: f64) -> Result<(), AutoWahError> {
        if !sensitivity.is_finite() || sensitivity < 0.0 || sensitivity > 4.0 {
            return Err(AutoWahError::InvalidSensitivity { value: sensitivity });
        }
        self.config.sensitivity = sensitivity;
        self.sensitivity_smoother.set_target(sensitivity);
        Ok(())
    }

    pub fn update_config(&mut self, config: AutoWahConfig) -> Result<(), AutoWahError> {
        config.validate()?;
        self.follower.configure(
            config.detector,
            config.attack_ms,
            config.release_ms,
            config.sample_rate_hz,
        );
        self.sensitivity_smoother
            .set_time_ms(config.sensitivity_smooth_ms, config.sample_rate_hz);
        self.sensitivity_smoother.set_target(config.sensitivity);
        self.drive_gain = db_to_linear(config.drive_db);
        self.output_gain = db_to_linear(config.output_gain_db);
        self.config = config;
        Ok(())
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        self.process_with_sidechain(input, input)
    }

    pub fn process_with_sidechain(&mut self, input: f64, sidechain: f64) -> f64 {
        let dry = sanitize_f64(input, 0.0);
        let sc = sanitize_f64(sidechain, 0.0);
        let env = self.follower.process(sc);
        let smooth_sens = self.sensitivity_smoother.next();
        let (norm, cutoff_hz) = map_sweep_cutoff_hz(
            env,
            smooth_sens,
            self.config.base_cutoff_hz,
            self.config.max_cutoff_hz,
            self.config.direction,
            self.config.curve,
        );
        self.svf.update(
            self.config.sample_rate_hz,
            cutoff_hz,
            self.config.resonance_q,
        );
        let driven = tanh_f64(dry * self.drive_gain);
        let wet = self.svf.process(driven, self.config.mode);
        let blended = dry * (1.0 - self.config.mix) + wet * self.config.mix;
        self.last_telemetry = AutoWahTelemetry {
            envelope_level: env,
            smoothed_sensitivity: smooth_sens,
            normalized_sweep: norm,
            cutoff_hz: self.svf.cutoff_hz(),
        };
        sanitize_f64(blended * self.output_gain, 0.0)
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn reset(&mut self) {
        self.follower.reset();
        self.sensitivity_smoother.reset(self.config.sensitivity);
        self.svf.reset();
        let initial_cutoff = match self.config.direction {
            SweepDirection::Up => self.config.base_cutoff_hz,
            SweepDirection::Down => self.config.max_cutoff_hz,
        };
        self.svf.update(
            self.config.sample_rate_hz,
            initial_cutoff,
            self.config.resonance_q,
        );
        self.last_telemetry = AutoWahTelemetry {
            envelope_level: 0.0,
            smoothed_sensitivity: self.config.sensitivity,
            normalized_sweep: match self.config.direction {
                SweepDirection::Up => 0.0,
                SweepDirection::Down => 1.0,
            },
            cutoff_hz: initial_cutoff,
        };
    }
}

#[derive(Clone, Copy, Debug)]
pub struct StereoAutoWahSvfDsp {
    config: AutoWahConfig,
    follower: EnvelopeFollower,
    sensitivity_smoother: SensitivitySmoother,
    left_svf: ZdfSvfCore,
    right_svf: ZdfSvfCore,
    drive_gain: f64,
    output_gain: f64,
    last_telemetry: AutoWahTelemetry,
}

impl StereoAutoWahSvfDsp {
    pub fn new(config: AutoWahConfig) -> Result<Self, AutoWahError> {
        config.validate()?;
        let initial_cutoff = match config.direction {
            SweepDirection::Up => config.base_cutoff_hz,
            SweepDirection::Down => config.max_cutoff_hz,
        };
        Ok(Self {
            config,
            follower: EnvelopeFollower::new(
                config.detector,
                config.attack_ms,
                config.release_ms,
                config.sample_rate_hz,
            ),
            sensitivity_smoother: SensitivitySmoother::new(
                config.sensitivity,
                config.sensitivity_smooth_ms,
                config.sample_rate_hz,
            ),
            left_svf: ZdfSvfCore::new(config.sample_rate_hz, initial_cutoff, config.resonance_q),
            right_svf: ZdfSvfCore::new(config.sample_rate_hz, initial_cutoff, config.resonance_q),
            drive_gain: db_to_linear(config.drive_db),
            output_gain: db_to_linear(config.output_gain_db),
            last_telemetry: AutoWahTelemetry {
                envelope_level: 0.0,
                smoothed_sensitivity: config.sensitivity,
                normalized_sweep: match config.direction {
                    SweepDirection::Up => 0.0,
                    SweepDirection::Down => 1.0,
                },
                cutoff_hz: initial_cutoff,
            },
        })
    }

    pub fn last_telemetry(&self) -> AutoWahTelemetry {
        self.last_telemetry
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dl = sanitize_f64(left, 0.0);
        let dr = sanitize_f64(right, 0.0);
        let linked = max_f64(abs_f64(dl), abs_f64(dr));
        let env = self.follower.process(linked);
        let smooth_sens = self.sensitivity_smoother.next();
        let (norm, cutoff_hz) = map_sweep_cutoff_hz(
            env,
            smooth_sens,
            self.config.base_cutoff_hz,
            self.config.max_cutoff_hz,
            self.config.direction,
            self.config.curve,
        );
        self.left_svf.update(
            self.config.sample_rate_hz,
            cutoff_hz,
            self.config.resonance_q,
        );
        self.right_svf.update(
            self.config.sample_rate_hz,
            cutoff_hz,
            self.config.resonance_q,
        );
        let wl = self
            .left_svf
            .process(tanh_f64(dl * self.drive_gain), self.config.mode);
        let wr = self
            .right_svf
            .process(tanh_f64(dr * self.drive_gain), self.config.mode);
        let out_l = (dl * (1.0 - self.config.mix) + wl * self.config.mix) * self.output_gain;
        let out_r = (dr * (1.0 - self.config.mix) + wr * self.config.mix) * self.output_gain;
        self.last_telemetry = AutoWahTelemetry {
            envelope_level: env,
            smoothed_sensitivity: smooth_sens,
            normalized_sweep: norm,
            cutoff_hz: self.left_svf.cutoff_hz(),
        };
        (sanitize_f64(out_l, 0.0), sanitize_f64(out_r, 0.0))
    }

    pub fn reset(&mut self) {
        self.follower.reset();
        self.sensitivity_smoother.reset(self.config.sensitivity);
        self.left_svf.reset();
        self.right_svf.reset();
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AutoWahBank<const N: usize> {
    channels: [AutoWahSvfDsp; N],
}

impl<const N: usize> AutoWahBank<N> {
    pub fn new(config: AutoWahConfig) -> Result<Self, AutoWahError> {
        let proto = AutoWahSvfDsp::new(config)?;
        Ok(Self {
            channels: [proto; N],
        })
    }

    pub fn process_frame(&mut self, inputs: [f64; N]) -> [f64; N] {
        let mut outputs = [0.0; N];
        let mut idx = 0;
        while idx < N {
            outputs[idx] = self.channels[idx].process_sample(inputs[idx]);
            idx += 1;
        }
        outputs
    }

    pub fn reset_all(&mut self) {
        let mut idx = 0;
        while idx < N {
            self.channels[idx].reset();
            idx += 1;
        }
    }
}

#[cfg(test)]
mod tests;
