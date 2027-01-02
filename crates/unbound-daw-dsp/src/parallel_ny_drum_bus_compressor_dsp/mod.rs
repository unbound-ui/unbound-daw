#![cfg_attr(not(test), no_std)]

use core::fmt;

#[cfg(test)]
mod tests;

const PI: f64 = 3.14159265358979323846;
const TWO_PI: f64 = 6.28318530717958647692;
const HALF_PI: f64 = 1.57079632679489661923;
const LN_2: f64 = 0.69314718055994530942;
const INV_LN_2: f64 = 1.44269504088896340736;
const LN_10: f64 = 2.30258509299404568402;
const SQRT_2: f64 = 1.41421356237309504880;
const INV_SQRT_2: f64 = 0.70710678118654752440;
const MIN_LINEAR_FLOOR: f64 = 1.0e-12;
const FLOOR_DB: f64 = -120.0;
const DENORMAL_F64: f64 = 1.0e-24;
const DENORMAL_F32: f32 = 1.0e-24;
const PARAM_SMOOTH_MS: f64 = 12.0;
const RMS_WINDOW_MS: f64 = 10.0;
const SLOW_STAGE_ATTACK_MS: f64 = 60.0;

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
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
fn flush_denormal_f64(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_F64 {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_sample_f32(x: f32) -> f32 {
    if !x.is_finite() || (x > -DENORMAL_F32 && x < DENORMAL_F32) {
        0.0
    } else {
        x
    }
}

fn floor_to_i64(x: f64) -> i64 {
    let t = x as i64;
    if (t as f64) > x { t - 1 } else { t }
}

fn round_to_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn sqrt_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { f64::MAX };
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::MAX;
    }
    let k = round_to_i64(x * INV_LN_2);
    let r = x - (k as f64) * LN_2;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * ((1.0 / 6.0)
                    + r * ((1.0 / 24.0)
                        + r * ((1.0 / 120.0) + r * ((1.0 / 720.0) + r * (1.0 / 5040.0)))))));
    p * f64::from_bits(((k + 1023) as u64) << 52)
}

fn ln_approx(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let p = 1.0 + u2 * ((1.0 / 3.0) + u2 * ((1.0 / 5.0) + u2 * ((1.0 / 7.0) + u2 * (1.0 / 9.0))));
    2.0 * u * p + (exp as f64) * LN_2
}

fn sin_cos_approx(radians: f64) -> (f64, f64) {
    if !radians.is_finite() {
        return (0.0, 1.0);
    }
    let cycles = floor_to_i64((radians + PI) / TWO_PI);
    let mut x = radians - (cycles as f64) * TWO_PI;
    let mut cos_sign = 1.0;
    if x > HALF_PI {
        x = PI - x;
        cos_sign = -1.0;
    } else if x < -HALF_PI {
        x = -PI - x;
        cos_sign = -1.0;
    }
    let x2 = x * x;
    let s = x
        * (1.0
            + x2 * ((-1.0 / 6.0)
                + x2 * ((1.0 / 120.0)
                    + x2 * ((-1.0 / 5_040.0)
                        + x2 * ((1.0 / 362_880.0)
                            + x2 * ((-1.0 / 39_916_800.0) + x2 * (1.0 / 6_227_020_800.0)))))));
    let c = cos_sign
        * (1.0
            + x2 * (-0.5
                + x2 * ((1.0 / 24.0)
                    + x2 * ((-1.0 / 720.0)
                        + x2 * ((1.0 / 40_320.0)
                            + x2 * ((-1.0 / 3_628_800.0) + x2 * (1.0 / 479_001_600.0)))))));
    (s, c)
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    exp_approx(db * (LN_10 * 0.05))
}

#[inline]
fn linear_to_db(linear: f64) -> f64 {
    max_f64(
        20.0 * ln_approx(max_f64(abs_f64(linear), MIN_LINEAR_FLOOR)) / LN_10,
        FLOOR_DB,
    )
}

#[inline]
fn time_constant_coeff(time_ms: f64, sample_rate: f64) -> f64 {
    exp_approx(-1.0 / max_f64(time_ms * 0.001 * sample_rate, 1.0))
}

