#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_ALLPASS_STAGES: usize = 2;
const MAX_ALLPASS_STAGES: usize = 12;
const MIN_SPRING_COUNT: usize = 2;
const MAX_SPRING_COUNT: usize = 3;
const MAX_SAFE_DECAY: f32 = 0.92;
const MAX_CROSS_COUPLING: f32 = 0.45;
const MIN_DISPERSION_CUTOFF_HZ: f32 = 200.0;
const MIN_DAMPING_CUTOFF_HZ: f32 = 400.0;
const MIN_TENSION_PEAK_HZ: f32 = 60.0;
const MAX_TENSION_PEAK_HZ: f32 = 420.0;
const MIN_TENSION_PEAK_GAIN_DB: f32 = -6.0;
const MAX_TENSION_PEAK_GAIN_DB: f32 = 9.0;
const MIN_TENSION_PEAK_Q: f32 = 0.5;
const MAX_TENSION_PEAK_Q: f32 = 6.0;
const MAX_SMOOTHING_MS: f32 = 250.0;
const MAX_DELAY_SAMPLES: usize = 4096;
const DENORMAL_EPSILON: f32 = 1.0e-24;
const DC_BLOCKER_CUTOFF_HZ: f32 = 18.0;
const PI: f32 = core::f32::consts::PI;
const TAU: f32 = core::f32::consts::TAU;
const LN_2: f32 = core::f32::consts::LN_2;
const LN_10: f32 = core::f32::consts::LN_10;
const BASE_SPRING_DELAYS_48K: [usize; MAX_SPRING_COUNT] = [1499, 1871, 2287];
const SPRING_TRIM_GAINS: [f32; MAX_SPRING_COUNT] = [1.0, 0.94, 0.89];

pub fn supported_sample_rate_range_hz() -> (f32, f32) {
    (MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
}

pub fn supported_allpass_stage_range() -> (usize, usize) {
    (MIN_ALLPASS_STAGES, MAX_ALLPASS_STAGES)
}

pub fn supported_spring_count_range() -> (usize, usize) {
    (MIN_SPRING_COUNT, MAX_SPRING_COUNT)
}

pub fn max_safe_decay() -> f32 {
    MAX_SAFE_DECAY
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpringReverbError {
    InvalidSampleRate,
    InvalidDispersionAmount,
    InvalidDispersionCutoff,
    InvalidAllpassStageCount,
    InvalidSpringCount,
    InvalidDecay,
    InvalidCrossCoupling,
    InvalidDampingCutoff,
    InvalidTensionPeakFrequency,
    InvalidTensionPeakGainDb,
    InvalidTensionPeakQ,
    InvalidDrive,
    InvalidAsymmetry,
    InvalidDripIntensity,
    InvalidStereoSpread,
    InvalidMix,
    InvalidSmoothingTime,
    InvalidKickVelocity,
    BufferLengthMismatch,
}

impl SpringReverbError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于支持范围内",
            Self::InvalidDispersionAmount => "色散强度参数无效，必须位于零到一之间",
            Self::InvalidDispersionCutoff => "色散截止频率无效，必须低于奈奎斯特频率并位于有效区间",
            Self::InvalidAllpassStageCount => "色散全通级数无效，必须位于允许级数范围内",
            Self::InvalidSpringCount => "弹簧数量无效，仅支持两根或三根并行弹簧",
            Self::InvalidDecay => "混响衰减系数无效，必须位于零到安全反馈上限之间",
            Self::InvalidCrossCoupling => "弹簧交叉耦合系数无效，必须位于零到安全上限之间",
            Self::InvalidDampingCutoff => "高频阻尼截止频率无效，必须位于有效音频频率范围内",
            Self::InvalidTensionPeakFrequency => "弹簧机械张力共振频率无效，必须位于低频有效区间内",
            Self::InvalidTensionPeakGainDb => "弹簧机械张力共振增益无效，超出允许分贝范围",
            Self::InvalidTensionPeakQ => "弹簧机械张力共振品质因数无效，必须位于有效正值区间",
            Self::InvalidDrive => "电磁换能器激励驱动无效，必须位于零到一之间",
            Self::InvalidAsymmetry => "磁驱动非对称偏置无效，必须位于负一到一之间",
            Self::InvalidDripIntensity => "机械敲击激励强度无效，必须位于零到一之间",
            Self::InvalidStereoSpread => "立体声展开宽度无效，必须位于零到一之间",
            Self::InvalidMix => "干湿比参数无效，必须位于零到一之间",
            Self::InvalidSmoothingTime => "参数平滑时间无效，必须为非负有限数值且不超过上限",
            Self::InvalidKickVelocity => "弹簧槽机械敲击力度无效，必须位于零到一之间",
            Self::BufferLengthMismatch => "立体声输入输出缓冲区长度不一致",
        }
    }
}

impl fmt::Display for SpringReverbError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringReverbConfig {
    pub sample_rate_hz: f32,
    pub dispersion_amount: f32,
    pub dispersion_cutoff_hz: f32,
    pub allpass_stages: usize,
    pub spring_count: usize,
    pub decay: f32,
    pub cross_coupling: f32,
    pub damping_cutoff_hz: f32,
    pub tension_peak_hz: f32,
    pub tension_peak_gain_db: f32,
    pub tension_peak_q: f32,
    pub drive: f32,
    pub asymmetry: f32,
    pub drip_intensity: f32,
    pub stereo_spread: f32,
    pub mix: f32,
    pub smoothing_ms: f32,
}

