#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const TWO_PI: f64 = 6.28318530717958647692528676655900577;
const HALF_PI: f64 = 1.57079632679489661923132169163975144;
const SQRT_HALF: f64 = 0.707106781186547524400844362104849039;
const SQRT_TWO: f64 = 1.41421356237309504880168872420969808;
const LN_2: f64 = 0.693147180559945309417232121458176568;
const INV_LN_2: f64 = 1.44269504088896340735992468100189214;
const LN_10: f64 = 2.30258509299404568401799145468436421;
const DENORMAL_FLOOR_F64: f64 = 1.0e-28;
const DENORMAL_FLOOR_F32: f32 = 1.0e-24;
const ENERGY_EPSILON: f64 = 1.0e-18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShufflerError {
    InvalidSampleRate,
    InvalidShufflerFrequency,
    InvalidShufflerGain,
    InvalidShufflerSlope,
    InvalidMidCompRatio,
    InvalidMonoMakerFrequency,
    InvalidCrossoverFrequencies,
    InvalidBandWidth,
    InvalidCorrelationThreshold,
    InvalidProtectionTiming,
    InvalidProtectionStrength,
    InvalidMixOrTrim,
    InvalidBufferLength,
}

impl fmt::Display for ShufflerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidShufflerFrequency => {
                "Blumlein 洗牌器转折频率必须为有限值，位于 40 Hz 至 1200 Hz 之间且低于奈奎斯特上限"
            }
            Self::InvalidShufflerGain => {
                "Blumlein 洗牌器差模增益必须为有限值且位于 -12 dB 至 +12 dB 之间"
            }
            Self::InvalidShufflerSlope => {
                "Blumlein 洗牌器斜率系数必须为有限值且位于 0.25 至 1.5 之间"
            }
            Self::InvalidMidCompRatio => "中声道互补均衡比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidMonoMakerFrequency => {
                "低频单声道聚焦高通频率必须为 0 Hz（关闭）或位于 20 Hz 至 400 Hz 之间的有限值"
            }
            Self::InvalidCrossoverFrequencies => {
                "三段分频点必须为有限正数，满足低中分频不低于 60 Hz、中高分频至少为其 1.25 倍且不超过采样率的 0.42 倍"
            }
            Self::InvalidBandWidth => {
                "高中低三段立体声宽度系数必须为有限值且位于 0.0 至 3.0 之间"
            }
            Self::InvalidCorrelationThreshold => {
                "相位相关度防反相阈值必须为有限值且位于 -0.5 至 +0.9 之间"
            }
            Self::InvalidProtectionTiming => {
                "相关度窗口、保护起动与释放时间常数必须为有效范围内的有限正数"
            }
            Self::InvalidProtectionStrength => {
                "相位保护强度与最小保留宽度比例必须为有限值且位于 0.0 至 1.0 之间"
            }
            Self::InvalidMixOrTrim => {
                "干湿比必须位于 0.0 至 1.0 之间，输出增益微调必须位于 -24 dB 至 +24 dB 之间"
            }
            Self::InvalidBufferLength => "输入输出声道缓冲区长度不匹配或交错声道长度不是偶数",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlumleinShufflerConfig {
    pub sample_rate_hz: f64,
    pub shuffler_freq_hz: f64,
    pub shuffler_diff_gain_db: f64,
    pub shuffler_slope: f64,
    pub shuffler_mid_comp_ratio: f64,
    pub mono_maker_freq_hz: f64,
    pub low_mid_crossover_hz: f64,
    pub mid_high_crossover_hz: f64,
    pub low_width: f64,
    pub mid_width: f64,
    pub high_width: f64,
    pub correlation_window_ms: f64,
    pub correlation_threshold: f64,
    pub protection_attack_ms: f64,
    pub protection_release_ms: f64,
    pub protection_strength: f64,
    pub min_protected_width_scale: f64,
    pub mono_fold_energy_guard: bool,
    pub dry_wet: f64,
    pub output_trim_db: f64,
}