#[inline]
fn tanh_soft_clip(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2x = exp_approx(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NyCompressorError {
    InvalidSampleRate,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeWidthDb,
    InvalidAttackMs,
    InvalidFastReleaseMs,
    InvalidSlowReleaseMs,
    ReleaseOrderInvalid,
    InvalidAutoReleaseWeight,
    InvalidSidechainHpfHz,
    InvalidSidechainHpfQ,
    InvalidTiltDb,
    InvalidTiltPivotHz,
    InvalidStereoLink,
    InvalidMix,
    InvalidMakeupGainDb,
    InvalidOutputTrimDb,
    InvalidPunchDrive,
    BufferLengthMismatch,
    InterleavedLengthOdd,
}

impl NyCompressorError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须位于 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidThresholdDb => "压缩阈值无效，必须位于 -60 dB 至 0 dB 之间",
            Self::InvalidRatio => "压缩比率无效，必须位于 1.0 至 20.0 之间",
            Self::InvalidKneeWidthDb => "软拐点宽度无效，必须位于 0 dB 至 24 dB 之间",
            Self::InvalidAttackMs => "起音时间无效，必须位于 0.05 ms 至 100 ms 之间",
            Self::InvalidFastReleaseMs => "快速释放时间无效，必须位于 5 ms 至 500 ms 之间",
            Self::InvalidSlowReleaseMs => "慢速释放时间无效，必须位于 20 ms 至 3000 ms 之间",
            Self::ReleaseOrderInvalid => "快速释放时间不得大于慢速释放时间",
            Self::InvalidAutoReleaseWeight => "自适应释放权重无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidSidechainHpfHz => {
                "侧链高通截止频率无效，必须位于 20 Hz 至 600 Hz 且低于奈奎斯特频率"
            }
            Self::InvalidSidechainHpfQ => "侧链高通品质因数 Q 无效，必须位于 0.3 至 2.5 之间",
            Self::InvalidTiltDb => "高低频倾斜激励增益无效，必须位于 -12 dB 至 12 dB 之间",
            Self::InvalidTiltPivotHz => {
                "倾斜激励中心频率无效，必须位于 200 Hz 至 4000 Hz 且低于奈奎斯特频率"
            }
            Self::InvalidStereoLink => "立体声链接比例无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿混合比例无效，必须位于 0.0 至 1.0 之间",
            Self::InvalidMakeupGainDb => "补偿增益无效，必须位于 -24 dB 至 36 dB 之间",
            Self::InvalidOutputTrimDb => "输出微调增益无效，必须位于 -24 dB 至 24 dB 之间",
            Self::InvalidPunchDrive => "激励饱和驱动量无效，必须位于 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "输入与侧链声道缓冲区长度不一致",
            Self::InterleavedLengthOdd => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for NyCompressorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for NyCompressorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorTopology {
    Peak,
    Rms,
    HybridDrum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseMode {
    ManualFast,
    ManualSlow,
    ProgramAuto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelMixMode {
    LinearBlend,
    EqualPower,
    NyAdditive,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NyDrumBusConfig {
    pub sample_rate: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_width_db: f64,
    pub attack_ms: f64,
    pub fast_release_ms: f64,
    pub slow_release_ms: f64,
    pub auto_release_weight: f64,
    pub sidechain_hpf_hz: f64,
    pub sidechain_hpf_q: f64,
    pub sidechain_hpf_enabled: bool,
    pub tilt_db: f64,
    pub tilt_pivot_hz: f64,
    pub punch_drive: f64,
    pub stereo_link: f64,
    pub mix: f64,
    pub makeup_gain_db: f64,
    pub output_trim_db: f64,
    pub detector_topology: DetectorTopology,
    pub release_mode: ReleaseMode,
    pub mix_mode: ParallelMixMode,
    pub wet_solo: bool,
    pub bypass: bool,
}

impl NyDrumBusConfig {
    pub fn default_ny_punch(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            threshold_db: -24.0,
            ratio: 8.0,
            knee_width_db: 6.0,
            attack_ms: 3.0,
            fast_release_ms: 35.0,
            slow_release_ms: 320.0,
            auto_release_weight: 0.65,
            sidechain_hpf_hz: 110.0,
            sidechain_hpf_q: INV_SQRT_2,
            sidechain_hpf_enabled: true,
            tilt_db: 2.5,
            tilt_pivot_hz: 900.0,
            punch_drive: 0.25,
            stereo_link: 0.85,
            mix: 0.45,
            makeup_gain_db: 6.0,
            output_trim_db: 0.0,
            detector_topology: DetectorTopology::HybridDrum,
            release_mode: ReleaseMode::ProgramAuto,
            mix_mode: ParallelMixMode::LinearBlend,
            wet_solo: false,
            bypass: false,
        }
    }

    pub fn classic_smash_bus(sample_rate: f64) -> Self {
        Self {
            threshold_db: -32.0,
            ratio: 12.0,
            knee_width_db: 4.0,
            attack_ms: 1.5,
            fast_release_ms: 28.0,
            slow_release_ms: 420.0,
            auto_release_weight: 0.75,
            sidechain_hpf_hz: 130.0,
            sidechain_hpf_q: 0.75,
            tilt_db: 4.0,
            tilt_pivot_hz: 1_000.0,
            punch_drive: 0.45,
            stereo_link: 1.0,
            mix: 0.35,
            makeup_gain_db: 10.0,
            output_trim_db: -2.0,
            mix_mode: ParallelMixMode::NyAdditive,
            ..Self::default_ny_punch(sample_rate)
        }
    }

    pub fn gentle_glue_bus(sample_rate: f64) -> Self {
        Self {
            threshold_db: -18.0,
            ratio: 4.0,
            knee_width_db: 10.0,
            attack_ms: 10.0,
            fast_release_ms: 60.0,
            slow_release_ms: 450.0,
            auto_release_weight: 0.5,
            sidechain_hpf_hz: 90.0,
            tilt_db: 1.0,
            tilt_pivot_hz: 800.0,
            punch_drive: 0.1,
            stereo_link: 1.0,
            mix: 0.5,
            makeup_gain_db: 2.5,
            detector_topology: DetectorTopology::Rms,
            mix_mode: ParallelMixMode::EqualPower,
            ..Self::default_ny_punch(sample_rate)
        }
    }

    pub fn validate(&self) -> Result<(), NyCompressorError> {
        use NyCompressorError as E;
        let checks = [
            (self.sample_rate, 8_000.0, 384_000.0, E::InvalidSampleRate),
            (self.threshold_db, -60.0, 0.0, E::InvalidThresholdDb),
            (self.ratio, 1.0, 20.0, E::InvalidRatio),
            (self.knee_width_db, 0.0, 24.0, E::InvalidKneeWidthDb),
            (self.attack_ms, 0.05, 100.0, E::InvalidAttackMs),
            (self.fast_release_ms, 5.0, 500.0, E::InvalidFastReleaseMs),
            (self.slow_release_ms, 20.0, 3_000.0, E::InvalidSlowReleaseMs),
            (
                self.auto_release_weight,
                0.0,
                1.0,
                E::InvalidAutoReleaseWeight,
            ),
            (self.sidechain_hpf_hz, 20.0, 600.0, E::InvalidSidechainHpfHz),
            (self.sidechain_hpf_q, 0.3, 2.5, E::InvalidSidechainHpfQ),
            (self.tilt_db, -12.0, 12.0, E::InvalidTiltDb),
            (self.tilt_pivot_hz, 200.0, 4_000.0, E::InvalidTiltPivotHz),
            (self.punch_drive, 0.0, 1.0, E::InvalidPunchDrive),
            (self.stereo_link, 0.0, 1.0, E::InvalidStereoLink),
            (self.mix, 0.0, 1.0, E::InvalidMix),
            (self.makeup_gain_db, -24.0, 36.0, E::InvalidMakeupGainDb),
            (self.output_trim_db, -24.0, 24.0, E::InvalidOutputTrimDb),
        ];
        let mut idx = 0;
        while idx < checks.len() {
            let (val, lo, hi, err) = checks[idx];
            if !val.is_finite() || val < lo || val > hi {
                return Err(err);
            }
            idx += 1;
        }
        if self.fast_release_ms > self.slow_release_ms {
            return Err(E::ReleaseOrderInvalid);
        }
        let nyquist = self.sample_rate * 0.45;
        if self.sidechain_hpf_hz >= nyquist {
            return Err(E::InvalidSidechainHpfHz);
        }
        if self.tilt_pivot_hz >= nyquist {
            return Err(E::InvalidTiltPivotHz);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NyCompressorTelemetry {
    pub input_peak_db: f64,
    pub sidechain_level_db: f64,
    pub gain_reduction_left_db: f64,
    pub gain_reduction_right_db: f64,
    pub gain_reduction_linked_db: f64,
    pub effective_release_ms: f64,
    pub output_peak_db: f64,
    pub wet_rms_db: f64,
    pub dry_rms_db: f64,
    pub processed_samples: u64,
}

impl NyCompressorTelemetry {
    fn idle(fast_release_ms: f64) -> Self {
        Self {
            input_peak_db: FLOOR_DB,
            sidechain_level_db: FLOOR_DB,
            gain_reduction_left_db: 0.0,
            gain_reduction_right_db: 0.0,
            gain_reduction_linked_db: 0.0,
            effective_release_ms: fast_release_ms,
            output_peak_db: FLOOR_DB,
            wet_rms_db: FLOOR_DB,
            dry_rms_db: FLOOR_DB,
            processed_samples: 0,
        }
    }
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

    fn set_identity_coeffs(&mut self) {
        self.b0 = 1.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.a1 = 0.0;
        self.a2 = 0.0;
    }

    fn set_highpass(&mut self, sample_rate: f64, freq_hz: f64, q: f64) {
        let (sin_w, cos_w) = sin_cos_approx(TWO_PI * freq_hz / sample_rate);
        let alpha = sin_w / (2.0 * max_f64(q, 0.1));
        let inv_a0 = 1.0 / (1.0 + alpha);
        let c = 1.0 + cos_w;
        self.b0 = (c * 0.5) * inv_a0;
        self.b1 = -c * inv_a0;
        self.b2 = (c * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_shelf(&mut self, sample_rate: f64, freq_hz: f64, gain_db: f64, high: bool) {
        if abs_f64(gain_db) < 1.0e-6 {
            self.set_identity_coeffs();
            return;
        }
        let a = exp_approx(gain_db * (LN_10 * 0.025));
        let (sin_w, cos_w) = sin_cos_approx(TWO_PI * freq_hz / sample_rate);
        let k = 2.0 * sqrt_approx(a) * (sin_w * INV_SQRT_2);
        let ap1 = a + 1.0;
        let am1 = a - 1.0;
        let sign = if high { -1.0 } else { 1.0 };
        let inv_a0 = 1.0 / (ap1 + sign * am1 * cos_w + k);
        self.b0 = (a * (ap1 - sign * am1 * cos_w + k)) * inv_a0;
        self.b1 = (sign * 2.0 * a * (am1 - sign * ap1 * cos_w)) * inv_a0;
        self.b2 = (a * (ap1 - sign * am1 * cos_w - k)) * inv_a0;
        self.a1 = (-sign * 2.0 * (am1 + sign * ap1 * cos_w)) * inv_a0;
        self.a2 = (ap1 + sign * am1 * cos_w - k) * inv_a0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = flush_denormal_f64(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal_f64(self.b2 * input - self.a2 * out);
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct TiltPunchStage {
    low_shelf: BiquadFilter,
    high_shelf: BiquadFilter,
    active: bool,
}

impl TiltPunchStage {
    fn new() -> Self {
        Self {
            low_shelf: BiquadFilter::identity(),
            high_shelf: BiquadFilter::identity(),
            active: false,
        }
    }

    fn configure(&mut self, sample_rate: f64, pivot_hz: f64, tilt_db: f64) {
        if abs_f64(tilt_db) < 1.0e-4 {
            self.active = false;
            self.low_shelf.set_identity_coeffs();
            self.high_shelf.set_identity_coeffs();
            return;
        }
        self.active = true;
        let half = tilt_db * 0.5;
        self.low_shelf
            .set_shelf(sample_rate, pivot_hz, -half, false);
        self.high_shelf.set_shelf(sample_rate, pivot_hz, half, true);
    }

    fn reset(&mut self) {
        self.low_shelf.reset();
        self.high_shelf.reset();
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        if !self.active {
            return input;
        }
        let low_shaped = self.low_shelf.process(input);
        self.high_shelf.process(low_shaped)
    }
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl ParamSmoother {
    fn new(initial: f64, sample_rate: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: time_constant_coeff(PARAM_SMOOTH_MS, sample_rate),
        }
    }

    fn set_sample_rate(&mut self, sample_rate: f64) {
        self.coeff = time_constant_coeff(PARAM_SMOOTH_MS, sample_rate);
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current = flush_denormal_f64(self.target + self.coeff * (self.current - self.target));
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct EnvelopeCoeffs {
    attack: f64,
    slow_attack: f64,
    fast_release: f64,
    slow_release: f64,
    mode: ReleaseMode,
    auto_weight: f64,
    fast_release_ms: f64,
    slow_release_ms: f64,
}

#[derive(Debug, Clone, Copy)]
struct DualStageEnvelope {
    fast_gr_db: f64,
    slow_gr_db: f64,
    output_gr_db: f64,
    last_effective_release_ms: f64,
}

impl DualStageEnvelope {
    fn new(fast_release_ms: f64) -> Self {
        Self {
            fast_gr_db: 0.0,
            slow_gr_db: 0.0,
            output_gr_db: 0.0,
            last_effective_release_ms: fast_release_ms,
        }
    }

    fn reset(&mut self, fast_release_ms: f64) {
        self.fast_gr_db = 0.0;
        self.slow_gr_db = 0.0;
        self.output_gr_db = 0.0;
        self.last_effective_release_ms = fast_release_ms;
    }

    #[inline]
    fn step(&mut self, target_gr_db: f64, c: &EnvelopeCoeffs) -> f64 {
        let target = max_f64(target_gr_db, 0.0);
        let fast_c = if target > self.fast_gr_db {
            c.attack
        } else {
            c.fast_release
        };
        let slow_c = if target > self.slow_gr_db {
            c.slow_attack
        } else {
            c.slow_release
        };
        self.fast_gr_db =
            flush_denormal_f64(max_f64(target + fast_c * (self.fast_gr_db - target), 0.0));
        self.slow_gr_db =
            flush_denormal_f64(max_f64(target + slow_c * (self.slow_gr_db - target), 0.0));

        match c.mode {
            ReleaseMode::ManualFast => {
                self.output_gr_db = self.fast_gr_db;
                self.last_effective_release_ms = c.fast_release_ms;
            }
            ReleaseMode::ManualSlow => {
                let sc = if target > self.output_gr_db {
                    c.attack
                } else {
                    c.slow_release
                };
                self.output_gr_db =
                    flush_denormal_f64(max_f64(target + sc * (self.output_gr_db - target), 0.0));
                self.last_effective_release_ms = c.slow_release_ms;
            }
            ReleaseMode::ProgramAuto => {
                let sustain_ratio = if self.fast_gr_db > 1.0e-6 {
                    clamp_f64(self.slow_gr_db / (self.fast_gr_db + 1.0e-6), 0.0, 1.0)
                } else {
                    0.0
                };
                let slow_blend = clamp_f64(c.auto_weight * sustain_ratio, 0.0, 1.0);
                self.output_gr_db =
                    self.fast_gr_db * (1.0 - slow_blend) + self.slow_gr_db * slow_blend;
                self.last_effective_release_ms =
                    c.fast_release_ms + (c.slow_release_ms - c.fast_release_ms) * slow_blend;
            }
        }
        self.output_gr_db
    }
}

#[derive(Debug, Clone)]
pub struct ParallelNyDrumBusCompressor {
    config: NyDrumBusConfig,
    sc_hpf: [BiquadFilter; 2],
    tilt: [TiltPunchStage; 2],
    env: [DualStageEnvelope; 2],
    env_coeffs: EnvelopeCoeffs,
    rms_sq: [f64; 2],
    wet_rms_sq: f64,
    dry_rms_sq: f64,
    rms_coeff: f64,
    mix_smoother: ParamSmoother,
    makeup_smoother: ParamSmoother,
    trim_smoother: ParamSmoother,
    telemetry: NyCompressorTelemetry,
}

impl ParallelNyDrumBusCompressor {
    pub fn new(config: NyDrumBusConfig) -> Result<Self, NyCompressorError> {
        config.validate()?;
        let mut instance = Self {
            config,
            sc_hpf: [BiquadFilter::identity(); 2],
            tilt: [TiltPunchStage::new(); 2],
            env: [DualStageEnvelope::new(config.fast_release_ms); 2],
            env_coeffs: EnvelopeCoeffs {
                attack: 0.0,
                slow_attack: 0.0,
                fast_release: 0.0,
                slow_release: 0.0,
                mode: config.release_mode,
                auto_weight: config.auto_release_weight,
                fast_release_ms: config.fast_release_ms,
                slow_release_ms: config.slow_release_ms,
            },
            rms_sq: [0.0; 2],
            wet_rms_sq: 0.0,
            dry_rms_sq: 0.0,
            rms_coeff: 0.0,
            mix_smoother: ParamSmoother::new(config.mix, config.sample_rate),
            makeup_smoother: ParamSmoother::new(
                db_to_linear(config.makeup_gain_db),
                config.sample_rate,
            ),
            trim_smoother: ParamSmoother::new(
                db_to_linear(config.output_trim_db),
                config.sample_rate,
            ),
            telemetry: NyCompressorTelemetry::idle(config.fast_release_ms),
        };
        instance.recalculate_coefficients();
        Ok(instance)
    }

    pub fn config(&self) -> NyDrumBusConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        0
    }

    pub fn telemetry(&self) -> NyCompressorTelemetry {
        self.telemetry
    }

    pub fn reset_peak_meters(&mut self) {
        self.telemetry.input_peak_db = FLOOR_DB;
        self.telemetry.output_peak_db = FLOOR_DB;
    }

    pub fn update_config(&mut self, config: NyDrumBusConfig) -> Result<(), NyCompressorError> {
        config.validate()?;
        if abs_f64(config.sample_rate - self.config.sample_rate) > 1.0e-6 {
            self.mix_smoother.set_sample_rate(config.sample_rate);
            self.makeup_smoother.set_sample_rate(config.sample_rate);
            self.trim_smoother.set_sample_rate(config.sample_rate);
        }
        self.config = config;
        self.mix_smoother.set_target(config.mix);
        self.makeup_smoother
            .set_target(db_to_linear(config.makeup_gain_db));
        self.trim_smoother
            .set_target(db_to_linear(config.output_trim_db));
        self.recalculate_coefficients();
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate: f64) -> Result<(), NyCompressorError> {
        let mut next = self.config;
        next.sample_rate = sample_rate;
        self.update_config(next)
    }

    pub fn reset(&mut self) {
        let mut ch = 0;
        while ch < 2 {
            self.sc_hpf[ch].reset();
            self.tilt[ch].reset();
            self.env[ch].reset(self.config.fast_release_ms);
            self.rms_sq[ch] = 0.0;
            ch += 1;
        }
        self.wet_rms_sq = 0.0;
        self.dry_rms_sq = 0.0;
        self.mix_smoother.snap(self.config.mix);
        self.makeup_smoother
            .snap(db_to_linear(self.config.makeup_gain_db));
        self.trim_smoother
            .snap(db_to_linear(self.config.output_trim_db));
        self.telemetry = NyCompressorTelemetry::idle(self.config.fast_release_ms);
    }

    fn recalculate_coefficients(&mut self) {
        let sr = self.config.sample_rate;
        let mut ch = 0;
        while ch < 2 {
            self.sc_hpf[ch].set_highpass(
                sr,
                self.config.sidechain_hpf_hz,
                self.config.sidechain_hpf_q,
            );
            self.tilt[ch].configure(sr, self.config.tilt_pivot_hz, self.config.tilt_db);
            ch += 1;
        }
        let attack = time_constant_coeff(self.config.attack_ms, sr);
        self.env_coeffs = EnvelopeCoeffs {
            attack,
            slow_attack: max_f64(attack, time_constant_coeff(SLOW_STAGE_ATTACK_MS, sr)),
            fast_release: time_constant_coeff(self.config.fast_release_ms, sr),
            slow_release: time_constant_coeff(self.config.slow_release_ms, sr),
            mode: self.config.release_mode,
            auto_weight: self.config.auto_release_weight,
            fast_release_ms: self.config.fast_release_ms,
            slow_release_ms: self.config.slow_release_ms,
        };
        self.rms_coeff = time_constant_coeff(RMS_WINDOW_MS, sr);
    }

    pub fn compute_static_gain_reduction_db(&self, input_db: f64) -> f64 {
        let slope = 1.0 - 1.0 / self.config.ratio;
        let overshoot = input_db - self.config.threshold_db;
        let knee = self.config.knee_width_db;
        if knee <= 1.0e-6 {
            if overshoot <= 0.0 {
                0.0
            } else {
                overshoot * slope
            }
        } else {
            let half = knee * 0.5;
            if overshoot <= -half {
                0.0
            } else if overshoot >= half {
                overshoot * slope
            } else {
                let x = overshoot + half;
                (slope * x * x) / (2.0 * knee)
            }
        }
    }

    #[inline]
    fn detect_channel_level(&self, sample: f64, rms_sq: &mut f64) -> f64 {
        let abs_val = abs_f64(sample);
        let sq = sample * sample;
        *rms_sq = flush_denormal_f64(sq + self.rms_coeff * (*rms_sq - sq));
        let rms = sqrt_approx(*rms_sq);
        match self.config.detector_topology {
            DetectorTopology::Peak => abs_val,
            DetectorTopology::Rms => rms,
            DetectorTopology::HybridDrum => 0.65 * abs_val + 0.35 * rms,
        }
    }

    #[inline]
    fn apply_punch_saturation(&self, sample: f64) -> f64 {
        let drive = self.config.punch_drive;
        if drive <= 1.0e-6 {
            return sample;
        }
        let pre = 1.0 + drive * 2.5;
        let norm = tanh_soft_clip(pre);
        let sat = if norm > 1.0e-6 {
            tanh_soft_clip(sample * pre) / norm
        } else {
            sample
        };
        sample * (1.0 - drive) + sat * drive
    }

    #[inline]
    fn blend_parallel(&self, dry: f64, wet: f64, mix: f64) -> f64 {
        if self.config.wet_solo {
            return wet;
        }
        match self.config.mix_mode {
            ParallelMixMode::LinearBlend => dry * (1.0 - mix) + wet * mix,
            ParallelMixMode::EqualPower => {
                let (sin_m, cos_m) = sin_cos_approx(mix * HALF_PI);
                dry * cos_m + wet * sin_m
            }
            ParallelMixMode::NyAdditive => dry + wet * mix,
        }
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.process_frame_with_sidechain(left, right, left, right)
    }

    pub fn process_frame_with_sidechain(
        &mut self,
        left: f32,
        right: f32,
        sc_left: f32,
        sc_right: f32,
    ) -> (f32, f32) {
        let dry = [
            sanitize_sample_f32(left) as f64,
            sanitize_sample_f32(right) as f64,
        ];
        let key = [
            sanitize_sample_f32(sc_left) as f64,
            sanitize_sample_f32(sc_right) as f64,
        ];
        let mix = self.mix_smoother.next();
        let makeup = self.makeup_smoother.next();
        let trim = self.trim_smoother.next();

        let in_peak_db = linear_to_db(max_f64(abs_f64(dry[0]), abs_f64(dry[1])));
        if in_peak_db > self.telemetry.input_peak_db {
            self.telemetry.input_peak_db = in_peak_db;
        }

        if self.config.bypass {
            self.telemetry.gain_reduction_left_db = 0.0;
            self.telemetry.gain_reduction_right_db = 0.0;
            self.telemetry.gain_reduction_linked_db = 0.0;
            self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);
            return (
                sanitize_sample_f32(dry[0] as f32),
                sanitize_sample_f32(dry[1] as f32),
            );
        }

        let mut det = [0.0; 2];
        let mut ch = 0;
        while ch < 2 {
            let sc = if self.config.sidechain_hpf_enabled {
                self.sc_hpf[ch].process(key[ch])
            } else {
                key[ch]
            };
            let mut rms = self.rms_sq[ch];
            det[ch] = self.detect_channel_level(sc, &mut rms);
            self.rms_sq[ch] = rms;
            ch += 1;
        }

        let linked_det = max_f64(det[0], det[1]);
        let link = self.config.stereo_link;
        let mut gr = [0.0; 2];
        let mut wet = [0.0; 2];
        let mut out = [0.0; 2];
        ch = 0;
        while ch < 2 {
            let eff_det = det[ch] * (1.0 - link) + linked_det * link;
            let target_gr = self.compute_static_gain_reduction_db(linear_to_db(eff_det));
            gr[ch] = self.env[ch].step(target_gr, &self.env_coeffs);
            let tilted = self.tilt[ch].process(dry[ch] * db_to_linear(-gr[ch]) * makeup);
            wet[ch] = self.apply_punch_saturation(tilted);
            out[ch] = self.blend_parallel(dry[ch], wet[ch], mix) * trim;
            ch += 1;
        }

        let wet_e = 0.5 * (wet[0] * wet[0] + wet[1] * wet[1]);
        let dry_e = 0.5 * (dry[0] * dry[0] + dry[1] * dry[1]);
        self.wet_rms_sq = flush_denormal_f64(wet_e + self.rms_coeff * (self.wet_rms_sq - wet_e));
        self.dry_rms_sq = flush_denormal_f64(dry_e + self.rms_coeff * (self.dry_rms_sq - dry_e));

        let out_peak_db = linear_to_db(max_f64(abs_f64(out[0]), abs_f64(out[1])));
        if out_peak_db > self.telemetry.output_peak_db {
            self.telemetry.output_peak_db = out_peak_db;
        }
        self.telemetry.sidechain_level_db = linear_to_db(linked_det);
        self.telemetry.gain_reduction_left_db = gr[0];
        self.telemetry.gain_reduction_right_db = gr[1];
        self.telemetry.gain_reduction_linked_db = max_f64(gr[0], gr[1]);
        self.telemetry.effective_release_ms =
            0.5 * (self.env[0].last_effective_release_ms + self.env[1].last_effective_release_ms);
        self.telemetry.wet_rms_db = linear_to_db(sqrt_approx(self.wet_rms_sq));
        self.telemetry.dry_rms_db = linear_to_db(sqrt_approx(self.dry_rms_sq));
        self.telemetry.processed_samples = self.telemetry.processed_samples.saturating_add(1);

        (
            sanitize_sample_f32(out[0] as f32),
            sanitize_sample_f32(out[1] as f32),
        )
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), NyCompressorError> {
        if left.len() != right.len() {
            return Err(NyCompressorError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_stereo_with_sidechain_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sc_left: &[f32],
        sc_right: &[f32],
    ) -> Result<(), NyCompressorError> {
        if left.len() != right.len() || left.len() != sc_left.len() || left.len() != sc_right.len()
        {
            return Err(NyCompressorError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame_with_sidechain(
                left[idx],
                right[idx],
                sc_left[idx],
                sc_right[idx],
            );
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_in_place(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), NyCompressorError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(NyCompressorError::InterleavedLengthOdd);
        }
        let mut idx = 0;
        while idx < interleaved.len() {
            let (out_l, out_r) = self.process_frame(interleaved[idx], interleaved[idx + 1]);
            interleaved[idx] = out_l;
            interleaved[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }
}