impl Default for SpringReverbConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            dispersion_amount: 0.72,
            dispersion_cutoff_hz: 2_600.0,
            allpass_stages: 8,
            spring_count: 3,
            decay: 0.76,
            cross_coupling: 0.22,
            damping_cutoff_hz: 4_200.0,
            tension_peak_hz: 145.0,
            tension_peak_gain_db: 3.5,
            tension_peak_q: 1.8,
            drive: 0.35,
            asymmetry: 0.25,
            drip_intensity: 0.45,
            stereo_spread: 0.75,
            mix: 0.40,
            smoothing_ms: 12.0,
        }
    }
}

impl SpringReverbConfig {
    pub fn validate(&self) -> Result<(), SpringReverbError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SpringReverbError::InvalidSampleRate);
        }
        let max_cutoff = self.sample_rate_hz * 0.45;
        if !self.dispersion_amount.is_finite()
            || self.dispersion_amount < 0.0
            || self.dispersion_amount > 1.0
        {
            return Err(SpringReverbError::InvalidDispersionAmount);
        }
        if !self.dispersion_cutoff_hz.is_finite()
            || self.dispersion_cutoff_hz < MIN_DISPERSION_CUTOFF_HZ
            || self.dispersion_cutoff_hz > max_cutoff
        {
            return Err(SpringReverbError::InvalidDispersionCutoff);
        }
        if self.allpass_stages < MIN_ALLPASS_STAGES || self.allpass_stages > MAX_ALLPASS_STAGES {
            return Err(SpringReverbError::InvalidAllpassStageCount);
        }
        if self.spring_count < MIN_SPRING_COUNT || self.spring_count > MAX_SPRING_COUNT {
            return Err(SpringReverbError::InvalidSpringCount);
        }
        if !self.decay.is_finite() || self.decay < 0.0 || self.decay > MAX_SAFE_DECAY {
            return Err(SpringReverbError::InvalidDecay);
        }
        if !self.cross_coupling.is_finite()
            || self.cross_coupling < 0.0
            || self.cross_coupling > MAX_CROSS_COUPLING
        {
            return Err(SpringReverbError::InvalidCrossCoupling);
        }
        if !self.damping_cutoff_hz.is_finite()
            || self.damping_cutoff_hz < MIN_DAMPING_CUTOFF_HZ
            || self.damping_cutoff_hz > max_cutoff
        {
            return Err(SpringReverbError::InvalidDampingCutoff);
        }
        if !self.tension_peak_hz.is_finite()
            || self.tension_peak_hz < MIN_TENSION_PEAK_HZ
            || self.tension_peak_hz > MAX_TENSION_PEAK_HZ
            || self.tension_peak_hz > max_cutoff
        {
            return Err(SpringReverbError::InvalidTensionPeakFrequency);
        }
        if !self.tension_peak_gain_db.is_finite()
            || self.tension_peak_gain_db < MIN_TENSION_PEAK_GAIN_DB
            || self.tension_peak_gain_db > MAX_TENSION_PEAK_GAIN_DB
        {
            return Err(SpringReverbError::InvalidTensionPeakGainDb);
        }
        if !self.tension_peak_q.is_finite()
            || self.tension_peak_q < MIN_TENSION_PEAK_Q
            || self.tension_peak_q > MAX_TENSION_PEAK_Q
        {
            return Err(SpringReverbError::InvalidTensionPeakQ);
        }
        if !self.drive.is_finite() || self.drive < 0.0 || self.drive > 1.0 {
            return Err(SpringReverbError::InvalidDrive);
        }
        if !self.asymmetry.is_finite() || self.asymmetry < -1.0 || self.asymmetry > 1.0 {
            return Err(SpringReverbError::InvalidAsymmetry);
        }
        if !self.drip_intensity.is_finite()
            || self.drip_intensity < 0.0
            || self.drip_intensity > 1.0
        {
            return Err(SpringReverbError::InvalidDripIntensity);
        }
        if !self.stereo_spread.is_finite() || self.stereo_spread < 0.0 || self.stereo_spread > 1.0 {
            return Err(SpringReverbError::InvalidStereoSpread);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(SpringReverbError::InvalidMix);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(SpringReverbError::InvalidSmoothingTime);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpringReverbDiagnostics {
    pub sanitized_non_finite_count: u64,
    pub processed_frames: u64,
    pub active_spring_count: usize,
    pub active_allpass_stages: usize,
    pub tank_energy_rms_est: f32,
    pub drip_envelope: f32,
}

#[inline]
fn flush_denormal(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_EPSILON {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_sample(x: f32, counter: &mut u64) -> f32 {
    if !x.is_finite() {
        *counter = counter.saturating_add(1);
        0.0
    } else if x.abs() < DENORMAL_EPSILON {
        0.0
    } else {
        x
    }
}

#[inline]
fn clamp_f32(x: f32, min_v: f32, max_v: f32) -> f32 {
    if x < min_v {
        min_v
    } else if x > max_v {
        max_v
    } else {
        x
    }
}

fn sqrt_approx(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1fc0_0000;
    let mut y = f32::from_bits(approx_bits);
    let mut i = 0;
    while i < 4 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    flush_denormal(y)
}

fn exp_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f32(x, -80.0, 80.0);
    let scaled = clamped / LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = clamped - (k as f32) * LN_2;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (0.166_666_67
                    + r * (0.041_666_668 + r * (0.008_333_334 + r * 0.001_388_889)))));
    let exp_bits = ((k + 127) as u32) << 23;
    let scale = f32::from_bits(exp_bits);
    flush_denormal(poly * scale)
}

