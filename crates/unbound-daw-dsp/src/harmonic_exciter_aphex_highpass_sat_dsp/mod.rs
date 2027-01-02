#![cfg_attr(not(test), no_std)]

#[cfg(test)]
mod tests;

use core::fmt;

const PI: f64 = 3.14159265358979323846264338327950288;
const TWO_PI: f64 = 6.28318530717958647692528676655900577;
const HALF_PI: f64 = 1.57079632679489661923132169163975144;
const LN_2: f64 = 0.693147180559945309417232121458176568;
const LN_10: f64 = 2.30258509299404568401799145468436421;
const INV_LN_2: f64 = 1.44269504088896340735992468100189214;
const SQRT_HALF: f64 = 0.7071067811865476;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const MIN_SR: f64 = 8000.0;
const MAX_SR: f64 = 384000.0;

pub fn min_sample_rate_hz() -> f64 {
    MIN_SR
}

pub fn max_sample_rate_hz() -> f64 {
    MAX_SR
}

pub fn zero_latency_samples() -> usize {
    0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExciterError {
    InvalidSampleRate,
    InvalidSidechainCutoff,
    SidechainCutoffAboveNyquist,
    InvalidFilterQ,
    InvalidDriveDb,
    InvalidEvenOddBalance,
    InvalidAsymmetryBias,
    InvalidDynamicSensitivity,
    InvalidPostHpfCutoff,
    PostHpfCutoffAboveNyquist,
    InvalidWetCeilingDb,
    InvalidLimiterAttackMs,
    InvalidLimiterReleaseMs,
    InvalidPhaseShift,
    InvalidWetMix,
    InvalidOutputTrimDb,
    InvalidSmoothingMs,
    StereoBufferLengthMismatch,
}

impl fmt::Display for ExciterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 至 384000 赫兹之间",
            Self::InvalidSidechainCutoff => "侧支高通截止频率无效，必须在 500 至 16000 赫兹之间",
            Self::SidechainCutoffAboveNyquist => {
                "侧支高通截止频率过高，不能超过采样率的百分之四十五"
            }
            Self::InvalidFilterQ => "高通滤波器品质因数无效，必须在 0.5 至 4.0 之间",
            Self::InvalidDriveDb => "谐波激励驱动量无效，必须在 0 至 36 分贝之间",
            Self::InvalidEvenOddBalance => "偶次与奇次谐波比例无效，必须在 0.0 至 1.0 之间",
            Self::InvalidAsymmetryBias => "非对称偏置量无效，必须在 0.0 至 0.85 之间",
            Self::InvalidDynamicSensitivity => "动态包络敏感度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidPostHpfCutoff => "后置隔直高通频率无效，必须在 20 至 12000 赫兹之间",
            Self::PostHpfCutoffAboveNyquist => "后置隔直高通频率过高，不能超过采样率的百分之四十五",
            Self::InvalidWetCeilingDb => "湿声限幅天花板无效，必须在负 24 至 0 分贝之间",
            Self::InvalidLimiterAttackMs => "限幅启动时间无效，必须在 0.05 至 50 毫秒之间",
            Self::InvalidLimiterReleaseMs => "限幅释放时间无效，必须在 5 至 500 毫秒之间",
            Self::InvalidPhaseShift => "侧支相位偏移量无效，必须在 0.0 至 1.0 之间",
            Self::InvalidWetMix => "湿声混合比例无效，必须在 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出增益补偿无效，必须在负 24 至正 12 分贝之间",
            Self::InvalidSmoothingMs => "参数平滑时间无效，必须在 0.5 至 200 毫秒之间",
            Self::StereoBufferLengthMismatch => "左右声道缓冲区长度不一致",
        };
        f.write_str(msg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExciterPreset {
    VocalAir,
    MasterSheen,
    WarmTube,
    PercussionSparkle,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterConfig {
    pub sample_rate_hz: f64,
    pub sidechain_hpf_hz: f64,
    pub sidechain_q: f64,
    pub drive_db: f64,
    pub even_odd_balance: f64,
    pub asymmetry_bias: f64,
    pub dynamic_sensitivity: f64,
    pub post_hpf_hz: f64,
    pub wet_ceiling_db: f64,
    pub limiter_attack_ms: f64,
    pub limiter_release_ms: f64,
    pub phase_shift: f64,
    pub wet_mix: f64,
    pub output_trim_db: f64,
    pub smoothing_ms: f64,
    pub invert_wet_phase: bool,
    pub solo_wet: bool,
    pub bypass: bool,
}

impl Default for ExciterConfig {
    fn default() -> Self {
        Self::from_preset(ExciterPreset::VocalAir, 48000.0)
    }
}

impl ExciterConfig {
    pub fn from_preset(preset: ExciterPreset, sample_rate_hz: f64) -> Self {
        const TABLE: [[f64; 13]; 4] = [
            [
                3200.0, SQRT_HALF, 12.0, 0.42, 0.35, 0.25, 2400.0, -1.0, 0.25, 45.0, 0.22, 0.28,
                12.0,
            ],
            [
                5500.0, SQRT_HALF, 8.5, 0.55, 0.24, 0.3, 4200.0, -1.5, 0.2, 60.0, 0.15, 0.18, 15.0,
            ],
            [
                1800.0, 0.65, 15.0, 0.15, 0.55, 0.2, 1200.0, -1.0, 0.4, 55.0, 0.3, 0.32, 10.0,
            ],
            [
                4200.0, 0.9, 16.0, 0.78, 0.2, 0.45, 3000.0, -0.5, 0.12, 30.0, 0.18, 0.25, 8.0,
            ],
        ];
        let p = TABLE[preset as usize];
        Self {
            sample_rate_hz,
            sidechain_hpf_hz: p[0],
            sidechain_q: p[1],
            drive_db: p[2],
            even_odd_balance: p[3],
            asymmetry_bias: p[4],
            dynamic_sensitivity: p[5],
            post_hpf_hz: p[6],
            wet_ceiling_db: p[7],
            limiter_attack_ms: p[8],
            limiter_release_ms: p[9],
            phase_shift: p[10],
            wet_mix: p[11],
            output_trim_db: 0.0,
            smoothing_ms: p[12],
            invert_wet_phase: false,
            solo_wet: false,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), ExciterError> {
        use ExciterError as E;
        let nyq = self.sample_rate_hz * 0.45;
        let rules = [
            (self.sample_rate_hz, MIN_SR, MAX_SR, E::InvalidSampleRate),
            (
                self.sidechain_hpf_hz,
                500.0,
                16000.0,
                E::InvalidSidechainCutoff,
            ),
            (self.sidechain_q, 0.5, 4.0, E::InvalidFilterQ),
            (self.drive_db, 0.0, 36.0, E::InvalidDriveDb),
            (self.even_odd_balance, 0.0, 1.0, E::InvalidEvenOddBalance),
            (self.asymmetry_bias, 0.0, 0.85, E::InvalidAsymmetryBias),
            (
                self.dynamic_sensitivity,
                0.0,
                1.0,
                E::InvalidDynamicSensitivity,
            ),
            (self.post_hpf_hz, 20.0, 12000.0, E::InvalidPostHpfCutoff),
            (self.wet_ceiling_db, -24.0, 0.0, E::InvalidWetCeilingDb),
            (
                self.limiter_attack_ms,
                0.05,
                50.0,
                E::InvalidLimiterAttackMs,
            ),
            (
                self.limiter_release_ms,
                5.0,
                500.0,
                E::InvalidLimiterReleaseMs,
            ),
            (self.phase_shift, 0.0, 1.0, E::InvalidPhaseShift),
            (self.wet_mix, 0.0, 1.0, E::InvalidWetMix),
            (self.output_trim_db, -24.0, 12.0, E::InvalidOutputTrimDb),
            (self.smoothing_ms, 0.5, 200.0, E::InvalidSmoothingMs),
        ];
        let mut i = 0usize;
        while i < rules.len() {
            let (v, lo, hi, err) = rules[i];
            if !v.is_finite() || v < lo || v > hi {
                return Err(err);
            }
            if i == 1 && self.sidechain_hpf_hz > nyq {
                return Err(E::SidechainCutoffAboveNyquist);
            }
            if i == 7 && self.post_hpf_hz > nyq {
                return Err(E::PostHpfCutoffAboveNyquist);
            }
            i += 1;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExciterBlockMetrics {
    pub input_peak: f64,
    pub output_peak: f64,
    pub wet_peak: f64,
    pub input_rms: f64,
    pub output_rms: f64,
    pub wet_rms: f64,
    pub max_limiter_gr_db: f64,
    pub harmonic_injection_db: f64,
    pub wet_dc_offset: f64,
    pub non_finite_inputs: u64,
    pub frames_processed: u64,
}

impl Default for ExciterBlockMetrics {
    fn default() -> Self {
        Self {
            input_peak: 0.0,
            output_peak: 0.0,
            wet_peak: 0.0,
            input_rms: 0.0,
            output_rms: 0.0,
            wet_rms: 0.0,
            max_limiter_gr_db: 0.0,
            harmonic_injection_db: -120.0,
            wet_dc_offset: 0.0,
            non_finite_inputs: 0,
            frames_processed: 0,
        }
    }
}

pub fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

pub fn floor_f64(x: f64) -> f64 {
    let f = (x as i64) as f64;
    if x < f { f - 1.0 } else { f }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1));
    for _ in 0..6 {
        y = 0.5 * (y + x / y);
    }
    y
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { f64::MAX };
    }
    let clamped = x.clamp(-700.0, 700.0);
    let k = floor_f64(clamped * INV_LN_2 + 0.5);
    let r = clamped - k * LN_2;
    const C: [f64; 11] = [
        2.505210838544172e-8,
        2.755731922398589e-7,
        2.755731922398589e-6,
        2.48015873015873e-5,
        1.984126984126984e-4,
        1.388888888888889e-3,
        8.333333333333333e-3,
        4.1666666666666664e-2,
        1.6666666666666666e-1,
        0.5,
        1.0,
    ];
    let mut poly = 0.0;
    for c in C {
        poly = poly * r + c;
    }
    let scale = f64::from_bits((((k as i64) + 1023) as u64) << 52);
    (poly * r + 1.0) * scale
}

pub fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut e = (((bits >> 52) & 0x7ff) as i64 - 1023) as f64;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > 1.4142135623730951 {
        m *= 0.5;
        e += 1.0;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let (mut term, mut sum, mut denom) = (y, y, 3.0);
    for _ in 0..9 {
        term *= y2;
        sum += term / denom;
        denom += 2.0;
    }
    2.0 * sum + e * LN_2
}

pub fn sin_cos_f64(angle: f64) -> (f64, f64) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    let mut x = angle - TWO_PI * floor_f64((angle + PI) / TWO_PI);
    let mut cos_sign = 1.0;
    if x > HALF_PI {
        x = PI - x;
        cos_sign = -1.0;
    } else if x < -HALF_PI {
        x = -PI - x;
        cos_sign = -1.0;
    }
    let x2 = x * x;
    const SC: [(f64, f64); 7] = [
        (-7.647163731819816e-13, -1.1470745597729725e-11),
        (1.6059043836821613e-10, 2.08767569878681e-9),
        (-2.505210838544172e-8, -2.755731922398589e-7),
        (2.755731922398589e-6, 2.48015873015873e-5),
        (-1.984126984126984e-4, -1.388888888888889e-3),
        (8.333333333333333e-3, 4.1666666666666664e-2),
        (-1.6666666666666666e-1, -0.5),
    ];
    let (mut sp, mut cp) = (0.0, 0.0);
    for (s, c) in SC {
        sp = sp * x2 + s;
        cp = cp * x2 + c;
    }
    (x * (1.0 + x2 * sp), (1.0 + x2 * cp) * cos_sign)
}

pub fn tanh_f64(x: f64) -> f64 {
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

pub fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * (LN_10 * 0.05))
}

pub fn linear_to_db(linear: f64) -> f64 {
    let mag = abs_f64(linear);
    if mag <= 1.0e-12 {
        return -240.0;
    }
    (20.0 / LN_10) * ln_f64(mag)
}

fn sanitize_sample(x: f64) -> (f64, bool) {
    if !x.is_finite() {
        (0.0, true)
    } else if abs_f64(x) < DENORMAL_FLOOR {
        (0.0, false)
    } else {
        (x, false)
    }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR || !x.is_finite() {
        0.0
    } else {
        x
    }
}

fn one_pole_coeff(time_ms: f64, sr: f64) -> f64 {
    let tau = (time_ms * 0.001) * sr;
    if tau <= 1.0e-6 {
        0.0
    } else {
        exp_f64(-1.0 / tau)
    }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, time_ms: f64, sr: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: one_pole_coeff(time_ms, sr),
        }
    }

    fn next(&mut self) -> f64 {
        self.current = self.target + self.coeff * (self.current - self.target);
        if abs_f64(self.current - self.target) < 1.0e-12 {
            self.current = self.target;
        }
        self.current
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadHighpass {
    c: [f64; 5],
    z: [f64; 2],
}

impl BiquadHighpass {
    fn update_coeffs(&mut self, cutoff_hz: f64, q: f64, sr: f64) {
        let (sin_w, cos_w) = sin_cos_f64(TWO_PI * cutoff_hz / sr);
        let alpha = sin_w / (2.0 * q);
        let inv = 1.0 / (1.0 + alpha);
        let hc = 0.5 * (1.0 + cos_w) * inv;
        self.c = [
            hc,
            -(1.0 + cos_w) * inv,
            hc,
            (-2.0 * cos_w) * inv,
            (1.0 - alpha) * inv,
        ];
    }

    fn process(&mut self, x: f64) -> f64 {
        let [b0, b1, b2, a1, a2] = self.c;
        let y = b0 * x + self.z[0];
        self.z[0] = flush_denormal(b1 * x - a1 * y + self.z[1]);
        self.z[1] = flush_denormal(b2 * x - a2 * y);
        y
    }

    fn magnitude_at(&self, freq_hz: f64, sr: f64) -> f64 {
        let [b0, b1, b2, a1, a2] = self.c;
        let omega = TWO_PI * freq_hz / sr;
        let ((s1, c1), (s2, c2)) = (sin_cos_f64(omega), sin_cos_f64(2.0 * omega));
        let (nr, ni) = (b0 + b1 * c1 + b2 * c2, -(b1 * s1 + b2 * s2));
        let (dr, di) = (1.0 + a1 * c1 + a2 * c2, -(a1 * s1 + a2 * s2));
        let d2 = dr * dr + di * di;
        if d2 <= 1.0e-24 {
            0.0
        } else {
            sqrt_f64((nr * nr + ni * ni) / d2)
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct FirstOrderAllpass {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl FirstOrderAllpass {
    fn update_coeffs(&mut self, cutoff_hz: f64, phase_shift: f64, sr: f64) {
        if phase_shift <= 1.0e-6 {
            self.coeff = 0.0;
            return;
        }
        let omega = (PI * cutoff_hz / sr).clamp(0.01, HALF_PI - 0.01);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let tan_w = sin_w / cos_w;
        self.coeff = (((tan_w - 1.0) / (tan_w + 1.0)) * phase_shift).clamp(-0.92, 0.92);
    }

    fn process(&mut self, x: f64) -> f64 {
        if abs_f64(self.coeff) <= 1.0e-9 {
            self.prev_in = x;
            self.prev_out = x;
            return x;
        }
        let y = self.coeff * x + self.prev_in - self.coeff * self.prev_out;
        self.prev_in = flush_denormal(x);
        self.prev_out = flush_denormal(y);
        y
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct HarmonicShaperStage {
    envelope: f64,
    dc_tracker: f64,
    coeffs: [f64; 3],
}

impl HarmonicShaperStage {
    fn update_sr(&mut self, sr: f64) {
        self.coeffs = [
            one_pole_coeff(1.5, sr),
            one_pole_coeff(60.0, sr),
            one_pole_coeff(35.0, sr),
        ];
    }

    fn shape(&mut self, hp: f64, drive: f64, balance: f64, bias: f64, sens: f64) -> f64 {
        let level = abs_f64(hp);
        let c = if level > self.envelope {
            self.coeffs[0]
        } else {
            self.coeffs[1]
        };
        self.envelope = flush_denormal(level + c * (self.envelope - level));
        let dyn_scale = (1.0 + sens * (0.65 / (1.0 + 3.0 * self.envelope) - 0.15 * self.envelope))
            .clamp(0.5, 1.8);
        let driven = hp * drive * dyn_scale;
        let odd_core = tanh_f64(driven);
        let odd_branch = 0.55 * odd_core + 0.45 * odd_core * odd_core * odd_core;
        let u = tanh_f64(driven * 0.72);
        let quad = (u * u) / (0.35 + 0.65 * abs_f64(u));
        let asym_raw = 0.35 * u + (0.45 + 0.75 * bias.clamp(0.0, 0.85)) * quad;
        self.dc_tracker = flush_denormal(asym_raw + self.coeffs[2] * (self.dc_tracker - asym_raw));
        let odd_w = balance.clamp(0.0, 1.0);
        (1.0 - odd_w) * (asym_raw - self.dc_tracker) + odd_w * odd_branch
    }
}

#[derive(Debug, Clone, Copy)]
struct AutoPeakLimiter {
    ceiling_lin: f64,
    attack_coeff: f64,
    release_coeff: f64,
    gain_env: f64,
    last_gr_db: f64,
}

impl AutoPeakLimiter {
    fn update_params(&mut self, ceiling_db: f64, atk_ms: f64, rel_ms: f64, sr: f64) {
        self.ceiling_lin = db_to_linear(ceiling_db);
        self.attack_coeff = one_pole_coeff(atk_ms, sr);
        self.release_coeff = one_pole_coeff(rel_ms, sr);
    }

    fn process(&mut self, sample: f64) -> (f64, f64) {
        let peak = abs_f64(sample);
        let target = if peak > self.ceiling_lin && peak > 1.0e-12 {
            self.ceiling_lin / peak
        } else {
            1.0
        };
        let c = if target < self.gain_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.gain_env = target + c * (self.gain_env - target);
        let gain = self.gain_env.clamp(1.0e-6, 1.0);
        let scaled = sample * gain;
        let out = if abs_f64(scaled) > self.ceiling_lin {
            let sign = if scaled < 0.0 { -1.0 } else { 1.0 };
            sign * self.ceiling_lin * tanh_f64(abs_f64(scaled) / self.ceiling_lin)
        } else {
            scaled
        };
        self.last_gr_db = if gain < 1.0 { -linear_to_db(gain) } else { 0.0 };
        (out, self.last_gr_db)
    }
}

#[derive(Debug, Clone, Copy)]
struct ExciterChannel {
    sidechain_hpf: BiquadHighpass,
    phase_allpass: FirstOrderAllpass,
    shaper: HarmonicShaperStage,
    post_dc_hpf: BiquadHighpass,
    limiter: AutoPeakLimiter,
}

impl ExciterChannel {
    fn new(cfg: &ExciterConfig) -> Self {
        let mut ch = Self {
            sidechain_hpf: BiquadHighpass::default(),
            phase_allpass: FirstOrderAllpass::default(),
            shaper: HarmonicShaperStage::default(),
            post_dc_hpf: BiquadHighpass::default(),
            limiter: AutoPeakLimiter {
                ceiling_lin: 1.0,
                attack_coeff: 0.0,
                release_coeff: 0.0,
                gain_env: 1.0,
                last_gr_db: 0.0,
            },
        };
        ch.update_config(cfg);
        ch
    }

    fn update_config(&mut self, cfg: &ExciterConfig) {
        let sr = cfg.sample_rate_hz;
        self.sidechain_hpf
            .update_coeffs(cfg.sidechain_hpf_hz, cfg.sidechain_q, sr);
        self.phase_allpass
            .update_coeffs(cfg.sidechain_hpf_hz, cfg.phase_shift, sr);
        self.shaper.update_sr(sr);
        self.post_dc_hpf
            .update_coeffs(cfg.post_hpf_hz, SQRT_HALF, sr);
        self.limiter.update_params(
            cfg.wet_ceiling_db,
            cfg.limiter_attack_ms,
            cfg.limiter_release_ms,
            sr,
        );
    }

    fn reset(&mut self) {
        self.sidechain_hpf.z = [0.0; 2];
        self.phase_allpass.prev_in = 0.0;
        self.phase_allpass.prev_out = 0.0;
        self.shaper.envelope = 0.0;
        self.shaper.dc_tracker = 0.0;
        self.post_dc_hpf.z = [0.0; 2];
        self.limiter.gain_env = 1.0;
        self.limiter.last_gr_db = 0.0;
    }

    fn process_sample(
        &mut self,
        dry: f64,
        params: [f64; 5],
        cfg: &ExciterConfig,
    ) -> (f64, f64, f64) {
        if cfg.bypass {
            return (dry, 0.0, 0.0);
        }
        let hp = self.sidechain_hpf.process(dry);
        let phased = self.phase_allpass.process(hp);
        let shaped = self.shaper.shape(
            phased,
            params[0],
            params[1],
            params[2],
            cfg.dynamic_sensitivity,
        );
        let dc_free = self.post_dc_hpf.process(shaped);
        let (limited_wet, gr_db) = self.limiter.process(dc_free);
        let polarity = if cfg.invert_wet_phase { -1.0 } else { 1.0 };
        let wet_scaled = limited_wet * polarity * params[3];
        let mixed = if cfg.solo_wet {
            wet_scaled
        } else {
            dry + wet_scaled
        };
        (mixed * params[4], wet_scaled, gr_db)
    }
}

#[derive(Debug, Clone)]
pub struct HarmonicExciterProcessor {
    config: ExciterConfig,
    channels: [ExciterChannel; 2],
    smoothers: [ParamSmoother; 5],
    last_metrics: ExciterBlockMetrics,
}

impl HarmonicExciterProcessor {
    fn smoother_targets(c: &ExciterConfig) -> [f64; 5] {
        [
            db_to_linear(c.drive_db),
            c.even_odd_balance,
            c.asymmetry_bias,
            c.wet_mix,
            db_to_linear(c.output_trim_db),
        ]
    }

    pub fn new(config: ExciterConfig) -> Result<Self, ExciterError> {
        config.validate()?;
        let (sm, sr) = (config.smoothing_ms, config.sample_rate_hz);
        Ok(Self {
            channels: [ExciterChannel::new(&config), ExciterChannel::new(&config)],
            smoothers: Self::smoother_targets(&config).map(|v| ParamSmoother::new(v, sm, sr)),
            config,
            last_metrics: ExciterBlockMetrics::default(),
        })
    }

    pub fn from_preset(preset: ExciterPreset, sample_rate_hz: f64) -> Result<Self, ExciterError> {
        Self::new(ExciterConfig::from_preset(preset, sample_rate_hz))
    }

    pub fn config(&self) -> ExciterConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        zero_latency_samples()
    }

    pub fn last_metrics(&self) -> ExciterBlockMetrics {
        self.last_metrics
    }

    pub fn sidechain_magnitude_at(&self, freq_hz: f64) -> f64 {
        self.channels[0]
            .sidechain_hpf
            .magnitude_at(freq_hz, self.config.sample_rate_hz)
    }

    pub fn post_hpf_magnitude_at(&self, freq_hz: f64) -> f64 {
        self.channels[0]
            .post_dc_hpf
            .magnitude_at(freq_hz, self.config.sample_rate_hz)
    }

    pub fn current_limiter_gr_db(&self) -> (f64, f64) {
        (
            self.channels[0].limiter.last_gr_db,
            self.channels[1].limiter.last_gr_db,
        )
    }

    pub fn update_config(&mut self, config: ExciterConfig) -> Result<(), ExciterError> {
        config.validate()?;
        self.config = config;
        self.channels[0].update_config(&config);
        self.channels[1].update_config(&config);
        let targets = Self::smoother_targets(&config);
        let coeff = one_pole_coeff(config.smoothing_ms, config.sample_rate_hz);
        for (s, &tgt) in self.smoothers.iter_mut().zip(targets.iter()) {
            s.coeff = coeff;
            s.target = tgt;
        }
        Ok(())
    }

    pub fn snap_parameters(&mut self) {
        for s in self.smoothers.iter_mut() {
            s.current = s.target;
        }
    }

    pub fn reset(&mut self) {
        self.channels[0].reset();
        self.channels[1].reset();
        self.snap_parameters();
        self.last_metrics = ExciterBlockMetrics::default();
    }

    fn next_smoothed(&mut self) -> [f64; 5] {
        self.smoothers.each_mut().map(ParamSmoother::next)
    }

    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        let (clean, _) = sanitize_sample(input);
        let params = self.next_smoothed();
        let cfg = self.config;
        self.channels[0].process_sample(clean, params, &cfg).0
    }

    pub fn process_frame_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (clean_l, _) = sanitize_sample(left);
        let (clean_r, _) = sanitize_sample(right);
        let params = self.next_smoothed();
        let cfg = self.config;
        let out_l = self.channels[0].process_sample(clean_l, params, &cfg).0;
        let out_r = self.channels[1].process_sample(clean_r, params, &cfg).0;
        (out_l, out_r)
    }

    pub fn process_mono_in_place(&mut self, samples: &mut [f32]) -> ExciterBlockMetrics {
        let mut acc = MetricsAccumulator::default();
        let cfg = self.config;
        for slot in samples.iter_mut() {
            let params = self.next_smoothed();
            *slot = acc.step(&mut self.channels[0], *slot as f64, params, &cfg) as f32;
        }
        self.last_metrics = acc.finalize(samples.len(), 1);
        self.last_metrics
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<ExciterBlockMetrics, ExciterError> {
        if left.len() != right.len() {
            return Err(ExciterError::StereoBufferLengthMismatch);
        }
        let mut acc = MetricsAccumulator::default();
        let cfg = self.config;
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let params = self.next_smoothed();
            *l = acc.step(&mut self.channels[0], *l as f64, params, &cfg) as f32;
            *r = acc.step(&mut self.channels[1], *r as f64, params, &cfg) as f32;
        }
        self.last_metrics = acc.finalize(left.len(), 2);
        Ok(self.last_metrics)
    }

    pub fn process_stereo_copy(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<ExciterBlockMetrics, ExciterError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(ExciterError::StereoBufferLengthMismatch);
        }
        out_left.copy_from_slice(in_left);
        out_right.copy_from_slice(in_right);
        self.process_stereo_in_place(out_left, out_right)
    }
}

#[derive(Default)]
struct MetricsAccumulator {
    peaks: [f64; 4],
    sq: [f64; 3],
    wet_sum: f64,
    non_finite: u64,
}

impl MetricsAccumulator {
    fn step(
        &mut self,
        ch: &mut ExciterChannel,
        raw: f64,
        params: [f64; 5],
        cfg: &ExciterConfig,
    ) -> f64 {
        let (clean, bad) = sanitize_sample(raw);
        self.non_finite += bad as u64;
        let (out, wet, gr_db) = ch.process_sample(clean, params, cfg);
        self.peaks[0] = max_f64(self.peaks[0], abs_f64(clean));
        self.peaks[1] = max_f64(self.peaks[1], abs_f64(out));
        self.peaks[2] = max_f64(self.peaks[2], abs_f64(wet));
        self.peaks[3] = max_f64(self.peaks[3], gr_db);
        self.sq[0] += clean * clean;
        self.sq[1] += out * out;
        self.sq[2] += wet * wet;
        self.wet_sum += wet;
        out
    }

    fn finalize(&self, frames: usize, channel_count: usize) -> ExciterBlockMetrics {
        if frames == 0 || channel_count == 0 {
            return ExciterBlockMetrics {
                non_finite_inputs: self.non_finite,
                ..ExciterBlockMetrics::default()
            };
        }
        let total = (frames * channel_count) as f64;
        let (input_rms, output_rms, wet_rms) = (
            sqrt_f64(self.sq[0] / total),
            sqrt_f64(self.sq[1] / total),
            sqrt_f64(self.sq[2] / total),
        );
        let harmonic_injection_db = if input_rms > 1.0e-12 && wet_rms > 1.0e-12 {
            linear_to_db(wet_rms / input_rms)
        } else if wet_rms > 1.0e-12 {
            linear_to_db(wet_rms)
        } else {
            -120.0
        };
        ExciterBlockMetrics {
            input_peak: self.peaks[0],
            output_peak: self.peaks[1],
            wet_peak: self.peaks[2],
            input_rms,
            output_rms,
            wet_rms,
            max_limiter_gr_db: self.peaks[3],
            harmonic_injection_db,
            wet_dc_offset: self.wet_sum / total,
            non_finite_inputs: self.non_finite,
            frames_processed: frames as u64,
        }
    }
}
