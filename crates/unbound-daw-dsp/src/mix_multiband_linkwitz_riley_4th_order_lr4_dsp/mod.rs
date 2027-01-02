#![cfg_attr(not(test), no_std)]

use core::f64::consts::PI;
use core::fmt;

const SQRT2: f64 = core::f64::consts::SQRT_2;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 10.0;
const MAX_NYQUIST_RATIO: f64 = 0.45;
const MIN_CROSSOVER_RATIO: f64 = 1.05;
const MIN_GAIN_DB: f64 = -96.0;
const MAX_GAIN_DB: f64 = 24.0;
const DENORMAL_OFFSET: f64 = 1.0e-24;
const EPS: f64 = 1.0e-18;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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
fn is_finite_f64(x: f64) -> bool {
    x.is_finite()
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) >= 9.0e15 {
        return x;
    }
    let i = x as i64;
    let fi = i as f64;
    if fi > x { fi - 1.0 } else { fi }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 64 {
        let next = 0.5 * (y + x / y);
        if abs_f64(next - y) <= 1.0e-15 * abs_f64(next) {
            return next;
        }
        y = next;
        i += 1;
    }
    y
}

fn wrap_angle_pi(angle: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let k = floor_f64((angle + PI) / two_pi);
    angle - k * two_pi
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = wrap_angle_pi(angle);
    let mut sign_sin = 1.0;
    let mut sign_cos = 1.0;
    if x < 0.0 {
        x = -x;
        sign_sin = -1.0;
    }
    if x > PI * 0.5 {
        x = PI - x;
        sign_cos = -1.0;
    }
    let mut swap = false;
    if x > PI * 0.25 {
        x = PI * 0.5 - x;
        swap = true;
    }
    let x2 = x * x;
    let mut sin_val = x;
    let mut term = x;
    let mut n = 1;
    while n <= 12 {
        let denom = ((2 * n) * (2 * n + 1)) as f64;
        term = -term * x2 / denom;
        sin_val += term;
        n += 1;
    }
    let mut cos_val = 1.0;
    let mut c_term = 1.0;
    let mut m = 1;
    while m <= 12 {
        let denom = ((2 * m - 1) * (2 * m)) as f64;
        c_term = -c_term * x2 / denom;
        cos_val += c_term;
        m += 1;
    }
    if swap {
        (cos_val * sign_sin, sin_val * sign_cos)
    } else {
        (sin_val * sign_sin, cos_val * sign_cos)
    }
}

fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    if abs_f64(c) < EPS {
        if s >= 0.0 { 1.0 / EPS } else { -1.0 / EPS }
    } else {
        s / c
    }
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    let mut k = 0i32;
    let mut r = x;
    while r > 0.5 {
        r *= 0.5;
        k += 1;
    }
    while r < -0.5 {
        r *= 0.5;
        k += 1;
    }
    let mut sum = 1.0;
    let mut term = 1.0;
    let mut n = 1;
    while n <= 24 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 * abs_f64(sum) {
            break;
        }
        n += 1;
    }
    let mut i = 0;
    while i < k {
        sum *= sum;
        i += 1;
    }
    sum
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    if x == 1.0 {
        return 0.0;
    }
    let mut v = x;
    let mut scale = 0i32;
    let sqrt2 = SQRT2;
    let inv_sqrt2 = 1.0 / SQRT2;
    let ln2_half = 0.5 * core::f64::consts::LN_2;
    while v > sqrt2 {
        v *= 0.5;
        scale += 2;
    }
    while v < inv_sqrt2 {
        v *= 2.0;
        scale -= 2;
    }
    let t = (v - 1.0) / (v + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = t;
    let mut n = 1;
    while n <= 25 {
        pow_t *= t2;
        let term = pow_t / ((2 * n + 1) as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    2.0 * sum + (scale as f64) * ln2_half
}

fn db_to_linear_f64(db: f64) -> f64 {
    if db <= MIN_GAIN_DB {
        return 0.0;
    }
    exp_f64(db * core::f64::consts::LN_10 * 0.05)
}

fn linear_to_db_f64(linear: f64) -> f64 {
    let mag = abs_f64(linear);
    if mag <= 1.0e-12 {
        return -240.0;
    }
    20.0 * (ln_f64(mag) / core::f64::consts::LN_10)
}

fn atan_approx(x: f64) -> f64 {
    if x < 0.0 {
        return -atan_approx(-x);
    }
    if x > 1.0 {
        return PI * 0.5 - atan_approx(1.0 / x);
    }
    if x > 0.41421356237309503 {
        let reduced = (x - 1.0) / (x + 1.0);
        return PI * 0.25 + atan_approx(reduced);
    }
    let x2 = x * x;
    let mut pow_x = x;
    let mut sum = x;
    let mut n = 1;
    while n <= 24 {
        pow_x = -pow_x * x2;
        let term = pow_x / ((2 * n + 1) as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    sum
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_approx(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_approx(y / x) + PI
    } else if x < 0.0 && y < 0.0 {
        atan_approx(y / x) - PI
    } else if y > 0.0 {
        PI * 0.5
    } else if y < 0.0 {
        -PI * 0.5
    } else {
        0.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lr4Error {
    InvalidSampleRate,
    InvalidLowCrossover,
    InvalidHighCrossover,
    InvalidBandOrder,
    InvalidGainDb,
}

impl Lr4Error {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 到 384000 Hz 之间",
            Self::InvalidLowCrossover => "低频分频点无效，必须位于安全频率范围内",
            Self::InvalidHighCrossover => "高频分频点无效，必须位于安全频率范围内",
            Self::InvalidBandOrder => "分频点顺序无效，高频分频点必须至少高于低频分频点 5%",
            Self::InvalidGainDb => "频段增益无效，必须在 -96 dB 到 +24 dB 之间",
        }
    }
}

impl fmt::Display for Lr4Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lr4Config {
    pub sample_rate_hz: f64,
    pub low_crossover_hz: f64,
    pub high_crossover_hz: f64,
    pub low_gain_db: f64,
    pub mid_gain_db: f64,
    pub high_gain_db: f64,
    pub low_mute: bool,
    pub mid_mute: bool,
    pub high_mute: bool,
    pub low_solo: bool,
    pub mid_solo: bool,
    pub high_solo: bool,
    pub phase_align_allpass: bool,
    pub denormal_guard: bool,
}

impl Lr4Config {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            low_crossover_hz: 200.0,
            high_crossover_hz: 2_500.0,
            low_gain_db: 0.0,
            mid_gain_db: 0.0,
            high_gain_db: 0.0,
            low_mute: false,
            mid_mute: false,
            high_mute: false,
            low_solo: false,
            mid_solo: false,
            high_solo: false,
            phase_align_allpass: true,
            denormal_guard: true,
        }
    }

    pub fn validate(&self) -> Result<(), Lr4Error> {
        if !is_finite_f64(self.sample_rate_hz)
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(Lr4Error::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !is_finite_f64(self.low_crossover_hz)
            || self.low_crossover_hz < MIN_CROSSOVER_HZ
            || self.low_crossover_hz > max_freq
        {
            return Err(Lr4Error::InvalidLowCrossover);
        }
        if !is_finite_f64(self.high_crossover_hz)
            || self.high_crossover_hz < MIN_CROSSOVER_HZ
            || self.high_crossover_hz > max_freq
        {
            return Err(Lr4Error::InvalidHighCrossover);
        }
        if self.high_crossover_hz < self.low_crossover_hz * MIN_CROSSOVER_RATIO {
            return Err(Lr4Error::InvalidBandOrder);
        }
        for gain in [self.low_gain_db, self.mid_gain_db, self.high_gain_db] {
            if !is_finite_f64(gain) || !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&gain) {
                return Err(Lr4Error::InvalidGainDb);
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lr4Bands {
    pub low: f64,
    pub mid: f64,
    pub high: f64,
}

impl Lr4Bands {
    #[inline]
    pub fn sum(&self) -> f64 {
        self.low + self.mid + self.high
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Complex {
    pub re: f64,
    pub im: f64,
}

impl Complex {
    #[inline]
    fn add(self, other: Self) -> Self {
        Self {
            re: self.re + other.re,
            im: self.im + other.im,
        }
    }

    #[inline]
    fn mul(self, other: Self) -> Self {
        Self {
            re: self.re * other.re - self.im * other.im,
            im: self.re * other.im + self.im * other.re,
        }
    }

    #[inline]
    fn div(self, other: Self) -> Self {
        let denom = other.re * other.re + other.im * other.im;
        if denom <= EPS {
            return Self { re: 0.0, im: 0.0 };
        }
        Self {
            re: (self.re * other.re + self.im * other.im) / denom,
            im: (self.im * other.re - self.re * other.im) / denom,
        }
    }

    #[inline]
    pub fn magnitude(self) -> f64 {
        sqrt_f64(self.re * self.re + self.im * self.im)
    }

    #[inline]
    pub fn phase_rad(self) -> f64 {
        atan2_f64(self.im, self.re)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandFrequencyResponse {
    pub low: Complex,
    pub mid: Complex,
    pub high: Complex,
    pub total: Complex,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let k = tan_f64(PI * cutoff_hz / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT2 * k + k2);
        let b0 = k2 * norm;
        Self {
            b0,
            b1: 2.0 * b0,
            b2: b0,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - SQRT2 * k + k2) * norm,
        }
    }

    fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let k = tan_f64(PI * cutoff_hz / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT2 * k + k2);
        let b0 = norm;
        Self {
            b0,
            b1: -2.0 * b0,
            b2: b0,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - SQRT2 * k + k2) * norm,
        }
    }

    fn butterworth_allpass_2nd(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let k = tan_f64(PI * cutoff_hz / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT2 * k + k2);
        let a1 = 2.0 * (k2 - 1.0) * norm;
        let a2 = (1.0 - SQRT2 * k + k2) * norm;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        }
    }

    fn eval_z(&self, freq_hz: f64, sample_rate_hz: f64) -> Complex {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let (s1, c1) = sin_cos_f64(omega);
        let z1 = Complex { re: c1, im: -s1 };
        let z2 = z1.mul(z1);
        let num = Complex {
            re: self.b0 + self.b1 * z1.re + self.b2 * z2.re,
            im: self.b1 * z1.im + self.b2 * z2.im,
        };
        let den = Complex {
            re: 1.0 + self.a1 * z1.re + self.a2 * z2.re,
            im: self.a1 * z1.im + self.a2 * z2.im,
        };
        num.div(den)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, c: &BiquadCoeffs, denormal_guard: bool) -> f64 {
        let x = if denormal_guard {
            input + DENORMAL_OFFSET
        } else {
            input
        };
        let out = c.b0 * x + self.z1;
        let next_z1 = c.b1 * x - c.a1 * out + self.z2;
        let next_z2 = c.b2 * x - c.a2 * out;
        self.z1 = if denormal_guard && abs_f64(next_z1) < 1.0e-30 {
            0.0
        } else {
            next_z1
        };
        self.z2 = if denormal_guard && abs_f64(next_z2) < 1.0e-30 {
            0.0
        } else {
            next_z2
        };
        if out.is_finite() { out } else { 0.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Lr4Coeffs {
    low_split_lp: BiquadCoeffs,
    low_split_hp: BiquadCoeffs,
    high_split_lp: BiquadCoeffs,
    high_split_hp: BiquadCoeffs,
    low_align_ap: BiquadCoeffs,
}

impl Lr4Coeffs {
    fn from_config(cfg: &Lr4Config) -> Self {
        Self {
            low_split_lp: BiquadCoeffs::butterworth_lowpass(
                cfg.low_crossover_hz,
                cfg.sample_rate_hz,
            ),
            low_split_hp: BiquadCoeffs::butterworth_highpass(
                cfg.low_crossover_hz,
                cfg.sample_rate_hz,
            ),
            high_split_lp: BiquadCoeffs::butterworth_lowpass(
                cfg.high_crossover_hz,
                cfg.sample_rate_hz,
            ),
            high_split_hp: BiquadCoeffs::butterworth_highpass(
                cfg.high_crossover_hz,
                cfg.sample_rate_hz,
            ),
            low_align_ap: BiquadCoeffs::butterworth_allpass_2nd(
                cfg.high_crossover_hz,
                cfg.sample_rate_hz,
            ),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkwitzRiley4Crossover {
    config: Lr4Config,
    coeffs: Lr4Coeffs,
    low_gain_lin: f64,
    mid_gain_lin: f64,
    high_gain_lin: f64,
    lp1_a: BiquadState,
    lp1_b: BiquadState,
    hp1_a: BiquadState,
    hp1_b: BiquadState,
    lp2_a: BiquadState,
    lp2_b: BiquadState,
    hp2_a: BiquadState,
    hp2_b: BiquadState,
    ap2: BiquadState,
}

impl LinkwitzRiley4Crossover {
    pub fn new(config: Lr4Config) -> Result<Self, Lr4Error> {
        config.validate()?;
        let coeffs = Lr4Coeffs::from_config(&config);
        let (low_gain_lin, mid_gain_lin, high_gain_lin) = Self::compute_effective_gains(&config);
        Ok(Self {
            config,
            coeffs,
            low_gain_lin,
            mid_gain_lin,
            high_gain_lin,
            lp1_a: BiquadState::new(),
            lp1_b: BiquadState::new(),
            hp1_a: BiquadState::new(),
            hp1_b: BiquadState::new(),
            lp2_a: BiquadState::new(),
            lp2_b: BiquadState::new(),
            hp2_a: BiquadState::new(),
            hp2_b: BiquadState::new(),
            ap2: BiquadState::new(),
        })
    }

    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Result<Self, Lr4Error> {
        Self::new(Lr4Config::default_for_sample_rate(sample_rate_hz))
    }

    pub fn config(&self) -> Lr4Config {
        self.config
    }

    pub fn set_config(&mut self, config: Lr4Config) -> Result<(), Lr4Error> {
        config.validate()?;
        self.coeffs = Lr4Coeffs::from_config(&config);
        let (l, m, h) = Self::compute_effective_gains(&config);
        self.low_gain_lin = l;
        self.mid_gain_lin = m;
        self.high_gain_lin = h;
        self.config = config;
        Ok(())
    }

    pub fn set_crossovers(
        &mut self,
        low_crossover_hz: f64,
        high_crossover_hz: f64,
    ) -> Result<(), Lr4Error> {
        let mut next = self.config;
        next.low_crossover_hz = low_crossover_hz;
        next.high_crossover_hz = high_crossover_hz;
        self.set_config(next)
    }

    pub fn set_band_gains_db(
        &mut self,
        low_gain_db: f64,
        mid_gain_db: f64,
        high_gain_db: f64,
    ) -> Result<(), Lr4Error> {
        let mut next = self.config;
        next.low_gain_db = low_gain_db;
        next.mid_gain_db = mid_gain_db;
        next.high_gain_db = high_gain_db;
        next.validate()?;
        let (l, m, h) = Self::compute_effective_gains(&next);
        self.low_gain_lin = l;
        self.mid_gain_lin = m;
        self.high_gain_lin = h;
        self.config = next;
        Ok(())
    }

    pub fn set_band_mutes(&mut self, low_mute: bool, mid_mute: bool, high_mute: bool) {
        self.config.low_mute = low_mute;
        self.config.mid_mute = mid_mute;
        self.config.high_mute = high_mute;
        let (l, m, h) = Self::compute_effective_gains(&self.config);
        self.low_gain_lin = l;
        self.mid_gain_lin = m;
        self.high_gain_lin = h;
    }

    pub fn set_band_solos(&mut self, low_solo: bool, mid_solo: bool, high_solo: bool) {
        self.config.low_solo = low_solo;
        self.config.mid_solo = mid_solo;
        self.config.high_solo = high_solo;
        let (l, m, h) = Self::compute_effective_gains(&self.config);
        self.low_gain_lin = l;
        self.mid_gain_lin = m;
        self.high_gain_lin = h;
    }

    pub fn reset(&mut self) {
        self.lp1_a.reset();
        self.lp1_b.reset();
        self.hp1_a.reset();
        self.hp1_b.reset();
        self.lp2_a.reset();
        self.lp2_b.reset();
        self.hp2_a.reset();
        self.hp2_b.reset();
        self.ap2.reset();
    }

    fn compute_effective_gains(cfg: &Lr4Config) -> (f64, f64, f64) {
        let any_solo = cfg.low_solo || cfg.mid_solo || cfg.high_solo;
        let l_active = if any_solo {
            cfg.low_solo
        } else {
            !cfg.low_mute
        };
        let m_active = if any_solo {
            cfg.mid_solo
        } else {
            !cfg.mid_mute
        };
        let h_active = if any_solo {
            cfg.high_solo
        } else {
            !cfg.high_mute
        };
        let l = if l_active {
            db_to_linear_f64(cfg.low_gain_db)
        } else {
            0.0
        };
        let m = if m_active {
            db_to_linear_f64(cfg.mid_gain_db)
        } else {
            0.0
        };
        let h = if h_active {
            db_to_linear_f64(cfg.high_gain_db)
        } else {
            0.0
        };
        (l, m, h)
    }

    #[inline]
    pub fn process_sample_split(&mut self, input: f64) -> Lr4Bands {
        let clean = if input.is_finite() { input } else { 0.0 };
        let dg = self.config.denormal_guard;

        let lp1_mid = self.lp1_a.process(clean, &self.coeffs.low_split_lp, dg);
        let low_raw = self.lp1_b.process(lp1_mid, &self.coeffs.low_split_lp, dg);
        let low_aligned = if self.config.phase_align_allpass {
            self.ap2.process(low_raw, &self.coeffs.low_align_ap, dg)
        } else {
            low_raw
        };

        let hp1_mid = self.hp1_a.process(clean, &self.coeffs.low_split_hp, dg);
        let mid_high = self.hp1_b.process(hp1_mid, &self.coeffs.low_split_hp, dg);

        let lp2_mid = self.lp2_a.process(mid_high, &self.coeffs.high_split_lp, dg);
        let mid_raw = self.lp2_b.process(lp2_mid, &self.coeffs.high_split_lp, dg);

        let hp2_mid = self.hp2_a.process(mid_high, &self.coeffs.high_split_hp, dg);
        let high_raw = self.hp2_b.process(hp2_mid, &self.coeffs.high_split_hp, dg);

        Lr4Bands {
            low: low_aligned * self.low_gain_lin,
            mid: mid_raw * self.mid_gain_lin,
            high: high_raw * self.high_gain_lin,
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        self.process_sample_split(input).sum()
    }

    pub fn process_block_split(
        &mut self,
        input: &[f64],
        low_out: &mut [f64],
        mid_out: &mut [f64],
        high_out: &mut [f64],
    ) {
        let count = input
            .len()
            .min(low_out.len())
            .min(mid_out.len())
            .min(high_out.len());
        let mut i = 0;
        while i < count {
            let b = self.process_sample_split(input[i]);
            low_out[i] = b.low;
            mid_out[i] = b.mid;
            high_out[i] = b.high;
            i += 1;
        }
    }

    pub fn process_block_sum(&mut self, input: &[f64], output: &mut [f64]) {
        let count = input.len().min(output.len());
        let mut i = 0;
        while i < count {
            output[i] = self.process_sample(input[i]);
            i += 1;
        }
    }

    pub fn evaluate_band_responses(&self, freq_hz: f64) -> BandFrequencyResponse {
        let f = clamp_f64(freq_hz, 0.0, self.config.sample_rate_hz * 0.5);
        let sr = self.config.sample_rate_hz;
        let lp1 = self.coeffs.low_split_lp.eval_z(f, sr);
        let lp1_4 = lp1.mul(lp1);
        let hp1 = self.coeffs.low_split_hp.eval_z(f, sr);
        let hp1_4 = hp1.mul(hp1);
        let lp2 = self.coeffs.high_split_lp.eval_z(f, sr);
        let lp2_4 = lp2.mul(lp2);
        let hp2 = self.coeffs.high_split_hp.eval_z(f, sr);
        let hp2_4 = hp2.mul(hp2);

        let low_base = if self.config.phase_align_allpass {
            lp1_4.mul(self.coeffs.low_align_ap.eval_z(f, sr))
        } else {
            lp1_4
        };
        let mid_base = hp1_4.mul(lp2_4);
        let high_base = hp1_4.mul(hp2_4);

        let low = Complex {
            re: low_base.re * self.low_gain_lin,
            im: low_base.im * self.low_gain_lin,
        };
        let mid = Complex {
            re: mid_base.re * self.mid_gain_lin,
            im: mid_base.im * self.mid_gain_lin,
        };
        let high = Complex {
            re: high_base.re * self.high_gain_lin,
            im: high_base.im * self.high_gain_lin,
        };
        let total = low.add(mid).add(high);
        BandFrequencyResponse {
            low,
            mid,
            high,
            total,
        }
    }

    pub fn evaluate_total_magnitude_db(&self, freq_hz: f64) -> f64 {
        linear_to_db_f64(self.evaluate_band_responses(freq_hz).total.magnitude())
    }

    pub fn evaluate_phase_alignment_error_deg(&self, freq_hz: f64) -> f64 {
        let resp = self.evaluate_band_responses(freq_hz);
        let p_low = resp.low.phase_rad();
        let p_mid = resp.mid.phase_rad();
        let diff = wrap_angle_pi(p_low - p_mid);
        abs_f64(diff) * (180.0 / PI)
    }

    pub fn evaluate_high_crossover_phase_error_deg(&self, freq_hz: f64) -> f64 {
        let resp = self.evaluate_band_responses(freq_hz);
        let p_mid = resp.mid.phase_rad();
        let p_high = resp.high.phase_rad();
        let diff = wrap_angle_pi(p_mid - p_high);
        abs_f64(diff) * (180.0 / PI)
    }

    pub fn max_magnitude_ripple_db(&self, start_hz: f64, end_hz: f64, points: usize) -> f64 {
        if points == 0 {
            return 0.0;
        }
        let lo = clamp_f64(start_hz, 1.0, self.config.sample_rate_hz * 0.49);
        let hi = clamp_f64(end_hz, lo, self.config.sample_rate_hz * 0.49);
        let ln_lo = ln_f64(lo);
        let ln_hi = ln_f64(hi);
        let mut max_dev = 0.0;
        let denom = if points > 1 { (points - 1) as f64 } else { 1.0 };
        let mut i = 0;
        while i < points {
            let t = (i as f64) / denom;
            let f = exp_f64(ln_lo + (ln_hi - ln_lo) * t);
            let dev = abs_f64(self.evaluate_total_magnitude_db(f));
            if dev > max_dev {
                max_dev = dev;
            }
            i += 1;
        }
        max_dev
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoLinkwitzRiley4Crossover {
    left: LinkwitzRiley4Crossover,
    right: LinkwitzRiley4Crossover,
}

impl StereoLinkwitzRiley4Crossover {
    pub fn new(config: Lr4Config) -> Result<Self, Lr4Error> {
        Ok(Self {
            left: LinkwitzRiley4Crossover::new(config)?,
            right: LinkwitzRiley4Crossover::new(config)?,
        })
    }

    pub fn config(&self) -> Lr4Config {
        self.left.config()
    }

    pub fn set_config(&mut self, config: Lr4Config) -> Result<(), Lr4Error> {
        self.left.set_config(config)?;
        self.right.set_config(config)?;
        Ok(())
    }

    pub fn set_crossovers(
        &mut self,
        low_crossover_hz: f64,
        high_crossover_hz: f64,
    ) -> Result<(), Lr4Error> {
        self.left
            .set_crossovers(low_crossover_hz, high_crossover_hz)?;
        self.right
            .set_crossovers(low_crossover_hz, high_crossover_hz)?;
        Ok(())
    }

    pub fn set_band_gains_db(
        &mut self,
        low_gain_db: f64,
        mid_gain_db: f64,
        high_gain_db: f64,
    ) -> Result<(), Lr4Error> {
        self.left
            .set_band_gains_db(low_gain_db, mid_gain_db, high_gain_db)?;
        self.right
            .set_band_gains_db(low_gain_db, mid_gain_db, high_gain_db)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    #[inline]
    pub fn process_frame_split(&mut self, left: f64, right: f64) -> (Lr4Bands, Lr4Bands) {
        (
            self.left.process_sample_split(left),
            self.right.process_sample_split(right),
        )
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) {
        let count = left_in
            .len()
            .min(right_in.len())
            .min(left_out.len())
            .min(right_out.len());
        let mut i = 0;
        while i < count {
            let (l, r) = self.process_frame(left_in[i], right_in[i]);
            left_out[i] = l;
            right_out[i] = r;
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests;