fn db_to_linear(db: f32) -> f32 {
    exp_approx(db * (LN_10 / 20.0))
}

fn sin_cos_approx(radians: f32) -> (f32, f32) {
    if !radians.is_finite() {
        return (0.0, 1.0);
    }
    let mut x = radians;
    let cycles = (x / TAU) as i32;
    x -= (cycles as f32) * TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    let mut cos_sign = 1.0;
    if x > PI * 0.5 {
        x = PI - x;
        cos_sign = -1.0;
    } else if x < -PI * 0.5 {
        x = -PI - x;
        cos_sign = -1.0;
    }
    let x2 = x * x;
    let s = x * (1.0 + x2 * (-0.166_666_67 + x2 * (0.008_333_334 + x2 * -0.000_198_412_7)));
    let c = cos_sign
        * (1.0 + x2 * (-0.5 + x2 * (0.041_666_668 + x2 * (-0.001_388_889 + x2 * 2.480_158_7e-5))));
    (flush_denormal(s), flush_denormal(c))
}

fn tan_approx(radians: f32) -> f32 {
    let (s, c) = sin_cos_approx(radians);
    if c.abs() < 1.0e-6 {
        if s >= 0.0 { 1.0e6 } else { -1.0e6 }
    } else {
        s / c
    }
}

fn tanh_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 6.0 {
        return 1.0;
    }
    if x <= -6.0 {
        return -1.0;
    }
    let e2x = exp_approx(2.0 * x);
    let denom = e2x + 1.0;
    if denom <= 0.0 {
        0.0
    } else {
        flush_denormal((e2x - 1.0) / denom)
    }
}