impl Default for BlumleinShufflerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            shuffler_freq_hz: 350.0,
            shuffler_diff_gain_db: 3.0,
            shuffler_slope: SQRT_HALF,
            shuffler_mid_comp_ratio: 0.35,
            mono_maker_freq_hz: 90.0,
            low_mid_crossover_hz: 250.0,
            mid_high_crossover_hz: 2_500.0,
            low_width: 0.85,
            mid_width: 1.05,
            high_width: 1.20,
            correlation_window_ms: 40.0,
            correlation_threshold: 0.15,
            protection_attack_ms: 8.0,
            protection_release_ms: 120.0,
            protection_strength: 1.0,
            min_protected_width_scale: 0.15,
            mono_fold_energy_guard: true,
            dry_wet: 1.0,
            output_trim_db: 0.0,
        }
    }
}

impl BlumleinShufflerConfig {
    pub fn blumlein_classic(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            shuffler_freq_hz: 420.0,
            shuffler_diff_gain_db: 4.5,
            shuffler_slope: 0.70,
            shuffler_mid_comp_ratio: 0.45,
            mono_maker_freq_hz: 0.0,
            low_width: 1.0,
            mid_width: 1.0,
            high_width: 1.0,
            correlation_threshold: 0.10,
            protection_strength: 0.85,
            min_protected_width_scale: 0.20,
            ..Self::default()
        }
    }

    pub fn mastering_sub_focus(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            shuffler_freq_hz: 260.0,
            shuffler_diff_gain_db: -2.5,
            shuffler_slope: 0.80,
            shuffler_mid_comp_ratio: 0.25,
            mono_maker_freq_hz: 110.0,
            low_mid_crossover_hz: 220.0,
            mid_high_crossover_hz: 3_000.0,
            low_width: 0.45,
            high_width: 1.25,
            correlation_threshold: 0.25,
            min_protected_width_scale: 0.10,
            ..Self::default()
        }
    }

    pub fn transparent_unity(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            shuffler_diff_gain_db: 0.0,
            shuffler_mid_comp_ratio: 0.0,
            mono_maker_freq_hz: 0.0,
            low_width: 1.0,
            mid_width: 1.0,
            high_width: 1.0,
            correlation_threshold: -0.5,
            protection_strength: 0.0,
            min_protected_width_scale: 1.0,
            mono_fold_energy_guard: false,
            ..Self::default()
        }
    }

    pub fn validate(&self) -> Result<(), ShufflerError> {
        if !(8_000.0..=384_000.0).contains(&self.sample_rate_hz) {
            return Err(ShufflerError::InvalidSampleRate);
        }
        let nyq_cap = self.sample_rate_hz * 0.42;
        if !(40.0..=1_200.0).contains(&self.shuffler_freq_hz) || self.shuffler_freq_hz >= nyq_cap {
            return Err(ShufflerError::InvalidShufflerFrequency);
        }
        if !(-12.0..=12.0).contains(&self.shuffler_diff_gain_db) {
            return Err(ShufflerError::InvalidShufflerGain);
        }
        if !(0.25..=1.5).contains(&self.shuffler_slope) {
            return Err(ShufflerError::InvalidShufflerSlope);
        }
        if !(0.0..=1.0).contains(&self.shuffler_mid_comp_ratio) {
            return Err(ShufflerError::InvalidMidCompRatio);
        }
        let mm = self.mono_maker_freq_hz;
        if !mm.is_finite() || (mm != 0.0 && (!(20.0..=400.0).contains(&mm) || mm >= nyq_cap)) {
            return Err(ShufflerError::InvalidMonoMakerFrequency);
        }
        if !(60.0..=nyq_cap).contains(&self.low_mid_crossover_hz)
            || !(60.0..=nyq_cap).contains(&self.mid_high_crossover_hz)
            || self.mid_high_crossover_hz < self.low_mid_crossover_hz * 1.25
        {
            return Err(ShufflerError::InvalidCrossoverFrequencies);
        }
        if ![self.low_width, self.mid_width, self.high_width]
            .into_iter()
            .all(|w| (0.0..=3.0).contains(&w))
        {
            return Err(ShufflerError::InvalidBandWidth);
        }
        if !(-0.5..=0.9).contains(&self.correlation_threshold) {
            return Err(ShufflerError::InvalidCorrelationThreshold);
        }
        if !(2.0..=1_000.0).contains(&self.correlation_window_ms)
            || !(0.5..=500.0).contains(&self.protection_attack_ms)
            || !(5.0..=4_000.0).contains(&self.protection_release_ms)
        {
            return Err(ShufflerError::InvalidProtectionTiming);
        }
        if !(0.0..=1.0).contains(&self.protection_strength)
            || !(0.0..=1.0).contains(&self.min_protected_width_scale)
        {
            return Err(ShufflerError::InvalidProtectionStrength);
        }
        if !(0.0..=1.0).contains(&self.dry_wet) || !(-24.0..=24.0).contains(&self.output_trim_db) {
            return Err(ShufflerError::InvalidMixOrTrim);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShufflerTelemetry {
    pub input_correlation: f32,
    pub output_correlation: f32,
    pub protection_width_scale: f32,
    pub protection_active: bool,
    pub mono_compatibility_ratio: f32,
    pub low_side_mid_ratio: f32,
    pub mid_side_mid_ratio: f32,
    pub high_side_mid_ratio: f32,
    pub peak_output_linear: f32,
    pub samples_processed: u64,
}

impl Default for ShufflerTelemetry {
    fn default() -> Self {
        Self {
            input_correlation: 1.0,
            output_correlation: 1.0,
            protection_width_scale: 1.0,
            protection_active: false,
            mono_compatibility_ratio: 1.0,
            low_side_mid_ratio: 0.0,
            mid_side_mid_ratio: 0.0,
            high_side_mid_ratio: 0.0,
            peak_output_linear: 0.0,
            samples_processed: 0,
        }
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn flush_denormal_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        x
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() || x.abs() < DENORMAL_FLOOR_F32 {
        0.0
    } else {
        x
    }
}

fn eval_horner(x: f64, coeffs_desc: &[f64]) -> f64 {
    let mut acc = 0.0;
    for &c in coeffs_desc {
        acc = acc * x + c;
    }
    acc
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1));
    for _ in 0..6 {
        y = 0.5 * (y + x / y);
    }
    y
}

fn floor_i64(x: f64) -> i64 {
    let t = x as i64;
    if (t as f64) > x { t - 1 } else { t }
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    const SIN_C: [f64; 7] = [
        1.6059043836821613e-10,
        -2.5052108385441720e-8,
        2.7557319223985893e-6,
        -1.9841269841269841e-4,
        8.3333333333333332e-3,
        -1.6666666666666666e-1,
        1.0,
    ];
    const COS_C: [f64; 8] = [
        -1.1470745597729725e-11,
        2.0876756987868100e-9,
        -2.7557319223985888e-7,
        2.4801587301587302e-5,
        -1.3888888888888889e-3,
        4.1666666666666664e-2,
        -0.5,
        1.0,
    ];
    if !x.is_finite() {
        return (0.0, 1.0);
    }
    let q = floor_i64(x / HALF_PI + 0.5);
    let r = x - (q as f64) * HALF_PI;
    let r2 = r * r;
    let (s, c) = (r * eval_horner(r2, &SIN_C), eval_horner(r2, &COS_C));
    match ((q % 4) + 4) % 4 {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn exp_f64(x: f64) -> f64 {
    const EXP_C: [f64; 11] = [
        2.7557319223985893e-7,
        2.7557319223985893e-6,
        2.4801587301587302e-5,
        1.9841269841269841e-4,
        1.3888888888888889e-3,
        8.3333333333333332e-3,
        4.1666666666666664e-2,
        1.6666666666666666e-1,
        0.5,
        1.0,
        1.0,
    ];
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-700.0, 700.0);
    let k = floor_i64(clamped * INV_LN_2 + 0.5);
    let r = clamped - (k as f64) * LN_2;
    eval_horner(r, &EXP_C) * f64::from_bits(((k + 1023) as u64) << 52)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut k = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > SQRT_TWO {
        m *= 0.5;
        k += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let (mut term, mut sum) = (t, t);
    for i in 1..=8 {
        term *= t2;
        sum += term / (2 * i + 1) as f64;
    }
    2.0 * sum + (k as f64) * LN_2
}

pub fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * 0.05 * LN_10)
}

pub fn linear_to_db(linear: f64) -> f64 {
    20.0 * ln_f64(linear.max(1.0e-12)) / LN_10
}

fn ema_alpha(time_ms: f64, sr: f64) -> f64 {
    let samples = (time_ms * 0.001) * sr;
    if samples <= 0.0 {
        1.0
    } else {
        1.0 - exp_f64(-1.0 / samples)
    }
}

#[derive(Debug, Clone, Copy)]
enum ButterKind {
    LowPass,
    HighPass,
    AllPass,
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn normalized(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let inv = 1.0 / a0;
        Self {
            b0: b0 * inv,
            b1: b1 * inv,
            b2: b2 * inv,
            a1: a1 * inv,
            a2: a2 * inv,
        }
    }

    fn low_shelf(sr: f64, freq: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-6 {
            return Self::unity();
        }
        let a_lin = exp_f64(gain_db * 0.025 * LN_10);
        let (sin_w0, cos_w0) = sin_cos_f64(TWO_PI * freq / sr);
        let rad = ((a_lin + 1.0 / a_lin) * (1.0 / slope.clamp(0.25, 1.5) - 1.0) + 2.0).max(0.0);
        let two_sqrt_a_alpha = sqrt_f64(a_lin) * sin_w0 * sqrt_f64(rad);
        let (ap1, am1) = (a_lin + 1.0, a_lin - 1.0);
        Self::normalized(
            a_lin * (ap1 - am1 * cos_w0 + two_sqrt_a_alpha),
            2.0 * a_lin * (am1 - ap1 * cos_w0),
            a_lin * (ap1 - am1 * cos_w0 - two_sqrt_a_alpha),
            ap1 + am1 * cos_w0 + two_sqrt_a_alpha,
            -2.0 * (am1 + ap1 * cos_w0),
            ap1 + am1 * cos_w0 - two_sqrt_a_alpha,
        )
    }

    fn butterworth(sr: f64, freq: f64, kind: ButterKind) -> Self {
        let (s, c) = sin_cos_f64(TWO_PI * freq / sr);
        let a = s * SQRT_HALF;
        let (b0, b1, b2) = match kind {
            ButterKind::LowPass => (0.5 * (1.0 - c), 1.0 - c, 0.5 * (1.0 - c)),
            ButterKind::HighPass => (0.5 * (1.0 + c), -(1.0 + c), 0.5 * (1.0 + c)),
            ButterKind::AllPass => (1.0 - a, -2.0 * c, 1.0 + a),
        };
        Self::normalized(b0, b1, b2, 1.0 + a, -2.0 * c, 1.0 - a)
    }

    fn process(&self, state: &mut BiquadState, x: f64) -> f64 {
        let y = self.b0 * x + state.z1;
        state.z1 = flush_denormal_f64(self.b1 * x - self.a1 * y + state.z2);
        state.z2 = flush_denormal_f64(self.b2 * x - self.a2 * y);
        y
    }

    fn magnitude_db(&self, sr: f64, freq: f64) -> f64 {
        let w = TWO_PI * freq / sr;
        let ((sw, cw), (s2w, c2w)) = (sin_cos_f64(w), sin_cos_f64(2.0 * w));
        let (nr, ni) = (
            self.b0 + self.b1 * cw + self.b2 * c2w,
            -(self.b1 * sw + self.b2 * s2w),
        );
        let (dr, di) = (
            1.0 + self.a1 * cw + self.a2 * c2w,
            -(self.a1 * sw + self.a2 * s2w),
        );
        linear_to_db(sqrt_f64(
            (nr * nr + ni * ni) / (dr * dr + di * di).max(ENERGY_EPSILON),
        ))
    }
}

#[derive(Debug, Clone, Copy)]
struct ThreeBandLr4Coeffs {
    lm_lp: BiquadCoeffs,
    lm_hp: BiquadCoeffs,
    mh_lp: BiquadCoeffs,
    mh_hp: BiquadCoeffs,
    low_ap: BiquadCoeffs,
}

impl ThreeBandLr4Coeffs {
    fn new(sr: f64, f1: f64, f2: f64) -> Self {
        Self {
            lm_lp: BiquadCoeffs::butterworth(sr, f1, ButterKind::LowPass),
            lm_hp: BiquadCoeffs::butterworth(sr, f1, ButterKind::HighPass),
            mh_lp: BiquadCoeffs::butterworth(sr, f2, ButterKind::LowPass),
            mh_hp: BiquadCoeffs::butterworth(sr, f2, ButterKind::HighPass),
            low_ap: BiquadCoeffs::butterworth(sr, f2, ButterKind::AllPass),
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct ThreeBandLr4State {
    lm_lp: [BiquadState; 2],
    lm_hp: [BiquadState; 2],
    mh_lp: [BiquadState; 2],
    mh_hp: [BiquadState; 2],
    low_ap: BiquadState,
}

impl ThreeBandLr4State {
    fn cascade(c: &BiquadCoeffs, st: &mut [BiquadState; 2], x: f64) -> f64 {
        let y = c.process(&mut st[0], x);
        c.process(&mut st[1], y)
    }

    fn split(&mut self, c: &ThreeBandLr4Coeffs, x: f64) -> (f64, f64, f64) {
        let low_raw = Self::cascade(&c.lm_lp, &mut self.lm_lp, x);
        let mh = Self::cascade(&c.lm_hp, &mut self.lm_hp, x);
        let mid = Self::cascade(&c.mh_lp, &mut self.mh_lp, mh);
        let high = Self::cascade(&c.mh_hp, &mut self.mh_hp, mh);
        (c.low_ap.process(&mut self.low_ap, low_raw), mid, high)
    }
}

#[derive(Debug, Clone, Copy)]
struct CorrelationTracker {
    alpha: f64,
    cov_lr: f64,
    pow_l: f64,
    pow_r: f64,
    pow_m: f64,
    pow_s: f64,
    last_corr: f64,
    last_mono: f64,
}

impl CorrelationTracker {
    fn new(alpha: f64) -> Self {
        Self {
            alpha,
            cov_lr: 0.0,
            pow_l: 0.0,
            pow_r: 0.0,
            pow_m: 0.0,
            pow_s: 0.0,
            last_corr: 1.0,
            last_mono: 1.0,
        }
    }

    fn reset(&mut self) {
        *self = Self::new(self.alpha);
    }

    fn update(&mut self, l: f64, r: f64) -> (f64, f64) {
        let (a, oa) = (self.alpha, 1.0 - self.alpha);
        self.cov_lr = flush_denormal_f64(oa * self.cov_lr + a * l * r);
        self.pow_l = flush_denormal_f64(oa * self.pow_l + a * l * l);
        self.pow_r = flush_denormal_f64(oa * self.pow_r + a * r * r);
        let (m, s) = ((l + r) * SQRT_HALF, (l - r) * SQRT_HALF);
        self.pow_m = flush_denormal_f64(oa * self.pow_m + a * m * m);
        self.pow_s = flush_denormal_f64(oa * self.pow_s + a * s * s);
        let denom = sqrt_f64(self.pow_l * self.pow_r);
        self.last_corr = if denom > ENERGY_EPSILON {
            (self.cov_lr / denom).clamp(-1.0, 1.0)
        } else {
            1.0
        };
        let total = self.pow_m + self.pow_s;
        self.last_mono = if total > ENERGY_EPSILON {
            (self.pow_m / total).clamp(0.0, 1.0)
        } else {
            1.0
        };
        (self.last_corr, self.last_mono)
    }
}

#[derive(Debug, Clone)]
pub struct MidSideShufflerBlumleinDsp {
    config: BlumleinShufflerConfig,
    side_shelf_c: BiquadCoeffs,
    mid_shelf_c: BiquadCoeffs,
    mono_hp_c: BiquadCoeffs,
    side_shelf_s: BiquadState,
    mid_shelf_s: BiquadState,
    mono_hp_s: BiquadState,
    xover_c: ThreeBandLr4Coeffs,
    mid_xover_s: ThreeBandLr4State,
    side_xover_s: ThreeBandLr4State,
    input_corr: CorrelationTracker,
    output_corr: CorrelationTracker,
    prot_corr: CorrelationTracker,
    prot_attack_alpha: f64,
    prot_release_alpha: f64,
    prot_scale: f64,
    band_mid_energy: [f64; 3],
    band_side_energy: [f64; 3],
    output_trim_linear: f64,
    peak_output_linear: f64,
    samples_processed: u64,
}

impl MidSideShufflerBlumleinDsp {
    pub fn new(config: BlumleinShufflerConfig) -> Result<Self, ShufflerError> {
        config.validate()?;
        let u = BiquadCoeffs::unity();
        let mut dsp = Self {
            side_shelf_c: u,
            mid_shelf_c: u,
            mono_hp_c: u,
            side_shelf_s: BiquadState::default(),
            mid_shelf_s: BiquadState::default(),
            mono_hp_s: BiquadState::default(),
            xover_c: ThreeBandLr4Coeffs {
                lm_lp: u,
                lm_hp: u,
                mh_lp: u,
                mh_hp: u,
                low_ap: u,
            },
            mid_xover_s: ThreeBandLr4State::default(),
            side_xover_s: ThreeBandLr4State::default(),
            input_corr: CorrelationTracker::new(1.0),
            output_corr: CorrelationTracker::new(1.0),
            prot_corr: CorrelationTracker::new(1.0),
            prot_attack_alpha: 1.0,
            prot_release_alpha: 1.0,
            prot_scale: 1.0,
            band_mid_energy: [0.0; 3],
            band_side_energy: [0.0; 3],
            output_trim_linear: 1.0,
            config,
            peak_output_linear: 0.0,
            samples_processed: 0,
        };
        dsp.refresh_coeffs();
        Ok(dsp)
    }

    fn refresh_coeffs(&mut self) {
        let c = &self.config;
        self.side_shelf_c = BiquadCoeffs::low_shelf(
            c.sample_rate_hz,
            c.shuffler_freq_hz,
            c.shuffler_diff_gain_db,
            c.shuffler_slope,
        );
        self.mid_shelf_c = BiquadCoeffs::low_shelf(
            c.sample_rate_hz,
            c.shuffler_freq_hz,
            -c.shuffler_diff_gain_db * c.shuffler_mid_comp_ratio,
            c.shuffler_slope,
        );
        if c.mono_maker_freq_hz > 0.0 {
            self.mono_hp_c = BiquadCoeffs::butterworth(
                c.sample_rate_hz,
                c.mono_maker_freq_hz,
                ButterKind::HighPass,
            );
        } else {
            self.mono_hp_c = BiquadCoeffs::unity();
            self.mono_hp_s = BiquadState::default();
        }
        self.xover_c = ThreeBandLr4Coeffs::new(
            c.sample_rate_hz,
            c.low_mid_crossover_hz,
            c.mid_high_crossover_hz,
        );
        let alpha = ema_alpha(c.correlation_window_ms, c.sample_rate_hz);
        (
            self.input_corr.alpha,
            self.output_corr.alpha,
            self.prot_corr.alpha,
        ) = (alpha, alpha, alpha);
        self.prot_attack_alpha = ema_alpha(c.protection_attack_ms, c.sample_rate_hz);
        self.prot_release_alpha = ema_alpha(c.protection_release_ms, c.sample_rate_hz);
        self.output_trim_linear = db_to_linear(c.output_trim_db);
    }

    pub fn config(&self) -> &BlumleinShufflerConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: BlumleinShufflerConfig) -> Result<(), ShufflerError> {
        config.validate()?;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;
        self.config = config;
        self.refresh_coeffs();
        if sr_changed {
            self.reset();
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        self.side_shelf_s = BiquadState::default();
        self.mid_shelf_s = BiquadState::default();
        self.mono_hp_s = BiquadState::default();
        self.mid_xover_s = ThreeBandLr4State::default();
        self.side_xover_s = ThreeBandLr4State::default();
        self.input_corr.reset();
        self.output_corr.reset();
        self.prot_corr.reset();
        self.prot_scale = 1.0;
        self.band_mid_energy = [0.0; 3];
        self.band_side_energy = [0.0; 3];
        self.peak_output_linear = 0.0;
        self.samples_processed = 0;
    }

    pub fn shuffler_side_magnitude_db(&self, freq_hz: f64) -> f64 {
        let f = freq_hz.clamp(1.0, self.config.sample_rate_hz * 0.49);
        self.side_shelf_c
            .magnitude_db(self.config.sample_rate_hz, f)
    }

    pub fn shuffler_mid_magnitude_db(&self, freq_hz: f64) -> f64 {
        let f = freq_hz.clamp(1.0, self.config.sample_rate_hz * 0.49);
        self.mid_shelf_c.magnitude_db(self.config.sample_rate_hz, f)
    }

    fn update_protection(&mut self, cand_l: f64, cand_r: f64) -> f64 {
        let (corr, mono_ratio) = self.prot_corr.update(cand_l, cand_r);
        let min_s = self.config.min_protected_width_scale;
        let mut target: f64 = 1.0;
        if self.config.protection_strength > 0.0 {
            if corr < self.config.correlation_threshold {
                let span = (self.config.correlation_threshold + 1.0).max(0.05);
                let deficit = ((self.config.correlation_threshold - corr) / span).clamp(0.0, 1.0);
                target =
                    target.min(1.0 - self.config.protection_strength * deficit * (1.0 - min_s));
            }
            if self.config.mono_fold_energy_guard && mono_ratio < 0.5 {
                let excess = ((0.5 - mono_ratio) * 2.0).clamp(0.0, 1.0);
                target = target.min(1.0 - self.config.protection_strength * excess * (1.0 - min_s));
            }
        }
        target = target.clamp(min_s, 1.0);
        let coeff = if target < self.prot_scale {
            self.prot_attack_alpha
        } else {
            self.prot_release_alpha
        };
        self.prot_scale = flush_denormal_f64(self.prot_scale + coeff * (target - self.prot_scale))
            .clamp(min_s, 1.0);
        self.prot_scale
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (l_in, r_in) = (sanitize_f32(left) as f64, sanitize_f32(right) as f64);
        self.input_corr.update(l_in, r_in);

        let mid_shuf = self
            .mid_shelf_c
            .process(&mut self.mid_shelf_s, (l_in + r_in) * SQRT_HALF);
        let mut side_shuf = self
            .side_shelf_c
            .process(&mut self.side_shelf_s, (l_in - r_in) * SQRT_HALF);
        if self.config.mono_maker_freq_hz > 0.0 {
            side_shuf = self.mono_hp_c.process(&mut self.mono_hp_s, side_shuf);
        }

        let (m_low, m_mid, m_high) = self.mid_xover_s.split(&self.xover_c, mid_shuf);
        let (s_low_r, s_mid_r, s_high_r) = self.side_xover_s.split(&self.xover_c, side_shuf);
        let (s_low_w, s_mid_w, s_high_w) = (
            s_low_r * self.config.low_width,
            s_mid_r * self.config.mid_width,
            s_high_r * self.config.high_width,
        );

        let mid_sum = m_low + m_mid + m_high;
        let side_cand = s_low_w + s_mid_w + s_high_w;
        let prot_scale = self.update_protection(
            (mid_sum + side_cand) * SQRT_HALF,
            (mid_sum - side_cand) * SQRT_HALF,
        );

        let (a, oa) = (self.output_corr.alpha, 1.0 - self.output_corr.alpha);
        let mids = [m_low, m_mid, m_high];
        let sides = [
            s_low_w * prot_scale,
            s_mid_w * prot_scale,
            s_high_w * prot_scale,
        ];
        for i in 0..3 {
            self.band_mid_energy[i] =
                flush_denormal_f64(oa * self.band_mid_energy[i] + a * mids[i] * mids[i]);
            self.band_side_energy[i] =
                flush_denormal_f64(oa * self.band_side_energy[i] + a * sides[i] * sides[i]);
        }

        let side_prot = side_cand * prot_scale;
        let (wet_l, wet_r) = (
            (mid_sum + side_prot) * SQRT_HALF,
            (mid_sum - side_prot) * SQRT_HALF,
        );
        let (mix, dry) = (self.config.dry_wet, 1.0 - self.config.dry_wet);
        let out_l = (dry * l_in + mix * wet_l) * self.output_trim_linear;
        let out_r = (dry * r_in + mix * wet_r) * self.output_trim_linear;
        self.output_corr.update(out_l, out_r);

        let peak = abs_f64(out_l).max(abs_f64(out_r));
        if peak > self.peak_output_linear {
            self.peak_output_linear = peak;
        }
        self.samples_processed = self.samples_processed.saturating_add(1);
        (sanitize_f32(out_l as f32), sanitize_f32(out_r as f32))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ShufflerError> {
        if left.len() != right.len() {
            return Err(ShufflerError::InvalidBufferLength);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_sample(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, interleaved: &mut [f32]) -> Result<(), ShufflerError> {
        if (interleaved.len() & 1) != 0 {
            return Err(ShufflerError::InvalidBufferLength);
        }
        let mut i = 0;
        while i < interleaved.len() {
            let (ol, or) = self.process_sample(interleaved[i], interleaved[i + 1]);
            interleaved[i] = ol;
            interleaved[i + 1] = or;
            i += 2;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> ShufflerTelemetry {
        let mut ratios = [0.0_f32; 3];
        for i in 0..3 {
            let total = self.band_mid_energy[i] + self.band_side_energy[i];
            if total > ENERGY_EPSILON {
                ratios[i] = (self.band_side_energy[i] / total).clamp(0.0, 1.0) as f32;
            }
        }
        ShufflerTelemetry {
            input_correlation: self.input_corr.last_corr as f32,
            output_correlation: self.output_corr.last_corr as f32,
            protection_width_scale: self.prot_scale as f32,
            protection_active: self.prot_scale < 0.995,
            mono_compatibility_ratio: self.output_corr.last_mono as f32,
            low_side_mid_ratio: ratios[0],
            mid_side_mid_ratio: ratios[1],
            high_side_mid_ratio: ratios[2],
            peak_output_linear: self.peak_output_linear as f32,
            samples_processed: self.samples_processed,
        }
    }
}

pub fn encode_mid_side(left: f32, right: f32) -> (f32, f32) {
    let (l, r) = (sanitize_f32(left) as f64, sanitize_f32(right) as f64);
    (
        sanitize_f32(((l + r) * SQRT_HALF) as f32),
        sanitize_f32(((l - r) * SQRT_HALF) as f32),
    )
}

pub fn decode_mid_side(mid: f32, side: f32) -> (f32, f32) {
    let (m, s) = (sanitize_f32(mid) as f64, sanitize_f32(side) as f64);
    (
        sanitize_f32(((m + s) * SQRT_HALF) as f32),
        sanitize_f32(((m - s) * SQRT_HALF) as f32),
    )
}

pub fn estimate_correlation_offline(left: &[f32], right: &[f32]) -> Result<f32, ShufflerError> {
    if left.len() != right.len() {
        return Err(ShufflerError::InvalidBufferLength);
    }
    let (mut sum_lr, mut sum_ll, mut sum_rr) = (0.0_f64, 0.0_f64, 0.0_f64);
    for i in 0..left.len() {
        let (l, r) = (sanitize_f32(left[i]) as f64, sanitize_f32(right[i]) as f64);
        sum_lr += l * r;
        sum_ll += l * l;
        sum_rr += r * r;
    }
    let denom = sqrt_f64(sum_ll * sum_rr);
    Ok(if denom <= ENERGY_EPSILON {
        1.0
    } else {
        (sum_lr / denom).clamp(-1.0, 1.0) as f32
    })
}

pub fn mono_fold_retention_ratio(left: &[f32], right: &[f32]) -> Result<f32, ShufflerError> {
    if left.len() != right.len() {
        return Err(ShufflerError::InvalidBufferLength);
    }
    let (mut sum_mid, mut sum_total) = (0.0_f64, 0.0_f64);
    for i in 0..left.len() {
        let (l, r) = (sanitize_f32(left[i]) as f64, sanitize_f32(right[i]) as f64);
        let mid = (l + r) * SQRT_HALF;
        sum_mid += mid * mid;
        sum_total += l * l + r * r;
    }
    Ok(if sum_total <= ENERGY_EPSILON {
        1.0
    } else {
        (sum_mid / sum_total).clamp(0.0, 1.0) as f32
    })
}