fn gcd_usize(mut a: usize, mut b: usize) -> usize {
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

fn is_coprime_with_prev(candidate: usize, prev: &[usize], count: usize) -> bool {
    let mut i = 0;
    while i < count {
        if candidate == prev[i] || gcd_usize(candidate, prev[i]) != 1 {
            return false;
        }
        i += 1;
    }
    true
}

fn compute_coprime_spring_delays(sample_rate_hz: f32) -> [usize; MAX_SPRING_COUNT] {
    let ratio = sample_rate_hz / 48_000.0;
    let max_allowed = MAX_DELAY_SAMPLES - 2;
    let mut delays = [0usize; MAX_SPRING_COUNT];
    let mut i = 0;
    while i < MAX_SPRING_COUNT {
        let scaled = ((BASE_SPRING_DELAYS_48K[i] as f32) * ratio + 0.5) as usize;
        let clamped = if scaled < 67 {
            67 + i * 29
        } else if scaled > max_allowed {
            max_allowed - (MAX_SPRING_COUNT - 1 - i) * 37
        } else {
            scaled
        };
        let mut candidate = if clamped % 2 == 0 {
            clamped.saturating_sub(1)
        } else {
            clamped
        };
        while candidate > 31 && !is_coprime_with_prev(candidate, &delays, i) {
            candidate = candidate.saturating_sub(2);
        }
        delays[i] = candidate;
        i += 1;
    }
    delays
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    fn new(initial: f32, smoothing_ms: f32, sample_rate_hz: f32) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        };
        s.set_time(smoothing_ms, sample_rate_hz);
        s
    }

    fn set_time(&mut self, smoothing_ms: f32, sample_rate_hz: f32) {
        if smoothing_ms <= 0.001 {
            self.coeff = 1.0;
        } else {
            let samples = (smoothing_ms * 0.001) * sample_rate_hz;
            self.coeff = clamp_f32(1.0 - exp_approx(-1.0 / samples), 1.0e-5, 1.0);
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn snap(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.current = flush_denormal(self.current + self.coeff * (self.target - self.current));
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    r: f32,
    x1: f32,
    y1: f32,
}

impl DcBlocker {
    fn new(sample_rate_hz: f32) -> Self {
        let r = clamp_f32(
            exp_approx(-TAU * DC_BLOCKER_CUTOFF_HZ / sample_rate_hz),
            0.9,
            0.9995,
        );
        Self {
            r,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = flush_denormal(x - self.x1 + self.r * self.y1);
        self.x1 = flush_denormal(x);
        self.y1 = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct DampingLowpass {
    alpha: f32,
    z1: f32,
}

impl DampingLowpass {
    fn new(cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let mut lp = Self {
            alpha: 0.5,
            z1: 0.0,
        };
        lp.set_cutoff(cutoff_hz, sample_rate_hz);
        lp
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, sample_rate_hz: f32) {
        let omega = TAU * clamp_f32(cutoff_hz, MIN_DAMPING_CUTOFF_HZ, sample_rate_hz * 0.45)
            / sample_rate_hz;
        self.alpha = clamp_f32(1.0 - exp_approx(-omega), 0.005, 0.995);
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        self.z1 = flush_denormal(self.z1 + self.alpha * (x - self.z1));
        self.z1
    }
}

#[derive(Debug, Clone, Copy)]
struct TensionPeakFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    s1: f32,
    s2: f32,
}

impl TensionPeakFilter {
    fn new(freq_hz: f32, gain_db: f32, q: f32, sample_rate_hz: f32) -> Self {
        let mut f = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            s1: 0.0,
            s2: 0.0,
        };
        f.configure(freq_hz, gain_db, q, sample_rate_hz);
        f
    }

    fn configure(&mut self, freq_hz: f32, gain_db: f32, q: f32, sample_rate_hz: f32) {
        let a_amp = db_to_linear(gain_db * 0.5);
        let omega =
            TAU * clamp_f32(freq_hz, MIN_TENSION_PEAK_HZ, sample_rate_hz * 0.45) / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_approx(omega);
        let alpha = sin_w / (2.0 * clamp_f32(q, MIN_TENSION_PEAK_Q, MAX_TENSION_PEAK_Q));
        let b0 = 1.0 + alpha * a_amp;
        let b1 = -2.0 * cos_w;
        let b2 = 1.0 - alpha * a_amp;
        let a0 = 1.0 + alpha / a_amp;
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha / a_amp;
        let inv_a0 = if a0.abs() < 1.0e-6 { 1.0 } else { 1.0 / a0 };
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    fn reset(&mut self) {
        self.s1 = 0.0;
        self.s2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = flush_denormal(self.b0 * x + self.s1);
        self.s1 = flush_denormal(self.b1 * x - self.a1 * y + self.s2);
        self.s2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct FirstOrderAllpass {
    coeff: f32,
    x1: f32,
    y1: f32,
}

impl FirstOrderAllpass {
    fn new() -> Self {
        Self {
            coeff: 0.0,
            x1: 0.0,
            y1: 0.0,
        }
    }

    fn set_cutoff(&mut self, cutoff_hz: f32, dispersion_amount: f32, sample_rate_hz: f32) {
        if dispersion_amount <= 1.0e-6 {
            self.coeff = 0.0;
            return;
        }
        let t = tan_approx(
            PI * clamp_f32(cutoff_hz, MIN_DISPERSION_CUTOFF_HZ, sample_rate_hz * 0.45)
                / sample_rate_hz,
        );
        let base_a = clamp_f32((t - 1.0) / (t + 1.0), -0.92, 0.92);
        self.coeff = base_a * dispersion_amount;
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let a = self.coeff;
        if a.abs() < 1.0e-6 {
            self.x1 = flush_denormal(x);
            self.y1 = self.x1;
            return self.y1;
        }
        let y = flush_denormal(a * x + self.x1 - a * self.y1);
        self.x1 = flush_denormal(x);
        self.y1 = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct SecondOrderAllpass {
    a1: f32,
    a2: f32,
    x1: f32,
    x2: f32,
    y1: f32,
    y2: f32,
}

impl SecondOrderAllpass {
    fn new() -> Self {
        Self {
            a1: 0.0,
            a2: 0.0,
            x1: 0.0,
            x2: 0.0,
            y1: 0.0,
            y2: 0.0,
        }
    }

    fn configure(&mut self, center_hz: f32, dispersion_amount: f32, sample_rate_hz: f32) {
        if dispersion_amount <= 1.0e-6 {
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }
        let radius = clamp_f32(0.86 * dispersion_amount, 0.0, 0.88);
        let omega = TAU * clamp_f32(center_hz, MIN_DISPERSION_CUTOFF_HZ, sample_rate_hz * 0.45)
            / sample_rate_hz;
        let (_, cos_w) = sin_cos_approx(omega);
        self.a1 = -2.0 * radius * cos_w;
        self.a2 = radius * radius;
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.x2 = 0.0;
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        if self.a2 < 1.0e-6 {
            self.x2 = self.x1;
            self.x1 = flush_denormal(x);
            self.y2 = self.y1;
            self.y1 = self.x1;
            return self.y1;
        }
        let y = flush_denormal(
            self.a2 * x + self.a1 * self.x1 + self.x2 - self.a1 * self.y1 - self.a2 * self.y2,
        );
        self.x2 = self.x1;
        self.x1 = flush_denormal(x);
        self.y2 = self.y1;
        self.y1 = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct DispersiveAllpassCascade {
    first_order: [FirstOrderAllpass; MAX_ALLPASS_STAGES],
    second_order: [SecondOrderAllpass; MAX_ALLPASS_STAGES],
    active_stages: usize,
    dispersion_amount: f32,
}

impl DispersiveAllpassCascade {
    fn new(stages: usize, dispersion_amount: f32, cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        let mut cascade = Self {
            first_order: [FirstOrderAllpass::new(); MAX_ALLPASS_STAGES],
            second_order: [SecondOrderAllpass::new(); MAX_ALLPASS_STAGES],
            active_stages: stages,
            dispersion_amount,
        };
        cascade.configure(stages, dispersion_amount, cutoff_hz, sample_rate_hz);
        cascade
    }

    fn configure(
        &mut self,
        stages: usize,
        dispersion_amount: f32,
        cutoff_hz: f32,
        sample_rate_hz: f32,
    ) {
        self.active_stages = stages;
        self.dispersion_amount = clamp_f32(dispersion_amount, 0.0, 1.0);
        let max_f = sample_rate_hz * 0.44;
        let mut i = 0;
        while i < MAX_ALLPASS_STAGES {
            let spread_factor = 0.68 + 0.06 * (i as f32);
            let f1 = clamp_f32(cutoff_hz * spread_factor, MIN_DISPERSION_CUTOFF_HZ, max_f);
            let f2 = clamp_f32(
                cutoff_hz * (0.82 + 0.045 * (i as f32)),
                MIN_DISPERSION_CUTOFF_HZ,
                max_f,
            );
            self.first_order[i].set_cutoff(f1, self.dispersion_amount, sample_rate_hz);
            self.second_order[i].configure(f2, self.dispersion_amount, sample_rate_hz);
            i += 1;
        }
    }

    fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_ALLPASS_STAGES {
            self.first_order[i].reset();
            self.second_order[i].reset();
            i += 1;
        }
    }

    #[inline]
    fn process_sample(&mut self, input: f32) -> f32 {
        if self.dispersion_amount <= 1.0e-6 {
            return flush_denormal(input);
        }
        let mut x = flush_denormal(input);
        let mut i = 0;
        while i < self.active_stages {
            if i % 2 == 0 {
                x = self.first_order[i].process(x);
            } else {
                x = self.second_order[i].process(x);
            }
            i += 1;
        }
        flush_denormal(x)
    }
}

#[derive(Debug, Clone, Copy)]
struct FixedDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    delay_samples: usize,
}

impl FixedDelayLine {
    fn new(delay_samples: usize) -> Self {
        let clamped = if delay_samples < 1 {
            1
        } else if delay_samples >= MAX_DELAY_SAMPLES {
            MAX_DELAY_SAMPLES - 1
        } else {
            delay_samples
        };
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            delay_samples: clamped,
        }
    }

    fn reset(&mut self) {
        let mut i = 0;
        while i < MAX_DELAY_SAMPLES {
            self.buffer[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
    }

    #[inline]
    fn read(&self) -> f32 {
        let read_pos =
            (self.write_pos + MAX_DELAY_SAMPLES - self.delay_samples) % MAX_DELAY_SAMPLES;
        self.buffer[read_pos]
    }

    #[inline]
    fn write(&mut self, sample: f32) {
        self.buffer[self.write_pos] = flush_denormal(sample);
        self.write_pos += 1;
        if self.write_pos >= MAX_DELAY_SAMPLES {
            self.write_pos = 0;
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SpringTankBranch {
    delay: FixedDelayLine,
    damping: DampingLowpass,
    dc_blocker: DcBlocker,
}

impl SpringTankBranch {
    fn new(delay_samples: usize, damping_cutoff_hz: f32, sample_rate_hz: f32) -> Self {
        Self {
            delay: FixedDelayLine::new(delay_samples),
            damping: DampingLowpass::new(damping_cutoff_hz, sample_rate_hz),
            dc_blocker: DcBlocker::new(sample_rate_hz),
        }
    }

    fn reset(&mut self) {
        self.delay.reset();
        self.damping.reset();
        self.dc_blocker.reset();
    }
}

#[derive(Debug, Clone, Copy)]
struct MagneticDriveStage {
    dc_blocker: DcBlocker,
}

impl MagneticDriveStage {
    fn new(sample_rate_hz: f32) -> Self {
        Self {
            dc_blocker: DcBlocker::new(sample_rate_hz),
        }
    }

    fn reset(&mut self) {
        self.dc_blocker.reset();
    }

    #[inline]
    fn process(&mut self, x: f32, drive: f32, asymmetry: f32) -> f32 {
        let gain = 1.0 + drive * 4.5;
        let bias = asymmetry * drive * 0.35;
        let offset = tanh_approx(gain * bias);
        let shaped = tanh_approx(gain * (x + bias)) - offset;
        let slope = 1.0 - offset * offset;
        let norm = gain * if slope < 0.25 { 0.25 } else { slope };
        let compensated = shaped / if norm < 1.0 { 1.0 } else { norm };
        self.dc_blocker.process(compensated)
    }
}

#[derive(Debug, Clone, Copy)]
struct DripExciter {
    fast_env: f32,
    slow_env: f32,
    fast_coeff: f32,
    slow_coeff: f32,
    kick_env: f32,
    kick_decay: f32,
    kick_phase: f32,
    kick_phase_inc: f32,
}

impl DripExciter {
    fn new(sample_rate_hz: f32) -> Self {
        let fast_coeff = clamp_f32(
            1.0 - exp_approx(-1.0 / (0.002 * sample_rate_hz)),
            0.001,
            0.99,
        );
        let slow_coeff = clamp_f32(
            1.0 - exp_approx(-1.0 / (0.035 * sample_rate_hz)),
            0.0001,
            0.5,
        );
        let kick_decay = clamp_f32(exp_approx(-1.0 / (0.022 * sample_rate_hz)), 0.95, 0.9999);
        let kick_phase_inc = TAU * 215.0 / sample_rate_hz;
        Self {
            fast_env: 0.0,
            slow_env: 0.0,
            fast_coeff,
            slow_coeff,
            kick_env: 0.0,
            kick_decay,
            kick_phase: 0.0,
            kick_phase_inc,
        }
    }

    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.kick_env = 0.0;
        self.kick_phase = 0.0;
    }

    fn trigger_kick(&mut self, velocity: f32) {
        let v = clamp_f32(velocity, 0.0, 1.0);
        self.kick_env = clamp_f32(self.kick_env + v * 0.95, 0.0, 1.25);
        self.kick_phase = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32, drip_intensity: f32) -> f32 {
        let level = input.abs();
        self.fast_env = flush_denormal(self.fast_env + self.fast_coeff * (level - self.fast_env));
        self.slow_env = flush_denormal(self.slow_env + self.slow_coeff * (level - self.slow_env));
        let transient = if self.fast_env > self.slow_env {
            clamp_f32((self.fast_env - self.slow_env) * 2.5, 0.0, 1.0)
        } else {
            0.0
        };
        let drip_accent = input * transient * drip_intensity * 0.65;
        let kick_signal = if self.kick_env > 1.0e-6 {
            let (s1, _) = sin_cos_approx(self.kick_phase);
            let (s2, _) = sin_cos_approx(self.kick_phase * 2.73);
            self.kick_phase += self.kick_phase_inc;
            if self.kick_phase >= TAU {
                self.kick_phase -= TAU;
            }
            let out = self.kick_env * (0.65 * s1 + 0.35 * s2);
            self.kick_env = flush_denormal(self.kick_env * self.kick_decay);
            out
        } else {
            self.kick_env = 0.0;
            0.0
        };
        flush_denormal(drip_accent + kick_signal)
    }

    fn envelope(&self) -> f32 {
        let e = if self.kick_env > self.fast_env {
            self.kick_env
        } else {
            self.fast_env
        };
        flush_denormal(e)
    }
}

fn apply_cross_coupling(
    inputs: [f32; MAX_SPRING_COUNT],
    spring_count: usize,
    cross_coupling: f32,
) -> [f32; MAX_SPRING_COUNT] {
    if spring_count == 2 {
        let theta = cross_coupling * (PI * 0.5);
        let (s, c) = sin_cos_approx(theta);
        let y0 = flush_denormal(c * inputs[0] + s * inputs[1]);
        let y1 = flush_denormal(-s * inputs[0] + c * inputs[1]);
        return [y0, y1, 0.0];
    }
    let theta = cross_coupling * (PI * 0.8);
    let (s, c) = sin_cos_approx(theta);
    let one_minus_c = 1.0 - c;
    let inv_3 = 1.0 / 3.0;
    let inv_sqrt3 = 0.577_350_26;
    let diag = c + one_minus_c * inv_3;
    let off_pos = one_minus_c * inv_3 + s * inv_sqrt3;
    let off_neg = one_minus_c * inv_3 - s * inv_sqrt3;
    let y0 = flush_denormal(diag * inputs[0] + off_neg * inputs[1] + off_pos * inputs[2]);
    let y1 = flush_denormal(off_pos * inputs[0] + diag * inputs[1] + off_neg * inputs[2]);
    let y2 = flush_denormal(off_neg * inputs[0] + off_pos * inputs[1] + diag * inputs[2]);
    [y0, y1, y2]
}

#[derive(Debug, Clone)]
pub struct SpringReverbDispersiveAllpassTankDsp {
    config: SpringReverbConfig,
    spring_delays: [usize; MAX_SPRING_COUNT],
    drive_stage: MagneticDriveStage,
    drip_exciter: DripExciter,
    dispersion_cascade: DispersiveAllpassCascade,
    springs: [SpringTankBranch; MAX_SPRING_COUNT],
    tension_peak_left: TensionPeakFilter,
    tension_peak_right: TensionPeakFilter,
    decay_smoother: OnePoleSmoother,
    coupling_smoother: OnePoleSmoother,
    drive_smoother: OnePoleSmoother,
    asymmetry_smoother: OnePoleSmoother,
    drip_smoother: OnePoleSmoother,
    spread_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    energy_rms_sq: f32,
    energy_coeff: f32,
    sanitized_non_finite_count: u64,
    processed_frames: u64,
}

impl SpringReverbDispersiveAllpassTankDsp {
    pub fn new(config: SpringReverbConfig) -> Result<Self, SpringReverbError> {
        config.validate()?;
        let delays = compute_coprime_spring_delays(config.sample_rate_hz);
        let sr = config.sample_rate_hz;
        let springs = [
            SpringTankBranch::new(delays[0], config.damping_cutoff_hz, sr),
            SpringTankBranch::new(delays[1], config.damping_cutoff_hz * 0.96, sr),
            SpringTankBranch::new(delays[2], config.damping_cutoff_hz * 0.92, sr),
        ];
        let energy_coeff = clamp_f32(1.0 - exp_approx(-1.0 / (0.04 * sr)), 0.0001, 0.25);
        Ok(Self {
            config,
            spring_delays: delays,
            drive_stage: MagneticDriveStage::new(sr),
            drip_exciter: DripExciter::new(sr),
            dispersion_cascade: DispersiveAllpassCascade::new(
                config.allpass_stages,
                config.dispersion_amount,
                config.dispersion_cutoff_hz,
                sr,
            ),
            springs,
            tension_peak_left: TensionPeakFilter::new(
                config.tension_peak_hz,
                config.tension_peak_gain_db,
                config.tension_peak_q,
                sr,
            ),
            tension_peak_right: TensionPeakFilter::new(
                config.tension_peak_hz,
                config.tension_peak_gain_db,
                config.tension_peak_q,
                sr,
            ),
            decay_smoother: OnePoleSmoother::new(config.decay, config.smoothing_ms, sr),
            coupling_smoother: OnePoleSmoother::new(config.cross_coupling, config.smoothing_ms, sr),
            drive_smoother: OnePoleSmoother::new(config.drive, config.smoothing_ms, sr),
            asymmetry_smoother: OnePoleSmoother::new(config.asymmetry, config.smoothing_ms, sr),
            drip_smoother: OnePoleSmoother::new(config.drip_intensity, config.smoothing_ms, sr),
            spread_smoother: OnePoleSmoother::new(config.stereo_spread, config.smoothing_ms, sr),
            mix_smoother: OnePoleSmoother::new(config.mix, config.smoothing_ms, sr),
            energy_rms_sq: 0.0,
            energy_coeff,
            sanitized_non_finite_count: 0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> SpringReverbConfig {
        self.config
    }

    pub fn spring_delay_samples(&self) -> [usize; MAX_SPRING_COUNT] {
        self.spring_delays
    }

    pub fn set_config(&mut self, config: SpringReverbConfig) -> Result<(), SpringReverbError> {
        config.validate()?;
        let sample_rate_changed =
            (config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-3;
        if sample_rate_changed {
            *self = Self::new(config)?;
            return Ok(());
        }
        let sr = config.sample_rate_hz;
        self.config = config;
        self.dispersion_cascade.configure(
            config.allpass_stages,
            config.dispersion_amount,
            config.dispersion_cutoff_hz,
            sr,
        );
        self.springs[0]
            .damping
            .set_cutoff(config.damping_cutoff_hz, sr);
        self.springs[1]
            .damping
            .set_cutoff(config.damping_cutoff_hz * 0.96, sr);
        self.springs[2]
            .damping
            .set_cutoff(config.damping_cutoff_hz * 0.92, sr);
        self.tension_peak_left.configure(
            config.tension_peak_hz,
            config.tension_peak_gain_db,
            config.tension_peak_q,
            sr,
        );
        self.tension_peak_right.configure(
            config.tension_peak_hz,
            config.tension_peak_gain_db,
            config.tension_peak_q,
            sr,
        );
        self.decay_smoother.set_time(config.smoothing_ms, sr);
        self.coupling_smoother.set_time(config.smoothing_ms, sr);
        self.drive_smoother.set_time(config.smoothing_ms, sr);
        self.asymmetry_smoother.set_time(config.smoothing_ms, sr);
        self.drip_smoother.set_time(config.smoothing_ms, sr);
        self.spread_smoother.set_time(config.smoothing_ms, sr);
        self.mix_smoother.set_time(config.smoothing_ms, sr);
        self.decay_smoother.set_target(config.decay);
        self.coupling_smoother.set_target(config.cross_coupling);
        self.drive_smoother.set_target(config.drive);
        self.asymmetry_smoother.set_target(config.asymmetry);
        self.drip_smoother.set_target(config.drip_intensity);
        self.spread_smoother.set_target(config.stereo_spread);
        self.mix_smoother.set_target(config.mix);
        Ok(())
    }

    pub fn set_dispersion(&mut self, amount: f32, cutoff_hz: f32) -> Result<(), SpringReverbError> {
        let mut next = self.config;
        next.dispersion_amount = amount;
        next.dispersion_cutoff_hz = cutoff_hz;
        self.set_config(next)
    }

    pub fn set_decay(&mut self, decay: f32) -> Result<(), SpringReverbError> {
        let mut next = self.config;
        next.decay = decay;
        self.set_config(next)
    }

    pub fn set_cross_coupling(&mut self, cross_coupling: f32) -> Result<(), SpringReverbError> {
        let mut next = self.config;
        next.cross_coupling = cross_coupling;
        self.set_config(next)
    }

    pub fn set_damping_cutoff_hz(&mut self, cutoff_hz: f32) -> Result<(), SpringReverbError> {
        let mut next = self.config;
        next.damping_cutoff_hz = cutoff_hz;
        self.set_config(next)
    }

    pub fn set_tension_peak(
        &mut self,
        freq_hz: f32,
        gain_db: f32,
        q: f32,
    ) -> Result<(), SpringReverbError> {
        let mut next = self.config;
        next.tension_peak_hz = freq_hz;
        next.tension_peak_gain_db = gain_db;
        next.tension_peak_q = q;
        self.set_config(next)
    }

    pub fn set_drive(&mut self, drive: f32, asymmetry: f32) -> Result<(), SpringReverbError> {
        let mut next = self.config;
        next.drive = drive;
        next.asymmetry = asymmetry;
        self.set_config(next)
    }

    pub fn set_drip_intensity(&mut self, drip_intensity: f32) -> Result<(), SpringReverbError> {
        let mut next = self.config;
        next.drip_intensity = drip_intensity;
        self.set_config(next)
    }

    pub fn set_stereo_spread(&mut self, stereo_spread: f32) -> Result<(), SpringReverbError> {
        let mut next = self.config;
        next.stereo_spread = stereo_spread;
        self.set_config(next)
    }

    pub fn set_mix(&mut self, mix: f32) -> Result<(), SpringReverbError> {
        let mut next = self.config;
        next.mix = mix;
        self.set_config(next)
    }

    pub fn trigger_tank_kick(&mut self, velocity: f32) -> Result<(), SpringReverbError> {
        if !velocity.is_finite() || velocity < 0.0 || velocity > 1.0 {
            return Err(SpringReverbError::InvalidKickVelocity);
        }
        self.drip_exciter.trigger_kick(velocity);
        Ok(())
    }

    pub fn process_dispersion_only(&mut self, sample: f32) -> f32 {
        let clean = sanitize_sample(sample, &mut self.sanitized_non_finite_count);
        self.dispersion_cascade.process_sample(clean)
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left, &mut self.sanitized_non_finite_count);
        let dry_r = sanitize_sample(right, &mut self.sanitized_non_finite_count);

        let decay = clamp_f32(self.decay_smoother.next(), 0.0, MAX_SAFE_DECAY);
        let coupling = clamp_f32(self.coupling_smoother.next(), 0.0, MAX_CROSS_COUPLING);
        let drive = clamp_f32(self.drive_smoother.next(), 0.0, 1.0);
        let asymmetry = clamp_f32(self.asymmetry_smoother.next(), -1.0, 1.0);
        let drip = clamp_f32(self.drip_smoother.next(), 0.0, 1.0);
        let spread = clamp_f32(self.spread_smoother.next(), 0.0, 1.0);
        let mix = clamp_f32(self.mix_smoother.next(), 0.0, 1.0);

        let mono_in = flush_denormal(0.5 * (dry_l + dry_r));
        let driven = self.drive_stage.process(mono_in, drive, asymmetry);
        let drip_boost = self.drip_exciter.process(driven, drip);
        let excited = flush_denormal(driven + drip_boost);
        let dispersed = self.dispersion_cascade.process_sample(excited);

        let spring_count = self.config.spring_count;
        let mut raw_taps = [0.0f32; MAX_SPRING_COUNT];
        let mut i = 0;
        while i < spring_count {
            let delayed = self.springs[i].delay.read();
            let damped = self.springs[i].damping.process(delayed);
            let dc_free = self.springs[i].dc_blocker.process(damped);
            raw_taps[i] = flush_denormal(dc_free);
            i += 1;
        }

        let coupled = apply_cross_coupling(raw_taps, spring_count, coupling);
        let input_scale = 1.0 / (spring_count as f32);
        let mut j = 0;
        while j < spring_count {
            let polarity = if j == 1 { -1.0 } else { 1.0 };
            let feed_in = dispersed * input_scale * polarity * SPRING_TRIM_GAINS[j];
            let feedback = coupled[j] * decay;
            let tank_write = tanh_approx((feed_in + feedback) * 0.75) / 0.75;
            self.springs[j].delay.write(tank_write);
            j += 1;
        }

        let (wet_raw_l, wet_raw_r) = if spring_count == 2 {
            let l = 0.72 * raw_taps[0] - 0.62 * raw_taps[1];
            let r = -0.62 * raw_taps[0] + 0.72 * raw_taps[1];
            (l, r)
        } else {
            let l = 0.58 * raw_taps[0] - 0.44 * raw_taps[1] + 0.36 * raw_taps[2];
            let r = 0.36 * raw_taps[0] + 0.44 * raw_taps[1] - 0.58 * raw_taps[2];
            (l, r)
        };

        let shaped_l = self.tension_peak_left.process(wet_raw_l);
        let shaped_r = self.tension_peak_right.process(wet_raw_r);

        let mid = 0.5 * (shaped_l + shaped_r);
        let side = 0.5 * (shaped_l - shaped_r) * spread;
        let wet_l = flush_denormal(mid + side);
        let wet_r = flush_denormal(mid - side);

        let energy_inst = 0.5 * (wet_l * wet_l + wet_r * wet_r);
        self.energy_rms_sq = flush_denormal(
            self.energy_rms_sq + self.energy_coeff * (energy_inst - self.energy_rms_sq),
        );

        let out_l = flush_denormal(dry_l * (1.0 - mix) + wet_l * mix);
        let out_r = flush_denormal(dry_r * (1.0 - mix) + wet_r * mix);
        self.processed_frames = self.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_stereo_buffer(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), SpringReverbError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(SpringReverbError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < len {
            let (l, r) = self.process_frame(in_left[i], in_right[i]);
            out_left[i] = l;
            out_right[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), SpringReverbError> {
        if left.len() != right.len() {
            return Err(SpringReverbError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let (l, r) = self.process_frame(left[i], right[i]);
            left[i] = l;
            right[i] = r;
            i += 1;
        }
        Ok(())
    }

    pub fn diagnostics(&self) -> SpringReverbDiagnostics {
        SpringReverbDiagnostics {
            sanitized_non_finite_count: self.sanitized_non_finite_count,
            processed_frames: self.processed_frames,
            active_spring_count: self.config.spring_count,
            active_allpass_stages: self.config.allpass_stages,
            tank_energy_rms_est: sqrt_approx(self.energy_rms_sq),
            drip_envelope: self.drip_exciter.envelope(),
        }
    }

    pub fn reset(&mut self) {
        self.drive_stage.reset();
        self.drip_exciter.reset();
        self.dispersion_cascade.reset();
        let mut i = 0;
        while i < MAX_SPRING_COUNT {
            self.springs[i].reset();
            i += 1;
        }
        self.tension_peak_left.reset();
        self.tension_peak_right.reset();
        self.decay_smoother.snap(self.config.decay);
        self.coupling_smoother.snap(self.config.cross_coupling);
        self.drive_smoother.snap(self.config.drive);
        self.asymmetry_smoother.snap(self.config.asymmetry);
        self.drip_smoother.snap(self.config.drip_intensity);
        self.spread_smoother.snap(self.config.stereo_spread);
        self.mix_smoother.snap(self.config.mix);
        self.energy_rms_sq = 0.0;
        self.sanitized_non_finite_count = 0;
        self.processed_frames = 0;
    }
}

#[cfg(test)]
mod tests;
